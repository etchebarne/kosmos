//! The workspace screens driven as a user would: presses, drags and keys against a window with no server.

use std::cell::Cell;

use kosmos_app::Kosmos;
use kosmos_app::stores::workspaces::WorkspacesStore;
use kosmos_contracts::{
    AgentId, Layout, Pane, PaneNode, Split, SplitAxis, Tab, ThreadSummary, Workspace, WorkspacesSnapshot, active_workspace, default_settings,
    find_pane, layout_panes,
};
use kosmos_design::Design;
use kosmos_server_link::ServerConnection;
use kosmos_workspace::PaneResize;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, PointerButton, Runtime, col};

const FOLDER: &str = "/w/kosmos";
const WINDOW: (f32, f32) = (1200.0, 800.0);
const FRAME: f64 = 1.0 / 60.0;

fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    let design = Design::current(state.appearance(), cx.system_dark());
    let mut layer = Vec::new();
    let bar = kosmos_workspace::workspace_bar(state, cx, &design, &mut layer);
    let area = kosmos_workspace::workspace_area(state, cx, &design, &mut layer);
    kosmos_workspace::dialogs(state, cx, &design, &mut layer);
    rune_kit::root(col().w_full().h_full().child(bar).child(col().w_full().grow(1.0).min_h(0.0).child(area)), layer)
}

fn thread(id: &str, title: &str) -> ThreadSummary {
    ThreadSummary {
        id: id.into(),
        agent: AgentId::Claude,
        native_id: id.into(),
        title: title.into(),
        cwd: FOLDER.into(),
        branch: None,
        project: None,
        created_at: 0.0,
        updated_at: 0.0,
        settled: false,
        running: None,
    }
}

fn thread_tab(id: &str) -> Tab {
    Tab::Thread { id: id.into(), thread_id: format!("claude:{id}") }
}

fn pane(id: &str, tabs: &[&str]) -> Pane {
    Pane { id: id.into(), tabs: tabs.iter().map(|tab| thread_tab(tab)).collect(), active_tab_id: tabs.first().map(|tab| (*tab).to_owned()) }
}

fn one_pane() -> Layout {
    Layout { root: PaneNode::Pane(pane("left", &["a", "b", "c"])), active_pane_id: "left".into() }
}

fn two_panes() -> Layout {
    let (first, second) = (Box::new(PaneNode::Pane(pane("left", &["a", "b", "c"]))), Box::new(PaneNode::Pane(pane("right", &["d"]))));
    Layout { root: PaneNode::Split(Split { id: "across".into(), axis: SplitAxis::Row, ratio: 0.5, first, second }), active_pane_id: "left".into() }
}

fn workspace(path: &str, layout: Layout) -> Workspace {
    Workspace { path: path.into(), name: path.rsplit('/').next().unwrap_or(path).into(), layout }
}

fn window(workspaces: Vec<Workspace>) -> Runtime<Kosmos> {
    let mut state = Kosmos::default();
    state.onboarding.completed = Some(true);
    state.settings.settings = Some(default_settings());
    state.threads.loaded = true;
    state.threads.snapshot.threads = [("a", "Alpha"), ("b", "Bravo"), ("c", "Charlie"), ("d", "Delta"), ("e", "Echo")].map(|(id, title)| thread(&format!("claude:{id}"), title)).to_vec();
    state.workspaces = WorkspacesStore::confirmed(WorkspacesSnapshot { active_path: workspaces.first().map(|workspace| workspace.path.clone()), workspaces });
    let mut window = Runtime::new(state, view, WINDOW, Env::new(true, 1.0));
    settle(&mut window);
    window
}

thread_local! {
    /// Each test runs on a thread of its own, so this is its window's clock.
    static CLOCK: Cell<f64> = const { Cell::new(0.0) };
}

fn frame(window: &mut Runtime<Kosmos>) {
    let now = CLOCK.get() + FRAME;
    CLOCK.set(now);
    window.frame(now);
}

/// Long enough for whatever a change moved to come to rest.
fn settle(window: &mut Runtime<Kosmos>) {
    (0..40).for_each(|_| frame(window));
}

fn at(window: &Runtime<Kosmos>, key: &str) -> (f32, f32) {
    window.find(key).unwrap_or_else(|| panic!("{key} is on screen"))
}

fn press(window: &mut Runtime<Kosmos>, key: &str) {
    let (x, y) = at(window, key);
    window.pointer_down(x, y);
    window.pointer_up(x, y);
    settle(window);
}

fn drag(window: &mut Runtime<Kosmos>, from: (f32, f32), to: (f32, f32)) {
    window.pointer_down(from.0, from.1);
    for step in 1..=8u8 {
        let share = f32::from(step) / 8.0;
        window.pointer_move(from.0 + (to.0 - from.0) * share, from.1 + (to.1 - from.1) * share);
        frame(window);
    }
}

fn drag_and_drop(window: &mut Runtime<Kosmos>, from: (f32, f32), to: (f32, f32)) {
    drag(window, from, to);
    window.pointer_up(to.0, to.1);
    settle(window);
}

fn layout(window: &Runtime<Kosmos>) -> &Layout {
    &active_workspace(&window.state.workspaces.snapshot).expect("a workspace is in view").layout
}

fn tab_ids(window: &Runtime<Kosmos>, pane_id: &str) -> Vec<String> {
    find_pane(layout(window), pane_id).map_or_else(Vec::new, |pane| pane.tabs.iter().map(|tab| tab.id().to_owned()).collect())
}

fn active_tab(window: &Runtime<Kosmos>, pane_id: &str) -> Option<String> {
    find_pane(layout(window), pane_id).and_then(|pane| pane.active_tab_id.clone())
}

fn ratio(window: &Runtime<Kosmos>) -> f64 {
    match &layout(window).root {
        PaneNode::Split(split) => split.ratio,
        PaneNode::Pane(_) => panic!("the workspace is split"),
    }
}

fn shortcut(window: &mut Runtime<Kosmos>, letter: char) -> bool {
    let event = KeyEvent { key: Key::Command(letter), mods: Mods { cmd: true, ctrl: true, ..Mods::default() } };
    let mut consumed = false;
    window.update(|state, tx| consumed = kosmos_workspace::on_shortcut(state, &event, tx));
    settle(window);
    consumed
}

fn key(window: &mut Runtime<Kosmos>, key: Key) {
    window.key(KeyEvent { key, mods: Mods::default() });
    settle(window);
}

#[test]
fn pressing_a_tab_shows_it_and_its_close_button_closes_it() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    press(&mut window, "pane-tab:b");
    assert_eq!(active_tab(&window, "left").as_deref(), Some("b"));
    press(&mut window, "close-tab:b");
    assert_eq!(tab_ids(&window, "left"), ["a", "c"]);
    assert_eq!(active_tab(&window, "left").as_deref(), Some("c"));
}

#[test]
fn a_middle_click_closes_a_tab_without_showing_it() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    let (x, y) = at(&window, "pane-tab:c");
    window.button_down(x, y, PointerButton::Middle);
    window.button_up(x, y, PointerButton::Middle);
    settle(&mut window);
    assert_eq!(tab_ids(&window, "left"), ["a", "b"]);
    assert_eq!(active_tab(&window, "left").as_deref(), Some("a"));
}

#[test]
fn the_plus_opens_a_new_thread_after_the_tab_in_view() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    press(&mut window, "new-thread:left");
    let tabs = &find_pane(layout(&window), "left").expect("the pane").tabs;
    assert!(matches!(tabs[1], Tab::NewThread { .. }));
    assert_eq!(tabs.len(), 4);
}

#[test]
fn a_tab_dragged_along_its_strip_lands_where_it_is_dropped() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    let (from, over) = (at(&window, "pane-tab:a"), at(&window, "pane-tab:c"));
    drag_and_drop(&mut window, from, (over.0 + 30.0, over.1));
    assert_eq!(tab_ids(&window, "left"), ["b", "c", "a"]);
    let (from, over) = (at(&window, "pane-tab:a"), at(&window, "pane-tab:b"));
    drag_and_drop(&mut window, from, (over.0 - 30.0, over.1));
    assert_eq!(tab_ids(&window, "left"), ["a", "b", "c"]);
}

#[test]
fn a_tab_dropped_on_another_panes_middle_joins_its_tabs() {
    let mut window = window(vec![workspace(FOLDER, two_panes())]);
    let (from, right) = (at(&window, "pane-tab:b"), at(&window, "pane:right"));
    drag_and_drop(&mut window, from, right);
    assert_eq!(tab_ids(&window, "left"), ["a", "c"]);
    assert_eq!(tab_ids(&window, "right"), ["d", "b"]);
    assert_eq!(layout(&window).active_pane_id, "right");
}

#[test]
fn a_tab_dropped_on_a_panes_edge_splits_it() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    let from = at(&window, "pane-tab:b");
    drag(&mut window, from, (600.0, 780.0));
    assert!(window.state.features.get::<kosmos_workspace::TabDrag>().is_some_and(|drag| drag.over_pane.is_some()), "the pane shows where the tab would land");
    window.pointer_up(600.0, 780.0);
    settle(&mut window);
    let panes = layout_panes(&layout(&window).root);
    assert_eq!(panes.len(), 2);
    assert!(matches!(&layout(&window).root, PaneNode::Split(split) if split.axis == SplitAxis::Column));
    assert_eq!(panes[1].tabs, [thread_tab("b")]);
    assert!(window.state.features.get::<kosmos_workspace::TabDrag>().is_some_and(|drag| drag.over_pane.is_none()));
}

#[test]
fn a_panes_only_tab_cant_be_split_off_or_dropped_back_on_it() {
    let mut window = window(vec![workspace(FOLDER, two_panes())]);
    let from = at(&window, "pane-tab:d");
    drag_and_drop(&mut window, from, (1190.0, 400.0));
    drag_and_drop(&mut window, from, (900.0, 400.0));
    assert_eq!(layout(&window), &Layout { active_pane_id: "right".into(), ..two_panes() }, "only the press gave the pane focus");
}

#[test]
fn a_press_inside_a_pane_gives_it_focus() {
    let mut window = window(vec![workspace(FOLDER, two_panes())]);
    window.pointer_down(900.0, 500.0);
    window.pointer_up(900.0, 500.0);
    settle(&mut window);
    assert_eq!(layout(&window).active_pane_id, "right");
}

#[test]
fn a_divider_shows_its_drag_live_and_keeps_it_on_release() {
    let mut window = window(vec![workspace(FOLDER, two_panes())]);
    let handle = at(&window, "split:across-handle");
    drag(&mut window, handle, (handle.0 + 120.0, handle.1));
    assert_eq!(ratio(&window), 0.5, "nothing is sent while the divider moves");
    let live = window.state.features.get::<PaneResize>().and_then(|resize| resize.dragged.clone()).expect("the drag shows live");
    assert!((live.1 - 0.6).abs() < 0.01, "dragged to {}", live.1);
    window.pointer_up(handle.0 + 120.0, handle.1);
    settle(&mut window);
    assert!((ratio(&window) - 0.6).abs() < 0.01);
    assert!(window.state.features.get::<PaneResize>().is_some_and(|resize| resize.dragged.is_none()));
}

#[test]
fn each_side_of_a_divider_keeps_its_minimum() {
    let mut window = window(vec![workspace(FOLDER, two_panes())]);
    let handle = at(&window, "split:across-handle");
    drag_and_drop(&mut window, handle, (20.0, handle.1));
    let narrowest = 240.0 / f64::from(WINDOW.0 - 1.0);
    assert!((ratio(&window) - narrowest).abs() < 0.005, "kept {}", ratio(&window));
}

#[test]
fn a_double_click_on_a_divider_evens_the_sides() {
    let mut window = window(vec![workspace(FOLDER, two_panes())]);
    let handle = at(&window, "split:across-handle");
    drag_and_drop(&mut window, handle, (handle.0 + 200.0, handle.1));
    let moved = at(&window, "split:across-handle");
    for _ in 0..2 {
        window.pointer_down(moved.0, moved.1);
        window.pointer_up(moved.0, moved.1);
    }
    settle(&mut window);
    assert_eq!(ratio(&window), 0.5);
}

#[test]
fn shortcuts_open_split_and_close() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    assert!(shortcut(&mut window, 't'));
    assert_eq!(tab_ids(&window, "left").len(), 4);
    assert!(shortcut(&mut window, 'w'));
    assert_eq!(tab_ids(&window, "left"), ["a", "b", "c"]);
    assert!(shortcut(&mut window, '\\'));
    assert!(matches!(&layout(&window).root, PaneNode::Split(split) if split.axis == SplitAxis::Row));
    assert!(shortcut(&mut window, 'p'));
    assert!(window.state.thread_picker.open);
    assert!(!shortcut(&mut window, 'k'));
}

#[test]
fn shortcuts_wait_for_the_app_to_be_set_up() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    window.state.onboarding.completed = Some(false);
    assert!(!shortcut(&mut window, 't'));
    assert_eq!(tab_ids(&window, "left").len(), 3);
}

#[test]
fn the_picker_opens_the_thread_reached_with_the_arrows() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    shortcut(&mut window, 'p');
    key(&mut window, Key::Text("a".into()));
    // One press more than there are matches below the first: the last one keeps the highlight.
    for _ in 0..4 {
        key(&mut window, Key::Down);
    }
    key(&mut window, Key::Enter);
    assert!(!window.state.thread_picker.open);
    let opened = find_pane(layout(&window), "left").expect("the pane").tabs.iter().any(|tab| matches!(tab, Tab::Thread { thread_id, .. } if thread_id == "claude:d"));
    assert!(opened, "the last thread with an a in its title is now a tab");
}

#[test]
fn the_picker_switches_to_a_thread_already_open_instead_of_opening_it_twice() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    shortcut(&mut window, 'p');
    press(&mut window, "pick-thread:claude:c");
    assert_eq!(tab_ids(&window, "left"), ["a", "b", "c"]);
    assert_eq!(active_tab(&window, "left").as_deref(), Some("c"));
}

#[test]
fn a_search_narrows_the_picker_and_starts_over_next_time() {
    let mut window = window(vec![workspace(FOLDER, one_pane())]);
    shortcut(&mut window, 'p');
    for letter in ["d", "e", "l"] {
        key(&mut window, Key::Text(letter.into()));
    }
    assert!(window.find("pick-thread:claude:d").is_some() && window.find("pick-thread:claude:a").is_none());
    key(&mut window, Key::Escape);
    assert!(!window.state.thread_picker.open);
    shortcut(&mut window, 'p');
    assert!(window.find("pick-thread:claude:a").is_some());
}

fn three_workspaces() -> Vec<Workspace> {
    ["/w/kosmos", "/w/project-cube", "/w/dotfiles"].map(|path| workspace(path, one_pane())).to_vec()
}

fn paths(window: &Runtime<Kosmos>) -> Vec<&str> {
    window.state.workspaces.snapshot.workspaces.iter().map(|workspace| workspace.path.as_str()).collect()
}

#[test]
fn pressing_a_workspace_switches_to_it() {
    let mut window = window(three_workspaces());
    press(&mut window, "workspace:|w|dotfiles");
    assert_eq!(window.state.workspaces.snapshot.active_path.as_deref(), Some("/w/dotfiles"));
}

#[test]
fn a_workspace_closes_from_its_badge_or_a_middle_click() {
    let mut window = window(three_workspaces());
    press(&mut window, "close-workspace:|w|project-cube");
    assert_eq!(paths(&window), ["/w/kosmos", "/w/dotfiles"]);
    let (x, y) = at(&window, "workspace:|w|kosmos");
    window.button_down(x, y, PointerButton::Middle);
    window.button_up(x, y, PointerButton::Middle);
    settle(&mut window);
    assert_eq!(paths(&window), ["/w/dotfiles"]);
    assert_eq!(window.state.workspaces.snapshot.active_path.as_deref(), Some("/w/dotfiles"));
}

#[test]
fn a_workspace_dragged_onto_another_lands_before_it() {
    let mut window = window(three_workspaces());
    let (from, to) = (at(&window, "workspace:|w|dotfiles"), at(&window, "workspace:|w|kosmos"));
    drag_and_drop(&mut window, from, to);
    assert_eq!(paths(&window), ["/w/dotfiles", "/w/kosmos", "/w/project-cube"]);
    let (from, to) = (at(&window, "workspace:|w|dotfiles"), at(&window, "workspace:|w|project-cube"));
    drag_and_drop(&mut window, from, to);
    assert_eq!(paths(&window), ["/w/kosmos", "/w/dotfiles", "/w/project-cube"]);
}

#[test]
fn with_no_workspace_the_window_offers_to_open_one_once_it_knows() {
    let mut window = window(Vec::new());
    assert!(window.find("open-folder-start").is_some());
    window.state.workspaces.loaded = false;
    window.update(|_, _| ());
    settle(&mut window);
    assert!(window.find("open-folder-start").is_none());
}

#[test]
fn a_folder_is_asked_of_the_os_on_this_machine_and_of_the_server_on_another() {
    let mut window = window(Vec::new());
    press(&mut window, "open-folder");
    assert!(!window.state.folder_picker.open);
    assert!(window.resolve_file_dialog(None).is_ok(), "the OS dialog was asked for");
    window.state.connection.connection = Some(ServerConnection { url: "wss://box.example:7717".into(), remote: true });
    press(&mut window, "open-folder");
    assert!(window.state.folder_picker.open);
    press(&mut window, "folder-browser-cancel");
    assert!(!window.state.folder_picker.open);
}
