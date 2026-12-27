//! What runs, what waits, and what is finished.

use std::iter;

use rune::{Cx, El, LiveText};
use unmuze_link::protocol::{Download, Msg, Queue, Status};

use super::deeds::{Deeds, opens};
use super::more::more;
use super::names::{facts, name};
use super::question;
use super::running::{Run, is_active, is_measured, is_running};
use super::table::{
    COLUMNS, FORMAT, MORE, WIDEST, above, add_a_link, figures, has_columns, heading, picture,
    plain, rows,
};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{
    Button, Frame, Kind, beside, line, list_row, live_progress, rest, thumbnail, uncut, words,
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
        let of = |(_, item): &(usize, &Download)| Part::of(item.status) == part;
        let all = queue.items.iter().enumerate();
        let mut places: Vec<usize> = all.filter(of).map(|(at, _)| at).collect();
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
    let mut frame = Frame::new(state, look, "queue", WIDEST);
    frame.title = "Queue";
    if queue.items.is_empty() {
        let says = [
            "Nothing in the queue",
            "Downloads show up here while they run.",
        ];
        return frame.nothing(says, add_a_link(look));
    }
    let list = rows(
        rune::col().key("downloads").role("list").label("Downloads"),
        slots(queue),
        look.row(),
        |state, slot| match *slot {
            Slot::Head(part, _) => Some(part.name().into()),
            Slot::Row(place) => item_at(state, place).map(|item| key_of(&item.id)),
        },
        |state, look, nth, slot| match *slot {
            Slot::Head(part, count) => Some(head(look, part, count).mt(above(look, nth))),
            Slot::Row(place) => item_at(state, place).map(|item| download(state, look, item)),
        },
    );
    frame.detail = &queue.summary;
    frame.actions = (queue.active > 1).then(|| {
        let all = Kind::Outlined.button(look, "cancel-all", "Cancel all");
        all.on_press(ask_to_stop)
    });
    frame.el(list)
}

fn item_at(state: &State, place: usize) -> Option<&Download> {
    state.core.queue.items.get(place)
}

/// There is no way to start all of them again at once.
pub(crate) fn ask_to_stop(state: &mut State) {
    let (title, body, yes) = match state.core.queue.active {
        1 => (
            "Stop the download?".into(),
            "It can be tried again.",
            "Stop",
        ),
        many => (
            format!("Stop all {many} downloads?"),
            "What is saved stays. The others can be tried again one by one.",
            "Stop all",
        ),
    };
    state.ask("cancel-all", question(title, body, yes, Msg::CancelAll));
}

fn key_of(id: &str) -> String {
    format!("download/{id}")
}

fn head(look: &Look, part: Part, count: usize) -> El {
    let end = (part == Part::Finished).then(|| {
        let clear = Kind::Text.button(look, "clear-finished", "Clear finished");
        clear.sends(Msg::ClearFinished)
    });
    heading(look, part.name(), count, end)
}

/// One download. Its picture, its name and its buttons are in the same place from the first moment
/// to the last. Between them is how far it is, and later what became of it.
fn download(state: &State, look: &Look, item: &Download) -> El {
    let scheme = &look.scheme;
    let run = state.pages.runs.get(&item.id);
    let title = name(&item.title, type_scale::TEXT, scheme.on_surface);
    // What comes and goes has a key, so that nothing else takes on its state.
    let said = rest(rune::col())
        .key("said")
        .child(title.key("title"))
        .children(second(look, item));
    let middle = if let Some(run) = run.filter(|_| is_running(item.status)) {
        Some(moving(look, item, run).key("progress"))
    } else {
        has_columns(look).then(|| {
            let format = plain(&item.format_label);
            let format = line(format, type_scale::SECOND, scheme.on_surface_variant);
            format.w(FORMAT).key("format")
        })
    };
    let key = key_of(&item.id);
    let picture = thumbnail(state, look, &item.thumbnail, picture(look), item.mode);
    let row = list_row(look, look.row(), false)
        .key(&*key)
        .role("listitem")
        .label(&*item.title)
        .child(picture.key("picture"))
        .child(said.py(6.0))
        .children(middle.map(|middle| middle.ml(MORE)))
        .child(buttons(state, look, item).key("buttons"));
    if item.path.is_none() {
        return row;
    }
    let id = item.id.clone();
    let open = move |state: &mut State| state.send(Msg::OpenFile { id: id.clone() });
    opens(row, &key, "Return opens the file", open)
}

/// What is under the name: how it stands, then what it is, or why it failed and what to do.
fn second(look: &Look, item: &Download) -> Vec<El> {
    let quiet = look.scheme.on_surface_variant;
    let font = type_scale::SECOND;
    let (sign, ink) = match item.status {
        Status::Completed => (Some(&icons::CIRCLE_CHECK), quiet),
        Status::Failed => (Some(&icons::CIRCLE_ALERT), look.scheme.error),
        Status::Cancelled => (Some(&icons::CIRCLE_X), quiet),
        _ => (None, quiet),
    };
    let sign = sign.map(|sign| rune::icon(sign, 16.0).color(ink));
    if matches!(item.status, Status::Failed | Status::Cancelled) {
        let why = rune::row()
            .key("why")
            .w_full()
            .min_w(0.0)
            .gap(6.0)
            .items_start()
            .children(sign)
            .child(rest(words(&*item.message, font, ink)));
        let then = words(&*item.suggestion, font, quiet).key("then");
        let then = (!item.suggestion.is_empty()).then_some(then);
        return iter::once(why).chain(then).collect();
    }
    let columns = has_columns(look);
    let running = is_running(item.status);
    let format = plain(&item.format_label);
    // It has a column of its own once nothing moves there.
    let format = if columns && !running { "" } else { &*format };
    let about = facts([format, &item.creator, &item.playlist_label], quiet);
    // Where there is no room, the figures alone say that it downloads.
    // What merely waits its turn needs no word, what waits for something does.
    let held = item.status == Status::Waiting && item.message != "Waiting";
    let says = sign.is_some() || held || running && (columns || !is_measured(item.status));
    let said = says.then(|| {
        let said = uncut(&*item.message, font, ink).key("message");
        beside(6.0).children(sign).child(said)
    });
    let row = beside(12.0).key("about").w_full().min_w(0.0);
    vec![row.children(said).child(about.shrink())]
}

/// The columns of the figures.
pub(super) const PERCENT: f32 = 48.0;
pub(super) const RATE: f32 = 88.0;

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
        let figure = measured.then(|| {
            rune::text(text.get().to_string())
                .font(figures(type_scale::SECOND))
                .color(ink)
                .size(width, 16.0)
                .align(rune::Align::End)
                .live_text(text)
        });
        rune::el().w(width).h(16.0).key(key).children(figure)
    };
    let quiet = scheme.on_surface_variant;
    beside(0.0)
        .child(rune::row().w(length).child(bar).key("bar"))
        .child(cell("percent", &run.percent, PERCENT, scheme.on_surface))
        .children((room >= SPEED).then(|| cell("speed", &run.speed, RATE, quiet)))
        .children((room >= LEFT).then(|| cell("left", &run.left, RATE, quiet)))
}

/// The column of what can be done, before the button that is always there.
const DEEDS: f32 = 112.0;

fn buttons(state: &State, look: &Look, item: &Download) -> El {
    let deeds = Deeds::new(look, &item.id, 0);
    let row = beside(4.0);
    if is_active(item.status) {
        let waits = item.status == Status::Waiting;
        let id = item.id.clone();
        let (name, label, msg) = if waits {
            ("remove", "Remove", Msg::Remove { id })
        } else {
            ("cancel", "Cancel", Msg::Cancel { id })
        };
        let button = Button::sign(look, deeds.key(name), &icons::X, label);
        // What waits has its kind of file in the column of what has ended.
        let free = waits && has_columns(look);
        return row
            .children(free.then(|| rune::el().key("free").w(DEEDS)))
            .child(button.sends(msg));
    }
    let shown = beside(4.0).key("deeds").min_w(DEEDS).justify_end();
    let (shown, mut lines) = if item.path.is_some() {
        let mut lines = deeds.lines();
        lines.push(deeds.copy_path());
        (shown.children(deeds.buttons(Kind::Text)), lines)
    } else {
        let retry = deeds.send(|id| Msg::Retry { id });
        let retry = deeds.button("retry", "Try again", Kind::Text, retry);
        (shown.child(retry), Vec::new())
    };
    let remove = deeds.line(&icons::X, "Remove from list", |id| Msg::Remove { id });
    lines.extend([deeds.copy_link(), remove]);
    let more = more(state, look, &deeds.key("more"), &item.title, 0, lines);
    row.child(shown).child(more)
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
