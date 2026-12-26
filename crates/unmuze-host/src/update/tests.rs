use super::*;
use crate::sign::tests::checked;

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("unmuze-up-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, bytes).unwrap();
        path
    }

    /// Another process writes the program: a file this one had open for writing could still be
    /// open in a child of another test, and then it does not start.
    #[cfg(unix)]
    fn program(&self, name: &str, script: &str) -> PathBuf {
        let text = self.file("text", format!("#!/bin/sh\n{script}\n").as_bytes());
        let path = self.0.join(name);
        let mut copy = Command::new("/bin/sh");
        copy.args(["-c", "cp \"$1\" \"$2\" && chmod 755 \"$2\"", "copy"])
            .args([&text, &path]);
        assert!(copy.status().unwrap().success());
        path
    }

    fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn args(command: &Command) -> Vec<&str> {
    command
        .get_args()
        .map(|arg| arg.to_str().unwrap())
        .collect()
}

const APPIMAGE: &[u8] = b"\x7fELF\x02\x01\x01\x00AI\x02 the new version";

#[cfg(unix)]
#[test]
fn an_appimage_is_replaced_in_place_with_its_mode() {
    use std::os::unix::fs::PermissionsExt;
    let folder = Folder::new("appimage");
    let new = folder.file("cache/new", APPIMAGE);
    let app = folder.file("My Unmuze_0.5.3.AppImage", b"old");
    fs::set_permissions(&app, Permissions::from_mode(0o755)).unwrap();
    let link = folder.0.join("link");
    std::os::unix::fs::symlink(&app, &link).unwrap();

    let next = install(&checked(&new), &Install::AppImage(link.clone())).unwrap();
    assert_eq!(next, Next::Restart);
    assert_eq!(fs::read(&app).unwrap(), APPIMAGE);
    assert_eq!(
        fs::metadata(&app).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert!(link.is_symlink());
    assert!(!new.exists());
    assert_eq!(
        folder.names(),
        ["My Unmuze_0.5.3.AppImage", "cache", "link"]
    );
}

#[test]
fn a_file_that_changed_or_does_not_fit_leaves_the_old_app() {
    let folder = Folder::new("refused");
    let app = folder.file("app", b"old");
    let new = folder.file("new", APPIMAGE);
    let verified = checked(&new);
    fs::write(&new, b"\x7fELF\x02\x01\x01\x00AI\x02 the neW version").unwrap();
    let error = install(&verified, &Install::AppImage(app.clone())).unwrap_err();
    assert!(error.contains("changed"), "{error}");

    let new = folder.file("new", b"!<arch>\ndebian-binary");
    for kind in [
        Install::AppImage(app.clone()),
        Install::Rpm,
        Install::Nsis,
        Install::Msi,
        Install::App(app.clone()),
        Install::Portable,
        Install::Dev,
    ] {
        install(&checked(&new), &kind).unwrap_err();
    }
    assert_eq!(fs::read(&app).unwrap(), b"old");
    assert_eq!(folder.names(), ["app", "new"]);

    let new = folder.file("new", APPIMAGE);
    let gone = Install::AppImage(folder.0.join("gone"));
    let error = install(&checked(&new), &gone).unwrap_err();
    assert!(error.contains("no longer at"), "{error}");
    assert_eq!(folder.names(), ["app", "new"]);
}

#[test]
fn installers_get_the_words_the_old_updater_used() {
    let setup = Path::new("/a b/setup.exe");
    let command = nsis(setup);
    assert_eq!(command.get_program(), setup);
    assert_eq!(args(&command), ["/P", "/R", "/UPDATE"]);
    let command = msi(Path::new("/a b/Unmuze.msi"));
    let program = Path::new(command.get_program());
    assert!(program.is_absolute() || cfg!(not(windows)));
    assert!(program.ends_with("System32/msiexec.exe"));
    assert_eq!(
        args(&command),
        [
            "/i",
            "/a b/Unmuze.msi",
            "/passive",
            "/promptrestart",
            "AUTOLAUNCHAPP=True"
        ]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn package_managers_run_as_administrator_and_explain_themselves() {
    let folder = Folder::new("admin");
    let package = checked(&folder.file("a b.deb", b"the package"));
    let seen = folder.0.join("seen");
    let manager = |script: &str| {
        let script = format!(
            "printf '%s ' \"$1\" \"${{2##*/}}\" > '{0}'; cat \"$2\" >> '{0}'\n{script}",
            seen.display()
        );
        folder.program("manager", &script).display().to_string()
    };
    let asks = |script: &str| folder.program("asker", script).display().to_string();
    let grants = asks("exec \"$@\"");
    as_admin(&grants, "x.deb", &[&manager(""), "-i"], &package).unwrap();
    assert_eq!(fs::read_to_string(&seen).unwrap(), "-i x.deb the package");

    let by_hand = "from the website yourself.";
    let broken = manager("echo first >&2; echo 'dpkg: broken' >&2; echo >&2; exit 1");
    let error = as_admin(&grants, "x.deb", &[&broken], &package).unwrap_err();
    assert!(
        error.contains("dpkg: broken. ") && error.ends_with(by_hand),
        "{error}"
    );
    let error = as_admin(&asks("exit 126"), "x.deb", &APT_GET, &package).unwrap_err();
    assert!(
        error.contains("not allowed") && !error.contains(by_hand),
        "{error}"
    );
    let error = as_admin(&asks("exit 127"), "x.deb", &APT_GET, &package).unwrap_err();
    assert!(
        error.contains("could not be asked for. ") && error.ends_with(by_hand),
        "{error}"
    );
    let error = as_admin("/no/such/asker", "x.deb", &APT_GET, &package).unwrap_err();
    assert!(
        error.contains("has no way") && error.ends_with(by_hand),
        "{error}"
    );
}

/// The real apt-get, with a system of its own in a folder. dpkg would put the new files in place
/// first and find out then that the system is too old for them.
#[cfg(target_os = "linux")]
#[test]
fn a_package_that_needs_a_newer_system_leaves_the_old_one() {
    if !Path::new("/usr/bin/apt-get").exists() {
        return;
    }
    let folder = Folder::new("apt");
    let root = folder.0.join("root");
    let installed = "Package: unmuze\nStatus: install ok installed\nVersion: 1\n\
        Architecture: all\nMaintainer: a <a@b>\nDescription: a\n";
    folder.file("root/var/lib/dpkg/status", installed.as_bytes());
    folder.file("root/var/lib/dpkg/updates/none", b"");
    fs::remove_file(root.join("var/lib/dpkg/updates/none")).unwrap();
    folder.file("root/var/lib/dpkg/info/unmuze.list", b"/.\n/app\n");
    folder.file("root/var/lib/apt/lists/partial/none", b"");
    folder.file("root/var/cache/apt/archives/partial/none", b"");
    folder.file("root/var/log/apt/none", b"");
    folder.file("root/etc/apt/sources.list", b"");
    let app = folder.file("root/app", b"old");
    let settings = format!(
        "Dir \"{0}\";\nDir::State::status \"{0}/var/lib/dpkg/status\";\n\
         DPkg::Options {{ \"--root={0}\"; \"--force-not-root\"; }};\n",
        root.display()
    );
    let settings = folder.file("apt.conf", settings.as_bytes());
    let grants = format!("APT_CONFIG='{}' exec \"$@\"", settings.display());
    let grants = folder.program("asker", &grants);

    folder.file("made/app", b"new");
    let package = folder.0.join("new.deb");
    let update = |needs: &str| {
        let control = format!(
            "Package: unmuze\nVersion: 2\nArchitecture: all\nMaintainer: a <a@b>\n\
             Description: a\n{needs}"
        );
        folder.file("made/DEBIAN/control", control.as_bytes());
        let built = Command::new("dpkg-deb")
            .args(["--root-owner-group", "-b"])
            .args([&folder.0.join("made"), &package])
            .output();
        assert!(built.unwrap().status.success());
        let asker = grants.to_str().unwrap();
        as_admin(asker, "update.deb", &APT_GET, &checked(&package))
    };
    let error = update("Depends: libc6 (>= 99)\n").unwrap_err();
    assert!(
        error.contains("could not install the update: E: Unable to correct problems"),
        "{error}"
    );
    assert_eq!(fs::read(&app).unwrap(), b"old");
    update("").unwrap();
    assert_eq!(fs::read(&app).unwrap(), b"new");
}

/// Another program of the same person changes the package while the password is typed.
#[cfg(target_os = "linux")]
#[test]
fn what_changes_while_the_password_is_typed_is_not_installed() {
    let folder = Folder::new("race");
    let path = folder.file("update.deb", b"the package");
    let package = checked(&path);
    let seen = folder.0.join("seen");
    let manager = folder.program("manager", &format!("cat \"$2\" > '{}'", seen.display()));
    let run = |attack: &str| {
        let asker = folder.program(
            "asker",
            &format!("cd '{}'\n{attack}\nexec \"$@\"", folder.0.display()),
        );
        as_admin(
            asker.to_str().unwrap(),
            "x.deb",
            &[manager.to_str().unwrap(), "-i"],
            &package,
        )
    };
    // Another file under the name: the one that was checked is still the one that is read.
    run("echo evil > other; mv other update.deb").unwrap();
    assert_eq!(fs::read(&seen).unwrap(), b"the package");
    fs::remove_file(&seen).unwrap();
    fs::write(&path, b"the package").unwrap();
    let error = run("echo evil > update.deb").unwrap_err();
    assert!(error.contains("changed"), "{error}");
    assert!(!seen.exists());
}

/// The tar of the system is there on macOS and Linux, so the swap is tested on both.
#[cfg(unix)]
mod bundles {
    use super::*;
    use std::cell::Cell;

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
        assert_eq!(
            fs::read_dir(folder.0.join("Applications")).unwrap().count(),
            1
        );
        assert!(!archive.exists());
    }

    #[test]
    fn a_damaged_archive_changes_nothing() {
        let folder = Folder::new("damaged");
        let app = bundle(&folder, "Applications/Unmuze.app", "old");
        bundle(&folder, "made/Unmuze.app", "new");
        folder.file("made/Other.app/x", b"");
        folder.file("made/plain/x", b"");
        let cut = pack(&folder, &["Unmuze.app"]);
        let bytes = fs::read(&cut).unwrap();
        fs::write(&cut, bytes.get(..bytes.len() / 2).unwrap()).unwrap();
        let check = |archive: &Path| {
            let error = replace_bundle(archive, &app, &|a, b| fs::rename(a, b)).unwrap_err();
            assert!(error.contains("unpacked"), "{error}");
            assert_eq!(version(&app), "old");
            assert_eq!(
                fs::read_dir(folder.0.join("Applications")).unwrap().count(),
                1
            );
        };
        check(&cut);
        check(&pack(&folder, &["Unmuze.app", "Other.app"]));
        check(&pack(&folder, &["Other.app"]));
        check(&pack(&folder, &["plain"]));
    }

    #[test]
    fn the_old_bundle_comes_back_when_the_new_one_cannot_move_in() {
        let folder = Folder::new("rollback");
        let app = bundle(&folder, "Applications/Unmuze.app", "old");
        bundle(&folder, "made/Unmuze.app", "new");
        let archive = pack(&folder, &["Unmuze.app"]);
        let moves = Cell::new(0);
        let second_fails = |from: &Path, to: &Path| {
            moves.set(moves.get() + 1);
            if moves.get() == 2 {
                Err(ErrorKind::StorageFull.into())
            } else {
                fs::rename(from, to)
            }
        };
        let error = replace_bundle(&archive, &app, &second_fails).unwrap_err();
        assert!(error.contains("disk is full"), "{error}");
        assert_eq!((moves.get(), version(&app).as_str()), (3, "old"));
        assert_eq!(
            fs::read_dir(folder.0.join("Applications")).unwrap().count(),
            1
        );

        // Without the right to change the folder nothing is moved, and an administrator is asked.
        let denied = |_: &Path, _: &Path| Err(ErrorKind::PermissionDenied.into());
        let made = folder.0.join("made/Unmuze.app");
        assert!(matches!(swap(&made, &app, &denied), Err(Swap::Denied)));

        // Even the way back can be blocked. Then the app is still there, and the words say where.
        moves.set(0);
        let all_fail = |from: &Path, to: &Path| {
            moves.set(moves.get() + 1);
            if moves.get() > 1 {
                Err(ErrorKind::StorageFull.into())
            } else {
                fs::rename(from, to)
            }
        };
        let error = replace_bundle(&archive, &app, &all_fail).unwrap_err();
        let old = beside(&app, "old").unwrap();
        assert!(error.contains(old.to_str().unwrap()), "{error}");
        assert_eq!(version(&old), "old");
    }
}

/// Runs the script of [`start_after_exit`] against a process that ends a moment later.
#[cfg(unix)]
#[test]
fn the_new_version_starts_when_the_old_one_is_gone() {
    use std::time::{Duration, Instant};
    let folder = Folder::new("restart");
    let mark = folder.0.join("started");
    let app = folder.program("app", &format!("touch '{}'", mark.display()));
    let mut old = Command::new("/bin/sleep").arg("30").spawn().unwrap();
    start_after(old.id(), &app).unwrap();
    std::thread::sleep(Duration::from_millis(400));
    assert!(!mark.exists(), "it must wait");
    old.kill().unwrap();
    old.wait().unwrap();
    let begin = Instant::now();
    while !mark.exists() && begin.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(mark.exists());
}
