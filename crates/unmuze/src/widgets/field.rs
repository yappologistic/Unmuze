//! One line of text to type (<https://m3.material.io/components/text-fields>).

use rune::{Color, El, Icon, TextEdit, Tx};
use rusty_glass::material3::shape;

use crate::theme::Look;
use crate::type_scale;

pub(crate) struct TextField<'a> {
    look: &'a Look,
    key: String,
    edit: &'a TextEdit,
    label: String,
    placeholder: String,
    icon: Option<&'static Icon>,
    suffix: Option<String>,
    trailing: Option<El>,
    invalid: bool,
    height: f32,
    fill: Color,
}

impl<'a> TextField<'a> {
    /// A field for `edit`, which `label` names for screen readers.
    pub(crate) fn new(
        look: &'a Look,
        key: impl Into<String>,
        edit: &'a TextEdit,
        label: impl Into<String>,
    ) -> Self {
        Self {
            look,
            key: key.into(),
            edit,
            label: label.into(),
            placeholder: String::new(),
            icon: None,
            suffix: None,
            trailing: None,
            invalid: false,
            height: look.field(),
            fill: look.scheme.surface_container_highest,
        }
    }

    pub(crate) fn placeholder(mut self, words: impl Into<String>) -> Self {
        self.placeholder = words.into();
        self
    }

    pub(crate) fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Quiet words behind the text that belong to it, such as the ending of a file name.
    pub(crate) fn suffix(mut self, words: impl Into<String>) -> Self {
        self.suffix = Some(words.into());
        self
    }

    /// A button at the end.
    pub(crate) fn trailing(mut self, el: impl Into<Option<El>>) -> Self {
        self.trailing = el.into();
        self
    }

    /// What is typed cannot be taken. Say why below the field.
    pub(crate) fn invalid(mut self, invalid: bool) -> Self {
        self.invalid = invalid;
        self
    }

    pub(crate) fn height(mut self, points: f32) -> Self {
        self.height = points;
        self
    }

    pub(crate) fn fill(mut self, fill: Color) -> Self {
        self.fill = fill;
        self
    }

    /// The field. `edit` finds its text in the state, `changed` runs after every change, and
    /// `done` after Return.
    pub(crate) fn el<S: 'static>(
        self,
        edit: impl for<'e> Fn(&'e mut S) -> &'e mut TextEdit + 'static,
        changed: impl Fn(&mut S, &mut Tx) + 'static,
        done: impl Fn(&mut S, &mut Tx) + 'static,
    ) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        let quiet = scheme.on_surface_variant;
        let input = rune::text_input(self.edit, type_scale::BODY_LARGE)
            .single_line()
            .key(self.key.clone())
            .label(self.label)
            .invalid(self.invalid)
            .placeholder(self.placeholder, quiet)
            .color(scheme.on_surface)
            .caret_color(scheme.primary)
            .no_focus_ring()
            .min_w(0.0)
            .grow(1.0)
            .on_edit(edit)
            .on_input_change(changed)
            .on_submit(done);
        let line = if self.invalid {
            scheme.error
        } else {
            scheme.primary
        };
        let mut field = rune::row()
            .key(format!("{}/field", self.key))
            .h(self.height)
            .min_w(0.0)
            .items_center()
            .gap(12.0)
            .pl(16.0)
            .pr(if self.trailing.is_some() { 6.0 } else { 16.0 })
            .radius(shape::LARGE)
            .fill(self.fill)
            .focus_within_ring(2.0, -2.0, line)
            .children(self.icon.map(|icon| rune::icon(icon, 20.0).color(quiet)))
            .child(input)
            .children(self.suffix.map(|words| {
                rune::text(words)
                    .font(type_scale::BODY_LARGE)
                    .color(quiet)
                    .nowrap()
            }))
            .children(self.trailing);
        if self.invalid {
            field = field.border(1.0, scheme.error);
        }
        field
    }
}
