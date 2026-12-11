//! A tab on its way somewhere else: what is dragged, and where on a pane or a strip it would land.
//! The drag is the window's own pointer drag, not an OS drag-and-drop session: a tab never
//! leaves the window, and on Wayland an OS session hands the pointer to the compositor.

use kosmos_contracts::{Pane, PaneEdge, Tab};

/// What a dragged tab carries, so every pane can offer itself as a place to drop it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraggedTab {
    pub tab: Tab,
    /// The pane it's being dragged out of.
    pub pane_id: String,
}

/// Where on a pane a tab lands: an edge splits the pane there, the middle joins its tabs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneDrop {
    Center,
    Edge(PaneEdge),
}

/// The tab in flight, and where it would land, shown while it's over a pane or a strip.
#[derive(Debug, Default)]
pub struct TabDrag {
    pub flight: Option<Flight>,
    pub over_pane: Option<(String, PaneDrop)>,
    pub over_strip: Option<StripDrop>,
}

/// A tab being dragged: where the pointer is, and where on the tab it took hold, so its ghost
/// follows under the pointer as it was picked up.
#[derive(Debug, Clone, PartialEq)]
pub struct Flight {
    pub dragged: DraggedTab,
    pub at: [f32; 2],
    pub grab: [f32; 2],
    pub size: [f32; 2],
}

/// `[x, y, width, height]` in the window's layout points.
pub type Rect = [f32; 4];

/// Where one pane sits on screen as last laid out: its strip, each of its tabs, and its body.
#[derive(Debug, Clone)]
pub struct PaneTarget {
    pub pane: Pane,
    pub strip: Rect,
    pub tabs: Vec<Rect>,
    pub body: Rect,
}

/// Where a dropped tab goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Landing {
    Strip(StripDrop),
    Pane(String, PaneDrop),
}

fn contains(rect: Rect, [x, y]: [f32; 2]) -> bool {
    (rect[0]..=rect[0] + rect[2]).contains(&x) && (rect[1]..=rect[1] + rect[3]).contains(&y)
}

/// Where among a strip's tabs a point lands: beside the tab under it, or last past them all.
fn strip_landing(target: &PaneTarget, [x, _]: [f32; 2]) -> StripDrop {
    let over = target.tabs.iter().position(|tab| x < tab[0] + tab[2]).unwrap_or(target.tabs.len());
    let index = target.tabs.get(over).map_or(target.tabs.len(), |tab| strip_drop_index(over, x - tab[0], tab[2]));
    StripDrop { pane_id: target.pane.id.clone(), over, index }
}

fn pane_landing(target: &PaneTarget, dragged: &DraggedTab, [x, y]: [f32; 2]) -> Option<Landing> {
    let [left, top, width, height] = target.body;
    let drop = pane_drop(width, height, x - left, y - top);
    let allowed = drop_allowed(drop, dragged.pane_id == target.pane.id, target.pane.tabs.len());
    allowed.then(|| Landing::Pane(target.pane.id.clone(), drop))
}

/// Where the tab would land with the pointer at `at`: on a strip among its tabs, on a pane's
/// edge or middle, or nowhere.
pub fn landing(targets: &[PaneTarget], dragged: &DraggedTab, at: [f32; 2]) -> Option<Landing> {
    targets.iter().find_map(|target| {
        if contains(target.strip, at) {
            return Some(Landing::Strip(strip_landing(target, at)));
        }
        contains(target.body, at).then(|| pane_landing(target, dragged, at)).flatten()
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StripDrop {
    pub pane_id: String,
    /// The tab the pointer is on, or the number of tabs when it's past the last.
    pub over: usize,
    /// The place among the tabs the drop would take.
    pub index: usize,
}

/// Within this share of the pane's size from an edge, a drop splits it.
const EDGE_SHARE: f32 = 0.25;

/// The part of a `width` by `height` pane a point takes: the nearest edge when close to one.
pub fn pane_drop(width: f32, height: f32, x: f32, y: f32) -> PaneDrop {
    let (across, down) = (x / width, y / height);
    let distances = [(PaneEdge::Left, across), (PaneEdge::Right, 1.0 - across), (PaneEdge::Top, down), (PaneEdge::Bottom, 1.0 - down)];
    let (edge, distance) = distances.into_iter().fold(distances[0], |nearest, candidate| if candidate.1 < nearest.1 { candidate } else { nearest });
    if distance < EDGE_SHARE { PaneDrop::Edge(edge) } else { PaneDrop::Center }
}

/// Joining the pane it's in changes nothing, and a pane's only tab can't be split off from it.
pub fn drop_allowed(drop: PaneDrop, from_here: bool, tabs_here: usize) -> bool {
    match drop {
        PaneDrop::Center => !from_here,
        PaneDrop::Edge(_) => !(from_here && tabs_here == 1),
    }
}

/// Where among tabs a drop on the tab at `over` goes: before it, or after it past its middle.
pub fn strip_drop_index(over: usize, x: f32, width: f32) -> usize {
    if x < width / 2.0 { over } else { over + 1 }
}

/// The place a move edit names: counted once the tab has left its own, which shifts everything after it by one.
pub fn index_after_leaving(from: Option<usize>, index: usize) -> usize {
    match from {
        Some(from) if from < index => index - 1,
        _ => index,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(id: &str, tabs: &[&str]) -> Pane {
        let tabs: Vec<Tab> = tabs.iter().map(|id| Tab::NewThread { id: (*id).into() }).collect();
        Pane { id: id.into(), active_tab_id: tabs.first().map(|tab| tab.id().to_owned()), tabs }
    }

    /// Two panes side by side, 400 wide each: a 36 point strip over a 300 point body.
    fn targets() -> Vec<PaneTarget> {
        let target = |pane: Pane, left: f32| PaneTarget {
            tabs: (0..pane.tabs.len()).map(|index| [left + index as f32 * 100.0, 0.0, 100.0, 36.0]).collect(),
            pane,
            strip: [left, 0.0, 400.0, 36.0],
            body: [left, 36.0, 400.0, 300.0],
        };
        vec![target(pane("a", &["a1", "a2"]), 0.0), target(pane("b", &["b1"]), 400.0)]
    }

    fn dragged(tab: &str, from: &str) -> DraggedTab {
        DraggedTab { tab: Tab::NewThread { id: tab.into() }, pane_id: from.into() }
    }

    #[test]
    fn over_a_strip_the_tab_lands_beside_the_tab_under_it_or_last() {
        let drop = |x: f32| landing(&targets(), &dragged("a1", "a"), [x, 18.0]);
        assert_eq!(drop(130.0), Some(Landing::Strip(StripDrop { pane_id: "a".into(), over: 1, index: 1 })));
        assert_eq!(drop(170.0), Some(Landing::Strip(StripDrop { pane_id: "a".into(), over: 1, index: 2 })));
        assert_eq!(drop(300.0), Some(Landing::Strip(StripDrop { pane_id: "a".into(), over: 2, index: 2 })));
        assert_eq!(drop(430.0), Some(Landing::Strip(StripDrop { pane_id: "b".into(), over: 0, index: 0 })));
    }

    #[test]
    fn over_a_body_the_tab_splits_at_an_edge_or_joins_in_the_middle() {
        let drop = |at: [f32; 2]| landing(&targets(), &dragged("a1", "a"), at);
        assert_eq!(drop([780.0, 180.0]), Some(Landing::Pane("b".into(), PaneDrop::Edge(PaneEdge::Right))));
        assert_eq!(drop([600.0, 180.0]), Some(Landing::Pane("b".into(), PaneDrop::Center)));
        assert_eq!(drop([380.0, 180.0]), Some(Landing::Pane("a".into(), PaneDrop::Edge(PaneEdge::Right))));
        assert_eq!(drop([200.0, 180.0]), None, "joining its own pane changes nothing");
        assert_eq!(drop([200.0, 600.0]), None, "outside every pane");
    }

    #[test]
    fn a_panes_only_tab_doesnt_land_on_that_panes_edges() {
        assert_eq!(landing(&targets(), &dragged("b1", "b"), [780.0, 180.0]), None);
        assert_eq!(landing(&targets(), &dragged("b1", "b"), [20.0, 180.0]), Some(Landing::Pane("a".into(), PaneDrop::Edge(PaneEdge::Left))));
    }

    #[test]
    fn a_quarter_from_an_edge_splits_and_the_middle_joins() {
        assert_eq!(pane_drop(400.0, 200.0, 200.0, 100.0), PaneDrop::Center);
        assert_eq!(pane_drop(400.0, 200.0, 40.0, 100.0), PaneDrop::Edge(PaneEdge::Left));
        assert_eq!(pane_drop(400.0, 200.0, 390.0, 100.0), PaneDrop::Edge(PaneEdge::Right));
        assert_eq!(pane_drop(400.0, 200.0, 200.0, 10.0), PaneDrop::Edge(PaneEdge::Top));
        assert_eq!(pane_drop(400.0, 200.0, 200.0, 190.0), PaneDrop::Edge(PaneEdge::Bottom));
    }

    #[test]
    fn a_corner_goes_to_the_edge_it_is_nearest_by_share() {
        assert_eq!(pane_drop(400.0, 200.0, 20.0, 30.0), PaneDrop::Edge(PaneEdge::Left));
        assert_eq!(pane_drop(400.0, 200.0, 80.0, 10.0), PaneDrop::Edge(PaneEdge::Top));
    }

    #[test]
    fn a_tab_cant_join_its_own_pane_nor_split_off_as_its_only_tab() {
        assert!(!drop_allowed(PaneDrop::Center, true, 3));
        assert!(drop_allowed(PaneDrop::Center, false, 1));
        assert!(!drop_allowed(PaneDrop::Edge(PaneEdge::Left), true, 1));
        assert!(drop_allowed(PaneDrop::Edge(PaneEdge::Left), true, 2));
        assert!(drop_allowed(PaneDrop::Edge(PaneEdge::Left), false, 1));
    }

    #[test]
    fn a_drop_lands_before_the_tab_until_past_its_middle() {
        assert_eq!(strip_drop_index(2, 10.0, 100.0), 2);
        assert_eq!(strip_drop_index(2, 60.0, 100.0), 3);
    }

    #[test]
    fn moving_right_within_a_strip_counts_without_the_tab_itself() {
        assert_eq!(index_after_leaving(Some(0), 2), 1);
        assert_eq!(index_after_leaving(Some(3), 1), 1);
        assert_eq!(index_after_leaving(None, 2), 2);
    }
}
