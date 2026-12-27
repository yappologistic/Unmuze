//! The whole window without a display: every scene is drawn, and what a person does is done to it.

mod any;
mod frame;
mod palette;
mod settings;

use rune::render::cpu_boot::Scene;
use rune::{A11yAuditRule, Env, Key, KeyEvent, Mods, Runtime};
use unmuze_link::protocol::{
    Event, Grouping, Msg, Notice, NoticeAction, Problem, Queue, Settings, SettingsPart, Status,
};

use crate::app::{Ask, Dead, Page, State};
use crate::bridge::IN_USE;
use crate::scenes;
use crate::screens::fixtures;
use crate::screens::settings::Section;

/// Wide, the smallest window there is, and that one with everything 150 percent large.
const SIZES: [(f32, f32); 3] = [(1120.0, 760.0), (760.0, 560.0), (507.0, 373.0)];
const FRAME: f64 = 1.0 / 60.0;

fn window(size: (f32, f32), dark: bool, scene: fn(&mut State)) -> Runtime<State> {
    let mut window = crate::app().headless_runtime(size, Env::new(dark, 1.0));
    window.update(|state, _| scene(state));
    window.frame(FRAME);
    window
}

fn settings(state: &mut State) {
    scenes::page(state, Page::Settings);
}

fn tools(state: &mut State) {
    scenes::section(state, Section::Tools);
}

/// Draws until nothing moves. Fails when it never comes to rest.
fn rest(window: &mut Runtime<State>) {
    assert!(
        (0..600).any(|_| !window.frame(FRAME)),
        "it never comes to rest"
    );
}

fn sent(window: &Runtime<State>) -> Vec<Msg> {
    window.state.bridge.as_ref().unwrap().sent()
}

fn press(window: &mut Runtime<State>, key: Key, cmd: bool) {
    window.key(KeyEvent {
        key,
        mods: Mods {
            cmd,
            ..Mods::default()
        },
    });
    window.frame(FRAME);
}

/// Presses the line at `nth` of the menu with the ways back.
fn reset(window: &mut Runtime<State>, nth: usize) {
    window.click("settings/more");
    rest(window);
    window.click(format!("settings/more/{nth}").as_str());
}

#[test]
fn every_scene_is_drawn_and_can_be_read_out() {
    let mut wrong = std::collections::BTreeSet::new();
    for (name, scene) in scenes::ALL.iter().copied() {
        for size in SIZES {
            for dark in [false, true] {
                let mut window = window(size, dark, scene);
                rest_or_spin(&mut window);
                let at = format!("{name} {size:?} dark {dark}");
                let texts = window
                    .elements()
                    .iter()
                    .filter(|el| el.text.as_ref().is_some_and(|text| !text.is_empty()))
                    .filter(|el| el.rect[1] < size.1 && el.rect[1] + el.rect[3] > 0.0)
                    .count();
                assert!(texts >= 8, "{at}: only {texts} words on screen");
                // The places, what says how far the downloads are, and one thing of the page.
                let (_, glass) = window.state.glass.held();
                assert!(glass <= 3, "{at}: {glass} pieces of glass");
                for issue in window.a11y_audit() {
                    // Two downloads can have one title.
                    if issue.rule == A11yAuditRule::DuplicateSiblingName {
                        continue;
                    }
                    let key = issue.key.unwrap_or_default();
                    wrong.insert(format!("{name} {key}: {}", issue.detail));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Some scenes have a ring that turns for as long as they last.
fn rest_or_spin(window: &mut Runtime<State>) {
    for _ in 0..90 {
        window.frame(FRAME);
    }
}

#[test]
fn nothing_is_wider_than_the_window() {
    for (name, scene) in scenes::ALL.iter().copied() {
        for size in SIZES {
            let mut window = window(size, false, scene);
            rest_or_spin(&mut window);
            for el in window.elements() {
                let [x, _, width, _] = el.rect;
                if el.text.is_none() || el.exiting || width == 0.0 {
                    continue;
                }
                assert!(
                    x >= -0.5 && x + width <= size.0 + 0.5,
                    "{name} {size:?}: {:?} at {x}, {width} wide",
                    el.text
                );
            }
        }
    }
}

#[test]
fn a_window_that_nobody_touches_rests() {
    for page in Page::ALL {
        let mut window = window(SIZES[0], false, settings);
        window.update(|state, _| state.go(page));
        rest(&mut window);
        assert_eq!(window.next_wake(), None, "{}", page.name());
        assert!(!window.frame(1.0), "{}", page.name());
    }
}

#[test]
fn a_message_leaves_by_itself_and_then_the_window_rests() {
    let mut window = window(SIZES[0], false, settings);
    window.update(|state, tx| state.say("Saved.", tx));
    rest(&mut window);
    assert!(window.state.notice_shown);
    assert!(window.next_wake().is_some());
    for _ in 0..100 {
        window.frame(0.1);
    }
    assert!(!window.state.notice_shown);
    rest(&mut window);
    assert_eq!(window.next_wake(), None);
}

#[test]
fn the_keyboard_goes_to_every_page() {
    let mut window = window(SIZES[0], false, |state| {
        settings(state);
        scenes::put(state, Event::Library(fixtures::library(3, Grouping::None)));
    });
    for (digit, page) in ('1'..='5').zip(Page::ALL) {
        press(&mut window, Key::Command(digit), true);
        assert_eq!(window.state.page, page);
    }
    for (letter, page, key) in [
        ('f', Page::Library, crate::screens::library::SEARCH),
        ('l', Page::Download, crate::screens::download::LINK),
    ] {
        press(&mut window, Key::Command(letter), true);
        rest(&mut window);
        assert_eq!(window.state.page, page);
        let elements = window.elements();
        let focused = elements.iter().find(|el| el.focused).unwrap();
        assert_eq!(focused.key.as_deref(), Some(key));
    }
}

#[test]
fn a_link_is_looked_up_wherever_it_is_pasted() {
    let mut window = window(SIZES[0], false, settings);
    let link = "https://youtu.be/aqz-KE-bpKQ";
    window.paste(format!("Look: {link}\n"));
    window.frame(FRAME);
    assert_eq!(window.state.page, Page::Download);
    let url = Msg::SetUrl {
        url: link.to_owned(),
    };
    assert_eq!(sent(&window), [url, Msg::Inspect]);
    assert!(
        window
            .elements()
            .iter()
            .any(|el| el.text.as_deref() == Some(link)),
        "the field shows it"
    );
}

/// After a link that did not work the keyboard is still in the field.
#[test]
fn a_second_link_takes_the_place_of_the_first() {
    let mut window = window(SIZES[0], false, settings);
    press(&mut window, Key::Command('l'), true);
    rest(&mut window);
    let links = ["https://youtu.be/one", "https://youtu.be/two"];
    for link in links {
        window.paste(link);
        window.frame(FRAME);
        assert_eq!(window.state.pages.link.text(), link);
    }
    let asked = links.map(|url| [Msg::SetUrl { url: url.into() }, Msg::Inspect]);
    assert_eq!(sent(&window), asked.concat());
}

#[test]
fn a_pasted_link_waits_when_the_settings_say_so() {
    let mut window = window(SIZES[0], false, |state| {
        let mut view = scenes::settings();
        view.settings.auto_check = false;
        scenes::put(state, Event::Settings(view));
    });
    window.paste("https://youtu.be/x");
    window.frame(FRAME);
    assert!(!sent(&window).contains(&Msg::Inspect));
}

#[test]
fn a_link_is_looked_up_before_the_settings_are_there() {
    let mut window = window(SIZES[0], false, |_| ());
    assert!(window.state.core.settings.is_none());
    window.paste("https://youtu.be/x");
    window.frame(FRAME);
    assert!(sent(&window).contains(&Msg::Inspect));
}

/// Whoever wants to press the button on it has to come to it first.
#[test]
fn a_message_with_a_button_stays_longer() {
    for (action, stays) in [(None, false), (Some(NoticeAction::ShowQueue), true)] {
        let mut window = window(SIZES[0], false, settings);
        let notice = Notice {
            message: "Saved.".to_owned(),
            action,
            ..Notice::default()
        };
        window.update(|state, tx| state.notify(notice, tx));
        for _ in 0..60 {
            window.frame(0.1);
        }
        assert_eq!(window.state.notice_shown, stays);
    }
}

#[test]
fn text_without_a_link_changes_nothing_and_says_so() {
    let mut window = window(SIZES[0], false, settings);
    window.paste("just words");
    window.frame(FRAME);
    assert_eq!(window.state.page, Page::Settings);
    assert_eq!(sent(&window), []);
    assert!(window.state.notice_shown);
}

/// A whole book on the clipboard is cut, whichever field it goes into.
#[test]
fn a_field_takes_no_more_than_it_can_use() {
    use crate::widgets::LONGEST;
    let book = "word ".repeat(LONGEST);
    for (key, field) in [
        ('l', crate::screens::download::LINK),
        ('f', crate::screens::library::SEARCH),
        ('k', crate::palette::FIELD),
    ] {
        let mut window = window(SIZES[0], false, |state| {
            fixtures::get("library").unwrap()(state);
        });
        press(&mut window, Key::Command(key), true);
        rest(&mut window);
        window.paste(book.as_str());
        window.frame(FRAME);
        let state = &window.state;
        let text = match key {
            'l' => state.pages.link.text(),
            'f' => state.pages.search.text(),
            _ => &state.palette.as_ref().unwrap().edit.text,
        };
        assert_eq!(text.len(), LONGEST, "{field}");
    }
}

/// The name of the folder gives way, not the word that says what a press does.
#[test]
fn the_folder_can_be_changed_in_a_narrow_list() {
    let width = |width| {
        let window = window((width, 560.0), false, |state| {
            fixtures::get("playlist").unwrap()(state);
        });
        let elements = window.elements();
        let change = elements
            .iter()
            .find(|el| el.text.as_deref() == Some("Change"));
        change.unwrap().rect[2]
    };
    assert_eq!(width(900.0), width(1120.0));
}

#[test]
fn escape_closes_a_question_and_keeps_everything() {
    let mut window = window((1120.0, 3000.0), false, settings);
    reset(&mut window, 1);
    rest(&mut window);
    press(&mut window, Key::Escape, false);
    assert!(window.state.ask.is_none());
    assert_eq!(sent(&window), []);
}

#[test]
fn the_library_looks_for_its_files_when_it_is_opened() {
    let mut window = window(SIZES[0], false, settings);
    window.update(|state, _| {
        state.go(Page::Library);
        state.go(Page::Library);
    });
    assert_eq!(sent(&window), [Msg::RefreshLibrary]);
}

#[test]
fn a_dragged_link_is_welcomed_and_opened() {
    let mut window = window(SIZES[0], false, settings);
    window.drag_text(Some((600.0, 300.0)));
    window.frame(FRAME);
    window.frame(FRAME);
    assert!(window.state.dropping);
    window.drop_text("https://youtu.be/aqz-KE-bpKQ", Some((600.0, 300.0)));
    window.frame(FRAME);
    window.frame(FRAME);
    assert!(!window.state.dropping);
    assert_eq!(window.state.page, Page::Download);
}

fn rect(window: &Runtime<State>, key: &str) -> [f32; 4] {
    let elements = window.elements();
    let found = elements.iter().find(|el| el.key.as_deref() == Some(key));
    found.unwrap_or_else(|| panic!("{key} is not there")).rect
}

fn says(window: &Runtime<State>, words: &str) -> bool {
    let elements = window.elements();
    let mut shown = elements.iter().filter(|el| !el.exiting);
    shown.any(|el| el.text.as_deref() == Some(words))
}

#[test]
fn the_ground_has_a_light_only_from_a_cover_or_when_that_is_wanted() {
    let light = |window: &Runtime<State>| {
        let elements = window.elements();
        elements
            .iter()
            .find(|el| el.key.as_ref().is_some_and(|key| key.starts_with("light/")))
            .map(|el| el.rect)
    };
    let mut window = window(SIZES[0], false, settings);
    assert_eq!(light(&window), None, "nothing is open");
    for (wanted, seen) in [("accent", true), ("plain", false)] {
        window.update(|state, tx| {
            let mut view = scenes::settings();
            wanted.clone_into(&mut view.settings.appearance.backdrop);
            state.apply(Event::Settings(view), tx);
        });
        rest(&mut window);
        assert_eq!(light(&window).is_some(), seen, "{wanted}");
    }
    window.update(|state, tx| {
        let mut view = scenes::settings();
        "accent".clone_into(&mut view.settings.appearance.backdrop);
        "high".clone_into(&mut view.settings.appearance.contrast);
        state.apply(Event::Settings(view), tx);
    });
    rest(&mut window);
    assert_eq!(light(&window), None, "contrast counts more");
    let (_, scene) = *scenes::ALL
        .iter()
        .find(|(name, _)| *name == "download-video")
        .unwrap();
    let mut window = self::window(SIZES[0], false, scene);
    assert_eq!(light(&window), None, "a cover does not colour a new window");
    window.update(|state, tx| {
        let mut view = scenes::settings();
        "picture".clone_into(&mut view.settings.appearance.backdrop);
        state.apply(Event::Settings(view), tx);
    });
    rest(&mut window);
    let [x, y, width, height] = light(&window).expect("the light of the cover");
    let [left, top, room, _] = window.state.look().page();
    assert_eq!([x, y, width], [left, top, room], "over the page");
    assert!(height < SIZES[0].1 * 0.5, "the rest is neutral: {height}");
}

#[test]
fn nothing_stays_open_beside_a_core_that_stopped() {
    let mut window = window(SIZES[0], false, settings);
    window.update(|state, _| {
        state.toggle_menu("quality/default");
        state.ask = Some(Ask {
            from: String::new(),
            title: "Reset all settings?".to_owned(),
            body: String::new(),
            yes: "Reset".to_owned(),
            then: Msg::ResetSettings,
        });
        state.died(Dead {
            message: "It ended.".to_owned(),
            detail: String::new(),
        });
    });
    assert!(window.state.ask.is_none() && window.state.menu.is_none());
    assert!(window.state.dead.is_some());
}

#[test]
fn the_question_to_stop_goes_with_what_it_would_stop() {
    let mut window = window(SIZES[0], false, fixtures::get("queue").unwrap());
    window.click("cancel-all");
    rest(&mut window);
    assert!(says(&window, "Stop all 5 downloads?"));
    let mut hear = |active, words| {
        window.update(|state, tx| {
            let mut queue = Queue::clone(&state.core.queue);
            queue.active = active;
            state.apply(Event::Queue(queue), tx);
        });
        rest(&mut window);
        assert_eq!(says(&window, words), active > 0, "{active} run");
    };
    hear(2, "Stop all 2 downloads?");
    hear(1, "Stop the download?");
    hear(0, "Stop the download?");
    assert!(window.state.ask.is_none());
    let place = window
        .elements()
        .into_iter()
        .find(|element| element.focused);
    assert_eq!(place.unwrap().key.as_deref(), Some("places/1"));
}

/// Why Rune would leave the picture that the window shows now to the graphics driver. It paints the
/// first ones itself, so that a slow driver does not hold up the start, but it cannot paint
/// everything: no mask, no blur, no shader and no turned layer.
fn needs_the_driver(window: &Runtime<State>) -> Option<String> {
    let scene = Scene::new(
        &window.instances,
        &window.text.atlas,
        &window.images,
        // It is asked and not painted.
        (1, 1),
        [0.0; 4],
    )
    .native_surfaces(!window.surfaces.is_empty());
    scene.needs_gpu_cause().map(|(why, _)| format!("{why:?}"))
}

#[test]
fn the_window_starts_without_waiting_for_the_graphics_driver() {
    // The smallest window has room for the pages at its side, and nothing else is set before the
    // core has said what is saved.
    let [wide, least, _] = SIZES;
    for size in [wide, least] {
        for tools in [scenes::tools_ready, scenes::tools_missing] {
            for dark in [false, true] {
                let mut window = crate::app().headless_runtime(size, Env::new(dark, 1.0));
                let mut frames = 0;
                let mut look = |window: &mut Runtime<State>| {
                    for _ in 0..60 {
                        window.frame(FRAME);
                        assert_eq!(needs_the_driver(window), None, "{size:?} frame {frames}");
                        frames += 1;
                    }
                };
                // Before the core has said anything, and as it does.
                look(&mut window);
                window.update(|state, tx| {
                    state.apply(Event::Settings(scenes::settings()), tx);
                    state.apply(Event::Draft(fixtures::draft_empty()), tx);
                    state.apply(Event::Tools(tools()), tx);
                });
                assert_eq!(window.state.page, Page::Download);
                look(&mut window);
            }
        }
    }
    // The question is the right one: a picture with a mask does wait.
    let masked = |_: &State, _: &mut rune::Cx<State>| {
        rune::el()
            .size(100.0, 100.0)
            .fill(rune::Color::BLACK)
            .mask_linear(0.0, vec![(0.0, 0.0), (1.0, 1.0)])
    };
    let spec = rune::AppSpec::new("masked", least, State::new, masked);
    let mut window = rune::App::new(spec).headless_runtime(least, Env::new(false, 1.0));
    window.frame(FRAME);
    let why = needs_the_driver(&window);
    assert_eq!(why.as_deref(), Some("LayerMask"));
}

/// Rune ends the process right after, so whatever the core still had to write would be lost, and a
/// restart would read the files before they are complete.
#[test]
fn quitting_lets_go_of_the_core_first() {
    let mut window = window(SIZES[0], false, settings);
    assert!(window.state.bridge.is_some());
    window.request_quit(rune::QuitReason::User);
    window.frame(FRAME);
    assert!(window.state.bridge.is_none());
}

#[test]
fn the_window_opens_with_the_page_of_the_settings() {
    for (name, page) in [
        ("download", Page::Download),
        ("queue", Page::Queue),
        ("library", Page::Library),
    ] {
        let mut window = window(SIZES[0], false, |_| ());
        window.update(|state, tx| {
            let mut view = scenes::settings();
            name.clone_into(&mut view.settings.appearance.start_page);
            state.apply(Event::Settings(view), tx);
        });
        assert_eq!(window.state.page, page);
    }
}

/// What is covered does not answer, or a person would not see what a key or a paste has done.
#[test]
fn a_question_and_a_core_that_stopped_cover_the_window() {
    let asks: fn(&mut State) = |state| {
        settings(state);
        crate::screens::settings::ask_to_reset(state);
    };
    let stopped: fn(&mut State) = |state| {
        settings(state);
        state.died(Dead {
            message: "It ended.".to_owned(),
            detail: String::new(),
        });
    };
    for covered in [asks, stopped] {
        let mut window = window(SIZES[0], false, covered);
        press(&mut window, Key::Command('2'), true);
        window.paste("https://youtu.be/x");
        window.frame(FRAME);
        window.drop_text("https://youtu.be/x", Some((600.0, 300.0)));
        window.frame(FRAME);
        press(&mut window, Key::Command('k'), true);
        assert!(window.state.palette.is_none());
        assert_eq!(window.state.page, Page::Settings);
        assert_eq!(sent(&window), []);
    }
}

#[test]
fn the_way_on_is_in_sight_in_the_smallest_window_with_the_largest_text() {
    let mut window = window(SIZES[2], false, |state| {
        settings(state);
        state.died(Dead {
            message: IN_USE.to_owned(),
            detail: "The core said a long line before it ended.\n".repeat(9),
        });
    });
    rest(&mut window);
    let [_, y, _, high] = rect(&window, "stopped");
    assert!(y >= 0.0 && y + high <= SIZES[2].1, "{y} {high}");
}

/// The field to search in comes with the first file, and does not take the keyboard then.
#[test]
fn an_empty_library_has_nothing_to_search() {
    let mut window = window(SIZES[0], false, settings);
    press(&mut window, Key::Command('f'), true);
    rest(&mut window);
    window.update(|state, tx| {
        state.apply(Event::Library(fixtures::library(3, Grouping::None)), tx);
    });
    rest(&mut window);
    assert_eq!(window.state.page, Page::Library);
    let elements = window.elements();
    let search = Some(crate::screens::library::SEARCH);
    assert!(elements.iter().any(|el| el.key.as_deref() == search));
    assert!(
        !elements
            .iter()
            .any(|el| el.focused && el.key.as_deref() == search)
    );
}
