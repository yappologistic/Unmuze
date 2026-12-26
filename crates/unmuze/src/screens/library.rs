//! Everything that was saved, to find it again.

use std::ops::Range;

use rune::{Cx, El, GridTrack, Key, KeyEvent, Tx};
use rusty_glass::material3::state;
use unmuze_link::protocol::{Library, Msg, Record};

use super::deeds::{Deeds, opens};
use super::download::over;
use super::more::{Action, more};
use super::names::{alert, facts, name};
use super::question;
use super::table::{
    FORMAT, GAP, MORE, WIDEST, above, add_a_link, ending, has_columns, heading, number, picture,
    plain, rows,
};
use crate::app::{Page, State};
use crate::icons;
use crate::theme::{Look, corner};
use crate::type_scale;
use crate::widgets::{
    Button, Frame, Kind, below, beside, layer, line, list_row, over_all, rest, ring_inside,
    thumbnail,
};

mod bar;
pub(super) mod pick;

pub(crate) use bar::SEARCH;
#[cfg(any(test, feature = "snap"))]
pub(crate) use bar::ask_to_clear;

/// The least width of the picture of a tile, and the points between a tile's edge and what is in it.
const TILE: f32 = 208.0;
const INSET: f32 = 8.0;

/// A line of the page: the heading of a group, or records of it.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Slot {
    Head(usize),
    /// One record in a list, and a few in a row of tiles.
    Rows(usize, Range<usize>),
}

/// Every group under its heading, `across` records in a line.
fn slots(library: &Library, across: usize) -> Vec<Slot> {
    let mut slots = Vec::new();
    for (at, group) in library.groups.iter().enumerate() {
        if !group.title.is_empty() {
            slots.push(Slot::Head(at));
        }
        let all = group.records.len();
        let starts = (0..all).step_by(across.max(1));
        slots.extend(starts.map(|from| Slot::Rows(at, from..all.min(from + across.max(1)))));
    }
    slots
}

/// The records in a line, and none in the line of a heading.
fn records<'a>(library: &'a Library, slot: &Slot) -> &'a [Record] {
    let Slot::Rows(group, places) = slot else {
        return &[];
    };
    let group = library.groups.get(*group);
    let records = group.and_then(|group| group.records.get(places.clone()));
    records.unwrap_or_default()
}

/// How many tiles stand beside each other, and how wide their pictures are. The outer pictures begin
/// and end where the page does.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "a few tiles"
)]
fn across(look: &Look) -> (usize, f32) {
    let room = look.room(WIDEST) + 2.0 * INSET;
    let many = (room / (TILE + 2.0 * INSET)).max(1.0) as usize;
    (many, room / many as f32 - 2.0 * INSET)
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = state.look();
    let look = &*look;
    let library = &*state.core.library;
    let count = bar::count(library);
    let mut frame = Frame::new(state, look, "library", WIDEST);
    frame.title = "Library";
    if library.total == 0 {
        let says = ["Nothing saved yet", "Finished downloads are kept here."];
        return frame.nothing(says, add_a_link(look));
    }
    frame.detail = &count;
    frame.actions = Some(bar::whole(state, look, library));
    frame.bar = Some(bar::find(state, look, library));
    if library.shown == 0 {
        let reset = Button::new(look, "reset-all", "Reset filters").icon(&icons::LIST_X);
        let says = ["No match", "Try fewer words or another filter."];
        return frame.nothing(says, reset.on_press(bar::reset));
    }
    let columns = !state.pages.tiles && has_columns(look);
    frame.el(below(0.0)
        .children(bar::chips_below(look, library))
        .children(columns.then(|| heads(look)))
        .child(list(state, look, library)))
}

/// What stands in the columns.
fn heads(look: &Look) -> El {
    let quiet = look.scheme.on_surface_variant;
    let word = |text: &str| line(text, type_scale::SECOND, quiet);
    let [picture, _] = picture(look);
    beside(GAP)
        .key("columns")
        .h(28.0)
        .w_full()
        .a11y_hidden()
        .child(word("Title").pl(picture + 12.0).grow(1.0))
        .child(word("Format").w(FORMAT))
        .child(ending(word("Length"), LENGTH))
        .child(ending(word("Saved"), SAVED).mr(look.control() + 4.0))
}

fn list(state: &State, look: &Look, library: &Library) -> El {
    let tiles = state.pages.tiles;
    // Rows and tiles have other heights, and must not remember each other's.
    let (across, key, height) = if tiles {
        (across(look).0, "tiles", 200.0)
    } else {
        (1, "records", look.row())
    };
    let list = rune::col().key(key).role("list").label("Saved downloads");
    let list = list.on_key(move |state: &mut State, event: &KeyEvent, tx: &mut Tx| {
        walk(state, event, across, tx)
    });
    rows(
        list,
        slots(library, across),
        height,
        move |state, slot| match slot {
            Slot::Head(group) => Some(format!("group/{group}")),
            Slot::Rows(..) => {
                let first = records(&state.core.library, slot).first();
                first.map(|record| line_key(tiles, &record.id))
            }
        },
        move |state, look, nth, slot| match (slot, records(&state.core.library, slot)) {
            (Slot::Head(at), _) => state.core.library.groups.get(*at).map(|group| {
                let count = group.records.len();
                heading(look, &group.title, count, None).mt(above(look, nth))
            }),
            (_, records) if tiles => Some(line_of_tiles(state, look, records)),
            (_, records) => records.first().map(|record| saved(state, look, record)),
        },
    )
}

/// What the key of a record begins with.
const RECORD: &str = "record/";

fn key_of(id: &str) -> String {
    format!("{RECORD}{id}")
}

/// The key of the line that begins with the record `id`.
fn line_key(tiles: bool, id: &str) -> String {
    if tiles {
        format!("tiles/{id}")
    } else {
        key_of(id)
    }
}

/// The keys of the list: arrows pick another record, Delete asks to take the picked one away.
fn walk(state: &mut State, event: &KeyEvent, across: usize, tx: &mut Tx) -> bool {
    // The buttons of a record keep their own keys.
    let Some(now) = tx.focused().and_then(|key| key.strip_prefix(RECORD)) else {
        return false;
    };
    let now = now.to_owned();
    let library = std::sync::Arc::clone(&state.core.library);
    if event.key == Key::Delete {
        if let Some(record) = pick::all(&library).find(|record| record.id == now) {
            let body = format!("{} leaves the list. The file stays.", record.title);
            let then = Msg::RemoveRecord { id: now.clone() };
            let question = question("Remove it from the library?", body, "Remove", then);
            state.ask(key_of(&now), question);
        }
        return true;
    }
    let slots = slots(&library, across);
    let lines = slots.iter().map(|slot| records(&library, slot));
    let lines: Vec<&[Record]> = lines.filter(|line| !line.is_empty()).collect();
    let Some((line, at)) = pick::go(&lines, &now, &event.key) else {
        return false;
    };
    if let Some(line) = lines.get(line)
        && let (Some(first), Some(record)) = (line.first(), line.get(at))
    {
        state.pages.picked.set(&library, &record.id);
        tx.scroll_into_view(line_key(state.pages.tiles, &first.id));
        // Far away it is only built by the reveal, a picture after this one.
        tx.focus_when_shown(key_of(&record.id), true);
    }
    true
}

/// Some of what is known of a record, in one quiet line. A file that is gone is said first.
fn about<'a>(look: &Look, record: &'a Record, parts: impl IntoIterator<Item = &'a str>) -> El {
    let known = facts(parts, look.scheme.on_surface_variant);
    if !record.missing {
        return known;
    }
    let gone = alert(look, "File is gone");
    beside(12.0)
        .w_full()
        .min_w(0.0)
        .child(gone)
        .child(known.shrink())
}

/// The columns of the length and of when it was saved. The second also has room for what can be
/// done, which takes the place of the date under the pointer.
pub(super) const LENGTH: f32 = 64.0;
pub(super) const SAVED: f32 = 128.0;

fn saved(state: &State, look: &Look, record: &Record) -> El {
    let quiet = look.scheme.on_surface_variant;
    let deeds = deeds(state, look, record);
    let columns = has_columns(look);
    let format = plain(&record.format_label);
    let mut parts = vec![&*record.creator];
    if !columns {
        parts.extend([&*format, &record.duration, &record.saved_label]);
    }
    parts.push(&record.playlist_label);
    let mut row = list_row(look, look.row(), state.pages.picked.is(&record.id))
        .h(look.row())
        .child(shown(state, look, record, picture(look)))
        .child(called(look, record, parts));
    let again = again(&deeds, record, Kind::Text);
    if columns {
        let end = rune::row().w(SAVED).h_full().items_center().justify_end();
        let end = if record.missing {
            end.children(again)
        } else {
            let date = number(&*record.saved_label, quiet);
            let date = over_all(rune::row())
                .items_center()
                .justify_end()
                .child(date);
            end.gap(4.0)
                .child(date.group_opacity(1.0, 0.0))
                .children(deeds.buttons(Kind::Text))
        };
        row = row.child(
            beside(GAP)
                .key("columns")
                .ml(MORE)
                .h_full()
                .child(line(format, type_scale::SECOND, quiet).w(FORMAT))
                .child(ending(number(&*record.duration, quiet), LENGTH))
                .child(end),
        );
    } else {
        row = row.children(again);
    }
    let menu = menu(state, look, &deeds, record).ml(4.0 - MORE);
    whole(row.child(menu), &deeds, record)
}

/// Its picture, faint where the file is gone.
fn shown(state: &State, look: &Look, record: &Record, size: [f32; 2]) -> El {
    let picture = thumbnail(state, look, &record.thumbnail, size, record.mode);
    if record.missing {
        picture.opacity(0.4)
    } else {
        picture
    }
}

/// Its name, and what is known of it.
fn called<'a>(look: &Look, record: &'a Record, parts: impl IntoIterator<Item = &'a str>) -> El {
    rest(rune::col())
        .child(name(
            &record.title,
            type_scale::TEXT,
            look.scheme.on_surface,
        ))
        .child(about(look, record, parts))
}

fn line_of_tiles(state: &State, look: &Look, records: &[Record]) -> El {
    let (across, width) = across(look);
    let tiles = records
        .iter()
        .map(|record| tile(state, look, record, width));
    let columns = vec![GridTrack::new(0.0, 1.0); across];
    rune::row()
        .mx(-INSET)
        .grid_columns(&columns)
        .children(tiles)
}

/// How much of the ink is in the ground of the tile that is picked, as in a row.
const PICKED: f32 = 0.10;

/// The picture with the length on it, and below it what it is.
fn tile(state: &State, look: &Look, record: &Record, width: f32) -> El {
    let deeds = deeds(state, look, record);
    let size = [width, (width * 9.0 / 16.0).round()];
    let mut cover = rune::el()
        .w_full()
        .h(size[1])
        .clip_rounded(corner::MENU)
        .child(shown(state, look, record, size).radius(0.0));
    if !record.duration.is_empty() {
        cover = cover.child(over(&record.duration).pin(None, None, Some(8.0), Some(8.0)));
    }
    // These lie on the picture, which can have any colour.
    let at_top = |row: El| row.pin(None, Some(8.0), Some(8.0), None);
    let again = again(&deeds, record, Kind::Tonal).map(at_top);
    let format = plain(&record.format_label);
    let mut parts = Vec::new();
    // Beside "File is gone" there is no room for more.
    if !record.missing {
        let buttons = rune::row().gap(4.0).children(deeds.buttons(Kind::Tonal));
        cover = cover.child(at_top(buttons));
        parts.extend([&*record.creator, &format]);
    }
    let picked = state.pages.picked.is(&record.id);
    let (sheet, ink) = (look.sheet(), look.scheme.on_surface);
    let fill = layer(sheet, ink, if picked { PICKED } else { 0.0 });
    let foot = beside(4.0)
        .w_full()
        .child(called(look, record, parts))
        .child(menu(state, look, &deeds, record));
    let tile = ring_inside(rune::col(), look)
        .min_w(0.0)
        .fill(fill)
        .hover_fill(layer(fill, ink, state::HOVER))
        .padding(INSET)
        .gap(INSET)
        // Around the corner of the picture, which is this much further in.
        .radius(corner::MENU + INSET)
        .child(cover.children(again))
        .child(foot);
    whole(tile, &deeds, record)
}

/// What can be done with a record. Tab stops at one record of the list alone and at its buttons,
/// and the arrows go to the others.
fn deeds<'a>(state: &State, look: &'a Look, record: &'a Record) -> Deeds<'a> {
    let stops = state.pages.picked.stops(&state.core.library, &record.id);
    Deeds::new(look, &record.id, if stops { 0 } else { -1 })
}

/// Takes the link of a record to the page for links.
fn use_again(record: &Record) -> impl Fn(&mut State) + Clone + 'static {
    let id = record.id.clone();
    move |state: &mut State| {
        state.send(Msg::UseRecord { id: id.clone() });
        state.go(Page::Download);
    }
}

/// For a file that is gone, if one knows where it came from.
fn again(deeds: &Deeds<'_>, record: &Record, kind: Kind) -> Option<El> {
    let there = record.missing && record.has_source;
    there.then(|| deeds.button("again", "Get it again", kind, use_again(record)))
}

fn menu(state: &State, look: &Look, deeds: &Deeds<'_>, record: &Record) -> El {
    let mut lines = Vec::new();
    if !record.missing {
        lines.extend(deeds.lines());
    }
    lines.push(deeds.copy_path());
    if record.has_source {
        let again = Action::new(&icons::ROTATE_CCW, "Get it again", use_again(record));
        lines.extend([deeds.copy_link(), again]);
    }
    let remove = if record.missing {
        "Remove from list"
    } else {
        "Remove, keep the file"
    };
    lines.push(deeds.line(&icons::X, remove, |id| Msg::RemoveRecord { id }));
    let key = deeds.key("more");
    more(state, look, &key, &record.title, deeds.tab, lines)
}

/// What a row and a tile have in common: a press picks it, and a second one or Return opens it.
fn whole(el: El, deeds: &Deeds<'_>, record: &Record) -> El {
    let id = record.id.clone();
    let el = el
        .role("listitem")
        .label(record.title.clone())
        .tab_index(deeds.tab)
        .on_press(move |state: &mut State| {
            let library = std::sync::Arc::clone(&state.core.library);
            state.pages.picked.set(&library, &id);
        });
    let key = key_of(&record.id);
    if !record.missing {
        let open = deeds.send(|id| Msg::OpenFile { id });
        opens(el, &key, "Return opens the file", open)
    } else if record.has_source {
        opens(el, &key, "Return gets it again", use_again(record))
    } else {
        opens(el, &key, "The file is gone", |_| {})
    }
}

#[cfg(test)]
mod tests {
    use unmuze_link::protocol::Grouping;

    use super::super::fixtures;
    use super::*;

    #[test]
    fn every_record_has_one_place_in_a_list_and_in_tiles() {
        for grouping in [Grouping::None, Grouping::Date, Grouping::Platform] {
            let library = fixtures::library(23, grouping);
            for across in [0, 1, 3, 4, 40] {
                let slots = slots(&library, across);
                let ids: Vec<&str> = slots
                    .iter()
                    .flat_map(|slot| records(&library, slot))
                    .map(|record| &*record.id)
                    .collect();
                let all: Vec<&str> = pick::all(&library).map(|record| &*record.id).collect();
                assert_eq!(ids, all, "{grouping:?}, {across} across");
            }
        }
    }
}
