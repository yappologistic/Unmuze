//! The parts of the page, and the bar under its heading that goes to them, stays at the top and
//! follows the scroll.

use rune::{El, Live, ScrollPos, Tx};
use rusty_glass::Selection;
use rusty_glass::material3::state as states;

use crate::app::State;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{EDGE, Risen, WIDEST, top_width};

pub(super) const NAMES: [&str; 4] = ["Appearance", "Downloads", "Tools", "Updates"];

pub(super) const TOOLS: usize = 2;

/// The height of the bar, and the points between its edge and the mark.
pub(super) const HEIGHT: f32 = 48.0;
const AROUND: f32 = 4.0;
/// Points below the top of the window where a part stops that was gone to: under the bar.
const LANDING: f32 = EDGE + HEIGHT + 16.0;
/// A part is the one that is read as soon as its heading is this far from the top.
const LINE: f32 = 140.0;
/// Seconds the page glides to a part that something else asked for, at the most.
const GLIDE: f64 = 0.7;

/// Where the page is scrolled to.
#[derive(Debug)]
pub(super) struct Sections {
    now: usize,
    /// The headings, in points from the top of the window.
    tops: [f32; 4],
    offset: f32,
    /// Where the page was scrolled to when the headings were last seen there.
    seen: f32,
    /// The offset at the end of the page.
    most: f32,
    viewport: f32,
    /// Until then the page glides to a part that was asked for.
    held: f64,
    /// Where the page glides to or stands after a press. The mark stays on what was pressed until
    /// the page is moved away from there, also when a short part never gets to the top.
    aim: Option<f32>,
    risen: Risen,
}

impl Default for Sections {
    fn default() -> Self {
        Self {
            now: 0,
            tops: [0.0; 4],
            offset: 0.0,
            seen: 0.0,
            most: 0.0,
            viewport: 0.0,
            held: 0.0,
            aim: None,
            risen: Risen::new([0.0; 2]),
        }
    }
}

impl Sections {
    /// How far the heading and the bar went up with the page.
    pub(super) fn risen(&self) -> &Risen {
        &self.risen
    }

    pub(super) fn now(&self) -> usize {
        self.now
    }

    pub(super) fn scrolled(&mut self, at: ScrollPos, tx: &mut Tx) {
        let [_, offset] = at.offset;
        let [_, most] = at.max;
        // A row that grew or went also moves the end of the page. That is no reason to mark
        // another part: only scrolling is.
        #[expect(clippy::float_cmp, reason = "the same number, or it changed")]
        let still = offset == self.offset || most != self.most;
        let before = self.offset;
        self.offset = offset;
        self.most = most;
        if tx.clock() < self.held {
            self.aim = Some(offset);
        } else if let Some(aim) = self.aim {
            let aim = aim.min(most);
            if (offset - aim).abs() > (before - aim).abs().max(1.0) {
                self.aim = None;
            }
        }
        [_, self.viewport] = at.viewport;
        if still {
            self.seen = offset;
            tx.live_only();
        } else {
            self.follow(tx);
        }
    }

    fn placed(&mut self, index: usize, top: f32, tx: &mut Tx) {
        if let Some(place) = self.tops.get_mut(index) {
            *place = top;
        }
        #[expect(clippy::float_cmp, reason = "the same number, or the page moved")]
        let still = self.seen == self.offset;
        if still {
            return tx.live_only();
        }
        if index + 1 == NAMES.len() {
            self.seen = self.offset;
        }
        self.follow(tx);
    }

    /// Marks the part that is read now. The view runs only when that is another one.
    fn follow(&mut self, tx: &mut Tx) {
        let share = if self.most > 0.0 {
            (self.offset / self.most).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let now = read(self.tops, share, self.viewport);
        if now == self.now || self.aim.is_some() {
            tx.live_only();
        } else {
            self.now = now;
        }
    }

    /// Goes to part `index` from anywhere, also when the page is not drawn yet.
    pub(super) fn show(&mut self, index: usize, tx: &mut Tx) {
        self.now = index;
        self.held = tx.clock() + GLIDE;
        self.aim = Some(self.offset);
        tx.scroll_key_to(key(index), LANDING);
    }

    /// Goes to part `index`.
    fn go(&mut self, index: usize, tx: &mut Tx) {
        let Some(&top) = self.tops.get(index) else {
            return;
        };
        // The first part stands under the title, which is then seen again.
        let to = match index {
            0 => 0.0,
            _ => (self.offset + top - LANDING).max(0.0),
        };
        self.now = index;
        self.held = 0.0;
        self.aim = Some(to);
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
    let scheme = &look.scheme;
    let (fill, ink) = look.marked();
    let room = top_width(state, look, WIDEST) - 2.0 * AROUND;
    let length = (room * 0.25).min(120.0);
    let track = scheme.surface_container_low;
    let quiet = Live::new(scheme.on_surface_variant);
    let now = Some(state.settings.sections.now());
    let mut marks = Selection::new(&state.glass, "sections", now, &quiet)
        .label("Parts of the settings")
        .thickness(HEIGHT - 2.0 * AROUND)
        .marker(fill, ink)
        .hover(states::layer(track, scheme.on_surface, states::HOVER));
    for name in NAMES {
        marks = marks.cell(length, name, move |ink| {
            rune::text(name)
                .font(type_scale::LABEL_LARGE)
                .max_w(length - 8.0)
                .truncate()
                .live_text_color(ink)
        });
    }
    let marks = marks.on_choose(|state: &mut State, index, tx| {
        state.settings.sections.go(index, tx);
    });
    rune::row()
        .size(length * 4.0 + 2.0 * AROUND, HEIGHT)
        .padding(AROUND)
        .radius(HEIGHT * 0.5)
        .fill(track)
        .child(marks)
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
