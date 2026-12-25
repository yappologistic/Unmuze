//! Buttons in a page (<https://m3.material.io/components/buttons>).

use rune::{Color, El, Icon, IntoPressHandler, TxHandler};
use rusty_glass::material3::{Role, shape, state};

use super::{show, states};
use crate::theme::Look;
use crate::type_scale;

/// How much a button asks for attention.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Kind {
    /// The one thing to do.
    Filled,
    /// Something that is often done.
    #[default]
    Tonal,
    Outlined,
    /// In a row of its own kind, or beside a stronger one.
    Text,
    /// Something is lost by it.
    Danger,
}

impl Kind {
    /// Its fill on `ground`, its ink and its outline.
    fn paint(self, look: &Look, ground: Color) -> (Color, Color, Option<Color>) {
        let scheme = &look.scheme;
        let of = |role| {
            let fill = scheme.fill(role);
            (fill.color, fill.ink, None)
        };
        match self {
            Self::Filled => of(look.main),
            Self::Tonal => of(Role::SecondaryContainer),
            Self::Outlined => (ground, scheme.primary, Some(scheme.outline_variant)),
            Self::Text => (ground, scheme.primary, None),
            Self::Danger => of(Role::Error),
        }
    }
}

pub(crate) struct Button<'a> {
    look: &'a Look,
    key: String,
    label: String,
    kind: Kind,
    ground: Color,
    icon: Option<&'static Icon>,
    disabled: bool,
    busy: bool,
    press: Option<TxHandler>,
}

impl<'a> Button<'a> {
    /// A button that says `label`. `key` is its own in the window.
    pub(crate) fn new(look: &'a Look, key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            look,
            key: key.into(),
            label: label.into(),
            kind: Kind::default(),
            ground: look.scheme.surface_container_low,
            icon: None,
            disabled: false,
            busy: false,
            press: None,
        }
    }

    pub(crate) fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    /// The surface below, for the kinds that have none of their own. A card without this.
    pub(crate) fn ground(mut self, ground: Color) -> Self {
        self.ground = ground;
        self
    }

    pub(crate) fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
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

    pub(crate) fn on_press<M>(mut self, press: impl IntoPressHandler<M>) -> Self {
        self.press = Some(press.into_tx_handler());
        self
    }

    pub(crate) fn el(self) -> El {
        let look = self.look;
        let height = look.control();
        let (fill, mut ink, outline) = self.kind.paint(look, self.ground);
        if self.disabled {
            ink = look.scheme.on_surface;
        }
        let still = self.disabled || self.busy;
        let pad = if self.kind == Kind::Text { 12.0 } else { 20.0 };
        let sign = if self.busy {
            Some(show::spinner(look, 18.0, ink))
        } else {
            self.icon.map(|icon| rune::icon(icon, 18.0).color(ink))
        };
        let lead = if sign.is_some() { 4.0 } else { 0.0 };
        let mut content = rune::row()
            .items_center()
            .justify_center()
            .gap(8.0)
            .children(sign)
            .child(
                rune::text(self.label.clone())
                    .font(type_scale::LABEL_LARGE)
                    .color(ink)
                    .nowrap(),
            );
        if self.disabled {
            content = content.opacity(state::DISABLED);
        }
        let mut button = states(rune::row(), look, fill, ink)
            .key(self.key)
            .h(height)
            .pl(pad - lead)
            .pr(pad)
            .items_center()
            .justify_center()
            .radius(shape::full(height))
            .role("button")
            .label(self.label)
            .busy(self.busy)
            .disabled(still)
            .focusable(!still)
            .press_on_return()
            .press_scale(0.97)
            .child(content);
        if let Some(color) = outline {
            button = button.border(1.0, color);
        }
        if self.disabled && fill != self.ground {
            button = button.fill(state::layer(
                self.ground,
                look.scheme.on_surface,
                state::DISABLED_CONTAINER,
            ));
        }
        match self.press {
            Some(press) if !still => button.on_press(press),
            _ => button.hover_fill(if self.disabled { self.ground } else { fill }),
        }
    }
}

/// A button with a symbol alone. Its label is what a screen reader and the tooltip say.
pub(crate) struct IconButton<'a> {
    look: &'a Look,
    key: String,
    icon: &'static Icon,
    label: String,
    kind: Kind,
    ground: Color,
    checked: Option<bool>,
    expanded: Option<bool>,
    disabled: bool,
    press: Option<TxHandler>,
}

impl<'a> IconButton<'a> {
    pub(crate) fn new(
        look: &'a Look,
        key: impl Into<String>,
        icon: &'static Icon,
        label: impl Into<String>,
    ) -> Self {
        Self {
            look,
            key: key.into(),
            icon,
            label: label.into(),
            kind: Kind::Text,
            ground: look.scheme.surface_container_low,
            checked: None,
            expanded: None,
            disabled: false,
            press: None,
        }
    }

    pub(crate) fn kind(mut self, kind: Kind) -> Self {
        self.kind = kind;
        self
    }

    pub(crate) fn ground(mut self, ground: Color) -> Self {
        self.ground = ground;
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

    pub(crate) fn on_press<M>(mut self, press: impl IntoPressHandler<M>) -> Self {
        self.press = Some(press.into_tx_handler());
        self
    }

    pub(crate) fn el(self) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        let on = self.checked == Some(true) || self.expanded == Some(true);
        let (fill, ink, outline) = match self.kind {
            _ if on => (
                scheme.secondary_container,
                scheme.on_secondary_container,
                None,
            ),
            Kind::Text => (self.ground, scheme.on_surface_variant, None),
            kind => kind.paint(look, self.ground),
        };
        let ink = if self.disabled {
            scheme.on_surface
        } else {
            ink
        };
        let side = look.control();
        let mut sign = rune::icon(self.icon, 22.0).color(ink);
        if self.disabled {
            sign = sign.opacity(state::DISABLED);
        }
        let mut button = states(rune::row(), look, fill, ink)
            .key(self.key)
            .size(side, side)
            .center()
            .radius(side * 0.5)
            .role("button")
            .label(self.label.clone())
            .help(self.label)
            .disabled(self.disabled)
            .focusable(!self.disabled)
            .press_on_return()
            .press_scale(0.92)
            .child(sign);
        if let Some(color) = outline {
            button = button.border(1.0, color);
        }
        if let Some(checked) = self.checked {
            button = button.checked(checked);
        }
        if let Some(open) = self.expanded {
            button = button.expanded(open);
        }
        match self.press {
            Some(press) if !self.disabled => button.on_press(press),
            _ => button.hover_fill(fill),
        }
    }
}
