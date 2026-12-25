//! The bar at the top of the window, in place of the system's own: it moves the window, and the
//! system's buttons lie over one of its ends.

use rune::{ChromeInsets, Cx, El, Side, Titlebar, Tx};
use rusty_glass::material3::state as states;

use crate::app::State;
use crate::icons;
use crate::theme::{BAR, Look, corner};
use crate::type_scale;
use crate::widgets::{COMMAND, IconButton, RING, keycap, layer, line};

/// The width of the field in the middle, where there is room for it.
const FIELD: f32 = 360.0;
const HIGH: f32 = 28.0;
/// Points of the bar that are always free, to take hold of the window.
const GRIP: f32 = 48.0;
const FOLD: f32 = 32.0;

/// What the window asks the system for, on every one of them.
pub(crate) fn titlebar() -> Titlebar {
    Titlebar::new(BAR).own_frame(true)
}

pub(crate) fn title(look: &Look, cx: &mut Cx<State>, zoom: f32) -> El {
    cx.titlebar_height(BAR * zoom);
    cx.caption_color(look.scheme.on_surface);
    bar(look, cx.chrome_insets())
}

fn bar(look: &Look, insets: ChromeInsets) -> El {
    let fold = look.has_rail().then(|| {
        let does = if look.labels {
            "Fold the side"
        } else {
            "Unfold the side"
        };
        IconButton::new(look, "fold", &icons::DOCK_TO_RIGHT, does)
            .ground(look.desk())
            .on_press(|state: &mut State, tx: &mut Tx| {
                // Short, and all of the window on one curve: the page grows by what the side loses.
                tx.motion(state.look().motion.default_effects);
                state.fold();
            })
            .el()
            .size(FOLD, FOLD)
            .help_keys([COMMAND, "B"])
            .help_side(Side::Bottom)
    });
    // Above the signs at the side, or after the system's buttons.
    let start = insets.leading.max(4.0) + 8.0;
    let [left, right] = [
        start + if fold.is_some() { FOLD + 8.0 } else { 0.0 },
        look.width - insets.trailing - 12.0,
    ];
    // In the middle of the window, or as near to it as the buttons let it.
    let field = (right - left - GRIP).clamp(0.0, FIELD);
    let at = ((look.width - field) * 0.5).clamp(left, (right - field).max(left));
    rune::row()
        .key("title")
        .pin(Some(0.0), Some(0.0), Some(0.0), None)
        .h(BAR)
        .pl(start)
        .items_center()
        .window_drag()
        .children(fold)
        .child(search(look, field).pin(Some(at), Some((BAR - HIGH) * 0.5), None, None))
}

/// A button that looks like the field it opens.
fn search(look: &Look, width: f32) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let tone = |share| layer(look.desk(), scheme.on_surface, share);
    rune::row()
        .key("search-all")
        .size(width, HIGH)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(corner::CONTROL)
        .fill(tone(0.05))
        .hover_fill(tone(0.05 + states::HOVER))
        .press_fill(tone(0.05 + states::PRESSED))
        .motion(look.motion.fast_effects)
        .focus_ring(RING[0], RING[1], scheme.primary)
        .role("button")
        .label("Paste a link or search")
        .focusable(true)
        .press_on_return()
        .on_press(State::open_palette)
        .child(rune::icon(&icons::SEARCH, 16.0).color(quiet))
        .child(line("Paste a link or search", type_scale::SECOND, quiet).grow(1.0))
        .child(keycap(look, "Ctrl K").a11y_hidden())
}
