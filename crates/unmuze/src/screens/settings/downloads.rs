//! What a download starts with, and where it goes.

use rune::{El, Tx};
use unmuze_link::protocol::{
    Choice, Mode, PlatformDefault, PlatformDefaults, Settings, SettingsView,
};

use super::{setting, toggle};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::widgets::{Button, IconButton, Kind, Row, Segments, Select, part};

pub(super) fn view(state: &State, look: &Look, view: &SettingsView) -> Vec<El> {
    let now = &view.settings;
    let folder = Button::new(look, "folder", "Change")
        .kind(Kind::Outlined)
        .ground(look.scheme.on_surface.alpha(0.0))
        .on_press(|state: &mut State, tx: &mut Tx| {
            let now = state
                .core
                .settings
                .as_ref()
                .map_or_else(String::new, |view| {
                    view.settings.default_output_folder.clone()
                });
            State::pick_folder(tx, "Where downloads go", &now, |state, folder, _| {
                state.change(|settings| settings.default_output_folder = folder);
            });
        })
        .el();
    let default = quality(
        state,
        look,
        view,
        ["default", "Save as"],
        &PlatformDefault {
            mode: now.default_format,
            quality: now.default_quality.clone(),
        },
        true,
        |settings, to| {
            settings.default_format = to.mode;
            settings.default_quality = to.quality;
        },
    );
    let mut place = vec![
        Row::new(look, "setting/folder", "Folder")
            .detail(&*now.default_output_folder)
            .lines(1)
            .trail(folder)
            .el(),
        setting(
            look,
            "default",
            "Save as",
            "Until you choose something else",
            default,
        ),
        sites_head(look, state.settings.sites),
    ];
    if state.settings.sites {
        place.extend(SITES.iter().map(|site| {
            let detail = if site.video { "" } else { "Has audio only" };
            let control = quality(
                state,
                look,
                view,
                [site.key, site.name],
                (site.get)(&now.platform_defaults),
                site.video,
                site.set,
            );
            setting(look, site.key, site.name, detail, control)
        }));
    }
    let example = if view.file_name_example.is_empty() {
        String::new()
    } else {
        format!("Such as {}", view.file_name_example)
    };
    let names = file_names(state, look, &now.file_name_pattern);
    let names = setting(look, "pattern", "File names", &example, names);
    vec![
        part(look, "Folder and format", place),
        part(
            look,
            "Files",
            std::iter::once(names).chain(files(look, now)),
        ),
        part(look, "Queue and library", keeping(look, now)),
    ]
}

fn file_names(state: &State, look: &Look, now: &str) -> El {
    let patterns = [
        ("title", "Title"),
        ("creatorTitle", "Creator - Title"),
        ("titleCreator", "Title - Creator"),
    ]
    .map(|(value, label)| Choice {
        value: value.to_owned(),
        label: label.to_owned(),
        detail: String::new(),
    });
    Select::new(state, look, "pattern", "File names", &patterns, now)
        .width(200.0)
        .on_choose(|state, value, _| {
            state.change(|settings| value.clone_into(&mut settings.file_name_pattern));
        })
}

fn at_once(look: &Look, now: u32) -> El {
    let selected = usize::try_from(now.clamp(1, 3) - 1).unwrap_or_default();
    Segments::new(look, "concurrency", "Downloads at once", selected)
        .item("1")
        .item("2")
        .item("3")
        .on_choose(|state: &mut State, index, _| {
            let many = u32::try_from(index + 1).unwrap_or(1);
            state.change(|settings| settings.playlist_concurrency = many);
        })
}

/// What is on or off about a file.
fn files(look: &Look, now: &Settings) -> [El; 4] {
    let toggle = |words, on, set| toggle(look, words, on, set);
    [
        toggle(
            [
                "numbers",
                "Number the items of a playlist",
                "01, 02, 03 before their names",
            ],
            now.playlist_numbers,
            |settings, on| settings.playlist_numbers = on,
        ),
        toggle(
            [
                "playlist-folder",
                "A folder for each playlist",
                "Named after the playlist",
            ],
            now.playlist_folder_mode,
            |settings, on| settings.playlist_folder_mode = on,
        ),
        toggle(
            [
                "metadata",
                "Write title and creator into the file",
                "Players and phones show them",
            ],
            now.embed_metadata,
            |settings, on| settings.embed_metadata = on,
        ),
        toggle(
            [
                "artwork",
                "Put the picture into the file",
                "Where the format can hold one",
            ],
            now.embed_thumbnail,
            |settings, on| settings.embed_thumbnail = on,
        ),
    ]
}

/// How links and downloads are treated, before and after.
fn keeping(look: &Look, now: &Settings) -> [El; 3] {
    let toggle = |words, on, set| toggle(look, words, on, set);
    [
        toggle(
            ["auto-check", "Look up a link as soon as it is pasted", ""],
            now.auto_check,
            |settings, on| settings.auto_check = on,
        ),
        setting(
            look,
            "concurrency",
            "Downloads at once",
            "More is not always faster",
            at_once(look, now.playlist_concurrency),
        ),
        toggle(
            [
                "records",
                "Keep a library of what was saved",
                "The last 100 downloads, on this computer only",
            ],
            now.keep_history,
            |settings, on| settings.keep_history = on,
        ),
    ]
}

struct Site {
    key: &'static str,
    name: &'static str,
    video: bool,
    get: fn(&PlatformDefaults) -> &PlatformDefault,
    set: fn(&mut Settings, PlatformDefault),
}

static SITES: [Site; 6] = [
    Site {
        key: "youtube",
        name: "YouTube",
        video: true,
        get: |all| &all.you_tube,
        set: |settings, to| settings.platform_defaults.you_tube = to,
    },
    Site {
        key: "soundcloud",
        name: "SoundCloud",
        video: false,
        get: |all| &all.sound_cloud,
        set: |settings, to| settings.platform_defaults.sound_cloud = to,
    },
    Site {
        key: "tiktok",
        name: "TikTok",
        video: true,
        get: |all| &all.tik_tok,
        set: |settings, to| settings.platform_defaults.tik_tok = to,
    },
    Site {
        key: "instagram",
        name: "Instagram",
        video: true,
        get: |all| &all.instagram,
        set: |settings, to| settings.platform_defaults.instagram = to,
    },
    Site {
        key: "twitter",
        name: "Twitter/X",
        video: true,
        get: |all| &all.twitter,
        set: |settings, to| settings.platform_defaults.twitter = to,
    },
    Site {
        key: "pinterest",
        name: "Pinterest",
        video: true,
        get: |all| &all.pinterest,
        set: |settings, to| settings.platform_defaults.pinterest = to,
    },
];

fn sites_head(look: &Look, open: bool) -> El {
    let (sign, label) = if open {
        (&icons::KEYBOARD_ARROW_UP, "Hide the sites")
    } else {
        (&icons::KEYBOARD_ARROW_DOWN, "Show the sites")
    };
    let button = IconButton::new(look, "sites", sign, label)
        .ground(look.scheme.on_surface_variant.alpha(0.0))
        .expanded(open)
        .on_press(|state: &mut State| state.settings.sites = !state.settings.sites)
        .el();
    Row::new(look, "setting/sites", "Different for each site")
        .detail("YouTube, SoundCloud and the others")
        .trail(button)
        .el()
}

/// Audio or video, and how good.
fn quality(
    state: &State,
    look: &Look,
    view: &SettingsView,
    [key, name]: [&str; 2],
    now: &PlatformDefault,
    video: bool,
    set: fn(&mut Settings, PlatformDefault),
) -> El {
    let mode = now.mode;
    let select = Select::new(
        state,
        look,
        &format!("quality/{key}"),
        &format!("{name}, quality"),
        presets(view, mode),
        &now.quality,
    )
    .width(152.0)
    .on_choose(move |state, value, _| {
        let quality = value.to_owned();
        state.change(|settings| set(settings, PlatformDefault { mode, quality }));
    });
    let modes = video.then(|| {
        Segments::new(
            look,
            &format!("mode/{key}"),
            &format!("{name}, kind"),
            usize::from(mode == Mode::Video),
        )
        .item("Audio")
        .item("Video")
        .on_choose(move |state: &mut State, index, _| {
            let mode = if index == 0 { Mode::Audio } else { Mode::Video };
            // The first preset of a mode is the best one.
            let quality = state
                .core
                .settings
                .as_ref()
                .and_then(|view| presets(view, mode).first())
                .map_or_default(|preset| preset.value.clone());
            state.change(|settings| set(settings, PlatformDefault { mode, quality }));
        })
    });
    rune::row()
        .items_center()
        .gap(8.0)
        .flex_wrap()
        .children(modes)
        .child(select)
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
        for site in &SITES {
            let to = PlatformDefault {
                mode: Mode::Audio,
                quality: site.key.to_owned(),
            };
            (site.set)(&mut settings, to);
        }
        for site in &SITES {
            assert_eq!((site.get)(&settings.platform_defaults).quality, site.key);
        }
    }
}
