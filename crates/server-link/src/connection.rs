/// Where the client reaches the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConnection {
    pub url: String,
    /// Whether the server runs on another machine, where this one's folder dialog and file paths mean nothing.
    pub remote: bool,
}
