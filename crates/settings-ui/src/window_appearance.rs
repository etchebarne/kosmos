//! What the window itself takes from the appearance: the font families behind unstyled text and
//! the scheme its native chrome is drawn in.

use kosmos_app::Kosmos;
use kosmos_contracts::{ColorScheme, InterfaceFont};
use kosmos_design::fonts;
use rune::Tx;

/// What the window was last told, so asking again costs nothing.
#[derive(Default)]
struct Applied(Option<(InterfaceFont, ColorScheme)>);

/// Makes the window follow the user's interface font and scheme. Call it at startup, whenever
/// settings arrive from the server, and after changing them here; it does nothing when neither changed.
pub fn apply_appearance(state: &mut Kosmos, tx: &mut Tx) {
    let wanted = (state.appearance().font, state.appearance().scheme);
    let applied = state.features.get_mut::<Applied>();
    if applied.0 == Some(wanted) {
        return;
    }
    applied.0 = Some(wanted);
    let (sans, mono) = fonts::families(wanted.0);
    tx.set_font_families(sans, mono);
    tx.set_color_scheme(window_scheme(wanted.1));
}

fn window_scheme(scheme: ColorScheme) -> rune::ColorScheme {
    match scheme {
        ColorScheme::System => rune::ColorScheme::System,
        ColorScheme::Light => rune::ColorScheme::Light,
        ColorScheme::Dark => rune::ColorScheme::Dark,
    }
}
