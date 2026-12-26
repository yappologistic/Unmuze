//! From the saved appearance to colours, sizes and motion.

use std::cell::RefCell;

use rune::{Color, Cx};
use rusty_glass::material3::{Hct, MotionScheme, Scheme, Seed, Style, state};
use rusty_glass::{Env, Glass};
use unmuze_link::protocol::Appearance;

/// The accent of a new installation. It is only for small things: what is on, how far something is,
/// what the keyboard is at.
pub(crate) const ACCENT: &str = "#2f7fc8";

/// Accents to choose from, each with its name.
pub(crate) const ACCENTS: [(&str, &str); 8] = [
    (ACCENT, "Azure"),
    ("#00798c", "Lagoon"),
    ("#2e7d32", "Leaf"),
    ("#8a6d00", "Amber"),
    ("#b3431e", "Rust"),
    ("#b3264a", "Berry"),
    ("#7b3fb5", "Violet"),
    ("#5b6470", "Slate"),
];

/// The least window that has room for the places at its side.
const ROOM: [f32; 2] = [680.0, 420.0];
/// The width of the side with the names of the places, and without them.
const SIDE: [f32; 2] = [200.0, 56.0];

/// The bar at the top of the window, and the line at its foot.
pub(crate) const BAR: f32 = 44.0;
pub(crate) const LINE: f32 = 28.0;
/// Points between the sheet and the edge of the window.
pub(crate) const RIM: f32 = 8.0;
/// Points between the edge of the sheet and what is written on it.
pub(crate) const MARGIN: f32 = 24.0;

/// Corners. One in another is smaller by the points between them.
pub(crate) mod corner {
    /// Key caps, covers in a row.
    pub(crate) const SMALL: f32 = 6.0;
    /// Buttons, fields, rows.
    pub(crate) const CONTROL: f32 = 8.0;
    /// Menus, large pictures.
    pub(crate) const MENU: f32 = 12.0;
    /// The sheet, dialogs.
    pub(crate) const SHEET: f32 = 14.0;
}

/// The tones of the desk and of the sheet on it, light and dark. Material's own steps between two
/// surfaces are made for cards and too small to tell the two apart without a line.
const DESK: [f64; 2] = [95.9, 2.7];
const SHEET: [f64; 2] = [100.0, 6.8];
/// What floats: menus, dialogs, the palette.
const RAISED: [f64; 2] = [100.0, 12.0];
/// The tones of an accent that can be read on every surface, light and dark.
const ACCENTED: [f64; 2] = [44.0, 66.0];

/// The contrast that text has to have.
#[cfg(test)]
const READABLE: f32 = 4.5;

/// The contrast of two colours, from 1 to 21.
pub(crate) fn ratio(one: Color, other: Color) -> f32 {
    let (one, other) = (one.luminance() + 0.05, other.luminance() + 0.05);
    one.max(other) / one.min(other)
}

/// What a view has to know to draw itself. Made once for every run of the view.
#[derive(Clone, Debug)]
pub(crate) struct Look {
    pub(crate) scheme: Scheme,
    ground: Ground,
    pub(crate) width: f32,
    pub(crate) height: f32,
    /// Pixels of the display to a point.
    pub(crate) pixels: f32,
    /// Rows and controls are lower.
    pub(crate) compact: bool,
    pub(crate) motion: MotionScheme,
    pub(crate) env: Env,
    /// The colour of the one button on a page that matters most.
    pub(crate) main: (Color, Color),
    /// Names stand at the signs of the pages.
    pub(crate) labels: bool,
    /// The person wants the pages at the foot of the window.
    at_foot: bool,
}

/// What a window is made of, from the bottom up.
#[derive(Clone, Copy, Debug)]
struct Ground {
    desk: Color,
    sheet: Color,
    raised: Color,
}

impl Ground {
    fn of(scheme: &Scheme) -> Self {
        let surface = Hct::of(scheme.surface);
        let at = |[light, dark]: [f64; 2]| {
            let tone = if scheme.dark { dark } else { light };
            Hct { tone, ..surface }.color()
        };
        Self {
            desk: at(DESK),
            sheet: at(SHEET),
            raised: at(RAISED),
        }
    }
}

impl Look {
    /// The glass of what floats over a page: a tone darker than the page, or it would be only an
    /// outline where nothing lies below it.
    pub(crate) fn glass(&self) -> Glass {
        Glass::regular(self.scheme.surface_container_high, self.scheme.on_surface)
    }

    /// The surface under what is chosen in the content, and the ink on it: a step from the sheet.
    /// Everything that is written on the sheet can be read on it.
    pub(crate) fn selected(&self) -> (Color, Color) {
        let scheme = &self.scheme;
        let share = if scheme.dark { 0.09 } else { 0.07 };
        let fill = state::layer(self.sheet(), scheme.on_surface, share);
        (fill, scheme.on_surface)
    }

    /// The same where only the surface tells what is chosen, as in a row of words.
    pub(crate) fn marked(&self) -> (Color, Color) {
        if self.env.increased_contrast {
            self.open_place()
        } else {
            self.selected()
        }
    }

    /// What everything lies on: the bar at the top, the side and the line at the foot.
    pub(crate) fn desk(&self) -> Color {
        self.ground.desk
    }

    /// What a page is written on.
    pub(crate) fn sheet(&self) -> Color {
        self.ground.sheet
    }

    /// What floats over the page and is written on: menus, dialogs, the palette.
    pub(crate) fn raised(&self) -> Color {
        self.ground.raised
    }

    /// The line between two regions of the sheet.
    pub(crate) fn hairline(&self) -> Color {
        let scheme = &self.scheme;
        if self.env.increased_contrast {
            scheme.outline
        } else {
            scheme.outline_variant.alpha(0.6)
        }
    }

    /// The sheet with the page: `[x, y, width, height]` in the window.
    pub(crate) fn page(&self) -> [f32; 4] {
        let left = if self.has_rail() { self.rail() } else { RIM };
        [
            left,
            BAR,
            (self.width - left - RIM).max(0.0),
            (self.height - BAR - LINE).max(0.0),
        ]
    }

    /// How far the middle of the page is from the middle of the window.
    pub(crate) fn aside(&self) -> f32 {
        let [x, _, width, _] = self.page();
        x + width * 0.5 - self.width * 0.5
    }

    /// The surface under the place that is open, and the ink on it: a neutral step from the desk.
    /// Where contrast counts more that is not enough, and it is a strong tone.
    pub(crate) fn open_place(&self) -> (Color, Color) {
        let scheme = &self.scheme;
        if !self.env.increased_contrast {
            let share = if scheme.dark { 0.12 } else { 0.08 };
            let fill = state::layer(self.desk(), scheme.on_surface, share);
            return (fill, scheme.on_surface);
        }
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
        let [width, height] = ROOM;
        !self.at_foot && self.width >= width && self.height >= height
    }

    /// The names of the places stand beside their signs.
    pub(crate) fn is_open(&self) -> bool {
        self.has_rail() && self.labels
    }

    /// The width of the side with the places, or nothing where they stand at the foot.
    pub(crate) fn rail(&self) -> f32 {
        let [open, folded] = SIDE;
        match (self.has_rail(), self.labels) {
            (false, _) => 0.0,
            (true, true) => open,
            (true, false) => folded,
        }
    }

    /// The height of the glass that stands for the side at the foot.
    pub(crate) fn bar(&self) -> f32 {
        if self.labels { 60.0 } else { 52.0 }
    }

    /// Points of width for the content of a page that gets no wider than `widest`.
    pub(crate) fn room(&self, widest: f32) -> f32 {
        let [_, _, width, _] = self.page();
        (width - 2.0 * MARGIN).clamp(0.0, widest)
    }

    /// The height of a button, a field in a row and a chip.
    pub(crate) fn control(&self) -> f32 {
        if self.compact { 28.0 } else { 32.0 }
    }

    /// The height of the main button and of a text field that stands alone.
    pub(crate) fn field(&self) -> f32 {
        if self.compact { 32.0 } else { 36.0 }
    }

    /// The least height of a row with two lines of text.
    pub(crate) fn row(&self) -> f32 {
        if self.compact { 44.0 } else { 52.0 }
    }

    /// The same with one line.
    pub(crate) fn row_line(&self) -> f32 {
        if self.compact { 30.0 } else { 36.0 }
    }

    /// Points between things that belong together.
    pub(crate) fn gap(&self) -> f32 {
        if self.compact { 8.0 } else { 12.0 }
    }

    /// Points between two parts of a page.
    pub(crate) fn between(&self) -> f32 {
        if self.compact { 16.0 } else { 24.0 }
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
    let dark = is_on(theme, ["light", "dark"], around.dark);
    let wish = Wish::new(appearance, contrast, dark);
    let (scheme, ground) = wish.colours();
    env.reduced_motion = is_on(&appearance.motion, ["full", "reduced"], env.reduced_motion);
    env.increased_contrast |= contrast >= 1.0;
    env.strength = share(appearance.glass, 0, 100);
    env.ring = scheme.on_surface;
    // The one button that matters is the strongest contrast on the page, and needs no colour for
    // it. Who chose more colour gets it there.
    let main = if is_calm(wish.style) {
        (scheme.on_surface, scheme.surface)
    } else {
        (scheme.primary, scheme.on_primary)
    };
    let (width, height) = around.size;
    Look {
        scheme,
        ground,
        width,
        height,
        pixels: around.pixels,
        compact: appearance.density == "compact",
        motion: MotionScheme::STANDARD,
        env,
        main,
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
        glass: 25,
        motion: "system".to_owned(),
        density: "comfortable".to_owned(),
        scale: 100,
        start_page: "download".to_owned(),
        backdrop: "plain".to_owned(),
        navigation: "side".to_owned(),
        labels: true,
    }
}

/// Whether it is `on`: as the person chose it, or as the system has it.
fn is_on(chosen: &str, [off, on]: [&str; 2], system: bool) -> bool {
    chosen == on || (chosen != off && system)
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

/// `percent` as a share of one, kept within `least` and `most`.
pub(crate) fn share(percent: u32, least: u8, most: u8) -> f32 {
    f32::from(u8::try_from(percent).map_or(most, |own| own.clamp(least, most))) / 100.0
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

/// The window is grey, and the accent only on small things.
fn is_calm(style: Style) -> bool {
    !matches!(style, Style::Vibrant | Style::Expressive)
}

/// All that the colours of a window are made from.
#[derive(Clone, Copy, PartialEq)]
struct Wish {
    accent: Color,
    style: Style,
    contrast: f32,
    dark: bool,
}

/// The colours of the window, and the light and the dark ones that the settings show, with one to
/// spare.
const KEPT: usize = 4;

thread_local! {
    /// The colours that were worked out last, the newest first.
    static LAST: RefCell<Vec<(Wish, (Scheme, Ground))>> = const { RefCell::new(Vec::new()) };
}

impl Wish {
    fn new(appearance: &Appearance, contrast: f32, dark: bool) -> Self {
        let accent = rune::hex(&appearance.accent).or_else(|| rune::hex(ACCENT));
        Self {
            accent: accent.unwrap_or(Color::BLACK),
            style: style(&appearance.style),
            contrast,
            dark,
        }
    }

    /// Its colours. Working them out takes a millisecond and the view runs for every key.
    fn colours(self) -> (Scheme, Ground) {
        LAST.with_borrow_mut(|last| {
            if let Some((_, made)) = last.iter().find(|(wish, _)| *wish == self) {
                return *made;
            }
            let scheme = self.scheme();
            let made = (scheme, Ground::of(&scheme));
            last.truncate(KEPT - 1);
            last.insert(0, (self, made));
            made
        })
    }

    fn scheme(self) -> Scheme {
        let scheme = Seed::new(self.accent)
            .style(self.style)
            .contrast(self.contrast)
            .scheme(self.dark);
        if !is_calm(self.style) {
            return scheme;
        }
        if self.contrast > 0.0 {
            return grey(scheme);
        }
        let most = match self.style {
            Style::Content => f64::INFINITY,
            Style::TonalSpot => 24.0,
            _ => 0.0,
        };
        quiet(&scheme, self.accent, most)
    }
}

/// `scheme` with greys that are grey. Material tints every surface with the seed, which over a
/// whole window is a colour of its own beside the accent.
fn grey(mut scheme: Scheme) -> Scheme {
    for color in [
        &mut scheme.surface,
        &mut scheme.surface_dim,
        &mut scheme.surface_bright,
        &mut scheme.surface_container_lowest,
        &mut scheme.surface_container_low,
        &mut scheme.surface_container,
        &mut scheme.surface_container_high,
        &mut scheme.surface_container_highest,
        &mut scheme.on_surface,
        &mut scheme.on_surface_variant,
        &mut scheme.outline,
        &mut scheme.outline_variant,
        &mut scheme.inverse_surface,
        &mut scheme.inverse_on_surface,
        &mut scheme.secondary,
        &mut scheme.on_secondary,
        &mut scheme.secondary_container,
        &mut scheme.on_secondary_container,
    ] {
        *color = toned(0.0, 0.0, Hct::of(*color).tone);
    }
    scheme
}

fn toned(hue: f64, chroma: f64, tone: f64) -> Color {
    Hct { hue, chroma, tone }.color()
}

/// The greys of a window with even steps, and the hue of `seed` with no more than `most` of its
/// colour. Material's own steps are fewer and closer, for a page that is all cards.
fn quiet(scheme: &Scheme, seed: Color, most: f64) -> Scheme {
    let grey = |light: u32, dark: u32| {
        let one = if scheme.dark { dark } else { light };
        Color::srgb(one * 0x0001_0101)
    };
    let seed = Hct::of(seed);
    let chroma = seed.chroma.min(most);
    // White, black and greys have a hue too, which nobody chose.
    let plain = chroma < 4.0;
    let accent = |light: f64, dark: f64, share: f64| {
        let tone = if scheme.dark { dark } else { light };
        toned(seed.hue, chroma * share, tone)
    };
    let ink = grey(0x17, 0xec);
    let field = grey(0xeb, 0x29);
    let primary = if plain {
        ink
    } else {
        accent(ACCENTED[0], ACCENTED[1], 1.0)
    };
    let on_primary = if scheme.dark {
        grey(0, 0x0a)
    } else {
        Color::WHITE
    };
    Scheme {
        surface: grey(0xff, 0x15),
        surface_dim: grey(0xf3, 0x0a),
        surface_bright: grey(0xff, 0x2c),
        surface_container_lowest: grey(0xff, 0x11),
        surface_container_low: grey(0xf8, 0x1a),
        surface_container: grey(0xf4, 0x1d),
        surface_container_high: grey(0xf0, 0x22),
        surface_container_highest: field,
        on_surface: ink,
        on_surface_variant: grey(0x5c, 0xa3),
        outline: grey(0x8a, 0x6f),
        outline_variant: grey(0xdc, 0x2e),
        inverse_surface: grey(0x26, 0xec),
        inverse_on_surface: grey(0xf3, 0x17),
        inverse_primary: if plain {
            grey(0xff, 0x17)
        } else {
            accent(ACCENTED[1], ACCENTED[0], 1.0)
        },
        primary,
        on_primary,
        primary_container: accent(92.0, 24.0, 0.4),
        on_primary_container: accent(28.0, 88.0, 0.8),
        secondary: grey(0x5c, 0xa3),
        on_secondary: grey(0xff, 0x0a),
        secondary_container: field,
        on_secondary_container: ink,
        ..*scheme
    }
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
    use rusty_glass::material3::Role;

    use super::*;

    fn scheme(appearance: &Appearance, contrast: f32, dark: bool) -> Scheme {
        Wish::new(appearance, contrast, dark).scheme()
    }

    #[test]
    fn a_theme_that_is_not_known_follows_the_system() {
        for system in [false, true] {
            let around = Around {
                dark: system,
                ..Around::default()
            };
            for (theme, dark) in [
                ("light", false),
                ("dark", true),
                ("system", system),
                ("", system),
            ] {
                let look = look(&appearance(), theme, &around);
                assert_eq!(look.scheme.dark, dark, "{theme}");
            }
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
        for system in [false, true] {
            let mut around = Around::default();
            around.env.reduced_motion = system;
            for (motion, less) in [("system", system), ("full", false), ("reduced", true)] {
                let mut chosen = appearance();
                motion.clone_into(&mut chosen.motion);
                let look = look(&chosen, "system", &around);
                assert_eq!(look.env.reduced_motion, less, "{motion}");
            }
        }
    }

    #[test]
    fn numbers_from_a_file_stay_in_their_range() {
        assert!((share(7000, 0, 100) - 1.0).abs() < f32::EPSILON);
        assert!((share(0, 80, 150) - 0.8).abs() < 1e-6);
        assert!((share(4000, 80, 150) - 1.5).abs() < 1e-6);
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

    /// The colours that are kept are those of the wish, whatever was asked for before it.
    #[test]
    fn colours_that_are_kept_are_the_right_ones() {
        let mut wishes = Vec::new();
        for accent in ["#2f7fc8", "#b3264a"] {
            for style in ["content", "tonalSpot", "vibrant"] {
                let chosen = Appearance {
                    accent: accent.to_owned(),
                    style: style.to_owned(),
                    ..appearance()
                };
                for (contrast, dark) in [(0.0, false), (0.0, true), (0.5, true), (1.0, true)] {
                    let wish = Wish::new(&chosen, contrast, dark);
                    wishes.push((wish, wish.scheme()));
                }
            }
        }
        // Steps of every length go round them all, so each is asked for soon and late.
        let mut at = 0;
        for step in 0..wishes.len() * 40 {
            at = (at + step % 7) % wishes.len();
            let (wish, fresh) = wishes[at];
            assert!(wish.colours().0 == fresh, "{at} after {step}");
            let (first, kept) = LAST.with_borrow(|last| (last[0].0, last.len()));
            assert!(kept <= KEPT);
            // What is kept already is not worked out again, and so not put in front again.
            wish.colours();
            assert!(LAST.with_borrow(|last| last[0].0 == first && last.len() == kept));
        }
    }

    /// How the window looks with each accent, style, contrast and theme. Any colour can be typed
    /// as the accent, so there are some that nobody would offer, and some from all over.
    fn every_look() -> impl Iterator<Item = (String, Look)> {
        let typed = ["#ffff00", "#00ff00", "#ffffff", "#000000"];
        let accents = ACCENTS.map(|(hex, _)| hex).into_iter().chain(typed);
        let scattered = (1..=8_u32).map(|at| format!("#{:06x}", at * 0x9e_3779 % 0x100_0000));
        let accents = accents.map(str::to_owned).chain(scattered);
        accents.flat_map(|accent| {
            ["content", "tonalSpot", "vibrant", "expressive", "neutral"]
                .into_iter()
                .flat_map(move |style| {
                    ["standard", "medium", "high"].map(|contrast| Appearance {
                        accent: accent.clone(),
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
                look.desk(),
                look.sheet(),
                look.raised(),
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
            let main = ratio(look.main.0, look.main.1);
            assert!(main >= READABLE, "{name}: the main button: {main}");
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
            let apart = ratio(fill, look.sheet());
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
    fn a_damaged_accent_is_that_of_a_new_installation() {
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
    fn a_new_window_has_no_colour_but_the_accent() {
        let grey = |c: Color| (c.r - c.g).abs() < 0.002 && (c.g - c.b).abs() < 0.002;
        for theme in ["light", "dark"] {
            let look = look(&appearance(), theme, &Around::default());
            for (name, color) in look.scheme.roles() {
                let coloured = ["primary", "tertiary", "error", "fixed"]
                    .iter()
                    .any(|role| name.contains(role));
                assert!(coloured || grey(color), "{theme}: {name}");
            }
            for color in [look.desk(), look.sheet(), look.raised(), look.main.0] {
                assert!(grey(color), "{theme}: {color:?}");
            }
        }
    }

    /// White, black and greys have a hue too, which nobody chose.
    #[test]
    fn an_accent_without_colour_gives_none_to_the_window() {
        let grey = |c: Color| (c.r - c.g).abs() < 0.002 && (c.g - c.b).abs() < 0.002;
        for accent in ["#ffffff", "#000000", "#808080", "#7f8081"] {
            for dark in [false, true] {
                let typed = Appearance {
                    accent: accent.to_owned(),
                    ..appearance()
                };
                assert!(grey(scheme(&typed, 0.0, dark).primary), "{accent} {dark}");
            }
        }
    }

    #[test]
    fn a_calm_accent_has_less_colour_and_keeps_some() {
        for (accent, _) in ACCENTS {
            for dark in [false, true] {
                let chroma = |style: &str| {
                    let chosen = Appearance {
                        accent: accent.to_owned(),
                        style: style.to_owned(),
                        ..appearance()
                    };
                    Hct::of(scheme(&chosen, 0.0, dark).primary).chroma
                };
                let (calm, clear) = (chroma("tonalSpot"), chroma("content"));
                assert!(
                    calm <= 27.0 && calm <= clear + 0.5,
                    "{accent}: {calm} of {clear}"
                );
                assert!(calm > 8.0 || clear < 12.0, "{accent}: {calm} of {clear}");
            }
        }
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
