//! What works, what does not and why, and where to turn.

use rune::{Cx, El, Icon, Tx};
use rusty_glass::material3::shape;

use super::settings::columns;
use crate::app::{Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{Button, Frame, Kind, Row, card, group, line, section, words};

const SOURCE: &str = "https://github.com/yappologistic/Unmuze";
const RELEASES: &str = "https://github.com/yappologistic/Unmuze/releases";
const ISSUES: &str = "https://github.com/yappologistic/Unmuze/issues";

/// The first three things to do.
const STEPS: [[&str; 2]; 3] = [
    [
        "Install the tools",
        "Unmuze uses yt-dlp and FFmpeg. One button gets both.",
    ],
    [
        "Paste a link",
        "Anywhere on the window. Unmuze looks it up.",
    ],
    [
        "Choose and download",
        "Audio or video, and how good. The file goes to your download folder.",
    ],
];

const WORKS: [[&str; 2]; 4] = [
    [
        "Public links",
        "Single items from YouTube, SoundCloud, TikTok, Instagram, Twitter/X and Pinterest.",
    ],
    [
        "Playlists",
        "YouTube playlists and SoundCloud sets. Choose the items you want.",
    ],
    [
        "Audio and video",
        "In common formats, with title, creator and picture written into the file.",
    ],
    [
        "Chapters and subtitles",
        "Each chapter as a file of its own, and subtitles as an SRT file beside the video.",
    ],
];

const NOT: [[&str; 2]; 3] = [
    [
        "Spotify",
        "It has no files that an app like this could save.",
    ],
    [
        "Private and protected media",
        "Unmuze does not sign in, and does not get around DRM, paywalls, region locks or \
         private links.",
    ],
    [
        "Whole profiles",
        "No timelines, boards, stories, searches or lists. Give it one link at a time.",
    ],
];

const TROUBLE: [[&str; 2]; 3] = [
    [
        "A link that worked before fails",
        "Sites change. Look for a new version of Unmuze, and install the tools again.",
    ],
    [
        "A tool is missing",
        "Open Settings, then Tools, and choose Install.",
    ],
    [
        "A download stops halfway",
        "Try it again from the queue. If it fails there too, the source may be gone.",
    ],
];

/// What a shortcut does, and its keys. `Ctrl` is Command on a Mac.
const KEYS: [(&str, &[&str]); 7] = [
    ("Look up the link you copied", &["Ctrl", "V"]),
    ("Go to the link field", &["Ctrl", "L"]),
    ("Search the library", &["Ctrl", "F"]),
    ("Open a page", &["Ctrl", "1", "to", "5"]),
    ("Open Settings", &["Ctrl", ","]),
    ("Next control", &["Tab"]),
    ("Close what is open", &["Esc"]),
];

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = &*state.look();
    let content = rune::col()
        .w_full()
        .gap(look.between() + 8.0)
        .child(steps(look))
        .child(part(look, "What works", &icons::CHECK_CIRCLE, &WORKS))
        .child(part(look, "What does not, and why", &icons::BLOCK, &NOT))
        .child(part(look, "When something fails", &icons::BUILD, &TROUBLE))
        .child(shortcuts(look))
        .child(privacy(look))
        .child(about(look));
    Frame::new(state, look, "help", "Help").el(content)
}

fn titled(look: &Look, title: &str, content: El) -> El {
    rune::col()
        .w_full()
        .gap(8.0)
        .child(section(look, title, None))
        .child(content)
}

fn steps(look: &Look) -> El {
    let scheme = &look.scheme;
    // Three beside each other, or one below the other: two and one would look like a mistake.
    let wide = look.room(f32::INFINITY) >= 680.0;
    let tracks = columns(if wide { 3.0 } else { 1.0 }, 1.0, 3);
    let steps = (1..).zip(STEPS).map(|(number, [title, detail])| {
        let sign = rune::row()
            .size(32.0, 32.0)
            .center()
            .radius(16.0)
            .fill(scheme.primary)
            .child(line(
                format!("{number}"),
                type_scale::TITLE_SMALL_EMPHASIZED,
                scheme.on_primary,
            ));
        let both = rune::col()
            .min_w(0.0)
            .gap(4.0)
            .child(words(title, type_scale::TITLE_MEDIUM, scheme.on_surface))
            .child(words(
                detail,
                type_scale::BODY_MEDIUM,
                scheme.on_surface_variant,
            ));
        let (step, both) = if wide {
            (rune::col(), both)
        } else {
            (rune::row(), both.grow(1.0))
        };
        step.gap(16.0)
            .min_w(0.0)
            .padding(look.inset())
            .radius(shape::LARGE_INCREASED)
            .fill(scheme.surface_container_low)
            .child(sign)
            .child(both)
    });
    let grid = rune::el()
        .w_full()
        .grid_columns(&tracks)
        .gap(8.0)
        .children(steps);
    titled(look, "First steps", grid)
}

fn part(look: &Look, title: &str, icon: &'static Icon, rows: &[[&str; 2]]) -> El {
    let rows = rows.iter().map(|[name, detail]| {
        Row::new(look, format!("help/{name}"), *name)
            .detail(*detail)
            .lines(4)
            .lead(rune::icon(icon, 24.0).color(look.scheme.on_surface_variant))
            .el()
    });
    titled(look, title, group(rows))
}

fn shortcuts(look: &Look) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let cap = |key: &str| {
        let key = match key {
            "to" => return line("to", type_scale::BODY_SMALL, quiet),
            "Ctrl" if cfg!(target_os = "macos") => "\u{2318}",
            key => key,
        };
        rune::row()
            .h(26.0)
            .min_w(26.0)
            .px(8.0)
            .center()
            .radius(shape::SMALL)
            .fill(scheme.surface_container_highest)
            .child(line(key, type_scale::LABEL_MEDIUM, quiet))
    };
    let rows = KEYS.map(|(what, keys)| {
        let caps = rune::row()
            .gap(4.0)
            .items_center()
            .children(keys.iter().map(|key| cap(key)));
        Row::new(look, format!("help/{what}"), what)
            .trail(caps)
            .el()
    });
    titled(look, "Keyboard", group(rows))
}

fn privacy(look: &Look) -> El {
    let part = |text| {
        words(
            text,
            type_scale::BODY_MEDIUM,
            look.scheme.on_surface_variant,
        )
    };
    let content = card(look)
        .gap(8.0)
        .child(part(
            "Settings and the library stay on this computer. There is no account, and nothing \
             about you is sent anywhere. Unmuze talks to the site of your link, and to GitHub for \
             the tools and for updates.",
        ))
        .child(part(
            "Save only what you have the right to save, such as your own work or media whose \
             licence allows it.",
        ));
    titled(look, "Privacy and your rights", content)
}

fn about(look: &Look) -> El {
    let link = |key, icon, label, address: &'static str| {
        Button::new(look, key, label)
            .kind(Kind::Outlined)
            .icon(icon)
            .on_press(move |state: &mut State, tx: &mut Tx| {
                if tx.open_url(address).is_err() {
                    state.say("The system did not open the page.", tx);
                }
            })
            .el()
    };
    let settings = Button::new(look, "help/settings", "Tools and updates")
        .kind(Kind::Outlined)
        .icon(&icons::SETTINGS)
        .on_press(|state: &mut State| state.go(Page::Settings))
        .el();
    let links = rune::row()
        .w_full()
        .gap(8.0)
        .flex_wrap()
        .child(link("help/source", &icons::PUBLIC, "Source code", SOURCE))
        .child(link(
            "help/releases",
            &icons::HISTORY,
            "All versions",
            RELEASES,
        ))
        .child(link(
            "help/issues",
            &icons::EDIT,
            "Report a problem",
            ISSUES,
        ))
        .child(settings);
    let version = concat!("Unmuze ", env!("CARGO_PKG_VERSION"));
    let row = Row::new(look, "help/version", version)
        .detail("Free software under the MIT licence")
        .below(links)
        .el();
    titled(look, "About", group([row]))
}
