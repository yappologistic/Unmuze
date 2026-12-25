//! A question before something is lost (<https://m3.material.io/components/dialogs>).

use rune::{El, Transition, Vec2};
use rusty_glass::material3::{Elevation, shape, state};

use super::{Button, Kind, words};
use crate::app::{Ask, State};
use crate::theme::Look;
use crate::type_scale;

/// Where a dialog in the middle of the window grows from, in shares of its own size. Its height
/// is only known later, and about this.
fn source(look: &Look, wide: f32, from: Option<[f32; 4]>) -> Vec2 {
    const HIGH: f32 = 200.0;
    let Some([x, y, width, height]) = from else {
        return Vec2::new(0.5, 0.5);
    };
    let along = |middle: f32, window: f32, panel: f32| 0.5 + (middle - window * 0.5) / panel;
    Vec2::new(
        along(x + width * 0.5, look.width, wide),
        along(y + height * 0.5, look.height, HIGH),
    )
}

/// The dialog over the whole window.
pub(crate) fn ask(look: &Look, ask: &Ask, from: Option<[f32; 4]>) -> El {
    let scheme = &look.scheme;
    let surface = scheme.surface_container_high;
    let answers = rune::row()
        .w_full()
        .mt(8.0)
        .gap(8.0)
        .justify_end()
        .child(
            Button::new(look, "ask/no", "Cancel")
                .kind(Kind::Text)
                .ground(surface)
                .on_press(|state: &mut State| state.answer(false))
                .el()
                .autofocus(),
        )
        .child(
            Button::new(look, "ask/yes", ask.yes.clone())
                .kind(Kind::Danger)
                .on_press(|state: &mut State| state.answer(true))
                .el(),
        );
    let wide = (look.width - 48.0).clamp(200.0, 400.0);
    let mut panel = rune::col()
        .key("ask")
        .w(wide)
        .padding(24.0)
        .gap(16.0)
        .radius(shape::EXTRA_LARGE)
        .fill(surface)
        .role("alertdialog")
        .label(ask.title.clone())
        .description(ask.body.clone())
        .modal(true, |state: &mut State| state.answer(false))
        .transition(Transition::scale_anchor(0.8, source(look, wide, from)))
        .child(words(
            &*ask.title,
            type_scale::HEADLINE_SMALL,
            scheme.on_surface,
        ))
        .child(words(
            &*ask.body,
            type_scale::BODY_MEDIUM,
            scheme.on_surface_variant,
        ))
        .child(answers);
    for shadow in Elevation::Level3.shadows(scheme.shadow) {
        panel = panel.box_shadow(shadow);
    }
    rune::row()
        .key("ask/scrim")
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .center()
        .fill(scheme.scrim.alpha(state::SCRIM))
        .transition(Transition::opacity())
        .child(panel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Around, appearance, look};

    #[test]
    fn a_dialog_grows_out_of_what_was_pressed() {
        let look = look(&appearance(), "light", &Around::default());
        let middle = [
            look.width * 0.5 - 10.0,
            look.height * 0.5 - 10.0,
            20.0,
            20.0,
        ];
        assert_eq!(source(&look, 400.0, Some(middle)), Vec2::new(0.5, 0.5));
        assert_eq!(source(&look, 400.0, None), Vec2::new(0.5, 0.5));
        let corner = source(&look, 400.0, Some([look.width - 40.0, 0.0, 40.0, 40.0]));
        assert!(corner.x > 1.0 && corner.y < 0.0, "{corner:?}");
    }
}
