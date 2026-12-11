//! Brings a thread into a tab: one started here before, or in the agent's own app or another tool.
//! Nothing opens by itself; this is the way in.

use std::rc::Rc;

use kosmos_app::Kosmos;
use kosmos_app::workspace_commands::open_thread;
use kosmos_contracts::{AgentId, ThreadSummary, Workspace, active_workspace, thread_tab};
use kosmos_design::agent_logos::labelled_agent_logo;
use kosmos_design::components::{Input, dialog_backdrop};
use kosmos_design::spacing::{ICON, space};
use kosmos_design::{Design, icons};
use rune::{Color, Cx, El, GrowthSpec, Key, KeyEvent, ScrollSpec, TextEdit, Tx, col, el, icon, row, text};
use rune_kit::Dialog;

use crate::element_key::keyed;
use crate::activity_mark::{activity_mark, activity_of};
use crate::minute_clock::{tick, unix_ms};
use crate::thread_presentation::{ThreadActivity, format_age, pickable_threads};

/// More than this many matches are cut, so a long history stays quick to search.
const SHOWN: usize = 200;
const WIDTH: f32 = 576.0;
const ROW_HEIGHT: f32 = 44.0;
const LIST_HEIGHT: f32 = 384.0;
const LIST: &str = "thread-picker-list";

#[derive(Default)]
pub struct ThreadPickerView {
    pub query: TextEdit,
    /// The row arrow keys have reached, which Enter opens.
    pub highlighted: usize,
    /// Unix ms as of the last minute; None until the picker first opens.
    pub now: Option<f64>,
}

/// What a row shows, read once per frame so rows are built only as they scroll into view.
struct PickerRow {
    id: String,
    title: String,
    branch: Option<String>,
    agent: AgentId,
    agent_name: String,
    settled: bool,
    /// Already a tab in this workspace, which picking it switches to.
    open: bool,
    activity: Option<ThreadActivity>,
    age: String,
}

fn query(state: &Kosmos) -> &str {
    state.features.get::<ThreadPickerView>().map_or("", |view| view.query.text.as_str())
}

fn shown_threads<'a>(state: &'a Kosmos, workspace: &Workspace) -> Vec<&'a ThreadSummary> {
    let mut shown = pickable_threads(&state.threads.snapshot.threads, &workspace.path, query(state));
    shown.truncate(SHOWN);
    shown
}

fn picker_row(state: &Kosmos, workspace: &Workspace, thread: &ThreadSummary, now: f64) -> PickerRow {
    PickerRow {
        id: thread.id.clone(),
        title: thread.title.clone(),
        branch: thread.branch.clone(),
        agent: thread.agent,
        agent_name: state.agents.name(thread.agent),
        settled: thread.settled,
        open: thread_tab(&workspace.layout, &thread.id).is_some(),
        activity: activity_of(state, &thread.id),
        age: format_age(thread.updated_at, now),
    }
}

pub fn thread_picker(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) {
    let workspace = active_workspace(&state.workspaces.snapshot);
    let body = workspace.filter(|_| state.thread_picker.open).map(|workspace| picker_body(state, cx, design, workspace));
    layer.extend(body.is_some().then(|| dialog_backdrop("thread-picker")));
    Dialog::new("thread-picker", "Resume a thread")
        .open(body.is_some())
        .header(false)
        .width(WIDTH)
        .fit()
        .body_padded(false)
        .child(body.unwrap_or_else(el))
        .on_close(close)
        .build(&design.kit, layer);
}

/// Closes the picker; the next one starts from an empty search.
fn close(state: &mut Kosmos) {
    state.thread_picker.close();
    let view = state.features.get_mut::<ThreadPickerView>();
    view.query = TextEdit::default();
    view.highlighted = 0;
}

fn picker_body(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, workspace: &Workspace) -> El {
    let view = state.features.get::<ThreadPickerView>();
    let now = view.and_then(|view| view.now).unwrap_or_else(unix_ms);
    let rows: Vec<PickerRow> = shown_threads(state, workspace).into_iter().map(|thread| picker_row(state, workspace, thread, now)).collect();
    let highlighted = view.map_or(0, |view| view.highlighted).min(rows.len().saturating_sub(1));
    let results = if rows.is_empty() { empty_message(state, design) } else { thread_list(rows, highlighted, cx.system_dark()) };
    col().key("thread-picker-body").w_full().child(search_field(view, design)).child(results).on_mount(tick)
}

fn search_field(view: Option<&ThreadPickerView>, design: &Design) -> El {
    let theme = &design.theme;
    let blank = TextEdit::default();
    let field = Input::new(view.map_or(&blank, |view| &view.query))
        .placeholder("Search threads")
        .label("Search threads")
        .on_edit(|state: &mut Kosmos| &mut state.features.get_mut::<ThreadPickerView>().query)
        .on_change(|state: &mut Kosmos, _| state.features.get_mut::<ThreadPickerView>().highlighted = 0)
        .with(|field| field.autofocus().height(ROW_HEIGHT).text_style(theme.text.sm).on_key(move_highlight).on_submit(pick_highlighted))
        .build_bare(design);
    let glass = icon(&icons::SEARCH, ICON).color(theme.muted_foreground);
    row().w_full().center_y().gap(space(2.0)).px(space(3.0)).border_sides([0.0, 0.0, 1.0, 0.0], theme.border).child(glass).child(field.grow(1.0).min_w(0.0))
}

fn empty_message(state: &Kosmos, design: &Design) -> El {
    let message = match (state.threads.loaded, query(state).is_empty()) {
        (false, _) => "Loading threads…",
        (true, false) => "No threads found",
        (true, true) => "No threads in this folder yet",
    };
    let said = text(message).font(design.theme.text.xs).color(design.theme.faint_foreground);
    row().key("thread-picker-empty").w_full().justify_center().px(space(3.0)).py(space(8.0)).child(said)
}

fn thread_list(rows: Vec<PickerRow>, highlighted: usize, system_dark: bool) -> El {
    let (count, keyed) = (rows.len(), Rc::new(rows));
    let built = Rc::clone(&keyed);
    let list = col().key("rows").w_full().growth(GrowthSpec::default()).virtual_rows(
        count,
        ROW_HEIGHT,
        move |_: &Kosmos, index| row_key(&keyed[index].id).into(),
        move |state: &Kosmos, index| thread_row(&built[index], index == highlighted, index, &Design::current(state.appearance(), system_dark)),
    );
    col().key(LIST).role("listbox").label("Threads").w_full().max_h(LIST_HEIGHT).padding(space(1.5)).scroll(ScrollSpec::default()).child(list)
}

fn row_key(thread_id: &str) -> String {
    keyed("pick-thread", thread_id)
}

fn thread_row(thread: &PickerRow, highlighted: bool, index: usize, design: &Design) -> El {
    let theme = &design.theme;
    let ink = if thread.settled { theme.muted_foreground } else { theme.foreground };
    let logo = labelled_agent_logo(thread.agent, ICON, &thread.agent_name).color(ink);
    let logo = if thread.settled { logo.grayscale(1.0).layer_opacity(0.5) } else { logo };
    let quiet = |said: &str| text(said.to_owned()).font(theme.text.xs).color(theme.muted_foreground);
    let title = text(thread.title.clone()).font(theme.text.sm).color(ink).truncate();
    let named = col().grow(1.0).min_w(0.0).child(title).children(thread.branch.as_deref().map(|branch| quiet(branch).truncate()));
    let trailing = thread.activity.map_or_else(|| quiet(&thread.age), |activity| activity_mark(activity, design));
    let id = thread.id.clone();
    row()
        .key(row_key(&thread.id))
        .role("option")
        .label(thread.title.clone())
        .a11y_selected(highlighted)
        .w_full()
        .h(ROW_HEIGHT)
        .center_y()
        .gap(space(3.0))
        .px(space(2.5))
        .radius(theme.radius.md)
        .fill(if highlighted { theme.accent } else { Color::TRANSPARENT })
        .child(logo)
        .child(named)
        .children(thread.open.then(|| quiet("Open")))
        .child(trailing)
        .on_hover(move |state: &mut Kosmos| state.features.get_mut::<ThreadPickerView>().highlighted = index)
        .on_press(move |state: &mut Kosmos| pick(state, &id))
}

/// Opens the thread where the picker was asked for, and closes it.
fn pick(state: &mut Kosmos, thread_id: &str) {
    let pane_id = state.thread_picker.pane_id.clone();
    open_thread(state, thread_id, pane_id);
    close(state);
}

fn shown_ids(state: &Kosmos) -> Vec<String> {
    let workspace = active_workspace(&state.workspaces.snapshot);
    workspace.map_or_else(Vec::new, |workspace| shown_threads(state, workspace).into_iter().map(|thread| thread.id.clone()).collect())
}

fn pick_highlighted(state: &mut Kosmos, _: &mut Tx) {
    let highlighted = state.features.get_mut::<ThreadPickerView>().highlighted;
    let shown = shown_ids(state);
    if let Some(thread_id) = shown.get(highlighted.min(shown.len().saturating_sub(1))) {
        pick(state, thread_id);
    }
}

/// Up and Down walk the list from the search field, which keeps the typing.
fn move_highlight(state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx) -> bool {
    let shown = shown_ids(state);
    let last = shown.len().saturating_sub(1);
    let view = state.features.get_mut::<ThreadPickerView>();
    let at = view.highlighted.min(last);
    view.highlighted = match event.key {
        Key::Down => (at + 1).min(last),
        Key::Up => at.saturating_sub(1),
        _ => return false,
    };
    if let Some(thread_id) = shown.get(view.highlighted) {
        tx.scroll_into_view_in(LIST, row_key(thread_id));
    }
    true
}
