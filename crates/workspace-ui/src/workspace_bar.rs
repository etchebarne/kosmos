//! The window's title bar: the mark at the start and the workspaces centered, one square tab per folder.

use kosmos_app::Kosmos;
use kosmos_app::stores::workspaces;
use kosmos_contracts::{Tab, Workspace, WorkspacesChange, layout_panes};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant, title_bar, tooltip_style};
use kosmos_design::corners::FULL;
use kosmos_design::mixing::fade;
use kosmos_design::spacing::space;
use kosmos_design::typography::medium;
use kosmos_design::{Design, brand, depth, icons};
use std::rc::Rc;

use rune::{Cx, Drag, El, Phase, col, el, icon, row, text};
use rune_kit::headless::{TabActivation, TabItem, Tabs};
use rune_kit::{Placement, Tooltip};

use crate::element_key::keyed;
use crate::activity_mark::{activity_mark, activity_of};
use crate::open_folder::pick_workspace;
use crate::tab_drag::index_after_leaving;
use crate::thread_presentation::ThreadActivity;
use crate::workspace_icon::workspace_icon;

/// How far the pointer travels before a press on a workspace becomes a drag.
const PICK_UP: f32 = 4.0;

/// A workspace's tab on its way to another place in the bar: which, where the pointer is, and
/// where on the tab it took hold. The window's own pointer drag, never an OS drag-and-drop one.
#[derive(Debug, Clone, PartialEq)]
pub struct CarriedWorkspace {
    pub path: String,
    pub at: [f32; 2],
    pub grab: [f32; 2],
}

/// What the pointer is doing over the bar: the tab a dragged one would land before, shown while it's over it.
#[derive(Debug, Default)]
pub struct WorkspaceBarView {
    pub carried: Option<CarriedWorkspace>,
    pub dropping_on: Option<String>,
    /// The workspace whose tab the pointer is on, named in a tooltip.
    pub named: Option<String>,
}

/// Each workspace's tab and where it was last laid out: `[x, y, width, height]`.
type TabRects = Rc<[(String, [f32; 4])]>;

pub fn workspace_bar(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    let mark = brand::kosmos_mark(space(3.5)).color(design.theme.foreground);
    let rects = tab_rects(state, cx);
    layer.extend(carried_ghost(state, design));
    title_bar("workspace-bar", cx.chrome_insets(), design)
        .leading_padding(space(3.0))
        .leading(mark).center(workspaces_strip(state, design, layer, &rects)).build(&design.kit)
}

fn workspaces_strip(state: &Kosmos, design: &Design, layer: &mut Vec<El>, rects: &TabRects) -> El {
    let open = Button::icon(&icons::PLUS, "Open a folder").key("open-folder").variant(ButtonVariant::Ghost).size(ButtonSize::IconSm).on_press(pick_workspace).build(design);
    row().center_y().gap(space(1.0)).min_w(0.0).child(workspace_tabs(state, design, layer, rects)).child(open)
}

fn workspace_tabs(state: &Kosmos, design: &Design, layer: &mut Vec<El>, rects: &TabRects) -> El {
    let snapshot = &state.workspaces.snapshot;
    let selected = snapshot.workspaces.iter().position(|workspace| Some(workspace.path.as_str()) == snapshot.active_path.as_deref());
    let view = state.features.get::<WorkspaceBarView>();
    let (dropping_on, named) = (view.and_then(|view| view.dropping_on.as_deref()), view.and_then(|view| view.named.as_deref()));
    let tabs = snapshot.workspaces.iter().enumerate().map(|(index, workspace)| {
        let path = Some(workspace.path.as_str());
        let carried = view.and_then(|view| view.carried.as_ref()).is_some_and(|carried| Some(carried.path.as_str()) == path);
        let look = TabLook { selected: selected == Some(index), dropping: dropping_on == path, named: named == path && !carried, carried, activity: workspace_activity(state, workspace) };
        TabItem::new(workspace.path.clone(), workspace.name.clone()).trigger(workspace_tab(workspace, look, design, layer, rects))
    });
    // Arrows only move focus: switching a workspace swaps every pane, so it waits for Enter or a click.
    Tabs::new("workspaces")
        .label("Workspaces")
        .activation(TabActivation::Manual)
        .selected_opt(selected)
        .tablist(row().center_y().gap(space(0.5)).padding(space(1.0)).shrink().min_w(0.0))
        .tabs(tabs)
        .on_select(|state: &mut Kosmos, _, path| workspaces::change(state, WorkspacesChange::Activate { path: path.to_owned() }))
        .build_tablist()
}

struct TabLook {
    selected: bool,
    dropping: bool,
    named: bool,
    /// Its ghost is being carried elsewhere, so it is dimmed where it was.
    carried: bool,
    activity: Option<ThreadActivity>,
}

fn close_workspace(path: &str) -> impl Fn(&mut Kosmos) + 'static {
    let path = path.to_owned();
    move |state| workspaces::change(state, WorkspacesChange::Close { path: path.clone() })
}

/// One workspace: click to switch to it, drag to reorder, × or middle-click to close it (its threads stay).
fn workspace_tab(workspace: &Workspace, look: TabLook, design: &Design, layer: &mut Vec<El>, rects: &TabRects) -> El {
    let theme = &design.theme;
    // The workspace in view sits in a well; the others are dimmed until hovered.
    let mark = workspace_icon(workspace, design).group_opacity(if look.selected { 1.0 } else { 0.55 }, 1.0);
    let face = el()
        .key(tab_key(&workspace.path))
        .size(space(8.0), space(8.0))
        .center()
        .radius(theme.radius.lg)
        .fill(if look.selected { theme.accent } else { fade(theme.accent, 0.0) })
        .hover_fill(theme.accent)
        .hover_group()
        .child(mark)
        .children(look.activity.map(|activity| activity_badge(activity, design)))
        .child(close_badge(workspace, design))
        .children(look.dropping.then(|| drop_line(design)));
    let (hovered, closed) = (workspace.path.clone(), close_workspace(&workspace.path));
    let tip = Tooltip::new(keyed("workspace-tip", &workspace.path)).trigger(face).child(tooltip_content(workspace, design)).open(look.named);
    // The tooltip wraps the face, and the wrapper is the tab: what the tab does is told to it.
    let tab = tip.placement(Placement::Bottom).render(&tooltip_style(design), layer).focus_ring(2.0, 0.0, theme.ring).on_middle_press(closed);
    let tab = if look.carried { tab.layer_opacity(0.4) } else { tab };
    reorderable(tab, &workspace.path, rects).on_hover_change(move |state: &mut Kosmos, over, _| name_workspace(state, &hovered, over))
}

/// Shows the workspace's name and folder while the pointer rests on its tab.
fn name_workspace(state: &mut Kosmos, path: &str, over: bool) {
    let view = state.features.get_mut::<WorkspaceBarView>();
    if over {
        view.named = Some(path.to_owned());
    } else if view.named.as_deref() == Some(path) {
        view.named = None;
    }
}

fn tooltip_content(workspace: &Workspace, design: &Design) -> El {
    let theme = &design.theme;
    let name = text(workspace.name.clone()).font(medium(theme.text.xs)).color(theme.background);
    let path = text(workspace.path.clone()).font(theme.text.xs).color(fade(theme.background, 0.7));
    col().items_start().gap(space(0.5)).child(name).child(path)
}

fn activity_badge(activity: ThreadActivity, design: &Design) -> El {
    let ring = el().center().radius(FULL).fill(design.theme.background).padding(1.0).child(activity_mark(activity, design));
    ring.pin(None, None, Some(-space(0.5)), Some(-space(0.5)))
}

/// A small badge on the corner, shown while hovered; middle-click closes too.
fn close_badge(workspace: &Workspace, design: &Design) -> El {
    let theme = &design.theme;
    el().key(keyed("close-workspace", &workspace.path))
        .label(format!("Close {}", workspace.name))
        .size(space(3.5), space(3.5))
        .center()
        .radius(FULL)
        .fill(theme.popover)
        .border(1.0, theme.border)
        .pin(None, Some(-space(1.0)), Some(-space(1.0)), None)
        .group_opacity(0.0, 1.0)
        .hover_group()
        .child(icon(&icons::X, space(2.5)).color(theme.muted_foreground).group_color(theme.foreground))
        .on_press(close_workspace(&workspace.path))
}

fn drop_line(design: &Design) -> El {
    el().w(space(0.5)).radius(FULL).fill(design.theme.primary).pin(Some(-space(1.0)), Some(space(1.0)), None, Some(space(1.0)))
}

fn tab_key(path: &str) -> String {
    keyed("workspace", path)
}

fn tab_rects(state: &Kosmos, cx: &Cx<Kosmos>) -> TabRects {
    let workspaces = &state.workspaces.snapshot.workspaces;
    workspaces.iter().filter_map(|workspace| Some((workspace.path.clone(), cx.layout(&tab_key(&workspace.path))?))).collect()
}

/// The workspace whose tab spans `x` along the bar, gaps counted with the tab after them.
fn tab_under(rects: &[(String, [f32; 4])], x: f32) -> Option<&str> {
    rects.iter().find(|(_, rect)| x < rect[0] + rect[2]).map(|(path, _)| path.as_str())
}

fn move_before(state: &mut Kosmos, dragged: &str, before: &str) {
    let position = |path: &str| state.workspaces.snapshot.workspaces.iter().position(|workspace| workspace.path == path);
    let (Some(from), Some(index)) = (position(dragged), position(before)) else { return };
    let index = index_after_leaving(Some(from), index) as u64;
    workspaces::change(state, WorkspacesChange::Move { path: dragged.to_owned(), index });
}

fn carry(state: &mut Kosmos, path: &str, rects: &[(String, [f32; 4])], drag: &Drag, at: [f32; 2]) {
    let view = state.features.get_mut::<WorkspaceBarView>();
    if view.carried.is_none() && drag.dx.hypot(drag.dy) < PICK_UP {
        return;
    }
    view.carried = Some(CarriedWorkspace { path: path.to_owned(), at, grab: [drag.start_x, drag.start_y] });
    view.dropping_on = tab_under(rects, at[0]).filter(|over| *over != path).map(str::to_owned);
}

fn put_down(state: &mut Kosmos, path: &str, drag: &Drag) {
    let view = state.features.get_mut::<WorkspaceBarView>();
    let (carried, before) = (view.carried.take(), view.dropping_on.take());
    if let (Some(_), Some(before), false) = (carried, before, drag.cancelled()) {
        move_before(state, path, &before);
    }
}

/// Dragged along the bar, a workspace lands before the one it's dropped on.
fn reorderable(tab: El, path: &str, rects: &TabRects) -> El {
    let (path, rects) = (path.to_owned(), Rc::clone(rects));
    tab.on_drag(move |state: &mut Kosmos, drag: &mut Drag, _| {
        let Some((_, origin)) = rects.iter().find(|(tab, _)| *tab == path) else { return };
        let at = [origin[0] + drag.x, origin[1] + drag.y];
        match drag.phase {
            Phase::Down => {}
            Phase::Move => carry(state, &path, &rects, drag, at),
            Phase::Up => put_down(state, &path, drag),
        }
    })
}

/// The carried workspace's tab, under the pointer where it took hold.
fn carried_ghost(state: &Kosmos, design: &Design) -> Option<El> {
    let carried = state.features.get::<WorkspaceBarView>()?.carried.as_ref()?;
    let workspace = state.workspaces.snapshot.workspaces.iter().find(|workspace| workspace.path == carried.path)?;
    let face = el().size(space(8.0), space(8.0)).center().radius(design.theme.radius.lg).child(workspace_icon(workspace, design));
    let [x, y] = [carried.at[0] - carried.grab[0], carried.at[1] - carried.grab[1]];
    Some(depth::overlay(face, &design.theme).absolute(x, y).layer_opacity(0.85).a11y_hidden())
}

fn thread_ids(workspace: &Workspace) -> impl Iterator<Item = &str> {
    let tabs = layout_panes(&workspace.layout.root).into_iter().flat_map(|pane| &pane.tabs);
    tabs.filter_map(|tab| match tab {
        Tab::Thread { thread_id, .. } => Some(thread_id.as_str()),
        Tab::NewThread { .. } => None,
    })
}

/// The most pressing activity among the workspace's open threads, so a busy workspace shows from any other.
fn workspace_activity(state: &Kosmos, workspace: &Workspace) -> Option<ThreadActivity> {
    thread_ids(workspace).filter_map(|thread_id| activity_of(state, thread_id)).max()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_along_the_bar_is_over_the_tab_it_reaches_first() {
        let rects = [("a".to_owned(), [100.0, 4.0, 32.0, 32.0]), ("b".to_owned(), [134.0, 4.0, 32.0, 32.0])];
        assert_eq!(tab_under(&rects, 90.0), Some("a"));
        assert_eq!(tab_under(&rects, 133.0), Some("b"), "the gap goes with the tab after it");
        assert_eq!(tab_under(&rects, 150.0), Some("b"));
        assert_eq!(tab_under(&rects, 200.0), None);
    }
}
