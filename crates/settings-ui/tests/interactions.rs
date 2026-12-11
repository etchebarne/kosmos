//! The screens driven as a user drives them: presses and time, against the state they change.

use kosmos_app::stores::shell::SettingsSection;
use kosmos_app::{Kosmos, Timer};
use kosmos_contracts::{ColorScheme, Corners, FollowUp, InterfaceFont, Surfaces, default_settings};
use kosmos_design::{Design, Mode, THEME_PRESETS};
use kosmos_server_link::ServerConnection;
use kosmos_settings::gallery_states::{colors_being_edited, server_form_filled};
use rune::{Cx, El, Env, Runtime, col};

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let mut layer = Vec::new();
    let body = match state.onboarding.completed {
        None => kosmos_settings::server_unreachable_screen(state, cx, &design, &mut layer),
        Some(false) if !state.onboarding.welcomed => kosmos_settings::welcome_screen(state, cx, &design, &mut layer),
        Some(false) => kosmos_settings::onboarding_screen(state, cx, &design, &mut layer),
        Some(true) => {
            kosmos_settings::settings_dialog(state, cx, &design, &mut layer);
            col().children(kosmos_settings::connection_item(state, cx, &design, &mut layer))
        }
    };
    rune_kit::root(body.w_full().h_full(), layer)
}

fn app(change: impl FnOnce(&mut Kosmos)) -> Runtime<Kosmos> {
    let mut state = Kosmos::default();
    state.settings.settings = Some(default_settings());
    state.onboarding.completed = Some(true);
    change(&mut state);
    let mut runtime = Runtime::new(state, view, (1280.0, 800.0), Env::new(true, 1.0));
    runtime.frame(0.0);
    runtime
}

fn settings_at(section: SettingsSection) -> Runtime<Kosmos> {
    app(|state| state.shell.open_settings(section))
}

fn press(runtime: &mut Runtime<Kosmos>, key: &str) {
    let (x, y) = runtime.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    runtime.pointer_down(x, y);
    runtime.pointer_up(x, y);
    runtime.frame(1.0 / 60.0);
}

/// Lets `seconds` pass and runs whatever timers came due, as the window's `poll` does.
fn wait(runtime: &mut Runtime<Kosmos>, until: f64) {
    runtime.frame(until);
    runtime.update(|state, tx| {
        let now = tx.clock();
        kosmos_app::kosmos::poll(state, now, tx);
    });
    runtime.frame(until);
}

fn appearance(runtime: &Runtime<Kosmos>) -> kosmos_contracts::Appearance {
    runtime.state.appearance().clone()
}

#[test]
fn picking_a_mode_shows_it_at_once_and_queues_one_save() {
    let mut runtime = settings_at(SettingsSection::Appearance);
    press(&mut runtime, "settings-scheme-item-1");
    assert_eq!(appearance(&runtime).scheme, ColorScheme::Light);
    assert!(runtime.state.timers.is_armed(Timer::SaveSettings));
}

#[test]
fn picking_a_theme_sets_both_appearances() {
    let mut runtime = settings_at(SettingsSection::Appearance);
    press(&mut runtime, "settings-theme-item-1");
    let ocean = &THEME_PRESETS[1];
    assert_eq!((appearance(&runtime).light, appearance(&runtime).dark), (ocean.light(), ocean.dark()));
}

#[test]
fn font_corners_and_surfaces_are_each_one_press() {
    let mut runtime = settings_at(SettingsSection::Appearance);
    runtime.wheel(760.0, 400.0, -600.0);
    runtime.frame(0.1);
    press(&mut runtime, "settings-font-item-2");
    press(&mut runtime, "settings-corners-item-2");
    press(&mut runtime, "settings-surfaces-item-1");
    let shown = appearance(&runtime);
    assert_eq!((shown.font, shown.corners, shown.surfaces), (InterfaceFont::Geist, Corners::Round, Surfaces::Flat));
}

#[test]
fn a_color_set_by_the_user_can_be_handed_back_to_the_palette() {
    let mut runtime = app(|state| {
        if let Some(settings) = &mut state.settings.settings {
            settings.appearance.dark.surface = Some("#222222".into());
        }
        state.shell.open_settings(SettingsSection::Appearance);
        colors_being_edited(state, Mode::Dark, false);
    });
    runtime.wheel(760.0, 400.0, -700.0);
    runtime.frame(0.1);
    press(&mut runtime, "settings-color-surface-reset");
    assert_eq!(appearance(&runtime).dark.surface, None);
    assert!(runtime.find("settings-color-surface-reset").is_none());
}

#[test]
fn the_swatch_opens_its_picker_and_a_press_in_the_square_changes_the_color() {
    let mut runtime = app(|state| {
        state.shell.open_settings(SettingsSection::Appearance);
        colors_being_edited(state, Mode::Dark, false);
    });
    runtime.wheel(760.0, 400.0, -500.0);
    runtime.frame(0.1);
    assert!(runtime.find("settings-color-accent-content").is_none());
    press(&mut runtime, "settings-color-accent-swatch");
    runtime.frame(0.5);
    let before = appearance(&runtime).dark.accent;
    let (x, y) = runtime.find("square").expect("the picker's square is on screen");
    runtime.pointer_down(x + 30.0, y + 20.0);
    runtime.pointer_up(x + 30.0, y + 20.0);
    runtime.frame(0.6);
    let after = appearance(&runtime).dark.accent;
    assert_ne!(before, after);
    assert!(kosmos_design::color_space::is_hex_color(&after), "{after}");
    assert_eq!(appearance(&runtime).light, default_settings().appearance.light);
}

#[test]
fn the_sections_switch_and_the_dialog_closes() {
    let mut runtime = settings_at(SettingsSection::Appearance);
    press(&mut runtime, "settings-sections-tab-1");
    assert_eq!(runtime.state.shell.settings_section, SettingsSection::Chat);
    press(&mut runtime, "settings-follow-up-item-1");
    assert_eq!(runtime.state.settings.settings.as_ref().map(|settings| settings.chat.follow_up), Some(FollowUp::Queue));
    press(&mut runtime, "settings-close");
    assert!(!runtime.state.shell.settings_open);
    runtime.frame(1.0);
    assert!(runtime.find("settings-close").is_none());
}

#[test]
fn the_status_bar_entry_opens_the_server_section() {
    let mut runtime = app(|state| {
        state.connection.connection = Some(ServerConnection { url: "wss://box.example:7717/?token=secret".into(), remote: true });
        state.connection.connected = true;
    });
    press(&mut runtime, "connection-item");
    assert!(runtime.state.shell.settings_open);
    assert_eq!(runtime.state.shell.settings_section, SettingsSection::Server);
    assert!(runtime.find("server-use-this-computer").is_some());
}

#[test]
fn connecting_needs_both_fields_and_a_refusal_stays_on_screen() {
    let mut runtime = settings_at(SettingsSection::Server);
    assert!(runtime.find("server-refusal").is_none() && runtime.find("server-use-this-computer").is_none());
    runtime.update(|state, _| server_form_filled(state, "box.example", "wrong", false, Some("The server refused the token.")));
    runtime.frame(0.1);
    assert!(runtime.find("server-refusal").is_some());
    press(&mut runtime, "server-token-toggle");
    assert!(runtime.find("server-refusal").is_some());
}

#[test]
fn the_welcome_leaves_by_itself_and_then_the_setup_shows() {
    let mut runtime = app(|state| state.onboarding.completed = Some(false));
    assert!(runtime.find("welcome-mark").is_some());
    wait(&mut runtime, 1.0);
    assert!(!runtime.state.onboarding.welcomed);
    wait(&mut runtime, 1.7);
    assert!(!runtime.state.onboarding.welcomed, "the mark leaves before the setup shows");
    wait(&mut runtime, 2.1);
    assert!(runtime.state.onboarding.welcomed);
    assert!(runtime.find("onboarding-continue").is_some());
}

#[test]
fn a_press_skips_the_welcome() {
    let mut runtime = app(|state| state.onboarding.completed = Some(false));
    press(&mut runtime, "welcome");
    wait(&mut runtime, 0.4);
    assert!(runtime.state.onboarding.welcomed);
}

#[test]
fn continuing_waits_for_a_ready_agent_and_skipping_does_not() {
    let onboarding = |state: &mut Kosmos| {
        state.onboarding.completed = Some(false);
        state.onboarding.welcomed = true;
    };
    let mut runtime = app(onboarding);
    press(&mut runtime, "onboarding-continue");
    assert_eq!(runtime.state.onboarding.completed, Some(false));
    press(&mut runtime, "onboarding-skip");
    assert_eq!(runtime.state.onboarding.completed, Some(true));
}

#[test]
fn the_unreachable_screen_says_why_this_computers_server_failed() {
    let mut runtime = app(|state| {
        state.onboarding.completed = None;
        state.connection.failure = Some("node was not found".into());
    });
    runtime.frame(0.1);
    assert!(runtime.find("server-failure").is_some());
    assert!(runtime.find("server-form").is_none());
}

#[test]
fn the_unreachable_screen_offers_the_way_back_from_a_remote_server() {
    let mut runtime = app(|state| {
        state.onboarding.completed = None;
        state.connection.waited = true;
        state.connection.connection = Some(ServerConnection { url: "wss://box.example:7717/?token=secret".into(), remote: true });
    });
    runtime.frame(0.1);
    assert!(runtime.find("server-use-this-computer").is_some());
}
