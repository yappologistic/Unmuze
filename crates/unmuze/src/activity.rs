//! The line at the foot of the window: on every page how far the downloads are, and which keys help
//! here. It is always there, so nothing moves when a download comes or ends.

use std::collections::HashSet;
use std::time::Duration;

use rune::{Color, El, Live, LiveText};
use rusty_glass::material3::state as states;
use unmuze_link::protocol::{Download, Event, Queue, Status};

use crate::app::{Page, State};
use crate::icons;
use crate::theme::{LINE, Look, RIM, corner};
use crate::type_scale;
use crate::widgets::{RING, keycap, layer, line};

/// How long the last word stays.
const STAY: Duration = Duration::from_secs(4);
/// The least width of the window that has room for the keys, and for how fast it goes.
const KEYS: f32 = 720.0;
const RATE: f32 = 560.0;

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
    /// The ids in the queue that ran since it came.
    batch: HashSet<String>,
    share: Live<f32>,
    percent: LiveText,
    /// How fast it goes and what is left, while there is one download to say it of.
    speed: LiveText,
    left: LiveText,
}

impl Default for Activity {
    fn default() -> Self {
        Self {
            phase: Phase::Away,
            batch: HashSet::new(),
            share: Live::new(0.0),
            percent: LiveText::new(""),
            speed: LiveText::new(""),
            left: LiveText::new(""),
        }
    }
}

impl Activity {
    /// Takes in what the core said. Says how long the last word stays when all has just ended.
    pub(crate) fn on_event(&mut self, event: &Event) -> Option<Duration> {
        match event {
            Event::Queue(queue) => self.queue(queue),
            Event::Progress(step) => {
                self.set(step.total, &step.speed, &step.eta);
                None
            }
            _ => None,
        }
    }

    fn queue(&mut self, queue: &Queue) -> Option<Duration> {
        let before = std::mem::take(&mut self.batch);
        let of_it = |item: &&Download| is_active(item.status) || before.contains(&item.id);
        self.batch = queue
            .items
            .iter()
            .filter(of_it)
            .map(|item| item.id.clone())
            .collect();
        if queue.active > 0 {
            self.phase = Phase::Running(queue.active);
            let runs = queue.items.iter().find(|item| is_active(item.status));
            let (speed, left) = runs.map_or_default(|item| (&*item.speed, &*item.eta));
            self.set(queue.fraction, speed, left);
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

    fn set(&mut self, fraction: f64, speed: &str, left: &str) {
        let share = share(fraction);
        self.share.set(share);
        self.percent.set(percent(share));
        let alone = self.phase == Phase::Running(1);
        self.speed.set(if alone { speed } else { "" });
        self.left.set(if alone { left } else { "" });
    }

    /// Downloads that wait or run.
    pub(crate) fn count(&self) -> u32 {
        match self.phase {
            Phase::Running(many) => many,
            _ => 0,
        }
    }

    /// What it says, or nothing while there is nothing to say.
    fn words(&self) -> Option<String> {
        Some(match self.phase {
            Phase::Away => return None,
            Phase::Running(1) => "1 download".to_owned(),
            Phase::Running(many) => format!("{many} downloads"),
            Phase::Over { failed: 0 } => "All saved".to_owned(),
            Phase::Over { failed } => format!("{failed} failed"),
        })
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

/// The keys that help on a page, and what they do there.
fn keys(page: Page, side: bool) -> [(&'static str, &'static str); 2] {
    let paste = ("Ctrl V", "Paste a link");
    match page {
        Page::Download => [paste, ("Ctrl L", "Edit the link")],
        Page::Queue => [paste, ("Ctrl 3", "Library")],
        Page::Library => [("Ctrl F", "Search"), paste],
        Page::Settings | Page::Help if side => [("Ctrl B", "Fold the side"), paste],
        Page::Settings | Page::Help => [("Ctrl 1", "Download"), paste],
    }
}

/// The line at the foot of the window.
pub(crate) fn status(state: &State, look: &Look) -> El {
    let quiet = look.scheme.on_surface_variant;
    let keys = (look.width >= KEYS).then(|| {
        let keys = keys(state.page, look.has_rail()).map(|(keys, does)| {
            rune::row()
                .gap(6.0)
                .items_center()
                .child(keycap(look, keys))
                .child(line(does, type_scale::META, quiet))
        });
        // Help has them all, in words that can be read out.
        rune::row()
            .gap(16.0)
            .items_center()
            .a11y_hidden()
            .children(keys)
    });
    rune::row()
        .key("status")
        .pin(Some(0.0), None, Some(0.0), Some(0.0))
        .h(LINE)
        .pl(RIM)
        .pr(RIM + 8.0)
        .gap(16.0)
        .items_center()
        .children(running(state, look))
        .child(rune::el().grow(1.0))
        .children(keys)
}

/// How far the downloads are. A press leads to the queue.
fn running(state: &State, look: &Look) -> Option<El> {
    let now = &state.activity;
    let words = now.words()?;
    let scheme = &look.scheme;
    let (ink, quiet) = (scheme.on_surface, scheme.on_surface_variant);
    let desk = look.desk();
    let sign = match now.phase {
        Phase::Over { failed: 0 } => Some((&icons::CIRCLE_CHECK, quiet)),
        Phase::Over { .. } => Some((&icons::CIRCLE_ALERT, scheme.error)),
        Phase::Running(_) | Phase::Away => None,
    };
    let button = rune::row()
        .key("activity")
        .h(24.0)
        .px(11.0)
        .gap(8.0)
        .items_center()
        .radius(corner::SMALL)
        .fill(desk)
        .hover_fill(layer(desk, ink, states::HOVER))
        .press_fill(layer(desk, ink, states::PRESSED))
        .motion(look.motion.fast_effects)
        .focus_ring(RING[0], -RING[0], scheme.primary)
        .role("button")
        .label(format!("{words}. Show the queue"))
        .focusable(true)
        .press_on_return()
        .on_press(|state: &mut State| state.go(Page::Queue))
        .children(sign.map(|(icon, color)| rune::icon(icon, 14.0).color(color)))
        .child(line(words, type_scale::META, ink).a11y_hidden());
    if now.count() == 0 {
        return Some(button);
    }
    let fact = |longest: &str, value: &LiveText| {
        rune::text(longest)
            .font(type_scale::META)
            .font_features(NUMBERS)
            .color(quiet)
            .nowrap()
            .a11y_hidden()
            .live_text(value)
    };
    let facts = (now.count() == 1 && look.width >= RATE).then(|| {
        rune::row()
            .pl(8.0)
            .gap(8.0)
            .child(fact("888.8 MB/s", &now.speed).key("speed"))
            .child(fact("88:88:88 left", &now.left))
    });
    Some(
        button
            .child(track(now, look, scheme.primary))
            .child(fact("100%", &now.percent))
            .children(facts),
    )
}

/// Numbers of one width, so that they do not dance.
pub(crate) const NUMBERS: [([u8; 4], u16); 1] = [(*b"tnum", 1)];

/// How far everything is, as a thin bar.
fn track(now: &Activity, look: &Look, fill: Color) -> El {
    const HIGH: f32 = 4.0;
    rune::el()
        .w(96.0)
        .h(HIGH)
        .clip_rounded(HIGH * 0.5)
        .fill(look.scheme.on_surface.alpha(0.12))
        .role("progressbar")
        .label("All downloads")
        .live_range_value(&now.share)
        .child(
            rune::el()
                .h(HIGH)
                .w_full()
                .origin(0.0, 0.5)
                .live_w_frac(now.share.smooth(look.motion.default_effects))
                .radius(HIGH * 0.5)
                .fill(fill),
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use unmuze_link::protocol::Progress;

    use crate::keys::{Command, written};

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
    fn it_comes_with_a_download_and_says_when_all_are_saved() {
        let mut activity = Activity::default();
        assert_eq!(activity.words(), None);

        let two = [("a", Status::Downloading), ("b", Status::Waiting)];
        activity.on_event(&queue(&two));
        assert_eq!(activity.words().as_deref(), Some("2 downloads"));
        assert_eq!(activity.percent.get().to_string(), "64%");

        let done = two.map(|(id, _)| (id, Status::Completed));
        assert_eq!(activity.on_event(&queue(&done)), Some(STAY));
        assert_eq!(activity.words().as_deref(), Some("All saved"));
        assert!(activity.leave());
        assert_eq!(activity.words(), None);
        assert!(!activity.leave());
    }

    /// The speed of one of several would look like that of all.
    #[test]
    fn it_says_how_fast_only_of_a_download_that_is_alone() {
        let step = Event::Progress(Progress {
            speed: "2.4 MB/s".to_owned(),
            eta: "0:12 left".to_owned(),
            total: 0.5,
            ..Progress::default()
        });
        let speed = |activity: &Activity| {
            [&activity.speed, &activity.left].map(|fact| fact.get().to_string())
        };
        let one = Queue {
            active: 1,
            items: vec![Download {
                status: Status::Downloading,
                speed: "1.2 MB/s".to_owned(),
                eta: "0:30 left".to_owned(),
                ..Download::default()
            }],
            ..Queue::default()
        };
        let mut activity = Activity::default();
        activity.on_event(&Event::Queue(one));
        assert_eq!(speed(&activity), ["1.2 MB/s", "0:30 left"]);
        activity.on_event(&step);
        assert_eq!(speed(&activity), ["2.4 MB/s", "0:12 left"]);
        activity.on_event(&queue(&[
            ("a", Status::Downloading),
            ("b", Status::Downloading),
        ]));
        activity.on_event(&step);
        assert_eq!(speed(&activity), ["", ""]);
        assert_eq!(activity.percent.get().to_string(), "50%");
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

    /// A person can add to the queue for days without it ever being empty.
    #[test]
    fn it_holds_no_more_than_the_queue_does() {
        let mut activity = Activity::default();
        for at in 1..500 {
            let (old, new) = (format!("d{}", at - 1), format!("d{at}"));
            activity.on_event(&queue(&[
                (&old, Status::Failed),
                (&new, Status::Downloading),
            ]));
            assert!(activity.batch.len() <= 2, "{at}: {}", activity.batch.len());
        }
        activity.on_event(&queue(&[
            ("d498", Status::Failed),
            ("d499", Status::Failed),
        ]));
        assert_eq!(activity.phase, Phase::Over { failed: 2 });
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
    fn the_keys_at_the_foot_do_what_stands_beside_them() {
        for page in Page::ALL {
            for side in [false, true] {
                for (keys, does) in keys(page, side) {
                    let then = match does {
                        "Paste a link" => None,
                        "Edit the link" => Some(Command::Link),
                        "Search" => Some(Command::Search),
                        "Fold the side" => Some(Command::Names),
                        name => Page::ALL
                            .into_iter()
                            .find(|page| page.name() == name)
                            .map(Command::Go),
                    };
                    assert_eq!(written(keys), then, "{does}");
                    assert_eq!(then.is_none(), keys == "Ctrl V", "{does}");
                }
            }
        }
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
