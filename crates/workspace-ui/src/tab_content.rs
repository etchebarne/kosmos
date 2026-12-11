use kosmos_app::{Kosmos, PaneContext};
use kosmos_contracts::{Tab, Workspace};
use kosmos_design::Design;
use rune::{Cx, El};

/// What a tab shows, by its kind.
pub fn tab_content(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, tab: &Tab, workspace: &Workspace, pane: PaneContext) -> El {
    match tab {
        Tab::Thread { thread_id, .. } => kosmos_chat::thread_view(state, cx, design, layer, thread_id, pane),
        Tab::NewThread { id } => kosmos_chat::new_thread_view(state, cx, design, layer, id, workspace, pane),
    }
}
