use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use crate::agents::AgentId;
use crate::chat::{AccessMode, FollowUp};
use crate::event::define_event;
use crate::method::{NoParams, define_method};

/// Which appearance shows: the OS's, or always one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorScheme {
    System,
    Light,
    Dark,
}

/// `#` and six lowercase hex digits; the server refuses anything else.
pub type HexColor = String;

/// One appearance's colors. Background and accent derive the whole palette; the rest are null until
/// the user overrides what was derived.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeColors {
    pub background: HexColor,
    pub accent: HexColor,
    pub surface: Option<HexColor>,
    pub text: Option<HexColor>,
    pub border: Option<HexColor>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InterfaceFont {
    Outfit,
    Inter,
    Geist,
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Corners {
    Sharp,
    Soft,
    Round,
}

/// Textured surfaces are bevelled and lit from above; flat ones are plain fills and hairlines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Surfaces {
    Textured,
    Flat,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub scheme: ColorScheme,
    pub light: ThemeColors,
    pub dark: ThemeColors,
    pub font: InterfaceFont,
    pub corners: Corners,
    pub surfaces: Surfaces,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSettings {
    /// The window, in minutes, each agent is shown by where the user picked one; the rest show the one that runs out first.
    pub picked_windows: BTreeMap<AgentId, u32>,
    /// The agent the usage card features, or null for whichever is closest to a limit.
    pub spotlight: Option<AgentId>,
}

/// When a long thread left idle is compacted: as the user comes back to it, just before its cache runs out, or never.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IdleCompaction {
    OnReturn,
    BeforeCacheExpires,
    Off,
}

pub const AUTO_COMPACT_MIN_TOKENS: u32 = 100_000;
pub const AUTO_COMPACT_MAX_TOKENS: u32 = 1_000_000;

/// What a new thread starts with: the last agent, model, effort and access the user chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSettings {
    pub agent: AgentId,
    pub access: AccessMode,
    pub models: BTreeMap<AgentId, String>,
    pub efforts: BTreeMap<AgentId, String>,
    /// What Enter does while a turn runs; Ctrl+Enter does the other.
    pub follow_up: FollowUp,
    pub idle_compaction: IdleCompaction,
    /// The context size at which an agent that can be told compacts on its own; null leaves it to the agent.
    pub auto_compact_at: Option<u32>,
}

/// Everything the user can set, by section. Each section is an object of single values.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub appearance: Appearance,
    pub usage: UsageSettings,
    pub chat: ChatSettings,
}

impl Default for Settings {
    fn default() -> Self {
        default_settings()
    }
}

pub fn default_settings() -> Settings {
    Settings {
        appearance: Appearance {
            scheme: ColorScheme::Dark,
            light: derived_theme("#f9f9fb", "#1c2024"),
            dark: derived_theme("#050506", "#ededef"),
            font: InterfaceFont::Outfit,
            corners: Corners::Soft,
            surfaces: Surfaces::Textured,
        },
        usage: UsageSettings { picked_windows: BTreeMap::new(), spotlight: None },
        chat: ChatSettings {
            agent: AgentId::Claude,
            access: AccessMode::Full,
            models: BTreeMap::new(),
            efforts: BTreeMap::new(),
            follow_up: FollowUp::Steer,
            idle_compaction: IdleCompaction::OnReturn,
            auto_compact_at: None,
        },
    }
}

fn derived_theme(background: &str, accent: &str) -> ThemeColors {
    ThemeColors { background: background.into(), accent: accent.into(), surface: None, text: None, border: None }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppearancePatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scheme: Option<ColorScheme>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub light: Option<ThemeColors>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dark: Option<ThemeColors>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<InterfaceFont>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corners: Option<Corners>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surfaces: Option<Surfaces>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageSettingsPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picked_windows: Option<BTreeMap<AgentId, u32>>,
    /// `Some(None)` sets it to null; `None` leaves it as it is.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    pub spotlight: Option<Option<AgentId>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ChatSettingsPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<AgentId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<AccessMode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<BTreeMap<AgentId, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub efforts: Option<BTreeMap<AgentId, String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub follow_up: Option<FollowUp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub idle_compaction: Option<IdleCompaction>,
    /// `Some(None)` sets it to null; `None` leaves it as it is.
    #[serde(default, skip_serializing_if = "Option::is_none", deserialize_with = "present")]
    pub auto_compact_at: Option<Option<u32>>,
}

/// Any subset of any sections; whatever is left out stays as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<AppearancePatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<UsageSettingsPatch>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<ChatSettingsPatch>,
}

// A key that is there holds a value even when that value is null; serde alone reads null as the key's absence.
fn present<'de, T: Deserialize<'de>, D: Deserializer<'de>>(deserializer: D) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

define_method!(SettingsGetMethod, "settings.get", NoParams => Settings);
define_method!(SettingsUpdateMethod, "settings.update", SettingsPatch => Settings);

define_event!(SettingsChangedEvent, "settings.changed", Settings);

/// `settings` with whatever `patch` sets laid over it. Unset values change nothing.
pub fn apply_settings_patch(settings: &Settings, patch: &SettingsPatch) -> Settings {
    Settings {
        appearance: patch.appearance.as_ref().map_or_else(|| settings.appearance.clone(), |values| patched_appearance(&settings.appearance, values)),
        usage: patch.usage.as_ref().map_or_else(|| settings.usage.clone(), |values| patched_usage(&settings.usage, values)),
        chat: patch.chat.as_ref().map_or_else(|| settings.chat.clone(), |values| patched_chat(&settings.chat, values)),
    }
}

fn set<T: Clone>(current: &T, value: &Option<T>) -> T {
    value.as_ref().unwrap_or(current).clone()
}

fn patched_appearance(appearance: &Appearance, patch: &AppearancePatch) -> Appearance {
    Appearance {
        scheme: set(&appearance.scheme, &patch.scheme),
        light: set(&appearance.light, &patch.light),
        dark: set(&appearance.dark, &patch.dark),
        font: set(&appearance.font, &patch.font),
        corners: set(&appearance.corners, &patch.corners),
        surfaces: set(&appearance.surfaces, &patch.surfaces),
    }
}

fn patched_usage(usage: &UsageSettings, patch: &UsageSettingsPatch) -> UsageSettings {
    UsageSettings { picked_windows: set(&usage.picked_windows, &patch.picked_windows), spotlight: set(&usage.spotlight, &patch.spotlight) }
}

fn patched_chat(chat: &ChatSettings, patch: &ChatSettingsPatch) -> ChatSettings {
    ChatSettings {
        agent: set(&chat.agent, &patch.agent),
        access: set(&chat.access, &patch.access),
        models: set(&chat.models, &patch.models),
        efforts: set(&chat.efforts, &patch.efforts),
        follow_up: set(&chat.follow_up, &patch.follow_up),
        idle_compaction: set(&chat.idle_compaction, &patch.idle_compaction),
        auto_compact_at: set(&chat.auto_compact_at, &patch.auto_compact_at),
    }
}
