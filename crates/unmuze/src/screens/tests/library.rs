//! The library: its filters, its keys and what leaves it.

use unmuze_link::protocol::{Library, Platform};

use super::*;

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
    // Not at one of the others, nor at a button of one.
    assert!(
        stops[3..].iter().all(|stop| !stop.contains("/r")),
        "{stops:?}"
    );
}

/// Beside that there is no room for anything else but in cut words.
#[test]
fn a_tile_of_a_file_that_is_gone_says_that_alone() {
    let texts = texts(&open("library-tiles", (760.0, 1600.0)));
    let gone = texts
        .iter()
        .position(|text| text == "File is gone")
        .unwrap();
    assert_eq!(texts[gone - 1], "How paper is made");
    assert!(!texts.contains(&"Workshop Diaries".into()), "{texts:?}");
}

#[test]
fn a_menu_opens_with_the_keyboard_at_its_first_line() {
    let mut runtime = open("library", (1120.0, 760.0));
    runtime.click("more/r2");
    settle(&mut runtime);
    assert_eq!(focused(&runtime), "more/r2/0");
    // The filter opens at what holds.
    for (platform, at) in [(None, 0), (Some(Platform::SoundCloud), 2)] {
        let mut runtime = open("library", (1120.0, 760.0));
        let mut library = Library::clone(&runtime.state.core.library);
        library.filter.platform = platform;
        hear(&mut runtime, Event::Library(library));
        runtime.click("filter");
        settle(&mut runtime);
        assert_eq!(focused(&runtime), format!("platform/{at}"));
    }
}

/// The arrows go on from what holds.
#[test]
fn a_list_opens_with_the_keyboard_at_its_chosen_line() {
    let mut runtime = open("download-video", (1120.0, 760.0));
    let mut draft = fixtures::draft_single(1, Mode::Video);
    draft.options.format = draft
        .options
        .formats
        .get(1)
        .map(|format| format.value.clone());
    assert!(draft.options.format.is_some());
    hear(&mut runtime, Event::Draft(draft));
    runtime.update(|state, _| state.pages.further = true);
    settle(&mut runtime);
    runtime.click("exact");
    settle(&mut runtime);
    // The first line leaves it to the quality.
    assert_eq!(focused(&runtime), "exact/2");
}

/// A record of an old version can be without its link.
#[test]
fn a_file_that_is_gone_is_only_offered_again_where_its_link_is_known() {
    for known in [true, false] {
        let mut runtime = open("library", (1120.0, 760.0));
        let mut library = fixtures::library(12, Grouping::None);
        let records = &mut library.groups[0].records;
        let gone = records.iter_mut().find(|record| record.missing).unwrap();
        gone.has_source = known;
        let id = gone.id.clone();
        hear(&mut runtime, Event::Library(library));
        assert_eq!(by_key(&runtime, &format!("again/{id}")).is_some(), known);
        let row = format!("record/{id}");
        runtime.update(move |_, tx| tx.focus(row, true));
        runtime.frame(1.0 / 60.0);
        press(&mut runtime, Key::Enter);
        let again = known.then_some(Msg::UseRecord { id });
        assert_eq!(sent(&runtime), again.into_iter().collect::<Vec<_>>());
    }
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
fn the_library_is_only_cleared_after_a_yes() {
    for (answer, then) in [("ask/no", vec![]), ("ask/yes", vec![Msg::ClearLibrary])] {
        let mut runtime = open("library-clear", (1120.0, 900.0));
        runtime.click(answer);
        assert_eq!(sent(&runtime), then);
    }
}

/// Its last record can be gone, and what is not shown could not be taken back.
#[test]
fn a_filter_that_holds_is_shown_also_where_nothing_is_left_to_choose() {
    for holds in [false, true] {
        let mut runtime = open("library", (1120.0, 760.0));
        let mut library = Library::clone(&runtime.state.core.library);
        library.platforms.truncate(1);
        library.from_playlists = 0;
        library.filter.platform = holds.then_some(Platform::TikTok);
        library.filter.playlist = holds.then_some(true);
        hear(&mut runtime, Event::Library(library));
        runtime.click("filter");
        settle(&mut runtime);
        for key in ["platform/0", "saves/0"] {
            assert_eq!(by_key(&runtime, key).is_some(), holds, "{key}");
        }
    }
}

#[test]
fn one_is_not_said_like_many() {
    for (count, said) in [
        (1, ["1 download", "1 file gone"]),
        (2, ["2 downloads", "2 files gone"]),
    ] {
        let mut runtime = open("library", (1120.0, 760.0));
        let mut library = Library::clone(&runtime.state.core.library);
        (library.total, library.shown, library.missing) = (count, count, count);
        hear(&mut runtime, Event::Library(library));
        let texts = texts(&runtime);
        for words in said {
            assert!(texts.contains(&words.into()), "{words} in {texts:?}");
        }
    }
}

#[test]
fn every_choice_of_the_filter_asks_for_what_it_says() {
    let dates = [
        ("Any time", DateRange::All),
        ("Today", DateRange::Today),
        ("Past week", DateRange::Week),
        ("Past month", DateRange::Month),
    ];
    let grouping = [
        ("Nothing", Grouping::None),
        ("Date", Grouping::Date),
        ("Source", Grouping::Platform),
        ("Playlist", Grouping::Playlist),
    ];
    let dates = dates.map(|(label, dates)| {
        (
            "dates",
            label,
            Filter {
                dates,
                ..Filter::default()
            },
        )
    });
    let grouping = grouping.map(|(label, grouping)| {
        (
            "grouping",
            label,
            Filter {
                grouping,
                ..Filter::default()
            },
        )
    });
    let saves = [
        ("All", None),
        ("Playlists", Some(true)),
        ("Singles", Some(false)),
    ];
    let saves = saves.map(|(label, playlist)| {
        (
            "saves",
            label,
            Filter {
                playlist,
                ..Filter::default()
            },
        )
    });
    for (group, label, wanted) in dates.into_iter().chain(grouping).chain(saves) {
        let mut runtime = open("library-filters", (1120.0, 760.0));
        let mut library = Library::clone(&runtime.state.core.library);
        library.filter = Filter::default();
        hear(&mut runtime, Event::Library(library));
        settle(&mut runtime);
        let elements = runtime.elements();
        let ours = |one: &&ElementInfo| {
            one.key
                .as_deref()
                .is_some_and(|key| key.starts_with(&format!("{group}/")))
        };
        let line = elements
            .iter()
            .filter(ours)
            .find(|one| {
                let [x, y, width, height] = one.rect;
                elements.iter().any(|text| {
                    let [left, top, ..] = text.rect;
                    text.text.as_deref() == Some(label)
                        && (x..x + width).contains(&left)
                        && (y..y + height).contains(&top)
                })
            })
            .unwrap();
        runtime.click(line.key.as_deref().unwrap());
        let set = match &sent(&runtime)[..] {
            [Msg::SetFilter(filter)] => filter.clone(),
            [] => Filter::default(),
            other => panic!("{other:?}"),
        };
        assert_eq!(set, wanted, "{group}: {label}");
    }
}
