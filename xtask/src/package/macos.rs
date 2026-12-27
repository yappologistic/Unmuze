//! The app bundle, as a disk image for people and as an archive for the updater.

use std::path::Path;

use super::{MACOS_FLOOR, build, dist};
use crate::Result;
use crate::run::{cmd, fresh_dir, install, read, run, write};
use crate::tidy::version;

pub(super) fn package(root: &Path) -> Result {
    if std::env::consts::ARCH != "aarch64" {
        return Err("the core cannot be built on a Mac with an Intel processor".into());
    }
    let version = version(root)?;
    let programs = build(root)?;
    let dist = dist(root);
    fresh_dir(&dist)?;

    let stage = dist.join("work");
    let app = stage.join("Unmuze.app");
    let contents = app.join("Contents");
    install(&programs.app, &contents.join("MacOS/unmuze"), 0o755)?;
    install(&programs.core, &contents.join("MacOS/unmuze-core"), 0o755)?;
    let resources = contents.join("Resources");
    install(
        &root.join("assets/icon/unmuze.icns"),
        &resources.join("unmuze.icns"),
        0o644,
    )?;
    for text in ["LICENSE", "THIRD_PARTY_NOTICES.md"] {
        install(&root.join(text), &resources.join(text), 0o644)?;
    }
    let plist = read(&root.join("packaging/macos/Info.plist"))?;
    let plist = plist
        .replace("@VERSION@", &version)
        .replace("@MACOS_FLOOR@", MACOS_FLOOR);
    write(&contents.join("Info.plist"), plist)?;

    // Macs with Apple silicon start nothing without a signature. This one names nobody: there is
    // no paid certificate, which is why macOS asks before the first start.
    for part in [contents.join("MacOS/unmuze-core"), app.clone()] {
        run(cmd("codesign", root)
            .args(["--force", "--sign", "-"])
            .arg(part))?;
    }
    run(cmd("codesign", root)
        .args(["--verify", "--deep", "--strict"])
        .arg(&app))?;

    // Without the variable, tar adds a `._` file for every file with extended attributes.
    run(cmd("tar", &stage)
        .env("COPYFILE_DISABLE", "1")
        .arg("-czf")
        .arg(dist.join("Unmuze_aarch64.app.tar.gz"))
        .arg("Unmuze.app"))?;

    run(cmd("ln", &stage).args(["-s", "/Applications", "Applications"]))?;
    // ULMO is the smallest of the formats, and every macOS since 10.15 opens it.
    run(cmd("hdiutil", root)
        .args([
            "create", "-quiet", "-fs", "HFS+", "-format", "ULMO", "-volname", "Unmuze",
        ])
        .arg("-srcfolder")
        .arg(&stage)
        .arg(dist.join(format!("Unmuze_{version}_aarch64.dmg"))))?;
    std::fs::remove_dir_all(&stage).map_err(|error| error.to_string())?;
    println!("package: {}", dist.display());
    Ok(())
}
