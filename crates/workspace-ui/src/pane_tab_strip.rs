use kosmos_app::Kosmos;
use kosmos_app::workspace_commands::{edit_layout, open_new_thread};
use kosmos_contracts::{LayoutEdit, Pane};
use kosmos_design::components::{Button, ButtonSize, ButtonVariant};
use kosmos_design::spacing::space;
use kosmos_design::{Design, icons};
use std::rc::Rc;

use rune::{El, row};
use rune_kit::headless::{TabActivation, TabItem, Tabs};

use crate::element_key::keyed;
use crate::pane_tab::{DropSide, TabLook, pane_tab};
use crate::tab_drag::{PaneTarget, TabDrag};
use crate::tab_flight::strip_key;

const HEIGHT: f32 = 36.0;

/// A pane's row of tabs and the button for a new one. Splitting is done by dragging a tab to a pane's edge.
pub fn pane_tab_strip(state: &Kosmos, design: &Design, pane: &Pane, focused: bool, targets: &Rc<[PaneTarget]>) -> El {
    let theme = &design.theme;
    let pane_id = pane.id.clone();
    let new_thread = Button::icon(&icons::PLUS, "New thread")
        .key(keyed("new-thread", &pane.id))
        .variant(ButtonVariant::Ghost)
        .size(ButtonSize::IconXs)
        .on_press(move |state: &mut Kosmos| open_new_thread(state, Some(pane_id.clone())));
    let actions = row().center_y().gap(space(0.5)).px(space(1.0)).child(new_thread.build(design));
    let strip = row().key(strip_key(&pane.id)).w_full().h(HEIGHT).items_stretch().fill(theme.card).border_sides([0.0, 0.0, 1.0, 0.0], theme.border);
    strip.child(tab_list(state, design, pane, focused, targets)).child(actions)
}

fn tab_list(state: &Kosmos, design: &Design, pane: &Pane, focused: bool, targets: &Rc<[PaneTarget]>) -> El {
    let selected = pane.tabs.iter().position(|tab| Some(tab.id()) == pane.active_tab_id.as_deref());
    let drop_index = state.features.get::<TabDrag>().and_then(|drag| drag.over_strip.as_ref()).filter(|drop| drop.pane_id == pane.id).map(|drop| drop.index);
    let tabs = pane.tabs.iter().enumerate().map(|(index, tab)| {
        let look = TabLook { selected: selected == Some(index), focused, drop: drop_side(drop_index, index, pane.tabs.len()) };
        TabItem::new(tab.id().to_owned(), "").trigger(pane_tab(state, design, tab, &pane.id, look, targets))
    });
    Tabs::new(keyed("pane-tabs", &pane.id))
        .label("Tabs")
        .activation(TabActivation::Manual)
        .selected_opt(selected)
        .tablist(row().items_stretch().shrink().min_w(0.0).clip_soft(0.0))
        .tabs(tabs)
        .on_select(|state: &mut Kosmos, _, tab_id| edit_layout(state, LayoutEdit::Activate { tab_id: tab_id.to_owned() }))
        .build_tablist()
}

/// Where the line marking a drop sits on the tab at `index`: before it, or after the last one.
fn drop_side(drop_index: Option<usize>, index: usize, tabs: usize) -> Option<DropSide> {
    match drop_index? {
        drop if drop == index => Some(DropSide::Before),
        drop if drop == tabs && index + 1 == tabs => Some(DropSide::After),
        _ => None,
    }
}
