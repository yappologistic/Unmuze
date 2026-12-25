//! Which record is picked, and where the arrows go from it.

use rune::Key;
use unmuze_link::protocol::{Library, Record};

/// The one record that the arrows, Return and Delete are about.
#[derive(Debug, Default)]
pub(crate) struct Picked {
    id: Option<String>,
    /// Its place among those that are shown, for when it is taken away.
    at: usize,
    /// How many records there were.
    total: u32,
}

/// All records, in the order of the page.
pub(super) fn all(library: &Library) -> impl Iterator<Item = &Record> {
    library.groups.iter().flat_map(|group| &group.records)
}

impl Picked {
    pub(crate) fn is(&self, id: &str) -> bool {
        self.id.as_deref() == Some(id)
    }

    /// Whether Tab stops at the record: at the picked one, or at the first while none is.
    pub(crate) fn stops(&self, library: &Library, id: &str) -> bool {
        match &self.id {
            Some(picked) => picked == id,
            None => all(library).next().is_some_and(|first| first.id == id),
        }
    }

    pub(crate) fn set(&mut self, library: &Library, id: &str) {
        if let Some(at) = all(library).position(|record| record.id == id) {
            self.at = at;
            self.id = Some(id.to_owned());
        }
    }

    /// The library changed. When the picked record was taken away, the next one is picked, so that
    /// the arrows go on from there. When it is only filtered out, none is.
    pub(crate) fn answered(&mut self, library: &Library) {
        let gone = library.total < self.total;
        self.total = library.total;
        let Some(id) = &self.id else {
            return;
        };
        if let Some(at) = all(library).position(|record| record.id == *id) {
            self.at = at;
            return;
        }
        let last = all(library).count().saturating_sub(1);
        self.at = self.at.min(last);
        self.id = gone
            .then(|| all(library).nth(self.at))
            .flatten()
            .map(|record| record.id.clone());
    }
}

/// Where `key` goes from the record `now` on a page of `lines`: its line, and its place in that.
/// `None` when the key is none that moves.
pub(super) fn go(lines: &[&[Record]], now: &str, key: &Key) -> Option<(usize, usize)> {
    let end = |line: usize| {
        lines
            .get(line)
            .map_or(0, |records| records.len().saturating_sub(1))
    };
    let last = lines.len().checked_sub(1)?;
    let (line, at) = lines.iter().enumerate().find_map(|(line, records)| {
        let at = records.iter().position(|record| record.id == now)?;
        Some((line, at))
    })?;
    Some(match key {
        Key::Up => {
            let line = line.saturating_sub(1);
            (line, at.min(end(line)))
        }
        Key::Down => {
            let line = (line + 1).min(last);
            (line, at.min(end(line)))
        }
        Key::Left if at > 0 => (line, at - 1),
        Key::Left if line > 0 => (line - 1, end(line - 1)),
        Key::Right if at < end(line) => (line, at + 1),
        Key::Right if line < last => (line + 1, 0),
        Key::Left | Key::Right => (line, at),
        Key::Home => (0, 0),
        Key::End => (last, end(last)),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use unmuze_link::protocol::Grouping;

    use super::super::super::fixtures;
    use super::*;

    #[test]
    fn the_arrows_walk_over_lines_of_any_length_and_stop_at_the_ends() {
        let library = fixtures::library(7, Grouping::None);
        let records: Vec<Record> = all(&library).cloned().collect();
        let lines = [
            &records[0..3],
            &records[3..5],
            &records[5..6],
            &records[6..7],
        ];
        for (from, key, to) in [
            (0, Key::Right, (0, 1)),
            (2, Key::Right, (1, 0)),
            (3, Key::Left, (0, 2)),
            (0, Key::Left, (0, 0)),
            (6, Key::Right, (3, 0)),
            (2, Key::Down, (1, 1)),
            (4, Key::Down, (2, 0)),
            (6, Key::Down, (3, 0)),
            (5, Key::Up, (1, 0)),
            (1, Key::Up, (0, 1)),
            (4, Key::Home, (0, 0)),
            (0, Key::End, (3, 0)),
        ] {
            assert_eq!(
                go(&lines, &records[from].id, &key),
                Some(to),
                "{from} {key:?}"
            );
        }
        assert_eq!(go(&lines, &records[0].id, &Key::Escape), None);
        assert_eq!(go(&lines, "gone", &Key::Down), None);
        assert_eq!(go(&[], "gone", &Key::Down), None);
    }

    #[test]
    fn after_one_is_taken_away_the_next_is_picked_and_after_a_filter_none() {
        let mut library = fixtures::library(3, Grouping::None);
        let mut picked = Picked::default();
        picked.answered(&library);
        let ids: Vec<String> = all(&library).map(|record| record.id.clone()).collect();
        assert!(picked.stops(&library, &ids[0]), "Tab gets into the list");
        picked.set(&library, &ids[1]);
        assert!(!picked.stops(&library, &ids[0]));

        library.groups[0].records.remove(1);
        library.total -= 1;
        picked.answered(&library);
        assert!(picked.is(&ids[2]));

        library.groups[0].records.pop();
        library.total -= 1;
        picked.answered(&library);
        assert!(picked.is(&ids[0]), "the last one left");

        library.groups[0].records.clear();
        library.shown = 0;
        picked.answered(&library);
        assert!(!picked.is(&ids[0]), "filtered out");
    }
}
