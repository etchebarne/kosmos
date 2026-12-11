use kosmos_contracts::{
    NoParams, Workspace, WorkspacesChange, WorkspacesChangeMethod, WorkspacesChangeParams, WorkspacesGetMethod, WorkspacesOpenMethod,
    WorkspacesOpenParams, WorkspacesSnapshot, apply_workspaces_change,
};
use rune::Tx;

use crate::Kosmos;

#[derive(Debug, Default)]
pub struct WorkspacesStore {
    /// The server's last word with this window's unconfirmed changes laid over it.
    pub snapshot: WorkspacesSnapshot,
    /// False until the first answer, so an empty window doesn't offer to open a folder before it knows.
    pub loaded: bool,
    confirmed: WorkspacesSnapshot,
    /// Sent and not yet answered; every change means the same applied twice, so one already in `confirmed` is harmless.
    pending: Vec<(u64, WorkspacesChange)>,
    next_change: u64,
}

impl WorkspacesStore {
    /// A store that has heard `snapshot` from the server, for a window with no server behind it: a preview or a test.
    pub fn confirmed(snapshot: WorkspacesSnapshot) -> WorkspacesStore {
        let mut store = WorkspacesStore { confirmed: snapshot, ..WorkspacesStore::default() };
        store.show();
        store
    }

    fn show(&mut self) {
        self.snapshot = self.pending.iter().fold(self.confirmed.clone(), |snapshot, (_, change)| apply_workspaces_change(&snapshot, change));
        self.loaded = true;
    }

    fn add(&mut self, change: WorkspacesChange) -> u64 {
        self.next_change += 1;
        self.pending.push((self.next_change, change));
        self.show();
        self.next_change
    }

    fn settle(&mut self, id: u64) {
        self.pending.retain(|(pending, _)| *pending != id);
        self.show();
    }
}

pub(crate) fn load(state: &mut Kosmos) {
    state.server.call::<WorkspacesGetMethod>(NoParams {}, |state, _, answer| {
        if let Ok(snapshot) = answer {
            adopt(state, snapshot);
        }
    });
}

pub(crate) fn adopt(state: &mut Kosmos, snapshot: WorkspacesSnapshot) {
    state.workspaces.confirmed = snapshot;
    state.workspaces.show();
}

/// Opens the folder as a workspace and switches to it; `then` hears None when it isn't one.
pub fn open(state: &mut Kosmos, path: String, then: impl FnOnce(&mut Kosmos, &mut Tx, Option<Workspace>) + Send + 'static) {
    state.server.call::<WorkspacesOpenMethod>(WorkspacesOpenParams { path }, |state, tx, answer| then(state, tx, answer.ok()));
}

/// Shows the change at once; the server's snapshot confirms it, or a reload puts things back.
pub fn change(state: &mut Kosmos, change: WorkspacesChange) {
    let id = state.workspaces.add(change.clone());
    // The server's snapshot arrives ahead of the answer, so by then `confirmed` holds the change.
    state.server.call::<WorkspacesChangeMethod>(WorkspacesChangeParams { change }, move |state, _, answer| {
        state.workspaces.settle(id);
        if answer.is_err() {
            load(state);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_contracts::{Tab, single_pane_layout};

    fn workspace(path: &str) -> Workspace {
        Workspace { path: path.into(), name: path.into(), layout: single_pane_layout("pane", Tab::NewThread { id: "tab".into() }) }
    }

    fn store() -> WorkspacesStore {
        let confirmed = WorkspacesSnapshot { workspaces: vec![workspace("/a"), workspace("/b")], active_path: Some("/a".into()) };
        let mut store = WorkspacesStore { confirmed, ..WorkspacesStore::default() };
        store.show();
        store
    }

    #[test]
    fn an_unanswered_change_stays_over_each_snapshot_the_server_sends() {
        let mut store = store();
        store.add(WorkspacesChange::Activate { path: "/b".into() });
        assert_eq!(store.snapshot.active_path.as_deref(), Some("/b"));
        store.confirmed = WorkspacesSnapshot { active_path: Some("/a".into()), ..store.confirmed.clone() };
        store.show();
        assert_eq!(store.snapshot.active_path.as_deref(), Some("/b"));
    }

    #[test]
    fn an_answered_change_gives_way_to_the_servers_word() {
        let mut store = store();
        let id = store.add(WorkspacesChange::Activate { path: "/b".into() });
        store.settle(id);
        assert_eq!(store.snapshot.active_path.as_deref(), Some("/a"));
    }
}
