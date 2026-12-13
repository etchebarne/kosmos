//! The agents' screens on one window, a scene per state, to check them by eye without a server:
//! `cargo run -p kosmos-agents-ui --example agents-gallery -- --scene job-install-dark --snap out.png`.
//! Scenes are `<page>-<dark|light>`.

use kosmos_agents_ui::fixtures::{agent, job, update};
use kosmos_agents_ui::{agent_shelf, job_dialog, running_job_item};
use kosmos_app::Kosmos;
use kosmos_app::stores::shell::SettingsSection;
use kosmos_contracts::{AgentId, AgentJob, AgentJobKind, AgentJobPhase, AgentReadiness, AgentStatus, ColorScheme, default_settings};
use kosmos_design::components::STATUS_BAR_HEIGHT;
use kosmos_design::typography::medium;
use kosmos_design::{Design, fonts};
use rune::{AppSpec, Cx, El, col, row, text};

const INSTALLING: &str = concat!(
    "\x1b[1mInstalling Claude Code\x1b[0m\r\n",
    "\r\n",
    "\x1b[32m✔\x1b[0m Detected platform \x1b[36mlinux-x64\x1b[0m\r\n",
    "\x1b[32m✔\x1b[0m Resolved version \x1b[1;33m2.1.0\x1b[0m \x1b[2m(stable channel)\x1b[0m\r\n",
    "\x1b[34m⠹\x1b[0m Downloading \x1b[4mhttps://downloads.claude.ai/claude-code/2.1.0/linux-x64\x1b[0m\r\n",
    "  \x1b[32m██████████████████████████▌\x1b[90m░░░░░░░░░░░░░\x1b[0m  66%  \x1b[2m41.2 MB / 62.4 MB\x1b[0m\r\n",
    "\r\n",
    "\x1b[38;5;208mwarn\x1b[0m ~/.local/bin is not on your PATH yet\r\n",
    "\x1b[38;2;130;170;255minfo\x1b[0m It will be added to \x1b[3m~/.bashrc\x1b[0m\r\n",
    "\x1b[41;97m FAIL \x1b[0m \x1b[42;30m PASS \x1b[0m \x1b[7m inverse \x1b[0m \x1b[9mstruck\x1b[0m\r\n",
);

const SIGNING_IN: &str = concat!(
    "\x1b[1mSign in to Claude Code\x1b[0m\r\n",
    "\r\n",
    "Open this link in your browser to sign in:\r\n",
    "\r\n",
    "  \x1b[4;34mhttps://claude.ai/oauth/authorize?code=true&client_id=9d1c250a\x1b[0m\r\n",
    "\r\n",
    "  █▀▀▀▀▀█ ▄▀ ▄█ █▀▀▀▀▀█\r\n",
    "  █ ███ █ ▀█▄▀▄ █ ███ █\r\n",
    "  █ ▀▀▀ █ █ ▀▄▀ █ ▀▀▀ █\r\n",
    "  ▀▀▀▀▀▀▀ ▀ █ ▀ ▀▀▀▀▀▀▀\r\n",
    "  ▀█▄▀▄▄▀▄▀▀█▄ ▀▄█▀▄▀ ▄\r\n",
    "  ▀▀▀▀▀▀▀ ▀▄▀█▄▀█ ▀▄▀▄▀\r\n",
    "\r\n",
    "\x1b[?2004h\x1b[36m?\x1b[0m Paste the code from your browser \x1b[2m›\x1b[0m ",
);

const FINISHED: &str = concat!(
    "\x1b[32m✔\x1b[0m Downloaded 62.4 MB\r\n",
    "\x1b[32m✔\x1b[0m Installed to ~/.local/bin/claude\r\n",
    "\r\n",
    "\x1b[1;32mClaude Code 2.1.0 is installed.\x1b[0m\r\n",
);

const FAILED: &str = concat!(
    "\x1b[32m✔\x1b[0m Detected platform linux-x64\r\n",
    "\x1b[31m✖\x1b[0m Downloading the installer\r\n",
    "\r\n",
    "\x1b[1;31merror\x1b[0m: could not resolve host: downloads.claude.ai\r\n",
    "curl: (6) Could not resolve host\r\n",
);

#[derive(Clone, Copy, PartialEq, Default)]
enum Page {
    #[default]
    Shelf,
    StatusBar,
}

fn init() -> Kosmos {
    with_settings(ColorScheme::Dark)
}

fn with_settings(scheme: ColorScheme) -> Kosmos {
    let mut app = Kosmos::default();
    let mut settings = default_settings();
    settings.appearance.scheme = scheme;
    app.settings.settings = Some(settings);
    app
}

fn with_job(status: AgentStatus, job: AgentJob) -> AgentStatus {
    AgentStatus { job: Some(job), ..status }
}

/// An agent in each state a card can show.
fn every_state() -> Vec<AgentStatus> {
    let ready = AgentStatus { auth: kosmos_contracts::AgentAuth { account: Some("ada@example.com".into()), ..agent(AgentId::Claude, AgentReadiness::Ready).auth }, ..agent(AgentId::Claude, AgentReadiness::Ready) };
    let outdated = AgentStatus { update: Some(update("0.42.0", true)), version: Some("0.41.2".into()), ..agent(AgentId::Codex, AgentReadiness::Ready) };
    let attention = AgentStatus { message: Some("Couldn't read the keychain".into()), ..agent(AgentId::Grok, AgentReadiness::Attention) };
    vec![ready, outdated, agent(AgentId::Gemini, AgentReadiness::SignIn), agent(AgentId::Opencode, AgentReadiness::Install), attention]
}

fn shelf(app: &mut Kosmos) {
    app.agents.agents = every_state();
}

/// The states that are on their way somewhere: a first check, a job under way, a failed request.
fn shelf_busy(app: &mut Kosmos) {
    let installing = with_job(agent(AgentId::Codex, AgentReadiness::Install), job("install", AgentJobKind::Install, AgentJobPhase::Running, ""));
    let manual = AgentStatus { update: Some(update("3.0.1", false)), ..agent(AgentId::Opencode, AgentReadiness::Ready) };
    app.agents.agents = vec![agent(AgentId::Claude, AgentReadiness::Checking), installing, agent(AgentId::Gemini, AgentReadiness::SignIn), manual, agent(AgentId::Grok, AgentReadiness::Install)];
    app.agents.starting.insert(AgentId::Gemini);
    app.agents.errors.insert(AgentId::Grok, "The installer could not be downloaded".into());
}

fn open_job(app: &mut Kosmos, status: AgentStatus, job: AgentJob) {
    let id = status.id;
    app.agents.agents = every_state().into_iter().map(|other| if other.id == id { with_job(status.clone(), job.clone()) } else { other }).collect();
    app.shell.open_settings(SettingsSection::Agents);
    app.shell.open_job(id);
}

fn job_install(app: &mut Kosmos) {
    open_job(app, agent(AgentId::Claude, AgentReadiness::Install), job("install", AgentJobKind::Install, AgentJobPhase::Running, INSTALLING));
}

fn job_sign_in(app: &mut Kosmos) {
    open_job(app, agent(AgentId::Claude, AgentReadiness::SignIn), job("sign-in", AgentJobKind::SignIn, AgentJobPhase::Running, SIGNING_IN));
}

fn job_done(app: &mut Kosmos) {
    open_job(app, agent(AgentId::Claude, AgentReadiness::Ready), job("install", AgentJobKind::Install, AgentJobPhase::Succeeded, FINISHED));
}

fn job_failed(app: &mut Kosmos) {
    open_job(app, agent(AgentId::Claude, AgentReadiness::Install), job("install", AgentJobKind::Install, AgentJobPhase::Failed, FAILED));
}

fn job_starting(app: &mut Kosmos) {
    app.agents.agents = every_state();
    app.agents.starting.insert(AgentId::Opencode);
    app.shell.open_job(AgentId::Opencode);
}

fn status_bar(app: &mut Kosmos) {
    shelf_busy(app);
}

fn show(app: &mut Kosmos, page: Page, scheme: ColorScheme, fill: fn(&mut Kosmos)) {
    *app = with_settings(scheme);
    *app.features.get_mut::<Page>() = page;
    fill(app);
}

macro_rules! scenes {
    ($($name:literal => $page:ident, $fill:ident),* $(,)?) => {
        &[$(
            (concat!($name, "-dark"), |app| show(app, Page::$page, ColorScheme::Dark, $fill)),
            (concat!($name, "-light"), |app| show(app, Page::$page, ColorScheme::Light, $fill)),
        )*]
    };
}

type Scene = (&'static str, fn(&mut Kosmos));

const SCENES: &[Scene] = scenes! {
    "shelf" => Shelf, shelf,
    "shelf-busy" => Shelf, shelf_busy,
    "job-install" => Shelf, job_install,
    "job-sign-in" => Shelf, job_sign_in,
    "job-done" => Shelf, job_done,
    "job-failed" => Shelf, job_failed,
    "job-starting" => Shelf, job_starting,
    "status-bar" => StatusBar, status_bar,
};

fn view(app: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(app.appearance(), cx.system_dark());
    let theme = &design.theme;
    let mut layer = Vec::new();
    let heading = |words: &str| text(words).font(medium(theme.text.title)).color(theme.foreground);
    let page = match app.features.get::<Page>().copied().unwrap_or_default() {
        Page::Shelf => col().gap(20.0).w(760.0).child(heading("Agents")).child(agent_shelf(app, cx, &design, &mut layer)),
        Page::StatusBar => {
            let item = running_job_item(app, cx, &design, &mut layer);
            let bar = row().h(STATUS_BAR_HEIGHT).w_full().justify_end().pt(1.0).border_sides([1.0, 0.0, 0.0, 0.0], theme.border).children(item);
            col().gap(20.0).w(760.0).child(heading("Status bar")).child(bar)
        }
    };
    job_dialog(app, cx, &design, &mut layer);
    let body = col().w_full().h_full().fill(theme.background).padding(24.0).child(page);
    rune_kit::root(body, layer)
}

fn main() {
    rune::run(AppSpec::<Kosmos> {
        scenes: SCENES,
        fonts: fonts::FONTS,
        families: fonts::families(default_settings().appearance.font),
        ..AppSpec::new("Kosmos agents", (1280.0, 800.0), init, view)
    });
}
