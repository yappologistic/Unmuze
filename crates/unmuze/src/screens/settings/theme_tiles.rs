//! Light, dark or as the system says, each shown as a small window in the colours of the accent.

use rune::El;
use rusty_glass::material3::{Scheme, shape};
use unmuze_link::protocol::Appearance;

use crate::app::State;
use crate::theme::{self, Around, Look};
use crate::type_scale;
use crate::widgets::{RING, line, tile};

const THEMES: [(&str, &str); 3] = [("system", "System"), ("light", "Light"), ("dark", "Dark")];
const HEIGHT: f32 = 96.0;

pub(super) fn theme_tiles(look: &Look, appearance: &Appearance, now: &str) -> El {
    let [light, dark] =
        ["light", "dark"].map(|name| theme::look(appearance, name, &Around::default()).scheme);
    let tiles = THEMES.map(|(value, name)| {
        let on = value == now;
        let window = match value {
            "light" => window(&light),
            "dark" => window(&dark),
            _ => rune::row()
                .w_full()
                .h_full()
                .child(half(window(&light)))
                .child(half(window(&dark))),
        };
        let ink = if on {
            look.marked().1
        } else {
            look.scheme.on_surface_variant
        };
        tile(look, on)
            .key(format!("theme/{value}"))
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .padding(6.0)
            .gap(4.0)
            .items_center()
            .role("radio")
            .label(name)
            .checked(on)
            .focus_selected(on)
            .focus_ring(RING[0], RING[1], look.scheme.primary)
            .on_press(move |state: &mut State| {
                state.change(|settings| value.clone_into(&mut settings.theme));
            })
            .child(
                rune::el()
                    .w_full()
                    .h(HEIGHT)
                    .clip_rounded(shape::MEDIUM)
                    .a11y_hidden()
                    .child(window),
            )
            .child(line(name, type_scale::LABEL_LARGE, ink).h(24.0))
    });
    rune::row()
        .key("theme")
        .w_full()
        .gap(8.0)
        .role("radiogroup")
        .label("Theme")
        .focus_group()
        .children(tiles)
}

fn half(window: El) -> El {
    rune::el()
        .grow(1.0)
        .flex_basis(0.0)
        .min_w(0.0)
        .h_full()
        .clip_x()
        .child(window)
}

/// The window as it would look: the places at the side, two cards and the main button.
fn window(scheme: &Scheme) -> El {
    // Half a tile is narrow in a small window: what stands in it gives way.
    let bar = |width: f32, height: f32, color| {
        rune::el()
            .w_full()
            .max_w(width)
            .h(height)
            .radius(height * 0.5)
            .fill(color)
    };
    let places = rune::col()
        .w(14.0)
        .h(56.0)
        .py(3.0)
        .items_center()
        .gap(4.0)
        .radius(7.0)
        .fill(scheme.surface_container_highest)
        .child(bar(8.0, 8.0, scheme.secondary_container))
        .children((0..3).map(|_| bar(4.0, 4.0, scheme.on_surface_variant)));
    let card = |height: f32, words: f32| {
        rune::col()
            .w_full()
            .h(height)
            .padding(6.0)
            .gap(4.0)
            .radius(6.0)
            .fill(scheme.surface_container)
            .child(bar(words, 4.0, scheme.on_surface))
            .child(bar(words * 0.6, 3.0, scheme.on_surface_variant))
    };
    rune::row()
        .w_full()
        .h_full()
        .padding(10.0)
        .gap(8.0)
        .items_center()
        .fill(scheme.surface)
        .child(places)
        .child(
            rune::col()
                .grow(1.0)
                .min_w(0.0)
                .gap(5.0)
                .child(card(24.0, 44.0))
                .child(card(24.0, 32.0))
                .child(bar(34.0, 14.0, scheme.primary_container)),
        )
}
