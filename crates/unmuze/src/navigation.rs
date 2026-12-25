//! The five places as one piece of glass, at the side or at the foot
//! (<https://m3.material.io/components/navigation-rail>).

use rune::{El, Icon, Transition};
use rusty_glass::Selection;
use rusty_glass::components::Ground;
use rusty_glass::material3::{Role, shape, state as states};

use crate::app::{Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::EDGE;

/// Points along the rail that a place takes, with its name and without.
const PLACE: f32 = 64.0;
const SMALL: f32 = 52.0;
/// Points between the edge of the glass and the mark of the chosen place.
const AROUND: f32 = 7.0;
const COUNT: f32 = 5.0;

fn icon(page: Page) -> [&'static Icon; 2] {
    match page {
        Page::Download => [&icons::DOWNLOAD, &icons::DOWNLOAD_FILLED],
        Page::Queue => [
            &icons::FORMAT_LIST_BULLETED,
            &icons::FORMAT_LIST_BULLETED_FILLED,
        ],
        Page::Library => [&icons::VIDEO_LIBRARY, &icons::VIDEO_LIBRARY_FILLED],
        Page::Settings => [&icons::SETTINGS, &icons::SETTINGS_FILLED],
        Page::Help => [&icons::HELP, &icons::HELP_FILLED],
    }
}

/// How long and how thick a place is, along the glass and across it.
fn place(look: &Look) -> [f32; 2] {
    if look.has_rail() {
        let length = if look.labels { PLACE } else { SMALL };
        [length, look.rail() - 2.0 * AROUND]
    } else {
        let room = (look.width - 2.0 * (EDGE + AROUND)) / COUNT;
        let most = if look.labels { 88.0 } else { 64.0 };
        [room.min(most), look.bar() - 2.0 * AROUND]
    }
}

/// Where the glass stands in the window, and how large it is: `[x, y, width, height]`.
fn stand(look: &Look) -> [f32; 4] {
    let [length, thickness] = place(look);
    let (along, across) = (length * COUNT + 2.0 * AROUND, thickness + 2.0 * AROUND);
    if look.has_rail() {
        [EDGE, (look.height - along) * 0.5, across, along]
    } else {
        [
            (look.width - along) * 0.5,
            look.height - EDGE - across,
            along,
            across,
        ]
    }
}

/// The middle of the round end of a badge, from the upper left corner of its sign. The sign is cut
/// out around it, so that the two stay apart on every ground.
const BADGE: [f32; 2] = [24.0, 1.0];

pub(crate) fn navigation(state: &State, look: &Look) -> El {
    let rail = look.has_rail();
    let [length, thickness] = place(look);
    let [x, y, width, height] = stand(look);
    // The rail's places are nearly square. Round ones would leave no room for their names.
    let corner = if rail && look.labels {
        22.0
    } else {
        thickness.min(length) * 0.5
    };
    let mut group = state.glass.group("places");
    let piece = group
        .piece("places", look.glass())
        .size(width, height)
        .radius(corner + AROUND);
    let ground = Ground::new(&look.scheme, &state.glass, look.glass(), &piece.ink());
    let (fill, ink) = ground.chosen(Role::SecondaryContainer);
    let selected = Page::ALL.iter().position(|page| *page == state.page);
    let mut marks = Selection::new(&state.glass, "places", selected, ground.ink())
        .label("Pages")
        .thickness(thickness)
        .radius(corner)
        .marker(fill, ink)
        .hover(ground.fill(states::HOVER));
    if rail {
        marks = marks.vertical();
    }
    let room = if rail { thickness } else { length } - 4.0;
    let labels = look.labels;
    let count = look.scheme.fill(look.main);
    for page in Page::ALL {
        let [line, filled] = icon(page);
        let sign = if page == state.page { filled } else { line };
        let active = if page == Page::Queue {
            state.activity.count()
        } else {
            0
        };
        let name = match active {
            0 => page.name().to_owned(),
            1 => format!("{}, 1 download is running", page.name()),
            many => format!("{}, {many} downloads are running", page.name()),
        };
        marks = marks.cell(length, name, move |ink| {
            let badge = (active > 0).then(|| {
                rune::row()
                    .pin(Some(BADGE[0] - 8.0), Some(BADGE[1] - 8.0), None, None)
                    .h(16.0)
                    .min_w(16.0)
                    .px(4.0)
                    .center()
                    .radius(8.0)
                    .fill(count.color)
                    .child(
                        rune::text(active.min(99).to_string())
                            .font(type_scale::LABEL_SMALL)
                            .color(count.ink)
                            .nowrap(),
                    )
            });
            let mut sign = rune::icon(sign, 24.0).live_text_color(ink);
            if active > 0 {
                sign = sign.cutout_circle(BADGE, 10.0, 10.5);
            }
            let sign = rune::el().size(24.0, 24.0).child(sign).children(badge);
            let name = labels.then(|| {
                rune::text(page.name())
                    .font(type_scale::LABEL_MEDIUM)
                    .max_w(room)
                    .truncate()
                    .live_text_color(ink)
            });
            rune::col()
                .items_center()
                .gap(3.0)
                .child(sign)
                .children(name)
        });
    }
    let marks = marks.on_choose(|state: &mut State, place, _| {
        if let Some(page) = Page::ALL.get(place) {
            state.go(*page);
        }
    });
    let places = piece
        .child(rune::row().role("navigation").child(marks))
        .el();
    let whole = rune::row()
        .pin(Some(x), Some(y), None, None)
        .size(width, height)
        .child(group.el(rune::row().child(places)));
    if labels {
        return whole;
    }
    whole
        .on_pointer_move_local(move |state: &mut State, at, tx| {
            let along = if rail { at.y } else { at.x };
            let now = under(along - AROUND, length);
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
}

/// The place `along` points from the first one's start.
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
    let [length, _] = place(look);
    let [x, y, width, _] = stand(look);
    let middle = AROUND + (f32::from(u8::try_from(at).ok()?) + 0.5) * length;
    let chip = rune::row()
        .h(28.0)
        .px(10.0)
        .items_center()
        .radius(shape::SMALL)
        .fill(look.scheme.inverse_surface)
        .child(
            rune::text(page.name())
                .font(type_scale::LABEL_MEDIUM)
                .color(look.scheme.inverse_on_surface)
                .nowrap(),
        );
    // A box as wide as the longest name, so that the chip can stand in its middle.
    let room = 96.0;
    let spot = if look.has_rail() {
        rune::row().pin(Some(x + width + 8.0), Some(y + middle - 14.0), None, None)
    } else {
        rune::row()
            .pin(Some(x + middle - room * 0.5), Some(y - 36.0), None, None)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_is_on_one_place_or_on_none() {
        assert_eq!(under(-1.0, 52.0), None);
        assert_eq!(under(0.0, 52.0), Some(Page::Download));
        assert_eq!(under(52.0, 52.0), Some(Page::Queue));
        assert_eq!(under(5.0 * 52.0 - 0.1, 52.0), Some(Page::Help));
        assert_eq!(under(5.0 * 52.0, 52.0), None);
    }
}
