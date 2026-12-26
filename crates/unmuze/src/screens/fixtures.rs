//! Pages filled with made-up things, for the pictures and the tests: long names, names that run
//! from right to left, missing pictures, one row and thousands.

use unmuze_link::protocol::{
    Choice, DateRange, Download, Draft, DraftStage, Entry, Event, Filter, Group, Grouping, Library,
    Media, Mode, Options, Platform, Playlist, Problem, Queue, Record, Status,
};

use crate::app::{Page, State};
use crate::scenes::{self, look};

/// A title, who made it, and how long it is.
const WORKS: [(&str, &str, &str); 12] = [
    ("Glass Harbour", "Mira Holt", "3:41"),
    (
        "The Long Way Down to the Sea, Recorded Live at the Old Ropeworks with the Harbour Choir and a Very Patient Audience",
        "The Northern Lights Ensemble and Friends of the Ropeworks Trust",
        "1:12:08",
    ),
    ("夜の港で会いましょう", "青木 遥", "4:05"),
    ("أغنية البحر والمدينة القديمة", "ليلى منصور", "5:17"),
    ("Slow Tram", "Ferro & Pine", "2:58"),
    ("How paper is made", "Workshop Diaries", "18:24"),
    ("서울의 새벽 산책", "한여름", "6:40"),
    ("Field Notes 07", "Mira Holt", "9:02"),
    ("ערב טוב, תל אביב", "נועה ברק", "3:33"),
    ("Copper", "Ada Lind", "0:47"),
    ("Morning at the lock keeper's house", "Canal Radio", "31:15"),
    ("Überraschung im Weißen Garten", "Jörg Süß", "4:44"),
];

fn work(at: usize) -> (&'static str, &'static str, &'static str) {
    WORKS.get(at % WORKS.len()).copied().unwrap_or_default()
}

/// Long words with no place to break, and a script that has no spaces.
fn abroad(at: usize) -> Media {
    let (title, creator) = if at == 0 {
        (
            "Donaudampfschifffahrtsgesellschaftskapitänsmütze: Geschichten vom Oberlauf und Überraschungen",
            "Rundfunksinfonieorchester der Verkehrsbetriebe Süd",
        )
    } else {
        (
            "夜の港で会いましょう、そして朝になるまで古い灯台の下で波の音を聞いていよう（完全版）",
            "青木 遥と港町放送管弦楽団",
        )
    };
    Media {
        title: title.into(),
        creator: creator.into(),
        ..draft_single(2, Mode::Video).media.unwrap_or_default()
    }
}

/// How the addresses of the made-up pictures begin. `example.com` belongs to nobody, and a scene
/// never asks the network.
pub(crate) const PICTURE: &str = "https://example.com/picture/";

/// The address of a made-up picture, or nothing for every fifth.
fn picture(at: usize) -> String {
    if at % 5 == 4 {
        String::new()
    } else {
        format!("{PICTURE}{at}")
    }
}

fn choice(value: &str, label: &str, detail: &str) -> Choice {
    Choice {
        value: value.into(),
        label: label.into(),
        detail: detail.into(),
    }
}

fn audio_presets() -> Vec<Choice> {
    vec![
        choice("best", "Best", "About 240 kbps · MP3 · 5.7 MB"),
        choice("balanced", "Balanced", "About 130 kbps · M4A · 3.4 MB"),
        choice("audio-mp3", "MP3", "About 240 kbps · MP3 · 5.7 MB"),
        choice("audio-m4a", "M4A", "129 kbps · M4A · 3.4 MB"),
        choice("audio-opus", "Opus", "160 kbps · Opus · 3.3 MB"),
        choice("audio-wav", "WAV", "Uncompressed · about 37 MB"),
    ]
}

fn video_presets() -> Vec<Choice> {
    vec![
        choice("best", "Best", "2160p · MP4 · 512 MB"),
        choice("balanced", "Balanced", "720p · MP4 · about 64 MB"),
        choice("video-mp4-best", "MP4 best", "2160p · MP4 · 512 MB"),
        choice("video-mp4-1080", "MP4 1080p", "1080p · MP4 · 128 MB"),
        choice("video-mp4-720", "MP4 720p", "720p · MP4 · about 64 MB"),
    ]
}

fn options(mode: Mode) -> Options {
    let video = mode == Mode::Video;
    Options {
        mode,
        modes: vec![Mode::Audio, Mode::Video],
        preset: "best".into(),
        presets: if video {
            video_presets()
        } else {
            audio_presets()
        },
        extension: if video { ".mp4" } else { ".mp3" }.into(),
        output_dir: "/home/mira/Downloads".into(),
        subtitles_available: video,
        subtitle_language: "en".into(),
        ..Options::default()
    }
}

pub(crate) fn draft_empty() -> Draft {
    Draft {
        options: options(Mode::Audio),
        ..Draft::default()
    }
}

/// A link to a place that is not supported.
pub(crate) fn draft_unsupported() -> Draft {
    Draft {
        url: "https://vimeo.com/76979871".into(),
        platform_label: "Unsupported".into(),
        problem: Some(Problem {
            message: "This app currently supports permitted public YouTube, SoundCloud, TikTok, \
                      Instagram, Twitter/X, and Pinterest URLs."
                .into(),
            suggestion: String::new(),
        }),
        ..draft_empty()
    }
}

/// A complete link that nobody has looked up.
pub(crate) fn draft_typed() -> Draft {
    Draft {
        url: "https://www.youtube.com/watch?v=aqz-KE-bpKQ".into(),
        platform: Platform::YouTube,
        platform_label: "YouTube".into(),
        can_inspect: true,
        ..draft_empty()
    }
}

pub(crate) fn draft_checking() -> Draft {
    Draft {
        stage: DraftStage::Checking,
        ..draft_typed()
    }
}

pub(crate) fn draft_failed() -> Draft {
    Draft {
        stage: DraftStage::Blocked,
        problem: Some(Problem {
            message: "The site could not be reached.".into(),
            suggestion: "Check your internet connection and try again.".into(),
        }),
        ..draft_typed()
    }
}

pub(crate) fn draft_blocked() -> Draft {
    Draft {
        url: "https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC".into(),
        stage: DraftStage::Blocked,
        platform: Platform::Spotify,
        platform_label: "Spotify".into(),
        problem: Some(Problem {
            message:
                "Spotify links cannot be downloaded because Spotify does not expose downloadable \
                      audio files for tracks, albums, or playlists without protected access."
                    .into(),
            suggestion: String::new(),
        }),
        ..draft_empty()
    }
}

/// One item, the one at `at` in the list of works.
pub(crate) fn draft_single(at: usize, mode: Mode) -> Draft {
    let (title, creator, duration) = work(at);
    let video = mode == Mode::Video;
    Draft {
        stage: DraftStage::Single,
        media: Some(Media {
            title: title.into(),
            creator: creator.into(),
            duration: duration.into(),
            thumbnail: picture(at),
        }),
        options: Options {
            formats: if video {
                vec![
                    choice("137", "1080p", "1920x1080 · MP4 · 30 fps · 4.3 Mbps"),
                    choice("248", "1080p", "1920x1080 · WebM · 30 fps · 2.6 Mbps"),
                    choice("136", "720p", "1280x720 · MP4 · 30 fps · 2.1 Mbps"),
                    choice("135", "480p", "854x480 · MP4 · 30 fps · 1.0 Mbps"),
                ]
            } else {
                vec![
                    choice("251", "Opus", "WebM · 160 kbps"),
                    choice("140", "AAC", "M4A · 128 kbps"),
                    choice("250", "Opus", "WebM · 70 kbps"),
                ]
            },
            file_name: title.into(),
            ..options(mode)
        },
        can_start: true,
        start_label: if video {
            "Download MP4"
        } else {
            "Download MP3"
        }
        .into(),
        ..draft_typed()
    }
}

/// SoundCloud: audio only, no exact formats, and a folder far down.
pub(crate) fn draft_audio_only() -> Draft {
    let mut draft = draft_single(4, Mode::Audio);
    draft.url = "https://soundcloud.com/ferro-pine/slow-tram".into();
    draft.platform = Platform::SoundCloud;
    draft.platform_label = "SoundCloud".into();
    draft.options.modes = vec![Mode::Audio];
    draft.options.formats.clear();
    draft.options.split_chapters = true;
    draft.options.output_dir =
        "/media/mira/Archive 2026/Music/Collected on the way/Ferro and Pine/Singles and other short things"
            .into();
    draft
}

/// Something was found, and there is no folder to put it in.
pub(crate) fn draft_no_folder() -> Draft {
    let mut draft = draft_single(0, Mode::Audio);
    draft.options.output_dir.clear();
    draft.can_start = false;
    draft.problem = Some(Problem {
        message: "Choose a folder before saving.".into(),
        suggestion: String::new(),
    });
    draft
}

/// A playlist with `count` entries, all of them chosen but every `skip`th.
pub(crate) fn draft_playlist(count: usize, skip: usize) -> Draft {
    let entries: Vec<Entry> = (1..)
        .zip(0..count)
        .map(|(index, at)| {
            let (title, creator, duration) = work(at);
            Entry {
                index,
                title: title.into(),
                creator: creator.into(),
                duration: if at % 7 == 6 { "" } else { duration }.into(),
                thumbnail: picture(at),
                selected: skip == 0 || at % skip != skip - 1,
            }
        })
        .collect();
    let selected = entries.iter().map(|entry| u32::from(entry.selected)).sum();
    Draft {
        url: "https://www.youtube.com/playlist?list=PL590L5WQmH8fJ54F369BLDSqIwcs-TCfs".into(),
        stage: DraftStage::Playlist,
        playlist: Some(Playlist {
            title: "Songs for a long train ride".into(),
            creator: "Mira Holt".into(),
            duration: if count > 1 { "2:41:09" } else { "" }.into(),
            folder: "Songs for a long train ride".into(),
            entries,
            selected,
        }),
        options: Options {
            playlist_folder: true,
            // Nobody knows the sizes of so many.
            presets: vec![
                choice("best", "Best", "MP3, plays everywhere"),
                choice("balanced", "Balanced", "M4A, smaller file"),
                choice("audio-wav", "WAV", "WAV, uncompressed"),
            ],
            ..options(Mode::Audio)
        },
        can_start: selected > 0,
        start_label: match selected {
            0 => "Nothing chosen".into(),
            1 => "Download 1 item".into(),
            _ => format!("Download {selected} items"),
        },
        ..draft_typed()
    }
}

/// One of the queue, in a state that goes with `status`.
fn download(at: usize, status: Status) -> Download {
    let (title, creator, _) = work(at);
    let video = at % 3 == 1;
    let (message, suggestion, fraction) = match status {
        Status::Waiting => ("Waiting", "", 0.0),
        Status::Checking => ("Checking the link", "", 0.0),
        Status::Downloading => ("Downloading", "", 0.64),
        Status::Converting if video => ("Joining picture and sound", "", 1.0),
        Status::Converting => ("Converting", "", 1.0),
        Status::Completed => ("Saved", "", 1.0),
        Status::Failed if at == 8 => (
            "This URL requires login, protected access, or has been rate-limited. Unmuze will not \
             bypass platform access limits.",
            "Use a public URL that does not require protected access, or try again later if the \
             platform is rate-limiting anonymous access.",
            0.0,
        ),
        Status::Failed => (
            "A part of the media could not be downloaded.",
            "Check your internet connection and try again.",
            0.41,
        ),
        Status::Cancelled => ("Cancelled", "", 0.2),
    };
    let running = status == Status::Downloading;
    Download {
        id: format!("d{at}"),
        title: title.into(),
        creator: creator.into(),
        thumbnail: picture(at),
        platform: if at.is_multiple_of(4) {
            Platform::SoundCloud
        } else {
            Platform::YouTube
        },
        mode: if video { Mode::Video } else { Mode::Audio },
        format_label: if video { "MP4 · 1080p" } else { "MP3 · Best" }.into(),
        playlist_label: from_playlist(at),
        status,
        message: message.into(),
        suggestion: suggestion.into(),
        fraction,
        speed: if running { "2.4 MB/s" } else { "" }.into(),
        eta: if running { "0:12 left" } else { "" }.into(),
        path: (status == Status::Completed).then(|| saved_at(at)),
    }
}

fn from_playlist(at: usize) -> String {
    if at % 2 == 1 {
        format!("Songs for a long train ride · {} of 12", at % 12)
    } else {
        String::new()
    }
}

fn saved_at(at: usize) -> String {
    let ending = if at % 3 == 1 { "mp4" } else { "mp3" };
    format!("/home/mira/Downloads/{}.{ending}", work(at).0)
}

pub(crate) fn queue(statuses: &[Status]) -> Queue {
    let count = |test: fn(Status) -> bool| {
        statuses
            .iter()
            .map(|status| u32::from(test(*status)))
            .sum::<u32>()
    };
    let active = count(super::running::is_active);
    let finished = count(|status| !super::running::is_active(status));
    Queue {
        items: statuses
            .iter()
            .enumerate()
            .map(|(at, status)| download(at, *status))
            .collect(),
        active,
        summary: if active > 0 {
            format!("{finished} of {} done", statuses.len())
        } else {
            String::new()
        },
        fraction: if active > 0 { 0.46 } else { 0.0 },
    }
}

/// Every state a row can have.
pub(crate) fn queue_mixed() -> Queue {
    queue(&[
        Status::Downloading,
        Status::Converting,
        Status::Downloading,
        Status::Waiting,
        Status::Waiting,
        Status::Completed,
        Status::Failed,
        Status::Completed,
        Status::Failed,
        Status::Cancelled,
    ])
}

fn record(at: usize) -> Record {
    let (title, creator, duration) = work(at);
    let video = at % 3 == 1;
    let cloud = at.is_multiple_of(4);
    Record {
        id: format!("r{at}"),
        title: title.into(),
        creator: if at % 9 == 8 { "" } else { creator }.into(),
        thumbnail: picture(at),
        duration: duration.into(),
        platform: if cloud {
            Platform::SoundCloud
        } else {
            Platform::YouTube
        },
        platform_label: if cloud { "SoundCloud" } else { "YouTube" }.into(),
        mode: if video { Mode::Video } else { Mode::Audio },
        format_label: if video { "MP4 · 1080p" } else { "MP3 · Best" }.into(),
        playlist_label: from_playlist(at),
        path: saved_at(at),
        saved_label: match at {
            0..3 => "Today, 14:02".into(),
            3..6 => "Yesterday, 21:40".into(),
            _ => "12 Dec 2026".into(),
        },
        missing: at % 6 == 5,
        has_source: at % 7 != 3,
    }
}

/// `count` records, in groups or not.
pub(crate) fn library(count: usize, grouping: Grouping) -> Library {
    let mut groups: Vec<Group> = Vec::new();
    for record in (0..count).map(record) {
        let title = match grouping {
            Grouping::None => String::new(),
            Grouping::Date => record
                .saved_label
                .split(',')
                .next()
                .unwrap_or_default()
                .to_owned(),
            Grouping::Platform => record.platform_label.clone(),
            Grouping::Playlist if record.playlist_label.is_empty() => "Not from a playlist".into(),
            Grouping::Playlist => "Songs for a long train ride".into(),
        };
        match groups.iter_mut().find(|group| group.title == title) {
            Some(group) => group.records.push(record),
            None => groups.push(Group {
                title,
                records: vec![record],
            }),
        }
    }
    let total = u32::try_from(count).unwrap_or(u32::MAX);
    let missing = (0..count).map(|at| u32::from(record(at).missing)).sum();
    let video = (0..count)
        .map(|at| u32::from(record(at).mode == Mode::Video))
        .sum();
    let from_playlists = (0..count)
        .map(|at| u32::from(!record(at).playlist_label.is_empty()))
        .sum();
    Library {
        filter: Filter {
            grouping,
            ..Filter::default()
        },
        total,
        missing,
        from_playlists,
        shown: total,
        audio: total - video,
        video,
        platforms: vec![
            choice("youTube", "YouTube", ""),
            choice("soundCloud", "SoundCloud", ""),
        ],
        groups,
        hidden: Vec::new(),
    }
}

/// Some of the records pass what is asked for.
fn library_filtered() -> Library {
    let mut some = library(5, Grouping::None);
    let records = some.groups.iter_mut().flat_map(|group| &mut group.records);
    for record in records {
        record.mode = Mode::Audio;
        record.format_label = "MP3 · Best".into();
    }
    some.total = 24;
    some.from_playlists = 5;
    (some.audio, some.video) = (5, 3);
    some.filter.mode = Some(Mode::Audio);
    some.filter.platform = Some(Platform::YouTube);
    some.filter.dates = DateRange::Week;
    some
}

/// Records exist, and none passes the filter.
pub(crate) fn library_no_match() -> Library {
    Library {
        filter: Filter {
            query: "tuba concerto".into(),
            mode: Some(Mode::Video),
            ..Filter::default()
        },
        shown: 0,
        audio: 0,
        video: 0,
        groups: Vec::new(),
        ..library(12, Grouping::None)
    }
}

fn show(state: &mut State, page: Page, event: Event) {
    scenes::page(state, page);
    scenes::put(state, event);
}

fn draft(state: &mut State, draft: Draft) {
    show(state, Page::Download, Event::Draft(draft));
}

fn queued(state: &mut State, queue: Queue) {
    show(state, Page::Queue, Event::Queue(queue));
}

fn saved(state: &mut State, library: Library) {
    show(state, Page::Library, Event::Library(library));
}

/// Less room around everything, as the settings offer it.
fn compact(state: &mut State) {
    look(state, |look| "compact".clone_into(&mut look.density));
}

type Scene = (&'static str, fn(&mut State));

/// What fills the scene `name`.
pub(crate) fn get(name: &str) -> Option<fn(&mut State)> {
    let scene = SCENES.iter().find(|(scene, _)| *scene == name);
    scene.map(|(_, fill)| *fill)
}

/// A picture for each state of the pages, by name.
pub(crate) const SCENES: &[Scene] = &[
    ("download-empty", |state| draft(state, draft_empty())),
    ("download-typed", |state| draft(state, draft_typed())),
    ("download-unsupported", |state| {
        draft(state, draft_unsupported());
    }),
    ("download-checking", |state| draft(state, draft_checking())),
    ("download-failed", |state| draft(state, draft_failed())),
    ("download-blocked", |state| draft(state, draft_blocked())),
    ("download-audio", |state| {
        draft(state, draft_single(0, Mode::Audio));
    }),
    ("download-video", |state| {
        let mut video = draft_single(1, Mode::Video);
        video.options.subtitles = true;
        draft(state, video);
    }),
    ("download-video-arabic", |state| {
        draft(state, draft_single(3, Mode::Video));
    }),
    ("download-german", |state| {
        let mut german = draft_single(2, Mode::Audio);
        german.media = Some(abroad(0));
        german.options.file_name = abroad(0).title;
        german.options.output_dir = "/home/mira/Musik/Aufnahmen aus dem Rundfunk".into();
        draft(state, german);
    }),
    ("download-japanese", |state| {
        let mut japanese = draft_single(2, Mode::Video);
        japanese.media = Some(abroad(1));
        japanese.options.file_name = abroad(1).title;
        draft(state, japanese);
    }),
    ("download-more", |state| {
        let mut video = draft_single(0, Mode::Video);
        video.options.subtitles = true;
        draft(state, video);
        state.pages.further = true;
    }),
    ("download-returning", |state| {
        scenes::put(state, Event::Library(library(12, Grouping::None)));
        draft(state, draft_empty());
    }),
    ("download-exact", |state| {
        let mut video = draft_single(2, Mode::Video);
        video.options.format = Some("248".into());
        draft(state, video);
        state.pages.further = true;
        state.menu = Some("exact".into());
    }),
    ("download-audio-only", |state| {
        draft(state, draft_audio_only());
    }),
    ("download-no-folder", |state| {
        draft(state, draft_no_folder());
    }),
    ("download-sent", |state| {
        let sent = draft_single(1, Mode::Audio);
        draft(state, sent.clone());
        state.pages.start(&sent);
        draft(state, draft_empty());
    }),
    ("playlist", |state| draft(state, draft_playlist(12, 4))),
    ("playlist-none", |state| draft(state, draft_playlist(5, 1))),
    ("playlist-one", |state| draft(state, draft_playlist(1, 0))),
    ("playlist-5000", |state| {
        draft(state, draft_playlist(5000, 0));
    }),
    ("queue-empty", |state| queued(state, Queue::default())),
    ("queue", |state| queued(state, queue_mixed())),
    ("queue-one", |state| {
        queued(state, queue(&[Status::Downloading]));
    }),
    ("queue-unmeasured", |state| {
        queued(state, queue(&[Status::Waiting, Status::Checking]));
    }),
    ("queue-finished", |state| {
        queued(state, queue(&[Status::Completed, Status::Completed]));
    }),
    ("queue-menu", |state| {
        queued(state, queue(&[Status::Completed, Status::Failed]));
        state.menu = Some("more/d0".into());
    }),
    ("library-empty", |state| {
        saved(state, library(0, Grouping::None));
    }),
    ("library", |state| saved(state, library(12, Grouping::None))),
    ("library-one", |state| {
        saved(state, library(1, Grouping::None));
    }),
    ("library-groups", |state| {
        saved(state, library(24, Grouping::Date));
    }),
    ("library-tiles", |state| {
        saved(state, library(24, Grouping::None));
        state.pages.tiles = true;
    }),
    ("library-tiles-groups", |state| {
        saved(state, library(7, Grouping::Date));
        state.pages.tiles = true;
    }),
    ("library-filtered", |state| {
        let mut some = library_filtered();
        some.filter.query = "harbour".into();
        saved(state, some);
        state.pages.search.put("harbour");
    }),
    ("library-filters", |state| {
        saved(state, library_filtered());
        state.menu = Some("filter".into());
    }),
    ("library-picked", |state| {
        let all = library(12, Grouping::None);
        saved(state, all.clone());
        state.pages.picked.set(&all, "r1");
    }),
    ("library-no-match", |state| saved(state, library_no_match())),
    ("download-compact", |state| {
        draft(state, draft_single(0, Mode::Audio));
        compact(state);
    }),
    ("download-large", |state| {
        draft(state, draft_single(0, Mode::Video));
        look(state, |look| look.scale = 150);
    }),
    ("download-contrast", |state| {
        draft(state, draft_single(0, Mode::Audio));
        look(state, |look| "high".clone_into(&mut look.contrast));
    }),
    ("playlist-large", |state| {
        draft(state, draft_playlist(12, 4));
        look(state, |look| look.scale = 150);
    }),
    ("playlist-more", |state| {
        draft(state, draft_playlist(12, 4));
        state.pages.choices = true;
        state.pages.further = true;
    }),
    ("playlist-compact", |state| {
        draft(state, draft_playlist(12, 4));
        compact(state);
    }),
    ("queue-compact", |state| {
        queued(state, queue_mixed());
        compact(state);
    }),
    ("library-compact", |state| {
        saved(state, library(24, Grouping::Date));
        compact(state);
    }),
    ("library-clear", |state| {
        saved(state, library(12, Grouping::None));
        super::library::ask_to_clear(state);
    }),
];
