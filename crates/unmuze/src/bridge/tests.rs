use super::*;
use unmuze_link::State;
use unmuze_link::protocol::{Download, Draft, Library, Notice, Progress, Queue};

fn progress(id: &str, fraction: f64) -> Event {
    Event::Progress(Progress {
        id: id.into(),
        fraction,
        ..Progress::default()
    })
}

fn notice(n: usize) -> Event {
    Event::Notice(Notice {
        message: n.to_string(),
        ..Notice::default()
    })
}

fn draft(url: &str) -> Event {
    Event::Draft(Draft {
        url: url.into(),
        ..Draft::default()
    })
}

/// What a window hears that looks only after all of this came in.
fn left(events: impl IntoIterator<Item = Event>) -> Vec<Event> {
    let mut inbox = Inbox::default();
    events
        .into_iter()
        .for_each(|event| inbox.push(Item::Incoming(Incoming::Event(event))));
    let event = |item| match item {
        Item::Incoming(Incoming::Event(event)) => event,
        _ => unreachable!("only events went in"),
    };
    inbox.items.into_iter().map(event).collect()
}

#[test]
fn a_sleeping_window_keeps_only_the_newest() {
    let queue = |total| {
        Event::Queue(Queue {
            fraction: total,
            ..Queue::default()
        })
    };
    let steps = (0..1000).flat_map(|n| [progress("a", f64::from(n)), progress("b", 0.0)]);
    assert_eq!(left(steps), [progress("a", 999.0), progress("b", 0.0)]);
    // A queue holds all that came before it, and not what comes after.
    let events = [
        progress("a", 0.1),
        queue(0.1),
        progress("a", 0.2),
        draft("x"),
        draft("y"),
    ];
    assert_eq!(left(events), [queue(0.1), progress("a", 0.2), draft("y")]);
    assert_eq!(left([progress("a", 0.1), queue(0.1)]), [queue(0.1)]);
    let notices = left((0..100).map(notice).chain([draft("x")]));
    assert_eq!(notices.len(), MAX_NOTICES + 1);
    assert_eq!(notices[0], notice(100 - MAX_NOTICES));
}

/// Whatever the core says, a window that looks now and then knows in the end what one knows that
/// looks every time, and what waits for it stays small.
#[test]
fn a_window_that_sleeps_misses_nothing() {
    let mut seed = 0x9e37_79b9_u64;
    let mut pick = |below: u64| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        usize::try_from(seed % below).unwrap()
    };
    for _ in 0..500 {
        let (mut awake, mut asleep) = (State::default(), State::default());
        let mut inbox = Inbox::default();
        for step in 0..60_u32 {
            let id = ["a", "b", "c", "d"][pick(4)];
            let event = match pick(7) {
                0 => Event::Queue(Queue {
                    items: ["a", "b", "c"]
                        .into_iter()
                        .filter(|_| pick(3) > 0)
                        .map(|id| Download {
                            id: id.into(),
                            ..Download::default()
                        })
                        .collect(),
                    fraction: step.into(),
                    ..Queue::default()
                }),
                1 => draft(&step.to_string()),
                2 => Event::Library(Library {
                    total: step,
                    ..Library::default()
                }),
                _ => Event::Progress(Progress {
                    total: step.into(),
                    ..match progress(id, step.into()) {
                        Event::Progress(progress) => progress,
                        _ => unreachable!("it is a step"),
                    }
                }),
            };
            awake.apply(event.clone());
            inbox.push(Item::Incoming(Incoming::Event(event)));
            // Three sections and a step for each of four rows.
            assert!(inbox.items.len() <= 7);
            if pick(20) == 0 || step == 59 {
                for item in inbox.items.drain(..) {
                    let Item::Incoming(Incoming::Event(event)) = item else {
                        unreachable!("only events went in")
                    };
                    asleep.apply(event);
                }
                assert_eq!(asleep, awake);
            }
        }
    }
}

#[test]
fn only_addresses_and_files_that_exist_are_opened() {
    let here = std::env::current_exe().unwrap();
    let here_text = here.to_str().unwrap();
    assert_eq!(openable(here_text), Ok(Ask::OpenPath(here.clone())));
    assert_eq!(
        openable("https://a.b/c"),
        Ok(Ask::OpenAddress("https://a.b/c".into()))
    );
    for other in [
        "",
        ".",
        "Cargo.toml",
        "/no/such/file",
        "javascript:1",
        "file:///etc",
        "ms-x:y",
        "-a",
    ] {
        assert!(openable(other).is_err(), "{other}");
    }
}

#[test]
fn another_file_or_another_kind_is_not_what_was_checked() {
    let checked = (Path::new("/a/update.deb"), "deb");
    assert!(is_the_same(checked, checked));
    for asked in [("/a/other.deb", "deb"), ("/a/update.deb", "rpm")] {
        assert!(!is_the_same(checked, (Path::new(asked.0), asked.1)));
    }
}

#[test]
fn a_bridge_without_a_core_records() {
    let bridge = Bridge::off();
    bridge.send(Msg::Inspect);
    bridge.restart();
    assert_eq!(bridge.sent(), [Msg::Inspect]);
    assert_eq!(bridge.poll::<()>(&mut Tx::default()), None);
    assert!(bridge.thumbnail("https://a", 64.0, 1.0).is_none());
}

/// With a script in the place of the core, which writes down what it hears.
#[cfg(unix)]
mod live {
    use super::*;
    use std::fs;
    use std::process::Command;
    use std::time::{Duration, Instant};
    use unmuze_host::system::Install;

    struct Rig {
        dir: PathBuf,
        bridge: Bridge,
        wakes: Arc<AtomicU64>,
    }

    impl Rig {
        fn new(name: &str, script: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("unmuze-bridge-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            let rig = Self::over(dir, script);
            rig.bridge.restart();
            rig
        }

        fn over(dir: PathBuf, script: &str) -> Self {
            let text = format!("#!/bin/sh\ncd '{}'\n{script}\n", dir.display());
            fs::write(dir.join("text"), text).unwrap();
            // Written by another process, so that no child of another test still holds it open.
            let mut copy = Command::new("/bin/sh");
            copy.args([
                "-c",
                "cp text unmuze-core && chmod 755 unmuze-core; echo > unmuze",
            ]);
            assert!(copy.current_dir(&dir).status().unwrap().success());
            let wakes = Arc::new(AtomicU64::new(0));
            let count = Arc::clone(&wakes);
            let wake: Waker = Arc::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            });
            let system = System {
                os: "linux",
                arch: "x86_64",
                install: Install::AppImage(dir.join("Unmuze.AppImage")),
                exe: dir.join("unmuze"),
                data_dir: dir.join("data"),
                download_dir: dir.join("down"),
            };
            let bridge = Bridge {
                live: Some(Live::new(Ok(system), "1", wake)),
                sent: RefCell::default(),
            };
            Self { dir, bridge, wakes }
        }

        fn shared(&self) -> &Arc<Shared> {
            &self.bridge.live.as_ref().unwrap().shared
        }

        /// Looks at the inbox until something for the window is in it.
        fn hear(&self, tx: &mut Tx) -> Incoming {
            let mut heard = None;
            wait("an event", || {
                heard = self.bridge.poll::<()>(tx);
                heard.is_some()
            });
            heard.unwrap()
        }

        /// Waits until the core has heard this, and gives back all it heard.
        fn told(&self, what: &str) -> String {
            let mut all = String::new();
            wait(what, || {
                // An answer that needs the window only comes when the window looks.
                self.bridge.poll::<()>(&mut Tx::default());
                all = fs::read_to_string(self.dir.join("in")).unwrap_or_default();
                all.contains(what)
            });
            all
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            self.shared().leave();
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn wait(what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !done() {
            assert!(Instant::now() < end, "waited too long for {what}");
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Says these lines and then writes down what it hears.
    fn says(lines: &[String]) -> String {
        format!("cat <<'END'\n{}\nEND\ncat > in", lines.join("\n"))
    }

    fn call(id: u64, call: &HostCall) -> String {
        serde_json::to_string(&Event::Host {
            id,
            call: call.clone(),
        })
        .unwrap()
    }

    #[test]
    fn events_wake_the_window_and_messages_reach_the_core() {
        let rig = Rig::new("events", &says(&[r#"{"ready":{"version":"9"}}"#.into()]));
        let ready = Incoming::Event(Event::Ready {
            version: "9".into(),
        });
        assert_eq!(rig.hear(&mut Tx::default()), ready);
        assert_eq!(rig.wakes.load(Ordering::SeqCst), 1);
        rig.bridge.send(Msg::Inspect);
        let heard = rig.told("\"inspect\"");
        assert!(
            heard.starts_with(r#"{"hello":{"appVersion":"1""#),
            "{heard}"
        );
        assert!(heard.contains(r#""install":"appimage""#), "{heard}");
    }

    #[test]
    fn every_call_gets_its_answer() {
        let missing = || "/no/such/file".to_owned();
        let rig = Rig::new(
            "calls",
            &says(&[
                call(
                    1,
                    &HostCall::FetchText {
                        url: "http://a".into(),
                        max_bytes: 9,
                    },
                ),
                call(
                    2,
                    &HostCall::FetchFile {
                        url: "ftp://a".into(),
                        dest: missing(),
                        max_bytes: 9,
                    },
                ),
                call(3, &HostCall::Redirect { url: "x".into() }),
                call(
                    4,
                    &HostCall::Verify {
                        path: missing(),
                        signature: "x".into(),
                    },
                ),
                call(
                    5,
                    &HostCall::InstallUpdate {
                        path: missing(),
                        install: "appimage".into(),
                    },
                ),
                call(6, &HostCall::Open { target: missing() }),
                call(7, &HostCall::Reveal { path: missing() }),
                call(
                    8,
                    &HostCall::Open {
                        target: "/bin/sh".into(),
                    },
                ),
                call(
                    9,
                    &HostCall::Reveal {
                        path: "/bin/sh".into(),
                    },
                ),
                call(10, &HostCall::Abort { fetch: 77 }),
            ]),
        );
        for id in 1..=9 {
            rig.told(&format!(r#"{{"host":{{"id":{id},"#));
        }
        let heard = rig.told("");
        for (id, words) in [
            (1, "secure addresses"),
            (4, "not signed"),
            (5, "not checked"),
            (6, "no longer there"),
            (7, "no longer there"),
            (8, r#""done""#),
            (9, r#""done""#),
        ] {
            let start = format!(r#"{{"host":{{"id":{id},"#);
            let answers: Vec<_> = heard
                .lines()
                .filter(|line| line.starts_with(&start))
                .collect();
            assert!(
                answers.len() == 1 && answers[0].contains(words),
                "{id}: {answers:?}"
            );
        }
        assert!(!heard.contains(r#""id":10,"#));
        assert_eq!(lock(&rig.shared().work).stops.len(), 0);
        wait("idle hands", || lock(&rig.shared().work).hands == 0);
    }

    #[test]
    fn too_many_requests_are_refused_in_words() {
        let rig = Rig::new("many", "cat > in");
        let round = rig.shared().round.load(Ordering::SeqCst);
        // Each takes a hand and holds it.
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}/", silent.local_addr().unwrap());
        for id in 0..500 {
            let call = HostCall::Redirect { url: url.clone() };
            rig.shared().take(Ticket { round, id }, call);
        }
        let work = lock(&rig.shared().work);
        assert_eq!((work.hands, work.waiting.len()), (MAX_HANDS, MAX_WAITING));
        drop(work);
        assert!(rig.told(r#""id":499,"#).contains("too busy"));
    }

    #[test]
    fn a_hand_that_does_not_start_leaves_its_job_to_the_others_or_answers() {
        let rig = Rig::new("hands", "cat > in");
        let round = rig.shared().round.load(Ordering::SeqCst);
        let mut work = lock(&rig.shared().work);
        work.hands = 2;
        for id in [1, 2] {
            let (ticket, cancel) = (Ticket { round, id }, Cancel::default());
            work.stops.insert(ticket, cancel.clone());
            work.waiting.push_back(Job {
                ticket,
                call: HostCall::Copy {
                    text: String::new(),
                },
                cancel,
            });
        }
        drop(work);
        rig.shared().lose_hand();
        assert_eq!(lock(&rig.shared().work).waiting.len(), 2);
        rig.shared().lose_hand();
        let work = lock(&rig.shared().work);
        assert_eq!(
            (work.hands, work.waiting.len(), work.stops.len()),
            (0, 0, 0)
        );
        drop(work);
        let heard = rig.told(r#""id":2,"#);
        assert_eq!(heard.matches("no room").count(), 2, "{heard}");
    }

    #[test]
    fn an_abort_ends_a_fetch() {
        // Takes the connection and never says a word.
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}/", server.local_addr().unwrap());
        let fetch = HostCall::FetchText { url, max_bytes: 9 };
        let script = format!(
            "echo '{}'\nwhile [ ! -e go ]; do sleep 0.05; done\necho '{}'\ncat > in",
            call(5, &fetch),
            call(6, &HostCall::Abort { fetch: 5 }),
        );
        let rig = Rig::new("abort", &script);
        let _held = server.accept().unwrap();
        let begin = Instant::now();
        fs::write(rig.dir.join("go"), "").unwrap();
        let heard = rig.told(r#"{"host":{"id":5,"#);
        assert!(heard.contains("Stopped."), "{heard}");
        assert!(begin.elapsed() < Duration::from_secs(5));
    }

    /// Its requests end with it, whether it was asked to go or not.
    #[test]
    fn a_core_that_is_gone_leaves_no_work() {
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}/", server.local_addr().unwrap());
        let fetch = call(5, &HostCall::Redirect { url });
        for (end, asked) in [
            ("cat > in", true),
            ("while [ ! -e go ]; do sleep 0.05; done", false),
        ] {
            let rig = Rig::new("gone", &format!("echo '{fetch}'\n{end}"));
            let _held = server.accept().unwrap();
            assert_eq!(lock(&rig.shared().work).hands, 1);
            let begin = Instant::now();
            if asked {
                rig.shared().leave();
            } else {
                fs::write(rig.dir.join("go"), "").unwrap();
            }
            wait("idle hands", || lock(&rig.shared().work).hands == 0);
            assert!(begin.elapsed() < Duration::from_secs(5));
        }
    }

    #[test]
    fn an_update_that_was_not_checked_is_never_installed() {
        let rig = Rig::new("install", "cat > in");
        let update = rig.dir.join("update");
        fs::write(&update, b"\x7fELF\x02\x01\x01\x00AI\x02").unwrap();
        fs::write(rig.dir.join("Unmuze.AppImage"), "old").unwrap();
        let ticket = Ticket {
            round: rig.shared().round.load(Ordering::SeqCst),
            id: 1,
        };
        let path = update.to_str().unwrap().to_owned();
        rig.shared().take(
            ticket,
            HostCall::InstallUpdate {
                path,
                install: "appimage".into(),
            },
        );
        assert!(rig.told("host").contains("not checked"));
        assert_eq!(fs::read(rig.dir.join("Unmuze.AppImage")).unwrap(), b"old");
    }

    #[test]
    fn a_dead_core_can_be_started_again_and_hears_nothing_old() {
        let dies = "if [ -e second ]; then cat > in; else : > second; echo oh no >&2; exit 7; fi";
        let rig = Rig::new("dies", dies);
        let Incoming::Died(Dead { message, detail }) = rig.hear(&mut Tx::default()) else {
            panic!("no death");
        };
        assert!(message.contains("stopped"), "{message}");
        assert_eq!(detail, "exit status: 7\noh no");
        let old = Ticket {
            round: rig.shared().round.load(Ordering::SeqCst),
            id: 1,
        };
        rig.shared().deliver(Item::Incoming(Incoming::Quit));
        rig.bridge.restart();
        rig.shared().answer(old, HostReply::Done);
        // What it said last, and its death heard late, are of no use either.
        rig.shared().died(old.round, String::new(), String::new());
        assert!(lock(&rig.shared().inbox).items.is_empty());
        // Nor does its last request start any work.
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("https://{}/", silent.local_addr().unwrap());
        rig.shared().take(old, HostCall::Redirect { url });
        assert_eq!(lock(&rig.shared().work).hands, 0);
        rig.shared().answer(
            Ticket {
                round: old.round + 1,
                id: 2,
            },
            HostReply::Done,
        );
        let heard = rig.told(r#""id":2"#);
        assert!(!heard.contains(r#""id":1"#), "{heard}");
    }

    #[test]
    fn a_missing_core_is_told_in_words() {
        let rig = Rig::new("missing", "exit 0");
        fs::remove_file(rig.dir.join("unmuze-core")).unwrap();
        rig.bridge.restart();
        let Incoming::Died(Dead { message, .. }) = rig.hear(&mut Tx::default()) else {
            panic!("no death");
        };
        assert!(
            message.contains("unmuze-core") && message.contains("Install"),
            "{message}"
        );
    }

    #[test]
    fn a_second_core_waits_until_the_first_is_gone() {
        let says = says(&[r#"{"ready":{"version":"9"}}"#.into()]);
        let first = Rig::new("one-core", &says);
        let ready = first.hear(&mut Tx::default());
        let second = Rig::over(first.dir.clone(), &says);
        second.bridge.restart();
        let Incoming::Died(Dead { message, .. }) = second.hear(&mut Tx::default()) else {
            panic!("two cores in one folder");
        };
        assert!(message.contains("Close it first"), "{message}");
        // The first may start its own again, and the folder is free when its window has closed.
        first.bridge.restart();
        assert_eq!(first.hear(&mut Tx::default()), ready);
        let Bridge { live, .. } = &first.bridge;
        first.shared().leave();
        drop(live.as_ref().unwrap().hold.take());
        // A program that another test is just starting has the lock as well, until it runs.
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            second.bridge.restart();
            let heard = second.hear(&mut Tx::default());
            if heard == ready || Instant::now() > end {
                break assert_eq!(heard, ready);
            }
        }
    }
}
