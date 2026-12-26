//! Where things stand at the sizes that a window can have.

use crate::theme::ratio;

use std::collections::BTreeMap;

use rune::rune_json::Value;

use super::*;
use crate::type_scale;

#[test]
fn the_side_stays_beside_the_page_while_downloads_run() {
    for size in SIZES {
        let mut runtime = open("download-audio", size);
        hear(&mut runtime, Event::Queue(scenes::running(1)));
        settle(&mut runtime);
        let field = by_key(&runtime, "clear").unwrap().rect;
        assert!(field[0] + field[2] <= size.0);
        if let Some(side) = by_key(&runtime, "side") {
            let [x, _, width, _] = side.rect;
            assert!(x + width < field[0], "{size:?}");
        }
    }
}

/// Large text makes the smallest window this narrow.
#[test]
fn a_narrow_window_cuts_no_button_and_no_word_of_its_own() {
    let size = (507.0, 900.0);
    let mut runtime = open("playlist", size);
    runtime.click("form");
    settle(&mut runtime);
    let width = |key: &str| by_key(&runtime, key).unwrap().rect[2];
    assert!(width("presets") > 300.0, "{}", width("presets"));

    let runtime = open("download-returning", size);
    let [first, second] = ["lately/r0", "lately/r1"].map(|key| by_key(&runtime, key).unwrap());
    assert!(first.rect[2] > 300.0, "{:?}", first.rect);
    assert!(second.rect[1] >= first.rect[1] + first.rect[3]);

    let runtime = open("queue", size);
    assert!(!texts(&runtime).iter().any(|text| text == "Downloading"));
}

/// The window is as narrow as this beside another one.
#[test]
fn what_is_said_of_a_quality_of_a_playlist_is_not_cut() {
    let runtime = open("playlist", (1000.0, 700.0));
    for words in ["MP3, plays everywhere", "WAV, uncompressed", "Chapters"] {
        let elements = runtime.elements();
        let shown = elements.iter().find(|el| el.text.as_deref() == Some(words));
        let shown = shown.unwrap_or_else(|| panic!("no {words}")).rect[2];
        let whole = widths(type_scale::SECOND, &[words])[0];
        assert!(shown >= whole, "{words} is {whole} wide and has {shown}");
    }
}

/// The choices about a playlist are longer than a small window, and stood over all of its items.
#[test]
fn a_narrow_window_begins_with_the_items_of_a_playlist() {
    for size in [(480.0, 560.0), (507.0, 900.0), (760.0, 560.0)] {
        let mut runtime = open("playlist", size);
        let place = |runtime: &Runtime<State>, key: &str| by_key(runtime, key).map(|el| el.rect);
        let foot = place(&runtime, "act").unwrap()[1];
        let [_, y, _, height] = place(&runtime, "entry/2").unwrap();
        assert!(
            y + height < foot,
            "{size:?}: the second ends at {}",
            y + height
        );
        assert!(place(&runtime, "folder").is_none());

        runtime.click("form");
        settle(&mut runtime);
        assert!(place(&runtime, "folder").is_some() && place(&runtime, "presets").is_some());
        runtime.click("form");
        settle(&mut runtime);

        let [_, link, _, high] = place(&runtime, "link/field").unwrap();
        for _ in 0..6 {
            runtime.wheel(size.0 * 0.5, foot - 20.0, -200.0);
            runtime.frame(1.0 / 60.0);
        }
        settle(&mut runtime);
        assert!(place(&runtime, "entry/12").is_some(), "{size:?}");
        let [_, all, _, _] = place(&runtime, "all").unwrap();
        assert!(
            all >= link + high && all < link + high + 24.0,
            "{size:?}: {all}"
        );
    }
}

/// Without a folder nothing can start, and the only way to one must not be folded away.
#[test]
fn the_choices_are_open_while_there_is_no_folder() {
    let mut runtime = open("playlist", (507.0, 900.0));
    let mut draft = Draft::clone(&runtime.state.core.draft);
    draft.options.output_dir.clear();
    hear(&mut runtime, Event::Draft(draft));
    settle(&mut runtime);
    assert!(by_key(&runtime, "folder").is_some());
}

#[test]
fn the_button_and_the_link_are_always_in_sight() {
    for size in SIZES {
        for scene in ["download-more", "playlist-5000", "download-german"] {
            let mut runtime = open(scene, size);
            let place = |runtime: &Runtime<State>| {
                ["link", "start"].map(|key| by_key(runtime, key).unwrap().rect)
            };
            let before = place(&runtime);
            for [_, y, _, height] in before {
                assert!(y >= 0.0 && y + height <= size.1, "{scene} at {size:?}: {y}");
            }
            for _ in 0..20 {
                runtime.wheel(size.0 * 0.5, size.1 * 0.5, -200.0);
                runtime.frame(1.0 / 60.0);
            }
            settle(&mut runtime);
            assert_eq!(place(&runtime), before, "{scene} at {size:?}");
        }
    }
}

#[test]
fn more_options_and_the_other_kind_move_nothing_above_them() {
    let mut runtime = open("download-video", (1120.0, 760.0));
    let place = |runtime: &Runtime<State>, keys: &[&str]| -> Vec<[f32; 4]> {
        let place = |key: &&str| by_key(runtime, key).unwrap().rect;
        keys.iter().map(place).collect()
    };
    let form = ["cover", "mode", "presets", "file", "further", "act"];
    let before = place(&runtime, &form);
    runtime.click("further");
    settle(&mut runtime);
    assert!(by_key(&runtime, "extras").is_some());
    assert_eq!(place(&runtime, &form), before);

    let above = ["cover", "mode", "act"];
    let before = place(&runtime, &above);
    let audio = fixtures::draft_single(1, Mode::Audio);
    hear(&mut runtime, Event::Draft(audio));
    settle(&mut runtime);
    assert_eq!(place(&runtime, &above), before);
}

#[test]
fn the_field_keeps_its_place_whatever_is_said_below_it() {
    for size in SIZES {
        let place = |scene| by_key(&open(scene, size), "link/field").unwrap().rect;
        let empty = place("download-empty");
        for scene in [
            "download-typed",
            "download-unsupported",
            "download-failed",
            "download-blocked",
            "download-sent",
            "download-returning",
        ] {
            assert_eq!(place(scene), empty, "{scene} at {size:?}");
        }
    }
}

#[test]
fn a_look_up_that_went_wrong_can_be_tried_again_and_a_refused_link_cannot() {
    let mut runtime = open("download-failed", (1120.0, 760.0));
    runtime.click("again");
    assert_eq!(sent(&runtime), [Msg::Inspect]);
    let runtime = open("download-blocked", (1120.0, 760.0));
    assert!(by_key(&runtime, "again").is_none());
    assert!(by_key(&runtime, "another").is_some());
}

#[test]
fn the_columns_of_the_qualities_are_aligned() {
    let runtime = open("download-video", (1120.0, 760.0));
    let elements = runtime.elements();
    let ends: Vec<f32> = ["512 MB", "about 64 MB", "128 MB"]
        .iter()
        .map(|size| {
            let mut all = elements.iter();
            let one = all.find(|element| element.text.as_deref() == Some(size));
            let [x, _, width, _] = one.unwrap().rect;
            x + width
        })
        .collect();
    let row = by_key(&runtime, "presets").unwrap().rect;
    for end in ends {
        assert!((end - row[0] - row[2]).abs() < 1.0, "{end} and {row:?}");
    }
}

/// Large text in the smallest window leaves 507 by 373 points, and less is possible beside others.
#[test]
fn a_menu_stays_in_the_window_and_its_last_line_can_be_pressed() {
    for (scene, menu, last) in [
        ("queue-menu", "more/d0", "more/d0/4"),
        ("library-filters", "filter", "grouping/3"),
        ("download-exact", "exact", "exact/4"),
    ] {
        for size in [(507.0, 373.0), (480.0, 300.0), (760.0, 560.0)] {
            let mut runtime = open(scene, size);
            press(&mut runtime, Key::Escape);
            runtime.update(|_, tx| tx.scroll_into_view(menu));
            settle(&mut runtime);
            runtime.click(menu);
            settle(&mut runtime);
            let list = by_key(&runtime, &format!("{menu}/list"));
            let [x, y, width, height] = list.expect(scene).rect;
            let inside = x >= 0.0 && x + width <= size.0 && y >= 0.0 && y + height <= size.1;
            assert!(inside, "{scene} at {size:?}: {:?}", [x, y, width, height]);
            runtime.update(|_, tx| tx.scroll_into_view(last));
            settle(&mut runtime);
            let [_, line, _, high] = by_key(&runtime, last).unwrap().rect;
            assert!(
                line >= y && line + high <= y + height,
                "{scene} at {size:?}: the last is at {line}, the menu from {y} to {}",
                y + height
            );
            runtime.click(last);
            assert_eq!(sent(&runtime).len(), 1, "{scene} at {size:?}");
            // More than one filter can be asked for.
            let open = runtime.state.menu.is_some();
            assert_eq!(open, menu == "filter", "{scene} at {size:?}");
        }
    }
}

/// Large text in the smallest window: what a page is for, and what to do next, without scrolling.
#[test]
fn a_page_with_nothing_on_it_says_so_in_the_lowest_window() {
    for (scene, words) in [
        ("queue-empty", ["Nothing in the queue", "Add a link"]),
        ("library-empty", ["Nothing saved yet", "Add a link"]),
        ("library-no-match", ["No match", "Reset filters"]),
        ("download-empty", ["Paste a link to save it", "Paste"]),
        ("download-failed", ["Paste a link to save it", "Try again"]),
    ] {
        let runtime = open(scene, (507.0, 373.0));
        let foot = by_key(&runtime, "places/0").unwrap().rect[1];
        for word in words {
            let elements = runtime.elements();
            let shown = elements.iter().find(|el| el.text.as_deref() == Some(word));
            let [_, y, _, height] = shown.unwrap_or_else(|| panic!("{scene}: {word}")).rect;
            assert!(
                y + height <= foot,
                "{scene}: {word} ends at {}, the page at {foot}",
                y + height
            );
        }
    }
}

/// The foot of the page neither covers a menu nor takes what is pressed in it.
#[test]
fn a_menu_that_reaches_over_the_foot_can_be_pressed_there() {
    let mut runtime = open("download-exact", (1120.0, 760.0));
    let [_, foot, _, _] = by_key(&runtime, "act").unwrap().rect;
    let [x, y, width, height] = by_key(&runtime, "exact/4").unwrap().rect;
    assert!(y + height > foot, "{y} is over the foot at {foot}");
    let (x, y) = (x + width * 0.5, y + height - 4.0);
    runtime.pointer_move(x, y);
    runtime.frame(1.0 / 60.0);
    runtime.pointer_down(x, y);
    runtime.frame(1.0 / 60.0);
    runtime.pointer_up(x, y);
    runtime.frame(1.0 / 60.0);
    assert!(
        matches!(&*sent(&runtime), [Msg::SetFormat { id: Some(_) }]),
        "{:?}",
        sent(&runtime)
    );
}

/// The link, the name, the choices and the button end at one line, however wide the window is.
#[test]
fn the_rows_of_a_playlist_keep_to_the_columns_below_them() {
    for size in [(1120.0, 760.0), (1600.0, 1000.0), (2400.0, 1200.0)] {
        let runtime = open("playlist", size);
        let end = |key: &str| {
            let [x, _, width, _] = by_key(&runtime, key).unwrap().rect;
            x + width
        };
        let choices = end("choices");
        for key in ["act", "link/field"] {
            assert!((end(key) - choices).abs() < 1.0, "{key} at {size:?}");
        }
        let name = runtime
            .elements()
            .into_iter()
            .find(|element| element.text.as_deref() == Some("Songs for a long train ride"));
        let [name, ..] = name.unwrap().rect;
        let [left, ..] = by_key(&runtime, "choices").unwrap().rect;
        assert!((name - left).abs() < 1.0, "{name} and {left} at {size:?}");
    }
}

/// What a screen reader is told of `key`: what it is, and whether it is on.
pub(super) fn told(runtime: &Runtime<State>, key: &str) -> (String, bool) {
    let tree = runtime.accessibility_json();
    let mut left = vec![&tree];
    while let Some(node) = left.pop() {
        if node["key"] == key {
            let states = node["states"].as_array().unwrap();
            let on = states.iter().any(|state| *state == "checked");
            assert!(on || states.iter().any(|state| *state == "unchecked"));
            return (node["role"].as_str().unwrap().to_owned(), on);
        }
        left.extend(node["children"].as_array().into_iter().flatten());
    }
    panic!("nothing is said of {key}")
}

/// What can be on or off says which, and of what excludes each other one is on at most.
#[test]
fn every_choice_says_whether_it_holds() {
    let mut met = BTreeMap::new();
    for (scene, _) in fixtures::SCENES {
        let tree = open(scene, (1120.0, 760.0)).accessibility_json();
        let mut left = vec![&tree];
        while let Some(node) = left.pop() {
            let has = |node: &Value, state: &str| {
                let mut states = node["states"].as_array().into_iter().flatten();
                states.any(|one| *one == state)
            };
            let role = node["role"].as_str().unwrap_or_default();
            if ["switch", "check-box", "radio-button", "list-box-option"].contains(&role) {
                let all = ["checked", "unchecked", "mixed", "selected", "unselected"];
                let says = all.into_iter().any(|state| has(node, state));
                assert!(says, "{scene}: {} says nothing", node["key"]);
                *met.entry(role.to_owned()).or_insert(0) += 1;
            }
            let inside = node["children"].as_array().into_iter().flatten();
            let radios = inside.clone().filter(|one| one["role"] == "radio-button");
            let on = radios.filter(|one| has(one, "checked")).count();
            assert!(on < 2, "{scene}: {on} in {}", node["key"]);
            left.extend(inside);
        }
    }
    assert_eq!(met.len(), 4, "{met:?}");
}

#[test]
fn a_switch_looks_and_reads_as_what_holds() {
    for dark in [false, true] {
        let place = |on: bool| {
            let mut runtime = open_in("playlist", (1120.0, 760.0), dark);
            let mut draft = Draft::clone(&runtime.state.core.draft);
            draft.options.playlist_folder = on;
            hear(&mut runtime, Event::Draft(draft));
            settle(&mut runtime);
            assert_eq!(told(&runtime, "own-folder"), ("switch".into(), on));
            let [x, y, width, height] = by_key(&runtime, "own-folder").unwrap().rect;
            assert!(width >= 24.0 && height >= 24.0);
            let inside: Vec<_> = runtime
                .elements()
                .into_iter()
                .filter(|element| {
                    let [left, top, _, high] = element.rect;
                    left >= x && left < x + width && top >= y && top + high < y + height
                })
                .collect();
            let [track, knob] = &inside[..] else {
                panic!("{inside:?}")
            };
            let ground = runtime.state.look().sheet();
            let seen = ratio(track.effective_fill.unwrap(), ground);
            assert!(seen >= 3.0, "{seen} {on} {dark}");
            knob.rect[0] - x
        };
        assert!(place(true) > place(false) + 10.0);
    }
}

/// The figures give way first, one column after the other.
#[test]
fn a_title_in_the_queue_has_room_in_every_width() {
    for width in (6_u16..20).map(|step| step * 80) {
        let runtime = open("queue", (width.into(), 760.0));
        let elements = runtime.elements();
        let title = elements.iter().find(|el| el.key.as_deref() == Some("said"));
        let room = title.unwrap().rect[2];
        assert!(room >= 150.0, "{room} in a window of {width}");
    }
}

/// A row keeps its columns through every state, and so they stand below each other.
#[test]
fn the_columns_of_the_queue_are_the_same_in_every_part() {
    for size in [(1120.0, 1200.0), (1600.0, 1200.0)] {
        let runtime = open("queue", size);
        let rect = |key: &str| by_key(&runtime, key).unwrap().rect;
        let end = |key: &str| rect(key)[0] + rect(key)[2];
        let last = end("cancel/d0");
        for button in ["cancel/d1", "remove/d3", "more/d5", "more/d6"] {
            assert!((end(button) - last).abs() < 1.0, "{button} at {size:?}");
        }
        let elements = runtime.elements();
        let format = |row: &str| {
            let [_, y, _, height] = rect(row);
            let there = |el: &&ElementInfo| {
                el.key.as_deref() == Some("format") && el.rect[1] > y && el.rect[1] < y + height
            };
            elements.iter().find(there).unwrap().rect[0]
        };
        let first = format("download/d3");
        for row in ["download/d4", "download/d5", "download/d6"] {
            assert!((format(row) - first).abs() < 1.0, "{row} at {size:?}");
        }
    }
}

/// Also those that are written from right to left.
#[test]
fn the_names_of_the_library_stand_below_each_other() {
    for size in SIZES {
        let runtime = open("library", size);
        let library = fixtures::library(4, Grouping::None);
        let elements = runtime.elements();
        let left: Vec<f32> = library.groups[0]
            .records
            .iter()
            .map(|record| {
                let name = |el: &&ElementInfo| el.text.as_deref() == Some(&*record.title);
                elements.iter().find(name).unwrap().rect[0]
            })
            .collect();
        assert!(
            left.iter().all(|x| (x - left[0]).abs() < 1.0),
            "{size:?}: {left:?}"
        );
    }
}

#[test]
fn a_file_that_is_gone_is_not_among_the_newest() {
    let mut runtime = open("download-returning", (1120.0, 760.0));
    let mut library = fixtures::library(3, Grouping::None);
    hear(&mut runtime, Event::Library(library.clone()));
    settle(&mut runtime);
    let title = library.groups[0].records[0].title.clone();
    assert!(texts(&runtime).contains(&title));
    library.groups[0].records[0].missing = true;
    hear(&mut runtime, Event::Library(library));
    settle(&mut runtime);
    assert!(!texts(&runtime).contains(&title));
}

#[test]
fn only_a_link_that_can_be_looked_up_is() {
    let mut runtime = open("download-empty", (1120.0, 760.0));
    for can_inspect in [true, false] {
        hear(
            &mut runtime,
            Event::Draft(Draft {
                can_inspect,
                ..fixtures::draft_typed()
            }),
        );
        settle(&mut runtime);
        let check = by_key(&runtime, "check").unwrap();
        assert_eq!(check.disabled, !can_inspect);
    }
}

/// The place that is open is read first.
#[test]
fn the_open_place_is_written_in_the_stronger_ink() {
    for dark in [false, true] {
        let mut runtime = open_in("library", (1120.0, 760.0), dark);
        settle(&mut runtime);
        let desk = runtime.state.look().desk();
        let ink = |name: &str| {
            let mut elements = runtime.elements().into_iter();
            let written =
                elements.find(|el| el.text.as_deref() == Some(name) && el.rect[0] < 200.0);
            ratio(written.unwrap().text_color.unwrap(), desk)
        };
        for other in ["Download", "Queue", "Settings", "Help"] {
            assert!(ink("Library") > ink(other) * 1.5, "{other} {dark}");
        }
    }
}

/// In the dark no shadow can be seen, and only the line tells a panel from the page.
#[test]
fn what_floats_has_a_line_around_it() {
    for dark in [false, true] {
        let mut runtime = open_in("library", (1120.0, 760.0), dark);
        press(&mut runtime, Key::Command('k'));
        settle(&mut runtime);
        let look = runtime.state.look();
        let panel = runtime.elements().into_iter().find(|element| {
            element.effective_fill == Some(look.raised()) && element.border_color.is_some()
        });
        let line = panel.expect("a line").border_color.unwrap();
        assert!(ratio(line, look.raised()) > 1.1, "{dark}");
    }
}

/// What is held in sight beside a long list, but does not fit, could never be reached.
#[test]
fn the_form_of_a_playlist_stays_in_sight_only_where_all_of_it_fits() {
    for height in [560.0, 640.0, 700.0, 760.0] {
        for more in [false, true] {
            let mut runtime = open("playlist", (1120.0, height));
            runtime.state.pages.further = more;
            runtime.invalidate();
            settle(&mut runtime);
            let top = |runtime: &Runtime<State>| by_key(runtime, "mode").unwrap().rect[1];
            let before = top(&runtime);
            runtime.wheel(400.0, 400.0, -200.0);
            settle(&mut runtime);
            let stays = before - top(&runtime) < 40.0;
            assert_eq!(stays, height >= 700.0 && !more, "{height}, {more}");
            if stays {
                let [_, y, _, own] = by_key(&runtime, "further").unwrap().rect;
                let [_, foot, _, _] = by_key(&runtime, "act").unwrap().rect;
                assert!(y + own <= foot, "{y} + {own} over {foot} at {height}");
            }
        }
    }
}

/// Without a key, Rune takes the second part of a row for the same one after the first is gone,
/// and hands it what is hovered, focused and half way to somewhere else.
#[test]
fn no_part_takes_over_what_belongs_to_another() {
    let sizes = [(480.0, 560.0), SIZES[0], SIZES[1], SIZES[2]];
    let mut runtime = open("queue", SIZES[0]);
    runtime.enable_key_warnings();
    let mut step = |size, change: &mut dyn FnMut(&mut State)| {
        runtime.set_viewport(size, 1.0);
        change(&mut runtime.state);
        runtime.invalidate();
        runtime.frame(1.0 / 60.0);
        let mut shifts = runtime.key_warnings().unwrap().iter();
        let shift = shifts.find(|shift| shift.contains("window/sheet"));
        assert_eq!(shift, None, "at {size:?}");
    };
    let fresh = |state: &mut State, fill: fn(&mut State)| {
        *state = State::new();
        state.bridge = Some(Bridge::off());
        fill(state);
    };

    let mut all = scenes::ALL.to_vec();
    // Each after another one of its page.
    all.sort_by_cached_key(|(_, fill)| {
        let mut state = State::new();
        fill(&mut state);
        state.page.name()
    });
    for size in sizes {
        for (_, fill) in &all {
            step(size, &mut |state| fresh(state, *fill));
        }
    }
    for (_, fill) in &all {
        step(sizes[3], &mut |state| fresh(state, *fill));
        for size in sizes {
            step(size, &mut |_| {});
        }
    }
    for size in sizes {
        for status in [
            Status::Waiting,
            Status::Checking,
            Status::Downloading,
            Status::Converting,
            Status::Completed,
            Status::Waiting,
            Status::Failed,
            Status::Cancelled,
        ] {
            step(size, &mut |state| {
                state.page = Page::Queue;
                scenes::put(state, Event::Queue(fixtures::queue(&[status])));
            });
        }
        for missing in [false, true, false] {
            step(size, &mut |state| {
                state.page = Page::Library;
                let mut library = fixtures::library(3, Grouping::None);
                library.groups[0].records[1].missing = missing;
                scenes::put(state, Event::Library(library));
            });
        }
    }
}
