//! Cards, the rows of a list and the rows of a form.

use rune::El;

use super::{hairline, layer, line, states, words};
use crate::theme::{Look, corner};
use crate::type_scale;

/// A surface that holds things which belong together.
pub(crate) fn card(look: &Look) -> El {
    rune::col()
        .w_full()
        .padding(look.inset())
        .gap(look.gap())
        .radius(corner::MENU)
        .fill(look.scheme.surface_container_low)
}

/// The heading over a card or a list, with something at its end.
pub(crate) fn section(look: &Look, title: &str, end: impl Into<Option<El>>) -> El {
    rune::row()
        .w_full()
        .min_h(28.0)
        .gap(12.0)
        .items_center()
        .child(
            line(title, type_scale::SECTION, look.scheme.on_surface)
                .role("heading")
                .grow(1.0),
        )
        .children(end.into())
}

/// Points that the fill of a row goes past its text on both sides, so that the text of every row
/// begins where the title of the page does.
const OUT: f32 = 12.0;

/// A row that answers in a list on the page, at least `height` points high. It has no fill of its
/// own until the pointer is on it or it is chosen. Its text begins where the page's does.
pub(crate) fn list_row(look: &Look, height: f32, chosen: bool) -> El {
    let ink = look.scheme.on_surface;
    let fill = if chosen {
        layer(look.sheet(), ink, 0.10)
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
    look: &'a Look,
    key: String,
    title: String,
    detail: String,
    lead: Option<El>,
    trail: Option<El>,
    below: Option<El>,
    lines: usize,
}

impl<'a> Row<'a> {
    pub(crate) fn new(look: &'a Look, key: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            look,
            key: key.into(),
            title: title.into(),
            detail: String::new(),
            lead: None,
            trail: None,
            below: None,
            lines: 2,
        }
    }

    pub(crate) fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// How many lines the detail may take before it is cut: 2 without this.
    pub(crate) fn lines(mut self, lines: usize) -> Self {
        self.lines = lines;
        self
    }

    pub(crate) fn lead(mut self, el: impl Into<Option<El>>) -> Self {
        self.lead = el.into();
        self
    }

    pub(crate) fn trail(mut self, el: impl Into<Option<El>>) -> Self {
        self.trail = el.into();
        self
    }

    /// Something under the words, over the width of the row.
    pub(crate) fn below(mut self, el: impl Into<Option<El>>) -> Self {
        self.below = el.into();
        self
    }

    pub(crate) fn el(self) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        let (ink, quiet) = (scheme.on_surface, scheme.on_surface_variant);
        let mut both = rune::col()
            .min_w(0.0)
            .grow(1.0)
            .justify_center()
            .child(line(self.title, type_scale::TEXT, ink));
        if !self.detail.is_empty() {
            both = both.child(words(self.detail, type_scale::SECOND, quiet).max_lines(self.lines));
        }
        let first = rune::row()
            .w_full()
            .min_w(0.0)
            .gap(16.0)
            .items_center()
            .children(self.lead)
            .child(both)
            .children(self.trail);
        rune::col()
            .key(self.key)
            .w_full()
            .min_h(look.row())
            .py(8.0)
            .gap(12.0)
            .justify_center()
            .child(first)
            .children(self.below)
    }
}
