//! Setup, MSI and the portable folder. The programs are built on Windows; the three packages
//! are then put together on Linux, whose package managers have both tools in versions that a
//! release can count on.

use std::path::{Path, PathBuf};

use super::{build, dist, source_date};
use crate::Result;
use crate::run::{cmd, fresh_dir, install, output, run, write};
use crate::tidy::version;

/// Both programs need this C runtime: Blood links it that way. Not every Windows has it, and a
/// computer that builds programs always does, so nobody would notice here.
const RUNTIME: &str = "vcruntime140.dll";

/// The two programs and the C runtime in a folder, for [`installers`].
pub(super) fn programs(root: &Path) -> Result {
    let programs = build(root)?;
    let out = dist(root);
    fresh_dir(&out)?;
    install(&programs.app, &out.join("unmuze.exe"), 0o755)?;
    install(&programs.core, &out.join("unmuze-core.exe"), 0o755)?;
    install(&runtime(root)?, &out.join(RUNTIME), 0o755)?;
    println!("package: {}", out.display());
    println!("`cargo xtask package windows-installers <that folder>` on Linux makes the packages");
    Ok(())
}

/// The copy that Visual Studio has for passing on with a program.
fn runtime(root: &Path) -> Result<PathBuf> {
    let programs = std::env::var_os("ProgramFiles(x86)").ok_or("there is no ProgramFiles(x86)")?;
    let find = Path::new(&programs).join("Microsoft Visual Studio/Installer/vswhere.exe");
    let found = output(
        cmd(&find.to_string_lossy(), root)
            .args(["-latest", "-products", "*", "-find"])
            .arg(format!(r"VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT\{RUNTIME}")),
    )?;
    let newest = found.lines().map(str::trim).rfind(|line| !line.is_empty());
    newest
        .map(PathBuf::from)
        .ok_or_else(|| format!("Visual Studio has no {RUNTIME} to pass on"))
}

pub(crate) fn installers(root: &Path, programs: &Path) -> Result {
    let version = version(root)?;
    let dist = dist(root);
    let files = dist.join("work");
    let icon = root.join("assets/icon/unmuze.ico");
    fresh_dir(&dist)?;
    let built = ["unmuze.exe", "unmuze-core.exe", RUNTIME];
    let texts = ["LICENSE", "THIRD_PARTY_NOTICES.md"];
    for program in built {
        install(&programs.join(program), &files.join(program), 0o755)?;
    }
    for text in texts {
        install(&root.join(text), &files.join(text), 0o644)?;
    }

    // The ZIP and the setup keep the time of each file.
    let date = format!("--date=@{}", source_date(root)?);
    run(cmd("touch", &files).arg(date).args(built).args(texts))?;

    // No `install-kind` in here: a copy without one never updates itself.
    let portable = dist.join(format!("Unmuze_{version}_x64-portable.zip"));
    run(cmd("zip", &files)
        .env("TZ", "UTC")
        .args(["-q", "-X", "-9"])
        .arg(portable)
        .args(built)
        .args(texts))?;

    let setup = dist.join(format!("Unmuze_{version}_x64-setup.exe"));
    run(cmd("makensis", root)
        .args(["-V2", "-WX"])
        // The name is the one that 0.5 looks for.
        .arg("-X!pragma warning disable 9000")
        .arg(format!("-DVERSION={version}"))
        .arg(format!("-DFILES={}", files.display()))
        .arg(format!("-DICON={}", icon.display()))
        .arg(format!("-DOUT={}", setup.display()))
        .arg("packaging/windows/setup.nsi"))?;

    write(&files.join("install-kind"), "msi\n")?;
    let msi = dist.join(format!("Unmuze_{version}_x64_en-US.msi"));
    run(cmd("wixl", root)
        .args(["--arch", "x64", "--define"])
        .arg(format!("Version={version}"))
        .arg("--define")
        .arg(format!("Files={}", files.display()))
        .arg("--define")
        .arg(format!("Icon={}", icon.display()))
        .arg("--output")
        .arg(&msi)
        .arg("packaging/windows/unmuze.wxs"))?;
    // wixl reads `Secure="yes"` and forgets it. Without this the installer's elevated half never
    // learns that it should start the app again after an update.
    run(cmd("msibuild", root).arg(&msi).arg("-q").arg(
        "UPDATE `Property` SET `Value`='WIX_DOWNGRADE_DETECTED;WIX_UPGRADE_DETECTED;AUTOLAUNCHAPP' \
         WHERE `Property`='SecureCustomProperties'",
    ))?;

    std::fs::remove_dir_all(&files).map_err(|error| error.to_string())?;
    println!("package: {}", dist.display());
    Ok(())
}
