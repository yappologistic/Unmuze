//! What moves in the queue, kept apart from what is laid out.
//!
//! A step of a download comes ten times a second for each of them. It goes straight into the
//! values its row is bound to, so the row is painted again and nothing else is.

use std::collections::HashMap;

use rune::{Live, LiveText};
use unmuze_link::protocol::{Download, Progress, Queue, Status};

pub(crate) use crate::activity::is_active;
use crate::activity::{percent, share};

/// The moving parts of one row.
#[derive(Clone, Debug)]
pub(crate) struct Run {
    status: Status,
    message: String,
    pub(crate) fraction: Live<f32>,
    /// "64%", "2.4 MB/s" and "0:12 left", each for a column of its own.
    pub(crate) percent: LiveText,
    pub(crate) speed: LiveText,
    pub(crate) left: LiveText,
}

impl Run {
    fn of(item: &Download) -> Self {
        let run = Self {
            status: item.status,
            message: item.message.clone(),
            fraction: Live::new(0.0),
            percent: LiveText::new(""),
            speed: LiveText::new(""),
            left: LiveText::new(""),
        };
        run.moves(&item.speed, &item.eta, item.fraction);
        run
    }

    fn moves(&self, speed: &str, eta: &str, fraction: f64) {
        let share = share(fraction);
        self.fraction.set(share);
        self.percent.set(percent(share));
        self.speed.set(speed.to_owned());
        self.left.set(eta.to_owned());
    }
}

/// The moving parts of every row that is not finished.
#[derive(Debug, Default)]
pub(crate) struct Runs {
    rows: HashMap<String, Run>,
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

impl Runs {
    pub(crate) fn get(&self, id: &str) -> Option<&Run> {
        self.rows.get(id)
    }

    /// The whole queue came anew.
    pub(crate) fn queue(&mut self, queue: &Queue) {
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
        let Some(run) = self.rows.get_mut(&step.id) else {
            return false;
        };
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
        let run = runs.get("0").unwrap();
        let shown = [&run.percent, &run.speed, &run.left].map(|text| text.get().to_string());
        assert_eq!(shown, ["42%", "2.4 MB/s", "0:12 left"]);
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
        assert!(!runs.step(&step("gone", Status::Downloading, 0.1)));
        assert_eq!(runs.rows.len(), 1);
    }
}
