//! Material's parts on opaque surfaces. What floats over a page is made of glass and comes from
//! the framework; what lies in the page is made here.

mod ask;
mod button;
mod choice;
mod field;
mod page;
mod row;
mod setup;
mod show;
mod switch;

pub(crate) use ask::ask;
pub(crate) use button::{Button, IconButton, Kind};
pub(crate) use choice::{Segments, Select, check};
pub(crate) use field::TextField;
pub(crate) use page::{EDGE, Frame, HEAD, foot_bar};
pub(crate) use row::{Row, card, list_row, part, section};
pub(crate) use setup::{renewal, setup};
pub(crate) use show::{
    COMMAND, badge, hairline, keycap, live_progress, mascot, placeholder, progress, skeleton,
    spinner, thumbnail, working,
};
pub(crate) use switch::switch;

use rune::{Color, El, TextStyle};
use rusty_glass::material3::{Elevation, state};

use crate::theme::Look;

/// Width and distance of the ring around what the keyboard is on.
pub(crate) const RING: [f32; 2] = [2.0, 2.0];

/// `panel` as something that floats over the page and is written on. The line at its edge is what
/// tells it from the page in the dark, where no shadow can be seen.
pub(crate) fn floating(mut panel: El, look: &Look, height: Elevation) -> El {
    let scheme = &look.scheme;
    for shadow in height.shadows(scheme.shadow) {
        panel = panel.box_shadow(shadow);
    }
    let line = if look.env.increased_contrast {
        scheme.outline
    } else {
        scheme.outline_variant
    };
    panel.fill(look.raised()).border(1.0, line)
}

/// Text in one colour, cut with an ellipsis when there is no room.
pub(crate) fn line(words: impl Into<String>, font: TextStyle, color: Color) -> El {
    rune::text(words.into()).font(font).color(color).truncate()
}

/// Text that takes as many lines as it needs.
pub(crate) fn words(words: impl Into<String>, font: TextStyle, color: Color) -> El {
    rune::text(words.into())
        .font(font)
        .color(color)
        .wrap()
        .min_w(0.0)
}

/// A state layer that also works on a ground that shows what it lies on. The framework's gives an
/// opaque colour, which would be the ink itself there and hide what is written with it.
pub(crate) fn layer(fill: Color, ink: Color, opacity: f32) -> Color {
    if fill.a == 0.0 {
        ink.alpha(opacity)
    } else {
        state::layer(fill, ink, opacity)
    }
}

/// The answers of a surface to the pointer and the keyboard: Material's state layers, opaque.
fn states(el: El, look: &Look, fill: Color, ink: Color) -> El {
    el.fill(fill)
        .hover_fill(layer(fill, ink, state::HOVER))
        .press_fill(layer(fill, ink, state::PRESSED))
        .motion(look.motion.fast_effects)
        .focus_ring(RING[0], RING[1], look.scheme.primary)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is written on a surface stays readable while the pointer is on it, also where the
    /// surface shows what it lies on.
    #[test]
    fn the_ink_never_covers_itself() {
        let ink = Color::srgb(0x001f_4bff);
        for opacity in [state::HOVER, state::PRESSED] {
            for ground in [
                ink.alpha(0.0),
                Color::WHITE.alpha(0.0),
                Color::BLACK.alpha(0.0),
            ] {
                assert_eq!(layer(ground, ink, opacity), ink.alpha(opacity));
            }
            let solid = layer(Color::WHITE, ink, opacity);
            assert_eq!(solid, state::layer(Color::WHITE, ink, opacity));
            assert!((solid.a - 1.0).abs() < f32::EPSILON && solid != ink);
        }
    }
}
