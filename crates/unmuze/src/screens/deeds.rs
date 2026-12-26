//! What can be done with one file: the same in a row of the queue and of the library.

use rune::{El, Icon, Key, KeyEvent, Tx};
use unmuze_link::protocol::Msg;

use super::more::Action;
use crate::app::State;
use crate::icons;
use crate::theme::Look;
use crate::widgets::{Button, Kind};

pub(super) struct Deeds<'a> {
    look: &'a Look,
    id: &'a str,
    /// Its place in the order of Tab, and that of its buttons.
    pub(super) tab: i32,
}

impl<'a> Deeds<'a> {
    pub(super) fn new(look: &'a Look, id: &'a str, tab: i32) -> Self {
        Self { look, id, tab }
    }

    /// The key of its button called `name`.
    pub(super) fn key(&self, name: &str) -> String {
        format!("{name}/{}", self.id)
    }

    pub(super) fn send(&self, msg: fn(String) -> Msg) -> impl Fn(&mut State) + Clone + 'static {
        let id = self.id.to_owned();
        move |state: &mut State| state.send(msg(id.clone()))
    }

    pub(super) fn button(
        &self,
        name: &str,
        label: &str,
        kind: Kind,
        press: impl Fn(&mut State) + 'static,
    ) -> El {
        Button::new(self.look, self.key(name), label)
            .kind(kind)
            .on_press(press)
            .tab_index(self.tab)
    }

    /// The buttons that are seen while the pointer or the keyboard is on the row. The menu has them
    /// too, for fingers, which hover over nothing.
    pub(super) fn buttons(&self, kind: Kind) -> [El; 2] {
        let open = self.send(|id| Msg::OpenFile { id });
        let folder = self.send(|id| Msg::OpenFolder { id });
        let sign = Button::sign(
            self.look,
            self.key("folder"),
            &icons::FOLDER_OPEN,
            "Show in folder",
        );
        let folder = sign.kind(kind).on_press(folder).tab_index(self.tab);
        [self.button("open", "Open", kind, open), folder]
            .map(|button| button.group_opacity(0.0, 1.0))
    }

    /// A line of the menu.
    pub(super) fn line(
        &self,
        icon: &'static Icon,
        label: &'static str,
        msg: fn(String) -> Msg,
    ) -> Action {
        Action::new(icon, label, self.send(msg))
    }

    /// The lines of the menu for a file that is there.
    pub(super) fn lines(&self) -> Vec<Action> {
        vec![
            self.line(&icons::EXTERNAL_LINK, "Open", |id| Msg::OpenFile { id }),
            self.line(&icons::FOLDER_OPEN, "Show in folder", |id| {
                Msg::OpenFolder { id }
            }),
        ]
    }

    pub(super) fn copy_path(&self) -> Action {
        self.line(&icons::COPY, "Copy path", |id| Msg::CopyPath { id })
    }

    pub(super) fn copy_link(&self) -> Action {
        self.line(&icons::LINK, "Copy link", |id| Msg::CopySource { id })
    }

    pub(super) fn remove(&self, msg: fn(String) -> Msg) -> Action {
        self.line(&icons::X, "Remove from list", msg)
    }
}

/// Makes the row or tile `key` do `act` with a double click or with Return, and say so.
pub(super) fn opens(
    row: El,
    key: &str,
    says: &str,
    act: impl Fn(&mut State) + Clone + 'static,
) -> El {
    let (clicked, own) = (act.clone(), key.to_owned());
    row.key(key)
        .hover_group()
        .focusable(true)
        .description(says)
        .on_double_press(move |state: &mut State| clicked(state))
        .on_key(move |state: &mut State, event: &KeyEvent, tx: &mut Tx| {
            // The buttons in the row have a Return of their own.
            let opens = event.key == Key::Enter && tx.focused() == Some(&*own);
            if opens {
                act(state);
            }
            opens
        })
}
