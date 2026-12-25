//! The whole window without a display: every scene is drawn, and what a person does is done to it.

use rune::render::cpu_boot::Scene;
use rune::{A11yAuditRule, Env, Key, KeyEvent, Mods, Runtime};
use unmuze_link::protocol::{
    Download, Event, Grouping, Msg, NoticeAction, Problem, Queue, Settings, SettingsPart, Status,
};

use crate::app::{Ask, Dead, Page, State};
use crate::scenes;
use crate::screens::fixtures;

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

#[test]
fn every_scene_is_drawn_and_can_be_read_out() {
    let mut wrong = std::collections::BTreeSet::new();
    for (name, scene) in scenes::ALL {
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
    for (name, scene) in scenes::ALL {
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

/// The places stand below each other where there is room at the side, and else in a line at the foot.
#[test]
fn the_places_are_at_the_side_or_at_the_foot() {
    for (size, side) in [
        ((1120.0, 760.0), true),
        ((760.0, 560.0), true),
        ((560.0, 700.0), false),
        ((760.0, 400.0), false),
    ] {
        let mut window = window(size, false, settings);
        rest(&mut window);
        // The middle of the first place and of the last one.
        let first = window.find("places/0").unwrap();
        let last = window.find("places/4").unwrap();
        if side {
            assert!(first.0 < 100.0 && last.1 > first.1 + 200.0, "{size:?}");
        } else {
            assert!((first.1 - last.1).abs() < 1.0, "{size:?}");
            assert!(first.1 > size.1 - 80.0, "{size:?}");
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
fn text_without_a_link_changes_nothing_and_says_so() {
    let mut window = window(SIZES[0], false, settings);
    window.paste("just words");
    window.frame(FRAME);
    assert_eq!(window.state.page, Page::Settings);
    assert_eq!(sent(&window), []);
    assert!(window.state.notice_shown);
}

#[test]
fn a_setting_is_sent_once_and_only_when_it_changed() {
    let mut window = window(SIZES[0], false, settings);
    let saved = |window: &Runtime<State>| -> Vec<Settings> {
        let settings = sent(window).into_iter().filter_map(|msg| match msg {
            Msg::SetSettings(settings) => Some(settings),
            _ => None,
        });
        settings.collect()
    };
    window.click("theme/dark");
    window.frame(FRAME);
    assert_eq!(saved(&window).len(), 1);
    assert_eq!(saved(&window)[0].theme, "dark");
    window.click("theme/dark");
    window.frame(FRAME);
    assert_eq!(saved(&window).len(), 1, "the same again is no change");

    window.update(|state, _| {
        for glass in [55, 60, 65] {
            state.try_out(|settings| settings.appearance.glass = glass, glass == 65);
        }
    });
    let all = saved(&window);
    assert_eq!(all.len(), 2, "a slider is saved when it is let go");
    assert_eq!(all[1].appearance.glass, 65);
}

#[test]
fn settings_are_reset_only_after_a_yes() {
    let mut window = window((1120.0, 3000.0), false, settings);
    for (answer, sends) in [("ask/no", 0), ("ask/yes", 1)] {
        window.click("reset");
        rest(&mut window);
        window.click(answer);
        rest(&mut window);
        assert!(window.state.ask.is_none());
        let asked = sent(&window);
        assert_eq!(
            asked
                .iter()
                .filter(|msg| **msg == Msg::ResetSettings)
                .count(),
            sends
        );
    }
}

#[test]
fn escape_closes_a_question_and_keeps_everything() {
    let mut window = window((1120.0, 3000.0), false, settings);
    window.click("reset");
    rest(&mut window);
    press(&mut window, Key::Escape, false);
    assert!(window.state.ask.is_none());
    assert_eq!(sent(&window), []);
}

#[test]
fn a_new_core_does_not_turn_the_page() {
    let mut window = window((1120.0, 760.0), false, |state| state.page = Page::Settings);
    window.update(|state, tx| {
        let mut view = scenes::settings();
        "#2e7d32".clone_into(&mut view.settings.appearance.accent);
        state.apply(Event::Settings(view), tx);
        assert_eq!(state.page, Page::Download, "the first page of the settings");
        state.page = Page::Library;
        state.apply(Event::Queue(scenes::running(3)), tx);
        let before = state.appearance();
        state.restart();
        assert_eq!(state.appearance(), before, "it looks the same meanwhile");
        assert_eq!(state.activity.count(), 0, "its downloads ended with it");
        state.apply(Event::Settings(scenes::settings()), tx);
        assert_eq!(state.page, Page::Library);
    });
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

#[test]
fn the_downloads_are_told_of_on_other_pages_and_lead_to_the_queue() {
    let mut window = window(SIZES[0], false, settings);
    window.update(|state, tx| {
        state.apply(Event::Queue(scenes::running(3)), tx);
    });
    rest(&mut window);
    window.click("activity");
    rest(&mut window);
    assert_eq!(window.state.page, Page::Queue);

    let done = |queue: Queue| Queue {
        active: 0,
        items: queue
            .items
            .into_iter()
            .map(|item| Download {
                status: Status::Completed,
                ..item
            })
            .collect(),
        ..queue
    };
    window.update(|state, tx| {
        state.go(Page::Library);
        state.apply(Event::Queue(done(scenes::running(3))), tx);
    });
    window.frame(FRAME);
    assert_eq!(window.state.activity.count(), 0);
    assert!(crate::activity::room(&window.state) > 0.0);
    for _ in 0..80 {
        window.frame(0.1);
    }
    assert!(crate::activity::room(&window.state) < 1.0, "it left");
    assert_eq!(window.next_wake(), None);
}

#[test]
fn a_part_of_the_settings_is_reset_and_brought_back() {
    let mut window = window((1120.0, 3000.0), false, settings);
    window.click("reset/Downloads");
    window.frame(FRAME);
    let part = SettingsPart::Downloads;
    assert_eq!(sent(&window), [Msg::ResetPart { part }]);

    let before = scenes::settings().settings;
    window.update(|state, tx| {
        let mut fresh = scenes::settings();
        fresh.settings.keep_history = !fresh.settings.keep_history;
        state.apply(Event::Settings(fresh), tx);
    });
    assert!(window.state.can_undo());
    window.update(|state, _| state.undo());
    assert_eq!(sent(&window).last(), Some(&Msg::SetSettings(before)));
    assert!(!window.state.can_undo());
}

#[test]
fn the_bar_of_the_settings_goes_to_a_part_and_follows_the_page() {
    let mut window = window(SIZES[0], false, settings);
    rest(&mut window);
    let heading = |window: &Runtime<State>, name: &str| {
        let found =
            |el: &rune::ElementInfo| el.role == "heading" && el.text.as_deref() == Some(name);
        window.elements().into_iter().find(found).unwrap().rect[1]
    };
    assert!(heading(&window, "Downloads") > 760.0);
    window.click("sections/1");
    rest(&mut window);
    let bar = window.find("sections/1").unwrap();
    let below = heading(&window, "Downloads") - (bar.1 + 40.0);
    assert!((8.0..40.0).contains(&below), "{below} under the bar");
    assert!(bar.1 < 48.0, "the bar stays: {}", bar.1);
    assert!(heading(&window, "Settings") < 0.0, "the title goes");
    assert_eq!(window.state.settings.section(), 1);

    for _ in 0..10 {
        window.frame(0.1);
    }
    window.click("sections/0");
    rest(&mut window);
    assert_eq!(window.state.settings.section(), 0);
    assert!(
        heading(&window, "Settings") > 0.0,
        "the title is seen again"
    );
    for _ in 0..10 {
        window.frame(0.1);
    }
    window.update(|_, tx| tx.scroll_to_y("settings/scroll", 99999.0));
    rest(&mut window);
    assert_eq!(window.state.settings.section(), 3);

    // The tools are too near the end to get to the top. They are marked, as it was they that were
    // asked for, until the page is moved.
    window.click("sections/2");
    for _ in 0..20 {
        window.frame(0.1);
    }
    assert_eq!(window.state.settings.section(), 2);
    window.update(|_, tx| tx.scroll_to_y("settings/scroll", 300.0));
    rest(&mut window);
    assert_eq!(window.state.settings.section(), 0);

    window.click("sections/2");
    rest(&mut window);
    window.update(|state, _| state.go(Page::Help));
    rest(&mut window);
    window.update(|state, _| state.go(Page::Settings));
    rest(&mut window);
    assert_eq!(window.state.settings.section(), 0, "it begins at its top");
    assert!(heading(&window, "Settings") > 0.0);
}

#[test]
fn the_ground_is_faint_without_a_cover_and_plain_when_that_is_wanted() {
    let ground = |window: &Runtime<State>| {
        let elements = window.elements();
        let path = |el: &rune::ElementInfo| {
            let (_, key) = el.path.split_once("backdrop")?;
            Some(if key.contains("rest") {
                "faint"
            } else {
                "full"
            })
        };
        elements.iter().find_map(path)
    };
    let mut window = window(SIZES[0], false, settings);
    assert_eq!(ground(&window), Some("faint"));
    for (wanted, seen) in [("accent", Some("full")), ("plain", None)] {
        window.update(|state, tx| {
            let mut view = scenes::settings();
            wanted.clone_into(&mut view.settings.appearance.backdrop);
            state.apply(Event::Settings(view), tx);
        });
        rest(&mut window);
        assert_eq!(ground(&window), seen, "{wanted}");
    }
}

#[test]
fn a_message_about_the_tools_leads_to_the_tools() {
    for start in [Page::Library, Page::Settings] {
        let mut window = window(SIZES[0], false, settings);
        window.update(|state, _| state.go(start));
        rest(&mut window);
        window.update(|state, tx| state.act(&NoticeAction::ShowTools, tx));
        rest(&mut window);
        assert_eq!(window.state.page, Page::Settings);
        assert_eq!(window.state.settings.section(), 2, "from {start:?}");

        for _ in 0..10 {
            window.frame(0.1);
        }
        window.update(|state, tx| {
            state.apply(Event::Tools(scenes::tools_installing()), tx);
        });
        rest(&mut window);
        assert_eq!(window.state.settings.section(), 2, "nobody scrolled");
    }
}

#[test]
fn the_tools_are_not_fetched_anew_while_a_download_uses_them() {
    let mut window = window((1120.0, 3400.0), false, settings);
    window.click("tools/install");
    assert_eq!(sent(&window), [Msg::InstallTools]);
    window.update(|state, tx| {
        state.apply(Event::Queue(scenes::running(1)), tx);
    });
    rest(&mut window);
    let button = |window: &Runtime<State>| {
        let elements = window.elements();
        let button = elements
            .into_iter()
            .find(|el| el.key.as_deref() == Some("tools/install"));
        button.unwrap().disabled
    };
    assert!(button(&window));
    window.update(|state, tx| {
        state.apply(Event::Tools(scenes::tools_missing()), tx);
    });
    rest(&mut window);
    assert!(!button(&window), "missing ones can always be fetched");
}

#[test]
fn tools_of_the_system_can_be_replaced_by_unmuzes_own() {
    let says = |source: &str, words: &str| {
        let mut window = window((1120.0, 3400.0), false, settings);
        window.update(|state, tx| {
            let mut tools = scenes::tools_ready();
            for tool in &mut tools.items {
                source.clone_into(&mut tool.source);
            }
            state.apply(Event::Tools(tools), tx);
        });
        rest(&mut window);
        let elements = window.elements();
        elements.iter().any(|el| el.text.as_deref() == Some(words))
    };
    assert!(says("managed", "Reinstall"));
    assert!(says("system", "Install Unmuze's own"));
}

#[test]
fn a_newer_tool_is_offered_where_links_go_in_and_never_in_the_way() {
    let mut window = window((1120.0, 3400.0), false, settings);
    window.update(|state, tx| {
        state.apply(Event::Tools(scenes::tools_old()), tx);
    });
    rest(&mut window);
    let elements = window.elements();
    let update = |el: &rune::ElementInfo| el.text.as_deref() == Some("Update");
    assert!(elements.iter().any(update), "in the settings");

    window.update(|state, _| state.go(Page::Download));
    rest(&mut window);
    window.click("renewal/install");
    assert_eq!(sent(&window), [Msg::InstallTools]);
    window.update(|state, tx| {
        let mut tools = scenes::tools_old();
        tools.problem = Some(Problem {
            message: "It broke.".into(),
            suggestion: "Try again.".into(),
        });
        state.apply(Event::Tools(tools), tx);
    });
    rest(&mut window);
    let elements = window.elements();
    let why = |el: &rune::ElementInfo| el.text.as_deref() == Some("It broke. Try again.");
    assert!(elements.iter().any(why), "why it is still the older one");
    window.update(|state, tx| {
        state.apply(Event::Queue(scenes::running(1)), tx);
    });
    rest(&mut window);
    assert!(window.find("renewal").is_none(), "a download uses the tool");
}

/// Undo puts all settings back, so after a newer change it would take that away too.
#[test]
fn undo_is_not_offered_after_another_change() {
    let mut window = window(SIZES[0], false, settings);
    window.update(|state, tx| state.reset(SettingsPart::Appearance, tx));
    assert!(window.state.can_undo());
    window.update(|state, _| state.change(|settings| settings.auto_check = false));
    assert!(!window.state.can_undo());
}

/// The size that was sent to be saved last.
fn saved_scale(window: &Runtime<State>) -> Option<u32> {
    sent(window).into_iter().rev().find_map(|msg| match msg {
        Msg::SetSettings(settings) => Some(settings.appearance.scale),
        _ => None,
    })
}

#[test]
fn the_size_is_saved_at_once_and_drawn_after_a_pause() {
    let mut window = window((1120.0, 3400.0), false, settings);
    let spot = window.find("scale/more").unwrap();
    for to in [110, 120, 130] {
        window.click("scale/more");
        window.frame(FRAME);
        let shown = format!("{to} %");
        let texts = window.elements();
        assert!(texts.iter().any(|el| el.text.as_deref() == Some(&*shown)));
        assert_eq!(saved_scale(&window), Some(to), "closing now loses nothing");
        assert_eq!(window.state.scale(), 100);
        assert_eq!(
            window.find("scale/more"),
            Some(spot),
            "it stays in its place"
        );
    }
    for _ in 0..10 {
        window.frame(0.1);
    }
    assert_eq!(window.state.scale(), 130);
    assert_ne!(window.find("scale/more"), Some(spot));
    rest(&mut window);
    assert_eq!(window.next_wake(), None);
}

/// Every way of two steps of two presses, with a pause, another page or nothing after each.
#[test]
fn any_steps_end_with_the_size_that_is_shown_drawn_and_saved() {
    for way in 0..6_u32.pow(2) {
        let mut window = window((1120.0, 3400.0), false, settings);
        let mut saved = 100;
        for turn in 0..2 {
            let (step, then) = match way / 6_u32.pow(turn) % 6 {
                part @ 0..3 => ("scale/more", part),
                part => ("scale/less", part - 3),
            };
            for _ in 0..2 {
                window.click(step);
                window.frame(FRAME);
            }
            saved = saved_scale(&window).unwrap();
            match then {
                1 => {
                    window.frame(0.7);
                    window.frame(FRAME);
                }
                2 => {
                    window.update(|state, _| state.go(Page::Help));
                    window.frame(FRAME);
                    assert_eq!(window.state.scale(), saved);
                    window.update(|state, _| state.go(Page::Settings));
                    window.frame(FRAME);
                }
                _ => {}
            }
        }
        window.frame(0.7);
        window.frame(FRAME);
        let shown = window.state.appearance().scale;
        assert_eq!([shown, window.state.scale()], [saved; 2], "way {way}");
    }
}

#[test]
fn the_size_is_drawn_as_soon_as_the_focus_leaves_it() {
    let mut window = window((1120.0, 3400.0), false, settings);
    window.update(|_, tx| tx.focus("scale/more", true));
    window.frame(FRAME);
    press(&mut window, Key::Enter, false);
    press(&mut window, Key::Enter, false);
    assert_eq!(
        (window.state.scale(), saved_scale(&window)),
        (100, Some(120))
    );
    window.update(|_, tx| tx.focus("scale/less", true));
    window.frame(FRAME);
    assert_eq!(window.state.scale(), 100, "still in the same control");
    window.update(|_, tx| tx.focus("theme/system", true));
    window.frame(FRAME);
    window.frame(FRAME);
    assert_eq!(window.state.scale(), 120);
}

#[test]
fn the_control_for_the_size_stays_in_the_window() {
    let mut window = window(SIZES[0], false, settings);
    window.update(|_, tx| tx.scroll_into_view("scale"));
    rest(&mut window);
    for _ in 0..4 {
        window.click("scale/more");
        window.frame(FRAME);
    }
    window.frame(0.7);
    rest(&mut window);
    assert_eq!(window.state.scale(), 140);
    // As many of its own points as the window has now.
    let height = SIZES[0].1 / 1.4;
    let (_, middle) = window.find("scale/more").unwrap();
    assert!((64.0..height - 20.0).contains(&middle), "{middle}");
}

/// The page behind a menu must not come back with the menu still open on it.
#[test]
fn another_page_closes_the_menu() {
    let mut window = window(SIZES[0], false, settings);
    window.update(|state, _| state.toggle_menu("quality/default"));
    assert!(window.state.menu.is_some());
    press(&mut window, Key::Command('3'), true);
    assert_eq!(window.state.page, Page::Library);
    assert_eq!(window.state.menu, None);
}

#[test]
fn another_page_knows_whether_it_comes_from_above_or_below() {
    let mut window = window(SIZES[0], false, settings);
    for (page, back) in [(Page::Queue, true), (Page::Help, false)] {
        window.update(|state, _| state.go(page));
        assert_eq!(window.state.back, back, "{}", page.name());
    }
}

#[test]
fn nothing_stays_open_beside_a_core_that_stopped() {
    let mut window = window(SIZES[0], false, settings);
    window.update(|state, _| {
        state.toggle_menu("quality/default");
        state.ask = Some(Ask {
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
    // The question is the right one: this page has a mask under its bar.
    let mut window = window(SIZES[0], false, settings);
    rest(&mut window);
    let why = needs_the_driver(&window);
    assert_eq!(why.as_deref(), Some("LayerMask"));
}
