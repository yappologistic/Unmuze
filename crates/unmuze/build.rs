//! Gives the Windows program its icon, its version and a manifest. The linker takes them as a
//! `.res` file, a plain list of records, so writing one here saves a dependency and a search for
//! the resource compiler of the Windows SDK.

#![expect(
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a build stops at what is wrong, and says so"
)]

use std::path::Path;
use std::{env, fs};

const ICON: &str = "../../assets/icon/unmuze.ico";

/// Sharp on every display, the system dialogs of today, paths longer than 260 characters, UTF-8,
/// and no wish for more rights.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <dependency><dependentAssembly>
    <assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
      processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>
  </dependentAssembly></dependency>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3"><windowsSettings>
    <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    <longPathAware xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">true</longPathAware>
    <activeCodePage xmlns="http://schemas.microsoft.com/SMI/2019/WindowsSettings">UTF-8</activeCodePage>
  </windowsSettings></application>
</assembly>
"#;

const TYPE_ICON: u16 = 3;
const TYPE_ICON_GROUP: u16 = 14;
const TYPE_VERSION: u16 = 16;
const TYPE_MANIFEST: u16 = 24;

fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={ICON}");
    let windows = env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows");
    let msvc = env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if !(windows && msvc) {
        return;
    }
    let version = env::var("CARGO_PKG_VERSION").expect("cargo sets the version");
    let icon = fs::read(ICON).expect("the icon is in assets/");
    let out = env::var("OUT_DIR").expect("cargo sets the folder");
    let file = Path::new(&out).join("unmuze.res");
    fs::write(&file, resources(&icon, &version)).expect("the folder is ours");
    println!("cargo::rustc-link-arg-bins={}", file.display());
}

fn resources(icon: &[u8], version: &str) -> Vec<u8> {
    // The empty record that every such file starts with.
    let mut res = record(0, 0, &[]);
    // An .ico starts with a header and 16 bytes on each picture. In a program the last 4 of
    // those, the place in the file, become a 2 byte resource number.
    let (header, rest) = icon.split_at(6);
    let mut group = header.to_vec();
    let pictures = usize::from(u16::from_le_bytes([header[4], header[5]]));
    for (index, entry) in rest.as_chunks::<16>().0.iter().take(pictures).enumerate() {
        let number = u16::try_from(index + 1).expect("an icon has few pictures");
        let word = |at: usize| {
            let bytes = entry[at..at + 4].try_into().expect("four bytes");
            usize::try_from(u32::from_le_bytes(bytes)).expect("a small file")
        };
        res.extend(record(
            TYPE_ICON,
            number,
            &icon[word(12)..word(12) + word(8)],
        ));
        group.extend_from_slice(&entry[..12]);
        group.extend(number.to_le_bytes());
    }
    res.extend(record(TYPE_ICON_GROUP, 1, &group));
    res.extend(record(TYPE_VERSION, 1, &version_info(version)));
    res.extend(record(TYPE_MANIFEST, 1, MANIFEST.as_bytes()));
    res
}

/// A resource with a numbered type and name, in US English.
fn record(kind: u16, name: u16, data: &[u8]) -> Vec<u8> {
    let size = u32::try_from(data.len()).expect("a small resource");
    let mut bytes = Vec::new();
    bytes.extend(size.to_le_bytes());
    bytes.extend(32_u32.to_le_bytes());
    for number in [0xffff, kind, 0xffff, name] {
        bytes.extend(number.to_le_bytes());
    }
    let language: u16 = if kind == 0 { 0 } else { 0x0409 };
    bytes.extend([0; 6]);
    bytes.extend(language.to_le_bytes());
    bytes.extend([0; 8]);
    bytes.extend_from_slice(data);
    pad(&mut bytes);
    bytes
}

fn pad(bytes: &mut Vec<u8>) {
    bytes.resize(bytes.len().next_multiple_of(4), 0);
}

/// What the properties of the file show.
fn version_info(version: &str) -> Vec<u8> {
    let mut numbers = version
        .split(['.', '-'])
        .map(|part| part.parse().unwrap_or(0));
    let [major, minor, patch]: [u32; 3] = std::array::from_fn(|_| numbers.next().unwrap_or(0));
    let mut fixed = Vec::new();
    let number = [major << 16 | minor, patch << 16];
    let windows_program = [0x3f, 0, 0x0004_0004, 1, 0, 0, 0];
    for word in [0xfeef_04bd, 0x0001_0000]
        .into_iter()
        .chain(number)
        .chain(number)
        .chain(windows_program)
    {
        fixed.extend(word.to_le_bytes());
    }
    let strings = [
        ("CompanyName", "Unmuze contributors"),
        ("FileDescription", "Unmuze"),
        ("FileVersion", version),
        ("LegalCopyright", "MIT licence"),
        ("OriginalFilename", "unmuze.exe"),
        ("ProductName", "Unmuze"),
        ("ProductVersion", version),
    ]
    .map(|(key, value)| {
        let length = value.encode_utf16().count() + 1;
        block(key, length, true, &wide(value), &[])
    });
    let table = block("040904b0", 0, true, &[], &strings);
    let strings = block("StringFileInfo", 0, true, &[], &[table]);
    let language = [0x09, 0x04, 0xb0, 0x04];
    let translation = block("Translation", language.len(), false, &language, &[]);
    let variables = block("VarFileInfo", 0, true, &[], &[translation]);
    block(
        "VS_VERSION_INFO",
        fixed.len(),
        false,
        &fixed,
        &[strings, variables],
    )
}

/// One node of the version's tree: lengths, a name, a value and the nodes under it.
fn block(name: &str, length: usize, text: bool, value: &[u8], children: &[Vec<u8>]) -> Vec<u8> {
    let short = |number: usize| u16::try_from(number).expect("a short text").to_le_bytes();
    let mut bytes = vec![0; 2];
    bytes.extend(short(length));
    bytes.extend(short(usize::from(text)));
    bytes.extend(wide(name));
    pad(&mut bytes);
    bytes.extend_from_slice(value);
    for child in children {
        pad(&mut bytes);
        bytes.extend_from_slice(child);
    }
    let whole = short(bytes.len());
    bytes[..2].copy_from_slice(&whole);
    bytes
}

fn wide(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect()
}
