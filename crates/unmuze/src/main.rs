//! Unmuze: the window. What it shows comes from the core, a program of its own, and what a person
//! does here goes there.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod activity;
mod app;
mod backdrop;
mod bridge;
mod icons;
mod keys;
mod navigation;
mod palette;
#[cfg(any(test, feature = "snap"))]
mod scenes;
mod screens;
mod self_test;
#[cfg(test)]
mod tests;
mod theme;
mod thumbs;
mod title;
mod type_scale;
mod view;
mod widgets;
mod window;

use std::process::ExitCode;

use rune::{App, AppSpec};
use rusty_glass::GlassCompositor;

use app::State;
use bridge::Bridge;

/// The window's size at the first start, and the least it can be made.
const SIZE: (f32, f32) = (1120.0, 760.0);
const LEAST: (f32, f32) = (760.0, 560.0);

fn main() -> ExitCode {
    if let Some(code) = self_test::asked() {
        return code;
    }
    #[cfg(not(any(test, feature = "snap")))]
    if !Bridge::is_first() {
        return ExitCode::SUCCESS;
    }
    // The driver starts before the window asks for it.
    let _warming = rusty_glass::warm();
    // A window without its picture is still a window. On a Mac the Dock shows the bundle's own.
    #[cfg(not(target_os = "macos"))]
    let _ = rune::set_app_icon(include_bytes!("../../../assets/icon/256.png").as_slice());
    let app = window::place(app());
    // Rune draws pictures of the window when it is asked to on the command line, which is not for
    // the program people get.
    #[cfg(not(feature = "snap"))]
    let app = app.args([]);
    app.run();
    ExitCode::SUCCESS
}

fn app() -> App<State> {
    App::new(AppSpec::<State> {
        min_size: Some(LEAST),
        setup: Some(|state, wake| state.bridge = Some(bridge(wake))),
        poll: Some(State::poll),
        // Letters it does not have, such as Greek and Cyrillic, come from the system.
        fonts: &[include_bytes!("../assets/fonts/GoogleSansFlex.ttf")],
        families: ("Google Sans Flex", "ui-monospace"),
        #[cfg(feature = "snap")]
        scenes: &scenes::ALL,
        ..AppSpec::new("Unmuze", SIZE, State::new, view::view)
    })
    .app_id("Unmuze")
    .titlebar(title::titlebar())
    .on_key_capture(view::key)
    // Rune ends the process without dropping anything. The core has written all it knows when
    // this returns, and the windows are hidden by then.
    .on_quit(|state, _| drop(state.bridge.take()))
    .compositor(GlassCompositor::new(|state: &State| &state.glass))
}

#[cfg(not(any(test, feature = "snap")))]
fn bridge(wake: rune::Waker) -> Bridge {
    Bridge::start(env!("CARGO_PKG_VERSION"), wake)
}

/// A core would put its own state over that of the scene.
#[cfg(any(test, feature = "snap"))]
fn bridge(_: rune::Waker) -> Bridge {
    Bridge::off()
}
