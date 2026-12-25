//! What the Download page says while yt-dlp or FFmpeg is missing, because nothing can be saved
//! without them. For most people it is the first thing Unmuze says.

use rune::El;
use rusty_glass::material3::shape;
use unmuze_link::protocol::{Msg, Tool, Tools};

use super::{Button, Kind, line, progress, words};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;

/// A card with both tools and the one button that helps, or nothing when they are there.
pub(crate) fn setup(state: &State, look: &Look) -> Option<El> {
    let tools = &*state.core.tools;
    if !tools.checked || tools.ready {
        return None;
    }
    let scheme = &look.scheme;
    let (title, detail) = greeting(tools, state.core.library.total == 0);
    let head = rune::col()
        .w_full()
        .gap(4.0)
        .child(
            words(
                title,
                type_scale::HEADLINE_SMALL_EMPHASIZED,
                scheme.on_surface,
            )
            .role("heading"),
        )
        .child(words(
            detail,
            type_scale::BODY_MEDIUM,
            scheme.on_surface_variant,
        ));
    let button = if tools.installing {
        Button::new(look, "setup/cancel", "Cancel")
            .kind(Kind::Outlined)
            .on_press(|state: &mut State| state.send(Msg::CancelInstall))
    } else {
        Button::new(look, "setup/install", label(tools))
            .kind(Kind::Filled)
            .icon(&icons::DOWNLOAD)
            .busy(tools.checking)
            .on_press(|state: &mut State| state.send(Msg::InstallTools))
    };
    let foot = rune::row()
        .w_full()
        .items_center()
        .gap(16.0)
        .child(
            words(
                "They stay in Unmuze's own folder and change nothing else on this computer.",
                type_scale::BODY_SMALL,
                scheme.on_surface_variant,
            )
            .grow(1.0),
        )
        .child(button.el());
    Some(
        rune::col()
            .key("setup")
            .w_full()
            .padding(look.inset())
            .gap(16.0)
            .mb(look.between())
            .radius(shape::EXTRA_LARGE)
            .fill(scheme.surface_container_low)
            .role("status")
            .child(head)
            .child(
                rune::row()
                    .w_full()
                    .gap(8.0)
                    .children(tools.items.iter().map(|tool| part(look, tools, tool))),
            )
            .child(foot),
    )
}

/// A line about a newer version of a tool that works, or nothing. It waits until nothing runs and
/// no link is open: it is never in the way.
pub(crate) fn renewal(state: &State, look: &Look) -> Option<El> {
    let tools = &*state.core.tools;
    let old = tools.items.iter().any(|tool| !tool.update.is_empty());
    let free = tools.installing || state.core.queue.active == 0;
    if !tools.ready || !old || !free || !state.core.draft.url.is_empty() {
        return None;
    }
    let scheme = &look.scheme;
    let button = if tools.installing {
        Button::new(look, "renewal/cancel", "Cancel")
            .kind(Kind::Text)
            .on_press(|state: &mut State| state.send(Msg::CancelInstall))
    } else {
        Button::new(look, "renewal/install", "Update")
            .kind(Kind::Tonal)
            .busy(tools.checking)
            .on_press(|state: &mut State| state.send(Msg::InstallTools))
    };
    // The older version still works, so nothing else on this page would say that it went wrong.
    let said = match &tools.problem {
        Some(problem) if !tools.installing => format!("{} {}", problem.message, problem.suggestion),
        _ => tools.message.clone(),
    };
    let row = rune::row()
        .w_full()
        .gap(16.0)
        .items_center()
        .child(words(said, type_scale::BODY_MEDIUM, scheme.on_surface_variant).grow(1.0))
        .child(button.el());
    let bar = tools
        .installing
        .then(|| progress(look, "Getting the new version", tools.fraction));
    Some(
        rune::col()
            .key("renewal")
            .w_full()
            .pl(look.inset())
            .pr(12.0)
            .py(8.0)
            .gap(8.0)
            .radius(shape::LARGE_INCREASED)
            .fill(scheme.surface_container_low)
            .role("status")
            .child(row)
            .children(bar),
    )
}

fn greeting(tools: &Tools, first: bool) -> (&str, &str) {
    if tools.installing {
        return ("Getting ready", &tools.message);
    }
    if first {
        return (
            "Welcome to Unmuze",
            "Two free tools do the work behind it. Unmuze gets them once and checks that they are \
             the real ones.",
        );
    }
    match &tools.problem {
        Some(problem) => (&problem.message, &problem.suggestion),
        None => (
            "The tools are missing",
            "Unmuze needs yt-dlp and FFmpeg to save anything.",
        ),
    }
}

/// "Install both, 88 MB": what the press costs.
fn label(tools: &Tools) -> String {
    let missing = || tools.items.iter().filter(|tool| !tool.ready);
    let mut names = missing().map(|tool| tool.name.as_str());
    let what = match (names.next(), names.next()) {
        (Some(one), None) => one,
        _ => "both",
    };
    match missing().map(|tool| tool.bytes).sum() {
        0 => format!("Install {what}"),
        bytes => format!("Install {what}, {}", size(bytes)),
    }
}

/// A size as people read it on the net: 1 MB is a million bytes.
fn size(bytes: u64) -> String {
    format!("{} MB", bytes.div_ceil(1_000_000))
}

/// One tool: what it is for, how large it is, and how far it has come.
fn part(look: &Look, tools: &Tools, tool: &Tool) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let end = if tool.ready {
        rune::icon(&icons::CHECK_CIRCLE_FILLED, 20.0).color(scheme.primary)
    } else if tool.bytes > 0 {
        line(size(tool.bytes), type_scale::LABEL_MEDIUM, quiet)
    } else {
        rune::el()
    };
    let bar = (tools.installing && !tool.ready).then(|| progress(look, &tool.name, tool.fraction));
    rune::col()
        .grow(1.0)
        .flex_basis(0.0)
        .min_w(0.0)
        .px(16.0)
        .py(12.0)
        .gap(4.0)
        .radius(shape::LARGE)
        .fill(scheme.surface_container_high)
        .child(
            rune::row()
                .w_full()
                .h(20.0)
                .gap(8.0)
                .items_center()
                .child(
                    line(
                        &*tool.name,
                        type_scale::TITLE_SMALL_EMPHASIZED,
                        scheme.on_surface,
                    )
                    .grow(1.0),
                )
                .child(end),
        )
        .child(words(&*tool.purpose, type_scale::BODY_SMALL, quiet))
        .children(bar.map(|bar| bar.mt(8.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes;

    #[test]
    fn the_button_says_what_is_missing_and_how_large_it_is() {
        let mut tools = scenes::tools_missing();
        assert_eq!(label(&tools), "Install both, 88 MB");
        tools.items[0].ready = true;
        assert_eq!(label(&tools), "Install FFmpeg, 48 MB");
        tools.items[1].bytes = 0;
        assert_eq!(label(&tools), "Install FFmpeg");
    }

    #[test]
    fn someone_with_a_library_is_not_welcomed_again() {
        let tools = scenes::tools_missing();
        assert_eq!(greeting(&tools, true).0, "Welcome to Unmuze");
        assert_eq!(greeting(&tools, false).0, "yt-dlp and FFmpeg are missing.");
    }
}
