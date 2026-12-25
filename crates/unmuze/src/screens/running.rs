//! What moves in the queue, kept apart from what is laid out.
//!
//! A step of a download comes ten times a second for each of them. It goes straight into the
//! values its row is bound to, so the row is painted again and nothing else is.

use std::collections::HashMap;

use rune::{Live, LiveText};
use unmuze_link::protocol::{Download, Progress, Queue, Status};

/// The moving parts of one row.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    status: Status,
    message: String,
    pub(crate) fraction: Live<f32>,
    /// "2.4 MB/s · 0:12 left · 64%". One text, so that the gaps in it are even.
    pub(crate) facts: LiveText,
    /// The same in two parts, for the card that has room: "2.4 MB/s · 0:12 left" and "64%".
    pub(crate) rate: LiveText,
    pub(crate) percent: LiveText,
}

impl Run {
    fn of(item: &Download) -> Self {
        let run = Self {
            status: item.status,
            message: item.message.clone(),
            fraction: Live::new(0.0),
            facts: LiveText::new(""),
            rate: LiveText::new(""),
            percent: LiveText::new(""),
        };
        run.moves(&item.speed, &item.eta, item.fraction);
        run
    }

    fn moves(&self, speed: &str, eta: &str, fraction: f64) {
        let percent = format!("{:.0}%", share(fraction) * 100.0);
        self.fraction.set(share(fraction));
        self.facts.set(joined([speed, eta, &percent]));
        self.rate.set(joined([speed, eta]));
        self.percent.set(percent);
    }
}

/// The moving parts of every row that is not finished, and of the whole queue.
#[derive(Debug)]
pub(crate) struct Runs {
    rows: HashMap<String, Run>,
    pub(crate) total: Live<f32>,
}

impl Default for Runs {
    fn default() -> Self {
        Self {
            rows: HashMap::new(),
            total: Live::new(0.0),
        }
    }
}

/// Not finished: it waits or runs.
pub(crate) fn is_active(status: Status) -> bool {
    status == Status::Waiting || is_running(status)
}

/// It has a place among those that work now.
pub(crate) fn is_running(status: Status) -> bool {
    matches!(
        status,
        Status::Checking | Status::Downloading | Status::Converting
    )
}

/// Whether the bar can say how far it is. While a link is looked up or a file is written anew the
/// core has no number.
pub(crate) fn is_measured(status: Status) -> bool {
    status == Status::Downloading
}

#[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
fn share(fraction: f64) -> f32 {
    if fraction.is_finite() {
        fraction.clamp(0.0, 1.0) as f32
    } else {
        0.0
    }
}

fn joined<const N: usize>(parts: [&str; N]) -> String {
    let parts: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(" · ")
}

impl Runs {
    pub(crate) fn get(&self, id: &str) -> Option<&Run> {
        self.rows.get(id)
    }

    /// The whole queue came anew.
    pub(crate) fn queue(&mut self, queue: &Queue) {
        self.total.set(share(queue.fraction));
        self.rows.retain(|id, _| {
            queue
                .items
                .iter()
                .any(|item| item.id == *id && is_active(item.status))
        });
        for item in queue.items.iter().filter(|item| is_active(item.status)) {
            self.set(item);
        }
    }

    /// One row moved. True when it looks different now, so that the page has to be built again.
    pub(crate) fn step(&mut self, step: &Progress) -> bool {
        // The queue that took a row away has the newer total too.
        let Some(run) = self.rows.get_mut(&step.id) else {
            return false;
        };
        self.total.set(share(step.total));
        run.moves(&step.speed, &step.eta, step.fraction);
        let turned = run.status != step.status || run.message != step.message;
        run.status = step.status;
        run.message.clone_from(&step.message);
        turned
    }

    fn set(&mut self, item: &Download) {
        if let Some(run) = self.rows.get_mut(&item.id) {
            run.status = item.status;
            run.message.clone_from(&item.message);
            run.moves(&item.speed, &item.eta, item.fraction);
        } else {
            self.rows.insert(item.id.clone(), Run::of(item));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(statuses: &[Status]) -> Queue {
        Queue {
            items: (0..)
                .zip(statuses)
                .map(|(id, status): (u32, _)| Download {
                    id: id.to_string(),
                    status: *status,
                    message: "Downloading".into(),
                    ..Download::default()
                })
                .collect(),
            ..Queue::default()
        }
    }

    fn step(id: &str, status: Status, fraction: f64) -> Progress {
        Progress {
            id: id.into(),
            status,
            message: "Downloading".into(),
            fraction,
            speed: "2.4 MB/s".into(),
            eta: "0:12 left".into(),
            total: 0.5,
        }
    }

    #[test]
    fn a_step_moves_the_values_and_not_the_page() {
        let mut runs = Runs::default();
        runs.queue(&queue(&[Status::Downloading, Status::Waiting]));
        assert!(!runs.step(&step("0", Status::Downloading, 0.42)));
        let shown = runs.get("0").map(|run| run.facts.get().to_string());
        assert_eq!(shown.as_deref(), Some("2.4 MB/s · 0:12 left · 42%"));
        assert!((runs.total.get() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn a_new_phase_builds_the_row_again() {
        let mut runs = Runs::default();
        runs.queue(&queue(&[Status::Downloading]));
        assert!(runs.step(&step("0", Status::Converting, 1.0)));
        assert!(!runs.step(&step("0", Status::Converting, 1.0)));
    }

    #[test]
    fn only_rows_that_are_not_finished_are_kept() {
        let mut runs = Runs::default();
        runs.queue(&queue(&[Status::Downloading; 5]));
        assert_eq!(runs.rows.len(), 5);
        runs.queue(&queue(&[
            Status::Completed,
            Status::Failed,
            Status::Waiting,
        ]));
        assert_eq!(runs.rows.len(), 1);
        let total = runs.total.get();
        assert!(!runs.step(&step("gone", Status::Downloading, 0.1)));
        assert_eq!(runs.rows.len(), 1);
        assert!((runs.total.get() - total).abs() < 1e-6);
    }

    #[test]
    fn what_is_not_known_leaves_no_gap() {
        assert_eq!(joined(["", "", "0%"]), "0%");
        assert_eq!(joined(["", "0:12 left", "50%"]), "0:12 left · 50%");
    }

    #[test]
    fn a_share_is_always_a_share() {
        for (from, to) in [(-1.0, 0.0), (7.0, 1.0), (f64::NAN, 0.0), (0.25, 0.25)] {
            assert!((share(from) - to).abs() < 1e-6, "{from}");
        }
    }
}
