//! `THIRD_PARTY_NOTICES.md`, written from the dependencies that end up in the packages.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::Result;
use crate::run::{self, cmd, output, read};

const TARGETS: [&str; 3] = [
    "x86_64-unknown-linux-gnu",
    "x86_64-pc-windows-msvc",
    "aarch64-apple-darwin",
];
const FILE: &str = "THIRD_PARTY_NOTICES.md";
/// What does not come as a crate, kept by hand, and the licences that go with it.
const BY_HAND: &str = "packaging/notices.md";
const LICENCES: &str = "packaging/licences";

pub(crate) fn write(root: &Path) -> Result {
    run::write(&root.join(FILE), notices(root)?)?;
    println!("notices: {FILE}");
    Ok(())
}

pub(crate) fn check(root: &Path) -> Result {
    if read(&root.join(FILE))? == notices(root)? {
        Ok(())
    } else {
        Err(format!(
            "{FILE}: the dependencies changed; run `cargo xtask notices`"
        ))
    }
}

struct Crate {
    name: String,
    version: String,
    license: String,
    page: String,
    dir: PathBuf,
}

fn notices(root: &Path) -> Result<String> {
    let mut texts = Texts::default();
    // Crates of one project share licence and version; they share an entry too.
    let mut entries: BTreeMap<_, Vec<String>> = BTreeMap::new();
    for package in shipped(root)?.into_values() {
        let terms = terms(&package, &mut texts)?;
        let entry = entries.entry((package.page, package.version, terms));
        entry.or_default().push(package.name);
    }
    let mut list = String::new();
    for ((page, version, terms), names) in &entries {
        let _ = writeln!(
            list,
            "- **{}** {version}, <{page}>{terms}",
            names.join(", ")
        );
    }
    let by_hand = read(&root.join(BY_HAND))?;
    Ok(format!(
        "{}\n## Libraries in the app\n\n{list}\n## Licence texts\n{}{}",
        by_hand.trim_start(),
        texts.shown(),
        by_hand_texts(root)?
    ))
}

/// The licence of a crate, where its text stands, and who wrote it: one line each.
fn terms(package: &Crate, texts: &mut Texts) -> Result<String> {
    let mut holders = BTreeSet::new();
    let mut used = BTreeSet::new();
    for file in license_files(package)? {
        let text = fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        let (lines, body) = split_copyright(&String::from_utf8_lossy(&text));
        holders.extend(lines);
        used.insert(texts.number(body));
    }
    let used = used.iter().map(|at| format!("[{at}](#text-{at})"));
    let used = used.collect::<Vec<_>>().join(", ");
    let mut terms = format!("\n  - {}, text {used}", package.license);
    for holder in holders {
        let _ = write!(terms, "\n  - {holder}");
    }
    Ok(terms)
}

fn by_hand_texts(root: &Path) -> Result<String> {
    let mut files: Vec<PathBuf> = fs::read_dir(root.join(LICENCES))
        .map_err(|error| format!("{LICENCES}: {error}"))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .collect();
    files.sort();
    let mut shown = String::new();
    for file in files {
        let title = file.file_stem().unwrap_or_default().to_string_lossy();
        shown.push_str(&block(&title, read(&file)?.trim_end()));
    }
    Ok(shown)
}

fn block(title: &str, text: &str) -> String {
    format!("\n### {title}\n\n```text\n{text}\n```\n")
}

/// The crates that are linked into the app on any system: no build tools, no test helpers and no
/// macros, whose own code stays in the compiler.
fn shipped(root: &Path) -> Result<BTreeMap<String, Crate>> {
    let mut shipped = BTreeMap::new();
    for target in TARGETS {
        let text = output(cmd("cargo", root).args([
            "metadata",
            "--format-version=1",
            "--locked",
            "--filter-platform",
            target,
        ]))?;
        let metadata: Value = serde_json::from_str(&text).map_err(|error| error.to_string())?;
        let found = linked(&metadata).into_iter().map(describe);
        shipped.extend(found.map(|of| (format!("{} {}", of.name, of.version), of)));
    }
    Ok(shipped)
}

/// The crates of others that end up in the app, by the names and links in cargo's list.
fn linked(metadata: &Value) -> Vec<&Value> {
    let packages = by_id(list(metadata, "packages"));
    let nodes = by_id(list(&metadata["resolve"], "nodes"));
    let app = packages
        .iter()
        .filter(|(_, package)| package["name"] == "unmuze" && package["source"].is_null());
    let mut todo: Vec<&str> = app.map(|(id, _)| *id).collect();
    let mut seen = BTreeMap::new();
    while let Some(id) = todo.pop() {
        let (Some(package), Some(node)) = (packages.get(id), nodes.get(id)) else {
            continue;
        };
        if !is_macro(package) && seen.insert(id, *package).is_none() {
            let deps = list(node, "deps").filter(|dep| is_linked(dep));
            todo.extend(deps.filter_map(|dep| dep["pkg"].as_str()));
        }
    }
    let found = seen.into_values();
    found.filter(|of| !of["source"].is_null()).collect()
}

fn by_id<'a>(items: impl Iterator<Item = &'a Value>) -> HashMap<&'a str, &'a Value> {
    items
        .filter_map(|item| Some((item["id"].as_str()?, item)))
        .collect()
}

fn list<'a>(value: &'a Value, key: &str) -> impl Iterator<Item = &'a Value> + use<'a> {
    value
        .get(key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
}

fn is_macro(package: &Value) -> bool {
    list(package, "targets").any(|target| list(target, "kind").any(|kind| kind == "proc-macro"))
}

fn is_linked(dep: &Value) -> bool {
    list(dep, "dep_kinds").any(|kind| kind["kind"].is_null())
}

fn describe(package: &Value) -> Crate {
    let text = |key: &str| package[key].as_str().unwrap_or_default().to_owned();
    // A crate straight from a repository often does not say which; its source does.
    let source = text("source");
    let page = if let Some(git) = source.strip_prefix("git+") {
        git.split(['?', '#']).next().unwrap_or_default().to_owned()
    } else if let Some(page) = package.get("repository").and_then(Value::as_str) {
        page.trim_end_matches('/')
            .trim_end_matches(".git")
            .to_owned()
    } else {
        format!("https://crates.io/crates/{}", text("name"))
    };
    let dir = Path::new(package["manifest_path"].as_str().unwrap_or_default());
    Crate {
        name: text("name"),
        version: text("version"),
        license: text("license"),
        page,
        dir: dir.parent().unwrap_or(dir).to_path_buf(),
    }
}

/// The licence files to pass on. Where the author leaves the choice, the MIT text is enough: it
/// is the shortest. A crate of a bigger repository may keep its licence at the top of that.
fn license_files(package: &Crate) -> Result<Vec<PathBuf>> {
    let mut dir = package.dir.as_path();
    let mut found = Vec::new();
    for _ in 0..3 {
        let entries = fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))?;
        found = entries
            .filter_map(|entry| Some(entry.ok()?.path()))
            .filter(|path| path.is_file() && is_license(path))
            .collect();
        if !found.is_empty() {
            break;
        }
        dir = dir.parent().unwrap_or(dir);
    }
    if found.is_empty() {
        return Err(format!(
            "{} {}: no licence file",
            package.name, package.version
        ));
    }
    found.sort();
    let choice = package.license.contains(" OR ") && !package.license.contains(" AND ");
    if choice && let Some(mit) = found.iter().find(|path| name(path).contains("MIT")) {
        return Ok(vec![mit.clone()]);
    }
    Ok(found)
}

fn is_license(path: &Path) -> bool {
    let name = name(path);
    [
        "LICENSE",
        "LICENCE",
        "COPYING",
        "COPYRIGHT",
        "NOTICE",
        "UNLICENSE",
    ]
    .iter()
    .any(|start| name.starts_with(start))
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_uppercase()
}

/// The lines that name the authors, and the text that is the same for everybody who uses it.
/// Only short licences are taken apart: a long one has such lines in the middle of a sentence.
fn split_copyright(text: &str) -> (Vec<String>, String) {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    if text.lines().count() > 60 {
        return (Vec::new(), text.trim().to_owned());
    }
    let (holders, body): (Vec<&str>, Vec<&str>) = text.lines().partition(|line| {
        let line = line.trim().to_lowercase();
        line.starts_with("copyright (c)")
            || line.starts_with("copyright ©")
            || line.starts_with("copyright 2")
    });
    let holders = holders
        .iter()
        .map(|line| line.trim().replace(['<', '>'], ""))
        .collect();
    (holders, body.join("\n").trim().to_owned())
}

/// Every licence text once.
#[derive(Default)]
struct Texts {
    texts: Vec<String>,
    numbers: HashMap<String, usize>,
}

impl Texts {
    /// Line breaks, quotes and a title differ between copies of the same licence.
    fn number(&mut self, text: String) -> usize {
        let mut key = text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase()
            .replace("''", "\"")
            .replace("``", "\"");
        for title in [
            "# mit license",
            "the mit license (mit)",
            "mit license",
            "the mit license",
        ] {
            if let Some(rest) = key.strip_prefix(title) {
                key = rest.trim_start().into();
            }
        }
        let next = self.texts.len() + 1;
        let number = *self.numbers.entry(key).or_insert(next);
        if number == next {
            self.texts.push(text);
        }
        number
    }

    fn shown(&self) -> String {
        let texts = self.texts.iter().zip(1..);
        texts
            .map(|(text, number)| block(&format!("Text {number}"), text))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_of_one_licence_are_one_text() {
        let mut texts = Texts::default();
        let (first, body) =
            split_copyright("MIT License\n\nCopyright (c) 2020 A <a@b.c>\n\nPermission is\nhereby");
        assert_eq!(first, ["Copyright (c) 2020 A a@b.c"]);
        assert_eq!(texts.number(body), 1);
        let (second, body) = split_copyright(
            "The MIT License (MIT)\r\nCopyright (c) 2021 B\r\nPermission is hereby\r\n",
        );
        assert_eq!(second, ["Copyright (c) 2021 B"]);
        assert_eq!(texts.number(body), 1);
        assert_eq!(texts.number("Something else".into()), 2);
        assert_eq!(texts.shown().matches("```text").count(), 2);
    }

    #[test]
    fn a_long_licence_stays_whole() {
        let long = format!("Copyright (c) 2020 A\n{}", "line\n".repeat(80));
        let (holders, body) = split_copyright(&long);
        assert_eq!(holders.len(), 0);
        assert!(body.starts_with("Copyright (c) 2020 A"));
    }
}
