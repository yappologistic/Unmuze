//! The child process, with small scripts in the place of the core.
#![cfg_attr(unix, expect(clippy::unwrap_used, reason = "a test stops where it is"))]
#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use unmuze_link::protocol::{Event, Hello, Msg};
use unmuze_link::{Core, Output};

const SOON: Duration = Duration::from_secs(10);

struct Script {
    dir: PathBuf,
}

impl Script {
    fn new(name: &str, body: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("unmuze-core-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("text"),
            format!("#!/bin/sh\ncd '{}'\n{body}\n", dir.display()),
        )
        .unwrap();
        // Another process writes the program: a file this one had open for writing could still
        // be open in a child of another test, and then it does not start.
        let mut copy = Command::new("/bin/sh");
        copy.args(["-c", "cp text core && chmod 755 core"])
            .current_dir(&dir);
        assert!(copy.status().unwrap().success());
        Self { dir }
    }

    fn start(&self) -> (Core, Receiver<Output>) {
        let (tell, heard) = channel();
        let core = Core::start(&self.dir.join("core"), hello(), move |output| {
            let _ = tell.send(output);
        });
        (core.unwrap(), heard)
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.dir.join(name)).unwrap_or_default()
    }
}

impl Drop for Script {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn hello() -> Hello {
    Hello {
        app_version: "1".into(),
        data_dir: "/data".into(),
        download_dir: "/down".into(),
        os: "linux".into(),
        arch: "x86_64".into(),
        install: "dev".into(),
        utc_offset: -90,
    }
}

fn ready(version: &str) -> Output {
    Output::Event(Event::Ready {
        version: version.into(),
    })
}

fn alive(pid: &str) -> bool {
    let pid = pid.trim();
    assert_ne!(pid, "");
    let mut ask = Command::new("/bin/sh");
    ask.args(["-c", "kill -0 \"$1\" 2>/dev/null", "alive", pid])
        .status()
        .unwrap()
        .success()
}

const ONCE_READY: &str = r#"echo '{"ready":{"version":"1"}}'"#;

#[test]
fn messages_go_in_and_events_come_out_in_order() {
    let script = Script::new(
        "order",
        "n=0; while read -r line; do printf '%s\\n' \"$line\" >> in; n=$((n+1)); \
         echo \"{\\\"ready\\\":{\\\"version\\\":\\\"$n\\\"}}\"; done",
    );
    let (core, heard) = script.start();
    for _ in 0..200 {
        assert!(core.send(Msg::Inspect));
    }
    for n in 1..=201 {
        assert_eq!(heard.recv_timeout(SOON).unwrap(), ready(&n.to_string()));
    }
    drop(core);
    let lines = script.read("in");
    let lines: Vec<&str> = lines.lines().collect();
    assert!(lines[0].starts_with("{\"hello\":{\"appVersion\":\"1\"") && lines[0].contains("-90"));
    assert!(lines[1..201].iter().all(|line| *line == "\"inspect\""));
    assert_eq!(lines[201..], ["\"quit\""]);
    assert!(heard.try_recv().is_err(), "leaving on request is no death");
}

#[test]
fn a_death_comes_once_with_its_last_words() {
    let script = Script::new(
        "dies",
        &format!("{ONCE_READY}; echo 'panic: a' >&2; echo b >&2; exit 3"),
    );
    let (core, heard) = script.start();
    assert_eq!(heard.recv_timeout(SOON).unwrap(), ready("1"));
    let Output::Died(death) = heard.recv_timeout(SOON).unwrap() else {
        panic!("no death")
    };
    assert_eq!(death.status, "exit status: 3");
    assert_eq!(death.log, ["panic: a", "b"]);
    assert!(heard.recv_timeout(SOON).is_err());
    // Nothing breaks when the window has not noticed yet.
    for _ in 0..10_000 {
        core.send(Msg::Inspect);
    }
    assert!(!core.send(Msg::Inspect));
}

#[test]
fn a_core_that_closes_its_output_is_ended() {
    let script = Script::new("mute", "echo $$ > pid; exec >&-; exec sleep 100");
    let (_core, heard) = script.start();
    assert!(matches!(heard.recv_timeout(SOON).unwrap(), Output::Died(_)));
    assert!(!alive(&script.read("pid")));
}

#[test]
fn a_core_that_does_not_listen_blocks_nobody() {
    let script = Script::new(
        "deaf",
        &format!("echo $$ > pid; {ONCE_READY}; exec sleep 100"),
    );
    let (core, heard) = script.start();
    assert_eq!(heard.recv_timeout(SOON).unwrap(), ready("1"));
    let begin = Instant::now();
    let url = "x".repeat(1000);
    let taken = (0..20_000)
        .take_while(|_| core.send(Msg::SetUrl { url: url.clone() }))
        .count();
    assert!(
        taken < 10_000,
        "a bound must hold, but {taken} messages were kept"
    );
    assert!(begin.elapsed() < Duration::from_secs(2));
    assert!(alive(&script.read("pid")));
    drop(core);
    assert!(begin.elapsed() < SOON);
    assert!(!alive(&script.read("pid")));
    assert!(heard.try_recv().is_err());
}

#[test]
fn a_program_that_is_not_there_is_an_error() {
    let path = std::env::temp_dir().join("unmuze-no-such-core");
    let error = Core::start(&path, hello(), |_| ()).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}
