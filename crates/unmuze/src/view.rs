//! The window: the page, and what floats over it.

use rune::{Color, Cx, El, HelpLook, KeyEvent, LiveRegion, Transition, Tx};
use rusty_glass::material3::{Elevation, shape, state as states};
use unmuze_link::protocol::{Msg, NoticeAction};

use crate::activity::status;
use crate::app::{Dead, Page, State};
use crate::backdrop::backdrop;
use crate::icons;
use crate::keys::{self, Command};
use crate::navigation::{hint, navigation, place_key};
use crate::palette::palette;
use crate::screens;
use crate::theme::{self, Around, LINE, Look, RIM, corner};
use crate::title::title;
use crate::type_scale;
use crate::widgets::{self, Button, EDGE, Kind, floating, line, words};

pub(crate) fn view(state: &State, cx: &mut Cx<State>) -> El {
    let zoom = theme::zoom(state.scale());
    cx.zoom(zoom);
    let look = &*state.look_around(&Around::of(cx));
    let scheme = &look.scheme;
    state.glass.set_env(look.env);
    cx.reduced_motion(look.env.reduced_motion);
    cx.focus_ring(widgets::RING[0], widgets::RING[1], scheme.primary);
    let ink = scheme.inverse_on_surface;
    cx.help_look(
        HelpLook::system(scheme.dark)
            .fill(scheme.inverse_surface)
            .ink(ink)
            .font(type_scale::META)
            .radius(corner::SMALL)
            .padding(8.0, 5.0)
            .keycaps(ink.alpha(0.16), ink, type_scale::META, false)
            .keycap_shape(16.0, 4.0, 4.0, 2.0, 8.0)
            .skip_delay(0.4),
    );

    let page = match state.page {
        Page::Download => screens::download::view(state, cx),
        Page::Queue => screens::queue::view(state, cx),
        Page::Library => screens::library::view(state, cx),
        Page::Settings => screens::settings::view(state, cx),
        Page::Help => screens::help::view(state, cx),
    };
    rune::el()
        .key("window")
        .w_full()
        .h_full()
        .fill(look.desk())
        .overlay_target(widgets::MENUS)
        .on_drop_text(State::take_link)
        .on_drop_hover(|state: &mut State, over, _| state.dropping = over)
        .on_paste(State::take_link)
        .child(title(look, cx, zoom))
        .children(look.has_rail().then(|| navigation(state, look)))
        .child(sheet(state, look, page))
        .children((!look.has_rail()).then(|| navigation(state, look)))
        .child(status(state, look))
        .children(hint(state, look))
        .child(message(state, look))
        .children(palette(state, look))
        .children(state.dropping.then(|| dropping(look)))
        .children(state.dead.as_ref().map(|dead| stopped(look, dead)))
        .children(
            state
                .ask
                .as_ref()
                .map(|ask| widgets::ask(look, ask, cx.layout(&state.ask_from))),
        )
}

/// The one surface that everything of a page is written on. Nothing but its fill tells it from the
/// desk, but where contrast counts more it has an outline.
fn sheet(state: &State, look: &Look, page: El) -> El {
    let [x, y, width, height] = look.page();
    let edge = look.env.increased_contrast.then(|| {
        whole("edge")
            .radius(corner::SHEET)
            .border(1.0, look.hairline())
            .inert()
    });
    rune::el()
        .key("sheet")
        .pin(Some(x), Some(y), None, None)
        .size(width, height)
        .radius(corner::SHEET)
        .fill(look.sheet())
        .children(backdrop(state, look))
        .child(
            whole(&state.page.key())
                .transition(Transition::none())
                .child(page),
        )
        .children(edge)
}

/// A layer over the whole window.
fn whole(key: &str) -> El {
    rune::row()
        .key(key.to_owned())
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
}

/// The last message, over the end of the page
/// (<https://m3.material.io/components/snackbar>).
fn message(state: &State, look: &Look) -> El {
    let below = if look.has_rail() {
        0.0
    } else {
        look.bar() + EDGE
    };
    let [x, _, _, _] = look.page();
    // The region is there before a message is, or a screen reader would miss the first.
    rune::row()
        .pin(
            Some(x),
            None,
            Some(RIM),
            Some(LINE + below + state.foot.get() + EDGE),
        )
        .justify_center()
        .role("status")
        .live_region(LiveRegion::Polite)
        .children(state.notice_shown.then(|| snackbar(state, look)))
}

fn snackbar(state: &State, look: &Look) -> El {
    let scheme = &look.scheme;
    let (fill, ink) = (scheme.inverse_surface, scheme.inverse_on_surface);
    let notice = &state.notice;
    let mut text = notice.message.clone();
    if !notice.suggestion.is_empty() {
        text.push(' ');
        text.push_str(&notice.suggestion);
    }
    let button = |key: &str, label: &str, ink: Color| {
        rune::row()
            .key(format!("message/{key}"))
            .h(40.0)
            .min_w(40.0)
            .center()
            .radius(20.0)
            .fill(fill)
            .hover_fill(states::layer(fill, ink, states::HOVER))
            .press_fill(states::layer(fill, ink, states::PRESSED))
            .motion(look.motion.fast_effects)
            .focus_ring(widgets::RING[0], -widgets::RING[0], ink)
            .role("button")
            .label(label)
            .focusable(true)
            .press_on_return()
    };
    let action = |label: &str| {
        let ink = scheme.inverse_primary;
        button("action", label, ink)
            .px(12.0)
            .child(line(label, type_scale::LABEL_LARGE, ink))
    };
    let first = if state.can_undo() {
        Some(action("Undo").on_press(State::undo))
    } else {
        notice.action.clone().map(|what| {
            let label = match &what {
                NoticeAction::OpenFile { .. } => "Open",
                NoticeAction::ShowQueue => "Show queue",
                NoticeAction::ShowTools => "Show tools",
            };
            action(label).on_press(move |state: &mut State, tx: &mut Tx| state.act(&what, tx))
        })
    };
    let dismiss = button("dismiss", "Dismiss", ink)
        .on_press(|state: &mut State| state.notice_shown = false)
        .child(rune::icon(&icons::X, 20.0).color(ink));
    let mut bar = rune::row()
        .key("message")
        .w((look.width - 2.0 * EDGE).clamp(200.0, 440.0))
        .min_h(48.0)
        .pl(16.0)
        .pr(4.0)
        .py(4.0)
        .gap(4.0)
        .items_center()
        .radius(shape::MEDIUM)
        .fill(fill)
        .raise()
        .transition(Transition::opacity().combined(Transition::offset(0.0, 16.0)))
        .motion(look.motion.fast_spatial)
        .on_hover_change(State::hold_notice)
        .on_focus_within_change(State::hold_notice)
        .child(
            words(text, type_scale::BODY_MEDIUM, ink)
                .max_lines(2)
                .py(6.0)
                .min_w(0.0)
                .grow(1.0),
        )
        .children(first)
        .child(dismiss);
    for shadow in Elevation::Level2.shadows(scheme.shadow) {
        bar = bar.box_shadow(shadow);
    }
    bar
}

/// What a link that is dragged over the window falls on.
fn dropping(look: &Look) -> El {
    let scheme = &look.scheme;
    let (main, main_ink) = look.main;
    let sign = rune::row()
        .size(48.0, 48.0)
        .center()
        .radius(corner::MENU)
        .mb(12.0)
        .fill(main)
        .child(rune::icon(&icons::LINK, 24.0).color(main_ink));
    let target = rune::col()
        .w_full()
        .h_full()
        .center()
        .gap(4.0)
        .radius(corner::CONTROL)
        .border(2.0, scheme.primary)
        .border_dash(10.0, 8.0)
        .child(sign)
        .child(words("Drop the link", type_scale::TITLE, scheme.on_surface))
        .child(words(
            "It opens on the Download page",
            type_scale::SECOND,
            scheme.on_surface_variant,
        ));
    let [x, y, width, height] = look.page();
    rune::row()
        .key("dropping")
        .pin(Some(x), Some(y), None, None)
        .size(width, height)
        .padding(RIM)
        .radius(corner::SHEET)
        .inert()
        .fill(look.sheet())
        .transition(Transition::opacity())
        .motion(look.motion.fast_effects)
        .child(target)
}

/// The core is gone, and with it everything that works. One way on.
fn stopped(look: &Look, dead: &Dead) -> El {
    const TITLE: &str = "Unmuze stopped working";
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let again = Button::new(look, "stopped/again", "Start again")
        .kind(Kind::Filled)
        .icon(&icons::ROTATE_CCW)
        .on_press(State::restart)
        .el()
        .autofocus();
    let detail = (!dead.detail.is_empty()).then(|| {
        words(&*dead.detail, type_scale::BODY_SMALL, quiet)
            .max_lines(5)
            .selectable(true)
    });
    let panel = rune::col()
        .key("stopped")
        .w((look.width - 48.0).clamp(200.0, 440.0))
        .padding(24.0)
        .gap(12.0)
        .radius(corner::SHEET)
        .role("alertdialog")
        .label(TITLE)
        .modal(false, |_: &mut State| {})
        .child(rune::icon(&icons::CIRCLE_ALERT, 28.0).color(scheme.error))
        .child(words(TITLE, type_scale::TITLE, scheme.on_surface))
        .child(words(&*dead.message, type_scale::BODY_MEDIUM, quiet))
        .children(detail)
        .child(rune::row().w_full().mt(12.0).justify_end().child(again));
    let panel = floating(panel, look, Elevation::Level3);
    whole("stopped/scrim")
        .pl(2.0 * look.aside())
        .center()
        .fill(scheme.scrim.alpha(states::SCRIM))
        .transition(Transition::opacity())
        .child(panel)
}

/// Every key, before anything that has the focus gets it.
pub(crate) fn key(state: &mut State, event: &KeyEvent, tx: &mut Tx) -> bool {
    if state.dead.is_some() || state.ask.is_some() {
        return false;
    }
    if state.palette.is_some() {
        return state.palette_key(event, tx);
    }
    match keys::command(event) {
        Some(Command::Palette) => state.open_palette(tx),
        Some(Command::Go(page)) => state.go_by_key(page, tx),
        Some(Command::Search) => {
            state.go_by_key(Page::Library, tx);
            // An empty library has nothing to search, and no field.
            if state.core.library.total > 0 {
                tx.focus_when_shown(screens::library::SEARCH, true);
            }
        }
        Some(Command::Link) => {
            state.go_by_key(Page::Download, tx);
            tx.focus_when_shown(screens::download::LINK, true);
        }
        Some(Command::Names) => {
            // A key is pressed often, and what is often seen does not move.
            tx.instant();
            state.fold();
        }
        Some(Command::Close) if state.menu.is_none() && state.notice_shown => {
            state.notice_shown = false;
        }
        Some(Command::Close) | None => return false,
    }
    true
}

impl State {
    /// Goes to a page, and takes the keyboard along: what had it goes with the old one. Where
    /// nothing had it, the arrows are left to scroll.
    fn go_by_key(&mut self, page: Page, tx: &mut Tx) {
        if page != self.page && tx.focused().is_some() {
            tx.focus(place_key(page), true);
        }
        self.go(page);
    }

    /// Text that was pasted or dropped on the window, and not into a field.
    pub(crate) fn take_link(&mut self, text: &str, tx: &mut Tx) {
        if self.dead.is_some() || self.ask.is_some() {
            return;
        }
        let Some(link) = keys::link_in(text) else {
            self.say("There is no link in that.", tx);
            return;
        };
        self.palette = None;
        self.go(Page::Download);
        self.pages.put_link(&link);
        self.send(Msg::SetUrl { url: link });
        if self.auto_check() {
            self.send(Msg::Inspect);
        }
    }
}
