use crate::subscription::Subscription;

pub type MessageListener = dyn Fn(&str) + Send + Sync;
pub type CloseListener = dyn Fn() + Send + Sync;

/// A bidirectional text channel; WebSocket, Unix socket and in-memory pipes all fit.
pub trait Transport: Send + Sync {
    /// Never blocks on the network. What is sent to a closed transport is dropped.
    fn send(&self, message: String);
    fn on_message(&self, listener: Box<MessageListener>) -> Subscription;
    fn on_close(&self, listener: Box<CloseListener>) -> Subscription;
    fn close(&self);
}
