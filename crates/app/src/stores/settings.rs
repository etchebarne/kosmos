use std::path::Path;
use std::time::Duration;

use kosmos_contracts::{NoParams, Settings, SettingsGetMethod, SettingsPatch, SettingsUpdateMethod, apply_settings_patch};
use rune::Tx;
use serde_json::Value;

use crate::{Kosmos, Timer, local_copy};

/// Changes made within this window go to the server as one: a color drag is dozens of them.
const SAVE_DELAY: Duration = Duration::from_millis(150);
const LOCAL_COPY: &str = "settings";

#[derive(Debug, Default)]
pub struct SettingsStore {
    /// None until the server answers, unless this client remembers them from last time.
    pub settings: Option<Settings>,
    /// Changed here and not yet saved; it wins over an older broadcast until it lands.
    pending: SettingsPatch,
}

/// The settings as this client last saw them, so a custom theme doesn't flash the default at launch.
pub(crate) fn remembered(data_dir: &Path) -> SettingsStore {
    SettingsStore { settings: local_copy::read(data_dir, LOCAL_COPY), pending: SettingsPatch::default() }
}

pub(crate) fn load(state: &mut Kosmos) {
    state.server.call::<SettingsGetMethod>(NoParams {}, |state, _, answer| {
        if let Ok(settings) = answer {
            adopt(state, settings);
        }
    });
}

pub(crate) fn adopt(state: &mut Kosmos, settings: Settings) {
    let shown = apply_settings_patch(&settings, &state.settings.pending);
    if let Some(data_dir) = &state.data_dir {
        local_copy::keep(data_dir, LOCAL_COPY, &shown);
    }
    state.settings.settings = Some(shown);
}

/// Shows the change at once and saves it shortly after; a rejected save puts the server's copy back.
pub fn update(state: &mut Kosmos, tx: &mut Tx, patch: SettingsPatch) {
    if let Some(current) = &state.settings.settings {
        state.settings.settings = Some(apply_settings_patch(current, &patch));
    }
    state.settings.pending = merge_patches(&state.settings.pending, &patch);
    state.timers.arm(Timer::SaveSettings, SAVE_DELAY, save, tx);
}

fn save(state: &mut Kosmos, _tx: &mut Tx) {
    let patch = std::mem::take(&mut state.settings.pending);
    state.server.call::<SettingsUpdateMethod>(patch, |state, _, answer| {
        if answer.is_err() {
            load(state);
        }
    });
}

/// The second patch laid over the first, value by value within each section.
fn merge_patches(first: &SettingsPatch, second: &SettingsPatch) -> SettingsPatch {
    let (Ok(Value::Object(mut merged)), Ok(Value::Object(over))) = (serde_json::to_value(first), serde_json::to_value(second)) else {
        return second.clone();
    };
    for (section, values) in over {
        match (merged.get_mut(&section), values) {
            (Some(Value::Object(kept)), Value::Object(values)) => kept.extend(values),
            (_, values) => drop(merged.insert(section, values)),
        }
    }
    serde_json::from_value(Value::Object(merged)).unwrap_or_else(|_| second.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_contracts::{AppearancePatch, ColorScheme, Corners};

    fn appearance(patch: AppearancePatch) -> SettingsPatch {
        SettingsPatch { appearance: Some(patch), ..SettingsPatch::default() }
    }

    #[test]
    fn a_later_patch_adds_to_an_earlier_one_in_the_same_section() {
        let first = appearance(AppearancePatch { scheme: Some(ColorScheme::Light), ..AppearancePatch::default() });
        let second = appearance(AppearancePatch { corners: Some(Corners::Round), ..AppearancePatch::default() });
        let merged = merge_patches(&first, &second).appearance.unwrap();
        assert_eq!((merged.scheme, merged.corners), (Some(ColorScheme::Light), Some(Corners::Round)));
    }

    #[test]
    fn a_later_value_replaces_an_earlier_one() {
        let first = appearance(AppearancePatch { scheme: Some(ColorScheme::Light), ..AppearancePatch::default() });
        let second = appearance(AppearancePatch { scheme: Some(ColorScheme::Dark), ..AppearancePatch::default() });
        assert_eq!(merge_patches(&first, &second).appearance.unwrap().scheme, Some(ColorScheme::Dark));
    }
}
