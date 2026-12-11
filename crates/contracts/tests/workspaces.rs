//! `packages/contracts/tests/layout.test.ts`, "workspaces changes", case for case.

use kosmos_contracts::*;

fn workspace(path: &str) -> Workspace {
    let layout = single_pane_layout(&format!("{path}-p"), Tab::NewThread { id: format!("{path}-t") });
    Workspace { path: path.to_owned(), name: path.to_owned(), layout }
}

fn snapshot(active_path: &str) -> WorkspacesSnapshot {
    WorkspacesSnapshot { workspaces: vec![workspace("a"), workspace("b"), workspace("c")], active_path: Some(active_path.to_owned()) }
}

fn close(path: &str) -> WorkspacesChange {
    WorkspacesChange::Close { path: path.to_owned() }
}

fn move_to(path: &str, index: u64) -> WorkspacesChange {
    WorkspacesChange::Move { path: path.to_owned(), index }
}

fn paths(snapshot: &WorkspacesSnapshot) -> Vec<&str> {
    snapshot.workspaces.iter().map(|workspace| workspace.path.as_str()).collect()
}

#[test]
fn closing_the_active_workspace_hands_focus_to_the_next_else_the_previous() {
    assert_eq!(apply_workspaces_change(&snapshot("b"), &close("b")).active_path.as_deref(), Some("c"));
    assert_eq!(apply_workspaces_change(&snapshot("c"), &close("c")).active_path.as_deref(), Some("b"));
    let only = WorkspacesSnapshot { workspaces: vec![workspace("a")], active_path: Some("a".to_owned()) };
    assert_eq!(apply_workspaces_change(&only, &close("a")), WorkspacesSnapshot { workspaces: vec![], active_path: None });
}

#[test]
fn a_workspace_moves_to_its_new_place() {
    assert_eq!(paths(&apply_workspaces_change(&snapshot("b"), &move_to("a", 2))), ["b", "c", "a"]);
    assert_eq!(paths(&apply_workspaces_change(&snapshot("b"), &move_to("c", 0))), ["c", "a", "b"]);
}

// Not in the TypeScript suite: `toSpliced` takes any index past the end for the end.
#[test]
fn a_workspace_moved_past_the_end_goes_last() {
    assert_eq!(paths(&apply_workspaces_change(&snapshot("b"), &move_to("a", u64::MAX))), ["b", "c", "a"]);
}

#[test]
fn an_edit_changes_only_its_own_workspaces_layout() {
    let before = snapshot("b");
    let edit = LayoutEdit::Close { tab_id: "a-t".to_owned() };
    let next = apply_workspaces_change(&before, &WorkspacesChange::Edit { path: "a".to_owned(), edit });
    assert_eq!(layout_panes(&next.workspaces[0].layout.root)[0].tabs, []);
    assert_eq!(next.workspaces[1], before.workspaces[1]);
}

#[test]
fn a_change_to_a_workspace_that_isnt_open_changes_nothing() {
    let before = snapshot("b");
    assert_eq!(apply_workspaces_change(&before, &WorkspacesChange::Activate { path: "gone".to_owned() }), before);
}

#[test]
fn the_workspace_in_view_is_the_active_one() {
    assert_eq!(active_workspace(&snapshot("c")).map(|workspace| workspace.path.as_str()), Some("c"));
    assert_eq!(active_workspace(&WorkspacesSnapshot { workspaces: vec![workspace("a")], active_path: None }), None);
}
