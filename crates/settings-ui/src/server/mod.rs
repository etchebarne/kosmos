//! Where Kosmos keeps the threads and runs the agents: the settings section, the status bar's
//! entry and the screen shown while no server answers.

mod connection_item;
mod form;
mod unreachable;

use kosmos_app::Kosmos;
use kosmos_design::Design;
use kosmos_design::components::{group, group_row};
use kosmos_design::spacing::space;
use rune::{El, row};

pub use connection_item::connection_item;
pub use form::ServerForm;
pub use unreachable::server_unreachable_screen;

use crate::page::{hint, page, titled};

const REMOTE_SERVER_HINT: &str = "A server kept running on another machine keeps your agents working while this computer is off, and shows every device the same threads. Projects, files and agents are then that machine's.";

pub fn server_settings(state: &Kosmos, design: &Design) -> El {
    let theme = &design.theme;
    let back = form::use_this_computer(state, design).unwrap_or_else(row);
    let current = group([group_row("Kosmos server", Some(&form::connected_to(state)), back, theme)], theme);
    let remote = titled("Connect to another server", None, [hint(REMOTE_SERVER_HINT, theme), group([form::server_form(state, None, design).py(space(4.0))], theme)], theme);
    page([current, remote])
}
