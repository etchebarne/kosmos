//! How much of each agent's plan is spent, in the status bar and its roster.

mod chip;
mod meter;
mod pace_pill;
mod picks;
pub mod presentation;
mod roster;
mod roster_view;
mod spotlight;

use kosmos_app::Kosmos;
use kosmos_design::Design;
use kosmos_design::components::status_bar_item;
use kosmos_design::spacing::space;
use rune::{Cx, El, row};
use rune_kit::{Placement, Popover};

pub use roster_view::RosterView;

use crate::chip::usage_chip;
use crate::picks::usage_picks;
use crate::presentation::in_agent_order;
use crate::roster_view::roster_view;

const TRIGGER: &str = "usage-status";

/// The status bar's usage chips ("✳ 12% ◎ 0% …") and the roster they open.
pub fn usage_status_area(state: &Kosmos, _cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    let providers = &state.usage.snapshot.providers;
    if providers.is_empty() {
        return row().key(TRIGGER);
    }
    let view = roster_view(state);
    let picks = usage_picks(state);
    let chips = in_agent_order(providers, &state.agents.agents).into_iter().map(|usage| usage_chip(usage, picks.picked_windows.get(&usage.provider).copied(), &design.theme));
    if view.open {
        roster_popover(state, view.now, design, layer);
    }
    status_bar_item(TRIGGER).label("Usage").gap(space(3.5)).open(view.open).children(chips).on_press(roster_view::toggle).build(design)
}

fn roster_popover(state: &Kosmos, now: f64, design: &Design, layer: &mut Vec<El>) {
    Popover::new("usage-roster")
        .anchor_key(TRIGGER)
        .label("Usage")
        .placement(Placement::TopStart)
        .gutter(space(2.0))
        .padding(0.0)
        .width(roster::WIDTH)
        .open(true)
        .on_close_tx(roster_view::close)
        .child(roster::usage_roster(state, now, design))
        .build_overlay(&design.kit, layer);
}
