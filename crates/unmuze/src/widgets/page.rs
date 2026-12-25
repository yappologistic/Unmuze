//! The frame of a page: a heading, what scrolls below the bars, and the bars.

use std::f32::consts::PI;

use rune::{El, ScrollPos, ScrollSpec, Tx};
use rusty_glass::components::Ground;

use super::{line, setup, words};
use crate::activity;
use crate::app::State;
use crate::theme::Look;
use crate::type_scale;

/// Points between the edge of the window and what floats at it.
pub(crate) const EDGE: f32 = 16.0;
/// The widest a column of text and controls gets before it is hard to read.
pub(crate) const WIDEST: f32 = 800.0;
/// Over how many points content fades out under a bar.
const FADE: f32 = 24.0;

type Scrolled = Box<dyn Fn(&mut State, ScrollPos, &mut Tx)>;

pub(crate) struct Frame<'a> {
    look: &'a Look,
    state: &'a State,
    key: &'static str,
    title: String,
    detail: String,
    top: Option<(f32, El)>,
    foot: Option<(f32, El)>,
    scrolled: Option<Scrolled>,
    centred: bool,
    widest: f32,
}

impl<'a> Frame<'a> {
    /// `key` names the scrolled area, as `<key>/scroll`. Without a title there is no heading.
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
            top: None,
            foot: None,
            scrolled: None,
            centred: false,
            widest: WIDEST,
        }
    }

    /// How wide the content gets: 800 points without this.
    pub(crate) fn widest(mut self, points: f32) -> Self {
        self.widest = points;
        self
    }

    /// A quiet line under the heading.
    pub(crate) fn detail(mut self, words: impl Into<String>) -> Self {
        self.detail = words.into();
        self
    }

    /// Glass at the top, `height` points high, over what scrolls. It stands where the content
    /// begins and has [`top_width`] points of width.
    pub(crate) fn top(mut self, height: f32, el: El) -> Self {
        self.top = Some((height, el));
        self
    }

    /// Is told where the page is scrolled to.
    pub(crate) fn on_scroll(
        mut self,
        scrolled: impl Fn(&mut State, ScrollPos, &mut Tx) + 'static,
    ) -> Self {
        self.scrolled = Some(Box::new(scrolled));
        self
    }

    /// Glass at the foot, `height` points high: see [`foot_bar`].
    pub(crate) fn foot(mut self, height: f32, el: El) -> Self {
        self.foot = Some((height, el));
        self
    }

    /// The content stands in the middle of the page, as an empty state does.
    pub(crate) fn centred(mut self) -> Self {
        self.centred = true;
        self
    }

    pub(crate) fn el(self, content: El) -> El {
        let look = self.look;
        let scheme = &look.scheme;
        let rail = look.has_rail();
        let bar = if rail { 0.0 } else { look.bar() + EDGE };
        let above = self.top.as_ref().map_or(0.0, |(height, _)| EDGE + height);
        let foot = self.foot.as_ref().map_or(0.0, |(height, _)| height + EDGE);
        self.state.foot.set(foot);
        let below = bar + foot;
        let head = (!self.title.is_empty()).then(|| {
            let title = line(
                self.title,
                type_scale::HEADLINE_LARGE_EMPHASIZED,
                scheme.on_surface,
            )
            .role("heading");
            let detail = (!self.detail.is_empty()).then(|| {
                words(
                    self.detail,
                    type_scale::BODY_LARGE,
                    scheme.on_surface_variant,
                )
            });
            rune::col()
                .w_full()
                .min_w(0.0)
                .gap(4.0)
                .pb(look.between())
                .child(title)
                .children(detail)
        });
        let mut column = rune::col()
            .w_full()
            .max_w(self.widest)
            .min_w(0.0)
            .pt(match (above > 0.0, look.compact) {
                (true, _) => above + 16.0,
                (false, true) => 20.0,
                (false, false) => 28.0,
            })
            .pb(below + 32.0)
            .children(
                (self.key == "download")
                    .then(|| setup(self.state, look))
                    .flatten(),
            )
            .children(head);
        column = if self.centred {
            column.min_h(look.height).child(
                rune::col()
                    .w_full()
                    .grow(1.0)
                    .justify_center()
                    .child(content),
            )
        } else {
            column.child(content)
        };
        let side = look.margin();
        let mut scroll = rune::col()
            .key(format!("{}/scroll", self.key))
            .w_full()
            .h_full()
            .items_center()
            .scroll(ScrollSpec::default())
            .scroll_margin((below + EDGE + 8.0).max(above + 16.0).max(64.0))
            .pl(look.left())
            .pr(side)
            .mask_linear(PI, fade(look.height, above, below))
            .child(column);
        if let Some(scrolled) = self.scrolled {
            scroll = scroll.on_scroll_offset_state(scrolled);
        }
        let page = rune::el().key(self.key).w_full().h_full().child(scroll);
        let top = self.top.map(|(_, el)| {
            rune::row()
                .pin(Some(0.0), Some(EDGE), Some(0.0), None)
                .pl(look.left())
                .pr(side)
                .justify_center()
                .child(rune::row().w_full().max_w(self.widest).child(el))
        });
        let foot = self.foot.map(|(_, el)| {
            rune::row()
                .pin(
                    Some(if rail { EDGE + look.rail() } else { 0.0 }),
                    None,
                    Some(0.0),
                    Some(bar + EDGE),
                )
                .justify_center()
                .child(el)
        });
        page.children(top).children(foot)
    }
}

/// How much of the page is seen from its top to its foot. It fades into what lies behind it, and
/// is gone by the middle of a bar, whose own words could not be read over others.
fn fade(height: f32, above: f32, below: f32) -> Vec<(f32, f32)> {
    let height = height.max(1.0);
    let ramp = |gone: f32, whole: f32| {
        [
            (0.0, 0.0),
            (0.25, 0.16),
            (0.5, 0.5),
            (0.75, 0.84),
            (1.0, 1.0),
        ]
        .map(|(at, seen)| ((gone + (whole - gone) * at) / height, seen))
    };
    let gone = |bar: f32| {
        if bar > 0.0 {
            EDGE + (bar - EDGE) * 0.5
        } else {
            0.0
        }
    };
    let mut stops = ramp(gone(above), above + FADE).to_vec();
    if below > 0.0 {
        stops.extend(
            ramp(height - below - FADE, height - gone(below)).map(|(at, seen)| (at, 1.0 - seen)),
        );
    }
    stops
}

/// The width of a bar at the top of a page whose content gets no wider than `widest`: what says
/// how far the downloads are stands at its right end.
pub(crate) fn top_width(state: &State, look: &Look, widest: f32) -> f32 {
    let content = look.room(widest);
    let free = look.width - look.left() - look.margin() - content;
    let end = look.margin() + free * 0.5;
    (content - (activity::room(state) - end).max(0.0)).max(0.0)
}

/// A bar of glass for the foot of a page, `width` by `height`. `fill` gets the ground, for what
/// stands on it: `ground.ink()` for words, and the framework's `Button::on(ground)`.
pub(crate) fn foot_bar(
    state: &State,
    look: &Look,
    key: &str,
    [width, height]: [f32; 2],
    fill: impl FnOnce(&Ground<'_>) -> El,
) -> El {
    let mut group = state.glass.group(key);
    let glass = look.glass();
    let piece = group
        .piece(key, glass)
        .size(width, height)
        .radius((height * 0.5).min(32.0));
    let ground = Ground::new(&look.scheme, &state.glass, glass, &piece.ink());
    let content = fill(&ground);
    let piece = piece.child(content).el();
    group.el(rune::row().child(piece))
}
