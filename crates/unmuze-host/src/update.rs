//! Puts a checked update in place.
//!
//! One rule for every kind: until the new version is there, whole, the old one stays and works.

#[cfg(unix)]
mod bundle;

use std::fs::{self, File, Permissions};
use std::io::{self, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::net::cannot_write;
use crate::sign::{Verified, changed};
use crate::system::Install;

/// What the app does next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    /// The new version is in place and runs from the next start.
    Restart,
    /// An installer runs. It needs this app gone, and starts the new version by itself.
    Leave,
}

type Result<T> = std::result::Result<T, String>;

/// Installs the update over this copy. The downloaded file is removed when it is no longer needed.
pub fn install(update: &Verified, over: &Install) -> Result<Next> {
    let from = update.path();
    let next = match over {
        Install::AppImage(target) => {
            check_start(from, "an AppImage", |start| {
                start.starts_with(b"\x7fELF") && start.get(8..10) == Some(b"AI")
            })?;
            replace_file(update, target)?;
            Next::Restart
        }
        Install::Deb => {
            check_start(from, "a deb package", |start| {
                start.starts_with(b"!<arch>\ndebian")
            })?;
            as_admin("pkexec", "update.deb", &APT_GET, update)?;
            Next::Restart
        }
        Install::Rpm => {
            check_start(from, "an rpm package", |start| {
                start.starts_with(b"\xed\xab\xee\xdb")
            })?;
            as_admin("pkexec", "update.rpm", &["rpm", "-U"], update)?;
            Next::Restart
        }
        Install::Nsis => {
            check_start(from, "an installer", |start| start.starts_with(b"MZ"))?;
            update.check_again(from)?;
            launch(&mut nsis(from))?;
            Next::Leave
        }
        Install::Msi => {
            check_start(from, "an installer", |start| {
                start.starts_with(b"\xd0\xcf\x11\xe0")
            })?;
            update.check_again(from)?;
            launch(&mut msi(from))?;
            Next::Leave
        }
        #[cfg(unix)]
        Install::App(app) => {
            check_start(from, "an app archive", |start| {
                start.starts_with(b"\x1f\x8b")
            })?;
            update.check_again(from)?;
            bundle::replace(update, app, bundle::exchange, "/usr/bin/osascript")?;
            Next::Restart
        }
        _ => {
            return Err("This copy cannot update itself. Get the new one from the website.".into());
        }
    };
    if next == Next::Restart {
        let _ = fs::remove_file(from);
    }
    Ok(next)
}

/// The signature says who made the file, the first bytes say whether it fits this copy.
fn check_start(path: &Path, what: &str, fits: impl Fn(&[u8]) -> bool) -> Result<()> {
    let mut start = Vec::new();
    File::open(path)
        .and_then(|file| file.take(32).read_to_end(&mut start))
        .map_err(|error| format!("The update could not be read: {error}."))?;
    if fits(&start) {
        Ok(())
    } else {
        Err(format!("The update is not {what}."))
    }
}

/// Copies the update beside `target` and moves it over in one step.
fn replace_file(update: &Verified, target: &Path) -> Result<()> {
    // A link stays a link; the file behind it is the app.
    let target = target
        .canonicalize()
        .map_err(|error| format!("Unmuze is no longer at {}: {error}.", target.display()))?;
    let failed = |error: io::Error| cannot_write(&error);
    let mode = fs::metadata(&target).map_err(failed)?.permissions();
    let new = beside(&target, "new")?;
    let done = (|| {
        fs::copy(update.path(), &new).map_err(failed)?;
        update.check_again(&new)?;
        fs::set_permissions(&new, runnable(&mode)).map_err(failed)?;
        File::open(&new)
            .and_then(|file| file.sync_all())
            .map_err(failed)?;
        fs::rename(&new, &target).map_err(failed)
    })();
    if done.is_err() {
        let _ = fs::remove_file(&new);
    }
    done
}

#[cfg(unix)]
fn runnable(mode: &Permissions) -> Permissions {
    use std::os::unix::fs::PermissionsExt;
    Permissions::from_mode(mode.mode() | 0o100)
}

#[cfg(not(unix))]
fn runnable(mode: &Permissions) -> Permissions {
    mode.clone()
}

/// `/x/.Unmuze.app.new-123` for `/x/Unmuze.app`: the same disk, so a rename is one step.
fn beside(path: &Path, word: &str) -> Result<PathBuf> {
    let name = path
        .file_name()
        .ok_or("Unmuze has no name on this disk.")?
        .to_string_lossy();
    Ok(path.with_file_name(format!(".{name}.{word}-{}", std::process::id())))
}

/// dpkg puts the new files in place before it looks at what they need, and on a system that is too
/// old for them nothing works after that. apt-get looks first, and gets what is missing. It waits
/// a minute for one that is at work already.
const APT_GET: [&str; 6] = [
    "apt-get",
    "install",
    "--yes",
    "--no-remove",
    "--no-install-recommends",
    "--option=DPkg::Lock::Timeout=60",
];

/// Runs as root: installs what comes in, if it is what was checked.
///
/// The person may take minutes to type the password, and until then the downloaded file is theirs
/// and that of every program they run. So root takes a copy and checks that one. The package
/// manager writes to a file, because a pipe would break when Unmuze is closed meanwhile.
const INSTALL_AS_ROOT: &str = r#"dir=$(mktemp -d) || exit 1
trap 'rm -rf "$dir"' EXIT
file=$dir/$1
cat > "$file" || exit 1
echo "$2  $file" | sha256sum -c > /dev/null 2>&1 || exit 99
shift 2
DEBIAN_FRONTEND=noninteractive "$@" "$file" 2> "$dir/said"
code=$?
tail -c 2000 "$dir/said" >&2
exit $code"#;

/// Runs a package manager as administrator. The system asks for the password, never Unmuze.
/// `name` has the ending that the manager knows its packages by.
fn as_admin(asker: &str, name: &str, manager: &[&str], update: &Verified) -> Result<()> {
    const BY_HAND: &str = "You can install the package from the website yourself.";
    let program = manager.first().copied().unwrap_or_default();
    let package = File::open(update.path())
        .map_err(|error| format!("The update could not be read: {error}."))?;
    let output = Command::new(asker)
        .args(["/bin/sh", "-c", INSTALL_AS_ROOT, "unmuze-update"])
        .args([name, &update.sha256])
        .args(manager)
        .stdin(package)
        .stdout(Stdio::null())
        .output();
    let output = output.map_err(|error| match error.kind() {
        ErrorKind::NotFound => {
            format!("This system has no way to ask for your password. {BY_HAND}")
        }
        _ => format!("{program} could not be started: {error}. {BY_HAND}"),
    })?;
    match output.status.code() {
        Some(0) => Ok(()),
        Some(99) => Err(changed()),
        // pkexec's own answers: the person closed the dialog, or there was none.
        Some(126) => Err("The update was not installed, because it was not allowed.".to_owned()),
        Some(127) => Err(format!("Your password could not be asked for. {BY_HAND}")),
        _ => {
            let said = String::from_utf8_lossy(&output.stderr);
            let said = said.lines().map(str::trim).rfind(|line| !line.is_empty());
            let said = said.unwrap_or("no reason given").chars().take(200);
            let said: String = said.collect();
            Err(format!(
                "{program} could not install the update: {said}. {BY_HAND}"
            ))
        }
    }
}

/// `/P` shows a progress bar and asks nothing, `/R` starts the app again. The updater of 0.5
/// sent the same.
fn nsis(installer: &Path) -> Command {
    let mut command = Command::new(installer);
    command.args(["/P", "/R", "/UPDATE"]);
    command
}

fn msi(package: &Path) -> Command {
    // By its full path, so that no other msiexec can answer.
    let root = std::env::var_os("SystemRoot").map_or_else(|| r"C:\Windows".into(), PathBuf::from);
    let mut command = Command::new(root.join("System32").join("msiexec.exe"));
    command
        .arg("/i")
        .arg(package)
        .args(["/passive", "/promptrestart", "AUTOLAUNCHAPP=True"]);
    command
}

/// Starts an installer that outlives this app.
fn launch(command: &mut Command) -> Result<()> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map(drop)
        .map_err(|error| format!("The installer could not be started: {error}."))
}

/// Starts the program at `exe` once this one has ended.
///
/// Needed after a package manager has replaced it: the file this process runs from is gone, so
/// the usual way of starting again does not find it.
#[cfg(unix)]
pub fn start_after_exit(exe: &Path) -> Result<()> {
    start_after(std::process::id(), exe)
}

#[cfg(unix)]
fn start_after(process: u32, exe: &Path) -> Result<()> {
    use std::os::unix::process::CommandExt;
    // Waits ten seconds at most, then starts anyway.
    const SCRIPT: &str = r#"i=0
while kill -0 "$1" 2>/dev/null && [ "$i" -lt 100 ]; do i=$((i + 1)); sleep 0.1; done
exec "$2""#;
    launch(
        Command::new("/bin/sh")
            .args(["-c", SCRIPT, "unmuze-restart"])
            .arg(process.to_string())
            .arg(exe)
            .current_dir("/")
            .process_group(0),
    )
}

#[cfg(test)]
mod tests;
