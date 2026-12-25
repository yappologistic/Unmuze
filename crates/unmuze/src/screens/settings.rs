//! Everything that can be set. A change is seen at once and saved by itself.

use rune::{Color, Cx, El, GridTrack, TextEdit, Tx};
use unmuze_link::protocol::{Msg, Settings, SettingsPart, SettingsView};

use crate::app::{Ask, State};
use crate::theme::{self, Look};
use crate::widgets::{Button, Frame, Kind, Row, Segments, group, section, switch};

mod appearance;
mod downloads;
mod sections;
mod theme_tiles;
mod tools;

use self::sections::{Sections, TOOLS};

/// What the page keeps for itself.
#[derive(Debug, Default)]
pub(crate) struct Local {
    accent: TextEdit,
    /// What stands in the accent field is no colour.
    accent_wrong: bool,
    /// The defaults of each site are out.
    sites: bool,
    sections: Sections,
}

impl Local {
    /// The core said what is saved. A colour that is being typed stays.
    pub(crate) fn on_settings(&mut self, view: &SettingsView) {
        let saved = &view.settings.appearance.accent;
        let same = theme::accent(&self.accent.text).as_ref() == Some(saved);
        if !same && !self.accent.focused {
            self.accent = TextEdit::new(saved.clone());
            self.accent_wrong = false;
        }
    }

    /// The page is drawn anew, and begins at its top.
    pub(crate) fn opened(&mut self) {
        self.sections = Sections::default();
    }

    /// Brings the tools into view.
    pub(crate) fn show_tools(&mut self, tx: &mut Tx) {
        self.sections.show(TOOLS, tx);
    }

    #[cfg(test)]
    pub(crate) fn section(&self) -> usize {
        self.sections.now()
    }

    #[cfg(any(test, feature = "snap"))]
    pub(crate) fn open_sites(&mut self) {
        self.sites = true;
    }
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = &*state.look();
    let frame = Frame::new(state, look, "settings", "Settings")
        .detail("Changes are saved as you make them.")
        .on_scroll(|state, at, tx| state.settings.sections.scrolled(at, tx))
        .head(sections::HEIGHT, sections::bar(state, look))
        .sticks(state.settings.sections.risen());
    let Some(view) = state.core.settings.clone() else {
        return frame.el(rune::el());
    };
    let content = rune::col()
        .w_full()
        .gap(look.between() + 8.0)
        .child(appearance::view(
            state,
            look,
            &view.settings,
            view.appearance_changed,
        ))
        .child(downloads::view(state, look, &view))
        .child(tools::view(state, look))
        .child(tools::updates(state, look, &view.settings))
        .child(reset(look));
    frame.el(content)
}

/// Part `index` of the page, with a way back to how it was at first where it was changed.
fn part(
    look: &Look,
    index: usize,
    reset: Option<SettingsPart>,
    groups: impl IntoIterator<Item = El>,
) -> El {
    let name = sections::NAMES.get(index).copied().unwrap_or_default();
    let back = reset.map(|part| {
        Button::new(look, format!("reset/{name}"), "Reset")
            .kind(Kind::Text)
            .ground(Color::TRANSPARENT)
            .on_press(move |state: &mut State, tx: &mut Tx| state.reset(part, tx))
            .el()
            .label(format!("Reset {}", name.to_lowercase()))
    });
    sections::mark(
        index,
        rune::col()
            .w_full()
            .gap(8.0)
            .child(section(look, name, back).min_h(look.control()))
            .children(groups),
    )
}

/// A row with something to set at its end, or under its words where the window is narrow.
fn setting(look: &Look, key: &str, title: &str, detail: &str, control: El) -> El {
    let row = Row::new(look, format!("setting/{key}"), title).detail(detail);
    if look.is_wide() {
        row.trail(control).el()
    } else {
        row.below(control).el()
    }
}

/// A row that is on or off. The switch stays at its end.
fn toggle(
    state: &State,
    look: &Look,
    [key, title, detail]: [&str; 3],
    on: bool,
    set: fn(&mut Settings, bool),
) -> El {
    let switch = switch(state, look, key, title, on, move |state: &mut State| {
        state.change(|settings| set(settings, !on));
    });
    Row::new(look, format!("setting/{key}"), title)
        .detail(detail)
        .trail(switch)
        .el()
}

/// Some values of a setting with the words for them.
type Values = [(&'static str, &'static str)];

/// Segments for a setting that is one of `values`.
fn one_of(
    look: &Look,
    key: &str,
    label: &str,
    values: &'static Values,
    now: &str,
    set: fn(&mut Settings, String),
) -> El {
    let selected = values
        .iter()
        .position(|(value, _)| *value == now)
        .unwrap_or_default();
    let mut segments = Segments::new(look, key, label, selected);
    for (_, name) in values {
        segments = segments.item(*name);
    }
    segments.on_choose(move |state: &mut State, index, _| {
        if let Some((value, _)) = values.get(index) {
            state.change(|settings| set(settings, (*value).to_owned()));
        }
    })
}

fn reset(look: &Look) -> El {
    let button = Button::new(look, "reset", "Reset")
        .kind(Kind::Outlined)
        .on_press(|state: &mut State| {
            let question = Ask {
                title: "Reset all settings?".to_owned(),
                body: "Everything on this page goes back to how it was at first. Your files, the \
                       library and the tools stay."
                    .to_owned(),
                yes: "Reset".to_owned(),
                then: Msg::ResetSettings,
            };
            state.ask("reset", question);
        })
        .el();
    group([Row::new(look, "setting/reset", "Reset all settings")
        .detail("Files, the library and the tools stay")
        .trail(button)
        .el()])
}

/// Equal columns, as many as have room for `least` points in `width`.
pub(crate) fn columns(width: f32, least: f32, most: u8) -> Vec<GridTrack> {
    let mut many = 1_u8;
    while many < most && width >= least * f32::from(many + 1) {
        many += 1;
    }
    vec![GridTrack::new(0.0, 1.0); usize::from(many)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes;

    #[test]
    fn a_colour_that_is_being_typed_is_not_replaced() {
        let mut local = Local::default();
        let mut view = scenes::settings();
        local.on_settings(&view);
        assert_eq!(local.accent.text, view.settings.appearance.accent);

        "#12".clone_into(&mut local.accent.text);
        local.accent.focused = true;
        local.on_settings(&view);
        assert_eq!(local.accent.text, "#12");

        local.accent.focused = false;
        view.settings.appearance.accent = "#123456".to_owned();
        local.on_settings(&view);
        assert_eq!(local.accent.text, "#123456");
    }

    #[test]
    fn columns_fit_and_there_is_always_one() {
        for (width, many) in [(0.0, 1), (599.0, 1), (600.0, 2), (5000.0, 3)] {
            assert_eq!(columns(width, 300.0, 3).len(), many, "{width}");
        }
    }
}
