//! What the scenes let the core say, held against its source.

use std::collections::BTreeMap;
use std::fs;
use std::iter::Peekable;
use std::str::Chars;

use serde_json::Value;

use super::*;

/// The parts of a text that stand still, in order. `at` is behind its opening quote. A text in
/// a gap of it, as in `"${if one { "item" } else { "items" }}"`, goes to `all` by itself.
fn text(at: &mut Peekable<Chars<'_>>, all: &mut Vec<Vec<String>>) -> Vec<String> {
    let mut parts = vec![String::new()];
    while let Some(c) = at.next() {
        match c {
            '"' => break,
            '\\' => parts.last_mut().unwrap().extend(at.next()),
            '$' => {
                if at.next_if_eq(&'{').is_some() {
                    code(at, all);
                } else {
                    while at.next_if(|c| c.is_alphanumeric() || *c == '_').is_some() {}
                }
                parts.push(String::new());
            }
            c => parts.last_mut().unwrap().push(c),
        }
    }
    parts
}

/// Reads to the brace that ends this block, and puts the texts in it into `all`.
fn code(at: &mut Peekable<Chars<'_>>, all: &mut Vec<Vec<String>>) {
    while let Some(c) = at.next() {
        match c {
            '}' => return,
            '{' => code(at, all),
            '/' if at.peek() == Some(&'/') => while at.next_if(|c| *c != '\n').is_some() {},
            '"' => {
                let parts = text(at, all);
                all.push(parts);
            }
            _ => {}
        }
    }
}

fn is(parts: &[String], text: &str) -> bool {
    let (first, rest) = parts.split_first().unwrap();
    let Some(mut left) = text.strip_prefix(&**first) else {
        return false;
    };
    let Some((last, middle)) = rest.split_last() else {
        return left.is_empty();
    };
    for part in middle {
        let Some((_, after)) = left.split_once(&**part) else {
            return false;
        };
        left = after;
    }
    left.ends_with(&**last)
}

/// Every sentence and label of `now`, and not the figures, or what comes from a person or a site.
fn said(now: &Value, all: &mut Vec<String>) {
    const WORDS: [&str; 5] = ["message", "suggestion", "purpose", "startLabel", "label"];
    match now {
        Value::Array(items) => items.iter().for_each(|item| said(item, all)),
        Value::Object(fields) => {
            for (name, value) in fields {
                match value {
                    Value::String(text) if WORDS.contains(&&**name) => all.push(text.clone()),
                    _ => said(value, all),
                }
            }
        }
        _ => {}
    }
}

/// A picture with words that the core no longer has shows an Unmuze that nobody gets.
#[test]
fn the_core_has_every_text_of_the_scenes() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../core");
    let mut texts = Vec::new();
    for file in fs::read_dir(folder)
        .unwrap()
        .map(|file| file.unwrap().path())
    {
        let name = file.file_name().unwrap().to_str().unwrap();
        let name = name.strip_suffix(".blood");
        if file.is_file() && name.is_some_and(|name| !name.ends_with("_tests")) {
            let source = fs::read_to_string(&file).unwrap();
            code(&mut source.chars().peekable(), &mut texts);
        }
    }
    // Of "$name ($count)" everything would be said.
    let word = |text: &str| {
        text.split(|c: char| !c.is_alphabetic())
            .any(|word| word.len() > 3)
    };
    texts.retain(|parts| parts.iter().any(|part| word(part)));
    assert!(texts.len() > 300, "{} texts", texts.len());

    let mut unknown = BTreeMap::new();
    for (name, scene) in scenes::ALL.iter().copied() {
        let mut state = State::new();
        scene(&mut state);
        let core = &state.core;
        let mut all = Vec::new();
        for part in [
            serde_json::to_value(&*core.draft),
            serde_json::to_value(&*core.queue),
            serde_json::to_value(&*core.tools),
            serde_json::to_value(&*core.update),
            serde_json::to_value(core.settings.as_deref()),
            serde_json::to_value(&*core.library),
            serde_json::to_value(&state.notice),
        ] {
            said(&part.unwrap(), &mut all);
        }
        all.retain(|said| word(said) && !texts.iter().any(|parts| is(parts, said)));
        unknown.extend(all.into_iter().map(|said| (said, name)));
    }
    assert!(unknown.is_empty(), "{unknown:#?}");
}
