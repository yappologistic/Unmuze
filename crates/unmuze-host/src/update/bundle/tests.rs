//! The tar of the system is there on macOS and Linux, and both can swap, so all of it runs on both.

use super::*;
use crate::sign::tests::checked;
use crate::system::Install;
use crate::update::tests::Folder;
use crate::update::{Next, install};

fn bundle(folder: &Folder, at: &str, version: &str) -> PathBuf {
    folder.file(&format!("{at}/Contents/Info.plist"), version.as_bytes());
    folder.file(&format!("{at}/Contents/MacOS/unmuze"), version.as_bytes());
    folder.0.join(at)
}

fn pack(folder: &Folder, what: &[&str]) -> PathBuf {
    let archive = folder.0.join("update.tar.gz");
    let status = Command::new("/usr/bin/tar")
        .args(["-C", folder.0.join("made").to_str().unwrap(), "-czf"])
        .arg(&archive)
        .args(what)
        .status();
    assert!(status.unwrap().success());
    archive
}

fn version(app: &Path) -> String {
    fs::read_to_string(app.join("Contents/MacOS/unmuze")).unwrap()
}

/// What stands beside the app, the app included and hidden files too.
fn count(app: &Path) -> usize {
    fs::read_dir(app.parent().unwrap()).unwrap().count()
}

/// Runs the script it is given, without a password, after `first`.
fn asker(folder: &Folder, first: &str) -> String {
    let script =
        format!("{first}\nshift 2\nexec /bin/sh -c \"$1\" unmuze-update \"$2\" \"$3\" \"$4\"");
    let path = folder.program("asker", &script);
    path.to_str().unwrap().to_owned()
}

fn cannot(_: &Path, _: &Path) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

#[test]
fn a_bundle_is_swapped_whole() {
    let folder = Folder::new("swap");
    bundle(&folder, "made/Unmuze.app", "new");
    let archive = pack(&folder, &["Unmuze.app"]);
    let app = bundle(&folder, "Applications/Mine.app", "old");
    folder.file("Applications/Mine.app/Contents/Resources/left-over", b"");
    let next = install(&checked(&archive), &Install::App(app.clone())).unwrap();
    assert_eq!(next, Next::Restart);
    assert_eq!(version(&app), "new");
    assert!(!app.join("Contents/Resources").exists());
    assert_eq!(count(&app), 1);
    assert!(!archive.exists());
}

/// Someone who looks all the time never sees a moment without the app.
#[test]
fn there_is_an_app_at_every_moment() {
    let folder = Folder::new("always");
    let app = bundle(&folder, "Unmuze.app", "old");
    let new = bundle(&folder, "New.app", "new");
    std::thread::scope(|scope| {
        let swaps = scope.spawn(|| (0..2001).try_for_each(|_| exchange(&new, &app)));
        while !swaps.is_finished() {
            assert!(fs::metadata(&app).is_ok());
        }
        swaps.join().unwrap().unwrap();
    });
    assert_eq!((version(&app), version(&new)), ("new".into(), "old".into()));
}

#[test]
fn a_damaged_archive_changes_nothing() {
    let folder = Folder::new("damaged");
    let app = bundle(&folder, "Applications/Unmuze.app", "old");
    bundle(&folder, "made/Unmuze.app", "new");
    // By name it comes after the whole one.
    folder.file("made/Zero.app/x", b"");
    folder.file("made/plain/x", b"");
    let asker = asker(&folder, "");
    let check = |archive: &Path| {
        let update = checked(archive);
        let error = replace(&update, &app, exchange, "/no/such/asker").unwrap_err();
        assert!(error.contains("unpacked"), "{error}");
        let error = as_admin(&asker, &update, &app).unwrap_err();
        assert!(error.contains("not installed"), "{error}");
        assert_eq!((version(&app).as_str(), count(&app)), ("old", 1));
    };
    let cut = pack(&folder, &["Unmuze.app"]);
    let bytes = fs::read(&cut).unwrap();
    fs::write(&cut, bytes.get(..bytes.len() / 2).unwrap()).unwrap();
    check(&cut);
    check(&pack(&folder, &["Unmuze.app", "Zero.app"]));
    check(&pack(&folder, &["Zero.app"]));
    check(&pack(&folder, &["plain"]));
}

#[test]
fn an_administrator_does_it_where_this_person_or_the_disk_cannot() {
    let folder = Folder::new("root");
    bundle(&folder, "made/Unmuze.app", "new");
    let archive = pack(&folder, &["Unmuze.app"]);
    let app = bundle(&folder, "The person's \"apps\"/My $HOME.app", "old");
    let update = checked(&archive);

    let error = replace(&update, &app, cannot, "/no/such/asker").unwrap_err();
    assert!(error.contains("not installed"), "{error}");
    assert_eq!((version(&app).as_str(), count(&app)), ("old", 1));

    replace(&update, &app, cannot, &asker(&folder, "")).unwrap();
    assert_eq!((version(&app).as_str(), count(&app)), ("new", 1));
}

/// A folder where not even root makes another one.
#[cfg(target_os = "linux")]
#[test]
fn an_administrator_is_asked_where_nothing_can_be_unpacked() {
    let folder = Folder::new("sys");
    let update = checked(&folder.file("update", b"x"));
    let mark = folder.0.join("asked");
    let asker = folder.program("asker", &format!("touch '{}'", mark.display()));
    let app = Path::new("/sys/Unmuze.app");
    // In a container the whole of it may be read-only, which is another answer.
    if fs::create_dir(app).unwrap_err().kind() != ErrorKind::PermissionDenied {
        return;
    }
    replace(&update, app, exchange, asker.to_str().unwrap()).unwrap();
    assert!(mark.exists());
}

#[test]
fn an_archive_that_changes_while_the_password_is_typed_is_not_installed() {
    let folder = Folder::new("typed");
    bundle(&folder, "made/Unmuze.app", "new");
    let update = checked(&pack(&folder, &["Unmuze.app"]));
    let app = bundle(&folder, "Applications/Unmuze.app", "old");
    bundle(&folder, "made/Unmuze.app", "evil");
    let other = folder.0.join("other");
    fs::copy(update.path(), &other).unwrap();
    pack(&folder, &["Unmuze.app"]);
    let evil = folder.0.join("evil");
    fs::rename(update.path(), &evil).unwrap();
    fs::rename(&other, update.path()).unwrap();
    let change = format!("cp '{}' '{}'", evil.display(), update.path().display());
    replace(&update, &app, cannot, &asker(&folder, &change)).unwrap_err();
    assert_eq!((version(&app).as_str(), count(&app)), ("old", 1));
}

/// `mv` fails at the second and, if `back` is blocked too, at the third time.
#[test]
fn the_administrator_puts_the_old_one_back() {
    let folder = Folder::new("back");
    bundle(&folder, "made/Unmuze.app", "new");
    let update = checked(&pack(&folder, &["Unmuze.app"]));
    let moves = folder.0.join("moves");
    for (fails, kept) in [("2", true), ("[23]", false)] {
        let app = bundle(&folder, "Applications/Unmuze.app", "old");
        folder.file("moves", b"");
        folder.file("bin/none", b"");
        folder.program(
            "bin/mv",
            &format!(
                "echo >> '{0}'\ncase $(wc -l < '{0}' | tr -d ' ') in {fails}) exit 1;; esac\n\
                 exec /bin/mv \"$@\"",
                moves.display()
            ),
        );
        let path = format!(
            "PATH='{}':$PATH; export PATH",
            folder.0.join("bin").display()
        );
        as_admin(&asker(&folder, &path), &update, &app).unwrap_err();
        assert_eq!(app.exists(), kept);
        let left = fs::read_dir(folder.0.join("Applications")).unwrap().next();
        let left = left.unwrap().unwrap().path();
        // Whole in both cases, only not always under its name.
        assert_eq!(version(&if kept { left } else { left.join("old") }), "old");
    }
}
