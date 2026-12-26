//! One line of text to type (<https://m3.material.io/components/text-fields>).

use std::f32::consts::FRAC_PI_2;

use rune::{El, Icon, TextEdit, Tx};

use super::{beside, rest, uncut};
use crate::app::State;
use crate::theme::{Look, corner};
use crate::type_scale;

/// Over how many points a text that is longer than its field fades out.
const SOFT: f32 = 32.0;

/// Letters a field holds. The core reads no more of a link, and every other text is shorter. Laying
/// out ten million takes seconds and a gigabyte.
pub(crate) const LONGEST: usize = 8192;

pub(crate) struct TextField<'a> {
    pub(crate) look: &'a Look,
    pub(crate) key: &'static str,
    pub(crate) edit: &'a TextEdit,
    pub(crate) label: &'static str,
    pub(crate) placeholder: &'static str,
    pub(crate) icon: Option<&'static Icon>,
    /// Quiet words behind the text that belong to it, such as the ending of a file name.
    pub(crate) suffix: &'a str,
    /// A button at the end.
    pub(crate) trailing: Option<El>,
    /// What is typed cannot be taken. Say why below the field.
    pub(crate) invalid: bool,
    pub(crate) height: f32,
}

impl<'a> TextField<'a> {
    /// A field for `edit`, as high as the other controls. `label` names it for screen readers.
    pub(crate) fn new(
        look: &'a Look,
        key: &'static str,
        edit: &'a TextEdit,
        [label, placeholder]: [&'static str; 2],
    ) -> Self {
        Self {
            look,
            key,
            edit,
            label,
            placeholder,
            icon: None,
            suffix: "",
            trailing: None,
            invalid: false,
            height: look.control(),
        }
    }

    /// The field. `edit` finds its text in the state, `changed` runs after every change, and
    /// `done` after Return.
    pub(crate) fn el(
        self,
        edit: impl for<'e> Fn(&'e mut State) -> &'e mut TextEdit + 'static,
        changed: impl Fn(&mut State, &mut Tx) + 'static,
        done: impl Fn(&mut State, &mut Tx) + 'static,
    ) -> El {
        let scheme = &self.look.scheme;
        let quiet = scheme.on_surface_variant;
        let fill = scheme.surface_container_highest;
        let large = self.height > 44.0;
        // The line of a small one is as high as what is pressed with a pointer has to be.
        let (font, sign, gap, start, end, round) = if large {
            (type_scale::BODY_LARGE, 20.0, 12.0, 16.0, 6.0, corner::MENU)
        } else {
            let font = type_scale::TEXT.lh(24.0);
            (font, 18.0, 8.0, 12.0, 4.0, corner::CONTROL)
        };
        let input = rest(rune::text_input(self.edit, font))
            .single_line()
            .max_len(LONGEST)
            .key(self.key)
            .label(self.label)
            .invalid(self.invalid)
            .placeholder(self.placeholder, quiet)
            .color(scheme.on_surface)
            .caret_color(scheme.primary)
            .no_focus_ring()
            .on_edit(edit)
            .on_input_change(changed)
            .on_submit(done);
        // A long text goes on below the edge. Whoever types in it sees all that is there.
        let soft = (!self.edit.focused && !self.edit.text.is_empty()).then(|| {
            let (angle, left, right) = if from_the_right(&self.edit.text) {
                (-FRAC_PI_2, Some(0.0), None)
            } else {
                (FRAC_PI_2, None, Some(0.0))
            };
            rune::el()
                .w(SOFT)
                .linear_gradient(angle, [(0.0, fill.alpha(0.0)), (1.0, fill)])
                .inert()
                .pin(left, Some(0.0), right, Some(0.0))
        });
        let text = rest(rune::row()).h_full().items_center().child(input);
        let sign = self.icon.map(|icon| rune::icon(icon, sign).color(quiet));
        let suffix = uncut(self.suffix, font, quiet);
        let (line, edge) = if self.invalid {
            (scheme.error, 1.0)
        } else {
            (scheme.primary, 0.0)
        };
        beside(gap)
            .key(format!("{}/field", self.key))
            .h(self.height)
            .min_w(0.0)
            .pl(start)
            .pr(if self.trailing.is_some() { end } else { 12.0 })
            .radius(round)
            .fill(fill)
            .border(edge, scheme.error)
            .focus_within_ring(2.0, -2.0, line)
            .children(sign)
            .child(text.children(soft))
            .children((!self.suffix.is_empty()).then_some(suffix))
            .children(self.trailing)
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
