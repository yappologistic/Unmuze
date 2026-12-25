//! The pages as they are drawn, pressed and typed into.
// Long file: every page is opened and pressed by the same few helpers.

use rune::{ElementInfo, Env, Key, KeyEvent, Mods, PhysicalInput, Runtime};
use unmuze_link::protocol::{
    DateRange, Draft, Event, Filter, Grouping, Mode, Msg, Progress, Status,
};

mod places;

use super::fixtures;
use crate::app::{Page, State};
use crate::bridge::Bridge;
use crate::scenes;

const SIZES: [(f32, f32); 3] = [(760.0, 560.0), (1120.0, 760.0), (1600.0, 1000.0)];

fn open(scene: &str, size: (f32, f32)) -> Runtime<State> {
    let fill = fixtures::get(scene).unwrap();
    let mut runtime = crate::app().headless_runtime(size, Env::new(true, 1.0));
    runtime.state.bridge = Some(Bridge::off());
    fill(&mut runtime.state);
    runtime.invalidate();
    settle(&mut runtime);
    runtime
}

/// Until nothing moves any more.
fn settle(runtime: &mut Runtime<State>) {
    for _ in 0..45 {
        runtime.frame(1.0 / 60.0);
    }
}

fn hear(runtime: &mut Runtime<State>, event: Event) {
    runtime.update(|state, _| scenes::put(state, event));
    runtime.frame(1.0 / 60.0);
}

fn press(runtime: &mut Runtime<State>, key: Key) {
    let mods = Mods {
        cmd: matches!(key, Key::Command(_)),
        ..Mods::default()
    };
    runtime.key(KeyEvent { key, mods });
    runtime.frame(1.0 / 60.0);
}

fn write(runtime: &mut Runtime<State>, text: &str) {
    for letter in text.chars() {
        press(runtime, Key::Text(letter.to_string()));
    }
}

fn hold_shift(runtime: &mut Runtime<State>, shift: bool) {
    runtime.physical_input(PhysicalInput::Modifiers(Mods {
        shift,
        ..Mods::default()
    }));
}

fn sent(runtime: &Runtime<State>) -> Vec<Msg> {
    runtime.state.bridge.as_ref().unwrap().sent()
}

fn texts(runtime: &Runtime<State>) -> Vec<String> {
    let elements = runtime.elements().into_iter();
    elements.filter_map(|element| element.text).collect()
}

fn by_key(runtime: &Runtime<State>, key: &str) -> Option<ElementInfo> {
    let mut elements = runtime.elements().into_iter();
    elements.find(|element| element.key.as_deref() == Some(key))
}

/// What each state has to say, whatever else is on the page.
const SAYS: &[(&str, &[&str])] = &[
    (
        "download-empty",
        &["Keep what you love", "Paste", "YouTube"],
    ),
    ("download-typed", &["YouTube link", "Check"]),
    (
        "download-unsupported",
        &[
            "This platform is not supported. Paste a public YouTube, SoundCloud, TikTok, Instagram, Twitter/X or Pinterest link.",
        ],
    ),
    ("download-checking", &["Looking the link up", "Cancel"]),
    (
        "download-failed",
        &["Check the connection and try again.", "Try again"],
    ),
    ("download-blocked", &["Try another link"]),
    (
        "download-audio",
        &[
            "Glass Harbour",
            "Mira Holt",
            "3:41",
            "Balanced",
            ".mp3",
            "Download MP3",
            "MP3 · Best",
            "to Downloads",
        ],
    ),
    (
        "download-video",
        &["More options", "On: subtitles", "Download MP4"],
    ),
    (
        "download-more",
        &["Split by chapters", "Save subtitles", "English"],
    ),
    (
        "download-returning",
        &["Lately saved", "See all", "Glass Harbour"],
    ),
    ("download-german", &["Aufnahmen aus dem Rundfunk"]),
    ("download-japanese", &["青木 遥と港町放送管弦楽団"]),
    ("download-video-arabic", &["أغنية البحر والمدينة القديمة"]),
    (
        "download-exact",
        &["720p", "1280x720 · MP4 · 30 fps · 2.1 Mbps"],
    ),
    ("download-audio-only", &["SoundCloud", "More options"]),
    (
        "download-no-folder",
        &["No folder yet", "Choose an output folder before saving."],
    ),
    ("download-sent", &["In the queue", "Show queue", "Paste"]),
    (
        "playlist",
        &[
            "Songs for a long train ride",
            "12 items · 2:41:09",
            "The items go into \u{201c}\u{2068}Songs for a long train ride\u{2069}\u{201d}.",
            "9 of 12 chosen",
            "Choose all",
            "A folder of its own",
            "Download 9 items",
        ],
    ),
    ("playlist-none", &["0 of 5 chosen", "Nothing selected"]),
    (
        "playlist-one",
        &["1 item", "Choose none", "Download 1 item"],
    ),
    ("playlist-5000", &["5000 of 5000 chosen"]),
    ("queue-empty", &["Nothing in the queue", "Add a link"]),
    (
        "queue",
        &[
            "5 of 10 done",
            "Cancel all",
            "Running",
            "Up next",
            "Finished",
            "Downloading",
            "64%",
            "2.4 MB/s",
            "0:12 left",
        ],
    ),
    ("queue-one", &["Downloading", "64%"]),
    ("queue-unmeasured", &["Looking the link up", "Up next"]),
    (
        "queue-finished",
        &["Finished", "Clear finished", "Open", "Saved"],
    ),
    (
        "queue-menu",
        &[
            "Copy path",
            "Copy link",
            "Remove from list",
            "Try again",
            "The connection was lost at 38 of 91 MB",
            "Check the connection, then try again. What is there already is used again.",
        ],
    ),
    ("library-empty", &["Nothing saved yet", "Add a link"]),
    (
        "library",
        &[
            "12 downloads",
            "2 files gone",
            "Open",
            "All 12",
            "Audio 8",
            "Video 4",
            "Format",
            "File is gone",
        ],
    ),
    ("library-one", &["1 download"]),
    ("library-groups", &["Today", "Yesterday"]),
    ("library-tiles", &["24 downloads", "Glass Harbour"]),
    ("library-tiles-groups", &["Today", "3"]),
    (
        "library-filtered",
        &[
            "5 of 24 downloads",
            "harbour",
            "Audio 5",
            "Video 3",
            "YouTube",
            "Past week",
            "Reset all",
        ],
    ),
    (
        "library-filters",
        &["Source", "Playlists", "Any time", "Group by"],
    ),
    ("library-picked", &["12 downloads"]),
    (
        "library-no-match",
        &["No match", "Reset filters", "0 of 12 downloads"],
    ),
    ("download-compact", &["Glass Harbour", "Balanced"]),
    ("playlist-compact", &["9 of 12 chosen"]),
    ("queue-compact", &["Running", "Up next"]),
    ("library-compact", &["Today", "3"]),
    ("library-clear", &["Clear the library?", "Clear", "Cancel"]),
];

#[test]
fn every_state_says_what_it_is() {
    for (scene, _) in fixtures::SCENES {
        let (_, words) = SAYS
            .iter()
            .find(|(name, _)| name == scene)
            .unwrap_or_else(|| panic!("nothing is known of {scene}"));
        let texts = texts(&open(scene, (1120.0, 2400.0)));
        for word in *words {
            assert!(
                texts.iter().any(|text| text == word),
                "{scene}: no {word:?} in {texts:?}"
            );
        }
    }
}

#[test]
fn everything_that_answers_has_a_name_and_a_place_in_the_window() {
    for (scene, _) in fixtures::SCENES {
        for size in SIZES {
            let elements = open(scene, size).elements();
            for element in elements {
                if !element.focusable || element.disabled || element.exiting {
                    continue;
                }
                let [x, _, width, height] = element.rect;
                let key = element.key.unwrap_or(element.path);
                let name = element.accessible_name.unwrap_or_default();
                assert!(
                    !name.trim().is_empty(),
                    "{scene} at {size:?}: {key} has no name"
                );
                assert!(
                    x >= -0.5 && x + width <= size.0 + 0.5,
                    "{scene} at {size:?}: {key} ends outside, {:?}",
                    element.rect
                );
                assert!(
                    height >= 19.0 && width >= 24.0,
                    "{scene} at {size:?}: {key} is squeezed, {:?}",
                    element.rect
                );
            }
        }
    }
}

#[test]
fn a_step_of_a_download_moves_its_row_and_builds_nothing() {
    let mut runtime = open("queue", (1120.0, 900.0));
    let places = |runtime: &Runtime<State>| -> Vec<(String, [f32; 4])> {
        let elements = runtime.elements().into_iter();
        elements
            .filter(|element| element.text.is_some())
            .map(|element| (element.path, element.rect))
            .collect()
    };
    let (commits, before) = (runtime.stats.commits, places(&runtime));
    for step in 1..=10 {
        let event = Event::Progress(Progress {
            id: "d0".into(),
            status: Status::Downloading,
            message: "Downloading".into(),
            fraction: 0.64 + f64::from(step) / 100.0,
            speed: format!("{step}00.1 MB/s"),
            eta: "1:02:09 left".into(),
            total: 0.5,
        });
        let changed = runtime.update_if(|state, _| {
            let changed = state.pages.on_event(&event);
            state.core.apply(event);
            changed
        });
        assert!(!changed);
        runtime.frame(0.1);
    }
    assert_eq!(runtime.stats.commits, commits, "the page was built again");
    assert_eq!(places(&runtime), before, "something moved");
    let run = runtime.state.pages.runs.get("d0").unwrap();
    let facts = [&run.percent, &run.speed, &run.left].map(|text| text.get().to_string());
    assert_eq!(facts, ["74%", "1000.1 MB/s", "1:02:09 left"]);
}

#[test]
fn a_new_phase_changes_the_words_of_its_row() {
    let mut runtime = open("queue-one", (1120.0, 760.0));
    let event = Event::Progress(Progress {
        id: "d0".into(),
        status: Status::Converting,
        message: "Writing the MP3".into(),
        fraction: 1.0,
        speed: String::new(),
        eta: String::new(),
        total: 1.0,
    });
    runtime.update(|state, _| {
        assert!(state.pages.on_event(&event));
        state.core.apply(event);
    });
    settle(&mut runtime);
    // The line at the foot of the window counts all downloads together, and goes on doing so.
    let [_, _, _, height] = runtime.state.look().page();
    let mut elements = runtime.elements();
    elements.retain(|element| element.rect[1] < 44.0 + height);
    let texts: Vec<_> = elements.into_iter().filter_map(|el| el.text).collect();
    assert!(
        texts.iter().any(|text| text == "Writing the MP3"),
        "{texts:?}"
    );
    // No number is known in this phase, so none is shown.
    assert!(!texts.iter().any(|text| text.contains('%')), "{texts:?}");
}

#[test]
fn five_thousand_items_build_only_what_is_seen() {
    let mut runtime = open("playlist-5000", (1120.0, 760.0));
    let built = runtime.elements().len();
    assert!(built < 1500, "{built} elements");
    let rebuilds = runtime.stats.rebuilds;
    for _ in 0..400 {
        runtime.wheel(800.0, 500.0, -2000.0);
        runtime.frame(1.0 / 60.0);
    }
    settle(&mut runtime);
    assert_eq!(runtime.stats.rebuilds, rebuilds, "scrolling built the page");
    assert!(
        by_key(&runtime, "entry/5000").is_some(),
        "the end is reached"
    );
    let [_, y, _, _] = by_key(&runtime, "all").unwrap().rect;
    assert!((44.0..84.0).contains(&y), "the box for all is gone: {y}");
    let [_, y, _, height] = by_key(&runtime, "choices").unwrap().rect;
    let bar = by_key(&runtime, "start").unwrap().rect[1];
    assert!(y >= 20.0 && y + height <= bar, "the choices are at {y}");
}

#[test]
fn the_down_key_goes_on_where_nothing_was_built_yet() {
    let mut runtime = open("playlist-5000", (1120.0, 760.0));
    runtime.update(|_, tx| tx.focus("entry/1", true));
    runtime.frame(1.0 / 60.0);
    for _ in 0..120 {
        press(&mut runtime, Key::Down);
        runtime.frame(1.0 / 60.0);
    }
    settle(&mut runtime);
    let now = by_key(&runtime, "entry/121").unwrap();
    assert!(now.focused);
    assert!((60.0..680.0).contains(&now.rect[1]), "{:?}", now.rect);
}

#[test]
fn a_press_chooses_one_and_shift_a_range() {
    let mut runtime = open("playlist", (1120.0, 1400.0));
    runtime.click("entry/2");
    hold_shift(&mut runtime, true);
    runtime.click("entry/6");
    hold_shift(&mut runtime, false);
    runtime.click("all");
    // Nothing answers here, so the second row still counts as chosen.
    let range = Msg::SelectRange {
        from: 2,
        to: 6,
        on: true,
    };
    let one = Msg::SelectEntry {
        index: 2,
        on: false,
    };
    assert_eq!(sent(&runtime), [one, range, Msg::SelectAll { on: true }]);
}

#[test]
fn the_keyboard_chooses_too() {
    let mut runtime = open("playlist", (1120.0, 1400.0));
    runtime.update(|_, tx| tx.focus("entry/4", true));
    runtime.frame(1.0 / 60.0);
    press(&mut runtime, Key::Text(" ".into()));
    press(&mut runtime, Key::Down);
    press(&mut runtime, Key::Enter);
    press(&mut runtime, Key::Command('a'));
    assert_eq!(
        sent(&runtime),
        [
            Msg::SelectEntry { index: 4, on: true },
            Msg::SelectEntry {
                index: 5,
                on: false
            },
            Msg::SelectAll { on: true },
        ]
    );
}

#[test]
fn a_late_answer_leaves_the_typed_link_alone() {
    let mut runtime = open("download-empty", (1120.0, 760.0));
    runtime.click("link");
    write(&mut runtime, "http");
    let answer = |url: &str| {
        Event::Draft(Draft {
            url: url.into(),
            ..fixtures::draft_empty()
        })
    };
    for late in ["h", "ht", "htt"] {
        hear(&mut runtime, answer(late));
        assert_eq!(runtime.state.pages.link.text(), "http");
    }
    write(&mut runtime, "s");
    hear(&mut runtime, answer("http"));
    assert_eq!(runtime.state.pages.link.text(), "https");
    let url = "https".into();
    assert_eq!(sent(&runtime).last(), Some(&Msg::SetUrl { url }));
}

#[test]
fn start_makes_room_for_the_next_link_and_says_where_the_last_one_went() {
    let mut runtime = open("download-audio", (1120.0, 760.0));
    runtime.click("start");
    assert_eq!(sent(&runtime), [Msg::Start]);
    hear(&mut runtime, Event::Draft(fixtures::draft_empty()));
    settle(&mut runtime);
    let texts = texts(&runtime);
    assert!(texts.iter().any(|text| text == "In the queue"), "{texts:?}");
    assert_eq!(runtime.state.pages.link.text(), "");
}

#[test]
fn a_playlist_without_a_folder_of_its_own_says_where_its_items_go() {
    let mut runtime = open("playlist", (1120.0, 1400.0));
    let mut draft = fixtures::draft_playlist(12, 4);
    draft.options.playlist_folder = false;
    hear(&mut runtime, Event::Draft(draft));
    let texts = texts(&runtime);
    let says = |start: &str| texts.iter().any(|text| text.starts_with(start));
    assert!(says("The items go straight into"), "{texts:?}");
    assert!(!says("The items go into"), "{texts:?}");
}

/// State goes from one child to the next where a row gains or loses one without a key.
#[test]
fn a_download_keeps_its_parts_apart_through_every_step() {
    let steps = [
        Status::Waiting,
        Status::Checking,
        Status::Downloading,
        Status::Converting,
        Status::Completed,
        Status::Failed,
        Status::Cancelled,
        Status::Waiting,
    ];
    for size in SIZES {
        let mut runtime = open("queue", size);
        runtime.enable_key_warnings();
        // Two of them, so that a card becomes a row and a row a card.
        for (at, step) in steps.iter().enumerate() {
            for other in [*step, steps[(at + 3) % steps.len()]] {
                hear(&mut runtime, Event::Queue(fixtures::queue(&[other, *step])));
                settle(&mut runtime);
            }
        }
        let heard: Vec<_> = runtime.key_warnings().unwrap_or_default().to_vec();
        assert!(heard.is_empty(), "{heard:#?}");
    }
}

#[test]
fn what_cannot_start_does_not_start() {
    for scene in ["playlist-none", "download-no-folder"] {
        let mut runtime = open(scene, (1120.0, 760.0));
        assert!(by_key(&runtime, "start").unwrap().disabled, "{scene}");
        assert!(
            runtime.try_click("start").is_err() || sent(&runtime).is_empty(),
            "{scene}"
        );
    }
}

#[test]
fn a_button_names_the_download_it_belongs_to() {
    for (scene, button, msg) in [
        ("queue", "cancel/d0", Msg::Cancel { id: "d0".into() }),
        ("queue", "remove/d3", Msg::Remove { id: "d3".into() }),
        ("queue", "open/d5", Msg::OpenFile { id: "d5".into() }),
        ("queue", "folder/d7", Msg::OpenFolder { id: "d7".into() }),
        ("queue", "retry/d6", Msg::Retry { id: "d6".into() }),
        ("queue", "cancel-all", Msg::CancelAll),
        ("queue", "clear-finished", Msg::ClearFinished),
        ("queue-menu", "more/d0/0", Msg::OpenFile { id: "d0".into() }),
        ("queue-menu", "more/d0/2", Msg::CopyPath { id: "d0".into() }),
        (
            "queue-menu",
            "more/d0/3",
            Msg::CopySource { id: "d0".into() },
        ),
        ("queue-menu", "more/d0/4", Msg::Remove { id: "d0".into() }),
        ("library", "open/r1", Msg::OpenFile { id: "r1".into() }),
        ("library", "folder/r2", Msg::OpenFolder { id: "r2".into() }),
        ("library", "again/r5", Msg::UseRecord { id: "r5".into() }),
        (
            "library-tiles",
            "open/r1",
            Msg::OpenFile { id: "r1".into() },
        ),
    ] {
        let mut runtime = open(scene, (1120.0, 1600.0));
        runtime.click(button);
        assert_eq!(sent(&runtime), [msg], "{scene}, {button}");
        assert_eq!(runtime.state.menu, None, "{scene}, {button}");
    }
}

#[test]
fn return_and_a_double_click_open_the_file_of_a_row_and_buttons_keep_their_own() {
    let open_file = |id: &str| Msg::OpenFile { id: id.into() };
    for (scene, row, id) in [
        ("queue", "download/d5", "d5"),
        ("library", "record/r1", "r1"),
        ("library-tiles", "record/r1", "r1"),
    ] {
        let mut runtime = open(scene, (1120.0, 1600.0));
        runtime.update(|_, tx| tx.focus(row, true));
        runtime.frame(1.0 / 60.0);
        press(&mut runtime, Key::Enter);
        assert_eq!(sent(&runtime), [open_file(id)], "{scene}");

        let button = format!("folder/{id}");
        runtime.update(move |_, tx| tx.focus(button, true));
        runtime.frame(1.0 / 60.0);
        press(&mut runtime, Key::Enter);
        let folder = Msg::OpenFolder { id: id.into() };
        assert_eq!(sent(&runtime), [open_file(id), folder], "{scene}");

        let mut runtime = open(scene, (1120.0, 1600.0));
        let [x, y, ..] = by_key(&runtime, row).unwrap().rect;
        for _ in 0..2 {
            runtime.pointer_down(x + 5.0, y + 5.0);
            runtime.pointer_up(x + 5.0, y + 5.0);
            runtime.frame(1.0 / 60.0);
        }
        assert_eq!(sent(&runtime), [open_file(id)], "{scene}");
    }
}

#[test]
fn tab_brings_what_is_under_the_bar_at_the_foot_into_view() {
    for scene in [
        "download-audio",
        "download-video",
        "playlist",
        "playlist-one",
    ] {
        let mut runtime = open(scene, (1120.0, 760.0));
        runtime.update(|_, tx| tx.focus("clear", true));
        let mut seen = 0;
        for _ in 0..24 {
            press(&mut runtime, Key::Tab);
            settle(&mut runtime);
            let elements = runtime.elements();
            let Some(now) = elements.into_iter().find(|element| element.focused) else {
                continue;
            };
            let key = now.key.unwrap_or_default();
            if key == "start" || key.starts_with("places") || key == "clear" {
                continue;
            }
            seen += 1;
            let [_, y, _, height] = now.rect;
            let bar = by_key(&runtime, "start").unwrap().rect[1];
            assert!(
                y >= 0.0 && y + height <= bar,
                "{scene}: {key} is from {y} to {} and the bar begins at {bar}",
                y + height
            );
        }
        assert!(seen > 3, "{scene}: {seen}");
    }
}

#[test]
fn a_filter_keeps_the_text_in_the_field() {
    let mut runtime = open("library", (1120.0, 900.0));
    runtime.click("search");
    write(&mut runtime, "sea");
    runtime.click("kind/2");
    let wanted = Msg::SetFilter(Filter {
        query: "sea".into(),
        mode: Some(Mode::Video),
        ..Filter::default()
    });
    assert_eq!(sent(&runtime).last(), Some(&wanted));
}

#[test]
fn reset_empties_the_search_and_every_filter() {
    let mut runtime = open("library-no-match", (1120.0, 900.0));
    assert_eq!(runtime.state.pages.search.text(), "tuba concerto");
    runtime.click("reset-all");
    assert_eq!(runtime.state.pages.search.text(), "");
    assert_eq!(sent(&runtime), [Msg::SetFilter(Filter::default())]);
}

#[test]
fn what_came_from_playlists_can_be_shown_alone_where_there_is_any() {
    let mut runtime = open("library", (1120.0, 900.0));
    runtime.click("filter");
    settle(&mut runtime);
    runtime.click("saves/1");
    assert!(
        by_key(&runtime, "saves/1").is_some(),
        "it stays open for the next"
    );
    let only = Filter {
        playlist: Some(true),
        ..Filter::default()
    };
    assert_eq!(sent(&runtime), [Msg::SetFilter(only.clone())]);

    let mut library = fixtures::library(12, Grouping::None);
    library.filter = only;
    library.shown = 7;
    hear(&mut runtime, Event::Library(library.clone()));
    press(&mut runtime, Key::Escape);
    settle(&mut runtime);
    runtime.click("active/saves");
    assert_eq!(sent(&runtime)[1..], [Msg::SetFilter(Filter::default())]);

    library.filter = Filter::default();
    library.from_playlists = 0;
    hear(&mut runtime, Event::Library(library));
    runtime.click("filter");
    settle(&mut runtime);
    assert!(by_key(&runtime, "dates").is_some());
    assert!(
        by_key(&runtime, "saves").is_none(),
        "nothing to choose from"
    );
}

#[test]
fn a_chip_takes_its_own_filter_away_and_leaves_the_others() {
    for size in SIZES {
        let mut runtime = open("library-filtered", size);
        runtime.click("active/platform");
        let week = Filter {
            query: "harbour".into(),
            mode: Some(Mode::Audio),
            dates: DateRange::Week,
            ..Filter::default()
        };
        assert_eq!(sent(&runtime), [Msg::SetFilter(week)], "{size:?}");
        runtime.click("reset-all");
        let none = Msg::SetFilter(Filter::default());
        assert_eq!(sent(&runtime)[1..], [none], "{size:?}");
        assert_eq!(runtime.state.pages.search.text(), "");
    }
}

#[test]
fn what_has_no_room_beside_the_other_facts_is_left_out() {
    let mut runtime = open("library", (760.0, 560.0));
    let more = by_key(&runtime, "more/r1").unwrap().rect;
    let long = fixtures::library(2, Grouping::None).groups[0].records[1].clone();
    let line = |runtime: &Runtime<State>| -> Vec<ElementInfo> {
        let elements = runtime.elements();
        let creator = |el: &&ElementInfo| el.text.as_deref() == Some(&*long.creator);
        let top = elements.iter().find(creator).unwrap().rect[1];
        elements
            .into_iter()
            .filter(|el| el.text.is_some() && (el.rect[1] - top).abs() < 1.0)
            .collect()
    };
    let seen = line(&runtime);
    assert!(seen.len() > 1, "{seen:?}");
    for fact in &seen {
        let [x, _, width, _] = fact.rect;
        assert!(x + width <= more[0], "{:?}", fact.text);
        assert!(width > 20.0, "{:?} is {width} wide", fact.text);
    }
    let playlist = |facts: &[ElementInfo]| {
        let words = facts.iter().filter_map(|fact| fact.text.as_deref());
        words
            .into_iter()
            .any(|text| text == "Songs for a long train ride")
    };
    assert!(!playlist(&seen));
    runtime = open("library", (1120.0, 760.0));
    assert!(playlist(&line(&runtime)));
}

fn focused(runtime: &Runtime<State>) -> String {
    let mut elements = runtime.elements().into_iter();
    let focused = elements.find(|element| element.focused);
    focused.and_then(|element| element.key).unwrap_or_default()
}

#[test]
fn arrows_pick_a_record_in_a_list_and_in_tiles() {
    for (scene, keys, end) in [
        ("library", [Key::Down, Key::Down, Key::Up], "record/r1"),
        ("library", [Key::End, Key::Up, Key::Up], "record/r9"),
        (
            "library-tiles",
            [Key::Down, Key::Right, Key::Up],
            "record/r1",
        ),
        (
            "library-tiles",
            [Key::End, Key::Left, Key::Up],
            "record/r19",
        ),
    ] {
        let mut runtime = open(scene, (1120.0, 760.0));
        runtime.update(|_, tx| tx.focus("record/r0", true));
        runtime.frame(1.0 / 60.0);
        for key in keys {
            press(&mut runtime, key);
            settle(&mut runtime);
        }
        assert_eq!(focused(&runtime), end, "{scene}");
        let id = end.strip_prefix("record/").unwrap();
        assert!(runtime.state.pages.picked.is(id));
        let [_, y, _, height] = by_key(&runtime, end).unwrap().rect;
        assert!(y >= 80.0 && y + height <= 760.0, "{scene}: {end} at {y}");
    }
}

/// Every width has another number of tiles in a row, and every count another last row. The keys are
/// followed by arithmetic alone, without the lines that the page is made of.
#[test]
fn the_focus_goes_with_the_arrows_in_every_width_and_count() {
    for width in [507.0, 900.0, 1600.0] {
        for count in [1, 3, 7, 61] {
            for tiles in [false, true] {
                let size = (width, 700.0);
                let mut runtime = open("library", size);
                runtime.state.pages.tiles = tiles;
                hear(
                    &mut runtime,
                    Event::Library(fixtures::library(count, Grouping::None)),
                );
                settle(&mut runtime);
                // How many begin at the height of the first.
                let top = by_key(&runtime, "record/r0").unwrap().rect[1];
                let across = (0..count)
                    .map_while(|at| by_key(&runtime, &format!("record/r{at}")))
                    .take_while(|record| (record.rect[1] - top).abs() < 1.0)
                    .count();
                assert!(tiles || across == 1);
                runtime.update(|_, tx| tx.focus("record/r0", true));
                runtime.frame(1.0 / 60.0);
                let mut now = 0;
                for key in [
                    Key::End,
                    Key::Left,
                    Key::Up,
                    Key::Home,
                    Key::Right,
                    Key::Down,
                    Key::Down,
                    Key::Left,
                    Key::End,
                    Key::Down,
                    Key::Up,
                    Key::Right,
                ] {
                    let last = count - 1;
                    now = match key {
                        Key::End => last,
                        Key::Home => 0,
                        Key::Left => now.max(1) - 1,
                        Key::Right => (now + 1).min(last),
                        Key::Up if now >= across => now - across,
                        Key::Down if now / across < last / across => (now + across).min(last),
                        _ => now,
                    };
                    press(&mut runtime, key.clone());
                    for _ in 0..4 {
                        runtime.frame(1.0 / 60.0);
                    }
                    let at = format!("{key:?}, {count} at {width}, tiles {tiles}");
                    assert_eq!(focused(&runtime), format!("record/r{now}"), "{at}");
                    let [_, y, _, height] = by_key(&runtime, &focused(&runtime)).unwrap().rect;
                    assert!(y >= 0.0 && y + height <= size.1, "{at}: it is at {y}");
                }
            }
        }
    }
}

#[test]
fn tab_stops_at_one_record_and_then_at_its_buttons() {
    let mut runtime = open("library", (1120.0, 760.0));
    runtime.click("record/r2");
    let mut stops = Vec::new();
    for _ in 0..5 {
        press(&mut runtime, Key::Tab);
        stops.push(focused(&runtime));
    }
    assert_eq!(stops[..3], ["open/r2", "folder/r2", "more/r2"]);
    assert!(
        stops.iter().all(|stop| !stop.starts_with("record/")),
        "{stops:?}"
    );
}

#[test]
fn delete_asks_before_a_record_leaves_the_list() {
    let mut runtime = open("library", (1120.0, 760.0));
    runtime.update(|_, tx| tx.focus("record/r1", true));
    runtime.frame(1.0 / 60.0);
    press(&mut runtime, Key::Delete);
    settle(&mut runtime);
    assert_eq!(sent(&runtime), []);
    runtime.click("ask/yes");
    assert_eq!(sent(&runtime), [Msg::RemoveRecord { id: "r1".into() }]);
}

#[test]
fn more_options_stay_open_for_the_next_link() {
    let mut runtime = open("download-video", (1120.0, 900.0));
    assert!(by_key(&runtime, "subtitles").is_none());
    runtime.click("further");
    settle(&mut runtime);
    assert!(by_key(&runtime, "subtitles").is_some());
    hear(&mut runtime, Event::Draft(fixtures::draft_empty()));
    let next = fixtures::draft_single(0, Mode::Video);
    hear(&mut runtime, Event::Draft(next));
    settle(&mut runtime);
    assert!(by_key(&runtime, "subtitles").is_some());
}

#[test]
fn what_matters_is_seen_without_scrolling() {
    for scene in ["download-audio", "download-video", "download-german"] {
        let runtime = open(scene, (1120.0, 760.0));
        let bar = by_key(&runtime, "start").unwrap().rect[1];
        for key in ["mode", "presets", "file-name", "folder", "further"] {
            let [_, y, _, height] = by_key(&runtime, key).unwrap().rect;
            assert!(y + height <= bar, "{scene}: {key} is under the bar");
        }
    }
}

#[test]
fn the_newest_files_open_from_the_page_for_the_next_link() {
    let mut runtime = open("download-returning", (1120.0, 900.0));
    runtime.click("lately/r1");
    assert_eq!(sent(&runtime), [Msg::OpenFile { id: "r1".into() }]);
    runtime.click("to-library");
    assert_eq!(runtime.state.page, Page::Library);
}

/// Takes in what the core says, the way the window does it.
fn told(runtime: &mut Runtime<State>, event: Event) {
    runtime.update(|state, tx| {
        state.apply(event, tx);
    });
    runtime.frame(1.0 / 60.0);
    runtime.frame(1.0 / 60.0);
}

#[test]
fn a_record_that_leaves_lets_the_others_glide_up() {
    let mut runtime = open("library", (1120.0, 760.0));
    let place = |runtime: &Runtime<State>| by_key(runtime, "record/r3").unwrap().rect[1];
    let before = place(&runtime);
    let mut fewer = fixtures::library(12, Grouping::None);
    fewer.groups[0].records.remove(1);
    fewer.total -= 1;
    fewer.shown -= 1;
    told(&mut runtime, Event::Library(fewer));
    let mut way = Vec::new();
    for _ in 0..45 {
        way.push(place(&runtime));
        runtime.frame(1.0 / 60.0);
    }
    let after = place(&runtime);
    assert!(after < before - 50.0, "{before}, {after}");
    let between = |at: &f32| *at < before - 1.0 && *at > after + 1.0;
    assert!(way.iter().any(between), "it jumped: {way:?}");
}

#[test]
fn the_answer_fades_in_where_the_skeleton_stood() {
    let mut runtime = open("download-checking", (1120.0, 760.0));
    let found = fixtures::draft_single(0, Mode::Audio);
    told(&mut runtime, Event::Draft(found));
    let elements = runtime.elements().into_iter();
    let leaving = elements.filter(|element| element.exiting).count();
    assert!(leaving > 0, "the skeleton is gone at once");
    let first = by_key(&runtime, "presets").unwrap().rect;
    settle(&mut runtime);
    assert_eq!(by_key(&runtime, "presets").unwrap().rect, first);
}

#[test]
fn nothing_moves_while_nothing_happens() {
    for (scene, _) in fixtures::SCENES {
        let mut runtime = open(scene, (1120.0, 760.0));
        settle(&mut runtime);
        // A bar that shows how far it is stands still between two steps.
        let unknown = |status| matches!(status, Status::Checking | Status::Converting);
        let mut items = runtime.state.core.queue.items.iter();
        let busy = items.any(|item| unknown(item.status)) || *scene == "download-checking";
        let moves = runtime.frame(1.0 / 60.0) || runtime.next_wake().is_some();
        assert_eq!(moves, busy, "{scene}");
    }
}

#[test]
fn the_library_is_only_cleared_after_a_yes() {
    for (answer, then) in [("ask/no", vec![]), ("ask/yes", vec![Msg::ClearLibrary])] {
        let mut runtime = open("library-clear", (1120.0, 900.0));
        runtime.click(answer);
        assert_eq!(sent(&runtime), then);
    }
}
