use crate::address::server_urls;
use crate::connection::ServerConnection;
use crate::probe::answers;
use serde::{Deserialize, Serialize};
use std::fmt::Display;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use url::Url;

const CHOICE_FILE: &str = "remote-server.json";

/// A standing server on another machine, as the user names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteServer {
    /// `host`, `host:port` or a full `wss://` address.
    pub address: String,
    pub token: String,
}

type Local = Box<dyn Fn() -> Result<ServerConnection, String> + Send + Sync>;

/// Which server this app's windows use: the one on this machine, or a standing one elsewhere.
///
/// A remote server is someone else's to start, stop and update, so nothing is launched for it. The
/// environment (`KOSMOS_SERVER_URL`, `KOSMOS_SERVER_TOKEN`) names one for a single run; a choice
/// made in the app is kept for the next.
pub struct ServerChoice {
    data_dir: PathBuf,
    local: Local,
    connection: Mutex<ServerConnection>,
}

impl ServerChoice {
    /// `local` finds or starts the server on this machine; it is asked only when no remote one is named or kept.
    pub fn open<E: Display>(
        data_dir: impl Into<PathBuf>,
        env: impl Fn(&str) -> Option<String>,
        local: impl Fn() -> Result<ServerConnection, E> + Send + Sync + 'static,
    ) -> Result<Self, String> {
        let data_dir = data_dir.into();
        let local: Local = Box::new(move || local().map_err(|error| error.to_string()));
        let connection = match named(env).or_else(|| kept(&data_dir)) {
            Some(remote) => remote,
            None => local()?,
        };
        Ok(Self { data_dir, local, connection: Mutex::new(connection) })
    }

    pub fn connection(&self) -> ServerConnection {
        self.connection.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Moves to that server, or back to this machine with `None`. The error is why not, as the user is told it.
    pub fn choose(&self, remote: Option<RemoteServer>) -> Result<(), String> {
        let chosen = match remote {
            Some(remote) => self.move_to(&remote)?,
            None => self.move_home()?,
        };
        *self.connection.lock().unwrap_or_else(PoisonError::into_inner) = chosen;
        Ok(())
    }

    fn move_to(&self, remote: &RemoteServer) -> Result<ServerConnection, String> {
        let reached = reach(remote)
            .ok_or_else(|| format!("No Kosmos server answered at {} with that token.", remote.address.trim()))?;
        keep(&self.data_dir, &reached).map_err(|error| format!("The server couldn't be remembered: {error}."))?;
        Ok(reached)
    }

    fn move_home(&self) -> Result<ServerConnection, String> {
        forget(&self.data_dir);
        (self.local)()
    }
}

fn remote_connection(base: &str, token: &str) -> Option<ServerConnection> {
    let mut url = Url::parse(base).ok()?;
    url.query_pairs_mut().append_pair("token", token);
    Some(ServerConnection { url: url.into(), remote: true })
}

fn named(env: impl Fn(&str) -> Option<String>) -> Option<ServerConnection> {
    let base = server_urls(&env("KOSMOS_SERVER_URL")?).into_iter().next()?;
    remote_connection(&base, &env("KOSMOS_SERVER_TOKEN").unwrap_or_default())
}

/// The first of the addresses the typed one may mean where a server takes the token.
fn reach(remote: &RemoteServer) -> Option<ServerConnection> {
    server_urls(&remote.address)
        .iter()
        .filter_map(|base| remote_connection(base, remote.token.trim()))
        .find(|connection| answers(&connection.url))
}

#[derive(Serialize, Deserialize)]
struct Kept {
    url: String,
}

fn kept(data_dir: &Path) -> Option<ServerConnection> {
    let kept: Kept = serde_json::from_str(&fs::read_to_string(data_dir.join(CHOICE_FILE)).ok()?).ok()?;
    Url::parse(&kept.url).ok()?;
    Some(ServerConnection { url: kept.url, remote: true })
}

/// Written whole and private: the token is in the address.
fn keep(data_dir: &Path, connection: &ServerConnection) -> io::Result<()> {
    fs::create_dir_all(data_dir)?;
    let (path, pending) = (data_dir.join(CHOICE_FILE), data_dir.join(format!("{CHOICE_FILE}.pending")));
    let record = serde_json::to_string(&Kept { url: connection.url.clone() })?;
    let mut file = OpenOptions::new().write(true).create(true).truncate(true).mode(0o600).open(&pending)?;
    file.write_all(record.as_bytes())?;
    fs::rename(pending, path)
}

fn forget(data_dir: &Path) {
    // Nothing kept is nothing to forget.
    let _ = fs::remove_file(data_dir.join(CHOICE_FILE));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::os::unix::fs::PermissionsExt;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use tempfile::TempDir;
    use tungstenite::handshake::server::{ErrorResponse, Request, Response};
    use tungstenite::http::StatusCode;

    const TOKEN: &str = "s3cret";

    /// A plain WebSocket server on a loopback port that, like the real one, turns away an upgrade without its token.
    fn standing_server() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            for stream in listener.incoming() {
                // A caller trying TLS first sends what is no handshake at all.
                let _ = tungstenite::accept_hdr(stream.unwrap(), admit);
            }
        });
        port
    }

    fn admit(request: &Request, response: Response) -> Result<Response, ErrorResponse> {
        match request.uri().query() == Some(&format!("token={TOKEN}")) {
            true => Ok(response),
            false => Err(Response::builder().status(StatusCode::UNAUTHORIZED).body(None).unwrap()),
        }
    }

    fn local_connection() -> ServerConnection {
        ServerConnection { url: "ws://127.0.0.1:1/?token=local".into(), remote: false }
    }

    /// A data directory, and a choice over it whose local server only counts how often it is asked for.
    struct Home {
        dir: TempDir,
        local_asked: Arc<AtomicUsize>,
    }

    impl Home {
        fn new() -> Self {
            Self { dir: tempfile::tempdir().unwrap(), local_asked: Arc::new(AtomicUsize::new(0)) }
        }

        fn open(&self, env: &[(&str, &str)]) -> ServerChoice {
            let asked = Arc::clone(&self.local_asked);
            let local = move || {
                asked.fetch_add(1, Ordering::SeqCst);
                Ok::<_, String>(local_connection())
            };
            let lookup = |name: &str| env.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned());
            ServerChoice::open(self.dir.path(), lookup, local).unwrap()
        }

        fn local_asked(&self) -> usize {
            self.local_asked.load(Ordering::SeqCst)
        }

        fn kept_file(&self) -> PathBuf {
            self.dir.path().join(CHOICE_FILE)
        }
    }

    fn remote(address: String, token: &str) -> Option<RemoteServer> {
        Some(RemoteServer { address, token: token.into() })
    }

    #[test]
    fn uses_the_server_on_this_machine_when_no_other_is_named() {
        let home = Home::new();
        assert_eq!(home.open(&[]).connection(), local_connection());
    }

    #[test]
    fn the_environment_names_a_server_for_one_run_only() {
        let home = Home::new();
        let choice = home.open(&[("KOSMOS_SERVER_URL", "box"), ("KOSMOS_SERVER_TOKEN", "a b&c")]);
        assert_eq!(choice.connection(), ServerConnection { url: "wss://box:7717/?token=a+b%26c".into(), remote: true });
        assert_eq!(home.local_asked(), 0);
        assert!(!home.kept_file().exists());
        assert_eq!(home.open(&[("KOSMOS_SERVER_URL", "ftp://box")]).connection(), local_connection());
    }

    #[test]
    fn moves_to_a_server_that_answers_and_remembers_it_privately() {
        let home = Home::new();
        let port = standing_server();
        let choice = home.open(&[]);
        assert_eq!(choice.choose(remote(format!(" 127.0.0.1:{port} "), &format!(" {TOKEN} "))), Ok(()));
        let moved = ServerConnection { url: format!("ws://127.0.0.1:{port}/?token={TOKEN}"), remote: true };
        assert_eq!(choice.connection(), moved);
        assert_eq!(fs::metadata(home.kept_file()).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!home.dir.path().join(format!("{CHOICE_FILE}.pending")).exists());
        assert_eq!(home.open(&[]).connection(), moved);
        assert_eq!(home.local_asked(), 1);
    }

    #[test]
    fn stays_put_and_says_why_when_no_server_takes_the_token() {
        let home = Home::new();
        let port = standing_server();
        let choice = home.open(&[]);
        let refused = choice.choose(remote(format!(" 127.0.0.1:{port} "), "wrong"));
        assert_eq!(refused, Err(format!("No Kosmos server answered at 127.0.0.1:{port} with that token.")));
        let unusable = choice.choose(remote("not a host".into(), TOKEN));
        assert_eq!(unusable, Err("No Kosmos server answered at not a host with that token.".into()));
        assert_eq!(choice.connection(), local_connection());
        assert!(!home.kept_file().exists());
    }

    #[test]
    fn comes_back_to_this_machine_and_forgets_the_other() {
        let home = Home::new();
        let port = standing_server();
        let choice = home.open(&[]);
        choice.choose(remote(format!("ws://127.0.0.1:{port}"), TOKEN)).unwrap();
        assert_eq!(choice.choose(None), Ok(()));
        assert_eq!(choice.connection(), local_connection());
        assert!(!home.kept_file().exists());
        assert_eq!(home.local_asked(), 2);
    }

    #[test]
    fn a_kept_choice_that_is_no_address_is_passed_over() {
        let home = Home::new();
        fs::write(home.kept_file(), r#"{"url":"nowhere"}"#).unwrap();
        assert_eq!(home.open(&[]).connection(), local_connection());
        fs::write(home.kept_file(), r#"{"url":7}"#).unwrap();
        assert_eq!(home.open(&[]).connection(), local_connection());
    }
}
