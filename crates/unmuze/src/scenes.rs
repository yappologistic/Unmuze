//! Every state of the window with made-up content, for pictures and tests.

use std::collections::BTreeMap;
use std::sync::{LazyLock, Mutex, PoisonError};

use rune::Pixels;
use unmuze_link::protocol::{
    Appearance, Choice, Download, Event, Mode, Notice, NoticeAction, PlatformDefault,
    PlatformDefaults, Problem, Queue, Settings, SettingsView, Status, Tone, Tool, Tools, Update,
    UpdateStage,
};

use crate::app::{Dead, Page, State};
use crate::palette::Palette;
use crate::screens::fixtures;
use crate::screens::settings::{self, Section};
use crate::theme;

type Scene = (&'static str, fn(&mut State));

/// The scenes of the window itself, and of Settings and Help.
const OWN: &[Scene] = &[
    ("palette", |state| {
        fixtures::get("library").unwrap_or(|_| ())(state);
        state.palette = Some(Palette::default());
    }),
    ("palette-found", |state| {
        fixtures::get("library").unwrap_or(|_| ())(state);
        state.palette = Some(Palette::typed("li"));
    }),
    ("accent", |state| {
        look(state, |look| "accent".clone_into(&mut look.backdrop));
    }),
    ("foot", |state| {
        page(state, Page::Help);
        look(state, |look| "bottom".clone_into(&mut look.navigation));
    }),
    ("foot-settings", |state| {
        page(state, Page::Settings);
        look(state, |look| "bottom".clone_into(&mut look.navigation));
        put(state, Event::Queue(running(3)));
    }),
    ("foot-download", |state| {
        fixtures::get("download-video").unwrap_or(|_| ())(state);
        look(state, |look| "bottom".clone_into(&mut look.navigation));
    }),
    ("signs", |state| {
        page(state, Page::Help);
        look(state, |look| look.labels = false);
        state.pointed = Some(Page::Settings);
    }),
    ("signs-activity", |state| {
        page(state, Page::Library);
        look(state, |look| look.labels = false);
        put(state, Event::Queue(running(12)));
        state.pointed = Some(Page::Queue);
    }),
    ("activity", |state| {
        page(state, Page::Settings);
        put(state, Event::Queue(running(3)));
    }),
    ("activity-done", |state| {
        page(state, Page::Help);
        ended(state, Status::Completed);
    }),
    ("activity-failed", |state| {
        page(state, Page::Help);
        ended(state, Status::Failed);
    }),
    ("dropping", |state| {
        page(state, Page::Help);
        state.dropping = true;
    }),
    ("settings", |state| page(state, Page::Settings)),
    ("settings-downloads", |state| {
        section(state, Section::Downloads);
    }),
    ("settings-tools", |state| section(state, Section::Tools)),
    ("settings-updates", |state| section(state, Section::Updates)),
    ("settings-sites", |state| {
        section(state, Section::Downloads);
        state.settings.open_sites();
    }),
    ("settings-menu", |state| {
        section(state, Section::Downloads);
        state.menu = Some("quality/default".to_owned());
    }),
    ("settings-ask", |state| {
        page(state, Page::Settings);
        settings::ask_to_reset(state);
    }),
    ("settings-tools-missing", |state| {
        section(state, Section::Tools);
        put(state, Event::Tools(tools_missing()));
    }),
    ("tools-old", |state| {
        page(state, Page::Download);
        put(state, Event::Draft(fixtures::draft_empty()));
        put(state, Event::Tools(tools_old()));
    }),
    ("settings-tools-old", |state| {
        section(state, Section::Tools);
        put(state, Event::Tools(tools_old()));
    }),
    ("settings-in-use", |state| {
        section(state, Section::Tools);
        put(state, Event::Queue(running(1)));
    }),
    ("settings-installing", |state| {
        section(state, Section::Tools);
        put(state, Event::Tools(tools_installing()));
    }),
    ("settings-update", |state| {
        section(state, Section::Updates);
        put(state, Event::Update(update()));
    }),
    ("settings-compact", |state| {
        page(state, Page::Settings);
        look(state, |look| "compact".clone_into(&mut look.density));
    }),
    ("settings-large", |state| {
        page(state, Page::Settings);
        look(state, |look| look.scale = 150);
    }),
    ("settings-contrast", |state| {
        page(state, Page::Settings);
        look(state, |look| "high".clone_into(&mut look.contrast));
    }),
    ("settings-green", |state| {
        page(state, Page::Settings);
        look(state, |look| {
            "#00695c".clone_into(&mut look.accent);
            "vibrant".clone_into(&mut look.style);
            look.glass = 100;
        });
    }),
    ("help", |state| page(state, Page::Help)),
    ("notice", |state| {
        page(state, Page::Help);
        state.notice = Notice {
            tone: Tone::Success,
            message: "Saved \"The Long Way Down to the Sea, Recorded Live at the Old Ropeworks\"."
                .to_owned(),
            action: Some(NoticeAction::OpenFile { id: "1".to_owned() }),
            ..Notice::default()
        };
        state.notice_shown = true;
        state.notice_until = f64::INFINITY;
    }),
    ("setup", |state| {
        page(state, Page::Download);
        put(state, Event::Draft(fixtures::draft_empty()));
        put(state, Event::Tools(tools_missing()));
    }),
    ("setup-failed", |state| {
        page(state, Page::Download);
        put(state, Event::Draft(fixtures::draft_empty()));
        put(state, Event::Tools(tools_failed()));
    }),
    ("setup-installing", |state| {
        page(state, Page::Download);
        put(state, Event::Draft(fixtures::draft_empty()));
        put(state, Event::Tools(tools_installing()));
    }),
    ("stopped", |state| {
        page(state, Page::Help);
        state.dead = Some(Dead {
            message: "The part of Unmuze that downloads has stopped.".to_owned(),
            detail: "signal: 11 (SIGSEGV)\nqueue: started 3 downloads".to_owned(),
        });
    }),
];

/// All scenes: those of this file, then those of the other pages.
pub(crate) static ALL: LazyLock<Vec<Scene>> = LazyLock::new(|| [OWN, fixtures::SCENES].concat());

/// Takes in an event as if the core had said it.
pub(crate) fn put(state: &mut State, event: Event) {
    state.pages.on_event(&event);
    state.activity.on_event(&event);
    if let Event::Settings(view) = &event {
        state.settings.on_settings(view);
    }
    state.core.apply(event);
}

/// The window on `page`, with settings and tools in order.
pub(crate) fn page(state: &mut State, page: Page) {
    put(state, Event::Settings(settings()));
    put(state, Event::Tools(tools_ready()));
    put(
        state,
        Event::Update(Update {
            stage: UpdateStage::Current,
            current: env!("CARGO_PKG_VERSION").to_owned(),
            message: "This is the newest version.".to_owned(),
            ..Update::default()
        }),
    );
    state.page = page;
}

/// The settings with one of their sections open.
pub(crate) fn section(state: &mut State, section: Section) {
    page(state, Page::Settings);
    *state.settings.section() = section;
}

/// The settings with another appearance.
pub(crate) fn look(state: &mut State, change: fn(&mut Appearance)) {
    let mut view = settings();
    change(&mut view.settings.appearance);
    put(state, Event::Settings(view));
}

/// So many downloads, the first of them on its way.
pub(crate) fn running(many: u32) -> Queue {
    Queue {
        active: many,
        fraction: 0.64,
        items: (0..many)
            .map(|id| Download {
                id: id.to_string(),
                status: if id == 0 {
                    Status::Downloading
                } else {
                    Status::Waiting
                },
                ..Download::default()
            })
            .collect(),
        ..Queue::default()
    }
}

/// Some downloads that have just ended.
fn ended(state: &mut State, status: Status) {
    let mut queue = running(2);
    put(state, Event::Queue(queue.clone()));
    queue.active = 0;
    for item in &mut queue.items {
        item.status = status;
    }
    put(state, Event::Queue(queue));
    state.activity_until = f64::INFINITY;
}

pub(crate) fn settings() -> SettingsView {
    let video = PlatformDefault {
        mode: Mode::Video,
        quality: "balanced".to_owned(),
    };
    let audio = PlatformDefault {
        mode: Mode::Audio,
        quality: "best".to_owned(),
    };
    SettingsView {
        appearance_changed: true,
        downloads_changed: true,
        settings: Settings {
            theme: "system".to_owned(),
            default_output_folder: "/home/mira/Downloads".to_owned(),
            default_format: Mode::Audio,
            default_quality: "best".to_owned(),
            platform_defaults: PlatformDefaults {
                you_tube: video.clone(),
                sound_cloud: audio.clone(),
                tik_tok: video.clone(),
                instagram: video.clone(),
                twitter: video,
                pinterest: audio,
            },
            playlist_concurrency: 2,
            playlist_folder_mode: true,
            keep_history: true,
            auto_check: true,
            file_name_pattern: "creatorTitle".to_owned(),
            playlist_numbers: false,
            embed_metadata: true,
            embed_thumbnail: true,
            check_updates: true,
            appearance: theme::appearance(),
        },
        audio_presets: presets(Mode::Audio),
        video_presets: presets(Mode::Video),
        file_name_example: "Mira Holt - Glass Harbour.mp3".to_owned(),
    }
}

fn presets(mode: Mode) -> Vec<Choice> {
    fixtures::draft_single(0, mode).options.presets
}

fn tool(name: &str, purpose: &str, version: &str) -> Tool {
    let ready = !version.is_empty();
    Tool {
        name: name.to_owned(),
        purpose: purpose.to_owned(),
        version: version.to_owned(),
        source: if ready { "managed" } else { "missing" }.to_owned(),
        ready,
        message: if ready { "" } else { "Not found" }.to_owned(),
        bytes: if name == "yt-dlp" {
            39_875_976
        } else {
            47_907_608
        },
        fraction: if ready { 1.0 } else { 0.0 },
        update: String::new(),
    }
}

pub(crate) fn tools_ready() -> Tools {
    Tools {
        checked: true,
        ready: true,
        message: "Both tools are ready".to_owned(),
        items: vec![
            tool("yt-dlp", "Reads links and gets media", "2026.12.08"),
            tool("FFmpeg", "Joins and converts audio and video", "8.0.1"),
        ],
        ..Tools::default()
    }
}

/// Tools of an earlier Unmuze, one of which has a newer version.
pub(crate) fn tools_old() -> Tools {
    let mut tools = tools_ready();
    "yt-dlp 2026.12.12 can be installed".clone_into(&mut tools.message);
    if let Some(tool) = tools.items.first_mut() {
        "2026.06.09".clone_into(&mut tool.version);
        "2026.12.12".clone_into(&mut tool.update);
        "Using managed yt-dlp 2026.06.09. Version 2026.12.12 can take its place."
            .clone_into(&mut tool.message);
    }
    tools
}

pub(crate) fn tools_missing() -> Tools {
    Tools {
        checked: true,
        message: "yt-dlp and FFmpeg are missing".to_owned(),
        items: vec![
            tool("yt-dlp", "Reads links and gets media", ""),
            tool("FFmpeg", "Joins and converts audio and video", ""),
        ],
        ..Tools::default()
    }
}

pub(crate) fn tools_failed() -> Tools {
    Tools {
        problem: Some(Problem {
            message: "The managed tool could not be downloaded.".to_owned(),
            suggestion: "Check your internet connection and your free disk space, then try again."
                .to_owned(),
        }),
        ..tools_missing()
    }
}

pub(crate) fn tools_installing() -> Tools {
    Tools {
        installing: true,
        items: vec![
            Tool {
                fraction: 1.0,
                ..tool("yt-dlp", "Reads links and gets media", "2026.12.08")
            },
            Tool {
                fraction: 0.42,
                ..tool("FFmpeg", "Joins and converts audio and video", "")
            },
        ],
        fraction: 0.71,
        message: "Getting FFmpeg, 20 of 48 MB".to_owned(),
        ..tools_missing()
    }
}

fn update() -> Update {
    Update {
        stage: UpdateStage::Available,
        current: env!("CARGO_PKG_VERSION").to_owned(),
        version: "0.7.0".to_owned(),
        notes: "Playlists open twice as fast.\nLong titles are no longer cut on Windows."
            .to_owned(),
        message: "Version 0.7.0 is ready to install.".to_owned(),
        can_install: true,
        ..Update::default()
    }
}

/// Pixels of a made-up picture, 16 by 9.
const WIDE: u16 = 320;
const HIGH: u16 = 180;
/// As many different ones there are. Each is kept, and a long playlist goes through them again.
const MOST: u16 = 30;

/// The sky above and at the horizon, the sun, and the hills from far to near.
const VIEWS: [[u32; 6]; 6] = [
    [
        0x2b_3a55, 0xe8_a87c, 0xff_e3b8, 0x9a_6a6a, 0x5c_4658, 0x2c_2a3c,
    ],
    [
        0x8f_b8c9, 0xe9_efe6, 0xff_ffff, 0x9d_b8ac, 0x5f_8a7b, 0x2f_5249,
    ],
    [
        0x1c_2433, 0x4a_6076, 0xf2_ead3, 0x3b_4d5f, 0x28_3646, 0x16_1e2a,
    ],
    [
        0xd9_c7a8, 0xf3_e7d0, 0xff_f8ea, 0xc7_9f73, 0x9b_6b48, 0x5d_3f30,
    ],
    [
        0x5b_5a86, 0xd8_a7b1, 0xff_e6d5, 0x8d_7198, 0x5a_4c78, 0x32_2d50,
    ],
    [
        0x3f_6f7c, 0xbf_d8c8, 0xff_f3c9, 0x6f_9a8f, 0x3e_6a68, 0x1e_3d42,
    ],
];

fn parts(rgb: u32) -> [f32; 3] {
    let [_, parts @ ..] = rgb.to_be_bytes();
    parts.map(f32::from)
}

fn mix(mut one: [f32; 3], other: [f32; 3], share: f32) -> [f32; 3] {
    for (one, other) in one.iter_mut().zip(other) {
        *one += (other - *one) * share;
    }
    one
}

/// A made-up picture for one of the addresses of [`fixtures::PICTURE`]: hills below a sun.
pub(crate) fn picture(url: &str) -> Option<Pixels> {
    /// Every scene has the same few, and the tests open hundreds of scenes.
    static DRAWN: Mutex<BTreeMap<u16, Pixels>> = Mutex::new(BTreeMap::new());

    let at: u16 = url.strip_prefix(fixtures::PICTURE)?.parse().ok()?;
    let at = at % MOST;
    let mut drawn = DRAWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(picture) = drawn.get(&at) {
        return Some(picture.clone());
    }
    let picture = draw(at)?;
    drawn.insert(at, picture.clone());
    Some(picture)
}

fn draw(at: u16) -> Option<Pixels> {
    let [above, horizon, sun, hills @ ..] = VIEWS.get(usize::from(at) % VIEWS.len())?.map(parts);
    let turn = f32::from(at % 97) * 1.7;
    let [sun_x, sun_y] = [90.0 + turn.sin().abs() * 140.0, 62.0 + turn.cos() * 18.0];
    let mut rgba = Vec::with_capacity(usize::from(WIDE) * usize::from(HIGH) * 4);
    for (y, x) in (0..HIGH).flat_map(|y| (0..WIDE).map(move |x| (f32::from(y), f32::from(x)))) {
        let mut color = mix(above, horizon, (y / 130.0).min(1.0));
        let away = (x - sun_x).hypot(y - sun_y);
        color = mix(color, sun, (1.0 - away / 110.0).max(0.0) * 0.35);
        color = mix(color, sun, (19.0 - away).clamp(0.0, 1.0));
        for (far, hill) in [0.0_f32, 1.0, 2.0].into_iter().zip(hills) {
            let along = x * (0.011 + far * 0.004) + turn * (1.0 + far);
            let top = 104.0 + far * 24.0 + along.sin() * 15.0 + (along * 2.3).sin() * 5.0;
            color = mix(color, hill, (y - top).clamp(0.0, 1.0));
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 0 to 255"
        )]
        rgba.extend(color.map(|part| part as u8));
        rgba.push(255);
    }
    Some(Pixels::from_rgba(u32::from(WIDE), u32::from(HIGH), rgba))
}
