//! View states the gallery and tests put on screen without clicking their way there.

use kosmos_app::Kosmos;
use kosmos_design::Mode;
use rune::TextEdit;

use crate::appearance::{ColorRole, show_colors};
use crate::server::ServerForm;

/// The colors editor on one appearance with every color listed and, if asked, the accent's picker open.
pub fn colors_being_edited(state: &mut Kosmos, mode: Mode, picking_accent: bool) {
    show_colors(state, mode, picking_accent.then_some(ColorRole::Accent));
}

/// The server form as it is after a move was refused, or while one is being checked.
pub fn server_form_filled(state: &mut Kosmos, address: &str, token: &str, busy: bool, refusal: Option<&str>) {
    *state.features.get_mut::<ServerForm>() =
        ServerForm { address: TextEdit::new(address), token: TextEdit::new(token), token_shown: false, busy, refusal: refusal.map(str::to_owned) };
}
