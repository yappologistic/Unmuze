//! The core as a child process: messages in, events out, and what is left when it dies.

use std::collections::VecDeque;
use std::ffi::OsStr;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

use crate::protocol::{Event, Hello, Msg};

/// Longer than any section the core sends; a playlist of ten thousand items is about 4 MB.
const MAX_LINE: usize = 16 * 1024 * 1024;
/// Messages that may wait for the core to read them. A person cannot get near this.
const MAX_WAITING: usize = 4096;
/// What is kept of the core's stderr.
const MAX_LOG_LINES: usize = 20;
const MAX_LOG_LINE: usize = 400;
/// How long the core may take to stop its own children.
const PATIENCE: Duration = Duration::from_secs(3);

/// What the reader hears from the core.
#[expect(
    clippy::large_enum_variant,
    reason = "moved once, and nearly always the large one"
)]
#[derive(Clone, Debug, PartialEq)]
pub enum Output {
    Event(Event),
    /// The core is gone and nobody asked it to leave. Nothing comes after this.
    Died(Death),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Death {
    /// "exit status: 1", in the words of the system.
    pub status: String,
    /// The last lines it wrote to stderr, oldest first.
    pub log: Vec<String>,
}

/// A running core. Dropping it asks the core to quit, waits a moment and then ends it.
#[derive(Debug)]
pub struct Core {
    messages: Option<SyncSender<Msg>>,
    child: Arc<Mutex<Child>>,
    /// Set when the core was asked to go: nothing is delivered from then on.
    leaving: Arc<AtomicBool>,
    /// Closes when the core has ended and has been waited for.
    ended: Receiver<()>,
}

impl Core {
    /// Starts the program at `path` and says hello. `sink` runs on a reader thread, for every
    /// event in order and at the end once with [`Output::Died`].
    pub fn start(
        path: &Path,
        hello: Hello,
        sink: impl FnMut(Output) + Send + 'static,
    ) -> io::Result<Self> {
        let mut command = Command::new(path);
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        no_console(&mut command);
        let mut child = command.spawn()?;
        let missing = || io::Error::other("the core has no pipes");
        let stdin = child.stdin.take().ok_or_else(missing)?;
        let stdout = child.stdout.take().ok_or_else(missing)?;
        let stderr = child.stderr.take().ok_or_else(missing)?;

        let child = Arc::new(Mutex::new(child));
        let leaving = Arc::new(AtomicBool::new(false));
        let (messages, waiting) = mpsc::sync_channel(MAX_WAITING);
        let (end, ended) = mpsc::channel();
        // The channel is new and empty, so this cannot fail or block.
        let _ = messages.try_send(Msg::Hello(hello));

        let started = (|| {
            spawn("core-in", move || write_messages(stdin, &waiting))?;
            let log = spawn("core-log", move || last_lines(BufReader::new(stderr)))?;
            let reader = Reader {
                child: Arc::clone(&child),
                leaving: Arc::clone(&leaving),
                sink,
            };
            spawn("core-out", move || {
                reader.run(BufReader::with_capacity(64 * 1024, stdout), log);
                drop(end);
            })
        })();
        if let Err(error) = started {
            let mut child = child.lock().unwrap_or_else(PoisonError::into_inner);
            let _ = child.kill();
            let _ = child.wait();
            return Err(error);
        }
        Ok(Self {
            messages: Some(messages),
            child,
            leaving,
            ended,
        })
    }

    /// Hands a message over and returns at once. False when the core is gone or has stopped
    /// reading; the message is lost then.
    pub fn send(&self, message: Msg) -> bool {
        self.messages
            .as_ref()
            .is_some_and(|messages| messages.try_send(message).is_ok())
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        self.leaving.store(true, Ordering::SeqCst);
        if let Some(messages) = self.messages.take() {
            let _ = messages.try_send(Msg::Quit);
            // Closing the channel closes stdin, which means the same to the core.
        }
        // The sender lives in the reader thread and is dropped there, so any answer is the end.
        if self.ended.recv_timeout(PATIENCE) == Err(mpsc::RecvTimeoutError::Timeout) {
            let _ = self
                .child
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .kill();
            let _ = self.ended.recv_timeout(PATIENCE);
        }
    }
}

struct Reader<F> {
    child: Arc<Mutex<Child>>,
    leaving: Arc<AtomicBool>,
    sink: F,
}

impl<F: FnMut(Output)> Reader<F> {
    fn run(mut self, stdout: impl BufRead, log: thread::JoinHandle<Vec<String>>) {
        read_events(stdout, |event| {
            if !self.leaving.load(Ordering::SeqCst) {
                (self.sink)(Output::Event(event));
            }
        });
        // Output is closed: the core has ended, or is of no use any more.
        let status = self.reap();
        if !self.leaving.load(Ordering::SeqCst) {
            // A grandchild may hold stderr open, so only a finished log is waited for.
            let log = finished(log);
            (self.sink)(Output::Died(Death { status, log }));
        }
    }

    fn reap(&self) -> String {
        for _ in 0..50 {
            let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
            match child.try_wait() {
                Ok(Some(status)) => return status.to_string(),
                Ok(None) => drop(child),
                Err(error) => return error.to_string(),
            }
            thread::sleep(Duration::from_millis(20));
        }
        let mut child = self.child.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = child.kill();
        child
            .wait()
            .map_or_else(|error| error.to_string(), |status| status.to_string())
    }
}

/// The log, if the thread that reads it ends within half a second.
fn finished(log: thread::JoinHandle<Vec<String>>) -> Vec<String> {
    for _ in 0..25 {
        if log.is_finished() {
            return log.join().unwrap_or_default();
        }
        thread::sleep(Duration::from_millis(20));
    }
    Vec::new()
}

fn write_messages(mut stdin: ChildStdin, waiting: &Receiver<Msg>) {
    let mut line = Vec::new();
    while let Ok(message) = waiting.recv() {
        line.clear();
        if serde_json::to_writer(&mut line, &message).is_err() {
            continue;
        }
        line.push(b'\n');
        if stdin.write_all(&line).and_then(|()| stdin.flush()).is_err() {
            return;
        }
    }
}

/// Calls `each` for every line that is an event. A line that is not one, or is too long, is
/// skipped and never becomes another event.
fn read_events(mut input: impl BufRead, mut each: impl FnMut(Event)) {
    let mut line = Vec::new();
    loop {
        match read_line(&mut input, &mut line, MAX_LINE) {
            Ok(Line::Whole) => match serde_json::from_slice(&line) {
                Ok(event) => each(event),
                Err(error) => eprintln!("unmuze: skipped a line from the core: {error}"),
            },
            Ok(Line::Long) => eprintln!("unmuze: skipped a line from the core: too long"),
            Ok(Line::End) | Err(_) => return,
        }
        // One long section must not keep its memory for good.
        line.shrink_to(256 * 1024);
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Line {
    Whole,
    /// Cut at the limit; the rest was read and thrown away.
    Long,
    End,
}

/// The next line without its newline. Text after the last newline is a line that broke off.
fn read_line(input: &mut impl BufRead, line: &mut Vec<u8>, limit: usize) -> io::Result<Line> {
    line.clear();
    let mut long = false;
    loop {
        let chunk = match input.fill_buf() {
            Ok(chunk) => chunk,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if chunk.is_empty() {
            return Ok(Line::End);
        }
        let end = chunk.iter().position(|byte| *byte == b'\n');
        let part = end.and_then(|end| chunk.get(..end)).unwrap_or(chunk);
        let room = limit.saturating_sub(line.len());
        long |= part.len() > room;
        line.extend_from_slice(part.get(..room).unwrap_or(part));
        let used = end.map_or(chunk.len(), |end| end + 1);
        input.consume(used);
        if end.is_some() {
            return Ok(if long { Line::Long } else { Line::Whole });
        }
    }
}

/// Reads to the end and keeps the last lines.
fn last_lines(mut input: impl BufRead) -> Vec<String> {
    let mut kept = VecDeque::with_capacity(MAX_LOG_LINES);
    let mut line = Vec::new();
    while let Ok(got) = read_line(&mut input, &mut line, MAX_LOG_LINE) {
        let text = String::from_utf8_lossy(&line).trim().to_owned();
        if !text.is_empty() {
            if kept.len() == MAX_LOG_LINES {
                kept.pop_front();
            }
            kept.push_back(text);
        }
        if got == Line::End {
            break;
        }
    }
    kept.into()
}

fn spawn<T: Send + 'static>(
    name: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> io::Result<thread::JoinHandle<T>> {
    thread::Builder::new()
        .name(name.to_owned())
        .stack_size(512 * 1024)
        .spawn(work)
}

#[cfg(windows)]
fn no_console(command: &mut Command) {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    command.creation_flags(CREATE_NO_WINDOW);
}

#[cfg(not(windows))]
fn no_console(_: &mut Command) {}

/// `unmuze-core`, with the ending programs have here.
pub fn core_name() -> &'static str {
    if cfg!(windows) {
        "unmuze-core.exe"
    } else {
        "unmuze-core"
    }
}

/// The core that belongs to the program at `exe`: beside it, once links are followed, because
/// `/usr/bin/unmuze` is a link into `/usr/lib/unmuze`. Never looked for in `PATH`.
pub fn find_core(exe: &Path) -> Option<PathBuf> {
    let real = exe.canonicalize().unwrap_or_else(|_| exe.to_owned());
    let core = real.with_file_name(OsStr::new(core_name()));
    core.is_file().then_some(core)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};

    fn events(input: &[u8]) -> Vec<Event> {
        let mut got = Vec::new();
        read_events(Cursor::new(input), |event| got.push(event));
        got
    }

    fn ready(version: &str) -> Event {
        Event::Ready {
            version: version.into(),
        }
    }

    #[test]
    fn damaged_lines_are_skipped_and_the_next_one_counts() {
        let input = b"{\"ready\":{\"version\":\"1\"}}\n\nnonsense\n{\"ready\":{}}\n{\"later\":1}\n\xff\xfe\n{\"ready\":{\"version\":\"2\"}}\r\n{\"ready\":{\"version\":\"cut";
        assert_eq!(events(input), [ready("1"), ready("2")]);
    }

    /// A signal breaks off every other read.
    struct Interrupted<R>(R, bool);

    impl<R: Read> Read for Interrupted<R> {
        fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
            self.1 = !self.1;
            if self.1 {
                Err(io::ErrorKind::Interrupted.into())
            } else {
                self.0.read(to)
            }
        }
    }

    /// However the lines arrive, in whatever parts, the same comes out.
    #[test]
    fn lines_do_not_depend_on_how_they_arrive() {
        let mut seed = 0x9e37_79b9_u64;
        let mut pick = |below: u32| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            usize::try_from(seed % u64::from(below)).unwrap()
        };
        for _ in 0..2000 {
            let text: Vec<u8> = (0..pick(60)).map(|_| b"\nab"[pick(3)]).collect();
            let limit = 1 + pick(8);
            let input = Interrupted(Cursor::new(&text), false);
            let mut input = BufReader::with_capacity(1 + pick(9), input);
            let mut line = Vec::new();
            let mut lines: Vec<_> = text.split(|byte| *byte == b'\n').collect();
            // What no newline ends is a line that broke off.
            lines.pop();
            for whole in lines {
                let got = read_line(&mut input, &mut line, limit).unwrap();
                let cut = whole.len() > limit;
                assert_eq!(got, if cut { Line::Long } else { Line::Whole });
                assert_eq!(line, &whole[..whole.len().min(limit)]);
            }
            assert_eq!(read_line(&mut input, &mut line, limit).unwrap(), Line::End);
        }
    }

    #[test]
    fn a_section_of_a_long_playlist_fits() {
        let long = "x".repeat(4_000_000);
        let input = format!("{{\"ready\":{{\"version\":\"{long}\"}}}}\n");
        assert_eq!(events(input.as_bytes()), [ready(&long)]);
    }

    #[test]
    fn a_long_line_is_dropped_whole() {
        let mut line = Vec::new();
        let mut input = BufReader::with_capacity(3, Cursor::new(b"123456789\nabcd\nab\n"));
        assert_eq!(read_line(&mut input, &mut line, 4).unwrap(), Line::Long);
        assert_eq!(line, b"1234");
        assert_eq!(read_line(&mut input, &mut line, 4).unwrap(), Line::Whole);
        assert_eq!(line, b"abcd");
        assert_eq!(read_line(&mut input, &mut line, 4).unwrap(), Line::Whole);
        assert_eq!(line, b"ab");
        assert_eq!(read_line(&mut input, &mut line, 4).unwrap(), Line::End);
    }

    #[test]
    fn the_log_keeps_the_last_lines_and_cuts_long_ones() {
        use std::fmt::Write;
        let mut text = String::new();
        for n in 0..100 {
            writeln!(text, "line {n}").unwrap();
        }
        text.push_str(&"x".repeat(10_000));
        text.push('\n');
        text.push_str("last words");
        let log = last_lines(Cursor::new(text));
        assert_eq!(log.len(), MAX_LOG_LINES);
        assert_eq!(log[0], "line 82");
        assert_eq!(log[18], "x".repeat(MAX_LOG_LINE));
        assert_eq!(log[19], "last words");
    }

    #[cfg(unix)]
    #[test]
    fn the_core_is_found_through_a_link() {
        let dir = std::env::temp_dir().join(format!("unmuze-find-{}", std::process::id()));
        let lib = dir.join("lib");
        std::fs::create_dir_all(&lib).unwrap();
        std::fs::write(lib.join("unmuze"), "").unwrap();
        std::os::unix::fs::symlink(lib.join("unmuze"), dir.join("unmuze")).unwrap();
        assert_eq!(find_core(&dir.join("unmuze")), None);
        std::fs::write(lib.join("unmuze-core"), "").unwrap();
        let found = find_core(&dir.join("unmuze"));
        assert_eq!(found, Some(lib.canonicalize().unwrap().join("unmuze-core")));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
