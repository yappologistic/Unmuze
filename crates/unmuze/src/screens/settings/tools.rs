//! yt-dlp and FFmpeg, and new versions of Unmuze.

use rune::{El, Tx};
use unmuze_link::protocol::{Msg, Settings, Tool, Tools, Update, UpdateStage};

use super::{part, toggle};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{Button, Kind, Row, badge, group, line, progress, words};

/// What yt-dlp and FFmpeg are doing.
pub(super) fn view(state: &State, look: &Look) -> El {
    let now = &*state.core.tools;
    let mut rows: Vec<El> = now.items.iter().map(|tool| tool_row(look, tool)).collect();
    rows.push(tools_foot(look, now, state.core.queue.active > 0));
    part(look, 2, None, [group(rows)])
}

fn tool_row(look: &Look, tool: &Tool) -> El {
    let scheme = &look.scheme;
    let quiet = (scheme.surface_container_highest, scheme.on_surface_variant);
    let missing = (scheme.error_container, scheme.on_error_container);
    let (words, (fill, ink)) = match tool.source.as_str() {
        "managed" => ("Installed by Unmuze", quiet),
        "system" => ("From your system", quiet),
        _ => ("Missing", missing),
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
        rune::icon(&icons::CHECK_CIRCLE_FILLED, 24.0).color(scheme.primary)
    } else {
        rune::icon(&icons::ERROR_FILLED, 24.0).color(scheme.error)
    };
    Row::new(look, format!("tool/{}", tool.name), name)
        .detail(&**detail)
        .lines(3)
        .lead(sign)
        .trail(badge(words, fill, ink))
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
                .on_press(|state: &mut State| state.send(Msg::CancelInstall))
                .el(),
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
                    .on_press(|state: &mut State| state.send(Msg::CheckTools))
                    .el(),
            )
            .child(
                Button::new(look, "tools/install", label)
                    .kind(kind)
                    .icon(&icons::DOWNLOAD)
                    .disabled(now.checking || (now.ready && using))
                    .on_press(|state: &mut State| state.send(Msg::InstallTools))
                    .el(),
            );
    }
    let bar = now
        .installing
        .then(|| progress(look, "Installing the tools", now.fraction));
    let row = Row::new(look, "tools/state", title).detail(detail).lines(3);
    if look.is_wide() {
        row.trail(buttons).below(bar).el()
    } else {
        let below = rune::col().w_full().gap(12.0).children(bar).child(buttons);
        row.below(below).el()
    }
}

pub(super) fn updates(state: &State, look: &Look, settings: &Settings) -> El {
    let scheme = &look.scheme;
    let now = &*state.core.update;
    let mut rows = vec![update_row(look, now)];
    if !now.notes.is_empty() && now.stage == UpdateStage::Available {
        let title = line(
            format!("New in {}", now.version),
            type_scale::TITLE_SMALL,
            scheme.on_surface,
        );
        let notes = words(
            &*now.notes,
            type_scale::BODY_MEDIUM,
            scheme.on_surface_variant,
        );
        rows.push(
            rune::col()
                .w_full()
                .px(look.inset())
                .py(16.0)
                .gap(4.0)
                .fill(scheme.surface_container_low)
                .child(title)
                .child(notes.max_lines(12).selectable(true)),
        );
    }
    rows.push(toggle(
        state,
        look,
        [
            "check-updates",
            "Look for a new version when Unmuze starts",
            "",
        ],
        settings.check_updates,
        |settings, on| settings.check_updates = on,
    ));
    part(look, 3, None, [group(rows)])
}

/// The version, and the one thing to do about it.
fn update_row(look: &Look, now: &Update) -> El {
    let check = |label| {
        Button::new(look, "update/check", label)
            .busy(now.stage == UpdateStage::Checking)
            .on_press(|state: &mut State| state.send(Msg::CheckUpdate))
            .el()
    };
    let button = match now.stage {
        UpdateStage::Idle | UpdateStage::Checking | UpdateStage::Current => {
            Some(check("Check for updates"))
        }
        UpdateStage::Failed => Some(check("Try again")),
        UpdateStage::Available => {
            let (label, icon) = if now.can_install {
                ("Install", &icons::SYSTEM_UPDATE_ALT)
            } else {
                ("Open the page", &icons::OPEN_IN_NEW)
            };
            Some(
                Button::new(look, "update/install", label)
                    .kind(Kind::Filled)
                    .icon(icon)
                    .on_press(|state: &mut State| state.send(Msg::InstallUpdate))
                    .el(),
            )
        }
        UpdateStage::Downloading => None,
        UpdateStage::Installed => Some(
            Button::new(look, "update/restart", "Restart")
                .kind(Kind::Filled)
                .icon(&icons::RESTART_ALT)
                .on_press(|state: &mut State, tx: &mut Tx| {
                    if let Some(bridge) = &state.bridge {
                        bridge.relaunch(tx);
                    }
                })
                .el(),
        ),
    };
    let current = if now.current.is_empty() {
        env!("CARGO_PKG_VERSION")
    } else {
        &*now.current
    };
    let detail = if now.message.is_empty() {
        "Updates are signed, and checked before they are installed."
    } else {
        &*now.message
    };
    let bar = (now.stage == UpdateStage::Downloading)
        .then(|| progress(look, "Getting the update", now.fraction));
    Row::new(look, "update", format!("Unmuze {current}"))
        .detail(detail)
        .trail(button)
        .below(bar)
        .el()
}
