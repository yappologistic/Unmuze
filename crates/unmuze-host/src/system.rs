//! What this copy runs on, how it was installed and where its files go.

use std::env;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

/// The folder of 0.5 and before. Everything a person has saved is in it.
const DATA_FOLDER: &str = "app.unmuze.local";
/// A file beside the program with one word: the package it came in.
const MARKER: &str = "install-kind";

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
}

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
    let named = std::fs::read_to_string(config.join("user-dirs.dirs")).ok();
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
}
