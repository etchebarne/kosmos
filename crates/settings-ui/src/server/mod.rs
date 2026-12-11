//! Where Kosmos keeps the threads and runs the agents: the settings section, the status bar's
//! entry and the screen shown while no server answers.

mod connection_item;
mod form;
mod unreachable;

use kosmos_app::Kosmos;
use kosmos_design::Design;
use rune::El;

pub use connection_item::connection_item;
pub use form::ServerForm;
pub use unreachable::server_unreachable_screen;

use crate::field::{field, hint};

const REMOTE_SERVER_HINT: &str = "A server kept running on another machine holds your threads and runs your agents there, so they keep working while this computer is off and every device sees the same work. Projects, files and agents are then that machine's.";

pub fn server_settings(state: &Kosmos, design: &Design) -> El {
    let theme = &design.theme;
    field("Kosmos server", [form::server_form(state, design), hint(REMOTE_SERVER_HINT, theme)], theme)
}
