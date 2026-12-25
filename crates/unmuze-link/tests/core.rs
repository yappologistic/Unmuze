//! The real core, as the window starts it. `cargo xtask core` builds it.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test stops where it is"
)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use unmuze_link::protocol::{Event, Hello, HostCall, HostReply, Msg, Platform, UpdateStage};
use unmuze_link::{Core, Output, State, core_name};

struct Session {
    dir: PathBuf,
    core: Option<Core>,
    heard: Receiver<Output>,
    state: State,
}

/// Beside the app's program, some folders above this test.
fn built() -> PathBuf {
    let test = std::env::current_exe().unwrap();
    let mut folders = test.ancestors().skip(1);
    folders
        .find_map(|dir| Some(dir.join(core_name())).filter(|core| core.is_file()))
        .expect("the core is not built; run `cargo xtask core` first")
}

impl Session {
    fn start(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("unmuze-real-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("downloads")).unwrap();
        let mut session = Self {
            dir,
            core: None,
            heard: channel().1,
            state: State::default(),
        };
        session.launch();
        session
    }

    fn launch(&mut self) {
        let text = |path: &Path| path.to_str().unwrap().to_owned();
        let hello = Hello {
            app_version: "0.6.0".into(),
            data_dir: text(&self.dir.join("data")),
            download_dir: text(&self.dir.join("downloads")),
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            install: "dev".into(),
            utc_offset: 60,
        };
        let (tell, heard) = channel();
        let sink = move |output| drop(tell.send(output));
        self.core = Some(Core::start(&built(), hello, sink).unwrap());
        self.heard = heard;
        self.state = State::default();
    }

    fn send(&self, message: Msg) {
        assert!(self.core.as_ref().unwrap().send(message));
    }

    /// Applies events until `done` says so. Its second argument is a host call or a notice.
    fn until(&mut self, what: &str, mut done: impl FnMut(&State, Option<&Event>) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.heard.recv_timeout(left) {
                Ok(Output::Event(event)) => {
                    let rest = self.state.apply(event);
                    if done(&self.state, rest.as_ref()) {
                        return;
                    }
                }
                Ok(Output::Died(death)) => panic!("{what}: the core died: {death:?}"),
                Err(error) => panic!("{what}: {error}. {:#?}", self.state),
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.core = None;
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn it_says_hello_and_keeps_settings() {
    let mut session = Session::start("settings");
    session.until("ready", |state, _| {
        state.ready.is_some() && state.settings.is_some()
    });
    let mut settings = session.state.settings.as_ref().unwrap().settings.clone();
    settings.theme = "dark".into();
    settings.playlist_concurrency = 3;
    session.send(Msg::SetSettings(settings.clone()));
    let wanted = settings.clone();
    session.until("saved", |state, _| {
        state
            .settings
            .as_ref()
            .is_some_and(|view| view.settings == wanted)
    });

    // It leaves when asked, and has written everything by then.
    let begin = Instant::now();
    session.core = None;
    assert!(
        begin.elapsed() < Duration::from_millis(2500),
        "it had to be ended by force"
    );
    session.launch();
    session.until("again", |state, _| state.settings.is_some());
    assert_eq!(session.state.settings.as_ref().unwrap().settings, settings);
}

#[test]
fn a_link_becomes_a_draft() {
    let mut session = Session::start("draft");
    session.send(Msg::SetUrl {
        url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".into(),
    });
    session.until("youtube", |state, _| {
        state.draft.platform == Platform::YouTube
    });
    assert!(session.state.draft.can_inspect);
    session.send(Msg::SetUrl {
        url: "file:///etc/passwd".into(),
    });
    session.until("refused", |state, _| {
        state.draft.platform == Platform::Unsupported
    });
    assert!(!session.state.draft.can_inspect);
}

#[test]
fn the_window_fetches_for_it() {
    let mut session = Session::start("update");
    session.until("ready", |state, _| state.settings.is_some());
    session.send(Msg::CheckUpdate);
    let mut asked = None;
    session.until("a request", |_, event| {
        if let Some(Event::Host {
            id,
            call: HostCall::FetchText { url, .. },
        }) = event
        {
            asked = Some((*id, url.clone()));
        }
        asked.is_some()
    });
    let (id, url) = asked.unwrap();
    assert!(
        url.starts_with("https://github.com/yappologistic/Unmuze/"),
        "{url}"
    );
    session.send(Msg::Host {
        id,
        reply: HostReply::Failed {
            message: "No network.".into(),
        },
    });
    session.until("the failure", |state, _| {
        state.update.stage == UpdateStage::Failed
    });
}
