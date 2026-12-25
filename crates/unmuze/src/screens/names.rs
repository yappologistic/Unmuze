//! Names from elsewhere, which can run from right to left in a page that does not.

use rune::{AlignContent, Color, El, TextStyle};

use crate::type_scale;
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
