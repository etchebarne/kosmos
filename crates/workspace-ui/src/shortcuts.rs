use kosmos_app::Kosmos;
use kosmos_app::workspace_commands::{close_active_tab, new_thread_tab, open_new_thread, split_pane};
use kosmos_contracts::{PaneEdge, active_workspace};
use rune::{Key, KeyEvent, Tx};

use crate::open_folder::pick_workspace;

/// Splits the pane with focus to the right, with a new thread in the new one.
fn split_right(state: &mut Kosmos) {
    let focused = active_workspace(&state.workspaces.snapshot).map(|workspace| workspace.layout.active_pane_id.clone());
    if let Some(pane_id) = focused {
        split_pane(state, &pane_id, PaneEdge::Right, new_thread_tab());
    }
}

/// The letter of a Ctrl+key (Cmd+key on macOS) chord with nothing else held, the way desktop apps bind their commands.
fn command(event: &KeyEvent) -> Option<char> {
    match event.key {
        Key::Command(letter) if !event.mods.alt && !event.mods.shift => Some(letter),
        _ => None,
    }
}

pub fn on_shortcut(state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx) -> bool {
    if state.onboarding.completed != Some(true) {
        return false;
    }
    match command(event) {
        Some('t' | 'n') => open_new_thread(state, None),
        Some('p') => state.thread_picker.show(None),
        Some('w') => close_active_tab(state, tx),
        Some('o') => pick_workspace(state, tx),
        Some('\\') => split_right(state),
        _ => return false,
    }
    true
}
