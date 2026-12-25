//! `cargo xtask package`: what people download. File names, install places and ids are those of
//! 0.5, so that its updater finds the packages and they replace the old app.

mod linux;
mod macos;
pub(crate) mod windows;

use std::path::{Path, PathBuf};

use crate::run::{cmd, install, run, write};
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

/// Where the packages go.
fn dist(root: &Path) -> PathBuf {
    core::target(root).join("dist")
}

/// Builds both programs as they are released.
fn build(root: &Path) -> Result<Programs> {
    core::build(root, true)?;
    let mut cargo = cmd("cargo", root);
    cargo
        .args(["build", "--release", "--locked", "--package", "unmuze"])
        .env("MACOSX_DEPLOYMENT_TARGET", MACOS_FLOOR);
    if let Some(flags) = smaller() {
        cargo.env("RUSTFLAGS", flags);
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

/// What Cargo.toml cannot say. A panic ends the program at once, so nothing ever reads the unwind
/// tables, and they are 2 MB. Windows does not start a program without them. The linker of Linux
/// also keeps one copy of functions that came out the same, as the others do by themselves.
fn smaller() -> Option<&'static str> {
    match std::env::consts::OS {
        "linux" => Some("-Cforce-unwind-tables=no -Clink-arg=-Wl,--icf=all"),
        "macos" => Some("-Cforce-unwind-tables=no"),
        _ => None,
    }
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
