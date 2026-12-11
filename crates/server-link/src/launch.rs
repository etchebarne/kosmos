use crate::session::spawn_leading_session;
use std::fmt::Write;
use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

pub(crate) const LOG_FILE: &str = "server.log";
/// The log starts over past this, so it never grows without bound.
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

/// How to run the server: `node <entry>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerLaunch {
    /// A Node that runs TypeScript as it is (22.18 or later).
    pub node: PathBuf,
    pub entry: PathBuf,
}

/// Starts a server for the data directory, on its own: its own session and no pipes back here, so
/// it neither dies with this process nor chokes on a closed one.
pub(crate) fn launch(server: &ServerLaunch, data_dir: &Path, build: &str) -> io::Result<()> {
    fs::create_dir_all(data_dir)?;
    let mut command = Command::new(&server.node);
    command
        .arg(&server.entry)
        .env("KOSMOS_SERVER_TOKEN", new_token()?)
        .env("KOSMOS_DATA_DIR", data_dir)
        .env("KOSMOS_SERVER_BUILD", build)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(open_log(&data_dir.join(LOG_FILE))?);
    let mut child = spawn_leading_session(&mut command)?;
    // Until its exit is collected a stopped server still answers signals, and would look alive to `retire`.
    thread::spawn(move || child.wait());
    Ok(())
}

fn new_token() -> io::Result<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes)?;
    Ok(hex(&bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
        // Writing to a String can't fail.
        let _ = write!(text, "{byte:02x}");
        text
    })
}

fn open_log(path: &Path) -> io::Result<File> {
    let log = OpenOptions::new().append(true).create(true).open(path)?;
    if log.metadata()?.len() > MAX_LOG_BYTES {
        log.set_len(0)?;
    }
    Ok(log)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_32_random_bytes_in_hex() {
        let (one, other) = (new_token().unwrap(), new_token().unwrap());
        assert_eq!(one.len(), 64);
        assert!(one.bytes().all(|digit| digit.is_ascii_hexdigit()));
        assert_ne!(one, other);
        assert_eq!(hex(&[0, 10, 255]), "000aff");
    }

    #[test]
    fn the_log_starts_over_once_it_is_too_long() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(LOG_FILE);
        fs::write(&path, vec![b'.'; MAX_LOG_BYTES as usize]).unwrap();
        assert_eq!(open_log(&path).unwrap().metadata().unwrap().len(), MAX_LOG_BYTES);
        fs::write(&path, vec![b'.'; MAX_LOG_BYTES as usize + 1]).unwrap();
        assert_eq!(open_log(&path).unwrap().metadata().unwrap().len(), 0);
    }
}
