//! The page a link is put in, and what is asked about it before it goes into the queue.

use rune::{Color, Cx, El, InputCause, LiveRegion, TextStyle, Transition, Tx};
use unmuze_link::protocol::{Draft, DraftStage, Media, Msg, Problem, Record};

use super::names::{name, title};
use super::options::{
    LABEL, NUMBERS, folder, foot, format, further, name as file_name, pressed, waiting,
};
use super::{Sent, playlist};
use crate::app::{Page, State};
use crate::icons;
use crate::theme::{Look, corner};
use crate::type_scale;
use crate::widgets::{
    Button, Frame, IconButton, Kind, TextField, badge, hairline, line, mascot, renewal, section,
    setup, skeleton, thumbnail, words,
};

/// The key of the link field.
pub(crate) const LINK: &str = "link";

/// Where links may come from, as people know the names.
const SOURCES: &str = "Works with YouTube, SoundCloud, TikTok, Instagram, Twitter/X and Pinterest";

/// The widest the page gets.
pub(super) const WIDEST: f32 = 1360.0;
/// From this width of the content on, what a link leads to stands beside the choices.
const TWO: f32 = 600.0;
/// Points between the two.
pub(super) const APART: f32 = 40.0;
/// Points between the edge of a button without a fill and its words, which stand at the edge of the
/// page.
const TEXT_PAD: f32 = 10.0;
/// The widest the page with nothing but the field gets.
const ALONE: f32 = 640.0;

pub(super) fn is_wide(look: &Look) -> bool {
    look.room(WIDEST) >= TWO
}

/// The width of the narrower of two regions.
pub(super) fn narrower(look: &Look) -> f32 {
    (look.room(WIDEST) * 0.36).clamp(216.0, 400.0).round()
}

pub(crate) fn view(state: &State, _: &mut Cx<State>) -> El {
    let look = state.look();
    let look = &*look;
    let draft = &*state.core.draft;
    match draft.stage {
        // A link that cannot be read is said to be so where it was typed.
        DraftStage::Empty | DraftStage::Blocked => start(state, look, draft),
        DraftStage::Checking => checking(state, look),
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
fn link(state: &State, look: &Look) -> El {
    let draft = &*state.core.draft;
    let alone = matches!(draft.stage, DraftStage::Empty | DraftStage::Blocked);
    let fill = look.scheme.surface_container_highest;
    // One filled button at a time: without the tools nothing else helps.
    let main = if setup(state, look).is_some() {
        Kind::Tonal
    } else {
        Kind::Filled
    };
    let mut end = rune::row().items_center().gap(4.0);
    if state.pages.link.text().is_empty() {
        end = end.child(
            Button::new(look, "paste", "Paste")
                .kind(main)
                .icon(&icons::CLIPBOARD_PASTE)
                .on_press(paste)
                .el(),
        );
    } else {
        end = end.child(
            IconButton::new(look, "clear", &icons::X, "Clear the link")
                .ground(fill)
                .on_press(clear)
                .el(),
        );
        end = end.children(match draft.stage {
            DraftStage::Empty => Some(
                Button::new(look, "check", "Check")
                    .kind(main)
                    .ground(fill)
                    .disabled(!draft.can_inspect)
                    .on_press(|state: &mut State| state.send(Msg::Inspect))
                    .el(),
            ),
            DraftStage::Checking => Some(
                Button::new(look, "cancel", "Cancel")
                    .kind(Kind::Text)
                    .ground(fill)
                    .on_press(|state: &mut State| state.send(Msg::CancelInspect))
                    .el(),
            ),
            _ => None,
        });
    }
    let field = TextField::new(look, LINK, &state.pages.link.edit, "Link")
        .placeholder("https://")
        .icon(&icons::LINK)
        .height(if alone { 48.0 } else { look.field() })
        .fill(fill)
        .trailing(end);
    field
        .el(
            |state: &mut State| &mut state.pages.link.edit,
            typed,
            |state: &mut State, _| state.send(Msg::Inspect),
        )
        .w_full()
}

/// Nothing is looked up yet: the field, and what was saved last.
fn start(state: &State, look: &Look, draft: &Draft) -> El {
    let scheme = &look.scheme;
    let tools = setup(state, look);
    let head = rune::row()
        .w_full()
        .gap(12.0)
        .mb(16.0)
        .items_center()
        .child(mascot(look, 32.0))
        .child(
            words(
                "Paste a link to save it",
                type_scale::TITLE,
                scheme.on_surface,
            )
            .grow(1.0)
            .role("heading"),
        );
    let missing = tools.is_some();
    let column = rune::col()
        .w_full()
        .max_w(ALONE)
        .children(tools.map(|tools| tools.mb(40.0)))
        .child(head)
        .child(link(state, look))
        .child(match &draft.problem {
            // Only what was asked for and went wrong. While a link is typed one line is enough.
            Some(problem) if draft.can_inspect || draft.stage == DraftStage::Blocked => {
                trouble(look, draft, problem)
            }
            _ => said(state, look, draft),
        })
        .children((!missing && !state.pages.recent.is_empty()).then(|| lately(state, look)))
        .children(renewal(state, look).map(|renewal| renewal.mt(24.0)));
    // The field keeps its place whatever is said below it.
    let above = if missing {
        16.0
    } else {
        (look.height * 0.16).max(16.0)
    };
    Frame::new(state, look, "download", "")
        .widest(WIDEST)
        .el(rune::col().w_full().items_center().pt(above).child(column))
}

/// The line below the field. It is always there, so that nothing moves while a link is typed.
fn said(state: &State, look: &Look, draft: &Draft) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let line_below = rune::row()
        .key("said")
        .w_full()
        .min_h(48.0)
        .py(8.0)
        .gap(8.0)
        .items_center()
        .live_region(LiveRegion::Polite);
    if let Some(sent) = &state.pages.sent {
        return went(look, line_below, sent);
    }
    let (icon, text, ink, sign) = match &draft.problem {
        _ if draft.can_inspect => (
            Some(&icons::CHECK),
            format!("{} link", draft.platform_label),
            quiet,
            quiet,
        ),
        Some(problem) => (
            Some(&icons::CIRCLE_ALERT),
            format!("{} {}", problem.message, problem.suggestion),
            scheme.on_surface,
            scheme.error,
        ),
        None => (None, SOURCES.to_owned(), quiet, quiet),
    };
    line_below
        .children(icon.map(|icon| rune::icon(icon, 18.0).color(sign)))
        .child(words(text, type_scale::TEXT, ink).grow(1.0))
}

/// It is in the queue now, and the field is free again.
fn went(look: &Look, row: El, sent: &Sent) -> El {
    let scheme = &look.scheme;
    let detail = match sent.items {
        0 => "In the queue".to_owned(),
        1 => "1 item is in the queue".to_owned(),
        items => format!("{items} items are in the queue"),
    };
    let show = Button::new(look, "show-queue", "Show queue")
        .kind(Kind::Text)
        .ground(super::more::see_through(scheme.on_surface))
        .on_press(|state: &mut State| state.go(Page::Queue))
        .el()
        .mr(-TEXT_PAD);
    row.child(rune::icon(&icons::CIRCLE_CHECK, 18.0).color(scheme.on_surface_variant))
        .child(
            line(&*sent.title, type_scale::LABEL, scheme.on_surface)
                .min_w(0.0)
                .help_when_truncated(&*sent.title),
        )
        .child(
            rune::text(detail)
                .font(type_scale::TEXT)
                .color(scheme.on_surface_variant)
                .nowrap(),
        )
        .child(rune::el().grow(1.0))
        .child(show)
}

/// Why a link leads to nothing, and what to do about it.
fn trouble(look: &Look, draft: &Draft, problem: &Problem) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let again = draft.can_inspect.then(|| {
        Button::new(look, "again", "Try again")
            .kind(Kind::Filled)
            .icon(&icons::REFRESH_CW)
            .on_press(|state: &mut State| state.send(Msg::Inspect))
            .el()
    });
    let another = Button::new(look, "another", "Try another link")
        .kind(Kind::Outlined)
        .on_press(clear)
        .el();
    let text = |text: &str, font, ink| words(text, font, ink);
    let message = text(&problem.message, type_scale::LABEL, scheme.on_surface);
    let suggestion = (!problem.suggestion.is_empty())
        .then(|| text(&problem.suggestion, type_scale::TEXT, quiet));
    rune::row()
        .key("problem")
        .w_full()
        .pt(16.0)
        .gap(12.0)
        .items_start()
        .role("alert")
        .child(rune::icon(&icons::CIRCLE_ALERT, 20.0).color(scheme.error))
        .child(
            rune::col()
                .min_w(0.0)
                .grow(1.0)
                .gap(2.0)
                .child(message)
                .children(suggestion)
                .child(
                    rune::row()
                        .mt(14.0)
                        .gap(8.0)
                        .flex_wrap()
                        .children(again)
                        .child(another),
                ),
        )
}

/// The newest files, to open them or to go where the others are.
fn lately(state: &State, look: &Look) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let all = Button::new(look, "to-library", "See all")
        .kind(Kind::Text)
        .ground(super::more::see_through(scheme.on_surface))
        .on_press(|state: &mut State| state.go(Page::Library))
        .el()
        .mr(-TEXT_PAD);
    // Where there is little room the name matters more than the day.
    let day = look.room(ALONE) >= 480.0;
    let one = |record: &Record| {
        let id = record.id.clone();
        let mut spoken = vec![&*record.title];
        spoken.extend((!record.creator.is_empty()).then_some(&*record.creator));
        spoken.extend(day.then_some(&*record.saved_label));
        let mut said = rune::col().min_w(0.0).grow(1.0).child(name(
            &record.title,
            type_scale::TEXT,
            scheme.on_surface,
        ));
        if !record.creator.is_empty() {
            said = said.child(name(&record.creator, type_scale::META, quiet));
        }
        pressed(look, look.row(), false)
            .key(format!("lately/{}", record.id))
            .role("button")
            .label(spoken.join(" "))
            .description("Opens the file")
            .on_press(move |state: &mut State| {
                let id = id.clone();
                state.send(Msg::OpenFile { id });
            })
            .child(thumbnail(
                state,
                look,
                &record.thumbnail,
                small(look),
                record.mode,
            ))
            .child(said)
            .children(day.then(|| line(&*record.saved_label, SMALL, quiet).nowrap()))
    };
    rune::col()
        .key("lately")
        .w_full()
        .mt(24.0)
        .gap(4.0)
        .child(section(look, "Lately saved", all))
        .children(state.pages.recent.iter().map(one))
}

/// Small numbers that stand below each other.
pub(super) const SMALL: TextStyle = TextStyle {
    features: NUMBERS.features,
    ..type_scale::META
};

/// The size of the picture in such a row.
pub(super) fn small(look: &Look) -> [f32; 2] {
    if look.compact {
        [50.0, 28.0]
    } else {
        [64.0, 36.0]
    }
}

/// The page with a link in it: the link at its head, and the main button at its foot.
/// `controls` is a row that stays below the link.
pub(super) fn page(state: &State, look: &Look, controls: Option<El>, foot: El, content: El) -> El {
    let tools = setup(state, look).map(|tools| tools.mb(32.0));
    let mut frame = Frame::new(state, look, "download", "")
        .widest(WIDEST)
        .head(link(state, look).max_w(WIDEST))
        .foot(foot.max_w(WIDEST));
    if let Some(controls) = controls {
        frame = frame.bar(controls.max_w(WIDEST));
    }
    frame.el(rune::col()
        .w_full()
        .children(tools)
        .child(content.transition(Transition::opacity())))
}

/// What a link leads to beside the choices, or above them where there is no room.
fn regions(look: &Look, about: El, form: El) -> El {
    if is_wide(look) {
        rune::row()
            .w_full()
            .gap(APART)
            .items_start()
            .child(about.w(narrower(look)))
            .child(form.min_w(0.0).grow(1.0))
    } else {
        rune::col().w_full().gap(24.0).child(about).child(form)
    }
}

/// The size of the picture of what a link leads to.
fn cover(look: &Look) -> [f32; 2] {
    let width = if is_wide(look) { narrower(look) } else { 160.0 };
    [width, (width * 9.0 / 16.0).round()]
}

/// The picture with the words below it, or beside it where there is no room for two regions.
fn beside(look: &Look, picture: El, said: El) -> El {
    if is_wide(look) {
        rune::col().gap(16.0).child(picture).child(said.w_full())
    } else {
        rune::row()
            .w_full()
            .gap(16.0)
            .items_center()
            .child(picture)
            .child(said.grow(1.0))
    }
}

/// The same shapes as the answer has, so that little moves when it comes.
fn checking(state: &State, look: &Look) -> El {
    let bar = |width: f32, height: f32| skeleton(look, [width, height]);
    let room = look.room(WIDEST);
    let form_width = if is_wide(look) {
        room - narrower(look) - APART
    } else {
        room
    };
    let said = rune::col()
        .min_w(0.0)
        .gap(8.0)
        .child(bar(240.0, 16.0))
        .child(bar(128.0, 14.0));
    let picture = skeleton(look, cover(look))
        .key("cover")
        .radius(corner::MENU);
    let row = |width: f32| {
        rune::row()
            .w_full()
            .h(look.row_line())
            .gap(12.0)
            .items_center()
            .child(bar(16.0, 16.0))
            .child(bar(width, 12.0))
            .child(rune::el().grow(1.0))
            .child(bar(56.0, 12.0))
    };
    let field = || {
        rune::row()
            .w_full()
            .h(look.control())
            .items_center()
            .child(bar(40.0, 12.0))
            .child(rune::el().grow(1.0))
            .child(bar(form_width - LABEL, look.control()).radius(corner::CONTROL))
    };
    let modes = rune::row()
        .w_full()
        .h(look.row_line())
        .gap(20.0)
        .items_center()
        .children([64.0, 64.0].map(|width| bar(width, 12.0)));
    let modes = rune::col().w_full().child(modes).child(hairline(look));
    let form = rune::col()
        .w_full()
        .gap(16.0)
        .child(
            rune::col().w_full().gap(8.0).child(modes).child(
                rune::col()
                    .w_full()
                    .children([96.0, 144.0, 80.0, 112.0].map(row)),
            ),
        )
        .child(hairline(look))
        .child(rune::col().w_full().gap(8.0).child(field()).child(field()));
    let content = regions(look, beside(look, picture, said), form)
        .key("checking")
        .a11y_hidden();
    page(state, look, None, waiting(look), content)
}

fn single(state: &State, look: &Look, draft: &Draft) -> El {
    let options = &draft.options;
    let media = draft.media.clone().unwrap_or_default();
    let place = rune::col()
        .key("file")
        .w_full()
        .gap(8.0)
        .child(file_name(state, look, options))
        .child(folder(look, options, true));
    let form = rune::col()
        .w_full()
        .gap(16.0)
        .child(format(look, options))
        .child(hairline(look))
        .child(place)
        .child(hairline(look))
        .child(further(state, look, options).mt(-8.0));
    let content = regions(look, about(state, look, draft, &media), form).key("found");
    page(state, look, None, foot(look, draft), content)
}

/// What the link leads to: its picture, its name, who made it, how long it is, and where it is.
fn about(state: &State, look: &Look, draft: &Draft, media: &Media) -> El {
    let picture = thumbnail(
        state,
        look,
        &media.thumbnail,
        cover(look),
        draft.options.mode,
    )
    .radius(corner::MENU)
    .key("cover");
    let facts = [
        ("Length", &*media.duration),
        ("Source", &*draft.platform_label),
    ];
    beside(
        look,
        picture,
        named(look, &media.title, &media.creator, &facts),
    )
}

/// A name with what is known of it.
fn named(look: &Look, called: &str, creator: &str, facts: &[(&str, &str)]) -> El {
    let ink = look.scheme.on_surface;
    rune::col()
        .min_w(0.0)
        .child(title(
            called,
            type_scale::TITLE,
            ink,
            if is_wide(look) { 3 } else { 2 },
        ))
        .child(known(look, creator, facts))
}

/// Who something is by, and a line for each fact that is known.
pub(super) fn known(look: &Look, creator: &str, facts: &[(&str, &str)]) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let creator = (!creator.is_empty()).then(|| name(creator, type_scale::TEXT, quiet).mt(2.0));
    let wide = is_wide(look);
    let known = facts.iter().filter(|(_, fact)| !fact.is_empty());
    let known = known.map(|(what, fact)| {
        let what = line(*what, type_scale::SECOND, quiet);
        rune::row()
            .gap(8.0)
            .child(if wide { what.w(56.0) } else { what })
            .child(line(*fact, type_scale::SECOND, scheme.on_surface))
    });
    // One below the other, or in one line where the height counts.
    let facts = if wide {
        rune::col().gap(4.0)
    } else {
        rune::row().gap(20.0)
    };
    rune::col()
        .w_full()
        .children(creator)
        .child(facts.w_full().mt(12.0).children(known))
}

/// Words on a picture, which can have any colour: white on nearly black.
pub(super) fn over(words: &str) -> El {
    badge(words, Color::BLACK.alpha(0.72), Color::WHITE)
}
