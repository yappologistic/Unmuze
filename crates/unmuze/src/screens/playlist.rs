//! The items of a playlist, and which of them are wanted.

use rune::{Align, El, GrowthSpec, KeyEvent, Tx};
use unmuze_link::protocol::{Draft, Entry, Msg, Options, Playlist};

use super::download::{APART, is_wide, known, narrower, page};
use super::names::{name, title};
use super::options::{folded, folder, folder_name, foot, format, further, pressed, result, toggle};
use super::pick::Share;
use super::table::{figures, picture};
use crate::app::State;
use crate::theme::Look;
use crate::type_scale;
use crate::widgets::{OUT, check, hairline, line, thumbnail};

/// From this height of the window on, all choices fit beside the list.
const TALL: f32 = 700.0;
/// The key of the list of items.
const LIST: &str = "entries";

pub(super) fn view(state: &State, look: &Look, draft: &Draft) -> El {
    let Some(playlist) = &draft.playlist else {
        return rune::el();
    };
    let options = &draft.options;
    let wide = is_wide(look);
    let count = playlist.entries.len().to_string();
    let facts = [
        ("Items", &*count),
        ("Length", &*playlist.duration),
        ("Source", &*draft.platform_label),
    ];
    let known = known(look, &playlist.creator, &facts);
    let form = || {
        rune::col()
            .key("choices")
            .gap(16.0)
            .child(format(look, options))
            .child(hairline(look))
            .child(place(look, options))
            .child(hairline(look))
            .child(further(state, look, options).mt(-8.0))
    };
    let list = list(look, playlist);
    // Over the list, and always in sight.
    let picks = || all(look, playlist);
    let content = if wide {
        // They stay in sight beside a long list, if all of them fit into the window.
        let stays = !state.pages.further && look.height >= TALL;
        // Close to the name, which stands in the row above.
        let form = rune::col()
            .w(narrower(look))
            .mt(-8.0)
            .gap(16.0)
            .child(known)
            .child(form().w_full());
        rune::row()
            .w_full()
            .gap(APART)
            .items_start()
            .child(list.min_w(0.0).grow(1.0))
            .child(if stays { form.sticky_top(0.0) } else { form })
    } else {
        // The items are what the page is about, and would begin below the window. Without a folder
        // nothing can start, and then the choices are open.
        let open = state.pages.choices || options.output_dir.is_empty();
        let now = match folder_name(&options.output_dir) {
            "" => result(options),
            folder => format!("{} to {folder}", result(options)),
        };
        let choices = folded(
            look,
            ["form", "Format and folder", &now],
            open,
            |pages| pages.choices = !pages.choices,
            || form().w_full().pt(4.0).pb(8.0),
        );
        // As wide as the fill of a row under the pointer, which goes below it.
        let picks = rune::row()
            .mx(-OUT)
            .px(OUT)
            .fill(look.sheet())
            .sticky_top(0.0)
            .child(picks());
        rune::col()
            .w_full()
            .gap(12.0)
            .child(heading(look, playlist, 2))
            .child(known.mt(-12.0))
            .child(choices)
            .child(rune::col().w_full().gap(8.0).child(picks).child(list))
    };
    page(
        state,
        look,
        wide.then(picks),
        foot(look, draft),
        content.key("found"),
    )
}

fn heading(look: &Look, playlist: &Playlist, lines: usize) -> El {
    let ink = look.scheme.on_surface;
    title(&playlist.title, type_scale::TITLE, ink, lines)
}

fn place(look: &Look, options: &Options) -> El {
    rune::col()
        .w_full()
        .gap(8.0)
        .child(folder(look, options, false))
        .child(toggle(
            look,
            "own-folder",
            ["A folder of its own", "Named after the playlist."],
            options.playlist_folder,
            None,
            |on| Msg::SetPlaylistFolder { on },
        ))
}

fn list(look: &Look, playlist: &Playlist) -> El {
    let entries = playlist.entries.len();
    let rows = rune::col()
        .key(LIST)
        .w_full()
        .role("listbox")
        .label("Items of the playlist")
        .focus_group()
        .growth(GrowthSpec::default())
        .virtual_rows(
            entries,
            look.row(),
            |state: &State, at| {
                entry_at(state, at)
                    .map_or_default(|entry| key(entry.index))
                    .into()
            },
            |state: &State, at| {
                let look = state.look();
                entry_at(state, at).map_or_else(rune::el, |entry| row(state, &look, entry))
            },
        );
    rune::col()
        .on_key(|state: &mut State, event: &KeyEvent, _: &mut Tx| {
            let all = event.is_command('a');
            if all {
                state.send(Msg::SelectAll { on: true });
            }
            all
        })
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

/// The box for all of them, in the row of controls over the list.
fn all(look: &Look, playlist: &Playlist) -> El {
    let scheme = &look.scheme;
    let share = Share::of(playlist.selected, playlist.entries.len());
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
    let bar = pressed(look, look.row_line(), false)
        .key("all")
        .role("checkbox")
        .label(format!("{count} {press}"))
        .on_press(move |state: &mut State| state.send(share.press()))
        .child(check(look, on))
        .child(
            line(&*count, type_scale::TEXT, scheme.on_surface)
                .min_w(0.0)
                .grow(1.0),
        )
        .child(line(press, type_scale::LABEL, scheme.on_surface).nowrap());
    let bar = match on {
        Some(on) => bar.checked(on),
        None => bar.checked_mixed(),
    };
    // As wide as the list below it, with the name of the playlist over the choices.
    let beside = is_wide(look).then(|| heading(look, playlist, 1).w(narrower(look)));
    rune::row()
        .w_full()
        .gap(APART)
        .items_center()
        .child(bar.min_w(0.0).grow(1.0))
        .children(beside)
}

fn row(state: &State, look: &Look, entry: &Entry) -> El {
    let scheme = &look.scheme;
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
            .child(name(&entry.title, type_scale::TEXT, ink));
    if !entry.creator.is_empty() {
        said = said.child(name(&entry.creator, type_scale::META, quiet));
    }
    pressed(look, look.row(), false)
        .key(key(index))
        .role("option")
        .label(spoken)
        .checked(entry.selected)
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
            line(index.to_string(), figures(type_scale::META), quiet)
                .w(28.0)
                .align(Align::End),
        )
        .child(thumbnail(
            state,
            look,
            &entry.thumbnail,
            picture(look),
            state.core.draft.options.mode,
        ))
        .child(said)
        .child(line(&*entry.duration, figures(type_scale::META), quiet).nowrap())
}
