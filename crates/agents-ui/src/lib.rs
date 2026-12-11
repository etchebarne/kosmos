//! The agents' cards and the terminal their installs, updates and sign-ins run in.

mod agent_card;
pub mod agent_presentation;
mod agent_shelf;
#[doc(hidden)]
pub mod fixtures;
#[cfg(test)]
mod interaction_tests;
mod job_dialog;
mod running_job;
mod terminal;

use kosmos_app::Kosmos;
use kosmos_design::Design;
use rune::{Cx, El};

pub use agent_shelf::{ShelfLook, agent_shelf_with};

/// Every agent as a card: what it needs next, and the button that does it. Shown in onboarding and in settings.
pub fn agent_shelf(state: &Kosmos, _cx: &mut Cx<Kosmos>, design: &Design, _layer: &mut Vec<El>) -> El {
    agent_shelf_with(state, design, ShelfLook::default())
}

/// The terminal of the job on screen (`state.shell.job`), mounted only while there is one.
pub fn job_dialog(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) {
    job_dialog::job_dialog(state, cx.window_size(), design, layer);
}

/// The status bar's entry for a job still running, which opens its terminal; None while nothing runs.
pub fn running_job_item(state: &Kosmos, _cx: &mut Cx<Kosmos>, design: &Design, _layer: &mut Vec<El>) -> Option<El> {
    running_job::running_job_item(state, design)
}
