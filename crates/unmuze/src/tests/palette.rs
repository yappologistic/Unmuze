//! The field that finds everything.

use unmuze_link::protocol::{Filter, Library, Mode, Queue, Status};

use super::*;

/// Opens the palette over a full library, with `words` in its field.
fn searching(words: &str) -> Runtime<State> {
    let mut window = window(SIZES[0], false, |state| {
        fixtures::get("library").expect("a scene")(state);
    });
    press(&mut window, Key::Command('k'), true);
    assert!(window.state.palette.is_some());
    for letter in words.chars() {
        press(&mut window, Key::Text(letter.into()), false);
    }
    window
}

#[test]
fn what_is_typed_in_the_palette_is_done_on_return() {
    let mut window = searching("dark");
    press(&mut window, Key::Enter, false);
    assert!(window.state.palette.is_none());
    assert_eq!(
        window.state.core.settings.as_ref().unwrap().settings.theme,
        "dark"
    );

    let mut window = searching("queue");
    press(&mut window, Key::Enter, false);
    assert_eq!(window.state.page, Page::Queue);

    // The last row looks for the words in the whole library, and Up goes there around the end.
    let mut window = searching("zzz");
    press(&mut window, Key::Up, false);
    press(&mut window, Key::Enter, false);
    let asked = sent(&window)
        .into_iter()
        .any(|msg| matches!(msg, Msg::SetFilter(filter) if filter.query == "zzz"));
    assert!(asked, "{:?}", sent(&window));
}

#[test]
fn the_palette_takes_a_link_to_the_download_page() {
    let mut window = searching("https://youtu.be/x");
    press(&mut window, Key::Enter, false);
    assert_eq!(window.state.page, Page::Download);
    let link = Msg::SetUrl {
        url: "https://youtu.be/x".to_owned(),
    };
    assert!(sent(&window).contains(&link));
}

#[test]
fn only_the_palette_gets_keys_while_it_is_open() {
    let mut window = searching("");
    press(&mut window, Key::Command('2'), true);
    assert_eq!(window.state.page, Page::Library);
    press(&mut window, Key::Escape, false);
    assert!(window.state.palette.is_none());
    // And the keys of the window work again.
    press(&mut window, Key::Command('2'), true);
    assert_eq!(window.state.page, Page::Queue);
}

#[test]
fn a_search_for_a_new_version_shows_its_answer() {
    let mut window = searching("look for a new version");
    press(&mut window, Key::Enter, false);
    assert!(sent(&window).contains(&Msg::CheckUpdate));
    assert_eq!(window.state.page, Page::Settings);
    assert_eq!(*window.state.settings.section(), Section::Updates);
}

#[test]
fn a_search_from_the_palette_goes_through_the_whole_library() {
    let mut window = searching("");
    window.update(|state, tx| {
        let mut library = Library::clone(&state.core.library);
        library.filter.mode = Some(Mode::Video);
        library.filter.grouping = Grouping::Platform;
        state.apply(Event::Library(library), tx);
    });
    for letter in "zzz".chars() {
        press(&mut window, Key::Text(letter.into()), false);
    }
    press(&mut window, Key::Enter, false);
    let filter = Filter {
        query: "zzz".to_owned(),
        grouping: Grouping::Platform,
        ..Filter::default()
    };
    assert!(sent(&window).contains(&Msg::SetFilter(filter)));
}

#[test]
fn nothing_opens_over_a_question_or_a_core_that_stopped() {
    let mut window = window((1120.0, 3000.0), false, settings);
    reset(&mut window, 1);
    rest(&mut window);
    press(&mut window, Key::Command('k'), true);
    assert!(window.state.palette.is_none() && window.state.ask.is_some());

    let mut window = self::window(SIZES[0], false, |state| {
        fixtures::get("library").expect("a scene")(state);
        state.dead = Some(Dead {
            message: "It is gone.".to_owned(),
            detail: String::new(),
        });
    });
    press(&mut window, Key::Command('k'), true);
    assert!(window.state.palette.is_none());
}

/// The core goes on while the palette is open, and what can be done changes with it. Return does
/// what is marked, and the mark stays where the person put it.
#[test]
fn what_return_takes_is_what_was_marked() {
    let mut window = window(SIZES[0], false, |state| {
        fixtures::get("download-video").expect("a scene")(state);
    });
    press(&mut window, Key::Command('k'), true);
    for letter in "clear".chars() {
        press(&mut window, Key::Text(letter.into()), false);
    }
    let marked = |window: &mut Runtime<State>| {
        rest(window);
        let shown = window.elements().into_iter();
        let mut rows = shown.filter(|el| el.key.as_deref() == Some("palette/0"));
        rows.next().and_then(|el| el.label)
    };
    let before = marked(&mut window);
    assert_eq!(before.as_deref(), Some("Clear the link"));
    window.update(|state, tx| {
        // "Clear finished downloads" would come first now.
        let mut queue = scenes::running(1);
        queue.items[0].status = Status::Completed;
        state.apply(Event::Queue(queue), tx);
    });
    assert_eq!(marked(&mut window), before);
    press(&mut window, Key::Enter, false);
    assert!(
        sent(&window).contains(&Msg::ClearDraft),
        "{:?}",
        sent(&window)
    );
}

/// A row that the core took the ground from does nothing, and makes room for what there is.
#[test]
fn what_cannot_be_done_any_more_is_not_done() {
    let empty = || Event::Draft(fixtures::draft_empty());
    let idle = || Event::Queue(Queue::default());
    let rows: [(&str, &str, fn() -> Event); 4] = [
        ("download-video", "download", empty),
        ("download-video", "clear the", empty),
        ("queue", "cancel all", idle),
        ("queue", "clear finished", idle),
    ];
    for (scene, words, event) in rows {
        let mut window = window(SIZES[0], false, frame::scene_named(scene));
        press(&mut window, Key::Command('k'), true);
        for letter in words.chars() {
            press(&mut window, Key::Text(letter.into()), false);
        }
        let first = |window: &Runtime<State>| {
            let mut all = window.elements().into_iter();
            let row = all.find(|el| el.key.as_deref() == Some("palette/0"));
            row.and_then(|el| el.label)
        };
        let before = first(&window);
        assert!(before.is_some(), "{words}");
        let (page, asked) = (window.state.page, sent(&window));
        window.update(|state, tx| {
            state.apply(event(), tx);
        });
        press(&mut window, Key::Enter, false);
        rest(&mut window);
        assert_eq!(sent(&window), asked, "{words}");
        assert_eq!(window.state.page, page, "{words}");
        assert!(window.state.ask.is_none(), "{words}");
        assert!(window.state.palette.is_some(), "{words}");
        assert_ne!(first(&window), before, "{words}");
    }
}

#[test]
fn the_best_row_is_marked_again_when_the_words_change() {
    let mut window = searching("theme");
    press(&mut window, Key::Down, false);
    press(&mut window, Key::Down, false);
    for letter in " dark".chars() {
        press(&mut window, Key::Text(letter.into()), false);
    }
    press(&mut window, Key::Enter, false);
    let settings = &window.state.core.settings.as_ref().unwrap().settings;
    assert_eq!(settings.theme, "dark");
}

/// Its link is looked at again, and that is seen on the Download page.
#[test]
fn a_file_that_is_gone_leads_to_its_link() {
    let mut window = searching("");
    window.update(|state, tx| {
        let mut library = fixtures::library(3, Grouping::None);
        let record = &mut library.groups[0].records[0];
        "Song of the sea".clone_into(&mut record.title);
        (record.missing, record.has_source) = (true, true);
        state.apply(Event::Library(library), tx);
    });
    for letter in "song of the".chars() {
        press(&mut window, Key::Text(letter.into()), false);
    }
    press(&mut window, Key::Enter, false);
    assert_eq!(window.state.page, Page::Download);
    let asked = sent(&window);
    assert!(asked.iter().any(|msg| matches!(msg, Msg::UseRecord { .. })));
}

/// The arrows scroll a page as long as nothing has the keyboard, and would turn it at the places.
#[test]
fn the_palette_gives_the_keyboard_to_a_place_only_when_something_had_it() {
    for had in [false, true] {
        let mut window = window(SIZES[0], false, settings);
        if had {
            window.update(|_, tx| tx.focus("theme/dark", true));
            window.frame(FRAME);
        }
        press(&mut window, Key::Command('k'), true);
        for letter in "queue".chars() {
            press(&mut window, Key::Text(letter.into()), false);
        }
        press(&mut window, Key::Enter, false);
        rest(&mut window);
        assert_eq!(window.state.page, Page::Queue);
        let elements = window.elements();
        let focused = elements.iter().find(|el| el.focused);
        let place = focused.and_then(|el| el.key.as_deref());
        assert_eq!(place, had.then_some("places/1"));
    }
}
