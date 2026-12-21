//! Private, opt-in proof client. Accepts only a separately pinned signed
//! fixture cache. There is deliberately no remote transport or default key.
use super::*;
use ring::{digest, signature};
use semver::{Version, VersionReq};
use std::io::Read;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Clone, Deserialize)]
struct Asset {
    id: String,
    version: String,
    digest: String,
    sha256: String,
    size: u64,
}
#[derive(Clone, Deserialize)]
struct Dependency {
    id: String,
    version: String,
}
#[derive(Clone, Deserialize)]
struct Manifest {
    author: String,
    engine: String,
    api: String,
    dependencies: Vec<Dependency>,
    conflicts: Vec<String>,
    capabilities: Vec<String>,
}
#[derive(Clone, Deserialize)]
struct Info {
    manifest: Manifest,
    class: String,
}
#[derive(Clone, Deserialize)]
pub(super) struct Listing {
    row: Asset,
    info: Info,
    source: String,
    license: String,
}
#[derive(Deserialize)]
struct Snapshot {
    schema: u8,
    key: String,
    issued: u64,
    expires: u64,
    sequence: u64,
    listings: Vec<Listing>,
    revoked: Vec<String>,
}

#[derive(Default)]
pub(super) struct Browse {
    open: bool,
    search: String,
    cache: Option<Snapshot>,
    error: Option<String>,
    choice: Option<Vec<Listing>>,
    pins: std::collections::BTreeMap<String, String>,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn folder() -> Option<PathBuf> {
    let root = crate::machine::paths::env_path("MERCS_CATALOG_REHEARSAL")?;
    (root.is_absolute() && std::env::var_os("MERCS_CATALOG_PUBLIC_KEY").is_some()).then_some(root)
}
fn hex(s: &str, n: usize) -> Result<Vec<u8>, String> {
    if s.len() != 2 * n || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid fixture digest".into());
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string()))
        .collect()
}
fn read(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    File::open(path)
        .and_then(|f| f.take(limit + 1).read_to_end(&mut data))
        .map_err(|_| "Local fixture unavailable")?;
    if data.len() as u64 > limit {
        return Err("Fixture exceeds size limit".into());
    }
    Ok(data)
}

fn snapshot() -> Result<Snapshot, String> {
    let key = std::env::var("MERCS_CATALOG_PUBLIC_KEY").map_err(|_| "Missing review key")?;
    let data = read(
        &folder().ok_or("No local catalogue")?.join("index.json"),
        1 << 20,
    )?;
    let envelope: serde_json::Value = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec(&envelope["body"]).map_err(|e| e.to_string())?;
    let sig = hex(
        envelope["signature"].as_str().ok_or("Missing signature")?,
        64,
    )?;
    signature::UnparsedPublicKey::new(&signature::ED25519, hex(&key, 32)?)
        .verify(&bytes, &sig)
        .map_err(|_| "Invalid catalogue signature")?;
    let snap: Snapshot = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    if snap.schema != 1
        || snap.key != "local-catalogue"
        || snap.listings.len() > 128
        || snap.issued > now()
        || snap.expires <= now()
    {
        return Err("Unsupported or expired fixture. Re-run the offline rehearsal.".into());
    }
    Ok(snap)
}

/// The add-on compatibility line, `mercs_addons::ENGINE` written out: the
/// launcher does not link that crate. Not the release version (ADR 0312).
const ADDON_ENGINE: &str = "1.0.0";

impl Listing {
    fn compatible(&self) -> bool {
        let m = &self.info.manifest;
        let accepts = |req: &str, v: &str| {
            VersionReq::parse(req).is_ok_and(|r| Version::parse(v).is_ok_and(|v| r.matches(&v)))
        };
        accepts(&m.engine, ADDON_ENGINE) && accepts(&m.api, "1.0.0")
    }
    fn install(&self, install: &Install, root: &str) -> Result<String, String> {
        let row = &self.row;
        let expected = hex(&row.sha256, 32)?;
        hex(&row.digest, 32)?;
        let path = folder()
            .ok_or("Missing rehearsal cache")?
            .join(format!("{}.zip", row.sha256));
        let data = read(&path, (16 << 20) + 65536)?;
        if !self.compatible()
            || data.len() as u64 != row.size
            || digest::digest(&digest::SHA256, &data).as_ref() != expected
        {
            return Err("Incompatible or damaged ZIP. The profile has not changed.".into());
        }
        let path = path.to_str().ok_or("Invalid ZIP path")?;
        for args in [vec!["inspect", path], vec!["install", root, path]] {
            let info: serde_json::Value =
                serde_json::from_str(&helper(install, &args)?).map_err(|e| e.to_string())?;
            if info["id"] != row.id
                || info["version"] != row.version
                || info["digest"] != row.digest
            {
                return Err("Unexpected package identity".into());
            }
        }
        Ok(Path::new(root)
            .join(format!("{}.zip", row.digest))
            .display()
            .to_string())
    }
}

impl Snapshot {
    fn plan(&self, entry: &Listing) -> Result<Vec<Listing>, String> {
        // Limit this private trial to the reviewed one-level fixture graph.
        let mut plan = Vec::new();
        for dep in &entry.info.manifest.dependencies {
            let req = VersionReq::parse(&dep.version).map_err(|e| e.to_string())?;
            let found = self
                .listings
                .iter()
                .find(|item| {
                    item.row.id == dep.id
                        && item.compatible()
                        && Version::parse(&item.row.version).is_ok_and(|v| req.matches(&v))
                        && item.info.manifest.dependencies.is_empty()
                })
                .ok_or("Missing or unsupported dependency")?;
            plan.push(found.clone());
        }
        plan.push(entry.clone());
        if plan.iter().any(|v| {
            !v.compatible()
                || self
                    .revoked
                    .contains(&format!("{}@{}", v.row.id, v.row.version))
        }) {
            return Err("Incompatible or revoked content".into());
        }
        Ok(plan)
    }
}

pub(super) fn apply(
    install: &Install,
    folder: &str,
    profile: &str,
    entries: Vec<Listing>,
    before: Status,
    sequence: u64,
) -> Result<Status, String> {
    let snap = snapshot()?;
    if snap.sequence != sequence
        || entries.iter().any(|e| {
            !snap.listings.iter().any(|x| x.row.sha256 == e.row.sha256)
                || snap
                    .revoked
                    .contains(&format!("{}@{}", e.row.id, e.row.version))
        })
    {
        return Err("Listing changed. Refresh and review again.".into());
    }
    let mut files = vec![];
    for p in &before.packages {
        if let Some(entry) = entries.iter().find(|e| e.row.id == p.id) {
            if Version::parse(&p.version).ok() > Version::parse(&entry.row.version).ok() {
                return Err("Downgrade refused. Use Rollback.".into());
            }
            files.push(entry.install(install, folder)?);
        } else {
            hex(&p.digest, 32)?;
            files.push(
                Path::new(folder)
                    .join(format!("{}.zip", p.digest))
                    .display()
                    .to_string(),
            );
        }
    }
    for entry in entries {
        if !before.packages.iter().any(|p| p.id == entry.row.id) {
            files.push(entry.install(install, folder)?);
        }
    }
    let current: Status = serde_json::from_str(&helper(install, &["status", folder, profile])?)
        .map_err(|e| e.to_string())?;
    if current != before {
        return Err("Profile changed. Refresh before installing.".into());
    }
    let mut args = vec!["activate", folder, profile];
    args.extend(files.iter().map(String::as_str));
    serde_json::from_str(&helper(install, &args)?).map_err(|e| e.to_string())
}

impl Browse {
    fn refresh(&mut self) {
        self.choice = None;
        match snapshot() {
            Ok(next)
                if self
                    .cache
                    .as_ref()
                    .is_none_or(|s| next.sequence >= s.sequence) =>
            {
                self.cache = Some(next);
                self.error = None;
            }
            Ok(_) => self.error = Some("Older snapshot refused.".into()),
            Err(e) => self.error = Some(e),
        }
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        status: Option<&Status>,
        action: &mut Option<Action>,
    ) -> bool {
        if folder().is_none() {
            return false;
        }
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.open, false, "Installed");
            if ui
                .selectable_value(&mut self.open, true, "Browse")
                .clicked()
                && self.cache.is_none()
            {
                self.refresh();
            }
        });
        if !self.open {
            return false;
        }
        ui.horizontal(|ui| {
            ui.label("Offline rehearsal").on_hover_text(
                "Pins last until the launcher closes. The active package selection persists.",
            );
            ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Search packages"));
            if ui.button("Refresh").clicked() {
                self.refresh();
            }
            if ui.button("Rollback").clicked() {
                *action = Some(Action::Restore);
            }
        });
        if let Some(reason) = &self.error {
            ui.colored_label(BAD, reason);
        }
        let (Some(snap), Some(status)) = (&self.cache, status) else {
            return true;
        };
        ui.label(format!(
            "Signed snapshot {}  /  {} h old",
            snap.sequence,
            now().saturating_sub(snap.issued) / 3600
        ));
        for p in &status.packages {
            if snap.revoked.contains(&format!("{}@{}", p.id, p.version)) {
                ui.colored_label(
                    BAD,
                    format!(
                        "Revoked: {} {}. Review Installed before playing.",
                        p.id, p.version
                    ),
                );
            }
        }
        if let Some(plan) = &self.choice {
            ui.separator();
            ui.label("Review the change to the active profile");
            for item in plan {
                let m = &item.info.manifest;
                ui.label(format!(
                    "{} {}  /  {}  /  {}  /  {} bytes",
                    item.row.id, item.row.version, item.source, item.license, item.row.size
                ));
                ui.label(format!(
                    "{}  /  {}  /  {}  /  conflicts: {}",
                    m.author,
                    m.capabilities.join(", "),
                    item.info.class,
                    if m.conflicts.is_empty() {
                        "none".into()
                    } else {
                        m.conflicts.join(", ")
                    }
                ));
            }
            ui.label(format!("{} bytes total. Gameplay content uses separate saves and must match online. All files are local.",plan.iter().map(|v|v.row.size).sum::<u64>()));
            let blocked = plan.iter().any(|item| {
                self.pins
                    .get(&item.row.id)
                    .is_some_and(|v| &item.row.version != v)
                    || status.packages.iter().any(|p| {
                        p.id == item.row.id
                            && Version::parse(&p.version).ok()
                                > Version::parse(&item.row.version).ok()
                    })
            });
            if blocked {
                ui.colored_label(
                    BAD,
                    "A dependency is pinned or newer. Review the current profile.",
                );
            }
            let apply = ui
                .add_enabled(
                    !blocked && snap.expires > now(),
                    egui::Button::new("Install and enable selection"),
                )
                .clicked();
            if apply {
                *action = Some(Action::Catalogue(
                    plan.clone(),
                    status.clone(),
                    snap.sequence,
                ));
            }
            if apply || ui.button("Cancel").clicked() {
                self.choice = None;
            }
            return true;
        }
        for item in &snap.listings {
            let row = &item.row;
            if !row.id.to_lowercase().contains(&self.search.to_lowercase()) {
                continue;
            }
            let active = status.packages.iter().find(|p| p.id == row.id);
            let same = active.is_some_and(|p| p.digest == row.digest);
            let pinned = self.pins.contains_key(&row.id);
            let newer = active.is_some_and(|p| {
                Version::parse(&row.version).ok() > Version::parse(&p.version).ok()
            });
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.label(text(
                    &format!(
                        "{}   {}   /   {}",
                        row.id, row.version, item.info.manifest.author
                    ),
                    16.,
                ));
                if same {
                    ui.colored_label(GOOD, "Active");
                    if ui
                        .button(if pinned { "Unpin" } else { "Pin version" })
                        .clicked()
                    {
                        if pinned {
                            self.pins.remove(&row.id);
                        } else {
                            self.pins.insert(row.id.clone(), row.version.clone());
                        }
                    }
                } else if active.is_none() || newer {
                    if ui
                        .add_enabled(
                            !pinned && item.compatible() && snap.expires > now(),
                            egui::Button::new(if newer {
                                "Update available"
                            } else {
                                "Review install"
                            }),
                        )
                        .clicked()
                    {
                        match snap.plan(item) {
                            Ok(plan) => self.choice = Some(plan),
                            Err(e) => self.error = Some(e),
                        }
                    }
                } else {
                    ui.label("Earlier version");
                }
            });
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn listing(engine: &str) -> Listing {
        serde_json::from_value(serde_json::json!({
            "row": {"id":"demo.harbor.lagoon", "version":"1.0.0", "digest":"0".repeat(64),
                    "sha256":"1".repeat(64), "size":1},
            "info": {"class":"cosmetic", "manifest": {"author":"Example studio",
                     "engine":engine, "api":"^1", "dependencies":[], "conflicts":[],
                     "capabilities":["visual"]}},
            "source":"https://example.invalid/lagoon", "license":"CC0-1.0"
        }))
        .unwrap()
    }

    /// The first Community Preview's SDK pinned every add-on it made to
    /// `=1.0.0`. The catalogue keeps offering them after the update.
    #[test]
    fn an_addon_made_for_the_first_preview_stays_compatible() {
        assert!(listing("=1.0.0").compatible());
        assert!(!listing("=2.0.0").compatible());
    }

    /// The catalogue and the add-on tool check against one engine number.
    #[test]
    fn the_catalogue_engine_is_the_addon_engine() {
        let source = include_str!("../../../../mercs-addons/src/lib.rs");
        let line = format!("pub const ENGINE: &str = \"{ADDON_ENGINE}\";");
        assert!(source.contains(&line), "{line}");
    }

    #[test]
    #[ignore = "requires a local signed rehearsal snapshot and the release SDK helper"]
    fn reviewed_versions_with_real_store() {
        let mut install = Install::here().unwrap();
        install.root = PathBuf::from(std::env::var_os("MERCS_REVIEW_HELPERS").unwrap());
        let out = PathBuf::from(std::env::var_os("MERCS_REVIEW_UI").unwrap());
        let root = out.join("isolated-browse");
        std::fs::create_dir(&root).unwrap();
        let folder = root.to_str().unwrap();
        let snap = snapshot().unwrap();
        let current = || -> Status {
            serde_json::from_str(&helper(&install, &["status", folder, "review"]).unwrap()).unwrap()
        };
        let version = |v: &str| {
            snap.listings
                .iter()
                .find(|l| l.row.id.ends_with(".lagoon") && l.row.version == v)
                .unwrap()
        };
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(720.);
        let mut pages = Pages::new(install.clone(), host.context());
        pages.page = Page::Addons;
        pages.lease = Some(File::open(std::env::current_exe().unwrap()).unwrap());
        let shot = |host: &mut crate::ui::UiHost, pages: &mut Pages, name: &str| {
            let mut frame = mercs_render::raster::Framebuffer::new(1280, 720);
            for _ in 0..2 {
                let (paint, _) = host.run((1280, 720), |ctx| pages.draw(ctx));
                frame.clear_transparent();
                paint.paint(&mut frame);
            }
            image::RgbaImage::from_raw(1280, 720, frame.colour.into_flattened())
                .unwrap()
                .save(out.join(format!("{name}.png")))
                .unwrap();
        };
        pages.addons.browse.refresh();
        pages.addons.browse.open = true;
        pages.addons.status = Some(current());
        shot(&mut host, &mut pages, "browse");
        let first = snap.plan(version("1.0.0")).unwrap();
        pages.addons.browse.choice = Some(first.clone());
        shot(&mut host, &mut pages, "review");
        pages.addons.browse.choice = None;
        let old = apply(&install, folder, "review", first, current(), snap.sequence).unwrap();
        assert_eq!(old.packages.len(), 2);
        pages.addons.status = Some(old.clone());
        pages
            .addons
            .browse
            .pins
            .insert("demo.harbor.lagoon".into(), "1.0.0".into());
        shot(&mut host, &mut pages, "pinned");
        pages.addons.browse.pins.clear();
        shot(&mut host, &mut pages, "update");
        let new = apply(
            &install,
            folder,
            "review",
            snap.plan(version("1.1.0")).unwrap(),
            current(),
            snap.sequence,
        )
        .unwrap();
        assert_ne!(old.digest, new.digest);
        pages.addons.status = Some(new);
        pages.addons.browse.open = false;
        shot(&mut host, &mut pages, "installed");
        helper(&install, &["rollback", folder, "review"]).unwrap();
        assert_eq!(old, current());
        pages.addons.status = Some(current());
        shot(&mut host, &mut pages, "rollback");
    }
}
