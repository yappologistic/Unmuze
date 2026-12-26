//! One line of text to type (<https://m3.material.io/components/text-fields>).

use std::f32::consts::FRAC_PI_2;

use rune::{Color, El, Icon, TextEdit, Tx};

use crate::theme::{Look, corner};
use crate::type_scale;

/// Over how many points a text that is longer than its field fades out.
const SOFT: f32 = 32.0;

/// Letters a field holds. The core reads no more of a link, and every other text is shorter. Laying
/// out ten million takes seconds and a gigabyte.
pub(crate) const LONGEST: usize = 8192;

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
        let large = self.height > 44.0;
        let font = if large {
            type_scale::BODY_LARGE
        } else {
            // The line is as high as what is pressed with a pointer has to be.
            type_scale::TEXT.lh(24.0)
        };
        let input = rune::text_input(self.edit, font)
            .single_line()
            .max_len(LONGEST)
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
        // A long text goes on below the edge. Whoever types in it sees all that is there.
        let soft = (!self.edit.focused && !self.edit.text.is_empty()).then(|| {
            let stops = [(0.0, self.fill.alpha(0.0)), (1.0, self.fill)];
            let (angle, left, right) = if from_the_right(&self.edit.text) {
                (-FRAC_PI_2, Some(0.0), None)
            } else {
                (FRAC_PI_2, None, Some(0.0))
            };
            rune::el()
                .w(SOFT)
                .linear_gradient(angle, stops)
                .inert()
                .pin(left, Some(0.0), right, Some(0.0))
        });
        let text = rune::row()
            .h_full()
            .min_w(0.0)
            .grow(1.0)
            .items_center()
            .child(input)
            .children(soft);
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
            .gap(if large { 12.0 } else { 8.0 })
            .pl(if large { 16.0 } else { 12.0 })
            .pr(match self.trailing {
                Some(_) if large => 6.0,
                Some(_) => 4.0,
                None => 12.0,
            })
            .radius(if large { corner::MENU } else { corner::CONTROL })
            .fill(self.fill)
            .focus_within_ring(2.0, -2.0, line)
            .children(
                self.icon
                    .map(|icon| rune::icon(icon, if large { 20.0 } else { 18.0 }).color(quiet)),
            )
            .child(text)
            .children(
                self.suffix
                    .map(|words| rune::text(words).font(font).color(quiet).nowrap()),
            )
            .children(self.trailing);
        if self.invalid {
            field = field.border(1.0, scheme.error);
        }
        field
    }
}

/// Whether a text begins at the right, as the first letter with a direction says.
fn from_the_right(text: &str) -> bool {
    let first = text.chars().find(|letter| letter.is_alphabetic());
    // Hebrew, Arabic and the scripts between them, and their forms for printing.
    first.is_some_and(|letter| {
        matches!(letter, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_name_fades_where_it_ends() {
        for (text, right) in [
            ("Glass Harbour", false),
            ("07 أغنية البحر", true),
            ("ערב טוב", true),
            ("夜の港で", false),
            ("Überraschung ערב", false),
            ("", false),
        ] {
            assert_eq!(from_the_right(text), right, "{text}");
        }
    }
}
