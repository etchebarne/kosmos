//! Workspaces, their panes and tabs, and the dialogs that open folders and threads.

mod activity_mark;
mod element_key;
mod folder_browser;
mod folder_suggestions;
mod minute_clock;
mod no_workspace;
mod open_folder;
mod pane;
mod pane_tab;
mod pane_tab_strip;
mod pane_tree;
mod shortcuts;
mod tab_content;
mod tab_drag;
mod tab_flight;
mod thread_picker;
mod thread_presentation;
mod workspace_bar;
mod workspace_icon;
mod workspace_identity;

use kosmos_app::Kosmos;
use kosmos_contracts::active_workspace;
use kosmos_design::Design;
use rune::{Cx, El, KeyEvent, Tx, col};

pub use activity_mark::{activity_mark, activity_of};
pub use folder_browser::FolderBrowser;
pub use open_folder::pick_workspace;
pub use pane_tree::PaneResize;
pub use tab_drag::{PaneDrop, StripDrop, TabDrag};
pub use thread_picker::ThreadPickerView;
pub use thread_presentation::{ThreadActivity, format_age, in_folder, matches_query, pickable_threads, thread_activity};
pub use workspace_bar::WorkspaceBarView;
pub use workspace_icon::workspace_icon;
pub use workspace_identity::{identity_hue, monogram};

/// The title bar: one square tab per workspace, centered, clear of the window's own buttons.
pub fn workspace_bar(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    workspace_bar::workspace_bar(state, cx, design, layer)
}

/// The workspace in view as its panes, or the offer to open one when there is none.
pub fn workspace_area(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    let area = col().key("workspace-area").w_full().grow(1.0).min_h(0.0);
    match active_workspace(&state.workspaces.snapshot) {
        Some(workspace) => area.child(pane_tree::workspace_view(state, cx, design, layer, workspace)),
        // Until the server has answered, an empty window doesn't offer to open a folder.
        None if state.workspaces.loaded => area.child(no_workspace::no_workspace(state, design)),
        None => area,
    }
}

/// The thread picker and the folder browser, each mounted only while open.
pub fn dialogs(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) {
    thread_picker::thread_picker(state, cx, design, layer);
    folder_browser::folder_browser(state, design, layer);
}

/// Ctrl+T or N for a new thread, P to resume one, W to close the tab, \ to split, O to open a folder.
pub fn on_shortcut(state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx) -> bool {
    shortcuts::on_shortcut(state, event, tx)
}
