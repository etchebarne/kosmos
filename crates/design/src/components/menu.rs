//! Menus: rune-kit's `Menu` (roving focus, typeahead, submenus, dismissal) set up the Kosmos way.
//! The kit gives its surface the overlay depth; rows highlight in the accent fill.

use rune_kit::{Menu, MenuItem, Placement};

use crate::spacing::space;

/// A menu under its trigger's leading edge. Add `.trigger(..)`, `.open(..)`, `.group_label(..)`,
/// `.item(MenuItem::new(..).on_select(..))`, `.separator()` and `.on_close(..)`, then
/// `.build(&design.kit, layer)`. A destructive row is `MenuItem::danger(true)`.
pub fn menu(key: impl Into<String>) -> Menu {
    Menu::new(key).placement(Placement::BottomStart).gutter(space(1.0)).padding(space(1.0)).min_width(space(32.0))
}

/// One of a set of choices, checked when it's the one in force.
pub fn radio_item(label: impl Into<String>, chosen: bool) -> MenuItem {
    MenuItem::new(label).checked(chosen)
}
