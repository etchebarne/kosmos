//! The settings dialog, the server screens and onboarding on one window, a scene per state, to
//! check them by eye without the app or a server:
//! `cargo run -p kosmos-settings --example settings-gallery -- --scene appearance-light --snap out.png`.
//! Most scenes come as `<name>-dark`, `-light`, `-dark-flat` and `-light-flat`.

use kosmos_app::Kosmos;
use kosmos_app::stores::shell::SettingsSection;
use kosmos_contracts::{AgentAuth, AgentAuthStatus, AgentId, AgentReadiness, AgentStatus, ColorScheme, Surfaces, default_settings};
use kosmos_design::components::STATUS_BAR_HEIGHT;
use kosmos_design::spacing::space;
use kosmos_design::{Design, Mode, THEME_PRESETS, fonts};
use kosmos_server_link::ServerConnection;
use kosmos_settings::gallery_states::{colors_being_edited, server_form_filled};
use rune::{AppSpec, Cx, El, col, row, text};

#[derive(Default, Clone, Copy)]
enum Page {
    /// The app behind the dialog: an empty workspace over the status bar.
    #[default]
    Workspace,
    Unreachable,
    Welcome,
    Onboarding,
}

const REMOTE: &str = "wss://studio.example:7717/?token=secret";
const LOCAL: &str = "ws://127.0.0.1:41733/?token=secret";

fn init() -> Kosmos {
    let mut state = Kosmos::default();
    state.settings.settings = Some(default_settings());
    state.onboarding.completed = Some(true);
    state.agents.agents = agents();
    connect(&mut state, LOCAL, false, true);
    state
}

fn agent(id: AgentId, name: &str, readiness: AgentReadiness) -> AgentStatus {
    let installed = readiness != AgentReadiness::Install;
    let signed_in = readiness == AgentReadiness::Ready;
    AgentStatus {
        id,
        name: name.into(),
        readiness,
        checking: false,
        installed,
        version: installed.then(|| "2.1.0".to_owned()),
        channel: None,
        auth: AgentAuth { status: if signed_in { AgentAuthStatus::Authenticated } else { AgentAuthStatus::Unauthenticated }, account: signed_in.then(|| "ada@example.com".to_owned()) },
        update: None,
        message: None,
        job: None,
    }
}

fn agents() -> Vec<AgentStatus> {
    vec![
        agent(AgentId::Claude, "Claude Code", AgentReadiness::Ready),
        agent(AgentId::Codex, "Codex", AgentReadiness::SignIn),
        agent(AgentId::Gemini, "Gemini", AgentReadiness::Install),
    ]
}

fn connect(state: &mut Kosmos, url: &str, remote: bool, connected: bool) {
    state.connection.connection = Some(ServerConnection { url: url.into(), remote });
    state.connection.connected = connected;
}

fn look(state: &mut Kosmos, scheme: ColorScheme, surfaces: Surfaces) {
    if let Some(settings) = &mut state.settings.settings {
        settings.appearance.scheme = scheme;
        settings.appearance.surfaces = surfaces;
    }
}

fn section(state: &mut Kosmos, section: SettingsSection) {
    state.shell.open_settings(section);
}

fn preset(state: &mut Kosmos, id: &str) {
    let picked = THEME_PRESETS.iter().find(|preset| preset.id == id);
    if let (Some(preset), Some(settings)) = (picked, &mut state.settings.settings) {
        settings.appearance.light = preset.light();
        settings.appearance.dark = preset.dark();
    }
}

fn page(state: &mut Kosmos, page: Page) {
    *state.features.get_mut::<Page>() = page;
}

fn appearance(state: &mut Kosmos) {
    section(state, SettingsSection::Appearance);
}

fn appearance_preset(state: &mut Kosmos) {
    preset(state, "ocean");
    section(state, SettingsSection::Appearance);
    colors_being_edited(state, Mode::Dark, false);
}

fn appearance_picker(state: &mut Kosmos) {
    preset(state, "ember");
    section(state, SettingsSection::Appearance);
    colors_being_edited(state, Mode::Dark, true);
}

fn appearance_own_colors(state: &mut Kosmos) {
    preset(state, "forest");
    if let Some(settings) = &mut state.settings.settings {
        settings.appearance.dark.surface = Some("#14201a".into());
        settings.appearance.light.surface = Some("#ffffff".into());
    }
    section(state, SettingsSection::Appearance);
    colors_being_edited(state, Mode::Dark, false);
}

fn chat(state: &mut Kosmos) {
    if let Some(settings) = &mut state.settings.settings {
        settings.chat.auto_compact_at = Some(400_000);
    }
    section(state, SettingsSection::Chat);
}

fn agents_section(state: &mut Kosmos) {
    section(state, SettingsSection::Agents);
}

fn server_local(state: &mut Kosmos) {
    section(state, SettingsSection::Server);
}

fn server_remote(state: &mut Kosmos) {
    connect(state, REMOTE, true, true);
    section(state, SettingsSection::Server);
}

fn server_error(state: &mut Kosmos) {
    server_form_filled(state, "studio.example", "not-the-token", false, Some("The server at studio.example refused the token."));
    section(state, SettingsSection::Server);
}

fn server_busy(state: &mut Kosmos) {
    connect(state, REMOTE, true, true);
    server_form_filled(state, "home.example:7717", "a-long-token", true, None);
    section(state, SettingsSection::Server);
}

fn connection_remote(state: &mut Kosmos) {
    connect(state, REMOTE, true, true);
}

fn connection_reconnecting(state: &mut Kosmos) {
    connect(state, REMOTE, true, false);
}

fn unreachable_remote(state: &mut Kosmos) {
    connect(state, REMOTE, true, false);
    state.onboarding.completed = None;
    state.connection.waited = true;
    page(state, Page::Unreachable);
}

fn unreachable_local(state: &mut Kosmos) {
    state.connection.connection = None;
    state.connection.connected = false;
    state.onboarding.completed = None;
    state.connection.failure = Some("The Kosmos server could not be started: node was not found on this computer's PATH.".into());
    page(state, Page::Unreachable);
}

fn welcome(state: &mut Kosmos) {
    state.onboarding.completed = Some(false);
    page(state, Page::Welcome);
}

fn onboarding(state: &mut Kosmos) {
    state.onboarding.completed = Some(false);
    state.onboarding.welcomed = true;
    page(state, Page::Onboarding);
}

fn onboarding_none_ready(state: &mut Kosmos) {
    state.agents.agents.retain(|agent| agent.id != AgentId::Claude);
    onboarding(state);
}

macro_rules! scenes {
    ($($name:literal => $setup:ident),* $(,)?) => {
        &[$(
            (concat!($name, "-dark"), |state| { look(state, ColorScheme::Dark, Surfaces::Textured); $setup(state) }),
            (concat!($name, "-light"), |state| { look(state, ColorScheme::Light, Surfaces::Textured); $setup(state) }),
            (concat!($name, "-dark-flat"), |state| { look(state, ColorScheme::Dark, Surfaces::Flat); $setup(state) }),
            (concat!($name, "-light-flat"), |state| { look(state, ColorScheme::Light, Surfaces::Flat); $setup(state) }),
        )*]
    };
}

type Scene = (&'static str, fn(&mut Kosmos));

const SCENES: &[Scene] = scenes! {
    "appearance" => appearance,
    "appearance-preset" => appearance_preset,
    "appearance-picker" => appearance_picker,
    "appearance-own-colors" => appearance_own_colors,
    "chat" => chat,
    "agents" => agents_section,
    "server-local" => server_local,
    "server-remote" => server_remote,
    "server-error" => server_error,
    "server-busy" => server_busy,
    "connection-remote" => connection_remote,
    "connection-reconnecting" => connection_reconnecting,
    "unreachable-remote" => unreachable_remote,
    "unreachable-local" => unreachable_local,
    "welcome" => welcome,
    "onboarding" => onboarding,
    "onboarding-none-ready" => onboarding_none_ready,
};

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let mut layer = Vec::new();
    let body = match state.features.get::<Page>().copied().unwrap_or_default() {
        Page::Workspace => workspace(state, cx, &design, &mut layer),
        Page::Unreachable => kosmos_settings::server_unreachable_screen(state, cx, &design, &mut layer),
        Page::Welcome => kosmos_settings::welcome_screen(state, cx, &design, &mut layer),
        Page::Onboarding => kosmos_settings::onboarding_screen(state, cx, &design, &mut layer),
    };
    rune_kit::root(body.w_full().h_full().fill(design.theme.background), layer)
}

fn workspace(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    let theme = &design.theme;
    let connection = kosmos_settings::connection_item(state, cx, design, layer);
    let status = row()
        .w_full()
        .h(STATUS_BAR_HEIGHT)
        .px(space(1.0))
        .justify_between()
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.border)
        .child(text("status bar").font(theme.text.xs).color(theme.faint_foreground).px(space(2.0)).self_center())
        .child(row().h_full().children(connection));
    kosmos_settings::settings_dialog(state, cx, design, layer);
    col().child(col().grow(1.0)).child(status)
}

fn main() {
    rune::run(AppSpec::<Kosmos> {
        scenes: SCENES,
        fonts: fonts::FONTS,
        families: fonts::families(default_settings().appearance.font),
        poll: Some(kosmos_app::kosmos::poll),
        ..AppSpec::new("Kosmos settings", (1280.0, 800.0), init, view)
    });
}
