//! The page a link is put in, and what is asked about it before it goes into the queue.

use rune::{Align, Color, Cx, El, GridTrack, Icon, InputCause, LiveRegion, Transition, Tx};
use rusty_glass::material3::{shape, state};
use unmuze_link::protocol::{Draft, DraftStage, Media, Msg, Problem, Record};

use super::more::see_through;
use super::names::{name, title};
use super::options::{FOOT, abreast, act, file, foot, format, further, quality_height};
use super::{RECENT, Sent, playlist};
use crate::app::{Page, State};
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{
    Button, Frame, IconButton, Kind, RING, TextField, badge, card, line, mascot, renewal, section,
    setup, skeleton, spinner, thumbnail, top_width, words,
};

/// The key of the link field.
pub(crate) const LINK: &str = "link";

/// Where links may come from, as people know the names.
const SOURCES: [(&Icon, &str); 6] = [
    (&icons::SMART_DISPLAY, "YouTube"),
    (&icons::CLOUD, "SoundCloud"),
    (&icons::MUSIC_NOTE, "TikTok"),
    (&icons::PHOTO_CAMERA, "Instagram"),
    (&icons::ALTERNATE_EMAIL, "Twitter/X"),
    (&icons::KEEP, "Pinterest"),
];

/// The height of the picture of what a link leads to, where it is large.
const COVER: f32 = 208.0;

/// The widest the page gets: a picture beside the options.
pub(super) const WIDEST: f32 = 1080.0;
/// From this width of the content on, two columns stand beside each other.
const TWO: f32 = 820.0;
/// The width of the narrower one.
pub(super) const SIDE: f32 = 376.0;
/// The width of the picture where it stands beside the words.
const SMALL: f32 = 208.0;

pub(super) fn is_wide(look: &Look) -> bool {
    look.room(WIDEST) >= TWO
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = state.look();
    let look = &*look;
    let draft = &*state.core.draft;
    match draft.stage {
        DraftStage::Empty => hero(state, look, draft),
        DraftStage::Checking => checking(state, look),
        DraftStage::Blocked => blocked(state, look, draft),
        DraftStage::Single => single(state, look, draft),
        DraftStage::Playlist => playlist::view(state, look, draft),
    }
}

fn typed(state: &mut State, tx: &mut Tx) {
    if let Some(url) = state.pages.link.typed() {
        state.pages.starting = None;
        state.send(Msg::SetUrl { url });
        let at_once = state.auto_check();
        if at_once && tx.input_cause() == Some(InputCause::Paste) {
            state.send(Msg::Inspect);
        }
    }
}

fn paste(_: &mut State, tx: &mut Tx) {
    tx.read_clipboard(|state: &mut State, content, tx| state.take_link(content.text(), tx));
}

fn clear(state: &mut State, tx: &mut Tx) {
    state.pages.put_link("");
    state.send(Msg::ClearDraft);
    tx.focus(LINK, true);
}

/// The link, over every state of the page.
pub(super) fn link(state: &State, look: &Look) -> El {
    let draft = &*state.core.draft;
    let (height, widest) = if draft.stage == DraftStage::Empty {
        (look.field() + 12.0, WIDEST)
    } else {
        // Here it is at the top of the page.
        (look.field(), top_width(state, look, WIDEST))
    };
    let fill = look.scheme.surface_container_high;
    let mut end = rune::row().items_center().gap(4.0);
    if state.pages.link.text().is_empty() {
        end = end.child(
            Button::new(look, "paste", "Paste")
                .kind(Kind::Filled)
                .icon(&icons::CONTENT_PASTE)
                .on_press(paste)
                .el(),
        );
    } else {
        end = end.child(
            IconButton::new(look, "clear", &icons::CLOSE, "Clear the link")
                .ground(fill)
                .on_press(clear)
                .el(),
        );
        end = end.children(match draft.stage {
            DraftStage::Empty => Some(
                Button::new(look, "check", "Check")
                    .kind(Kind::Filled)
                    .icon(&icons::SEARCH)
                    .ground(fill)
                    .disabled(!draft.can_inspect)
                    .on_press(|state: &mut State| state.send(Msg::Inspect))
                    .el(),
            ),
            DraftStage::Checking => Some(
                Button::new(look, "cancel", "Cancel")
                    .on_press(|state: &mut State| state.send(Msg::CancelInspect))
                    .el(),
            ),
            _ => None,
        });
    }
    TextField::new(look, LINK, &state.pages.link.edit, "Link")
        .placeholder("Paste a link here")
        .icon(&icons::LINK)
        .height(height)
        .fill(fill)
        .trailing(end)
        .el(
            |state: &mut State| &mut state.pages.link.edit,
            typed,
            |state: &mut State, _| state.send(Msg::Inspect),
        )
        .w_full()
        .max_w(widest)
}

/// Nothing is looked up yet: the field, and what happens next.
fn hero(state: &State, look: &Look, draft: &Draft) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    // In a low window the cat sits beside the words and not over them.
    let low = look.height < LOW || setup(state, look).is_some();
    let align = if low { Align::Start } else { Align::Center };
    let title = words(
        "Keep what you love",
        if look.is_wide() {
            type_scale::DISPLAY_SMALL_EMPHASIZED
        } else {
            type_scale::HEADLINE_LARGE_EMPHASIZED
        },
        scheme.on_surface,
    )
    .align(align)
    .role("heading");
    let body = words(
        "Paste a link to the sound or video you want to keep.",
        type_scale::BODY_LARGE,
        quiet,
    )
    .align(align);
    let head = if low {
        rune::row()
            .max_w(FIELD)
            .gap(20.0)
            .items_center()
            .child(mascot(look, 80.0))
            .child(
                rune::col()
                    .min_w(0.0)
                    .grow(1.0)
                    .gap(4.0)
                    .child(title)
                    .child(body),
            )
    } else {
        rune::col()
            .items_center()
            .gap(8.0)
            .child(mascot(look, 112.0).mb(12.0))
            .child(title)
            .child(body)
    };
    let focused = state.pages.link.edit.focused;
    let mut column = rune::col()
        .w_full()
        .max_w(720.0)
        .items_center()
        .child(head.w_full())
        .child(
            // It opens up a little for whoever is in it.
            rune::row()
                .w_full()
                .max_w(if focused { FIELD + 24.0 } else { FIELD })
                .mt(28.0)
                .motion(look.motion.default_spatial)
                .child(link(state, look)),
        )
        .child(hint(look, draft).max_w(FIELD));
    if draft.can_inspect
        && let Some(problem) = &draft.problem
    {
        let again = Button::new(look, "again", "Try again")
            .icon(&icons::REFRESH)
            .on_press(|state: &mut State| state.send(Msg::Inspect))
            .el();
        column = column.child(
            trouble(look, &icons::CLOUD_OFF, problem, again)
                .mt(16.0)
                .max_w(FIELD),
        );
    } else {
        let sent = state.pages.sent.as_ref();
        column = column
            .children(sent.map(|sent| went(look, sent).mt(8.0).mb(40.0).max_w(FIELD)))
            .child(sources(look))
            .child(if state.pages.recent.is_empty() {
                steps(look)
            } else {
                lately(state, look)
            });
    }
    Frame::new(state, look, "download", "")
        .centred()
        .el(rune::col().w_full().items_center().child(column))
}

/// Below this width there is no room for two things beside each other. Large text makes a small
/// window that narrow.
pub(super) const NARROW: f32 = 560.0;
/// The width of the field, and of what stands below it.
const FIELD: f32 = 680.0;
/// Below this height the hero is laid out flat.
const LOW: f32 = 680.0;

/// The newest files, to open them or to go where the others are.
fn lately(state: &State, look: &Look) -> El {
    let scheme = &look.scheme;
    let recent = &state.pages.recent;
    let all = Button::new(look, "to-library", "See all")
        .kind(Kind::Text)
        .ground(see_through(scheme.primary))
        .on_press(|state: &mut State| state.go(Page::Library))
        .el();
    let one = |record: &Record| {
        let id = record.id.clone();
        let fill = scheme.surface_container_low;
        rune::row()
            .key(format!("lately/{}", record.id))
            .min_w(0.0)
            .padding(8.0)
            .pr(12.0)
            .gap(12.0)
            .items_center()
            .radius(shape::LARGE)
            .fill(fill)
            .hover_fill(state::layer(fill, scheme.on_surface, state::HOVER))
            .press_fill(state::layer(fill, scheme.on_surface, state::PRESSED))
            .press_scale(0.98)
            .focus_ring(RING[0], RING[1], scheme.primary)
            .role("button")
            .label(format!("{} {}", record.title, record.format_label))
            .description("Opens the file")
            .focusable(true)
            .press_on_return()
            .on_press(move |state: &mut State| {
                let id = id.clone();
                state.send(Msg::OpenFile { id });
            })
            .child(thumbnail(
                state,
                look,
                &record.thumbnail,
                [64.0, 48.0],
                record.mode,
            ))
            .child(
                rune::col()
                    .min_w(0.0)
                    .grow(1.0)
                    .gap(2.0)
                    .child(name(
                        &record.title,
                        type_scale::TITLE_SMALL,
                        scheme.on_surface,
                    ))
                    .child(line(
                        &*record.format_label,
                        type_scale::BODY_SMALL,
                        scheme.on_surface_variant,
                    )),
            )
    };
    let across = if look.room(WIDEST) < NARROW {
        1
    } else {
        RECENT
    };
    rune::col()
        .key("lately")
        .w_full()
        .max_w(FIELD)
        .mt(24.0)
        .gap(4.0)
        .child(section(look, "Lately saved", all))
        .child(
            rune::row()
                .w_full()
                .gap(if across == 1 { 8.0 } else { 12.0 })
                .grid_columns(&vec![GridTrack::new(0.0, 1.0); across])
                .children(recent.iter().map(one)),
        )
}

/// One line below the field that is always there, so that nothing moves while a link is typed.
fn hint(look: &Look, draft: &Draft) -> El {
    let scheme = &look.scheme;
    let (icon, text, ink) = match &draft.problem {
        _ if draft.can_inspect => (
            Some(&icons::CHECK_CIRCLE_FILLED),
            format!("{} link", draft.platform_label),
            scheme.primary,
        ),
        Some(problem) => (
            Some(&icons::ERROR_FILLED),
            format!("{} {}", problem.message, problem.suggestion),
            scheme.error,
        ),
        None => (None, String::new(), scheme.on_surface_variant),
    };
    rune::row()
        .key("hint")
        .w_full()
        .min_h(40.0)
        .pt(10.0)
        .px(16.0)
        .gap(8.0)
        .items_start()
        .live_region(LiveRegion::Polite)
        .children(icon.map(|icon| rune::icon(icon, 18.0).mt(1.0).color(ink)))
        .child(words(text, type_scale::BODY_MEDIUM, ink).grow(1.0))
}

fn sources(look: &Look) -> El {
    let scheme = &look.scheme;
    rune::row()
        .w_full()
        .mt(8.0)
        .justify_center()
        .flex_wrap()
        .gaps(6.0, 8.0)
        .role("list")
        .label("Where links may come from")
        .children(SOURCES.map(|(icon, name)| {
            rune::row()
                .h(32.0)
                .pl(8.0)
                .pr(12.0)
                .gap(6.0)
                .items_center()
                .radius(shape::full(32.0))
                .fill(scheme.surface_container_low)
                .role("listitem")
                .child(rune::icon(icon, 18.0).color(scheme.primary))
                .child(line(
                    name,
                    type_scale::LABEL_LARGE,
                    scheme.on_surface_variant,
                ))
        }))
}

fn steps(look: &Look) -> El {
    let scheme = &look.scheme;
    let step = |icon: &'static Icon, title: &str, body: &str| {
        let sign = rune::row()
            .size(40.0, 40.0)
            .center()
            .mb(8.0)
            .radius(shape::full(40.0))
            .fill(scheme.surface_container_high)
            .child(rune::icon(icon, 20.0).color(scheme.primary));
        rune::col()
            .min_w(0.0)
            .items_center()
            .gap(4.0)
            .child(sign)
            .child(words(title, type_scale::TITLE_SMALL, scheme.on_surface).align(Align::Center))
            .child(
                words(body, type_scale::BODY_SMALL, scheme.on_surface_variant).align(Align::Center),
            )
    };
    rune::row()
        .w_full()
        .mt(32.0)
        .grid_columns(&[GridTrack::new(0.0, 1.0); 3])
        .gap(24.0)
        .child(step(
            &icons::SEARCH,
            "Unmuze looks it up",
            "One item or a whole playlist.",
        ))
        .child(step(
            &icons::TUNE,
            "You choose",
            "Audio or video, and how good.",
        ))
        .child(step(
            &icons::FOLDER,
            "It lands in your folder",
            "On this computer only.",
        ))
}

/// It is in the queue now, and the field is free again.
fn went(look: &Look, sent: &Sent) -> El {
    let scheme = &look.scheme;
    let detail = match sent.items {
        0 => "In the queue".to_owned(),
        1 => "1 item is in the queue".to_owned(),
        items => format!("{items} items are in the queue"),
    };
    let said = rune::col()
        .min_w(0.0)
        .grow(1.0)
        .child(name(
            &sent.title,
            type_scale::TITLE_MEDIUM,
            scheme.on_surface,
        ))
        .child(line(
            detail,
            type_scale::BODY_MEDIUM,
            scheme.on_surface_variant,
        ));
    let show = Button::new(look, "show-queue", "Show queue")
        .on_press(|state: &mut State| state.go(Page::Queue))
        .el();
    rune::row()
        .key("sent")
        .w_full()
        .pl(20.0)
        .pr(12.0)
        .py(12.0)
        .gap(16.0)
        .items_center()
        .radius(shape::LARGE_INCREASED)
        .fill(scheme.surface_container_low)
        .live_region(LiveRegion::Polite)
        .child(rune::icon(&icons::CHECK_CIRCLE_FILLED, 24.0).color(scheme.primary))
        .child(said)
        .child(show)
}

/// Something is wrong, in words, and what to do about it.
fn trouble(look: &Look, icon: &'static Icon, problem: &Problem, action: El) -> El {
    let scheme = &look.scheme;
    let sign = rune::row()
        .size(48.0, 48.0)
        .center()
        .radius(shape::LARGE)
        .fill(scheme.error_container)
        .child(rune::icon(icon, 24.0).color(scheme.on_error_container));
    let mut said = rune::col().min_w(0.0).grow(1.0).gap(4.0).child(words(
        &*problem.message,
        type_scale::TITLE_MEDIUM,
        scheme.on_surface,
    ));
    if !problem.suggestion.is_empty() {
        said = said.child(words(
            &*problem.suggestion,
            type_scale::BODY_MEDIUM,
            scheme.on_surface_variant,
        ));
    }
    let said = said.child(rune::row().mt(12.0).child(action));
    card(look).key("problem").role("alert").child(
        rune::row()
            .w_full()
            .gap(16.0)
            .items_start()
            .child(sign)
            .child(said),
    )
}

fn frame<'a>(state: &'a State, look: &'a Look) -> Frame<'a> {
    Frame::new(state, look, "download", "").widest(WIDEST)
}

fn blocked(state: &State, look: &Look, draft: &Draft) -> El {
    let problem = draft.problem.clone().unwrap_or_default();
    let another = Button::new(look, "another", "Try another link")
        .icon(&icons::LINK)
        .on_press(clear)
        .el();
    frame(state, look).el(rune::col()
        .w_full()
        .gap(look.between())
        .child(link(state, look))
        .child(trouble(look, &icons::BLOCK, &problem, another)))
}

/// The same shapes as the answer has, so that little moves when it comes.
fn checking(state: &State, look: &Look) -> El {
    let scheme = &look.scheme;
    let bars = rune::col()
        .min_w(0.0)
        .gap(12.0)
        .child(skeleton(look, [240.0, 20.0]))
        .child(skeleton(look, [140.0, 16.0]));
    let said = rune::row()
        .gap(12.0)
        .items_center()
        .role("status")
        .label("Looking the link up")
        .child(spinner(look, 20.0, scheme.primary))
        .child(line(
            "Looking the link up",
            type_scale::BODY_LARGE,
            scheme.on_surface_variant,
        ));
    let inset = look.inset();
    let first = if is_wide(look) {
        leaf(look)
            .child(skeleton(look, large()).radius(0.0))
            .child(bars.px(inset).child(said))
    } else {
        leaf(look).child(
            rune::row()
                .w_full()
                .gap(20.0)
                .items_center()
                .child(skeleton(look, small()).radius(0.0))
                .child(bars.pr(inset).grow(1.0).child(said)),
        )
    };
    let list = rune::col()
        .w_full()
        .gap(2.0)
        .clip_rounded(shape::LARGE)
        .children((0..QUALITIES / abreast(look, QUALITIES)).map(|_| {
            rune::el()
                .w_full()
                .h(quality_height(look))
                .radius(shape::EXTRA_SMALL)
                .fill(scheme.surface_container_high)
        }));
    let modes = rune::el()
        .w_full()
        .h(look.control())
        .radius(shape::full(look.control()))
        .fill(scheme.surface_container_high);
    let options = card(look).a11y_hidden().child(modes).child(list);
    frame(state, look).el(rune::col()
        .w_full()
        .gap(look.between())
        .child(link(state, look))
        .child(
            columns(look, first, options)
                .key("checking")
                .transition(Transition::opacity()),
        ))
}

/// As many as audio has.
const QUALITIES: usize = 6;

/// The size of the picture in the narrower column.
fn large() -> [f32; 2] {
    [SIDE, COVER]
}

/// The same where it stands beside the words.
fn small() -> [f32; 2] {
    [SMALL, SMALL * 9.0 / 16.0]
}

/// A card that a picture fills from edge to edge at its top or its start.
fn leaf(look: &Look) -> El {
    rune::col()
        .w_full()
        .pb(if is_wide(look) { look.inset() } else { 0.0 })
        .gap(look.gap())
        .clip_rounded(look.corner())
        .radius(look.corner())
        .fill(look.scheme.surface_container_low)
}

/// Two columns beside each other, or one after the other where there is no room.
fn columns(look: &Look, first: El, second: El) -> El {
    if is_wide(look) {
        rune::row()
            .w_full()
            .gap(look.between())
            .items_start()
            .child(first.w(SIDE))
            .child(second.min_w(0.0).grow(1.0))
    } else {
        rune::col()
            .w_full()
            .gap(look.between())
            .child(first)
            .child(second)
    }
}

fn single(state: &State, look: &Look, draft: &Draft) -> El {
    let options = &draft.options;
    let media = draft.media.clone().unwrap_or_default();
    let between = look.between();
    let about = about(state, look, draft, &media);
    let format = format(look, options);
    let file = file(state, look, options);
    let further = further(state, look, options);
    let stack = || rune::col().w_full().gap(between);
    let wide = is_wide(look);
    let page = if wide {
        // The first card of the shorter column takes up the difference. The extras, once open,
        // are so much higher that it would be an empty card.
        let format = if state.pages.further {
            format
        } else {
            format.grow(1.0)
        };
        columns(
            look,
            stack().child(about.grow(1.0)).child(further),
            stack().child(format).child(file),
        )
        .items_stretch()
    } else {
        stack()
            .child(about)
            .child(format)
            .child(file)
            .child(further)
    };
    let page = stack()
        .child(link(state, look))
        .child(page.key("found").transition(Transition::opacity()));
    if is_whole(state, look) {
        frame(state, look).el(page.child(act(look, draft)))
    } else {
        frame(state, look)
            .foot(FOOT, foot(state, look, draft))
            .el(page)
    }
}

/// Whether all about one link is seen at once. Then nothing goes by under the button, and it has
/// its place at the end of the page.
fn is_whole(state: &State, look: &Look) -> bool {
    let above = setup(state, look).is_some() || renewal(state, look).is_some();
    let needed = if state.pages.further {
        WHOLE + EXTRAS
    } else {
        WHOLE
    };
    is_wide(look) && look.height >= needed && !above
}

/// From this height of the window on, all about one link fits into it.
const WHOLE: f32 = 720.0;
/// What the extras need beyond that, with every one of them on.
const EXTRAS: f32 = 240.0;

/// What the link leads to: its picture, with where it is from and how long it is on it, its name
/// and who made it.
fn about(state: &State, look: &Look, draft: &Draft, media: &Media) -> El {
    let scheme = &look.scheme;
    let title = title(
        &media.title,
        type_scale::TITLE_LARGE_EMPHASIZED,
        scheme.on_surface,
        2,
    );
    let mut said = rune::col().min_w(0.0).gap(4.0).child(title);
    if !media.creator.is_empty() {
        said = said.child(name(
            &media.creator,
            type_scale::BODY_MEDIUM,
            scheme.on_surface_variant,
        ));
    }
    let wide = is_wide(look);
    let size = if wide { large() } else { small() };
    let picture = thumbnail(state, look, &media.thumbnail, size, draft.options.mode)
        .radius(0.0)
        .h_full();
    let platform = over(&draft.platform_label).pin(Some(12.0), None, None, Some(12.0));
    let duration = (!media.duration.is_empty())
        .then(|| over(&media.duration).pin(None, None, Some(12.0), Some(12.0)));
    let cover = rune::el()
        .key("cover")
        .w(size[0])
        .min_h(size[1])
        .child(picture)
        .child(platform)
        .children(duration);
    if wide {
        leaf(look)
            // It takes what a short title leaves free.
            .child(cover.grow(1.0))
            .child(said.w_full().px(look.inset()))
    } else {
        leaf(look).child(
            rune::row()
                .w_full()
                .gap(20.0)
                .items_center()
                .child(cover)
                .child(said.pr(look.inset()).grow(1.0)),
        )
    }
}

/// Words on a picture, which can have any colour: white on nearly black.
pub(super) fn over(words: &str) -> El {
    badge(words, Color::BLACK.alpha(0.72), Color::WHITE)
}
