//! Buttons in a page (<https://m3.material.io/components/buttons>).

use rune::{Color, El, Icon, IntoPressHandler};
use rusty_glass::material3::{Role, state};

use super::{show, states};
use crate::theme::{Look, corner};
use crate::type_scale;

/// How much a button asks for attention.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The one thing to do.
    Filled,
    /// Something that is often done, and what lies on a picture.
    Tonal,
    Outlined,
    /// In a row of its own kind, or beside a stronger one.
    Text,
    /// Something is lost by it.
    Danger,
}

impl Kind {
    /// Its fill and its ink. Without a fill of its own it shows what it lies on.
    fn paint(self, look: &Look) -> (Color, Color) {
        let scheme = &look.scheme;
        match self {
            Self::Filled => look.main,
            Self::Tonal => (scheme.surface_container_highest, scheme.on_surface),
            Self::Outlined | Self::Text => (scheme.on_surface.alpha(0.0), scheme.on_surface),
            Self::Danger => {
                let fill = scheme.fill(Role::Error);
                (fill.color, fill.ink)
            }
        }
    }
}

pub(crate) struct Button<'a> {
    look: &'a Look,
    key: String,
    label: String,
    kind: Kind,
    icon: Option<&'static Icon>,
    /// Nothing but the symbol is seen.
    bare: bool,
    checked: Option<bool>,
    expanded: Option<bool>,
    disabled: bool,
    busy: bool,
}

impl<'a> Button<'a> {
    /// A button that says `label`. `key` is its own in the window.
    pub(crate) fn new(look: &'a Look, key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            look,
            key: key.into(),
            label: label.into(),
            kind: Kind::Tonal,
            icon: None,
            bare: false,
            checked: None,
            expanded: None,
            disabled: false,
            busy: false,
        }
    }

    /// A button with a symbol alone. Its label is what a screen reader and the tooltip say.
    pub(crate) fn sign(
        look: &'a Look,
        key: impl Into<String>,
        icon: &'static Icon,
        label: impl Into<String>,
    ) -> Self {
        Self {
            kind: Kind::Text,
            icon: Some(icon),
            bare: true,
            ..Self::new(look, key, label)
        }
    }

    pub(crate) fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    pub(crate) fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// It stays on or off.
    pub(crate) fn checked(mut self, checked: bool) -> Self {
        self.checked = Some(checked);
        self
    }

    /// It opens something, which is open or not.
    pub(crate) fn expanded(mut self, open: bool) -> Self {
        self.expanded = Some(open);
        self
    }

    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Its work is being done: it turns, and does not answer.
    pub(crate) fn busy(mut self, busy: bool) -> Self {
        self.busy = busy;
        self
    }

    /// The button, and what a press of it does.
    pub(crate) fn on_press<M>(self, press: impl IntoPressHandler<M>) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        let (mut fill, mut ink) = self.kind.paint(look);
        let on = self.checked == Some(true) || self.expanded == Some(true);
        if on {
            (fill, ink) = look.marked();
        } else if self.bare && self.kind == Kind::Text {
            ink = scheme.on_surface_variant;
        }
        if self.disabled {
            ink = scheme.on_surface;
            if fill.a > 0.0 {
                fill = ink.alpha(state::DISABLED_CONTAINER);
            }
        }
        let side = if self.bare { 18.0 } else { 16.0 };
        let sign = if self.busy {
            Some(show::spinner(look, side, ink))
        } else {
            self.icon.map(|icon| rune::icon(icon, side).color(ink))
        };
        let mut button = rune::row().h(look.control()).center();
        let mut content = rune::row().center().gap(6.0);
        if self.bare {
            button = button.w(look.control()).help(&*self.label);
            content = content.children(sign);
        } else {
            let pad = if self.kind == Kind::Text { 10.0 } else { 14.0 };
            let lead = if sign.is_some() { pad - 2.0 } else { pad };
            button = button.pl(lead).pr(pad);
            let words = rune::text(&*self.label).font(type_scale::LABEL_LARGE);
            content = content.children(sign).child(words.color(ink).nowrap());
        }
        if self.disabled {
            content = content.opacity(state::DISABLED);
        }
        if self.kind == Kind::Outlined && !on {
            button = button.border(1.0, scheme.outline_variant);
        }
        if let Some(checked) = self.checked {
            button = button.checked(checked);
        }
        if let Some(open) = self.expanded {
            button = button.expanded(open);
        }
        let still = self.disabled || self.busy;
        button = button
            .key(self.key)
            .radius(corner::CONTROL)
            .role("button")
            .label(self.label)
            .busy(self.busy)
            .disabled(still)
            .focusable(!still)
            .child(content);
        let button = states(button, look, fill, ink);
        if still {
            button.hover_fill(fill)
        } else {
            button.on_press(press)
        }
    }
}
