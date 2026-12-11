/// A listener's off switch. Dropping it leaves the listener in place; only `unsubscribe` removes it.
pub struct Subscription(Box<dyn FnOnce() + Send>);

impl Subscription {
    pub fn new(remove: impl FnOnce() + Send + 'static) -> Self {
        Self(Box::new(remove))
    }

    pub fn unsubscribe(self) {
        (self.0)();
    }
}
