//! Material's wavy progress bar
//! (<https://m3.material.io/components/progress-indicators/specs>). Whoever asked for less motion
//! gets a flat one.

use std::f32::consts::TAU;

use rune::{Color, Easing, El, LineCap, Live, LoopSpec, Shape};

use super::download::WIDEST;
use crate::theme::Look;

/// `LinearProgressIndicatorTokens.kt`: the height of the whole, the length of one wave, and the
/// gap between it and the rest of the track.
const HIGH: f32 = 10.0;
const LENGTH: f32 = 40.0;
const THICK: f32 = 4.0;
const GAP: f32 = 4.0;
/// Seconds that one wave takes to pass.
const PERIOD: f64 = 1.0;
/// Seconds that work nobody can measure takes to run through the bar.
const ROUND: f64 = 2.4;
/// Frames a second. More of them look the same at this pace, and cost twice as much.
const FRAMES: f32 = 30.0;
/// The part of the bar that is lit while nobody can measure.
const LIT: f32 = 0.45;

/// How far the wave swings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Swing {
    /// Alone on a card.
    Wide,
    /// Close to the words of a row.
    Small,
}

impl Swing {
    fn points(self, look: &Look) -> f32 {
        match self {
            _ if look.env.reduced_motion => 0.0,
            Self::Wide => 3.0,
            Self::Small => 1.5,
        }
    }
}

/// A stroke along the wave from `from` to `to`. Without a swing it is a straight one.
fn stroke(from: f32, to: f32, swing: f32) -> Vec<[f32; 2]> {
    let middle = HIGH * 0.5;
    if swing <= 0.0 {
        return vec![[from, middle], [to, middle]];
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "as many points as the bar has"
    )]
    let steps = ((to - from) / 2.0).clamp(1.0, 4000.0) as u16;
    (0..=steps)
        .map(|step| {
            let x = from + (to - from) * f32::from(step) / f32::from(steps);
            [x, middle + swing * (x / LENGTH * TAU).sin()]
        })
        .collect()
}

/// The stroke with round ends that lie between `from` and `to`.
fn round(shape: Shape, from: f32, to: f32, swing: f32, ink: Color) -> Shape {
    let cap = THICK * 0.5;
    let points = stroke(from + cap, to - cap, swing);
    shape.stroke_with(points, false, THICK, LineCap::Round, ink)
}

fn bar(label: &str) -> El {
    rune::el()
        .w_full()
        .h(HIGH)
        .clip_x()
        .role("progressbar")
        .label(label)
}

/// How far something is, bound to a value so that no page is built for a step. `ground` is what
/// the bar lies on: it covers the track where the wave runs, and the gap after the wave.
pub(super) fn wave(
    look: &Look,
    label: &str,
    swing: Swing,
    ground: Color,
    fraction: &Live<f32>,
) -> El {
    let (ink, rest) = (look.scheme.primary, look.scheme.secondary_container);
    let swing = swing.points(look);
    // As wide as one wave, because a loop moves a thing by its own width. The stroke is longer.
    let mut line = rune::el().w(LENGTH).h(HIGH).shape(Shape::new().stroke(
        stroke(-LENGTH, WIDEST, swing),
        THICK,
        ink,
    ));
    if swing > 0.0 {
        line = line.looping(
            LoopSpec::slide(PERIOD, [0.0, 0.0], [1.0, 0.0])
                .easing(Easing::LINEAR)
                .fps(FRAMES),
        );
    }
    let done = || {
        rune::el()
            .w_full()
            .h(HIGH)
            .origin(0.0, 0.5)
            .live_w_frac(fraction.smooth(look.motion.default_effects))
    };
    bar(label)
        .live_range_value(fraction)
        .shape_with(move |[width, _], _| {
            let track = round(Shape::new(), 0.0, width, 0.0, rest);
            // The dot that says where the end is.
            round(track, width - THICK, width, 0.0, ink)
        })
        .child(
            rune::el()
                .pin(Some(GAP), Some(0.0), Some(-GAP), None)
                .child(done().fill(ground)),
        )
        .child(done().clip_x().child(line))
}

/// Work that nobody can measure. A part of the bar is lit at every moment, so that it never looks
/// like one that stands at nothing.
pub(super) fn going(look: &Look, label: &str, swing: Swing) -> El {
    let (ink, rest) = (look.scheme.primary, look.scheme.secondary_container);
    let swing = swing.points(look);
    let line = rune::el()
        .w_frac(2.0)
        .h(HIGH)
        .shape_with(move |[width, _], _| {
            let whole = width * 0.5;
            // The same twice: when it has moved by one round, it looks as it did at first.
            [0.0, whole].into_iter().fold(Shape::new(), |shape, from| {
                let lit = from + whole * LIT;
                let shape = round(shape, from, lit, swing, ink);
                round(shape, lit + GAP, from + whole - GAP, 0.0, rest)
            })
        })
        .looping(
            LoopSpec::slide(ROUND, [-0.5, 0.0], [0.0, 0.0])
                .easing(Easing::LINEAR)
                .fps(FRAMES),
        );
    bar(label).child(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wave_stays_in_its_bar_and_comes_round_after_one_length() {
        let points = stroke(-LENGTH, 400.0, 3.0);
        assert!(
            points
                .iter()
                .all(|[_, y]| { *y >= THICK * 0.5 - 0.01 && *y <= HIGH - THICK * 0.5 + 0.01 })
        );
        let at = |x: f32| {
            points
                .iter()
                .min_by(|a, b| (a[0] - x).abs().total_cmp(&(b[0] - x).abs()))
                .map(|point| point[1])
                .unwrap()
        };
        for x in [0.0, 14.0, 90.0] {
            assert!((at(x) - at(x + LENGTH)).abs() < 0.2, "{x}");
        }
    }

    #[test]
    fn without_a_swing_it_is_one_straight_line() {
        assert_eq!(stroke(0.0, 100.0, 0.0), [[0.0, 5.0], [100.0, 5.0]]);
    }
}
