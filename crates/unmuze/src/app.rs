//! What the window knows, and what happens when a person or the core changes it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use rune::{ColorScheme, El, FileDialogOptions, Live, Pixels, Tx, WakeKey};
use rusty_glass::Stage;
use unmuze_link::State as Core;
use unmuze_link::protocol::{
    Appearance, Event, Msg, Notice, NoticeAction, Settings, SettingsPart, Tone,
};

use crate::activity::Activity;
use crate::backdrop::Cover;
use crate::bridge::{Bridge, Incoming};
use crate::navigation::place_key;
use crate::palette::Palette;
use crate::screens::settings::{self, Section};
use crate::screens::{Pages, queue};
use crate::theme::{self, Around, Look};

/// Seconds a message stays. One that asks for something stays longer.
const SHORT: Duration = Duration::from_secs(4);
const LONG: Duration = Duration::from_secs(9);

const NOTICE: WakeKey = WakeKey::new(1);
const ACTIVITY: WakeKey = WakeKey::new(2);
const SCALE: WakeKey = WakeKey::new(3);

/// Without a press for this long, the person has found the size.
const PAUSE: Duration = Duration::from_millis(600);

/// The places of the window, in the order they are shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Page {
    #[default]
    Download,
    Queue,
    Library,
    Settings,
    Help,
}

impl Page {
    pub(crate) const ALL: [Self; 5] = [
        Self::Download,
        Self::Queue,
        Self::Library,
        Self::Settings,
        Self::Help,
    ];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Download => "Download",
            Self::Queue => "Queue",
            Self::Library => "Library",
            Self::Settings => "Settings",
            Self::Help => "Help",
        }
    }

    /// The key of the page on screen.
    pub(crate) fn key(self) -> String {
        format!("page/{}", self.name())
    }

    /// The page the window opens with, as the settings write it.
    fn named(name: &str) -> Self {
        match name {
            "queue" => Self::Queue,
            "library" => Self::Library,
            _ => Self::Download,
        }
    }
}

/// A question that has to be answered before something is lost.
#[derive(Clone, Debug)]
pub(crate) struct Ask {
    /// The key of what the question comes from, and grows out of.
    pub(crate) from: String,
    pub(crate) title: String,
    pub(crate) body: String,
    /// The word on the button that does it.
    pub(crate) yes: String,
    /// What the core is told then.
    pub(crate) then: Msg,
}

/// The core stopped, and what it said, for a bug report.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Dead {
    pub(crate) message: String,
    pub(crate) detail: String,
}

pub(crate) struct State {
    /// What the core said last.
    pub(crate) core: Core,
    pub(crate) page: Page,
    /// What the Download, Queue and Library pages keep for themselves.
    pub(crate) pages: Pages,
    pub(crate) settings: settings::Local,
    pub(crate) glass: Stage,
    pub(crate) activity: Activity,
    /// When its last word goes, on the window's clock.
    pub(crate) activity_until: f64,
    pub(crate) cover: Cover,
    /// A link is dragged over the window.
    pub(crate) dropping: bool,
    /// The place whose name is shown beside it, where the places have only signs.
    pub(crate) pointed: Option<Page>,
    /// `None` until the window is there, and in its first moment nobody can have pressed anything.
    pub(crate) bridge: Option<Bridge>,
    /// The key of the menu that is open. There is never more than one.
    pub(crate) menu: Option<String>,
    pub(crate) palette: Option<Palette>,
    pub(crate) ask: Option<Ask>,
    pub(crate) dead: Option<Dead>,
    /// The last message. It stays here while it leaves, so that its words do not vanish first.
    pub(crate) notice: Notice,
    pub(crate) notice_shown: bool,
    /// When it goes, on the window's clock.
    pub(crate) notice_until: f64,
    /// The settings from before a part of them was reset, until something else is changed.
    undo: Option<Settings>,
    /// The last message is the one that offers them.
    pub(crate) offers_undo: bool,
    /// The settings the core knows of.
    saved: Option<Settings>,
    /// The size the window still has while the person steps to another one, and until when.
    old_scale: Option<(u32, f64)>,
    /// The first settings have come, and the window has gone to its first page. It does not go
    /// there again when the core is started again.
    arrived: bool,
    /// 1 while something of the page has scrolled under its head, for the line there.
    pub(crate) edge: Live<f32>,
    /// Points that the page's own bar takes at the foot. Messages stand above it.
    pub(crate) foot: Cell<f32>,
    look: RefCell<Rc<Look>>,
}

impl State {
    pub(crate) fn new() -> Self {
        let look = theme::look(&theme::appearance(), "system", &Around::default());
        Self {
            core: Core::default(),
            page: Page::default(),
            pages: Pages::default(),
            settings: settings::Local::default(),
            glass: Stage::new(),
            activity: Activity::default(),
            activity_until: 0.0,
            cover: Cover::default(),
            dropping: false,
            pointed: None,
            bridge: None,
            menu: None,
            palette: None,
            ask: None,
            dead: None,
            notice: Notice::default(),
            notice_shown: false,
            notice_until: 0.0,
            undo: None,
            offers_undo: false,
            saved: None,
            old_scale: None,
            arrived: false,
            edge: Live::new(0.0),
            foot: Cell::new(0.0),
            look: RefCell::new(Rc::new(look)),
        }
    }

    /// Tells the core what the person wants.
    pub(crate) fn send(&self, msg: Msg) {
        if let Some(bridge) = &self.bridge {
            bridge.send(msg);
        }
    }

    /// The picture at `url`, no larger than `size` points at `scale`. `None` while it is not there.
    pub(crate) fn picture(&self, url: &str, size: f32, scale: f32) -> Option<Pixels> {
        #[cfg(any(test, feature = "snap"))]
        if let Some(picture) = crate::scenes::picture(url) {
            return Some(picture);
        }
        let image = self.bridge.as_ref()?.thumbnail(url, size, scale)?;
        image.is_ready().then(|| image.pixels().clone())
    }

    /// Colours, sizes and motion for this run of the view.
    pub(crate) fn look(&self) -> Rc<Look> {
        Rc::clone(&self.look.borrow())
    }

    /// Works out how this run of the view looks.
    pub(crate) fn look_around(&self, around: &Around) -> Rc<Look> {
        let look = Rc::new(theme::look(&self.appearance(), self.theme(), around));
        self.look.replace(Rc::clone(&look));
        look
    }

    fn settled(&self) -> Option<&Settings> {
        self.core.settings.as_ref().map(|view| &view.settings)
    }

    pub(crate) fn appearance(&self) -> Appearance {
        self.settled()
            .map_or_else(theme::appearance, |now| now.appearance.clone())
    }

    /// Whether a link is looked up as soon as it is there.
    pub(crate) fn auto_check(&self) -> bool {
        self.settled().is_none_or(|now| now.auto_check)
    }

    fn theme(&self) -> &str {
        self.settled().map_or("system", |now| &now.theme)
    }

    pub(crate) fn go(&mut self, page: Page) {
        self.menu = None;
        if page == Page::Library && self.page != page {
            // Files may have been moved since it was last open.
            self.send(Msg::RefreshLibrary);
        }
        if page != self.page {
            self.settle_scale();
        }
        self.page = page;
    }

    /// Where the keyboard goes when what had it is gone.
    fn focus_place(&self, tx: &mut Tx) {
        tx.focus(place_key(self.page), tx.focus_visible());
    }

    /// Opens the menu of `key`, or closes it.
    pub(crate) fn toggle_menu(&mut self, key: &str) {
        self.menu = (self.menu.as_deref() != Some(key)).then(|| key.to_owned());
    }

    /// Ties a menu to `key`: it is open as long as it is drawn. When nobody closed it, the row it
    /// belongs to is gone, and what had the keyboard with it. One that is only drawn at another
    /// place goes and comes in one frame.
    pub(crate) fn tie_menu(menu: El, key: &str) -> El {
        let (came, gone) = (key.to_owned(), key.to_owned());
        menu.on_mount(move |state: &mut Self, tx: &mut Tx| {
            if state.menu.as_deref() == Some(&*came) {
                tx.live_only();
            } else {
                state.menu = Some(came.clone());
            }
        })
        .on_unmount(move |state: &mut Self, tx: &mut Tx| {
            if state.menu.as_deref() == Some(&*gone) {
                state.menu = None;
                state.focus_place(tx);
            }
        })
    }

    /// Changes the settings. What is seen changes at once, and the core puts it in order and
    /// saves it.
    pub(crate) fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        self.try_out(change, true);
    }

    /// The size of everything as it is drawn, in percent.
    pub(crate) fn scale(&self) -> u32 {
        self.old_scale
            .map_or_else(|| self.appearance().scale, |(old, _)| old)
    }

    /// Sets the size of everything. It is saved at once, and the window follows after a pause:
    /// the button would run away from under the pointer between two presses.
    pub(crate) fn step_scale(&mut self, to: u32, tx: &mut Tx) {
        let until = tx.clock() + PAUSE.as_secs_f64();
        self.old_scale = Some((self.scale(), until));
        tx.wake_at_key(SCALE, until);
        self.change(|settings| settings.appearance.scale = to);
    }

    /// Nobody steps any more. Says whether the window has another size now.
    pub(crate) fn settle_scale(&mut self) -> bool {
        self.old_scale.take().is_some()
    }

    /// Changes the settings as something is dragged. They are saved when it is let go.
    pub(crate) fn try_out(&mut self, change: impl FnOnce(&mut Settings), done: bool) {
        // It would take back this change too.
        self.take_undo();
        let Some(view) = &mut self.core.settings else {
            return;
        };
        let view = Arc::make_mut(view);
        change(&mut view.settings);
        if done && self.saved.as_ref() != Some(&view.settings) {
            let settings = view.settings.clone();
            self.saved = Some(settings.clone());
            self.send(Msg::SetSettings(settings));
        }
    }

    pub(crate) fn notify(&mut self, notice: Notice, tx: &mut Tx) {
        let stay = if notice.action.is_some() || notice.tone == Tone::Error {
            LONG
        } else {
            SHORT
        };
        self.show(notice, stay, tx);
    }

    fn show(&mut self, notice: Notice, stay: Duration, tx: &mut Tx) {
        self.offers_undo = false;
        self.notice = notice;
        self.notice_shown = true;
        self.leave_after(stay, tx);
        // Another one was there already, and nothing says again that it is held.
        if tx.is_hovered("message") || tx.focus_within("message") {
            self.notice_until = f64::INFINITY;
        }
    }

    fn leave_after(&mut self, stay: Duration, tx: &mut Tx) {
        self.notice_until = tx.clock() + stay.as_secs_f64();
        tx.wake_at_key(NOTICE, self.notice_until);
    }

    /// The pointer or the keyboard comes to the message, or goes from it. It does not leave from
    /// under them.
    pub(crate) fn hold_notice(&mut self, held: bool, tx: &mut Tx) {
        if held {
            self.notice_until = f64::INFINITY;
        } else if !tx.focus_within("message") {
            self.leave_after(SHORT, tx);
        }
        tx.live_only();
    }

    /// Says that something the window itself tried did not work.
    pub(crate) fn say(&mut self, message: &str, tx: &mut Tx) {
        let notice = Notice {
            tone: Tone::Error,
            message: message.to_owned(),
            ..Notice::default()
        };
        self.notify(notice, tx);
    }

    /// Takes a part of the settings back to how it was at first. The message offers the way back,
    /// and the menu of the settings when that is gone.
    pub(crate) fn reset(&mut self, part: SettingsPart, tx: &mut Tx) {
        let Some(before) = self.settled().cloned() else {
            return;
        };
        self.send(Msg::ResetPart { part });
        let message = match part {
            SettingsPart::Appearance => "The appearance is as it was at first.",
            SettingsPart::Downloads => "The settings for downloads are as they were at first.",
        };
        let notice = Notice {
            message: message.to_owned(),
            ..Notice::default()
        };
        self.show(notice, LONG, tx);
        self.undo = Some(before);
        self.offers_undo = true;
    }

    pub(crate) fn can_undo(&self) -> bool {
        self.undo.is_some()
    }

    pub(crate) fn undo(&mut self) {
        if let Some(before) = self.take_undo() {
            self.change(|settings| *settings = before);
        }
    }

    /// The message that offers it goes with it.
    fn take_undo(&mut self) -> Option<Settings> {
        self.notice_shown &= !self.offers_undo;
        self.undo.take()
    }

    /// The button on a message.
    pub(crate) fn act(&mut self, action: &NoticeAction, tx: &mut Tx) {
        self.notice_shown = false;
        match action {
            NoticeAction::OpenFile { id } => self.send(Msg::OpenFile { id: id.clone() }),
            NoticeAction::ShowQueue => self.go(Page::Queue),
            NoticeAction::ShowTools => {
                self.go(Page::Settings);
                self.settings.open(Section::Tools, tx);
            }
        }
    }

    /// Asks before something is lost. `from` is the key of the button.
    pub(crate) fn ask(&mut self, from: &str, [title, body, yes]: [&str; 3], then: Msg) {
        self.menu = None;
        self.palette = None;
        self.ask = Some(Ask {
            from: from.to_owned(),
            title: title.to_owned(),
            body: body.to_owned(),
            yes: yes.to_owned(),
            then,
        });
    }

    pub(crate) fn answer(&mut self, yes: bool) {
        if let Some(ask) = self.ask.take()
            && yes
        {
            if ask.then == Msg::ResetSettings {
                self.take_undo();
            }
            self.send(ask.then);
        }
    }

    /// The core stopped. Nothing else is asked for now, and nothing would answer it.
    pub(crate) fn died(&mut self, dead: Dead) {
        self.menu = None;
        self.palette = None;
        self.ask = None;
        self.dead = Some(dead);
    }

    /// Starts the core again after it stopped. The settings stay until it has read them again, so
    /// that the window does not change its colours for a moment.
    pub(crate) fn restart(&mut self, tx: &mut Tx) {
        self.dead = None;
        // What had the keyboard may have gone with the downloads.
        self.focus_place(tx);
        self.core = Core {
            settings: self.core.settings.take(),
            ..Core::default()
        };
        // Its downloads ended with it.
        self.activity = Activity::default();
        if let Some(bridge) = &self.bridge {
            bridge.restart();
        }
    }

    /// Takes in what the core said. Says whether the view has to run for it: a step of a download
    /// only moves values that are bound to the screen already.
    pub(crate) fn apply(&mut self, event: Event, tx: &mut Tx) -> bool {
        let mut changed = self.pages.on_event(&event);
        if changed && matches!(event, Event::Draft(_) | Event::Queue(_) | Event::Library(_)) {
            // Nobody pressed anything, and rows come and go all the same.
            tx.animated();
        }
        if let Some(stay) = self.activity.on_event(&event) {
            self.activity_until = tx.clock() + stay.as_secs_f64();
            tx.wake_at_key(ACTIVITY, self.activity_until);
            changed = true;
        }
        if let Event::Settings(view) = &event {
            self.settings.on_settings(view);
            self.saved = Some(view.settings.clone());
            tx.set_color_scheme(match view.settings.theme.as_str() {
                "light" => ColorScheme::Light,
                "dark" => ColorScheme::Dark,
                _ => ColorScheme::System,
            });
            if !self.arrived {
                self.arrived = true;
                self.page = Page::named(&view.settings.appearance.start_page);
            }
        }
        if let Some(Event::Notice(notice)) = self.core.apply(event) {
            self.notify(notice, tx);
        }
        if (self.ask.as_ref()).is_some_and(|ask| matches!(ask.then, Msg::CancelAll)) {
            // They go on meanwhile, and some may have ended.
            if self.core.queue.active > 0 {
                queue::ask_to_stop(self);
            } else {
                self.ask = None;
                self.focus_place(tx);
            }
        }
        changed
    }

    /// Runs when something woke the window. Says whether anything on screen changed.
    pub(crate) fn poll(&mut self, clock: f64, tx: &mut Tx) -> bool {
        let mut changed = false;
        while let Some(incoming) = self
            .bridge
            .as_ref()
            .and_then(|bridge| bridge.poll::<Self>(tx))
        {
            match incoming {
                Incoming::Event(event) => changed |= self.apply(event, tx),
                Incoming::Died(dead) => {
                    changed = true;
                    self.died(dead);
                }
                Incoming::Quit => tx.quit(),
            }
        }
        changed |= self.bridge.as_ref().is_some_and(Bridge::picture_came);
        if self.notice_shown && clock >= self.notice_until {
            self.notice_shown = false;
            changed = true;
        }
        if self.old_scale.is_some_and(|(_, until)| clock >= until) {
            changed |= self.settle_scale();
            // The control may stand below the window now.
            tx.scroll_into_view("scale");
        }
        if clock >= self.activity_until {
            changed |= self.activity.leave();
        }
        changed
    }

    /// Asks the system for a folder. `then` gets it when the person has chosen one.
    pub(crate) fn pick_folder(
        tx: &mut Tx,
        title: &str,
        now: &str,
        then: impl FnOnce(&mut Self, String, &mut Tx) + 'static,
    ) {
        let options = FileDialogOptions {
            title: title.to_owned(),
            directory: (!now.is_empty()).then(|| now.into()),
            ..FileDialogOptions::default()
        };
        tx.open_folder(options, move |state: &mut Self, answer, tx| match answer {
            Ok(Some(path)) => match path.into_os_string().into_string() {
                Ok(path) => then(state, path, tx),
                Err(_) => state.say("That folder's name cannot be used.", tx),
            },
            Ok(None) => {}
            Err(_) => state.say("The system did not open its folder dialog.", tx),
        });
    }
}
