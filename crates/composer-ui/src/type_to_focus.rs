//! Typing with nothing focused goes to the composer, and a paste with no target is handed over the
//! same way. Only the composer in the pane with focus takes them, so several open side by side
//! never compete.

use kosmos_app::Kosmos;
use rune::{ClipboardContent, El, Key, KeyEvent, Tx, el};

use crate::attachment_intake::{attach, clipboard_attachments};
use crate::view_state::{Composers, commit, composers, editor_key, synced};

/// Marks the composer's pane as focused or not. It mounts anew whenever that changes or another
/// draft takes the composer, which is when typing should start going to it.
pub(crate) fn pane_marker(draft_key: &str, pane_focused: bool) -> El {
    let key = draft_key.to_owned();
    el().key(format!("typing-target:{pane_focused}:{}", draft_key.replace('/', "_")))
        .absolute(0.0, 0.0)
        .a11y_hidden()
        .on_mount(move |state: &mut Kosmos, _: &mut Tx| if pane_focused { take_typing(state, &key) } else { leave_typing(state, &key) })
}

/// Whatever thread is opened, or whichever pane is turned to, typing goes to it.
pub(crate) fn take_typing(state: &mut Kosmos, draft_key: &str) {
    state.features.get_mut::<Composers>().typing_target = Some(draft_key.to_owned());
    focus_at_end(state, draft_key);
}

fn leave_typing(state: &mut Kosmos, draft_key: &str) {
    let composers = state.features.get_mut::<Composers>();
    if composers.typing_target.as_deref() == Some(draft_key) {
        composers.typing_target = None;
    }
}

fn focus_at_end(state: &mut Kosmos, draft_key: &str) {
    let edit = &mut synced(state, draft_key).edit;
    edit.focused = true;
    edit.set_caret(edit.text.len());
}

/// The character a key types on its own, when it is one the composer should take.
fn typed(event: &KeyEvent) -> Option<&str> {
    let Key::Text(text) = &event.key else { return None };
    let plain = !(event.mods.ctrl || event.mods.cmd || event.mods.alt || event.mods.logo);
    (plain && text.chars().count() == 1 && text != " ").then_some(text.as_str())
}

/// Runs `then` with the focused pane's composer, if nothing has focus and that composer is on screen.
fn with_free_target(state: &Kosmos, tx: &mut Tx, then: impl FnOnce(&mut Kosmos, &mut Tx, &str) + 'static) -> bool {
    let Some(target) = composers(state).and_then(|composers| composers.typing_target.clone()).filter(|_| tx.focused().is_none()) else { return false };
    tx.read_layout(editor_key(&target), move |state: &mut Kosmos, shown, tx| {
        if shown.is_some() {
            then(state, tx, &target);
        }
    });
    true
}

pub(crate) fn key_down(state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(character) = typed(event).map(str::to_owned) else { return false };
    with_free_target(state, tx, move |state, tx, target| insert_at_end(state, tx, target, &character))
}

fn insert_at_end(state: &mut Kosmos, tx: &mut Tx, draft_key: &str, text: &str) {
    focus_at_end(state, draft_key);
    synced(state, draft_key).edit.insert(text);
    commit(state, tx, draft_key);
}

pub(crate) fn paste(state: &mut Kosmos, content: &ClipboardContent, tx: &mut Tx) {
    let (files, text) = (clipboard_attachments(content), content.text().to_owned());
    with_free_target(state, tx, move |state, tx, target| {
        focus_at_end(state, target);
        if files.is_empty() {
            insert_at_end(state, tx, target, &text);
        } else {
            attach(state, tx, target, files);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::Mods;

    fn key(text: &str, mods: Mods) -> KeyEvent {
        KeyEvent { key: Key::Text(text.into()), mods }
    }

    #[test]
    fn a_plain_character_is_typing() {
        assert_eq!(typed(&key("a", Mods::default())), Some("a"));
        assert_eq!(typed(&key("A", Mods { shift: true, ..Mods::default() })), Some("A"));
        assert_eq!(typed(&key("é", Mods::default())), Some("é"));
    }

    #[test]
    fn a_space_a_shortcut_or_another_key_is_not() {
        assert_eq!(typed(&key(" ", Mods::default())), None);
        assert_eq!(typed(&key("a", Mods { ctrl: true, ..Mods::default() })), None);
        assert_eq!(typed(&key("a", Mods { alt: true, ..Mods::default() })), None);
        assert_eq!(typed(&KeyEvent { key: Key::Enter, mods: Mods::default() }), None);
    }
}
