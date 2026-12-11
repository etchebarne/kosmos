use crate::connection::ServerConnection;
use crate::launch::{LOG_FILE, ServerLaunch, launch};
use crate::probe::answers;
use crate::retirement::retire;
use crate::runtime_record::{process_of, read_runtime};
use kosmos_contracts::{SERVER_RUNTIME_FILE, ServerRuntime};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

const START: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(50);

#[derive(Debug)]
pub enum ConnectServerError {
    /// The server's entry file can't be read.
    Entry(PathBuf, io::Error),
    Launch(io::Error),
    /// Nothing answered in time; the path is the log that may say why.
    NotStarted(PathBuf),
}

impl fmt::Display for ConnectServerError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Entry(entry, error) => {
                write!(formatter, "The Kosmos server at {} can't be read: {error}.", entry.display())
            }
            Self::Launch(error) => write!(formatter, "The Kosmos server couldn't be started: {error}."),
            Self::NotStarted(log) => write!(formatter, "The Kosmos server didn't start; see {}.", log.display()),
        }
    }
}

impl std::error::Error for ConnectServerError {}

/// The server for a data directory: the one already running there, or a new one. It runs on its own,
/// not as this window's child, so agents keep working when the window closes and the next window
/// finds them still at it. A server left by another build is replaced, since it may speak another protocol.
pub fn connect_server(server: &ServerLaunch, data_dir: &Path) -> Result<ServerConnection, ConnectServerError> {
    let build = build_of(&server.entry).map_err(|error| ConnectServerError::Entry(server.entry.clone(), error))?;
    match reachable_server(data_dir) {
        Some(running) if running.build == build => return Ok(connection_to(&running)),
        Some(outdated) => process_of(&outdated).into_iter().for_each(retire),
        None => {}
    }
    launch(server, data_dir, &build).map_err(ConnectServerError::Launch)?;
    started(data_dir, START).map(|runtime| connection_to(&runtime))
}

fn connection_to(runtime: &ServerRuntime) -> ServerConnection {
    ServerConnection { url: format!("ws://127.0.0.1:{}/?token={}", runtime.port, runtime.token), remote: false }
}

/// Changes whenever the bundled server does: on an update, and on every rebuild while developing.
fn build_of(entry: &Path) -> io::Result<String> {
    let file = fs::metadata(entry)?;
    let modified_ms = file.modified()?.duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis());
    Ok(format!("{modified_ms}-{}", file.len()))
}

fn answering(data_dir: &Path) -> Option<ServerRuntime> {
    read_runtime(data_dir).filter(|runtime| answers(&connection_to(runtime).url))
}

/// The recorded server, if it answers; a record nothing answers for is cleared away.
fn reachable_server(data_dir: &Path) -> Option<ServerRuntime> {
    let running = answering(data_dir);
    if running.is_none() {
        // Most often there is no record to clear, which is as good.
        let _ = fs::remove_file(data_dir.join(SERVER_RUNTIME_FILE));
    }
    running
}

/// Whichever server ends up recorded: the one just started, or one another window started in the
/// same moment, which the new one stood down for.
fn started(data_dir: &Path, within: Duration) -> Result<ServerRuntime, ConnectServerError> {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if let Some(runtime) = answering(data_dir) {
            return Ok(runtime);
        }
        thread::sleep(POLL);
    }
    Err(ConnectServerError::NotStarted(data_dir.join(LOG_FILE)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustix::process::{Signal, getsid, kill_process, test_kill_process};
    use std::net::TcpListener;
    use tempfile::TempDir;

    /// Does what the server does for whoever starts it: listens, takes WebSocket handshakes, and
    /// records itself in the data directory until it is told to stop.
    const FAKE_SERVER: &str = r#"
const { createServer } = require("node:http");
const { createHash } = require("node:crypto");
const { writeFileSync, rmSync } = require("node:fs");
const { join } = require("node:path");
const record = join(process.env.KOSMOS_DATA_DIR, "server.json");
const server = createServer();
server.on("upgrade", (request, socket) => {
  const key = request.headers["sec-websocket-key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
  const accept = createHash("sha1").update(key).digest("base64");
  const headers = ["Upgrade: websocket", "Connection: Upgrade", `Sec-WebSocket-Accept: ${accept}`];
  socket.write(`HTTP/1.1 101 Switching Protocols\r\n${headers.join("\r\n")}\r\n\r\n`);
  socket.on("error", () => {});
});
server.listen(0, "127.0.0.1", () => {
  const { KOSMOS_SERVER_TOKEN: token, KOSMOS_SERVER_BUILD: build } = process.env;
  writeFileSync(record, JSON.stringify({ pid: process.pid, port: server.address().port, token, build }));
});
process.on("SIGTERM", () => {
  rmSync(record, { force: true });
  process.exit(0);
});
setTimeout(() => process.exit(1), 60000);
"#;

    /// A data directory and a server to start for it; whatever server it is left with is stopped at the end.
    struct Home {
        dir: TempDir,
        server: ServerLaunch,
    }

    impl Home {
        fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let entry = dir.path().join("fake-server.cjs");
            fs::write(&entry, FAKE_SERVER).unwrap();
            Self { dir, server: ServerLaunch { node: "node".into(), entry } }
        }

        fn data_dir(&self) -> PathBuf {
            self.dir.path().join("data")
        }

        fn connect(&self) -> ServerConnection {
            connect_server(&self.server, &self.data_dir()).unwrap()
        }

        fn recorded(&self) -> ServerRuntime {
            read_runtime(&self.data_dir()).unwrap()
        }

        /// Leaves the record of a server that is gone, naming this process so that harming it would show.
        fn record_stale(&self, port: u16) {
            let record = format!(r#"{{"pid":{},"port":{port},"token":"stale","build":"old"}}"#, std::process::id());
            fs::create_dir_all(self.data_dir()).unwrap();
            fs::write(self.data_dir().join(SERVER_RUNTIME_FILE), record).unwrap();
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            if let Some(process) = read_runtime(&self.data_dir()).and_then(|runtime| process_of(&runtime)) {
                let _ = kill_process(process, Signal::TERM);
            }
        }
    }

    fn unused_port() -> u16 {
        TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port()
    }

    #[test]
    fn starts_a_server_of_its_own_and_says_where_it_is() {
        let home = Home::new();
        let connection = home.connect();
        let runtime = home.recorded();
        assert_eq!(connection, connection_to(&runtime));
        assert_eq!(connection.url, format!("ws://127.0.0.1:{}/?token={}", runtime.port, runtime.token));
        assert!(!connection.remote);
        assert_eq!(runtime.token.len(), 64);
        assert_eq!(runtime.build, build_of(&home.server.entry).unwrap());
        assert_eq!(getsid(process_of(&runtime)), Ok(process_of(&runtime).unwrap()));
        assert!(home.data_dir().join(LOG_FILE).exists());
    }

    #[test]
    fn reuses_the_recorded_server_of_the_same_build() {
        let home = Home::new();
        let (first, started) = (home.connect(), home.recorded());
        assert_eq!(home.connect(), first);
        assert_eq!(home.recorded(), started);
    }

    #[test]
    fn retires_a_server_from_another_build_and_starts_its_own() {
        let home = Home::new();
        let (first, outdated) = (home.connect(), home.recorded());
        fs::write(&home.server.entry, format!("{FAKE_SERVER}// rebuilt")).unwrap();
        let second = home.connect();
        let replacement = home.recorded();
        assert_ne!(second, first);
        assert_ne!(replacement.pid, outdated.pid);
        assert_eq!(replacement.build, build_of(&home.server.entry).unwrap());
        assert!(test_kill_process(process_of(&outdated).unwrap()).is_err());
    }

    #[test]
    fn clears_a_record_nothing_answers_for() {
        let home = Home::new();
        home.record_stale(unused_port());
        assert_eq!(reachable_server(&home.data_dir()), None);
        assert!(!home.data_dir().join(SERVER_RUNTIME_FILE).exists());
    }

    #[test]
    fn starts_anew_over_a_stale_record_without_touching_the_process_it_names() {
        let home = Home::new();
        let stale_port = unused_port();
        home.record_stale(stale_port);
        home.connect();
        assert_ne!(home.recorded().port, u32::from(stale_port));
        assert_ne!(home.recorded().pid, std::process::id());
    }

    #[test]
    fn says_where_to_look_when_no_server_starts() {
        let home = Home::new();
        let error = started(&home.data_dir(), Duration::from_millis(120)).unwrap_err();
        let log = home.data_dir().join(LOG_FILE);
        assert_eq!(error.to_string(), format!("The Kosmos server didn't start; see {}.", log.display()));
    }

    #[test]
    fn fails_at_once_without_a_server_to_run() {
        let home = Home::new();
        let missing = ServerLaunch { node: "node".into(), entry: home.dir.path().join("nowhere.js") };
        assert!(matches!(connect_server(&missing, &home.data_dir()), Err(ConnectServerError::Entry(..))));
        let no_node = ServerLaunch { node: home.dir.path().join("no-node"), entry: home.server.entry.clone() };
        assert!(matches!(connect_server(&no_node, &home.data_dir()), Err(ConnectServerError::Launch(_))));
    }
}
