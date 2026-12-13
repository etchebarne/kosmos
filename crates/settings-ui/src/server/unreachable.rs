//! Shown in place of the app while no server has answered: one on another machine that it keeps
//! trying, or this computer's own, which could not be found or started.

use kosmos_app::Kosmos;
use kosmos_app::stores::connection::server_host;
use kosmos_design::components::spinner::sized_spinner;
use kosmos_design::spacing::{ICON_SM, space};
use kosmos_design::typography::{SEMIBOLD, tight, weighted};
use kosmos_design::{Design, Theme};
use rune::{Align, El, col, row, text};

use super::form::{server_form, use_this_computer};

/// As wide as the reason gets before it wraps.
const REASON_WIDTH: f32 = 560.0;
const FORM_WIDTH: f32 = 448.0;

pub fn server_unreachable_screen(state: &Kosmos, design: &Design) -> El {
    let theme = &design.theme;
    let screen = col().key("server-unreachable").w_full().h_full().center().gap(space(8.0)).pb(space(10.0)).fill(theme.background);
    match (&state.connection.failure, &state.connection.connection) {
        // Without a server there is no choice of server to change, so no form to offer.
        (Some(reason), _) => screen.child(local_failure(reason, theme)),
        (None, Some(connection)) => screen.child(still_trying(&server_host(connection), design)).child(way_out(state, design)),
        (None, None) => screen,
    }
}

/// Another server to try, or back to this computer.
fn way_out(state: &Kosmos, design: &Design) -> El {
    server_form(state, use_this_computer(state, design), design).max_w(FORM_WIDTH)
}

fn heading(words: &str, theme: &Theme) -> El {
    text(words).font(tight(weighted(theme.text.subheading, SEMIBOLD))).color(theme.foreground)
}

fn still_trying(host: &str, design: &Design) -> El {
    let theme = &design.theme;
    let trying = row()
        .center_y()
        .gap(space(2.0))
        .child(sized_spinner("Trying again", ICON_SM, design))
        .child(text(format!("Still trying {host}")).font(theme.text.sm).color(theme.muted_foreground));
    col().center().gap(space(2.0)).child(heading("Can't reach the Kosmos server", theme)).child(trying)
}

fn local_failure(reason: &str, theme: &Theme) -> El {
    let why = text(reason).key("server-failure").font(theme.text.sm).color(theme.muted_foreground).wrap().align(Align::Center).max_w(REASON_WIDTH).role("alert");
    col().center().gap(space(2.0)).child(heading("Can't start the Kosmos server", theme)).child(why)
}
