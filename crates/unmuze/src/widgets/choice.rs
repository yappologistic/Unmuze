//! One of several, some of several, on or off.

use std::rc::Rc;

use rune::{Align, El, GridTrack, Icon, IntoPressHandler, Live, Side, Transition, Tx, Vec2};
use rusty_glass::Glass;
use rusty_glass::components::{Ground, Switch};
use rusty_glass::material3::{Elevation, shape};
use unmuze_link::protocol::Choice;

use super::{RING, line, states};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;

/// A card, as the framework's controls want to know what they lie on.
pub(crate) fn ground<'a>(state: &State, look: &'a Look) -> Ground<'a> {
    let scheme = &look.scheme;
    let glass = Glass::regular(scheme.surface_container_low, scheme.on_surface);
    Ground::new(scheme, &state.glass, glass, &Live::new(scheme.on_surface))
}

/// A switch in a card.
pub(crate) fn switch<M>(
    state: &State,
    look: &Look,
    key: &str,
    label: &str,
    on: bool,
    press: impl IntoPressHandler<M>,
) -> El {
    let switch = Switch::new(key, label, on)
        .on_press(press)
        .on(&ground(state, look));
    // It answers around itself, and takes no more room in a row than the other controls do.
    rune::row().h(look.control()).items_center().child(switch)
}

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
        None => &icons::REMOVE,
    };
    square.child(rune::icon(sign, 16.0).color(scheme.on_primary))
}

/// Two to five words beside each other, one of which holds: a connected button group
/// (<https://m3.material.io/components/button-groups>).
pub(crate) struct Segments<'a> {
    look: &'a Look,
    key: String,
    label: String,
    selected: usize,
    items: Vec<(Option<&'static Icon>, String)>,
    wide: bool,
}

impl<'a> Segments<'a> {
    pub(crate) fn new(look: &'a Look, key: &str, label: &str, selected: usize) -> Self {
        Self {
            look,
            key: key.to_owned(),
            label: label.to_owned(),
            selected,
            items: Vec::new(),
            wide: false,
        }
    }

    pub(crate) fn item(mut self, label: impl Into<String>) -> Self {
        self.items.push((None, label.into()));
        self
    }

    pub(crate) fn icon_item(mut self, icon: &'static Icon, label: impl Into<String>) -> Self {
        self.items.push((Some(icon), label.into()));
        self
    }

    /// Takes all the width there is, in equal parts.
    pub(crate) fn wide(mut self) -> Self {
        self.wide = true;
        self
    }

    pub(crate) fn on_choose<S: 'static>(
        self,
        choose: impl Fn(&mut S, usize, &mut Tx) + 'static,
    ) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        let height = look.control();
        let last = self.items.len().saturating_sub(1);
        let choose = Rc::new(choose);
        let mut group = rune::row()
            .key(self.key.clone())
            .gap(2.0)
            .min_w(0.0)
            .role("radiogroup")
            .label(self.label)
            .focus_group();
        if self.wide {
            group = group
                .w_full()
                .grid_columns(&vec![GridTrack::new(0.0, 1.0); last + 1]);
        }
        for (index, (icon, label)) in self.items.into_iter().enumerate() {
            let on = index == self.selected;
            let (fill, ink) = if on {
                look.marked()
            } else {
                (scheme.surface_container_highest, scheme.on_surface_variant)
            };
            let corner = |outer: bool| {
                if on || outer {
                    shape::full(height)
                } else {
                    shape::SMALL
                }
            };
            let (start, end) = (corner(index == 0), corner(index == last));
            let choose = Rc::clone(&choose);
            group = group.child(
                states(rune::row(), look, fill, ink)
                    .key(format!("{}/{index}", self.key))
                    .h(height)
                    .px(16.0)
                    .gap(8.0)
                    .min_w(0.0)
                    .center()
                    .corners([start, end, end, start])
                    .role("radio")
                    .label(label.clone())
                    .checked(on)
                    .focus_selected(on)
                    .focusable(true)
                    .press_on_return()
                    .on_press(move |state: &mut S, tx: &mut Tx| choose(state, index, tx))
                    .children(icon.map(|icon| rune::icon(icon, 18.0).color(ink)))
                    .child(line(label, type_scale::LABEL_LARGE, ink)),
            );
        }
        group
    }
}

/// A tile that is chosen or not: a surface with room for a picture and a name.
pub(crate) fn tile(look: &Look, on: bool) -> El {
    let scheme = &look.scheme;
    let (fill, ink) = if on {
        look.marked()
    } else {
        (scheme.surface_container_high, scheme.on_surface)
    };
    states(rune::col(), look, fill, ink)
        .radius(shape::LARGE)
        .focusable(true)
        .press_on_return()
        .press_scale(0.98)
}

/// Points between the edge of a menu and its lines, and the height it may have before it scrolls.
const AROUND: f32 = 4.0;
const TALLEST: f32 = 320.0;
/// Points a letter of a line takes, on the wide side.
const LETTER: f32 = 7.5;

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
                    format!("{} \u{b7} {}", choice.label, choice.detail)
                }
                _ => choice.label.clone(),
            });
        let key = self.key.clone();
        let mut field = states(rune::row(), look, fill, ink)
            .key(self.key.clone())
            .h(look.control())
            .min_w(0.0)
            .pl(16.0)
            .pr(8.0)
            .gap(8.0)
            .items_center()
            .radius(shape::MEDIUM)
            .role("combobox")
            .label(format!("{}: {now}", self.label))
            .expanded(open)
            .focusable(true)
            .press_on_return()
            .on_press(move |state: &mut State| state.toggle_menu(&key))
            .child(line(now, type_scale::LABEL_LARGE, ink).grow(1.0))
            .child(rune::icon(&icons::KEYBOARD_ARROW_DOWN, 20.0).color(quiet));
        let mut whole = rune::row().min_w(0.0);
        if let Some(width) = self.width {
            field = field.w(width);
        } else {
            field = field.w_full();
            whole = whole.w_full();
        }
        whole = whole.child(field);
        if open {
            whole = whole.child(self.list(&Rc::new(choose)));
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
        let surface = scheme.surface_container_highest;
        let mut list = rune::col().w_full().role("listbox").focus_group();
        for (index, choice) in self.choices.iter().enumerate() {
            let on = self.selected == Some(index);
            let (fill, ink, quiet) = if on {
                {
                    let (fill, ink) = look.selected();
                    (fill, ink, scheme.on_surface_variant)
                }
            } else {
                (surface, scheme.on_surface, scheme.on_surface_variant)
            };
            let choose = Rc::clone(choose);
            let value = choice.value.clone();
            let mut both = rune::col().min_w(0.0).grow(1.0).child(line(
                &*choice.label,
                type_scale::LABEL_LARGE,
                ink,
            ));
            if !choice.detail.is_empty() {
                both = both.child(line(&*choice.detail, type_scale::BODY_SMALL, quiet));
            }
            let sign = if on {
                rune::icon(&icons::CHECK, 18.0).color(scheme.primary)
            } else {
                rune::el().size(18.0, 18.0)
            };
            let mut row = states(rune::row(), look, fill, ink)
                .key(format!("{}/{index}", self.key))
                .w_full()
                .min_h(if choice.detail.is_empty() { 40.0 } else { 52.0 })
                .px(12.0)
                .gap(12.0)
                .items_center()
                .radius(shape::inside(shape::LARGE, AROUND))
                .focus_ring(RING[0], -RING[0], scheme.primary)
                .role("option")
                .label(format!("{} {}", choice.label, choice.detail).trim_end())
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
        let mut menu = rune::col()
            .key(format!("{}/list", self.key))
            .anchored(self.key.clone(), Side::Bottom, Align::Start, 4.0)
            .w(self.list_width())
            .max_h(TALLEST)
            .padding(AROUND)
            .radius(shape::LARGE)
            .fill(surface)
            .raise()
            .modal(true, |state: &mut State| state.menu = None)
            .transition(Transition::scale_anchor(0.9, Vec2::new(0.1, 0.0)))
            .child(
                rune::col()
                    .w_full()
                    .shrink()
                    .min_h(0.0)
                    .scroll(rune::ScrollSpec::default())
                    .child(list),
            );
        for shadow in Elevation::Level2.shadows(scheme.shadow) {
            menu = menu.box_shadow(shadow);
        }
        menu
    }
}
