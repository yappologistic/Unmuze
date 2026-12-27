//! The items of a playlist, and which of them are wanted.

use rune::{Align, El, KeyEvent, Tx};
use unmuze_link::protocol::{Draft, Entry, Msg, Playlist};

use super::Pages;
use super::download::{APART, form, is_wide, known, narrower, page};
use super::names::{names, spoken, title};
use super::options::{folded, folder, folder_name, foot, pressed, result, toggle};
use super::pick::share;
use super::table::{picture, rows};
use crate::app::State;
use crate::theme::Look;
use crate::type_scale::{self, figures};
use crate::widgets::{OUT, below, beside, check, ink, line, rest, thumbnail};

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
        let place = below(8.0).child(folder(look, options, false)).child(toggle(
            look,
            [
                "own-folder",
                "A folder of its own",
                "Named after the playlist.",
            ],
            options.playlist_folder,
            None,
            |on| Msg::SetPlaylistFolder { on },
        ));
        form(state, look, options, place).key("choices")
    };
    let list = list(look, playlist);
    // Over the list, and always in sight.
    let picks = || all(look, playlist);
    let content = if wide {
        // They stay in sight beside a long list, if all of them fit into the window.
        let stays = !state.pages.further && look.height >= TALL;
        // Close to the name, which stands in the row above.
        let form = below(16.0)
            .key("side")
            .w(narrower(look))
            .mt(-8.0)
            .child(known)
            .child(form());
        rune::row()
            .w_full()
            .gap(APART)
            .items_start()
            .child(rest(list).key("items"))
            .child(if stays { form.sticky_top(0.0) } else { form })
    } else {
        // The items are what the page is about, and would begin below the window. Without a folder
        // nothing can start, and then the choices are open.
        let open = state.pages.choices || options.output_dir.is_empty();
        let now = match folder_name(&options.output_dir) {
            "" => result(options),
            folder => format!("{} to {folder}", result(options)),
        };
        let words = ["form", "Format and folder", &now];
        let turn = |pages: &mut Pages| pages.choices = !pages.choices;
        let choices = folded(look, words, open, turn, || form().pt(4.0).pb(8.0));
        // As wide as the fill of a row under the pointer, which goes below it.
        let picks = rune::row()
            .mx(-OUT)
            .px(OUT)
            .fill(look.sheet())
            .sticky_top(0.0)
            .child(picks());
        below(12.0)
            .child(heading(look, playlist, 2).key("name"))
            .child(known.key("known").mt(-12.0))
            .child(choices.key("folded"))
            .child(below(8.0).key("items").child(picks).child(list))
    };
    let foot = foot(look, draft);
    page(state, look, wide.then(picks), foot, content.key("found"))
}

fn heading(look: &Look, playlist: &Playlist, lines: usize) -> El {
    let ink = look.scheme.on_surface;
    title(&playlist.title, type_scale::TITLE, ink, lines)
}

fn list(look: &Look, playlist: &Playlist) -> El {
    let entries = playlist.entries.len();
    let list = rune::col()
        .key(LIST)
        .role("listbox")
        .label("Items of the playlist")
        .focus_group();
    let rows = rows(
        list,
        Vec::from_iter(0..entries),
        look.row(),
        |state, at| entry_at(state, *at).map(|entry| key(entry.index)),
        |state, look, _, at| entry_at(state, *at).map(|entry| row(state, look, entry)),
    );
    let whole = rune::col().on_key(|state: &mut State, event: &KeyEvent, _: &mut Tx| {
        let all = event.is_command('a');
        if all {
            state.send(Msg::SelectAll { on: true });
        }
        all
    });
    whole.child(rows)
}

fn entries(draft: &Draft) -> &[Entry] {
    let playlist = draft.playlist.as_ref();
    playlist.map_or(&[], |playlist| &playlist.entries)
}

fn entry_at(state: &State, at: usize) -> Option<&Entry> {
    entries(&state.core.draft).get(at)
}

fn key(index: u32) -> String {
    format!("entry/{index}")
}

/// The box for all of them, in the row of controls over the list.
fn all(look: &Look, playlist: &Playlist) -> El {
    let scheme = &look.scheme;
    let (chosen, entries) = (playlist.selected, playlist.entries.len());
    let on = share(chosen, entries);
    let count = format!("{chosen} of {entries} chosen");
    // All of them, unless all are chosen already.
    let (turn, press) = match on {
        Some(true) => (false, "Choose none"),
        _ => (true, "Choose all"),
    };
    let bar = rest(pressed(look, look.row_line(), false))
        .key("all")
        .role("checkbox")
        .label(format!("{count} {press}"))
        .on_press(move |state: &mut State| state.send(Msg::SelectAll { on: turn }))
        .child(check(look, on))
        .child(rest(line(count, type_scale::TEXT, scheme.on_surface)))
        .child(line(press, type_scale::LABEL, scheme.on_surface).nowrap());
    let bar = match on {
        Some(on) => bar.checked(on),
        None => bar.checked_mixed(),
    };
    // As wide as the list below it, with the name of the playlist over the choices.
    let name = is_wide(look).then(|| heading(look, playlist, 1).w(narrower(look)));
    beside(APART).w_full().child(bar).children(name)
}

fn row(state: &State, look: &Look, entry: &Entry) -> El {
    let scheme = &look.scheme;
    let quiet = scheme.on_surface_variant;
    let index = entry.index;
    // What is seen, in its order, so that the row can be called by any part of it.
    let number = index.to_string();
    let words = [&*number, &entry.title, &entry.creator, &entry.duration];
    let ink = ink(look, entry.selected);
    let mode = state.core.draft.options.mode;
    let small = figures(type_scale::META);
    pressed(look, look.row(), false)
        .key(key(index))
        .role("option")
        .label(spoken(&words))
        .checked(entry.selected)
        .on_press(move |state: &mut State, tx: &mut Tx| {
            let draft = std::sync::Arc::clone(&state.core.draft);
            let shift = tx.mods().shift;
            if let Some(msg) = state.pages.anchor.press(entries(&draft), index, shift) {
                state.send(msg);
            }
        })
        .child(check(look, Some(entry.selected)))
        .child(line(&*number, small, quiet).w(28.0).align(Align::End))
        .child(thumbnail(
            state,
            look,
            &entry.thumbnail,
            picture(look),
            mode,
        ))
        .child(names(&entry.title, ink, &entry.creator, quiet))
        .child(line(&*entry.duration, small, quiet).nowrap())
}
