//! The side, the line at the foot, and what is the same on every page.

use unmuze_link::protocol::{Filter, Library, Queue};

use super::*;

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
            assert!(first.0 < 150.0 && last.1 > first.1 + 200.0, "{size:?}");
        } else {
            assert!((first.1 - last.1).abs() < 1.0, "{size:?}");
            assert!(first.1 > size.1 - 80.0, "{size:?}");
        }
    }
}

/// A large window and the smallest one, one with the side folded, and one with the places at the foot.
fn every_navigation() -> Vec<Runtime<State>> {
    let bare = |state: &mut State| {
        settings(state);
        state.fold();
    };
    vec![
        window(SIZES[0], false, settings),
        window(SIZES[1], false, settings),
        window(SIZES[0], false, bare),
        window(SIZES[2], false, settings),
    ]
}

/// The line at the foot tells of the downloads on every page, and nothing makes room for it.
#[test]
fn the_downloads_are_told_of_on_every_page_and_move_nothing() {
    for mut window in every_navigation() {
        rest(&mut window);
        let places = |window: &Runtime<State>| -> Vec<[f32; 4]> {
            let keys = (0..5).map(|at| rect(window, &format!("places/{at}")));
            keys.collect()
        };
        let before = places(&window);
        window.update(|state, tx| {
            state.apply(Event::Queue(scenes::running(3)), tx);
        });
        rest(&mut window);
        for page in Page::ALL {
            window.update(|state, _| state.go(page));
            rest(&mut window);
            assert!(says(&window, "3 downloads"), "{}", page.name());
            assert_eq!(places(&window), before);
        }
        window.click("activity");
        rest(&mut window);
        assert_eq!(window.state.page, Page::Queue);

        let mut done = scenes::running(3);
        done.active = 0;
        for item in &mut done.items {
            item.status = Status::Completed;
        }
        window.update(|state, tx| {
            state.apply(Event::Queue(done), tx);
        });
        window.frame(FRAME);
        assert_eq!(window.state.activity.count(), 0);
        assert!(!says(&window, "3 downloads"));
        assert_eq!(places(&window), before);
        assert!(says(&window, "All saved"));
        for _ in 0..80 {
            window.frame(0.1);
        }
        assert!(!says(&window, "All saved"), "it left");
        assert_eq!(window.next_wake(), None);
    }
}

/// The core kept what was not finished at the last end. Nobody has started that just now.
#[test]
fn what_the_queue_has_at_the_start_is_shown_and_not_announced() {
    let mut window = window(SIZES[0], false, |_| ());
    window.update(|state, tx| {
        let version = String::new();
        for event in [
            Event::Ready { version },
            Event::Draft(unmuze_link::protocol::Draft::default()),
            Event::Queue(scenes::running(3)),
            Event::Settings(scenes::settings()),
        ] {
            state.apply(event, tx);
        }
    });
    rest(&mut window);
    assert_eq!(window.state.page, Page::Download);
    assert!(!window.state.notice_shown);
    assert_eq!(window.find("show-queue"), None, "as after Start");
    assert!(says(&window, "3 downloads"), "at the foot");
    let label = |key: &str| {
        let there = window.elements();
        let mut there = there.iter().filter(|el| el.key.as_deref() == Some(key));
        there.next().and_then(|el| el.label.clone())
    };
    assert_eq!(
        label("places/1").as_deref(),
        Some("Queue, 3 downloads are running")
    );
    window.update(|state, _| state.go(Page::Queue));
    rest(&mut window);
    for id in 0..3 {
        assert!(window.find(&format!("download/{id}")).is_some(), "{id}");
    }
}

/// They would push what the downloads do out of a narrow window.
#[test]
fn the_keys_at_the_foot_are_there_where_there_is_room() {
    for (size, room) in SIZES.into_iter().zip([true, true, false]) {
        let mut window = window(size, false, settings);
        rest(&mut window);
        assert_eq!(says(&window, "Paste a link"), room, "{size:?}");
    }
}

/// Rows that come and go because of the core do so in sight, though nobody pressed anything.
#[test]
fn a_row_that_the_core_takes_away_leaves_and_does_not_vanish() {
    let mut window = window(SIZES[0], false, scene_named("queue"));
    rest(&mut window);
    let mut queue = scenes::running(3);
    queue.items.truncate(1);
    window.update(|state, tx| {
        state.apply(Event::Queue(queue), tx);
    });
    window.frame(FRAME);
    assert!(window.elements().iter().any(|el| el.exiting));
}

/// How fast it goes is told of one download, where there is room.
#[test]
fn the_speed_is_told_of_one_download_and_not_of_many() {
    for (size, many, told) in [
        (SIZES[0], 1, true),
        (SIZES[0], 3, false),
        (SIZES[2], 1, false),
    ] {
        let mut window = window(size, false, settings);
        window.update(|state, tx| {
            state.apply(Event::Queue(scenes::running(many)), tx);
        });
        rest(&mut window);
        let bar = |el: &rune::ElementInfo| el.role == "progressbar";
        assert!(window.elements().iter().any(bar));
        assert_eq!(window.find("speed").is_some(), told, "{size:?} {many}");
    }
}

/// The button, the key and the setting are one thing.
#[test]
fn the_side_folds_with_its_button_and_its_key_and_saves_it() {
    for size in [SIZES[0], SIZES[1]] {
        let mut window = window(size, false, settings);
        rest(&mut window);
        let saved = |window: &Runtime<State>| match sent(window).last() {
            Some(Msg::SetSettings(settings)) => settings.appearance.labels,
            other => panic!("{other:?}"),
        };
        let named = |window: &Runtime<State>| {
            let elements = window.elements();
            let mut names = elements.iter().filter(|el| !el.exiting);
            names.any(|el| el.key.as_deref() == Some("name"))
        };
        let wide = rect(&window, "side")[2];
        window.click("fold");
        rest(&mut window);
        assert!(!saved(&window) && !window.state.appearance().labels);
        assert!(!named(&window), "only its sign");
        assert!(rect(&window, "side")[2] < wide - 100.0);
        press(&mut window, Key::Command('b'), true);
        rest(&mut window);
        assert!(saved(&window) && named(&window));
        assert!((rect(&window, "side")[2] - wide).abs() < 0.5);
    }
}

/// The side closes over some frames, and the signs in it keep their place all the while.
#[test]
fn folding_is_smooth_and_moves_no_sign() {
    let mut window = window(SIZES[0], false, settings);
    rest(&mut window);
    let width = |window: &Runtime<State>| rect(window, "side")[2];
    let signs = |window: &Runtime<State>| {
        [0, 1, 2, 3, 4].map(|at| {
            let [x, y, _, height] = rect(window, &format!("places/{at}"));
            [x, y, height]
        })
    };
    let (before, still) = (width(&window), signs(&window));
    window.click("fold");
    let mut last = before;
    let mut between = 0;
    for _ in 0..90 {
        window.frame(FRAME);
        let now = width(&window);
        assert!(now <= last + 0.5, "{now} after {last}");
        assert_eq!(signs(&window), still);
        between += usize::from(now < before - 1.0 && now > 57.0);
        last = now;
    }
    assert!(
        (4..13).contains(&between),
        "{between} frames: it jumped, or it is slow"
    );
    assert!((last - 56.0).abs() < 0.5, "{last}");
}

/// Whoever folds it by its key does so often, and does not want to wait for it.
#[test]
fn folding_by_its_key_is_at_once() {
    let mut window = window(SIZES[0], false, settings);
    rest(&mut window);
    press(&mut window, Key::Command('b'), true);
    window.frame(FRAME);
    let side = rect(&window, "side")[2];
    assert!((side - 56.0).abs() < 0.5, "{side}");
}

#[test]
fn folding_is_at_once_with_less_motion() {
    let mut window = window(SIZES[0], false, |state| {
        let mut view = scenes::settings();
        "reduced".clone_into(&mut view.settings.appearance.motion);
        state.page = Page::Settings;
        scenes::put(state, Event::Settings(view));
    });
    rest(&mut window);
    window.click("fold");
    window.frame(FRAME);
    window.frame(FRAME);
    assert!((rect(&window, "side")[2] - 56.0).abs() < 0.5);
}

/// The first place is in line with the heading of every page.
#[test]
fn the_side_and_every_page_begin_at_the_same_line() {
    for size in [SIZES[0], SIZES[1]] {
        for page in Page::ALL {
            let mut window = window(size, false, settings);
            window.update(|state, _| state.go(page));
            rest(&mut window);
            let elements = window.elements();
            let heading = elements
                .iter()
                .find(|el| el.role == "heading" && el.text.as_deref() == Some(page.name()));
            let Some(heading) = heading else { continue };
            let middle = |[_, y, _, height]: [f32; 4]| y + height * 0.5;
            let (first, heading) = (middle(rect(&window, "places/0")), middle(heading.rect));
            assert!((first - heading).abs() <= 1.0, "{first} {heading}");
        }
    }
}

/// What lies over a page stands in the middle of the page, and not of the window.
#[test]
fn what_floats_is_centred_on_the_page() {
    for scene in ["notice", "settings-ask", "stopped", "dropping"] {
        let (_, scene) = *scenes::ALL.iter().find(|(name, _)| *name == scene).unwrap();
        for size in SIZES {
            let mut window = window(size, false, scene);
            rest(&mut window);
            let [start, _, room, _] = window.state.look().page();
            let keys = ["message", "ask", "stopped", "dropping"];
            let found = keys.iter().find(|key| window.find(key).is_some()).unwrap();
            let [x, _, width, _] = rect(&window, found);
            let (left, right) = (x - start, start + room - x - width);
            assert!(
                (left - right).abs() < 1.0,
                "{found} {size:?}: {left} {right}"
            );
        }
    }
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

/// Pages are changed often, and nobody waits for them.
#[test]
fn another_page_is_there_at_once() {
    let mut window = window(SIZES[0], false, settings);
    rest(&mut window);
    press(&mut window, Key::Command('5'), true);
    let elements = window.elements();
    let heading = |name: &str| {
        let named =
            |el: &&rune::ElementInfo| el.role == "heading" && el.text.as_deref() == Some(name);
        elements.iter().find(named)
    };
    assert!(heading("Settings").is_none(), "the old one is gone");
    let still = heading("Help").unwrap().rect;
    rest(&mut window);
    let elements = window.elements();
    let after = elements
        .iter()
        .find(|el| el.role == "heading")
        .unwrap()
        .rect;
    assert_eq!(still, after, "it does not move there");
}

/// The line under the head says that more lies above.
#[test]
fn the_head_has_a_line_only_while_something_lies_under_it() {
    let mut window = window(SIZES[0], false, settings);
    rest(&mut window);
    assert_eq!(window.state.edge.get(), 0.0);
    window.update(|_, tx| tx.scroll_to_y("settings/scroll", 200.0));
    rest(&mut window);
    assert_eq!(window.state.edge.get(), 1.0);
    // The next page begins at its top, and is never seen with the line.
    for page in Page::ALL.into_iter().filter(|page| *page != Page::Settings) {
        window.update(|state, _| state.go(page));
        window.frame(FRAME);
        assert_eq!(window.state.edge.get(), 0.0, "{}", page.name());
        window.update(|state, _| state.go(Page::Settings));
        rest(&mut window);
        window.update(|_, tx| tx.scroll_to_y("settings/scroll", 200.0));
        rest(&mut window);
        assert_eq!(window.state.edge.get(), 1.0);
    }
}

/// The buttons of the system lie over the bar: on a Mac at its left, on Windows at its right, and
/// on Linux where the desktop has them.
#[test]
fn nothing_in_the_bar_lies_under_the_buttons_of_the_window() {
    for (left, right) in [(0.0, 0.0), (78.0, 0.0), (0.0, 138.0), (138.0, 0.0)] {
        for size in SIZES {
            let mut window = window(size, false, settings);
            window.set_chrome_insets(rune::ChromeInsets::new(left, right, 44.0));
            window.frame(FRAME);
            rest(&mut window);
            let free = left..=size.0 - right;
            let search = rect(&window, "search-all");
            let mut end = left;
            if window.find("fold").is_some() {
                let fold = rect(&window, "fold");
                assert!(free.contains(&fold[0]), "{fold:?} {left} {right}");
                end = fold[0] + fold[2];
            }
            assert!(search[0] >= end && free.contains(&(search[0] + search[2])));
            assert!(search[2] >= 200.0, "{size:?} {left} {right}: {search:?}");
            let middle = search[0] + search[2] * 0.5;
            // In the least window of all it goes aside for them.
            assert!((middle - size.0 * 0.5).abs() < 0.5 || size.0 < 760.0);
        }
    }
}

/// Whatever the width and the buttons of the system, there is something to take hold of the window.
#[test]
fn some_of_the_bar_always_moves_the_window() {
    for wide in (320_u16..1200).step_by(73) {
        for (left, right) in [(0.0, 0.0), (78.0, 0.0), (0.0, 138.0)] {
            let wide = f32::from(wide);
            let mut window = window((wide, 500.0), false, settings);
            window.set_chrome_insets(rune::ChromeInsets::new(left, right, 44.0));
            window.frame(FRAME);
            rest(&mut window);
            let mut taken = left + right + rect(&window, "search-all")[2];
            if window.find("fold").is_some() {
                taken += rect(&window, "fold")[2];
            }
            assert!(wide - taken >= 48.0, "{wide} {left} {right}: {taken}");
        }
    }
}

#[test]
fn the_field_at_the_top_opens_what_finds_everything() {
    for size in SIZES {
        let mut window = window(size, false, settings);
        rest(&mut window);
        window.click("search-all");
        window.frame(FRAME);
        assert!(window.state.palette.is_some(), "{size:?}");
    }
}

pub(super) fn scene_named(name: &str) -> fn(&mut State) {
    let scene = scenes::ALL.iter().find(|(own, _)| *own == name);
    scene.expect("a scene").1
}

/// Nothing that scrolls is seen cut in half below the glass, and the end of a page is not faded.
#[test]
fn a_page_fades_away_under_the_glass_and_nowhere_else() {
    for scene in ["library", "settings", "help", "queue"] {
        let mut window = window((480.0, 700.0), false, scene_named(scene));
        rest(&mut window);
        for _ in 0..20 {
            window.wheel(240.0, 300.0, -500.0);
            rest(&mut window);
        }
        let [_, y, _, height] = rect(&window, "under-glass");
        let [_, top, _, high] = window.state.look().page();
        assert!((y + height - top - high).abs() < 0.5, "{scene}");
        let last = window
            .elements()
            .iter()
            .filter(|el| el.text.is_some() && el.visible[2] > 0.0 && el.visible[3] > 0.0)
            .filter(|el| el.scrolled[1] > 0.0)
            .map(|el| el.visible[1] + el.visible[3])
            .fold(0.0, f32::max);
        assert!(
            last > y - 60.0 && last <= y + 0.5,
            "{scene}: {last} and {y}"
        );
    }
    // The foot of a page is not faded, and at the side the places cover nothing.
    for (scene, size) in [("download-audio", (480.0, 700.0)), ("library", SIZES[0])] {
        let window = window(size, false, scene_named(scene));
        assert_eq!(window.find("under-glass"), None, "{scene}");
    }
}

/// Both programs have the defaults written down, since the window opens before the core speaks.
#[test]
fn the_window_starts_with_the_look_of_a_new_installation() {
    let core = include_str!("../../../../core/settings.blood");
    let own = crate::theme::appearance();
    // The usual one of some words stands first, and that of a number between its two ends.
    for (name, value) in [
        ("style", own.style),
        ("contrast", own.contrast),
        ("motion", own.motion),
        ("density", own.density),
        ("startPage", own.start_page),
        ("backdrop", own.backdrop),
        ("navigation", own.navigation),
    ] {
        let line = format!("one_of(look, \"{name}\", [\"{value}\"");
        assert!(core.contains(&line), "{line}");
    }
    for (name, low, value) in [("glass", 0, own.glass), ("scale", 80, own.scale)] {
        let line = format!("count_in(look, \"{name}\", {low}, {value}, ");
        assert!(core.contains(&line), "{line}");
    }
    assert!(core.contains(&format!("bool_at(look, \"labels\") ?? {}", own.labels)));
    assert!(core.contains(&format!("ACCENT: str = \"{}\"", own.accent)));
}

/// The menu of a row goes with the row. Were it still open for the window, Escape would not reach
/// a message, and it would be there again with the row.
#[test]
fn a_menu_goes_with_its_row_and_the_keyboard_stays() {
    let mut window = window(SIZES[0], false, scene_named("queue"));
    rest(&mut window);
    window.click("more/d5");
    rest(&mut window);
    assert!(window.state.menu.is_some());
    window.update(|state, tx| {
        state.apply(Event::Queue(Queue::default()), tx);
    });
    rest(&mut window);
    assert_eq!(window.state.menu, None);
    let elements = window.elements();
    let focused = elements.iter().find(|el| el.focused);
    assert_eq!(focused.and_then(|el| el.key.as_deref()), Some("places/1"));
}

/// Seconds go by, and the window is drawn as it wants to be.
fn wait(window: &mut Runtime<State>, seconds: u32) {
    for _ in 0..seconds * 10 {
        window.frame(0.1);
    }
}

/// Nobody has to be quick to press the button on it or to read it to its end
/// (<https://www.w3.org/WAI/WCAG22/Understanding/timing-adjustable.html>).
#[test]
fn a_message_stays_while_it_is_pointed_at_or_has_the_keyboard() {
    for keyboard in [false, true] {
        let mut window = window(SIZES[0], false, settings);
        window.update(|state, tx| state.say("No.", tx));
        rest(&mut window);
        let [x, y, width, height] = rect(&window, "message");
        if keyboard {
            window.update(|_, tx| tx.focus("message/dismiss", true));
        } else {
            window.pointer_move(x + width * 0.3, y + height * 0.5);
        }
        wait(&mut window, 30);
        assert!(window.state.notice_shown, "keyboard {keyboard}");
        if keyboard {
            window.update(|_, tx| tx.focus("places/0", true));
        } else {
            window.pointer_move(x, 10.0);
        }
        wait(&mut window, 6);
        assert!(!window.state.notice_shown, "keyboard {keyboard}");
        assert_eq!(window.next_wake(), None);
    }
}

/// The second one comes to where the pointer or the keyboard is already.
#[test]
fn a_message_that_follows_another_stays_as_long_as_that_one() {
    for (keyboard, reset) in [(false, false), (true, false), (false, true), (true, true)] {
        let mut window = window(SIZES[0], false, settings);
        window.update(|state, tx| state.say("No.", tx));
        rest(&mut window);
        let [x, y, width, height] = rect(&window, "message");
        if keyboard {
            window.update(|_, tx| tx.focus("message/dismiss", true));
        } else {
            window.pointer_move(x + width * 0.3, y + height * 0.5);
        }
        wait(&mut window, 1);
        window.update(|state, tx| {
            if reset {
                state.reset(SettingsPart::Appearance, tx);
            } else {
                state.say("No again.", tx);
            }
        });
        wait(&mut window, 30);
        assert!(window.state.notice_shown, "keyboard {keyboard}");
        if keyboard {
            window.update(|_, tx| tx.focus("places/0", true));
        } else {
            window.pointer_move(x, 10.0);
        }
        wait(&mut window, 6);
        assert!(!window.state.notice_shown, "keyboard {keyboard}");
    }
}

/// The message offers it for a while, and the menu of the settings until something else is changed.
#[test]
fn the_way_back_from_a_reset_outlives_its_message() {
    let undoes = |window: &mut Runtime<State>| {
        window.click("settings/more");
        rest(window);
        let shown = window.elements().into_iter();
        let mut lines = shown.filter(|el| el.role == "menuitem");
        let offered = lines.any(|el| el.label.as_deref() == Some("Undo the reset"));
        if !offered {
            press(window, Key::Escape, false);
        }
        offered
    };
    let mut window = window(SIZES[0], false, settings);
    let before = scenes::settings().settings;
    assert!(!undoes(&mut window));
    window.update(|state, tx| state.reset(SettingsPart::Appearance, tx));
    wait(&mut window, 8);
    assert!(window.state.notice_shown, "it has a button");
    assert!(window.state.offers_undo);
    window.update(|state, tx| state.say("Something else.", tx));
    assert!(!window.state.offers_undo, "another message offers its own");
    wait(&mut window, 60);
    assert!(!window.state.notice_shown);
    assert_eq!(window.next_wake(), None);
    assert!(undoes(&mut window));
    window.click("settings/more/0");
    rest(&mut window);
    assert_eq!(sent(&window).last(), Some(&Msg::SetSettings(before)));
    assert!(!undoes(&mut window));

    let changes: [fn(&mut State); 2] = [State::fold, |state| {
        crate::screens::settings::ask_to_reset(state);
        state.answer(true);
    }];
    for change in changes {
        window.update(|state, tx| state.reset(SettingsPart::Appearance, tx));
        window.update(|state, _| change(state));
        assert!(!window.state.notice_shown, "its message goes with it");
        assert!(
            !undoes(&mut window),
            "it would take back more than the reset"
        );
    }
}

/// The name beside a sign is that of the place under the pointer, and goes with the pointer.
#[test]
fn the_name_of_a_place_follows_the_pointer() {
    let bare = |state: &mut State| {
        settings(state);
        state.fold();
    };
    for size in [SIZES[0], SIZES[2]] {
        let mut window = window(size, false, bare);
        rest(&mut window);
        for (at, page) in [(0, Page::Download), (1, Page::Queue), (4, Page::Help)] {
            let (x, y) = window.find(&format!("places/{at}")).unwrap();
            window.pointer_move(x, y);
            window.frame(FRAME);
            assert_eq!(window.state.pointed, Some(page), "{size:?}");
            let hint = format!("hint/{}", page.name());
            assert!(window.find(&hint).is_some(), "{size:?}");
        }
        window.pointer_move(size.0 * 0.5, 80.0);
        window.frame(FRAME);
        assert_eq!(window.state.pointed, None, "{size:?}");
    }
}

#[test]
fn a_name_that_is_there_is_not_shown_twice() {
    let mut window = window(SIZES[0], false, settings);
    rest(&mut window);
    let (x, y) = window.find("places/1").unwrap();
    window.pointer_move(x, y);
    press(&mut window, Key::Command('3'), true);
    rest(&mut window);
    assert_eq!(window.state.pointed, Some(Page::Queue));
    assert_eq!(window.find("hint/Queue"), None);
}

/// One Escape closes one thing, and what lies on top goes first.
#[test]
fn escape_closes_a_menu_before_a_message() {
    let mut window = window(SIZES[0], false, scene_named("queue"));
    window.update(|state, tx| state.say("No.", tx));
    rest(&mut window);
    window.click("more/d5");
    rest(&mut window);
    press(&mut window, Key::Escape, false);
    assert!(window.state.menu.is_none() && window.state.notice_shown);
    press(&mut window, Key::Escape, false);
    assert!(!window.state.notice_shown);
}

/// What stands beside the button changes with what is chosen in its menu, and the menu stays.
#[test]
fn a_menu_stays_when_only_its_place_changes() {
    let mut window = window(SIZES[0], false, scene_named("library-filters"));
    rest(&mut window);
    if window.state.menu.is_none() {
        window.click("filter");
        rest(&mut window);
    }
    window.update(|state, tx| {
        let mut library = Library::clone(&state.core.library);
        library.filter = Filter::default();
        state.apply(Event::Library(library), tx);
    });
    rest(&mut window);
    assert_eq!(window.state.menu.as_deref(), Some("filter"));
    let elements = window.elements();
    let focused = elements.iter().find(|el| el.focused).expect("a focus");
    assert!(focused.path.contains("filter%2F"), "{}", focused.path);
}
