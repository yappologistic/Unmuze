//! yt-dlp and FFmpeg, and new versions of Unmuze.

use rune::{El, Tx};
use unmuze_link::protocol::{Msg, Settings, Tool, Tools, Update, UpdateStage};

use super::{BESIDE, form, toggle};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{Button, Kind, Row, below, beside, line, part, progress, words};

/// What yt-dlp and FFmpeg are doing.
pub(super) fn view(state: &State, look: &Look) -> Vec<El> {
    let now = &*state.core.tools;
    let mut rows: Vec<El> = now.items.iter().map(|tool| tool_row(look, tool)).collect();
    rows.push(tools_foot(look, now, state.core.queue.active > 0));
    vec![part(look, "yt-dlp and FFmpeg", rows)]
}

fn tool_row(look: &Look, tool: &Tool) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let (source, ink) = match tool.source.as_str() {
        "managed" => ("Installed by Unmuze", quiet),
        "system" => ("From your system", quiet),
        _ => ("Missing", scheme.error),
    };
    let name = format!("{} {}", tool.name, tool.version);
    let fine = tool.ready && tool.update.is_empty();
    let detail = if fine || tool.message.is_empty() {
        &tool.purpose
    } else {
        &tool.message
    };
    let (sign, colour) = if tool.ready {
        (&icons::CIRCLE_CHECK, quiet)
    } else {
        (&icons::CIRCLE_ALERT, scheme.error)
    };
    Row {
        lines: 3,
        lead: Some(rune::icon(sign, 20.0).color(colour)),
        trail: Some(line(source, type_scale::SECOND, ink)),
        ..Row::new(
            look,
            &format!("tool/{}", tool.name),
            [name.trim_end(), detail],
        )
    }
    .el()
}

const GETS: &str = "Unmuze gets fixed versions and checks them before they run.";
/// Of tools that Unmuze did not install.
const FOUND: &str = "Unmuze's own may help when a link cannot be read.";

/// What both tools are doing, and the one thing to do about them. Ready ones can be fetched anew,
/// but not while a download is `using` them.
fn tools_foot(look: &Look, now: &Tools, using: bool) -> El {
    let own = now.items.iter().any(|tool| tool.source == "managed");
    let (title, detail) = match (&now.problem, &*now.message) {
        (Some(problem), _) => (&*problem.message, &*problem.suggestion),
        (None, "") => ("Not looked at yet", GETS),
        (None, message) if now.ready && using => {
            let detail = "In use. They can be replaced after the downloads.";
            (message, detail)
        }
        (None, message) if now.ready && !own => (message, FOUND),
        (None, message) => (message, GETS),
    };
    let mut buttons = beside(8.0).key("tools/deeds");
    if now.installing {
        let cancel = Kind::Outlined.button(look, "tools/cancel", "Cancel");
        buttons = buttons.child(cancel.sends(Msg::CancelInstall));
    } else {
        let (label, kind) = if !now.ready {
            ("Install", Kind::Filled)
        } else if now.items.iter().any(|tool| !tool.update.is_empty()) {
            ("Update", Kind::Filled)
        } else if own {
            ("Reinstall", Kind::Outlined)
        } else {
            ("Install Unmuze's own", Kind::Outlined)
        };
        let check = Kind::Text.button(look, "tools/check", "Check again");
        let install = kind.button(look, "tools/install", label);
        let install = install.icon(&icons::DOWNLOAD);
        let install = install.disabled(now.checking || (now.ready && using));
        buttons = buttons
            .child(check.busy(now.checking).sends(Msg::CheckTools))
            .child(install.sends(Msg::InstallTools));
    }
    let installing = now.installing;
    let bar = installing.then(|| progress(look, "Installing the tools", now.fraction));
    let (trail, under) = if form(look) >= BESIDE {
        (Some(buttons), bar)
    } else {
        (None, Some(below(12.0).children(bar).child(buttons)))
    };
    Row {
        lines: 3,
        trail,
        below: under,
        ..Row::new(look, "tools/state", [title, detail])
    }
    .el()
}

pub(super) fn updates(state: &State, look: &Look, settings: &mut Settings) -> Vec<El> {
    let scheme = &look.scheme;
    let now = &*state.core.update;
    let restart = match (state.core.queue.active, settings.keep_history) {
        (0, _) => None,
        (_, true) => Some("The downloads that still run begin again after it."),
        (_, false) => Some("Restarting stops the downloads that still run."),
    };
    let mut rows = vec![update_row(look, now, restart)];
    if !now.notes.is_empty() && now.stage == UpdateStage::Available {
        let title = format!("New in {}", now.version);
        let title = line(title, type_scale::SECTION, scheme.on_surface);
        let notes = words(&*now.notes, type_scale::TEXT, scheme.on_surface_variant);
        let notes = notes.max_lines(12).selectable(true);
        rows.push(below(4.0).py(12.0).child(title).child(notes));
    }
    let title = "Look for a new version when Unmuze starts";
    rows.push(toggle(
        look,
        settings,
        ["check-updates", title, ""],
        |all| &mut all.check_updates,
    ));
    vec![part(look, "Versions of Unmuze", rows)]
}

/// The version, and the one thing to do about it. Beside it stands what a `restart` does to the
/// downloads that run. The queue is kept with the library, or not at all.
fn update_row(look: &Look, now: &Update, restart: Option<&str>) -> El {
    let filled = |key, label, icon| Kind::Filled.button(look, key, label).icon(icon);
    let button = match now.stage {
        UpdateStage::Downloading => None,
        UpdateStage::Available if now.can_install => {
            Some(filled("update/install", "Install", &icons::MONITOR_DOWN))
        }
        UpdateStage::Available => Some(filled(
            "update/install",
            "Open the page",
            &icons::EXTERNAL_LINK,
        )),
        UpdateStage::Installed => Some(filled("update/restart", "Restart", &icons::ROTATE_CCW)),
        UpdateStage::Failed => Some(Button::new(look, "update/check", "Try again")),
        _ => {
            let check = Button::new(look, "update/check", "Check for updates");
            Some(check.busy(now.stage == UpdateStage::Checking))
        }
    };
    let stage = now.stage;
    let press = move |state: &mut State, tx: &mut Tx| match (stage, &state.bridge) {
        (UpdateStage::Installed, Some(bridge)) => bridge.relaunch(tx),
        (UpdateStage::Installed, None) => {}
        (UpdateStage::Available, _) => state.send(Msg::InstallUpdate),
        _ => state.send(Msg::CheckUpdate),
    };
    let current = match &*now.current {
        "" => env!("CARGO_PKG_VERSION"),
        current => current,
    };
    let detail = match restart {
        Some(restart) if stage == UpdateStage::Installed => {
            &*format!("The new version is in place. {restart}")
        }
        _ if now.message.is_empty() => "Updates are signed, and checked before they are installed.",
        _ => &*now.message,
    };
    let bar = stage == UpdateStage::Downloading;
    Row {
        trail: button.map(|button| button.on_press(press)),
        below: bar.then(|| progress(look, "Getting the update", now.fraction)),
        ..Row::new(look, "update", [&format!("Unmuze {current}"), detail])
    }
    .el()
}
