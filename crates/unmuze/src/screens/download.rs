//! The page a link is put in, and what is asked about it before it goes into the queue.

use rune::{Color, Cx, El, InputCause, LiveRegion, Transition, Tx};
use unmuze_link::protocol::{Draft, DraftStage, Msg, Options, Problem, Record};

use super::names::{name, names, spoken, title};
use super::options::{LABEL, folder, foot, format, further, name as file_name, pressed, waiting};
use super::table::{figures, picture};
use super::{Sent, playlist};
use crate::app::{Page, State};
use crate::icons;
use crate::keys::link_in;
use crate::theme::{Look, corner};
use crate::type_scale;
use crate::widgets::{
    Button, Frame, Kind, TextField, below, beside, hairline, is_low, line, mark, renewal, rest,
    setup, skeleton, thumbnail, uncut, words,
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
    let pasted = tx.input_cause() == Some(InputCause::Paste);
    let added = state.pages.link.added().filter(|_| pasted);
    // It takes the place of the link that is still there, as it does with the keyboard elsewhere.
    if let Some(link) = added.and_then(link_in) {
        state.pages.link.show(&link);
    }
    if let Some(url) = state.pages.link.typed() {
        state.pages.starting = None;
        state.send(Msg::SetUrl { url });
        let at_once = state.auto_check();
        if at_once && pasted {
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
    // One filled button at a time: without the tools nothing else helps.
    let main = if setup(state, look).is_some() {
        Kind::Tonal
    } else {
        Kind::Filled
    };
    let end = if state.pages.link.text().is_empty() {
        let paste_button = main.button(look, "paste", "Paste");
        let paste_button = paste_button.icon(&icons::CLIPBOARD_PASTE);
        beside(4.0).child(paste_button.on_press(paste))
    } else {
        let clear_button = Button::sign(look, "clear", &icons::X, "Clear the link");
        let act = match draft.stage {
            DraftStage::Empty => {
                let check = main.button(look, "check", "Check");
                Some(check.disabled(!draft.can_inspect).sends(Msg::Inspect))
            }
            DraftStage::Checking => {
                let cancel = Kind::Text.button(look, "cancel", "Cancel");
                Some(cancel.sends(Msg::CancelInspect))
            }
            _ => None,
        };
        beside(4.0)
            .child(clear_button.on_press(clear))
            .children(act)
    };
    let edit = &state.pages.link.edit;
    let field = TextField {
        icon: Some(&icons::LINK),
        height: if alone { 48.0 } else { look.field() },
        trailing: Some(end),
        ..TextField::new(look, LINK, edit, ["Link", "https://"])
    };
    let done = |state: &mut State, _: &mut Tx| state.send(Msg::Inspect);
    let field = field.el(|state| &mut state.pages.link.edit, typed, done);
    field.w_full()
}

/// Nothing is looked up yet: the field, and what was saved last.
fn start(state: &State, look: &Look, draft: &Draft) -> El {
    let scheme = &look.scheme;
    let tools = setup(state, look);
    let title = words(
        "Paste a link to save it",
        type_scale::TITLE,
        scheme.on_surface,
    );
    let head = beside(12.0)
        .w_full()
        .mb(16.0)
        .child(mark(look))
        .child(title.grow(1.0).role("heading"));
    let missing = tools.is_some();
    let lately = (!missing && !state.pages.recent.is_empty()).then(|| lately(state, look));
    let column = rune::col()
        .w_full()
        .max_w(ALONE)
        .children(tools.map(|tools| tools.mb(40.0)))
        .child(head)
        .child(link(state, look))
        .child(match &draft.problem {
            // Only what was asked for and went wrong. While a link is typed one line is enough.
            Some(problem) if draft.can_inspect || draft.stage == DraftStage::Blocked => {
                trouble(look, draft, problem, missing)
            }
            _ => said(state, look, draft),
        })
        .children(lately)
        .children(renewal(state, look).map(|renewal| renewal.mt(24.0)));
    // The field keeps its place whatever is said below it.
    let above = if is_low(look) {
        0.0
    } else if missing {
        16.0
    } else {
        (look.height * 0.16).max(16.0)
    };
    let frame = Frame::new(state, look, "download", WIDEST);
    frame.el(rune::col().w_full().items_center().pt(above).child(column))
}

/// The line below the field. It is always there, so that nothing moves while a link is typed.
fn said(state: &State, look: &Look, draft: &Draft) -> El {
    let (ink, quiet) = (look.scheme.on_surface, look.scheme.on_surface_variant);
    let row = beside(8.0)
        .key("said")
        .w_full()
        .min_h(48.0)
        .py(8.0)
        .live_region(LiveRegion::Polite);
    let sign = |icon, ink| rune::icon(icon, 18.0).color(ink);
    if let Some(sent) = &state.pages.sent {
        let row = row.child(sign(&icons::CIRCLE_CHECK, quiet));
        return went(look, row, sent);
    }
    let (sign, text, ink) = match &draft.problem {
        _ if draft.can_inspect => {
            let text = format!("{} link", draft.platform_label);
            (Some(sign(&icons::CHECK, quiet)), text, quiet)
        }
        Some(problem) => {
            let text = format!("{} {}", problem.message, problem.suggestion);
            let sign = sign(&icons::CIRCLE_ALERT, look.scheme.error);
            (Some(sign), text.trim_end().to_owned(), ink)
        }
        None => (None, SOURCES.to_owned(), quiet),
    };
    let text = words(text, type_scale::TEXT, ink);
    row.children(sign).child(text.grow(1.0))
}

/// It is in the queue now, and the field is free again.
fn went(look: &Look, row: El, sent: &Sent) -> El {
    let scheme = &look.scheme;
    let detail = match sent.items {
        0 => "In the queue".to_owned(),
        1 => "1 item is in the queue".to_owned(),
        items => format!("{items} items are in the queue"),
    };
    let show = Kind::Text.button(look, "show-queue", "Show queue");
    let show = show.on_press(|state: &mut State| state.go(Page::Queue));
    let title = line(&*sent.title, type_scale::LABEL, scheme.on_surface);
    let detail = uncut(detail, type_scale::TEXT, scheme.on_surface_variant);
    row.child(title.min_w(0.0).help_when_truncated(&*sent.title))
        .child(detail)
        .child(rune::el().grow(1.0))
        .child(show.mr(-TEXT_PAD))
}

/// Why a link leads to nothing, and what to do about it. While the tools are `missing` that is above
/// it on the page: no other try helps before.
fn trouble(look: &Look, draft: &Draft, problem: &Problem, missing: bool) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let again = draft.can_inspect.then(|| {
        let again = Kind::Filled.button(look, "again", "Try again");
        again.icon(&icons::REFRESH_CW).sends(Msg::Inspect)
    });
    let another = Kind::Outlined.button(look, "another", "Try another link");
    let message = words(&*problem.message, type_scale::LABEL, scheme.on_surface);
    let suggestion = words(&*problem.suggestion, type_scale::TEXT, quiet);
    let buttons = rune::row()
        .key("answers")
        .mt(14.0)
        .gap(8.0)
        .flex_wrap()
        .children(again)
        .child(another.on_press(clear));
    let both = rest(rune::col())
        .gap(2.0)
        .child(message)
        .children((!problem.suggestion.is_empty()).then_some(suggestion))
        .children((!missing).then_some(buttons));
    rune::row()
        .key("problem")
        .w_full()
        .pt(16.0)
        .gap(12.0)
        .items_start()
        .role("alert")
        .child(rune::icon(&icons::CIRCLE_ALERT, 20.0).color(scheme.error))
        .child(both)
}

/// The newest files, to open them or to go where the others are.
fn lately(state: &State, look: &Look) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let all = Kind::Text.button(look, "to-library", "See all");
    let all = all.on_press(|state: &mut State| state.go(Page::Library));
    // Where there is little room the name matters more than the day.
    let wide = look.room(ALONE) >= 480.0;
    let one = |record: &Record| {
        let picture = picture(look);
        let day = if wide { &*record.saved_label } else { "" };
        let day_line = line(day, figures(type_scale::META), quiet).nowrap();
        let ink = scheme.on_surface;
        let id = record.id.clone();
        pressed(look, look.row(), false)
            .key(format!("lately/{id}"))
            .role("button")
            .label(spoken(&[&record.title, &record.creator, day]))
            .description("Opens the file")
            .on_press(move |state: &mut State| state.send(Msg::OpenFile { id: id.clone() }))
            .child(thumbnail(
                state,
                look,
                &record.thumbnail,
                picture,
                record.mode,
            ))
            .child(names(&record.title, ink, &record.creator, quiet))
            .children(wide.then_some(day_line))
    };
    let title = line("Lately saved", type_scale::SECTION, scheme.on_surface);
    let head = beside(12.0)
        .w_full()
        .min_h(28.0)
        .child(title.role("heading").grow(1.0))
        .child(all.mr(-TEXT_PAD));
    let all = below(4.0).key("lately").mt(24.0).child(head);
    all.children(state.pages.recent.iter().map(one))
}

/// The page with a link in it: the link at its head, and the main button at its foot.
/// `controls` is a row that stays below the link.
pub(super) fn page(state: &State, look: &Look, controls: Option<El>, foot: El, content: El) -> El {
    let tools = setup(state, look).map(|tools| tools.mb(32.0));
    let mut frame = Frame::new(state, look, "download", WIDEST);
    frame.head = Some(link(state, look).max_w(WIDEST));
    frame.foot = Some(foot.max_w(WIDEST));
    frame.bar = controls.map(|controls| controls.max_w(WIDEST));
    let content = content.transition(Transition::opacity());
    frame.el(rune::col().w_full().children(tools).child(content))
}

/// What a link leads to beside the choices, or above them where there is no room.
fn regions(look: &Look, about: El, form: El) -> El {
    if is_wide(look) {
        rune::row()
            .w_full()
            .gap(APART)
            .items_start()
            .child(about.w(narrower(look)))
            .child(rest(form))
    } else {
        below(24.0).child(about).child(form)
    }
}

/// The size of the picture of what a link leads to.
fn cover(look: &Look) -> [f32; 2] {
    let width = if is_wide(look) { narrower(look) } else { 160.0 };
    [width, (width * 9.0 / 16.0).round()]
}

/// The picture with the words below it, or beside it where there is no room for two regions.
fn with_words(look: &Look, picture: El, said: El) -> El {
    let (both, said) = if is_wide(look) {
        (rune::col().gap(16.0), said.w_full())
    } else {
        (beside(16.0).w_full(), said.grow(1.0))
    };
    both.child(picture.key("cover").radius(corner::MENU))
        .child(said)
}

/// The same shapes as the answer has, so that little moves when it comes.
fn checking(state: &State, look: &Look) -> El {
    let bar = |width: f32, height: f32| skeleton(look, [width, height]);
    let line = |gap: f32, height: f32| beside(gap).w_full().h(height);
    let apart = || rune::el().grow(1.0);
    let room = look.room(WIDEST);
    let wide = is_wide(look);
    let form_width = room - if wide { narrower(look) + APART } else { 0.0 };
    let said = rune::col().min_w(0.0).gap(8.0);
    let said = said.child(bar(240.0, 16.0)).child(bar(128.0, 14.0));
    let row = |width: f32| {
        line(12.0, look.row_line())
            .child(bar(16.0, 16.0))
            .child(bar(width, 12.0))
            .child(apart())
            .child(bar(56.0, 12.0))
    };
    let field = || {
        let control = bar(form_width - LABEL, look.control()).radius(corner::CONTROL);
        let name = bar(40.0, 12.0);
        line(0.0, look.control())
            .child(name)
            .child(apart())
            .child(control)
    };
    let modes = [bar(64.0, 12.0), bar(64.0, 12.0)];
    let modes = line(20.0, look.row_line()).children(modes);
    let modes = below(0.0).child(modes).child(hairline(look));
    let rows = below(0.0).children([96.0, 144.0, 80.0, 112.0].map(row));
    let form = below(16.0)
        .child(below(8.0).child(modes).child(rows))
        .child(hairline(look))
        .child(below(8.0).children([field(), field()]));
    let about = with_words(look, skeleton(look, cover(look)), said);
    let content = regions(look, about, form).key("checking").a11y_hidden();
    page(state, look, None, waiting(look), content)
}

fn single(state: &State, look: &Look, draft: &Draft) -> El {
    let options = &draft.options;
    let media = draft.media.clone().unwrap_or_default();
    let place = below(8.0)
        .key("file")
        .child(file_name(state, look, options))
        .child(folder(look, options, true));
    let size = cover(look);
    let picture = thumbnail(state, look, &media.thumbnail, size, options.mode);
    let facts = [
        ("Length", &*media.duration),
        ("Source", &*draft.platform_label),
    ];
    let lines = if is_wide(look) { 3 } else { 2 };
    let ink = look.scheme.on_surface;
    // What the link leads to: its name, who made it, how long it is, and where it is.
    let named = rune::col()
        .min_w(0.0)
        .child(title(&media.title, type_scale::TITLE, ink, lines))
        .child(known(look, &media.creator, &facts));
    let about = with_words(look, picture, named);
    let content = regions(look, about, form(state, look, options, place)).key("found");
    page(state, look, None, foot(look, draft), content)
}

/// All that can be chosen. `place` is where it goes.
pub(super) fn form(state: &State, look: &Look, options: &Options, place: El) -> El {
    below(16.0)
        .child(format(look, options))
        .child(hairline(look))
        .child(place)
        .child(hairline(look))
        .child(further(state, look, options).mt(-8.0))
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
    let words = uncut(words, type_scale::LABEL_SMALL, Color::WHITE);
    beside(0.0)
        .h(20.0)
        .px(8.0)
        .radius(10.0)
        .fill(Color::BLACK.alpha(0.72))
        .child(words)
}
