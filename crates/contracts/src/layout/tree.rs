use serde::{Deserialize, Serialize};

/// What a tab shows. Threads for now; terminals and other tools join this union as they arrive.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Tab {
    Thread { id: String, thread_id: String },
    /// The start of a thread that doesn't exist yet; it becomes a thread tab once its first message starts one.
    NewThread { id: String },
}

impl Tab {
    pub fn id(&self) -> &str {
        match self {
            Self::Thread { id, .. } | Self::NewThread { id } => id,
        }
    }
}

/// A row of tabs and the one of them in view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pane {
    pub id: String,
    pub tabs: Vec<Tab>,
    /// Null only while the pane has no tabs.
    pub active_tab_id: Option<String>,
}

/// `row` sets the two sides next to each other, `column` one above the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SplitAxis {
    Row,
    Column,
}

/// Two parts sharing one space; `ratio` is the first one's share of it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub id: String,
    pub axis: SplitAxis,
    pub ratio: f64,
    pub first: Box<PaneNode>,
    pub second: Box<PaneNode>,
}

/// `kind` is carried by the variant, so `Pane` and `Split` hold none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum PaneNode {
    Pane(Pane),
    Split(Split),
}

impl PaneNode {
    pub fn id(&self) -> &str {
        match self {
            Self::Pane(pane) => &pane.id,
            Self::Split(split) => &split.id,
        }
    }
}

/// How a workspace is laid out: panes split into a tree, and the one that has focus.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Layout {
    pub root: PaneNode,
    pub active_pane_id: String,
}

/// A layout of one pane holding one tab.
pub fn single_pane_layout(pane_id: &str, tab: Tab) -> Layout {
    let pane = Pane { id: pane_id.to_owned(), active_tab_id: Some(tab.id().to_owned()), tabs: vec![tab] };
    Layout { root: PaneNode::Pane(pane), active_pane_id: pane_id.to_owned() }
}

/// Every pane, first to last as they read on screen.
pub fn layout_panes(node: &PaneNode) -> Vec<&Pane> {
    match node {
        PaneNode::Pane(pane) => vec![pane],
        PaneNode::Split(split) => [layout_panes(&split.first), layout_panes(&split.second)].concat(),
    }
}

pub fn find_pane<'a>(layout: &'a Layout, pane_id: &str) -> Option<&'a Pane> {
    layout_panes(&layout.root).into_iter().find(|pane| pane.id == pane_id)
}

/// The pane holding the tab.
pub fn pane_of_tab<'a>(layout: &'a Layout, tab_id: &str) -> Option<&'a Pane> {
    layout_panes(&layout.root).into_iter().find(|pane| pane.tabs.iter().any(|tab| tab.id() == tab_id))
}

/// The tab showing that thread, wherever it is.
pub fn thread_tab<'a>(layout: &'a Layout, thread_id: &str) -> Option<&'a Tab> {
    layout_panes(&layout.root).into_iter().flat_map(|pane| &pane.tabs).find(|tab| matches!(tab, Tab::Thread { thread_id: shown, .. } if shown == thread_id))
}

/// The tab in view in the pane that has focus.
pub fn active_tab(layout: &Layout) -> Option<&Tab> {
    let pane = find_pane(layout, &layout.active_pane_id)?;
    pane.tabs.iter().find(|tab| Some(tab.id()) == pane.active_tab_id.as_deref())
}
