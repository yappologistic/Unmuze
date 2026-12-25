//! What the core last said, one section at a time.

use std::sync::Arc;

use crate::protocol::{Draft, Event, Library, Queue, SettingsView, Tools, Update};

/// The last section of each kind. A clone shares every section, so keeping an old state beside a
/// new one costs only what changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The core's version, once it has answered.
    pub ready: Option<String>,
    pub draft: Arc<Draft>,
    pub queue: Arc<Queue>,
    pub library: Arc<Library>,
    /// `None` until the core has read them.
    pub settings: Option<Arc<SettingsView>>,
    pub tools: Arc<Tools>,
    pub update: Arc<Update>,
}

impl State {
    /// Takes an event in, or gives back one that is no state: a notice or a call to the host.
    pub fn apply(&mut self, event: Event) -> Option<Event> {
        match event {
            Event::Ready { version } => self.ready = Some(version),
            Event::Draft(draft) => self.draft = Arc::new(draft),
            Event::Queue(queue) => self.queue = Arc::new(queue),
            Event::Progress(step) => {
                // A step for a row that is gone changes nothing, not even the total: the queue
                // that removed the row has the newer one.
                if let Some(at) = self.queue.items.iter().position(|row| row.id == step.id) {
                    let queue = Arc::make_mut(&mut self.queue);
                    queue.fraction = step.total;
                    if let Some(row) = queue.items.get_mut(at) {
                        row.status = step.status;
                        row.message = step.message;
                        row.fraction = step.fraction;
                        row.speed = step.speed;
                        row.eta = step.eta;
                    }
                }
            }
            Event::Library(library) => self.library = Arc::new(library),
            Event::Settings(settings) => self.settings = Some(Arc::new(settings)),
            Event::Tools(tools) => self.tools = Arc::new(tools),
            Event::Update(update) => self.update = Arc::new(update),
            other @ (Event::Notice(_) | Event::Host { .. }) => return Some(other),
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Download, Notice, Progress, Status};

    fn queue(ids: &[&str]) -> Queue {
        let row = |id: &&str| Download {
            id: (*id).to_owned(),
            ..Download::default()
        };
        Queue {
            items: ids.iter().map(row).collect(),
            ..Queue::default()
        }
    }

    fn step(id: &str) -> Progress {
        Progress {
            id: id.to_owned(),
            status: Status::Downloading,
            message: "Downloading".into(),
            fraction: 0.5,
            speed: "2 MB/s".into(),
            eta: "0:12 left".into(),
            total: 0.25,
        }
    }

    #[test]
    fn progress_moves_its_own_row_and_the_total() {
        let mut state = State::default();
        state.apply(Event::Queue(queue(&["a", "b"])));
        assert_eq!(state.apply(Event::Progress(step("b"))), None);

        let mut expected = queue(&["a", "b"]);
        expected.fraction = 0.25;
        let row = expected.items.last_mut().expect("two rows");
        row.status = Status::Downloading;
        row.message = "Downloading".into();
        row.fraction = 0.5;
        row.speed = "2 MB/s".into();
        row.eta = "0:12 left".into();
        assert_eq!(*state.queue, expected);
    }

    #[test]
    fn progress_of_a_removed_row_changes_nothing() {
        let mut state = State::default();
        state.apply(Event::Queue(queue(&["a"])));
        let before = state.clone();
        state.apply(Event::Progress(step("gone")));
        assert_eq!(state, before);
        assert!(Arc::ptr_eq(&state.queue, &before.queue));
    }

    #[test]
    fn an_event_replaces_only_its_section() {
        let mut state = State::default();
        let before = state.clone();
        state.apply(Event::Draft(Draft {
            url: "https://example.com".into(),
            ..Draft::default()
        }));
        assert_eq!(state.draft.url, "https://example.com");
        assert!(Arc::ptr_eq(&state.queue, &before.queue));
        assert!(Arc::ptr_eq(&state.library, &before.library));
        assert_eq!(before.draft.url, "");
    }

    #[test]
    fn notices_come_back() {
        let notice = Event::Notice(Notice {
            message: "Saved".into(),
            ..Notice::default()
        });
        assert_eq!(State::default().apply(notice.clone()), Some(notice));
    }
}
