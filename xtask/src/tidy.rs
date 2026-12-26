//! Rules for the whole repository that no compiler checks.

use std::fs;
use std::path::{Path, PathBuf};

use crate::Result;
use crate::notices;
use crate::run::{cmd, output, read};

/// Longer source files are split, or say why not: `// Long file: <reason>` near the top.
const MAX_LINES: usize = 900;
/// Every clone pays for a big file for ever.
const MAX_BYTES: u64 = 600 * 1024;
/// Written in two parts so that this file passes its own rule.
const UNFINISHED: [&str; 3] = [
    concat!("TO", "DO"),
    concat!("FIX", "ME"),
    concat!("X", "XX"),
];
const EM_DASH: char = '\u{2014}';
/// What a build leaves behind, and what no review can read.
const BUILT: [&str; 18] = [
    "a", "app", "appimage", "deb", "dll", "dmg", "dylib", "exe", "lib", "msi", "o", "obj", "pdb",
    "rlib", "rpm", "so", "wasm", "zip",
];

pub(crate) fn tidy(root: &Path) -> Result {
    let mut found = Vec::new();
    for path in files(root)? {
        let full = root.join(&path);
        // A file that git still lists may be deleted already.
        let Ok(about) = fs::metadata(&full) else {
            continue;
        };
        check_file(&path, about.len(), &mut found);
        let bytes = fs::read(&full).map_err(|error| format!("{}: {error}", path.display()))?;
        if let Ok(text) = std::str::from_utf8(&bytes) {
            check_text(&path, text, &mut found);
        }
    }
    check_versions(root, &mut found)?;
    check_core(&read(&root.join("core/package.blood"))?, &mut found);
    if let Err(message) = notices::check(root) {
        found.push(message);
    }
    if found.is_empty() {
        println!("tidy: ok");
        return Ok(());
    }
    Err(format!("{} untidy\n  {}", found.len(), found.join("\n  ")))
}

/// Everything git has or would add.
fn files(root: &Path) -> Result<Vec<PathBuf>> {
    let list = output(cmd("git", root).args([
        "ls-files",
        "--cached",
        "--others",
        "--exclude-standard",
        "--deduplicate",
        "-z",
    ]))?;
    Ok(list.split_terminator('\0').map(PathBuf::from).collect())
}

fn check_file(path: &Path, bytes: u64, found: &mut Vec<String>) {
    let shown = path.display();
    if bytes > MAX_BYTES {
        found.push(format!(
            "{shown}: {} KB, the limit is {}",
            bytes / 1024,
            MAX_BYTES / 1024
        ));
    }
    if path
        .extension()
        .is_some_and(|ext| BUILT.contains(&ext.to_ascii_lowercase().to_string_lossy().as_ref()))
    {
        found.push(format!(
            "{shown}: something built does not belong in the repository"
        ));
    }
}

fn check_text(path: &Path, text: &str, found: &mut Vec<String>) {
    let shown = path.display();
    // Generated, or in the words of others.
    let ours = !["Cargo.lock", "THIRD_PARTY_NOTICES.md"]
        .iter()
        .any(|name| path.ends_with(name));
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        if ours && line.contains(EM_DASH) {
            found.push(format!(
                "{shown}:{number}: an em dash; use a comma, a colon or a full stop"
            ));
        }
        if ours && let Some(word) = UNFINISHED.iter().find(|word| has_word(line, word)) {
            found.push(format!(
                "{shown}:{number}: {word}; finish it, or open an issue"
            ));
        }
    }
    let source = path
        .extension()
        .is_some_and(|ext| ext == "rs" || ext == "blood");
    let lines = text.lines().count();
    if source && lines > MAX_LINES && !text.lines().take(40).any(gives_reason) {
        found.push(format!(
            "{shown}: {lines} lines; split it, or say why in `// Long file: ...`"
        ));
    }
}

fn gives_reason(line: &str) -> bool {
    line.trim_start_matches(['/', '!', ' '])
        .strip_prefix("Long file:")
        .is_some_and(|why| !why.trim().is_empty())
}

fn has_word(line: &str, word: &str) -> bool {
    line.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|part| part == word)
}

/// The version in the root manifest is the one that counts. The packages take it from there;
/// these files name it a second time.
fn check_versions(root: &Path, found: &mut Vec<String>) -> Result {
    let version = version(root)?;
    let core = read(&root.join("core/package.blood"))?;
    if !core.contains(&format!("version: \"{version}\"")) {
        found.push(format!("core/package.blood: its version is not {version}"));
    }
    let toolchain = read(&root.join(".github/actions/setup-blood/action.yml"))?;
    if let Some(blood) = field(&core, "toolchain:")
        && !toolchain.contains(&format!("BLOOD_VERSION: \"{blood}\""))
    {
        found.push(format!(
            ".github/actions/setup-blood/action.yml: it does not install Blood {blood}"
        ));
    }
    if !read(&root.join("packaging/linux/metainfo.xml"))?
        .contains(&format!("<release version=\"{version}\""))
    {
        found.push(format!(
            "packaging/linux/metainfo.xml: no release {version}"
        ));
    }
    if crate::release::section(&read(&root.join("CHANGELOG.md"))?, &version).is_none() {
        found.push(format!(
            "CHANGELOG.md: no `## {version}` with text under it"
        ));
    }
    Ok(())
}

/// The core has no network: the window fetches for it. The compiler holds the core to its
/// manifest, and this holds the manifest to the promise.
fn check_core(manifest: &str, found: &mut Vec<String>) {
    let code = manifest
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default());
    if code
        .flat_map(|line| line.split([',', '[', ']', ' ']))
        .any(|cap| cap == ".Net")
    {
        found.push("core/package.blood: the core must not ask for the network".into());
    }
}

/// The value in quotes after `name`.
fn field(text: &str, name: &str) -> Option<String> {
    let line = text
        .lines()
        .find_map(|line| line.trim().strip_prefix(name))?;
    line.split('"').nth(1).map(str::to_owned)
}

/// The version of the app, from the root manifest.
pub(crate) fn version(root: &Path) -> Result<String> {
    let manifest = read(&root.join("Cargo.toml"))?;
    let package = manifest
        .split("[workspace.package]")
        .nth(1)
        .unwrap_or_default();
    field(package, "version =").ok_or_else(|| "Cargo.toml: no version".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::run::{Folder, write};

    const NOTHING: [&str; 0] = [];

    fn text(path: &str, text: &str) -> Vec<String> {
        let mut found = Vec::new();
        check_text(Path::new(path), text, &mut found);
        found
    }

    #[test]
    fn finds_what_does_not_belong_and_names_the_line() {
        let unfinished = format!("ok\n// {}: later", UNFINISHED[0]);
        assert_eq!(text("a.rs", &unfinished).len(), 1);
        assert!(text("a.rs", &unfinished)[0].starts_with("a.rs:2:"));
        assert_eq!(text("a.md", &format!("this {EM_DASH} that")).len(), 1);
    }

    #[test]
    fn leaves_plain_text_alone() {
        assert_eq!(text("a.md", "TODOS and a - b, xxxl"), NOTHING);
        let quoted = format!("MIT {EM_DASH} {}", UNFINISHED[0]);
        assert_eq!(text("THIRD_PARTY_NOTICES.md", &quoted), NOTHING);
    }

    #[test]
    fn a_long_file_needs_a_reason() {
        let long = "x\n".repeat(MAX_LINES + 1);
        assert_eq!(text("a.rs", &long).len(), 1);
        assert_eq!(text("a.blood", &format!("// Long file:\n{long}")).len(), 1);
        assert_eq!(
            text("a.blood", &format!("// Long file: one table\n{long}")),
            NOTHING
        );
        // Near the top, where a reader starts.
        let late = format!("{}// Long file: one table\n{long}", "x\n".repeat(40));
        assert_eq!(text("a.rs", &late).len(), 1);
        assert_eq!(text("a.md", &long), NOTHING);
        assert_eq!(text("a.rs", &"x\n".repeat(MAX_LINES)), NOTHING);
    }

    #[test]
    fn big_and_built_files_stay_out() {
        let file = |path: &str, bytes| {
            let mut found = Vec::new();
            check_file(Path::new(path), bytes, &mut found);
            found.len()
        };
        assert_eq!(file("a.png", MAX_BYTES), 0);
        assert_eq!(file("a.png", MAX_BYTES + 1), 1);
        assert_eq!(file("a/unmuze.EXE", 1), 1);
        assert_eq!(file("exe", 1), 0);
    }

    /// Each file that names a version is found out when it names another one.
    #[test]
    fn all_versions_are_the_same() {
        let root = crate::root();
        let folder = Folder::new("versions");
        let version = version(&root).unwrap();
        let core = read(&root.join("core/package.blood")).unwrap();
        let blood = field(&core, "toolchain:").unwrap();
        let files = [
            ("core/package.blood", &version),
            ("packaging/linux/metainfo.xml", &version),
            ("CHANGELOG.md", &version),
            (".github/actions/setup-blood/action.yml", &blood),
        ];
        let untidy = || {
            let mut found = Vec::new();
            check_versions(&folder.0, &mut found).unwrap();
            found
        };
        for name in files.map(|(name, _)| name).iter().chain(&["Cargo.toml"]) {
            write(&folder.0.join(name), read(&root.join(name)).unwrap()).unwrap();
        }
        assert_eq!(untidy(), NOTHING);
        for (name, number) in files {
            let text = read(&root.join(name)).unwrap();
            write(&folder.0.join(name), text.replace(number.as_str(), "9.9.9")).unwrap();
            let found = untidy();
            assert!(found.len() == 1 && found[0].starts_with(name), "{found:?}");
            write(&folder.0.join(name), text).unwrap();
        }
    }

    #[test]
    fn the_core_gets_no_network() {
        let check = |manifest: &str| {
            let mut found = Vec::new();
            check_core(manifest, &mut found);
            found.len()
        };
        assert_eq!(check("caps: [.Fs, .Net, .Env]"), 1);
        assert_eq!(check("caps: [.Net]"), 1);
        assert_eq!(check("// no .Net here\ncaps: [.Fs, .Env]"), 0);
    }

    #[test]
    fn reads_values_in_quotes() {
        assert_eq!(
            field("a: 1\n  toolchain: \"0.0.22\"\n", "toolchain:").as_deref(),
            Some("0.0.22")
        );
        assert_eq!(field("a: 1", "toolchain:"), None);
        assert_eq!(version(&crate::root()).unwrap().split('.').count(), 3);
    }
}
