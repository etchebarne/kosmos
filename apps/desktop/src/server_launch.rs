use std::env;
use std::path::PathBuf;

use kosmos_server_link::ServerLaunch;

/// The server's source, run as it is: Node strips its types. A packaged app names its own copy.
const DEV_ENTRY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../server/src/main.ts");

/// How this machine's server is started: `KOSMOS_NODE` and `KOSMOS_SERVER_ENTRY`, or `node` on the
/// PATH and the server in this checkout.
pub fn server_launch() -> ServerLaunch {
    ServerLaunch { node: path_from("KOSMOS_NODE", "node"), entry: path_from("KOSMOS_SERVER_ENTRY", DEV_ENTRY) }
}

fn path_from(variable: &str, fallback: &str) -> PathBuf {
    env::var_os(variable).map(PathBuf::from).unwrap_or_else(|| PathBuf::from(fallback))
}
