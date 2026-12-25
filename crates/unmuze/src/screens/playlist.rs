//! The items of a playlist, and which of them are wanted.

use rune::{Align, El, GridTrack, GrowthSpec, KeyEvent, Tx};
use rusty_glass::material3::{shape, state};
use unmuze_link::protocol::{Draft, Entry, Msg, Options, Playlist};

use super::download::{NARROW, SIDE, WIDEST, is_wide, link};
use super::names::{name, title};
use super::options::{self, FOOT, folder, further, labelled, toggle};
use super::pick::Share;
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{Frame, RING, Select, badge, card, check, line, thumbnail};

/// From this height of the window on, all choices fit beside the list.
const TALL: f32 = 720.0;
/// The key of the list of items.
const LIST: &str = "entries";

pub(super) fn view(state: &State, look: &Look, draft: &Draft) -> El {
    let Some(playlist) = &draft.playlist else {
        return rune::el();
    };
    let between = look.between();
    let head = head(look, draft, playlist);
    let list = list(look, playlist);
    let page = if is_wide(look) {
        let options = rune::col()
            .w(SIDE)
            .gap(between)
            .child(head)
            .child(format(state, look, &draft.options))
            .child(place(state, look, playlist, &draft.options))
            .child(further(state, look, &draft.options));
        // They stay in sight beside a long list, if all of them fit into the window.
        let stays = !state.pages.further && look.height >= TALL;
        let options = if stays {
            options.key("choices").sticky_top(28.0)
        } else {
            options.key("choices")
        };
        rune::row()
            .w_full()
            .gap(between)
            .items_start()
            .child(options)
            .child(list.min_w(0.0).grow(1.0))
    } else {
        rune::col()
            .w_full()
            .gap(between)
            .child(head)
            .child(format(state, look, &draft.options))
            .child(place(state, look, playlist, &draft.options))
            .child(further(state, look, &draft.options))
            .child(list)
    };
    Frame::new(state, look, "download", "")
        .widest(WIDEST)
        .foot(FOOT, options::foot(state, look, draft))
        .el(rune::col()
            .w_full()
            .gap(between)
            .child(link(state, look))
            .child(page))
}

fn count(items: usize) -> String {
    match items {
        1 => "1 item".into(),
        _ => format!("{items} items"),
    }
}

fn head(look: &Look, draft: &Draft, playlist: &Playlist) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let facts = rune::row()
        .gap(10.0)
        .items_center()
        .child(badge(
            &*draft.platform_label,
            scheme.surface_container_highest,
            scheme.on_surface_variant,
        ))
        .child(line(
            if playlist.duration.is_empty() {
                count(playlist.entries.len())
            } else {
                format!("{} · {}", count(playlist.entries.len()), playlist.duration)
            },
            type_scale::BODY_MEDIUM,
            quiet,
        ));
    let title = title(
        &playlist.title,
        type_scale::TITLE_LARGE_EMPHASIZED,
        scheme.on_surface,
        3,
    );
    let mut said = rune::col().min_w(0.0).grow(1.0).gap(4.0).child(title);
    if !playlist.creator.is_empty() {
        said = said.child(name(&playlist.creator, type_scale::BODY_LARGE, quiet));
    }
    let sign = rune::row()
        .size(56.0, 56.0)
        .center()
        .radius(shape::LARGE)
        .fill(look.selected().0)
        .child(rune::icon(&icons::PLAYLIST_PLAY, 28.0).color(scheme.primary));
    card(look).child(
        rune::row()
            .w_full()
            .gap(16.0)
            .items_start()
            .child(sign)
            .child(said.child(facts.mt(4.0))),
    )
}

/// The same choices for all of them. In one line each, so that the items are near.
fn format(state: &State, look: &Look, options: &Options) -> El {
    let (offered, now) = options::offered(options);
    let presets = Select::new(state, look, "preset", "Quality", &offered, &now).on_choose(
        |state: &mut State, preset, _| {
            let preset = preset.to_owned();
            state.send(Msg::SetPreset { preset });
        },
    );
    let modes = options::modes(look, options);
    let card = card(look);
    if is_wide(look) || look.room(WIDEST) < NARROW {
        return card
            .children(modes)
            .child(labelled(look, "Quality", presets));
    }
    let tracks = vec![GridTrack::new(0.0, 1.0); 1 + usize::from(modes.is_some())];
    card.child(
        rune::row()
            .w_full()
            .grid_columns(&tracks)
            .gap(16.0)
            .items_center()
            .children(modes)
            .child(presets),
    )
}

fn place(state: &State, look: &Look, playlist: &Playlist, options: &Options) -> El {
    let where_to = if !options.playlist_folder {
        "The items go straight into the folder above.".to_owned()
    } else if playlist.folder.is_empty() {
        "The items go into a folder named after the playlist.".to_owned()
    } else {
        format!(
            "The items go into \u{201c}\u{2068}{}\u{2069}\u{201d}.",
            playlist.folder
        )
    };
    card(look).child(folder(look, options)).child(toggle(
        state,
        look,
        "own-folder",
        (&icons::PLAYLIST_PLAY, "A folder of its own", &where_to),
        options.playlist_folder,
        |on| Msg::SetPlaylistFolder { on },
    ))
}

/// Points between the edge of a row and what is in it.
const PAD: f32 = 16.0;

fn list(look: &Look, playlist: &Playlist) -> El {
    let entries = playlist.entries.len();
    let share = Share::of(playlist.selected, entries);
    let rows = rune::col()
        .key(LIST)
        .w_full()
        .gap(2.0)
        .role("listbox")
        .label("Items of the playlist")
        .focus_group()
        .growth(GrowthSpec::default())
        .virtual_rows(
            entries,
            height(look),
            |state: &State, at| {
                entry_at(state, at)
                    .map_or_default(|entry| key(entry.index))
                    .into()
            },
            |state: &State, at| {
                let look = state.look();
                entry_at(state, at).map_or_else(rune::el, |entry| {
                    row(state, &look, entry, at + 1 == entries_of(state).len())
                })
            },
        );
    rune::col()
        .w_full()
        .on_key(|state: &mut State, event: &KeyEvent, _: &mut Tx| {
            let all = event.is_command('a');
            if all {
                state.send(Msg::SelectAll { on: true });
            }
            all
        })
        .child(all(look, playlist, share))
        .child(rows)
}

fn entries_of(state: &State) -> &[Entry] {
    state
        .core
        .draft
        .playlist
        .as_ref()
        .map_or(&[], |playlist| &playlist.entries)
}

fn entry_at(state: &State, at: usize) -> Option<&Entry> {
    entries_of(state).get(at)
}

fn key(index: u32) -> String {
    format!("entry/{index}")
}

fn height(look: &Look) -> f32 {
    look.row() + 4.0
}

/// The box for all of them. It stays at the top while the list scrolls.
fn all(look: &Look, playlist: &Playlist, share: Share) -> El {
    let scheme = &look.scheme;
    let fill = scheme.surface_container;
    let on = match share {
        Share::None => Some(false),
        Share::Some => None,
        Share::All => Some(true),
    };
    let count = format!("{} of {} chosen", playlist.selected, playlist.entries.len());
    let press = if share == Share::All {
        "Choose none"
    } else {
        "Choose all"
    };
    let corner = look.corner();
    let bar = rune::row()
        .key("all")
        .w_full()
        .h(56.0)
        .px(PAD)
        .gap(16.0)
        .items_center()
        .corners([corner, corner, shape::EXTRA_SMALL, shape::EXTRA_SMALL])
        .fill(fill)
        .hover_fill(state::layer(fill, scheme.on_surface, state::HOVER))
        .press_fill(state::layer(fill, scheme.on_surface, state::PRESSED))
        .focus_ring(RING[0], -RING[0], scheme.primary)
        .role("checkbox")
        .label(format!("{count} {press}"))
        .focusable(true)
        .press_on_return()
        .on_press(move |state: &mut State| state.send(share.press()))
        .child(check(look, on))
        .child(line(&*count, type_scale::TITLE_SMALL, scheme.on_surface))
        // Not at the end: what says how far the downloads are floats there.
        .child(line(press, type_scale::LABEL_LARGE, scheme.primary));
    let bar = match on {
        Some(on) => bar.checked(on),
        None => bar.checked_mixed(),
    };
    // Rows go by above it only where the top of the page has faded out.
    rune::col().w_full().sticky_top(8.0).pb(2.0).child(bar)
}

fn row(state: &State, look: &Look, entry: &Entry, last: bool) -> El {
    let scheme = &look.scheme;
    let fill = scheme.surface_container_low;
    let quiet = scheme.on_surface_variant;
    let index = entry.index;
    // What is seen, in its order, so that the row can be called by any part of it.
    let spoken = [
        &*index.to_string(),
        &entry.title,
        &entry.creator,
        &entry.duration,
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" ");
    let ink = if entry.selected {
        scheme.on_surface
    } else {
        quiet
    };
    let mut said =
        rune::col()
            .min_w(0.0)
            .grow(1.0)
            .child(name(&entry.title, type_scale::BODY_LARGE, ink));
    if !entry.creator.is_empty() {
        said = said.child(name(&entry.creator, type_scale::BODY_SMALL, quiet));
    }
    let high = if look.compact { 32.0 } else { 40.0 };
    let wide = (high * 16.0 / 9.0_f32).round();
    let bottom = if last {
        look.corner()
    } else {
        shape::EXTRA_SMALL
    };
    rune::row()
        .key(key(index))
        .w_full()
        .h(height(look))
        .px(PAD)
        .gap(12.0)
        .items_center()
        .corners([shape::EXTRA_SMALL, shape::EXTRA_SMALL, bottom, bottom])
        .fill(fill)
        .hover_fill(state::layer(fill, scheme.on_surface, state::HOVER))
        .press_fill(state::layer(fill, scheme.on_surface, state::PRESSED))
        .focus_ring(RING[0], -RING[0], scheme.primary)
        .role("option")
        .label(spoken)
        .checked(entry.selected)
        .focusable(true)
        .press_on_return()
        .on_press(move |state: &mut State, tx: &mut Tx| {
            let core = std::sync::Arc::clone(&state.core.draft);
            if let Some(playlist) = &core.playlist
                && let Some(msg) =
                    state
                        .pages
                        .anchor
                        .press(&playlist.entries, index, tx.mods().shift)
            {
                state.send(msg);
            }
        })
        .child(check(look, Some(entry.selected)))
        .child(
            line(index.to_string(), type_scale::BODY_SMALL, quiet)
                .w(32.0)
                .align(Align::End),
        )
        .child(thumbnail(
            state,
            look,
            &entry.thumbnail,
            [wide, high],
            state.core.draft.options.mode,
        ))
        .child(said)
        .child(line(&*entry.duration, type_scale::BODY_SMALL, quiet))
}
