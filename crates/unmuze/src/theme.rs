//! From the saved appearance to colours, sizes and motion.

use rune::{Color, Cx};
use rusty_glass::material3::{MotionScheme, Role, Scheme, Seed, Style, WindowClass, shape, state};
use rusty_glass::{Env, Glass};
use unmuze_link::protocol::Appearance;

use crate::widgets::EDGE;

/// The blue of the app's icon, as light as it has to be to look blue on a button.
pub(crate) const ACCENT: &str = "#1f4bff";

/// Accents to choose from, each with its name.
pub(crate) const ACCENTS: [(&str, &str); 8] = [
    (ACCENT, "Blue"),
    ("#00798c", "Lagoon"),
    ("#2e7d32", "Leaf"),
    ("#8a6d00", "Amber"),
    ("#b3431e", "Rust"),
    ("#b3264a", "Berry"),
    ("#7b3fb5", "Violet"),
    ("#5b6470", "Slate"),
];

/// Heights below which a rail with five places has no room.
const RAIL_HEIGHT: f32 = 460.0;

/// The contrast that text has to have.
const READABLE: f32 = 4.5;

/// The contrast of two colours, from 1 to 21.
fn ratio(one: Color, other: Color) -> f32 {
    let (one, other) = (one.luminance() + 0.05, other.luminance() + 0.05);
    one.max(other) / one.min(other)
}

/// What a view has to know to draw itself. Made once for every run of the view.
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub(crate) scheme: Scheme,
    pub(crate) class: WindowClass,
    pub(crate) width: f32,
    pub(crate) height: f32,
    /// Pixels of the display to a point.
    pub(crate) pixels: f32,
    /// Rows and controls are lower.
    pub(crate) compact: bool,
    pub(crate) motion: MotionScheme,
    pub(crate) env: Env,
    /// The colour of the one button on a page that matters most.
    pub(crate) main: Role,
    /// Names stand below the signs of the pages.
    pub(crate) labels: bool,
    /// The person wants the pages at the foot of the window.
    at_foot: bool,
}

impl Look {
    /// The glass of what floats over a page: a tone darker than the page, or it would be only an
    /// outline where nothing lies below it.
    pub(crate) fn glass(&self) -> Glass {
        Glass::regular(self.scheme.surface_container_high, self.scheme.on_surface)
    }

    /// The surface under what is chosen in the content, and the ink on it. A tint is enough there:
    /// the strong tone is kept for the page that is open and for the main button. The primary
    /// colour and the quiet ink can be read on it as well.
    pub(crate) fn selected(&self) -> (Color, Color) {
        let scheme = &self.scheme;
        // In the dark the primary colour is pale, and a tint of it would be grey.
        let (tint, most) = if scheme.dark {
            (scheme.primary_container, 38)
        } else {
            (scheme.primary, 16)
        };
        let on = |percent: u8| {
            let share = f32::from(percent) / 100.0;
            state::layer(scheme.surface_container_low, tint, share)
        };
        let seen = |fill: &Color| {
            [scheme.primary, scheme.on_surface_variant]
                .iter()
                .all(|ink| ratio(*fill, *ink) >= READABLE)
        };
        let fill = (8..=most).rev().map(on).find(seen);
        (fill.unwrap_or_else(|| on(8)), scheme.on_surface)
    }

    /// The same where only the surface tells what is chosen, as in a row of words, with a coloured
    /// ink. A tint would be lost among the darker greys of high contrast.
    pub(crate) fn marked(&self) -> (Color, Color) {
        if self.env.increased_contrast {
            self.open_place()
        } else {
            (self.selected().0, self.scheme.primary)
        }
    }

    /// The surface under the page that is open, and the ink that can be read best on it.
    pub(crate) fn open_place(&self) -> (Color, Color) {
        let scheme = &self.scheme;
        let fill = scheme.secondary_container;
        let (own, plain) = (scheme.on_secondary_container, scheme.on_surface);
        let ink = if ratio(fill, plain) > ratio(fill, own) {
            plain
        } else {
            own
        };
        (fill, ink)
    }

    /// Places stand at the side of the window, and not at its foot.
    pub(crate) fn has_rail(&self) -> bool {
        !self.at_foot && self.class >= WindowClass::Medium && self.height >= RAIL_HEIGHT
    }

    /// The width of the rail.
    pub(crate) fn rail(&self) -> f32 {
        if self.labels { 84.0 } else { 64.0 }
    }

    /// The height of the bar that stands for the rail at the foot.
    pub(crate) fn bar(&self) -> f32 {
        if self.labels { 64.0 } else { 56.0 }
    }

    /// Points between the left edge of the window and the content.
    pub(crate) fn left(&self) -> f32 {
        if self.has_rail() {
            EDGE + self.rail() + 24.0
        } else {
            self.margin()
        }
    }

    /// Points of width for the content of a page that gets no wider than `widest`.
    pub(crate) fn room(&self, widest: f32) -> f32 {
        (self.width - self.left() - self.margin()).clamp(0.0, widest)
    }

    /// A setting has room for its control at its end, and not only below its name.
    pub(crate) fn is_wide(&self) -> bool {
        self.room(f32::INFINITY) >= 560.0
    }

    /// Points between the content and the edge of the window.
    pub(crate) fn margin(&self) -> f32 {
        self.class.margin()
    }

    /// The height of a button or a chip that is pressed often.
    pub(crate) fn control(&self) -> f32 {
        if self.compact { 36.0 } else { 40.0 }
    }

    /// The height of a text field.
    pub(crate) fn field(&self) -> f32 {
        if self.compact { 44.0 } else { 52.0 }
    }

    /// The least height of a row with one line of text.
    pub(crate) fn row(&self) -> f32 {
        if self.compact { 48.0 } else { 60.0 }
    }

    /// Points between the parts of a card.
    pub(crate) fn gap(&self) -> f32 {
        if self.compact { 12.0 } else { 16.0 }
    }

    /// Points between a card's edge and what is in it.
    pub(crate) fn inset(&self) -> f32 {
        if self.compact { 16.0 } else { 20.0 }
    }

    /// Points between two cards.
    pub(crate) fn between(&self) -> f32 {
        if self.compact { 16.0 } else { 24.0 }
    }

    /// The corner of a card.
    #[expect(clippy::unused_self, reason = "read like the other sizes")]
    pub(crate) fn corner(&self) -> f32 {
        shape::LARGE_INCREASED
    }
}

/// What the system and the window say, before the settings have their word.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Around {
    pub(crate) dark: bool,
    pub(crate) size: (f32, f32),
    /// Pixels of the display to a point.
    pub(crate) pixels: f32,
    pub(crate) env: Env,
}

impl Around {
    pub(crate) fn of<S: 'static>(cx: &Cx<S>) -> Self {
        Self {
            dark: cx.system_dark(),
            size: cx.window_size(),
            pixels: cx.env().scale,
            env: Env {
                reduced_motion: cx.system_reduced_motion(),
                ..Env::of(cx, Color::BLACK)
            },
        }
    }
}

/// Before the window is there.
impl Default for Around {
    fn default() -> Self {
        Self {
            dark: false,
            size: crate::SIZE,
            pixels: 1.0,
            env: Env::default(),
        }
    }
}

/// How the window looks with these settings in these surroundings.
pub(crate) fn look(appearance: &Appearance, theme: &str, around: &Around) -> Look {
    let mut env = around.env;
    let contrast = contrast(&appearance.contrast, env.increased_contrast);
    let scheme = scheme(appearance, contrast, is_dark(theme, around.dark));
    env.reduced_motion = less_motion(&appearance.motion, env.reduced_motion);
    env.increased_contrast |= contrast >= 1.0;
    env.strength = strength(appearance.glass);
    env.ring = scheme.on_surface;
    let (width, height) = around.size;
    Look {
        scheme,
        class: WindowClass::of(width),
        width,
        height,
        pixels: around.pixels,
        compact: appearance.density == "compact",
        motion: MotionScheme::STANDARD,
        env,
        main: match style(&appearance.style) {
            // Here the container is the accent itself, and the primary colour a darker one.
            Style::Content => Role::PrimaryContainer,
            _ => Role::Primary,
        },
        labels: appearance.labels,
        at_foot: appearance.navigation == "bottom",
    }
}

/// The settings before the core has said what is saved. They are the core's own defaults.
pub(crate) fn appearance() -> Appearance {
    Appearance {
        accent: ACCENT.to_owned(),
        style: "content".to_owned(),
        contrast: "standard".to_owned(),
        glass: 50,
        motion: "system".to_owned(),
        density: "comfortable".to_owned(),
        scale: 100,
        start_page: "download".to_owned(),
        backdrop: "picture".to_owned(),
        navigation: "side".to_owned(),
        labels: true,
    }
}

pub(crate) fn is_dark(theme: &str, system: bool) -> bool {
    match theme {
        "light" => false,
        "dark" => true,
        _ => system,
    }
}

/// The level of contrast that Material's schemes take. The system can only raise it.
fn contrast(chosen: &str, system: bool) -> f32 {
    match chosen {
        "high" => 1.0,
        _ if system => 1.0,
        "medium" => 0.5,
        _ => 0.0,
    }
}

fn less_motion(chosen: &str, system: bool) -> bool {
    match chosen {
        "full" => false,
        "reduced" => true,
        _ => system,
    }
}

fn strength(percent: u32) -> f32 {
    f32::from(u8::try_from(percent.min(100)).unwrap_or(100)) / 100.0
}

pub(crate) fn zoom(percent: u32) -> f32 {
    f32::from(u8::try_from(percent.clamp(80, 150)).unwrap_or(100)) / 100.0
}

/// The accent stays as it was chosen unless the settings name another style.
fn style(name: &str) -> Style {
    match name {
        "tonalSpot" => Style::TonalSpot,
        "vibrant" => Style::Vibrant,
        "expressive" => Style::Expressive,
        "neutral" => Style::Neutral,
        _ => Style::Content,
    }
}

fn scheme(appearance: &Appearance, contrast: f32, dark: bool) -> Scheme {
    let seed = rune::hex(&appearance.accent)
        .or_else(|| rune::hex(ACCENT))
        .unwrap_or(Color::BLACK);
    Seed::new(seed)
        .style(style(&appearance.style))
        .contrast(contrast)
        .scheme(dark)
}

/// `#rrggbb` in lower case from what a person typed, with or without the sign, short or long.
pub(crate) fn accent(typed: &str) -> Option<String> {
    let digits = typed.trim();
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let long: String = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    Some(format!("#{}", long.to_ascii_lowercase()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_theme_that_is_not_known_follows_the_system() {
        for system in [false, true] {
            assert!(!is_dark("light", system));
            assert!(is_dark("dark", system));
            assert_eq!(is_dark("system", system), system);
            assert_eq!(is_dark("", system), system);
        }
    }

    #[test]
    fn the_system_can_only_raise_contrast() {
        for chosen in ["standard", "medium", "high", "nonsense"] {
            assert!(contrast(chosen, true) >= contrast(chosen, false));
        }
        assert!(contrast("medium", false) > contrast("standard", false));
        assert!(contrast("high", false) > contrast("medium", false));
    }

    #[test]
    fn motion_follows_the_system_until_a_person_chooses() {
        assert!(less_motion("system", true));
        assert!(!less_motion("system", false));
        assert!(!less_motion("full", true));
        assert!(less_motion("reduced", false));
    }

    #[test]
    fn numbers_from_a_file_stay_in_their_range() {
        assert!((strength(7000) - 1.0).abs() < f32::EPSILON);
        assert!((zoom(0) - 0.8).abs() < 1e-6);
        assert!((zoom(4000) - 1.5).abs() < 1e-6);
    }

    #[test]
    fn every_choice_changes_the_scheme() {
        let base = scheme(&appearance(), 0.0, false);
        let accent = Appearance {
            accent: "#b3264a".to_owned(),
            ..appearance()
        };
        assert_ne!(base.primary, scheme(&accent, 0.0, false).primary);
        for style in ["vibrant", "expressive", "neutral"] {
            let styled = Appearance {
                style: style.to_owned(),
                ..appearance()
            };
            assert_ne!(base, scheme(&styled, 0.0, false), "{style}");
        }
        assert_ne!(base, scheme(&appearance(), 1.0, false));
        assert_ne!(base, scheme(&appearance(), 0.0, true));
    }

    /// How the window looks with each accent, style, contrast and theme. Any colour can be typed
    /// as the accent, so there are some that nobody would offer.
    fn every_look() -> impl Iterator<Item = (String, Look)> {
        let typed = ["#ffff00", "#00ff00", "#ffffff", "#000000"];
        let accents = ACCENTS.map(|(hex, _)| hex).into_iter().chain(typed);
        accents.flat_map(|accent| {
            ["content", "tonalSpot", "vibrant", "expressive", "neutral"]
                .into_iter()
                .flat_map(move |style| {
                    ["standard", "medium", "high"].map(|contrast| Appearance {
                        accent: accent.to_owned(),
                        style: style.to_owned(),
                        contrast: contrast.to_owned(),
                        ..appearance()
                    })
                })
                .flat_map(|chosen| {
                    ["light", "dark"].map(|theme| {
                        let name = format!(
                            "{} {} {} {theme}",
                            chosen.accent, chosen.style, chosen.contrast
                        );
                        (name, look(&chosen, theme, &Around::default()))
                    })
                })
        })
    }

    #[test]
    fn every_text_can_be_read_with_every_setting() {
        for (name, look) in every_look() {
            let scheme = &look.scheme;
            let inks = [
                scheme.on_surface,
                scheme.on_surface_variant,
                scheme.primary,
                scheme.error,
            ];
            for ground in [
                scheme.surface,
                scheme.surface_container_low,
                scheme.surface_container,
                scheme.surface_container_high,
                scheme.surface_container_highest,
            ] {
                for ink in inks {
                    let ratio = ratio(ground, ink);
                    assert!(ratio >= READABLE, "{name}: {ink:?} on {ground:?}: {ratio}");
                }
            }
            for role in Role::ALL {
                let fill = scheme.fill(role);
                let ratio = ratio(fill.color, fill.ink);
                assert!(ratio >= READABLE, "{name}: {role:?}: {ratio}");
            }
        }
    }

    #[test]
    fn what_is_chosen_can_be_read_and_told_from_what_is_not() {
        for (name, look) in every_look() {
            let scheme = &look.scheme;
            let (fill, ink) = look.selected();
            for ink in [ink, scheme.on_surface_variant, scheme.primary] {
                let ratio = ratio(fill, ink);
                assert!(ratio >= READABLE, "{name}: {ink:?}: {ratio}");
            }
            let apart = ratio(fill, scheme.surface_container_low);
            assert!(apart > 1.08, "{name}: {apart}");
            let (fill, ink) = look.open_place();
            let ratio = ratio(fill, ink);
            // The accents to choose from leave more, for the small names of the pages.
            let offered = ACCENTS
                .iter()
                .any(|(hex, _)| name.starts_with(&format!("{hex} content")));
            let least = if offered { 5.0 } else { READABLE };
            assert!(ratio >= least, "{name}: {ratio}");
        }
    }

    #[test]
    fn high_contrast_marks_what_is_chosen_strongly() {
        for theme in ["light", "dark"] {
            let chosen = Appearance {
                contrast: "high".to_owned(),
                ..appearance()
            };
            let look = look(&chosen, theme, &Around::default());
            let (fill, ink) = look.marked();
            assert!(ratio(fill, look.scheme.surface_container_highest) >= 3.0);
            assert!(ratio(fill, ink) >= 7.0);
        }
    }

    #[test]
    fn a_damaged_accent_is_the_blue_of_the_icon() {
        let damaged = Appearance {
            accent: "blue-ish".to_owned(),
            ..appearance()
        };
        assert_eq!(
            scheme(&damaged, 0.0, false),
            scheme(&appearance(), 0.0, false)
        );
    }

    #[test]
    fn an_accent_is_read_as_people_write_it() {
        assert_eq!(accent(" #A1B2C3 ").as_deref(), Some("#a1b2c3"));
        assert_eq!(accent("a1b2c3").as_deref(), Some("#a1b2c3"));
        assert_eq!(accent("#fa0").as_deref(), Some("#ffaa00"));
        for wrong in [
            "", "#", "#12", "#12345", "#12345g", "red", "#1234567", "é12",
        ] {
            assert_eq!(accent(wrong), None, "{wrong}");
        }
        for (hex, _) in ACCENTS {
            assert_eq!(accent(hex).as_deref(), Some(hex));
        }
    }
}
