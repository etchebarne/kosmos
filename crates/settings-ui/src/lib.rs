//! The settings dialog, the server screens, and onboarding.

mod appearance;
mod chat;
mod choice_group;
mod dialog;
mod field;
#[doc(hidden)]
pub mod gallery_states;
mod onboarding;
mod server;
mod window_appearance;

use kosmos_app::Kosmos;
use kosmos_design::Design;
use rune::{Cx, El};

pub use window_appearance::apply_appearance;

/// The settings dialog (`state.shell.settings_open`), mounted only while open.
pub fn settings_dialog(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) {
    dialog::settings_dialog(state, cx, design, layer);
}

/// The status bar's entry naming a remote server and saying when it is reconnecting; None on this machine while connected.
pub fn connection_item(state: &Kosmos, _cx: &mut Cx<Kosmos>, design: &Design, _layer: &mut Vec<El>) -> Option<El> {
    server::connection_item(state, design)
}

/// Shown when a server has never answered, with the way back to this computer.
pub fn server_unreachable_screen(state: &Kosmos, _cx: &mut Cx<Kosmos>, design: &Design, _layer: &mut Vec<El>) -> El {
    server::server_unreachable_screen(state, design)
}

/// The first screen of a new install.
pub fn welcome_screen(state: &Kosmos, _cx: &mut Cx<Kosmos>, design: &Design, _layer: &mut Vec<El>) -> El {
    onboarding::welcome_screen(state, design)
}

/// Setting up the agents before the first workspace.
pub fn onboarding_screen(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    onboarding::onboarding_screen(state, cx, design, layer)
}
