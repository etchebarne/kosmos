//! Where the app's server is: the one already running for a data directory, a new one, or a
//! standing one on another machine. Settled before the window can show anything.
//!
//! Everything here blocks, some of it for seconds, so it belongs on a worker thread.

// Tests are allowed to fail by panicking; a root clippy.toml (`allow-unwrap-in-tests`) would say so once.
#![cfg_attr(test, allow(clippy::unwrap_used))]

#[cfg(not(unix))]
compile_error!("kosmos-server-link starts and stops the server with Unix sessions and signals; Windows needs its own.");

mod address;
mod choice;
mod connection;
mod launch;
mod probe;
mod process;
mod retirement;
mod runtime_record;
#[allow(unsafe_code)]
mod session;

pub use address::server_urls;
pub use choice::{RemoteServer, ServerChoice};
pub use connection::ServerConnection;
pub use probe::answers;
pub use launch::ServerLaunch;
pub use process::{ConnectServerError, connect_server};
pub use kosmos_contracts::{SERVER_RUNTIME_FILE, ServerRuntime};
