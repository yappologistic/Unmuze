//! Names from elsewhere, which can run from right to left in a page that does not.

use rune::{Color, Direction, El, TextStyle};

use crate::widgets::{line, words};

/// A name in one line. It reads in its own direction and still begins at the edge that the names
/// above and below it begin at.
pub(super) fn name(text: &str, font: TextStyle, ink: Color) -> El {
    hugging(line(text, font, ink))
}

/// The same for any text: it is no wider than its words.
fn hugging(text: El) -> El {
    rune::row()
        .w_full()
        .min_w(0.0)
        .child(text.min_w(0.0).shrink())
}

/// The name of what a page or a card is about, over up to `lines` lines. A word that is longer
/// than a line, as German has them, goes on in the next.
pub(super) fn title(text: &str, font: TextStyle, ink: Color, lines: usize) -> El {
    let text = words(text, font, ink)
        .wrap_anywhere()
        .max_lines(lines)
        .help_when_truncated(text)
        .role("heading");
    hugging(text)
}

/// Facts beside each other. Each is closed off, so that an Arabic one does not turn round the
/// others.
pub(super) fn facts<'a>(
    parts: impl IntoIterator<Item = &'a str>,
    font: TextStyle,
    ink: Color,
) -> El {
    line(joined(parts), font, ink).dir(Direction::Ltr)
}

fn joined<'a>(parts: impl IntoIterator<Item = &'a str>) -> String {
    const ISOLATE: char = '\u{2068}';
    const END: char = '\u{2069}';
    let mut text = String::new();
    for part in parts.into_iter().filter(|part| !part.is_empty()) {
        if !text.is_empty() {
            text.push_str(" · ");
        }
        if part.is_ascii() {
            text.push_str(part);
        } else {
            text.push(ISOLATE);
            text.push_str(part);
            text.push(END);
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arabic_name_is_closed_off_and_an_empty_one_leaves_no_dot() {
        assert_eq!(joined(["", "MP3", "", "3:41"]), "MP3 · 3:41");
        assert_eq!(joined(["ليلى", "MP3"]), "\u{2068}ليلى\u{2069} · MP3");
        assert_eq!(joined([]), "");
    }
}
