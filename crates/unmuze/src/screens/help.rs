//! The keys, what works, what does not and why, and where to turn.

use rune::{Cx, El, Icon, Tx};

use crate::app::{Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{Frame, Kind, below, keycap, part, words};

/// The keys of a shortcut, and what it does.
const KEYS: [(&str, &str); 12] = [
    ("Ctrl V", "Look up the link you copied"),
    ("Ctrl K", "Paste a link or search everything"),
    ("Ctrl L", "Go to the link field"),
    ("Ctrl F", "Search the library"),
    ("Ctrl 1 to 5", "Open a page"),
    ("Ctrl ,", "Open Settings"),
    ("Ctrl B", "Fold the sidebar"),
    ("Ctrl A", "Choose all of a playlist"),
    ("Shift Click", "Choose all between two items"),
    ("Delete", "Remove what is picked in the library"),
    ("Tab", "Next control"),
    ("Esc", "Close what is open"),
];

const TEXTS: [(&str, &[[&str; 2]]); 4] = [
    (
        "What works",
        &[
            [
                "Single links",
                "YouTube, SoundCloud, TikTok, Instagram, Twitter/X and Pinterest, when they are \
                 public.",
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
        ],
    ),
    (
        "What does not, and why",
        &[
            ["Spotify", "It has no files that Unmuze could save."],
            [
                "Private and protected media",
                "Unmuze does not sign in, and does not get around DRM, paywalls or \
                 region locks.",
            ],
            [
                "Whole profiles",
                "No timelines, boards, stories or searches. Give it one link at a time.",
            ],
        ],
    ),
    (
        "When something fails",
        &[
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
                "Try it again from the queue. If it fails there too, the source may be \
                 gone.",
            ],
        ],
    ),
    (
        "Privacy and your rights",
        &[
            [
                "Your data",
                "Settings and the library stay on this computer. Unmuze talks to the site \
                 of your link, and to GitHub for the tools and for updates.",
            ],
            [
                "Your rights",
                "Save only what you may save, such as your own work or media whose licence \
                 allows it.",
            ],
        ],
    ),
];

/// Where else to turn. The one without an address goes to the settings.
const LINKS: [(&str, &Icon, &str, &str); 4] = [
    (
        "help/issues",
        &icons::PENCIL,
        "Report a problem",
        "https://github.com/yappologistic/Unmuze/issues",
    ),
    ("help/settings", &icons::SETTINGS, "Tools and updates", ""),
    (
        "help/releases",
        &icons::HISTORY,
        "All versions",
        "https://github.com/yappologistic/Unmuze/releases",
    ),
    (
        "help/source",
        &icons::GLOBE,
        "Source code",
        "https://github.com/yappologistic/Unmuze",
    ),
];

/// The most a line of text gets before it is hard to read, and the column of what it is about.
const WIDEST: f32 = 640.0;
const ABOUT: f32 = 184.0;

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = &*state.look();
    let wide = look.room(WIDEST) >= 480.0;
    let (ink, quiet) = (look.scheme.on_surface, look.scheme.on_surface_variant);
    let texts = |(title, rows): &(&str, &[[&str; 2]])| {
        let rows = rows.iter().map(|[name, text]| {
            let name = words(*name, type_scale::TEXT, ink);
            entry(look, wide, name, words(*text, type_scale::TEXT, quiet))
        });
        part(look, title, rows)
    };
    let keys = KEYS.map(|(keys, what)| {
        // Short enough to stay beside each other in any window.
        let what = words(what, type_scale::TEXT, ink);
        entry(look, true, keycap(look, keys), what)
    });
    let content = below(look.between())
        .child(part(look, "Keys", keys))
        .children(TEXTS.iter().map(texts))
        .child(part(look, "Where to go next", [links(look)]));
    let mut frame = Frame::new(state, look, "help", WIDEST);
    frame.title = "Help";
    frame.detail = concat!("Unmuze ", env!("CARGO_PKG_VERSION"));
    frame.el(content)
}

/// A name and what is said about it, or a key and what it does.
fn entry(look: &Look, wide: bool, name: El, text: El) -> El {
    let entry = if wide {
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
    let link = |(key, icon, label, address): (&str, _, _, &'static str)| {
        let button = Kind::Outlined.button(look, key, label).icon(icon);
        button.on_press(move |state: &mut State, tx: &mut Tx| {
            if address.is_empty() {
                state.go(Page::Settings);
                state.settings.open(super::settings::Section::Tools, tx);
                return;
            }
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
    rune::row()
        .w_full()
        .py(12.0)
        .gaps(8.0, 8.0)
        .flex_wrap()
        .children(LINKS.map(link))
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
