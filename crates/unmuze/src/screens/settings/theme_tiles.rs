//! Light, dark or as the system says, each shown as a small window in the colours of the accent.

use rune::{Color, El};
use rusty_glass::material3::state as states;
use unmuze_link::protocol::Appearance;

use crate::app::State;
use crate::theme::{self, Around, Look, corner};
use crate::type_scale;
use crate::widgets::{beside, line, radio, radios, rest};

const THEMES: [(&str, &str); 3] = [("system", "System"), ("light", "Light"), ("dark", "Dark")];
const HEIGHT: f32 = 96.0;

pub(super) fn theme_tiles(look: &Look, appearance: &Appearance, now: &str) -> El {
    let [light, dark] =
        ["light", "dark"].map(|name| theme::look(appearance, name, &Around::default()));
    let tiles = THEMES.map(|(value, name)| {
        let on = value == now;
        let window = match value {
            "light" => window(&light),
            "dark" => window(&dark),
            _ => {
                let halves = [window(&light), window(&dark)].map(half);
                rune::row().w_full().h_full().children(halves)
            }
        };
        // A line around the picture says which it is: the picture has every tone already.
        let (ink, edge) = if on {
            (look.scheme.on_surface, look.scheme.on_surface)
        } else {
            (look.scheme.on_surface_variant, Color::TRANSPARENT)
        };
        let picture = rune::el()
            .w_full()
            .h(HEIGHT)
            .clip_rounded(corner::CONTROL)
            .a11y_hidden()
            .child(window);
        let picture = rune::el().w_full().padding(4.0).child(picture);
        let picture = picture.radius(corner::MENU).border(2.0, edge);
        let over = look.scheme.on_surface.alpha(states::HOVER);
        radio(rest(rune::col()), name, on)
            .key(format!("theme/{value}"))
            .flex_basis(0.0)
            .gap(6.0)
            .items_center()
            .radius(corner::MENU)
            .on_press(move |state: &mut State| {
                state.change(|settings| value.clone_into(&mut settings.theme));
            })
            .child(picture.hover_fill(over))
            .child(line(name, type_scale::LABEL, ink))
    });
    radios(rune::row(), "Theme")
        .key("theme")
        .w_full()
        .gap(8.0)
        .children(tiles)
}

fn half(window: El) -> El {
    let half = rest(rune::el()).flex_basis(0.0).h_full();
    half.clip_x().child(window)
}

/// The window as it would look: the places at its side or at its foot, and on the sheet a title, two
/// rows and the main button. Half a tile is narrow in a small window: what stands in it gives way.
fn window(look: &Look) -> El {
    let scheme = &look.scheme;
    let main = look.main.0;
    let row = |words: f32| {
        beside(4.0)
            .w_full()
            .child(dot(look))
            .child(bar(words, 3.0, scheme.on_surface_variant))
    };
    let sheet = rest(rune::col())
        .h_full()
        .px(8.0)
        .pt(9.0)
        .gap(8.0)
        .radius(5.0)
        .fill(look.sheet())
        .child(bar(26.0, 4.0, scheme.on_surface))
        .child(row(44.0))
        .child(row(32.0));
    let window = rune::row()
        .w_full()
        .h_full()
        .pt(10.0)
        .pr(4.0)
        .pb(6.0)
        .fill(look.desk());
    if look.has_rail() {
        return window
            .child(side(look))
            .child(sheet.child(bar(30.0, 9.0, main).radius(3.0)));
    }
    let places = beside(5.0)
        .h(14.0)
        .px(3.0)
        .radius(7.0)
        .fill(scheme.surface_container_highest)
        .child(bar(14.0, 8.0, look.open_place().0).w(14.0))
        .children((0..3).map(|_| dot(look)));
    let foot = rune::row().pin(Some(0.0), None, Some(0.0), Some(10.0));
    let foot = foot.justify_center().child(places);
    window.pl(4.0).child(sheet).child(foot)
}

/// The side with its places, the first of them open.
fn side(look: &Look) -> El {
    let names = look.is_open();
    let (open, _) = look.open_place();
    let place = |first: bool| {
        beside(4.0)
            .w_full()
            .h(10.0)
            .px(3.0)
            .radius(3.0)
            .fill(if first { open } else { look.desk() })
            .child(dot(look))
            .children(names.then(|| bar(16.0, 3.0, look.scheme.on_surface_variant)))
    };
    rune::col()
        .w(if names { 38.0 } else { 16.0 })
        .h_full()
        .px(3.0)
        .gap(2.0)
        .children([true, false, false].map(place))
        .child(rune::el().grow(1.0))
        .child(place(false))
}

fn dot(look: &Look) -> El {
    let fill = look.scheme.on_surface_variant;
    rune::el().size(4.0, 4.0).radius(2.0).fill(fill)
}

fn bar(width: f32, height: f32, color: Color) -> El {
    rune::el()
        .w_full()
        .max_w(width)
        .h(height)
        .radius(height * 0.5)
        .fill(color)
}
