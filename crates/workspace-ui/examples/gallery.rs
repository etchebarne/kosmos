//! The workspace screens on one window, a scene per state, to check them by eye without a server:
//! `cargo run -p kosmos-workspace --example workspace-gallery -- --scene three-panes-light --snap out.png`.
//! Every scene comes dark and, as `<scene>-light`, light.

use kosmos_app::Kosmos;
use kosmos_app::stores::workspaces::WorkspacesStore;
use kosmos_contracts::{
    AgentId, ChatRequest, ChatSnapshot, ChatState, ColorScheme, FolderEntry, FolderListing, IDLE_CHAT_STATE, Layout, Pane, PaneEdge, PaneNode,
    QuestionRequest, Split, SplitAxis, Tab, ThreadProject, ThreadRunning, ThreadSummary, Workspace, WorkspacesSnapshot, default_settings,
};
use kosmos_design::{Design, fonts};
use kosmos_workspace::{FolderBrowser, PaneDrop, StripDrop, TabDrag, ThreadPickerView, WorkspaceBarView};
use std::time::{SystemTime, UNIX_EPOCH};

use rune::{AppSpec, Cx, El, TextEdit, col};

const MINUTE: f64 = 60_000.0;
const FOLDER: &str = "/home/ada/code/kosmos";

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let mut layer = Vec::new();
    let bar = kosmos_workspace::workspace_bar(state, cx, &design, &mut layer);
    let area = kosmos_workspace::workspace_area(state, cx, &design, &mut layer);
    let main = col().key("main").grow(1.0).min_h(0.0).w_full().clip_soft(0.0).border_sides([1.0, 0.0, 0.0, 0.0], design.theme.border).child(area);
    kosmos_workspace::dialogs(state, cx, &design, &mut layer);
    rune_kit::root(col().w_full().h_full().fill(design.theme.background).child(bar).child(main), layer)
}

/// The picker reads the real clock once it opens, so the threads are dated from it.
fn now() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |since| since.as_millis() as f64)
}

fn thread(id: &str, agent: AgentId, title: &str, minutes_ago: f64) -> ThreadSummary {
    let at = now() - minutes_ago * MINUTE;
    ThreadSummary {
        id: id.into(),
        agent,
        native_id: id.into(),
        title: title.into(),
        cwd: FOLDER.into(),
        branch: None,
        project: Some(ThreadProject { path: FOLDER.into(), name: "kosmos".into() }),
        created_at: at,
        updated_at: at,
        settled: false,
        running: None,
    }
}

fn elsewhere(id: &str, agent: AgentId, title: &str, minutes_ago: f64, folder: &str) -> ThreadSummary {
    let name = folder.rsplit('/').next().unwrap_or(folder).to_owned();
    ThreadSummary { cwd: folder.into(), project: Some(ThreadProject { path: folder.into(), name }), ..thread(id, agent, title, minutes_ago) }
}

fn threads() -> Vec<ThreadSummary> {
    vec![
        ThreadSummary { running: Some(ThreadRunning::Here), branch: Some("experimental/ade-rune".into()), ..thread("claude:1", AgentId::Claude, "Port the workspace bar to Rune", 0.0) },
        ThreadSummary { branch: Some("main".into()), ..thread("codex:2", AgentId::Codex, "Why does the divider jump on release?", 5.0) },
        thread("claude:3", AgentId::Claude, "Thread picker keyboard navigation", 190.0),
        elsewhere("gemini:4", AgentId::Gemini, "Sketch the onboarding copy", 60.0 * 30.0, "/home/ada/code/project-cube"),
        thread("opencode:5", AgentId::Opencode, "Audit the migration for dropped rows", 60.0 * 24.0 * 3.0),
        elsewhere("grok:6", AgentId::Grok, "Profile cold start", 60.0 * 24.0 * 9.0, "/home/ada/code/serverLink"),
        ThreadSummary { settled: true, branch: Some("fix/tab-drag".into()), ..thread("claude:7", AgentId::Claude, "Tabs lose their order after a restart", 60.0 * 24.0 * 16.0) },
        ThreadSummary { settled: true, ..thread("codex:8", AgentId::Codex, "Rename projects to workspaces", 60.0 * 24.0 * 80.0) },
        ThreadSummary { settled: true, ..elsewhere("claude:9", AgentId::Claude, "Dotfiles cleanup", 60.0 * 24.0 * 400.0, "/home/ada/dotfiles") },
    ]
}

fn thread_tab(index: usize) -> Tab {
    let id = ["claude:1", "codex:2", "claude:3", "opencode:5", "claude:7"][index];
    Tab::Thread { id: format!("tab-{index}"), thread_id: id.into() }
}

fn pane(id: &str, tabs: Vec<Tab>, active: usize) -> Pane {
    Pane { id: id.into(), active_tab_id: tabs.get(active).map(|tab| tab.id().to_owned()), tabs }
}

fn split(id: &str, axis: SplitAxis, ratio: f64, first: PaneNode, second: PaneNode) -> PaneNode {
    PaneNode::Split(Split { id: id.into(), axis, ratio, first: Box::new(first), second: Box::new(second) })
}

fn single_pane() -> Layout {
    let tabs = vec![thread_tab(0), thread_tab(1), thread_tab(2), Tab::NewThread { id: "new".into() }];
    Layout { root: PaneNode::Pane(pane("left", tabs, 1)), active_pane_id: "left".into() }
}

fn three_panes() -> Layout {
    let left = PaneNode::Pane(pane("left", vec![thread_tab(0), thread_tab(1)], 0));
    let top = PaneNode::Pane(pane("top", vec![thread_tab(2), Tab::NewThread { id: "new".into() }], 1));
    let bottom = PaneNode::Pane(pane("bottom", Vec::new(), 0));
    Layout { root: split("across", SplitAxis::Row, 0.55, left, split("down", SplitAxis::Column, 0.6, top, bottom)), active_pane_id: "top".into() }
}

fn workspace(path: &str, layout: Layout) -> Workspace {
    Workspace { path: path.into(), name: path.rsplit('/').next().unwrap_or(path).into(), layout }
}

fn blank(path: &str) -> Workspace {
    workspace(path, Layout { root: PaneNode::Pane(pane("only", vec![Tab::NewThread { id: "new".into() }], 0)), active_pane_id: "only".into() })
}

fn asking() -> ChatState {
    let question = ChatRequest::Question(QuestionRequest { id: "q".into(), questions: Vec::new() });
    ChatState { requests: vec![question], ..IDLE_CHAT_STATE }
}

fn show_workspaces(state: &mut Kosmos, workspaces: Vec<Workspace>) {
    let active_path = workspaces.first().map(|workspace| workspace.path.clone());
    state.workspaces = WorkspacesStore::confirmed(WorkspacesSnapshot { active_path, workspaces });
}

fn init() -> Kosmos {
    let mut state = Kosmos::default();
    state.settings.settings = Some(default_settings());
    state.threads.loaded = true;
    state.threads.snapshot.threads = threads();
    let waiting = ChatSnapshot { thread_id: "codex:2".into(), agent: AgentId::Codex, cwd: FOLDER.into(), revision: 1, items: Vec::new(), state: asking() };
    state.chats.chats.insert(waiting.thread_id.clone(), waiting);
    show_workspaces(&mut state, vec![workspace(FOLDER, single_pane())]);
    state
}

fn light(state: &mut Kosmos) {
    if let Some(settings) = state.settings.settings.as_mut() {
        settings.appearance.scheme = ColorScheme::Light;
    }
}

fn single(_: &mut Kosmos) {}

fn panes(state: &mut Kosmos) {
    show_workspaces(state, vec![workspace(FOLDER, three_panes())]);
}

fn drag_to_edge(state: &mut Kosmos) {
    panes(state);
    state.features.get_mut::<TabDrag>().over_pane = Some(("left".into(), PaneDrop::Edge(PaneEdge::Bottom)));
}

fn drag_to_middle(state: &mut Kosmos) {
    panes(state);
    state.features.get_mut::<TabDrag>().over_pane = Some(("bottom".into(), PaneDrop::Center));
}

fn drag_along_strip(state: &mut Kosmos) {
    state.features.get_mut::<TabDrag>().over_strip = Some(StripDrop { pane_id: "left".into(), over: 2, index: 2 });
}

fn none(state: &mut Kosmos) {
    show_workspaces(state, Vec::new());
    state.threads.snapshot.threads.clear();
}

fn none_with_suggestions(state: &mut Kosmos) {
    show_workspaces(state, Vec::new());
}

fn picker(state: &mut Kosmos) {
    state.thread_picker.show(None);
    state.features.get_mut::<ThreadPickerView>().highlighted = 1;
}

fn picker_searching(state: &mut Kosmos) {
    picker(state);
    state.features.get_mut::<ThreadPickerView>().query = TextEdit::new("tabs");
}

fn picker_empty(state: &mut Kosmos) {
    picker(state);
    state.features.get_mut::<ThreadPickerView>().query = TextEdit::new("nothing like this");
}

fn folder(parent: &str, name: &str) -> FolderEntry {
    FolderEntry { name: name.into(), path: format!("{parent}/{name}") }
}

fn browser(state: &mut Kosmos) {
    let parent = "/home/ada/code";
    let folders = ["dotfiles", "kosmos", "project-cube", "rune", "serverLink", "website"].map(|name| folder(parent, name)).to_vec();
    let browser = state.features.get_mut::<FolderBrowser>();
    browser.typed = TextEdit::new(parent);
    browser.listing = Some(FolderListing { path: parent.into(), parent: Some("/home/ada".into()), folders });
    state.folder_picker.open = true;
}

fn browser_failed(state: &mut Kosmos) {
    browser(state);
    let browser = state.features.get_mut::<FolderBrowser>();
    browser.typed = TextEdit::new("/home/ada/nowhere");
    browser.error = Some("ENOENT: no such file or directory, scandir '/home/ada/nowhere'".into());
}

fn several(state: &mut Kosmos) {
    let paths = ["/home/ada/code/project-cube", "/home/ada/code/serverLink", "/home/ada/dotfiles", "/home/ada/code/website"];
    let mut workspaces: Vec<Workspace> = paths.into_iter().map(blank).collect();
    workspaces.insert(1, workspace(FOLDER, three_panes()));
    state.workspaces = WorkspacesStore::confirmed(WorkspacesSnapshot { active_path: Some("/home/ada/code/project-cube".into()), workspaces });
}

fn several_reordering(state: &mut Kosmos) {
    several(state);
    state.features.get_mut::<WorkspaceBarView>().dropping_on = Some("/home/ada/dotfiles".into());
}

fn several_named(state: &mut Kosmos) {
    several(state);
    state.features.get_mut::<WorkspaceBarView>().named = Some(FOLDER.into());
}

macro_rules! scenes {
    ($($name:literal => $scene:ident),* $(,)?) => {
        &[$(
            ($name, |state| $scene(state)),
            (concat!($name, "-light"), |state| { $scene(state); light(state) }),
        )*]
    };
}

type Scene = (&'static str, fn(&mut Kosmos));

const SCENES: &[Scene] = scenes! {
    "single-pane" => single,
    "three-panes" => panes,
    "drag-to-edge" => drag_to_edge,
    "drag-to-middle" => drag_to_middle,
    "drag-along-strip" => drag_along_strip,
    "no-workspace" => none,
    "no-workspace-suggestions" => none_with_suggestions,
    "thread-picker" => picker,
    "thread-picker-searching" => picker_searching,
    "thread-picker-empty" => picker_empty,
    "folder-browser" => browser,
    "folder-browser-failed" => browser_failed,
    "workspaces" => several,
    "workspaces-reordering" => several_reordering,
    "workspaces-named" => several_named,
};

fn main() {
    rune::run(AppSpec::<Kosmos> {
        scenes: SCENES,
        fonts: fonts::FONTS,
        families: fonts::families(default_settings().appearance.font),
        ..AppSpec::new("Kosmos workspaces", (1280.0, 800.0), init, view)
    });
}
