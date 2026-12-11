use std::env;
use std::path::PathBuf;

/// Where the app and the server it starts keep their state: `KOSMOS_DATA_DIR`, or the folder the
/// Electron app used (its `userData`), so an existing install keeps its database and settings.
pub fn data_dir(app_name: &str) -> PathBuf {
    env::var_os("KOSMOS_DATA_DIR").map(PathBuf::from).unwrap_or_else(|| user_config_dir().join(app_name))
}

fn home() -> PathBuf {
    env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn user_config_dir() -> PathBuf {
    home().join("Library").join("Application Support")
}

#[cfg(not(target_os = "macos"))]
fn user_config_dir() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config"))
}
