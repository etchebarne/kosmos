use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde::de::DeserializeOwned;

/// What this client remembers on its own disk, one JSON file per thing, under `<dataDir>/client`.
/// The server owns everything that matters; these only spare a flash of defaults or a lost draft.
fn file(data_dir: &Path, name: &str) -> PathBuf {
    data_dir.join("client").join(format!("{name}.json"))
}

/// The copy kept under `name`, or None when there is none or it no longer fits.
pub fn read<Kept: DeserializeOwned>(data_dir: &Path, name: &str) -> Option<Kept> {
    serde_json::from_slice(&fs::read(file(data_dir, name)).ok()?).ok()
}

/// Keeps `value` under `name`, off the UI thread: a frame never waits on the disk.
pub fn keep<Kept: Serialize>(data_dir: &Path, name: &str, value: &Kept) {
    let Ok(json) = serde_json::to_vec(value) else { return };
    let path = file(data_dir, name);
    std::thread::spawn(move || write_whole(&path, &json));
}

/// Written beside and renamed over, so a crash mid-write leaves the last copy intact.
fn write_whole(path: &Path, json: &[u8]) {
    let pending = path.with_extension("json.pending");
    let written = path.parent().map_or(Ok(()), fs::create_dir_all).and_then(|()| fs::write(&pending, json));
    if written.is_ok() {
        drop(fs::rename(&pending, path));
    }
}
