use serde::{Deserialize, Serialize};

use crate::event::define_event;
use crate::layout::{Layout, LayoutEdit, apply_layout_edit, place};
use crate::method::{NoParams, NoResult, define_method};

/// A folder to work in, and how its tabs were left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Workspace {
    pub path: String,
    pub name: String,
    pub layout: Layout,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspacesSnapshot {
    /// In the order of their tabs.
    pub workspaces: Vec<Workspace>,
    /// Null only while there are none.
    pub active_path: Option<String>,
}

/// One change to the workspaces that needs nothing from the disk, so a client can make it at once and
/// let the server's snapshot confirm it. Like layout edits, each is the same applied once or twice.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum WorkspacesChange {
    Activate { path: String },
    Move { path: String, index: u64 },
    /// Forgets the workspace and its tabs; the folder and its threads stay.
    Close { path: String },
    Edit { path: String, edit: LayoutEdit },
}

impl WorkspacesChange {
    /// The workspace the change is about.
    pub fn path(&self) -> &str {
        match self {
            Self::Activate { path } | Self::Move { path, .. } | Self::Close { path } | Self::Edit { path, .. } => path,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspacesOpenParams {
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspacesChangeParams {
    pub change: WorkspacesChange,
}

define_method!(WorkspacesGetMethod, "workspaces.get", NoParams => WorkspacesSnapshot);
define_method!(
    /// Opens a folder on the server's machine as a workspace and switches to it; one already open is switched to.
    WorkspacesOpenMethod, "workspaces.open", WorkspacesOpenParams => Workspace
);
define_method!(WorkspacesChangeMethod, "workspaces.change", WorkspacesChangeParams => NoResult);

define_event!(WorkspacesChangedEvent, "workspaces.changed", WorkspacesSnapshot);

/// The snapshot with the change applied; the single definition of what each change means.
pub fn apply_workspaces_change(snapshot: &WorkspacesSnapshot, change: &WorkspacesChange) -> WorkspacesSnapshot {
    let Some(index) = snapshot.workspaces.iter().position(|workspace| workspace.path == change.path()) else { return snapshot.clone() };
    match change {
        WorkspacesChange::Activate { path } => WorkspacesSnapshot { active_path: Some(path.clone()), ..snapshot.clone() },
        WorkspacesChange::Move { index: to, .. } => WorkspacesSnapshot { workspaces: moved(&snapshot.workspaces, index, *to), ..snapshot.clone() },
        WorkspacesChange::Close { .. } => close_workspace(snapshot, index),
        WorkspacesChange::Edit { edit, .. } => WorkspacesSnapshot { workspaces: edited(&snapshot.workspaces, index, edit), ..snapshot.clone() },
    }
}

fn moved(workspaces: &[Workspace], from: usize, to: u64) -> Vec<Workspace> {
    let mut next = workspaces.to_vec();
    let workspace = next.remove(from);
    next.insert(place(to, next.len()), workspace);
    next
}

fn edited(workspaces: &[Workspace], index: usize, edit: &LayoutEdit) -> Vec<Workspace> {
    let mut next = workspaces.to_vec();
    next[index].layout = apply_layout_edit(&next[index].layout, edit);
    next
}

/// Without the workspace at `index`; the one beside it takes over if it was active, the one after first.
fn close_workspace(snapshot: &WorkspacesSnapshot, index: usize) -> WorkspacesSnapshot {
    let mut workspaces = snapshot.workspaces.clone();
    let closed = workspaces.remove(index);
    if snapshot.active_path.as_deref() != Some(&closed.path) {
        return WorkspacesSnapshot { workspaces, active_path: snapshot.active_path.clone() };
    }
    let before = index.checked_sub(1).and_then(|before| workspaces.get(before));
    let active_path = workspaces.get(index).or(before).map(|workspace| workspace.path.clone());
    WorkspacesSnapshot { workspaces, active_path }
}

/// The workspace in view.
pub fn active_workspace(snapshot: &WorkspacesSnapshot) -> Option<&Workspace> {
    snapshot.workspaces.iter().find(|workspace| Some(workspace.path.as_str()) == snapshot.active_path.as_deref())
}
