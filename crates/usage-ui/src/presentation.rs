//! What the usage numbers mean on screen: which window an agent is shown by, which agent is
//! featured, how a pace and a countdown are worded. All of it pure, so it can be tested alone.

use kosmos_contracts::{AgentId, AgentStatus, ForecastedWindow, ProviderUsage, UsageFailureKind, UsageReadingStatus};
use kosmos_design::tone::Tone;

const MINUTE_MS: f64 = 60_000.0;
const HOUR_MS: f64 = 60.0 * MINUTE_MS;
const DAY_MS: f64 = 24.0 * HOUR_MS;
const WEEK_MINUTES: u32 = 10_080;
const DAY_MINUTES: u32 = 1_440;
const MONTH_MINUTES: u32 = 43_200;
/// The largest whole number a double holds exactly, which no moment in time comes near.
const NEVER: f64 = 9_007_199_254_740_991.0;

/// Chips keep the agents' own order whatever the numbers do, so each stays where the eye expects it.
pub fn in_agent_order<'a>(providers: &'a [ProviderUsage], agents: &[AgentStatus]) -> Vec<&'a ProviderUsage> {
    let position = |usage: &ProviderUsage| agents.iter().position(|agent| agent.id == usage.provider);
    let mut ordered: Vec<&ProviderUsage> = providers.iter().collect();
    ordered.sort_by_key(|usage| position(usage).map_or(0, |index| index + 1));
    ordered
}

/// Most used first; providers with nothing to show sink to the bottom.
pub fn by_most_used(providers: &[ProviderUsage]) -> Vec<&ProviderUsage> {
    let mut ordered: Vec<&ProviderUsage> = providers.iter().collect();
    ordered.sort_by(|a, b| max_used(b).total_cmp(&max_used(a)));
    ordered
}

fn max_used(usage: &ProviderUsage) -> f64 {
    usage.windows.iter().map(|window| window.window.used_percent).fold(-1.0, f64::max)
}

/// The plan as the vendor words it today, or None when there is none to name.
pub fn format_plan(plan: Option<&str>, provider: AgentId) -> Option<String> {
    let lower = plan?.trim().to_lowercase();
    // Codex says "unknown" when it can't tell; that's no plan, not a plan named Unknown.
    if lower.is_empty() || lower == "unknown" {
        return None;
    }
    let renamed = (provider == AgentId::Claude).then(|| renamed_claude_plan(&lower)).flatten();
    Some(renamed.map_or_else(|| title_cased(&lower), str::to_owned))
}

/// Anthropic renamed Max 5x to Max and Max 20x to Ultra; Claude Code still stores the old tiers.
fn renamed_claude_plan(plan: &str) -> Option<&'static str> {
    match plan {
        "max_5x" => Some("Max"),
        "max_20x" => Some("Ultra"),
        _ => None,
    }
}

fn title_cased(plan: &str) -> String {
    let words = plan.split(|separator: char| separator.is_whitespace() || separator == '_' || separator == '-').filter(|word| !word.is_empty());
    words.map(capitalized).collect::<Vec<_>>().join(" ")
}

fn capitalized(word: &str) -> String {
    if word == "chatgpt" {
        return "ChatGPT".to_owned();
    }
    let mut letters = word.chars();
    letters.next().map_or_else(String::new, |first| first.to_uppercase().chain(letters).collect())
}

/// The featured agent: the one the user chose while it has windows, otherwise the most used.
pub fn featured_provider(providers: &[ProviderUsage], spotlight: Option<AgentId>) -> Option<&ProviderUsage> {
    let candidates: Vec<&ProviderUsage> = by_most_used(providers).into_iter().filter(|usage| !usage.windows.is_empty()).collect();
    candidates.iter().find(|usage| Some(usage.provider) == spotlight).or(candidates.first()).copied()
}

/// The window an agent is shown by: the one the user picked while it still exists, otherwise the most pressing.
pub fn shown_window(usage: &ProviderUsage, picked: Option<u32>) -> Option<&ForecastedWindow> {
    usage.windows.iter().find(|window| Some(window.window.window_minutes) == picked).or_else(|| pressing_window(usage))
}

/// The window that stops the agent first: the soonest to run out, then the one ending highest.
pub fn pressing_window(usage: &ProviderUsage) -> Option<&ForecastedWindow> {
    usage.windows.iter().reduce(|pressing, window| if urgency(window) < urgency(pressing) { window } else { pressing })
}

/// Lower is more pressing: a time to running out beats any projection, and a higher projection beats a lower.
fn urgency(window: &ForecastedWindow) -> f64 {
    let forecast = window.forecast;
    match forecast.and_then(|forecast| forecast.exhausts_at) {
        Some(exhausts_at) => exhausts_at,
        None => NEVER - forecast.map_or(window.window.used_percent, |forecast| forecast.projected_percent),
    }
}

/// Whole percent, clamped, as every number and bar shows it.
pub fn whole_percent(value: f64) -> u8 {
    (value.clamp(0.0, 100.0) + 0.5).floor() as u8
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pace {
    Reached,
    RunsOut { in_ms: f64 },
    OnPace { projected_percent: u8 },
}

/// What the forecast says right now, or None while it's too early in the window to tell.
pub fn pace_of(window: &ForecastedWindow, now: f64) -> Option<Pace> {
    if window.window.used_percent >= 100.0 {
        return Some(Pace::Reached);
    }
    let forecast = window.forecast?;
    Some(match forecast.exhausts_at {
        Some(exhausts_at) if exhausts_at <= now => Pace::Reached,
        Some(exhausts_at) => Pace::RunsOut { in_ms: exhausts_at - now },
        None => Pace::OnPace { projected_percent: whole_percent(forecast.projected_percent) },
    })
}

/// A pace's color: red once it runs out, amber when it ends close to the limit.
pub fn pace_tone(pace: Pace) -> Tone {
    match pace {
        Pace::OnPace { projected_percent } => usage_tone(f64::from(projected_percent)),
        Pace::Reached | Pace::RunsOut { .. } => Tone::Urgent,
    }
}

pub fn pace_text(pace: Pace) -> String {
    match pace {
        Pace::Reached => "Limit reached".to_owned(),
        Pace::RunsOut { in_ms } => format!("Out in ~{}", format_reset_duration(in_ms)),
        Pace::OnPace { projected_percent } => format!("On pace for {projected_percent}%"),
    }
}

/// Every moment a countdown in these windows changes: each reset, and each forecast running out.
pub fn countdown_times(windows: &[ForecastedWindow]) -> Vec<f64> {
    let times = |window: &ForecastedWindow| [window.window.resets_at, window.forecast.and_then(|forecast| forecast.exhausts_at)];
    windows.iter().flat_map(times).flatten().collect()
}

/// A window named by its length, as the roster and chips label it: 5h, wk, 30d.
pub fn window_label(window_minutes: u32) -> String {
    match window_minutes {
        WEEK_MINUTES => "wk".to_owned(),
        minutes if minutes < 60 => format!("{minutes}m"),
        minutes if minutes % WEEK_MINUTES == 0 => format!("{}wk", minutes / WEEK_MINUTES),
        minutes if minutes % DAY_MINUTES == 0 => format!("{}d", minutes / DAY_MINUTES),
        minutes if minutes % 60 == 0 => format!("{}h", minutes / 60),
        minutes => format!("{minutes}m"),
    }
}

/// The longer name the details card uses.
pub fn window_title(window_minutes: u32) -> String {
    match window_minutes {
        WEEK_MINUTES => "Weekly".to_owned(),
        MONTH_MINUTES => "Monthly".to_owned(),
        minutes => window_label(minutes),
    }
}

/// Whole units, floored: 47m, 3h 54m, 1d 20h; "now" once it's due.
pub fn format_reset_duration(ms: f64) -> String {
    if ms <= 0.0 {
        return "now".to_owned();
    }
    let minutes = (ms / MINUTE_MS).floor() as u64;
    let hours = minutes / 60;
    match (hours / 24, hours % 24, minutes % 60) {
        (0, 0, minutes) => format!("{minutes}m"),
        (0, hours, 0) => format!("{hours}h"),
        (0, hours, minutes) => format!("{hours}h {minutes}m"),
        (days, 0, _) => format!("{days}d"),
        (days, hours, _) => format!("{days}d {hours}h"),
    }
}

/// When a countdown label next changes: past the next minute, or the next hour once a day or more remains.
pub fn next_tick_delay(now: f64, reset_times: &[f64]) -> Option<f64> {
    reset_times.iter().filter(|reset_at| **reset_at > now).map(|reset_at| label_change_delay(reset_at - now)).reduce(f64::min)
}

fn label_change_delay(remaining: f64) -> f64 {
    let unit = if remaining >= DAY_MS { HOUR_MS } else { MINUTE_MS };
    remaining % unit + 1.0
}

/// Always judged on what's used, whichever way the numbers are shown.
pub fn usage_tone(used_percent: f64) -> Tone {
    match used_percent {
        used if used >= 90.0 => Tone::Urgent,
        used if used >= 80.0 => Tone::Warning,
        _ => Tone::Healthy,
    }
}

/// States that aren't failures to fix: the agent isn't set up, or has no plan with limits.
pub fn is_notice(usage: &ProviderUsage) -> bool {
    usage.status == UsageReadingStatus::Unavailable || usage.failure_kind == Some(UsageFailureKind::NoSubscription)
}

/// Failures the agent clears itself the next time it runs.
pub fn is_waiting_for_agent(usage: &ProviderUsage) -> bool {
    usage.status == UsageReadingStatus::Error && usage.failure_kind == Some(UsageFailureKind::StaleToken)
}

/// Old bars still deserve a warning; a wait on the agent is calm only while they're recent.
pub fn is_stale(usage: &ProviderUsage) -> bool {
    usage.status == UsageReadingStatus::Error && !is_notice(usage) && !is_waiting_for_agent(usage)
}

/// A word or two for a provider with no windows to show.
pub fn status_label(usage: &ProviderUsage, agent_name: &str) -> String {
    if usage.status == UsageReadingStatus::Idle {
        return "Loading usage…".to_owned();
    }
    match usage.failure_kind {
        Some(UsageFailureKind::NotSignedIn) => "Not signed in".to_owned(),
        Some(UsageFailureKind::StaleToken) => format!("Updates when {agent_name} runs"),
        Some(UsageFailureKind::NoSubscription) => "No subscription".to_owned(),
        Some(UsageFailureKind::RateLimited) => "Limited".to_owned(),
        Some(UsageFailureKind::Network) => "Network issue".to_owned(),
        Some(UsageFailureKind::Unavailable) => "Usage unavailable".to_owned(),
        Some(UsageFailureKind::Server | UsageFailureKind::Parse) | None => unexplained_label(usage.status).to_owned(),
    }
}

fn unexplained_label(status: UsageReadingStatus) -> &'static str {
    if status == UsageReadingStatus::Error { "Refresh failed" } else { "No usage data" }
}

#[cfg(test)]
mod tests;
