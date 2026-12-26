//! What a download starts with, and where it goes.

use rune::{El, Tx};
use unmuze_link::protocol::{
    Choice, Mode, PlatformDefault, PlatformDefaults, Settings, SettingsView,
};

use super::super::options::plain;
use super::{setting, setting_at_end, toggle};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::widgets::{Button, Kind, Row, beside, part, segments, select};

pub(super) fn view(state: &State, look: &Look, view: &SettingsView, now: &mut Settings) -> Vec<El> {
    let default = PlatformDefault {
        mode: now.default_format,
        quality: now.default_quality.clone(),
    };
    let name = ["default", "Save as"];
    let default = quality(state, look, view, name, &default, |settings, to| {
        settings.default_format = to.mode;
        settings.default_quality = to.quality;
    });
    let detail = "Until you choose something else";
    let mut place = vec![
        folder(look, &now.default_output_folder),
        setting(look, ["default", "Save as", detail], default),
        sites_head(look, state.settings.sites),
    ];
    if state.settings.sites {
        place.extend(SITES.iter().map(|&(key, name, find)| {
            let saved = &*find(&mut now.platform_defaults);
            let set =
                move |settings: &mut Settings, to| *find(&mut settings.platform_defaults) = to;
            let control = quality(state, look, view, [key, name], saved, set);
            let detail = if key == AUDIO { "Has audio only" } else { "" };
            setting(look, [key, name, detail], control)
        }));
    }
    let example = match &*view.file_name_example {
        "" => String::new(),
        example => format!("Such as {example}"),
    };
    let choose = |state: &mut State, value: &str, _: &mut Tx| {
        state.change(|settings| value.clone_into(&mut settings.file_name_pattern));
    };
    let patterns = PATTERNS.map(|(value, label)| plain(value, label));
    let pattern = &now.file_name_pattern;
    let name = ["pattern", "File names"];
    let names = select(state, look, name, &patterns, pattern, Some(200.0), choose);
    let names = setting(look, ["pattern", "File names", &example], names);

    let selected = usize::try_from(now.playlist_concurrency.clamp(1, 3) - 1).unwrap_or_default();
    let choose = |state: &mut State, index, _: &mut Tx| {
        let many = u32::try_from(index + 1).unwrap_or(1);
        state.change(|settings| settings.playlist_concurrency = many);
    };
    let [key, title] = ["concurrency", "Downloads at once"];
    let many = segments(look, [key, title], &["1", "2", "3"], selected, choose);
    let many = setting(look, [key, title, "More is not always faster"], many);
    let mut toggles = |all: &[Toggle]| -> Vec<El> {
        let all = all.iter();
        all.map(|(words, value)| toggle(look, now, *words, *value))
            .collect()
    };
    let mut files = toggles(&FILES);
    files.insert(0, names);
    let mut keeping = toggles(&KEEPING);
    keeping.insert(1, many);
    vec![
        part(look, "Folder and format", place),
        part(look, "Files", files),
        part(look, "Queue and library", keeping),
    ]
}

const PATTERNS: [(&str, &str); 3] = [
    ("title", "Title"),
    ("creatorTitle", "Creator - Title"),
    ("titleCreator", "Title - Creator"),
];

type Toggle = ([&'static str; 3], fn(&mut Settings) -> &mut bool);

/// What is on or off about a file.
const FILES: [Toggle; 4] = [
    (
        [
            "numbers",
            "Number the items of a playlist",
            "01, 02, 03 before their names",
        ],
        |all| &mut all.playlist_numbers,
    ),
    (
        [
            "playlist-folder",
            "A folder for each playlist",
            "Named after the playlist",
        ],
        |all| &mut all.playlist_folder_mode,
    ),
    (
        [
            "metadata",
            "Write title and creator into the file",
            "Players and phones show them",
        ],
        |all| &mut all.embed_metadata,
    ),
    (
        [
            "artwork",
            "Put the picture into the file",
            "Where the format can hold one",
        ],
        |all| &mut all.embed_thumbnail,
    ),
];

/// How links and downloads are treated, before and after.
const KEEPING: [Toggle; 2] = [
    (
        ["auto-check", "Look up a link as soon as it is pasted", ""],
        |all| &mut all.auto_check,
    ),
    (
        [
            "records",
            "Keep a library of what was saved",
            "The last 100 downloads, on this computer only",
        ],
        |all| &mut all.keep_history,
    ),
];

type Site = (
    &'static str,
    &'static str,
    fn(&mut PlatformDefaults) -> &mut PlatformDefault,
);

/// The sites with a default of their own.
static SITES: [Site; 6] = [
    ("youtube", "YouTube", |all| &mut all.you_tube),
    (AUDIO, "SoundCloud", |all| &mut all.sound_cloud),
    ("tiktok", "TikTok", |all| &mut all.tik_tok),
    ("instagram", "Instagram", |all| &mut all.instagram),
    ("twitter", "Twitter/X", |all| &mut all.twitter),
    ("pinterest", "Pinterest", |all| &mut all.pinterest),
];

/// The one of them without video.
const AUDIO: &str = "soundcloud";

fn folder(look: &Look, now: &str) -> El {
    let from = now.to_owned();
    let change = Kind::Outlined.button(look, "folder", "Change");
    let change = change.on_press(move |_: &mut State, tx: &mut Tx| {
        State::pick_folder(tx, "Where downloads go", &from, |state, folder, _| {
            state.change(|settings| settings.default_output_folder = folder);
        });
    });
    let mut row = Row::new(look, "setting/folder", ["Folder", now]);
    row.lines = 1;
    row.trail = Some(change);
    row.el()
}

fn sites_head(look: &Look, open: bool) -> El {
    let (sign, label) = if open {
        (&icons::CHEVRON_UP, "Hide the sites")
    } else {
        (&icons::CHEVRON_DOWN, "Show the sites")
    };
    let button = Button::sign(look, "sites", sign, label).on(open);
    let button = button.on_press(|state: &mut State| {
        state.settings.sites = !state.settings.sites;
    });
    let detail = "YouTube, SoundCloud and the others";
    setting_at_end(
        look,
        ["sites", "Different for each site", detail],
        button.expanded(open),
    )
}

/// Audio or video, and how good.
fn quality(
    state: &State,
    look: &Look,
    view: &SettingsView,
    [key, name]: [&str; 2],
    now: &PlatformDefault,
    set: impl Fn(&mut Settings, PlatformDefault) + Copy + 'static,
) -> El {
    let mode = now.mode;
    let own = format!("quality/{key}");
    let label = format!("{name}, quality");
    let choose = move |state: &mut State, value: &str, _: &mut Tx| {
        let quality = value.to_owned();
        state.change(|settings| set(settings, PlatformDefault { mode, quality }));
    };
    let presets_now = presets(view, mode);
    let select = select(
        state,
        look,
        [&own, &label],
        presets_now,
        &now.quality,
        Some(152.0),
        choose,
    );
    let choose = move |state: &mut State, index, _: &mut Tx| {
        let mode = if index == 0 { Mode::Audio } else { Mode::Video };
        // The first preset of a mode is the best one.
        let view = state.core.settings.as_ref();
        let best = view.and_then(|view| presets(view, mode).first());
        let quality = best.map_or_default(|preset| preset.value.clone());
        state.change(|settings| set(settings, PlatformDefault { mode, quality }));
    };
    let modes = (key != AUDIO).then(|| {
        let words = [&*format!("mode/{key}"), &*format!("{name}, kind")];
        let selected = usize::from(mode == Mode::Video);
        segments(look, words, &["Audio", "Video"], selected, choose)
    });
    beside(8.0).flex_wrap().children(modes).child(select)
}

fn presets(view: &SettingsView, mode: Mode) -> &[Choice] {
    match mode {
        Mode::Audio => &view.audio_presets,
        Mode::Video => &view.video_presets,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes;

    #[test]
    fn every_site_sets_its_own_default() {
        let mut settings = scenes::settings().settings;
        let all = &mut settings.platform_defaults;
        for (key, _, find) in &SITES {
            (*key).clone_into(&mut find(all).quality);
        }
        for (key, _, find) in &SITES {
            assert_eq!(find(all).quality, *key);
        }
    }
}
