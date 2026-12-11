use serde::{Deserialize, Serialize};

use super::tree::{Layout, Pane, PaneNode, Split, SplitAxis, Tab, find_pane, pane_of_tab, thread_tab};

/// The side of a pane a tab is dropped on, which becomes a new pane there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PaneEdge {
    Left,
    Right,
    Top,
    Bottom,
}

/// One change to a layout. Ids for anything new come with the edit, so the client that made it and
/// the server that keeps it build the same layout. Applying an edit twice leaves what applying it
/// once did, so a client can lay its unconfirmed edits over a snapshot that already holds some.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum LayoutEdit {
    /// Shows the tab in the pane, or in the active pane when null; a thread already open anywhere is shown where it is.
    Open { tab: Tab, pane_id: Option<String> },
    Activate { tab_id: String },
    FocusPane { pane_id: String },
    /// A pane left without tabs goes too, unless it's the last one.
    Close { tab_id: String },
    /// To `index` among the pane's tabs, counted once the tab has left wherever it was.
    Move { tab_id: String, pane_id: String, index: u64 },
    /// Puts the tab, moved or new, in a new pane on that edge of `pane_id`.
    Split { tab: Tab, pane_id: String, edge: PaneEdge, new_pane_id: String, split_id: String },
    Resize { split_id: String, ratio: f64 },
    /// A new thread's tab, once the thread exists.
    Retarget { tab_id: String, thread_id: String },
}

/// Neither side of a split gets less than this share, however it was dragged.
const MIN_RATIO: f64 = 0.05;

/// The layout with the edit applied; the single definition of what each edit means.
pub fn apply_layout_edit(layout: &Layout, edit: &LayoutEdit) -> Layout {
    match edit {
        LayoutEdit::Open { tab, pane_id } => open_tab(layout, tab, pane_id.as_deref()),
        LayoutEdit::Activate { tab_id } => activate_tab(layout, tab_id),
        LayoutEdit::FocusPane { pane_id } => focus_pane(layout, pane_id),
        LayoutEdit::Close { tab_id } => close_tab(layout, tab_id),
        LayoutEdit::Move { tab_id, pane_id, index } => move_tab(layout, tab_id, pane_id, *index),
        LayoutEdit::Split { tab, pane_id, edge, new_pane_id, split_id } => split_pane(layout, tab, pane_id, &SplitOff { edge: *edge, new_pane_id, split_id }),
        LayoutEdit::Resize { split_id, ratio } => resize_split(layout, split_id, *ratio),
        LayoutEdit::Retarget { tab_id, thread_id } => retarget_tab(layout, tab_id, thread_id),
    }
}

/// Where a split puts its new pane, and the ids the edit gave for what it makes.
struct SplitOff<'a> {
    edge: PaneEdge,
    new_pane_id: &'a str,
    split_id: &'a str,
}

fn open_tab(layout: &Layout, tab: &Tab, pane_id: Option<&str>) -> Layout {
    if let Some(shown) = shown_tab(layout, tab) {
        return activate_tab(layout, shown.id());
    }
    let pane = find_pane(layout, pane_id.unwrap_or(&layout.active_pane_id)).unwrap_or_else(|| first_pane(&layout.root));
    let after = pane.tabs.iter().position(|candidate| Some(candidate.id()) == pane.active_tab_id.as_deref());
    let mut tabs = pane.tabs.clone();
    tabs.insert(after.map_or(0, |index| index + 1), tab.clone());
    let opened = Pane { id: pane.id.clone(), tabs, active_tab_id: Some(tab.id().to_owned()) };
    Layout { root: replace_pane(&layout.root, &opened), active_pane_id: pane.id.clone() }
}

/// The tab already in the layout for this one: itself, or another showing the same thread.
fn shown_tab<'a>(layout: &'a Layout, tab: &Tab) -> Option<&'a Tab> {
    if let Some(pane) = pane_of_tab(layout, tab.id()) {
        return pane.tabs.iter().find(|candidate| candidate.id() == tab.id());
    }
    match tab {
        Tab::Thread { thread_id, .. } => thread_tab(layout, thread_id),
        Tab::NewThread { .. } => None,
    }
}

fn activate_tab(layout: &Layout, tab_id: &str) -> Layout {
    let Some(pane) = pane_of_tab(layout, tab_id) else { return layout.clone() };
    let activated = Pane { active_tab_id: Some(tab_id.to_owned()), ..pane.clone() };
    Layout { root: replace_pane(&layout.root, &activated), active_pane_id: pane.id.clone() }
}

fn focus_pane(layout: &Layout, pane_id: &str) -> Layout {
    match find_pane(layout, pane_id) {
        Some(_) => Layout { root: layout.root.clone(), active_pane_id: pane_id.to_owned() },
        None => layout.clone(),
    }
}

fn close_tab(layout: &Layout, tab_id: &str) -> Layout {
    match pane_of_tab(layout, tab_id) {
        Some(pane) => without_tab(layout, pane, tab_id),
        None => layout.clone(),
    }
}

/// The layout without the tab; its pane goes too once empty, unless it's the only one.
fn without_tab(layout: &Layout, pane: &Pane, tab_id: &str) -> Layout {
    let Some(index) = pane.tabs.iter().position(|tab| tab.id() == tab_id) else { return layout.clone() };
    let mut tabs = pane.tabs.clone();
    tabs.remove(index);
    if tabs.is_empty() && matches!(layout.root, PaneNode::Split(_)) {
        return without_pane(layout, &pane.id);
    }
    let active_tab_id = if pane.active_tab_id.as_deref() == Some(tab_id) { beside(&tabs, index) } else { pane.active_tab_id.clone() };
    let remaining = Pane { id: pane.id.clone(), tabs, active_tab_id };
    Layout { root: replace_pane(&layout.root, &remaining), active_pane_id: layout.active_pane_id.clone() }
}

/// The tab that takes a closed one's place: the one after it first, as in any tabbed app.
fn beside(tabs: &[Tab], index: usize) -> Option<String> {
    let before = index.checked_sub(1).and_then(|before| tabs.get(before));
    tabs.get(index).or(before).map(|tab| tab.id().to_owned())
}

/// The layout without the pane, its sibling taking the split's place (and focus, if the pane had it).
fn without_pane(layout: &Layout, pane_id: &str) -> Layout {
    let Some(sibling) = sibling_of(&layout.root, pane_id) else { return layout.clone() };
    let Some(root) = remove_pane(&layout.root, pane_id) else { return layout.clone() };
    let active_pane_id = if layout.active_pane_id == pane_id { first_pane(sibling).id.clone() } else { layout.active_pane_id.clone() };
    Layout { root, active_pane_id }
}

fn move_tab(layout: &Layout, tab_id: &str, pane_id: &str, index: u64) -> Layout {
    let Some(source) = pane_of_tab(layout, tab_id) else { return layout.clone() };
    let Some(tab) = source.tabs.iter().find(|candidate| candidate.id() == tab_id) else { return layout.clone() };
    if find_pane(layout, pane_id).is_none() {
        return layout.clone();
    }
    // Leaving another pane can empty and remove that one, never the target.
    let left = if source.id == pane_id { layout.clone() } else { without_tab(layout, source, tab_id) };
    let Some(target) = find_pane(&left, pane_id) else { return layout.clone() };
    let mut tabs: Vec<Tab> = target.tabs.iter().filter(|candidate| candidate.id() != tab_id).cloned().collect();
    tabs.insert(place(index, tabs.len()), tab.clone());
    let moved_into = Pane { id: target.id.clone(), tabs, active_tab_id: Some(tab_id.to_owned()) };
    Layout { root: replace_pane(&left.root, &moved_into), active_pane_id: pane_id.to_owned() }
}

/// An index from the wire as a place to insert among `len` things; past the end means at the end.
pub(crate) fn place(index: u64, len: usize) -> usize {
    usize::try_from(index).map_or(len, |index| index.min(len))
}

fn split_pane(layout: &Layout, tab: &Tab, pane_id: &str, off: &SplitOff) -> Layout {
    if find_pane(layout, off.new_pane_id).is_some() || find_pane(layout, pane_id).is_none() {
        return layout.clone();
    }
    let tab = shown_tab(layout, tab).unwrap_or(tab);
    let source = pane_of_tab(layout, tab.id());
    // A pane can't be split off its own only tab: there would be nothing left on the other side.
    if source.is_some_and(|source| source.id == pane_id && source.tabs.len() == 1) {
        return layout.clone();
    }
    let left = source.map_or_else(|| layout.clone(), |source| without_tab(layout, source, tab.id()));
    let added = Pane { id: off.new_pane_id.to_owned(), tabs: vec![tab.clone()], active_tab_id: Some(tab.id().to_owned()) };
    let root = map_node(&left.root, pane_id, &|target| split_node(off, &added, target));
    Layout { root, active_pane_id: off.new_pane_id.to_owned() }
}

fn split_node(off: &SplitOff, added: &Pane, target: &PaneNode) -> PaneNode {
    let added = Box::new(PaneNode::Pane(added.clone()));
    let target = Box::new(target.clone());
    let (first, second) = if matches!(off.edge, PaneEdge::Left | PaneEdge::Top) { (added, target) } else { (target, added) };
    let axis = if matches!(off.edge, PaneEdge::Left | PaneEdge::Right) { SplitAxis::Row } else { SplitAxis::Column };
    PaneNode::Split(Split { id: off.split_id.to_owned(), axis, ratio: 0.5, first, second })
}

fn resize_split(layout: &Layout, split_id: &str, ratio: f64) -> Layout {
    let root = map_node(&layout.root, split_id, &|found| match found {
        PaneNode::Split(split) => PaneNode::Split(Split { ratio: clamp_ratio(ratio), ..split.clone() }),
        PaneNode::Pane(_) => found.clone(),
    });
    Layout { root, active_pane_id: layout.active_pane_id.clone() }
}

fn retarget_tab(layout: &Layout, tab_id: &str, thread_id: &str) -> Layout {
    let Some(pane) = pane_of_tab(layout, tab_id) else { return layout.clone() };
    if let Some(shown) = thread_tab(layout, thread_id).filter(|shown| shown.id() != tab_id) {
        return activate_tab(&without_tab(layout, pane, tab_id), shown.id());
    }
    let retargeted = Tab::Thread { id: tab_id.to_owned(), thread_id: thread_id.to_owned() };
    let tabs = pane.tabs.iter().map(|tab| if tab.id() == tab_id { retargeted.clone() } else { tab.clone() }).collect();
    let pane = Pane { tabs, ..pane.clone() };
    Layout { root: replace_pane(&layout.root, &pane), active_pane_id: layout.active_pane_id.clone() }
}

fn clamp_ratio(ratio: f64) -> f64 {
    let ratio = if ratio.is_finite() { ratio } else { 0.5 };
    ratio.clamp(MIN_RATIO, 1.0 - MIN_RATIO)
}

fn first_pane(node: &PaneNode) -> &Pane {
    match node {
        PaneNode::Pane(pane) => pane,
        PaneNode::Split(split) => first_pane(&split.first),
    }
}

fn replace_pane(node: &PaneNode, pane: &Pane) -> PaneNode {
    map_node(node, &pane.id, &|_| PaneNode::Pane(pane.clone()))
}

/// The tree with the node of that id (pane or split) replaced.
fn map_node(node: &PaneNode, id: &str, replace: &dyn Fn(&PaneNode) -> PaneNode) -> PaneNode {
    if node.id() == id {
        return replace(node);
    }
    match node {
        PaneNode::Pane(_) => node.clone(),
        PaneNode::Split(split) => {
            let first = Box::new(map_node(&split.first, id, replace));
            let second = Box::new(map_node(&split.second, id, replace));
            PaneNode::Split(Split { first, second, ..split.clone() })
        }
    }
}

/// The other side of the split holding the pane; none for the root pane.
fn sibling_of<'a>(node: &'a PaneNode, pane_id: &str) -> Option<&'a PaneNode> {
    let PaneNode::Split(split) = node else { return None };
    if split.first.id() == pane_id {
        return Some(&split.second);
    }
    if split.second.id() == pane_id {
        return Some(&split.first);
    }
    sibling_of(&split.first, pane_id).or_else(|| sibling_of(&split.second, pane_id))
}

/// The tree without the pane, the split holding it collapsed into its other side; none when the pane is the root.
fn remove_pane(node: &PaneNode, pane_id: &str) -> Option<PaneNode> {
    if node.id() == pane_id {
        return None;
    }
    let PaneNode::Split(split) = node else { return Some(node.clone()) };
    match (remove_pane(&split.first, pane_id), remove_pane(&split.second, pane_id)) {
        (None, second) => second,
        (first, None) => first,
        (Some(first), Some(second)) => Some(PaneNode::Split(Split { first: Box::new(first), second: Box::new(second), ..split.clone() })),
    }
}
