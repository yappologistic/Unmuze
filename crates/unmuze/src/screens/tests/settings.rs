//! What the settings offer, and what a press in them sends.

use std::collections::BTreeSet;

use unmuze_link::protocol::{Settings, Tools, Update, UpdateStage};

use super::*;
use crate::screens::settings::Section;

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

/// One button at most, and the one that helps.
#[test]
fn each_state_of_an_update_offers_the_one_thing_to_do() {
    for (stage, can_install, offers) in [
        (UpdateStage::Idle, true, Some("Check for updates")),
        (UpdateStage::Checking, true, Some("Check for updates")),
        (UpdateStage::Current, true, Some("Check for updates")),
        (UpdateStage::Failed, true, Some("Try again")),
        (UpdateStage::Available, true, Some("Install")),
        (UpdateStage::Available, false, Some("Open the page")),
        (UpdateStage::Downloading, true, None),
        (UpdateStage::Installed, true, Some("Restart")),
    ] {
        let mut runtime = open("settings-update", (1120.0, 760.0));
        let mut update = Update::clone(&runtime.state.core.update);
        assert_ne!(update.notes, "");
        (update.stage, update.can_install) = (stage, can_install);
        let notes = update.notes.clone();
        hear(&mut runtime, Event::Update(update));
        settle(&mut runtime);
        let texts = texts(&runtime);
        let all = [
            "Check for updates",
            "Try again",
            "Install",
            "Open the page",
            "Restart",
        ];
        let shown: Vec<&str> = all
            .into_iter()
            .filter(|one| texts.contains(&(*one).into()))
            .collect();
        assert_eq!(shown, Vec::from_iter(offers), "{stage:?}");
        assert_eq!(
            texts.contains(&notes),
            stage == UpdateStage::Available,
            "{stage:?}"
        );
        if let Some(check) = by_key(&runtime, "update/check") {
            assert_eq!(check.disabled, stage == UpdateStage::Checking);
        }
    }
}

#[test]
fn a_restart_says_what_becomes_of_the_downloads_where_there_are_some() {
    let kept = "The new version is in place. The downloads that still run begin again after it.";
    let lost = "The new version is in place. Restarting stops the downloads that still run.";
    for (active, library, said) in [
        (0, true, None),
        (0, false, None),
        (1, true, Some(kept)),
        (1, false, Some(lost)),
    ] {
        let mut runtime = open("settings-update", (760.0, 560.0));
        let mut settings = scenes::settings();
        settings.settings.keep_history = library;
        hear(&mut runtime, Event::Settings(settings));
        let mut update = Update::clone(&runtime.state.core.update);
        update.stage = UpdateStage::Installed;
        hear(&mut runtime, Event::Update(update));
        hear(&mut runtime, Event::Queue(scenes::running(active)));
        let texts = texts(&runtime);
        for one in [kept, lost] {
            assert_eq!(texts.contains(&one.into()), said == Some(one), "{one}");
        }
    }
}

#[test]
fn a_running_installation_of_the_tools_can_only_be_stopped() {
    let mut runtime = open("settings-tools", (1120.0, 760.0));
    let mut tools = Tools::clone(&runtime.state.core.tools);
    tools.installing = true;
    hear(&mut runtime, Event::Tools(tools));
    for key in ["tools/check", "tools/install"] {
        assert!(by_key(&runtime, key).is_none(), "{key}");
    }
    runtime.click("tools/cancel");
    assert_eq!(sent(&runtime), [Msg::CancelInstall]);
}

#[test]
fn a_switch_slides_and_with_less_motion_it_does_not() {
    for (chosen, slides) in [("full", true), ("reduced", false)] {
        let mut runtime = open("settings", (1120.0, 2400.0));
        *runtime.state.settings.section() = Section::Downloads;
        let mut view = scenes::settings();
        chosen.clone_into(&mut view.settings.appearance.motion);
        hear(&mut runtime, Event::Settings(view));
        settle(&mut runtime);
        runtime.click("metadata");
        let [left, top, _, height] = by_key(&runtime, "metadata").unwrap().rect;
        let mut seen = BTreeSet::new();
        for _ in 0..30 {
            runtime.frame(1.0 / 60.0);
            let handle = |one: &ElementInfo| {
                let [_, y, width, _] = one.rect;
                (width - 14.0).abs() < 0.01 && (top..top + height).contains(&y)
            };
            let elements = runtime.elements();
            let [x, ..] = elements.iter().find(|one| handle(one)).unwrap().rect;
            seen.insert(format!("{:.0}", x - left));
        }
        assert_eq!(seen.len() > 3, slides, "{chosen}: {seen:?}");
        assert!(seen.contains("3"), "{chosen}: {seen:?}");
    }
}
