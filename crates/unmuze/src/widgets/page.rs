//! The frame of a page on its sheet: a head, a row of controls, what scrolls, and a foot. All but
//! what scrolls is docked, and a hairline comes under the head once something has gone there.

use rune::{Align, El, ScrollSpec};
use rusty_glass::{Edge, scroll_edge};

use super::{hairline, is_low, line, rest, words};
use crate::app::State;
use crate::icons;
use crate::theme::{Look, MARGIN, corner};
use crate::type_scale;

/// Points between the edge of the page and what floats at it.
pub(crate) const EDGE: f32 = 16.0;
/// The heights of what is docked.
pub(crate) const HEAD: f32 = 56.0;
const CONTROLS: f32 = 48.0;
const FOOT: f32 = 64.0;
/// How far a page goes on below its last line.
const END: f32 = 32.0;

pub(crate) struct Frame<'a> {
    pub(crate) state: &'a State,
    pub(crate) look: &'a Look,
    /// Names the scrolled area, as `<key>/scroll`.
    pub(crate) key: &'static str,
    /// Without it, and without a `head` in its place, the page has none.
    pub(crate) title: &'static str,
    /// A count or a few quiet words beside the title.
    pub(crate) detail: &'a str,
    pub(crate) head: Option<El>,
    /// Buttons at the right end of the head.
    pub(crate) actions: Option<El>,
    /// A row of controls below the head.
    pub(crate) bar: Option<El>,
    /// A column at the left of the page, so many points wide, that does not scroll with it.
    pub(crate) side: Option<(f32, El)>,
    /// A row at the bottom that is always seen, for the one thing to do on the page.
    pub(crate) foot: Option<El>,
    /// How wide the content gets. It begins at the left in any case.
    pub(crate) widest: f32,
}

impl<'a> Frame<'a> {
    pub(crate) fn new(state: &'a State, look: &'a Look, key: &'static str, widest: f32) -> Self {
        Self {
            state,
            look,
            key,
            title: "",
            detail: "",
            head: None,
            actions: None,
            bar: None,
            side: None,
            foot: None,
            widest,
        }
    }

    /// The page with nothing in it: why, and what to do, in the middle of what scrolls.
    pub(crate) fn nothing(self, [title, body]: [&str; 2], action: El) -> El {
        let look = self.look;
        let quiet = look.scheme.on_surface_variant;
        let centred = |text: El| text.align(Align::Center).max_w(360.0);
        let mark = (!is_low(look)).then(|| rune::icon(&icons::MARK, 80.0).color(quiet).mb(8.0));
        let title = words(title, type_scale::SECTION, look.scheme.on_surface);
        let says = rune::col()
            .w_full()
            .max_w(self.widest)
            .items_center()
            .gap(4.0)
            .padding(24.0)
            .children(mark)
            .child(centred(title).role("heading"))
            .child(centred(words(body, type_scale::SECOND, quiet)))
            .child(action.mt(12.0));
        let controls = if self.bar.is_some() { CONTROLS } else { 0.0 };
        let [_, _, _, height] = look.page();
        let seen = height - 1.0 - HEAD - controls - ABOVE - places_below(look) - END;
        let middle = rune::col().w_full().grow(1.0).items_center();
        let middle = middle.justify_center().child(says);
        self.scrolled(rune::col().min_h(seen.max(0.0)).child(middle))
    }

    pub(crate) fn el(self, content: El) -> El {
        let column = rune::col().max_w(self.widest).child(content);
        self.scrolled(column)
    }

    fn scrolled(self, column: El) -> El {
        let (look, state) = (self.look, self.state);
        let row = || {
            rune::row()
                .w_full()
                .px(MARGIN)
                .gap(look.gap())
                .items_center()
        };
        let has_title = !self.title.is_empty();
        let head = has_title.then(|| titled(look, self.title, self.detail));
        let head = self.head.or(head);
        // What scrolls begins a little below the head: its rows have room of their own.
        let above = if head.is_some() { ABOVE } else { MARGIN };
        let head = head.map(|head| {
            let head = row().key("head").h(HEAD).child(head);
            head.children(self.actions)
        });
        let bar = self
            .bar
            .map(|bar| row().key("controls").h(CONTROLS).child(bar));
        // The glass with the places floats over what scrolls, but not over the foot.
        let docked = self.foot.is_some();
        state.foot.set(if docked { FOOT } else { 0.0 });
        let glass = places_below(look);
        let foot = self.foot.map(|foot| {
            let foot = row().h(FOOT - 1.0).child(foot);
            rune::col()
                .key("foot")
                .w_full()
                .pb(glass)
                .child(hairline(look))
                .child(foot)
        });
        let below = if docked { 0.0 } else { glass };
        let edge = state.edge.clone();
        let scroll = rest(rune::col())
            .key(format!("{}/scroll", self.key))
            .h_full()
            .scroll(ScrollSpec::default())
            .scroll_margin(below + EDGE)
            .px(MARGIN)
            .pt(above)
            .pb(below + END)
            .on_scroll_offset(move |at| {
                edge.set(if at.offset[1] > 0.5 { 1.0 } else { 0.0 });
            })
            .child(column.w_full().min_w(0.0));
        let side = self.side.map(|(width, side)| {
            rune::row()
                .h_full()
                .child(rune::col().w(width - 1.0).h_full().child(side))
                .child(rune::el().w(1.0).h_full().fill(look.hairline()))
        });
        let middle = rune::row().key("middle").w_full().grow(1.0).min_h(0.0);
        let edge = hairline(look).key("edge").live_opacity(&state.edge);
        rune::col()
            .key(self.key)
            .w_full()
            .h_full()
            .children(head)
            .children(bar)
            .child(edge)
            .child(
                middle
                    .children(side)
                    .child(scroll)
                    .children((below > 0.0).then(|| under_glass(look))),
            )
            .children(foot)
    }
}

/// Points between the head and what scrolls below it.
const ABOVE: f32 = 8.0;

/// The room that the places take at the foot, where they are there.
pub(crate) fn places_below(look: &Look) -> f32 {
    if look.has_rail() {
        0.0
    } else {
        look.bar() + EDGE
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

/// What a page is, and a few words beside it.
fn titled(look: &Look, title: &str, detail: &str) -> El {
    let scheme = &look.scheme;
    let detail = (!detail.is_empty())
        .then(|| line(detail, type_scale::SECOND, scheme.on_surface_variant).min_w(0.0));
    rest(rune::row())
        .gap(12.0)
        .items_baseline()
        .child(line(title, type_scale::TITLE, scheme.on_surface).role("heading"))
        .children(detail)
}
