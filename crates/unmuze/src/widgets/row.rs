//! The rows of a list and the rows of a form.

use rune::El;

use super::{below, beside, hairline, layer, line, rest, states, words};
use crate::theme::{Look, corner};
use crate::type_scale;

/// Points that the fill of a row goes past its text on both sides, so that the text of every row
/// begins where the title of the page does.
pub(crate) const OUT: f32 = 12.0;

/// How much of the ink is in the ground of what is picked.
pub(crate) const PICKED: f32 = 0.10;

/// A row that answers in a list on the page, at least `height` points high. It has no fill of its
/// own until the pointer is on it or it is chosen. Its text begins where the page's does.
pub(crate) fn list_row(look: &Look, height: f32, chosen: bool) -> El {
    let ink = look.scheme.on_surface;
    let fill = if chosen {
        layer(look.sheet(), ink, PICKED)
    } else {
        ink.alpha(0.0)
    };
    states(rune::row(), look, fill, ink)
        .mx(-OUT)
        .px(OUT)
        .min_h(height)
        .gap(OUT)
        .items_center()
        .radius(corner::CONTROL)
}

/// The heading over some rows of a form.
pub(crate) fn part(look: &Look, title: &str, rows: impl IntoIterator<Item = El>) -> El {
    let head = line(title, type_scale::SECTION, look.scheme.on_surface).role("heading");
    rune::col()
        .w_full()
        .child(rune::row().w_full().h(32.0).items_center().child(head))
        .children(rows.into_iter().flat_map(|row| [hairline(look), row]))
}

/// A row of a form: words, and at the right edge what is set or known.
pub(crate) struct Row<'a> {
    pub(crate) look: &'a Look,
    pub(crate) key: String,
    pub(crate) title: &'a str,
    pub(crate) detail: &'a str,
    /// How many lines the detail may take before it is cut.
    pub(crate) lines: usize,
    pub(crate) lead: Option<El>,
    pub(crate) trail: Option<El>,
    /// Something under the words, over the width of the row.
    pub(crate) below: Option<El>,
}

impl<'a> Row<'a> {
    pub(crate) fn new(look: &'a Look, key: &str, [title, detail]: [&'a str; 2]) -> Self {
        Self {
            look,
            key: key.to_owned(),
            title,
            detail,
            lines: 2,
            lead: None,
            trail: None,
            below: None,
        }
    }

    pub(crate) fn el(self) -> El {
        let scheme = &self.look.scheme;
        let both = rest(rune::col())
            .justify_center()
            .child(line(self.title, type_scale::TEXT, scheme.on_surface))
            .children((!self.detail.is_empty()).then(|| {
                let quiet = scheme.on_surface_variant;
                words(self.detail, type_scale::SECOND, quiet).max_lines(self.lines)
            }));
        let first = beside(16.0)
            .key("first")
            .w_full()
            .min_w(0.0)
            .children(self.lead)
            .child(both)
            .children(self.trail);
        below(12.0)
            .key(self.key)
            .min_h(self.look.row())
            .py(8.0)
            .justify_center()
            .child(first)
            .children(self.below)
    }
}
