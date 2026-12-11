//! The keys the composer takes before its editor does.

use kosmos_app::Kosmos;
use kosmos_app::stores::drafts;
use rune::{Key, KeyEvent, Tx};

use crate::prompt_editor::caret_context;
use crate::prompt_history::{HistoryKey, Step, recall};
use crate::primary_action::PrimaryAction;
use crate::sending::{act, is_alternate, note_alternate};
use crate::slash_menu;
use crate::told::{Told, standing};
use crate::view_state::{commit, synced};

/// True when the key was the composer's, so the editor never sees it.
pub(crate) fn key_down(state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx, told: &Told) -> bool {
    note_alternate(state, is_alternate(event.mods));
    if slash_menu::takes(state, told, event) {
        return slash_menu::key_down(state, tx, told, event);
    }
    match event.key {
        Key::Up if event.mods.alt && at_very_start(state, told) => edit_queued(state, tx, told),
        Key::Up => recall_prompt(state, tx, told, event, Step::Up),
        Key::Down => recall_prompt(state, tx, told, event, Step::Down),
        Key::Enter if !tx.key_repeat() => enter(state, tx, told, event),
        _ => false,
    }
}

fn at_very_start(state: &mut Kosmos, told: &Told) -> bool {
    caret_context(&synced(state, &told.draft_key).edit).is_some_and(|caret| caret.before.is_empty())
}

fn edit_queued(state: &mut Kosmos, tx: &mut Tx, told: &Told) -> bool {
    let Some(edit_queued) = told.actions.edit_queued else { return false };
    edit_queued(state, tx, &told.host);
    true
}

fn recall_prompt(state: &mut Kosmos, tx: &mut Tx, told: &Told, event: &KeyEvent, step: Step) -> bool {
    let only_text = state.drafts.get(&told.draft_key).is_none_or(|draft| draft.sent_attachments().is_empty());
    let view = synced(state, &told.draft_key);
    let caret = caret_context(&view.edit);
    let mods = event.mods;
    let key = HistoryKey {
        step,
        modified: mods.alt || mods.ctrl || mods.cmd || mods.logo || mods.shift,
        prompts: &told.prompts,
        text: &view.written,
        enabled: only_text && told.answer.is_none(),
        caret: caret.as_ref(),
    };
    let Some(prompt) = recall(&mut view.recalled, key) else { return false };
    drafts::set_text(state, tx, &told.draft_key, prompt);
    true
}

/// Enter sends, Shift+Enter is the editor's new line, Ctrl+Shift+Enter hurries the queue, and
/// Alt+Enter is a new line too.
fn enter(state: &mut Kosmos, tx: &mut Tx, told: &Told, event: &KeyEvent) -> bool {
    let mods = event.mods;
    if mods.shift && !is_alternate(mods) {
        return false;
    }
    if mods.shift {
        send_queued_now(state, tx, told);
    } else if mods.alt {
        new_line(state, tx, told);
    } else if standing(state, told, is_alternate(mods)).is_some_and(|standing| standing.action != PrimaryAction::Stop) {
        // Enter never stops a turn; that takes the button.
        act(state, tx, told, is_alternate(mods));
    }
    true
}

fn send_queued_now(state: &mut Kosmos, tx: &mut Tx, told: &Told) {
    if let Some(send_queued_now) = told.actions.send_queued_now {
        send_queued_now(state, tx, &told.host);
    }
}

fn new_line(state: &mut Kosmos, tx: &mut Tx, told: &Told) {
    synced(state, &told.draft_key).edit.insert("\n");
    commit(state, tx, &told.draft_key);
}
