//! The usage status area on a bare status bar, a scene per state, to check it by eye without the app:
//! `cargo run -p kosmos-usage --example usage-gallery -- --scene roster-dark --snap out.png --size 720x420`.

use std::time::{SystemTime, UNIX_EPOCH};

use kosmos_app::Kosmos;
use kosmos_contracts::{
    AgentAuth, AgentAuthStatus, AgentId, AgentReadiness, AgentStatus, ColorScheme, ForecastedWindow, ProviderUsage, UsageFailureKind, UsageForecast,
    UsageReadingStatus, UsageSnapshot, UsageWindow, default_settings,
};
use kosmos_design::components::STATUS_BAR_HEIGHT;
use kosmos_design::{Design, fonts};
use kosmos_usage::{RosterView, usage_status_area};
use rune::{AppSpec, Cx, El, col, row, spacer};

const MINUTE: f64 = 60_000.0;
const HOUR: f64 = 60.0 * MINUTE;
const FIVE_HOURS: u32 = 300;
const WEEK: u32 = 10_080;
const MONTH: u32 = 43_200;

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64() * 1_000.0)
}

fn agent(id: AgentId, name: &str) -> AgentStatus {
    AgentStatus {
        id,
        name: name.to_owned(),
        readiness: AgentReadiness::Ready,
        checking: false,
        installed: true,
        version: None,
        channel: None,
        auth: AgentAuth { status: AgentAuthStatus::Authenticated, account: None },
        update: None,
        message: None,
        job: None,
    }
}

fn agents() -> Vec<AgentStatus> {
    vec![
        agent(AgentId::Claude, "Claude Code"),
        agent(AgentId::Codex, "Codex"),
        agent(AgentId::Gemini, "Gemini CLI"),
        agent(AgentId::Opencode, "OpenCode"),
        agent(AgentId::Grok, "Grok Build"),
    ]
}

/// A window resetting `resets_in` from now, half a minute clear of a label change so snapshots hold still.
fn window(window_minutes: u32, used_percent: f64, resets_in: f64, forecast: Option<UsageForecast>) -> ForecastedWindow {
    ForecastedWindow { window: UsageWindow { used_percent, window_minutes, resets_at: Some(now() + resets_in + MINUTE / 2.0) }, forecast }
}

fn on_pace(projected_percent: f64) -> Option<UsageForecast> {
    Some(UsageForecast { projected_percent, exhausts_at: None })
}

fn runs_out(in_ms: f64) -> Option<UsageForecast> {
    Some(UsageForecast { projected_percent: 100.0, exhausts_at: Some(now() + in_ms + MINUTE / 2.0) })
}

fn read(provider: AgentId, plan: Option<&str>, windows: Vec<ForecastedWindow>) -> ProviderUsage {
    ProviderUsage { provider, status: UsageReadingStatus::Ok, windows, plan: plan.map(str::to_owned), error: None, failure_kind: None, updated_at: Some(now()) }
}

fn failed(provider: AgentId, failure_kind: UsageFailureKind, windows: Vec<ForecastedWindow>) -> ProviderUsage {
    ProviderUsage { status: UsageReadingStatus::Error, failure_kind: Some(failure_kind), error: Some("read failed".to_owned()), ..read(provider, None, windows) }
}

fn claude() -> ProviderUsage {
    let five_hours = window(FIVE_HOURS, 62.0, 3.0 * HOUR + 54.0 * MINUTE, runs_out(2.0 * HOUR + 10.0 * MINUTE));
    read(AgentId::Claude, Some("max_20x"), vec![five_hours, window(WEEK, 84.0, 44.0 * HOUR, on_pace(96.0))])
}

fn codex() -> ProviderUsage {
    read(AgentId::Codex, Some("chatgpt_pro"), vec![window(FIVE_HOURS, 12.0, 47.0 * MINUTE, None), window(WEEK, 41.0, 120.0 * HOUR, on_pace(58.87))])
}

fn grok_near_limit() -> ProviderUsage {
    read(AgentId::Grok, Some("supergrok"), vec![window(MONTH, 93.0, 200.0 * HOUR, on_pace(100.0))])
}

fn levels() -> Vec<ProviderUsage> {
    vec![claude(), codex(), read(AgentId::Opencode, Some("go"), vec![window(FIVE_HOURS, 0.0, 4.0 * HOUR, None)]), grok_near_limit()]
}

fn troubled() -> Vec<ProviderUsage> {
    vec![
        ProviderUsage { status: UsageReadingStatus::Idle, ..read(AgentId::Claude, None, Vec::new()) },
        failed(AgentId::Codex, UsageFailureKind::Network, vec![window(WEEK, 41.0, 120.0 * HOUR, on_pace(58.87))]),
        failed(AgentId::Gemini, UsageFailureKind::Server, Vec::new()),
        failed(AgentId::Opencode, UsageFailureKind::NoSubscription, Vec::new()),
        failed(AgentId::Grok, UsageFailureKind::StaleToken, Vec::new()),
    ]
}

fn show(state: &mut Kosmos, scheme: ColorScheme, providers: Vec<ProviderUsage>, refreshing: bool, open: bool) {
    let mut settings = default_settings();
    settings.appearance.scheme = scheme;
    state.settings.settings = Some(settings);
    state.agents.agents = agents();
    state.usage.snapshot = UsageSnapshot { providers, refreshing };
    *state.features.get_mut::<RosterView>() = RosterView { open, now: now() };
}

fn feature(state: &mut Kosmos, agent: AgentId) {
    if let Some(settings) = &mut state.settings.settings {
        settings.usage.spotlight = Some(agent);
    }
}

fn pick(state: &mut Kosmos, agent: AgentId, window_minutes: u32) {
    if let Some(settings) = &mut state.settings.settings {
        settings.usage.picked_windows.insert(agent, window_minutes);
    }
}

fn reached() -> Vec<ProviderUsage> {
    let spent = read(AgentId::Claude, Some("pro"), vec![window(FIVE_HOURS, 100.0, 38.0 * MINUTE, None), window(WEEK, 71.0, 60.0 * HOUR, on_pace(88.0))]);
    vec![spent, codex()]
}

type Scene = (&'static str, fn(&mut Kosmos));

const SCENES: &[Scene] = &[
    ("chips-dark", |state| show(state, ColorScheme::Dark, levels(), false, false)),
    ("chips-light", |state| show(state, ColorScheme::Light, levels(), false, false)),
    ("chips-troubled-dark", |state| show(state, ColorScheme::Dark, troubled(), true, false)),
    ("chips-troubled-light", |state| show(state, ColorScheme::Light, troubled(), true, false)),
    ("none-dark", |state| show(state, ColorScheme::Dark, Vec::new(), false, false)),
    ("roster-dark", |state| show(state, ColorScheme::Dark, levels(), false, true)),
    ("roster-light", |state| show(state, ColorScheme::Light, levels(), false, true)),
    ("roster-codex-dark", |state| {
        show(state, ColorScheme::Dark, levels(), false, true);
        feature(state, AgentId::Codex);
    }),
    ("roster-warning-light", |state| {
        show(state, ColorScheme::Light, levels(), false, true);
        feature(state, AgentId::Claude);
        pick(state, AgentId::Claude, WEEK);
    }),
    ("roster-reached-dark", |state| show(state, ColorScheme::Dark, reached(), false, true)),
    ("roster-troubled-dark", |state| show(state, ColorScheme::Dark, troubled(), true, true)),
    ("roster-troubled-light", |state| show(state, ColorScheme::Light, troubled(), true, true)),
    ("roster-nothing-read-dark", |state| show(state, ColorScheme::Dark, troubled().split_off(2), false, true)),
];

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let theme = &design.theme;
    let mut layer = Vec::new();
    let area = usage_status_area(state, cx, &design, &mut layer);
    let bar = row().h(STATUS_BAR_HEIGHT).w_full().px(4.0).border_sides([1.0, 0.0, 0.0, 0.0], theme.border).child(area);
    rune_kit::root(col().fill(theme.background).child(spacer()).child(bar), layer)
}

fn init() -> Kosmos {
    let mut state = Kosmos::default();
    show(&mut state, ColorScheme::Dark, levels(), false, false);
    state
}

fn main() {
    rune::run(AppSpec::<Kosmos> {
        scenes: SCENES,
        fonts: fonts::FONTS,
        families: fonts::families(default_settings().appearance.font),
        poll: Some(kosmos_app::kosmos::poll),
        ..AppSpec::new("Kosmos usage", (720.0, 420.0), init, view)
    });
}
