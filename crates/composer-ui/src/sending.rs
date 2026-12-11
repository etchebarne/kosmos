//! The composer's one button, pressed: whatever it does right now.

use kosmos_app::Kosmos;
use kosmos_app::stores::drafts;
use kosmos_contracts::Message;
use rune::{Mods, Tx};

use crate::primary_action::PrimaryAction;
use crate::told::{Standing, Told, standing};
use crate::view_state::composers;

/// The key that flips what a follow-up message does: Ctrl, or ⌘ on a Mac.
pub(crate) fn is_alternate(mods: Mods) -> bool {
    mods.ctrl || mods.cmd
}

/// Whether the flipping key is down for a click, which may arrive with it already held: pressed
/// while another window had the keys.
pub(crate) fn pressed_with_alternate(state: &mut Kosmos, tx: &Tx) -> bool {
    note_alternate(state, is_alternate(tx.mods()));
    is_alternate(tx.mods())
}

/// Remembers whether the flipping key is down, from any key or click that says so.
pub(crate) fn note_alternate(state: &mut Kosmos, held: bool) {
    if composers(state).is_some_and(|composers| composers.alternate) != held {
        state.features.get_mut::<crate::view_state::Composers>().alternate = held;
    }
}

/// Does what the button says. `alternate` is whether the key or click that asked had the flipping key down.
pub(crate) fn act(state: &mut Kosmos, tx: &mut Tx, told: &Told, alternate: bool) {
    let Some(standing) = standing(state, told, alternate).filter(|standing| standing.enabled) else { return };
    match standing.action {
        PrimaryAction::Stop => (told.actions.stop)(state, tx, &told.host),
        PrimaryAction::Resume => resume(state, tx, told),
        PrimaryAction::Answer => answer(state, tx, told, standing.text),
        PrimaryAction::Send | PrimaryAction::Steer | PrimaryAction::Queue => send(state, tx, told, standing),
    }
}

fn resume(state: &mut Kosmos, tx: &mut Tx, told: &Told) {
    if let Some(resume) = told.actions.resume {
        resume(state, tx, &told.host);
    }
}

fn answer(state: &mut Kosmos, tx: &mut Tx, told: &Told, text: String) {
    if let Some(answer) = &told.answer {
        (answer.submit)(state, tx, &told.host, text);
    }
    drafts::clear(state, tx, &told.draft_key);
}

fn send(state: &mut Kosmos, tx: &mut Tx, told: &Told, standing: Standing) {
    let attachments = standing.attachments.into_iter().map(|attached| attached.attachment).collect();
    let message = Message { text: standing.text, attachments, selection: standing.selection };
    (told.actions.send)(state, tx, &told.host, message, standing.follow_up, standing.compact_first);
    drafts::clear(state, tx, &told.draft_key);
}
