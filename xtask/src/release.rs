//! `cargo xtask release <dir>`: signatures, `latest.json` and checksums for a folder of packages.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use serde_json::{Map, Value, json};

use crate::Result;
use crate::run::{cmd, output, read, write};
use crate::tidy::version;

/// The other half of the key that signs. It is in every installed app, so a release signed with
/// any other key would be one that nobody can update to.
const PUBLIC_KEY: &str = "RWQphJocdvskazoSbzBxojEqfisbC/iFtcKvsNxZVIQmxZ4AcCrSkmoK";
const KEY_VAR: &str = "TAURI_SIGNING_PRIVATE_KEY";
const PASSWORD_VAR: &str = "TAURI_SIGNING_PRIVATE_KEY_PASSWORD";

pub(crate) fn release(root: &Path, dir: &Path) -> Result {
    let version = version(root)?;
    let packages = packages(&version);
    let missing: Vec<&str> = packages
        .iter()
        .map(|package| package.file.as_str())
        .filter(|file| !dir.join(file).is_file())
        .collect();
    if !missing.is_empty() {
        return Err(format!("{}: missing {}", dir.display(), missing.join(", ")));
    }

    match std::env::var(KEY_VAR) {
        Ok(key) if !key.trim().is_empty() => {
            let password = std::env::var(PASSWORD_VAR).unwrap_or_default();
            sign_all(root, dir, &packages, &version, &key, &password)?;
            let notes = notes(root)?;
            let date = output(cmd("date", root).args(["-u", "+%Y-%m-%dT%H:%M:%SZ"]))?;
            let latest = latest(dir, &packages, &version, &notes, date.trim())?;
            write(&dir.join("latest.json"), latest)?;
        }
        _ => println!(
            "release: {KEY_VAR} is not set. The packages stay unsigned, and without latest.json \
             no installed app will offer them."
        ),
    }
    checksums(root, dir)
}

/// One file of a release, and the systems whose updater fetches it.
struct Package {
    file: String,
    targets: &'static [&'static str],
}

/// The names are those of 0.5. An updater asks for `<system>-<kind>` first and then for
/// `<system>`; the last is also what an old portable copy asks for.
fn packages(version: &str) -> Vec<Package> {
    let package = |file: String, targets| Package { file, targets };
    vec![
        package(
            format!("Unmuze_{version}_amd64.AppImage"),
            &["linux-x86_64", "linux-x86_64-appimage"],
        ),
        package(format!("Unmuze_{version}_amd64.deb"), &["linux-x86_64-deb"]),
        package(
            format!("Unmuze-{version}-1.x86_64.rpm"),
            &["linux-x86_64-rpm"],
        ),
        package(
            format!("Unmuze_{version}_x64-setup.exe"),
            &["windows-x86_64-nsis"],
        ),
        package(
            format!("Unmuze_{version}_x64_en-US.msi"),
            &["windows-x86_64", "windows-x86_64-msi"],
        ),
        package(format!("Unmuze_{version}_x64-portable.zip"), &[]),
        package(
            "Unmuze_aarch64.app.tar.gz".into(),
            &["darwin-aarch64", "darwin-aarch64-app"],
        ),
        package(format!("Unmuze_{version}_aarch64.dmg"), &[]),
    ]
}

fn latest(
    dir: &Path,
    packages: &[Package],
    version: &str,
    notes: &str,
    date: &str,
) -> Result<String> {
    let mut platforms = Map::new();
    for package in packages
        .iter()
        .filter(|package| !package.targets.is_empty())
    {
        let signature = read(&signature_path(dir, &package.file))?;
        let url = format!(
            "https://github.com/yappologistic/Unmuze/releases/download/v{version}/{}",
            package.file
        );
        for target in package.targets {
            platforms.insert(
                (*target).into(),
                json!({ "signature": signature, "url": url }),
            );
        }
    }
    let latest: Value = json!({
        "version": version,
        "notes": notes.trim(),
        "pub_date": date,
        "platforms": platforms,
    });
    serde_json::to_string_pretty(&latest).map_err(|error| error.to_string())
}

fn signature_path(dir: &Path, file: &str) -> PathBuf {
    dir.join(format!("{file}.sig"))
}

fn sign_all(
    root: &Path,
    dir: &Path,
    packages: &[Package],
    version: &str,
    key: &str,
    password: &str,
) -> Result {
    let secret = SecretFile::new(root, key)?;
    for package in packages
        .iter()
        .filter(|package| !package.targets.is_empty())
    {
        sign(root, dir, &package.file, version, &secret.path, password)?;
    }
    Ok(())
}

/// The part of a signature that is signed itself. The app refuses an update without the version,
/// or with an older one: nobody signs `latest.json`, so its number proves nothing.
fn comment(time: &str, file: &str, version: &str) -> String {
    format!("timestamp:{time}\tfile:{file}\tversion:{version}")
}

/// Signs one file and checks the result against the public key. The `.sig` holds the minisign
/// signature once more in base64, as the updater of 0.5 expects it.
fn sign(root: &Path, dir: &Path, file: &str, version: &str, key: &Path, password: &str) -> Result {
    let plain = dir.join(format!("{file}.minisig"));
    let time = output(cmd("date", root).arg("+%s"))?;
    let mut child = cmd("minisign", root)
        .arg("-S")
        .arg("-s")
        .arg(key)
        .args(["-c", "signature from tauri secret key", "-t"])
        .arg(comment(time.trim(), file, version))
        .arg("-x")
        .arg(&plain)
        .arg("-m")
        .arg(dir.join(file))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .spawn()
        .map_err(|error| format!("cannot start minisign: {error}"))?;
    if let Some(mut stdin) = child.stdin.take() {
        // A key without a password is not asked for one, and has closed its end already.
        let _ = writeln!(stdin, "{password}");
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!(
            "{file}: not signed. Do {KEY_VAR} and {PASSWORD_VAR} belong together?"
        ));
    }
    output(
        cmd("minisign", root)
            .args(["-V", "-q", "-P", PUBLIC_KEY, "-x"])
            .arg(&plain)
            .arg("-m")
            .arg(dir.join(file)),
    )
    .map_err(|_| format!("{file}: signed with a key that installed apps do not know"))?;
    let coded = output(cmd("base64", root).arg("-w0").arg(&plain))?;
    write(&signature_path(dir, file), coded)?;
    fs::remove_file(&plain).map_err(|error| error.to_string())
}

/// The key on disk for as long as minisign needs it. `mktemp` makes a file that nobody else reads.
struct SecretFile {
    path: PathBuf,
}

impl SecretFile {
    fn new(root: &Path, key: &str) -> Result<Self> {
        let path = PathBuf::from(output(cmd("mktemp", root).arg("--suffix=.key"))?.trim());
        let secret = Self { path };
        // The variable holds the key file in base64.
        let mut child = cmd("base64", root)
            .arg("-d")
            .stdin(Stdio::piped())
            .stdout(fs::File::create(&secret.path).map_err(|error| error.to_string())?)
            .spawn()
            .map_err(|error| format!("cannot start base64: {error}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(key.trim().as_bytes())
                .map_err(|error| error.to_string())?;
        }
        if child.wait().is_ok_and(|status| status.success()) {
            Ok(secret)
        } else {
            Err(format!("{KEY_VAR} is not base64"))
        }
    }
}

impl Drop for SecretFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn checksums(root: &Path, dir: &Path) -> Result {
    let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name != "SHA256SUMS.txt")
        .collect();
    names.sort();
    let sums = output(cmd("sha256sum", &root.join(dir)).arg("--").args(&names))?;
    write(&dir.join("SHA256SUMS.txt"), sums)?;
    println!("release: {} files in {}", names.len() + 1, dir.display());
    Ok(())
}

/// This version's part of the changelog, for the release page and the app's update message.
pub(crate) fn notes(root: &Path) -> Result<String> {
    let version = version(root)?;
    section(&read(&root.join("CHANGELOG.md"))?, &version)
        .ok_or_else(|| format!("CHANGELOG.md: nothing about {version}"))
}

/// The text under `## <version>`, up to the next version. An entry is one line of it, however the
/// file wraps it: the app and the release page both keep line ends.
pub(crate) fn section(changelog: &str, version: &str) -> Option<String> {
    let is_heading = |line: &&str| {
        line.strip_prefix("## ")
            .is_some_and(|rest| rest.split_whitespace().next() == Some(version))
    };
    let mut lines = changelog
        .lines()
        .skip_while(|line| !is_heading(line))
        .skip(1);
    let text: Vec<&str> = lines
        .by_ref()
        .take_while(|line| !line.starts_with("## "))
        .collect();
    let text = text.join("\n").replace("\n  ", " ");
    let text = text.trim();
    (!text.is_empty()).then(|| format!("{text}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::Folder;

    #[test]
    fn a_section_ends_where_the_next_version_starts() {
        let log = "# Changelog\n\n## 1.2.0 (soon)\n\nNew.\n\n### More\n\n- a\n\n## 1.1.0\n\nOld.\n\n## 1.0.0\n";
        assert_eq!(
            section(log, "1.2.0").as_deref(),
            Some("New.\n\n### More\n\n- a\n")
        );
        assert_eq!(section(log, "1.1.0").as_deref(), Some("Old.\n"));
        assert_eq!(section(log, "1.0.0"), None, "an empty section is no notes");
        assert_eq!(section(log, "1.1"), None);
    }

    #[test]
    fn an_entry_is_one_line_of_the_notes() {
        let log = "## 1.0.0\n\n- One that is\n  wrapped twice\n  here.\n- Two.\n";
        assert_eq!(
            section(log, "1.0.0").as_deref(),
            Some("- One that is wrapped twice here.\n- Two.\n")
        );
    }

    #[test]
    fn the_signed_comment_has_the_version_that_the_app_asks_for() {
        assert_eq!(
            comment("1700000000", "Unmuze_1.2.3_amd64.deb", "1.2.3"),
            "timestamp:1700000000\tfile:Unmuze_1.2.3_amd64.deb\tversion:1.2.3"
        );
    }

    #[test]
    fn the_app_trusts_the_same_key() {
        let source = read(&crate::root().join("crates/unmuze-host/src/sign.rs")).unwrap();
        assert!(source.contains(&format!("RELEASE_KEY: &str = \"{PUBLIC_KEY}\"")));
    }

    /// The keys of the `latest.json` that shipped with 0.5.3. An installed app looks its own up
    /// and finds nothing if one goes missing.
    #[test]
    fn every_old_install_finds_its_package() {
        let mut found: Vec<&str> = packages("1.2.3")
            .iter()
            .flat_map(|package| package.targets)
            .copied()
            .collect();
        found.sort_unstable();
        let expected = [
            "darwin-aarch64",
            "darwin-aarch64-app",
            "linux-x86_64",
            "linux-x86_64-appimage",
            "linux-x86_64-deb",
            "linux-x86_64-rpm",
            "windows-x86_64",
            "windows-x86_64-msi",
            "windows-x86_64-nsis",
        ];
        assert_eq!(found, expected);
    }

    /// People, scripts and links know them. `README.md` names their ends.
    #[test]
    fn the_packages_keep_their_names() {
        let names: Vec<String> = packages("1.2.3").into_iter().map(|of| of.file).collect();
        let expected = [
            "Unmuze_1.2.3_amd64.AppImage",
            "Unmuze_1.2.3_amd64.deb",
            "Unmuze-1.2.3-1.x86_64.rpm",
            "Unmuze_1.2.3_x64-setup.exe",
            "Unmuze_1.2.3_x64_en-US.msi",
            "Unmuze_1.2.3_x64-portable.zip",
            "Unmuze_aarch64.app.tar.gz",
            "Unmuze_1.2.3_aarch64.dmg",
        ];
        assert_eq!(names, expected);
    }

    /// A release is put together on Linux, where the tools for it are.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_release_is_whole_or_is_none() {
        let root = crate::root();
        let folder = Folder::new("release");
        let packages = packages(&version(&root).unwrap());
        for package in &packages {
            let error = release(&root, &folder.0).unwrap_err();
            assert!(error.contains(&package.file), "{error}");
            write(&folder.0.join(&package.file), "x").unwrap();
        }
        // The second time, the list of the first is there and must not name itself.
        for _ in 0..2 {
            release(&root, &folder.0).unwrap();
            let sums = read(&folder.0.join("SHA256SUMS.txt")).unwrap();
            assert_eq!(sums.lines().count(), packages.len(), "{sums}");
            assert!(!folder.0.join("latest.json").exists(), "nothing is signed");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_key_is_on_the_disk_for_nobody_else_and_not_for_long() {
        use std::os::unix::fs::PermissionsExt;
        let secret = SecretFile::new(&crate::root(), " a2V5\n").unwrap();
        let path = secret.path.clone();
        assert_eq!(read(&path).unwrap(), "key");
        let mode = fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        drop(secret);
        assert!(!path.exists());
        assert!(SecretFile::new(&crate::root(), "no base64!").is_err());
    }

    #[test]
    fn latest_json_has_the_fields_the_updater_reads() {
        let folder = Folder::new("latest");
        let dir = &folder.0;
        for package in packages("1.2.3") {
            write(
                &signature_path(dir, &package.file),
                format!("sig of {}", package.file),
            )
            .unwrap();
        }
        let text = latest(
            dir,
            &packages("1.2.3"),
            "1.2.3",
            "New.\n",
            "2026-01-02T03:04:05Z",
        )
        .unwrap();
        let latest: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(latest["version"], "1.2.3");
        assert_eq!(latest["notes"], "New.");
        assert_eq!(latest["pub_date"], "2026-01-02T03:04:05Z");
        let deb = &latest["platforms"]["linux-x86_64-deb"];
        assert_eq!(deb["signature"], "sig of Unmuze_1.2.3_amd64.deb");
        assert_eq!(
            deb["url"],
            "https://github.com/yappologistic/Unmuze/releases/download/v1.2.3/Unmuze_1.2.3_amd64.deb"
        );
    }
}
