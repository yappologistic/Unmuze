//! The rarer things to do with one row, behind a button with three dots.

use rune::{
    Align, Color, El, Icon, IntoPressHandler, Key, KeyEvent, Side, Transition, Tx, TxHandler,
};
use rusty_glass::material3::{Elevation, shape, state};

use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{IconButton, RING, layer, line};

/// Points between the edge of the menu and its lines.
const AROUND: f32 = 4.0;
const WIDTH: f32 = 224.0;

/// One line of the menu.
pub(super) struct Action {
    icon: &'static Icon,
    label: &'static str,
    danger: bool,
    press: TxHandler,
}

impl Action {
    pub(super) fn new<M>(
        icon: &'static Icon,
        label: &'static str,
        press: impl IntoPressHandler<M>,
    ) -> Self {
        Self {
            icon,
            label,
            danger: false,
            press: press.into_tx_handler(),
        }
    }

    /// It takes something away.
    pub(super) fn danger(mut self) -> Self {
        self.danger = true;
        self
    }
}

/// The ground of a button with this ink that shows what it lies on, for a row that changes its
/// colour under the pointer.
pub(super) fn see_through(ink: Color) -> Color {
    ink.alpha(0.0)
}

/// A button that is seen while the pointer or the keyboard is on its row. What it does stands in
/// the row's menu too, which is always there.
pub(super) fn on_hover(button: El) -> El {
    button.group_opacity(0.0, 1.0)
}

/// Makes the row or tile `key` do `act` with a double click or with Return, and say so.
pub(super) fn opens(
    row: El,
    look: &Look,
    fill: Color,
    key: &str,
    says: &str,
    act: impl Fn(&mut State) + Clone + 'static,
) -> El {
    let scheme = &look.scheme;
    let (clicked, own) = (act.clone(), key.to_owned());
    row.key(key)
        .hover_group()
        .fill(fill)
        .hover_fill(layer(fill, scheme.on_surface, state::HOVER))
        .focus_ring(RING[0], -RING[0], scheme.primary)
        .focusable(true)
        .description(says)
        .on_double_press(move |state: &mut State| clicked(state))
        .on_key(move |state: &mut State, event: &KeyEvent, tx: &mut Tx| {
            // The buttons in the row have a Return of their own.
            let opens = event.key == Key::Enter && tx.focused() == Some(&*own);
            if opens {
                act(state);
            }
            opens
        })
}

/// The button, and its menu while that is open. `name` is what the row is about, and `tab` the
/// place of the button in the order of Tab.
pub(super) fn more(
    state: &State,
    look: &Look,
    key: &str,
    name: &str,
    tab: i32,
    actions: Vec<Action>,
) -> El {
    let open = state.menu.as_deref() == Some(key);
    let toggled = key.to_owned();
    let button = IconButton::new(look, key, &icons::MORE_VERT, format!("More for {name}"))
        .ground(see_through(look.scheme.on_surface_variant))
        .expanded(open)
        .on_press(move |state: &mut State| state.toggle_menu(&toggled))
        .el()
        .tab_index(tab)
        .help("More");
    let whole = rune::row().child(button);
    if open {
        whole.child(menu(look, key, actions))
    } else {
        whole
    }
}

fn menu(look: &Look, key: &str, actions: Vec<Action>) -> El {
    let scheme = &look.scheme;
    let surface = scheme.surface_container_highest;
    let mut list = rune::col()
        .key(format!("{key}/list"))
        .anchored(key, Side::Bottom, Align::End, 4.0)
        .w(WIDTH)
        .padding(AROUND)
        .radius(shape::LARGE)
        .fill(surface)
        .raise()
        .role("menu")
        .focus_group()
        .modal(true, |state: &mut State| state.menu = None)
        .transition(Transition::opacity().combined(Transition::offset(0.0, -6.0)));
    for shadow in Elevation::Level2.shadows(scheme.shadow) {
        list = list.box_shadow(shadow);
    }
    for (index, action) in actions.into_iter().enumerate() {
        let (ink, sign) = if action.danger {
            (scheme.error, scheme.error)
        } else {
            (scheme.on_surface, scheme.on_surface_variant)
        };
        let mut row = rune::row()
            .key(format!("{key}/{index}"))
            .w_full()
            .h(44.0)
            .px(12.0)
            .gap(12.0)
            .items_center()
            .radius(shape::inside(shape::LARGE, AROUND))
            .fill(surface)
            .hover_fill(state::layer(surface, ink, state::HOVER))
            .press_fill(state::layer(surface, ink, state::PRESSED))
            .focus_ring(RING[0], -RING[0], scheme.primary)
            .role("menuitem")
            .label(action.label)
            .focusable(true)
            .press_on_return()
            .on_press(|state: &mut State, _: &mut Tx| state.menu = None)
            .chain_on_press(action.press)
            .child(rune::icon(action.icon, 20.0).color(sign))
            .child(line(action.label, type_scale::LABEL_LARGE, ink).grow(1.0));
        if index == 0 {
            row = row.autofocus();
        }
        list = list.child(row);
    }
    list
}
