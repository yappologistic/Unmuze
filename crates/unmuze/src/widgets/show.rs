//! What is only looked at.

use std::sync::{Arc, LazyLock};

use rune::{Color, El, Icon, ImageCache, Live, LoopSpec, Pixels, SurfaceFit};
use rusty_glass::material3::shape;
use unmuze_link::protocol::Mode;

use super::words;
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;

/// The cat of the app's icon in a rounded square.
pub(crate) fn mascot(look: &Look, side: f32) -> El {
    /// Decoded once, because it is drawn again and again.
    static CAT: LazyLock<Option<Pixels>> = LazyLock::new(|| {
        let icon = include_bytes!("../../assets/icon.png").as_slice();
        let image = ImageCache::new(Arc::new(|| ())).load(icon);
        image.wait().ok().map(|_| image.pixels().clone())
    });
    let frame = rune::el()
        .size(side, side)
        .radius(side * 0.28)
        .fill(look.scheme.surface_container_highest)
        .a11y_hidden();
    match &*CAT {
        Some(cat) => frame.pixels_fit(cat, SurfaceFit::Fill),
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

/// What a page shows with nothing in it: why, and what to do.
pub(crate) fn empty(
    look: &Look,
    icon: &'static Icon,
    title: &str,
    body: &str,
    action: impl Into<Option<El>>,
) -> El {
    let scheme = &look.scheme;
    rune::col()
        .w_full()
        .items_center()
        .justify_center()
        .gap(8.0)
        .px(24.0)
        .py(48.0)
        .child(
            rune::row()
                .size(80.0, 80.0)
                .center()
                .radius(shape::EXTRA_LARGE)
                .mb(12.0)
                .fill(scheme.primary_container)
                .child(rune::icon(icon, 36.0).color(scheme.on_primary_container)),
        )
        .child(
            words(title, type_scale::TITLE_LARGE, scheme.on_surface)
                .align(rune::Align::Center)
                .max_w(420.0)
                .role("heading"),
        )
        .child(
            words(body, type_scale::BODY_MEDIUM, scheme.on_surface_variant)
                .align(rune::Align::Center)
                .max_w(420.0),
        )
        .children(action.into().map(|action| action.mt(16.0)))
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
        Mode::Audio => &icons::MUSIC_NOTE_FILLED,
        Mode::Video => &icons::MOVIE_FILLED,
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

fn track(look: &Look, label: &str) -> El {
    rune::el()
        .w_full()
        .h(TRACK)
        .clip_rounded(TRACK * 0.5)
        .fill(look.scheme.secondary_container)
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
