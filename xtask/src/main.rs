//! The repository's own tasks: `cargo xtask <task>`. `cargo xtask` alone lists them.

mod check;
mod core;
mod notices;
mod package;
mod release;
mod run;
mod tidy;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// An error is a sentence for the person at the terminal.
type Result<T = ()> = std::result::Result<T, String>;

const USAGE: &str = "\
cargo xtask <task>

  check                 everything a change must pass: `lint`, then `test`
  lint                  format, lints and the rules of `tidy`
  test                  the tests of the core and of the app
  run [--release]       build the core and the app, and start the app
  core [--release]      build the core and put it beside the app in target/
  tidy                  the rules no compiler checks
  notices [--check]     write THIRD_PARTY_NOTICES.md from the real dependencies
  package               build the packages for this system into target/dist
  package windows-installers <dir>
                        the setup, the MSI and the ZIP, from a folder with the programs
  release <dir>         sign the packages in a folder, write latest.json and SHA256SUMS.txt
  version               print the version
  notes                 print this version's part of CHANGELOG.md
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let root = root();
    let result = match args.as_slice() {
        ["check"] => check::check(&root),
        ["lint"] => check::lint(&root),
        ["test"] => check::test(&root),
        ["run", rest @ ..] => core::run(&root, rest),
        ["core"] => core::build(&root, false),
        ["core", "--release"] => core::build(&root, true),
        ["tidy"] => tidy::tidy(&root),
        ["notices"] => notices::write(&root),
        ["notices", "--check"] => notices::check(&root),
        ["package"] => package::package(&root),
        ["package", "windows-installers", dir] => {
            package::windows::installers(&root, Path::new(dir))
        }
        ["release", dir] => release::release(&root, Path::new(dir)),
        ["version"] => tidy::version(&root).map(|version| println!("{version}")),
        ["notes"] => release::notes(&root).map(|notes| print!("{notes}")),
        [] => {
            print!("{USAGE}");
            Ok(())
        }
        _ => Err(format!("no such task\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

fn root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.parent().unwrap_or(here).to_path_buf()
}
