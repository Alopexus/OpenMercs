use std::path::PathBuf;

/// The user's data directory, for the save slots: `APPDATA` on Windows,
/// `XDG_DATA_HOME` or `~/.local/share` elsewhere.
pub(crate) fn data_dir() -> Option<PathBuf> {
    data_dir_in(&env_path)
}

/// [`data_dir`] from the variables `var` gives (a test's own, not the
/// process's).
pub(crate) fn data_dir_in(var: &dyn Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    if let Some(dir) = var("APPDATA") {
        return Some(dir);
    }
    if let Some(dir) = var("XDG_DATA_HOME") {
        return Some(dir);
    }
    var("HOME").map(|home| home.join(".local").join("share"))
}

/// A path from the environment, where the variable is set **and not empty**.
/// An empty one is an empty path, and everything joined to that lands in
/// whatever directory the game was started from.
pub(crate) fn env_path(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// **The folders Android's start-up gives the client** (`android::set_paths`)
/// in the app's internal storage `internal` (`/data/user/0/<package>/files`),
/// each set unless the environment already has it: `HOME`, `XDG_DATA_HOME`
/// (the saves, the settings, the controls and the saved designs, all under
/// its `Mercs` folder) and `TMPDIR`. All three are the app's own, the only
/// storage it may write without asking.
#[cfg(any(test, target_os = "android"))]
#[cfg_attr(test, allow(dead_code))] // The launcher's tests include this file too.
pub(crate) fn android_defaults(internal: &std::path::Path) -> [(&'static str, PathBuf); 3] {
    [
        ("HOME", internal.to_path_buf()),
        ("XDG_DATA_HOME", internal.join("data")),
        ("TMPDIR", internal.join("tmp")),
    ]
}
