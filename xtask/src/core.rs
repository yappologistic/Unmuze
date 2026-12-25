//! The core: a Blood program that the window starts, built with its own compiler.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Result;
use crate::run::{self, cmd, install, make_dir};

/// The core's file name on this system.
pub(crate) const PROGRAM: &str = if cfg!(windows) {
    "unmuze-core.exe"
} else {
    "unmuze-core"
};

/// Builds the core to `core/build/` and puts a copy beside the app's own program, which is
/// where the app looks for it.
pub(crate) fn build(root: &Path, release: bool) -> Result {
    let core = root.join("core");
    make_dir(&core.join("build"))?;
    let out = Path::new("build").join(PROGRAM);
    let mut blood = cmd("blood", &core);
    blood
        .arg("build")
        .arg(if release { "--release" } else { "--dev" })
        .arg("-o")
        .arg(&out);
    if release {
        // A fifth smaller than plain `--release`, and as quick with a playlist of 5000 entries.
        blood.args(["--opt", "s", "--lto", "full"]);
        // Without these two a release would need a processor with AVX2 and the newest macOS.
        blood.env("BLOOD_CPU", "generic");
        blood.env("MACOSX_DEPLOYMENT_TARGET", crate::package::MACOS_FLOOR);
        // Packed relocations need glibc 2.36, and Ubuntu 22.04 has 2.35.
        blood.env("BLOOD_NO_RELR", "1");
    }
    run::run(&mut blood)?;

    let beside = target(root)
        .join(if release { "release" } else { "debug" })
        .join(PROGRAM);
    let next = beside.with_extension("new");
    install(&core.join(out), &next, 0o755)?;
    // A rename also works while an old copy is running, where writing over it would not.
    fs::rename(&next, &beside).map_err(|error| format!("{}: {error}", beside.display()))
}

/// Builds the program that plays yt-dlp and `FFmpeg` in the core's tests. No package has it.
pub(crate) fn build_stand_in(root: &Path) -> Result {
    let name = if cfg!(windows) {
        "fake-tool.exe"
    } else {
        "fake-tool"
    };
    let out = Path::new("build").join(name);
    let mut blood = cmd("blood", &root.join("core"));
    run::run(
        blood
            .args(["build", "unmuze_fake.main", "--dev", "-o"])
            .arg(out),
    )
}

/// Builds both programs and starts the app.
pub(crate) fn run(root: &Path, args: &[&str]) -> Result {
    let release = args.contains(&"--release");
    let app: Vec<&str> = args
        .iter()
        .filter(|arg| !["--release", "--"].contains(arg))
        .copied()
        .collect();
    build(root, release)?;
    let mut cargo = cmd("cargo", root);
    cargo.args(["run", "--package", "unmuze"]);
    if release {
        cargo.arg("--release");
    }
    run::run(cargo.arg("--").args(app))
}

/// Where cargo puts what it builds.
pub(crate) fn target(root: &Path) -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |dir| root.join(dir))
}
