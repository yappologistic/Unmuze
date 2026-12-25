//! Which rows of a playlist a press chooses.

use unmuze_link::protocol::{Entry, Msg};

/// The row a range begins at: the last one that was pressed alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Anchor(Option<u32>);

/// How many of all rows are chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Share {
    None,
    Some,
    All,
}

impl Share {
    pub(crate) fn of(selected: u32, entries: usize) -> Self {
        match usize::try_from(selected) {
            Ok(0) => Self::None,
            Ok(selected) if selected < entries => Self::Some,
            _ => Self::All,
        }
    }

    /// What the box at the head of the list does: all of them, unless all are chosen already.
    pub(crate) fn press(self) -> Msg {
        Msg::SelectAll {
            on: self != Self::All,
        }
    }
}

impl Anchor {
    /// The row `index` was pressed. Alone it turns round, and is where a range begins. With Shift
    /// every row from there to here takes the state of the row where the range begins.
    pub(crate) fn press(&mut self, entries: &[Entry], index: u32, range: bool) -> Option<Msg> {
        let selected = |index: u32| {
            entries
                .iter()
                .find(|entry| entry.index == index)
                .map(|entry| entry.selected)
        };
        let here = selected(index)?;
        if range
            && let Some(from) = self.0
            && let Some(on) = selected(from)
        {
            return Some(Msg::SelectRange {
                from,
                to: index,
                on,
            });
        }
        self.0 = Some(index);
        Some(Msg::SelectEntry { index, on: !here })
    }

    /// Another list is on the page.
    pub(crate) fn forget(&mut self) {
        self.0 = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(selected: &[bool]) -> Vec<Entry> {
        (1..)
            .zip(selected)
            .map(|(index, selected)| Entry {
                index,
                selected: *selected,
                ..Entry::default()
            })
            .collect()
    }

    #[test]
    fn a_press_turns_one_row_round() {
        let mut anchor = Anchor::default();
        let entries = list(&[true, false]);
        assert_eq!(
            anchor.press(&entries, 1, false),
            Some(Msg::SelectEntry {
                index: 1,
                on: false
            })
        );
        assert_eq!(
            anchor.press(&entries, 2, false),
            Some(Msg::SelectEntry { index: 2, on: true })
        );
    }

    #[test]
    fn shift_takes_the_state_of_the_first_row_along_both_ways() {
        let mut anchor = Anchor::default();
        anchor.press(&list(&[false; 5]), 3, false);
        let entries = list(&[false, false, true, false, false]);
        for to in [5, 1] {
            assert_eq!(
                anchor.press(&entries, to, true),
                Some(Msg::SelectRange {
                    from: 3,
                    to,
                    on: true
                }),
                "the range still begins at the row pressed alone"
            );
        }
        anchor.press(&entries, 3, false);
        let entries = list(&[true; 5]);
        let off = Entry {
            selected: false,
            ..entries.get(2).cloned().unwrap_or_default()
        };
        let mut entries = entries;
        if let Some(third) = entries.get_mut(2) {
            *third = off;
        }
        assert!(matches!(
            anchor.press(&entries, 4, true),
            Some(Msg::SelectRange { on: false, .. })
        ));
    }

    #[test]
    fn a_range_with_no_beginning_is_one_row() {
        let mut anchor = Anchor::default();
        let entries = list(&[false, false, false]);
        assert!(matches!(
            anchor.press(&entries, 2, true),
            Some(Msg::SelectEntry { index: 2, on: true })
        ));
        anchor.forget();
        assert!(matches!(
            anchor.press(&entries, 3, true),
            Some(Msg::SelectEntry { index: 3, .. })
        ));
        assert_eq!(anchor.press(&entries, 9, false), None, "no such row");
    }

    #[test]
    fn the_head_chooses_all_unless_all_are_chosen() {
        assert_eq!(Share::of(0, 0), Share::None);
        assert_eq!(Share::of(0, 3).press(), Msg::SelectAll { on: true });
        assert_eq!(Share::of(2, 3), Share::Some);
        assert_eq!(Share::of(2, 3).press(), Msg::SelectAll { on: true });
        assert_eq!(Share::of(3, 3).press(), Msg::SelectAll { on: false });
    }
}
