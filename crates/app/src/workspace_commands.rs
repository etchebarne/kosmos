//! What the user does to the workspace in view, as layout edits. Ids for anything new are made
//! here, so the edit means the same to this window and to the server.

use kosmos_contracts::{LayoutEdit, PaneEdge, Tab, Workspace, WorkspacesChange, active_tab, active_workspace, find_pane};
use rune::Tx;
use uuid::Uuid;

use crate::Kosmos;
use crate::stores::drafts::{self, new_thread_draft};
use crate::stores::workspaces;

fn new_id() -> String {
    Uuid::new_v4().to_string()
}

fn workspace_in_view(state: &Kosmos) -> Option<&Workspace> {
    active_workspace(&state.workspaces.snapshot)
}

/// Edits the workspace in view.
pub fn edit_layout(state: &mut Kosmos, edit: LayoutEdit) {
    if let Some(path) = workspace_in_view(state).map(|workspace| workspace.path.clone()) {
        edit_workspace(state, path, edit);
    }
}

/// Edits that workspace, in view or not: work that finishes later lands where it began.
pub fn edit_workspace(state: &mut Kosmos, path: String, edit: LayoutEdit) {
    workspaces::change(state, WorkspacesChange::Edit { path, edit });
}

pub fn new_thread_tab() -> Tab {
    Tab::NewThread { id: new_id() }
}

/// Opens a new-thread tab in the pane, or in the active one.
pub fn open_new_thread(state: &mut Kosmos, pane_id: Option<String>) {
    edit_layout(state, LayoutEdit::Open { tab: new_thread_tab(), pane_id });
}

/// Shows the thread: where it's already open, or in the pane (the active one when None). A blank
/// new-thread tab in view there gives its place to it, as a browser's new tab does to the page opened.
pub fn open_thread(state: &mut Kosmos, thread_id: &str, pane_id: Option<String>) {
    let thread_id = thread_id.to_owned();
    let edit = match blank_tab_in_view(state, pane_id.as_deref()) {
        Some(tab_id) => LayoutEdit::Retarget { tab_id, thread_id },
        None => LayoutEdit::Open { tab: Tab::Thread { id: new_id(), thread_id }, pane_id },
    };
    edit_layout(state, edit);
}

/// The pane's tab in view, when it's a new thread nothing has been typed into.
fn blank_tab_in_view(state: &Kosmos, pane_id: Option<&str>) -> Option<String> {
    let workspace = workspace_in_view(state)?;
    let pane = find_pane(&workspace.layout, pane_id.unwrap_or(&workspace.layout.active_pane_id))?;
    let Tab::NewThread { id } = pane.tabs.iter().find(|candidate| Some(candidate.id()) == pane.active_tab_id.as_deref())? else { return None };
    let key = new_thread_draft(id);
    let untouched = state.drafts.get(&key).is_none() && !state.chats.starting.contains_key(&key);
    untouched.then(|| id.clone())
}

/// Puts the tab, moved or new, in a new pane on that edge of `pane_id`.
pub fn split_pane(state: &mut Kosmos, pane_id: &str, edge: PaneEdge, tab: Tab) {
    let edit = LayoutEdit::Split { tab, pane_id: pane_id.to_owned(), edge, new_pane_id: new_id(), split_id: new_id() };
    edit_layout(state, edit);
}

/// Closes the tab; what was typed into a thread never started goes with it.
pub fn close_tab(state: &mut Kosmos, tx: &mut Tx, tab: &Tab) {
    edit_layout(state, LayoutEdit::Close { tab_id: tab.id().to_owned() });
    if let Tab::NewThread { id } = tab {
        drafts::clear(state, tx, &new_thread_draft(id));
    }
}

pub fn close_active_tab(state: &mut Kosmos, tx: &mut Tx) {
    let tab = workspace_in_view(state).and_then(|workspace| active_tab(&workspace.layout)).cloned();
    if let Some(tab) = tab {
        close_tab(state, tx, &tab);
    }
}
