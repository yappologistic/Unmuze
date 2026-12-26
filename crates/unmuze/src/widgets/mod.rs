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
pub(crate) use button::{Button, Kind};
pub(crate) use choice::{MENUS, check, opened, segments, select};
pub(crate) use field::{LONGEST, TextField};
pub(crate) use page::{EDGE, Frame, HEAD};
pub(crate) use row::{OUT, Row, list_row, part};
pub(crate) use setup::{renewal, setup};
pub(crate) use show::{
    COMMAND, hairline, keycap, live_progress, mark, progress, skeleton, spinner, thumbnail, working,
};
pub(crate) use switch::switch;

use rune::{Align, Color, El, ScrollSpec, Side, TextStyle};
use rusty_glass::material3::{Elevation, shape, state};

use crate::app::State;
use crate::theme::{Look, corner};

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

/// The window is so low that what only fills a page is in the way, as the smallest one is with
/// large text.
pub(crate) fn is_low(look: &Look) -> bool {
    look.height < 480.0
}

/// Things beside each other, `gap` points apart.
pub(crate) fn beside(gap: f32) -> El {
    rune::row().gap(gap).items_center()
}

/// Things below each other over the whole width, `gap` points apart.
pub(crate) fn below(gap: f32) -> El {
    rune::col().w_full().gap(gap)
}

/// `el` lies over all of what it is in.
pub(crate) fn over_all(el: El) -> El {
    el.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// `el` takes the room that the others beside it leave.
pub(crate) fn rest(el: El) -> El {
    el.min_w(0.0).grow(1.0)
}

/// The colour of words that hold, and the quieter one of those that do not.
pub(crate) fn ink(look: &Look, holds: bool) -> Color {
    if holds {
        look.scheme.on_surface
    } else {
        look.scheme.on_surface_variant
    }
}

/// Text in one colour, cut with an ellipsis when there is no room.
pub(crate) fn line(words: impl Into<String>, font: TextStyle, color: Color) -> El {
    rune::text(words.into()).font(font).color(color).truncate()
}

/// Text in one line that is never cut, and leaves it to others to give way.
pub(crate) fn uncut(words: impl Into<String>, font: TextStyle, color: Color) -> El {
    let words = rune::text(words.into()).font(font).color(color);
    words.nowrap().shrink_by(0.0)
}

/// Text that takes as many lines as it needs.
pub(crate) fn words(words: impl Into<String>, font: TextStyle, color: Color) -> El {
    let words = rune::text(words.into()).font(font).color(color);
    words.wrap().min_w(0.0)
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

/// The answers of a surface to the pointer: Material's state layers, opaque.
pub(crate) fn states(el: El, look: &Look, fill: Color, ink: Color) -> El {
    el.fill(fill)
        .hover_fill(layer(fill, ink, state::HOVER))
        .press_fill(layer(fill, ink, state::PRESSED))
        .motion(look.motion.fast_effects)
}

/// The ring of the keyboard drawn inside `el`, where the one around it would be cut off or lie on
/// its neighbours.
pub(crate) fn ring_inside(el: El, look: &Look) -> El {
    el.focus_ring(RING[0], -RING[0], look.scheme.primary)
}

/// Some things of which one holds. The arrow keys go from one to the next.
pub(crate) fn radios(el: El, label: &str) -> El {
    el.role("radiogroup").label(label).focus_group()
}

/// One of them, called `label`. The one the arrows begin at is told to a screen reader as chosen.
pub(crate) fn radio(el: El, label: &str, on: bool) -> El {
    el.role("radio")
        .label(label)
        .focus_selected(on)
        .focusable(true)
}

/// Points between the edge of a menu and its lines.
pub(crate) const AROUND: f32 = 4.0;

/// What opens at the control `key` and is closed by a press beside it: below it, or above where
/// there is more room. What has no room in the window scrolls.
pub(crate) fn popup(look: &Look, key: &str, align: Align, width: f32, inside: El) -> El {
    let inside = inside.w_full().shrink().min_h(0.0);
    let panel = rune::col()
        .key(format!("{key}/list"))
        .anchored_fit(key, Side::Bottom, align, 4.0)
        .w(width)
        .padding(AROUND)
        .radius(corner::MENU)
        .raise()
        .modal(true, |state: &mut State| state.menu = None)
        .child(inside.scroll(ScrollSpec::default()));
    State::tie_menu(floating(panel, look, Elevation::Level2), key)
}

/// A line of a menu, `height` points high or more.
pub(crate) fn menu_line(look: &Look, height: f32, fill: Color, ink: Color) -> El {
    let line = beside(12.0)
        .w_full()
        .min_h(height)
        .px(8.0)
        .radius(shape::inside(corner::MENU, AROUND))
        .focusable(true);
    ring_inside(states(line, look, fill, ink), look)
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
