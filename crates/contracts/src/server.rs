use serde::{Deserialize, Serialize};

use crate::method::{NoParams, define_method};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerInfo {
    pub version: String,
    /// An ISO 8601 datetime.
    pub started_at: String,
}

define_method!(ServerInfoMethod, "server.info", NoParams => ServerInfo);

/// The file, in the data directory, where a running server says how to reach it.
pub const SERVER_RUNTIME_FILE: &str = "server.json";

/// A running server, as it records itself once it accepts connections. The server outlives the
/// window that started it, so the next window finds it here instead of starting another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerRuntime {
    pub pid: u32,
    pub port: u32,
    pub token: String,
    /// Which build of the server this is; a window from another build replaces it.
    pub build: String,
}
