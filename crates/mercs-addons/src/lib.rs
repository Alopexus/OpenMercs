//! Portable data-only add-ons. Activation validates an immutable byte snapshot.
//! No paths from packages ever become output paths or execution targets.
mod archive;
mod arena;
pub use arena::Arena;
mod variant;
pub use variant::Variant;
mod store;
#[cfg(test)]
mod tests;
use archive::Files;
use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};
pub use store::{Store, active};

pub type Result<T> = std::result::Result<T, String>;
/// The add-on compatibility line an `engine` range is checked against, not
/// the release version (ADR 0312). The first Community Preview's SDK pinned
/// every add-on it made to `=1.0.0`, so 1.0.x releases keep it; it rises only
/// when add-ons must be repacked. The launcher's catalogue writes the same
/// number out (`pages/addons/browse.rs`), and a test there holds the two together.
pub const ENGINE: &str = "1.0.0";
pub const MAX_PACKAGES: usize = 12;
const MANIFEST: &str = "addon.json";
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn check(ok: bool, msg: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(msg.to_owned()) }
}
pub fn sha(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn parse<T: serde::de::DeserializeOwned>(name: &str, bytes: &[u8]) -> Result<T> {
    check(bytes.len() <= 65536, "JSON exceeds 64 KiB")?;
    serde_json::from_slice(bytes).map_err(|e| format!("{name}: {e}"))
}
fn segment(s: &str) -> bool {
    s.len() <= 32
        && !archive::device(s)
        && s.starts_with(|c: char| c.is_ascii_lowercase())
        && !s.ends_with('-')
        && s.bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
fn id(s: &str) -> Result<()> {
    check(
        s.len() <= 48 && s.contains('.') && s.split('.').all(segment),
        &format!("invalid namespaced id {s:?}"),
    )
}
fn label(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 160 && !s.chars().any(char::is_control)
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Identity {
    pub id: String,
    pub version: String,
    pub digest: String,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Requirement {
    id: String,
    version: String,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Entry {
    target: String,
    path: String,
    sha256: String,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Manifest {
    schema: u16,
    id: String,
    version: String,
    engine: String,
    api: String,
    author: String,
    attribution: String,
    capabilities: Vec<String>,
    dependencies: Vec<Requirement>,
    conflicts: Vec<String>,
    entries: Vec<Entry>,
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Tint {
    rgb: [u8; 3],
}
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Rules {
    schema: u16,
    description: String,
    durability_percent: u16,
}

/// A bounded Custom variant of the fictional energy-beam game record.
/// Its gameplay identity is the containing package plus this target.
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Beam {
    schema: u16,
    pub name: String,
    pub points: u8,
    pub heat: u8,
    pub cooldown: u16,
}

/// An editable initial setup for the stock deterministic scenario generator.
#[derive(Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Scenario {
    pub schema: u16,
    pub title: String,
    pub seed: u32,
    pub mission: u8,
    pub difficulty: u8,
    pub enemy_count: u8,
    pub career_offer: bool,
}
pub const EVENTS: &[&str] = &[
    "reactor_cold_start",
    "reactor_hot_start",
    "reactor_shutdown",
    "reactor_cold_start_own",
    "land_hard_cockpit",
    "land_soft_cockpit",
    "land_hard",
    "land_soft",
    "gait_walk",
    "gait_run",
    "gait_stop",
];
fn wav(d: &[u8]) -> Result<()> {
    check(
        d.len() >= 46
            && d.len() % 2 == 0
            && &d[..4] == b"RIFF"
            && &d[8..16] == b"WAVEfmt "
            && &d[36..40] == b"data",
        "expected canonical PCM WAV",
    )?;
    let n = |i: usize| u32::from_le_bytes(d[i..i + 4].try_into().unwrap());
    check(
        n(4) as usize == d.len() - 8
            && n(40) as usize == d.len() - 44
            && n(16) == 16
            && n(20) == 0x10001
            && n(32) == 0x100002,
        "expected mono 16-bit unlooped PCM",
    )?;
    check(
        matches!(n(24), 11025 | 22050 | 44100 | 48000)
            && n(28) == 2 * n(24)
            && d.len() - 44 <= 20 * n(24) as usize,
        "unsupported sample rate or over ten seconds",
    )
}

#[derive(Debug)]
pub struct Package {
    identity: Identity,
    manifest: Manifest,
    files: Files,
}
impl Package {
    pub fn open(path: &Path) -> Result<Self> {
        archive::source(path)
            .and_then(Self::validate)
            .map_err(|e| format!("{}: {e}", path.display()))
    }
    fn validate(files: Files) -> Result<Self> {
        let mut m: Manifest = parse(MANIFEST, files.get(MANIFEST).ok_or("missing addon.json")?)?;
        check(m.schema == 1, "unsupported schema")?;
        id(&m.id)?;
        check(
            m.version.len() <= 32 && Version::parse(&m.version).is_ok_and(|v| v.build.is_empty()),
            "invalid package SemVer",
        )?;
        for (range, current) in [(&m.engine, ENGINE), (&m.api, "1.0.0")] {
            check(
                VersionReq::parse(range)
                    .map_err(err)?
                    .matches(&Version::parse(current).map_err(err)?),
                &format!("requires {range}, found {current}"),
            )?;
        }
        check(
            label(&m.author) && label(&m.attribution),
            "missing or invalid author/attribution",
        )?;
        let mut refs = BTreeSet::new();
        for dep in &m.dependencies {
            id(&dep.id)?;
            check(
                dep.id != m.id && refs.insert(&dep.id) && VersionReq::parse(&dep.version).is_ok(),
                "invalid dependency",
            )?;
        }
        for other in &m.conflicts {
            id(other)?;
            check(other != &m.id && refs.insert(other), "invalid conflict")?;
        }
        check(
            !m.entries.is_empty() && files.len() == m.entries.len() + 1,
            "empty or unlisted files",
        )?;
        m.entries.sort_by(|a, b| a.target.cmp(&b.target));
        m.dependencies.sort_by(|a, b| a.id.cmp(&b.id));
        m.conflicts.sort();
        m.capabilities.sort();
        let mut paths = BTreeSet::new();
        let mut caps = BTreeSet::new();
        let mut targets = BTreeSet::new();
        for entry in &m.entries {
            let t = &entry.target;
            check(
                targets.insert(t) && paths.insert(&entry.path) && entry.path != MANIFEST,
                "duplicate target/path or self-reference",
            )?;
            let bytes = files
                .get(&entry.path)
                .ok_or_else(|| format!("missing {}", entry.path))?;
            check(
                sha(bytes) == entry.sha256,
                &format!("{}: SHA-256 mismatch", entry.path),
            )?;
            let capability = match t.as_str() {
                "world.tint" | "mech.tint" | "title.tint" => {
                    let tint: Tint = parse(&entry.path, bytes)?;
                    check(tint.rgb.iter().all(|c| *c >= 64), "tint below 64")?;
                    "visual"
                }
                _ if t.starts_with("map.") => {
                    arena::read(t, &entry.path, bytes)?;
                    "map"
                }
                "mech.variant" => {
                    let variant: Variant = parse(&entry.path, bytes)?;
                    variant
                        .validate()
                        .map_err(|e| format!("{}: {e}", entry.path))?;
                    "mech"
                }
                "instant.scenario" => {
                    let r: Scenario = parse(&entry.path, bytes)?;
                    check(
                        r.schema == 1
                            && label(&r.title)
                            && r.title.len() <= 48
                            && (1..=3).contains(&r.mission)
                            && (1..=3).contains(&r.difficulty)
                            && (1..=3).contains(&r.enemy_count),
                        "invalid scenario: schema 1, title <=48 bytes, mission, difficulty and enemy count each 1..3",
                    )?;
                    "scenario"
                }
                "weapon.beam" => {
                    let r: Beam = parse(&entry.path, bytes)?;
                    check(
                        r.schema == 1
                            && label(&r.name)
                            && r.name.len() <= 28
                            && (1..=12).contains(&r.points)
                            && (1..=10).contains(&r.heat)
                            && (45..=360).contains(&r.cooldown),
                        "weapon.beam requires schema 1, name <=28 bytes, points 1..12, heat 1..10, cooldown 45..360",
                    )?;
                    "weapon"
                }
                "rules.durability" => {
                    let r: Rules = parse(&entry.path, bytes)?;
                    check(
                        r.schema == 1
                            && label(&r.description)
                            && (125..=300).contains(&r.durability_percent),
                        "rules require schema 1, description and 125..300 percent",
                    )?;
                    "rules"
                }
                _ if t
                    .strip_prefix("sound.")
                    .is_some_and(|name| EVENTS.contains(&name)) =>
                {
                    wav(bytes).map_err(|e| format!("{}: {e}", entry.path))?;
                    "sound"
                }
                _ => return Err(format!("unsupported target {t:?}")),
            };
            check(
                entry.path.ends_with(if capability == "sound" {
                    ".wav"
                } else {
                    ".json"
                }),
                "wrong payload extension",
            )?;
            caps.insert(capability);
        }
        check(
            m.capabilities.iter().map(String::as_str).eq(caps),
            "capabilities must exactly match entries",
        )?;
        let identity = Identity {
            id: m.id.clone(),
            version: m.version.clone(),
            digest: sha(&serde_json::to_vec(&m).map_err(err)?),
        };
        Ok(Self {
            identity,
            manifest: m,
            files,
        })
    }
    pub fn identity(&self) -> &Identity {
        &self.identity
    }
    pub fn packed(&self) -> Vec<u8> {
        archive::pack(&self.files)
    }
    /// Only a standalone change to the title artwork can differ online.
    /// Mixed packages and anything participating in dependency resolution
    /// are conservative even if a particular scene never consumes them.
    fn title_only(&self) -> bool {
        self.manifest.entries.len() == 1
            && self.manifest.entries[0].target == "title.tint"
            && self.manifest.dependencies.is_empty()
            && self.manifest.conflicts.is_empty()
    }
    pub fn inspect(&self) -> serde_json::Value {
        let class = if self.title_only() {
            "cosmetic"
        } else {
            "gameplay"
        };
        serde_json::json!({"id":self.identity.id,"version":self.identity.version,"digest":self.identity.digest,"class":class,"manifest":self.manifest})
    }
    pub fn scaffold(path: &Path, name: &str) -> Result<()> {
        id(name)?;
        let data = b"{\"rgb\":[140,195,255]}\n";
        let manifest = Manifest {
            schema: 1,
            id: name.into(),
            version: "1.0.0".into(),
            engine: format!("={ENGINE}"),
            api: "^1".into(),
            author: "Example studio".into(),
            attribution: "Original, CC0".into(),
            capabilities: vec!["visual".into()],
            dependencies: vec![],
            conflicts: vec![],
            entries: vec![Entry {
                target: "mech.tint".into(),
                path: "blue.json".into(),
                sha256: sha(data),
            }],
        };
        fs::create_dir(path).map_err(err)?;
        store::create(&path.join("blue.json"), data)?;
        store::create(
            &path.join(MANIFEST),
            &serde_json::to_vec_pretty(&manifest).map_err(err)?,
        )
    }
}

#[derive(Default, Debug)]
pub struct Resolved {
    packages: Vec<Identity>,
    gameplay: Vec<Identity>,
    winners: BTreeMap<String, String>,
    sounds: BTreeMap<String, Vec<u8>>,
    tints: BTreeMap<String, [u8; 3]>,
    maps: BTreeMap<String, Arena>,
    variants: BTreeMap<String, Variant>,
    scenario: Option<Scenario>,
    rules: Option<Rules>,
    beam: Option<Beam>,
}
impl Resolved {
    pub fn resolve(packages: Vec<Package>) -> Result<Self> {
        check(
            packages.len() <= MAX_PACKAGES,
            "profile exceeds twelve packages",
        )?;
        let mut out = Self::default();
        let mut remaining = BTreeMap::new();
        for (i, p) in packages.into_iter().enumerate() {
            check(
                remaining.insert(p.identity.id.clone(), (i, p)).is_none(),
                "duplicate id",
            )?;
        }
        let required: BTreeSet<String> = remaining
            .values()
            .flat_map(|(_, p)| p.manifest.dependencies.iter().map(|dep| dep.id.clone()))
            .collect();
        for (_, p) in remaining.values() {
            for other in &p.manifest.conflicts {
                check(
                    !remaining.contains_key(other),
                    &format!("{} conflicts with {other}", p.identity.id),
                )?;
            }
            for dep in &p.manifest.dependencies {
                let (_, provider) = remaining.get(&dep.id).ok_or_else(|| {
                    format!("{} requires {} {}", p.identity.id, dep.id, dep.version)
                })?;
                check(
                    VersionReq::parse(&dep.version)
                        .map_err(err)?
                        .matches(&Version::parse(&provider.identity.version).map_err(err)?),
                    &format!(
                        "{} needs {} {}, found {}",
                        p.identity.id, dep.id, dep.version, provider.identity.version
                    ),
                )?;
            }
        }
        // Stable topological sort: earliest requested available package wins ties.
        while !remaining.is_empty() {
            let key = remaining
                .iter()
                .filter(|(_, (_, p))| {
                    p.manifest
                        .dependencies
                        .iter()
                        .all(|dep| !remaining.contains_key(&dep.id))
                })
                .min_by_key(|(_, (priority, _))| *priority)
                .map(|(k, _)| k.clone())
                .ok_or("dependency cycle")?;
            let (_, mut p) = remaining.remove(&key).unwrap();
            if !p.title_only() || required.contains(&key) {
                out.gameplay.push(p.identity.clone());
            }
            for entry in p.manifest.entries {
                let bytes = p.files.remove(&entry.path).unwrap();
                let t = entry.target;
                if let Some(event) = t.strip_prefix("sound.") {
                    out.sounds.insert(event.into(), bytes);
                } else if let Some(id) = t.strip_prefix("map.") {
                    out.maps.insert(
                        id.to_ascii_uppercase(),
                        arena::read(&t, &entry.path, &bytes)?,
                    );
                } else if t == "mech.variant" {
                    let variant: Variant = parse(&entry.path, &bytes)?;
                    let alias = variant.alias();
                    let target = format!("{t}.{alias}");
                    if let Some(other) = out.winners.insert(target, key.clone()) {
                        return Err(format!("{key} and {other} both define {alias}"));
                    }
                    out.variants.insert(alias, variant);
                    continue;
                } else if t == "instant.scenario" {
                    out.scenario = Some(parse(&entry.path, &bytes)?);
                } else if t == "weapon.beam" {
                    out.beam = Some(parse(&entry.path, &bytes)?);
                } else if t == "rules.durability" {
                    out.rules = Some(parse(&entry.path, &bytes)?);
                } else {
                    out.tints
                        .insert(t.clone(), parse::<Tint>(&entry.path, &bytes)?.rgb);
                }
                out.winners.insert(t, key.clone());
            }
            out.packages.push(p.identity);
        }
        Ok(out)
    }
    pub fn gameplay_summary(&self) -> String {
        self.gameplay
            .iter()
            .map(|p| format!("{}@{}", p.id, p.version))
            .collect::<Vec<_>>()
            .join(",")
    }
    pub fn gameplay_digest(&self) -> [u8; 32] {
        if self.gameplay.is_empty() {
            return [0; 32];
        }
        let mut hash = Sha256::new();
        hash.update(b"OpenMercs ADDONS v1\0");
        for p in &self.gameplay {
            hash.update(p.digest.as_bytes());
        }
        hash.finalize().into()
    }
    pub fn digest(&self) -> String {
        self.gameplay_digest()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }
    pub fn pin(&self) -> Option<String> {
        (!self.gameplay.is_empty()).then(|| {
            format!(
                "{} {} {}",
                self.digest(),
                self.gameplay_summary(),
                self.gameplay
                    .iter()
                    .map(|p| p.digest.as_str())
                    .collect::<Vec<_>>()
                    .join(",")
            )
        })
    }
    /// Vanilla uses the original root. Different profiles with identical content can share saves.
    pub fn save_root(&self, base: &Path) -> Result<std::path::PathBuf> {
        let Some(pin) = self.pin() else {
            return Ok(base.to_owned());
        };
        let parent = base.join("addons");
        let root = parent.join(self.digest());
        for dir in [&parent, &root] {
            check(
                archive::metadata(dir)?.is_none_or(|m| m.is_dir()),
                "invalid ADDONS save directory",
            )?;
            fs::create_dir_all(dir).map_err(err)?;
        }
        let path = root.join("content.txt");
        if archive::metadata(&path)?.is_none() {
            check(
                fs::read_dir(&root).map_err(err)?.next().is_none(),
                "missing content pin on existing saves",
            )?;
            store::create(&path, pin.as_bytes())?;
        }
        check(
            archive::read(&path, 4096)? == pin.as_bytes(),
            "restore the original ADDONS profile before opening saves",
        )?;
        Ok(root)
    }
    pub fn status(&self) -> serde_json::Value {
        let mut result = serde_json::json!({"packages":self.packages,"digest":self.digest(),"summary":self.gameplay_summary(),"winners":self.winners,"scenario":self.scenario,"rules":self.rules});
        if let Some(beam) = self.beam() {
            result["weapon.beam"] = serde_json::json!(beam);
        }
        result
    }
    pub fn maps(&self) -> &BTreeMap<String, Arena> {
        &self.maps
    }
    pub fn scenario(&self) -> Option<&Scenario> {
        self.scenario.as_ref()
    }
    pub fn sound(&self, event: &str) -> Option<&[u8]> {
        self.sounds.get(event).map(Vec::as_slice)
    }
    pub fn tint(&self, target: &str) -> Option<[u8; 3]> {
        self.tints.get(target).copied()
    }
    pub fn beam(&self) -> Option<&Beam> {
        self.beam.as_ref()
    }
    pub fn durability_scale(&self) -> Option<f32> {
        self.rules
            .as_ref()
            .map(|r| f32::from(r.durability_percent) / 100.)
    }
}
