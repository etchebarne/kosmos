//! The roster's behavior, driven as a user drives it: what opens and closes it, what its rows and
//! switches change, and that nothing ticks while it is closed.

use std::time::{SystemTime, UNIX_EPOCH};

use kosmos_app::stores::shell::SettingsSection;
use kosmos_app::{Kosmos, Timer};
use kosmos_contracts::{AgentId, ForecastedWindow, ProviderUsage, UsageReadingStatus, UsageSnapshot, UsageWindow, default_settings};
use kosmos_design::Design;
use kosmos_usage::{RosterView, usage_status_area};
use rune::{Cx, El, Env, Runtime, col, spacer};

const HOUR: f64 = 3_600_000.0;

fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_secs_f64() * 1_000.0)
}

fn window(window_minutes: u32, used_percent: f64) -> ForecastedWindow {
    ForecastedWindow { window: UsageWindow { used_percent, window_minutes, resets_at: Some(now() + 3.0 * HOUR) }, forecast: None }
}

fn read(provider: AgentId, windows: Vec<ForecastedWindow>) -> ProviderUsage {
    ProviderUsage { provider, status: UsageReadingStatus::Ok, windows, plan: None, error: None, failure_kind: None, updated_at: None }
}

fn state() -> Kosmos {
    let mut state = Kosmos::default();
    state.settings.settings = Some(default_settings());
    let providers = vec![read(AgentId::Claude, vec![window(300, 62.0), window(10_080, 20.0)]), read(AgentId::Codex, vec![window(300, 12.0)])];
    state.usage.snapshot = UsageSnapshot { providers, refreshing: false };
    state
}

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let mut layer = Vec::new();
    let area = usage_status_area(state, cx, &design, &mut layer);
    rune_kit::root(col().child(spacer()).child(area.h(28.0)), layer)
}

struct Window {
    runtime: Runtime<Kosmos>,
    clock: f64,
}

impl Window {
    fn showing(state: Kosmos) -> Window {
        let mut window = Window { runtime: Runtime::new(state, view, (720.0, 520.0), Env::new(true, 1.0)), clock: 0.0 };
        window.settle();
        window
    }

    fn settle(&mut self) {
        for _ in 0..30 {
            self.clock += 1.0 / 60.0;
            self.runtime.frame(self.clock);
        }
    }

    fn press(&mut self, key: &str) {
        let (x, y) = self.runtime.find(key).unwrap_or_else(|| panic!("{key} is not on screen"));
        self.runtime.pointer_down(x, y);
        self.runtime.pointer_up(x, y);
        self.settle();
    }

    fn opened() -> Window {
        let mut window = Window::showing(state());
        window.press("usage-status");
        window
    }

    fn roster(&self) -> RosterView {
        self.runtime.state.features.get::<RosterView>().copied().unwrap_or_default()
    }

    fn counting_down(&self) -> bool {
        self.runtime.state.timers.is_armed(Timer::UsageCountdown)
    }

    fn usage_settings(&self) -> kosmos_contracts::UsageSettings {
        self.runtime.state.settings.settings.as_ref().map(|settings| settings.usage.clone()).unwrap_or_else(|| default_settings().usage)
    }
}

#[test]
fn nothing_ticks_until_the_roster_opens() {
    let window = Window::showing(state());
    assert!(!window.roster().open && !window.counting_down());
    assert!(window.runtime.find("usage-manage-agents").is_none());
}

#[test]
fn opening_reads_the_clock_and_counts_down_until_it_closes() {
    let mut window = Window::opened();
    assert!(window.roster().open && window.counting_down());
    assert!((window.roster().now - now()).abs() < 60_000.0);
    window.press("usage-status");
    assert!(!window.roster().open && !window.counting_down());
}

#[test]
fn an_open_roster_with_no_countdown_left_arms_nothing() {
    let mut spent = state();
    spent.usage.snapshot.providers = vec![read(AgentId::Codex, vec![ForecastedWindow { window: UsageWindow { used_percent: 5.0, window_minutes: 300, resets_at: None }, forecast: None }])];
    let mut window = Window::showing(spent);
    window.press("usage-status");
    assert!(window.roster().open && !window.counting_down());
}

#[test]
fn choosing_a_row_features_that_agent_and_keeps_the_roster_open() {
    let mut window = Window::opened();
    window.press("usage-row-Codex");
    assert_eq!(window.usage_settings().spotlight, Some(AgentId::Codex));
    assert!(window.roster().open);
}

#[test]
fn the_window_switch_sets_the_window_the_agent_is_shown_by() {
    let mut window = Window::opened();
    window.press("usage-window-item-1");
    assert_eq!(window.usage_settings().picked_windows.get(&AgentId::Claude), Some(&10_080));
    assert!(window.roster().open);
}

#[test]
fn manage_agents_closes_the_roster_and_opens_the_agents_settings() {
    let mut window = Window::opened();
    window.press("usage-manage-agents");
    let shell = &window.runtime.state.shell;
    assert!(shell.settings_open && shell.settings_section == SettingsSection::Agents);
    assert!(!window.roster().open && !window.counting_down());
}

#[test]
fn no_providers_draw_nothing_to_press() {
    let mut empty = state();
    empty.usage.snapshot.providers.clear();
    let window = Window::showing(empty);
    assert!(window.runtime.find("usage-chip-Claude").is_none());
}
