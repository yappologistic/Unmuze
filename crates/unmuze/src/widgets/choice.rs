//! One of several, some of several, on or off.

use std::rc::Rc;

use rune::{Align, Color, El, Side, Tx};
use rusty_glass::material3::{Elevation, shape, state};
use unmuze_link::protocol::Choice;

use super::{RING, floating, layer, line, states};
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
pub(crate) struct Segments<'a> {
    look: &'a Look,
    key: String,
    label: String,
    selected: usize,
    items: Vec<String>,
}

impl<'a> Segments<'a> {
    pub(crate) fn new(look: &'a Look, key: &str, label: &str, selected: usize) -> Self {
        Self {
            look,
            key: key.to_owned(),
            label: label.to_owned(),
            selected,
            items: Vec::new(),
        }
    }

    pub(crate) fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push(label.into());
        self
    }

    pub(crate) fn on_choose<S: 'static>(
        self,
        choose: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        let height = look.control() - 2.0 * TRACK;
        let choose = Rc::new(choose);
        let track = track(look);
        let mut group = rune::row()
            .key(self.key.clone())
            .h(look.control())
            .padding(TRACK)
            .gap(TRACK)
            .min_w(0.0)
            .radius(corner::CONTROL)
            .fill(track)
            .role("radiogroup")
            .label(self.label)
            .focus_group();
        let raised = raised(look);
        for (index, label) in self.items.into_iter().enumerate() {
            let on = index == self.selected;
            let (fill, ink) = if on {
                (raised, scheme.on_surface)
            } else {
                (track, scheme.on_surface_variant)
            };
            let choose = Rc::clone(&choose);
            let mut item = states(rune::row(), look, fill, ink)
                .key(format!("{}/{index}", self.key))
                .h(height)
                .px(12.0)
                .min_w(0.0)
                .center()
                .radius(shape::inside(corner::CONTROL, TRACK))
                .role("radio")
                .label(label.clone())
                .checked(on)
                .focus_selected(on)
                .focusable(true)
                .press_on_return()
                .on_press(move |state: &mut S, tx: &mut Tx| choose(state, index, tx))
                .child(line(label, type_scale::LABEL, ink));
            if on && look.env.increased_contrast {
                item = item.border(2.0, scheme.on_surface);
            }
            group = group.child(item);
        }
        group
    }
}

/// Where menus are drawn: over the whole window, or the foot of a page would cover them.
pub(crate) const MENUS: &str = "menus";
/// Points between the edge of a menu and its lines, and the height it may have before it scrolls.
const AROUND: f32 = 4.0;
const TALLEST: f32 = 320.0;
/// Points a letter of a line takes, on the wide side.
const LETTER: f32 = 7.5;

/// The facts about a choice as a list says them. The core puts dots between them, which are hard to
/// read where many lines stand below each other.
fn told(facts: &str) -> String {
    facts.replace(" \u{b7} ", ", ")
}

/// A field that opens a list to choose one line from
/// (<https://m3.material.io/components/menus>).
pub(crate) struct Select<'a> {
    state: &'a State,
    look: &'a Look,
    key: String,
    label: String,
    choices: &'a [Choice],
    selected: Option<usize>,
    width: Option<f32>,
}

impl<'a> Select<'a> {
    /// `selected` is the value of the line that holds. `label` names the field.
    pub(crate) fn new(
        state: &'a State,
        look: &'a Look,
        key: &str,
        label: &str,
        choices: &'a [Choice],
        selected: &str,
    ) -> Self {
        Self {
            state,
            look,
            key: key.to_owned(),
            label: label.to_owned(),
            choices,
            selected: choices.iter().position(|choice| choice.value == selected),
            width: None,
        }
    }

    /// As wide as this. Without it the field takes the width it is given.
    pub(crate) fn width(mut self, points: f32) -> Self {
        self.width = Some(points);
        self
    }

    /// The field, and its list while it is open. `choose` gets the value of the line.
    pub(crate) fn on_choose(self, choose: impl Fn(&mut State, &str, &mut Tx) + 'static) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        let open = self.state.menu.as_deref() == Some(&self.key);
        let quiet = scheme.on_surface_variant;
        let (fill, ink) = (scheme.surface_container_highest, scheme.on_surface);
        let now = self
            .selected
            .and_then(|index| self.choices.get(index))
            .map_or_default(|choice| match self.width {
                // Two source formats can have the same name, and a wide field has room for more.
                None if !choice.detail.is_empty() => {
                    told(&format!("{}, {}", choice.label, choice.detail))
                }
                _ => told(&choice.label),
            });
        let key = self.key.clone();
        let mut field = states(rune::row(), look, fill, ink)
            .key(self.key.clone())
            .h(look.control())
            .min_w(0.0)
            .pl(12.0)
            .pr(8.0)
            .gap(8.0)
            .items_center()
            .radius(corner::CONTROL)
            .role("combobox")
            .label(format!("{}: {now}", self.label))
            .expanded(open)
            .focusable(true)
            .press_on_return()
            .on_press(move |state: &mut State| state.toggle_menu(&key))
            .child(line(now, type_scale::TEXT, ink).grow(1.0))
            .child(rune::icon(&icons::CHEVRON_DOWN, 20.0).color(quiet));
        let mut whole = rune::row().min_w(0.0);
        if let Some(width) = self.width {
            field = field.w(width);
        } else {
            field = field.w_full();
            whole = whole.w_full();
        }
        whole = whole.child(field);
        if open {
            whole = whole.portal(MENUS, self.list(&Rc::new(choose)));
        }
        whole
    }

    /// Room for the longest line, as far as the window has it.
    fn list_width(&self) -> f32 {
        let longest = self
            .choices
            .iter()
            .map(|choice| {
                choice
                    .label
                    .chars()
                    .count()
                    .max(choice.detail.chars().count())
            })
            .max()
            .unwrap_or_default();
        let words = f32::from(u8::try_from(longest).unwrap_or(u8::MAX)) * LETTER;
        let least = self.width.unwrap_or(0.0).max(232.0);
        let most = (self.look.width - 48.0).clamp(232.0, 560.0);
        (words + 72.0).max(least).min(most.max(least))
    }

    fn list<F: Fn(&mut State, &str, &mut Tx) + 'static>(&self, choose: &Rc<F>) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        // One step above the cards, or its edge would be lost on them in the dark.
        let surface = look.raised();
        let mut list = rune::col().w_full().role("listbox").focus_group();
        for (index, choice) in self.choices.iter().enumerate() {
            let on = self.selected == Some(index);
            let (fill, ink, quiet) = if on {
                let fill = layer(surface, scheme.on_surface, state::HOVER);
                (fill, scheme.on_surface, scheme.on_surface_variant)
            } else {
                (surface, scheme.on_surface, scheme.on_surface_variant)
            };
            let choose = Rc::clone(choose);
            let value = choice.value.clone();
            let (label, detail) = (told(&choice.label), told(&choice.detail));
            let mut both =
                rune::col()
                    .min_w(0.0)
                    .grow(1.0)
                    .child(line(&*label, type_scale::TEXT, ink));
            if !detail.is_empty() {
                both = both.child(line(&*detail, type_scale::META, quiet));
            }
            let sign = if on {
                rune::icon(&icons::CHECK, 18.0).color(scheme.primary)
            } else {
                rune::el().size(18.0, 18.0)
            };
            let mut row = states(rune::row(), look, fill, ink)
                .key(format!("{}/{index}", self.key))
                .w_full()
                .min_h(if detail.is_empty() { 32.0 } else { 48.0 })
                .px(8.0)
                .gap(12.0)
                .items_center()
                .radius(shape::inside(corner::MENU, AROUND))
                .focus_ring(RING[0], -RING[0], scheme.primary)
                .role("option")
                .label(format!("{label} {detail}").trim_end())
                .checked(on)
                .focus_selected(on)
                .focusable(true)
                .press_on_return()
                .on_press(move |state: &mut State, tx: &mut Tx| {
                    state.menu = None;
                    choose(state, &value, tx);
                })
                .child(both)
                .child(sign);
            if on || (index == 0 && self.selected.is_none()) {
                row = row.autofocus();
            }
            list = list.child(row);
        }
        let menu = rune::col()
            .key(format!("{}/list", self.key))
            .anchored(self.key.clone(), Side::Bottom, Align::Start, 4.0)
            .w(self.list_width())
            .max_h(TALLEST)
            .padding(AROUND)
            .radius(corner::MENU)
            .raise()
            .modal(true, |state: &mut State| state.menu = None)
            .on_unmount(State::menu_left(&self.key))
            .child(
                rune::col()
                    .w_full()
                    .shrink()
                    .min_h(0.0)
                    .scroll(rune::ScrollSpec::default())
                    .child(list),
            );
        floating(menu, look, Elevation::Level2)
    }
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
