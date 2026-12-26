//! The pages of the window.

mod deeds;
pub(crate) mod download;
pub(crate) mod field;
#[cfg(any(test, feature = "snap"))]
pub(crate) mod fixtures;
pub(crate) mod help;
pub(crate) mod library;
mod more;
mod names;
mod options;
mod pick;
mod playlist;
pub(crate) mod queue;
mod running;
pub(crate) mod settings;
mod table;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use unmuze_link::protocol::{
    Download, Draft, DraftStage, Event, Grouping, Library, Msg, Queue, Record,
};

use self::field::Field;
use self::library::pick::Picked;
use self::pick::Anchor;
use self::running::Runs;
use crate::app::Ask;

/// How many files the Download page shows again.
const RECENT: usize = 5;

/// What went into the queue last, for the line that says so on the page it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Sent {
    title: String,
    /// Items of a playlist, or 0 for one thing alone.
    items: u32,
    /// Its downloads, as soon as the queue has them.
    ids: BTreeSet<String>,
}

/// What is asked before something is lost.
fn question(title: impl Into<String>, body: impl Into<String>, yes: &str, then: Msg) -> Ask {
    Ask {
        title: title.into(),
        body: body.into(),
        yes: yes.to_owned(),
        then,
    }
}

/// What the Download, Queue and Library pages keep for themselves.
#[derive(Debug, Default)]
pub(crate) struct Pages {
    pub(crate) link: Field,
    pub(crate) file_name: Field,
    pub(crate) search: Field,
    anchor: Anchor,
    runs: Runs,
    /// Start was pressed, and the core has not emptied the page yet.
    starting: Option<Sent>,
    sent: Option<Sent>,
    /// The newest files of the library, for the page where the next link goes.
    recent: Vec<Record>,
    /// "More options" is open.
    further: bool,
    /// The choices about a playlist are open where they stand over its items.
    choices: bool,
    picked: Picked,
    /// The library shows tiles in place of rows.
    tiles: bool,
}

impl Pages {
    /// Takes in what the core said. False when only values moved that their rows are bound to, so
    /// that no page has to be built again.
    pub(crate) fn on_event(&mut self, event: &Event) -> bool {
        match event {
            Event::Draft(draft) => self.draft(draft),
            Event::Queue(queue) => self.queue(queue),
            // The core is a new one, and knows nothing of what the last one was asked.
            Event::Ready { .. } => {
                self.starting = None;
                self.sent = None;
            }
            Event::Progress(step) => return self.runs.step(step),
            Event::Library(library) => {
                self.search.answered(&library.filter.query);
                self.picked.answered(library);
                self.lately(library);
            }
            _ => {}
        }
        true
    }

    /// Keeps the newest files. A library that is filtered or grouped by something else than the
    /// date does not begin with them, and says nothing here but which of them are gone.
    fn lately(&mut self, library: &Library) {
        let by_date = matches!(library.filter.grouping, Grouping::None | Grouping::Date);
        let shown = library.groups.iter().flat_map(|group| &group.records);
        if by_date && library.shown == library.total {
            let there = shown.filter(|record| !record.missing);
            self.recent = there.take(RECENT).cloned().collect();
        } else {
            let there: BTreeSet<_> = shown
                .chain(&library.hidden)
                .filter(|record| !record.missing)
                .map(|record| &record.id)
                .collect();
            self.recent.retain(|record| there.contains(&record.id));
        }
    }

    fn queue(&mut self, queue: &Queue) {
        let active = |item: &&Download| running::is_active(item.status);
        if let Some(sent) = self.starting.as_mut().or(self.sent.as_mut())
            && sent.ids.is_empty()
        {
            let fresh = |item: &&Download| self.runs.get(&item.id).is_none();
            let items = queue.items.iter().filter(active).filter(fresh);
            sent.ids = items.map(|item| item.id.clone()).collect();
        }
        // It is told of only while it waits or runs. Then it is among the newest files.
        let mut there = queue.items.iter().filter(active);
        let ours = |sent: &Sent, id| sent.ids.is_empty() || sent.ids.contains(id);
        self.sent = self
            .sent
            .take()
            .filter(|sent| there.any(|item| ours(sent, &item.id)));
        self.runs.queue(queue);
    }

    /// Shows a link in the field. The core is told by whoever puts it there.
    pub(crate) fn put_link(&mut self, link: &str) {
        self.starting = None;
        self.link.put(link);
    }

    fn draft(&mut self, draft: &Draft) {
        self.link.answered(&draft.url);
        self.file_name.answered(&draft.options.file_name);
        match draft.stage {
            DraftStage::Empty if draft.url.is_empty() => {
                if let Some(sent) = self.starting.take() {
                    self.sent = Some(sent);
                }
            }
            // Start was refused, or the next link is on its way.
            _ => {
                self.starting = None;
                self.sent = None;
            }
        }
        if draft.stage != DraftStage::Playlist {
            self.anchor.forget();
        }
    }

    /// Start is pressed with this on the page.
    fn start(&mut self, draft: &Draft) {
        let what = match (&draft.playlist, &draft.media) {
            (Some(playlist), _) => Some((&playlist.title, playlist.selected)),
            (None, media) => media.as_ref().map(|media| (&media.title, 0)),
        };
        self.starting = what.map(|(title, items)| Sent {
            title: title.clone(),
            items,
            ids: BTreeSet::new(),
        });
    }
}

#[cfg(test)]
mod keeping {
    use unmuze_link::protocol::{Mode, Progress, Status};

    use super::*;

    #[test]
    fn what_went_into_the_queue_is_told_until_the_next_link() {
        let mut pages = Pages::default();
        let draft = fixtures::draft_playlist(12, 4);
        pages.on_event(&Event::Draft(draft.clone()));
        pages.start(&draft);
        assert_eq!(pages.sent, None, "not before the core took it");
        pages.on_event(&Event::Draft(fixtures::draft_empty()));
        assert_eq!(pages.sent.as_ref().map(|sent| sent.items), Some(9));
        assert_eq!(pages.link.text(), "");
        pages.on_event(&Event::Draft(fixtures::draft_typed()));
        assert_eq!(pages.sent, None);
    }

    #[test]
    fn the_newest_files_are_not_taken_from_a_part_of_the_library() {
        let mut pages = Pages::default();
        let newest = |pages: &Pages| pages.recent.first().map(|record| record.id.clone());
        let all = fixtures::library(12, Grouping::None);
        pages.on_event(&Event::Library(all.clone()));
        let first = newest(&pages);
        assert!(first.is_some());
        assert_eq!(pages.recent.len(), RECENT);

        let mut part = all.clone();
        part.hidden = part.groups[0].records.drain(..6).collect();
        part.shown = 6;
        pages.on_event(&Event::Library(part.clone()));
        assert_eq!(newest(&pages), first, "filtered");
        part.hidden.remove(0);
        part.total = 11;
        pages.on_event(&Event::Library(part));
        assert!(
            newest(&pages).is_some() && newest(&pages) != first,
            "removed"
        );
        pages.on_event(&Event::Library(all.clone()));

        let mut turned = all;
        turned.filter.grouping = Grouping::Platform;
        turned.groups[0].records.reverse();
        pages.on_event(&Event::Library(turned));
        assert_eq!(newest(&pages), first, "in groups of another kind");

        pages.on_event(&Event::Library(Library::default()));
        assert_eq!(newest(&pages), None, "all is gone");
    }

    /// Start was pressed on one thing with this title, and `next` was heard.
    fn after_start(next: &[Event]) -> Option<String> {
        let mut pages = Pages::default();
        let draft = fixtures::draft_single(0, Mode::Audio);
        pages.on_event(&Event::Draft(draft.clone()));
        // Something else runs already.
        pages.on_event(&Event::Queue(fixtures::queue(&[Status::Downloading])));
        pages.start(&draft);
        for event in next {
            pages.on_event(event);
        }
        pages.sent.map(|sent| sent.title)
    }

    #[test]
    fn it_is_told_of_only_while_it_waits_or_runs() {
        let queue = |own| {
            let mut queue = fixtures::queue(&[Status::Downloading, own]);
            queue.active = 1 + u32::from(own == Status::Waiting);
            Event::Queue(queue)
        };
        let empty = || Event::Draft(fixtures::draft_empty());
        let title = Some("Glass Harbour".to_owned());
        for start in [
            [empty(), queue(Status::Waiting)],
            [queue(Status::Waiting), empty()],
        ] {
            assert_eq!(after_start(&start), title);
            let mut all = start.to_vec();
            all.push(queue(Status::Completed));
            assert_eq!(after_start(&all), None, "the other one still runs");
            let version = String::new();
            let mut anew = start.to_vec();
            anew.push(Event::Ready { version });
            assert_eq!(after_start(&anew), None, "a new core has no download");
        }
    }

    #[test]
    fn a_start_that_came_to_nothing_is_forgotten() {
        let empty = || Event::Draft(fixtures::draft_empty());
        let refused = Event::Draft(fixtures::draft_no_folder());
        assert_eq!(after_start(&[refused, empty()]), None);
        let version = String::new();
        assert_eq!(after_start(&[Event::Ready { version }, empty()]), None);

        let mut pages = Pages::default();
        pages.start(&fixtures::draft_single(0, Mode::Audio));
        pages.put_link("");
        pages.on_event(&empty());
        assert_eq!(pages.sent, None, "the link was cleared by hand");
    }

    #[test]
    fn an_emptied_page_does_not_claim_that_something_was_sent() {
        let mut pages = Pages::default();
        pages.on_event(&Event::Draft(fixtures::draft_single(0, Mode::Audio)));
        pages.on_event(&Event::Draft(fixtures::draft_empty()));
        assert_eq!(pages.sent, None);
    }

    #[test]
    fn a_step_of_a_download_builds_no_page() {
        let mut pages = Pages::default();
        assert!(pages.on_event(&Event::Queue(fixtures::queue_mixed())));
        let step = Progress {
            id: "d0".into(),
            status: Status::Downloading,
            message: "Downloading".into(),
            fraction: 0.7,
            speed: "2.6 MB/s".into(),
            eta: "0:09 left".into(),
            total: 0.5,
        };
        assert!(!pages.on_event(&Event::Progress(step)));
    }

    #[test]
    fn an_answer_to_an_old_link_does_not_replace_a_newer_one() {
        let mut pages = Pages::default();
        pages.link.edit.focused = true;
        for text in ["https://a", "https://ab"] {
            text.clone_into(&mut pages.link.edit.text);
            assert!(pages.link.typed().is_some());
        }
        let late = Draft {
            url: "https://a".into(),
            ..Draft::default()
        };
        pages.on_event(&Event::Draft(late));
        assert_eq!(pages.link.text(), "https://ab");
    }
}
