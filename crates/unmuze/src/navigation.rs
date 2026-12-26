//! The five places: at the side of the window, or in a small one on glass at its foot
//! (<https://m3.material.io/components/navigation-rail>).

use rune::{Color, El, Icon, Live, Transition};
use rusty_glass::Selection;
use rusty_glass::components::Ground;
use rusty_glass::material3::state as states;

use crate::activity::NUMBERS;
use crate::app::{Page, State};
use crate::icons;
use crate::theme::{BAR, LINE, Look, RIM, corner};
use crate::type_scale;
use crate::widgets::{EDGE, HEAD, RING, layer, line};

/// The places people come for. The ones they need now and then stand apart from them.
const FIRST: usize = 3;
/// The height of a place at the side, and the points to the next one.
const HIGH: f32 = 32.0;
const GAP: f32 = 2.0;
/// Points between the edge of a place and its sign. A sign is in the middle of the folded side,
/// and folding moves none.
const PAD: f32 = 11.0;
const SIGN: f32 = 18.0;
/// Points between the edge of the glass at the foot and the mark of the chosen place.
const AROUND: f32 = 6.0;
const COUNT: f32 = 5.0;

pub(crate) fn icon(page: Page) -> &'static Icon {
    match page {
        Page::Download => &icons::DOWNLOAD,
        Page::Queue => &icons::LIST,
        Page::Library => &icons::LIBRARY,
        Page::Settings => &icons::SETTINGS,
        Page::Help => &icons::CIRCLE_QUESTION_MARK,
    }
}

/// The key of a place, at the side and at the foot.
pub(crate) fn place_key(page: Page) -> String {
    format!("places/{}", page as usize)
}

pub(crate) fn navigation(state: &State, look: &Look) -> El {
    if look.has_rail() {
        side(state, look)
    } else {
        foot(state, look)
    }
}

/// Where a place stands in the side: `[x, y, width, height]`. The first is in line with the title
/// of the page, and the last ends a little above the end of the sheet.
fn spot(look: &Look, place: usize) -> [f32; 4] {
    let along = |places: usize| f32::from(u8::try_from(places).unwrap_or(u8::MAX)) * (HIGH + GAP);
    let y = if place < FIRST {
        BAR + (HEAD - HIGH) * 0.5 + along(place)
    } else {
        look.height - LINE - RIM + GAP - along(Page::ALL.len() - place)
    };
    [RIM, y, look.rail() - 2.0 * RIM, HIGH]
}

/// The side of the window. It has no ground of its own: it is a part of what the page lies on.
fn side(state: &State, look: &Look) -> El {
    let places = Page::ALL
        .into_iter()
        .enumerate()
        .map(|(at, page)| place(state, look, at, page));
    rune::el()
        .key("side")
        .pin(Some(0.0), Some(0.0), None, Some(0.0))
        .w(look.rail())
        .clip_x()
        .role("navigation")
        .child(
            rune::el()
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .role("radiogroup")
                .label("Pages")
                .focus_group()
                .children(places),
        )
}

/// A place at the side.
fn place(state: &State, look: &Look, at: usize, page: Page) -> El {
    let scheme = &look.scheme;
    let on = page == state.page;
    let [x, y, width, height] = spot(look, at);
    let (fill, ink) = look.open_place();
    let desk = look.desk();
    let ink = if on { ink } else { scheme.on_surface_variant };
    let place = rune::row()
        .key(place_key(page))
        .pin(Some(x), Some(y), None, None)
        .size(width, height)
        .pl(PAD)
        .pr(12.0)
        .gap(10.0)
        .items_center()
        .radius(corner::CONTROL)
        .fill(if on { fill } else { desk })
        .focus_ring(RING[0], -RING[0], scheme.primary)
        .role("radio")
        .label(spoken(state, page))
        .checked(on)
        .focus_selected(on)
        .focusable(true)
        .press_on_return()
        .on_press(move |state: &mut State| state.go(page))
        .on_hover_change(move |state: &mut State, over, tx| {
            if over {
                state.pointed = Some(page);
            } else if state.pointed == Some(page) {
                state.pointed = None;
            }
            // The name is there already.
            if state.look().labels {
                tx.live_only();
            }
        })
        .child(rune::icon(icon(page), SIGN).color(ink));
    let place = if on {
        place
    } else {
        place
            .hover_fill(layer(desk, scheme.on_surface, states::HOVER * 0.6))
            .press_fill(layer(desk, scheme.on_surface, states::PRESSED))
    };
    if !look.is_open() {
        return place;
    }
    let count = (page == Page::Queue && state.activity.count() > 0).then(|| {
        rune::text(state.activity.count().to_string())
            .font(type_scale::META)
            .font_features(NUMBERS)
            .color(scheme.on_surface_variant)
            .nowrap()
    });
    place
        .child(
            line(page.name(), type_scale::LABEL, ink)
                .key("name")
                .grow(1.0),
        )
        .children(count)
}

/// What a screen reader says of a place.
fn spoken(state: &State, page: Page) -> String {
    let name = page.name();
    match state.activity.count() {
        1 if page == Page::Queue => format!("{name}, 1 download is running"),
        many @ 2.. if page == Page::Queue => format!("{name}, {many} downloads are running"),
        _ => name.to_owned(),
    }
}

/// How long and how high a place at the foot is.
fn cell(look: &Look) -> [f32; 2] {
    let room = (look.width - 2.0 * (EDGE + AROUND)) / COUNT;
    let most = if look.labels { 88.0 } else { 64.0 };
    [room.min(most), look.bar() - 2.0 * AROUND]
}

/// The places in a line at the foot, on glass: the page goes on below them.
fn foot(state: &State, look: &Look) -> El {
    let [length, thickness] = cell(look);
    let [x, y, width, height] = stand(look);
    let mut group = state.glass.group("places");
    let piece = group
        .piece("places", look.glass())
        .size(width, height)
        .radius(height * 0.5);
    let ground = Ground::new(&look.scheme, &state.glass, look.glass(), &piece.ink());
    let chosen = Page::ALL.iter().position(|page| *page == state.page);
    let (fill, ink) = look.open_place();
    let mut marks = Selection::new(&state.glass, "places", chosen, ground.ink())
        .label("Pages")
        .thickness(thickness)
        .radius(thickness.min(length) * 0.5)
        .marker(fill, ink)
        .hover(ground.fill(states::HOVER));
    for page in Page::ALL {
        let (sign, labels) = (icon(page), look.labels);
        let make = move |ink: &Live<Color>| {
            let name = labels.then(|| {
                rune::text(page.name())
                    .font(type_scale::LABEL_MEDIUM)
                    .max_w(length - 4.0)
                    .truncate()
                    .live_text_color(ink)
            });
            rune::col()
                .items_center()
                .gap(2.0)
                .child(rune::icon(sign, 20.0).live_text_color(ink))
                .children(name)
        };
        marks = marks.cell(length, spoken(state, page), make);
    }
    let marks = marks.on_choose(|state: &mut State, place, _| {
        if let Some(page) = Page::ALL.get(place) {
            state.go(*page);
        }
    });
    let marks = if look.labels {
        marks
    } else {
        pointed(length, marks)
    };
    let places = piece
        .child(rune::row().role("navigation").child(marks))
        .el();
    rune::row()
        .pin(Some(x), Some(y), None, None)
        .size(width, height)
        .child(group.el(rune::row().child(places)))
}

/// Finds out which of the places in `marks` the pointer is on.
fn pointed(length: f32, marks: El) -> El {
    rune::row()
        .on_pointer_move_local(move |state: &mut State, at, tx| {
            let now = under(at.x, length);
            if state.pointed == now {
                tx.live_only();
            }
            state.pointed = now;
        })
        .on_hover_change(|state: &mut State, over, _| {
            if !over {
                state.pointed = None;
            }
        })
        .child(marks)
}

/// Where the glass stands over the end of the page: `[x, y, width, height]`.
fn stand(look: &Look) -> [f32; 4] {
    let [length, thickness] = cell(look);
    let (width, height) = (length * COUNT + 2.0 * AROUND, thickness + 2.0 * AROUND);
    [
        (look.width - width) * 0.5,
        look.height - LINE - EDGE - height,
        width,
        height,
    ]
}

/// Which place is `along` points from the start of the first one at the foot.
fn under(along: f32, length: f32) -> Option<Page> {
    (0_u8..)
        .zip(Page::ALL)
        .find(|(at, _)| {
            let start = f32::from(*at) * length;
            (start..start + length).contains(&along)
        })
        .map(|(_, page)| page)
}

/// The name of the place the pointer is on, where the places have only signs.
pub(crate) fn hint(state: &State, look: &Look) -> Option<El> {
    let page = state.pointed.filter(|_| !look.labels)?;
    let at = Page::ALL.iter().position(|one| *one == page)?;
    let scheme = &look.scheme;
    let chip = rune::row()
        .h(28.0)
        .px(10.0)
        .items_center()
        .radius(corner::SMALL)
        .fill(scheme.inverse_surface)
        .child(
            rune::text(page.name())
                .font(type_scale::LABEL_MEDIUM)
                .color(scheme.inverse_on_surface)
                .nowrap(),
        );
    // A box wider than any name, so that the chip can stand in its middle.
    let room = 128.0;
    let spot = if look.has_rail() {
        let [_, y, _, height] = spot(look, at);
        let middle = y + height * 0.5;
        rune::row().pin(Some(look.rail() + 4.0), Some(middle - 14.0), None, None)
    } else {
        let [x, y, ..] = stand(look);
        let middle = (f32::from(u8::try_from(at).ok()?) + 0.5) * cell(look)[0];
        rune::row()
            .pin(
                Some(x + AROUND + middle - room * 0.5),
                Some(y - 36.0),
                None,
                None,
            )
            .w(room)
            .justify_center()
    };
    Some(
        spot.key(format!("hint/{}", page.name()))
            .inert()
            .a11y_hidden()
            .transition(Transition::opacity())
            .motion(look.motion.fast_effects)
            .child(chip),
    )
}

impl State {
    /// Takes the names of the places away, or brings them back. It is the setting of that name.
    pub(crate) fn fold(&mut self) {
        self.change(|settings| settings.appearance.labels = !settings.appearance.labels);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_is_on_one_place_or_on_none() {
        let first = |along| under(along, 52.0);
        assert_eq!(first(-1.0), None);
        assert_eq!(first(0.0), Some(Page::Download));
        assert_eq!(first(52.0), Some(Page::Queue));
        assert_eq!(first(5.0 * 52.0 - 0.1), Some(Page::Help));
        assert_eq!(first(5.0 * 52.0), None);
    }
}
