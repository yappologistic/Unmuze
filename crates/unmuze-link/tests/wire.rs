//! Both sides of the line read the same words.
//!
//! `core/fixtures` holds one message a line. The core's tests read the same files, so a field
//! that is renamed on one side alone fails on the other.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    reason = "a test stops where it is"
)]

use std::collections::BTreeSet;
use std::fmt::Debug;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use unmuze_link::protocol::{Event, Msg};

const MESSAGES: &str = include_str!("../../../core/fixtures/messages.jsonl");
const EVENTS: &str = include_str!("../../../core/fixtures/events.jsonl");

/// Reads every line, writes it again and expects the same bytes. Gives back the words of
/// all variants and all plain values it saw.
fn round_trip<T: DeserializeOwned + Serialize + Debug + PartialEq>(
    lines: &str,
) -> BTreeSet<String> {
    let mut words = BTreeSet::new();
    for (at, line) in lines.lines().enumerate() {
        let read: T = serde_json::from_str(line)
            .unwrap_or_else(|error| panic!("line {}: {error}\n{line}", at + 1));
        assert_eq!(
            serde_json::to_string(&read).unwrap(),
            line,
            "line {}",
            at + 1
        );
        match serde_json::from_str(line).unwrap() {
            Value::String(word) => words.insert(word),
            Value::Object(object) => {
                let word = object.keys().next().unwrap().clone();
                // Host calls and replies have variants of their own.
                for inner in ["call", "reply"] {
                    match object[&word].get(inner) {
                        Some(Value::String(inner)) => words.insert(format!("{word}.{inner}")),
                        Some(Value::Object(inner)) => {
                            words.insert(format!("{word}.{}", inner.keys().next().unwrap()))
                        }
                        _ => false,
                    };
                }
                words.insert(word)
            }
            other => panic!("line {} is no message: {other}", at + 1),
        };
    }
    words
}

/// The words serde would accept, taken from its own complaint about one it does not know.
fn variants<T: DeserializeOwned + Debug>(json: &str) -> BTreeSet<String> {
    let error = serde_json::from_str::<T>(json).unwrap_err().to_string();
    let (_, list) = error.split_once("expected one of ").expect(&error);
    list.split('`')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn missing(all: &BTreeSet<String>, seen: &BTreeSet<String>, prefix: &str) -> Vec<String> {
    all.iter()
        .map(|word| format!("{prefix}{word}"))
        .filter(|word| !seen.contains(word))
        .collect()
}

#[test]
fn messages_read_the_same_on_both_sides() {
    let seen = round_trip::<Msg>(MESSAGES);
    assert_eq!(missing(&variants::<Msg>("\"?\""), &seen, ""), [""; 0]);
    let replies = variants::<Msg>(r#"{"host":{"id":1,"reply":"?"}}"#);
    assert_eq!(missing(&replies, &seen, "host."), [""; 0]);
}

#[test]
fn events_read_the_same_on_both_sides() {
    let seen = round_trip::<Event>(EVENTS);
    assert_eq!(missing(&variants::<Event>("\"?\""), &seen, ""), [""; 0]);
    let calls = variants::<Event>(r#"{"host":{"id":1,"call":"?"}}"#);
    assert_eq!(missing(&calls, &seen, "host."), [""; 0]);
}

/// A window that is one step behind the core still reads the rest of the section.
#[test]
fn a_field_from_the_future_is_ignored() {
    let line = EVENTS
        .lines()
        .find(|line| line.starts_with(r#"{"progress":{"#))
        .unwrap();
    let newer = line.replacen("{\"progress\":{", "{\"progress\":{\"new\":[1],", 1);
    let read = |line: &str| serde_json::from_str::<Event>(line).unwrap();
    assert_eq!(read(&newer), read(line));
}
