//! One pane: its tabs, and the one in view. Any press inside gives it focus.

use std::rc::Rc;

use kosmos_app::workspace_commands::{edit_layout, open_new_thread};
use kosmos_app::{Kosmos, PaneContext};
use kosmos_contracts::{LayoutEdit, Pane, PaneEdge, Workspace, active_workspace};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant};
use kosmos_design::mixing::fade;
use kosmos_design::spacing::space;
use kosmos_design::{Design, icons};
use rune::{Cx, El, PointerEvent, col, el, row, text};

use crate::element_key::keyed;
use crate::pane_tab_strip::pane_tab_strip;
use crate::tab_content::tab_content;
use crate::tab_drag::{PaneDrop, PaneTarget, TabDrag};
use crate::tab_flight::body_key;

pub fn pane_view(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>, workspace: &Workspace, pane: &Pane, targets: &Rc<[PaneTarget]>) -> El {
    let focused = pane.id == workspace.layout.active_pane_id;
    let context = PaneContext { pane_id: &pane.id, focused };
    let shown = pane.tabs.iter().find(|tab| Some(tab.id()) == pane.active_tab_id.as_deref());
    let content = match shown {
        Some(tab) => tab_content(state, cx, design, layer, tab, workspace, context).w_full().grow(1.0).min_h(0.0),
        None => empty_pane(&pane.id, design),
    };
    let over = state.features.get::<TabDrag>().and_then(|drag| drag.over_pane.as_ref()).filter(|(pane_id, _)| *pane_id == pane.id).map(|(_, drop)| *drop);
    // Whatever a pane holds stays inside it, however small a split leaves it.
    let body = col().key(body_key(&pane.id)).w_full().grow(1.0).min_w(0.0).min_h(0.0).clip_soft(0.0).child(content).children(over.map(|drop| drop_mark(drop, design)));
    let pane_id = pane.id.clone();
    col()
        .key(keyed("pane", &pane.id))
        .role("region")
        .label("Pane")
        .w_full()
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .clip_soft(0.0)
        .child(pane_tab_strip(state, design, pane, focused, targets))
        .child(body)
        .on_any_press(move |state: &mut Kosmos, _, point: PointerEvent, _| focus_pane(state, &pane_id, point))
}

fn inside(point: PointerEvent) -> bool {
    (0.0..=point.w).contains(&point.x) && (0.0..=point.h).contains(&point.y)
}

fn focus_pane(state: &mut Kosmos, pane_id: &str, point: PointerEvent) {
    let focused = active_workspace(&state.workspaces.snapshot).is_some_and(|workspace| workspace.layout.active_pane_id == pane_id);
    if inside(point) && !focused {
        edit_layout(state, LayoutEdit::FocusPane { pane_id: pane_id.to_owned() });
    }
}

fn empty_pane(pane_id: &str, design: &Design) -> El {
    let (for_new, for_resumed) = (pane_id.to_owned(), pane_id.to_owned());
    let quiet = |label: &str, glyph| Button::new(label).leading(glyph).variant(ButtonVariant::Secondary).size(ButtonSize::Sm);
    let new_thread = quiet("New thread", &icons::SQUARE_PEN).key(keyed("empty-pane-new", pane_id)).on_press(move |state: &mut Kosmos| open_new_thread(state, Some(for_new.clone())));
    let resume = quiet("Resume a thread", &icons::HISTORY).key(keyed("empty-pane-resume", pane_id)).on_press(move |state: &mut Kosmos| state.thread_picker.show(Some(for_resumed.clone())));
    let actions = row().flex_wrap().justify_center().gap(space(2.0)).child(new_thread.build(design)).child(resume.build(design));
    let hint = text("No tabs open").font(design.theme.text.sm).color(design.theme.faint_foreground);
    col().w_full().grow(1.0).min_h(0.0).center().gap(space(3.0)).padding(space(4.0)).pb(space(16.0)).child(hint).child(actions)
}

/// The part of the pane a drop would take, shown while the tab is over it.
fn drop_mark(drop: PaneDrop, design: &Design) -> El {
    let primary = design.theme.primary;
    let mark = el().radius(design.theme.radius.md).fill(fade(primary, 0.1)).border(2.0, fade(primary, 0.4));
    let (frame, taken) = match drop {
        PaneDrop::Center => (row(), mark.w_full().h_full()),
        PaneDrop::Edge(PaneEdge::Left) => (row(), mark.w_frac(0.5).h_full()),
        PaneDrop::Edge(PaneEdge::Right) => (row().justify_end(), mark.w_frac(0.5).h_full()),
        PaneDrop::Edge(PaneEdge::Top) => (col(), mark.w_full().h_frac(0.5)),
        PaneDrop::Edge(PaneEdge::Bottom) => (col().justify_end(), mark.w_full().h_frac(0.5)),
    };
    frame.key("drop-mark").pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)).padding(space(1.0)).a11y_hidden().child(taken)
}
