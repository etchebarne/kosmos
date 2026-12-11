//! Which other machine the app is working on, and whether it can be reached.

use kosmos_app::Kosmos;
use kosmos_app::stores::connection::{ConnectionStore, server_host};
use kosmos_app::stores::shell::SettingsSection;
use kosmos_design::components::spinner::sized_spinner;
use kosmos_design::components::{status_bar_icon, status_bar_item, status_bar_text};
use kosmos_design::spacing::ICON_XS;
use kosmos_design::{Design, icons};
use rune::El;

/// What the status bar says about the server; None on this computer's own server while it answers.
#[derive(Debug, PartialEq, Eq)]
pub enum ConnectionNotice {
    Remote(String),
    Reconnecting,
}

pub fn connection_notice(connection: &ConnectionStore) -> Option<ConnectionNotice> {
    let server = connection.connection.as_ref()?;
    match (connection.connected, server.remote) {
        (true, false) => None,
        (true, true) => Some(ConnectionNotice::Remote(server_host(server))),
        (false, _) => Some(ConnectionNotice::Reconnecting),
    }
}

pub fn connection_item(state: &Kosmos, design: &Design) -> Option<El> {
    let theme = &design.theme;
    let (glyph, words) = match connection_notice(&state.connection)? {
        ConnectionNotice::Remote(host) => (status_bar_icon(&icons::SERVER, theme), host),
        ConnectionNotice::Reconnecting => (sized_spinner("Reconnecting", ICON_XS, design), "Reconnecting…".to_owned()),
    };
    let item = status_bar_item("connection-item")
        .child(glyph)
        .child(status_bar_text(words, theme).truncate())
        .on_press(|state: &mut Kosmos| state.shell.open_settings(SettingsSection::Server));
    Some(item.build(design))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kosmos_server_link::ServerConnection;

    fn store(remote: bool, connected: bool) -> ConnectionStore {
        let url = if remote { "wss://box.example:7717/?token=secret" } else { "ws://127.0.0.1:4100/?token=secret" };
        ConnectionStore { connection: Some(ServerConnection { url: url.into(), remote }), connected, ..ConnectionStore::default() }
    }

    #[test]
    fn nothing_shows_before_a_server_is_found() {
        assert_eq!(connection_notice(&ConnectionStore::default()), None);
    }

    #[test]
    fn this_computers_server_is_only_mentioned_while_it_is_out_of_reach() {
        assert_eq!(connection_notice(&store(false, true)), None);
        assert_eq!(connection_notice(&store(false, false)), Some(ConnectionNotice::Reconnecting));
    }

    #[test]
    fn a_remote_server_is_named_and_says_when_it_is_reconnecting() {
        assert_eq!(connection_notice(&store(true, true)), Some(ConnectionNotice::Remote("box.example:7717".into())));
        assert_eq!(connection_notice(&store(true, false)), Some(ConnectionNotice::Reconnecting));
    }
}
