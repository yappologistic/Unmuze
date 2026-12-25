//! Cards, and rows in them.

use rune::{El, IntoPressHandler, TxHandler};
use rusty_glass::material3::shape;

use super::{RING, line, states, words};
use crate::theme::Look;
use crate::type_scale;

/// A surface that holds things which belong together.
pub(crate) fn card(look: &Look) -> El {
    rune::col()
        .w_full()
        .padding(look.inset())
        .gap(look.gap())
        .radius(shape::LARGE_INCREASED)
        .fill(look.scheme.surface_container_low)
}

/// The heading over a card or a list, with something at its end.
pub(crate) fn section(look: &Look, title: &str, end: impl Into<Option<El>>) -> El {
    rune::row()
        .w_full()
        .min_h(28.0)
        .px(4.0)
        .gap(12.0)
        .items_center()
        .child(
            line(
                title,
                type_scale::TITLE_SMALL_EMPHASIZED,
                look.scheme.primary,
            )
            .role("heading")
            .grow(1.0),
        )
        .children(end.into())
}

/// Rows of one list, a hair apart. The outer corners are those of a card.
pub(crate) fn group(rows: impl IntoIterator<Item = El>) -> El {
    let rows: Vec<El> = rows.into_iter().collect();
    let last = rows.len().saturating_sub(1);
    let (outer, inner) = (shape::LARGE_INCREASED, shape::EXTRA_SMALL);
    rune::col()
        .w_full()
        .gap(2.0)
        .children(rows.into_iter().enumerate().map(|(index, row)| {
            let top = if index == 0 { outer } else { inner };
            let bottom = if index == last { outer } else { inner };
            row.corners([top, top, bottom, bottom])
        }))
}

/// A row of a list: something in front, a title over a quieter line, and something at the end.
pub(crate) struct Row<'a> {
    look: &'a Look,
    key: String,
    title: String,
    detail: String,
    lead: Option<El>,
    trail: Option<El>,
    below: Option<El>,
    lines: usize,
    press: Option<TxHandler>,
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
            press: None,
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

    /// The whole row answers.
    pub(crate) fn on_press<M>(mut self, press: impl IntoPressHandler<M>) -> Self {
        self.press = Some(press.into_tx_handler());
        self
    }

    pub(crate) fn el(self) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        let fill = scheme.surface_container_low;
        let (ink, quiet) = (scheme.on_surface, scheme.on_surface_variant);
        // All that is seen, or a voice command that names the second line finds nothing.
        let label = format!("{} {}", self.title, self.detail);
        let mut both = rune::col()
            .min_w(0.0)
            .grow(1.0)
            .gap(2.0)
            .justify_center()
            .child(line(self.title, type_scale::BODY_LARGE, ink));
        if !self.detail.is_empty() {
            both = both
                .child(words(self.detail, type_scale::BODY_MEDIUM, quiet).max_lines(self.lines));
        }
        let first = rune::row()
            .w_full()
            .min_w(0.0)
            .gap(16.0)
            .items_center()
            .children(self.lead)
            .child(both)
            .children(self.trail);
        let row = rune::col()
            .key(self.key)
            .w_full()
            .min_h(look.row())
            .px(look.inset())
            .py(if look.compact { 6.0 } else { 10.0 })
            .gap(12.0)
            .justify_center()
            .fill(fill)
            .child(first)
            .children(self.below);
        match self.press {
            Some(press) => states(row, look, fill, ink)
                .focus_ring(RING[0], -RING[0], scheme.primary)
                .role("button")
                .label(label.trim_end())
                .focusable(true)
                .press_on_return()
                .on_press(press),
            None => row,
        }
    }
}
