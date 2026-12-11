use std::time::Duration;

use kosmos_server_link::ServerConnection;
use rune::Tx;

use crate::{Kosmos, Timer};

/// How long a server may take to answer before the wait is worth mentioning.
const PATIENCE: Duration = Duration::from_millis(2_500);

#[derive(Debug, Default)]
pub struct ConnectionStore {
    /// None until the server is found.
    pub connection: Option<ServerConnection>,
    pub connected: bool,
    /// The server has stayed out of reach long enough to say so.
    pub waited: bool,
    /// Why no server could be found or started on this machine.
    pub failure: Option<String>,
}

/// The server's address as a person would say it: no scheme, no token.
pub fn server_host(connection: &ServerConnection) -> String {
    let after_scheme = connection.url.split_once("://").map_or(connection.url.as_str(), |(_, rest)| rest);
    after_scheme.split(['/', '?']).next().unwrap_or(after_scheme).to_owned()
}

pub(crate) fn set_connected(state: &mut Kosmos, tx: &mut Tx, connected: bool) {
    state.connection.connected = connected;
    if connected {
        state.connection.waited = false;
        state.timers.cancel(Timer::ServerPatience, tx);
    } else {
        await_server(state, tx);
    }
}

pub(crate) fn await_server(state: &mut Kosmos, tx: &mut Tx) {
    if !state.connection.connected && !state.timers.is_armed(Timer::ServerPatience) {
        state.timers.arm(Timer::ServerPatience, PATIENCE, |state, _| state.connection.waited = !state.connection.connected, tx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_is_the_address_without_scheme_or_token() {
        let connection = ServerConnection { url: "wss://box.example:7717/?token=secret".into(), remote: true };
        assert_eq!(server_host(&connection), "box.example:7717");
    }
}
