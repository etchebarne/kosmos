//! A tab dragged with the window's own pointer drag: picked up past a few points of travel, shown
//! as a ghost under the pointer, and put down on a strip, a pane's edge or a pane's middle.

use std::rc::Rc;

use kosmos_app::Kosmos;
use kosmos_app::workspace_commands::{edit_layout, split_pane};
use kosmos_contracts::{LayoutEdit, Pane, Workspace, layout_panes};
use rune::{Cx, Drag, El, Phase, Tx};

use crate::element_key::keyed;
use crate::tab_drag::{DraggedTab, Flight, Landing, PaneDrop, PaneTarget, TabDrag, index_after_leaving, landing};

/// How far the pointer travels before a press on a tab becomes a drag.
const PICK_UP: f32 = 4.0;

pub fn body_key(pane_id: &str) -> String {
    keyed("pane-body", pane_id)
}

pub fn strip_key(pane_id: &str) -> String {
    keyed("tab-strip", pane_id)
}

pub fn tab_key(tab_id: &str) -> String {
    keyed("pane-tab", tab_id)
}

/// Every pane of the workspace where it was last laid out; a pane not laid out yet takes no drops.
pub fn drop_targets(cx: &Cx<Kosmos>, workspace: &Workspace) -> Rc<[PaneTarget]> {
    let target = |pane: &Pane| {
        let tabs = pane.tabs.iter().map(|tab| cx.layout(&tab_key(tab.id()))).collect::<Option<Vec<_>>>()?;
        Some(PaneTarget { pane: pane.clone(), strip: cx.layout(&strip_key(&pane.id))?, tabs, body: cx.layout(&body_key(&pane.id))? })
    };
    layout_panes(&workspace.layout.root).into_iter().filter_map(target).collect()
}

/// The tab the drag is carrying, if any: its strip dims it while its ghost is away.
pub fn in_flight(state: &Kosmos) -> Option<&str> {
    state.features.get::<TabDrag>()?.flight.as_ref().map(|flight| flight.dragged.tab.id())
}

/// Where the tab sits in the window, as `targets` last saw it.
fn origin(targets: &[PaneTarget], tab_id: &str) -> Option<[f32; 2]> {
    targets.iter().find_map(|target| {
        let index = target.pane.tabs.iter().position(|tab| tab.id() == tab_id)?;
        target.tabs.get(index).map(|rect| [rect[0], rect[1]])
    })
}

/// Makes `face`, the tab, draggable to wherever `targets` offer.
pub fn draggable(face: El, dragged: DraggedTab, targets: &Rc<[PaneTarget]>) -> El {
    let targets = Rc::clone(targets);
    face.on_drag(move |state: &mut Kosmos, drag: &mut Drag, _: &mut Tx| {
        if let Some(origin) = origin(&targets, dragged.tab.id()) {
            follow(state, &dragged, origin, &targets, drag);
        }
    })
}

fn follow(state: &mut Kosmos, dragged: &DraggedTab, origin: [f32; 2], targets: &[PaneTarget], drag: &Drag) {
    let at = [origin[0] + drag.x, origin[1] + drag.y];
    match drag.phase {
        Phase::Down => {}
        Phase::Move => fly(state, dragged, targets, drag, at),
        Phase::Up => {
            let landed = std::mem::take(state.features.get_mut::<TabDrag>());
            if landed.flight.is_some() && !drag.cancelled() {
                land(state, targets, dragged, landing(targets, dragged, at));
            }
        }
    }
}

fn fly(state: &mut Kosmos, dragged: &DraggedTab, targets: &[PaneTarget], drag: &Drag, at: [f32; 2]) {
    let drag_state = state.features.get_mut::<TabDrag>();
    if drag_state.flight.is_none() {
        if drag.dx.hypot(drag.dy) < PICK_UP {
            return;
        }
        drag_state.flight = Some(Flight { dragged: dragged.clone(), at, grab: [drag.start_x, drag.start_y], size: [drag.w, drag.h] });
    }
    if let Some(flight) = drag_state.flight.as_mut() {
        flight.at = at;
    }
    let (over_pane, over_strip) = match landing(targets, dragged, at) {
        Some(Landing::Pane(pane_id, drop)) => (Some((pane_id, drop)), None),
        Some(Landing::Strip(drop)) => (None, Some(drop)),
        None => (None, None),
    };
    (drag_state.over_pane, drag_state.over_strip) = (over_pane, over_strip);
}

fn land(state: &mut Kosmos, targets: &[PaneTarget], dragged: &DraggedTab, landing: Option<Landing>) {
    let pane_of = |pane_id: &str| targets.iter().find(|target| target.pane.id == pane_id).map(|target| &target.pane);
    let tab_id = dragged.tab.id().to_owned();
    match landing {
        Some(Landing::Strip(drop)) => {
            let Some(pane) = pane_of(&drop.pane_id) else { return };
            let from = pane.tabs.iter().position(|tab| tab.id() == tab_id);
            let index = index_after_leaving(from, drop.index) as u64;
            edit_layout(state, LayoutEdit::Move { tab_id, pane_id: drop.pane_id, index });
        }
        Some(Landing::Pane(pane_id, PaneDrop::Center)) => {
            let index = pane_of(&pane_id).map_or(0, |pane| pane.tabs.len()) as u64;
            edit_layout(state, LayoutEdit::Move { tab_id, pane_id, index });
        }
        Some(Landing::Pane(pane_id, PaneDrop::Edge(edge))) => split_pane(state, &pane_id, edge, dragged.tab.clone()),
        None => {}
    }
}

/// The dragged tab's ghost, under the pointer where it took hold; `face` draws the tab.
pub fn ghost(state: &Kosmos, face: impl FnOnce(&DraggedTab) -> El) -> Option<El> {
    let flight = state.features.get::<TabDrag>()?.flight.as_ref()?;
    let [x, y] = [flight.at[0] - flight.grab[0], flight.at[1] - flight.grab[1]];
    Some(face(&flight.dragged).absolute(x, y).w(flight.size[0]).h(flight.size[1]).layer_opacity(0.85).a11y_hidden())
}
