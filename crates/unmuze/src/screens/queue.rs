//! What runs, what waits, and what is finished.

use std::rc::Rc;

use rune::{Align, Cx, El, GrowthSpec, Transition};
use rusty_glass::material3::{MotionScheme, shape};
use unmuze_link::protocol::{Download, Msg, Queue, Status};

use super::download::{NARROW, WIDEST};
use super::more::{Action, more, on_hover, opens, see_through};
use super::names::{facts, name, title};
use super::running::{Run, is_active, is_measured, is_running};
use super::wave::{Swing, going, wave};
use crate::app::{Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{
    Button, Frame, IconButton, Kind, empty, line, live_progress, section, thumbnail, words,
};

/// A line of the page: a heading, or the download at a place of the queue.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    /// The one at the top, at this place in the queue.
    Now(usize),
    Head(Part, usize),
    Row {
        at: usize,
        /// First and last of its part, for the corners.
        first: bool,
        last: bool,
    },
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
            Self::Running => "Also running",
            Self::Waiting => "Up next",
            Self::Finished => "Finished",
        }
    }
}

/// The parts one after the other, each under its heading. What waits stands in the order it will
/// run, which is the other way round from the queue: that has the newest first.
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
        // The one that has run the longest has a card of its own at the top. Going by age, and not
        // by how far it is, keeps the card from jumping between two.
        if part == Part::Running && !places.is_empty() {
            slots.push(Slot::Now(places.remove(0)));
        }
        let last = places.len().saturating_sub(1);
        if !places.is_empty() {
            slots.push(Slot::Head(part, places.len()));
        }
        slots.extend(places.into_iter().enumerate().map(|(nth, at)| Slot::Row {
            at,
            first: nth == 0,
            last: nth == last,
        }));
    }
    slots
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = state.look();
    let look = &*look;
    let queue = &*state.core.queue;
    if queue.items.is_empty() {
        let action = Button::new(look, "to-download", "Add a link")
            .kind(Kind::Filled)
            .icon(&icons::ADD)
            .on_press(|state: &mut State| state.go(Page::Download))
            .el();
        return Frame::new(state, look, "queue", "Queue")
            .widest(WIDEST)
            .centred()
            .el(empty(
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
            80.0,
            move |state: &State, nth| match keys.get(nth) {
                Some(Slot::Head(part, _)) => part.name().into(),
                Some(Slot::Now(at) | Slot::Row { at, .. }) => state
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
                    Some(Slot::Head(part, count)) => heading(&look, part, count, nth == 0),
                    Some(Slot::Now(at)) => state
                        .core
                        .queue
                        .items
                        .get(at)
                        .map_or_else(rune::el, |item| now(state, &look, item)),
                    Some(Slot::Row { at, first, last }) => state
                        .core
                        .queue
                        .items
                        .get(at)
                        .map_or_else(rune::el, |item| {
                            let top = if first {
                                look.corner()
                            } else {
                                shape::EXTRA_SMALL
                            };
                            let bottom = if last {
                                look.corner()
                            } else {
                                shape::EXTRA_SMALL
                            };
                            row(state, &look, item)
                                .corners([top, top, bottom, bottom])
                                .mb(if last { 0.0 } else { 2.0 })
                        }),
                    None => rune::el(),
                }
            },
        );
    let overall = (queue.active > 1).then(|| overall(state, look, queue));
    Frame::new(state, look, "queue", "Queue")
        .widest(WIDEST)
        .el(rune::col()
            .w_full()
            .gap(look.between())
            .children(overall)
            .child(list))
}

fn key_of(id: &str) -> String {
    format!("download/{id}")
}

/// How far everything is, in one line.
fn overall(state: &State, look: &Look, queue: &Queue) -> El {
    let scheme = &look.scheme;
    let bar = live_progress(look, "All downloads", &state.pages.runs.total);
    rune::row()
        .key("overall")
        .w_full()
        .min_h(look.control())
        .px(4.0)
        .gap(16.0)
        .items_center()
        .child(
            rune::text(format!("{} to go", queue.active))
                .font(type_scale::TITLE_MEDIUM_EMPHASIZED)
                .color(scheme.on_surface)
                .nowrap()
                .role("status"),
        )
        .child(
            line(
                &*queue.summary,
                type_scale::BODY_MEDIUM,
                scheme.on_surface_variant,
            )
            .shrink(),
        )
        .child(rune::row().min_w(48.0).grow(1.0).child(bar))
        .child(
            Button::new(look, "cancel-all", "Cancel all")
                .kind(Kind::Outlined)
                .on_press(|state: &mut State| state.send(Msg::CancelAll))
                .el(),
        )
}

/// What runs now, large: its picture, how far it is, and how long it will take.
fn now(state: &State, look: &Look, item: &Download) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let ground = scheme.surface_container_low;
    let cover = match look.room(WIDEST) {
        ..NARROW => [96.0, 54.0],
        width if look.compact || width < WIDE => [208.0, 117.0],
        _ => [288.0, 162.0],
    };
    let title = title(
        &item.title,
        type_scale::TITLE_LARGE_EMPHASIZED,
        scheme.on_surface,
        2,
    );
    let about = [&*item.format_label, &item.creator, &item.playlist_label];
    let head = rune::row()
        .w_full()
        .gap(12.0)
        .items_start()
        .child(
            rune::col()
                .min_w(0.0)
                .grow(1.0)
                .gap(4.0)
                .child(title)
                .child(facts(about, type_scale::BODY_MEDIUM, quiet)),
        )
        // The cross itself ends where the wave below it does, and not the room around it.
        .child(buttons(state, look, item).mr(-CROSS).mt(-CROSS))
        .key("words");
    let label = format!("Progress of {}", item.title);
    let message = line(&*item.message, type_scale::LABEL_LARGE, scheme.primary);
    let run = state.pages.runs.get(&item.id);
    let (said, bar) = match run.filter(|_| is_measured(item.status)) {
        Some(run) => {
            let percent = rune::text(run.percent.get().to_string())
                .font(type_scale::DISPLAY_SMALL_EMPHASIZED.features("tnum"))
                .color(scheme.on_surface)
                .size(112.0, FIGURES)
                .live_text(&run.percent)
                .key("percent");
            let rate = rune::text(run.rate.get().to_string())
                .font(type_scale::BODY_MEDIUM.features("tnum"))
                .color(quiet)
                .align(Align::End)
                .size(180.0, 20.0)
                .min_w(0.0)
                .shrink()
                .live_text(&run.rate);
            let beside = rune::row()
                .key("beside")
                .min_w(0.0)
                .grow(1.0)
                .pb(6.0)
                .gap(12.0)
                .items_center()
                // Where there is no room, the figures alone say that it downloads.
                .children((cover[0] > 208.0).then(|| message.shrink()))
                .child(rune::el().grow(1.0))
                .child(rate);
            (
                rune::row().child(percent).child(beside),
                wave(look, &label, Swing::Wide, ground, &run.fraction),
            )
        }
        None => (
            rune::row().child(message.key("message").pb(4.0)),
            going(look, &label, Swing::Wide),
        ),
    };
    let progress = rune::col()
        .w_full()
        .gap(8.0)
        .child(said.key("figures").w_full().h(FIGURES).items_end())
        .child(bar.key("bar"));
    rune::row()
        .key(key_of(&item.id))
        .w_full()
        .padding(look.inset())
        .gap(24.0)
        .items_center()
        .radius(look.corner())
        .fill(ground)
        .role("listitem")
        .label(item.title.clone())
        .child(thumbnail(state, look, &item.thumbnail, cover, item.mode).key("picture"))
        .child(
            rune::col()
                .key("said")
                .min_w(0.0)
                .min_h(cover[1])
                .grow(1.0)
                .gap(8.0)
                .justify_between()
                .child(head)
                .child(progress.key("progress")),
        )
}

/// From this width on, there is room for a larger picture beside what runs now.
const WIDE: f32 = 760.0;
/// Points from the edge of a button with a cross to the cross.
const CROSS: f32 = 14.0;
/// The height of the large figures.
const FIGURES: f32 = 44.0;

fn heading(look: &Look, part: Part, count: usize, first: bool) -> El {
    let end = (part == Part::Finished).then(|| {
        Button::new(look, "clear-finished", "Clear finished")
            .kind(Kind::Text)
            .ground(see_through(look.scheme.primary))
            .on_press(|state: &mut State| state.send(Msg::ClearFinished))
            .el()
    });
    section(look, &format!("{} · {count}", part.name()), end)
        .h(40.0)
        .mt(if first { 0.0 } else { look.gap() })
        .mb(4.0)
}

fn row(state: &State, look: &Look, item: &Download) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let run = state.pages.runs.get(&item.id);
    let done = item.status == Status::Completed;
    let about = [&*item.format_label, &item.creator, &item.playlist_label];
    let about = facts(about, type_scale::BODY_SMALL, quiet);
    let about = if done {
        rune::row()
            .w_full()
            .min_w(0.0)
            .gap(6.0)
            .items_center()
            .child(
                rune::icon(&icons::CHECK_CIRCLE_FILLED, 16.0)
                    .color(scheme.primary)
                    .transition(Transition::opacity().combined(Transition::scale(0.4)))
                    .transition_motion(
                        MotionScheme::EXPRESSIVE.fast_spatial,
                        look.motion.fast_effects,
                    ),
            )
            .child(
                rune::text(&*item.message)
                    .font(type_scale::BODY_SMALL)
                    .color(quiet)
                    .nowrap(),
            )
            .child(about.shrink())
    } else {
        about
    };
    // What comes and goes has a key, so that nothing else takes on its movement.
    let title = name(&item.title, type_scale::BODY_LARGE, scheme.on_surface);
    let mut said = rune::col()
        .key("said")
        .min_w(0.0)
        .grow(1.0)
        .gap(2.0)
        .child(title.key("title"))
        .child(about.key(if done { "saved" } else { "about" }));
    said = match run {
        Some(run) if is_running(item.status) => said.child(moving(look, item, run).key("progress")),
        _ if done || is_active(item.status) => said,
        _ => said.child(outcome(look, item).key("outcome")),
    };
    // What is over lies on the page itself, and what still runs stands out from it.
    let fill = if is_active(item.status) {
        scheme.surface_container_low
    } else {
        see_through(scheme.on_surface)
    };
    let key = key_of(&item.id);
    let row = rune::row()
        .key(&*key)
        .w_full()
        .px(16.0)
        .py(if look.compact { 8.0 } else { 12.0 })
        .gap(16.0)
        .items_center()
        .fill(fill)
        .role("listitem")
        .label(item.title.clone())
        .child(thumbnail(state, look, &item.thumbnail, picture(look), item.mode).key("picture"))
        .child(said)
        .child(buttons(state, look, item).key("buttons"));
    if item.path.is_some() {
        let id = item.id.clone();
        let open = move |state: &mut State| state.send(Msg::OpenFile { id: id.clone() });
        opens(row, look, fill, &key, "Return opens the file", open)
    } else {
        row
    }
}

/// The size of the picture in a row.
pub(super) fn picture(look: &Look) -> [f32; 2] {
    if look.compact {
        [64.0, 36.0]
    } else {
        [80.0, 45.0]
    }
}

/// The bar, and one line under it.
fn moving(look: &Look, item: &Download, run: &Run) -> El {
    let scheme = &look.scheme;
    let ground = scheme.surface_container_low;
    let quiet = scheme.on_surface_variant;
    let measured = is_measured(item.status);
    let label = format!("Progress of {}", item.title);
    let bar = if measured {
        wave(look, &label, Swing::Small, ground, &run.fraction)
    } else {
        going(look, &label, Swing::Small)
    };
    let message = line(&*item.message, type_scale::BODY_SMALL, scheme.primary)
        .grow(1.0)
        .key("message");
    // Where there is no room, the figures alone say that it downloads.
    let said = !measured || look.room(WIDEST) >= NARROW;
    let mut below = rune::row()
        .w_full()
        .h(16.0)
        .gap(8.0)
        .items_center()
        .justify_end()
        .children(said.then_some(message));
    if measured {
        // Wide enough for the longest, so that the words beside it stay where they are.
        below = below.child(
            rune::text(run.facts.get().to_string())
                .font(type_scale::BODY_SMALL.features("tnum"))
                .color(quiet)
                .size(200.0, 16.0)
                .align(Align::End)
                .live_text(&run.facts)
                .key("facts"),
        );
    }
    rune::col()
        .w_full()
        .mt(4.0)
        .gap(4.0)
        .child(bar.key("bar"))
        .child(below.key("below"))
}

/// How it ended, why, and what to do about it.
fn outcome(look: &Look, item: &Download) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let (icon, ink) = match item.status {
        Status::Cancelled => (&icons::CANCEL, quiet),
        _ => (&icons::ERROR_FILLED, scheme.error),
    };
    let mut said =
        rune::col()
            .min_w(0.0)
            .grow(1.0)
            .child(words(&*item.message, type_scale::BODY_SMALL, ink));
    if !item.suggestion.is_empty() {
        said = said.child(words(&*item.suggestion, type_scale::BODY_SMALL, quiet));
    }
    rune::row()
        .w_full()
        .mt(2.0)
        .gap(6.0)
        .items_start()
        .child(rune::icon(icon, 16.0).color(ink))
        .child(said)
}

fn buttons(state: &State, look: &Look, item: &Download) -> El {
    let id = item.id.clone();
    let send = move |msg: fn(String) -> Msg| {
        let id = id.clone();
        move |state: &mut State| state.send(msg(id.clone()))
    };
    let key = |name: &str| format!("{name}/{}", item.id);
    let row = rune::row().items_center().gap(4.0);
    if is_active(item.status) {
        let mut row = row;
        if item.status == Status::Waiting {
            row = row.child(
                IconButton::new(look, key("remove"), &icons::CLOSE, "Remove")
                    .on_press(send(|id| Msg::Remove { id }))
                    .el(),
            );
        } else {
            row = row.child(
                IconButton::new(look, key("cancel"), &icons::CLOSE, "Cancel")
                    .on_press(send(|id| Msg::Cancel { id }))
                    .el(),
            );
        }
        return row;
    }
    let mut actions = Vec::new();
    let mut row = row;
    if item.path.is_some() {
        let open = Button::new(look, key("open"), "Open")
            .kind(Kind::Text)
            .ground(see_through(look.scheme.primary))
            .on_press(send(|id| Msg::OpenFile { id }))
            .el();
        let folder = IconButton::new(look, key("folder"), &icons::FOLDER_OPEN, "Show in folder")
            .ground(see_through(look.scheme.on_surface_variant))
            .on_press(send(|id| Msg::OpenFolder { id }))
            .el();
        row = row.child(on_hover(open)).child(on_hover(folder));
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
        row = row.child(
            Button::new(look, key("retry"), "Try again")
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
    row.child(more(state, look, &key("more"), &item.title, 0, actions))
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
        let row = |at, first, last| Slot::Row { at, first, last };
        assert_eq!(
            slots(&queue),
            [
                Slot::Now(4),
                Slot::Head(Part::Running, 1),
                row(3, true, true),
                Slot::Head(Part::Waiting, 2),
                row(2, true, false),
                row(0, false, true),
                Slot::Head(Part::Finished, 2),
                row(1, true, false),
                row(5, false, true),
            ]
        );
    }

    #[test]
    fn every_download_has_one_place_whatever_its_state() {
        let queue = fixtures::queue_mixed();
        let mut seen: Vec<usize> = slots(&queue)
            .iter()
            .filter_map(|slot| match slot {
                Slot::Now(at) | Slot::Row { at, .. } => Some(*at),
                Slot::Head(..) => None,
            })
            .collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..queue.items.len()).collect::<Vec<_>>());
    }
}
