//! What the Download page says while yt-dlp or FFmpeg is missing, because nothing can be saved
//! without them. For most people it is the first thing Unmuze says.

use rune::El;
use unmuze_link::protocol::{Msg, Tool, Tools};

use super::{Kind, below, beside, hairline, line, progress, rest, words};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;

/// Both tools and the one button that helps, or nothing when they are there.
pub(crate) fn setup(state: &State, look: &Look) -> Option<El> {
    let tools = &*state.core.tools;
    if !tools.checked || tools.ready {
        return None;
    }
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let (title, detail) = greeting(tools, state.core.library.total == 0);
    let button = if tools.installing {
        let cancel = Kind::Outlined.button(look, "setup/cancel", "Cancel");
        cancel.sends(Msg::CancelInstall)
    } else {
        let install = Kind::Filled.button(look, "setup/install", label(tools));
        let install = install.icon(&icons::DOWNLOAD).busy(tools.checking);
        install.sends(Msg::InstallTools)
    };
    let promise = "They stay in Unmuze's own folder and change nothing else on this computer.";
    let foot = beside(24.0)
        .w_full()
        .mt(16.0)
        .child(rest(words(promise, type_scale::META, quiet)))
        .child(button);
    let parts = tools.items.iter();
    let parts = parts.flat_map(|tool| [part(look, tools, tool), hairline(look)]);
    let failed = tools.problem.is_some() && !tools.installing;
    let sign = failed.then(|| rune::icon(&icons::CIRCLE_ALERT, 20.0).color(scheme.error));
    let title = words(title, type_scale::TITLE, scheme.on_surface).role("heading");
    let head = below(4.0)
        .mb(16.0)
        .child(beside(8.0).children(sign).child(rest(title)))
        .child(words(detail, type_scale::TEXT, quiet));
    let all = below(0.0).key("setup").role("status").child(head);
    Some(all.child(hairline(look)).children(parts).child(foot))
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
    // The older version still works, so nothing else on this page would say that it went wrong.
    let said = match &tools.problem {
        Some(problem) if !tools.installing => format!("{} {}", problem.message, problem.suggestion),
        _ => tools.message.clone(),
    };
    let (button, bar) = if tools.installing {
        let cancel = Kind::Text.button(look, "renewal/cancel", "Cancel");
        let bar = progress(look, "Getting the new version", tools.fraction);
        (cancel.sends(Msg::CancelInstall), Some(bar))
    } else {
        let install = Kind::Tonal.button(look, "renewal/install", "Update");
        let install = install.busy(tools.checking);
        (install.sends(Msg::InstallTools), None)
    };
    let said = words(said, type_scale::TEXT, look.scheme.on_surface_variant);
    let row = beside(16.0).w_full().child(rest(said)).child(button);
    let all = below(8.0).key("renewal").role("status");
    let all = all.child(hairline(look).mb(4.0)).child(row);
    Some(all.children(bar))
}

fn greeting(tools: &Tools, first: bool) -> (&str, &str) {
    if tools.installing {
        return ("Getting ready", &tools.message);
    }
    // There is only one after an install that did not work, also for someone who is new here.
    if let Some(problem) = &tools.problem {
        return (&problem.message, &problem.suggestion);
    }
    if first {
        return (
            "Welcome to Unmuze",
            "Two free tools do the work behind it. Unmuze gets them once and checks that they are \
             the real ones.",
        );
    }
    (
        &tools.message,
        "Nothing can be saved without them. Unmuze gets them and checks that they are the real ones.",
    )
}

/// "Install both, 84 MB": what the press costs.
fn label(tools: &Tools) -> String {
    let missing = || tools.items.iter().filter(|tool| !tool.ready);
    let mut names = missing().map(|tool| tool.name.as_str());
    let what = match (names.next(), names.next()) {
        (Some(one), None) => one,
        _ => "both",
    };
    match missing().map(|tool| megabytes(tool.bytes)).sum() {
        0 => format!("Install {what}"),
        all => format!("Install {what}, {all} MB"),
    }
}

/// Counted as the core does it, which says "20 of 45 MB" while the same file comes.
fn megabytes(bytes: u64) -> u64 {
    bytes / 1_048_576
}

/// One tool: what it is for, how large it is, and how far it has come.
fn part(look: &Look, tools: &Tools, tool: &Tool) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let end = if tool.ready {
        rune::icon(&icons::CHECK, 18.0).color(quiet)
    } else if tools.installing {
        progress(look, &tool.name, tool.fraction).w(96.0)
    } else if tool.bytes > 0 {
        let size = format!("{} MB", megabytes(tool.bytes));
        line(size, type_scale::TEXT, quiet)
    } else {
        rune::el()
    };
    beside(12.0)
        .key(format!("setup/{}", tool.name))
        .w_full()
        .min_h(if look.compact { 40.0 } else { 48.0 })
        .child(line(&*tool.name, type_scale::LABEL, scheme.on_surface).w(72.0))
        .child(rest(words(&*tool.purpose, type_scale::TEXT, quiet)))
        .child(end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes;

    #[test]
    fn the_button_says_what_is_missing_and_how_large_it_is() {
        let mut tools = scenes::tools_missing();
        assert_eq!(label(&tools), "Install both, 84 MB");
        tools.items[0].ready = true;
        assert_eq!(label(&tools), "Install FFmpeg, 45 MB");
        tools.items[1].bytes = 0;
        assert_eq!(label(&tools), "Install FFmpeg");
    }

    /// They stand on the page one after the other.
    #[test]
    fn a_tool_is_as_large_before_it_comes_as_while_it_comes() {
        let tools = scenes::tools_installing();
        let ffmpeg = megabytes(tools.items[1].bytes);
        assert!(tools.message.ends_with(&format!(" of {ffmpeg} MB")));
    }

    #[test]
    fn someone_with_a_library_is_not_welcomed_again() {
        let tools = scenes::tools_missing();
        assert_eq!(greeting(&tools, true).0, "Welcome to Unmuze");
        assert_eq!(greeting(&tools, false).0, "yt-dlp and FFmpeg are missing");
    }

    #[test]
    fn an_install_that_failed_says_why_also_the_first_time() {
        let tools = scenes::tools_failed();
        let why = tools.problem.clone().unwrap();
        for first in [true, false] {
            let (title, detail) = greeting(&tools, first);
            assert_eq!(title, why.message);
            assert_eq!(detail, why.suggestion);
        }
    }
}
