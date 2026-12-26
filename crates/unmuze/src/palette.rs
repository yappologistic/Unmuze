//! One field that finds everything: a link to look up, a page, something to do, a saved file.

use rune::{El, Icon, Key, KeyEvent, TextEdit, Tx};
use rusty_glass::material3::{Elevation, state as states};
use unmuze_link::protocol::{Filter, Mode, Msg, Record, Settings};

use crate::activity;
use crate::app::{Page, State};
use crate::icons;
use crate::keys::{self, Command};
use crate::navigation::{icon, place_key};
use crate::screens::queue;
use crate::screens::settings::Section;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{LONGEST, floating, keycap, line, thumbnail};

/// The key of the field.
pub(crate) const FIELD: &str = "palette/field";

/// The most saved files among it, so that they do not push out what can be done.
const FILES: usize = 6;

const WIDE: f32 = 600.0;
const HEAD: f32 = 52.0;
const ROW: f32 = 40.0;
/// Rows that are seen at once.
const SEEN: f32 = 8.5;
const AROUND: f32 = 6.0;
const CORNER: f32 = 14.0;

/// What is typed, what was found for it, and the row that Return takes. The rows change only with
/// the words: were they to follow the core, another one could slip under the mark.
#[derive(Default)]
pub(crate) struct Palette {
    pub(crate) edit: TextEdit,
    found: Vec<Entry>,
    at: usize,
    /// Something had the keyboard before.
    held: bool,
}

type Change = fn(&mut Settings);

enum Does {
    Go(Page),
    LookUp(String),
    Send(Box<Msg>),
    Change(Change),
    /// Looks for these words in the library.
    Find(String),
}

enum Sign {
    Icon(&'static Icon),
    Picture(String, Mode),
}

struct Entry {
    sign: Sign,
    name: String,
    /// Quiet words at the end of the row.
    detail: String,
    /// Other words it is found by.
    also: &'static str,
    keys: &'static str,
    does: Does,
}

impl Entry {
    fn new(icon: &'static Icon, name: impl Into<String>, does: Does) -> Self {
        Self {
            sign: Sign::Icon(icon),
            name: name.into(),
            detail: String::new(),
            also: "",
            keys: "",
            does,
        }
    }

    fn also(mut self, words: &'static str) -> Self {
        self.also = words;
        self
    }

    fn keys(mut self, keys: &'static str) -> Self {
        self.keys = keys;
        self
    }

    fn file(record: &Record) -> Self {
        // A file that is gone cannot be opened, but its link can be used again.
        let does = if record.missing {
            Msg::UseRecord {
                id: record.id.clone(),
            }
        } else {
            Msg::OpenFile {
                id: record.id.clone(),
            }
        };
        let detail = if record.missing {
            "File is gone".to_owned()
        } else {
            record.creator.clone()
        };
        Self {
            sign: Sign::Picture(record.thumbnail.clone(), record.mode),
            name: record.title.clone(),
            detail,
            also: "",
            keys: "",
            does: Does::Send(Box::new(does)),
        }
    }
}

/// How well `query` fits: the lower the better, `None` when a word of it is nowhere.
fn fit(query: &str, name: &str, also: &str) -> Option<u8> {
    let (query, name, also) = (
        query.to_lowercase(),
        name.to_lowercase(),
        also.to_lowercase(),
    );
    let query = query.trim();
    let begins = |text: &str, word: &str| {
        text.split(|c: char| !c.is_alphanumeric())
            .any(|part| part.starts_with(word))
    };
    if name.starts_with(query) {
        return Some(0);
    }
    let mut worst = 1;
    for word in query.split_whitespace() {
        worst = worst.max(if begins(&name, word) {
            1
        } else if begins(&also, word) {
            2
        } else if name.contains(word) {
            3
        } else {
            return None;
        });
    }
    Some(worst)
}

/// Everything that can be done now, whatever is typed.
fn commands(state: &State) -> Vec<Entry> {
    let mut all = Vec::new();
    let draft = &state.core.draft;
    if draft.can_start {
        all.push(Entry::new(
            &icons::DOWNLOAD,
            &*draft.start_label,
            Does::Send(Box::new(Msg::Start)),
        ));
    }
    let places = [
        ("Ctrl 1", "new paste link"),
        ("Ctrl 2", "running progress"),
        ("Ctrl 3", "saved files history"),
        ("Ctrl ,", "options preferences"),
        ("Ctrl 5", "keys shortcuts about version"),
    ];
    for (page, (keys, also)) in Page::ALL.into_iter().zip(places) {
        if page != state.page {
            let name = format!("Go to {}", page.name());
            all.push(
                Entry::new(icon(page), name, Does::Go(page))
                    .also(also)
                    .keys(keys),
            );
        }
    }
    let queue = &state.core.queue;
    if queue.active > 0 {
        all.push(
            Entry::new(
                &icons::CIRCLE_X,
                "Cancel all downloads",
                Does::Send(Box::new(Msg::CancelAll)),
            )
            .also("stop"),
        );
    }
    if queue
        .items
        .iter()
        .any(|item| !activity::is_active(item.status))
    {
        all.push(
            Entry::new(
                &icons::CHECK,
                "Clear finished downloads",
                Does::Send(Box::new(Msg::ClearFinished)),
            )
            .also("remove queue"),
        );
    }
    if !draft.url.is_empty() {
        all.push(
            Entry::new(
                &icons::X,
                "Clear the link",
                Does::Send(Box::new(Msg::ClearDraft)),
            )
            .also("new empty"),
        );
    }
    if let Some(view) = &state.core.settings {
        let settings = &view.settings;
        let themes: [(&str, &str, Change); 3] = [
            ("light", "Use the light theme", |settings| {
                "light".clone_into(&mut settings.theme);
            }),
            ("dark", "Use the dark theme", |settings| {
                "dark".clone_into(&mut settings.theme);
            }),
            ("system", "Use the theme of the system", |settings| {
                "system".clone_into(&mut settings.theme);
            }),
        ];
        for (theme, name, change) in themes {
            if settings.theme != theme {
                all.push(
                    Entry::new(&icons::SLIDERS_HORIZONTAL, name, Does::Change(change))
                        .also("appearance colour color mode"),
                );
            }
        }
        let (name, change): (_, Change) = if settings.appearance.density == "compact" {
            ("Use comfortable rows", |settings| {
                "comfortable".clone_into(&mut settings.appearance.density);
            })
        } else {
            ("Use compact rows", |settings| {
                "compact".clone_into(&mut settings.appearance.density);
            })
        };
        all.push(
            Entry::new(&icons::SLIDERS_HORIZONTAL, name, Does::Change(change))
                .also("appearance density size"),
        );
    }
    all.push(
        Entry::new(
            &icons::MONITOR_DOWN,
            "Look for a new version",
            Does::Send(Box::new(Msg::CheckUpdate)),
        )
        .also("update"),
    );
    all
}

/// What is found for `query`, the best first.
fn found(state: &State, query: &str) -> Vec<Entry> {
    let query = query.trim();
    if let Some(link) = keys::link_in(query) {
        let mut entry = Entry::new(
            &icons::LINK,
            "Look up this link",
            Does::LookUp(link.clone()),
        );
        entry.detail = link;
        return vec![entry];
    }
    let commands = commands(state);
    if query.is_empty() {
        return commands;
    }
    let mut ranked: Vec<_> = commands
        .into_iter()
        .filter_map(|entry| Some((fit(query, &entry.name, entry.also)?, entry)))
        .collect();
    // The library page can be filtered, and what is searched here is not.
    let library = &state.core.library;
    let shown = library.groups.iter().flat_map(|group| &group.records);
    let mut files: Vec<_> = shown
        .chain(&library.hidden)
        .filter(|record| !record.missing || record.has_source)
        .filter_map(|record| Some((fit(query, &record.title, &record.creator)?, record)))
        .collect();
    // The best of all of them, and not of the newest few.
    files.sort_by_key(|(rank, _)| *rank);
    let files = files.into_iter().take(FILES);
    ranked.extend(files.map(|(rank, record)| (rank, Entry::file(record))));
    ranked.sort_by_key(|(rank, _)| *rank);
    let mut all: Vec<_> = ranked.into_iter().map(|(_, entry)| entry).collect();
    if state.core.library.total > 0 {
        let name = format!("Search the library for \u{201c}{query}\u{201d}");
        all.push(Entry::new(
            &icons::SEARCH,
            name,
            Does::Find(query.to_owned()),
        ));
    }
    all
}

impl State {
    pub(crate) fn open_palette(&mut self, tx: &mut Tx) {
        self.menu = None;
        self.search("");
        if let Some(palette) = &mut self.palette {
            palette.held = tx.focused().is_some();
        }
        tx.focus_when_shown(FIELD, true);
    }

    /// Opens the palette with `words` in its field.
    pub(crate) fn search(&mut self, words: &str) {
        self.palette = Some(Palette {
            edit: TextEdit::new(words),
            found: found(self, words),
            at: 0,
            held: false,
        });
    }

    fn take(&mut self, index: usize, tx: &mut Tx) {
        let Some(palette) = &mut self.palette else {
            return;
        };
        if index >= palette.found.len() {
            return;
        }
        let entry = palette.found.swap_remove(index);
        let (held, before) = (palette.held, self.page);
        self.palette = None;
        match entry.does {
            Does::Go(page) => self.go(page),
            Does::LookUp(link) => self.take_link(&link, tx),
            Does::Send(msg) => {
                match *msg {
                    Msg::Start => self.go(Page::Queue),
                    Msg::CancelAll => return queue::ask_to_stop(self),
                    Msg::UseRecord { .. } => self.go(Page::Download),
                    Msg::CheckUpdate => {
                        self.go(Page::Settings);
                        self.settings.open(Section::Updates, tx);
                    }
                    _ => {}
                }
                self.send(*msg);
            }
            Does::Change(change) => self.change(change),
            Does::Find(query) => {
                // In all of it, as it says, and not in what an older filter left.
                let filter = Filter {
                    query,
                    grouping: self.core.library.filter.grouping,
                    ..Filter::default()
                };
                self.go(Page::Library);
                self.send(Msg::SetFilter(filter));
            }
        }
        // What it would go back to went with the old page.
        if held && self.page != before {
            tx.focus(place_key(self.page), true);
        }
    }

    /// A key while the palette is open. False for what belongs to its field.
    pub(crate) fn palette_key(&mut self, event: &KeyEvent, tx: &mut Tx) -> bool {
        let Some(palette) = &mut self.palette else {
            return false;
        };
        let (count, at) = (palette.found.len(), palette.at);
        match event.key {
            Key::Enter => self.take(at, tx),
            Key::Down | Key::Up if count > 0 => {
                let step = if event.key == Key::Down { 1 } else { count - 1 };
                palette.at = (at + step) % count;
                tx.scroll_into_view(row_key(palette.at));
            }
            // The rest is for the field. What the window does by a key rests while it is covered.
            _ => match keys::command(event) {
                Some(Command::Close | Command::Palette) => self.palette = None,
                _ => return false,
            },
        }
        true
    }
}

fn row_key(index: usize) -> String {
    format!("palette/{index}")
}

/// The palette over the window, if it is open.
pub(crate) fn palette(state: &State, look: &Look) -> Option<El> {
    let palette = state.palette.as_ref()?;
    let entries = &palette.found;
    let width = WIDE.min(look.width - 32.0);
    let top = (look.height * 0.12).clamp(16.0, 120.0);
    #[expect(clippy::cast_precision_loss, reason = "a few rows")]
    let rows = (entries.len().max(1) as f32).min(SEEN);
    let list = (rows * ROW).min(look.height - top - HEAD - 2.0 * AROUND - 16.0);
    let height = HEAD + 1.0 + list + 2.0 * AROUND;

    let surface = look.raised();
    let (ink, quiet) = (look.scheme.on_surface, look.scheme.on_surface_variant);

    let field = rune::row()
        .w_full()
        .h(HEAD)
        .px(16.0)
        .gap(12.0)
        .items_center()
        .child(rune::icon(&icons::SEARCH, 20.0).color(quiet))
        .child(
            rune::text_input(&palette.edit, type_scale::BODY_LARGE)
                .single_line()
                .max_len(LONGEST)
                .key(FIELD)
                .label("Paste a link, or search")
                .placeholder("Paste a link, or search", quiet)
                .color(ink)
                .caret_color(look.scheme.primary)
                .no_focus_ring()
                .role("combobox")
                .expanded(true)
                .controls("palette/list")
                .active_descendant(row_key(palette.at))
                .min_w(0.0)
                .grow(1.0)
                .on_edit(|state: &mut State| {
                    &mut state.palette.get_or_insert_with(Palette::default).edit
                })
                .on_input_change(|state: &mut State, tx: &mut Tx| {
                    if let Some(mut palette) = state.palette.take() {
                        palette.found = found(state, &palette.edit.text);
                        palette.at = 0;
                        state.palette = Some(palette);
                    }
                    tx.scroll_into_view(row_key(0));
                }),
        );
    let rows = rune::col()
        .key("palette/list")
        .w_full()
        .h(list + 2.0 * AROUND)
        .padding(AROUND)
        .scroll(rune::ScrollSpec::default())
        .role("listbox")
        .label("Found");
    let rows = if entries.is_empty() {
        rows.child(rune::row().h(ROW).px(10.0).items_center().child(line(
            "Nothing found",
            type_scale::BODY_MEDIUM,
            quiet,
        )))
    } else {
        rows.children(
            entries
                .iter()
                .enumerate()
                .map(|(index, entry)| row(state, look, index, index == palette.at, entry)),
        )
    };
    let panel = rune::col()
        .key("palette")
        .pin(Some((look.width - width) * 0.5), Some(top), None, None)
        .size(width, height)
        .radius(CORNER)
        .fill(surface)
        .raise()
        .role("dialog")
        .label("Search and commands")
        .modal(true, |state: &mut State| state.palette = None)
        .child(field)
        .child(rune::el().w_full().h(1.0).fill(look.scheme.outline_variant))
        .child(rows);
    let panel = floating(panel, look, Elevation::Level3);
    Some(panel)
}

fn row(state: &State, look: &Look, index: usize, chosen: bool, entry: &Entry) -> El {
    let surface = look.raised();
    let (ink, quiet) = (look.scheme.on_surface, look.scheme.on_surface_variant);
    let fill = |share: f32| states::layer(surface, ink, share);
    let sign = match &entry.sign {
        Sign::Icon(icon) => rune::icon(icon, 18.0).color(quiet),
        Sign::Picture(url, mode) => thumbnail(state, look, url, [28.0, 28.0], *mode).radius(6.0),
    };
    let sign = rune::row().size(28.0, 28.0).center().child(sign);
    let read: Vec<_> = [&*entry.name, &*entry.detail, entry.keys]
        .into_iter()
        .filter(|words| !words.is_empty())
        .collect();
    let mut row = rune::row()
        .key(row_key(index))
        .w_full()
        .h(ROW)
        .px(6.0)
        .gap(10.0)
        .items_center()
        .radius(CORNER - AROUND)
        .hover_fill(fill(states::HOVER))
        .role("option")
        .label(read.join(", "))
        .a11y_selected(chosen)
        .on_press(move |state: &mut State, tx: &mut Tx| state.take(index, tx))
        .child(sign)
        .child(line(&*entry.name, type_scale::BODY_MEDIUM, ink).shrink());
    if chosen {
        row = row.fill(fill(0.09));
    }
    row = row.child(rune::row().grow(1.0));
    if !entry.detail.is_empty() {
        row = row.child(line(&*entry.detail, type_scale::BODY_SMALL, quiet).max_w(200.0));
    }
    if !entry.keys.is_empty() {
        row = row.child(keycap(look, entry.keys));
    }
    row
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use unmuze_link::protocol::Grouping;

    use super::*;
    use crate::screens::fixtures;

    #[test]
    fn every_word_has_to_fit() {
        assert_eq!(fit("go", "Go to Queue", ""), Some(0));
        assert_eq!(fit("queue", "Go to Queue", ""), Some(1));
        assert_eq!(fit("queue go", "Go to Queue", ""), Some(1));
        assert_eq!(fit("saved", "Go to Library", "saved files"), Some(2));
        assert_eq!(fit("brary", "Go to Library", ""), Some(3));
        assert_eq!(fit("queue dark", "Go to Queue", ""), None);
    }

    #[test]
    fn letters_of_every_script_fit_in_any_case() {
        assert_eq!(
            fit("\u{00c9}T\u{00c9}", "Un \u{00e9}t\u{00e9}", ""),
            Some(1)
        );
        assert_eq!(
            fit("\u{043c}\u{0438}", "\u{041c}\u{0438}\u{0440}", ""),
            Some(0)
        );
    }

    fn full() -> State {
        let mut state = State::new();
        let mut library = fixtures::library(40, Grouping::Date);
        let records = library.groups.iter_mut();
        for (at, record) in records.flat_map(|group| &mut group.records).enumerate() {
            record.title = format!("A song {at}");
            record.missing = at % 5 == 0;
            record.has_source = at % 10 == 0;
        }
        state.core.library = Arc::new(library);
        state
    }

    #[test]
    fn the_file_that_fits_best_is_found_behind_many_that_fit_less() {
        let mut state = full();
        let library = Arc::make_mut(&mut state.core.library);
        let last = library.groups.last_mut().unwrap();
        "Song of the sea".clone_into(&mut last.records.last_mut().unwrap().title);
        assert_eq!(found(&state, "song")[0].name, "Song of the sea");
    }

    #[test]
    fn a_file_is_found_that_the_library_leaves_out() {
        let mut state = full();
        let library = Arc::make_mut(&mut state.core.library);
        let mut record = library.groups.pop().unwrap().records.pop().unwrap();
        record.missing = false;
        "Song of the sea".clone_into(&mut record.title);
        library.hidden.push(record);
        assert_eq!(found(&state, "song of")[0].name, "Song of the sea");
    }

    #[test]
    fn everything_is_found_by_every_beginning_of_its_name() {
        let state = full();
        for command in commands(&state) {
            let letters: Vec<char> = command.name.chars().collect();
            for end in 1..=letters.len() {
                let typed: String = letters[..end].iter().collect();
                if typed.trim().is_empty() {
                    continue;
                }
                let all = found(&state, &typed);
                let files = all
                    .iter()
                    .filter(|entry| matches!(entry.sign, Sign::Picture(..)));
                assert!(files.count() <= FILES, "{typed}");
                assert!(
                    all.iter().any(|entry| entry.name == command.name),
                    "{typed} does not find {}",
                    command.name
                );
            }
        }
    }

    #[test]
    fn what_would_change_nothing_is_not_offered() {
        let mut state = full();
        for page in Page::ALL {
            state.page = page;
            for other in Page::ALL {
                let name = format!("Go to {}", other.name());
                let offered = commands(&state).iter().any(|entry| entry.name == name);
                assert_eq!(offered, other != page, "{name} on {page:?}");
            }
        }
        let has = |state: &State, name| commands(state).iter().any(|entry| entry.name == name);
        assert!(!has(&state, "Cancel all downloads"));
        assert!(!has(&state, "Clear finished downloads"));
        assert!(!has(&state, "Clear the link"));
        fixtures::get("queue").unwrap()(&mut state);
        assert!(has(&state, "Cancel all downloads"));
        assert!(has(&state, "Clear finished downloads"));
        for (theme, name) in [
            ("light", "Use the light theme"),
            ("dark", "Use the dark theme"),
            ("system", "Use the theme of the system"),
        ] {
            let mut view = crate::scenes::settings();
            theme.clone_into(&mut view.settings.theme);
            crate::scenes::put(&mut state, unmuze_link::protocol::Event::Settings(view));
            assert!(!has(&state, name), "{name}");
        }
    }

    #[test]
    fn the_keys_beside_a_page_go_there() {
        for page in Page::ALL {
            let mut state = full();
            state.page = page;
            for entry in commands(&state) {
                if let Does::Go(to) = entry.does {
                    assert_eq!(keys::written(entry.keys), Some(Command::Go(to)));
                } else {
                    assert_eq!(entry.keys, "", "{}", entry.name);
                }
            }
        }
    }

    #[test]
    fn what_fits_better_stands_higher() {
        let state = full();
        for typed in [
            "s", "so", "a", "a s", "th", "o", "e", "new", "ong", "a song 1",
        ] {
            let all = found(&state, typed);
            // The last one offers to search the whole library, whatever was typed.
            let ranks: Vec<_> = all[..all.len() - 1]
                .iter()
                .map(|entry| {
                    fit(
                        typed,
                        &entry.name,
                        &format!("{} {}", entry.also, entry.detail),
                    )
                })
                .collect();
            assert!(ranks.iter().all(Option::is_some), "{typed}");
            assert!(ranks.is_sorted(), "{typed}: {ranks:?}");
        }
    }

    #[test]
    fn a_file_that_is_gone_is_offered_only_with_its_link() {
        let state = full();
        for at in 0..40 {
            let title = format!("A song {at}");
            let offered = found(&state, &title)
                .iter()
                .any(|entry| entry.name == title);
            assert_eq!(offered, at % 5 != 0 || at % 10 == 0, "{title}");
        }
    }
}
