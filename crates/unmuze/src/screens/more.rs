//! The rarer things to do with one row, behind a button with three dots.

use rune::{Align, El, Icon, IntoPressHandler, Tx, TxHandler};

use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{AROUND, Button, line, menu_line, popup};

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
    let button = Button::sign(look, key, &icons::ELLIPSIS, format!("More for {name}"))
        .expanded(open)
        .on_press(move |state: &mut State| state.toggle_menu(&toggled))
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
    let lines = actions.into_iter().enumerate().map(|(index, action)| {
        let (ink, sign) = if action.danger {
            (scheme.error, scheme.error)
        } else {
            (scheme.on_surface, scheme.on_surface_variant)
        };
        let row = menu_line(look, look.control(), look.raised(), ink)
            .key(format!("{key}/{index}"))
            .role("menuitem")
            .label(action.label)
            .on_press(|state: &mut State, _: &mut Tx| state.menu = None)
            .chain_on_press(action.press)
            .child(rune::icon(action.icon, 18.0).color(sign))
            .child(line(action.label, type_scale::TEXT, ink).grow(1.0));
        if index == 0 { row.autofocus() } else { row }
    });
    popup(look, key, Align::End)
        .w(WIDTH)
        .padding(AROUND)
        .role("menu")
        .focus_group()
        .children(lines)
}
