//! What every state of a page has to say.

use super::*;

/// What each state has to say, whatever else is on the page.
const SAYS: &[(&str, &[&str])] = &[
    (
        "download-empty",
        &[
            "Paste a link to save it",
            "Paste",
            "Works with YouTube, SoundCloud, TikTok, Instagram, Twitter/X and Pinterest",
        ],
    ),
    ("download-typed", &["YouTube link", "Check"]),
    (
        "download-unsupported",
        &[
            "This platform is not supported. Paste a public YouTube, SoundCloud, TikTok, Instagram, Twitter/X or Pinterest link.",
        ],
    ),
    ("download-checking", &["Looking the link up", "Cancel"]),
    (
        "download-failed",
        &["Check the connection and try again.", "Try again"],
    ),
    ("download-blocked", &["Try another link"]),
    (
        "download-audio",
        &[
            "Glass Harbour",
            "Mira Holt",
            "3:41",
            "Balanced",
            ".mp3",
            "Download MP3",
            "240 kbps",
            "240 kbps MP3, about 5.7 MB",
            "to Downloads",
        ],
    ),
    (
        "download-video",
        &[
            "More options",
            "On: subtitles",
            "2160p",
            "512 MB",
            "2160p MP4, 512 MB",
            "Download MP4",
        ],
    ),
    (
        "download-more",
        &["Split by chapters", "Save subtitles", "English"],
    ),
    (
        "download-returning",
        &["Lately saved", "See all", "Glass Harbour"],
    ),
    ("download-german", &["Aufnahmen aus dem Rundfunk"]),
    ("download-japanese", &["青木 遥と港町放送管弦楽団"]),
    ("download-video-arabic", &["أغنية البحر والمدينة القديمة"]),
    (
        "download-exact",
        &["720p", "1280x720, MP4, 30 fps, 2.1 Mbps"],
    ),
    ("download-audio-only", &["SoundCloud", "More options"]),
    (
        "download-no-folder",
        &["No folder yet", "Choose an output folder before saving."],
    ),
    ("download-sent", &["In the queue", "Show queue", "Paste"]),
    (
        "playlist",
        &[
            "Songs for a long train ride",
            "2:41:09",
            "to Downloads, in \u{201c}\u{2068}Songs for a long train ride\u{2069}\u{201d}",
            "9 of 12 chosen",
            "Choose all",
            "A folder of its own",
            "Download 9 items",
        ],
    ),
    ("playlist-none", &["0 of 5 chosen", "Nothing selected"]),
    ("playlist-one", &["Choose none", "Download 1 item"]),
    ("playlist-5000", &["5000 of 5000 chosen"]),
    ("queue-empty", &["Nothing in the queue", "Add a link"]),
    (
        "queue",
        &[
            "5 of 10 done",
            "Cancel all",
            "Running",
            "Up next",
            "Finished",
            "Downloading",
            "64%",
            "2.4 MB/s",
            "0:12 left",
        ],
    ),
    ("queue-one", &["Downloading", "64%"]),
    ("queue-unmeasured", &["Looking the link up", "Up next"]),
    (
        "queue-finished",
        &["Finished", "Clear finished", "Open", "Saved"],
    ),
    (
        "queue-menu",
        &[
            "Copy path",
            "Copy link",
            "Remove from list",
            "Try again",
            "The connection was lost at 38 of 91 MB",
            "Check the connection, then try again. What is there already is used again.",
        ],
    ),
    ("library-empty", &["Nothing saved yet", "Add a link"]),
    (
        "library",
        &[
            "12 downloads",
            "2 files gone",
            "Open",
            "All 12",
            "Audio 8",
            "Video 4",
            "Format",
            "File is gone",
        ],
    ),
    ("library-one", &["1 download"]),
    ("library-groups", &["Today", "Yesterday"]),
    ("library-tiles", &["24 downloads", "Glass Harbour"]),
    ("library-tiles-groups", &["Today", "3"]),
    (
        "library-filtered",
        &[
            "5 of 24 downloads",
            "harbour",
            "Audio 5",
            "Video 3",
            "YouTube",
            "Past week",
            "Reset all",
        ],
    ),
    (
        "library-filters",
        &["Source", "Playlists", "Any time", "Group by"],
    ),
    ("library-picked", &["12 downloads"]),
    (
        "library-no-match",
        &["No match", "Reset filters", "0 of 12 downloads"],
    ),
    ("download-compact", &["Glass Harbour", "Balanced"]),
    ("download-large", &["Glass Harbour", "Download MP4"]),
    ("download-contrast", &["Glass Harbour", "Balanced"]),
    ("playlist-large", &["9 of 12 chosen"]),
    ("playlist-more", &["Split by chapters", "Download 9 items"]),
    ("playlist-compact", &["9 of 12 chosen"]),
    ("queue-compact", &["Running", "Up next"]),
    ("library-compact", &["Today", "3"]),
    ("library-clear", &["Clear the library?", "Clear", "Cancel"]),
];

#[test]
fn every_state_says_what_it_is() {
    for (scene, _) in fixtures::SCENES {
        let (_, words) = SAYS
            .iter()
            .find(|(name, _)| name == scene)
            .unwrap_or_else(|| panic!("nothing is known of {scene}"));
        let texts = texts(&open(scene, (1120.0, 2400.0)));
        for word in *words {
            assert!(
                texts.iter().any(|text| text == word),
                "{scene}: no {word:?} in {texts:?}"
            );
        }
    }
}
