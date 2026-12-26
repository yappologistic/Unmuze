//! The keys, what works, what does not and why, and where to turn.

use rune::{Cx, El, Tx};

use crate::app::{Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{Button, Frame, Kind, keycap, part, words};

const SOURCE: &str = "https://github.com/yappologistic/Unmuze";
const RELEASES: &str = "https://github.com/yappologistic/Unmuze/releases";
const ISSUES: &str = "https://github.com/yappologistic/Unmuze/issues";

/// The keys of a shortcut, and what it does.
const KEYS: [(&str, &str); 12] = [
    ("Ctrl V", "Look up the link you copied"),
    ("Ctrl K", "Paste a link or search everything"),
    ("Ctrl L", "Go to the link field"),
    ("Ctrl F", "Search the library"),
    ("Ctrl 1 to 5", "Open a page"),
    ("Ctrl ,", "Open Settings"),
    ("Ctrl B", "Fold the side"),
    ("Ctrl A", "Choose all of a playlist"),
    ("Shift", "Press a second item to choose all between"),
    ("Delete", "Remove what is picked in the library"),
    ("Tab", "Next control"),
    ("Esc", "Close what is open"),
];

const WORKS: [[&str; 2]; 4] = [
    [
        "Single links",
        "YouTube, SoundCloud, TikTok, Instagram, Twitter/X and Pinterest, when they are public.",
    ],
    [
        "Playlists",
        "YouTube playlists and SoundCloud sets. Pick what you want.",
    ],
    [
        "Audio and video",
        "In common formats, with title, creator and picture inside.",
    ],
    [
        "Chapters and subtitles",
        "Each chapter as its own file. Subtitles as SRT beside the video.",
    ],
];

const NOT: [[&str; 2]; 3] = [
    ["Spotify", "It has no files that Unmuze could save."],
    [
        "Private and protected media",
        "Unmuze does not sign in, and does not get around DRM, paywalls or region locks.",
    ],
    [
        "Whole profiles",
        "No timelines, boards, stories or searches. Give it one link at a time.",
    ],
];

const TROUBLE: [[&str; 2]; 3] = [
    [
        "A link that worked fails",
        "Sites change. Look for a new version of Unmuze and of its tools.",
    ],
    [
        "A tool is missing",
        "Unmuze needs yt-dlp and FFmpeg. Settings, Tools gets both.",
    ],
    [
        "A download stops halfway",
        "Try it again from the queue. If it fails there too, the source may be gone.",
    ],
];

const TERMS: [[&str; 2]; 2] = [
    [
        "Your data",
        "Settings and the library stay on this computer. Unmuze talks to the site of your link, \
         and to GitHub for the tools and for updates.",
    ],
    [
        "Your rights",
        "Save only what you may save, such as your own work or media whose licence allows it.",
    ],
];

/// The most a line of text gets before it is hard to read, and the column of what it is about.
const WIDEST: f32 = 640.0;
const ABOUT: f32 = 184.0;

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = &*state.look();
    let beside = look.room(WIDEST) >= 480.0;
    let texts = |title: &str, rows: &[[&'static str; 2]]| {
        let rows = rows.iter().map(|[name, text]| {
            let name = said(look, name, true);
            entry(look, beside, name, said(look, text, false))
        });
        part(look, title, rows)
    };
    let keys = KEYS.map(|(keys, what)| {
        // Short enough to stay beside each other in any window.
        entry(look, true, keycap(look, keys), said(look, what, true))
    });
    let content = rune::col()
        .w_full()
        .gap(look.between())
        .child(part(look, "Keys", keys))
        .child(texts("What works", &WORKS))
        .child(texts("What does not, and why", &NOT))
        .child(texts("When something fails", &TROUBLE))
        .child(texts("Privacy and your rights", &TERMS))
        .child(part(look, "Where to go next", [links(look)]));
    Frame::new(state, look, "help", "Help")
        .detail(concat!("Unmuze ", env!("CARGO_PKG_VERSION")))
        .widest(WIDEST)
        .el(content)
}

fn said(look: &Look, text: &str, strong: bool) -> El {
    let scheme = &look.scheme;
    let ink = if strong {
        scheme.on_surface
    } else {
        scheme.on_surface_variant
    };
    words(text, type_scale::TEXT, ink)
}

/// A name and what is said about it, or a key and what it does.
fn entry(look: &Look, beside: bool, name: El, text: El) -> El {
    let entry = if beside {
        rune::row()
            .gap(16.0)
            .items_start()
            .child(rune::row().w(ABOUT).child(name))
            .child(text.grow(1.0))
    } else {
        rune::col().gap(2.0).child(name).child(text)
    };
    entry.w_full().py(if look.compact { 6.0 } else { 8.0 })
}

fn not_opened(state: &mut State, tx: &mut Tx) {
    state.say("The system did not open the page.", tx);
}

fn links(look: &Look) -> El {
    let button = |key, icon, label| {
        Button::new(look, key, label)
            .kind(Kind::Outlined)
            .icon(icon)
    };
    let link = |key, icon, label, address: &'static str| {
        button(key, icon, label).on_press(move |state: &mut State, tx: &mut Tx| {
            // Most systems only find out after this press.
            let later = |state: &mut State, opened: Result<_, _>, tx: &mut Tx| {
                if opened.is_err() {
                    not_opened(state, tx);
                }
            };
            if tx.open_url_then(address, later).is_err() {
                not_opened(state, tx);
            }
        })
    };
    let settings = button("help/settings", &icons::SETTINGS, "Tools and updates").on_press(
        |state: &mut State, tx: &mut Tx| {
            state.go(Page::Settings);
            state.settings.open(super::settings::Section::Tools, tx);
        },
    );
    rune::row()
        .w_full()
        .py(12.0)
        .gaps(8.0, 8.0)
        .flex_wrap()
        .child(link(
            "help/issues",
            &icons::PENCIL,
            "Report a problem",
            ISSUES,
        ))
        .child(settings)
        .child(link(
            "help/releases",
            &icons::HISTORY,
            "All versions",
            RELEASES,
        ))
        .child(link("help/source", &icons::GLOBE, "Source code", SOURCE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_has_the_same_keys() {
        let guide = include_str!("../../../../docs/features.md");
        let rows = guide.lines().filter(|line| line.starts_with("| "));
        let listed: Vec<&str> = rows.filter_map(|row| row.split('|').nth(1)).collect();
        for (keys, _) in KEYS {
            let first = keys.split(" to ").next().unwrap().replace(' ', "+");
            assert!(listed.iter().any(|row| row.contains(&first)), "{first}");
        }
    }
}
