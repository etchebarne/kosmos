use kosmos_app::Kosmos;
use kosmos_app::stores::shell::SettingsSection;
use kosmos_app::stores::zoom;
use kosmos_design::components::{TITLE_BAR_HEIGHT, plain_title_bar, status_bar_icon, status_bar_item};
use kosmos_design::{Design, icons};
use rune::{Cx, El, KeyEvent, Tx, col};

use crate::status_bar::status_bar;

/// The whole window: which screen shows depends only on what the server has said so far.
pub fn view(state: &Kosmos, cx: &mut Cx<Kosmos>) -> El {
    zoom(state.zoom.factor, cx);
    let design = Design::current(state.appearance(), cx.system_dark());
    let mut layer = Vec::new();
    let body = match state.onboarding.completed {
        Some(true) => workspace_screen(state, cx, &design, &mut layer),
        _ => titled(setup_screen(state, cx, &design, &mut layer), cx, &design),
    };
    rune_kit::root(body.w_full().h_full().fill(design.theme.background), layer).on_paste_content(kosmos_composer::paste_unfocused)
}

/// Zooms the view, and the band the window keeps for its title bar with it, so the bar's row
/// isn't cut short. Zoomed out, the band keeps its height and the row is centered in it.
fn zoom(factor: f32, cx: &mut Cx<Kosmos>) {
    cx.zoom(factor);
    cx.titlebar_height(TITLE_BAR_HEIGHT * factor.max(1.0));
}

/// Every screen before the workspaces: the server not answering yet, the welcome, the agents' setup.
fn setup_screen(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    match state.onboarding.completed {
        Some(false) if !state.onboarding.welcomed => kosmos_settings::welcome_screen(state, cx, design, layer),
        Some(false) => kosmos_settings::onboarding_screen(state, cx, design, layer),
        _ => waiting_for_server(state, cx, design, layer),
    }
}

/// A screen with nothing of its own for the title bar still gets one, to hold the window by.
fn titled(screen: El, cx: &mut Cx<Kosmos>, design: &Design) -> El {
    col().key("titled").child(plain_title_bar(cx.chrome_insets(), design)).child(screen.grow(1.0).min_h(0.0).w_full())
}

/// Nothing shows until the server answers, unless it has kept everyone waiting long enough to say so.
fn waiting_for_server(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    if state.connection.waited || state.connection.failure.is_some() {
        return kosmos_settings::server_unreachable_screen(state, cx, design, layer);
    }
    col().key("waiting-for-server")
}

/// The app once set up: workspace tabs in the title bar, the one in view below, the status bar under it.
fn workspace_screen(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> El {
    let bar = kosmos_workspace::workspace_bar(state, cx, design, layer);
    let area = kosmos_workspace::workspace_area(state, cx, design, layer);
    let main = col().key("main").role("main").grow(1.0).min_h(0.0).w_full().clip_soft(0.0).border_sides([1.0, 0.0, 0.0, 0.0], design.theme.border).child(area);
    let status = status_bar(status_start(state, cx, design, layer), status_end(state, cx, design, layer), design);
    kosmos_settings::settings_dialog(state, cx, design, layer);
    kosmos_workspace::dialogs(state, cx, design, layer);
    kosmos_agents_ui::job_dialog(state, cx, design, layer);
    kosmos_chat::picture_viewer(state, cx, design, layer);
    col().key("workspace-screen").child(bar).child(main).child(status)
}

fn status_start(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> Vec<El> {
    let settings = status_bar_item("open-settings")
        .label("Settings")
        .child(status_bar_icon(&icons::SETTINGS, &design.theme))
        .on_press(|state: &mut Kosmos| state.shell.open_settings(SettingsSection::Appearance))
        .build(design);
    vec![settings, kosmos_usage::usage_status_area(state, cx, design, layer)]
}

fn status_end(state: &Kosmos, cx: &mut Cx<Kosmos>, design: &Design, layer: &mut Vec<El>) -> Vec<El> {
    let job = kosmos_agents_ui::running_job_item(state, cx, design, layer);
    let connection = kosmos_settings::connection_item(state, cx, design, layer);
    job.into_iter().chain(connection).collect()
}

/// Ctrl+, opens the settings, where they were last left.
pub fn on_shortcut(state: &mut Kosmos, event: &KeyEvent, _tx: &mut Tx) -> bool {
    let opens_settings = state.onboarding.completed == Some(true) && event.is_command(',') && !event.mods.alt && !event.mods.shift;
    if opens_settings {
        state.shell.settings_open = true;
    }
    opens_settings
}

/// Ctrl + and Ctrl − zoom the whole window as a browser zooms a page, and Ctrl 0 puts it back.
/// Shift is let through, since `+` sits over `=` on most keyboards.
pub fn on_zoom_key(state: &mut Kosmos, event: &KeyEvent, _tx: &mut Tx) -> bool {
    if event.mods.alt {
        return false;
    }
    let change: fn(&mut Kosmos) = if event.is_command('=') || event.is_command('+') {
        zoom::zoom_in
    } else if event.is_command('-') || event.is_command('_') {
        zoom::zoom_out
    } else if event.is_command('0') {
        zoom::reset
    } else {
        return false;
    };
    change(state);
    true
}
