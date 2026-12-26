//! What is only looked at.

use std::sync::{Arc, LazyLock};

use rune::{Color, Easing, El, ImageCache, Live, LoopSpec, Pixels, SurfaceFit};
use rusty_glass::material3::shape;
use unmuze_link::protocol::Mode;

use super::{beside, line};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;

/// The app's icon in a rounded square.
pub(crate) fn mark(look: &Look) -> El {
    /// Decoded once, because it is drawn again and again.
    static ICON: LazyLock<Option<Pixels>> = LazyLock::new(|| {
        let icon = include_bytes!("../../../../assets/icon/128.png").as_slice();
        let image = ImageCache::new(Arc::new(|| ())).load(icon);
        image.wait().ok().map(|_| image.pixels().clone())
    });
    let fill = look.scheme.surface_container_highest;
    let frame = rune::el().size(32.0, 32.0).radius(8.96).fill(fill);
    match &*ICON {
        Some(icon) => frame.pixels_fit(icon, SurfaceFit::Fill),
        None => frame,
    }
    .a11y_hidden()
}

/// A line between two regions of the page.
pub(crate) fn hairline(look: &Look) -> El {
    let fill = look.hairline();
    rune::el().w_full().h(1.0).fill(fill).a11y_hidden()
}

/// The key that goes with a letter.
pub(crate) const COMMAND: &str = if cfg!(target_os = "macos") {
    "\u{2318}"
} else {
    "Ctrl"
};

/// The caps of some keys: `Ctrl K` is two. `Ctrl` is Command on a Mac.
pub(crate) fn keycap(look: &Look, keys: &str) -> El {
    let ink = look.scheme.on_surface_variant;
    let cap = |key: &str| {
        let key = if key == "Ctrl" { COMMAND } else { key };
        rune::row()
            .h(18.0)
            .min_w(18.0)
            .px(5.0)
            .center()
            .radius(5.0)
            .fill(look.scheme.on_surface.alpha(0.07))
            .child(line(key, type_scale::META, ink))
    };
    beside(2.0).children(keys.split(' ').map(cap))
}

/// The picture of something to download, or a symbol for its kind while there is none.
pub(crate) fn thumbnail(
    state: &State,
    look: &Look,
    url: &str,
    [width, height]: [f32; 2],
    mode: Mode,
) -> El {
    let scheme = &look.scheme;
    let large = height > 80.0;
    let frame = rune::row()
        .size(width, height)
        .center()
        .radius(if large { shape::LARGE } else { shape::SMALL })
        .fill(scheme.surface_container_highest)
        .a11y_hidden();
    #[cfg(any(test, feature = "snap"))]
    if let Some(picture) = crate::scenes::picture(url) {
        return frame.pixels_fit(&picture, SurfaceFit::Fill);
    }
    let bridge = state.bridge.as_ref();
    let picture = bridge.and_then(|bridge| bridge.thumbnail(url, width.max(height), look.pixels));
    if let Some(picture) = picture.filter(rune::Image::is_ready) {
        return frame.pixels_fit(picture.pixels(), SurfaceFit::Fill);
    }
    let sign = match mode {
        Mode::Audio => &icons::MUSIC,
        Mode::Video => &icons::FILM,
    };
    let side = (height * 0.45).clamp(18.0, 48.0);
    frame.child(rune::icon(sign, side).color(scheme.on_surface_variant.alpha(0.6)))
}

/// `LinearProgressIndicatorTokens.kt`: the height of the track.
const TRACK: f32 = 4.0;

/// How far something is, from 0 to 1.
pub(crate) fn progress(look: &Look, label: &str, fraction: f64) -> El {
    let fraction = fraction.clamp(0.0, 1.0);
    #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
    let done = filled(look).w_frac(fraction as f32);
    track(look, label)
        .range_value(fraction, 0.0, 1.0)
        .child(done.frame_motion(look.motion.default_effects))
}

/// The same for a value that changes many times a second without the view running again.
pub(crate) fn live_progress(look: &Look, label: &str, fraction: &Live<f32>) -> El {
    let share = fraction.smooth(look.motion.default_effects);
    let done = filled(look).w_full().origin(0.0, 0.5).live_w_frac(share);
    track(look, label).live_range_value(fraction).child(done)
}

/// The same while nobody can say how far it is: parts of the bar pass by. With less motion the
/// window holds them still.
pub(crate) fn working(look: &Look, label: &str) -> El {
    // Two of the same after each other, so that the second is where the first was when it starts
    // again.
    let half = |()| {
        rune::row()
            .w_frac(0.5)
            .h(TRACK)
            .child(filled(look).w_frac(0.4))
    };
    let pass = LoopSpec::slide(2.4, [-0.5, 0.0], [0.0, 0.0]);
    let parts = rune::row()
        .w_frac(2.0)
        .h(TRACK)
        .children([(), ()].map(half))
        .looping(pass.easing(Easing::Linear).fps(30.0));
    track(look, label).child(parts)
}

fn filled(look: &Look) -> El {
    let fill = look.scheme.primary;
    rune::el().h(TRACK).radius(TRACK * 0.5).fill(fill)
}

fn track(look: &Look, label: &str) -> El {
    rune::el()
        .w_full()
        .h(TRACK)
        .clip_rounded(TRACK * 0.5)
        .fill(look.scheme.on_surface.alpha(0.12))
        .role("progressbar")
        .label(label)
}

/// Something is going on, and nobody can say how long. With less motion the window holds it still.
pub(crate) fn spinner(side: f32, ink: Color) -> El {
    rune::icon(&icons::SPINNER, side)
        .color(ink)
        .a11y_hidden()
        .looping(LoopSpec::rotation(0.9))
}

/// The place of something that is still being looked up.
pub(crate) fn skeleton(look: &Look, [width, height]: [f32; 2]) -> El {
    rune::el()
        .size(width, height)
        .max_w_full()
        .radius((height * 0.5).min(shape::SMALL))
        .fill(look.scheme.surface_container_highest)
        .a11y_hidden()
}
