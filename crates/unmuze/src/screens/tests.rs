//! The pages as they are drawn, pressed and typed into.

use rune::{
    Color, Cx, El, ElementInfo, Env, Key, KeyEvent, Mods, PhysicalInput, Runtime, TextStyle,
};
use unmuze_link::protocol::{
    DateRange, Draft, Event, Filter, Grouping, Mode, Msg, Progress, Settings, Status,
};

mod library;
mod places;
mod says;

use super::fixtures;
use super::settings::Section;
use crate::app::{Page, State};
use crate::bridge::Bridge;
use crate::scenes;
use crate::widgets::line;

const SIZES: [(f32, f32); 3] = [(760.0, 560.0), (1120.0, 760.0), (1600.0, 1000.0)];

fn open(scene: &str, size: (f32, f32)) -> Runtime<State> {
    open_in(scene, size, true)
}

fn open_in(scene: &str, size: (f32, f32), dark: bool) -> Runtime<State> {
    let (_, fill) = scenes::ALL.iter().find(|(name, _)| *name == scene).unwrap();
    let mut runtime = crate::app().headless_runtime(size, Env::new(dark, 1.0));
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

/// How wide each of `words` is where it has all the room it wants.
pub(super) fn widths(font: TextStyle, words: Vec<String>) -> Vec<f32> {
    type Lines = (TextStyle, Vec<String>);
    fn view((font, words): &Lines, _: &mut Cx<Lines>) -> El {
        let lines = words.iter().map(|word| line(&**word, *font, Color::BLACK));
        rune::col().items_start().children(lines)
    }
    let many = words.len();
    let mut runtime = Runtime::new((font, words), view, (400.0, 800.0), Env::new(false, 1.0));
    runtime.frame(0.0);
    let elements = runtime.elements().into_iter();
    let texts = elements.filter(|element| element.text.is_some());
    let widths: Vec<f32> = texts.map(|text| text.rect[2]).collect();
    assert_eq!(widths.len(), many);
    widths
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
                    height >= 24.0 && width >= 24.0,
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
    let picks = by_key(&runtime, "all").unwrap().rect;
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
    let place = |key: &str| by_key(&runtime, key).unwrap().rect;
    assert_eq!(place("all"), picks, "the box for all stays");
    let [_, y, _, height] = place("choices");
    let (above, below) = (picks[1] + picks[3], place("start")[1]);
    assert!(
        y >= above && y + height <= below,
        "the choices are at {y}, {height} high"
    );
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
    assert!(texts.iter().any(|text| text == "to Downloads"), "{texts:?}");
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
    // Return in the field for the name does what the button does.
    for ready in [false, true] {
        let mut runtime = open("download-audio", (1120.0, 760.0));
        let mut draft = fixtures::draft_single(0, Mode::Audio);
        draft.can_start = ready;
        hear(&mut runtime, Event::Draft(draft));
        runtime.click("file-name");
        press(&mut runtime, Key::Enter);
        let start = ready.then_some(Msg::Start);
        assert_eq!(sent(&runtime), start.into_iter().collect::<Vec<_>>());
    }
}

/// A second press would ask for the same work again.
#[test]
fn a_button_does_not_answer_while_its_work_is_done() {
    let mut runtime = open("download-empty", (1120.0, 760.0));
    for checking in [false, true] {
        let mut tools = scenes::tools_missing();
        tools.checking = checking;
        hear(&mut runtime, Event::Tools(tools));
        let button = by_key(&runtime, "setup/install").unwrap();
        assert_eq!(button.disabled, checking);
    }
}

/// Return and Escape are pressed before a question is read.
#[test]
fn a_question_begins_at_the_answer_that_changes_nothing() {
    for key in [Key::Enter, Key::Escape] {
        let mut runtime = open("library-clear", (1120.0, 760.0));
        let no = by_key(&runtime, "ask/no").unwrap();
        assert!(no.focused);
        press(&mut runtime, key);
        assert!(runtime.state.ask.is_none());
        assert_eq!(sent(&runtime), []);
    }
}

/// The core cleans a name, and must not do so under the hands of who types it.
#[test]
fn a_name_that_was_cleaned_is_shown_when_the_field_is_left() {
    let mut runtime = open("download-audio", (1120.0, 760.0));
    runtime.click("file-name");
    write(&mut runtime, "?");
    let mut draft = fixtures::draft_single(0, Mode::Audio);
    draft.options.file_name = "cleaned".into();
    hear(&mut runtime, Event::Draft(draft));
    let text = |runtime: &Runtime<State>| runtime.state.pages.file_name.text().to_owned();
    assert!(text(&runtime).ends_with('?'), "{}", text(&runtime));
    press(&mut runtime, Key::Tab);
    settle(&mut runtime);
    assert_eq!(text(&runtime), "cleaned");
}

/// There is nothing to go back to otherwise.
#[test]
fn a_section_can_be_reset_where_it_was_changed() {
    for changed in [false, true] {
        let mut runtime = open("settings", (1120.0, 760.0));
        let mut view = scenes::settings();
        view.appearance_changed = changed;
        hear(&mut runtime, Event::Settings(view));
        runtime.click("settings/more");
        settle(&mut runtime);
        let texts = texts(&runtime);
        assert_eq!(texts.contains(&"Reset the appearance".into()), changed);
        assert!(texts.contains(&"Reset all settings".into()));
    }
}

#[test]
fn a_colour_is_taken_when_it_is_whole_and_the_field_says_when_it_is_none() {
    let mut runtime = open("settings", (1120.0, 760.0));
    runtime.click("accent");
    press(&mut runtime, Key::Command('a'));
    press(&mut runtime, Key::Backspace);
    let hint = "Write a colour as six digits, such as #2f7fc8.";
    // Three digits are a colour too.
    for (letter, wrong) in [
        ("#", true),
        ("1", true),
        ("2", true),
        ("3", false),
        ("4", true),
        ("5", true),
        ("6", false),
    ] {
        write(&mut runtime, letter);
        assert_eq!(texts(&runtime).contains(&hint.into()), wrong, "{letter}");
    }
    let now = |runtime: &Runtime<State>| {
        let settings = runtime.state.core.settings.as_ref().unwrap();
        settings.settings.appearance.accent.clone()
    };
    assert_eq!(now(&runtime), "#123456");
    for _ in 0..7 {
        press(&mut runtime, Key::Backspace);
    }
    assert!(
        !texts(&runtime).contains(&hint.into()),
        "nothing is not wrong"
    );
    assert_eq!(now(&runtime), "#112233", "the last that was whole");
}

/// What holds is shown as chosen, and a press on another one is what is sent.
#[test]
fn the_choices_of_the_settings_show_what_holds_and_send_what_is_pressed() {
    let open_at = |section, change: &dyn Fn(&mut Settings)| {
        let mut runtime = open("settings", (1120.0, 2400.0));
        *runtime.state.settings.section() = section;
        let mut view = scenes::settings();
        change(&mut view.settings);
        hear(&mut runtime, Event::Settings(view));
        settle(&mut runtime);
        runtime
    };
    let set = |runtime: &Runtime<State>| match &sent(runtime)[..] {
        [Msg::SetSettings(settings)] => settings.clone(),
        other => panic!("{other:?}"),
    };
    let on = |runtime: &Runtime<State>, key: &str| places::told(runtime, key).1;
    for now in 1..=3 {
        for to in (1..=3).filter(|to| *to != now) {
            let mut runtime = open_at(Section::Downloads, &|all| all.playlist_concurrency = now);
            for many in 1..=3 {
                let key = format!("concurrency/{}", many - 1);
                assert_eq!(on(&runtime, &key), many == now, "{many} of {now}");
            }
            runtime.click(&format!("concurrency/{}", to - 1));
            assert_eq!(set(&runtime).playlist_concurrency, to);
        }
    }
    // Another kind begins with its best quality.
    for (now, to, other) in [(Mode::Audio, Mode::Video, 1), (Mode::Video, Mode::Audio, 0)] {
        let mut runtime = open_at(Section::Downloads, &|all| all.default_format = now);
        assert!(!on(&runtime, &format!("mode/default/{other}")));
        assert!(on(&runtime, &format!("mode/default/{}", 1 - other)));
        runtime.click(&format!("mode/default/{other}"));
        let (view, set) = (scenes::settings(), set(&runtime));
        let best = match to {
            Mode::Audio => &view.audio_presets,
            Mode::Video => &view.video_presets,
        };
        assert_eq!(
            (set.default_format, set.default_quality),
            (to, best[0].value.clone())
        );
    }
    let mut runtime = open_at(Section::Appearance, &|all| {
        all.appearance.contrast = "medium".into();
    });
    let shown = [0, 1, 2].map(|at| on(&runtime, &format!("contrast/{at}")));
    assert_eq!(shown, [false, true, false]);
    runtime.click("contrast/2");
    assert_eq!(set(&runtime).appearance.contrast, "high");
}

/// Every step of a slider is seen at once. Saving each would write the file a hundred times.
#[test]
fn the_glass_is_saved_when_the_slider_is_let_go() {
    let mut runtime = open("settings", (1120.0, 2400.0));
    let glass = |runtime: &Runtime<State>| runtime.state.appearance().glass;
    let [x, y, width, height] = by_key(&runtime, "glass").unwrap().rect;
    let (before, y) = (glass(&runtime), y + height * 0.5);
    runtime.window_pointer_down(x + width * 0.3, y);
    for share in [0.4, 0.6, 0.8] {
        runtime.window_pointer_move(x + width * share, y);
        runtime.frame(1.0 / 60.0);
    }
    assert_ne!(glass(&runtime), before);
    assert_eq!(sent(&runtime), []);
    runtime.window_pointer_up(x + width * 0.8, y);
    runtime.frame(1.0 / 60.0);
    assert!(matches!(&sent(&runtime)[..], [Msg::SetSettings(_)]));
}

#[test]
fn the_size_ends_where_the_core_ends_it() {
    for (now, key, disabled) in [
        (80, "scale/less", true),
        (80, "scale/more", false),
        (150, "scale/less", false),
        (150, "scale/more", true),
    ] {
        let mut runtime = open("settings", (1600.0, 2400.0));
        let mut view = scenes::settings();
        view.settings.appearance.scale = now;
        hear(&mut runtime, Event::Settings(view));
        settle(&mut runtime);
        assert_eq!(
            by_key(&runtime, key).unwrap().disabled,
            disabled,
            "{now} {key}"
        );
    }
}

/// It is what tells that something is above.
#[test]
fn the_line_below_the_head_is_there_as_soon_as_something_is_above_it() {
    let mut runtime = open("library", (1120.0, 760.0));
    assert!(runtime.state.edge.get() < 0.5);
    runtime.wheel(600.0, 500.0, -12.0);
    settle(&mut runtime);
    assert!(runtime.state.edge.get() > 0.5);
}

#[test]
fn a_link_that_is_cleared_leaves_the_keyboard_in_its_field() {
    let mut runtime = open("download-typed", (1120.0, 760.0));
    runtime.click("clear");
    settle(&mut runtime);
    assert_eq!(sent(&runtime), [Msg::ClearDraft]);
    assert_eq!(runtime.state.pages.link.text(), "");
    assert!(by_key(&runtime, "link").unwrap().focused);
}

/// Its own cross does the same.
#[test]
fn one_download_alone_has_no_button_for_all() {
    let runtime = open("queue-one", (1120.0, 760.0));
    assert!(by_key(&runtime, "cancel-all").is_none());
    assert!(by_key(&open("queue", (1120.0, 760.0)), "cancel-all").is_some());
}

/// One press must not stop what took an hour to choose.
#[test]
fn all_downloads_are_only_stopped_after_a_yes() {
    for (answer, then) in [("ask/no", vec![]), ("ask/yes", vec![Msg::CancelAll])] {
        let mut runtime = open("queue", (1120.0, 760.0));
        if then.is_empty() {
            runtime.click("cancel-all");
        } else {
            press(&mut runtime, Key::Command('k'));
            settle(&mut runtime);
            write(&mut runtime, "cancel all");
            press(&mut runtime, Key::Enter);
        }
        settle(&mut runtime);
        assert_eq!(sent(&runtime), [], "before the answer");
        assert!(texts(&runtime).contains(&"Stop all 5 downloads?".into()));
        runtime.click(answer);
        assert_eq!(sent(&runtime), then);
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
        // The link goes there, and there it is asked what to save.
        let there = button.starts_with("again/");
        assert_eq!(
            runtime.state.page == Page::Download,
            there,
            "{scene}, {button}"
        );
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

/// Below the glass at the foot of a narrow window nobody sees where the keyboard is.
#[test]
fn tab_goes_round_a_narrow_page_and_is_always_seen() {
    for (scene, least) in [
        ("queue", 10),
        ("queue-finished", 6),
        ("library", 6),
        ("library-tiles", 6),
        ("library-filtered", 10),
        ("download-returning", 6),
        ("download-more", 8),
        ("playlist-more", 8),
    ] {
        let mut runtime = open(scene, (507.0, 560.0));
        let foot = by_key(&runtime, "act").or(by_key(&runtime, "places/0"));
        let foot = foot.unwrap().rect[1];
        let mut seen: Vec<String> = Vec::new();
        for _ in 0..80 {
            press(&mut runtime, Key::Tab);
            settle(&mut runtime);
            let elements = runtime.elements();
            let now = elements
                .into_iter()
                .find(|element| element.focused)
                .expect(scene);
            let key = now.key.unwrap_or_default();
            if seen.first() == Some(&key) {
                break;
            }
            assert!(
                !seen.contains(&key),
                "{scene}: {key} comes twice in {seen:?}"
            );
            let [_, y, _, height] = now.rect;
            let docked = key == "start" || key == "activity" || key.starts_with("places");
            assert!(
                docked || y >= 0.0 && y + height <= foot,
                "{scene}: {key} is from {y} to {}, the foot at {foot}",
                y + height
            );
            seen.push(key);
        }
        assert!(seen.len() > least && seen.len() < 80, "{scene}: {seen:?}");
    }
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
fn the_answer_fades_in_where_the_skeleton_stood() {
    let mut runtime = open("download-checking", (1120.0, 760.0));
    let place = |runtime: &Runtime<State>, key: &str| by_key(runtime, key).unwrap().rect;
    let before = ["link/field", "cover", "start"].map(|key| place(&runtime, key));
    let found = fixtures::draft_single(0, Mode::Video);
    told(&mut runtime, Event::Draft(found));
    let elements = runtime.elements().into_iter();
    let leaving = elements.filter(|element| element.exiting).count();
    assert!(leaving > 0, "the skeleton is gone at once");
    let first = place(&runtime, "presets");
    settle(&mut runtime);
    assert_eq!(place(&runtime, "presets"), first);
    let [link, cover, start] = ["link/field", "cover", "start"].map(|key| place(&runtime, key));
    assert_eq!([link, cover], before[..2], "they were there already");
    let end = |[x, y, width, _]: [f32; 4]| [x + width, y];
    assert_eq!(end(start), end(before[2]));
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
        if busy {
            scenes::look(&mut runtime.state, |look| {
                "reduced".clone_into(&mut look.motion);
            });
            runtime.invalidate();
            settle(&mut runtime);
            let moves = runtime.frame(1.0 / 60.0) || runtime.next_wake().is_some();
            assert!(!moves, "{scene} with less motion");
        }
    }
}
