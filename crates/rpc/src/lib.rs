//! The client end of the typed RPC the Kosmos server speaks, mirrored from `packages/rpc`. It
//! knows the envelope and the `Method`/`Event` traits, and nothing else about Kosmos.

// Tests are allowed to fail by panicking; a root clippy.toml (`allow-unwrap-in-tests`) would say so once.
#![cfg_attr(test, allow(clippy::unwrap_used))]

mod client;
mod error;
mod listeners;
#[cfg(test)]
mod memory_transport;
mod pending_calls;
mod reconnecting_transport;
mod subscription;
mod transport;
mod websocket_transport;

pub use client::Client;
pub use error::CallError;
pub use reconnecting_transport::{ReconnectingTransport, RETRY_DELAYS};
pub use subscription::Subscription;
pub use transport::{CloseListener, MessageListener, Transport};
pub use websocket_transport::{ConnectError, connect_websocket};
