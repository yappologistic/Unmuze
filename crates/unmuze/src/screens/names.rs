//! Names from elsewhere, which can run from right to left in a page that does not.

use rune::{AlignContent, Color, El, TextStyle};

use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{beside, line, rest, uncut, words};

/// A name in one line. It reads in its own direction and still begins at the edge that the names
/// above and below it begin at.
pub(super) fn name(text: &str, font: TextStyle, ink: Color) -> El {
    hugging(line(text, font, ink))
}

/// A name, and a smaller one under it where there is one.
pub(super) fn names(first: &str, ink: Color, second: &str, quiet: Color) -> El {
    let second = (!second.is_empty()).then(|| name(second, type_scale::META, quiet));
    let first = name(first, type_scale::TEXT, ink);
    rest(rune::col()).child(first).children(second)
}

/// What a row is called: its words in their order, so that any part of them finds it.
pub(super) fn spoken(words: &[&str]) -> String {
    let words = words.iter().copied().filter(|word| !word.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// The same for any text: it is no wider than its words.
fn hugging(text: El) -> El {
    let row = rune::row().w_full().min_w(0.0);
    row.child(text.min_w(0.0).shrink())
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

/// A few words that something is wrong.
pub(super) fn alert(look: &Look, words: impl Into<String>) -> El {
    let ink = look.scheme.error;
    beside(6.0)
        .child(rune::icon(&icons::CIRCLE_ALERT, 16.0).color(ink))
        .child(uncut(words, type_scale::SECOND, ink))
}

/// The most a fact gets, so that one long name leaves room for the others.
const LONGEST: f32 = 200.0;
/// The height of their line.
const HIGH: f32 = 18.0;

/// Facts beside each other, apart by space alone. Each reads in its own direction, and so an Arabic
/// one does not turn round the others. The last that have no room are left out: a word cut to one
/// letter says nothing.
pub(super) fn facts<'a>(parts: impl IntoIterator<Item = &'a str>, ink: Color) -> El {
    let parts = parts
        .into_iter()
        .flat_map(|part| part.split(" \u{b7} "))
        .filter(|part| !part.is_empty())
        .map(|part| line(part, type_scale::SECOND, ink).h(HIGH).max_w(LONGEST));
    let parts: Vec<El> = parts.collect();
    if parts.is_empty() {
        return rune::el();
    }
    rune::row()
        .min_w(0.0)
        .shrink()
        .h(HIGH)
        .flex_wrap()
        .gaps(4.0, 12.0)
        .align_content(AlignContent::Start)
        // What does not fit goes to a second line, which nobody sees.
        .clip_rounded(0.0)
        .children(parts)
}
