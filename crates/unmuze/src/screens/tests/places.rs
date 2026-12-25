//! Where things stand at the sizes that a window can have.

use super::*;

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
    let runtime = open("playlist", size);
    let width = |key: &str| by_key(&runtime, key).unwrap().rect[2];
    assert!(width("preset") > 300.0, "{}", width("preset"));

    let runtime = open("download-returning", size);
    let [first, second] = ["lately/r0", "lately/r1"].map(|key| by_key(&runtime, key).unwrap());
    assert!(first.rect[2] > 300.0, "{:?}", first.rect);
    assert!(second.rect[1] >= first.rect[1] + first.rect[3]);

    let runtime = open("queue", size);
    assert!(!texts(&runtime).iter().any(|text| text == "Downloading"));
}

/// However much is asked, the button is at the foot of the page, and the page goes by above it.
#[test]
fn the_button_is_always_at_the_foot_of_the_page() {
    for (scene, size) in [
        ("download-video", (1120.0, 760.0)),
        ("download-video", (507.0, 373.0)),
        ("download-more", (1600.0, 960.0)),
        ("playlist-5000", (760.0, 560.0)),
    ] {
        let mut runtime = open(scene, size);
        let page = runtime.state.look().page();
        let act = by_key(&runtime, "act").unwrap().rect;
        assert!(act[0] >= page[0] && act[0] + act[2] <= page[0] + page[2]);
        assert!(act[1] > size.1 * 0.5 && act[1] + act[3] <= page[1] + page[3]);
        runtime.wheel(size.0 * 0.6, size.1 * 0.4, -400.0);
        settle(&mut runtime);
        assert_eq!(by_key(&runtime, "act").unwrap().rect, act, "{scene}");
    }
}

#[test]
fn both_columns_about_one_link_end_at_the_same_line() {
    for scene in ["download-audio", "download-video", "download-german"] {
        let mut runtime = open(scene, (1120.0, 760.0));
        runtime.state.pages.further = false;
        runtime.invalidate();
        settle(&mut runtime);
        let even = |runtime: &Runtime<State>| {
            let end = |key: &str| {
                let [_, y, _, height] = by_key(runtime, key).unwrap().rect;
                y + height
            };
            let [left, right] = [end("further"), end("file")];
            assert!((left - right).abs() < 1.0, "{scene}: {left} and {right}");
        };
        even(&runtime);
        // A source with one quality alone.
        let mut draft = Draft::clone(&runtime.state.core.draft);
        draft.options.presets.truncate(1);
        hear(&mut runtime, Event::Draft(draft));
        settle(&mut runtime);
        even(&runtime);
    }
}

#[test]
fn no_card_is_stretched_to_an_empty_one() {
    let height = |runtime: &Runtime<State>, key: &str| by_key(runtime, key).unwrap().rect[3];
    let mut runtime = open("download-audio", (1120.0, 760.0));
    // The cover takes what the short title leaves.
    let long = open("download-video", (1120.0, 760.0));
    assert!(height(&runtime, "cover") > height(&long, "cover") + 10.0);

    let file = |runtime: &Runtime<State>| by_key(runtime, "file").unwrap().rect[1];
    let before = file(&runtime);
    runtime.click("further");
    settle(&mut runtime);
    let after = file(&runtime);
    assert!((before - after).abs() < 1.0, "from {before} to {after}");
}

#[test]
fn audio_and_video_take_the_same_height() {
    let height = |scene| {
        by_key(&open(scene, (1120.0, 760.0)), "presets")
            .unwrap()
            .rect[3]
    };
    let [audio, video] = [height("download-audio"), height("download-video")];
    assert!((audio - video).abs() < 1.0, "{audio} and {video}");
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
