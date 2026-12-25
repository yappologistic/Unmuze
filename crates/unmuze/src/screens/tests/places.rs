//! Where things stand at the sizes that a window can have.

use super::*;

#[test]
fn what_tells_of_the_downloads_covers_no_button() {
    let scenes = ["checking", "blocked", "audio"];
    let scenes = scenes.map(|state| format!("download-{state}"));
    for scene in scenes.iter().map(String::as_str).chain(["playlist-5000"]) {
        for size in SIZES {
            let mut runtime = open(scene, size);
            hear(&mut runtime, Event::Queue(scenes::running(1)));
            settle(&mut runtime);
            let free = by_key(&runtime, "activity").unwrap().rect[0];
            let field = by_key(&runtime, "clear").unwrap();
            // It comes under it when the page is scrolled.
            let head = runtime.elements().into_iter();
            let head = head.filter(|element| element.text.as_deref() == Some("Choose none"));
            for ElementInfo { rect, .. } in head.chain([field]) {
                assert!(rect[0] + rect[2] <= free, "{scene} at {size:?}: {rect:?}");
            }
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

#[test]
fn the_button_floats_only_where_the_page_goes_by_under_it() {
    let glass = |runtime: &Runtime<State>| by_key(runtime, "act").is_none();
    let mut runtime = open("download-video", (1120.0, 760.0));
    assert!(!glass(&runtime), "all is seen at once");
    let [_, y, _, height] = by_key(&runtime, "act").unwrap().rect;
    assert!(y + height <= 760.0, "it ends at {}", y + height);
    let [_, folder, _, high] = by_key(&runtime, "folder").unwrap().rect;
    assert!(folder + high < y);

    runtime.click("further");
    settle(&mut runtime);
    assert!(glass(&runtime), "the extras make the page longer");
    assert!(glass(&open("download-video", (1120.0, 600.0))), "low");
    // The lowest window that shows them all, with the most there can be.
    let mut open_wide = open("download-more", (1600.0, 960.0));
    let mut draft = Draft::clone(&open_wide.state.core.draft);
    draft.options.split_chapters = true;
    draft.options.subtitles = true;
    draft.options.subtitles_available = true;
    hear(&mut open_wide, Event::Draft(draft));
    settle(&mut open_wide);
    let [_, y, _, height] = by_key(&open_wide, "act").expect("all is seen").rect;
    assert!(y + height <= 960.0, "it ends at {}", y + height);
    assert!(glass(&open("download-video", (760.0, 760.0))), "narrow");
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

#[test]
fn the_cross_of_what_runs_now_ends_where_its_bar_does() {
    for size in SIZES {
        let runtime = open("queue-one", size);
        let end = |key: &str| {
            let [x, _, width, _] = by_key(&runtime, key).unwrap().rect;
            x + width
        };
        // The cross is 12 points wide in a button of 40.
        let cross = end("cancel/d0") - 14.0;
        assert!((cross - end("bar")).abs() < 1.0, "{cross}, {}", end("bar"));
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
