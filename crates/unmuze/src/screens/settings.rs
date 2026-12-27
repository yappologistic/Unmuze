//! Everything that can be set. A change is seen at once and saved by itself.
//!
//! One section is open at a time. Their names stand in a column beside it, or in a small window
//! above it.

use rune::{Cx, El, TextEdit, Tx};
use rusty_glass::material3::state as states;
use unmuze_link::protocol::{Appearance, Msg, Settings, SettingsPart, SettingsView};

use super::more::{Action, more};
use super::question;
use crate::app::State;
use crate::icons;
use crate::theme::{self, Look, MARGIN, corner};
use crate::type_scale;
use crate::widgets::{Frame, Row, below, line, radio, ring_inside, segments, switch};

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
    let mut frame = Frame::new(state, look, "settings", FORM);
    frame.title = "Settings";
    frame.detail = "Changes are saved as you make them.";
    let Some(view) = &state.core.settings else {
        return frame.el(rune::el());
    };
    let open = state.settings.open;
    let wide = look.room(f32::INFINITY) >= PANES;
    let sections = sections(look, open, wide);
    frame.actions = Some(menu(state, look, view));
    if wide {
        frame.side = Some((SIDE, sections));
    } else {
        frame.bar = Some(sections);
    }
    // A copy, because the function that finds a setting can also change it.
    let now = &mut view.settings.clone();
    let parts = match open {
        Section::Appearance => appearance::view(state, look, now),
        Section::Downloads => downloads::view(state, look, view, now),
        Section::Tools => tools::view(state, look),
        Section::Updates => tools::updates(state, look, now),
    };
    frame.el(below(look.between()).key(open.name()).children(parts))
}

/// The names of the sections, below each other or in a line.
fn sections(look: &Look, open: Section, wide: bool) -> El {
    let (ink, quiet) = (look.scheme.on_surface, look.scheme.on_surface_variant);
    let names = Section::ALL.into_iter().enumerate();
    let names = names.map(|(index, section)| {
        let on = section == open;
        let (fill, over, ink) = if on {
            (0.10, 0.10, ink)
        } else {
            (0.0, states::HOVER, quiet)
        };
        let name = radio(ring_inside(rune::row(), look), section.name(), on)
            .key(format!("sections/{index}"))
            .h(look.control())
            .px(12.0)
            .items_center()
            .radius(corner::CONTROL)
            .fill(look.scheme.on_surface.alpha(fill))
            .hover_fill(look.scheme.on_surface.alpha(over))
            .role("tab")
            .on_press(move |state: &mut State, tx: &mut Tx| state.settings.open(section, tx))
            .child(line(section.name(), type_scale::LABEL, ink));
        if wide { name.w_full() } else { name }
    });
    let all = if wide {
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
    let part = match state.settings.open {
        Section::Appearance if view.appearance_changed => {
            Some(("Reset the appearance", SettingsPart::Appearance))
        }
        Section::Downloads if view.downloads_changed => {
            Some(("Reset the downloads", SettingsPart::Downloads))
        }
        _ => None,
    };
    let mut actions = Vec::new();
    if state.can_undo() {
        actions.push(Action::new(
            &icons::ROTATE_CCW,
            "Undo the reset",
            State::undo,
        ));
    }
    if let Some((label, part)) = part {
        let back = move |state: &mut State, tx: &mut Tx| state.reset(part, tx);
        actions.push(Action::new(&icons::ROTATE_CCW, label, back));
    }
    actions.push(Action::new(&icons::ROTATE_CCW, "Reset all settings", ask_to_reset).danger());
    more(state, look, "settings/more", "the settings", 0, actions)
}

pub(crate) fn ask_to_reset(state: &mut State) {
    let body = "Everything here goes back to how it was at first. Your files, the library and the \
                tools stay.";
    let question = question("Reset all settings?", body, "Reset", Msg::ResetSettings);
    state.ask("settings/more", question);
}

/// From this width of the form on, a control stands at the end of its row, and else below its name.
const BESIDE: f32 = 480.0;

/// A row with something to set at its end, or under its words where the window is narrow.
fn setting(look: &Look, [key, title, detail]: [&str; 3], control: El) -> El {
    let mut row = Row::new(look, &format!("setting/{key}"), [title, detail]);
    if form(look) >= BESIDE {
        row.trail = Some(control);
    } else {
        row.below = Some(control);
    }
    row.el()
}

/// A row with something small to set, which stays at its end.
fn setting_at_end(look: &Look, [key, title, detail]: [&str; 3], control: El) -> El {
    let mut row = Row::new(look, &format!("setting/{key}"), [title, detail]);
    row.trail = Some(control);
    row.el()
}

/// A row that is on or off, as `value` of the settings says. `now` is a copy of them.
fn toggle(
    look: &Look,
    now: &mut Settings,
    words: [&str; 3],
    value: fn(&mut Settings) -> &mut bool,
) -> El {
    let on = *value(now);
    let press = move |state: &mut State| state.change(|settings| *value(settings) = !on);
    setting_at_end(look, words, switch(look, words[0], words[1], on, press))
}

/// A row that is one of `values`, each with the words for it and what it does, as `value` of the
/// settings says.
fn one_of(
    look: &Look,
    now: &mut Appearance,
    [key, title]: [&str; 2],
    values: &'static [[&str; 3]],
    value: fn(&mut Appearance) -> &mut String,
) -> El {
    let now = &*value(now);
    let selected = values.iter().position(|[value, ..]| value == now);
    let selected = selected.unwrap_or_default();
    let detail = values.get(selected).map_or("", |[_, _, detail]| detail);
    let names = values.iter().map(|[_, name, _]| *name);
    let names: Vec<&str> = names.collect();
    let choose = move |state: &mut State, index: usize, _: &mut Tx| {
        if let Some([to, ..]) = values.get(index) {
            state.change(|settings| (*to).clone_into(value(&mut settings.appearance)));
        }
    };
    let control = segments(look, [key, title], &names, selected, choose);
    setting(look, [key, title, detail], control)
}
