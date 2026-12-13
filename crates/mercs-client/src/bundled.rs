//! **What a copied build carries beside it** (the owner's Q18 of stage 10:
//! "We'll want to bundle the shell's rooms assets properly. they're required
//! by the exe."; B15, ADR 0083's amendment).
//!
//! The client reads a few folders of the project's own files at run time:
//! the remade Mechs ([`REMAKE`], B14's), the shell's rooms
//! ([`SHELL_ROOMS`]), the shell's music ([`SHELL_MUSIC`]), the remade
//! mission soundtrack ([`SOUNDTRACK`]), the project's own sounds
//! ([`SOUNDS`]), the remade world packages ([`WORLD_PACKAGES`]) and the
//! planet profiles ([`IA_SHEETS`]). Each is found in the same order,
//! [`Bundle::root`]'s: its lever where set and not empty, taken as given;
//! else a folder of its name beside the running executable; else the build
//! tree's copy, baked in at compile time. So a build copied with its
//! folders beside it (`tools/package-client.ps1`) needs no source tree and
//! no launcher. Each says where it found its folder once, and again only if
//! the answer changes.
//!
//! Nothing else the client reads comes from the source tree: shaders,
//! fonts, the title's planes and the HUD's art are compiled in; the
//! original's files come from the player's install (`MERCS_PRJ`, its `SMK`
//! folder); the Smacker helper is found beside the executable
//! (`crate::media::native::helper`); the shipped textures are
//! `texture-cache-bc7` beside it (ADR 0047); saves and caches live in the
//! user's folders.
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// One folder a copied build carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bundle {
    /// Its name in the log.
    pub what: &'static str,
    /// The lever that names another copy.
    pub lever: &'static str,
    /// Its folder's name beside the executable.
    pub beside: &'static str,
    /// Its folder in the source tree, from the workspace's root.
    pub tree: &'static str,
}

/// The remade Mechs (ADR 0043, B14's `crate::remake::root`).
pub const REMAKE: Bundle = Bundle {
    what: "remake",
    lever: "MERCS_REMAKE",
    beside: "remake",
    tree: "assets/remake",
};

/// The shell's rooms (`crate::shell_environment`): each room's `runtime`
/// folder, the exact authored package.
pub const SHELL_ROOMS: Bundle = Bundle {
    what: "shell rooms",
    lever: "MERCS_SHELL_ASSETS",
    beside: "shell-environments",
    tree: "assets/shell-environments",
};

/// The shell's music (ADR 0030, `crate::music::Library::discover`).
pub const SHELL_MUSIC: Bundle = Bundle {
    what: "shell music",
    lever: "MERCS_SHELL_MUSIC",
    beside: "shell-music",
    tree: "assets/shell-music",
};

/// The remade mission soundtrack (`crate::music::mission::remade_library`).
pub const SOUNDTRACK: Bundle = Bundle {
    what: "mission soundtrack",
    lever: "MERCS_MISSION_MUSIC",
    beside: "soundtrack",
    tree: "assets/soundtrack",
};

/// The project's own sounds, the owner's: the thunder
/// (`crate::falls::thunder::directory`) and the tree fall
/// (`crate::dressing::fall_sound`, item 10). The thunder had a folder of
/// its own, `assets/thunder` with `MERCS_THUNDER_SOUNDS`, until the owner
/// moved it here (2026-10-25: "We should probably move the thunder sound
/// effects into the sounds directory as well.").
pub const SOUNDS: Bundle = Bundle {
    what: "sounds",
    lever: "MERCS_SOUNDS",
    beside: "sounds",
    tree: "assets/sounds",
};

/// The remade world packages (ADR 0049, `crate::world_assets::roots`). Its
/// lever is a list, read there; beside the executable it is one package
/// root, or a folder of package roots read in their names' order.
pub const WORLD_PACKAGES: Bundle = Bundle {
    what: "world packages",
    lever: "MERCS_WORLD_ASSETS_DIR",
    beside: "world-packages",
    tree: "imports/remake/world/packages",
};

/// Approved Instant Action profiles. A review root can supply additional classes.
pub const IA_SHEETS: Bundle = Bundle {
    what: "Instant Action sheets",
    lever: "MERCS_INSTANT_ACTION_SHEETS",
    beside: "ia-sheets",
    tree: "assets/ia-sheets",
};

/// Every folder a copied build carries, in the packaging's order.
#[cfg_attr(not(test), allow(dead_code))]
pub const ALL: [Bundle; 7] = [
    REMAKE,
    SHELL_ROOMS,
    SHELL_MUSIC,
    SOUNDTRACK,
    SOUNDS,
    WORLD_PACKAGES,
    IA_SHEETS,
];

/// Where [`Bundle::root`] found a folder, in the order it asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootFrom {
    /// The lever: taken as given.
    Lever,
    /// The folder beside the running executable.
    BesideExe,
    /// The build tree's, baked in at compile time.
    BuildTree,
    /// None of them: the build tree's path, which is gone.
    Nowhere,
}

/// **The app's folder for what a copied build carries beside it**, on
/// Android (phase C, the owner's word of 2026-11-29): `files/bundled` in the
/// app's internal storage, set by `crate::android` before the client's
/// `main`, filled by `tools/android/push-bundled.sh`. There the running
/// executable is the system's `app_process64`, and nothing is beside it.
#[cfg(target_os = "android")]
static ANDROID_FOLDER: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();

/// Names [`ANDROID_FOLDER`]; the first call holds.
#[cfg(target_os = "android")]
pub fn set_android_folder(folder: PathBuf) {
    let _ = ANDROID_FOLDER.set(folder);
}

/// **The executable whose folder holds the bundled folders**: the running
/// one (on Android, a name inside `ANDROID_FOLDER`, so the order's second
/// step looks there).
#[cfg(not(target_os = "android"))]
#[must_use]
pub fn launch_exe() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

/// **The executable whose folder holds the bundled folders**: on Android a
/// name inside [`ANDROID_FOLDER`], so the order's second step looks there.
#[cfg(target_os = "android")]
#[must_use]
pub fn launch_exe() -> Option<PathBuf> {
    ANDROID_FOLDER
        .get()
        .map(|folder| folder.join("mercs-client"))
}

/// How the log names the order's second step.
pub const BESIDE_WORDS: &str = if cfg!(target_os = "android") {
    "from the app's bundled folder"
} else {
    "from beside the executable"
};

/// Keep review output separate from the installed program. A packaged client
/// has no checkout and must not embed the builder's absolute path.
pub(crate) fn review_output(name: &str) -> PathBuf {
    if option_env!("OPENMERCS_PACKAGED").is_some() {
        return std::env::temp_dir()
            .join(format!("openmercs-review-{}", std::process::id()))
            .join(name);
    }
    workspace().join("out").join(name)
}

/// The workspace's root as it was built, without `..` in it.
fn workspace() -> PathBuf {
    if option_env!("OPENMERCS_PACKAGED").is_some() {
        return launch_exe()
            .and_then(|p| p.parent().map(Path::to_owned))
            .unwrap_or_default();
    }
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest
        .parent()
        .and_then(Path::parent)
        .map_or_else(|| manifest.join("../.."), Path::to_path_buf)
}

/// The order, from its inputs: `lever` where set and not empty, else
/// `beside` beside `exe` where that is a folder, else `built`, which is
/// [`RootFrom::Nowhere`] when it is not a folder either.
#[must_use]
pub fn root_from(
    lever: Option<OsString>,
    exe: Option<&Path>,
    beside: &str,
    built: PathBuf,
) -> (PathBuf, RootFrom) {
    if let Some(dir) = lever.filter(|v| !v.is_empty()) {
        return (PathBuf::from(dir), RootFrom::Lever);
    }
    if let Some(dir) = exe
        .and_then(Path::parent)
        .map(|dir| dir.join(beside))
        .filter(|dir| dir.is_dir())
    {
        return (dir, RootFrom::BesideExe);
    }
    if built.is_dir() {
        (built, RootFrom::BuildTree)
    } else {
        (built, RootFrom::Nowhere)
    }
}

impl Bundle {
    /// The build tree's copy, baked in at compile time.
    #[must_use]
    pub fn built(&self) -> PathBuf {
        workspace().join(self.tree)
    }

    /// **Where this folder is**: its lever where set and not empty, else
    /// the folder beside the running executable, else the build tree's.
    /// Says which once, and again whenever the answer changes.
    #[must_use]
    pub fn root(&self) -> PathBuf {
        self.root_with(std::env::var_os(self.lever)).0
    }

    /// [`Bundle::root`] with the lever's value given: `None` for a caller
    /// that reads its lever itself ([`WORLD_PACKAGES`]' list).
    #[must_use]
    pub fn root_with(&self, lever: Option<OsString>) -> (PathBuf, RootFrom) {
        let exe = launch_exe();
        let (path, from) = root_from(lever, exe.as_deref(), self.beside, self.built());
        static SAID: Mutex<BTreeMap<&'static str, PathBuf>> = Mutex::new(BTreeMap::new());
        let mut said = SAID.lock().unwrap_or_else(|e| e.into_inner());
        if said.get(self.what) != Some(&path) {
            println!("{}", self.line(&path, from, exe.as_deref()));
            said.insert(self.what, path.clone());
        }
        (path, from)
    }

    /// The log line saying where a folder was found.
    #[must_use]
    pub fn line(&self, path: &Path, from: RootFrom, exe: Option<&Path>) -> String {
        let beside = exe.and_then(Path::parent).map_or_else(
            || self.beside.to_owned(),
            |dir| dir.join(self.beside).display().to_string(),
        );
        let (what, lever) = (self.what, self.lever);
        match from {
            RootFrom::Lever => format!("bundled: {what} from {lever}, {}", path.display()),
            RootFrom::BesideExe => format!("bundled: {what} {BESIDE_WORDS}, {}", path.display()),
            RootFrom::BuildTree => format!(
                "bundled: {what} from the build tree, {} ({lever} unset, no {beside})",
                path.display()
            ),
            RootFrom::Nowhere => format!(
                "bundled: {what} not found ({lever} unset, no {beside}, the build tree's {} gone)",
                path.display()
            ),
        }
    }
}

/// **The package roots in a folder beside the executable**
/// ([`WORLD_PACKAGES`]): the folder itself where it, or a folder directly
/// in it, holds a package (`model.glb`); else each folder in it, in their
/// names' order, so several roots copied in as `1-...`, `2-...` keep the
/// order `MERCS_WORLD_ASSETS_DIR` gave them (the first package of a name
/// and key wins).
#[must_use]
pub fn package_roots(folder: &Path) -> Vec<PathBuf> {
    let holds = |dir: &Path| dir.join("model.glb").is_file();
    let mut children: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| {
            entries
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_dir())
                .collect()
        })
        .unwrap_or_default();
    if holds(folder) || children.iter().any(|c| holds(c)) || children.is_empty() {
        return vec![folder.to_path_buf()];
    }
    children.sort();
    children
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mercs-bundled-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// **The order**: the lever, then beside the executable, then the build
    /// tree; an empty lever counts as unset, a file of the folder's name
    /// beside the executable does not count, and a build tree that is gone
    /// says so.
    #[test]
    fn a_folder_is_the_levers_then_beside_the_executable_then_the_build_trees() {
        let dir = scratch("order");
        let exe = dir.join("bin").join("mercs-client.exe");
        let built = dir.join("tree").join("assets").join("sounds");
        std::fs::create_dir_all(&built).unwrap();
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        let beside = exe.parent().unwrap().join(SOUNDS.beside);
        let lever = Some(OsString::from("D:/elsewhere"));

        assert_eq!(
            root_from(lever.clone(), Some(&exe), SOUNDS.beside, built.clone()),
            (PathBuf::from("D:/elsewhere"), RootFrom::Lever)
        );
        assert_eq!(
            root_from(
                Some(OsString::new()),
                Some(&exe),
                SOUNDS.beside,
                built.clone()
            ),
            (built.clone(), RootFrom::BuildTree)
        );
        std::fs::write(&beside, b"a file, not a folder").unwrap();
        assert_eq!(
            root_from(None, Some(&exe), SOUNDS.beside, built.clone()),
            (built.clone(), RootFrom::BuildTree)
        );
        std::fs::remove_file(&beside).unwrap();
        std::fs::create_dir_all(&beside).unwrap();
        assert_eq!(
            root_from(None, Some(&exe), SOUNDS.beside, built.clone()),
            (beside.clone(), RootFrom::BesideExe)
        );
        assert_eq!(
            root_from(lever, Some(&exe), SOUNDS.beside, built.clone()),
            (PathBuf::from("D:/elsewhere"), RootFrom::Lever)
        );
        std::fs::remove_dir_all(&beside).unwrap();
        std::fs::remove_dir_all(&built).unwrap();
        assert_eq!(
            root_from(None, Some(&exe), SOUNDS.beside, built.clone()),
            (built.clone(), RootFrom::Nowhere)
        );
        assert_eq!(
            root_from(None, None, SOUNDS.beside, built.clone()),
            (built.clone(), RootFrom::Nowhere)
        );
        let line = SOUNDS.line(&built, RootFrom::Nowhere, Some(&exe));
        assert!(line.starts_with("bundled: sounds not found (MERCS_SOUNDS unset, no "));
        assert!(line.ends_with("gone)"), "{line}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// **Each folder's name beside the executable is its folder's name in
    /// the tree**, except the world packages', whose tree folder is
    /// `imports/remake/world/packages`; and B14's lookup is this one.
    #[test]
    fn every_folder_is_named_as_the_packaging_copies_it() {
        for bundle in ALL {
            assert!(bundle.lever.starts_with("MERCS_"), "{bundle:?}");
            if bundle != WORLD_PACKAGES {
                assert_eq!(
                    Path::new(bundle.tree).file_name().unwrap(),
                    bundle.beside,
                    "{bundle:?}"
                );
            }
            assert!(!bundle.built().to_string_lossy().contains(".."));
        }
        assert_eq!(REMAKE.beside, crate::remake::BESIDE_EXE);
        assert_eq!(SOUNDTRACK.lever, crate::music::mission::REMADE_LEVER);
        assert_eq!(SOUNDS.lever, crate::falls::thunder::DIRECTORY_LEVER);
        assert_eq!(WORLD_PACKAGES.lever, crate::world_assets::DIR_LEVER);
        let names: std::collections::BTreeSet<&str> = ALL.iter().map(|b| b.beside).collect();
        assert_eq!(names.len(), ALL.len());
    }

    /// **A world packages folder beside the executable**: one root where it
    /// or a folder in it holds a package, else each folder in it, in their
    /// names' order.
    #[test]
    fn world_packages_beside_the_executable_keep_their_roots_order() {
        let dir = scratch("world");
        let flat = dir.join("flat");
        std::fs::create_dir_all(flat.join("sig2b-0123")).unwrap();
        std::fs::write(flat.join("sig2b-0123").join("model.glb"), b"glb").unwrap();
        assert_eq!(package_roots(&flat), vec![flat.clone()]);

        let nested = dir.join("nested");
        for root in ["2-lods", "1-lods-sig2", "3-spa"] {
            std::fs::create_dir_all(nested.join(root).join("p-00")).unwrap();
            std::fs::write(nested.join(root).join("p-00").join("model.glb"), b"glb").unwrap();
        }
        assert_eq!(
            package_roots(&nested),
            vec![
                nested.join("1-lods-sig2"),
                nested.join("2-lods"),
                nested.join("3-spa")
            ]
        );
        let empty = dir.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        assert_eq!(package_roots(&empty), vec![empty.clone()]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
