//! What of the library is shown, and how.

use std::iter;

use rune::{Align, El, Tx};
use unmuze_link::protocol::{DateRange, Filter, Grouping, Library, Mode, Msg, Platform};

use super::super::more::{Action, more};
use super::super::names::alert;
use super::super::question;
use super::super::table::WIDEST;
use crate::app::State;
use crate::icons;
use crate::theme::{Look, corner};
use crate::type_scale;
use crate::widgets::{
    AROUND, Button, Kind, TextField, below, beside, layer, line, opened, popup, radio, radios,
    segments, states,
};

/// The key of the search field.
pub(crate) const SEARCH: &str = "search";

/// Changes one part of the filter, with the text as it stands in the field.
fn filter(state: &mut State, change: impl FnOnce(&mut Filter)) {
    let mut filter = state.core.library.filter.clone();
    state.pages.search.text().clone_into(&mut filter.query);
    change(&mut filter);
    state.send(Msg::SetFilter(filter));
}

pub(super) fn reset(state: &mut State) {
    state.pages.search.put("");
    filter(state, |filter| {
        *filter = Filter {
            grouping: filter.grouping,
            ..Filter::default()
        };
    });
}

pub(crate) fn ask_to_clear(state: &mut State) {
    let body = "Only the list is emptied. Your files stay.";
    let question = question("Clear the library?", body, "Clear", Msg::ClearLibrary);
    state.ask("library/more", question);
}

/// How many there are, for the head of the page.
pub(super) fn count(library: &Library) -> String {
    match library.total {
        _ if library.shown != library.total => {
            format!("{} of {} downloads", library.shown, library.total)
        }
        1 => "1 download".into(),
        total => format!("{total} downloads"),
    }
}

/// Below this width there is room for the controls alone.
const NARROW: f32 = 560.0;
/// From this width on, what is filtered stands beside the search.
const BESIDE: f32 = 760.0;

/// How the records are laid out, and what is done with all of them.
pub(super) fn whole(state: &State, look: &Look, library: &Library) -> El {
    let view = |key: &'static str, icon, label: &'static str, tiles: bool| {
        let on = state.pages.tiles == tiles;
        let button = Button::sign(look, key, icon, label).on(on);
        let press = move |state: &mut State| state.pages.tiles = tiles;
        button.on_press(press).checked(on)
    };
    let refresh = |state: &mut State| state.send(Msg::RefreshLibrary);
    let whole = vec![
        Action::new(&icons::REFRESH_CW, "Look for the files again", refresh),
        Action::new(&icons::TRASH_2, "Clear the library", ask_to_clear).danger(),
    ];
    // How many files are no longer where they were saved, shown or not.
    let gone = match library.missing {
        1 => "1 file gone".into(),
        missing => format!("{missing} files gone"),
    };
    let counts = library.missing > 0 && look.room(WIDEST) >= NARROW;
    beside(4.0)
        .children(counts.then(|| alert(look, gone).key("gone").mr(12.0)))
        .child(view("as-list", &icons::LIST, "List", false))
        .child(view("as-tiles", &icons::LAYOUT_GRID, "Tiles", true))
        .child(more(state, look, "library/more", "the library", 0, whole))
}

/// The kind, the search, and what else is asked for.
pub(super) fn find(state: &State, look: &Look, library: &Library) -> El {
    let clear = (!state.pages.search.text().is_empty()).then(|| {
        let clear = Button::sign(look, "clear-search", &icons::X, "Clear the search");
        clear.on_press(|state: &mut State| {
            state.pages.search.put("");
            filter(state, |_| {});
        })
    });
    let edit = &state.pages.search.edit;
    let field = TextField {
        icon: Some(&icons::SEARCH),
        trailing: clear,
        ..TextField::new(look, SEARCH, edit, ["Search the library", "Search"])
    };
    let changed = |state: &mut State, _: &mut Tx| {
        if state.pages.search.typed().is_some() {
            filter(state, |_| {});
        }
    };
    let field = field.el(|state| &mut state.pages.search.edit, changed, |_, _| {});
    let chips = (look.room(WIDEST) >= BESIDE).then(|| chips(look, library));
    beside(12.0)
        .key("library-bar")
        .w_full()
        .min_w(0.0)
        .child(kinds(look, library))
        .child(field.grow(1.0))
        .children(chips.flatten())
        .child(menu(state, look, library))
}

/// All, audio or video, and how many of each the other filters leave.
fn kinds(look: &Look, library: &Library) -> El {
    const KINDS: [Option<Mode>; 3] = [None, Some(Mode::Audio), Some(Mode::Video)];
    let kind = KINDS.iter().position(|kind| *kind == library.filter.mode);
    let (audio, video) = (library.audio, library.video);
    let counted = look.room(WIDEST) >= NARROW;
    let names = [("All", audio + video), ("Audio", audio), ("Video", video)];
    let names = names.map(|(name, count)| {
        let count = if counted {
            format!(" {count}")
        } else {
            String::new()
        };
        format!("{name}{count}")
    });
    let choose = |state: &mut State, index, _: &mut Tx| {
        let mode = KINDS.get(index).copied().flatten();
        filter(state, |filter| filter.mode = mode);
    };
    let kind = kind.unwrap_or_default();
    segments(look, ["kind", "Audio or video"], &names, kind, choose)
}

/// The dates to choose from. The first asks for nothing, and so it is in the other tables.
const DATES: [(DateRange, &str); 4] = [
    (DateRange::All, "Any time"),
    (DateRange::Today, "Today"),
    (DateRange::Week, "Past week"),
    (DateRange::Month, "Past month"),
];

const GROUPS: [(Grouping, &str); 4] = [
    (Grouping::None, "Nothing"),
    (Grouping::Date, "Date"),
    (Grouping::Platform, "Source"),
    (Grouping::Playlist, "Playlist"),
];

const SAVES: [(Option<bool>, &str); 3] = [
    (None, "All"),
    (Some(true), "Playlists"),
    (Some(false), "Singles"),
];

/// The platforms, with the names that the core has for them.
const PLATFORMS: [(Platform, &str); 7] = [
    (Platform::YouTube, "youTube"),
    (Platform::SoundCloud, "soundCloud"),
    (Platform::TikTok, "tikTok"),
    (Platform::Instagram, "instagram"),
    (Platform::Twitter, "twitter"),
    (Platform::Pinterest, "pinterest"),
    (Platform::Spotify, "spotify"),
];

/// What a platform is called, for those that have records.
fn platform_label(library: &Library, platform: Platform) -> &str {
    let value = PLATFORMS.iter().find(|(one, _)| *one == platform);
    library
        .platforms
        .iter()
        .find(|choice| value.is_some_and(|(_, value)| choice.value == *value))
        .map_or("One source", |choice| &choice.label)
}

const MENU: &str = "filter";

/// The button for what is rarely asked for, and its panel while that is open.
fn menu(state: &State, look: &Look, library: &Library) -> El {
    let open = state.menu.as_deref() == Some(MENU);
    let sign = &icons::SLIDERS_HORIZONTAL;
    let button = if look.room(WIDEST) < NARROW {
        let button = Button::sign(look, MENU, sign, "Filter");
        button.kind(Kind::Outlined).on(open)
    } else {
        Kind::Outlined.button(look, MENU, "Filter").icon(sign)
    };
    let button = button.on_press(|state: &mut State| state.toggle_menu(MENU));
    opened(state, MENU, button, || panel(look, library))
}

fn panel(look: &Look, library: &Library) -> El {
    // A copy, because the function that finds a part of it can also change that part.
    let now = &mut library.filter.clone();
    let platforms = (library.platforms.len() > 1 || now.platform.is_some()).then(|| {
        let has = |value| library.platforms.iter().any(|choice| choice.value == value);
        let some = PLATFORMS.iter();
        let some = some.filter(|(one, value)| now.platform == Some(*one) || has(*value));
        let some = some.map(|(one, _)| (Some(*one), platform_label(library, *one)));
        let all: Vec<_> = iter::once((None, "Any")).chain(some).collect();
        choices(look, now, ["platform", "Source"], &all, |by| {
            &mut by.platform
        })
    });
    let saves = library.from_playlists > 0 || now.playlist.is_some();
    let saves = saves.then(|| choices(look, now, ["saves", "Kind"], &SAVES, |by| &mut by.playlist));
    let dates = choices(look, now, ["dates", "When"], &DATES, |by| &mut by.dates);
    let words = ["grouping", "Group by"];
    let groups = choices(look, now, words, &GROUPS, |by| &mut by.grouping);
    let inside = rune::col().padding(16.0 - AROUND).gap(16.0);
    let inside = inside.children(platforms).children(saves);
    let inside = inside.child(dates).child(groups);
    let width = (look.width - 32.0).min(376.0);
    popup(look, MENU, Align::End, width, inside)
        .role("dialog")
        .label("Filter")
}

/// One of a few, all of them in sight. The panel stays open, because what is asked for can be more
/// than one thing.
fn choices<T: Copy + PartialEq + 'static>(
    look: &Look,
    now: &mut Filter,
    [key, title]: [&'static str; 2],
    all: &[(T, &str)],
    part: fn(&mut Filter) -> &mut T,
) -> El {
    let scheme = &look.scheme;
    let ink = scheme.on_surface;
    let now = *part(now);
    let all = all.iter().enumerate().map(|(index, &(value, label))| {
        let on = value == now;
        let fill = layer(look.raised(), ink, if on { 0.10 } else { 0.0 });
        let outline = if on { fill } else { scheme.outline_variant };
        radio(states(rune::row(), look, fill, ink), label, on)
            .key(format!("{key}/{index}"))
            .h(28.0)
            .px(12.0)
            .items_center()
            .radius(corner::CONTROL)
            .border(1.0, outline)
            .on_press(move |state: &mut State| filter(state, |filter| *part(filter) = value))
            .child(line(label, type_scale::SECOND, ink))
    });
    let title_line = line(title, type_scale::SECOND, scheme.on_surface_variant);
    let group = radios(rune::row(), title).key(key).w_full().flex_wrap();
    below(8.0)
        .child(title_line)
        .child(group.gaps(8.0, 8.0).children(all))
}

/// The filters of the menu that hold, one chip for each. A press takes it away.
fn chips(look: &Look, library: &Library) -> Option<El> {
    let now = &library.filter;
    let platform = now
        .platform
        .map(|platform| platform_label(library, platform));
    // The first of a table asks for nothing.
    let saves = SAVES.iter().skip(1).find(|(one, _)| *one == now.playlist);
    let dates = DATES.iter().skip(1).find(|(one, _)| *one == now.dates);
    let holding: [(_, _, fn(&mut Filter)); 3] = [
        ("platform", platform, |filter| filter.platform = None),
        ("saves", saves.map(|(_, label)| *label), |filter| {
            filter.playlist = None;
        }),
        ("dates", dates.map(|(_, label)| *label), |filter| {
            filter.dates = DateRange::All;
        }),
    ];
    let chips = holding.into_iter();
    let chips =
        chips.filter_map(|(key, label, clear)| label.map(|label| chip(look, key, label, clear)));
    let chips: Vec<El> = chips.collect();
    let all = (chips.len() > 1).then(|| {
        let all = Kind::Text.button(look, "reset-all", "Reset all");
        all.on_press(reset)
    });
    (!chips.is_empty()).then(|| {
        beside(8.0)
            .key("active")
            .role("group")
            .label("Active filters")
            .children(chips)
            .children(all)
    })
}

/// The same over the records, where the row of controls has no room for them.
pub(super) fn chips_below(look: &Look, library: &Library) -> Option<El> {
    let below = look.room(WIDEST) < BESIDE;
    let chips = below.then(|| chips(look, library)).flatten();
    chips.map(|chips| chips.pb(12.0).flex_wrap())
}

fn chip(look: &Look, key: &str, label: &str, clear: fn(&mut Filter)) -> El {
    let (fill, ink) = look.marked();
    states(beside(4.0), look, fill, ink)
        .key(format!("active/{key}"))
        .h(28.0)
        .pl(10.0)
        .pr(6.0)
        .radius(corner::CONTROL)
        .role("button")
        .label(format!("Remove the filter {label}"))
        .focusable(true)
        .on_press(move |state: &mut State| filter(state, clear))
        .child(line(label, type_scale::SECOND, ink))
        .child(rune::icon(&icons::X, 16.0).color(ink))
}
