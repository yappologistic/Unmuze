//! The frame of a page on its sheet: a head, a row of controls, what scrolls, and a foot. All but
//! what scrolls is docked, and a hairline comes under the head once something has gone there.

use rune::{El, ScrollSpec};
use rusty_glass::{Edge, scroll_edge};

use super::{hairline, line};
use crate::app::State;
use crate::theme::{Look, MARGIN, corner};
use crate::type_scale;

/// Points between the edge of the page and what floats at it.
pub(crate) const EDGE: f32 = 16.0;
/// The widest a column of text and controls gets before it is hard to read.
pub(crate) const WIDEST: f32 = 720.0;
/// The heights of what is docked.
pub(crate) const HEAD: f32 = 56.0;
pub(crate) const CONTROLS: f32 = 48.0;
pub(crate) const FOOT: f32 = 64.0;
/// How far a page goes on below its last line.
const END: f32 = 32.0;

pub(crate) struct Frame<'a> {
    look: &'a Look,
    state: &'a State,
    key: &'static str,
    title: String,
    detail: String,
    head: Option<El>,
    actions: Option<El>,
    bar: Option<El>,
    side: Option<(f32, El)>,
    foot: Option<El>,
    centred: bool,
    widest: f32,
}

impl<'a> Frame<'a> {
    /// `key` names the scrolled area, as `<key>/scroll`. Without a title there is no head.
    pub(crate) fn new(
        state: &'a State,
        look: &'a Look,
        key: &'static str,
        title: impl Into<String>,
    ) -> Self {
        Self {
            look,
            state,
            key,
            title: title.into(),
            detail: String::new(),
            head: None,
            actions: None,
            bar: None,
            side: None,
            foot: None,
            centred: false,
            widest: WIDEST,
        }
    }

    /// How wide the content gets: [`WIDEST`] without this. It begins at the left in any case.
    pub(crate) fn widest(mut self, points: f32) -> Self {
        self.widest = points;
        self
    }

    /// A count or a few quiet words beside the title.
    pub(crate) fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// What stands in the head in place of a title.
    pub(crate) fn head(mut self, el: El) -> Self {
        self.head = Some(el);
        self
    }

    /// Buttons at the right end of the head.
    pub(crate) fn actions(mut self, el: El) -> Self {
        self.actions = Some(el);
        self
    }

    /// A row of controls below the head.
    pub(crate) fn bar(mut self, el: El) -> Self {
        self.bar = Some(el);
        self
    }

    /// A column at the left of the page, `width` points wide, that does not scroll with it.
    pub(crate) fn side(mut self, width: f32, el: El) -> Self {
        self.side = Some((width, el));
        self
    }

    /// A row at the bottom that is always seen, for the one thing to do on the page.
    pub(crate) fn foot(mut self, el: El) -> Self {
        self.foot = Some(el);
        self
    }

    /// The content stands in the middle of the page, as an empty state does.
    pub(crate) fn centred(mut self) -> Self {
        self.centred = true;
        self
    }

    pub(crate) fn el(self, content: El) -> El {
        let (look, state) = (self.look, self.state);
        let across = || {
            rune::row()
                .w_full()
                .px(MARGIN)
                .gap(look.gap())
                .items_center()
        };
        let head = match self.head {
            Some(own) => Some(across().key("head").h(HEAD).child(own)),
            None if self.title.is_empty() => None,
            None => Some(head(look, self.title, self.detail, self.actions)),
        };
        let bar = self
            .bar
            .map(|bar| across().key("controls").h(CONTROLS).child(bar));
        // The glass with the places floats over what scrolls, but not over the foot.
        let glass = if look.has_rail() {
            0.0
        } else {
            look.bar() + EDGE
        };
        let docked = self.foot.is_some();
        state.foot.set(if docked { FOOT } else { 0.0 });
        let foot = self.foot.map(|foot| {
            rune::col()
                .w_full()
                .pb(glass)
                .child(hairline(look))
                .child(across().h(FOOT - 1.0).child(foot))
        });
        let below = if docked { 0.0 } else { glass };
        // What scrolls begins a little below the head: its rows have room of their own.
        let above = if head.is_some() { 8.0 } else { MARGIN };
        let [_, _, _, height] = look.page();
        let taken = [
            (head.is_some(), HEAD),
            (bar.is_some(), CONTROLS),
            (docked, FOOT + glass),
        ];
        let seen = taken
            .iter()
            .filter(|(there, _)| *there)
            .fold(height - 1.0, |left, (_, points)| left - points);

        let mut column = rune::col().w_full().min_w(0.0);
        column = if self.centred {
            column.min_h((seen - above - below - END).max(0.0)).child(
                rune::col()
                    .w_full()
                    .grow(1.0)
                    .items_center()
                    .justify_center()
                    .child(content.max_w(self.widest)),
            )
        } else {
            column.max_w(self.widest).child(content)
        };
        let edge = state.edge.clone();
        let scroll = rune::col()
            .key(format!("{}/scroll", self.key))
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .scroll(ScrollSpec::default())
            .scroll_margin(below + EDGE)
            .px(MARGIN)
            .pt(above)
            .pb(below + END)
            .on_scroll_offset(move |at| {
                let gone = at.offset[1] > 0.5;
                edge.set(if gone { 1.0 } else { 0.0 });
            })
            .child(column);
        let side = self.side.map(|(width, side)| {
            rune::row()
                .h_full()
                .child(rune::col().w(width - 1.0).h_full().child(side))
                .child(rune::el().w(1.0).h_full().fill(look.hairline()))
        });
        rune::col()
            .key(self.key)
            .w_full()
            .h_full()
            .children(head)
            .children(bar)
            .child(hairline(look).live_opacity(&state.edge))
            .child(
                rune::row()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .children(side)
                    .child(scroll)
                    .children((below > 0.0).then(|| under_glass(look))),
            )
            .children(foot)
    }
}

/// Lets what scrolls below the places at the foot fade away, so that no line of it is seen behind
/// their names or cut in half under them.
fn under_glass(look: &Look) -> El {
    // The fade begins where the last line of a page ends when all of it is scrolled.
    let height = END + look.bar() + EDGE;
    scroll_edge(Edge::Bottom, look.sheet(), height, EDGE)
        .key("under-glass")
        .radius(corner::SHEET)
}

/// The head of every page, always at the same place: what it is, a few words beside it, and what
/// can be done with all of it.
fn head(look: &Look, title: String, detail: String, actions: Option<El>) -> El {
    let scheme = &look.scheme;
    let detail = (!detail.is_empty())
        .then(|| line(detail, type_scale::SECOND, scheme.on_surface_variant).min_w(0.0));
    rune::row()
        .key("head")
        .w_full()
        .h(HEAD)
        .px(MARGIN)
        .gap(look.gap())
        .items_center()
        .child(
            rune::row()
                .min_w(0.0)
                .grow(1.0)
                .gap(12.0)
                .items_baseline()
                .child(line(title, type_scale::TITLE, scheme.on_surface).role("heading"))
                .children(detail),
        )
        .children(actions)
}
