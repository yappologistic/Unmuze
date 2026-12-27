//! One of several, some of several, on or off.

use std::rc::Rc;

use rune::{Align, Color, El, Tx};
use rusty_glass::material3::{shape, state};
use unmuze_link::protocol::Choice;

use super::{beside, ink, layer, line, menu_line, popup, radio, radios, rest, states};
use crate::app::State;
use crate::icons;
use crate::theme::{Look, corner};
use crate::type_scale;

/// The box of a row that can be chosen: on, off, or some of what is below it. The row answers, and
/// this only shows.
pub(crate) fn check(look: &Look, on: Option<bool>) -> El {
    let scheme = &look.scheme;
    let full = on != Some(false);
    let (fill, line) = if full {
        (scheme.primary, scheme.primary)
    } else {
        (scheme.primary.alpha(0.0), scheme.on_surface_variant)
    };
    let square = rune::row()
        .size(18.0, 18.0)
        .center()
        .radius(5.0)
        .motion(look.motion.fast_effects)
        .fill(fill)
        .border(2.0, line)
        .a11y_hidden();
    let sign = match on {
        Some(false) => return square,
        Some(true) => &icons::CHECK,
        None => &icons::MINUS,
    };
    square.child(rune::icon(sign, 16.0).color(scheme.on_primary))
}

/// Points between the edge of a track and the words in it.
const TRACK: f32 = 2.0;

fn track(look: &Look) -> Color {
    look.scheme.surface_container_highest
}

/// The one that holds is raised out of the track: white in light, and well over it in the dark.
fn raised(look: &Look) -> Color {
    if look.scheme.dark {
        layer(track(look), look.scheme.on_surface, 0.18)
    } else {
        look.sheet()
    }
}

/// Two to five words beside each other in one track, one of which holds.
pub(crate) fn segments(
    look: &Look,
    [key, label]: [&str; 2],
    items: &[impl AsRef<str>],
    selected: usize,
    choose: impl Fn(&mut State, usize, &mut Tx) + 'static,
) -> El {
    let (track, raised) = (track(look), raised(look));
    let choose = Rc::new(choose);
    let items = items.iter().enumerate().map(|(index, label)| {
        let (label, on) = (label.as_ref(), index == selected);
        let (fill, ink) = (if on { raised } else { track }, ink(look, on));
        let choose = Rc::clone(&choose);
        let edge = if on && look.env.increased_contrast {
            2.0
        } else {
            0.0
        };
        radio(states(rune::row(), look, fill, ink), label, on)
            .key(format!("{key}/{index}"))
            .h(look.control() - 2.0 * TRACK)
            .px(12.0)
            .min_w(0.0)
            .center()
            .radius(shape::inside(corner::CONTROL, TRACK))
            .border(edge, ink)
            .on_press(move |state: &mut State, tx: &mut Tx| choose(state, index, tx))
            .child(line(label, type_scale::LABEL, ink))
    });
    radios(rune::row(), label)
        .key(key)
        .h(look.control())
        .padding(TRACK)
        .gap(TRACK)
        .min_w(0.0)
        .radius(corner::CONTROL)
        .fill(track)
        .children(items)
}

/// Where menus are drawn: over the whole window, or the foot of a page would cover them.
pub(crate) const MENUS: &str = "menus";
/// The height a menu may have before it scrolls.
const TALLEST: f32 = 320.0;
/// Points a letter of a line takes, on the wide side.
const LETTER: f32 = 7.5;

/// The facts about a choice as a list says them. The core puts dots between them, which are hard to
/// read where many lines stand below each other.
fn told(facts: &str) -> String {
    facts.replace(" \u{b7} ", ", ")
}

/// `button`, and over the window what it opens while the menu `key` is open.
pub(crate) fn opened(state: &State, key: &str, button: El, menu: impl FnOnce() -> El) -> El {
    let open = state.menu.as_deref() == Some(key);
    let whole = rune::row().key(format!("{key}/whole"));
    let whole = whole.min_w(0.0).child(button.expanded(open));
    if open {
        whole.portal(MENUS, menu())
    } else {
        whole
    }
}

/// A field that opens a list to choose one line from
/// (<https://m3.material.io/components/menus>). It is `width` points wide, or takes the width it is
/// given. `now` is the value of the line that holds, and `choose` gets that of the new one.
pub(crate) fn select(
    state: &State,
    look: &Look,
    [key, label]: [&str; 2],
    choices: &[Choice],
    now: &str,
    width: Option<f32>,
    choose: impl Fn(&mut State, &str, &mut Tx) + 'static,
) -> El {
    let scheme = &look.scheme;
    let ink = scheme.on_surface;
    let shown = choices.iter().find(|choice| choice.value == now);
    let shown = shown.map_or_default(|choice| match width {
        // Two source formats can have the same name, and a wide field has room for more.
        None if !choice.detail.is_empty() => told(&format!("{}, {}", choice.label, choice.detail)),
        _ => told(&choice.label),
    });
    let own = key.to_owned();
    let field = states(beside(8.0), look, scheme.surface_container_highest, ink)
        .key(key)
        .h(look.control())
        .min_w(0.0)
        .pl(12.0)
        .pr(8.0)
        .radius(corner::CONTROL)
        .role("combobox")
        .label(format!("{label}: {shown}"))
        .focusable(true)
        .on_press(move |state: &mut State| state.toggle_menu(&own))
        .child(line(shown, type_scale::TEXT, ink).grow(1.0))
        .child(rune::icon(&icons::CHEVRON_DOWN, 20.0).color(scheme.on_surface_variant));
    let field = match width {
        Some(width) => field.w(width),
        None => field.w_full(),
    };
    let whole = opened(state, key, field, || {
        let least = width.unwrap_or(0.0).max(232.0);
        list(look, [key, label], choices, now, least, choose)
    });
    if width.is_none() {
        whole.w_full()
    } else {
        whole
    }
}

/// The lines, with room for the longest as far as the window has it.
fn list(
    look: &Look,
    [key, label]: [&str; 2],
    choices: &[Choice],
    now: &str,
    least: f32,
    choose: impl Fn(&mut State, &str, &mut Tx) + 'static,
) -> El {
    let scheme = &look.scheme;
    // One step above the cards, or its edge would be lost on them in the dark.
    let surface = look.raised();
    let (ink, quiet) = (scheme.on_surface, scheme.on_surface_variant);
    let choose = Rc::new(choose);
    let lines = choices.iter().enumerate().map(|(index, choice)| {
        let on = choice.value == now;
        let (fill, sign) = if on {
            let sign = rune::icon(&icons::CHECK, 18.0).color(scheme.primary);
            (layer(surface, ink, state::HOVER), sign)
        } else {
            (surface, rune::el().size(18.0, 18.0))
        };
        let (choose, value) = (Rc::clone(&choose), choice.value.clone());
        let (label, detail) = (told(&choice.label), told(&choice.detail));
        let more = (!detail.is_empty()).then(|| line(&*detail, type_scale::META, quiet));
        let height = if more.is_some() { 48.0 } else { 32.0 };
        let both = rest(rune::col()).child(line(&*label, type_scale::TEXT, ink));
        menu_line(look, height, fill, ink)
            .key(format!("{key}/{index}"))
            .role("option")
            .label(format!("{label} {detail}").trim_end())
            .focus_selected(on)
            .on_press(move |state: &mut State, tx: &mut Tx| {
                state.menu = None;
                choose(state, &value, tx);
            })
            .child(both.children(more))
            .child(sign)
    });
    let letters = |text: &str| text.chars().count();
    let longest = choices
        .iter()
        .map(|one| letters(&one.label).max(letters(&one.detail)));
    let longest = u8::try_from(longest.max().unwrap_or_default()).unwrap_or(u8::MAX);
    let most = (look.width - 48.0).clamp(232.0, 560.0).max(least);
    let width = (f32::from(longest) * LETTER + 72.0).clamp(least, most);
    popup(look, key, Align::Start, width, rune::col().children(lines))
        .max_h(TALLEST)
        .role("listbox")
        .label(label)
        .focus_group()
}

#[cfg(test)]
mod tests {
    use rune::Env;
    use rusty_glass::material3::Hct;

    use super::*;

    #[test]
    fn the_one_that_holds_can_be_told_from_its_track() {
        for dark in [false, true] {
            let mut window = crate::app().headless_runtime((1120.0, 760.0), Env::new(dark, 1.0));
            window.frame(1.0 / 60.0);
            let look = window.state.look();
            assert_eq!(look.scheme.dark, dark);
            let [raised, track] = [raised(&look), track(&look)].map(|color| Hct::of(color).tone);
            assert!(raised > track + 6.0, "{raised} on {track}, dark: {dark}");
        }
    }

    #[test]
    fn a_list_says_its_facts_without_dots() {
        assert_eq!(told("129 kbps · M4A · 3.4 MB"), "129 kbps, M4A, 3.4 MB");
        assert_eq!(told("Best"), "Best");
    }
}
