use crate::error::CallError;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

pub(crate) type Settle = Box<dyn FnOnce(Result<Value, CallError>) + Send>;

/// The calls still waiting for their answer, by the id each was sent under.
pub(crate) struct PendingCalls(Mutex<State>);

struct State {
    next_id: u64,
    open: bool,
    waiting: HashMap<u64, Settle>,
}

impl PendingCalls {
    pub fn new() -> Self {
        Self(Mutex::new(State { next_id: 0, open: true, waiting: HashMap::new() }))
    }

    /// The id to send the call under, or the callback handed back once nothing more will be answered.
    pub fn register(&self, settle: Settle) -> Result<u64, Settle> {
        let mut state = self.state();
        if !state.open {
            return Err(settle);
        }
        let id = state.next_id;
        state.next_id += 1;
        state.waiting.insert(id, settle);
        Ok(id)
    }

    pub fn settle(&self, id: u64, outcome: Result<Value, CallError>) {
        let settle = self.state().waiting.remove(&id);
        if let Some(settle) = settle {
            settle(outcome);
        }
    }

    /// The connection went: nothing sent over it will be answered, though later calls may be.
    pub fn fail_all(&self) {
        let waiting = std::mem::take(&mut self.state().waiting);
        for settle in waiting.into_values() {
            settle(Err(CallError::Closed));
        }
    }

    pub fn shut(&self) {
        self.state().open = false;
        self.fail_all();
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
