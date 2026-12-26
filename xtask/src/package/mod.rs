//! `cargo xtask package`: what people download. File names, install places and ids are those of
//! 0.5, so that its updater finds the packages and they replace the old app.

mod linux;
mod macos;
pub(crate) mod windows;

use std::path::{Path, PathBuf};

use crate::run::{cmd, install, output, run, write};
use crate::{Result, core};

/// The oldest macOS that a core built by Blood runs on.
pub(crate) const MACOS_FLOOR: &str = "14.4";

pub(crate) fn package(root: &Path) -> Result {
    match std::env::consts::OS {
        "linux" => linux::package(root),
        "macos" => macos::package(root),
        "windows" => windows::programs(root),
        other => Err(format!("there are no packages for {other}")),
    }
}

/// The time of the commit, as the tools that pack expect it in `SOURCE_DATE_EPOCH`. With their own
/// time in it, no two packages from the same files would ever be the same.
fn source_date(root: &Path) -> Result<String> {
    // In a container the folder belongs to somebody else, which git refuses unless it is told.
    let ours = format!("safe.directory={}", root.display());
    let time = output(cmd("git", root).args(["-c", &ours, "log", "-1", "--format=%ct"]))?;
    Ok(time.trim().to_owned())
}

/// Where the packages go.
fn dist(root: &Path) -> PathBuf {
    core::target(root).join("dist")
}

/// Builds both programs as they are released.
fn build(root: &Path) -> Result<Programs> {
    core::build(root, true)?;
    let mut cargo = cmd("cargo", root);
    cargo
        .args(["rustc", "--release", "--locked", "--package", "unmuze"])
        .arg("--no-default-features")
        .env("CARGO_ENCODED_RUSTFLAGS", short_paths()?.join("\u{1f}"))
        .env("MACOSX_DEPLOYMENT_TARGET", MACOS_FLOOR);
    if cfg!(target_os = "linux") {
        // One copy of functions that came out the same, which the other two linkers do unasked,
        // and no tables for unwinding. Windows needs those, and on a Mac, AppKit's errors pass
        // through our code.
        let script = root.join("packaging/linux/no-unwind.ld");
        cargo.args(["--", "-Clink-arg=-Wl,--icf=all"]);
        cargo.arg("-Clink-arg=-Wl,--no-eh-frame-hdr");
        cargo.arg(format!("-Clink-arg=-Wl,-T,{}", script.display()));
    }
    run(&mut cargo)?;
    let release = core::target(root).join("release");
    Ok(Programs {
        app: release.join(if cfg!(windows) {
            "unmuze.exe"
        } else {
            "unmuze"
        }),
        core: release.join(core::PROGRAM),
    })
}

/// A panic names its place in the source. Without these flags it would also name the folders of
/// the computer that built the app, some two thousand times.
fn short_paths() -> Result<Vec<String>> {
    let cargo = std::env::var_os("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(std::env::home_dir()?.join(".cargo")))
        .ok_or("there is no home folder")?;
    let sources = ["registry/src", "git/checkouts"];
    let flag = |folder| {
        Some(format!(
            "--remap-path-prefix={}=",
            cargo.join(folder).to_str()?
        ))
    };
    let flags = sources.into_iter().map(flag).collect::<Option<_>>();
    flags.ok_or_else(|| "Cargo's folder has a name that is not text".into())
}

struct Programs {
    app: PathBuf,
    core: PathBuf,
}

/// Puts the programs side by side in `dir`, with the word that tells the app's updater which
/// package this is.
fn install_programs(programs: &Programs, dir: &Path, kind: &str) -> Result {
    install(&programs.app, &dir.join("unmuze"), 0o755)?;
    install(&programs.core, &dir.join("unmuze-core"), 0o755)?;
    let marker = dir.join("install-kind");
    write(&marker, format!("{kind}\n"))?;
    crate::run::set_mode(&marker, 0o644)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Folder, read};

    #[test]
    fn a_package_tells_the_updater_what_it_is() {
        let folder = Folder::new("programs");
        let programs = Programs {
            app: folder.0.join("app"),
            core: folder.0.join("core"),
        };
        write(&programs.app, "window").unwrap();
        write(&programs.core, "rules").unwrap();
        let installed = folder.0.join("installed");
        for kind in ["deb", "rpm"] {
            install_programs(&programs, &installed, kind).unwrap();
            let text = |name: &str| read(&installed.join(name)).unwrap();
            assert_eq!(text("unmuze"), "window");
            assert_eq!(text("unmuze-core"), "rules");
            assert_eq!(text("install-kind"), format!("{kind}\n"));
        }
    }

    #[test]
    fn a_release_does_not_name_the_folders_of_its_builder() {
        let flags = short_paths().unwrap();
        let folders: Vec<_> = flags
            .iter()
            .filter_map(|flag| flag.strip_prefix("--remap-path-prefix="))
            .collect();
        assert_eq!(folders.len(), 2);
        for folder in folders {
            let folder = Path::new(folder.strip_suffix('=').unwrap());
            assert!(
                folder.is_dir(),
                "{} is not where Cargo is",
                folder.display()
            );
        }
    }
}
