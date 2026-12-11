use kosmos_contracts::{NoParams, ThreadsGetMethod, ThreadsRefreshMethod, ThreadsSnapshot};

use crate::Kosmos;

#[derive(Debug, Default)]
pub struct ThreadsStore {
    pub snapshot: ThreadsSnapshot,
    /// False until the first answer, so an empty list can say it's still looking.
    pub loaded: bool,
}

pub(crate) fn load(state: &mut Kosmos) {
    state.server.call::<ThreadsGetMethod>(NoParams {}, |state, _, answer| {
        if let Ok(snapshot) = answer {
            adopt(state, snapshot);
        }
    });
}

pub(crate) fn adopt(state: &mut Kosmos, snapshot: ThreadsSnapshot) {
    state.threads.snapshot = snapshot;
    state.threads.loaded = true;
}

/// Coming back to the window picks up threads started elsewhere meanwhile.
pub fn refresh(state: &mut Kosmos) {
    state.server.tell::<ThreadsRefreshMethod>(NoParams {});
}
