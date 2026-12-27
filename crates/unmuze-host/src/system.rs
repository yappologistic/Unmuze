//! What this copy runs on, how it was installed and where its files go.

use std::env;
use std::fs::{self, File, TryLockError};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

/// The folder of 0.5 and before. Everything a person has saved is in it.
const DATA_FOLDER: &str = "app.unmuze.local";
/// A file beside the program with one word: the package it came in.
const MARKER: &str = "install-kind";
/// A file in the data folder, empty, that is locked while a program works there.
const LOCK: &str = "in-use";

/// How this copy was installed, with the path an update replaces where there is one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Install {
    AppImage(PathBuf),
    Deb,
    Rpm,
    Nsis,
    Msi,
    /// The `.app` folder.
    App(PathBuf),
    /// These two never update themselves.
    Portable,
    Dev,
}

impl Install {
    /// The word the core knows it by.
    pub fn name(&self) -> &'static str {
        match self {
            Self::AppImage(_) => "appimage",
            Self::Deb => "deb",
            Self::Rpm => "rpm",
            Self::Nsis => "nsis",
            Self::Msi => "msi",
            Self::App(_) => "app",
            Self::Portable => "portable",
            Self::Dev => "dev",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct System {
    /// `linux`, `macos` or `windows`.
    pub os: &'static str,
    /// `x86_64` or `aarch64`.
    pub arch: &'static str,
    pub install: Install,
    /// This program, with links followed, as it was called at the start.
    pub exe: PathBuf,
    pub data_dir: PathBuf,
    pub download_dir: PathBuf,
}

impl System {
    /// Looks once, at the start: an update can move the program from under us later.
    pub fn detect() -> Result<Self, String> {
        let exe = env::current_exe()
            // Some virtual disks on Windows cannot follow links.
            .map(|exe| exe.canonicalize().unwrap_or(exe))
            .map_err(|error| format!("Unmuze cannot find its own program file: {error}."))?;
        let home = env::home_dir().filter(|home| home.is_absolute());
        let data_dir = data_dir(home.as_deref())
            .ok_or("Unmuze cannot find your home folder, so it has no place for its settings.")?;
        let download_dir = download_dir(home.as_deref()).unwrap_or_else(|| data_dir.clone());
        let install = install(
            &exe,
            marker(&exe).as_deref(),
            env::var_os("APPIMAGE").map(PathBuf::from),
            cfg!(target_os = "macos"),
        );
        Ok(Self {
            os: env::consts::OS,
            arch: env::consts::ARCH,
            install,
            exe,
            data_dir: data_dir.join(DATA_FOLDER),
            download_dir,
        })
    }

    /// Keeps every other Unmuze out of the data folder for as long as the answer lives. `None`
    /// when one is still in there after `patience`.
    pub fn hold(&self, patience: Duration) -> Option<Hold> {
        let until = Instant::now() + patience;
        // A folder that cannot be written to has nothing to lose, and the core says what is wrong.
        let _ = fs::create_dir_all(&self.data_dir);
        let mut open = File::options();
        open.write(true).create(true).truncate(false);
        let Ok(file) = open.open(self.data_dir.join(LOCK)) else {
            return Some(Hold(None));
        };
        loop {
            match file.try_lock() {
                Ok(()) => return Some(Hold(Some(file))),
                Err(TryLockError::WouldBlock) if Instant::now() < until => {
                    thread::sleep(Duration::from_millis(50));
                }
                Err(TryLockError::WouldBlock) => return None,
                // Some network disks have no locks. An app that does not start is worse.
                Err(TryLockError::Error(_)) => return Some(Hold(None)),
            }
        }
    }
}

/// The locked file, where the disk has locks. It lets go when it is dropped, and the system does that
/// for a program that crashed.
#[derive(Debug)]
pub struct Hold(pub Option<File>);

fn marker(exe: &Path) -> Option<String> {
    let mut word = String::new();
    File::open(exe.with_file_name(MARKER))
        .ok()?
        .take(16)
        .read_to_string(&mut word)
        .ok()?;
    Some(word)
}

fn install(exe: &Path, marker: Option<&str>, appimage: Option<PathBuf>, macos: bool) -> Install {
    if macos && let Some(bundle) = bundle(exe) {
        // Opened straight from a download, macOS runs a copy on a volume that cannot change.
        let moved = exe
            .components()
            .any(|part| part.as_os_str() == "AppTranslocation");
        return if moved {
            Install::Portable
        } else {
            Install::App(bundle)
        };
    }
    match marker.map(str::trim) {
        // The variable alone proves nothing: a terminal that is an AppImage hands it down.
        Some("appimage") => match appimage.filter(|path| path.is_absolute()) {
            Some(path) => Install::AppImage(path),
            None => Install::Portable,
        },
        Some("deb") => Install::Deb,
        Some("rpm") => Install::Rpm,
        Some("nsis") => Install::Nsis,
        Some("msi") => Install::Msi,
        _ if cfg!(debug_assertions) => Install::Dev,
        _ => Install::Portable,
    }
}

/// `Unmuze.app` for `Unmuze.app/Contents/MacOS/unmuze`.
fn bundle(exe: &Path) -> Option<PathBuf> {
    let programs = exe.parent()?;
    let contents = programs.parent()?;
    let bundle = contents.parent()?;
    (programs.ends_with("Contents/MacOS") && bundle.extension()? == "app")
        .then(|| bundle.to_owned())
}

#[cfg(target_os = "macos")]
fn data_dir(home: Option<&Path>) -> Option<PathBuf> {
    home.map(|home| home.join("Library/Application Support"))
}

#[cfg(windows)]
fn data_dir(_: Option<&Path>) -> Option<PathBuf> {
    absolute("APPDATA")
}

#[cfg(not(any(target_os = "macos", windows)))]
fn data_dir(home: Option<&Path>) -> Option<PathBuf> {
    absolute("XDG_DATA_HOME").or_else(|| home.map(|home| home.join(".local/share")))
}

#[cfg(target_os = "macos")]
fn download_dir(home: Option<&Path>) -> Option<PathBuf> {
    home.map(|home| home.join("Downloads"))
}

#[cfg(windows)]
fn download_dir(home: Option<&Path>) -> Option<PathBuf> {
    // People move this folder to another disk, and only the shell knows where to.
    windows_folders::downloads().or_else(|| home.map(|home| home.join("Downloads")))
}

#[cfg(not(any(target_os = "macos", windows)))]
fn download_dir(home: Option<&Path>) -> Option<PathBuf> {
    let home = home?;
    let config = absolute("XDG_CONFIG_HOME").unwrap_or_else(|| home.join(".config"));
    let named = fs::read_to_string(config.join("user-dirs.dirs")).ok();
    let named = named.and_then(|text| user_dir(&text, "XDG_DOWNLOAD_DIR", home));
    Some(named.unwrap_or_else(|| home.join("Downloads")))
}

#[cfg(not(target_os = "macos"))]
fn absolute(variable: &str) -> Option<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
}

/// One folder of `user-dirs.dirs`: `XDG_DOWNLOAD_DIR="$HOME/Downloads"`. The home folder itself
/// means that the folder is turned off.
#[cfg(not(any(target_os = "macos", windows)))]
fn user_dir(text: &str, name: &str, home: &Path) -> Option<PathBuf> {
    let value = text.lines().rev().find_map(|line| {
        line.trim()
            .strip_prefix(name)?
            .trim_start()
            .strip_prefix('=')?
            .trim()
            .strip_prefix('"')
    })?;
    let mut path = String::new();
    let mut chars = value.chars();
    loop {
        match chars.next()? {
            '"' => break,
            '\\' => path.push(chars.next()?),
            letter => path.push(letter),
        }
    }
    let path = match path.strip_prefix("$HOME") {
        Some(rest) => home.join(rest.trim_start_matches('/')),
        None => PathBuf::from(path),
    };
    let real = path.components().ne(home.components());
    (path.is_absolute() && real).then_some(path)
}

/// The one call into Windows. The registry holds the same path, but Microsoft asks not to read it.
#[cfg(windows)]
#[expect(
    unsafe_code,
    reason = "Windows tells known folders only through this function"
)]
mod windows_folders {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use std::path::PathBuf;
    use std::ptr;

    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath};

    pub(super) fn downloads() -> Option<PathBuf> {
        let mut text: *mut u16 = ptr::null_mut();
        // SAFETY: both pointers are valid for the call, and a null token means this user.
        let result =
            unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, 0, ptr::null_mut(), &raw mut text) };
        let path = (result == 0 && !text.is_null()).then(|| {
            // SAFETY: on success the text ends with a zero, no later than the longest path
            // Windows has, and it is ours until it is freed.
            let wide = unsafe {
                let length = (0..32_768).take_while(|at| *text.add(*at) != 0).count();
                std::slice::from_raw_parts(text, length)
            };
            PathBuf::from(OsString::from_wide(wide))
        });
        // SAFETY: the text came from the shell and is not used after this. Null is allowed.
        unsafe { CoTaskMemFree(text.cast()) };
        path.filter(|path| path.is_absolute())
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};

    use super::*;

    fn linux(marker: Option<&str>, appimage: Option<&str>) -> Install {
        install(
            Path::new("/x/unmuze"),
            marker,
            appimage.map(PathBuf::from),
            false,
        )
    }

    #[test]
    fn the_marker_names_the_package() {
        assert_eq!(linux(Some("deb\n"), None), Install::Deb);
        assert_eq!(linux(Some("rpm"), None), Install::Rpm);
        assert_eq!(linux(Some("nsis\r\n"), None), Install::Nsis);
        assert_eq!(linux(Some("msi\n"), None), Install::Msi);
        for other in [None, Some(""), Some("snap\n"), Some("debian")] {
            assert_eq!(linux(other, None), Install::Dev);
        }
    }

    #[cfg(unix)]
    #[test]
    fn an_appimage_needs_both_the_marker_and_its_path() {
        let path = "/home/a/Unmuze.AppImage";
        assert_eq!(
            linux(Some("appimage\n"), Some(path)),
            Install::AppImage(path.into())
        );
        assert_eq!(linux(Some("appimage\n"), None), Install::Portable);
        assert_eq!(
            linux(Some("appimage\n"), Some("Unmuze.AppImage")),
            Install::Portable
        );
        // Started from the terminal of another AppImage.
        assert_eq!(linux(Some("deb\n"), Some(path)), Install::Deb);
        assert_eq!(linux(None, Some(path)), Install::Dev);
    }

    #[test]
    fn a_mac_bundle_is_known_by_its_shape() {
        let mac = |exe: &str| install(Path::new(exe), None, None, true);
        let app = "/Applications/Unmuze.app";
        assert_eq!(
            mac(&format!("{app}/Contents/MacOS/unmuze")),
            Install::App(app.into())
        );
        assert_eq!(mac("/Users/a/target/debug/unmuze"), Install::Dev);
        assert_eq!(mac("/Users/a/Unmuze/Contents/MacOS/unmuze"), Install::Dev);
        let moved = "/private/var/folders/x/AppTranslocation/1/d/Unmuze.app/Contents/MacOS/unmuze";
        assert_eq!(mac(moved), Install::Portable);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_download_folder_comes_from_the_desktop() {
        let home = Path::new("/home/a");
        let read = |text: &str| user_dir(text, "XDG_DOWNLOAD_DIR", home);
        let some = |path: &str| Some(PathBuf::from(path));
        let usual =
            "# comment\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\nXDG_DOWNLOAD_DIR=\"$HOME/Hämtat\"\n";
        assert_eq!(read(usual), some("/home/a/Hämtat"));
        assert_eq!(
            read("XDG_DOWNLOAD_DIR=\"/first\"\nXDG_DOWNLOAD_DIR=\"/media/disk/a \\\"b\\\"\""),
            some("/media/disk/a \"b\"")
        );
        for odd in [
            "",
            "XDG_DOWNLOAD_DIR=\"$HOME\"",
            "XDG_DOWNLOAD_DIR=\"$HOME/\"",
            "XDG_DOWNLOAD_DIR=\"relative\"",
            "XDG_DOWNLOAD_DIR=\"/never closed",
            "XDG_DOWNLOAD_DIR=\"/ends in\\",
            "XDG_DOWNLOAD_DIRECTORY=\"/other\"",
            "#XDG_DOWNLOAD_DIR=\"/other\"",
        ] {
            assert_eq!(read(odd), None, "{odd}");
        }
    }

    #[test]
    fn this_machine_can_be_described() {
        let system = System::detect().unwrap();
        assert!(system.exe.is_absolute() && system.download_dir.is_absolute());
        assert!(system.data_dir.ends_with(DATA_FOLDER));
        assert_eq!(system.install, Install::Dev);
    }

    fn at(data_dir: PathBuf) -> System {
        System {
            data_dir,
            ..System::detect().unwrap()
        }
    }

    /// The other program of the next test: it is started there, and does nothing among the others.
    #[test]
    fn holds_the_folder_it_is_told() {
        let Some(folder) = env::var_os("UNMUZE_TEST_HOLD") else {
            return;
        };
        let hold = at(folder.into()).hold(Duration::ZERO);
        println!("\n{}", if hold.is_some() { "held" } else { "in use" });
        let _ = std::io::stdin().read(&mut [0]);
    }

    #[test]
    fn two_programs_never_share_a_data_folder() {
        const NOW: Duration = Duration::ZERO;
        const SOON: Duration = Duration::from_secs(20);
        let folder = env::temp_dir().join(format!("unmuze-hold-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        // A folder that is not there yet, as at the first start.
        let system = at(folder.join("data"));
        let other = || {
            let mut other = Command::new(env::current_exe().unwrap())
                .args(["--exact", "--nocapture"])
                .arg("system::tests::holds_the_folder_it_is_told")
                .env("UNMUZE_TEST_HOLD", &system.data_dir)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            let mut lines = BufReader::new(other.stdout.take().unwrap()).lines();
            let said = lines
                .by_ref()
                .map(Result::unwrap)
                .find(|line| line == "held" || line == "in use");
            (other, said.unwrap(), lines)
        };

        // One that crashes while it holds the folder leaves it free.
        let (mut first, said, _lines) = other();
        assert_eq!(said, "held");
        assert!(system.hold(NOW).is_none());
        first.kill().unwrap();
        first.wait().unwrap();
        // Windows takes a moment to see it.
        let mine = system.hold(SOON).unwrap();
        assert!(mine.0.is_some());
        let (mut second, said, _lines) = other();
        assert_eq!(said, "in use");
        drop(second.stdin.take());
        second.wait().unwrap();
        drop(mine);

        // One that is about to end is waited for, and no longer than it takes.
        let (mut third, said, _lines) = other();
        assert_eq!(said, "held");
        let closing = thread::spawn(move || {
            thread::sleep(Duration::from_millis(300));
            drop(third.stdin.take());
            third.wait().unwrap();
        });
        let began = Instant::now();
        assert!(system.hold(SOON).unwrap().0.is_some());
        assert!(began.elapsed() < SOON);
        closing.join().unwrap();
        fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn a_folder_without_locks_is_used_all_the_same() {
        // A file stands where the folder should be, so nothing can be written there.
        let file = env::temp_dir().join(format!("unmuze-no-hold-{}", std::process::id()));
        fs::write(&file, "").unwrap();
        let hold = at(file.clone()).hold(Duration::from_mins(1)).unwrap();
        assert!(hold.0.is_none());
        fs::remove_file(&file).unwrap();
    }
}
