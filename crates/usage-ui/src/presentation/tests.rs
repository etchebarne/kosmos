use kosmos_contracts::{UsageForecast, UsageWindow};

use super::*;

const HOUR: f64 = 60.0 * 60_000.0;

fn forecast(projected_percent: f64, exhausts_at: Option<f64>) -> Option<UsageForecast> {
    Some(UsageForecast { projected_percent, exhausts_at })
}

fn limit(window_minutes: u32, used_percent: f64, forecast: Option<UsageForecast>) -> ForecastedWindow {
    ForecastedWindow { window: UsageWindow { used_percent, window_minutes, resets_at: Some(10.0 * HOUR) }, forecast }
}

fn usage(provider: AgentId, windows: Vec<ForecastedWindow>) -> ProviderUsage {
    ProviderUsage { provider, status: UsageReadingStatus::Ok, windows, plan: None, error: None, failure_kind: None, updated_at: Some(0.0) }
}

fn failed(provider: AgentId, failure_kind: Option<UsageFailureKind>) -> ProviderUsage {
    ProviderUsage { status: UsageReadingStatus::Error, failure_kind, ..usage(provider, Vec::new()) }
}

mod which_window_an_agent_is_shown_by {
    use super::*;

    fn five_hour() -> ForecastedWindow {
        limit(300, 62.0, forecast(100.0, Some(2.0 * HOUR)))
    }

    fn weekly() -> ForecastedWindow {
        limit(10_080, 84.0, forecast(100.0, Some(17.0 * HOUR)))
    }

    fn claude() -> ProviderUsage {
        usage(AgentId::Claude, vec![five_hour(), weekly()])
    }

    #[test]
    fn by_default_the_one_that_runs_out_first_even_when_another_is_more_used() {
        assert_eq!(shown_window(&claude(), None), Some(&five_hour()));
    }

    #[test]
    fn with_nothing_running_out_the_one_that_ends_highest_and_without_forecasts_the_most_used() {
        let calm = usage(AgentId::Codex, vec![limit(300, 30.0, forecast(40.0, None)), limit(10_080, 20.0, forecast(70.0, None))]);
        assert_eq!(shown_window(&calm, None).map(|window| window.window.window_minutes), Some(10_080));
        let early = usage(AgentId::Codex, vec![limit(300, 30.0, None), limit(10_080, 20.0, None)]);
        assert_eq!(shown_window(&early, None).map(|window| window.window.window_minutes), Some(300));
    }

    #[test]
    fn the_users_pick_wins_while_that_window_exists() {
        assert_eq!(shown_window(&claude(), Some(10_080)), Some(&weekly()));
        assert_eq!(shown_window(&claude(), Some(1_440)), Some(&five_hour()));
    }
}

mod which_agent_the_card_features {
    use super::*;

    #[test]
    fn the_users_choice_while_it_has_windows_otherwise_the_most_used() {
        let gemini = usage(AgentId::Gemini, vec![limit(1_440, 93.0, None)]);
        let codex = usage(AgentId::Codex, vec![limit(300, 23.0, None)]);
        let waiting = failed(AgentId::Claude, None);
        let both = [codex.clone(), gemini.clone()];
        assert_eq!(featured_provider(&both, Some(AgentId::Codex)), Some(&codex));
        assert_eq!(featured_provider(&both, None), Some(&gemini));
        assert_eq!(featured_provider(&[codex, gemini.clone(), waiting.clone()], Some(AgentId::Claude)), Some(&gemini));
        assert_eq!(featured_provider(&[waiting], None), None);
    }
}

mod pace {
    use super::*;

    #[test]
    fn counts_down_to_running_out_and_says_when_it_already_has() {
        let running = limit(300, 62.0, forecast(100.0, Some(2.0 * HOUR)));
        assert_eq!(pace_of(&running, HOUR), Some(Pace::RunsOut { in_ms: HOUR }));
        assert_eq!(pace_of(&running, 2.0 * HOUR), Some(Pace::Reached));
        assert_eq!(pace_of(&limit(300, 100.0, None), 0.0), Some(Pace::Reached));
    }

    #[test]
    fn rounds_where_it_lands_and_stays_quiet_while_its_too_early_to_tell() {
        assert_eq!(pace_of(&limit(10_080, 41.0, forecast(58.87, None)), 0.0), Some(Pace::OnPace { projected_percent: 59 }));
        assert_eq!(pace_of(&limit(300, 5.0, None), 0.0), None);
    }

    #[test]
    fn is_red_once_it_runs_out_and_amber_when_it_ends_close_to_the_limit() {
        assert_eq!(pace_tone(Pace::RunsOut { in_ms: HOUR }), Tone::Urgent);
        assert_eq!(pace_tone(Pace::OnPace { projected_percent: 85 }), Tone::Warning);
        assert_eq!(pace_tone(Pace::OnPace { projected_percent: 59 }), Tone::Healthy);
        assert_eq!(pace_text(Pace::RunsOut { in_ms: 2.5 * HOUR }), "Out in ~2h 30m");
    }
}

mod order {
    use super::*;
    use kosmos_contracts::{AgentAuth, AgentAuthStatus, AgentReadiness, AgentStatus};

    fn agent(id: AgentId) -> AgentStatus {
        AgentStatus {
            id,
            name: "Agent".to_owned(),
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

    #[test]
    fn chips_follow_the_agents_whatever_the_numbers_do() {
        let providers = [usage(AgentId::Codex, vec![limit(300, 90.0, None)]), usage(AgentId::Claude, vec![limit(300, 10.0, None)])];
        let ordered = in_agent_order(&providers, &[agent(AgentId::Claude), agent(AgentId::Codex)]);
        assert_eq!(ordered.iter().map(|usage| usage.provider).collect::<Vec<_>>(), [AgentId::Claude, AgentId::Codex]);
    }

    #[test]
    fn rows_go_most_used_first_with_the_empty_ones_last() {
        let providers = [failed(AgentId::Grok, None), usage(AgentId::Claude, vec![limit(300, 0.0, None)]), usage(AgentId::Codex, vec![limit(300, 40.0, None)])];
        let ordered = by_most_used(&providers);
        assert_eq!(ordered.iter().map(|usage| usage.provider).collect::<Vec<_>>(), [AgentId::Codex, AgentId::Claude, AgentId::Grok]);
    }
}

mod wording {
    use super::*;

    #[test]
    fn plans_take_the_vendors_current_names() {
        assert_eq!(format_plan(Some("max_20x"), AgentId::Claude).as_deref(), Some("Ultra"));
        assert_eq!(format_plan(Some("max_5x"), AgentId::Claude).as_deref(), Some("Max"));
        assert_eq!(format_plan(Some("max_20x"), AgentId::Codex).as_deref(), Some("Max 20x"));
        assert_eq!(format_plan(Some("chatgpt-plus"), AgentId::Codex).as_deref(), Some("ChatGPT Plus"));
        assert_eq!(format_plan(Some(" Unknown "), AgentId::Codex), None);
        assert_eq!(format_plan(None, AgentId::Claude), None);
    }

    #[test]
    fn windows_are_named_by_their_length() {
        let labels = [45, 300, 1_440, 10_080, 20_160, 43_200, 90].map(window_label);
        assert_eq!(labels, ["45m", "5h", "1d", "wk", "2wk", "30d", "90m"]);
        assert_eq!([10_080, 43_200, 300].map(window_title), ["Weekly", "Monthly", "5h"]);
    }

    #[test]
    fn durations_are_whole_units_floored() {
        let minutes = |minutes: f64| format_reset_duration(minutes * 60_000.0);
        assert_eq!([minutes(47.9), minutes(60.0), minutes(234.0), minutes(1_440.0), minutes(2_640.0)], ["47m", "1h", "3h 54m", "1d", "1d 20h"]);
        assert_eq!([minutes(0.5), minutes(0.0), minutes(-3.0)], ["0m", "now", "now"]);
    }

    #[test]
    fn percentages_are_whole_and_clamped() {
        assert_eq!([-4.0, 0.4, 0.5, 58.87, 99.5, 140.0].map(whole_percent), [0, 0, 1, 59, 100, 100]);
    }

    #[test]
    fn tone_turns_amber_at_eighty_and_red_at_ninety() {
        assert_eq!([79.9, 80.0, 89.9, 90.0].map(usage_tone), [Tone::Healthy, Tone::Warning, Tone::Warning, Tone::Urgent]);
    }

    #[test]
    fn a_provider_without_windows_says_why() {
        let idle = ProviderUsage { status: UsageReadingStatus::Idle, ..usage(AgentId::Claude, Vec::new()) };
        assert_eq!(status_label(&idle, "Claude Code"), "Loading usage…");
        assert_eq!(status_label(&failed(AgentId::Grok, Some(UsageFailureKind::StaleToken)), "Grok Build"), "Updates when Grok Build runs");
        assert_eq!(status_label(&failed(AgentId::Codex, Some(UsageFailureKind::Server)), "Codex"), "Refresh failed");
        assert_eq!(status_label(&usage(AgentId::Codex, Vec::new()), "Codex"), "No usage data");
    }

    #[test]
    fn only_failures_someone_must_fix_count_as_stale() {
        assert!(is_stale(&failed(AgentId::Codex, Some(UsageFailureKind::Network))));
        assert!(!is_stale(&failed(AgentId::Grok, Some(UsageFailureKind::StaleToken))));
        assert!(!is_stale(&failed(AgentId::Opencode, Some(UsageFailureKind::NoSubscription))));
        assert!(!is_stale(&usage(AgentId::Claude, Vec::new())));
    }
}

mod countdown {
    use super::*;

    const MINUTE: f64 = 60_000.0;

    #[test]
    fn ticks_just_past_the_next_minute_or_the_next_hour_a_day_or_more_out() {
        assert_eq!(next_tick_delay(0.0, &[90.0 * MINUTE + 20_000.0]), Some(20_001.0));
        assert_eq!(next_tick_delay(0.0, &[30.0 * HOUR + 5.0 * MINUTE]), Some(5.0 * MINUTE + 1.0));
        assert_eq!(next_tick_delay(0.0, &[30.0 * HOUR + 5.0 * MINUTE, 3.0 * HOUR + 1_000.0]), Some(1_001.0));
    }

    #[test]
    fn nothing_ticks_once_every_countdown_is_due() {
        assert_eq!(next_tick_delay(10.0 * HOUR, &[10.0 * HOUR, HOUR]), None);
        assert_eq!(next_tick_delay(0.0, &[]), None);
    }

    #[test]
    fn every_reset_and_every_forecast_running_out_counts() {
        let windows = [limit(300, 62.0, forecast(100.0, Some(2.0 * HOUR))), limit(10_080, 20.0, None)];
        assert_eq!(countdown_times(&windows), [10.0 * HOUR, 2.0 * HOUR, 10.0 * HOUR]);
    }
}
