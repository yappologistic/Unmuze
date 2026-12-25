//! What of the library is shown, and how.

use rune::{El, Transition};
use rusty_glass::material3::{shape, state};
use unmuze_link::protocol::{Choice, DateRange, Filter, Grouping, Library, Mode, Msg, Platform};

use super::super::download::WIDEST;
use super::super::more::{Action, more, see_through};
use crate::app::{Ask, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{
    Button, IconButton, Kind, RING, Segments, Select, TextField, line, top_width,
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
    let question = Ask {
        title: "Clear the library?".into(),
        body: "Only the list is emptied. Your files stay.".into(),
        yes: "Clear".into(),
        then: Msg::ClearLibrary,
    };
    state.ask("library/more", question);
}

/// From this width on, the filters have their symbols.
const SIGNS: f32 = 760.0;

/// The height of the bar.
pub(super) const HIGH: f32 = 56.0;

/// The search, how the records are laid out, and what is done with all of them. It stays while
/// they scroll below it.
pub(super) fn find(state: &State, look: &Look) -> El {
    let scheme = &look.scheme;
    let fill = scheme.surface_container_high;
    let clear = (!state.pages.search.text().is_empty()).then(|| {
        IconButton::new(look, "clear-search", &icons::CLOSE, "Clear the search")
            .ground(fill)
            .on_press(|state: &mut State| {
                state.pages.search.put("");
                filter(state, |_| {});
            })
            .el()
    });
    let field = TextField::new(look, SEARCH, &state.pages.search.edit, "Search the library")
        .placeholder("Title, creator or playlist")
        .icon(&icons::SEARCH)
        .fill(fill)
        .height(HIGH)
        .trailing(clear)
        .el(
            |state: &mut State| &mut state.pages.search.edit,
            |state: &mut State, _| {
                if state.pages.search.typed().is_some() {
                    filter(state, |_| {});
                }
            },
            |_: &mut State, _| {},
        )
        .grow(1.0)
        .radius(HIGH * 0.5);
    let view = |key: &'static str, icon, label: &'static str, tiles: bool| {
        IconButton::new(look, key, icon, label)
            .ground(see_through(scheme.on_surface_variant))
            .checked(state.pages.tiles == tiles)
            .on_press(move |state: &mut State| state.pages.tiles = tiles)
            .el()
    };
    let whole = vec![
        Action::new(
            &icons::REFRESH,
            "Look for the files again",
            |state: &mut State| state.send(Msg::RefreshLibrary),
        ),
        Action::new(&icons::DELETE, "Clear the library", ask_to_clear).danger(),
    ];
    rune::row()
        .key("library-bar")
        .w_full()
        .max_w(top_width(state, look, WIDEST))
        .h(HIGH)
        .gap(12.0)
        .items_center()
        .child(field)
        .child(
            rune::row()
                .gap(4.0)
                .items_center()
                .child(view("as-list", &icons::FORMAT_LIST_BULLETED, "List", false))
                .child(view("as-tiles", &icons::GRID_VIEW, "Tiles", true))
                .child(more(state, look, "library/more", "the library", 0, whole)),
        )
}

fn choice(value: &str, label: &str) -> Choice {
    Choice {
        value: value.to_owned(),
        label: label.to_owned(),
        detail: String::new(),
    }
}

const DATES: [(DateRange, &str, &str); 4] = [
    (DateRange::All, "all", "Any time"),
    (DateRange::Today, "today", "Today"),
    (DateRange::Week, "week", "Past week"),
    (DateRange::Month, "month", "Past month"),
];

const GROUPS: [(Grouping, &str, &str); 4] = [
    (Grouping::None, "none", "No groups"),
    (Grouping::Date, "date", "By date"),
    (Grouping::Platform, "platform", "By source"),
    (Grouping::Playlist, "playlist", "By playlist"),
];

const SAVES: [(Option<bool>, &str, &str); 3] = [
    (None, "all", "All saves"),
    (Some(true), "playlists", "Playlists"),
    (Some(false), "singles", "Singles"),
];

const PLATFORMS: [(Platform, &str); 7] = [
    (Platform::YouTube, "youTube"),
    (Platform::SoundCloud, "soundCloud"),
    (Platform::TikTok, "tikTok"),
    (Platform::Instagram, "instagram"),
    (Platform::Twitter, "twitter"),
    (Platform::Pinterest, "pinterest"),
    (Platform::Spotify, "spotify"),
];

/// A table of values as a menu wants it, and the value of the one that holds.
fn table<T: Copy + PartialEq>(rows: &[(T, &str, &str)], now: T) -> (Vec<Choice>, String) {
    let choices = rows
        .iter()
        .map(|(_, value, label)| choice(value, label))
        .collect();
    let now = rows
        .iter()
        .find(|(one, ..)| *one == now)
        .map_or_default(|(_, value, _)| (*value).to_owned());
    (choices, now)
}

pub(super) fn filters(state: &State, look: &Look, library: &Library) -> El {
    let now = &library.filter;
    let saves = library.from_playlists > 0 || now.playlist.is_some();
    let wide = look.room(WIDEST) >= SIGNS;
    // Without the choice of saves, all are in one line in the narrowest window too.
    let signs = wide && !saves;
    let menu = if signs { 148.0 } else { 130.0 };
    let mut bar = rune::row()
        .w_full()
        .flex_wrap()
        .gaps(8.0, 8.0)
        .items_center();

    let kind = match now.mode {
        None => 0,
        Some(Mode::Audio) => 1,
        Some(Mode::Video) => 2,
    };
    let kinds = Segments::new(look, "kind", "Audio or video", kind).item("All");
    let kinds = if signs {
        kinds
            .icon_item(&icons::MUSIC_NOTE, "Audio")
            .icon_item(&icons::MOVIE, "Video")
    } else {
        kinds.item("Audio").item("Video")
    };
    bar = bar.child(kinds.on_choose(|state: &mut State, index, _| {
        filter(state, |filter| {
            filter.mode = match index {
                1 => Some(Mode::Audio),
                2 => Some(Mode::Video),
                _ => None,
            };
        });
    }));

    let platform = PLATFORMS
        .iter()
        .find(|(platform, _)| Some(*platform) == now.platform)
        .map_or_default(|(_, value)| *value);
    if library.platforms.len() > 1 || now.platform.is_some() {
        let mut platforms = vec![choice("", "Any source")];
        platforms.extend(library.platforms.iter().cloned());
        bar = bar.child(
            Select::new(state, look, "platform", "Platform", &platforms, platform)
                .width(menu)
                .on_choose(|state: &mut State, value, _| {
                    let platform = PLATFORMS
                        .iter()
                        .find(|(_, name)| *name == value)
                        .map(|(platform, _)| *platform);
                    filter(state, |filter| filter.platform = platform);
                }),
        );
    }

    if saves {
        let (saves, save) = table(&SAVES, now.playlist);
        bar = bar.child(
            Select::new(state, look, "saves", "Playlists or singles", &saves, &save)
                .width(116.0)
                .on_choose(|state: &mut State, value, _| {
                    if let Some((playlist, ..)) = SAVES.iter().find(|(_, name, _)| *name == value) {
                        filter(state, |filter| filter.playlist = *playlist);
                    }
                }),
        );
    }

    let (dates, date) = table(&DATES, now.dates);
    bar = bar.child(
        Select::new(state, look, "dates", "Saved", &dates, &date)
            .width(menu)
            .on_choose(|state: &mut State, value, _| {
                if let Some((dates, ..)) = DATES.iter().find(|(_, name, _)| *name == value) {
                    filter(state, |filter| filter.dates = *dates);
                }
            }),
    );

    let (groups, group) = table(&GROUPS, now.grouping);
    bar = bar.child(
        Select::new(state, look, "grouping", "Groups", &groups, &group)
            .width(menu)
            .on_choose(|state: &mut State, value, _| {
                if let Some((grouping, ..)) = GROUPS.iter().find(|(_, name, _)| *name == value) {
                    filter(state, |filter| filter.grouping = *grouping);
                }
            }),
    );
    let active = active(look, library);
    let mut below = None;
    if active.is_none() {
        // Beside the menu that begins a second line there is room again.
        if wide || saves {
            bar = bar.child(counts(look, library));
        } else {
            below = gone(look, library);
        }
    }
    rune::col()
        .w_full()
        .gap(12.0)
        .child(bar)
        .children(active)
        .children(below)
}

/// How many files are no longer where they were saved, shown or not.
fn gone(look: &Look, library: &Library) -> Option<El> {
    let said = match library.missing {
        0 => return None,
        1 => "1 file gone".into(),
        missing => format!("{missing} files gone"),
    };
    let ink = look.scheme.error;
    Some(
        rune::row()
            .key("gone")
            .px(4.0)
            .gap(6.0)
            .items_center()
            .child(rune::icon(&icons::ERROR_FILLED, 16.0).color(ink))
            .child(line(said, type_scale::BODY_MEDIUM, ink)),
    )
}

/// Both numbers at the end of a line, or in one of their own.
fn counts(look: &Look, library: &Library) -> El {
    rune::row()
        .key("counts")
        .grow(1.0)
        .gap(8.0)
        .items_center()
        .justify_end()
        .children(gone(look, library))
        .child(count(look, library))
}

fn count(look: &Look, library: &Library) -> El {
    let count = match library.total {
        _ if library.shown != library.total => {
            format!("{} of {} downloads", library.shown, library.total)
        }
        1 => "1 download".into(),
        total => format!("{total} downloads"),
    };
    let quiet = look.scheme.on_surface_variant;
    line(count, type_scale::BODY_MEDIUM, quiet)
        .role("status")
        .px(4.0)
}

/// What is left out, one chip for each reason, to take them away one by one or all at once.
fn active(look: &Look, library: &Library) -> Option<El> {
    let now = &library.filter;
    let mut chips = Vec::new();
    let query = now.query.trim();
    if !query.is_empty() {
        chips.push(chip(look, "query", query, |state: &mut State| {
            state.pages.search.put("");
            filter(state, |_| {});
        }));
    }
    if let Some(mode) = now.mode {
        let label = if mode == Mode::Audio {
            "Audio"
        } else {
            "Video"
        };
        chips.push(chip(look, "mode", label, |state: &mut State| {
            filter(state, |filter| filter.mode = None);
        }));
    }
    if let Some(platform) = now.platform {
        let value = PLATFORMS.iter().find(|(one, _)| *one == platform);
        let label = library
            .platforms
            .iter()
            .find(|choice| value.is_some_and(|(_, value)| choice.value == *value))
            .map_or("One platform", |choice| &choice.label);
        chips.push(chip(look, "platform", label, |state: &mut State| {
            filter(state, |filter| filter.platform = None);
        }));
    }
    if let Some((_, _, label)) = SAVES
        .iter()
        .find(|(playlist, ..)| playlist.is_some() && *playlist == now.playlist)
    {
        chips.push(chip(look, "saves", label, |state: &mut State| {
            filter(state, |filter| filter.playlist = None);
        }));
    }
    if let Some((_, _, label)) = DATES
        .iter()
        .find(|(dates, ..)| *dates == now.dates && now.dates != DateRange::All)
    {
        chips.push(chip(look, "dates", label, |state: &mut State| {
            filter(state, |filter| filter.dates = DateRange::All);
        }));
    }
    if chips.is_empty() {
        return None;
    }
    // Where nothing matches, the page itself offers to start over.
    let all = (library.shown > 0).then(|| {
        Button::new(look, "reset", "Reset all")
            .icon(&icons::FILTER_LIST_OFF)
            .kind(Kind::Text)
            .ground(see_through(look.scheme.primary))
            .on_press(reset)
            .el()
    });
    Some(
        rune::row()
            .key("active")
            .w_full()
            .flex_wrap()
            .gaps(8.0, 8.0)
            .items_center()
            .role("group")
            .label("Active filters")
            .transition(Transition::opacity().combined(Transition::offset(0.0, -6.0)))
            .children(chips)
            .children(all)
            .child(counts(look, library)),
    )
}

/// One filter that holds. A press takes it away.
fn chip(look: &Look, key: &str, label: &str, press: impl Fn(&mut State) + 'static) -> El {
    let scheme = &look.scheme;
    let (fill, ink) = look.selected();
    rune::row()
        .key(format!("active/{key}"))
        .h(32.0)
        .max_w(280.0)
        .pl(14.0)
        .pr(8.0)
        .gap(6.0)
        .items_center()
        .radius(shape::SMALL)
        .fill(fill)
        .hover_fill(state::layer(fill, ink, state::HOVER))
        .press_fill(state::layer(fill, ink, state::PRESSED))
        .focus_ring(RING[0], RING[1], scheme.primary)
        .role("button")
        .label(format!("Remove the filter {label}"))
        .focusable(true)
        .press_on_return()
        .on_press(press)
        .child(line(label, type_scale::LABEL_LARGE, ink).min_w(0.0))
        .child(rune::icon(&icons::CLOSE, 18.0).color(ink))
}
