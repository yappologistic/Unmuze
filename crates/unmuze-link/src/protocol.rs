//! What the window and the core say to each other.
//!
//! One message is one line of JSON. The window sends [`Msg`], the core answers with [`Event`].
//! The core owns every rule and every word about a download; the window owns pixels, the network
//! and the operating system. `core/protocol.blood` declares the same types, and
//! `crates/unmuze-link/tests/wire.rs` holds both sides to the same lines.

use serde::{Deserialize, Serialize};

/// From the window to the core.
#[expect(
    clippy::large_enum_variant,
    reason = "a few a second at most, and never a list of them"
)]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Msg {
    /// Always first: where the core may write, and what it runs on.
    Hello(Hello),

    /// The link field changed. The core answers with a [`Draft`] and touches no network.
    SetUrl {
        url: String,
    },
    /// Look the link up.
    Inspect,
    CancelInspect,
    /// Empty the page for the next link.
    ClearDraft,
    SetMode {
        mode: Mode,
    },
    SetPreset {
        preset: String,
    },
    /// One exact format from the source, or `null` to let the preset choose.
    SetFormat {
        id: Option<String>,
    },
    SetFileName {
        name: String,
    },
    SetOutputDir {
        dir: String,
    },
    SetSplitChapters {
        on: bool,
    },
    SetSubtitles {
        on: bool,
    },
    SetSubtitleLanguage {
        language: String,
    },
    SetPlaylistFolder {
        on: bool,
    },
    /// `index` is [`Entry::index`].
    SelectEntry {
        index: u32,
        on: bool,
    },
    /// Every entry from one [`Entry::index`] to another, both included, in either order. One
    /// message, because a playlist can have thousands.
    SelectRange {
        from: u32,
        to: u32,
        on: bool,
    },
    SelectAll {
        on: bool,
    },
    /// Queue the draft: one item, or the chosen ones of a playlist.
    Start,

    Cancel {
        id: String,
    },
    CancelAll,
    Retry {
        id: String,
    },
    /// Take a waiting or finished item off the list. Its file stays.
    Remove {
        id: String,
    },
    ClearFinished,

    /// `id` in these four is a download's or a record's.
    OpenFile {
        id: String,
    },
    OpenFolder {
        id: String,
    },
    CopyPath {
        id: String,
    },
    CopySource {
        id: String,
    },

    SetFilter(Filter),
    /// Put a record's link back into the link field.
    UseRecord {
        id: String,
    },
    RemoveRecord {
        id: String,
    },
    ClearLibrary,
    /// See again which saved files still exist.
    RefreshLibrary,

    SetSettings(Settings),
    ResetSettings,
    /// One group back to its defaults.
    ResetPart {
        part: SettingsPart,
    },

    CheckTools,
    InstallTools,
    CancelInstall,
    CheckUpdate,
    InstallUpdate,

    /// The answer to [`Event::Host`]. `progress` may come many times, any other reply once.
    Host {
        id: u64,
        reply: HostReply,
    },
    /// Stop every child process and leave. The end of input means the same.
    Quit,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Hello {
    pub app_version: String,
    /// The folder with `settings.json`, `history.json` and `tools/`.
    pub data_dir: String,
    /// The system's download folder.
    pub download_dir: String,
    /// `linux`, `macos` or `windows`.
    pub os: String,
    /// `x86_64` or `aarch64`.
    pub arch: String,
    /// How this copy was installed: `appimage`, `deb`, `rpm`, `nsis`, `msi`, `app`, `portable`
    /// or `dev`. The last two never update themselves.
    pub install: String,
    /// Minutes east of UTC, for dates in the library.
    pub utc_offset: i32,
}

/// From the core to the window. All but `progress`, `notice` and `host` replace the whole section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Event {
    /// The answer to `hello`, followed by every section once.
    Ready {
        version: String,
    },
    Draft(Draft),
    Queue(Queue),
    /// Moves one row of the last [`Queue`]. At most ten a second for each download.
    Progress(Progress),
    Library(Library),
    Settings(SettingsView),
    Tools(Tools),
    Update(Update),
    Notice(Notice),
    /// Something only the window can do. It answers with [`Msg::Host`] under the same id.
    Host {
        id: u64,
        call: HostCall,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Platform {
    YouTube,
    SoundCloud,
    TikTok,
    Instagram,
    Twitter,
    Pinterest,
    Spotify,
    #[default]
    Unsupported,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    #[default]
    Audio,
    Video,
}

/// A value with the words for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    pub value: String,
    pub label: String,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DraftStage {
    /// No link, or one that has not been looked up.
    #[default]
    Empty,
    Checking,
    /// One item is ready to download.
    Single,
    /// A playlist is ready to choose from.
    Playlist,
    /// The link was looked up and cannot be downloaded. `problem` says why.
    Blocked,
}

/// The Download page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    pub url: String,
    pub stage: DraftStage,
    pub platform: Platform,
    /// "YouTube", or empty while there is no link.
    pub platform_label: String,
    /// The link is complete and supported, so it can be looked up.
    pub can_inspect: bool,
    /// Why not, in words, or why the lookup failed.
    pub problem: Option<Problem>,
    pub media: Option<Media>,
    pub playlist: Option<Playlist>,
    pub options: Options,
    /// The state of the main button.
    pub can_start: bool,
    /// Its words: "Download MP3", "Download 12 items".
    pub start_label: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub message: String,
    pub suggestion: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Media {
    pub title: String,
    pub creator: String,
    /// "3:41", or empty.
    pub duration: String,
    /// An `https` address, or empty.
    pub thumbnail: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Playlist {
    pub title: String,
    pub creator: String,
    /// Of all entries together, "1:02:09", or empty.
    pub duration: String,
    /// The folder it gets when it is saved in one of its own.
    pub folder: String,
    pub entries: Vec<Entry>,
    pub selected: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub index: u32,
    pub title: String,
    pub creator: String,
    pub duration: String,
    pub thumbnail: String,
    pub selected: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub mode: Mode,
    /// SoundCloud has audio only.
    pub modes: Vec<Mode>,
    pub preset: String,
    pub presets: Vec<Choice>,
    /// Exact formats of the source for this mode. Empty for a playlist.
    pub formats: Vec<Choice>,
    pub format: Option<String>,
    /// Without its ending. Empty for a playlist.
    pub file_name: String,
    /// ".mp3"
    pub extension: String,
    pub output_dir: String,
    pub split_chapters: bool,
    pub subtitles: bool,
    /// Only video has subtitles.
    pub subtitles_available: bool,
    pub subtitle_language: String,
    pub playlist_folder: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    #[default]
    Waiting,
    Checking,
    Downloading,
    Converting,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Queue {
    /// Newest first.
    pub items: Vec<Download>,
    /// Waiting or running.
    pub active: u32,
    /// "4 of 12 done", or empty with nothing to sum up.
    pub summary: String,
    /// Across everything since the queue was last empty, 0 to 1.
    pub fraction: f64,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub id: String,
    pub title: String,
    pub creator: String,
    pub thumbnail: String,
    pub platform: Platform,
    pub mode: Mode,
    /// "MP3 · Best"
    pub format_label: String,
    /// "Road trip · 3 of 12", or empty.
    pub playlist_label: String,
    pub status: Status,
    /// "Downloading", "Needs a sign-in, which Unmuze does not do".
    pub message: String,
    /// What to try next after a failure, or empty.
    pub suggestion: String,
    /// 0 to 1.
    pub fraction: f64,
    /// "2.4 MB/s", or empty.
    pub speed: String,
    /// "0:12 left", or empty.
    pub eta: String,
    /// Where the file is, once there is one.
    pub path: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub id: String,
    pub status: Status,
    pub message: String,
    pub fraction: f64,
    pub speed: String,
    pub eta: String,
    /// [`Queue::fraction`] after this step.
    pub total: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DateRange {
    #[default]
    All,
    Today,
    Week,
    Month,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Grouping {
    #[default]
    None,
    Date,
    Platform,
    Playlist,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Filter {
    pub query: String,
    pub platform: Option<Platform>,
    pub mode: Option<Mode>,
    /// Only what came from a playlist, or only what did not.
    pub playlist: Option<bool>,
    pub dates: DateRange,
    pub grouping: Grouping,
}

/// The records that pass the filter, in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub filter: Filter,
    /// Records in all, before the filter.
    pub total: u32,
    /// Of those, how many have lost their file.
    pub missing: u32,
    /// Of all, how many came from a playlist.
    pub from_playlists: u32,
    pub shown: u32,
    /// What would be shown of each kind, whichever of them the filter asks for.
    pub audio: u32,
    pub video: u32,
    /// Platforms that have records, for the filter.
    pub platforms: Vec<Choice>,
    pub groups: Vec<Group>,
    /// The records that the filter leaves out, the newest first.
    pub hidden: Vec<Record>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// Empty when records are not grouped.
    pub title: String,
    pub records: Vec<Record>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub id: String,
    pub title: String,
    pub creator: String,
    pub thumbnail: String,
    pub duration: String,
    pub platform: Platform,
    pub platform_label: String,
    pub mode: Mode,
    pub format_label: String,
    pub playlist_label: String,
    pub path: String,
    /// "Today, 14:02", "12 Dec 2026"
    pub saved_label: String,
    /// The file is no longer where it was saved.
    pub missing: bool,
    /// Old records may have no link.
    pub has_source: bool,
}

/// `settings.json`. Field names up to `keep_history` are those of 0.5 and stay readable by it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    /// `system`, `light` or `dark`.
    pub theme: String,
    pub default_output_folder: String,
    pub default_format: Mode,
    pub default_quality: String,
    pub platform_defaults: PlatformDefaults,
    /// Downloads at once, 1 to 3.
    pub playlist_concurrency: u32,
    pub playlist_folder_mode: bool,
    pub keep_history: bool,

    /// Look a link up as soon as it is pasted.
    pub auto_check: bool,
    /// `title`, `creatorTitle` or `titleCreator`.
    pub file_name_pattern: String,
    /// Put "01 - " before the names of playlist items.
    pub playlist_numbers: bool,
    pub embed_metadata: bool,
    pub embed_thumbnail: bool,
    /// Look for a new version when the app starts.
    pub check_updates: bool,
    pub appearance: Appearance,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Appearance {
    /// `#rrggbb`, the seed of the colour scheme.
    pub accent: String,
    /// `content` (the default, keeps the accent as it is), `tonalSpot`, `vibrant`, `expressive` or
    /// `neutral`.
    pub style: String,
    /// `standard`, `medium` or `high`.
    pub contrast: String,
    /// How much glass, 0 (solid) to 100. 50 is the framework's own look.
    pub glass: u32,
    /// `system`, `full` or `reduced`.
    pub motion: String,
    /// `comfortable` or `compact`.
    pub density: String,
    /// Percent, 80 to 150.
    pub scale: u32,
    /// `download`, `queue` or `library`.
    pub start_page: String,
    /// What lies behind the page: `picture`, `accent` or `plain`.
    pub backdrop: String,
    /// Where the pages are listed: `side` or `bottom`.
    pub navigation: String,
    /// The names of the pages stand next to their icons.
    pub labels: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformDefaults {
    pub you_tube: PlatformDefault,
    pub sound_cloud: PlatformDefault,
    pub tik_tok: PlatformDefault,
    pub instagram: PlatformDefault,
    pub twitter: PlatformDefault,
    pub pinterest: PlatformDefault,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformDefault {
    pub mode: Mode,
    pub quality: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    /// What is saved, after the core has put it in order.
    pub settings: Settings,
    pub audio_presets: Vec<Choice>,
    pub video_presets: Vec<Choice>,
    /// What a file would be called with this pattern.
    pub file_name_example: String,
    /// Whether resetting that part would change anything.
    pub appearance_changed: bool,
    pub downloads_changed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SettingsPart {
    /// The theme and everything in `appearance`.
    Appearance,
    /// The rest, without the look for updates.
    Downloads,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tools {
    /// False until the first look at the disk is over.
    pub checked: bool,
    pub ready: bool,
    pub checking: bool,
    pub installing: bool,
    /// Of the install, 0 to 1.
    pub fraction: f64,
    /// "Getting FFmpeg, 34 of 80 MB", "Both tools are ready".
    pub message: String,
    pub problem: Option<Problem>,
    pub items: Vec<Tool>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tool {
    pub name: String,
    /// What it is for, in one line.
    pub purpose: String,
    pub version: String,
    /// `managed`, `system` or `missing`.
    pub source: String,
    pub ready: bool,
    pub message: String,
    /// The size of its download for this computer, or 0 where there is none.
    pub bytes: u64,
    /// Of its own install, 0 to 1. 1 when it is ready.
    pub fraction: f64,
    /// The version that would take the place of an older one of ours, or empty.
    pub update: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UpdateStage {
    #[default]
    Idle,
    Checking,
    Current,
    Available,
    Downloading,
    /// In place. The app has to start again.
    Installed,
    Failed,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Update {
    pub stage: UpdateStage,
    pub current: String,
    /// The new version, or empty.
    pub version: String,
    pub notes: String,
    pub fraction: f64,
    pub message: String,
    /// This copy can replace itself. Otherwise the button opens the release page.
    pub can_install: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tone {
    #[default]
    Success,
    Error,
}

/// A line that shows for a few seconds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    pub tone: Tone,
    pub message: String,
    pub suggestion: String,
    /// One button on the message, or nothing.
    pub action: Option<NoticeAction>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum NoticeAction {
    OpenFile { id: String },
    ShowQueue,
    ShowTools,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum HostCall {
    /// Get a small text over HTTPS. Answers `text`.
    FetchText { url: String, max_bytes: u64 },
    /// Get a file over HTTPS. The host follows redirects to HTTPS only, writes `dest` and syncs
    /// it. Answers `progress`, then `file`.
    FetchFile {
        url: String,
        dest: String,
        max_bytes: u64,
    },
    /// One request, without following. Answers `redirect`.
    Redirect { url: String },
    /// Stop the fetch with this id. No answer to this call; the fetch answers `failed`.
    Abort { fetch: u64 },
    /// Check a file against a signature with the release key. Answers `done` or `failed`.
    Verify { path: String, signature: String },
    /// Put a checked update in place. Answers `done` or `failed`.
    InstallUpdate { path: String, install: String },
    /// Open a file or an address with the system's app. Answers `done` or `failed`.
    Open { target: String },
    /// Show a file in its folder. Answers `done` or `failed`.
    Reveal { path: String },
    /// Answers `done`.
    Copy { text: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum HostReply {
    Done,
    /// `total` is 0 when the server does not say. At most ten a second.
    Progress {
        received: u64,
        total: u64,
    },
    Text {
        status: u32,
        body: String,
    },
    /// `sha256` in lower-case hex, of the bytes on disk.
    File {
        bytes: u64,
        sha256: String,
    },
    /// `location` is absolute, or `null` when the answer was not a redirect.
    Redirect {
        location: Option<String>,
    },
    Failed {
        message: String,
    },
}
