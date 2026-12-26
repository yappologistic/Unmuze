//! What of the library is shown, and how.

use rune::{Align, El, ScrollSpec, Side};
use rusty_glass::material3::{Elevation, state};
use unmuze_link::protocol::{DateRange, Filter, Grouping, Library, Mode, Msg, Platform};

use super::super::more::{Action, more, see_through};
use super::super::table::WIDEST;
use crate::app::{Ask, State};
use crate::icons;
use crate::theme::{Look, corner};
use crate::type_scale;
use crate::widgets::{Button, IconButton, Kind, RING, Segments, TextField, floating, layer, line};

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
            .mr(12.0)
            .gap(6.0)
            .items_center()
            .child(rune::icon(&icons::CIRCLE_ALERT, 16.0).color(ink))
            .child(line(said, type_scale::SECOND, ink)),
    )
}

/// Below this width there is room for the controls alone.
const NARROW: f32 = 560.0;
/// From this width on, what is filtered stands beside the search.
const BESIDE: f32 = 760.0;

/// How the records are laid out, and what is done with all of them.
pub(super) fn whole(state: &State, look: &Look, library: &Library) -> El {
    let ground = see_through(look.scheme.on_surface_variant);
    let view = |key: &'static str, icon, label: &'static str, tiles: bool| {
        IconButton::new(look, key, icon, label)
            .ground(ground)
            .checked(state.pages.tiles == tiles)
            .on_press(move |state: &mut State| state.pages.tiles = tiles)
            .el()
    };
    let whole = vec![
        Action::new(
            &icons::REFRESH_CW,
            "Look for the files again",
            |state: &mut State| state.send(Msg::RefreshLibrary),
        ),
        Action::new(&icons::TRASH_2, "Clear the library", ask_to_clear).danger(),
    ];
    rune::row()
        .gap(4.0)
        .items_center()
        .children(if look.room(WIDEST) < NARROW {
            None
        } else {
            gone(look, library)
        })
        .child(view("as-list", &icons::LIST, "List", false))
        .child(view("as-tiles", &icons::LAYOUT_GRID, "Tiles", true))
        .child(more(state, look, "library/more", "the library", 0, whole))
}

/// The kind, the search, and what else is asked for.
pub(super) fn find(state: &State, look: &Look, library: &Library) -> El {
    let clear = (!state.pages.search.text().is_empty()).then(|| {
        IconButton::new(look, "clear-search", &icons::X, "Clear the search")
            .ground(see_through(look.scheme.on_surface_variant))
            .on_press(|state: &mut State| {
                state.pages.search.put("");
                filter(state, |_| {});
            })
            .el()
    });
    let field = TextField::new(look, SEARCH, &state.pages.search.edit, "Search the library")
        .placeholder("Search")
        .icon(&icons::SEARCH)
        .height(look.control())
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
        .grow(1.0);
    let beside = look.room(WIDEST) >= BESIDE;
    rune::row()
        .key("library-bar")
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .items_center()
        .child(kinds(look, library))
        .child(field)
        .children(beside.then(|| chips(look, library)).flatten())
        .child(menu(state, look, library))
}

/// All, audio or video, and how many of each the other filters leave.
fn kinds(look: &Look, library: &Library) -> El {
    let kind = match library.filter.mode {
        None => 0,
        Some(Mode::Audio) => 1,
        Some(Mode::Video) => 2,
    };
    let counted = look.room(WIDEST) >= NARROW;
    let named = |name: &str, count: u32| {
        if counted {
            format!("{name} {count}")
        } else {
            name.to_owned()
        }
    };
    let (audio, video) = (library.audio, library.video);
    Segments::new(look, "kind", "Audio or video", kind)
        .item(named("All", audio + video))
        .item(named("Audio", audio))
        .item(named("Video", video))
        .on_choose(|state: &mut State, index, _| {
            filter(state, |filter| {
                filter.mode = match index {
                    1 => Some(Mode::Audio),
                    2 => Some(Mode::Video),
                    _ => None,
                };
            });
        })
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
    let toggle = |state: &mut State| state.toggle_menu(MENU);
    let button = if look.room(WIDEST) < NARROW {
        IconButton::new(look, MENU, &icons::SLIDERS_HORIZONTAL, "Filter")
            .kind(Kind::Outlined)
            .expanded(open)
            .on_press(toggle)
            .el()
    } else {
        Button::new(look, MENU, "Filter")
            .kind(Kind::Outlined)
            .ground(see_through(look.scheme.on_surface))
            .icon(&icons::SLIDERS_HORIZONTAL)
            .on_press(toggle)
            .el()
            .expanded(open)
    };
    rune::row()
        .child(button)
        .children(open.then(|| panel(look, library)))
}

fn panel(look: &Look, library: &Library) -> El {
    let now = &library.filter;
    let surface = look.raised();
    let mut parts = Vec::new();
    if library.platforms.len() > 1 || now.platform.is_some() {
        let some = PLATFORMS
            .iter()
            .filter(|(platform, value)| {
                now.platform == Some(*platform)
                    || library
                        .platforms
                        .iter()
                        .any(|choice| choice.value == *value)
            })
            .map(|(platform, _)| (Some(*platform), platform_label(library, *platform)));
        let all = std::iter::once((None, "Any")).chain(some).collect();
        let first = parts.is_empty();
        parts.push(choices(
            (look, first),
            ["platform", "Source"],
            all,
            now.platform,
            |filter, platform| filter.platform = platform,
        ));
    }
    if library.from_playlists > 0 || now.playlist.is_some() {
        let first = parts.is_empty();
        parts.push(choices(
            (look, first),
            ["saves", "Kind"],
            SAVES.to_vec(),
            now.playlist,
            |filter, playlist| filter.playlist = playlist,
        ));
    }
    let first = parts.is_empty();
    parts.push(choices(
        (look, first),
        ["dates", "When"],
        DATES.to_vec(),
        now.dates,
        |filter, dates| filter.dates = dates,
    ));
    parts.push(choices(
        (look, false),
        ["grouping", "Group by"],
        GROUPS.to_vec(),
        now.grouping,
        |filter, grouping| filter.grouping = grouping,
    ));
    let panel = rune::col()
        .key("filter/panel")
        .anchored(MENU, Side::Bottom, Align::End, 4.0)
        .w((look.width - 32.0).min(376.0))
        .max_h((look.height - 144.0).max(160.0))
        .radius(corner::MENU)
        .fill(surface)
        .raise()
        .role("dialog")
        .label("Filter")
        .modal(true, |state: &mut State| state.menu = None)
        .on_unmount(State::menu_left(MENU))
        .child(
            rune::col()
                .w_full()
                .shrink()
                .min_h(0.0)
                .padding(16.0)
                .gap(16.0)
                .scroll(ScrollSpec::default())
                .children(parts),
        );
    floating(panel, look, Elevation::Level2)
}

/// One of a few, all of them in sight. The panel stays open, because what is asked for can be more
/// than one thing. The keyboard begins in the `first`.
fn choices<T: Copy + PartialEq + 'static>(
    (look, first): (&Look, bool),
    [key, title]: [&'static str; 2],
    all: Vec<(T, &str)>,
    now: T,
    set: fn(&mut Filter, T),
) -> El {
    let scheme = &look.scheme;
    let surface = look.raised();
    let all = all.into_iter().enumerate().map(|(index, (value, label))| {
        let on = value == now;
        let (fill, ink) = if on {
            (layer(surface, scheme.on_surface, 0.10), scheme.on_surface)
        } else {
            (surface, scheme.on_surface)
        };
        let outline = if on { fill } else { scheme.outline_variant };
        let chip = rune::row()
            .key(format!("{key}/{index}"))
            .h(28.0)
            .px(12.0)
            .items_center()
            .radius(corner::CONTROL)
            .border(1.0, outline)
            .fill(fill)
            .hover_fill(state::layer(fill, ink, state::HOVER))
            .press_fill(state::layer(fill, ink, state::PRESSED))
            .focus_ring(RING[0], RING[1], scheme.primary)
            .role("radio")
            .label(label)
            .checked(on)
            .focus_selected(on)
            .focusable(true)
            .press_on_return()
            .on_press(move |state: &mut State| filter(state, |filter| set(filter, value)))
            .child(line(label, type_scale::SECOND, ink));
        if on && first { chip.autofocus() } else { chip }
    });
    rune::col()
        .w_full()
        .gap(8.0)
        .child(line(title, type_scale::SECOND, scheme.on_surface_variant))
        .child(
            rune::row()
                .key(key)
                .w_full()
                .flex_wrap()
                .gaps(8.0, 8.0)
                .role("radiogroup")
                .label(title)
                .focus_group()
                .children(all),
        )
}

/// The filters of the menu that hold, one chip for each. A press takes it away.
fn chips(look: &Look, library: &Library) -> Option<El> {
    let now = &library.filter;
    let mut chips = Vec::new();
    if let Some(platform) = now.platform {
        let label = platform_label(library, platform);
        chips.push(chip(look, "platform", label, |filter| {
            filter.platform = None;
        }));
    }
    let [_, saves @ ..] = &SAVES;
    if let Some((_, label)) = saves.iter().find(|(one, _)| *one == now.playlist) {
        chips.push(chip(look, "saves", label, |filter| filter.playlist = None));
    }
    let [_, dates @ ..] = &DATES;
    if let Some((_, label)) = dates.iter().find(|(one, _)| *one == now.dates) {
        chips.push(chip(look, "dates", label, |filter| {
            filter.dates = DateRange::All;
        }));
    }
    let all = (chips.len() > 1).then(|| {
        Button::new(look, "reset-all", "Reset all")
            .kind(Kind::Text)
            .ground(see_through(look.scheme.on_surface))
            .on_press(reset)
            .el()
    });
    (!chips.is_empty()).then(|| {
        rune::row()
            .key("active")
            .gap(8.0)
            .items_center()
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
    rune::row()
        .key(format!("active/{key}"))
        .h(28.0)
        .pl(10.0)
        .pr(6.0)
        .gap(4.0)
        .items_center()
        .radius(corner::CONTROL)
        .fill(fill)
        .hover_fill(state::layer(fill, ink, state::HOVER))
        .press_fill(state::layer(fill, ink, state::PRESSED))
        .focus_ring(RING[0], RING[1], look.scheme.primary)
        .role("button")
        .label(format!("Remove the filter {label}"))
        .focusable(true)
        .press_on_return()
        .on_press(move |state: &mut State| filter(state, clear))
        .child(line(label, type_scale::SECOND, ink))
        .child(rune::icon(&icons::X, 16.0).color(ink))
}
