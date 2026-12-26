//! AppImage, deb and rpm. All three hold the same tree; only `install-kind` differs.

use std::fs;
use std::path::Path;

use super::{Programs, build, dist, install_programs, source_date};
use crate::Result;
use crate::run::{cmd, fresh_dir, install, make_dir, output, run, write};
use crate::tidy::version;

/// Ubuntu 22.04 and Debian 12 have this C library or a newer one.
const GLIBC_FLOOR: (u32, u32) = (2, 35);

pub(super) fn package(root: &Path) -> Result {
    let version = version(root)?;
    let programs = build(root)?;
    let glibc = check_glibc(root, &programs)?;
    let date = source_date(root)?;
    let dist = dist(root);
    fresh_dir(&dist)?;

    deb(root, &dist, &programs, &version, glibc, &date)?;
    rpm(root, &dist, &programs, &version, &date)?;
    appimage(root, &dist, &programs, &version, &date)?;
    fs::remove_dir_all(dist.join("work")).map_err(|error| error.to_string())?;
    println!("package: {}", dist.display());
    Ok(())
}

fn tree(root: &Path, dir: &Path, programs: &Programs, kind: &str) -> Result {
    fresh_dir(dir)?;
    let share = dir.join("usr/share");
    let linux = root.join("packaging/linux");
    install_programs(programs, &dir.join("usr/lib/unmuze"), kind)?;
    make_dir(&dir.join("usr/bin"))?;
    link("../lib/unmuze/unmuze", &dir.join("usr/bin/unmuze"))?;
    install(
        &linux.join("Unmuze.desktop"),
        &share.join("applications/Unmuze.desktop"),
        0o644,
    )?;
    install(
        &linux.join("metainfo.xml"),
        &share.join("metainfo/io.github.yappologistic.Unmuze.metainfo.xml"),
        0o644,
    )?;
    install(
        &root.join("LICENSE"),
        &share.join("doc/unmuze/copyright"),
        0o644,
    )?;
    install(
        &root.join("THIRD_PARTY_NOTICES.md"),
        &share.join("doc/unmuze/THIRD_PARTY_NOTICES.md"),
        0o644,
    )?;
    for size in [32, 128, 256, 512] {
        let icon = root.join(format!("assets/icon/{size}.png"));
        install(
            &icon,
            &share.join(format!("icons/hicolor/{size}x{size}/apps/unmuze.png")),
            0o644,
        )?;
    }
    Ok(())
}

/// `dpkg -i`, which the updater of 0.5 runs, does not fetch what is missing. So only what 0.5
/// itself brought along is required; the rest is recommended.
fn deb(
    root: &Path,
    dist: &Path,
    programs: &Programs,
    version: &str,
    glibc: (u32, u32),
    date: &str,
) -> Result {
    let dir = dist.join("work/deb");
    tree(root, &dir, programs, "deb")?;
    // What the files hold, not what they take on this disk.
    let size = output(cmd("du", root).args(["-sk", "--apparent-size"]).arg(&dir))?;
    let size = size.split_whitespace().next().unwrap_or("0");
    let (major, minor) = glibc;
    write(
        &dir.join("DEBIAN/control"),
        format!(
            "Package: unmuze\n\
             Version: {version}\n\
             Architecture: amd64\n\
             Maintainer: Unmuze contributors <unmuze@users.noreply.github.com>\n\
             Section: video\n\
             Priority: optional\n\
             Homepage: https://github.com/yappologistic/Unmuze\n\
             Installed-Size: {size}\n\
             Depends: libc6 (>= {major}.{minor}), libgcc-s1, libxkbcommon0, libwayland-client0\n\
             Recommends: libxkbcommon-x11-0, libvulkan1, mesa-vulkan-drivers, xdg-utils, \
             xdg-desktop-portal, ca-certificates, pkexec | policykit-1\n\
             Description: Save permitted audio and video from a link\n \
             Paste the link of a public video, track or playlist, choose a format, and\n \
             keep a copy on your own computer. There is no account, no server and no\n \
             tracking.\n"
        ),
    )?;
    let out = dist.join(format!("Unmuze_{version}_amd64.deb"));
    run(cmd("dpkg-deb", root)
        .env("SOURCE_DATE_EPOCH", date)
        .args(["--root-owner-group", "-Zxz", "-z9", "--build"])
        .arg(dir)
        .arg(out))
}

fn rpm(root: &Path, dist: &Path, programs: &Programs, version: &str, date: &str) -> Result {
    let dir = dist.join("work/rpm-tree");
    let top = dist.join("work/rpm");
    tree(root, &dir, programs, "rpm")?;
    let define = |name: &str, value: &str| ["--define".to_owned(), format!("{name} {value}")];
    run(cmd("rpmbuild", root)
        .env("SOURCE_DATE_EPOCH", date)
        .args(["-bb", "--quiet", "--target", "x86_64"])
        .args(define("version", version))
        .args(define("tree", &dir.to_string_lossy()))
        .args(define("_topdir", &top.to_string_lossy()))
        .args(define("_binary_payload", "w9.xzdio"))
        .arg("packaging/linux/unmuze.spec"))?;
    let name = format!("unmuze-{version}-1.x86_64.rpm");
    install(
        &top.join("RPMS/x86_64").join(name),
        &dist.join(format!("Unmuze-{version}-1.x86_64.rpm")),
        0o644,
    )
}

/// The runtime program, then a compressed file system: that is all an `AppImage` is.
fn appimage(root: &Path, dist: &Path, programs: &Programs, version: &str, date: &str) -> Result {
    let dir = dist.join("work/appimage");
    let runtime = dist.join("work/runtime");
    let image = dist.join("work/image");
    tree(root, &dir, programs, "appimage")?;
    link("usr/lib/unmuze/unmuze", &dir.join("AppRun"))?;
    link(
        "usr/share/applications/Unmuze.desktop",
        &dir.join("Unmuze.desktop"),
    )?;
    link(
        "usr/share/icons/hicolor/256x256/apps/unmuze.png",
        &dir.join("unmuze.png"),
    )?;
    link("unmuze.png", &dir.join(".DirIcon"))?;

    run(cmd("packaging/linux/appimage-runtime.sh", root).arg(&runtime))?;
    let mut squash = cmd("mksquashfs", root);
    squash.env("SOURCE_DATE_EPOCH", date);
    run(squash.arg(&dir).arg(&image).args([
        "-root-owned",
        "-noappend",
        "-no-xattrs",
        "-quiet",
        "-no-progress",
        "-comp",
        "zstd",
        "-Xcompression-level",
        "22",
        "-b",
        "1M",
    ]))?;
    let mut bytes = fs::read(&runtime).map_err(|error| error.to_string())?;
    bytes.extend(fs::read(&image).map_err(|error| error.to_string())?);
    let out = dist.join(format!("Unmuze_{version}_amd64.AppImage"));
    write(&out, bytes)?;
    crate::run::set_mode(&out, 0o755)
}

/// The newest C library that the two programs ask for. In CI it must not be newer than the
/// oldest system the README promises; a package built at home is for the system it was built on.
fn check_glibc(root: &Path, programs: &Programs) -> Result<(u32, u32)> {
    let mut newest = (2, 0);
    for program in [&programs.app, &programs.core] {
        let headers = output(cmd("objdump", root).arg("-p").arg(program))?;
        newest = newest.max(newest_glibc(&headers));
    }
    fits(newest, std::env::var_os("CI").is_some())
}

fn fits(newest: (u32, u32), for_all: bool) -> Result<(u32, u32)> {
    let (major, minor) = GLIBC_FLOOR;
    if newest <= GLIBC_FLOOR || !for_all {
        return Ok(newest);
    }
    Err(format!(
        "the programs need glibc {}.{}, not {major}.{minor}",
        newest.0, newest.1
    ))
}

/// The "Version References" of a program. A program with packed relocations names a feature, not
/// a version: `GLIBC_ABI_DT_RELR` came with 2.36.
fn newest_glibc(headers: &str) -> (u32, u32) {
    if headers.contains("GLIBC_ABI_DT_RELR") {
        return newest_glibc(&headers.replace("ABI_DT_RELR", "2.36"));
    }
    let versions = headers.split("GLIBC_").skip(1).filter_map(|rest| {
        let end = rest
            .find(|c: char| c != '.' && !c.is_ascii_digit())
            .unwrap_or(rest.len());
        let mut parts = rest.get(..end)?.split('.');
        Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
    });
    versions.max().unwrap_or((2, 0))
}

#[cfg(unix)]
fn link(target: &str, at: &Path) -> Result {
    std::os::unix::fs::symlink(target, at).map_err(|error| format!("{}: {error}", at.display()))
}

#[cfg(not(unix))]
fn link(_: &str, at: &Path) -> Result {
    Err(format!(
        "{}: Linux packages are built on Linux",
        at.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::{GLIBC_FLOOR, fits, newest_glibc};
    use crate::run::read;

    #[test]
    fn a_release_runs_where_the_readme_says() {
        let (major, minor) = GLIBC_FLOOR;
        let readme = read(&crate::root().join("README.md")).unwrap();
        assert!(readme.contains(&format!("glibc {major}.{minor} or newer")));
        assert_eq!(fits((major, minor), true), Ok((major, minor)));
        assert_eq!(fits((major, minor + 1), false), Ok((major, minor + 1)));
        assert!(fits((major, minor + 1), true).is_err());
    }

    #[test]
    fn the_newest_symbol_counts() {
        let headers = "  required from libc.so.6:\n    0x069691b9 0x00 14 GLIBC_2.9\n    \
                       0x069691b4 0x00 02 GLIBC_2.34\n    0x09691a75 0x00 03 GLIBC_2.2.5\n    \
                       0x0963cf85 0x00 11 GLIBC_PRIVATE\n";
        assert_eq!(newest_glibc(headers), (2, 34));
        let packed = format!("{headers}    0x0fd0e42 0x00 05 GLIBC_ABI_DT_RELR\n");
        assert_eq!(newest_glibc(&packed), (2, 36));
        assert_eq!(newest_glibc("nothing"), (2, 0));
    }
}
