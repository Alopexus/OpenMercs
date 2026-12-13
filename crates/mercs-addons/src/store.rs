//! A trusted, per-user directory. Only the profile pointer is replaceable.
//! One writer per store. Revalidate digest pins on every launch and rollback.
use super::*;
use std::{io::Write, path::PathBuf, sync::OnceLock};

pub fn create(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(err)?;
    f.write_all(bytes).and_then(|()| f.sync_all()).map_err(err)
}
#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    current: Vec<Identity>,
    previous: Option<Vec<Identity>>,
}

pub struct Store(PathBuf);
impl Store {
    pub fn new(root: &Path) -> Result<Self> {
        check(root.is_absolute(), "use an absolute ADDONS root")?;
        check(
            archive::metadata(root)?.is_none_or(|m| m.is_dir()),
            "invalid store root",
        )?;
        Ok(Self(root.to_owned()))
    }
    fn profile_path(&self, profile: &str) -> Result<PathBuf> {
        check(segment(profile), "invalid profile name")?;
        Ok(self.0.join(format!("profile-{profile}.json")))
    }
    fn read_profile(&self, profile: &str) -> Result<Profile> {
        let path = self.profile_path(profile)?;
        if archive::metadata(&path)?.is_none() {
            return Ok(Profile::default());
        }
        parse(profile, &archive::read(&path, 65536)?)
    }
    fn object(&self, key: &str) -> Result<PathBuf> {
        check(
            key.len() == 64
                && key
                    .bytes()
                    .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
            "invalid SHA-256 pin",
        )?;
        Ok(self.0.join(format!("{key}.zip")))
    }
    pub fn install(&self, package: &Package) -> Result<Identity> {
        fs::create_dir_all(&self.0).map_err(err)?;
        let path = self.object(&package.identity.digest)?;
        if archive::metadata(&path)?.is_none() {
            // Stage first, so an interrupted import cannot occupy the digest's path.
            let stage = self.0.join(format!(
                ".install-{}-{}",
                std::process::id(),
                package.identity.digest
            ));
            create(&stage, &package.packed())?;
            fs::rename(stage, &path).map_err(err)?;
        }
        check(
            Package::open(&path)?.identity == package.identity,
            "store object differs",
        )?;
        Ok(package.identity.clone())
    }
    fn resolve(&self, pins: &[Identity]) -> Result<Resolved> {
        check(pins.len() <= MAX_PACKAGES, "too many packages")?;
        let mut packages = vec![];
        let mut budget = 32 * 1024 * 1024usize;
        for pin in pins {
            let path = self.object(&pin.digest)?;
            let p = Package::open(&path).map_err(|e| {
                format!(
                    "restore {}@{} ({}) or disable ADDONS: {e}",
                    pin.id, pin.version, pin.digest
                )
            })?;
            check(
                &p.identity == pin,
                "content changed, restore pinned version or disable ADDONS",
            )?;
            for bytes in p.files.values() {
                budget = budget
                    .checked_sub(bytes.len())
                    .ok_or("profile exceeds 32 MiB")?;
            }
            packages.push(p);
        }
        Resolved::resolve(packages)
    }
    pub fn load(&self, profile: &str) -> Result<Resolved> {
        self.resolve(&self.read_profile(profile)?.current)
    }
    fn commit(&self, profile: &str, pins: Vec<Identity>) -> Result<Resolved> {
        let path = self.profile_path(profile)?;
        let old = self.read_profile(profile)?;
        let resolved = self.resolve(&pins)?;
        if old.current != pins {
            let previous = if self.resolve(&old.current).is_ok() {
                Some(old.current)
            } else {
                old.previous
            };
            let state = Profile {
                current: pins,
                previous,
            };
            fs::create_dir_all(&self.0).map_err(err)?;
            let stage = self
                .0
                .join(format!(".profile-{}-{profile}", std::process::id()));
            create(&stage, &serde_json::to_vec_pretty(&state).map_err(err)?)?;
            fs::rename(stage, path).map_err(err)?;
        }
        Ok(resolved)
    }
    pub fn activate(&self, profile: &str, sources: &[PathBuf]) -> Result<Resolved> {
        self.profile_path(profile)?;
        check(sources.len() <= MAX_PACKAGES, "too many packages")?;
        let pins = sources
            .iter()
            .map(|path| self.install(&Package::open(path)?))
            .collect::<Result<_>>()?;
        self.commit(profile, pins)
    }
    pub fn enable(&self, profile: &str, source: &Path) -> Result<Resolved> {
        self.enable_checked(profile, source, None)
    }
    pub fn enable_checked(
        &self,
        profile: &str,
        source: &Path,
        expected: Option<&str>,
    ) -> Result<Resolved> {
        let mut current = self.read_profile(profile)?.current;
        let package = Package::open(source)?;
        check(
            expected.is_none_or(|d| d == package.identity.digest),
            "Package changed. Inspect it again.",
        )?;
        let pin = self.install(&package)?;
        if let Some(old) = current.iter_mut().find(|p| p.id == pin.id) {
            *old = pin;
        } else {
            current.push(pin);
        }
        self.commit(profile, current)
    }
    pub fn disable(&self, profile: &str, id: &str) -> Result<Resolved> {
        let mut current = self.read_profile(profile)?.current;
        let n = current.len();
        current.retain(|p| p.id != id);
        check(current.len() < n, "package not enabled")?;
        self.commit(profile, current)
    }
    pub fn rollback(&self, profile: &str) -> Result<Resolved> {
        self.commit(
            profile,
            self.read_profile(profile)?
                .previous
                .ok_or("no previous profile")?,
        )
    }
    /// Explicitly release this profile's rollback pin.
    pub fn forget_previous(&self, profile: &str) -> Result<Resolved> {
        let mut state = self.read_profile(profile)?;
        let resolved = self.resolve(&state.current)?;
        if state.previous.take().is_some() {
            let stage = self
                .0
                .join(format!(".profile-{}-{profile}", std::process::id()));
            create(&stage, &serde_json::to_vec_pretty(&state).map_err(err)?)?;
            fs::rename(stage, self.profile_path(profile)?).map_err(err)?;
        }
        Ok(resolved)
    }
    /// Explicitly remove an object only after all current and rollback pins are gone.
    pub fn remove(&self, key: &str) -> Result<()> {
        let path = self.object(key)?;
        check(
            archive::metadata(&path)?.is_some_and(|m| m.is_file()),
            "missing package",
        )?;
        for entry in fs::read_dir(&self.0).map_err(err)? {
            let file = entry.map_err(err)?.file_name();
            let name = file.to_str().ok_or("non-ASCII store path")?;
            if let Some(profile) = name
                .strip_prefix("profile-")
                .and_then(|s| s.strip_suffix(".json"))
            {
                let state = self.read_profile(profile)?;
                check(
                    !state
                        .current
                        .iter()
                        .chain(state.previous.iter().flatten())
                        .any(|p| p.digest == key),
                    &format!("still pinned by {profile} or its rollback"),
                )?;
            }
        }
        check(
            Package::open(&path)?.identity.digest == key,
            "unrecognised store object",
        )?;
        fs::remove_file(path).map_err(err)
    }
}

pub fn active() -> Result<&'static Resolved> {
    static RUN: OnceLock<Result<Resolved>> = OnceLock::new();
    RUN.get_or_init(|| {
        if std::env::var_os("MERCS_ADDONS_SAFE").is_some_and(|v| v == "1") {
            return Ok(Resolved::default());
        }
        let Some(root) = std::env::var_os("MERCS_ADDONS_ROOT") else {
            return Ok(Resolved::default());
        };
        let profile = std::env::var_os("MERCS_ADDONS_PROFILE").unwrap_or_else(|| "default".into());
        Store::new(Path::new(&root))?.load(profile.to_str().ok_or("invalid profile")?)
    })
    .as_ref()
    .map_err(Clone::clone)
}
