//! Which key does what, and what of a pasted text is a link.

use rune::{Key, KeyEvent};

use crate::app::Page;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Go(Page),
    /// To the search field of the library.
    Search,
    /// To the link field.
    Link,
    /// The field that finds everything.
    Palette,
    /// The names of the places come or go.
    Names,
    /// Escape: the message at the foot goes. What is open closes by itself.
    Close,
}

/// What a key means to the window as a whole.
pub(crate) fn command(event: &KeyEvent) -> Option<Command> {
    let mods = event.mods;
    if event.key == Key::Escape && !mods.cmd && !mods.shift && !mods.alt {
        return Some(Command::Close);
    }
    if mods.shift || mods.alt {
        return None;
    }
    let is = |c| event.is_command(c);
    if is(',') {
        return Some(Command::Go(Page::Settings));
    }
    if is('f') {
        return Some(Command::Search);
    }
    if is('k') {
        return Some(Command::Palette);
    }
    if is('l') {
        return Some(Command::Link);
    }
    if is('b') {
        return Some(Command::Names);
    }
    ('1'..='5')
        .zip(Page::ALL)
        .find_map(|(digit, page)| is(digit).then_some(Command::Go(page)))
}

/// What a key does that is written like `Ctrl K`.
#[cfg(test)]
pub(crate) fn written(keys: &str) -> Option<Command> {
    let key = keys.strip_prefix("Ctrl ")?.to_lowercase().parse().ok()?;
    let mods = rune::Mods {
        cmd: true,
        ..rune::Mods::default()
    };
    command(&KeyEvent {
        key: Key::Command(key),
        mods,
    })
}

/// The most of a text that is searched for a link. A dropped page can be megabytes.
const LONGEST: usize = 16 * 1024;

/// The first web address in a text, up to the first space.
pub(crate) fn link_in(text: &str) -> Option<String> {
    let mut end = text.len().min(LONGEST);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.get(..end)?
        .split(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"'))
        .find(|word| is_web(word))
        .map(str::to_owned)
}

pub(crate) fn is_web(address: &str) -> bool {
    ["https://", "http://"].iter().any(|scheme| {
        address
            .get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

#[cfg(test)]
mod tests {
    use rune::Mods;

    use super::*;

    fn press(key: Key, cmd: bool) -> KeyEvent {
        KeyEvent {
            key,
            mods: Mods {
                cmd,
                ..Mods::default()
            },
        }
    }

    fn with_command(c: char) -> KeyEvent {
        press(Key::Command(c), true)
    }

    #[test]
    fn numbers_go_to_the_pages_in_their_order() {
        for (digit, page) in ('1'..='9').zip(Page::ALL) {
            assert_eq!(command(&with_command(digit)), Some(Command::Go(page)));
        }
        assert_eq!(command(&with_command('6')), None);
    }

    #[test]
    fn letters_alone_are_for_typing() {
        for c in "12345bfkl,".chars() {
            assert_eq!(command(&press(Key::Text(c.into()), false)), None, "{c}");
        }
    }

    #[test]
    fn the_other_shortcuts_do_what_help_says() {
        for (c, then) in [
            ('f', Some(Command::Search)),
            ('k', Some(Command::Palette)),
            ('l', Some(Command::Link)),
            ('b', Some(Command::Names)),
            (',', Some(Command::Go(Page::Settings))),
            // A paste stays a paste.
            ('v', None),
        ] {
            assert_eq!(command(&with_command(c)), then, "{c}");
        }
        assert_eq!(command(&press(Key::Escape, false)), Some(Command::Close));
    }

    #[test]
    fn a_link_is_found_in_what_people_copy() {
        for (text, link) in [
            ("https://youtu.be/x", Some("https://youtu.be/x")),
            ("  HTTPS://YouTu.be/x \n", Some("HTTPS://YouTu.be/x")),
            (
                "Look: https://a.example/b?c=d#e and more",
                Some("https://a.example/b?c=d#e"),
            ),
            ("<a href=\"http://a.example/\">", Some("http://a.example/")),
            ("no link", None),
            ("", None),
            ("ftp://a.example", None),
            ("жжжж", None),
        ] {
            assert_eq!(link_in(text).as_deref(), link, "{text}");
        }
    }

    #[test]
    fn a_huge_text_is_not_read_to_its_end() {
        let text = format!("{} https://a.example", "ж".repeat(LONGEST));
        assert_eq!(link_in(&text), None);
    }
}
