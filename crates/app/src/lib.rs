//! The desktop client's state. Screens read it and call the functions here; nothing in this crate
//! draws. Every decision that isn't about pixels still belongs to the server (`packages/core`):
//! these stores hold what the server said, plus what the user did that it hasn't confirmed yet.

pub mod attachment_reference;
pub mod feature_state;
pub mod kosmos;
pub mod local_copy;
pub mod server;
pub mod stores;
pub mod timers;
pub mod token_count;
pub mod workspace_commands;

pub use feature_state::FeatureStates;
pub use kosmos::{Kosmos, PaneContext};
pub use server::{Server, ServerConfig, call_error_message};
pub use timers::{Timer, Timers, run_due_timers};
