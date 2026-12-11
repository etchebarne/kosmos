use kosmos_rpc::connect_websocket;
use std::time::Duration;

const PROBE: Duration = Duration::from_secs(2);

/// Whether a server takes a connection there with the token in the address, which nothing else on that port would.
pub fn answers(url: &str) -> bool {
    connect_websocket(url, PROBE).map(|connection| connection.close()).is_ok()
}
