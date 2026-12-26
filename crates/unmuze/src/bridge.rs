//! Carries the core's events to the window, and does for the core what only the window may.
//!
//! The core's reader thread puts events into an inbox and wakes the window, which empties it at
//! the start of its next frame. Requests to the host run on a few threads that end when nothing
//! is left to do. Nothing here looks at a clock, so a resting app rests.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use rune::{Tx, Waker};
use unmuze_host::net::{Cancel, Client};
use unmuze_host::sign::{self, Verified};
use unmuze_host::system::{Hold, System};
use unmuze_host::update::{self, Next};
use unmuze_link::protocol::{Event, Hello, HostCall, HostReply, Msg};
use unmuze_link::{Core, Death, Output, core_name, find_core};

use crate::thumbs::Thumbs;

/// Requests of the core that run at once. The rest wait.
const MAX_HANDS: usize = 6;
/// Requests that may wait. The core never comes near this; a broken one must not fill the memory.
const MAX_WAITING: usize = 256;
/// Notices nobody has seen yet. Older ones go first.
const MAX_NOTICES: usize = 32;
/// How long the start waits for an Unmuze that is about to end. Its core gets three seconds.
const PATIENCE: Duration = Duration::from_secs(5);
const IN_USE: &str = "Another Unmuze is open and works with the same library. Close it first. If you \
    cannot see it, sign out of the computer and in again.";

/// The data folder, from the moment the program knows that it is the first one until its core starts.
static HOLD: Mutex<Option<Hold>> = Mutex::new(None);

/// What the window hears.
#[expect(
    clippy::large_enum_variant,
    reason = "the inbox holds a handful, nearly all the large one"
)]
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Incoming {
    Event(Event),
    /// The core is gone. `detail` is for a bug report. [`Bridge::restart`] brings it back.
    Died {
        message: String,
        detail: String,
    },
    /// An installer needs this app gone.
    Quit,
}

/// The window's end of the line to the core.
pub(crate) struct Bridge {
    /// `None` for tests and pictures.
    live: Option<Live>,
    sent: RefCell<Vec<Msg>>,
}

struct Live {
    shared: Arc<Shared>,
    /// No core starts without it.
    hold: RefCell<Option<Hold>>,
    version: String,
    thumbs: RefCell<Thumbs>,
}

struct Shared {
    wake: Waker,
    inbox: Mutex<Inbox>,
    core: Mutex<Option<Core>>,
    /// Counts the cores. An answer to a core that is gone must not reach the next one, which
    /// counts its requests from the start again.
    round: AtomicU64,
    system: Result<System, String>,
    client: Client,
    work: Mutex<Work>,
    /// The update whose signature was good. Nothing else is ever installed.
    verified: Mutex<Option<Verified>>,
}

#[derive(Default)]
struct Work {
    waiting: VecDeque<Job>,
    hands: usize,
    /// How to stop each request that waits or runs.
    stops: HashMap<Ticket, Cancel>,
}

/// Names one request: the core it came from, and its id there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Ticket {
    round: u64,
    id: u64,
}

struct Job {
    ticket: Ticket,
    call: HostCall,
    cancel: Cancel,
}

/// A checked request that needs the window itself.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    OpenAddress(String),
    OpenPath(PathBuf),
    Reveal(PathBuf),
    Copy(String),
}

#[expect(clippy::large_enum_variant, reason = "as for `Incoming`")]
enum Item {
    Incoming(Incoming),
    Ask(Ticket, Ask),
}

impl Bridge {
    /// False when another window uses this data folder. That one comes to the front, and this
    /// program has nothing left to do: two cores would write over each other's library.
    #[cfg_attr(
        any(test, feature = "snap"),
        expect(dead_code, reason = "scenes and tests have no data folder")
    )]
    pub(crate) fn is_first() -> bool {
        System::detect().map_or(true, |system| {
            let folder = system.data_dir.as_os_str().as_encoded_bytes();
            let [a, b, c, d, ..] = unmuze_host::sha256(folder);
            let name = u32::from_be_bytes([a, b, c, d]);
            // It calls the other window, and lets a program pass when that one does not answer.
            // The folder is what counts then: without it the window says why nothing works.
            let first = rune::single_instance(&format!("unmuze-{name:08x}"));
            if first {
                *lock(&HOLD) = system.hold(PATIENCE);
            }
            first
        })
    }

    /// Starts the core that lies beside this program. When that fails the first thing to come is
    /// [`Incoming::Died`].
    #[cfg_attr(
        any(test, feature = "snap"),
        expect(dead_code, reason = "scenes and tests bring their own")
    )]
    pub(crate) fn start(version: &str, wake: Waker) -> Self {
        let live = Live::new(System::detect(), version, wake);
        live.start();
        Self {
            live: Some(live),
            sent: RefCell::default(),
        }
    }

    /// Without a core: it keeps what is sent and hears nothing.
    #[cfg(any(test, feature = "snap"))]
    pub(crate) fn off() -> Self {
        Self {
            live: None,
            sent: RefCell::default(),
        }
    }

    /// What was sent without a core.
    #[cfg(test)]
    pub(crate) fn sent(&self) -> Vec<Msg> {
        self.sent.borrow().clone()
    }

    /// Returns at once. A message to a core that is gone is lost.
    pub(crate) fn send(&self, message: Msg) {
        match &self.live {
            Some(live) => {
                if let Some(core) = &*lock(&live.shared.core) {
                    core.send(message);
                }
            }
            None => self.sent.borrow_mut().push(message),
        }
    }

    /// The next thing that came in. Call it until it gives `None` whenever the window wakes.
    pub(crate) fn poll<S: 'static>(&self, tx: &mut Tx) -> Option<Incoming> {
        let shared = &self.live.as_ref()?.shared;
        loop {
            // The lock ends here, because an answer may come back at once.
            let item = lock(&shared.inbox).items.pop_front();
            match item? {
                Item::Incoming(incoming) => return Some(incoming),
                Item::Ask(ticket, ask) => shared.fulfil::<S>(ticket, ask, tx),
            }
        }
    }

    /// Starts the core again after [`Incoming::Died`].
    pub(crate) fn restart(&self) {
        if let Some(live) = &self.live {
            live.start();
        }
    }

    /// Quits and starts the version that an update has put in place.
    pub(crate) fn relaunch(&self, tx: &mut Tx) {
        #[cfg(unix)]
        if let Some(Live { shared, .. }) = &self.live
            && let Ok(system) = &shared.system
            // A package manager unlinks the running program, and Linux then has a new name for it.
            && std::env::current_exe().ok().and_then(|exe| exe.canonicalize().ok()).as_ref()
                != Some(&system.exe)
            && update::start_after_exit(&system.exe).is_ok()
        {
            tx.quit();
            return;
        }
        tx.relaunch();
    }

    /// The picture behind an `https` address, no larger than `size` points at `scale`. `None`
    /// when there is none. One that is on its way is not ready yet; the window wakes for it.
    pub(crate) fn thumbnail(&self, url: &str, size: f32, scale: f32) -> Option<rune::Image> {
        self.live
            .as_ref()?
            .thumbs
            .borrow_mut()
            .get(url, size, scale)
    }

    /// Whether a picture came that a page was drawn without.
    pub(crate) fn picture_came(&self) -> bool {
        self.live
            .as_ref()
            .is_some_and(|live| live.thumbs.borrow_mut().arrived())
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        if let Some(live) = &self.live {
            live.shared.leave();
        }
    }
}

impl Live {
    fn new(system: Result<System, String>, version: &str, wake: Waker) -> Self {
        let client = Client::new();
        let thumbs = RefCell::new(Thumbs::new(client.clone(), Arc::clone(&wake)));
        let hold = RefCell::new(lock(&HOLD).take());
        let shared = Arc::new(Shared {
            wake,
            inbox: Mutex::default(),
            core: Mutex::new(None),
            round: AtomicU64::new(0),
            system,
            client,
            work: Mutex::default(),
            verified: Mutex::new(None),
        });
        Self {
            shared,
            hold,
            version: version.to_owned(),
            thumbs,
        }
    }

    fn start(&self) {
        self.shared.leave();
        lock(&self.shared.inbox).items.clear();
        let round = self.shared.round.load(Ordering::SeqCst);
        // Held while it starts, so that an answer to its first request waits for it.
        let mut core = lock(&self.shared.core);
        match self.start_core(round) {
            Ok(started) => *core = Some(started),
            Err(message) => self.shared.died(round, message, String::new()),
        }
    }

    fn start_core(&self, round: u64) -> Result<Core, String> {
        let system = self.shared.system.as_ref().map_err(String::clone)?;
        let path = find_core(&system.exe).ok_or_else(|| {
            format!(
                "A part of Unmuze is missing: {}. Install Unmuze again.",
                core_name()
            )
        })?;
        let mut hold = self.hold.borrow_mut();
        if hold.is_none() {
            *hold = Some(system.hold(Duration::ZERO).ok_or(IN_USE)?);
        }
        let shared = Arc::clone(&self.shared);
        Core::start(
            &path,
            hello(system, &self.version),
            move |output| match output {
                Output::Event(Event::Host { id, call }) => shared.take(Ticket { round, id }, call),
                Output::Event(event) => shared.deliver(Item::Incoming(Incoming::Event(event))),
                Output::Died(Death { status, log }) => {
                    let detail = format!("{status}\n{}", log.join("\n"));
                    shared.died(
                        round,
                        "The part of Unmuze that downloads has stopped.".into(),
                        detail,
                    );
                }
            },
        )
        .map_err(|error| format!("A part of Unmuze could not be started: {error}."))
    }
}

fn hello(system: &System, version: &str) -> Hello {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now
        .ok()
        .and_then(|now| i64::try_from(now.as_millis()).ok())
        .unwrap_or(0);
    Hello {
        app_version: version.to_owned(),
        data_dir: system.data_dir.to_string_lossy().into_owned(),
        download_dir: system.download_dir.to_string_lossy().into_owned(),
        os: system.os.to_owned(),
        arch: system.arch.to_owned(),
        install: system.install.name().to_owned(),
        utc_offset: rune::LocalTime::at(now).offset / 60,
    }
}

impl Shared {
    /// Ends the core, if there is one, and everything it asked for.
    fn leave(&self) {
        self.round.fetch_add(1, Ordering::SeqCst);
        self.stop_work();
        // Taken out first: ending a core takes a moment, and nobody else should wait for it.
        let core = lock(&self.core).take();
        drop(core);
    }

    fn stop_work(&self) {
        let stops: Vec<Cancel> = lock(&self.work).stops.values().cloned().collect();
        stops.iter().for_each(Cancel::cancel);
    }

    fn died(&self, round: u64, message: String, detail: String) {
        // Not one that was already replaced.
        if self.round.load(Ordering::SeqCst) == round {
            self.stop_work();
            self.deliver(Item::Incoming(Incoming::Died { message, detail }));
        }
    }

    fn deliver(&self, item: Item) {
        lock(&self.inbox).push(item);
        (self.wake)();
    }

    fn answer(&self, ticket: Ticket, reply: HostReply) {
        if self.round.load(Ordering::SeqCst) == ticket.round
            && let Some(core) = &*lock(&self.core)
        {
            core.send(Msg::Host {
                id: ticket.id,
                reply,
            });
        }
    }

    /// Runs on the core's reader thread, so it only sorts.
    fn take(self: &Arc<Self>, ticket: Ticket, call: HostCall) {
        if let HostCall::Abort { fetch } = call {
            let fetch = Ticket {
                id: fetch,
                ..ticket
            };
            let cancel = lock(&self.work).stops.get(&fetch).cloned();
            if let Some(cancel) = cancel {
                cancel.cancel();
            }
            return;
        }
        let cancel = Cancel::default();
        let start = {
            let mut work = lock(&self.work);
            // Leaving counts first and then stops what is here, so nothing slips in between.
            if self.round.load(Ordering::SeqCst) != ticket.round {
                return;
            }
            if work.waiting.len() >= MAX_WAITING {
                drop(work);
                return self.answer(ticket, failed("Unmuze is too busy for this right now."));
            }
            work.stops.insert(ticket, cancel.clone());
            work.waiting.push_back(Job {
                ticket,
                call,
                cancel,
            });
            let start = work.hands < MAX_HANDS;
            work.hands += usize::from(start);
            start
        };
        if start {
            let shared = Arc::clone(self);
            let hand = thread::Builder::new().name("host".to_owned());
            if hand.spawn(move || shared.work()).is_err() {
                self.lose_hand();
            }
        }
    }

    /// A hand that was counted did not start. The others do its work; without any, what waits
    /// would wait for good.
    fn lose_hand(&self) {
        let left = {
            let mut work = lock(&self.work);
            work.hands -= 1;
            if work.hands > 0 {
                return;
            }
            let left = std::mem::take(&mut work.waiting);
            for job in &left {
                work.stops.remove(&job.ticket);
            }
            left
        };
        for job in left {
            self.answer(
                job.ticket,
                failed("The system has no room for another task."),
            );
        }
    }

    /// One hand: takes jobs until none is left.
    fn work(&self) {
        loop {
            let job = {
                let mut work = lock(&self.work);
                let job = work.waiting.pop_front();
                if job.is_none() {
                    work.hands -= 1;
                }
                job
            };
            let Some(job) = job else { return };
            let reply = self.run(&job);
            lock(&self.work).stops.remove(&job.ticket);
            if let Some(reply) = reply {
                self.answer(job.ticket, reply);
            }
        }
    }

    /// Does the job, or passes it on to the window, which then answers for it.
    fn run(&self, job: &Job) -> Option<HostReply> {
        let Job {
            ticket,
            call,
            cancel,
        } = job;
        let result = match call {
            HostCall::FetchText { url, max_bytes } => self
                .client
                .fetch_text(url, *max_bytes, cancel)
                .map(|text| HostReply::Text {
                    status: text.status.into(),
                    body: text.body,
                }),
            HostCall::FetchFile {
                url,
                dest,
                max_bytes,
            } => {
                let mut progress =
                    |received, total| self.answer(*ticket, HostReply::Progress { received, total });
                self.client
                    .fetch_file(url, Path::new(dest), *max_bytes, cancel, &mut progress)
                    .map(|saved| HostReply::File {
                        bytes: saved.bytes,
                        sha256: saved.sha256,
                    })
            }
            HostCall::Redirect { url } => self
                .client
                .redirect(url, cancel)
                .map(|location| HostReply::Redirect { location }),
            HostCall::Verify { path, signature } => {
                sign::verify(Path::new(path), signature).map(|verified| {
                    *lock(&self.verified) = Some(verified);
                    HostReply::Done
                })
            }
            HostCall::InstallUpdate { path, install } => self.install(Path::new(path), install),
            HostCall::Open { target } => match openable(target) {
                Ok(ask) => return self.ask(*ticket, ask),
                Err(why) => Err(why),
            },
            HostCall::Reveal { path } => match present(path) {
                Ok(path) => return self.ask(*ticket, Ask::Reveal(path)),
                Err(why) => Err(why),
            },
            HostCall::Copy { text } => return self.ask(*ticket, Ask::Copy(text.clone())),
            // Handled on arrival; there is no answer to it.
            HostCall::Abort { .. } => return None,
        };
        Some(result.unwrap_or_else(|message| HostReply::Failed { message }))
    }

    fn ask(&self, ticket: Ticket, ask: Ask) -> Option<HostReply> {
        self.deliver(Item::Ask(ticket, ask));
        None
    }

    fn install(&self, path: &Path, install: &str) -> Result<HostReply, String> {
        let system = self.system.as_ref().map_err(String::clone)?;
        let verified = lock(&self.verified).take();
        let verified = verified
            .filter(|verified| {
                is_the_same((verified.path(), system.install.name()), (path, install))
            })
            .ok_or("The update was not checked, so it was not installed.")?;
        if update::install(&verified, &system.install)? == Next::Leave {
            self.deliver(Item::Incoming(Incoming::Quit));
        }
        Ok(HostReply::Done)
    }

    /// On the window's thread.
    fn fulfil<S: 'static>(self: &Arc<Self>, ticket: Ticket, ask: Ask, tx: &mut Tx) {
        let shared = Arc::clone(self);
        let result = match ask {
            Ask::Copy(text) => {
                return tx.copy_then(text, move |_: &mut S, result, _| {
                    shared.answer(ticket, done(result));
                });
            }
            Ask::OpenAddress(url) => {
                let opened = tx.open_url_then(&url, move |_: &mut S, result, _| {
                    shared.answer(ticket, done(result));
                });
                match opened {
                    // It answers when the system has taken the address.
                    Ok(()) => return,
                    Err(error) => done(Err(error)),
                }
            }
            Ask::OpenPath(path) => done(tx.open_path(path)),
            Ask::Reveal(path) => done(tx.reveal_path(path)),
        };
        self.answer(ticket, result);
    }
}

/// The file that was checked is the file to install, and it is meant for this kind of copy.
fn is_the_same(checked: (&Path, &str), asked: (&Path, &str)) -> bool {
    checked == asked
}

fn done<E: std::fmt::Display>(result: Result<(), E>) -> HostReply {
    match result {
        Ok(()) => HostReply::Done,
        Err(error) => HostReply::Failed {
            message: format!("The system refused: {error}."),
        },
    }
}

fn failed(message: &str) -> HostReply {
    HostReply::Failed {
        message: message.to_owned(),
    }
}

/// A web address or a file that is there. Nothing else goes to the system: other schemes start
/// programs.
fn openable(target: &str) -> Result<Ask, String> {
    let is = |scheme: &str| {
        target
            .get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    };
    if is("https://") || is("http://") {
        return Ok(Ask::OpenAddress(target.to_owned()));
    }
    present(target).map(Ask::OpenPath)
}

fn present(path: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(path);
    if path.is_absolute() && path.exists() {
        Ok(path)
    } else {
        Err("The file is no longer there.".to_owned())
    }
}

/// What waits for the window. A newer section takes the place of an older one, so a window that
/// sleeps for an hour wakes to a handful of things.
#[derive(Default)]
struct Inbox {
    items: VecDeque<Item>,
}

impl Inbox {
    fn push(&mut self, item: Item) {
        if let Item::Incoming(Incoming::Event(new)) = &item {
            self.items.retain(|old| match old {
                Item::Incoming(Incoming::Event(old)) => !replaces(new, old),
                _ => true,
            });
            let notice =
                |item: &Item| matches!(item, Item::Incoming(Incoming::Event(Event::Notice(_))));
            if matches!(new, Event::Notice(_))
                && self.items.iter().filter(|item| notice(item)).count() >= MAX_NOTICES
                && let Some(oldest) = self.items.iter().position(notice)
            {
                self.items.remove(oldest);
            }
        }
        self.items.push_back(item);
    }
}

/// `new` says everything that `old` said.
fn replaces(new: &Event, old: &Event) -> bool {
    match (new, old) {
        (Event::Draft(_), Event::Draft(_))
        | (Event::Queue(_), Event::Queue(_) | Event::Progress(_))
        | (Event::Library(_), Event::Library(_))
        | (Event::Settings(_), Event::Settings(_))
        | (Event::Tools(_), Event::Tools(_))
        | (Event::Update(_), Event::Update(_)) => true,
        (Event::Progress(new), Event::Progress(old)) => new.id == old.id,
        _ => false,
    }
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
