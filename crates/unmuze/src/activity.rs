//! The small piece of glass that says on every page but the queue's how far the downloads are.

use std::cell::Cell;
use std::collections::HashSet;
use std::f32::consts::{FRAC_PI_2, TAU};
use std::time::Duration;

use rune::{El, LineCap, Live, LiveRev, LiveText, Path};
use rusty_glass::components::Ground;
use unmuze_link::protocol::{Event, Queue, Status};

use crate::app::{Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::EDGE;

/// How long the last word stays.
const STAY: Duration = Duration::from_secs(4);
const HEIGHT: f32 = 44.0;
const RING: f32 = 24.0;
const STROKE: f32 = 3.0;
/// About what a letter of the label takes, to know the width before the words are laid out.
const LETTER: f32 = 7.3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    /// Nothing runs.
    #[default]
    Away,
    /// This many wait or run.
    Running(u32),
    /// All is over, and this many of it failed.
    Over { failed: usize },
}

#[derive(Debug)]
pub(crate) struct Activity {
    phase: Phase,
    /// The ids that ran since it came. The core keeps a bounded queue, and so is this.
    batch: HashSet<String>,
    share: Live<f32>,
    turned: LiveRev,
    words: LiveText,
    /// What the glass shows while it leaves.
    last: Cell<Phase>,
}

impl Default for Activity {
    fn default() -> Self {
        Self {
            phase: Phase::Away,
            batch: HashSet::new(),
            share: Live::new(0.0),
            turned: LiveRev::new(),
            words: LiveText::new(""),
            last: Cell::new(Phase::Away),
        }
    }
}

impl Activity {
    /// Takes in what the core said. Says how long the glass stays when all has just ended.
    pub(crate) fn on_event(&mut self, event: &Event) -> Option<Duration> {
        match event {
            Event::Queue(queue) => self.queue(queue),
            Event::Progress(step) => {
                self.set(step.total);
                None
            }
            _ => None,
        }
    }

    fn queue(&mut self, queue: &Queue) -> Option<Duration> {
        let active = queue.items.iter().filter(|item| is_active(item.status));
        self.batch.extend(active.map(|item| item.id.clone()));
        if queue.active > 0 {
            self.phase = Phase::Running(queue.active);
            self.set(queue.fraction);
            return None;
        }
        if !matches!(self.phase, Phase::Running(_)) {
            return None;
        }
        let mine = |status: Status| {
            queue
                .items
                .iter()
                .filter(|item| item.status == status && self.batch.contains(&item.id))
                .count()
        };
        let (saved, failed) = (mine(Status::Completed), mine(Status::Failed));
        self.batch.clear();
        // Whoever cancelled everything knows that it is over.
        if saved + failed == 0 {
            self.phase = Phase::Away;
            return None;
        }
        self.phase = Phase::Over { failed };
        Some(STAY)
    }

    /// The last word was there long enough.
    pub(crate) fn leave(&mut self) -> bool {
        let over = matches!(self.phase, Phase::Over { .. });
        if over {
            self.phase = Phase::Away;
        }
        over
    }

    fn set(&mut self, fraction: f64) {
        let share = share(fraction);
        self.share.set(share);
        self.turned.bump();
        if let Phase::Running(many) = self.phase {
            self.words.set(running(many, share));
        }
    }

    /// Downloads that wait or run.
    pub(crate) fn count(&self) -> u32 {
        match self.phase {
            Phase::Running(many) => many,
            _ => 0,
        }
    }

    fn is_seen(&self, page: Page) -> bool {
        self.phase != Phase::Away && page != Page::Queue
    }
}

/// Not finished: it waits or runs.
pub(crate) fn is_active(status: Status) -> bool {
    !matches!(
        status,
        Status::Completed | Status::Failed | Status::Cancelled
    )
}

#[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
pub(crate) fn share(fraction: f64) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

pub(crate) fn percent(share: f32) -> String {
    format!("{:.0}%", share * 100.0)
}

fn running(many: u32, share: f32) -> String {
    let percent = percent(share);
    if many == 1 {
        format!("1 download · {percent}")
    } else {
        format!("{many} downloads · {percent}")
    }
}

/// The longest the words get, so that the glass does not change its size at every step.
fn longest(phase: Phase) -> String {
    match phase {
        Phase::Away => String::new(),
        Phase::Running(many) => running(many, 1.0),
        Phase::Over { failed: 0 } => "All done".to_owned(),
        Phase::Over { failed: 1 } => "1 download failed".to_owned(),
        Phase::Over { failed } => format!("{failed} downloads failed"),
    }
}

fn width(phase: Phase) -> f32 {
    let letters = u8::try_from(longest(phase).chars().count()).unwrap_or(u8::MAX);
    f32::from(letters) * LETTER + RING + 40.0
}

/// Points that it takes at the right end of the top of a page, with some room beside it.
pub(crate) fn room(state: &State) -> f32 {
    if state.activity.is_seen(state.page) {
        width(state.activity.phase) + EDGE + 12.0
    } else {
        0.0
    }
}

/// The glass. It is always written, or it could not leave.
pub(crate) fn activity(state: &State, look: &Look) -> El {
    let now = &state.activity;
    let shown = now.is_seen(state.page);
    if shown {
        now.last.set(now.phase);
    }
    let phase = now.last.get();
    let glass = look.glass();
    let mut group = state.glass.group("activity");
    let piece = group
        .piece("activity", glass)
        .size(width(phase), HEIGHT)
        .pill()
        .shown(shown)
        .on_press(|state: &mut State| state.go(Page::Queue));
    let ground = Ground::new(&look.scheme, &state.glass, glass, &piece.ink());
    let words = rune::text(longest(phase)).font(type_scale::LABEL_LARGE);
    let sign = |icon| rune::icon(icon, RING).live_text_color(ground.ink());
    let (sign, words, label) = match phase {
        Phase::Over { failed: 0 } => (
            sign(&icons::CHECK_CIRCLE_FILLED),
            words,
            "All done. Show the queue".to_owned(),
        ),
        Phase::Over { .. } => (
            sign(&icons::ERROR_FILLED),
            words,
            format!("{}. Show the queue", longest(phase)),
        ),
        Phase::Away | Phase::Running(_) => (
            ring(now, look),
            words.live_text(&now.words),
            "Downloads are running. Show the queue".to_owned(),
        ),
    };
    let content = rune::row()
        .items_center()
        .gap(10.0)
        .child(sign)
        .child(words.live_text_color(ground.ink()))
        .a11y_hidden();
    let piece = piece.label(label).child(content).el();
    rune::row()
        .pin(None, Some(EDGE), Some(EDGE), None)
        .child(group.el(rune::row().child(piece)))
}

/// How far everything is, as a ring that closes.
fn ring(now: &Activity, look: &Look) -> El {
    let share = now.share.clone();
    let fill = look.scheme.primary;
    let track = look.scheme.on_surface.alpha(0.18);
    rune::el()
        .size(RING, RING)
        .shape_with_live(&now.turned, move |[wide, high], _, shape| {
            let centre = [wide * 0.5, high * 0.5];
            let arc = |to: f32| {
                let radius = (wide - STROKE) * 0.5;
                Path::arc(centre, radius, -FRAC_PI_2, to * TAU - FRAC_PI_2)
            };
            let share = share.get().clamp(0.02, 0.999);
            shape
                .stroke_path(&arc(0.999), STROKE, LineCap::Round, track)
                .stroke_path(&arc(share), STROKE, LineCap::Round, fill)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use unmuze_link::protocol::Download;

    fn queue(items: &[(&str, Status)]) -> Event {
        let items: Vec<Download> = items
            .iter()
            .map(|(id, status)| Download {
                id: (*id).to_owned(),
                status: *status,
                ..Download::default()
            })
            .collect();
        let active = items.iter().filter(|item| is_active(item.status)).count();
        Event::Queue(Queue {
            active: u32::try_from(active).unwrap(),
            items,
            fraction: 0.64,
            ..Queue::default()
        })
    }

    #[test]
    fn it_comes_with_a_download_and_says_when_all_are_done() {
        let mut activity = Activity::default();
        assert!(!activity.is_seen(Page::Library));

        let two = [("a", Status::Downloading), ("b", Status::Waiting)];
        activity.on_event(&queue(&two));
        assert!(activity.is_seen(Page::Library));
        assert!(!activity.is_seen(Page::Queue));
        assert_eq!(activity.words.get().to_string(), "2 downloads · 64%");

        let done = two.map(|(id, _)| (id, Status::Completed));
        assert_eq!(activity.on_event(&queue(&done)), Some(STAY));
        assert_eq!(activity.phase, Phase::Over { failed: 0 });
        assert!(activity.leave());
        assert!(!activity.is_seen(Page::Library));
        assert!(!activity.leave());
    }

    #[test]
    fn only_what_failed_now_is_counted() {
        let mut activity = Activity::default();
        activity.on_event(&queue(&[
            ("old", Status::Failed),
            ("a", Status::Converting),
        ]));
        activity.on_event(&queue(&[("old", Status::Failed), ("a", Status::Failed)]));
        assert_eq!(activity.phase, Phase::Over { failed: 1 });

        // It stays in the queue, and the next downloads have nothing to do with it.
        let next = |status| queue(&[("a", Status::Failed), ("b", status)]);
        activity.on_event(&next(Status::Downloading));
        activity.on_event(&next(Status::Completed));
        assert_eq!(activity.phase, Phase::Over { failed: 0 });
    }

    #[test]
    fn it_leaves_at_once_when_all_is_cancelled_and_does_not_come_for_what_is_old() {
        let mut activity = Activity::default();
        assert_eq!(activity.on_event(&queue(&[("a", Status::Completed)])), None);
        assert_eq!(activity.phase, Phase::Away);
        activity.on_event(&queue(&[("b", Status::Waiting)]));
        assert_eq!(activity.on_event(&queue(&[("b", Status::Cancelled)])), None);
        assert_eq!(activity.phase, Phase::Away);
    }

    #[test]
    fn a_share_is_always_a_share_and_says_its_own_number() {
        for (from, to) in [(-1.0, 0.0), (7.0, 1.0), (f64::NAN, 0.0), (0.25, 0.25)] {
            assert!((share(from) - to).abs() < 1e-6, "{from}");
        }
        for whole in 0..=100_u32 {
            let said = percent(share(f64::from(whole) / 100.0));
            assert_eq!(said, format!("{whole}%"));
        }
    }
}
