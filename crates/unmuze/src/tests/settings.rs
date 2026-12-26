//! The settings and the tools.

use rune::ColorScheme;

use super::*;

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
        reset(&mut window, 1);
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
        state.restart(tx);
        assert_eq!(state.appearance(), before, "it looks the same meanwhile");
        assert_eq!(state.activity.count(), 0, "its downloads ended with it");
        state.apply(Event::Settings(scenes::settings()), tx);
        assert_eq!(state.page, Page::Library);
    });
}

#[test]
fn a_part_of_the_settings_is_reset_and_brought_back() {
    let mut window = window((1120.0, 3000.0), false, settings);
    window.click("sections/1");
    rest(&mut window);
    reset(&mut window, 0);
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
fn the_settings_show_one_section_at_a_time_from_its_top() {
    for size in SIZES {
        let mut window = window(size, false, settings);
        rest(&mut window);
        let heading = |window: &Runtime<State>, name: &str| {
            let found =
                |el: &rune::ElementInfo| el.role == "heading" && el.text.as_deref() == Some(name);
            window
                .elements()
                .into_iter()
                .find(found)
                .map(|el| el.rect[1])
        };
        let top = heading(&window, "Colour").unwrap();
        assert_eq!(heading(&window, "Folder and format"), None);
        window.update(|_, tx| tx.scroll_to_y("settings/scroll", 300.0));
        rest(&mut window);
        assert!(heading(&window, "Colour").is_none_or(|y| y < top - 100.0));
        let tab = window.find("sections/1").unwrap();

        window.click("sections/1");
        rest(&mut window);
        assert_eq!(heading(&window, "Colour"), None);
        assert_eq!(heading(&window, "Folder and format"), Some(top), "{size:?}");
        assert_eq!(window.find("sections/1"), Some(tab), "{size:?}");

        window.update(|state, _| state.go(Page::Help));
        rest(&mut window);
        window.update(|state, _| state.go(Page::Settings));
        rest(&mut window);
        assert_eq!(*window.state.settings.section(), Section::Downloads);
    }
}

/// The controls of a wide form end at one edge.
#[test]
fn the_controls_of_the_settings_end_at_one_edge() {
    let mut window = window((1120.0, 1600.0), false, settings);
    for (section, controls) in [
        (0, ["style", "contrast", "backdrop", "density"]),
        (1, ["folder", "sites", "numbers", "records"]),
    ] {
        window.click(format!("sections/{section}").as_str());
        rest(&mut window);
        let ends = controls.map(|key| {
            let [x, _, width, _] = rect(&window, key);
            x + width
        });
        assert!(ends.iter().all(|x| (x - ends[0]).abs() < 1.0), "{ends:?}");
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
        assert_eq!(*window.state.settings.section(), Section::Tools);

        for _ in 0..10 {
            window.frame(0.1);
        }
        window.update(|state, tx| {
            state.apply(Event::Tools(scenes::tools_installing()), tx);
        });
        rest(&mut window);
        assert_eq!(*window.state.settings.section(), Section::Tools);
    }
}

#[test]
fn the_tools_are_not_fetched_anew_while_a_download_uses_them() {
    let mut window = window((1120.0, 3400.0), false, tools);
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
        let mut window = window((1120.0, 3400.0), false, tools);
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
    // What for is said only where there is a choice.
    let why = "Unmuze's own may help when a link cannot be read.";
    assert!(says("system", why) && !says("managed", why));
}

#[test]
fn a_newer_tool_is_offered_where_links_go_in_and_never_in_the_way() {
    let mut window = window((1120.0, 3400.0), false, tools);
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

/// What the window compares with is what the core knows, also when that did not come from here.
#[test]
fn a_change_back_to_what_was_sent_before_is_sent_again() {
    let mut window = window(SIZES[0], false, settings);
    window.click("theme/dark");
    rest(&mut window);
    window.update(|state, tx| {
        state.apply(Event::Settings(scenes::settings()), tx);
        // The first settings turn to their first page.
        state.page = Page::Settings;
    });
    rest(&mut window);
    window.click("theme/dark");
    let dark = |msg: &Msg| matches!(msg, Msg::SetSettings(settings) if settings.theme == "dark");
    assert_eq!(sent(&window).iter().filter(|msg| dark(msg)).count(), 2);
}

/// Another size waits for the person to stop, and nobody presses on a page that is left.
#[test]
fn another_page_has_the_new_size_at_once() {
    let mut window = window((1120.0, 3000.0), false, settings);
    window.click("scale/more");
    window.frame(FRAME);
    assert_eq!(window.state.scale(), 100);
    window.update(|state, _| state.go(Page::Help));
    assert_eq!(window.state.scale(), window.state.appearance().scale);
    assert_ne!(window.state.scale(), 100);
}

/// The frame that the system draws, and what a page behind glass takes from it, follow the theme.
#[test]
fn the_system_is_told_of_the_theme() {
    let mut window = window(SIZES[0], false, settings);
    for (theme, scheme) in [
        ("light", ColorScheme::Light),
        ("dark", ColorScheme::Dark),
        ("system", ColorScheme::System),
    ] {
        window.update(|state, tx| {
            let mut view = scenes::settings();
            theme.clone_into(&mut view.settings.theme);
            state.apply(Event::Settings(view), tx);
        });
        window.frame(FRAME);
        assert_eq!(window.host.window_color_scheme, Some(scheme), "{theme}");
    }
}
