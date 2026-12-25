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

pub(crate) use ask::ask;
pub(crate) use button::{Button, IconButton, Kind};
pub(crate) use choice::{Segments, Select, check, ground, switch, tile};
pub(crate) use field::TextField;
pub(crate) use page::{EDGE, Frame, WIDEST, foot_bar, top_width};
pub(crate) use row::{Row, card, group, section};
pub(crate) use setup::setup;
pub(crate) use show::{
    badge, empty, live_progress, mascot, progress, skeleton, spinner, thumbnail,
};

use rune::{Color, El, TextStyle};
use rusty_glass::material3::state;

use crate::theme::Look;

/// Width and distance of the ring around what the keyboard is on.
pub(crate) const RING: [f32; 2] = [2.0, 2.0];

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

/// The answers of a surface to the pointer and the keyboard: Material's state layers, opaque.
fn states(el: El, look: &Look, fill: Color, ink: Color) -> El {
    el.fill(fill)
        .hover_fill(state::layer(fill, ink, state::HOVER))
        .press_fill(state::layer(fill, ink, state::PRESSED))
        .motion(look.motion.fast_effects)
        .focus_ring(RING[0], RING[1], look.scheme.primary)
}
