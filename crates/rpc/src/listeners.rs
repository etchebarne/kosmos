use crate::subscription::Subscription;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Whoever wants to hear of one kind of thing. Cloning shares the set.
pub(crate) struct Listeners<L: ?Sized>(Arc<Mutex<Entries<L>>>);

struct Entries<L: ?Sized> {
    next_key: u64,
    held: Vec<(u64, Arc<L>)>,
}

impl<L: ?Sized + Send + Sync + 'static> Listeners<L> {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(Entries { next_key: 0, held: Vec::new() })))
    }

    pub fn add(&self, listener: Arc<L>) -> Subscription {
        let mut entries = self.entries();
        let key = entries.next_key;
        entries.next_key += 1;
        entries.held.push((key, listener));
        let set = self.clone();
        Subscription::new(move || set.entries().held.retain(|(held, _)| *held != key))
    }

    /// The listeners as they stand, so they are called with the set unlocked and free to change it.
    pub fn snapshot(&self) -> Vec<Arc<L>> {
        self.entries().held.iter().map(|(_, listener)| Arc::clone(listener)).collect()
    }

    fn entries(&self) -> MutexGuard<'_, Entries<L>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<L: ?Sized> Clone for Listeners<L> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}
