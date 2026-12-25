//! `unmuze --self-test`: does the installed program work here? It starts the core that lies beside
//! it, waits until every page has something to show, and draws each once, all without a display.
//! `unmuze --self-test tools` then installs yt-dlp and FFmpeg as the button does.

use std::process::ExitCode;
use std::time::{Duration, Instant};

use rune::{Env, Runtime};
use unmuze_link::protocol::{Msg, Tools};

use crate::app::{Page, State};
use crate::{SIZE, app};

/// Longer than the slowest start that was seen, and short enough to wait for.
const START: Duration = Duration::from_secs(30);
/// Two downloads, on a slow line.
const INSTALL: Duration = Duration::from_mins(5);
const STEP: Duration = Duration::from_millis(20);

/// Runs when the arguments ask for it.
pub(crate) fn asked() -> Option<ExitCode> {
    let mut args = std::env::args().skip(1);
    if args.next()? != "--self-test" {
        return None;
    }
    let result = match args.next().as_deref() {
        None => test(false),
        Some("tools") => test(true),
        Some(other) => Err(format!("there is no test called {other}")),
    };
    Some(match result {
        Ok(words) => {
            println!("{words}");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("Unmuze does not work: {reason}");
            ExitCode::FAILURE
        }
    })
}

fn test(tools: bool) -> Result<String, String> {
    let mut window = app().headless_runtime(SIZE, Env::new(false, 1.0));
    let core = wait(&mut window, START, |state| {
        let all = state.core.settings.is_some() && state.core.tools.checked;
        Ok(state.core.ready.clone().filter(|_| all))
    })?;
    for page in Page::ALL {
        window.update(|state, _| state.go(page));
        window.frame(STEP.as_secs_f64());
        if window.find(&page.key()).is_none() {
            return Err(format!("{} was not drawn", page.name()));
        }
    }
    if !tools {
        let version = env!("CARGO_PKG_VERSION");
        return Ok(format!("Unmuze {version} works, with core {core}."));
    }
    window.update(|state, _| state.send(Msg::InstallTools));
    let mut started = false;
    wait(&mut window, INSTALL, |state| {
        started |= state.core.tools.installing;
        if started {
            installed(&state.core.tools)
        } else {
            Ok(None)
        }
    })
}

/// Draws frames until `done` has something to say, or the core is gone, or the time is over.
fn wait(
    window: &mut Runtime<State>,
    longest: Duration,
    mut done: impl FnMut(&State) -> Result<Option<String>, String>,
) -> Result<String, String> {
    let until = Instant::now() + longest;
    loop {
        window.frame(STEP.as_secs_f64());
        let state = &window.state;
        if let Some(dead) = &state.dead {
            return Err(format!("{} {}", dead.message, dead.detail));
        }
        if let Some(words) = done(state)? {
            return Ok(words);
        }
        if Instant::now() > until {
            let (waited, last) = (longest.as_secs(), &state.core.tools.message);
            return Err(format!("not done after {waited} s. Last: {last}"));
        }
        std::thread::sleep(STEP);
    }
}

/// Both versions once Unmuze's own tools are in place. `None` while it works on them.
fn installed(tools: &Tools) -> Result<Option<String>, String> {
    if tools.installing || tools.checking {
        return Ok(None);
    }
    if let Some(problem) = &tools.problem {
        return Err(format!("{} {}", problem.message, problem.suggestion));
    }
    let own = tools.items.iter().all(|tool| tool.source == "managed");
    if !tools.ready || !own {
        return Err(format!("the tools are not Unmuze's own: {}", tools.message));
    }
    let versions = tools
        .items
        .iter()
        .map(|tool| format!("{} {}", tool.name, tool.version));
    Ok(Some(versions.collect::<Vec<_>>().join(", ")))
}

#[cfg(test)]
mod tests {
    use unmuze_link::protocol::Event;

    use super::*;
    use crate::scenes;

    fn after(event: Event) -> Result<Option<String>, String> {
        let mut state = State::new();
        scenes::put(&mut state, event);
        installed(&state.core.tools)
    }

    #[test]
    fn an_install_is_over_when_both_tools_are_unmuzes_own() {
        assert_eq!(after(Event::Tools(scenes::tools_installing())), Ok(None));
        let words = after(Event::Tools(scenes::tools_ready())).unwrap().unwrap();
        assert!(words.contains("yt-dlp 2026.12.08") && words.contains("FFmpeg 8.0.1"));
        assert!(after(Event::Tools(scenes::tools_missing())).is_err());

        let mut found = scenes::tools_ready();
        for tool in &mut found.items {
            tool.source = "system".to_owned();
        }
        assert!(after(Event::Tools(found)).is_err());
    }
}
