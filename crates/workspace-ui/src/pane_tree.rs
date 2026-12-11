//! The workspace in view: its panes, split as they were left.

use std::rc::Rc;

use kosmos_app::Kosmos;
use kosmos_app::workspace_commands::edit_layout;
use kosmos_contracts::{LayoutEdit, PaneNode, Split, SplitAxis, Workspace};
use kosmos_design::Design;
use kosmos_design::mixing::fade;
use rune::{Cursor, Cx, Drag, El, Key, KeyEvent, Orientation, Phase, col, el, row};
use rune_kit::headless::split_drag::clamp_ratio;

use crate::element_key::keyed;
use crate::pane::pane_view;
use crate::pane_tab::tab_ghost;
use crate::tab_drag::PaneTarget;
use crate::tab_flight::{drop_targets, ghost};

/// Neither side is dragged narrower than this, unless the whole split is.
const MIN_SIDE: f32 = 240.0;
const DIVIDER: f32 = 1.0;
/// How far around the hairline a press still takes hold of it.
const HANDLE: f32 = 6.0;
const LINE: f32 = 2.0;
const KEY_STEP: f32 = 0.02;

/// The divider being dragged and where it is: shown live, and kept only on release, so a drag is
/// one change to the layout, not one per frame.
#[derive(Debug, Default)]
pub struct PaneResize {
    pub dragged: Option<(String, f32)>,
}

pub fn workspace_view(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, workspace: &Workspace) -> El {
    let targets = drop_targets(cx, workspace);
    let tree = node_view(state, cx, design, layer, workspace, &workspace.layout.root, &targets);
    layer.extend(ghost(state, |dragged| tab_ghost(state, design, &dragged.tab)));
    row().key(keyed("workspace-view", &workspace.path)).w_full().h_full().min_w(0.0).min_h(0.0).clip_soft(0.0).child(tree)
}

fn node_view(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, workspace: &Workspace, node: &PaneNode, targets: &Rc<[PaneTarget]>) -> El {
    match node {
        PaneNode::Pane(pane) => pane_view(state, cx, design, layer, workspace, pane, targets),
        PaneNode::Split(split) => {
            let first = node_view(state, cx, design, layer, workspace, &split.first, targets);
            let second = node_view(state, cx, design, layer, workspace, &split.second, targets);
            split_view(state, cx, design, split, first, second)
        }
    }
}

fn split_key(split_id: &str) -> String {
    keyed("split", split_id)
}

/// What a divider needs to turn pointer travel into a ratio.
#[derive(Clone)]
struct Divider {
    split_id: String,
    row: bool,
    /// The ratio as drawn, the sides' minimum applied.
    ratio: f32,
    /// The points the two sides share; 0 until the split has been laid out.
    available: f32,
}

impl Divider {
    fn clamped(&self, ratio: f32) -> f32 {
        clamp_ratio(ratio, self.available, MIN_SIDE, MIN_SIDE)
    }

    fn dragged_to(&self, from: f32, drag: &Drag) -> Option<f32> {
        let travel = if self.row { drag.dx } else { drag.dy };
        (self.available > 0.0).then(|| self.clamped(from + travel / self.available))
    }
}

fn divider(state: &Kosmos, cx: &mut Cx<Kosmos>, split: &Split) -> Divider {
    let row = split.axis == SplitAxis::Row;
    let span = cx.layout_size(&split_key(&split.id)).map_or(0.0, |[width, height]| if row { width } else { height });
    let live = state.features.get::<PaneResize>().and_then(|resize| resize.dragged.as_ref()).filter(|(id, _)| *id == split.id);
    let divider = Divider { split_id: split.id.clone(), row, ratio: live.map_or(split.ratio as f32, |(_, ratio)| *ratio), available: (span - DIVIDER).max(0.0) };
    Divider { ratio: divider.clamped(divider.ratio), ..divider }
}

fn resize(state: &mut Kosmos, split_id: &str, ratio: f32) {
    edit_layout(state, LayoutEdit::Resize { split_id: split_id.to_owned(), ratio: f64::from(ratio) });
}

fn drag_divider(state: &mut Kosmos, divider: &Divider, drag: &mut Drag) {
    match drag.phase {
        Phase::Down => drag.data = divider.ratio,
        Phase::Move => {
            if let Some(ratio) = divider.dragged_to(drag.data, drag) {
                state.features.get_mut::<PaneResize>().dragged = Some((divider.split_id.clone(), ratio));
            }
        }
        Phase::Up => {
            let dragged = state.features.get_mut::<PaneResize>().dragged.take();
            if let Some((split_id, ratio)) = dragged.filter(|_| !drag.cancelled()) {
                resize(state, &split_id, ratio);
            }
        }
    }
}

/// Arrow keys along the split's axis nudge the divider, each press a change of its own.
fn key_divider(state: &mut Kosmos, divider: &Divider, event: &KeyEvent) -> bool {
    let steps = match (&event.key, divider.row) {
        (Key::Left, true) | (Key::Up, false) => -1.0,
        (Key::Right, true) | (Key::Down, false) => 1.0,
        _ => return false,
    };
    resize(state, &divider.split_id, divider.clamped(divider.ratio + steps * KEY_STEP));
    true
}

fn side(key: &'static str, share: f32, content: El) -> El {
    el().key(key).grow(share).min_w(0.0).min_h(0.0).clip_soft(0.0).child(content.w_full().h_full())
}

fn along(row_axis: bool) -> El {
    if row_axis { row() } else { col() }
}

fn across(e: El, row_axis: bool, thickness: f32) -> El {
    if row_axis { e.w(thickness).h_full() } else { e.h(thickness).w_full() }
}

/// The part of the hairline that lights up under the pointer, with focus and while dragged.
fn handle(divider: &Divider, dragging: bool, design: &Design) -> El {
    let ring = design.theme.ring;
    let pad = (HANDLE - DIVIDER) / 2.0;
    let line = across(el(), divider.row, LINE).fill(if dragging { ring } else { fade(ring, 0.0) }).group_fill(ring);
    let (dragged, keyed, evened) = (divider.clone(), divider.clone(), divider.split_id.clone());
    let grip = along(divider.row).center().hover_group().focusable(true).focus_ring(2.0, 0.0, ring);
    let placed = if divider.row { grip.pin(Some(-pad), Some(0.0), Some(-pad), Some(0.0)) } else { grip.pin(Some(0.0), Some(-pad), Some(0.0), Some(-pad)) };
    placed
        .key(format!("{}-handle", split_key(&divider.split_id)))
        .role("separator")
        .label("Resize panes")
        .orientation(if divider.row { Orientation::Vertical } else { Orientation::Horizontal })
        .cursor(if divider.row { Cursor::ResizeEw } else { Cursor::ResizeNs })
        .child(line)
        .on_drag(move |state: &mut Kosmos, drag: &mut Drag, _| drag_divider(state, &dragged, drag))
        .on_double_press(move |state: &mut Kosmos| resize(state, &evened, 0.5))
        .on_key(move |state: &mut Kosmos, event: &KeyEvent, _| key_divider(state, &keyed, event))
}

/// Laid over both sides, so the handle takes presses a few points either way of the hairline.
fn handle_track(divider: &Divider, dragging: bool, design: &Design) -> El {
    let spacer = |share: f32| el().grow(share).min_w(0.0).min_h(0.0).a11y_hidden();
    let anchor = across(el(), divider.row, DIVIDER).child(handle(divider, dragging, design));
    along(divider.row).pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).child(spacer(divider.ratio)).child(anchor).child(spacer(1.0 - divider.ratio))
}

/// Two sides and the hairline between them. Double-clicking the line evens the sides out.
fn split_view(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, split: &Split, first: El, second: El) -> El {
    let divider = divider(state, cx, split);
    let dragging = state.features.get::<PaneResize>().is_some_and(|resize| resize.dragged.as_ref().is_some_and(|(id, _)| *id == split.id));
    let hairline = across(el(), divider.row, DIVIDER).fill(design.theme.border).a11y_hidden();
    let sides = along(divider.row).w_full().h_full().min_w(0.0).min_h(0.0).child(side("first", divider.ratio, first)).child(hairline).child(side("second", 1.0 - divider.ratio, second));
    el().key(split_key(&split.id)).w_full().h_full().min_w(0.0).min_h(0.0).child(sides).child(handle_track(&divider, dragging, design))
}
