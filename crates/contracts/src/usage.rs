use serde::{Deserialize, Serialize};

use crate::agents::AgentId;
use crate::event::define_event;
use crate::method::{NoParams, NoResult, define_method};

/// One rolling allowance: how much of it is spent and when it starts over.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    /// 0–100.
    pub used_percent: f64,
    /// The window's length: 300 for five hours, 10080 for a week, 43200 for thirty days.
    pub window_minutes: u32,
    /// Unix milliseconds, or null when the provider doesn't say.
    pub resets_at: Option<f64>,
}

/// Where a window is heading if the pace so far holds, as of the reading it came from.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageForecast {
    /// 0–100: what will be used by the reset at this pace.
    pub projected_percent: f64,
    /// Unix ms when this pace uses the window up, or null when it lasts until the reset.
    pub exhausts_at: Option<f64>,
}

/// A window as clients see it: the reading plus its forecast, null while too early in the window to tell.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ForecastedWindow {
    #[serde(flatten)]
    pub window: UsageWindow,
    pub forecast: Option<UsageForecast>,
}

/// Why a reading failed, so the copy can tell a problem to fix from one that fixes itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UsageFailureKind {
    NotSignedIn,
    /// The token expired; the agent renews it the next time it runs.
    StaleToken,
    RateLimited,
    NoSubscription,
    Network,
    Server,
    Parse,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum UsageReadingStatus {
    Idle,
    Ok,
    Error,
    Unavailable,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUsage {
    pub provider: AgentId,
    pub status: UsageReadingStatus,
    /// Shortest window first. After a failure, the last good windows stay while they're recent.
    pub windows: Vec<ForecastedWindow>,
    /// As the provider names it (`max_20x`, `free`); the client words it.
    pub plan: Option<String>,
    pub error: Option<String>,
    pub failure_kind: Option<UsageFailureKind>,
    /// When the windows were last read, unix ms.
    pub updated_at: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct UsageSnapshot {
    /// Only agents that have usage to read: installed, signed in, and for OpenCode, on a Go plan.
    pub providers: Vec<ProviderUsage>,
    pub refreshing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageRefreshParams {
    /// Forced reads skip the minimum interval and any retry-after a provider asked for.
    pub force: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageWatchParams {
    pub watching: bool,
}

define_method!(UsageGetMethod, "usage.get", NoParams => UsageSnapshot);
define_method!(UsageRefreshMethod, "usage.refresh", UsageRefreshParams => NoResult);
define_method!(
    /// Whether anyone is looking: usage is polled only while a window has focus.
    UsageWatchMethod, "usage.watch", UsageWatchParams => NoResult
);

define_event!(UsageChangedEvent, "usage.changed", UsageSnapshot);
