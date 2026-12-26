//! What is only looked at.

use std::sync::{Arc, LazyLock};

use rune::{Color, Easing, El, ImageCache, Live, LoopSpec, Pixels, SurfaceFit};
use rusty_glass::material3::shape;
use unmuze_link::protocol::Mode;

use super::{is_low, words};
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;

/// The app's icon in a rounded square.
pub(crate) fn mark(look: &Look, side: f32) -> El {
    /// Decoded once, because it is drawn again and again.
    static ICON: LazyLock<Option<Pixels>> = LazyLock::new(|| {
        let icon = include_bytes!("../../../../assets/icon/128.png").as_slice();
        let image = ImageCache::new(Arc::new(|| ())).load(icon);
        image.wait().ok().map(|_| image.pixels().clone())
    });
    let frame = rune::el()
        .size(side, side)
        .radius(side * 0.28)
        .fill(look.scheme.surface_container_highest)
        .a11y_hidden();
    match &*ICON {
        Some(icon) => frame.pixels_fit(icon, SurfaceFit::Fill),
        None => frame,
    }
}

/// Words in a small pill: a format, a state.
pub(crate) fn badge(label: impl Into<String>, fill: Color, ink: Color) -> El {
    rune::row()
        .h(20.0)
        .px(8.0)
        .items_center()
        .radius(shape::full(20.0))
        .fill(fill)
        .child(
            rune::text(label.into())
                .font(type_scale::LABEL_SMALL)
                .color(ink)
                .nowrap(),
        )
}

/// What a region shows with nothing in it: why, and what to do. It stands in the middle of what it
/// replaces.
pub(crate) fn placeholder(
    look: &Look,
    title: &str,
    body: &str,
    action: impl Into<Option<El>>,
) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let centred = |text: El| text.align(rune::Align::Center).max_w(360.0);
    let mark = (!is_low(look)).then(|| rune::icon(&icons::MARK, 80.0).color(quiet).mb(8.0));
    rune::col()
        .w_full()
        .items_center()
        .justify_center()
        .gap(4.0)
        .padding(24.0)
        .children(mark)
        .child(centred(words(title, type_scale::SECTION, scheme.on_surface)).role("heading"))
        .child(centred(words(body, type_scale::SECOND, quiet)))
        .children(action.into().map(|action| action.mt(12.0)))
}

/// A line between two regions of the page.
pub(crate) fn hairline(look: &Look) -> El {
    rune::el()
        .w_full()
        .h(1.0)
        .fill(look.hairline())
        .a11y_hidden()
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
            .child(super::line(key, type_scale::META, ink))
    };
    rune::row()
        .gap(2.0)
        .items_center()
        .children(keys.split(' ').map(cap))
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
    let radius = if height > 80.0 {
        shape::LARGE
    } else {
        shape::SMALL
    };
    let frame = rune::row()
        .size(width, height)
        .center()
        .radius(radius)
        .fill(scheme.surface_container_highest)
        .a11y_hidden();
    #[cfg(any(test, feature = "snap"))]
    if let Some(picture) = crate::scenes::picture(url) {
        return frame.pixels_fit(&picture, SurfaceFit::Fill);
    }
    let picture = state
        .bridge
        .as_ref()
        .and_then(|bridge| bridge.thumbnail(url, width.max(height), look.pixels))
        .filter(rune::Image::is_ready);
    if let Some(picture) = picture {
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
    #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
    let share = fraction.clamp(0.0, 1.0) as f32;
    let scheme = &look.scheme;
    track(look, label)
        .range_value(fraction.clamp(0.0, 1.0), 0.0, 1.0)
        .child(
            rune::el()
                .h(TRACK)
                .w_frac(share)
                .radius(TRACK * 0.5)
                .frame_motion(look.motion.default_effects)
                .fill(scheme.primary),
        )
}

/// The same for a value that changes many times a second without the view running again.
pub(crate) fn live_progress(look: &Look, label: &str, fraction: &Live<f32>) -> El {
    let scheme = &look.scheme;
    track(look, label).live_range_value(fraction).child(
        rune::el()
            .h(TRACK)
            .w_full()
            .origin(0.0, 0.5)
            .live_w_frac(fraction.smooth(look.motion.default_effects))
            .radius(TRACK * 0.5)
            .fill(scheme.primary),
    )
}

/// The same while nobody can say how far it is: parts of the bar pass by. With less motion they
/// stand still.
pub(crate) fn working(look: &Look, label: &str) -> El {
    // Two of the same after each other, so that the second is where the first was when it starts
    // again.
    let parts = [0, 1].map(|_| {
        rune::row().w_frac(0.5).h(TRACK).child(
            rune::el()
                .w_frac(0.4)
                .h(TRACK)
                .radius(TRACK * 0.5)
                .fill(look.scheme.primary),
        )
    });
    let mut parts = rune::row().w_frac(2.0).h(TRACK).children(parts);
    if !look.env.reduced_motion {
        let pass = LoopSpec::slide(2.4, [-0.5, 0.0], [0.0, 0.0]);
        parts = parts.looping(pass.easing(Easing::Linear).fps(30.0));
    }
    track(look, label).child(parts)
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

/// Something is going on, and nobody can say how long. With less motion it stands still.
pub(crate) fn spinner(look: &Look, side: f32, ink: Color) -> El {
    let ring = rune::icon(&icons::SPINNER, side).color(ink).a11y_hidden();
    if look.env.reduced_motion {
        return ring;
    }
    ring.looping(LoopSpec::rotation(0.9))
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
