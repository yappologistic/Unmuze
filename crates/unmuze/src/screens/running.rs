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
#[derive(Debug)]
pub(crate) struct Run {
    status: Status,
    message: String,
    pub(crate) fraction: Live<f32>,
    /// "64%", "2.4 MB/s" and "0:12 left", each for a column of its own.
    pub(crate) percent: LiveText,
    pub(crate) speed: LiveText,
    pub(crate) left: LiveText,
}

impl Default for Run {
    fn default() -> Self {
        Self {
            status: Status::default(),
            message: String::new(),
            fraction: Live::new(0.0),
            percent: LiveText::new(""),
            speed: LiveText::new(""),
            left: LiveText::new(""),
        }
    }
}

impl Run {
    fn with(mut self, item: &Download) -> Self {
        self.moves(&item.speed, &item.eta, item.fraction);
        self.status = item.status;
        self.message.clone_from(&item.message);
        self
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

    /// The whole queue came anew. A row that goes on keeps its values, which the page is bound to.
    pub(crate) fn queue(&mut self, queue: &Queue) {
        let mut before = std::mem::take(&mut self.rows);
        let active = queue.items.iter().filter(|item| is_active(item.status));
        self.rows = active
            .map(|item| {
                let run = before.remove(&item.id).unwrap_or_default();
                (item.id.clone(), run.with(item))
            })
            .collect();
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
        // The phase is the same and what is said of it is not, as while MP4 is made of two files.
        let mut said = step("0", Status::Converting, 1.0);
        said.message = "Joining picture and sound".into();
        assert!(runs.step(&said));
        assert!(!runs.step(&said));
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

    /// Any order of queues and steps leaves the rows that wait or run, each as it was said last,
    /// and a row that goes on is still bound to the same values.
    #[test]
    fn a_row_goes_on_through_every_queue() {
        const ALL: [Status; 7] = [
            Status::Waiting,
            Status::Checking,
            Status::Downloading,
            Status::Converting,
            Status::Completed,
            Status::Failed,
            Status::Cancelled,
        ];
        for seed in 1..200_u32 {
            let mut random = seed;
            let mut next = |below: usize| {
                random ^= random << 13;
                random ^= random >> 17;
                random ^= random << 5;
                random as usize % below
            };
            let mut runs = Runs::default();
            for _ in 0..12 {
                let bound: HashMap<String, Live<f32>> = runs
                    .rows
                    .iter()
                    .map(|(id, run)| (id.clone(), run.fraction.clone()))
                    .collect();
                let statuses: Vec<Status> = (0..next(9)).map(|_| ALL[next(ALL.len())]).collect();
                let mut now = queue(&statuses);
                for item in &mut now.items {
                    item.fraction = [0.0, 0.25, 0.5][next(3)];
                }
                now.items.rotate_left(next(statuses.len().max(1)));
                runs.queue(&now);
                let active = now.items.iter().filter(|item| is_active(item.status));
                assert_eq!(runs.rows.len(), active.clone().count(), "seed {seed}");
                for item in active {
                    let run = runs.get(&item.id).unwrap();
                    assert_eq!(run.status, item.status, "seed {seed}");
                    assert_eq!(run.fraction.get(), share(item.fraction), "seed {seed}");
                    if let Some(bound) = bound.get(&item.id) {
                        bound.set(0.75);
                        assert_eq!(run.fraction.get(), 0.75, "seed {seed}: a new value");
                        run.fraction.set(share(item.fraction));
                    }
                    assert!(!runs.step(&step(&item.id, item.status, item.fraction)));
                }
            }
        }
    }

    /// A long playlist waits as thousands of rows, and every item that ends sends all of them. Four
    /// times the rows take about four times as long, and not sixteen times.
    #[test]
    fn a_long_queue_is_taken_in_at_once() {
        let least = |rows: usize| {
            let long = queue(&vec![Status::Waiting; rows]);
            let runs = (0..5).map(|_| {
                let (mut runs, start) = (Runs::default(), std::time::Instant::now());
                runs.queue(&long);
                runs.queue(&long);
                start.elapsed()
            });
            runs.min().unwrap()
        };
        let (short, long) = (least(5_000), least(20_000));
        assert!(long < short * 9, "{short:?} and {long:?}");
    }
}
