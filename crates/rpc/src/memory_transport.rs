use crate::listeners::Listeners;
use crate::subscription::Subscription;
use crate::transport::{CloseListener, MessageListener, Transport};
use std::sync::Arc;

/// Two linked in-memory transports; what one sends the other receives, before `send` returns.
pub(crate) fn transport_pair() -> (MemoryTransport, MemoryTransport) {
    let (a, b) = (Endpoint::new(), Endpoint::new());
    (MemoryTransport { own: a.clone(), peer: b.clone() }, MemoryTransport { own: b, peer: a })
}

#[derive(Clone)]
struct Endpoint {
    messages: Listeners<MessageListener>,
    closes: Listeners<CloseListener>,
}

impl Endpoint {
    fn new() -> Self {
        Self { messages: Listeners::new(), closes: Listeners::new() }
    }

    fn announce_close(&self) {
        for listener in self.closes.snapshot() {
            listener();
        }
    }
}

/// Cloning gives another handle on the same end.
#[derive(Clone)]
pub(crate) struct MemoryTransport {
    own: Endpoint,
    peer: Endpoint,
}

impl Transport for MemoryTransport {
    fn send(&self, message: String) {
        for listener in self.peer.messages.snapshot() {
            listener(&message);
        }
    }

    fn on_message(&self, listener: Box<MessageListener>) -> Subscription {
        self.own.messages.add(Arc::from(listener))
    }

    fn on_close(&self, listener: Box<CloseListener>) -> Subscription {
        self.own.closes.add(Arc::from(listener))
    }

    fn close(&self) {
        self.own.announce_close();
        self.peer.announce_close();
    }
}
