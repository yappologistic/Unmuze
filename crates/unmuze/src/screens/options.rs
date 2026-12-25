//! What is asked before a download: its format, its file, and the extras.

use rune::{El, Icon, Transition, Tx};
use rusty_glass::components::{Button as GlassButton, Ground, Size};
use rusty_glass::material3::{Role, shape, state};
use unmuze_link::protocol::{Choice, Draft, Mode, Msg, Options};

use super::download::{NARROW, WIDEST};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{
    Button, Kind, RING, Segments, Select, TextField, card, foot_bar, line, switch, words,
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

/// The height of the bar at the foot.
pub(super) const FOOT: f32 = 72.0;

/// Audio or video, if there is a choice.
pub(super) fn modes(look: &Look, options: &Options) -> Option<El> {
    if options.modes.len() < 2 {
        return None;
    }
    let modes = options.modes.clone();
    let now = modes.iter().position(|mode| *mode == options.mode);
    let mut segments = Segments::new(look, "mode", "Audio or video", now.unwrap_or_default());
    for mode in &modes {
        segments = match mode {
            Mode::Audio => segments.icon_item(&icons::MUSIC_NOTE, "Audio"),
            Mode::Video => segments.icon_item(&icons::MOVIE, "Video"),
        };
    }
    Some(
        segments
            .wide()
            .on_choose(move |state: &mut State, index, _| {
                if let Some(mode) = modes.get(index).copied() {
                    state.send(Msg::SetMode { mode });
                }
            }),
    )
}

/// The height of one quality.
pub(super) fn quality_height(look: &Look) -> f32 {
    if look.compact { 48.0 } else { 56.0 }
}

/// How many qualities stand beside each other: two where there are many and room for it, so that
/// audio and video take about the same height.
pub(super) fn abreast(look: &Look, qualities: usize) -> usize {
    if qualities > 3 && look.room(WIDEST) >= NARROW {
        2
    } else {
        1
    }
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

/// Audio or video, and how good.
pub(super) fn format(look: &Look, options: &Options) -> El {
    let exact = options.format.is_some();
    let (rows, now) = offered(options);
    let across = abreast(look, rows.len());
    let last = rows.len().div_ceil(across).saturating_sub(1);
    let list = rune::col()
        .key("presets")
        .w_full()
        .gap(2.0)
        .role("radiogroup")
        .label("Quality")
        .focus_group()
        .children(rows.chunks(across).enumerate().map(|(line, some)| {
            let end = some.len() - 1;
            // One that is left over takes the whole line.
            rune::row()
                .w_full()
                .gap(2.0)
                .children(some.iter().enumerate().map(|(at, preset)| {
                    let on = !exact && preset.value == now;
                    let [first, last] = [line == 0, line == last];
                    let [left, right] = [at == 0, at == end];
                    // Round where it is a corner of them all.
                    let corners = [first && left, first && right, last && right, last && left];
                    quality(look, preset, on, corners)
                }))
        }));
    card(look).children(modes(look, options)).child(list)
}

/// The size of a file, which people compare, apart from what else its quality says: at the end of
/// the first line nothing cuts it. "About" at the front is meant for the size too.
fn apart(detail: &str) -> (&str, Option<String>) {
    match detail.rsplit_once(" · ") {
        Some((kind, size)) if ["KB", "MB", "GB"].iter().any(|unit| size.ends_with(unit)) => {
            let about = if kind.starts_with("About ") {
                "about "
            } else {
                ""
            };
            (kind, Some(format!("{about}{size}")))
        }
        _ => (detail, None),
    }
}

/// One quality: its name and what one gets for it.
fn quality(look: &Look, choice: &Choice, on: bool, corners: [bool; 4]) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let (fill, ink) = if on {
        look.selected()
    } else {
        (scheme.surface_container_high, scheme.on_surface)
    };
    let mark = if on { scheme.primary } else { quiet };
    let value = choice.value.clone();
    let (kind, size) = apart(&choice.detail);
    let corners = corners.map(|outer| {
        if on || outer {
            shape::LARGE
        } else {
            shape::EXTRA_SMALL
        }
    });
    let mut dot = rune::row()
        .size(20.0, 20.0)
        .center()
        .radius(shape::full(20.0))
        .border(2.0, mark)
        .a11y_hidden();
    if on {
        dot = dot.child(
            rune::el()
                .size(10.0, 10.0)
                .radius(5.0)
                .fill(mark)
                .transition(Transition::opacity().combined(Transition::scale(0.4))),
        );
    }
    rune::row()
        .key(format!("preset/{}", choice.value))
        .w_frac(1.0)
        .shrink()
        .min_w(0.0)
        .h(quality_height(look))
        .px(14.0)
        .gap(12.0)
        .items_center()
        .corners(corners)
        .fill(fill)
        .hover_fill(state::layer(fill, ink, state::HOVER))
        .press_fill(state::layer(fill, ink, state::PRESSED))
        .motion(look.motion.fast_spatial)
        .focus_ring(RING[0], -RING[0], scheme.primary)
        .role("radio")
        .label(format!("{} {}", choice.label, choice.detail))
        .checked(on)
        .focus_selected(on)
        .focusable(true)
        .press_on_return()
        .on_press(move |state: &mut State| {
            let preset = value.clone();
            state.send(Msg::SetPreset { preset });
        })
        .child(dot)
        .child(
            rune::col()
                .min_w(0.0)
                .grow(1.0)
                .child(
                    rune::row()
                        .w_full()
                        .gap(8.0)
                        .items_center()
                        .child(
                            line(&*choice.label, type_scale::TITLE_SMALL, ink)
                                .min_w(0.0)
                                .grow(1.0),
                        )
                        .children(
                            size.map(|size| line(size, type_scale::BODY_SMALL, quiet).nowrap()),
                        ),
                )
                .child(line(kind, type_scale::BODY_SMALL, quiet).help_when_truncated(kind)),
        )
}

/// What the extras are, or which of them are on. Short enough for the narrow column.
fn hint(options: &Options) -> String {
    let set = [
        options.format.is_some().then_some("exact format"),
        options.split_chapters.then_some("chapters"),
        (options.subtitles && options.subtitles_available).then_some("subtitles"),
    ];
    let set: Vec<&str> = set.into_iter().flatten().collect();
    match &*set {
        [] if options.subtitles_available => "Chapters, subtitles".to_owned(),
        [] => "Chapters, exact format".to_owned(),
        [one] => format!("On: {one}"),
        more => format!("{} are on", more.len()),
    }
}

/// What few people change, folded away until it is asked for. It stays open for the next link.
pub(super) fn further(state: &State, look: &Look, options: &Options) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let open = state.pages.further;
    let detail = hint(options);
    let fill = scheme.surface_container_low;
    let head = rune::row()
        .key("further")
        .w_full()
        .h(if look.compact { 48.0 } else { 56.0 })
        .px(look.inset())
        .gap(12.0)
        .items_center()
        .radius(look.corner())
        .fill(fill)
        .hover_fill(state::layer(fill, scheme.on_surface, state::HOVER))
        .press_fill(state::layer(fill, scheme.on_surface, state::PRESSED))
        .focus_ring(RING[0], -RING[0], scheme.primary)
        .role("button")
        .label(format!("More options {detail}"))
        .expanded(open)
        .focusable(true)
        .press_on_return()
        .on_press(|state: &mut State| state.pages.further = !state.pages.further)
        .child(rune::icon(&icons::TUNE, 22.0).color(quiet))
        .child(line("More options", type_scale::TITLE_SMALL, scheme.on_surface).nowrap())
        .child(
            line(detail, type_scale::BODY_MEDIUM, quiet)
                .min_w(0.0)
                .grow(1.0),
        )
        .child(
            rune::icon(&icons::KEYBOARD_ARROW_DOWN, 24.0)
                .color(quiet)
                .icon_rotation(if open { std::f32::consts::PI } else { 0.0 }),
        );
    let mut card = rune::col()
        .w_full()
        .radius(look.corner())
        .fill(fill)
        .child(head);
    if open {
        card = card.child(
            extras(state, look, options)
                .key("extras")
                .px(look.inset())
                .pb(look.inset())
                .transition(Transition::opacity().combined(Transition::offset(0.0, -8.0))),
        );
    }
    card
}

/// One exact format of the source, for those who want it.
fn exact(state: &State, look: &Look, options: &Options) -> Option<El> {
    if options.formats.is_empty() {
        return None;
    }
    let mut formats = vec![plain("", "Chosen by the quality")];
    formats.extend(options.formats.iter().cloned());
    let menu = Select::new(
        state,
        look,
        "exact",
        "Exact source format",
        &formats,
        options.format.as_deref().unwrap_or_default(),
    )
    .on_choose(|state: &mut State, value, _| {
        let id = (!value.is_empty()).then(|| value.to_owned());
        state.send(Msg::SetFormat { id });
    });
    Some(labelled(look, "Exact source format", menu))
}

fn plain(value: &str, label: &str) -> Choice {
    Choice {
        value: value.to_owned(),
        label: label.to_owned(),
        detail: String::new(),
    }
}

/// A control with its name above it.
pub(super) fn labelled(look: &Look, name: &str, control: El) -> El {
    let quiet = look.scheme.on_surface_variant;
    rune::col()
        .w_full()
        .min_w(0.0)
        .gap(6.0)
        .child(
            line(name, type_scale::LABEL_MEDIUM, quiet)
                .px(4.0)
                .a11y_hidden(),
        )
        .child(control)
}

/// What the file is called and where it goes.
pub(super) fn file(state: &State, look: &Look, options: &Options) -> El {
    let name = TextField::new(look, "file-name", &state.pages.file_name.edit, "File name")
        .placeholder("Named by its title")
        .suffix(&*options.extension)
        .fill(look.scheme.surface_container_high)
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
    card(look)
        .key("file")
        .child(name.w_full())
        .child(folder(look, options))
}

/// The last part of a path, which is what people call a folder.
fn folder_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or(path)
}

/// The folder, with a button that opens the system's dialog.
pub(super) fn folder(look: &Look, options: &Options) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let now = options.output_dir.clone();
    let (name, path) = if options.output_dir.is_empty() {
        ("No folder yet", "Choose where the file goes")
    } else {
        (folder_name(&options.output_dir), &*options.output_dir)
    };
    let path = rune::text(path)
        .font(type_scale::BODY_SMALL)
        .color(quiet)
        .truncate_middle()
        .help_when_truncated(path);
    let change = Button::new(look, "folder", "Change")
        .kind(Kind::Outlined)
        .on_press(move |_: &mut State, tx: &mut Tx| {
            State::pick_folder(tx, "Save to", &now, |state, dir, _| {
                state.send(Msg::SetOutputDir { dir });
            });
        })
        .el()
        .label("Change the folder");
    rune::row()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .items_center()
        .child(rune::icon(&icons::FOLDER, 22.0).color(quiet))
        .child(
            rune::col()
                .min_w(0.0)
                .grow(1.0)
                .child(line(name, type_scale::BODY_LARGE, scheme.on_surface))
                .child(path),
        )
        .child(change)
}

/// A line with a switch.
pub(super) fn toggle(
    state: &State,
    look: &Look,
    key: &str,
    (icon, title, detail): (&'static Icon, &str, &str),
    on: bool,
    change: fn(bool) -> Msg,
) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    rune::row()
        .w_full()
        .min_w(0.0)
        .gap(12.0)
        .items_center()
        .child(rune::icon(icon, 22.0).color(quiet))
        .child(
            rune::col()
                .min_w(0.0)
                .grow(1.0)
                .child(words(title, type_scale::BODY_LARGE, scheme.on_surface))
                .child(words(detail, type_scale::BODY_SMALL, quiet).wrap_anywhere()),
        )
        .child(switch(
            state,
            look,
            key,
            title,
            on,
            move |state: &mut State| state.send(change(!on)),
        ))
}

pub(super) fn extras(state: &State, look: &Look, options: &Options) -> El {
    let mut card = rune::col()
        .w_full()
        .gap(16.0)
        .children(exact(state, look, options))
        .child(toggle(
            state,
            look,
            "chapters",
            (
                &icons::SPLITSCREEN,
                "Split by chapters",
                "One more file for each chapter, where the source has them.",
            ),
            options.split_chapters,
            |on| Msg::SetSplitChapters { on },
        ));
    if !options.subtitles_available {
        return card;
    }
    card = card.child(toggle(
        state,
        look,
        "subtitles",
        (
            &icons::SUBTITLES,
            "Save subtitles",
            "Beside the video, where the source has them.",
        ),
        options.subtitles,
        |on| Msg::SetSubtitles { on },
    ));
    if !options.subtitles {
        return card;
    }
    let now = &options.subtitle_language;
    let mut languages: Vec<Choice> = LANGUAGES
        .iter()
        .map(|(value, label)| plain(value, label))
        .collect();
    // The settings can hold another one, written by hand or by an older version.
    if !languages.iter().any(|language| language.value == *now) {
        languages.push(plain(now, now));
    }
    let menu = Select::new(
        state,
        look,
        "language",
        "Language of the subtitles",
        &languages,
        now,
    )
    .on_choose(|state: &mut State, language, _| {
        let language = language.to_owned();
        state.send(Msg::SetSubtitleLanguage { language });
    });
    card.child(menu.pl(34.0))
}

/// Puts what is on the page into the queue.
fn start(state: &mut State) {
    let draft = std::sync::Arc::clone(&state.core.draft);
    if draft.can_start {
        state.pages.start(&draft);
        state.send(Msg::Start);
    }
}

/// What will be saved, in few words.
fn summary(options: &Options) -> String {
    let ending = options.extension.trim_start_matches('.').to_uppercase();
    let label = |choices: &[Choice], value: &str| {
        choices
            .iter()
            .find(|choice| choice.value == value)
            .map(|choice| choice.label.clone())
    };
    let quality = match &options.format {
        Some(id) => label(&options.formats, id),
        None => label(&options.presets, &options.preset),
    };
    match quality {
        // "MP4 1080p" says the ending already.
        Some(quality) if quality.starts_with(&ending) => quality,
        Some(quality) => format!("{ending} · {quality}"),
        None => ending,
    }
}

/// What comes out, where it goes, and the name of the button.
fn outcome(draft: &Draft) -> (String, String, &str) {
    let to = format!("to {}", folder_name(&draft.options.output_dir));
    // Why it cannot start is said where it can be read, not on a button that is greyed out.
    match &draft.problem {
        _ if draft.can_start => (summary(&draft.options), to, &*draft.start_label),
        Some(problem) => ("No folder yet".into(), problem.message.clone(), "Download"),
        None => (draft.start_label.clone(), to, "Download"),
    }
}

/// The one thing to do, at the end of a page that is seen whole.
pub(super) fn act(look: &Look, draft: &Draft) -> El {
    let scheme = &look.scheme;
    let (said, to, label) = outcome(draft);
    let button = Button::new(look, "start", label)
        .kind(Kind::Filled)
        .icon(&icons::DOWNLOAD)
        .disabled(!draft.can_start)
        .on_press(start)
        .el();
    rune::row()
        .key("act")
        .w_full()
        .h(FOOT)
        .pl(look.inset() + 4.0)
        .pr(look.inset())
        .gap(16.0)
        .items_center()
        .radius(look.corner())
        .fill(scheme.surface_container_low)
        .child(
            rune::col()
                .min_w(0.0)
                .grow(1.0)
                .child(line(said, type_scale::TITLE_SMALL, scheme.on_surface))
                .child(line(to, type_scale::BODY_SMALL, scheme.on_surface_variant)),
        )
        .child(button)
}

/// The same, floating over a page that is longer than the window.
pub(super) fn foot(state: &State, look: &Look, draft: &Draft) -> El {
    let (said, to, label) = outcome(draft);
    // As wide as what is in it: the words, the button with its sign, and what is around them.
    let words = run(&said, 7.6).max(run(&to, 6.4)).max(88.0);
    let width = (words + run(label, 8.8) + 148.0).min(look.room(WIDEST).min(520.0));
    foot_bar(
        state,
        look,
        "start-bar",
        [width, FOOT],
        |ground: &Ground<'_>| {
            let button = GlassButton::new(&look.scheme, "start", label)
                .icon(&icons::DOWNLOAD)
                .size(Size::Medium)
                .color(if draft.can_start {
                    look.main
                } else {
                    Role::Surface
                })
                .disabled(!draft.can_start)
                .on_press(start)
                .on(ground);
            let said = rune::text(said)
                .font(type_scale::TITLE_SMALL)
                .live_text_color(ground.ink())
                .truncate();
            let to = line(to, type_scale::BODY_SMALL, ground.quiet());
            rune::row()
                .w_full()
                .h_full()
                .pl(24.0)
                .pr(8.0)
                .gap(16.0)
                .items_center()
                .child(rune::col().min_w(0.0).grow(1.0).child(said).child(to))
                .child(button)
        },
    )
}

/// About how many points `words` take, at so many for a letter. Signs of the wide scripts take
/// twice that.
fn run(words: &str, letter: f32) -> f32 {
    words
        .chars()
        .map(|sign| if sign >= '\u{1100}' { 2.0 } else { 1.0 })
        .sum::<f32>()
        * letter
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
    fn the_hint_beside_more_options_is_short_and_names_no_extra_that_is_not_there() {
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
            assert!(hint.chars().count() <= 22, "{hint} is cut at 1120 wide");
            assert!(on(3) || !hint.contains("subtitles"), "{hint}");
        }
    }

    #[test]
    fn the_size_of_a_file_stands_apart_where_it_is_known() {
        for (detail, kind, size) in [
            ("2160p · MP4 · 512 MB", "2160p · MP4", Some("512 MB")),
            (
                "720p · MP4 · about 1.2 GB",
                "720p · MP4",
                Some("about 1.2 GB"),
            ),
            (
                "About 240 kbps · MP3 · 5.7 MB",
                "About 240 kbps · MP3",
                Some("about 5.7 MB"),
            ),
            (
                "Uncompressed · about 900 KB",
                "Uncompressed",
                Some("about 900 KB"),
            ),
            ("129 kbps · M4A", "129 kbps · M4A", None),
            ("MP3, plays everywhere", "MP3, plays everywhere", None),
            ("", "", None),
        ] {
            assert_eq!(apart(detail), (kind, size.map(str::to_owned)));
        }
    }

    #[test]
    fn the_foot_says_what_comes_out() {
        let mut options = fixtures::draft_single(0, Mode::Audio).options;
        assert_eq!(summary(&options), "MP3 · Best");
        options.preset = "audio-mp3".into();
        assert_eq!(summary(&options), "MP3");
        options.format = Some("140".into());
        assert_eq!(summary(&options), "MP3 · AAC");
    }
}
