//! Columns that stand below each other in the rows of the queue and of the library.

use std::rc::Rc;

use rune::{Align, Color, El, GrowthSpec, TextStyle};

use crate::app::{Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{Kind, beside, line};

/// Points between two columns. A row leaves 12 between its parts by itself.
pub(super) const GAP: f32 = 24.0;
pub(super) const MORE: f32 = 12.0;
/// The column of what kind of file it is.
pub(super) const FORMAT: f32 = 104.0;
/// Below this width of a page only the title has a column, and the rest stands under it.
pub(super) const COLUMNS: f32 = 720.0;

/// Whether the parts of a row stand in columns.
pub(super) fn has_columns(look: &Look) -> bool {
    look.room(WIDEST) >= COLUMNS
}

/// The widest a table gets: as wide as any window, as the head of its page is.
pub(super) const WIDEST: f32 = 4000.0;

/// The picture in front of a row.
pub(super) fn picture(look: &Look) -> [f32; 2] {
    if look.compact {
        [48.0, 27.0]
    } else {
        [64.0, 36.0]
    }
}

/// A list of which only the lines in sight are built. `key` and `line` make one of a slot, and
/// nothing where the core has taken away what stood there.
pub(super) fn rows<T: 'static>(
    list: El,
    slots: Vec<T>,
    height: f32,
    key: impl Fn(&State, &T) -> Option<String> + 'static,
    line: impl Fn(&State, &Look, usize, &T) -> Option<El> + 'static,
) -> El {
    let slots: Rc<[T]> = slots.into();
    let keys = Rc::clone(&slots);
    list.w_full().growth(GrowthSpec::default()).virtual_rows(
        slots.len(),
        height,
        move |state: &State, at| {
            let key = keys.get(at).and_then(|slot| key(state, slot));
            key.unwrap_or_default().into()
        },
        move |state: &State, at| {
            let line = slots
                .get(at)
                .and_then(|slot| line(state, &state.look(), at, slot));
            line.unwrap_or_else(rune::el)
        },
    )
}

/// Points above a heading that is the line `at` of its list.
pub(super) fn above(look: &Look, at: usize) -> f32 {
    if at == 0 { 0.0 } else { look.gap() }
}

/// The heading over some rows, how many they are, and something at its end.
pub(super) fn heading(look: &Look, title: &str, count: usize, end: impl Into<Option<El>>) -> El {
    let scheme = &look.scheme;
    beside(8.0)
        .w_full()
        .h(look.control())
        .child(line(title, type_scale::SECTION, scheme.on_surface).role("heading"))
        .child(number(count.to_string(), scheme.on_surface_variant))
        .child(rune::el().grow(1.0))
        .children(end.into())
}

/// What to do about a page with nothing in it.
pub(super) fn add_a_link(look: &Look) -> El {
    let add = Kind::Filled.button(look, "to-download", "Add a link");
    let add = add.icon(&icons::PLUS);
    add.on_press(|state: &mut State| state.go(Page::Download))
}

/// The font of figures: each is as wide as any other, so that they stand below each other and
/// stay in their place while they change.
pub(super) fn figures(font: TextStyle) -> TextStyle {
    font.features("'tnum' 1")
}

pub(super) fn number(text: impl Into<String>, ink: Color) -> El {
    line(text, figures(type_scale::SECOND), ink)
}

/// A cell `width` points wide that ends where the others of its column end.
pub(super) fn ending(cell: El, width: f32) -> El {
    cell.w(width).align(Align::End)
}

/// "MP4 · 1080p" as a column says it. The dot is for running text.
pub(super) fn plain(label: &str) -> String {
    label.replace(" \u{b7} ", " ")
}

#[cfg(test)]
mod tests {
    use super::super::tests::widths;
    use super::super::{library, options, queue};
    use super::*;

    /// They would dance under each other while a download runs.
    #[test]
    fn every_figure_is_as_wide_as_any_other() {
        for font in [type_scale::SECOND, type_scale::META] {
            let rows = ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"].map(|one| one.repeat(8));
            let widths = widths(figures(font), &rows.each_ref().map(|row| &**row));
            assert!(
                widths.iter().all(|width| (width - widths[0]).abs() < 0.01),
                "{widths:?}"
            );
        }
    }

    /// The core writes no more than four figures and one word before a unit.
    #[test]
    fn a_column_holds_the_longest_that_can_stand_in_it() {
        for (column, longest) in [
            (options::SIZE, "about 1023 MB"),
            (library::LENGTH, "88:08:08"),
            (library::SAVED, "Yesterday, 20:08"),
            (library::SAVED, "28 Sep 2026"),
            (queue::PERCENT, "100%"),
            (queue::RATE, "1023 KB/s"),
            (queue::RATE, "88:08:08 left"),
        ] {
            let width = widths(figures(type_scale::SECOND), &[longest])[0];
            assert!(width <= column, "{longest} is {width} wide in {column}");
        }
    }

    #[test]
    fn a_column_has_no_dots() {
        assert_eq!(plain("MP4 · 1080p"), "MP4 1080p");
        assert_eq!(plain("MP3"), "MP3");
    }
}
