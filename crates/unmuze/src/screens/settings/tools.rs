//! yt-dlp and FFmpeg, and new versions of Unmuze.

use rune::{El, Tx};
use unmuze_link::protocol::{Msg, Settings, Tool, Tools, Update, UpdateStage};

use super::{BESIDE, form, toggle};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{Button, Kind, Row, line, part, progress, words};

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
    let name = if tool.version.is_empty() {
        tool.name.clone()
    } else {
        format!("{} {}", tool.name, tool.version)
    };
    let fine = tool.ready && tool.update.is_empty();
    let detail = if fine || tool.message.is_empty() {
        &tool.purpose
    } else {
        &tool.message
    };
    let sign = if tool.ready {
        rune::icon(&icons::CIRCLE_CHECK, 20.0).color(scheme.on_surface_variant)
    } else {
        rune::icon(&icons::CIRCLE_ALERT, 20.0).color(scheme.error)
    };
    Row::new(look, format!("tool/{}", tool.name), name)
        .detail(&**detail)
        .lines(3)
        .lead(sign)
        .trail(line(source, type_scale::SECOND, ink))
        .el()
}

/// What both tools are doing, and the one thing to do about them. Ready ones can be fetched anew,
/// but not while a download is `using` them.
fn tools_foot(look: &Look, now: &Tools, using: bool) -> El {
    let title = match &now.problem {
        Some(problem) => problem.message.clone(),
        None if now.message.is_empty() => "Not looked at yet".to_owned(),
        None => now.message.clone(),
    };
    let detail = match &now.problem {
        Some(problem) => problem.suggestion.clone(),
        None if now.ready && using => {
            "In use. They can be replaced after the downloads.".to_owned()
        }
        None => "Unmuze gets fixed versions and checks them before they run.".to_owned(),
    };
    let mut buttons = rune::row().gap(8.0).items_center();
    if now.installing {
        buttons = buttons.child(
            Button::new(look, "tools/cancel", "Cancel")
                .kind(Kind::Outlined)
                .on_press(|state: &mut State| state.send(Msg::CancelInstall)),
        );
    } else {
        let any = |has: fn(&Tool) -> bool| now.items.iter().any(has);
        let (label, kind) = if !now.ready {
            ("Install", Kind::Filled)
        } else if any(|tool| !tool.update.is_empty()) {
            ("Update", Kind::Filled)
        } else if any(|tool| tool.source == "managed") {
            ("Reinstall", Kind::Outlined)
        } else {
            ("Install Unmuze's own", Kind::Outlined)
        };
        buttons = buttons
            .child(
                Button::new(look, "tools/check", "Check again")
                    .kind(Kind::Text)
                    .busy(now.checking)
                    .on_press(|state: &mut State| state.send(Msg::CheckTools)),
            )
            .child(
                Button::new(look, "tools/install", label)
                    .kind(kind)
                    .icon(&icons::DOWNLOAD)
                    .disabled(now.checking || (now.ready && using))
                    .on_press(|state: &mut State| state.send(Msg::InstallTools)),
            );
    }
    let bar = now
        .installing
        .then(|| progress(look, "Installing the tools", now.fraction));
    let row = Row::new(look, "tools/state", title).detail(detail).lines(3);
    if form(look) >= BESIDE {
        row.trail(buttons).below(bar).el()
    } else {
        let below = rune::col().w_full().gap(12.0).children(bar).child(buttons);
        row.below(below).el()
    }
}

pub(super) fn updates(state: &State, look: &Look, settings: &Settings) -> Vec<El> {
    let scheme = &look.scheme;
    let now = &*state.core.update;
    let restart = match (state.core.queue.active, settings.keep_history) {
        (0, _) => None,
        (_, true) => Some("The downloads that still run begin again after it."),
        (_, false) => Some("Restarting stops the downloads that still run."),
    };
    let mut rows = vec![update_row(look, now, restart)];
    if !now.notes.is_empty() && now.stage == UpdateStage::Available {
        let title = line(
            format!("New in {}", now.version),
            type_scale::SECTION,
            scheme.on_surface,
        );
        let notes = words(&*now.notes, type_scale::TEXT, scheme.on_surface_variant);
        rows.push(
            rune::col()
                .w_full()
                .py(12.0)
                .gap(4.0)
                .child(title)
                .child(notes.max_lines(12).selectable(true)),
        );
    }
    rows.push(toggle(
        look,
        [
            "check-updates",
            "Look for a new version when Unmuze starts",
            "",
        ],
        settings.check_updates,
        |settings, on| settings.check_updates = on,
    ));
    vec![part(look, "Versions of Unmuze", rows)]
}

/// The version, and the one thing to do about it. Beside it stands what a `restart` does to the
/// downloads that run. The queue is kept with the library, or not at all.
fn update_row(look: &Look, now: &Update, restart: Option<&str>) -> El {
    let check = |label| {
        Button::new(look, "update/check", label)
            .busy(now.stage == UpdateStage::Checking)
            .on_press(|state: &mut State| state.send(Msg::CheckUpdate))
    };
    let button = match now.stage {
        UpdateStage::Idle | UpdateStage::Checking | UpdateStage::Current => {
            Some(check("Check for updates"))
        }
        UpdateStage::Failed => Some(check("Try again")),
        UpdateStage::Available => {
            let (label, icon) = if now.can_install {
                ("Install", &icons::MONITOR_DOWN)
            } else {
                ("Open the page", &icons::EXTERNAL_LINK)
            };
            Some(
                Button::new(look, "update/install", label)
                    .kind(Kind::Filled)
                    .icon(icon)
                    .on_press(|state: &mut State| state.send(Msg::InstallUpdate)),
            )
        }
        UpdateStage::Downloading => None,
        UpdateStage::Installed => Some(
            Button::new(look, "update/restart", "Restart")
                .kind(Kind::Filled)
                .icon(&icons::ROTATE_CCW)
                .on_press(|state: &mut State, tx: &mut Tx| {
                    if let Some(bridge) = &state.bridge {
                        bridge.relaunch(tx);
                    }
                }),
        ),
    };
    let current = if now.current.is_empty() {
        env!("CARGO_PKG_VERSION")
    } else {
        &*now.current
    };
    let detail = match restart {
        Some(restart) if now.stage == UpdateStage::Installed => {
            &*format!("The new version is in place. {restart}")
        }
        _ if now.message.is_empty() => "Updates are signed, and checked before they are installed.",
        _ => &*now.message,
    };
    let bar = (now.stage == UpdateStage::Downloading)
        .then(|| progress(look, "Getting the update", now.fraction));
    Row::new(look, "update", format!("Unmuze {current}"))
        .detail(detail)
        .trail(button)
        .below(bar)
        .el()
}
