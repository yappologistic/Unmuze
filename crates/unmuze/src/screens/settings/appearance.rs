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
use crate::widgets::{Button, Kind, Row, TextField, beside, line, over_all, part, radio, radios};

const STYLES: [[&str; 3]; 5] = [
    ["content", "Clear", "Greys, and the accent on small things"],
    ["tonalSpot", "Calm", "Greys, and a softer accent"],
    ["vibrant", "Vivid", "The accent over the whole window"],
    [
        "expressive",
        "Playful",
        "Several colours over the whole window",
    ],
    ["neutral", "Grey", "Greys, and no accent"],
];

const CONTRASTS: [[&str; 3]; 3] = [
    ["standard", "Standard", ""],
    ["medium", "Medium", ""],
    ["high", "High", ""],
];

const BACKDROPS: [[&str; 3]; 3] = [
    ["picture", "Cover", "Faint light from the open cover"],
    ["accent", "Accent", "Faint light in the accent"],
    ["plain", "Plain", "One even colour"],
];

const PAGES: [[&str; 3]; 3] = [
    ["download", "Download", ""],
    ["queue", "Queue", ""],
    ["library", "Library", ""],
];

const PLACES: [[&str; 3]; 2] = [["side", "At the side", ""], ["bottom", "At the bottom", ""]];

const SPACINGS: [[&str; 3]; 2] = [
    ["comfortable", "Comfortable", ""],
    ["compact", "Compact", ""],
];

const MOTIONS: [[&str; 3]; 3] = [
    ["system", "System", ""],
    ["full", "Full", ""],
    ["reduced", "Less", ""],
];

pub(super) fn view(state: &State, look: &Look, now: &mut Settings) -> Vec<El> {
    let mut theme = Row::new(look, "setting/theme", ["Theme", ""]);
    theme.below = Some(theme_tiles(look, &now.appearance, &now.theme));
    let look_of = &mut now.appearance;
    let mut one_of = |words, values, value| one_of(look, look_of, words, values, value);
    let style = one_of(["style", "Colours"], &STYLES, |all| &mut all.style);
    let contrast = one_of(["contrast", "Contrast"], &CONTRASTS, |all| {
        &mut all.contrast
    });
    let backdrop = one_of(["backdrop", "Background"], &BACKDROPS, |all| {
        &mut all.backdrop
    });
    let start = one_of(["start", "First page"], &PAGES, |all| &mut all.start_page);
    let places = one_of(["navigation", "Pages"], &PLACES, |all| &mut all.navigation);
    let density = one_of(["density", "Spacing"], &SPACINGS, |all| &mut all.density);
    let motion = one_of(["motion", "Motion"], &MOTIONS, |all| &mut all.motion);
    let words = [
        "labels",
        "Names of the pages",
        "Beside or below their signs",
    ];
    let labels = toggle(look, now, words, |all| &mut all.appearance.labels);
    let accent = accent(state, look, &now.appearance.accent);
    let glass = glass(state, look, now.appearance.glass);
    let scale = scale(look, now.appearance.scale);
    let scale = setting(look, ["scale", "Size", ""], scale);
    let window = [start, places, labels, density, scale, motion];
    vec![
        part(look, "Colour", [theme.el(), accent, style, contrast]),
        part(look, "Light and glass", [backdrop, glass]),
        part(look, "Window", window),
    ]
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
    let edit = &state.settings.accent;
    let mut field = TextField::new(look, "accent", edit, ["Accent as a hex colour", "#2f7fc8"]);
    field.invalid = state.settings.accent_wrong;
    let detail = if field.invalid {
        "Write a colour as six digits, such as #2f7fc8."
    } else {
        "What is on, progress and focus"
    };
    let field = field.el(|state| &mut state.settings.accent, type_accent, |_, _| {});
    let both = beside(12.0).child(swatches).child(field.w(108.0));
    setting(look, ["accent", "Accent", detail], both)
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
    let both = rune::col().gap(8.0).child(slider);
    let both = both.child(preview(state, look));
    setting(look, ["glass", "Glass", detail], both)
}

/// Something like a picture in the colours of the scheme, with a bar of glass over it.
fn preview(state: &State, look: &Look) -> El {
    let scheme = &look.scheme;
    let layer = || over_all(rune::el());
    // Lights of one colour each that fade out over the ones below.
    let light = |at: [f32; 2], radius: f32, color: Color| {
        layer().radial_gradient(at, radius, [(0.0, color), (1.0, color.alpha(0.0))])
    };
    let stops = [
        (0.0, scheme.primary),
        (0.55, scheme.primary_container),
        (1.0, scheme.tertiary),
    ];
    let wall = [
        layer().linear_gradient(2.0, stops),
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
    let words = line(
        format!("{now} %"),
        type_scale::LABEL,
        look.scheme.on_surface,
    );
    let words = rune::row().w(64.0).justify_center().child(words);
    let less = step(
        "scale/less",
        &icons::MINUS,
        "Smaller",
        now.saturating_sub(10),
    );
    let more = step("scale/more", &icons::PLUS, "Larger", now + 10);
    rune::row()
        .key("scale")
        .items_center()
        .on_hover_change(left)
        .on_focus_within_change(left)
        .child(less)
        .child(words.role("status"))
        .child(more)
}
