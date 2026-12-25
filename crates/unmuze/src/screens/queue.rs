//! What runs, what waits, and what is finished.

use std::rc::Rc;

use rune::{Cx, El, GrowthSpec, LiveText};
use unmuze_link::protocol::{Download, Msg, Queue, Status};

use super::more::{Action, more, on_hover, opens, see_through};
use super::names::{facts, name};
use super::running::{Run, is_active, is_measured, is_running};
use super::table::{COLUMNS, FORMAT, MORE, WIDEST, figures, heading, picture, plain};
use crate::app::{Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{
    Button, Frame, IconButton, Kind, line, list_row, live_progress, placeholder, thumbnail, words,
    working,
};

/// A line of the page: a heading, or the download at a place of the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Head(Part, usize),
    Row(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Running,
    Waiting,
    Finished,
}

impl Part {
    const ALL: [Self; 3] = [Self::Running, Self::Waiting, Self::Finished];

    fn of(status: Status) -> Self {
        if is_running(status) {
            Self::Running
        } else if is_active(status) {
            Self::Waiting
        } else {
            Self::Finished
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Running => "Running",
            Self::Waiting => "Up next",
            Self::Finished => "Finished",
        }
    }
}

/// The parts one after the other, each under its heading. What runs and what waits stands in the
/// order it was added, which is the other way round from the queue: that has the newest first.
fn slots(queue: &Queue) -> Vec<Slot> {
    let mut slots = Vec::new();
    for part in Part::ALL {
        let mut places: Vec<usize> = queue
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| Part::of(item.status) == part)
            .map(|(at, _)| at)
            .collect();
        if part != Part::Finished {
            places.reverse();
        }
        if !places.is_empty() {
            slots.push(Slot::Head(part, places.len()));
        }
        slots.extend(places.into_iter().map(Slot::Row));
    }
    slots
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = state.look();
    let look = &*look;
    let queue = &*state.core.queue;
    let frame = Frame::new(state, look, "queue", "Queue").widest(WIDEST);
    if queue.items.is_empty() {
        let action = Button::new(look, "to-download", "Add a link")
            .kind(Kind::Filled)
            .icon(&icons::ADD)
            .on_press(|state: &mut State| state.go(Page::Download))
            .el();
        return frame.centred().el(placeholder(
            look,
            "Nothing in the queue",
            "Downloads show up here while they run.",
            action,
        ));
    }
    let slots: Rc<[Slot]> = slots(queue).into();
    let (keys, rows) = (Rc::clone(&slots), Rc::clone(&slots));
    let list = rune::col()
        .key("downloads")
        .w_full()
        .role("list")
        .label("Downloads")
        .growth(GrowthSpec::default())
        .virtual_rows(
            slots.len(),
            look.row(),
            move |state: &State, nth| match keys.get(nth) {
                Some(Slot::Head(part, _)) => part.name().into(),
                Some(Slot::Row(at)) => state
                    .core
                    .queue
                    .items
                    .get(*at)
                    .map_or_default(|item| key_of(&item.id))
                    .into(),
                None => "".into(),
            },
            move |state: &State, nth| {
                let look = state.look();
                match rows.get(nth).copied() {
                    Some(Slot::Head(part, count)) => {
                        let mt = if nth == 0 { 0.0 } else { look.gap() };
                        head(&look, part, count).mt(mt)
                    }
                    Some(Slot::Row(at)) => state
                        .core
                        .queue
                        .items
                        .get(at)
                        .map_or_else(rune::el, |item| download(state, &look, item)),
                    None => rune::el(),
                }
            },
        );
    let frame = frame.detail(&*queue.summary);
    if queue.active < 2 {
        return frame.el(list);
    }
    let all = Button::new(look, "cancel-all", "Cancel all")
        .kind(Kind::Outlined)
        .ground(see_through(look.scheme.on_surface))
        .on_press(|state: &mut State| state.send(Msg::CancelAll))
        .el();
    frame.actions(all).el(list)
}

fn key_of(id: &str) -> String {
    format!("download/{id}")
}

fn head(look: &Look, part: Part, count: usize) -> El {
    let end = (part == Part::Finished).then(|| {
        Button::new(look, "clear-finished", "Clear finished")
            .kind(Kind::Text)
            .ground(see_through(look.scheme.on_surface))
            .on_press(|state: &mut State| state.send(Msg::ClearFinished))
            .el()
    });
    heading(look, part.name(), count, end)
}

/// One download. Its picture, its name and its buttons are in the same place from the first moment
/// to the last. Between them is how far it is, and later what became of it.
fn download(state: &State, look: &Look, item: &Download) -> El {
    let scheme = &look.scheme;
    let run = state
        .pages
        .runs
        .get(&item.id)
        .filter(|_| is_running(item.status));
    let title = name(&item.title, type_scale::TEXT, scheme.on_surface);
    // What comes and goes has a key, so that nothing else takes on its state.
    let said = rune::col()
        .key("said")
        .min_w(0.0)
        .grow(1.0)
        .child(title.key("title"))
        .children(second(look, item));
    let columns = look.room(WIDEST) >= COLUMNS;
    let middle = match run {
        Some(run) => Some(moving(look, item, run).key("progress")),
        None => columns.then(|| {
            let format = plain(&item.format_label);
            line(format, type_scale::SECOND, scheme.on_surface_variant)
                .w(FORMAT)
                .key("format")
        }),
    };
    let key = key_of(&item.id);
    let row = list_row(look, look.row(), false)
        .key(&*key)
        .role("listitem")
        .label(item.title.clone())
        .child(thumbnail(state, look, &item.thumbnail, picture(look), item.mode).key("picture"))
        .child(said.py(6.0))
        .children(middle.map(|middle| middle.ml(MORE)))
        .child(buttons(state, look, item).key("buttons"));
    if item.path.is_some() {
        let id = item.id.clone();
        let open = move |state: &mut State| state.send(Msg::OpenFile { id: id.clone() });
        opens(row, &key, "Return opens the file", open)
    } else {
        row
    }
}

/// What is under the name: how it stands, then what it is, or why it failed and what to do.
fn second(look: &Look, item: &Download) -> Vec<El> {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let font = type_scale::SECOND;
    let columns = look.room(WIDEST) >= COLUMNS;
    let (sign, ink) = match item.status {
        Status::Completed => (Some(&icons::CHECK_CIRCLE), quiet),
        Status::Failed => (Some(&icons::ERROR), scheme.error),
        Status::Cancelled => (Some(&icons::CANCEL), quiet),
        _ => (None, quiet),
    };
    let over = !is_active(item.status);
    let sign = sign.map(|sign| rune::icon(sign, 16.0).color(ink));
    if over && item.status != Status::Completed {
        let why = rune::row()
            .key("why")
            .w_full()
            .min_w(0.0)
            .gap(6.0)
            .items_start()
            .children(sign)
            .child(words(&*item.message, font, ink).max_lines(3));
        let then = (!item.suggestion.is_empty())
            .then(|| words(&*item.suggestion, font, quiet).key("then"));
        return [Some(why), then].into_iter().flatten().collect();
    }
    let format = plain(&item.format_label);
    // It has a column of its own once nothing moves there.
    let format = if columns && !is_running(item.status) {
        ""
    } else {
        &*format
    };
    let about = facts([format, &item.creator, &item.playlist_label], quiet);
    // Where there is no room, the figures alone say that it downloads.
    let says = over || is_running(item.status) && (columns || !is_measured(item.status));
    let said = says.then(|| {
        rune::text(&*item.message)
            .font(font)
            .color(ink)
            .nowrap()
            .key("message")
    });
    vec![
        rune::row()
            .key("about")
            .w_full()
            .min_w(0.0)
            .gap(12.0)
            .items_center()
            .children((sign.is_some() || said.is_some()).then(|| {
                rune::row()
                    .gap(6.0)
                    .items_center()
                    .children(sign)
                    .children(said)
            }))
            .child(about.shrink()),
    ]
}

/// Below this width the speed is left out, and below the next the time too.
const SPEED: f32 = COLUMNS;
const LEFT: f32 = 560.0;

/// The bar, and the figures in columns, each as wide as the longest there is. A step changes what is
/// written in them and moves nothing.
fn moving(look: &Look, item: &Download, run: &Run) -> El {
    let scheme = &look.scheme;
    let room = look.room(WIDEST);
    let label = format!("Progress of {}", item.title);
    let measured = is_measured(item.status);
    let bar = if measured {
        live_progress(look, &label, &run.fraction)
    } else {
        working(look, &label)
    };
    let length = match room {
        ..LEFT => 64.0,
        ..SPEED => 96.0,
        ..1000.0 => 144.0,
        _ => 240.0,
    };
    // What has no number yet leaves its places free.
    let cell = |key: &'static str, text: &LiveText, width: f32, ink| {
        let figures = figures(type_scale::SECOND);
        let cell = rune::el().w(width).h(16.0).key(key);
        if !measured {
            return cell;
        }
        cell.child(
            rune::text(text.get().to_string())
                .font(figures)
                .color(ink)
                .size(width, 16.0)
                .align(rune::Align::End)
                .live_text(text),
        )
    };
    let quiet = scheme.on_surface_variant;
    rune::row()
        .items_center()
        .child(rune::row().w(length).child(bar).key("bar"))
        .child(cell("percent", &run.percent, 48.0, scheme.on_surface))
        .children((room >= SPEED).then(|| cell("speed", &run.speed, 88.0, quiet)))
        .children((room >= LEFT).then(|| cell("left", &run.left, 88.0, quiet)))
}

/// The column of what can be done, before the button that is always there.
const DEEDS: f32 = 112.0;

fn buttons(state: &State, look: &Look, item: &Download) -> El {
    let id = item.id.clone();
    let send = move |msg: fn(String) -> Msg| {
        let id = id.clone();
        move |state: &mut State| state.send(msg(id.clone()))
    };
    let key = |name: &str| format!("{name}/{}", item.id);
    let quiet = see_through(look.scheme.on_surface_variant);
    if is_active(item.status) {
        let (name, label, msg): (_, _, fn(String) -> Msg) = if item.status == Status::Waiting {
            ("remove", "Remove", |id| Msg::Remove { id })
        } else {
            ("cancel", "Cancel", |id| Msg::Cancel { id })
        };
        let button = IconButton::new(look, key(name), &icons::CLOSE, label)
            .ground(quiet)
            .on_press(send(msg))
            .el();
        // What waits has its kind of file in the column of what has ended.
        let free = item.status == Status::Waiting && look.room(WIDEST) >= COLUMNS;
        let free = free.then(|| rune::el().w(DEEDS));
        return rune::row().gap(4.0).children(free).child(button);
    }
    let mut actions = Vec::new();
    let mut deeds = rune::row().gap(4.0).items_center().justify_end();
    if item.path.is_some() {
        let open = Button::new(look, key("open"), "Open")
            .kind(Kind::Text)
            .ground(see_through(look.scheme.on_surface))
            .on_press(send(|id| Msg::OpenFile { id }))
            .el();
        let folder = IconButton::new(look, key("folder"), &icons::FOLDER_OPEN, "Show in folder")
            .ground(quiet)
            .on_press(send(|id| Msg::OpenFolder { id }))
            .el();
        deeds = deeds.child(on_hover(open)).child(on_hover(folder));
        // For fingers, which hover over nothing.
        actions.push(Action::new(
            &icons::OPEN_IN_NEW,
            "Open",
            send(|id| Msg::OpenFile { id }),
        ));
        actions.push(Action::new(
            &icons::FOLDER_OPEN,
            "Show in folder",
            send(|id| Msg::OpenFolder { id }),
        ));
        actions.push(Action::new(
            &icons::CONTENT_COPY,
            "Copy path",
            send(|id| Msg::CopyPath { id }),
        ));
    } else {
        deeds = deeds.child(
            Button::new(look, key("retry"), "Try again")
                .kind(Kind::Text)
                .ground(see_through(look.scheme.on_surface))
                .on_press(send(|id| Msg::Retry { id }))
                .el(),
        );
    }
    actions.push(Action::new(
        &icons::LINK,
        "Copy link",
        send(|id| Msg::CopySource { id }),
    ));
    actions.push(Action::new(
        &icons::CLOSE,
        "Remove from list",
        send(|id| Msg::Remove { id }),
    ));
    rune::row()
        .gap(4.0)
        .items_center()
        .child(deeds.min_w(DEEDS))
        .child(more(state, look, &key("more"), &item.title, 0, actions))
}

#[cfg(test)]
mod tests {
    use super::super::fixtures;
    use super::*;

    #[test]
    fn what_runs_is_on_top_and_what_waits_stands_in_the_order_it_will_run() {
        let queue = fixtures::queue(&[
            Status::Waiting,
            Status::Completed,
            Status::Waiting,
            Status::Checking,
            Status::Downloading,
            Status::Failed,
        ]);
        assert_eq!(
            slots(&queue),
            [
                Slot::Head(Part::Running, 2),
                Slot::Row(4),
                Slot::Row(3),
                Slot::Head(Part::Waiting, 2),
                Slot::Row(2),
                Slot::Row(0),
                Slot::Head(Part::Finished, 2),
                Slot::Row(1),
                Slot::Row(5),
            ]
        );
    }

    #[test]
    fn every_download_has_one_place_whatever_its_state() {
        let queue = fixtures::queue_mixed();
        let mut seen: Vec<usize> = slots(&queue)
            .iter()
            .filter_map(|slot| match slot {
                Slot::Row(at) => Some(*at),
                Slot::Head(..) => None,
            })
            .collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..queue.items.len()).collect::<Vec<_>>());
    }
}
