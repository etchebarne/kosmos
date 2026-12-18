//! The Kosmos window. Everything it shows comes from the feature crates; this crate only puts
//! them together, starts the line to the server and hands the window's events to whoever owns them.

mod data_dir;
mod screen;
mod server_launch;
mod status_bar;

use kosmos_app::{Kosmos, ServerConfig, kosmos, local_copy, server};
use kosmos_contracts::{Settings, default_settings};
use kosmos_design::components::TITLE_BAR_HEIGHT;
use kosmos_design::fonts;
use rune::{App, AppSpec, KeyEvent, Titlebar, Tx};

/// Dev builds get their own identity, so their state never touches an installed Kosmos.
const APP_NAME: &str = if cfg!(debug_assertions) { "Kosmos Dev" } else { "Kosmos" };
const WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);

/// Shortcuts are taken before the focused field sees the key, so typing never swallows them.
fn on_key_capture(state: &mut Kosmos, event: &KeyEvent, tx: &mut Tx) -> bool {
    screen::on_zoom_key(state, event, tx)
        || kosmos_composer::key_capture(state, event, tx)
        || screen::on_shortcut(state, event, tx)
        || kosmos_workspace::on_shortcut(state, event, tx)
}

/// Whatever window-level owner a focus change concerns: the app's stores, then the composer.
fn on_focus(state: &mut Kosmos, focused: bool, tx: &mut Tx) {
    kosmos::window_focus_changed(state, focused, tx);
    kosmos_composer::window_focus_changed(state, focused, tx);
}

/// Timers and an opened picture's glide first, then the window follows whatever appearance they or the server left behind.
fn poll(state: &mut Kosmos, now: f64, tx: &mut Tx) -> bool {
    let changed = kosmos::poll(state, now, tx) | kosmos_chat::poll(state, now, tx);
    kosmos_settings::apply_appearance(state, tx);
    changed
}

fn main() {
    let data_dir = data_dir::data_dir(APP_NAME);
    let remembered: Settings = local_copy::read(&data_dir, "settings").unwrap_or_else(default_settings);
    let config = ServerConfig { data_dir: data_dir.clone(), launch: server_launch::server_launch() };
    let spec = AppSpec {
        fonts: fonts::FONTS,
        families: fonts::families(remembered.appearance.font),
        poll: Some(poll),
        on_key: Some(kosmos_composer::type_to_focus),
        min_size: Some((640.0, 480.0)),
        ..AppSpec::new(APP_NAME, WINDOW_SIZE, Kosmos::default, screen::view)
    };
    let app = App::new(spec)
        .titlebar(Titlebar::new(TITLE_BAR_HEIGHT))
        .modifier_keys()
        .on_focus(on_focus)
        .on_key_capture(on_key_capture);
    let handle = app.handle();
    app.init(move || Kosmos::remembering(data_dir))
        .on_ready(move |_| {
            let (handle, config) = (handle.clone(), config.clone());
            handle.clone().update(move |state, _| server::start(state, handle, config));
        })
        .run();
}
