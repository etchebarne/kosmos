use kosmos_contracts::{NoParams, UsageGetMethod, UsageRefreshMethod, UsageRefreshParams, UsageSnapshot, UsageWatchMethod, UsageWatchParams};

use crate::Kosmos;

#[derive(Debug, Default)]
pub struct UsageStore {
    pub snapshot: UsageSnapshot,
}

/// A server that restarted has forgotten who is watching, so it is told again before it is read.
pub(crate) fn load(state: &mut Kosmos) {
    watch(state);
    state.server.call::<UsageGetMethod>(NoParams {}, |state, _, answer| {
        if let Ok(snapshot) = answer {
            state.usage.snapshot = snapshot;
        }
    });
}

/// Usage is polled only while someone can see it.
pub(crate) fn watch(state: &mut Kosmos) {
    state.server.tell::<UsageWatchMethod>(UsageWatchParams { watching: state.watched });
}

pub fn refresh(state: &mut Kosmos, force: bool) {
    state.server.tell::<UsageRefreshMethod>(UsageRefreshParams { force });
}
