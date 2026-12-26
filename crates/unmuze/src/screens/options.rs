//! What is asked before a download, as one form: its format, its file, and the extras. And the foot
//! of the page, which says what comes out of it.

use std::f32::consts::PI;

use rune::{Align, El, TextStyle, Transition, Tx};
use rusty_glass::material3::state;
use unmuze_link::protocol::{Choice, Draft, Mode, Msg, Options};

use crate::app::State;
use crate::icons;
use crate::theme::{Look, corner};
use crate::type_scale;
use crate::widgets::{
    Button, Kind, RING, Select, TextField, hairline, line, list_row, spinner, switch, words,
};

/// Languages of subtitles, as the core writes them, and their names.
const LANGUAGES: [(&str, &str); 8] = [
    ("en", "English"),
    ("en.*", "English variants"),
    ("fa", "Persian"),
    ("es", "Spanish"),
    ("fr", "French"),
    ("de", "German"),
    ("ar", "Arabic"),
    ("all", "All available"),
];

/// Numbers that stand below each other.
pub(super) const NUMBERS: TextStyle = TextStyle {
    features: "'tnum' 1",
    ..type_scale::SECOND
};
/// The columns of the form and of the qualities.
pub(super) const LABEL: f32 = 72.0;
const NAME: f32 = 92.0;
const KIND: f32 = 48.0;
const SIZE: f32 = 88.0;

/// A row of the page that is pressed.
pub(super) fn pressed(look: &Look, height: f32, on: bool) -> El {
    list_row(look, height, on)
        .focus_ring(RING[0], -RING[0], look.scheme.primary)
        .focusable(true)
        .press_on_return()
}

/// Audio or video as tabs over the qualities, or the name of the one there is. Both take the same
/// height.
fn modes(look: &Look, options: &Options) -> El {
    let scheme = &look.scheme;
    let mut tabs = rune::row()
        .key("mode")
        .w_full()
        .h(look.row_line())
        .gap(20.0);
    let alone = options.modes.len() < 2;
    if !alone {
        tabs = tabs
            .role("radiogroup")
            .label("Audio or video")
            .focus_group();
    }
    for (index, mode) in options.modes.iter().copied().enumerate() {
        let on = mode == options.mode;
        let (icon, name) = match mode {
            Mode::Audio => (&icons::MUSIC, "Audio"),
            Mode::Video => (&icons::FILM, "Video"),
        };
        let ink = if on {
            scheme.on_surface
        } else {
            scheme.on_surface_variant
        };
        let mut tab = rune::row()
            .key(format!("mode/{index}"))
            .h_full()
            .gap(8.0)
            .items_center()
            .child(rune::icon(icon, 18.0).color(ink))
            .child(line(name, type_scale::LABEL, ink).nowrap());
        if !alone {
            tab = tab
                .role("radio")
                .label(name)
                .checked(on)
                .radius(6.0)
                .focus_ring(RING[0], RING[1], scheme.primary)
                .focus_selected(on)
                .focusable(true)
                .press_on_return()
                .on_press(move |state: &mut State| state.send(Msg::SetMode { mode }));
            if on {
                // It lies on the hairline below.
                let mark = rune::el().h(2.0).radius(1.0).fill(scheme.on_surface);
                tab = tab.child(mark.pin(Some(0.0), None, Some(0.0), Some(-1.0)));
            }
        }
        tabs = tabs.child(tab);
    }
    rune::col().w_full().child(tabs).child(hairline(look))
}

/// Presets that each give another file, and which of them is chosen. For video the core has two
/// under a second name, because saved settings may hold them: "MP4 best" asks for the very same
/// file as "Best", and "MP4 720p" as "Balanced". They have the same detail, and the same row.
pub(super) fn offered(options: &Options) -> (Vec<Choice>, String) {
    let chosen = options
        .presets
        .iter()
        .find(|preset| preset.value == options.preset);
    let mut kept: Vec<Choice> = Vec::new();
    for preset in &options.presets {
        if !kept.iter().any(|other| other.detail == preset.detail) {
            kept.push(preset.clone());
        }
    }
    let now = kept
        .iter()
        .find(|preset| chosen.is_some_and(|chosen| chosen.detail == preset.detail))
        .map_or_default(|preset| preset.value.clone());
    (kept, now)
}

/// Audio or video, and how good: a table, so that the qualities can be compared.
pub(super) fn format(look: &Look, options: &Options) -> El {
    let exact = options.format.is_some();
    let (rows, now) = offered(options);
    let list = rune::col()
        .key("presets")
        .w_full()
        .role("radiogroup")
        .label("Quality")
        .focus_group()
        .children(rows.iter().map(|preset| {
            let on = !exact && preset.value == now;
            quality(look, preset, on)
        }));
    rune::col()
        .w_full()
        .gap(8.0)
        .child(modes(look, options))
        .child(list)
}

/// What is known of a quality, a column for each: how good it is, its kind of file, and its size.
/// Only the size is there in every case where the core could work it out.
#[derive(Debug, PartialEq, Eq)]
struct Facts<'a> {
    good: &'a str,
    kind: &'a str,
    size: Option<String>,
}

fn facts(detail: &str) -> Facts<'_> {
    let whole = Facts {
        good: detail,
        kind: "",
        size: None,
    };
    let Some((rest, size)) = detail.rsplit_once(" · ") else {
        return whole;
    };
    let unit = size.rsplit(' ').next().unwrap_or_default();
    let sized = ["B", "KB", "MB", "GB", "TB"].contains(&unit);
    let rest = if sized { rest } else { detail };
    let (good, kind) = rest.rsplit_once(" · ").unwrap_or((rest, ""));
    // "About" at the front is meant for the size too, and is said there.
    let (good, about) = match good.strip_prefix("About ") {
        Some(good) if sized => (good, "about "),
        _ => (good, ""),
    };
    Facts {
        good,
        kind,
        size: sized.then(|| format!("{about}{size}")),
    }
}

/// One quality: its name and what one gets for it.
fn quality(look: &Look, choice: &Choice, on: bool) -> El {
    let scheme = &look.scheme;
    let (ink, quiet) = (scheme.on_surface, scheme.on_surface_variant);
    let value = choice.value.clone();
    let Facts { good, kind, size } = facts(&choice.detail);
    let mark = if on { scheme.primary } else { scheme.outline };
    let mut dot = rune::row()
        .size(16.0, 16.0)
        .center()
        .radius(8.0)
        .border(if on { 5.0 } else { 1.5 }, mark)
        .a11y_hidden();
    if on {
        dot = dot.fill(scheme.on_primary);
    }
    pressed(look, look.row_line(), on)
        .key(format!("preset/{}", choice.value))
        .role("radio")
        .label(format!("{} {}", choice.label, choice.detail))
        .checked(on)
        .focus_selected(on)
        .on_press(move |state: &mut State| {
            let preset = value.clone();
            state.send(Msg::SetPreset { preset });
        })
        .child(dot)
        .child(line(&*choice.label, type_scale::TEXT, ink).w(NAME))
        .child(
            line(good, type_scale::SECOND, quiet)
                .min_w(0.0)
                .grow(1.0)
                .help_when_truncated(good),
        )
        .children((!kind.is_empty()).then(|| line(kind, type_scale::SECOND, quiet).w(KIND)))
        .children(size.map(|size| line(size, NUMBERS, quiet).w(SIZE).align(Align::End)))
}

/// The name of a control in the first column, and the control in the second.
fn field(look: &Look, name: &str, control: El) -> El {
    let quiet = look.scheme.on_surface_variant;
    rune::row()
        .w_full()
        .min_w(0.0)
        .items_center()
        .child(line(name, type_scale::TEXT, quiet).w(LABEL).a11y_hidden())
        .child(control.min_w(0.0).grow(1.0).flex_basis(0.0))
}

/// What the file is called.
pub(super) fn name(state: &State, look: &Look, options: &Options) -> El {
    let edit = &state.pages.file_name.edit;
    let control = TextField::new(look, "file-name", edit, "File name")
        .placeholder("Named by its title")
        .suffix(&*options.extension)
        .height(look.control())
        .el(
            |state: &mut State| &mut state.pages.file_name.edit,
            |state: &mut State, _| {
                if let Some(name) = state.pages.file_name.typed() {
                    state.send(Msg::SetFileName { name });
                }
            },
            |state: &mut State, _| start(state),
        )
        .on_focus_within_change(|state: &mut State, inside, _| {
            if !inside {
                state.pages.file_name.left();
            }
        });
    field(look, "Name", control)
}

/// The last part of a path, which is what people call a folder.
fn folder_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
}

/// Where the file goes: a field that opens the system's dialog. The whole path is in it where there
/// is `room`.
pub(super) fn folder(look: &Look, options: &Options, room: bool) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let fill = scheme.surface_container_highest;
    let now = options.output_dir.clone();
    let none = now.is_empty();
    let (name, path, change) = if none {
        ("No folder yet", "", "Choose")
    } else {
        (folder_name(&now), &*now, "Change")
    };
    let shown = if room { path } else { "" };
    let path = rune::text(shown)
        .font(type_scale::TEXT)
        .color(quiet)
        .truncate_middle();
    // All that is seen, in its order, so that it can be called by any part of it.
    let label = if shown.is_empty() {
        format!("{name} {change} the folder")
    } else {
        format!("{name} {shown} {change} the folder")
    };
    let from = now.clone();
    let control = rune::row()
        .key("folder")
        .h(look.control())
        .px(12.0)
        .gap(8.0)
        .items_center()
        .radius(corner::CONTROL)
        .fill(fill)
        .hover_fill(state::layer(fill, scheme.on_surface, state::HOVER))
        .press_fill(state::layer(fill, scheme.on_surface, state::PRESSED))
        .focus_ring(RING[0], -RING[0], scheme.primary)
        .role("button")
        .label(label)
        .help(now.clone())
        .focusable(true)
        .press_on_return()
        .on_press(move |_: &mut State, tx: &mut Tx| {
            State::pick_folder(tx, "Save to", &from, |state, dir, _| {
                state.send(Msg::SetOutputDir { dir });
            });
        })
        .child(rune::icon(&icons::FOLDER, 18.0).color(quiet))
        .child(
            line(name, type_scale::TEXT, scheme.on_surface)
                .min_w(0.0)
                .shrink(),
        )
        .child(path.min_w(0.0).grow(1.0).flex_basis(0.0))
        .child(line(change, type_scale::LABEL, scheme.on_surface).shrink_by(0.0));
    field(look, "Folder", control)
}

/// What the extras are, or which of them are on.
fn hint(options: &Options) -> String {
    let set = [
        options.format.is_some().then_some("exact format"),
        options.split_chapters.then_some("chapters"),
        (options.subtitles && options.subtitles_available).then_some("subtitles"),
    ];
    let set: Vec<&str> = set.into_iter().flatten().collect();
    if !set.is_empty() {
        return format!("On: {}", set.join(", "));
    }
    if options.subtitles_available {
        "Chapters, subtitles".to_owned()
    } else {
        "Chapters, exact format".to_owned()
    }
}

/// What few people change, folded away until it is asked for. It is the end of the form, so that
/// nothing moves when it opens, and stays open for the next link.
pub(super) fn further(state: &State, look: &Look, options: &Options) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let open = state.pages.further;
    let detail = hint(options);
    let head = pressed(look, look.row_line(), false)
        .key("further")
        .role("button")
        .label(format!("More options {detail}"))
        .expanded(open)
        .on_press(|state: &mut State| state.pages.further = !state.pages.further)
        .child(line("More options", type_scale::SECTION, scheme.on_surface).nowrap())
        .child(
            line(detail, type_scale::SECOND, quiet)
                .min_w(0.0)
                .grow(1.0)
                .align(Align::End),
        )
        .child(
            rune::icon(&icons::CHEVRON_DOWN, 20.0)
                .color(quiet)
                .icon_rotation(if open { PI } else { 0.0 }),
        );
    let extras = open.then(|| {
        extras(state, look, options)
            .key("extras")
            .transition(Transition::opacity())
    });
    rune::col().w_full().gap(4.0).child(head).children(extras)
}

/// One exact format of the source, for those who want it.
fn exact(state: &State, look: &Look, options: &Options) -> Option<El> {
    if options.formats.is_empty() {
        return None;
    }
    let mut formats = vec![plain("", "Chosen by the quality")];
    formats.extend(options.formats.iter().cloned());
    let now = options.format.as_deref().unwrap_or_default();
    let menu = Select::new(state, look, "exact", "Exact source format", &formats, now).on_choose(
        |state: &mut State, value, _| {
            let id = (!value.is_empty()).then(|| value.to_owned());
            state.send(Msg::SetFormat { id });
        },
    );
    Some(field(look, "Format", menu).min_h(look.row_line() + 8.0))
}

fn plain(value: &str, label: &str) -> Choice {
    Choice {
        value: value.to_owned(),
        label: label.to_owned(),
        detail: String::new(),
    }
}

/// A line of the form with a switch at its end, and `between` before it.
pub(super) fn toggle(
    look: &Look,
    key: &str,
    [title, detail]: [&str; 2],
    on: bool,
    between: Option<El>,
    change: fn(bool) -> Msg,
) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    rune::row()
        .w_full()
        .min_w(0.0)
        .min_h(if look.compact { 44.0 } else { 52.0 })
        .gap(16.0)
        .items_center()
        .child(
            rune::col()
                .min_w(0.0)
                .grow(1.0)
                .child(words(title, type_scale::TEXT, scheme.on_surface))
                .child(words(detail, type_scale::META, quiet).wrap_anywhere()),
        )
        .children(between)
        .child(switch(look, key, title, on, move |state: &mut State| {
            state.send(change(!on));
        }))
}

fn extras(state: &State, look: &Look, options: &Options) -> El {
    let rows = rune::col()
        .w_full()
        .children(exact(state, look, options))
        .child(toggle(
            look,
            "chapters",
            [
                "Split by chapters",
                "One more file for each chapter, where the source has them.",
            ],
            options.split_chapters,
            None,
            |on| Msg::SetSplitChapters { on },
        ));
    if !options.subtitles_available {
        return rows;
    }
    rows.child(toggle(
        look,
        "subtitles",
        [
            "Save subtitles",
            "Beside the video, where the source has them.",
        ],
        options.subtitles,
        // In the same line, so that the switch moves nothing.
        options.subtitles.then(|| language(state, look, options)),
        |on| Msg::SetSubtitles { on },
    ))
}

fn language(state: &State, look: &Look, options: &Options) -> El {
    let now = &options.subtitle_language;
    let mut languages: Vec<Choice> = LANGUAGES
        .iter()
        .map(|(value, label)| plain(value, label))
        .collect();
    // The settings can hold another one, written by hand or by an older version.
    if !languages.iter().any(|language| language.value == *now) {
        languages.push(plain(now, now));
    }
    let name = "Language of the subtitles";
    Select::new(state, look, "language", name, &languages, now)
        .width(136.0)
        .on_choose(|state: &mut State, language, _| {
            let language = language.to_owned();
            state.send(Msg::SetSubtitleLanguage { language });
        })
}

/// Puts what is on the page into the queue.
fn start(state: &mut State) {
    let draft = std::sync::Arc::clone(&state.core.draft);
    if draft.can_start {
        state.pages.start(&draft);
        state.send(Msg::Start);
    }
}

/// What comes out, as people say it: "2160p MP4, 512 MB".
fn result(options: &Options) -> String {
    let kind = options.extension.trim_start_matches('.').to_uppercase();
    let of = |choices: &[Choice], value: &str| -> Option<Choice> {
        let mut choices = choices.iter();
        choices.find(|choice| choice.value == value).cloned()
    };
    if let Some(id) = &options.format {
        let label = of(&options.formats, id).map_or_else(|| id.clone(), |format| format.label);
        let source = label.split(" · ").next().unwrap_or_default();
        return format!("{kind}, exact format {source}");
    }
    let Some(preset) = of(&options.presets, &options.preset) else {
        return kind;
    };
    let Facts { good, size, .. } = facts(&preset.detail);
    match size {
        Some(size) => format!("{good} {kind}, {size}"),
        // Only general words are known, and some of them name the kind already.
        None if good.starts_with(&kind) => kind,
        None if preset.label.to_uppercase().starts_with(&kind) => preset.label,
        None => format!("{} {kind}", preset.label),
    }
}

/// What comes out, where it goes, and the name of the button.
fn outcome(draft: &Draft) -> (String, String, &str) {
    let options = &draft.options;
    // Why it cannot start is said where it can be read, not on a button that is greyed out.
    match &draft.problem {
        _ if draft.can_start => {
            let mut to = format!("to {}", folder_name(&options.output_dir));
            if let Some(playlist) = &draft.playlist
                && options.playlist_folder
                && !playlist.folder.is_empty()
            {
                to = format!(
                    "{to}, in \u{201c}\u{2068}{}\u{2069}\u{201d}",
                    playlist.folder
                );
            }
            (result(options), to, &*draft.start_label)
        }
        Some(problem) => (
            problem.message.clone(),
            problem.suggestion.clone(),
            "Download",
        ),
        None => (
            draft.start_label.clone(),
            "Choose at least one item.".to_owned(),
            "Download",
        ),
    }
}

/// The one thing to do, with what comes out of it. It is always in sight at the foot of the page.
pub(super) fn foot(look: &Look, draft: &Draft) -> El {
    let (said, to, label) = outcome(draft);
    let scheme = &look.scheme;
    let lines = rune::col()
        .min_w(0.0)
        .grow(1.0)
        .child(line(said, type_scale::LABEL, scheme.on_surface))
        .children(
            (!to.is_empty()).then(|| line(to, type_scale::SECOND, scheme.on_surface_variant)),
        );
    ending(look, lines, label, draft.can_start)
}

/// The same while nobody knows what the link leads to.
pub(super) fn waiting(look: &Look) -> El {
    let quiet = look.scheme.on_surface_variant;
    let said = rune::row()
        .min_w(0.0)
        .grow(1.0)
        .gap(12.0)
        .items_center()
        .role("status")
        .label("Looking the link up")
        .child(spinner(look, 16.0, look.scheme.primary))
        .child(line("Looking the link up", type_scale::TEXT, quiet));
    ending(look, said, "Download", false)
}

fn ending(look: &Look, said: El, label: &str, ready: bool) -> El {
    let button = Button::new(look, "start", label)
        .kind(Kind::Filled)
        .icon(&icons::DOWNLOAD)
        .disabled(!ready)
        .on_press(start)
        .el()
        .h(look.field());
    rune::row()
        .key("act")
        .w_full()
        .gap(24.0)
        .items_center()
        .child(said)
        .child(button)
}

#[cfg(test)]
mod tests {
    use super::super::fixtures;
    use super::*;

    #[test]
    fn a_folder_is_called_by_its_last_part() {
        for (path, name) in [
            ("/home/mira/Downloads", "Downloads"),
            ("/home/mira/Downloads/", "Downloads"),
            ("C:\\Users\\mira\\Music", "Music"),
            ("D:\\", "D:"),
            ("/", "/"),
            ("", ""),
        ] {
            assert_eq!(folder_name(path), name, "{path}");
        }
    }

    #[test]
    fn a_quality_that_gives_the_same_file_is_offered_once_and_still_shows_as_chosen() {
        let mut options = fixtures::draft_single(0, Mode::Video).options;
        let (list, now) = offered(&options);
        let labels: Vec<&str> = list.iter().map(|choice| &*choice.label).collect();
        assert_eq!(labels, ["Best", "Balanced", "MP4 1080p"]);
        assert_eq!(now, "best");
        // Saved by an older version, under the name that is not offered.
        for (saved, row) in [("video-mp4-best", "best"), ("video-mp4-720", "balanced")] {
            options.preset = saved.into();
            assert_eq!(offered(&options).1, row);
        }
        let audio = fixtures::draft_single(0, Mode::Audio).options;
        assert_eq!(offered(&audio).0.len(), 5, "MP3 is what Best gives");
    }

    #[test]
    fn the_hint_beside_more_options_names_no_extra_that_is_not_there() {
        for at in 0..16 {
            let on = |bit: u32| at & (1 << bit) != 0;
            let options = Options {
                format: on(0).then(|| "137".to_owned()),
                split_chapters: on(1),
                subtitles: on(2),
                subtitles_available: on(3),
                ..Options::default()
            };
            let hint = hint(&options);
            assert!(on(3) || !hint.contains("subtitles"), "{hint}");
            assert_eq!(hint.starts_with("On: "), on(0) || on(1) || on(2) && on(3));
        }
    }

    #[test]
    fn what_is_known_of_a_quality_goes_into_its_columns() {
        for (detail, good, kind, size) in [
            ("2160p · MP4 · 512 MB", "2160p", "MP4", Some("512 MB")),
            (
                "720p · MP4 · about 1.2 GB",
                "720p",
                "MP4",
                Some("about 1.2 GB"),
            ),
            (
                "About 240 kbps · MP3 · 5.7 MB",
                "240 kbps",
                "MP3",
                Some("about 5.7 MB"),
            ),
            (
                "Uncompressed · about 900 KB",
                "Uncompressed",
                "",
                Some("about 900 KB"),
            ),
            ("129 kbps · M4A", "129 kbps", "M4A", None),
            ("MP3, plays everywhere", "MP3, plays everywhere", "", None),
            ("", "", "", None),
        ] {
            let size = size.map(str::to_owned);
            assert_eq!(facts(detail), Facts { good, kind, size }, "{detail}");
        }
    }

    /// The core leaves out what it does not know, and has these units.
    #[test]
    fn a_size_is_in_its_column_whatever_else_is_known() {
        for unit in ["B", "KB", "MB", "GB", "TB"] {
            for about in ["", "about "] {
                for (rest, good, kind) in [
                    (&["1080p", "WEBM"][..], "1080p", "WEBM"),
                    (&["129 kbps", "M4A"], "129 kbps", "M4A"),
                    (&["M4A"], "M4A", ""),
                    (&["Uncompressed"], "Uncompressed", ""),
                ] {
                    let size = format!("{about}12 {unit}");
                    let detail = format!("{} · {size}", rest.join(" · "));
                    let size = Some(size);
                    assert_eq!(facts(&detail), Facts { good, kind, size }, "{detail}");
                }
            }
        }
    }

    #[test]
    fn the_foot_says_what_comes_out() {
        let mut options = fixtures::draft_single(0, Mode::Video).options;
        assert_eq!(result(&options), "2160p MP4, 512 MB");
        options.format = Some("137".into());
        assert_eq!(result(&options), "MP4, exact format 1080p");
        let mut options = fixtures::draft_single(0, Mode::Audio).options;
        assert_eq!(result(&options), "240 kbps MP3, about 5.7 MB");
        options.preset = "audio-wav".into();
        options.extension = ".wav".into();
        assert_eq!(result(&options), "Uncompressed WAV, about 37 MB");
        for (label, detail, says) in [
            ("Best", "The highest there is", "Best MP4"),
            ("MP4 1080p", "Up to 1080p", "MP4 1080p"),
            ("Balanced", "MP4, smaller file", "MP4"),
        ] {
            let options = Options {
                preset: "one".into(),
                presets: vec![Choice {
                    value: "one".into(),
                    label: label.into(),
                    detail: detail.into(),
                }],
                extension: ".mp4".into(),
                ..Options::default()
            };
            assert_eq!(result(&options), says);
        }
    }
}
