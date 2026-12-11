//! What each composer's views remember between frames: its editor, and what is open in it.

use std::collections::HashMap;

use kosmos_app::Kosmos;
use kosmos_app::stores::drafts;
use rune::{TextEdit, Tx};

use crate::prompt_editor::{caret_context, prompt_edit, prompt_text};
use crate::prompt_history::Recalled;
use crate::slash_commands::slash_query;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OpenMenu {
    Model,
    Access,
}

#[derive(Default)]
pub(crate) struct ComposerView {
    pub edit: TextEdit,
    /// The draft is the source of truth; this is the last text the editor itself wrote to it.
    pub written: String,
    pub drag_over: bool,
    /// The user turned the offered compaction down for this message.
    pub keep_history: bool,
    pub recalled: Option<Recalled>,
    pub open_menu: Option<OpenMenu>,
    /// Escape closed the command list, until the command is typed away.
    pub slash_dismissed: bool,
    pub slash_active: usize,
    pub model_search: TextEdit,
    pub model_active: usize,
}

#[derive(Default)]
pub(crate) struct Composers {
    views: HashMap<String, ComposerView>,
    /// Ctrl or ⌘ is down right now, the key that flips what a follow-up message does.
    pub alternate: bool,
    /// The composer in the pane with focus, which takes typing that lands nowhere else.
    pub typing_target: Option<String>,
}

pub(crate) fn composers(state: &Kosmos) -> Option<&Composers> {
    state.features.get::<Composers>()
}

pub(crate) fn view<'a>(state: &'a Kosmos, draft_key: &str) -> Option<&'a ComposerView> {
    composers(state)?.views.get(draft_key)
}

pub(crate) fn view_mut<'a>(state: &'a mut Kosmos, draft_key: &str) -> &'a mut ComposerView {
    state.features.get_mut::<Composers>().views.entry(draft_key.to_owned()).or_default()
}

pub(crate) fn draft_text<'a>(state: &'a Kosmos, draft_key: &str) -> &'a str {
    state.drafts.get(draft_key).map_or("", |draft| draft.text.as_str())
}

/// The composer's view state with its editor showing the draft: one the host restored (a failed
/// send, a queued message brought back) replaces what the editor held.
pub(crate) fn synced<'a>(state: &'a mut Kosmos, draft_key: &str) -> &'a mut ComposerView {
    let stale = view(state, draft_key).is_none_or(|view| view.written != draft_text(state, draft_key));
    if stale {
        let text = draft_text(state, draft_key).to_owned();
        let view = view_mut(state, draft_key);
        view.edit = focused_as(prompt_edit(&text), view.edit.focused);
        view.written = text;
        (view.slash_dismissed, view.slash_active) = (false, 0);
    }
    view_mut(state, draft_key)
}

/// The editor as a frame draws it, which can't write the state: the stored one while it matches the draft.
pub(crate) fn shown_editor(state: &Kosmos, draft_key: &str) -> TextEdit {
    let text = draft_text(state, draft_key);
    match view(state, draft_key) {
        Some(view) if view.written == text => view.edit.clone(),
        stale => focused_as(prompt_edit(text), stale.is_some_and(|view| view.edit.focused)),
    }
}

fn focused_as(mut edit: TextEdit, focused: bool) -> TextEdit {
    edit.focused = focused;
    edit
}

/// Writes what the editor holds to the draft, after any edit to it.
pub(crate) fn commit(state: &mut Kosmos, tx: &mut Tx, draft_key: &str) {
    let view = view_mut(state, draft_key);
    let text = prompt_text(&view.edit);
    view.written.clone_from(&text);
    view.slash_active = 0;
    if typed_command(&view.edit).is_none() {
        view.slash_dismissed = false;
    }
    drafts::set_text(state, tx, draft_key, text);
}

/// The command being typed at the caret, without its slash.
pub(crate) fn typed_command(edit: &TextEdit) -> Option<String> {
    let caret = caret_context(edit).filter(|caret| caret.collapsed)?;
    slash_query(&caret.before).map(str::to_owned)
}

/// An element key for one part of one composer. Keys are paths, so the draft key's own slashes can't stay.
pub(crate) fn part_key(part: &str, draft_key: &str) -> String {
    format!("composer-{part}:{}", draft_key.replace('/', "_"))
}

pub(crate) fn editor_key(draft_key: &str) -> String {
    part_key("editor", draft_key)
}
