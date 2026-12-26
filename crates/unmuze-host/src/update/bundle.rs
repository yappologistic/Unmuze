//! Puts a new version in the place of an app bundle, which is a folder.

use std::ffi::CString;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{Result, beside};
use crate::net::cannot_write;
use crate::sign::Verified;

/// Unpacks the update beside the app and swaps the two. Where this person may not do that, or the
/// disk cannot, `asker` runs [`SWAP_AS_ROOT`] as administrator.
pub(super) fn replace(
    update: &Verified,
    app: &Path,
    exchange: fn(&Path, &Path) -> io::Result<()>,
    asker: &str,
) -> Result<()> {
    let stage = beside(app, "new")?;
    match fs::create_dir(&stage) {
        Ok(()) => {}
        Err(error) if error.kind() == ErrorKind::PermissionDenied => {
            return as_admin(asker, update, app);
        }
        Err(error) => return Err(cannot_write(&error)),
    }
    let swapped = unpack(update.path(), &stage).map(|new| exchange(&new, app));
    // The old version is in there now, or else the new one.
    let _ = fs::remove_dir_all(&stage);
    swapped?.or_else(|_| as_admin(asker, update, app))
}

/// Unpacks with the tar every Mac has, and gives back the one bundle inside.
fn unpack(archive: &Path, into: &Path) -> Result<PathBuf> {
    let damaged = || "The update could not be unpacked.".to_owned();
    let status = Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(into)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if !status.is_ok_and(|status| status.success()) {
        return Err(damaged());
    }
    let mut found = fs::read_dir(into)
        .map_err(|_| damaged())?
        .flatten()
        .map(|entry| entry.path());
    match (found.next(), found.next()) {
        (Some(app), None)
            if app.extension().is_some_and(|ending| ending == "app")
                && app.join("Contents/Info.plist").is_file()
                && app.join("Contents/MacOS").is_dir() =>
        {
            sync(&app).map_err(|error| cannot_write(&error))?;
            Ok(app)
        }
        _ => Err(damaged()),
    }
}

/// Waits until everything in `folder` is on the disk. The old version goes away right after.
fn sync(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            sync(&entry.path())?;
        } else if kind.is_file() {
            File::open(entry.path())?.sync_all()?;
        }
    }
    File::open(folder)?.sync_all()
}

/// Swaps two folders on one disk in one step. With two renames there would be a moment without an
/// app, and a power cut in it would leave none.
#[expect(
    unsafe_code,
    reason = "the standard library has no call that swaps two folders"
)]
pub(super) fn exchange(new: &Path, old: &Path) -> io::Result<()> {
    let new = CString::new(new.as_os_str().as_bytes())?;
    let old = CString::new(old.as_os_str().as_bytes())?;
    // SAFETY: both are texts that end with a zero and live until the call returns.
    #[cfg(target_os = "macos")]
    let code = unsafe { libc::renamex_np(new.as_ptr(), old.as_ptr(), libc::RENAME_SWAP) };
    // SAFETY: the same.
    #[cfg(not(target_os = "macos"))]
    let code = unsafe {
        let here = libc::AT_FDCWD;
        libc::renameat2(
            here,
            new.as_ptr(),
            here,
            old.as_ptr(),
            libc::RENAME_EXCHANGE,
        )
    };
    if code == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Runs as root: the app, the downloaded archive and its sha256 come in.
///
/// Root takes a copy and checks that one, because the archive can change while the password is
/// typed. When the way back is blocked too, the old version stays where it is.
const SWAP_AS_ROOT: &str = r#"stage=$(mktemp -d "${1%/*}/.unmuze-update.XXXXXX") || exit 1
trap 'rm -rf "$stage"' EXIT
cp "$2" "$stage/update" || exit 1
echo "$3  $stage/update" | shasum -a 256 -c > /dev/null 2>&1 || exit 1
mkdir "$stage/new" && tar -xozf "$stage/update" -C "$stage/new" || exit 1
set -- "$1" "$stage"/new/*.app
[ "$#" = 2 ] && [ -d "$2/Contents/MacOS" ] || exit 1
sync
mv "$1" "$stage/old" || exit 1
mv "$2" "$1" && exit 0
mv "$stage/old" "$1" || trap - EXIT
exit 1"#;

/// macOS asks for the password, never Unmuze.
const ASK: &str = r#"on run argv
set theScript to quoted form of item 1 of argv
set theApp to quoted form of item 2 of argv
set theArchive to quoted form of item 3 of argv
set theSum to quoted form of item 4 of argv
do shell script "/bin/sh -c " & theScript & " unmuze-update " & theApp & " " & theArchive & " " & theSum with administrator privileges
end run"#;

fn as_admin(asker: &str, update: &Verified, app: &Path) -> Result<()> {
    let output = Command::new(asker)
        .args(["-e", ASK, SWAP_AS_ROOT])
        .args([app, update.path()])
        .arg(&update.sha256)
        .stdin(Stdio::null())
        .output();
    if output.is_ok_and(|output| output.status.success()) {
        Ok(())
    } else {
        Err("The update was not installed, because Unmuze may not change this folder.".to_owned())
    }
}

#[cfg(test)]
mod tests;
