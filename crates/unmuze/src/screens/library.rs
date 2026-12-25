//! Everything that was saved, to find it again.

use std::rc::Rc;

use rune::{Color, Cx, El, GridTrack, GrowthSpec, Key, KeyEvent, Tx};
use rusty_glass::material3::shape;
use unmuze_link::protocol::{Library, Msg, Record};

use super::download::{WIDEST, over};
use super::more::{Action, more, on_hover, opens};
use super::names::{facts, name};
use super::queue::picture;
use crate::app::{Ask, Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{Button, Frame, IconButton, Kind, empty, line, section, thumbnail};

mod bar;
pub(super) mod pick;

pub(crate) use bar::SEARCH;
#[cfg(any(test, feature = "snap"))]
pub(crate) use bar::ask_to_clear;

/// The least width of a tile, and the space between two.
const TILE: f32 = 224.0;
const GAP: f32 = 16.0;

/// A line of the page: the heading of a group, or records of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Head(usize),
    Rows {
        group: usize,
        /// Records from here on, one in a list and a few in a row of tiles.
        from: usize,
        count: usize,
        last: bool,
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
            last: from + across >= all,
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

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a few tiles"
)]
fn across(look: &Look) -> usize {
    ((look.room(WIDEST) + GAP) / (TILE + GAP)).max(1.0) as usize
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = state.look();
    let look = &*look;
    let library = &*state.core.library;
    if library.total == 0 {
        let action = Button::new(look, "to-download", "Add a link")
            .kind(Kind::Filled)
            .icon(&icons::ADD)
            .on_press(|state: &mut State| state.go(Page::Download))
            .el();
        return Frame::new(state, look, "library", "Library")
            .widest(WIDEST)
            .centred()
            .el(empty(
                look,
                &icons::VIDEO_LIBRARY,
                "Nothing saved yet",
                "Finished downloads are kept here.",
                action,
            ));
    }
    let below = if library.shown == 0 {
        let action = Button::new(look, "reset-all", "Reset filters")
            .on_press(bar::reset)
            .el();
        empty(
            look,
            &icons::SEARCH,
            "No match",
            "Try fewer words or another filter.",
            action,
        )
    } else {
        list(state, look, library)
    };
    Frame::new(state, look, "library", "")
        .widest(WIDEST)
        .top(bar::HIGH, bar::find(state, look))
        .el(rune::col()
            .w_full()
            .gap(look.gap())
            .child(bar::filters(state, look, library))
            .child(below))
}

fn list(state: &State, look: &Look, library: &Library) -> El {
    let tiles = state.pages.tiles;
    let across = if tiles { across(look) } else { 1 };
    let slots: Rc<[Slot]> = slots(library, across).into();
    let (keys, rows) = (Rc::clone(&slots), Rc::clone(&slots));
    rune::col()
        // Rows and tiles have other heights, and must not remember each other's.
        .key(if tiles { "tiles" } else { "records" })
        .w_full()
        .role("list")
        .label("Saved downloads")
        .on_key(move |state: &mut State, event: &KeyEvent, tx: &mut Tx| {
            walk(state, event, across, tx)
        })
        .growth(GrowthSpec::default())
        .virtual_rows(
            slots.len(),
            if tiles { 230.0 } else { 80.0 },
            move |state: &State, nth| {
                let library = &state.core.library;
                match keys.get(nth) {
                    Some(Slot::Head(group)) => format!("group/{group}").into(),
                    Some(Slot::Rows {
                        group, from, count, ..
                    }) => records(library, *group, *from, *count)
                        .first()
                        .map_or_default(|record| {
                            line_key(tiles, &record.id)
                        })
                        .into(),
                    None => "".into(),
                }
            },
            move |state: &State, nth| {
                let look = state.look();
                let library = &state.core.library;
                match rows.get(nth).copied() {
                    Some(Slot::Head(at)) => {
                        library.groups.get(at).map_or_else(rune::el, |group| {
                            let title = format!("{} · {}", group.title, group.records.len());
                            section(&look, &title, None)
                                .h(32.0)
                                .mt(if nth == 0 { 0.0 } else { look.gap() })
                                .mb(4.0)
                        })
                    }
                    Some(Slot::Rows {
                        group,
                        from,
                        count,
                        last,
                    }) => {
                        let records = records(library, group, from, count);
                        if tiles {
                            line_of_tiles(state, &look, records, across)
                        } else {
                            let [top, bottom] = [from == 0, last].map(|outer| {
                                if outer {
                                    look.corner()
                                } else {
                                    shape::EXTRA_SMALL
                                }
                            });
                            records.first().map_or_else(rune::el, |record| {
                                row(state, &look, record)
                                    .corners([top, top, bottom, bottom])
                                    .mb(if last { 0.0 } else { 2.0 })
                            })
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
            Slot::Rows {
                group, from, count, ..
            } => Some(records(&library, *group, *from, *count)),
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
        tx.focus(key_of(&record.id), true);
    }
    true
}

/// Some of what is known of a record, in one quiet line. A file that is gone is said first.
fn about<'a>(
    look: &Look,
    record: &Record,
    parts: impl IntoIterator<Item = &'a str>,
    quiet: Color,
) -> El {
    let scheme = &look.scheme;
    let known = facts(parts, type_scale::BODY_SMALL, quiet);
    if !record.missing {
        return known;
    }
    rune::row()
        .w_full()
        .min_w(0.0)
        .gap(6.0)
        .items_center()
        .child(rune::icon(&icons::ERROR_FILLED, 16.0).color(scheme.error))
        .child(
            rune::text("File is gone")
                .font(type_scale::BODY_SMALL)
                .color(scheme.error)
                .nowrap(),
        )
        .child(known.shrink())
}

/// From this width on, the date has a column of its own.
const DATED: f32 = 760.0;

fn row(state: &State, look: &Look, record: &Record) -> El {
    let (deeds, quiet) = Deeds::new(state, look, record);
    let dated = !record.missing && look.room(WIDEST) >= DATED;
    let parts = [
        &*record.creator,
        &record.format_label,
        &record.duration,
        if dated { "" } else { &*record.saved_label },
        &record.playlist_label,
    ];
    let said = rune::col()
        .min_w(0.0)
        .grow(1.0)
        .gap(2.0)
        .child(name(
            &record.title,
            type_scale::BODY_LARGE,
            look.scheme.on_surface,
        ))
        .child(about(look, record, parts, quiet));
    let end = if record.missing {
        deeds.again()
    } else {
        // The date makes room for what can be done, in the same place.
        dated.then(|| {
            let date = line(&*record.saved_label, type_scale::BODY_SMALL, quiet);
            rune::row()
                .w(ACTIONS)
                .justify_end()
                .items_center()
                .gap(4.0)
                .child(
                    rune::row()
                        .pin(Some(0.0), Some(0.0), Some(8.0), Some(0.0))
                        .items_center()
                        .justify_end()
                        .group_opacity(1.0, 0.0)
                        .child(date),
                )
                .child(on_hover(deeds.open()))
                .child(on_hover(deeds.folder()))
        })
    };
    let row = rune::row()
        .w_full()
        .pl(16.0)
        .pr(8.0)
        .py(if look.compact { 8.0 } else { 12.0 })
        .gap(16.0)
        .items_center()
        .child(thumbnail(
            state,
            look,
            &record.thumbnail,
            picture(look),
            record.mode,
        ))
        .child(said)
        .child(
            rune::row()
                .gap(4.0)
                .items_center()
                .children(end)
                .child(deeds.more(state)),
        );
    deeds.whole(row)
}

/// The width that the date and the two buttons in its place take.
const ACTIONS: f32 = 128.0;

fn line_of_tiles(state: &State, look: &Look, records: &[Record], across: usize) -> El {
    rune::row()
        .w_full()
        .pb(GAP)
        .gap(GAP)
        .grid_columns(&vec![GridTrack::new(0.0, 1.0); across])
        .children(
            records
                .iter()
                .map(|record| tile(state, look, record, across)),
        )
}

/// The picture from edge to edge with the length on it, and one line on what it is.
fn tile(state: &State, look: &Look, record: &Record, across: usize) -> El {
    #[expect(clippy::cast_precision_loss, reason = "a few tiles")]
    let across = across as f32;
    let (deeds, quiet) = Deeds::new(state, look, record);
    let width = (look.room(WIDEST) - GAP * (across - 1.0)) / across;
    let size = [width, (width * 9.0 / 16.0).round()];
    let picture = thumbnail(state, look, &record.thumbnail, size, record.mode).radius(0.0);
    let mut cover = rune::el().w_full().h(size[1]).child(if record.missing {
        picture.opacity(0.4)
    } else {
        picture
    });
    if !record.duration.is_empty() {
        cover = cover.child(over(&record.duration).pin(None, None, Some(8.0), Some(8.0)));
    }
    if record.missing {
        cover = cover.children(
            deeds
                .again()
                .map(|again| again.pin(None, Some(8.0), Some(8.0), None)),
        );
    } else {
        cover = cover.child(
            rune::row()
                .pin(None, Some(8.0), Some(8.0), None)
                .gap(4.0)
                .child(on_hover(deeds.open()))
                .child(on_hover(deeds.folder())),
        );
    }
    let said = rune::col()
        .min_w(0.0)
        .grow(1.0)
        .gap(2.0)
        .child(name(
            &record.title,
            type_scale::TITLE_SMALL,
            look.scheme.on_surface,
        ))
        .child(about(
            look,
            record,
            // Beside "File is gone" there is no room for more.
            [&*record.creator, &record.format_label]
                .into_iter()
                .filter(|_| !record.missing),
            quiet,
        ));
    let tile = rune::col()
        .min_w(0.0)
        .radius(look.corner())
        .clip_rounded(look.corner())
        .child(cover)
        .child(
            rune::row()
                .w_full()
                .pl(16.0)
                .pr(6.0)
                .py(8.0)
                .gap(4.0)
                .items_center()
                .child(said)
                .child(deeds.more(state)),
        );
    deeds.whole(tile)
}

/// Everything that can be done with one record.
struct Deeds<'a> {
    look: &'a Look,
    record: &'a Record,
    /// What it lies on.
    fill: Color,
    /// Tab stops at it and at its buttons. It does at one record of the list alone, and the
    /// arrows go to the others.
    stop: bool,
}

impl<'a> Deeds<'a> {
    /// Also the quiet ink on what the record lies on.
    fn new(state: &State, look: &'a Look, record: &'a Record) -> (Self, Color) {
        let scheme = &look.scheme;
        let (fill, quiet) = if state.pages.picked.is(&record.id) {
            (scheme.secondary_container, scheme.on_secondary_container)
        } else {
            (scheme.surface_container_low, scheme.on_surface_variant)
        };
        let stop = state.pages.picked.stops(&state.core.library, &record.id);
        let deeds = Self {
            look,
            record,
            fill,
            stop,
        };
        (deeds, quiet)
    }

    fn key(&self, name: &str) -> String {
        format!("{name}/{}", self.record.id)
    }

    fn send(&self, msg: fn(String) -> Msg) -> impl Fn(&mut State) + Clone + 'static {
        let id = self.record.id.clone();
        move |state: &mut State| state.send(msg(id.clone()))
    }

    fn use_again(&self) -> impl Fn(&mut State) + Clone + 'static {
        let id = self.record.id.clone();
        move |state: &mut State| {
            state.send(Msg::UseRecord { id: id.clone() });
            state.go(Page::Download);
        }
    }

    fn tab(&self) -> i32 {
        if self.stop { 0 } else { -1 }
    }

    fn open(&self) -> El {
        Button::new(self.look, self.key("open"), "Open")
            .kind(Kind::Text)
            .ground(self.fill)
            .on_press(self.send(|id| Msg::OpenFile { id }))
            .el()
            .tab_index(self.tab())
    }

    fn folder(&self) -> El {
        IconButton::new(
            self.look,
            self.key("folder"),
            &icons::FOLDER_OPEN,
            "Show in folder",
        )
        .ground(self.fill)
        .on_press(self.send(|id| Msg::OpenFolder { id }))
        .el()
        .tab_index(self.tab())
    }

    /// For a file that is gone, if one knows where it came from.
    fn again(&self) -> Option<El> {
        self.record.has_source.then(|| {
            Button::new(self.look, self.key("again"), "Get it again")
                .kind(Kind::Tonal)
                .on_press(self.use_again())
                .el()
                .tab_index(self.tab())
        })
    }

    fn more(&self, state: &State) -> El {
        let mut actions = Vec::new();
        if !self.record.missing {
            actions.push(Action::new(
                &icons::OPEN_IN_NEW,
                "Open",
                self.send(|id| Msg::OpenFile { id }),
            ));
            actions.push(Action::new(
                &icons::FOLDER_OPEN,
                "Show in folder",
                self.send(|id| Msg::OpenFolder { id }),
            ));
        }
        actions.push(Action::new(
            &icons::CONTENT_COPY,
            "Copy path",
            self.send(|id| Msg::CopyPath { id }),
        ));
        if self.record.has_source {
            actions.push(Action::new(
                &icons::LINK,
                "Copy link",
                self.send(|id| Msg::CopySource { id }),
            ));
            actions.push(Action::new(
                &icons::REPLAY,
                "Use the link again",
                self.use_again(),
            ));
        }
        actions.push(Action::new(
            &icons::CLOSE,
            "Remove from list",
            self.send(|id| Msg::RemoveRecord { id }),
        ));
        more(
            state,
            self.look,
            &self.key("more"),
            &self.record.title,
            self.fill,
            self.tab(),
            actions,
        )
    }

    /// What a row and a tile have in common: a press picks it, and a second one or Return opens
    /// it.
    fn whole(&self, el: El) -> El {
        let id = self.record.id.clone();
        let el = el
            .role("listitem")
            .label(self.record.title.clone())
            .tab_index(self.tab())
            .on_press(move |state: &mut State| {
                let library = std::sync::Arc::clone(&state.core.library);
                state.pages.picked.set(&library, &id);
            });
        let key = key_of(&self.record.id);
        if !self.record.missing {
            let open = self.send(|id| Msg::OpenFile { id });
            opens(
                el,
                self.look,
                self.fill,
                &key,
                "Return opens the file",
                open,
            )
        } else if self.record.has_source {
            let again = self.use_again();
            opens(
                el,
                self.look,
                self.fill,
                &key,
                "Return gets it again",
                again,
            )
        } else {
            opens(el, self.look, self.fill, &key, "The file is gone", |_| {})
        }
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
                        Slot::Rows {
                            group, from, count, ..
                        } => Some(records(&library, *group, *from, *count)),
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

    #[test]
    fn a_group_ends_with_its_last_line() {
        let library = fixtures::library(10, Grouping::Date);
        let ends = slots(&library, 3)
            .iter()
            .filter(|slot| matches!(slot, Slot::Rows { last: true, .. }))
            .count();
        assert_eq!(ends, library.groups.len());
    }
}
