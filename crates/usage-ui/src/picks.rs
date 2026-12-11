//! Which window each agent is shown by, and which agent the card features, as the user left them.

use kosmos_app::{Kosmos, stores::settings};
use kosmos_contracts::{AgentId, SettingsPatch, UsageSettings, UsageSettingsPatch, default_settings};
use rune::Tx;

pub fn usage_picks(state: &Kosmos) -> UsageSettings {
    state.settings.settings.as_ref().map_or_else(|| default_settings().usage, |settings| settings.usage.clone())
}

/// The window the agent is shown by everywhere: its card, its row and its status bar chip.
pub fn pick_window(state: &mut Kosmos, tx: &mut Tx, agent: AgentId, window_minutes: u32) {
    let mut picked_windows = usage_picks(state).picked_windows;
    picked_windows.insert(agent, window_minutes);
    update(state, tx, UsageSettingsPatch { picked_windows: Some(picked_windows), ..UsageSettingsPatch::default() });
}

pub fn pick_spotlight(state: &mut Kosmos, tx: &mut Tx, agent: AgentId) {
    update(state, tx, UsageSettingsPatch { spotlight: Some(Some(agent)), ..UsageSettingsPatch::default() });
}

fn update(state: &mut Kosmos, tx: &mut Tx, usage: UsageSettingsPatch) {
    settings::update(state, tx, SettingsPatch { usage: Some(usage), ..SettingsPatch::default() });
}
