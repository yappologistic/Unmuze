//! How the window looks and moves.

use rune::{Color, El, TextEdit, Tx};
use rusty_glass::components::Slider;
use rusty_glass::material3::shape;
use unmuze_link::protocol::{Settings, SettingsPart};

use super::theme_tiles::theme_tiles;
use super::{one_of, part, setting, toggle};
use crate::app::State;
use crate::icons;
use crate::theme::{self, ACCENTS, Look};
use crate::type_scale;
use crate::widgets::{IconButton, Kind, Row, TextField, foot_bar, ground, group, line};

pub(super) fn view(state: &State, look: &Look, settings: &Settings, changed: bool) -> El {
    let now = &settings.appearance;
    let style = one_of(
        look,
        "style",
        "Colours",
        &[
            ("content", "Clear"),
            ("tonalSpot", "Calm"),
            ("vibrant", "Vivid"),
            ("expressive", "Playful"),
            ("neutral", "Grey"),
        ],
        &now.style,
        |settings, style| settings.appearance.style = style,
    );
    let contrast = one_of(
        look,
        "contrast",
        "Contrast",
        &[
            ("standard", "Standard"),
            ("medium", "Medium"),
            ("high", "High"),
        ],
        &now.contrast,
        |settings, contrast| settings.appearance.contrast = contrast,
    );
    let motion = one_of(
        look,
        "motion",
        "Motion",
        &[("system", "System"), ("full", "Full"), ("reduced", "Less")],
        &now.motion,
        |settings, motion| settings.appearance.motion = motion,
    );
    let density = one_of(
        look,
        "density",
        "Spacing",
        &[("comfortable", "Comfortable"), ("compact", "Compact")],
        &now.density,
        |settings, density| settings.appearance.density = density,
    );
    let start = one_of(
        look,
        "start",
        "First page",
        &[
            ("download", "Download"),
            ("queue", "Queue"),
            ("library", "Library"),
        ],
        &now.start_page,
        |settings, page| settings.appearance.start_page = page,
    );
    let backdrop = one_of(
        look,
        "backdrop",
        "Background",
        &[
            ("picture", "Cover"),
            ("accent", "Accent"),
            ("plain", "Plain"),
        ],
        &now.backdrop,
        |settings, backdrop| settings.appearance.backdrop = backdrop,
    );
    let behind = match now.backdrop.as_str() {
        "plain" => "One even colour behind the cards",
        "accent" => "Soft light in the colours of the accent",
        _ => "Soft light from the cover of what is open",
    };
    let navigation = one_of(
        look,
        "navigation",
        "Pages",
        &[("side", "At the side"), ("bottom", "At the bottom")],
        &now.navigation,
        |settings, place| settings.appearance.navigation = place,
    );
    let names = toggle(
        state,
        look,
        [
            "labels",
            "Names of the pages",
            "Without them the signs stand alone",
        ],
        now.labels,
        |settings, on| settings.appearance.labels = on,
    );
    let theme = Row::new(look, "setting/theme", "Theme")
        .below(theme_tiles(look, now, &settings.theme))
        .el();
    let looks = group([
        theme,
        accent(state, look, &now.accent),
        setting(look, "style", "Colours", "How much of the accent", style),
        setting(look, "backdrop", "Background", behind, backdrop),
        glass(state, look, now.glass),
        setting(look, "contrast", "Contrast", "", contrast),
    ]);
    let places = group([
        setting(look, "navigation", "Pages", "", navigation),
        names,
        setting(look, "start", "First page", "", start),
        setting(look, "density", "Spacing", "", density),
        setting(look, "scale", "Size", "", scale(look, now.scale)),
        setting(look, "motion", "Motion", "", motion),
    ]);
    let reset = changed.then_some(SettingsPart::Appearance);
    part(look, 0, reset, [looks, places])
}

/// The colour everything is made from: some to choose from, and a field for any other.
fn accent(state: &State, look: &Look, now: &str) -> El {
    let scheme = &look.scheme;
    let swatches = ACCENTS.iter().map(|(hex, name)| {
        let on = *hex == now;
        let color = rune::hex(hex).unwrap_or(Color::BLACK);
        let dot = rune::row()
            .size(32.0, 32.0)
            .center()
            .radius(16.0)
            .fill(color)
            .children(on.then(|| rune::icon(&icons::CHECK, 20.0).color(Color::WHITE)));
        let ring = scheme.primary.alpha(if on { 1.0 } else { 0.0 });
        rune::row()
            .key(format!("accent/{hex}"))
            .size(40.0, 40.0)
            .center()
            .radius(20.0)
            .border(2.0, ring)
            .role("radio")
            .label(*name)
            .help(*name)
            .checked(on)
            .focus_selected(on)
            .focusable(true)
            .press_on_return()
            .press_scale(0.92)
            .on_press(move |state: &mut State| {
                state.settings.accent = TextEdit::new(*hex);
                state.settings.accent_wrong = false;
                state.change(|settings| (*hex).clone_into(&mut settings.appearance.accent));
            })
            .child(dot)
    });
    let swatches = rune::row()
        .key("accents")
        .gap(4.0)
        .flex_wrap()
        .role("radiogroup")
        .label("Accent")
        .focus_group()
        .children(swatches);
    let field = TextField::new(
        look,
        "accent",
        &state.settings.accent,
        "Accent as a hex colour",
    )
    .placeholder("#1f4bff")
    .height(look.control())
    .invalid(state.settings.accent_wrong)
    .el(
        |state: &mut State| &mut state.settings.accent,
        type_accent,
        |_, _| {},
    )
    .w(132.0);
    let detail = if state.settings.accent_wrong {
        "Write a colour as six digits, such as #1f4bff."
    } else {
        "Every colour in the window comes from this one"
    };
    Row::new(look, "setting/accent", "Accent")
        .detail(detail)
        .trail(field)
        .below(swatches)
        .el()
}

fn type_accent(state: &mut State, _: &mut Tx) {
    let typed = theme::accent(&state.settings.accent.text);
    state.settings.accent_wrong = typed.is_none() && !state.settings.accent.text.is_empty();
    if let Some(accent) = typed {
        state.change(|settings| settings.appearance.accent = accent);
    }
}

/// How much glass, and a piece of it to see what that means.
fn glass(state: &State, look: &Look, now: u32) -> El {
    let strength = f32::from(u8::try_from(now.min(100)).unwrap_or(50));
    let slider = Slider::new("glass", "Glass", strength)
        .range(0.0, 100.0)
        .step(5.0)
        .width(220.0)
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
        .on(&ground(state, look));
    let detail = match now {
        0..=10 => "Solid",
        11..=35 => "Frosted",
        36..=65 => "Clear, as it was designed",
        _ => "As clear as it can be read",
    };
    let below = rune::col().w_full().gap(12.0);
    let row = Row::new(look, "setting/glass", "Glass").detail(detail);
    if look.is_wide() {
        row.trail(slider)
            .below(below.child(preview(state, look)))
            .el()
    } else {
        row.below(below.child(slider).child(preview(state, look)))
            .el()
    }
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
        light([0.15, 0.1], 190.0, scheme.secondary_container),
        light([0.48, 1.0], 150.0, scheme.tertiary_container),
        light([0.62, 0.2], 90.0, scheme.inverse_primary),
        light([0.95, 0.7], 170.0, scheme.secondary_container),
    ];
    let bar = foot_bar(state, look, "preview", [220.0, 52.0], |ground| {
        rune::row()
            .w_full()
            .h_full()
            .center()
            .gap(8.0)
            .child(rune::icon(&icons::DOWNLOAD, 20.0).live_text_color(ground.ink()))
            .child(
                rune::text("Glass over a picture")
                    .font(type_scale::LABEL_LARGE)
                    .live_text_color(ground.ink()),
            )
    });
    rune::row()
        .w_full()
        .h(112.0)
        .center()
        .clip_rounded(shape::MEDIUM)
        .a11y_hidden()
        .children(wall)
        .child(bar)
}

/// The size of everything, in steps. A slider would run away from under the pointer.
fn scale(look: &Look, now: u32) -> El {
    let step = |key, icon, label, to: u32| {
        IconButton::new(look, key, icon, label)
            .kind(Kind::Tonal)
            .disabled(!(80..=150).contains(&to))
            .on_press(move |state: &mut State, tx: &mut Tx| state.step_scale(to, tx))
            .el()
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
            type_scale::LABEL_LARGE,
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
            &icons::REMOVE,
            "Smaller",
            now.saturating_sub(10),
        ))
        .child(words)
        .child(step("scale/more", &icons::ADD, "Larger", now + 10))
}
