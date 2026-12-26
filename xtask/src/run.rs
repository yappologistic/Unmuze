//! Running other programs, and files with errors that name them.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write as _};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use crate::Result;

/// A program in the repository's root, or in `dir`.
pub(crate) fn cmd(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(dir);
    command
}

/// Runs a program and fails with its name when it does.
pub(crate) fn run(command: &mut Command) -> Result {
    let ended = command.status();
    judge(command, ended, |status| *status).map(drop)
}

/// Runs a program and keeps what it prints. Its errors still go to the terminal.
pub(crate) fn output(command: &mut Command) -> Result<String> {
    let ended = command.stderr(Stdio::inherit()).output();
    let out = judge(command, ended, |out| out.status)?;
    String::from_utf8(out.stdout).map_err(|_| format!("{}: its output is not text", shown(command)))
}

/// Runs a program and gives it something to read. Whether that fits, its status tells.
pub(crate) fn feed(command: &mut Command, input: &str) -> Result {
    let ended = command.stdin(Stdio::piped()).spawn().and_then(|mut child| {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input.as_bytes());
        }
        child.wait()
    });
    judge(command, ended, |status| *status).map(drop)
}

/// Runs a program next to others: what it prints comes out in one piece, when it is over.
pub(crate) fn quietly(command: &mut Command) -> Result {
    let ended = command.output();
    if let Ok(out) = &ended {
        eprint!(
            "--- {}\n{}{}",
            shown(command),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    judge(command, ended, |out| out.status).map(drop)
}

/// What a program left behind, or an error with its name.
fn judge<T>(
    command: &Command,
    ended: io::Result<T>,
    status: impl Fn(&T) -> ExitStatus,
) -> Result<T> {
    let name = shown(command);
    let left = ended.map_err(|error| format!("cannot start {name}: {error}"))?;
    match status(&left) {
        good if good.success() => Ok(left),
        bad => Err(format!("{name}: {bad}")),
    }
}

/// The program and its first words, enough to find it again. Never the environment.
fn shown(command: &Command) -> String {
    let words = [command.get_program()].into_iter();
    let words = words.chain(command.get_args().take(3));
    let words: Vec<_> = words.map(OsStr::to_string_lossy).collect();
    words.join(" ")
}

pub(crate) fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

pub(crate) fn write(path: &Path, text: impl AsRef<[u8]>) -> Result {
    if let Some(dir) = path.parent() {
        make_dir(dir)?;
    }
    fs::write(path, text).map_err(|error| format!("{}: {error}", path.display()))
}

pub(crate) fn make_dir(dir: &Path) -> Result {
    fs::create_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))
}

/// An empty folder, whatever was there before.
pub(crate) fn fresh_dir(dir: &Path) -> Result {
    if dir.exists() {
        fs::remove_dir_all(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    }
    make_dir(dir)
}

/// Copies a file and sets its rights, so a package never carries those of the build machine.
pub(crate) fn install(from: &Path, to: &Path, mode: u32) -> Result {
    if let Some(dir) = to.parent() {
        make_dir(dir)?;
    }
    fs::copy(from, to).map_err(|error| format!("{}: {error}", from.display()))?;
    set_mode(to, mode)
}

#[cfg(unix)]
pub(crate) fn set_mode(path: &Path, mode: u32) -> Result {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|error| format!("{}: {error}", path.display()))
}

/// Windows has no such rights; its packages do not carry any.
#[cfg(not(unix))]
pub(crate) fn set_mode(_: &Path, _: u32) -> Result {
    Ok(())
}

/// A folder for one test, gone when the test is over.
#[cfg(test)]
pub(crate) struct Folder(pub(crate) std::path::PathBuf);

#[cfg(test)]
impl Folder {
    pub(crate) fn new(name: &str) -> Self {
        let own = format!("unmuze-xtask-{}-{name}", std::process::id());
        let folder = Self(std::env::temp_dir().join(own));
        fresh_dir(&folder.0).unwrap();
        folder
    }
}

#[cfg(test)]
impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_fails_is_an_error_with_its_name() {
        let root = crate::root();
        for fails in [run, quietly, |command: &mut Command| {
            output(command).map(drop)
        }] {
            let wrong = fails(cmd("rustc", &root).arg("--no-such-flag"));
            assert!(wrong.unwrap_err().starts_with("rustc --no-such-flag: "));
            assert_eq!(fails(cmd("rustc", &root).arg("--version")), Ok(()));
            let absent = fails(&mut cmd("no-such-program", &root));
            assert!(
                absent
                    .unwrap_err()
                    .starts_with("cannot start no-such-program: ")
            );
        }
    }
}
