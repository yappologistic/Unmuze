//! A text field that belongs to the person who types in it.
//!
//! The core answers a moment later with the text it was sent. By then there can be more letters in
//! the field, so an answer is only taken when it says something new and nothing is being typed.

use std::collections::VecDeque;

use rune::TextEdit;

/// Texts on their way to the core that are remembered. More are never open at once in practice, and
/// a core that has stopped answering must not make this grow.
const OPEN: usize = 64;

/// The text of one field, and what the core knows of it.
#[derive(Debug, Default)]
pub(crate) struct Field {
    pub(crate) edit: TextEdit,
    /// What the core said last.
    known: String,
    /// What was sent and has not come back.
    open: VecDeque<String>,
    /// What the core made of a text while it was still being typed.
    rewritten: Option<String>,
}

impl Field {
    /// The text as it stands on the screen.
    pub(crate) fn text(&self) -> &str {
        &self.edit.text
    }

    /// The text before the last change.
    fn told(&self) -> &str {
        self.open.back().unwrap_or(&self.known)
    }

    /// What the last change put behind the text that was there.
    pub(crate) fn added(&self) -> Option<&str> {
        self.text().strip_prefix(self.told())
    }

    /// The person changed the text. Returns what the core has to be told, if anything.
    pub(crate) fn typed(&mut self) -> Option<String> {
        let text = self.edit.text.clone();
        let told = self.told();
        if told == text {
            return None;
        }
        self.remember(text.clone());
        Some(text)
    }

    /// The window itself puts a text in, as a paste button does. Returns what the core has to be
    /// told, if anything.
    pub(crate) fn put(&mut self, text: &str) -> Option<String> {
        self.show(text);
        self.typed()
    }

    /// The core says what the text is.
    pub(crate) fn answered(&mut self, text: &str) {
        if text == self.known {
            // A section came again for another reason, or this very text was sent once more.
            if self.open.front().is_some_and(|first| first == text) {
                self.open.pop_front();
            }
            return;
        }
        text.clone_into(&mut self.known);
        if let Some(at) = self.open.iter().position(|sent| sent == text) {
            self.open.drain(..=at);
            self.rewritten = None;
        } else if self.edit.focused && !self.open.is_empty() {
            self.rewritten = Some(text.to_owned());
        } else {
            self.open.clear();
            self.rewritten = None;
            self.show(text);
        }
    }

    /// The field was left. If the core made something else of the text, this is the time to show it.
    pub(crate) fn left(&mut self) {
        if let Some(text) = self.rewritten.take() {
            self.open.clear();
            self.show(&text);
        }
    }

    fn remember(&mut self, text: String) {
        if self.open.len() == OPEN {
            self.open.pop_front();
        }
        self.open.push_back(text);
    }

    pub(crate) fn show(&mut self, text: &str) {
        if self.edit.text != text {
            self.edit.replace_text(text);
            self.edit.set_caret(text.len());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(field: &mut Field, text: &str) -> Option<String> {
        text.clone_into(&mut field.edit.text);
        field.typed()
    }

    #[test]
    fn a_late_answer_does_not_touch_what_is_typed() {
        let mut field = Field::default();
        field.edit.focused = true;
        assert_eq!(write(&mut field, "a").as_deref(), Some("a"));
        assert_eq!(write(&mut field, "ab").as_deref(), Some("ab"));
        field.answered("a");
        assert_eq!(field.text(), "ab");
        assert_eq!(write(&mut field, "abc").as_deref(), Some("abc"));
        field.answered("ab");
        field.answered("abc");
        assert_eq!(field.text(), "abc");
    }

    #[test]
    fn a_section_that_comes_again_does_not_bring_the_old_text_back() {
        let mut field = Field::default();
        field.answered("old");
        field.edit.focused = true;
        write(&mut field, "older");
        field.answered("old");
        assert_eq!(field.text(), "older");
    }

    #[test]
    fn a_text_the_core_chose_is_taken_when_nothing_is_open() {
        let mut field = Field::default();
        field.answered("https://youtu.be/a");
        assert_eq!(field.text(), "https://youtu.be/a");
        field.edit.focused = true;
        write(&mut field, "https://youtu.be/ab");
        field.answered("https://youtu.be/ab");
        // Start empties the link, with the keyboard still in the field.
        field.answered("");
        assert_eq!(field.text(), "");
    }

    #[test]
    fn a_cleaned_text_waits_until_the_field_is_left() {
        let mut field = Field::default();
        field.edit.focused = true;
        write(&mut field, "a/b");
        field.answered("a b");
        assert_eq!(field.text(), "a/b");
        field.edit.focused = false;
        field.left();
        assert_eq!(field.text(), "a b");
        assert_eq!(field.typed(), None, "the core knows it already");
    }

    #[test]
    fn the_same_text_is_told_once() {
        let mut field = Field::default();
        assert_eq!(field.put("a").as_deref(), Some("a"));
        assert_eq!(field.put("a"), None);
        field.answered("a");
        assert_eq!(field.put("a"), None);
    }

    /// A core that answers late, for every order of typing and answering that a small generator
    /// finds: no letter is lost, and both sides end up with the same text.
    #[test]
    fn typing_wins_in_any_order() {
        for seed in 1..400_u32 {
            let mut random = seed;
            let mut next = |below: u32| {
                random ^= random << 13;
                random ^= random >> 17;
                random ^= random << 5;
                random % below
            };
            let mut field = Field::default();
            field.edit.focused = true;
            let mut wire: VecDeque<String> = VecDeque::new();
            let mut core = String::new();
            for _ in 0..60 {
                match next(4) {
                    0 | 1 => {
                        let mut text = field.text().to_owned();
                        if next(3) == 0 {
                            text.pop();
                        } else {
                            text.push(['a', 'b'][next(2) as usize]);
                        }
                        wire.extend(write(&mut field, &text));
                        assert_eq!(field.text(), text);
                    }
                    2 => {
                        if let Some(text) = wire.pop_front() {
                            core = text;
                            let before = field.text().to_owned();
                            field.answered(&core);
                            assert_eq!(field.text(), before, "seed {seed}");
                        }
                    }
                    _ => {
                        let before = field.text().to_owned();
                        field.answered(&core);
                        assert_eq!(field.text(), before, "seed {seed}");
                    }
                }
            }
            for text in wire {
                field.answered(&text);
                core = text;
            }
            assert_eq!(field.text(), core, "seed {seed}");
        }
    }

    #[test]
    fn a_silent_core_does_not_make_it_grow() {
        let mut field = Field::default();
        for number in 0..1000 {
            write(&mut field, &number.to_string());
        }
        assert_eq!(field.open.len(), OPEN);
    }
}
