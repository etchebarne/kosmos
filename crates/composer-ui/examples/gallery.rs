//! The composer in its important states, to check by eye without the app or a server:
//! `cargo run -p kosmos-composer --example composer-gallery -- --scene draft-light --snap out.png`.
//! Scenes are `<state>-<dark|light>`.

use kosmos_app::Kosmos;
use kosmos_app::stores::drafts::{self, Draft, DraftAttachment};
use kosmos_contracts::{
    AccessMode, AgentAuth, AgentAuthStatus, AgentChatOptions, AgentId, AgentReadiness, AgentStatus, Branches, ChatAttachment, ChatUsage, ColorScheme, EffortOption, FollowUp, Message,
    ModelOption, SlashCommand, default_settings,
};
use kosmos_composer::{Composer, ComposerActions, ComposerAnswer, ComposerHost, Staged, branch_menu, focus, key_capture, stage, stage_branches};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant};
use kosmos_design::{Design, fonts, icons};
use rune::{AppSpec, ClipboardImage, Cx, El, Key, KeyEvent, Mods, Tx, col, row, spacer, text};

const DRAFT: &str = "thread-1";
const CWD: &str = "/home/ana/code/kosmos";

#[derive(Clone, Copy, Default, PartialEq)]
enum Shown {
    #[default]
    NewThread,
    Draft,
    Slash,
    ModelPicker,
    AccessMenu,
    BranchMenu,
    Running,
    Steering,
    Queueing,
    Stopping,
    QueueHeld,
    Answering,
    Blocked,
    CompactOffer,
    DragOver,
}

/// Which state the window shows; kept beside the app's own state, as any feature's view state is.
#[derive(Default)]
struct Scene {
    shown: Shown,
}

fn agent(id: AgentId, name: &str, readiness: AgentReadiness) -> AgentStatus {
    let auth = AgentAuth { status: AgentAuthStatus::Authenticated, account: None };
    AgentStatus { id, name: name.into(), readiness, checking: false, installed: true, version: None, channel: None, auth, update: None, message: None, job: None }
}

fn model(id: &str, name: &str, efforts: &[&str]) -> ModelOption {
    let efforts = efforts.iter().map(|effort| EffortOption { id: effort.to_lowercase(), name: (*effort).into() }).collect();
    ModelOption { id: id.into(), name: name.into(), description: None, efforts, default_effort: None }
}

fn command(name: &str, description: &str, argument_hint: &str) -> SlashCommand {
    SlashCommand { name: name.into(), description: description.into(), argument_hint: argument_hint.into() }
}

fn attached(name: &str, media_type: &str, path: String, inline: bool) -> DraftAttachment {
    let preview_path = media_type.starts_with("image/").then(|| path.clone());
    DraftAttachment { attachment: ChatAttachment { name: name.into(), media_type: media_type.into(), path }, preview_path, size: Some(48_200), inline }
}

/// A picture to attach, written where the shelf can read it from.
fn screenshot() -> String {
    let path = std::env::temp_dir().join("kosmos-composer-gallery-shot.png");
    let pixels: Vec<u8> = (0..64u32 * 64).flat_map(|at| [40 + (at % 64) as u8 * 3, 90 + (at / 64) as u8 * 2, 200, 255]).collect();
    if let Some(image) = ClipboardImage::from_rgba(64, 64, &pixels) {
        std::fs::write(&path, image.png()).ok();
    }
    path.to_string_lossy().into_owned()
}

fn init() -> Kosmos {
    let mut state = Kosmos::default();
    let mut settings = default_settings();
    settings.chat.efforts.insert(AgentId::Claude, "high".into());
    state.settings.settings = Some(settings);
    state.agents.agents = vec![
        agent(AgentId::Claude, "Claude Code", AgentReadiness::Ready),
        agent(AgentId::Codex, "Codex", AgentReadiness::Ready),
        agent(AgentId::Gemini, "Gemini CLI", AgentReadiness::SignIn),
        agent(AgentId::Opencode, "OpenCode", AgentReadiness::Install),
    ];
    let models = vec![
        model("opus", "Opus 4.1", &["Low", "Medium", "High"]),
        model("sonnet", "Sonnet 4.5", &["Low", "Medium", "High"]),
        model("haiku", "Haiku 4.5", &[]),
    ];
    let access_modes = vec![AccessMode::Supervised, AccessMode::AcceptEdits, AccessMode::Auto, AccessMode::Full];
    state.chat_options.options.insert(AgentId::Claude, AgentChatOptions { agent: AgentId::Claude, models, default_model: Some("opus".into()), access_modes, images: true });
    let commands = vec![
        command("review", "Review the changes on this branch", ""),
        command("compact", "Summarize the conversation to free context", "[instructions]"),
        command("pr-comments", "Fetch the comments of a pull request", "<number>"),
        command("init", "Write a CLAUDE.md for this repository", ""),
        command("security-review", "Look for security problems in the changes", ""),
        command("release-notes", "Draft the notes for the next release", "<version>"),
    ];
    state.slash_commands.commands.insert((AgentId::Claude, CWD.into()), commands);
    state
}

fn write(state: &mut Kosmos, text: &str, attachments: Vec<DraftAttachment>) {
    drafts::restore(state, &mut Tx::default(), DRAFT, Draft { text: text.into(), attachments });
}

fn branches() -> Branches {
    Branches { current: Some("experimental/ade-rune".into()), branches: vec!["experimental/ade-rune".into(), "experimental/ade".into(), "main".into(), "fix/draft-restore".into()] }
}

fn show(state: &mut Kosmos, shown: Shown, scheme: ColorScheme) {
    if let Some(settings) = &mut state.settings.settings {
        settings.appearance.scheme = scheme;
    }
    state.features.get_mut::<Scene>().shown = shown;
    stage_branches(state, CWD, branches(), shown == Shown::BranchMenu, None);
    match shown {
        Shown::NewThread | Shown::Running | Shown::Stopping | Shown::QueueHeld | Shown::Blocked | Shown::BranchMenu => {}
        Shown::Draft => write(
            state,
            "The spacing is off in [Image: Screenshot 2026-12-09.png] compared to the mock. Follow [File: design-notes.md] and keep the footer as it is.",
            vec![
                attached("Screenshot 2026-12-09.png", "image/png", screenshot(), true),
                attached("design-notes.md", "text/markdown", "/home/ana/design-notes.md".into(), true),
                attached("build.log", "text/plain", "/home/ana/build.log".into(), false),
            ],
        ),
        Shown::Slash => {
            write(state, "/re", Vec::new());
            focus(state, DRAFT);
        }
        Shown::ModelPicker => stage(state, DRAFT, Staged::ModelPicker),
        Shown::AccessMenu => stage(state, DRAFT, Staged::AccessMenu),
        Shown::Steering => write(state, "Also cover the empty state", Vec::new()),
        Shown::Queueing => {
            write(state, "Then update the changelog", Vec::new());
            let ctrl = KeyEvent { key: Key::Text(String::new()), mods: Mods { ctrl: true, cmd: true, ..Mods::default() } };
            key_capture(state, &ctrl, &mut Tx::default());
        }
        Shown::Answering => write(state, "Use the existing token instead", Vec::new()),
        Shown::CompactOffer => write(state, "Where were we?", Vec::new()),
        Shown::DragOver => stage(state, DRAFT, Staged::DragOver),
    }
}

macro_rules! scenes {
    ($($name:literal => $shown:ident),* $(,)?) => {
        &[$(
            (concat!($name, "-dark"), |state| show(state, Shown::$shown, ColorScheme::Dark)),
            (concat!($name, "-light"), |state| show(state, Shown::$shown, ColorScheme::Light)),
        )*]
    };
}

type SceneEntry = (&'static str, fn(&mut Kosmos));

const SCENES: &[SceneEntry] = scenes! {
    "new-thread" => NewThread,
    "draft" => Draft,
    "slash-menu" => Slash,
    "model-picker" => ModelPicker,
    "access-menu" => AccessMenu,
    "branch-menu" => BranchMenu,
    "running" => Running,
    "steering" => Steering,
    "queueing" => Queueing,
    "stopping" => Stopping,
    "queue-held" => QueueHeld,
    "answering" => Answering,
    "blocked" => Blocked,
    "compact-offer" => CompactOffer,
    "drag-over" => DragOver,
};

fn sent(state: &mut Kosmos, tx: &mut Tx, _: &ComposerHost, _: Message, _: FollowUp, _: bool) {
    drafts::clear(state, tx, DRAFT);
}

fn nothing(_: &mut Kosmos, _: &mut Tx, _: &ComposerHost) {}

fn answered(_: &mut Kosmos, _: &mut Tx, _: &ComposerHost, _: String) {}

const ACTIONS: ComposerActions = ComposerActions { send: sent, stop: nothing, resume: Some(nothing), send_queued_now: Some(nothing), edit_queued: Some(nothing) };

fn workspace_row(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    let folder = Button::new("kosmos").variant(ButtonVariant::Ghost).size(ButtonSize::Sm).leading(&icons::FOLDER).build(design);
    let resume = Button::new("Resume a thread").variant(ButtonVariant::Ghost).size(ButtonSize::Sm).leading(&icons::HISTORY).build(design);
    row().grow(1.0).center_y().gap(2.0).child(folder).child(branch_menu(state, cx, design, layer, CWD, false, false)).child(spacer()).child(resume)
}

fn told<'a>(shown: Shown, usage: &'a ChatUsage, row: Option<El>) -> Composer<'a> {
    let new_thread = matches!(shown, Shown::NewThread | Shown::BranchMenu | Shown::ModelPicker);
    let host = if new_thread { ComposerHost::NewThread { tab_id: "tab-1".into(), workspace_path: CWD.into() } } else { ComposerHost::Thread { thread_id: DRAFT.into() } };
    let mut composer = Composer::new(DRAFT, AgentId::Claude, host, ACTIONS);
    composer.cwd = Some(CWD);
    composer.can_change_agent = new_thread;
    composer.workspace_row = row.filter(|_| new_thread);
    composer.usage = (!new_thread).then_some(usage);
    composer.prompts = vec!["Fix the flaky test".into(), "Now run the whole suite".into()];
    composer.running = matches!(shown, Shown::Running | Shown::Steering | Shown::Queueing | Shown::Stopping | Shown::Answering);
    composer.stopping = shown == Shown::Stopping;
    composer.queue_held = shown == Shown::QueueHeld;
    composer.compact_offer = (shown == Shown::CompactOffer).then_some(412_000);
    composer.blocked = (shown == Shown::Blocked).then(|| "Claude Code isn't signed in".to_owned());
    composer.answer = (shown == Shown::Answering).then(|| ComposerAnswer { placeholder: "Type your own answer".into(), allow_empty: false, label: "Submit answer".into(), submit: answered });
    composer
}

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let theme = &design.theme;
    let shown = state.features.get::<Scene>().map(|scene| scene.shown).unwrap_or_default();
    let mut layer = Vec::new();
    let usage = ChatUsage { used: if shown == Shown::CompactOffer { 412_000.0 } else { 184_000.0 }, max: Some(if shown == Shown::CompactOffer { 1_000_000.0 } else { 200_000.0 }) };
    let workspace = workspace_row(state, cx, &design, &mut layer);
    let composer = told(shown, &usage, Some(workspace)).build(state, cx, &design, &mut layer);
    let caption = text("Composer").font(theme.text.caption).color(theme.muted_foreground);
    let column = col().w(720.0).gap(12.0).child(caption).child(composer);
    let body = col().w_full().h_full().fill(theme.background).padding(32.0).child(spacer()).child(row().w_full().child(spacer()).child(column).child(spacer()));
    rune_kit::root(body, layer)
}

fn main() {
    rune::run(AppSpec::<Kosmos> {
        scenes: SCENES,
        fonts: fonts::FONTS,
        families: fonts::families(default_settings().appearance.font),
        ..AppSpec::new("Kosmos composer", (960.0, 640.0), init, view)
    });
}
