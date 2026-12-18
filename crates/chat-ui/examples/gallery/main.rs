//! The conversation on one window, a scene per state, to check it by eye without a server:
//! `cargo run -p kosmos-chat --example chat-gallery -- --snap out.png --scene running-dark`.

mod conversations;

use conversations::{CWD, THREAD};
use kosmos_app::stores::chat::NewThread;
use kosmos_app::stores::drafts::new_thread_draft;
use kosmos_app::stores::settings::SettingsStore;
use kosmos_app::{Kosmos, PaneContext, kosmos};
use kosmos_chat::wall_clock::now_ms;
use kosmos_chat::{chat_images, new_thread_view, thread_view};
use kosmos_contracts::{
    AccessMode, AgentAuth, AgentAuthStatus, AgentId, AgentReadiness, AgentStatus, ChatSnapshot, ColorScheme, Message, Settings, Tab, TurnSelection, Workspace,
    default_settings, single_pane_layout,
};
use kosmos_design::{Design, fonts};
use rune::{AppSpec, Cx, El, Tx, col};

const TAB: &str = "tab";
const PANE: PaneContext = PaneContext { pane_id: "pane", focused: true };

/// Which screen the gallery is showing.
#[derive(Default, Clone, Copy, PartialEq)]
enum Shown {
    #[default]
    Thread,
    NewThread,
}

fn settings(scheme: ColorScheme) -> SettingsStore {
    let mut settings: Settings = default_settings();
    settings.appearance.scheme = scheme;
    let mut store = SettingsStore::default();
    store.settings = Some(settings);
    store
}

fn claude() -> AgentStatus {
    AgentStatus {
        id: AgentId::Claude,
        name: "Claude Code".into(),
        readiness: AgentReadiness::Ready,
        checking: false,
        installed: true,
        version: Some("2.1.0".into()),
        channel: None,
        auth: AgentAuth { status: AgentAuthStatus::Authenticated, account: None },
        update: None,
        message: None,
        job: None,
    }
}

fn init() -> Kosmos {
    let mut state = Kosmos { settings: settings(ColorScheme::Dark), ..Kosmos::default() };
    state.agents.agents = vec![claude()];
    state
}

fn show(state: &mut Kosmos, shown: Shown, scheme: ColorScheme) {
    state.settings = settings(scheme);
    *state.features.get_mut::<Shown>() = shown;
}

fn show_chat(state: &mut Kosmos, chat: ChatSnapshot, scheme: ColorScheme) {
    show(state, Shown::Thread, scheme);
    state.chats.chats.insert(chat.thread_id.clone(), chat);
}

fn show_pictures(state: &mut Kosmos, scheme: ColorScheme) {
    show_chat(state, conversations::pictures(now_ms()), scheme);
    [conversations::PICTURE_TURN_FOLD, conversations::PICTURE_CALL].iter().for_each(|row| state.timeline_views.set_open(THREAD, row, true));
    chat_images::hold(state, 1.0, THREAD, conversations::SCREENSHOT, include_bytes!("screenshot.png").to_vec());
    chat_images::hold(state, 1.0, THREAD, conversations::TALL_SHOT, include_bytes!("tall.png").to_vec());
}

fn first_message() -> Message {
    let selection = TurnSelection { model: None, effort: None, access: AccessMode::Auto };
    Message { text: "Find out why the fold label reads too long after a steer.".into(), attachments: Vec::new(), selection }
}

fn show_starting(state: &mut Kosmos, scheme: ColorScheme) {
    show(state, Shown::NewThread, scheme);
    let first = NewThread { message: first_message(), agent_id: AgentId::Claude, cwd: CWD.into() };
    state.chats.starting.insert(new_thread_draft(TAB), first);
}

fn show_start_error(state: &mut Kosmos, scheme: ColorScheme) {
    show(state, Shown::NewThread, scheme);
    state.chats.start_errors.insert(new_thread_draft(TAB), "Claude Code isn't signed in. Run `claude login`, then try again.".into());
}

fn show_open_error(state: &mut Kosmos, scheme: ColorScheme) {
    show(state, Shown::Thread, scheme);
    state.chats.errors.insert(THREAD.into(), "This thread's history couldn't be read: the session file is missing.".into());
}

fn show_send_error(state: &mut Kosmos, scheme: ColorScheme) {
    show_chat(state, conversations::queued(now_ms()), scheme);
    state.chats.errors.insert(THREAD.into(), "The message couldn't be sent: connection closed".into());
}

fn show_opened(state: &mut Kosmos, scheme: ColorScheme) {
    show_chat(state, conversations::finished(now_ms()), scheme);
    for row in ["u1:fold", "u2:fold", "r2:work", "t4", "t5", "r2"] {
        state.timeline_views.set_open(THREAD, row, true);
    }
}

type Scene = (&'static str, fn(&mut Kosmos));

macro_rules! scenes {
    ($($name:literal => $show:expr),* $(,)?) => {
        &[$(
            (concat!($name, "-dark"), |state| $show(state, ColorScheme::Dark)),
            (concat!($name, "-light"), |state| $show(state, ColorScheme::Light)),
        )*]
    };
}

const SCENES: &[Scene] = scenes! {
    "finished" => |state: &mut Kosmos, scheme| show_chat(state, conversations::finished(now_ms()), scheme),
    "opened" => show_opened,
    "running" => |state: &mut Kosmos, scheme| show_chat(state, conversations::streaming(now_ms()), scheme),
    "writing" => |state: &mut Kosmos, scheme| show_chat(state, conversations::writing(now_ms()), scheme),
    "thinking" => |state: &mut Kosmos, scheme| show_chat(state, conversations::thinking(now_ms()), scheme),
    "failed" => |state: &mut Kosmos, scheme| show_chat(state, conversations::failed(now_ms()), scheme),
    "stopped" => |state: &mut Kosmos, scheme| show_chat(state, conversations::stopped(now_ms()), scheme),
    "approval" => |state: &mut Kosmos, scheme| show_chat(state, conversations::approval(now_ms()), scheme),
    "question" => |state: &mut Kosmos, scheme| show_chat(state, conversations::question(now_ms()), scheme),
    "queued" => |state: &mut Kosmos, scheme| show_chat(state, conversations::queued(now_ms()), scheme),
    "send-error" => show_send_error,
    "attachments" => |state: &mut Kosmos, scheme| show_chat(state, conversations::attachments(now_ms()), scheme),
    "pictures" => show_pictures,
    "long" => |state: &mut Kosmos, scheme| show_chat(state, conversations::long(now_ms(), 2_000), scheme),
    "opening" => |state: &mut Kosmos, scheme| show(state, Shown::Thread, scheme),
    "open-error" => show_open_error,
    "new-thread" => |state: &mut Kosmos, scheme| show(state, Shown::NewThread, scheme),
    "starting" => show_starting,
    "start-error" => show_start_error,
};

fn workspace() -> Workspace {
    Workspace { path: CWD.into(), name: "kosmos".into(), layout: single_pane_layout(PANE.pane_id, Tab::NewThread { id: TAB.into() }) }
}

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let mut layer = Vec::new();
    let screen = match state.features.get::<Shown>().copied().unwrap_or_default() {
        Shown::Thread => thread_view(state, cx, &design, &mut layer, THREAD, PANE),
        Shown::NewThread => new_thread_view(state, cx, &design, &mut layer, TAB, &workspace(), PANE),
    };
    kosmos_chat::picture_viewer(state, cx, &design, &mut layer);
    let body = col().w_full().h_full().fill(design.theme.background).child(screen);
    rune_kit::root(body, layer)
}

fn poll(state: &mut Kosmos, now: f64, tx: &mut Tx) -> bool {
    kosmos::poll(state, now, tx) | kosmos_chat::poll(state, now, tx)
}

fn main() {
    rune::run(AppSpec::<Kosmos> {
        scenes: SCENES,
        fonts: fonts::FONTS,
        families: fonts::families(default_settings().appearance.font),
        poll: Some(poll),
        ..AppSpec::new("Kosmos conversation", (1280.0, 800.0), init, view)
    });
}
