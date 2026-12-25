//! What lies behind the cards, so that the glass above has something to bend: large soft lights
//! in the colours of the accent, or of the cover of what is open.
//!
//! It is drawn once and stands still. The lights keep to tones close to the page's own, whatever
//! the cover looks like, because words stand on them.

use std::cell::RefCell;

use rune::{Color, El, Transition};
use rusty_glass::material3::{Hct, TonalPalette};
use unmuze_link::protocol::{Download, Queue, Status};

use crate::activity::is_active;
use crate::app::{Page, State};
use crate::theme::Look;

/// The tones of the lights on a light page and on a dark one, and how colourful they may be.
type Tones = [(f64, f64); 2];
const FULL: Tones = [(91.0, 22.0), (17.0, 26.0)];
/// For pages without a cover: only enough for the glass to have something behind it.
const FAINT: Tones = [(96.5, 9.0), (9.5, 16.0)];
/// Pixels that are looked at along each side of a cover.
const SAMPLES: usize = 24;

/// The colours of the last cover, so that a run of the view does not read its pixels again.
#[derive(Debug, Default)]
pub(crate) struct Cover(RefCell<Option<(String, [TonalPalette; 3])>>);

impl Cover {
    /// The three colours of the picture at `url`, or `None` while it is not there.
    fn colours(&self, state: &State, url: &str) -> Option<[TonalPalette; 3]> {
        if let Some((last, colours)) = &*self.0.borrow()
            && last == url
        {
            return Some(*colours);
        }
        let colours = pixels(state, url)?.with_rgba(|wide, _, rgba| colours(wide, rgba))??;
        self.0.replace(Some((url.to_owned(), colours)));
        Some(colours)
    }
}

fn pixels(state: &State, url: &str) -> Option<rune::Pixels> {
    #[cfg(any(test, feature = "snap"))]
    if let Some(picture) = crate::scenes::picture(url) {
        return Some(picture);
    }
    let image = state.bridge.as_ref()?.thumbnail(url, 64.0, 1.0)?;
    image.is_ready().then(|| image.pixels().clone())
}

/// The average of the left, the middle and the right of a picture. Colourful pixels count more:
/// the average of all is grey.
fn colours(wide: u32, rgba: &[u8]) -> Option<[TonalPalette; 3]> {
    let wide = usize::try_from(wide).ok().filter(|wide| *wide > 0)?;
    let rows = rgba.chunks_exact(wide * 4);
    let step = |length: usize| (length / SAMPLES).max(1);
    let mut sums = [[0.0_f32; 4]; 3];
    for row in rows.clone().step_by(step(rows.len())) {
        for (x, pixel) in row
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .step_by(step(wide))
        {
            let [r, g, b, _] = pixel.map(|part| f32::from(part) / 255.0);
            let weight = 0.02 + r.max(g).max(b) - r.min(g).min(b);
            if let Some(sum) = sums.get_mut(x * 3 / wide) {
                for (sum, part) in sum.iter_mut().zip([r, g, b, 1.0]) {
                    *sum += part * weight;
                }
            }
        }
    }
    let byte = |part: f32| {
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 0 to 255"
        )]
        let byte = (part * 255.0).round().clamp(0.0, 255.0) as u8;
        byte
    };
    let paint = |[r, g, b, all]: [f32; 4]| {
        (all > 0.0).then(|| {
            let color = Color::srgb_u8(byte(r / all), byte(g / all), byte(b / all));
            TonalPalette::of(color)
        })
    };
    let [left, middle, right] = sums.map(paint);
    Some([left.or(middle)?, middle?, right.or(middle)?])
}

/// The address of the cover that belongs to the page.
fn cover(state: &State) -> Option<&str> {
    let url = match state.page {
        Page::Download => &state.core.draft.media.as_ref()?.thumbnail,
        Page::Queue => &running(&state.core.queue)?.thumbnail,
        Page::Library | Page::Settings | Page::Help => return None,
    };
    (!url.is_empty()).then_some(url)
}

fn running(queue: &Queue) -> Option<&Download> {
    queue
        .items
        .iter()
        .find(|item| item.status != Status::Waiting && is_active(item.status))
}

/// What a light becomes on this page.
fn tone(look: &Look, [light, dark]: Tones, palette: TonalPalette) -> Color {
    let (tone, most) = if look.scheme.dark { dark } else { light };
    Hct {
        hue: palette.hue,
        chroma: palette.chroma.min(most),
        tone,
    }
    .color()
}

fn accent(look: &Look) -> [TonalPalette; 3] {
    let scheme = &look.scheme;
    [
        scheme.primary,
        scheme.secondary_container,
        scheme.tertiary_container,
    ]
    .map(TonalPalette::of)
}

/// The layer below the page, or nothing: for a plain one, and where contrast counts more.
pub(crate) fn backdrop(state: &State, look: &Look) -> Option<El> {
    if look.env.increased_contrast {
        return None;
    }
    let (key, tones, colours) = match state.appearance().backdrop.as_str() {
        "plain" => return None,
        "accent" => ("accent", FULL, accent(look)),
        _ => cover(state)
            .and_then(|url| Some((url, FULL, state.cover.colours(state, url)?)))
            .unwrap_or_else(|| ("rest", FAINT, accent(look))),
    };
    let [left, middle, right] = colours.map(|palette| tone(look, tones, palette));
    let reach = look.width.max(look.height);
    let layer = || rune::el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    let light = |at: [f32; 2], radius: f32, color: Color| {
        layer().radial_gradient(
            at,
            radius * reach,
            [
                (0.0, color),
                (0.45, color.alpha(0.55)),
                (0.75, color.alpha(0.16)),
                (1.0, color.alpha(0.0)),
            ],
        )
    };
    Some(
        layer()
            .key(format!("backdrop/{key}"))
            .inert()
            .a11y_hidden()
            .transition(Transition::opacity())
            .motion(look.motion.slow_effects)
            .child(light([0.04, 0.0], 0.62, left))
            .child(light([1.0, 0.22], 0.58, right))
            .child(light([0.45, 1.05], 0.6, middle)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ACCENTS, Around, appearance, look};

    fn picture(paint: impl Fn(usize) -> [u8; 3]) -> Vec<u8> {
        (0..60 * 40)
            .flat_map(|at| {
                let [r, g, b] = paint(at % 60);
                [r, g, b, 255]
            })
            .collect()
    }

    #[test]
    fn each_part_of_a_cover_gives_its_own_colour() {
        let parts = [[200, 20, 20], [20, 160, 40], [30, 40, 210]];
        let flag = picture(|x| parts[x / 20]);
        let hues = colours(60, &flag).unwrap().map(|palette| palette.hue);
        let real = parts.map(|[r, g, b]| TonalPalette::of(Color::srgb_u8(r, g, b)).hue);
        for (hue, real) in hues.into_iter().zip(real) {
            assert!((hue - real).abs() < 2.0, "{hue} {real}");
        }
    }

    #[test]
    fn a_little_colour_is_seen_among_much_grey() {
        let poster = picture(|x| if x % 6 == 0 { [220, 30, 60] } else { [120; 3] });
        let parts = colours(60, &poster).unwrap();
        assert!(parts.iter().all(|part| part.chroma > 25.0), "{parts:?}");
    }

    #[test]
    fn a_picture_without_pixels_gives_nothing() {
        assert!(colours(0, &[]).is_none());
        assert!(colours(60, &[0; 12]).is_none());
    }

    /// Words of a page stand on the lights, and the most colourful cover must not hide them.
    #[test]
    fn words_can_be_read_on_every_light() {
        let light = |color: Color| color.luminance() + 0.05;
        for theme in ["light", "dark"] {
            for (hex, name) in ACCENTS {
                let chosen = unmuze_link::protocol::Appearance {
                    accent: hex.to_owned(),
                    ..appearance()
                };
                let look = look(&chosen, theme, &Around::default());
                for hue in (0_u32..360).step_by(30) {
                    let vivid = TonalPalette {
                        hue: f64::from(hue),
                        chroma: 110.0,
                    };
                    let grounds = [FULL, FAINT].map(|tones| light(tone(&look, tones, vivid)));
                    let inks = [
                        look.scheme.on_surface,
                        look.scheme.on_surface_variant,
                        look.scheme.primary,
                    ];
                    for (ground, ink) in inks.iter().flat_map(|ink| grounds.map(|it| (it, *ink))) {
                        let ratio = ground.max(light(ink)) / ground.min(light(ink));
                        assert!(ratio >= 4.5, "{name} {theme} on {hue}: {ratio}");
                    }
                }
            }
        }
    }
}
