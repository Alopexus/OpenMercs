//! SteamVR's loader and runtime are separate. Configure only the game child.
//! OpenVR records the actual Steam library, including non-default drives.
use std::{
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

const LOADER: &str = "MERCS_OPENXR_LOADER";
const RUNTIME: &str = "XR_RUNTIME_JSON";
const MANIFEST: &str = "steamxr_win64.json";
const DLL: &str = "bin/win64/openxr_loader.dll";

#[derive(serde::Deserialize)]
struct Registration {
    runtime: Vec<PathBuf>,
}

fn registered(local: &Path) -> Vec<PathBuf> {
    let path = local.join("openvr/openvrpaths.vrpath");
    fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Registration>(&bytes).ok())
        .map(|paths| paths.runtime)
        .unwrap_or_default()
}

fn steam_root(root: &Path) -> bool {
    if !root.is_absolute() || !root.join(DLL).is_file() {
        return false;
    }
    let Some(manifest) = fs::read(root.join(MANIFEST))
        .ok()
        .and_then(|data| serde_json::from_slice::<serde_json::Value>(&data).ok())
    else {
        return false;
    };
    let runtime = &manifest["runtime"];
    runtime["name"] == "SteamVR"
        && runtime["library_path"]
            .as_str()
            .is_some_and(|lib| root.join(lib).is_file())
}

pub(super) fn configure(
    child: &mut Command,
    install: &Path,
    env: impl Fn(&str) -> Option<OsString>,
) -> Result<(), String> {
    if let Some(mode) = env("MERCS_VR") {
        match mode.to_string_lossy().trim().to_ascii_lowercase().as_str() {
            "stand-in" | "standin" | "stand_in" => return Ok(()),
            "1" | "on" | "openxr" | "yes" | "true" | "" => {}
            _ => {
                return Err(
                    "Clear MERCS_VR to start SteamVR. The current override disables VR.".into(),
                );
            }
        }
    }
    let path = |key| env(key).filter(|v| !v.is_empty()).map(PathBuf::from);
    let explicit = |key| {
        let file = path(key);
        if file
            .as_ref()
            .is_some_and(|p| !p.is_absolute() || !p.is_file())
        {
            return Err(format!(
                "Check {key}. Choose an existing absolute file path or clear the override."
            ));
        }
        Ok(file)
    };
    let runtime = explicit(RUNTIME)?;
    let loader = explicit(LOADER)?;
    let mut roots = Vec::new();
    if let Some(parent) = runtime.as_deref().and_then(Path::parent) {
        roots.push(parent.to_owned());
    }
    if let Some(local) = path("LOCALAPPDATA").filter(|p| p.is_absolute()) {
        roots.extend(registered(&local));
    }
    for key in ["ProgramFiles(x86)", "ProgramFiles"] {
        if let Some(dir) = path(key) {
            roots.push(dir.join("Steam/steamapps/common/SteamVR"));
        }
    }
    let steam = roots.into_iter().find(|p| steam_root(p));
    let runtime = runtime.or_else(|| steam.as_ref().map(|p| p.join(MANIFEST)))
        .ok_or("SteamVR's 64-bit runtime or loader is missing. Start SteamVR or verify its installation in Steam.")?;
    let loader = loader
        .or_else(|| steam.map(|p| p.join(DLL)))
        .unwrap_or_else(|| install.join("openxr_loader.dll"));
    if !loader.is_absolute() || !loader.is_file() {
        return Err("OpenXR loader missing. Verify SteamVR or set MERCS_OPENXR_LOADER.".into());
    }
    child
        .env("MERCS_VR", "openxr")
        .env(RUNTIME, runtime)
        .env(LOADER, loader);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vr(env: &[(&str, &Path)], base: &Path) -> Result<Command, String> {
        let mut cmd = Command::new("unused");
        configure(&mut cmd, base, |k| {
            env.iter()
                .find(|(key, _)| *key == k)
                .map(|(_, v)| v.as_os_str().to_owned())
        })?;
        Ok(cmd)
    }

    fn value<'a>(cmd: &'a Command, key: &str) -> Option<&'a Path> {
        cmd.get_envs()
            .find(|(k, _)| *k == key)
            .and_then(|(_, v)| v.map(Path::new))
    }

    #[test]
    fn non_default_library_and_fallback_are_scoped_to_the_child() {
        let base = std::env::temp_dir().join(format!("mercs-xr-test-{}", std::process::id()));
        fs::create_dir(&base).unwrap();
        let root = base.join("Steam/steamapps/common/SteamVR");
        fs::create_dir_all(root.join("bin/win64")).unwrap();
        fs::create_dir(base.join("openvr")).unwrap();
        let reg = base.join("openvr/openvrpaths.vrpath");
        fs::write(
            &reg,
            serde_json::json!({"runtime":["relative",base.join("stale"),root]}).to_string(),
        )
        .unwrap();
        fs::write(
            root.join(MANIFEST),
            r#"{"runtime":{"name":"SteamVR","library_path":"bin/vrclient_x64.dll"}}"#,
        )
        .unwrap();
        fs::write(root.join("bin/vrclient_x64.dll"), []).unwrap();
        assert!(vr(&[("LOCALAPPDATA", &base)], &base).is_err());
        fs::write(root.join(DLL), []).unwrap();
        let cmd = vr(&[("LOCALAPPDATA", &base)], &base).unwrap();
        assert_eq!(value(&cmd, "MERCS_VR"), Some(Path::new("openxr")));
        assert_eq!(value(&cmd, LOADER), Some(root.join(DLL).as_path()));
        assert_eq!(value(&cmd, RUNTIME), Some(root.join(MANIFEST).as_path()));
        fs::write(&reg, b"broken").unwrap();
        assert!(vr(&[("LOCALAPPDATA", &base)], &base).is_err());
        assert!(
            vr(
                &[("LOCALAPPDATA", &base), ("ProgramFiles(x86)", &base)],
                &base
            )
            .is_ok()
        );
        let custom = base.join("custom.json");
        let dll = base.join("custom.dll");
        fs::write(&custom, []).unwrap();
        fs::write(&dll, []).unwrap();
        let cmd = vr(
            &[
                (RUNTIME, &custom),
                (LOADER, &dll),
                ("ProgramFiles(x86)", &base),
            ],
            &base,
        )
        .unwrap();
        assert_eq!(value(&cmd, RUNTIME), Some(custom.as_path()));
        assert_eq!(value(&cmd, LOADER), Some(dll.as_path()));
        assert!(
            vr(
                &[
                    (LOADER, Path::new("relative.dll")),
                    ("ProgramFiles(x86)", &base)
                ],
                &base
            )
            .is_err()
        );
        fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn stand_in_needs_no_install_and_off_never_silently_launches_flat() {
        let cmd = vr(&[("MERCS_VR", Path::new("stand-in"))], Path::new(".")).unwrap();
        assert_eq!(cmd.get_envs().count(), 0);
        assert!(vr(&[("MERCS_VR", Path::new("off"))], Path::new(".")).is_err());
    }
}
