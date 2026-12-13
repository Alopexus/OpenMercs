use std::path::PathBuf;

/// The user's data directory, for the save slots: `APPDATA` on Windows,
/// `XDG_DATA_HOME` or `~/.local/share` elsewhere.
pub(crate) fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = env_path("APPDATA") {
        return Some(dir);
    }
    if let Some(dir) = env_path("XDG_DATA_HOME") {
        return Some(dir);
    }
    env_path("HOME").map(|home| home.join(".local").join("share"))
}

/// A path from the environment, where the variable is set **and not empty**.
/// An empty one is an empty path, and everything joined to that lands in
/// whatever directory the game was started from.
pub(crate) fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}
