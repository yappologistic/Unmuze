//! `cargo xtask check`: what a change must pass, here and in CI.

use std::path::Path;
use std::process::Command;
use std::thread;

use crate::Result;
use crate::run::{cmd, quietly, run};
use crate::{core, tidy};

pub(crate) fn check(root: &Path) -> Result {
    lint(root)?;
    test(root)
}

/// What gives the same answer on every system. All of it runs, so that one look shows all there
/// is to repair. The core and the app go side by side, since neither needs the other's compiler.
pub(crate) fn lint(root: &Path) -> Result {
    let format = run(cmd("cargo", root).args(["fmt", "--all", "--check"]));
    let rules = tidy::tidy(root);
    let (core, app) = thread::scope(|lanes| {
        let core = lanes.spawn(|| lint_core(root));
        let app = run(cmd("cargo", root).args([
            "clippy",
            "--workspace",
            "--all-targets",
            "--locked",
            "--",
            "-Dwarnings",
        ]));
        (join(core.join()), app)
    });
    all([format, rules, core, app])
}

/// What each system has to show for itself. Some tests, of the core and of the app, start the
/// built core, so that comes first.
pub(crate) fn test(root: &Path) -> Result {
    core::build(root, false)?;
    core::build_stand_in(root)?;
    let (core, app) = thread::scope(|lanes| {
        let core = lanes.spawn(|| quietly(cmd("blood", &root.join("core")).arg("test")));
        let app = run(&mut app_tests(root));
        (join(core.join()), app)
    });
    all([core, app])
}

fn lint_core(root: &Path) -> Result {
    let dir = root.join("core");
    for verb in ["check", "lint"] {
        quietly(cmd("blood", &dir).arg(verb))?;
    }
    Ok(())
}

fn all<const N: usize>(results: [Result; N]) -> Result {
    let failed: Vec<String> = results.into_iter().filter_map(Result::err).collect();
    if failed.is_empty() {
        return Ok(());
    }
    Err(failed.join("\nerror: "))
}

fn join(lane: thread::Result<Result>) -> Result {
    lane.unwrap_or_else(|_| Err("the core's checks stopped".into()))
}

/// Nextest where it is installed: it runs each test in its own process, and several at a time.
fn app_tests(root: &Path) -> Command {
    let mut cargo = cmd("cargo", root);
    let nextest = cmd("cargo", root).args(["nextest", "--version"]).output();
    if nextest.is_ok_and(|out| out.status.success()) {
        cargo.args(["nextest", "run"]);
    } else {
        cargo.arg("test");
    }
    cargo.args(["--workspace", "--locked"]);
    cargo
}
