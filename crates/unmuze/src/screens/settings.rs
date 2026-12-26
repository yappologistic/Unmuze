//! Everything that can be set. A change is seen at once and saved by itself.
//!
//! One section is open at a time. Their names stand in a column beside it, or in a small window
//! above it.

use rune::{Cx, El, TextEdit, Tx};
use rusty_glass::material3::state as states;
use unmuze_link::protocol::{Msg, Settings, SettingsPart, SettingsView};

use super::more::{Action, more};
use crate::app::{Ask, State};
use crate::icons;
use crate::theme::{self, Look, MARGIN, corner};
use crate::type_scale;
use crate::widgets::{Frame, Row, Segments, line, radio, ring_inside, switch};

mod appearance;
mod downloads;
mod theme_tiles;
mod tools;

/// A part of the page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Section {
    #[default]
    Appearance,
    Downloads,
    Tools,
    Updates,
}

impl Section {
    const ALL: [Self; 4] = [
        Self::Appearance,
        Self::Downloads,
        Self::Tools,
        Self::Updates,
    ];

    fn name(self) -> &'static str {
        match self {
            Self::Appearance => "Appearance",
            Self::Downloads => "Downloads",
            Self::Tools => "Tools",
            Self::Updates => "Updates",
        }
    }
}

/// What the page keeps for itself.
#[derive(Debug, Default)]
pub(crate) struct Local {
    accent: TextEdit,
    /// What stands in the accent field is no colour.
    accent_wrong: bool,
    /// The defaults of each site are out.
    sites: bool,
    open: Section,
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

    /// Opens a section at its top, from this page or from another.
    pub(crate) fn open(&mut self, section: Section, tx: &mut Tx) {
        self.open = section;
        tx.scroll_to_y("settings/scroll", 0.0);
    }

    #[cfg(any(test, feature = "snap"))]
    pub(crate) fn section(&mut self) -> &mut Section {
        &mut self.open
    }

    #[cfg(any(test, feature = "snap"))]
    pub(crate) fn open_sites(&mut self) {
        self.sites = true;
    }
}

/// The width of the column with the sections, and the most a form gets: the eye has to find the
/// control that belongs to a name.
const SIDE: f32 = 184.0;
const FORM: f32 = 640.0;
/// From this width of the page on, the sections have a column.
const PANES: f32 = 600.0;

/// Points of width for the rows.
fn form(look: &Look) -> f32 {
    let room = look.room(f32::INFINITY);
    let room = if room >= PANES { room - SIDE } else { room };
    room.min(FORM)
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = &*state.look();
    let frame = Frame::new(state, look, "settings", "Settings")
        .detail("Changes are saved as you make them.")
        .widest(FORM);
    let Some(view) = state.core.settings.clone() else {
        return frame.el(rune::el());
    };
    let open = state.settings.open;
    let beside = look.room(f32::INFINITY) >= PANES;
    let sections = sections(look, open, beside);
    let frame = frame.actions(menu(state, look, &view));
    let frame = if beside {
        frame.side(SIDE, sections)
    } else {
        frame.bar(sections)
    };
    let parts = match open {
        Section::Appearance => appearance::view(state, look, &view.settings),
        Section::Downloads => downloads::view(state, look, &view),
        Section::Tools => tools::view(state, look),
        Section::Updates => tools::updates(state, look, &view.settings),
    };
    frame.el(rune::col()
        .key(open.name())
        .w_full()
        .gap(look.between())
        .children(parts))
}

/// The names of the sections, below each other or in a line.
fn sections(look: &Look, open: Section, beside: bool) -> El {
    let scheme = &look.scheme;
    let names = Section::ALL
        .into_iter()
        .enumerate()
        .map(|(index, section)| {
            let on = section == open;
            let share = |share| scheme.on_surface.alpha(share);
            let (fill, over, ink) = if on {
                (share(0.10), share(0.10), scheme.on_surface)
            } else {
                (share(0.0), share(states::HOVER), scheme.on_surface_variant)
            };
            let name = radio(ring_inside(rune::row(), look), section.name(), on)
                .key(format!("sections/{index}"))
                .h(look.control())
                .px(12.0)
                .items_center()
                .radius(corner::CONTROL)
                .fill(fill)
                .hover_fill(over)
                .role("tab")
                .on_press(move |state: &mut State, tx: &mut Tx| state.settings.open(section, tx))
                .child(line(section.name(), type_scale::LABEL, ink));
            if beside { name.w_full() } else { name }
        });
    let all = if beside {
        // Its words begin where the title does.
        rune::col().w_full().px(MARGIN - 12.0).pt(8.0)
    } else {
        rune::row()
    };
    all.key("sections")
        .gap(2.0)
        .role("tablist")
        .label("Sections of the settings")
        .focus_group()
        .children(names)
}

/// The ways back: for the open section where it was changed, and for everything.
fn menu(state: &State, look: &Look, view: &SettingsView) -> El {
    let back = match state.settings.open {
        Section::Appearance if view.appearance_changed => {
            Some(("Reset the appearance", SettingsPart::Appearance))
        }
        Section::Downloads if view.downloads_changed => {
            Some(("Reset the downloads", SettingsPart::Downloads))
        }
        _ => None,
    };
    let mut actions = Vec::new();
    if let Some((label, part)) = back {
        actions.push(Action::new(
            &icons::ROTATE_CCW,
            label,
            move |state: &mut State, tx: &mut Tx| state.reset(part, tx),
        ));
    }
    actions.push(Action::new(&icons::ROTATE_CCW, "Reset all settings", ask_to_reset).danger());
    more(state, look, "settings/more", "the settings", 0, actions)
}

pub(crate) fn ask_to_reset(state: &mut State) {
    let question = Ask {
        title: "Reset all settings?".to_owned(),
        body: "Everything here goes back to how it was at first. Your files, the library and the \
               tools stay."
            .to_owned(),
        yes: "Reset".to_owned(),
        then: Msg::ResetSettings,
    };
    state.ask("settings/more", question);
}

/// From this width of the form on, a control stands at the end of its row, and else below its name.
const BESIDE: f32 = 480.0;

/// A row with something to set at its end, or under its words where the window is narrow.
fn setting(look: &Look, key: &str, title: &str, detail: &str, control: El) -> El {
    let row = Row::new(look, format!("setting/{key}"), title).detail(detail);
    if form(look) >= BESIDE {
        row.trail(control).el()
    } else {
        row.below(control).el()
    }
}

/// A row that is on or off. The switch stays at its end.
fn toggle(
    look: &Look,
    [key, title, detail]: [&str; 3],
    on: bool,
    set: fn(&mut Settings, bool),
) -> El {
    let switch = switch(look, key, title, on, move |state: &mut State| {
        state.change(|settings| set(settings, !on));
    });
    Row::new(look, format!("setting/{key}"), title)
        .detail(detail)
        .trail(switch)
        .el()
}

/// Some values of a setting with the words for them.
type Values = [(&'static str, &'static str)];

/// A row that is one of `values`.
fn one_of(
    look: &Look,
    [key, title, detail]: [&str; 3],
    values: &'static Values,
    now: &str,
    set: fn(&mut Settings, String),
) -> El {
    let selected = values
        .iter()
        .position(|(value, _)| *value == now)
        .unwrap_or_default();
    let mut segments = Segments::new(look, key, title, selected);
    for (_, name) in values {
        segments = segments.item(*name);
    }
    let control = segments.on_choose(move |state: &mut State, index, _| {
        if let Some((value, _)) = values.get(index) {
            state.change(|settings| set(settings, (*value).to_owned()));
        }
    });
    setting(look, key, title, detail, control)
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

        // The same colour without its sign is left as it was written.
        let short = view
            .settings
            .appearance
            .accent
            .trim_start_matches('#')
            .to_owned();
        local.accent = TextEdit::new(short.clone());
        local.on_settings(&view);
        assert_eq!(local.accent.text, short);

        "#12".clone_into(&mut local.accent.text);
        local.accent.focused = true;
        local.on_settings(&view);
        assert_eq!(local.accent.text, "#12");

        local.accent.focused = false;
        view.settings.appearance.accent = "#123456".to_owned();
        local.on_settings(&view);
        assert_eq!(local.accent.text, "#123456");
    }
}
