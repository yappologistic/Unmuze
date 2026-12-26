//! Everything that was saved, to find it again.

use std::rc::Rc;

use rune::{Cx, El, GridTrack, GrowthSpec, Key, KeyEvent, Tx};
use rusty_glass::material3::state;
use unmuze_link::protocol::{Library, Msg, Record};

use super::deeds::{Deeds, opens};
use super::download::over;
use super::more::{Action, more};
use super::names::{facts, name};
use super::table::{COLUMNS, FORMAT, GAP, MORE, WIDEST, ending, heading, number, picture, plain};
use crate::app::{Ask, Page, State};
use crate::icons;
use crate::theme::{Look, corner};
use crate::type_scale;
use crate::widgets::{Button, Frame, Kind, RING, layer, line, list_row, placeholder, thumbnail};

mod bar;
pub(super) mod pick;

pub(crate) use bar::SEARCH;
#[cfg(any(test, feature = "snap"))]
pub(crate) use bar::ask_to_clear;

/// The least width of the picture of a tile, and the points between a tile's edge and what is in it.
const TILE: f32 = 208.0;
const INSET: f32 = 8.0;

/// A line of the page: the heading of a group, or records of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Head(usize),
    Rows {
        group: usize,
        /// Records from here on, one in a list and a few in a row of tiles.
        from: usize,
        count: usize,
    },
}

/// Every group under its heading, `across` records in a line.
fn slots(library: &Library, across: usize) -> Vec<Slot> {
    let across = across.max(1);
    let mut slots = Vec::new();
    for (at, group) in library.groups.iter().enumerate() {
        if !group.title.is_empty() {
            slots.push(Slot::Head(at));
        }
        let all = group.records.len();
        slots.extend((0..all).step_by(across).map(|from| Slot::Rows {
            group: at,
            from,
            count: across.min(all - from),
        }));
    }
    slots
}

fn records(library: &Library, group: usize, from: usize, count: usize) -> &[Record] {
    library
        .groups
        .get(group)
        .and_then(|group| group.records.get(from..from + count))
        .unwrap_or_default()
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
    let frame = Frame::new(state, look, "library", "Library").widest(WIDEST);
    if library.total == 0 {
        let action = Button::new(look, "to-download", "Add a link")
            .kind(Kind::Filled)
            .icon(&icons::PLUS)
            .on_press(|state: &mut State| state.go(Page::Download));
        return frame.centred().el(placeholder(
            look,
            "Nothing saved yet",
            "Finished downloads are kept here.",
            action,
        ));
    }
    let frame = frame
        .detail(bar::count(library))
        .actions(bar::whole(state, look, library))
        .bar(bar::find(state, look, library));
    if library.shown == 0 {
        let action = Button::new(look, "reset-all", "Reset filters")
            .icon(&icons::LIST_X)
            .on_press(bar::reset);
        return frame.centred().el(placeholder(
            look,
            "No match",
            "Try fewer words or another filter.",
            action,
        ));
    }
    frame.el(rune::col()
        .w_full()
        .children(bar::chips_below(look, library))
        .children((!state.pages.tiles && look.room(WIDEST) >= COLUMNS).then(|| columns(look)))
        .child(list(state, look, library)))
}

/// What stands in the columns.
fn columns(look: &Look) -> El {
    let quiet = look.scheme.on_surface_variant;
    let word = |text: &str| line(text, type_scale::SECOND, quiet);
    let [picture, _] = picture(look);
    rune::row()
        .key("columns")
        .h(28.0)
        .w_full()
        .items_center()
        .gap(GAP)
        .a11y_hidden()
        .child(word("Title").pl(picture + 12.0).grow(1.0))
        .child(word("Format").w(FORMAT))
        .child(ending(word("Length"), LENGTH))
        .child(ending(word("Saved"), SAVED).mr(look.control() + 4.0))
}

fn list(state: &State, look: &Look, library: &Library) -> El {
    let tiles = state.pages.tiles;
    let across = if tiles { across(look).0 } else { 1 };
    let slots: Rc<[Slot]> = slots(library, across).into();
    let (keys, rows) = (Rc::clone(&slots), Rc::clone(&slots));
    // Rows and tiles have other heights, and must not remember each other's.
    let (key, height) = if tiles {
        ("tiles", 200.0)
    } else {
        ("records", look.row())
    };
    rune::col()
        .key(key)
        .w_full()
        .role("list")
        .label("Saved downloads")
        .on_key(move |state: &mut State, event: &KeyEvent, tx: &mut Tx| {
            walk(state, event, across, tx)
        })
        .growth(GrowthSpec::default())
        .virtual_rows(
            slots.len(),
            height,
            move |state: &State, nth| {
                let library = &state.core.library;
                match keys.get(nth) {
                    Some(Slot::Head(group)) => format!("group/{group}").into(),
                    Some(Slot::Rows { group, from, count }) => {
                        records(library, *group, *from, *count)
                            .first()
                            .map_or_default(|record| line_key(tiles, &record.id))
                            .into()
                    }
                    None => "".into(),
                }
            },
            move |state: &State, nth| {
                let look = state.look();
                let library = &state.core.library;
                match rows.get(nth).copied() {
                    Some(Slot::Head(at)) => library.groups.get(at).map_or_else(rune::el, |group| {
                        let mt = if nth == 0 { 0.0 } else { look.gap() };
                        heading(&look, &group.title, group.records.len(), None).mt(mt)
                    }),
                    Some(Slot::Rows { group, from, count }) => {
                        let records = records(library, group, from, count);
                        if tiles {
                            line_of_tiles(state, &look, records)
                        } else {
                            records
                                .first()
                                .map_or_else(rune::el, |record| saved(state, &look, record))
                        }
                    }
                    None => rune::el(),
                }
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
            let question = Ask {
                title: "Remove it from the library?".into(),
                body: format!("{} leaves the list. The file stays.", record.title),
                yes: "Remove".into(),
                then: Msg::RemoveRecord { id: now.clone() },
            };
            state.ask(key_of(&now), question);
        }
        return true;
    }
    let slots = slots(&library, across);
    let lines: Vec<&[Record]> = slots
        .iter()
        .filter_map(|slot| match slot {
            Slot::Rows { group, from, count } => Some(records(&library, *group, *from, *count)),
            Slot::Head(_) => None,
        })
        .collect();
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
    let scheme = &look.scheme;
    let known = facts(parts, scheme.on_surface_variant);
    if !record.missing {
        return known;
    }
    rune::row()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .items_center()
        .child(
            rune::row()
                .gap(6.0)
                .items_center()
                .child(rune::icon(&icons::CIRCLE_ALERT, 16.0).color(scheme.error))
                .child(
                    rune::text("File is gone")
                        .font(type_scale::SECOND)
                        .color(scheme.error)
                        .nowrap(),
                ),
        )
        .child(known.shrink())
}

/// The columns of the length and of when it was saved. The second also has room for what can be
/// done, which takes the place of the date under the pointer.
pub(super) const LENGTH: f32 = 60.0;
pub(super) const SAVED: f32 = 128.0;

fn saved(state: &State, look: &Look, record: &Record) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let deeds = deeds(state, look, record);
    let columns = look.room(WIDEST) >= COLUMNS;
    let format = plain(&record.format_label);
    let mut parts = vec![&*record.creator];
    if !columns {
        parts.extend([&*format, &record.duration, &record.saved_label]);
    }
    parts.push(&record.playlist_label);
    let said = rune::col()
        .min_w(0.0)
        .grow(1.0)
        .child(name(&record.title, type_scale::TEXT, scheme.on_surface))
        .child(about(look, record, parts));
    let small = thumbnail(state, look, &record.thumbnail, picture(look), record.mode);
    let mut row = list_row(look, look.row(), state.pages.picked.is(&record.id))
        .h(look.row())
        .child(if record.missing {
            small.opacity(GONE)
        } else {
            small
        })
        .child(said);
    if columns {
        let date = number(&*record.saved_label, quiet);
        let end = rune::row().w(SAVED).h_full().items_center().justify_end();
        let end = if record.missing {
            end.children(again(&deeds, record, Kind::Text))
        } else {
            end.gap(4.0)
                .child(
                    rune::row()
                        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                        .items_center()
                        .justify_end()
                        .group_opacity(1.0, 0.0)
                        .child(date),
                )
                .children(deeds.buttons(Kind::Text))
        };
        row = row.child(
            rune::row()
                .ml(MORE)
                .h_full()
                .gap(GAP)
                .items_center()
                .child(line(format, type_scale::SECOND, quiet).w(FORMAT))
                .child(ending(number(&*record.duration, quiet), LENGTH))
                .child(end),
        );
    } else if record.missing {
        row = row.children(again(&deeds, record, Kind::Text));
    }
    whole(
        row.child(menu(state, look, &deeds, record).ml(4.0 - MORE)),
        &deeds,
        record,
    )
}

/// How much is seen of the picture of a file that is gone.
const GONE: f32 = 0.4;

fn line_of_tiles(state: &State, look: &Look, records: &[Record]) -> El {
    let (across, width) = across(look);
    rune::row()
        .mx(-INSET)
        .grid_columns(&vec![GridTrack::new(0.0, 1.0); across])
        .children(
            records
                .iter()
                .map(|record| tile(state, look, record, width)),
        )
}

/// How much of the ink is in the ground of the tile that is picked, as in a row.
const PICKED: f32 = 0.10;

/// The picture with the length on it, and below it what it is.
fn tile(state: &State, look: &Look, record: &Record, width: f32) -> El {
    let deeds = deeds(state, look, record);
    let size = [width, (width * 9.0 / 16.0).round()];
    let picture = thumbnail(state, look, &record.thumbnail, size, record.mode).radius(0.0);
    let mut cover = rune::el()
        .w_full()
        .h(size[1])
        .clip_rounded(corner::MENU)
        .child(if record.missing {
            picture.opacity(GONE)
        } else {
            picture
        });
    if !record.duration.is_empty() {
        cover = cover.child(over(&record.duration).pin(None, None, Some(8.0), Some(8.0)));
    }
    // These lie on the picture, which can have any colour.
    let at_top = |row: El| row.pin(None, Some(8.0), Some(8.0), None);
    if record.missing {
        cover = cover.children(again(&deeds, record, Kind::Tonal).map(at_top));
    } else {
        cover = cover.child(at_top(
            rune::row().gap(4.0).children(deeds.buttons(Kind::Tonal)),
        ));
    }
    let format = plain(&record.format_label);
    let said = rune::col()
        .min_w(0.0)
        .grow(1.0)
        .child(name(
            &record.title,
            type_scale::TEXT,
            look.scheme.on_surface,
        ))
        .child(about(
            look,
            record,
            // Beside "File is gone" there is no room for more.
            [&*record.creator, &format]
                .into_iter()
                .filter(|_| !record.missing),
        ));
    let picked = state.pages.picked.is(&record.id);
    let (sheet, ink) = (look.sheet(), look.scheme.on_surface);
    let fill = if picked {
        layer(sheet, ink, PICKED)
    } else {
        sheet
    };
    let tile = rune::col()
        .min_w(0.0)
        .fill(fill)
        .hover_fill(layer(fill, ink, state::HOVER))
        .focus_ring(RING[0], -RING[0], look.scheme.primary)
        .padding(INSET)
        .gap(INSET)
        // Around the corner of the picture, which is this much further in.
        .radius(corner::MENU + INSET)
        .child(cover)
        .child(
            rune::row()
                .w_full()
                .gap(4.0)
                .items_center()
                .child(said)
                .child(menu(state, look, &deeds, record)),
        );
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
    record
        .has_source
        .then(|| deeds.button("again", "Get it again", kind, use_again(record)))
}

fn menu(state: &State, look: &Look, deeds: &Deeds<'_>, record: &Record) -> El {
    let mut lines = if record.missing {
        Vec::new()
    } else {
        deeds.lines()
    };
    lines.push(deeds.copy_path());
    if record.has_source {
        let again = Action::new(&icons::ROTATE_CCW, "Get it again", use_again(record));
        lines.extend([deeds.copy_link(), again]);
    }
    lines.push(deeds.remove(|id| Msg::RemoveRecord { id }));
    more(
        state,
        look,
        &deeds.key("more"),
        &record.title,
        deeds.tab,
        lines,
    )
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
                    .filter_map(|slot| match slot {
                        Slot::Rows { group, from, count } => {
                            Some(records(&library, *group, *from, *count))
                        }
                        Slot::Head(_) => None,
                    })
                    .flatten()
                    .map(|record| &*record.id)
                    .collect();
                let all: Vec<&str> = library
                    .groups
                    .iter()
                    .flat_map(|group| &group.records)
                    .map(|record| &*record.id)
                    .collect();
                assert_eq!(ids, all, "{grouping:?}, {across} across");
            }
        }
    }
}
