//! What is asked before a download, as one form: its format, its file, and the extras. And the foot
//! of the page, which says what comes out of it.

use std::f32::consts::PI;

use rune::{Align, El, Transition, Tx};
use unmuze_link::protocol::{Choice, Draft, Mode, Msg, Options};

use super::Pages;
use super::names::spoken;
use super::table::{self, number};
use crate::app::State;
use crate::icons;
use crate::theme::{Look, corner};
use crate::type_scale;
use crate::widgets::{
    Kind, TextField, below, beside, hairline, ink, line, list_row, radio, radios, rest,
    ring_inside, select, spinner, states, switch, uncut, words,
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

/// The columns of the form and of the qualities.
pub(super) const LABEL: f32 = 72.0;
const NAME: f32 = 92.0;
/// The same beside a few general words, which need more room than figures.
const SHORT: f32 = 76.0;
const KIND: f32 = 48.0;
pub(super) const SIZE: f32 = 100.0;

/// A row of the page that is pressed.
pub(super) fn pressed(look: &Look, height: f32, on: bool) -> El {
    ring_inside(list_row(look, height, on), look).focusable(true)
}

/// Audio or video as tabs over the qualities, or the name of the one there is. Both take the same
/// height.
fn modes(look: &Look, options: &Options) -> El {
    let scheme = &look.scheme;
    let alone = options.modes.len() < 2;
    let tabs = options.modes.iter().copied().enumerate();
    let tabs = tabs.map(|(index, mode)| {
        let on = mode == options.mode;
        let (icon, name) = match mode {
            Mode::Audio => (&icons::MUSIC, "Audio"),
            Mode::Video => (&icons::FILM, "Video"),
        };
        let ink = ink(look, on);
        let tab = beside(8.0)
            .key(format!("mode/{index}"))
            .h_full()
            .child(rune::icon(icon, 18.0).color(ink))
            .child(line(name, type_scale::LABEL, ink).nowrap());
        if alone {
            return tab;
        }
        // It lies on the hairline below.
        let mark = rune::el().h(2.0).radius(1.0).fill(scheme.on_surface);
        let mark = mark.pin(Some(0.0), None, Some(0.0), Some(-1.0));
        radio(tab, name, on)
            .radius(6.0)
            .on_press(move |state: &mut State| state.send(Msg::SetMode { mode }))
            .children(on.then_some(mark))
    });
    let mut row = rune::row().key("mode").w_full().h(look.row_line());
    if !alone {
        row = radios(row, "Audio or video");
    }
    let row = row.gap(20.0).children(tabs);
    rune::col().w_full().child(row).child(hairline(look))
}

/// Presets that each give another file, and which of them is chosen. For video the core has two
/// under a second name, because saved settings may hold them: "MP4 best" asks for the very same
/// file as "Best", and "MP4 720p" as "Balanced". They have the same detail, and the same row.
pub(super) fn offered(options: &Options) -> (Vec<Choice>, String) {
    let mut kept: Vec<Choice> = Vec::new();
    for preset in &options.presets {
        if !kept.iter().any(|other| other.detail == preset.detail) {
            kept.push(preset.clone());
        }
    }
    let mut all = options.presets.iter();
    let chosen = all.find(|preset| preset.value == options.preset);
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
    let mut known = rows.iter().map(|preset| facts(&preset.detail));
    let measured = known.any(|facts| facts.size.is_some());
    let name = if measured { NAME } else { SHORT };
    let rows = rows.iter();
    let rows = rows.map(|preset| quality(look, preset, !exact && preset.value == now, name));
    let list = radios(rune::col(), "Quality").key("presets").w_full();
    below(8.0)
        .child(modes(look, options))
        .child(list.children(rows))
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
    let last = detail.rsplit_once(" · ");
    let sized = last.filter(|(_, size)| {
        let unit = size.rsplit(' ').next().unwrap_or_default();
        ["B", "KB", "MB", "GB", "TB"].contains(&unit)
    });
    let rest = sized.map_or(detail, |(rest, _)| rest);
    let (good, kind) = rest.rsplit_once(" · ").unwrap_or((rest, ""));
    // "About" at the front is meant for the size too, and is said there.
    let (good, about) = match good.strip_prefix("About ") {
        Some(good) if sized.is_some() => (good, "about "),
        _ => (good, ""),
    };
    let size = sized.map(|(_, size)| format!("{about}{size}"));
    Facts { good, kind, size }
}

/// One quality: its name and what one gets for it.
fn quality(look: &Look, choice: &Choice, on: bool, name: f32) -> El {
    let scheme = &look.scheme;
    let (ink, quiet) = (scheme.on_surface, scheme.on_surface_variant);
    let value = choice.value.clone();
    let Facts { good, kind, size } = facts(&choice.detail);
    let (width, mark, fill) = if on {
        (5.0, scheme.primary, scheme.on_primary)
    } else {
        (1.5, scheme.outline, scheme.on_primary.alpha(0.0))
    };
    let dot = rune::row()
        .size(16.0, 16.0)
        .center()
        .radius(8.0)
        .border(width, mark)
        .fill(fill)
        .a11y_hidden();
    let label = format!("{} {}", choice.label, choice.detail);
    let good_line = line(good, type_scale::SECOND, quiet).help_when_truncated(good);
    let kind_line = line(kind, type_scale::SECOND, quiet).w(KIND);
    radio(pressed(look, look.row_line(), on), &label, on)
        .key(format!("preset/{value}"))
        .on_press(move |state: &mut State| {
            let preset = value.clone();
            state.send(Msg::SetPreset { preset });
        })
        .child(dot)
        .child(line(&*choice.label, type_scale::TEXT, ink).w(name))
        .child(rest(good_line))
        .children((!kind.is_empty()).then_some(kind_line))
        .children(size.map(|size| table::ending(number(size, quiet), SIZE)))
}

/// The name of a control in the first column, and the control in the second.
fn field(look: &Look, name: &str, control: El) -> El {
    let quiet = look.scheme.on_surface_variant;
    beside(0.0)
        .w_full()
        .min_w(0.0)
        .child(line(name, type_scale::TEXT, quiet).w(LABEL).a11y_hidden())
        .child(rest(control).flex_basis(0.0))
}

/// What the file is called.
pub(super) fn name(state: &State, look: &Look, options: &Options) -> El {
    let edit = &state.pages.file_name.edit;
    let words = ["File name", "Named by its title"];
    let mut control = TextField::new(look, "file-name", edit, words);
    control.suffix = &options.extension;
    let changed = |state: &mut State, _: &mut Tx| {
        if let Some(name) = state.pages.file_name.typed() {
            state.send(Msg::SetFileName { name });
        }
    };
    let done = |state: &mut State, _: &mut Tx| start(state);
    let control = control.el(|state| &mut state.pages.file_name.edit, changed, done);
    let control = control.on_focus_within_change(|state: &mut State, inside, _| {
        if !inside {
            state.pages.file_name.left();
        }
    });
    field(look, "Name", control)
}

/// The last part of a path, which is what people call a folder.
pub(super) fn folder_name(path: &str) -> &str {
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
    let (name, path, change) = if now.is_empty() {
        ("No folder yet", "", "Choose")
    } else {
        (folder_name(&now), &*now, "Change")
    };
    let shown = if room { path } else { "" };
    let path = rune::text(shown).font(type_scale::TEXT).color(quiet);
    let label = spoken(&[name, shown, change, "the folder"]);
    let from = now.clone();
    let ink = scheme.on_surface;
    let control = ring_inside(states(beside(8.0), look, fill, ink), look)
        .key("folder")
        .h(look.control())
        .px(12.0)
        .radius(corner::CONTROL)
        .role("button")
        .label(label)
        .help(now.clone())
        .focusable(true)
        .on_press(move |_: &mut State, tx: &mut Tx| {
            State::pick_folder(tx, "Save to", &from, |state, dir, _| {
                state.send(Msg::SetOutputDir { dir });
            });
        })
        .child(rune::icon(&icons::FOLDER, 18.0).color(quiet))
        .child(line(name, type_scale::TEXT, ink).min_w(0.0).shrink())
        .child(rest(path.truncate_middle()).flex_basis(0.0))
        .child(uncut(change, type_scale::LABEL, ink));
    field(look, "Folder", control)
}

/// Which of the extras are on, or what there is to choose while none is.
fn hint(options: &Options) -> String {
    let exact = !options.formats.is_empty();
    let extras = [
        ("exact format", exact, options.format.is_some()),
        ("chapters", true, options.split_chapters),
        ("subtitles", options.subtitles_available, options.subtitles),
    ];
    let there = extras.into_iter().filter(|(_, there, _)| *there);
    let on = there.clone().filter(|(_, _, on)| *on);
    let on: Vec<&str> = on.map(|(name, ..)| name).collect();
    if !on.is_empty() {
        return format!("On: {}", on.join(", "));
    }
    let all: Vec<&str> = there.map(|(name, ..)| name).collect();
    let all = all.join(", ");
    let mut letters = all.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// A part of the form behind a row with its name and `detail`, which `turn` opens and closes.
pub(super) fn folded(
    look: &Look,
    [key, title, detail]: [&str; 3],
    open: bool,
    turn: fn(&mut Pages),
    inside: impl FnOnce() -> El,
) -> El {
    let quiet = look.scheme.on_surface_variant;
    let turned = if open { PI } else { 0.0 };
    let sign = rune::icon(&icons::CHEVRON_DOWN, 20.0).color(quiet);
    let sign = sign.icon_rotation(turned);
    let head = pressed(look, look.row_line(), false)
        .key(key)
        .role("button")
        .label(format!("{title} {detail}"))
        .expanded(open)
        .on_press(move |state: &mut State| turn(&mut state.pages))
        .child(line(title, type_scale::SECTION, look.scheme.on_surface).nowrap())
        .child(rest(line(detail, type_scale::SECOND, quiet)).align(Align::End))
        .child(sign);
    let inside = open.then(|| inside().transition(Transition::opacity()));
    below(4.0).child(head).children(inside)
}

/// What few people change, folded away until it is asked for. It is the end of the form, so that
/// nothing moves when it opens, and stays open for the next link.
pub(super) fn further(state: &State, look: &Look, options: &Options) -> El {
    folded(
        look,
        ["further", "More options", &hint(options)],
        state.pages.further,
        |pages| pages.further = !pages.further,
        || extras(state, look, options).key("extras"),
    )
}

/// One exact format of the source, for those who want it.
fn exact(state: &State, look: &Look, options: &Options) -> Option<El> {
    if options.formats.is_empty() {
        return None;
    }
    let mut formats = vec![plain("", "Chosen by the quality")];
    formats.extend(options.formats.iter().cloned());
    let now = options.format.as_deref().unwrap_or_default();
    let choose = |state: &mut State, value: &str, _: &mut Tx| {
        let id = (!value.is_empty()).then(|| value.to_owned());
        state.send(Msg::SetFormat { id });
    };
    let words = ["exact", "Exact source format"];
    let menu = select(state, look, words, &formats, now, None, choose);
    Some(field(look, "Format", menu).min_h(look.row_line() + 8.0))
}

/// A choice about which there is nothing more to say.
pub(super) fn plain(value: &str, label: &str) -> Choice {
    Choice {
        value: value.to_owned(),
        label: label.to_owned(),
        detail: String::new(),
    }
}

/// A line of the form with a switch at its end, and `between` before it.
pub(super) fn toggle(
    look: &Look,
    [key, title, detail]: [&str; 3],
    on: bool,
    between: Option<El>,
    change: fn(bool) -> Msg,
) -> El {
    let scheme = &look.scheme;
    let detail = words(detail, type_scale::META, scheme.on_surface_variant);
    let press = move |state: &mut State| state.send(change(!on));
    let both = rest(rune::col())
        .child(words(title, type_scale::TEXT, scheme.on_surface))
        .child(detail.wrap_anywhere());
    beside(16.0)
        .w_full()
        .min_w(0.0)
        .min_h(look.row())
        .child(both)
        .children(between)
        .child(switch(look, key, title, on, press))
}

fn extras(state: &State, look: &Look, options: &Options) -> El {
    let detail = "One more file for each chapter, where the source has them.";
    let words = ["chapters", "Split by chapters", detail];
    let chapters = toggle(look, words, options.split_chapters, None, |on| {
        Msg::SetSplitChapters { on }
    });
    let subtitles = options.subtitles_available.then(|| {
        let on = options.subtitles;
        // In the same line, so that the switch moves nothing.
        let language = on.then(|| language(state, look, options));
        let detail = "Beside the video, where the source has them.";
        let words = ["subtitles", "Save subtitles", detail];
        toggle(look, words, on, language, |on| Msg::SetSubtitles { on })
    });
    let exact = exact(state, look, options);
    rune::col()
        .w_full()
        .children(exact)
        .child(chapters)
        .children(subtitles)
}

fn language(state: &State, look: &Look, options: &Options) -> El {
    let now = &options.subtitle_language;
    let mut languages = Vec::from(LANGUAGES.map(|(value, label)| plain(value, label)));
    // The settings can hold another one, written by hand or by an older version.
    if !languages.iter().any(|language| language.value == *now) {
        languages.push(plain(now, now));
    }
    let choose = |state: &mut State, language: &str, _: &mut Tx| {
        let language = language.to_owned();
        state.send(Msg::SetSubtitleLanguage { language });
    };
    let words = ["language", "Language of the subtitles"];
    select(state, look, words, &languages, now, Some(136.0), choose)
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
pub(super) fn result(options: &Options) -> String {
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
    let label = "Download";
    match &draft.problem {
        _ if draft.can_start => {
            let folder = folder_name(&options.output_dir);
            let to = match &draft.playlist {
                Some(playlist) if options.playlist_folder && !playlist.folder.is_empty() => {
                    let own = &playlist.folder;
                    format!("to {folder}, in \u{201c}\u{2068}{own}\u{2069}\u{201d}")
                }
                _ => format!("to {folder}"),
            };
            (result(options), to, &draft.start_label)
        }
        // Why it cannot start is said where it can be read, not on a button that is greyed out.
        Some(problem) => (problem.message.clone(), problem.suggestion.clone(), label),
        None => {
            let to = "Choose at least one item.".to_owned();
            (draft.start_label.clone(), to, label)
        }
    }
}

/// The one thing to do, with what comes out of it. It is always in sight at the foot of the page.
pub(super) fn foot(look: &Look, draft: &Draft) -> El {
    let (said, to, label) = outcome(draft);
    let scheme = &look.scheme;
    let to = (!to.is_empty()).then(|| line(to, type_scale::SECOND, scheme.on_surface_variant));
    let lines = rest(rune::col())
        .child(line(said, type_scale::LABEL, scheme.on_surface))
        .children(to);
    ending(look, lines, label, draft.can_start)
}

/// The same while nobody knows what the link leads to.
pub(super) fn waiting(look: &Look) -> El {
    let says = "Looking the link up";
    let said = rest(beside(12.0))
        .role("status")
        .label(says)
        .child(spinner(16.0, look.scheme.primary))
        .child(line(says, type_scale::TEXT, look.scheme.on_surface_variant));
    ending(look, said, "Download", false)
}

fn ending(look: &Look, said: El, label: &str, ready: bool) -> El {
    let button = Kind::Filled.button(look, "start", label);
    let button = button.icon(&icons::DOWNLOAD).disabled(!ready);
    let button = button.on_press(start).h(look.field());
    beside(24.0).key("act").w_full().child(said).child(button)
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
        for at in 0..32 {
            let on = |bit: u32| at & (1 << bit) != 0;
            // One can only be chosen where there are some.
            if on(0) && !on(4) {
                continue;
            }
            let options = Options {
                format: on(0).then(|| "137".to_owned()),
                split_chapters: on(1),
                subtitles: on(2),
                subtitles_available: on(3),
                formats: on(4).then(|| plain("137", "1080p")).into_iter().collect(),
                ..Options::default()
            };
            let hint = hint(&options);
            let any = on(0) || on(1) || on(2) && on(3);
            assert_eq!(hint.starts_with("On: "), any, "{hint}");
            let named = |name: &str| hint.to_lowercase().contains(name);
            assert_eq!(
                named("exact format"),
                if any { on(0) } else { on(4) },
                "{hint}"
            );
            assert_eq!(named("chapters"), !any || on(1), "{hint}");
            assert_eq!(named("subtitles"), on(3) && (!any || on(2)), "{hint}");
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
