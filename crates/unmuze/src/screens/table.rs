//! Columns that stand below each other in the rows of the queue and of the library.

use rune::{Align, Color, El, TextStyle};

use crate::theme::Look;
use crate::type_scale;
use crate::widgets::line;

/// Points between two columns. A row leaves 12 between its parts by itself.
pub(super) const GAP: f32 = 24.0;
pub(super) const MORE: f32 = 12.0;
/// The column of what kind of file it is.
pub(super) const FORMAT: f32 = 104.0;
/// Below this width of a page only the title has a column, and the rest stands under it.
pub(super) const COLUMNS: f32 = 720.0;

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

/// The heading over some rows, how many they are, and something at its end.
pub(super) fn heading(look: &Look, title: &str, count: usize, end: impl Into<Option<El>>) -> El {
    let scheme = &look.scheme;
    rune::row()
        .w_full()
        .h(look.control())
        .gap(8.0)
        .items_center()
        .child(line(title, type_scale::SECTION, scheme.on_surface).role("heading"))
        .child(number(count.to_string(), scheme.on_surface_variant))
        .child(rune::el().grow(1.0))
        .children(end.into())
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
    use rune::{Cx, Env, Runtime};

    use super::*;

    /// They would dance under each other while a download runs.
    #[test]
    fn every_figure_is_as_wide_as_any_other() {
        fn view(font: &TextStyle, _: &mut Cx<TextStyle>) -> El {
            let row =
                |figure: u32| line(figure.to_string().repeat(8), figures(*font), Color::BLACK);
            rune::col().items_start().children((0..10).map(row))
        }
        for font in [type_scale::SECOND, type_scale::META] {
            let mut runtime = Runtime::new(font, view, (400.0, 400.0), Env::new(false, 1.0));
            runtime.frame(0.0);
            let texts = runtime
                .elements()
                .into_iter()
                .filter(|element| element.text.is_some());
            let widths: Vec<f32> = texts.map(|text| text.rect[2]).collect();
            assert_eq!(widths.len(), 10);
            assert!(
                widths.iter().all(|width| (width - widths[0]).abs() < 0.01),
                "{widths:?}"
            );
        }
    }

    #[test]
    fn a_column_has_no_dots() {
        assert_eq!(plain("MP4 · 1080p"), "MP4 1080p");
        assert_eq!(plain("MP3"), "MP3");
    }
}
