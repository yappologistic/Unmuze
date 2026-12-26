//! The window comes back where it was.

use std::cell::Cell;

use rune::prefs::Prefs;
use rune::{App, WindowPlacement};

use crate::app::State;

/// The folder of the window's own small file, beside those of other apps.
const NAME: &str = "app.unmuze.local";
const KEY: &str = "window";

thread_local! {
    /// Where the window is now. A window has one thread.
    static LAST: Cell<Option<WindowPlacement>> = const { Cell::new(None) };
}

/// Opens the window where it was, and writes down where it is when it closes.
pub(crate) fn place(app: App<State>) -> App<State> {
    let saved = Prefs::open(NAME).get::<Vec<i64>>(KEY);
    let app = app
        .on_placement(|_, placement, _| {
            note(placement);
            false
        })
        .on_close(|_, _| {
            if let Some(placement) = LAST.take() {
                // Not worth a word: the window only opens at its usual size next time.
                let _ = Prefs::open(NAME).set(KEY, &pack(&placement));
            }
        });
    match saved.as_deref().and_then(unpack) {
        Some(placement) => app.window_placement(placement),
        None => app,
    }
}

/// Remembers where the window is, unless it is hidden or fills the screen for a while.
fn note(placement: WindowPlacement) {
    if !placement.minimized && !placement.full_screen {
        LAST.set(Some(placement));
    }
}

/// The numbers that are kept: where, how large, the scale in hundredths, and whether it fills the
/// screen.
fn pack(placement: &WindowPlacement) -> Vec<i64> {
    let (at, size) = placement
        .restore
        .unwrap_or((placement.position, placement.content_size));
    #[expect(clippy::cast_possible_truncation, reason = "a scale of a few hundred")]
    let scale = (placement.scale * 100.0).round() as i64;
    vec![
        at.0.into(),
        at.1.into(),
        size.0.into(),
        size.1.into(),
        scale,
        placement.maximized.into(),
    ]
}

fn unpack(numbers: &[i64]) -> Option<WindowPlacement> {
    let [x, y, width, height, scale, maximized] = *numbers else {
        return None;
    };
    let side = |points: i64| {
        u32::try_from(points)
            .ok()
            .filter(|side| (200..=20_000).contains(side))
    };
    let position = (i32::try_from(x).ok()?, i32::try_from(y).ok()?);
    let scale = u32::try_from(scale)
        .ok()
        .filter(|scale| (50..=800).contains(scale))?;
    Some(WindowPlacement {
        position,
        content_position: position,
        content_size: (side(width)?, side(height)?),
        scale: f64::from(scale) / 100.0,
        maximized: maximized != 0,
        ..WindowPlacement::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_comes_back_as_it_was() {
        let placement = WindowPlacement {
            position: (-40, 80),
            content_position: (-40, 80),
            content_size: (1400, 900),
            scale: 1.25,
            maximized: true,
            ..WindowPlacement::default()
        };
        assert_eq!(unpack(&pack(&placement)), Some(placement));
    }

    #[test]
    fn a_window_that_filled_the_screen_goes_back_to_its_own_size() {
        let placement = WindowPlacement {
            content_size: (3840, 2160),
            restore: Some(((10, 20), (1200, 800))),
            scale: 1.0,
            maximized: true,
            ..WindowPlacement::default()
        };
        let back = unpack(&pack(&placement)).unwrap();
        assert_eq!((back.position, back.content_size), ((10, 20), (1200, 800)));
        assert!(back.maximized);
    }

    #[test]
    fn a_window_that_is_hidden_when_it_closes_comes_back_where_it_was_seen() {
        let seen = WindowPlacement {
            content_size: (1000, 700),
            ..WindowPlacement::default()
        };
        note(seen);
        for (minimized, full_screen) in [(true, false), (false, true)] {
            note(WindowPlacement {
                minimized,
                full_screen,
                ..WindowPlacement::default()
            });
        }
        assert_eq!(LAST.take(), Some(seen));
    }

    #[test]
    fn a_damaged_file_opens_the_usual_window() {
        for wrong in [
            &[][..],
            &[1, 2, 3],
            &[0, 0, 0, 0, 100, 0],
            &[0, 0, -5, 800, 100, 0],
            &[0, 0, 1200, 800, 0, 0],
            &[i64::MAX, 0, 1200, 800, 100, 0],
            &[0, 0, 1200, 800, 100, 0, 7],
        ] {
            assert_eq!(unpack(wrong), None, "{wrong:?}");
        }
    }
}
