//! How the window looks and moves.

use rune::{Color, El, Live, TextEdit, Tx};
use rusty_glass::Glass;
use rusty_glass::components::{Ground, Slider};
use unmuze_link::protocol::Settings;

use super::theme_tiles::theme_tiles;
use super::{one_of, setting, toggle};
use crate::app::State;
use crate::icons;
use crate::theme::{self, ACCENTS, Look, corner};
use crate::type_scale;
use crate::widgets::{Button, Kind, Row, TextField, line, part, radio, radios};

pub(super) fn view(state: &State, look: &Look, settings: &Settings) -> Vec<El> {
    let now = &settings.appearance;
    let theme = Row::new(look, "setting/theme", "Theme")
        .below(theme_tiles(look, now, &settings.theme))
        .el();
    vec![
        part(
            look,
            "Colour",
            [
                theme,
                accent(state, look, &now.accent),
                one_of(
                    look,
                    ["style", "Colours", coloured(&now.style)],
                    &[
                        ("content", "Clear"),
                        ("tonalSpot", "Calm"),
                        ("vibrant", "Vivid"),
                        ("expressive", "Playful"),
                        ("neutral", "Grey"),
                    ],
                    &now.style,
                    |settings, style| settings.appearance.style = style,
                ),
                one_of(
                    look,
                    ["contrast", "Contrast", ""],
                    &[
                        ("standard", "Standard"),
                        ("medium", "Medium"),
                        ("high", "High"),
                    ],
                    &now.contrast,
                    |settings, contrast| settings.appearance.contrast = contrast,
                ),
            ],
        ),
        part(
            look,
            "Light and glass",
            [
                one_of(
                    look,
                    ["backdrop", "Background", behind(&now.backdrop)],
                    &[
                        ("picture", "Cover"),
                        ("accent", "Accent"),
                        ("plain", "Plain"),
                    ],
                    &now.backdrop,
                    |settings, backdrop| settings.appearance.backdrop = backdrop,
                ),
                glass(state, look, now.glass),
            ],
        ),
        part(
            look,
            "Window",
            [
                one_of(
                    look,
                    ["start", "First page", ""],
                    &[
                        ("download", "Download"),
                        ("queue", "Queue"),
                        ("library", "Library"),
                    ],
                    &now.start_page,
                    |settings, page| settings.appearance.start_page = page,
                ),
                one_of(
                    look,
                    ["navigation", "Pages", ""],
                    &[("side", "At the side"), ("bottom", "At the bottom")],
                    &now.navigation,
                    |settings, place| settings.appearance.navigation = place,
                ),
                toggle(
                    look,
                    [
                        "labels",
                        "Names of the pages",
                        "Beside or below their signs",
                    ],
                    now.labels,
                    |settings, on| settings.appearance.labels = on,
                ),
                one_of(
                    look,
                    ["density", "Spacing", ""],
                    &[("comfortable", "Comfortable"), ("compact", "Compact")],
                    &now.density,
                    |settings, density| settings.appearance.density = density,
                ),
                setting(look, "scale", "Size", "", scale(look, now.scale)),
                one_of(
                    look,
                    ["motion", "Motion", ""],
                    &[("system", "System"), ("full", "Full"), ("reduced", "Less")],
                    &now.motion,
                    |settings, motion| settings.appearance.motion = motion,
                ),
            ],
        ),
    ]
}

/// What a style does with the accent.
fn coloured(style: &str) -> &'static str {
    match style {
        "vibrant" => "The accent over the whole window",
        "expressive" => "Several colours over the whole window",
        "tonalSpot" => "Greys, and a softer accent",
        "neutral" => "Greys, and no accent",
        _ => "Greys, and the accent on small things",
    }
}

/// What lies behind the pages.
fn behind(backdrop: &str) -> &'static str {
    match backdrop {
        "plain" => "One even colour",
        "accent" => "Faint light in the accent",
        _ => "Faint light from the open cover",
    }
}

/// The colour everything is made from: some to choose from, and a field for any other.
fn accent(state: &State, look: &Look, now: &str) -> El {
    let scheme = &look.scheme;
    let swatches = ACCENTS.iter().map(|(hex, name)| {
        let on = *hex == now;
        let color = rune::hex(hex).unwrap_or(Color::BLACK);
        let dot = rune::row()
            .size(20.0, 20.0)
            .center()
            .radius(10.0)
            .fill(color)
            .children(on.then(|| rune::icon(&icons::CHECK, 14.0).color(Color::WHITE)));
        let ring = scheme.primary.alpha(if on { 1.0 } else { 0.0 });
        radio(rune::row(), name, on)
            .key(format!("accent/{hex}"))
            .size(28.0, 28.0)
            .center()
            .radius(14.0)
            .border(2.0, ring)
            .help(*name)
            .press_scale(0.92)
            .on_press(move |state: &mut State| {
                state.settings.accent = TextEdit::new(*hex);
                state.settings.accent_wrong = false;
                state.change(|settings| (*hex).clone_into(&mut settings.appearance.accent));
            })
            .child(dot)
    });
    let swatches = radios(rune::row(), "Accent")
        .key("accents")
        .gap(2.0)
        .children(swatches);
    let field = TextField::new(
        look,
        "accent",
        &state.settings.accent,
        "Accent as a hex colour",
    )
    .placeholder("#2f7fc8")
    .invalid(state.settings.accent_wrong)
    .el(
        |state: &mut State| &mut state.settings.accent,
        type_accent,
        |_, _| {},
    )
    .w(108.0);
    let detail = if state.settings.accent_wrong {
        "Write a colour as six digits, such as #2f7fc8."
    } else {
        "What is on, progress and focus"
    };
    let both = rune::row()
        .gap(12.0)
        .items_center()
        .child(swatches)
        .child(field);
    setting(look, "accent", "Accent", detail, both)
}

fn type_accent(state: &mut State, _: &mut Tx) {
    let typed = theme::accent(&state.settings.accent.text);
    state.settings.accent_wrong = typed.is_none() && !state.settings.accent.text.is_empty();
    if let Some(accent) = typed {
        state.change(|settings| settings.appearance.accent = accent);
    }
}

/// The width of the slider for the glass and of the piece below it.
const PIECE: f32 = 220.0;

/// How much glass, and a piece of it to see what that means.
fn glass(state: &State, look: &Look, now: u32) -> El {
    let strength = f32::from(u8::try_from(now.min(100)).unwrap_or(50));
    // The framework moves a colour toward the ink until it can be seen through glass. This lies on
    // the sheet, where the accent can be seen as it is.
    let scheme = &look.scheme;
    let sheet = Glass::regular(look.sheet(), scheme.primary);
    let ground = Ground::new(scheme, &state.glass, sheet, &Live::new(scheme.primary));
    let slider = Slider::new("glass", "Glass", strength)
        .range(0.0, 100.0)
        .step(5.0)
        .width(PIECE)
        .spoken(format!("{now} percent"))
        .on_change(|state: &mut State, value, done| {
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "from 0 to 100"
            )]
            let glass = value.round() as u32;
            state.try_out(|settings| settings.appearance.glass = glass, done);
        })
        .on(&ground);
    let detail = match now {
        0..=10 => "Solid",
        11..=35 => "Frosted",
        36..=65 => "Clear",
        _ => "As clear as it can be read",
    };
    let both = rune::col()
        .gap(8.0)
        .child(slider)
        .child(preview(state, look));
    setting(look, "glass", "Glass", detail, both)
}

/// Something like a picture in the colours of the scheme, with a bar of glass over it.
fn preview(state: &State, look: &Look) -> El {
    let scheme = &look.scheme;
    let layer = || rune::el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    // Lights of one colour each that fade out over the ones below.
    let light = |at: [f32; 2], radius: f32, color: Color| {
        layer().radial_gradient(at, radius, [(0.0, color), (1.0, color.alpha(0.0))])
    };
    let wall = [
        layer().linear_gradient(
            2.0,
            [
                (0.0, scheme.primary),
                (0.55, scheme.primary_container),
                (1.0, scheme.tertiary),
            ],
        ),
        light([0.1, 0.1], 70.0, scheme.secondary_container),
        light([0.6, 1.0], 60.0, scheme.tertiary_container),
        light([0.95, 0.4], 60.0, scheme.secondary_container),
    ];
    let mut group = state.glass.group("preview");
    let glass = look.glass();
    let piece = group.piece("preview", glass).size(132.0, 32.0).radius(16.0);
    let ground = Ground::new(scheme, &state.glass, glass, &piece.ink());
    let words = rune::text("Glass")
        .font(type_scale::SECOND)
        .live_text_color(ground.ink());
    let words = rune::row().w_full().h_full().center().child(words);
    let piece = piece.child(words).el();
    let bar = group.el(rune::row().child(piece));
    rune::row()
        .w(PIECE)
        .h(56.0)
        .center()
        .clip_rounded(corner::CONTROL)
        .a11y_hidden()
        .children(wall)
        .child(bar)
}

/// The size of everything, in steps. A slider would run away from under the pointer.
fn scale(look: &Look, now: u32) -> El {
    let step = |key, icon, label, to: u32| {
        Button::sign(look, key, icon, label)
            .kind(Kind::Tonal)
            .disabled(!(80..=150).contains(&to))
            .on_press(move |state: &mut State, tx: &mut Tx| state.step_scale(to, tx))
    };
    let left = |state: &mut State, inside: bool, tx: &mut Tx| {
        if inside || !state.settle_scale() {
            tx.live_only();
        }
    };
    let words = rune::row()
        .w(64.0)
        .justify_center()
        .child(line(
            format!("{now} %"),
            type_scale::LABEL,
            look.scheme.on_surface,
        ))
        .role("status");
    rune::row()
        .key("scale")
        .items_center()
        .on_hover_change(left)
        .on_focus_within_change(left)
        .child(step(
            "scale/less",
            &icons::MINUS,
            "Smaller",
            now.saturating_sub(10),
        ))
        .child(words)
        .child(step("scale/more", &icons::PLUS, "Larger", now + 10))
}
