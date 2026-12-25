//! The parts of the page, and the glass that goes to them and follows the scroll. It is at the foot
//! of the page, or at the top where the pages themselves are at the foot.

use rune::{El, ScrollPos, Tx};
use rusty_glass::Selection;
use rusty_glass::material3::{Role, state as states};

use crate::app::State;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{EDGE, WIDEST, foot_bar, top_width};

pub(super) const NAMES: [&str; 4] = ["Appearance", "Downloads", "Tools", "Updates"];

pub(super) const TOOLS: usize = 2;

/// The height of the glass, and the points between its edge and the mark.
pub(super) const HEIGHT: f32 = 52.0;
const AROUND: f32 = 6.0;
/// Points below the top of the window, or below the glass there, where a part stops that was gone
/// to.
const LANDING: f32 = 24.0;
/// A part is the one that is read as soon as its heading is this far from the top.
const LINE: f32 = 140.0;
/// Seconds the page glides after a press. What it passes is not marked.
const GLIDE: f64 = 0.7;

/// Where the page is scrolled to.
#[derive(Debug, Default)]
pub(super) struct Sections {
    now: usize,
    /// The headings, in points from the top of the window.
    tops: [f32; 4],
    offset: f32,
    /// How much of the way to the end of the page is done, 0 to 1.
    share: f32,
    viewport: f32,
    /// Until then the mark stays on what was pressed.
    held: f64,
}

impl Sections {
    pub(super) fn now(&self) -> usize {
        self.now
    }

    pub(super) fn scrolled(&mut self, at: ScrollPos, tx: &mut Tx) {
        let [_, offset] = at.offset;
        let [_, most] = at.max;
        self.offset = offset;
        self.share = if most > 0.0 {
            (offset / most).clamp(0.0, 1.0)
        } else {
            0.0
        };
        [_, self.viewport] = at.viewport;
        self.follow(tx);
    }

    fn placed(&mut self, index: usize, top: f32, tx: &mut Tx) {
        if let Some(place) = self.tops.get_mut(index) {
            *place = top;
        }
        self.follow(tx);
    }

    /// Marks the part that is read now. The view runs only when that is another one.
    fn follow(&mut self, tx: &mut Tx) {
        let now = read(self.tops, self.share, self.viewport);
        if now == self.now || tx.clock() < self.held {
            tx.live_only();
        } else {
            self.now = now;
        }
    }

    fn hold(&mut self, index: usize, tx: &Tx) {
        self.now = index;
        self.held = tx.clock() + GLIDE;
    }

    /// Goes to part `index` from anywhere, also when the page is not drawn yet.
    pub(super) fn show(&mut self, index: usize, tx: &mut Tx) {
        self.hold(index, tx);
        // Below the glass that may be at the top.
        tx.scroll_key_to(key(index), LANDING + EDGE + HEIGHT);
    }

    /// Goes to part `index`, `below` points from the top of the window.
    fn go(&mut self, index: usize, below: f32, tx: &mut Tx) {
        let Some(&top) = self.tops.get(index) else {
            return;
        };
        self.hold(index, tx);
        // The first part stands under the title, which is then seen again.
        let to = match index {
            0 => 0.0,
            _ => (self.offset + top - below).max(0.0),
        };
        tx.scroll_to("settings/scroll", 0.0, to);
    }
}

/// The last part whose heading is above a line near the top. The line goes down as the page nears
/// its end, because the last parts are short and never get up there.
fn read(tops: [f32; 4], share: f32, viewport: f32) -> usize {
    let line = LINE + (viewport - LINE).max(0.0) * share.powi(6);
    tops.iter().rposition(|top| *top <= line).unwrap_or(0)
}

fn key(index: usize) -> String {
    format!("settings/part/{index}")
}

/// Lets the bar know where part `index` is.
pub(super) fn mark(index: usize, part: El) -> El {
    part.key(key(index))
        .on_drawn_layout_tx(move |state: &mut State, [_, top, _, _], tx| {
            state.settings.sections.placed(index, top, tx);
        })
}

pub(super) fn bar(state: &State, look: &Look) -> El {
    let room = top_width(state, look, WIDEST) - 2.0 * AROUND;
    let length = (room * 0.25).min(112.0);
    let below = if look.has_rail() {
        LANDING
    } else {
        LANDING + EDGE + HEIGHT
    };
    let size = [length * 4.0 + 2.0 * AROUND, HEIGHT];
    foot_bar(state, look, "sections", size, |ground| {
        let (fill, ink) = ground.chosen(Role::SecondaryContainer);
        let now = Some(state.settings.sections.now());
        let mut marks = Selection::new(&state.glass, "sections", now, ground.ink())
            .label("Parts of the settings")
            .thickness(HEIGHT - 2.0 * AROUND)
            .marker(fill, ink)
            .hover(ground.fill(states::HOVER));
        for name in NAMES {
            marks = marks.cell(length, name, move |ink| {
                rune::text(name)
                    .font(type_scale::LABEL_LARGE)
                    .max_w(length - 8.0)
                    .truncate()
                    .live_text_color(ink)
            });
        }
        marks.on_choose(move |state: &mut State, index, tx| {
            state.settings.sections.go(index, below, tx);
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_part_under_the_top_of_the_window_is_the_one_that_is_read() {
        assert_eq!(read([90.0, 1200.0, 2100.0, 2500.0], 0.0, 760.0), 0);
        assert_eq!(read([-900.0, 130.0, 1000.0, 1400.0], 0.5, 760.0), 1);
        assert_eq!(read([-900.0, 300.0, 1000.0, 1400.0], 0.5, 760.0), 0);
    }

    #[test]
    fn the_last_part_is_read_at_the_end_although_it_stays_low() {
        let end = [-2000.0, -900.0, 250.0, 520.0];
        assert_eq!(read(end, 1.0, 760.0), 3);
        assert_eq!(read(end, 0.6, 760.0), 1);
    }
}
