//! The archive as the campaign asks for it: definitions and people from
//! the `BWD` group, configurations from the `MEK` group, each by lower-cased
//! name and parsed on demand. This is the [`ResourceSource`] the shell runs
//! on; the campaign walk in `mercs-campaign` carries the same shape as a
//! test fixture, and this is its production form.

use mercs_campaign::progression::{AuthoredPerson, Family, ResourceSource};
use mercs_formats::campaign::{self, Definition};
use mercs_formats::mek::{self, MekConfig};
use mercs_formats::personnel::{self, PersonnelFamily};
use mercs_formats::prj_directory::{self, PrjResourceEntry};
use std::collections::BTreeMap;

/// An opened `MW2.PRJ`, indexed once.
pub struct Archive {
    random_catalog: Option<mercs_campaign::random_contract::Catalog>,
    variants: BTreeMap<String, MekConfig>,
    bytes: Vec<u8>,
    bwd: BTreeMap<String, PrjResourceEntry>,
    mek: BTreeMap<String, PrjResourceEntry>,
}

/// Why an archive could not be indexed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArchiveError {
    /// A group the campaign needs is missing or unreadable.
    Group(&'static str),
}

impl std::fmt::Display for ArchiveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Group(tag) => write!(f, "the archive's {tag} group did not parse"),
        }
    }
}

fn decode_orders(bytes: &[u8]) -> Option<String> {
    let parsed = mercs_formats::bwd::parse(bytes).ok()?;
    let mut orders = Vec::new();
    for chunk in parsed.chunks.iter().filter(|c| c.tag == "ORDR") {
        let payload = &mercs_formats::bwd::chunk_bytes(bytes, chunk).ok()?[8..];
        orders.push(mercs_campaign::authored::decode(payload));
    }
    (!orders.is_empty()).then(|| orders.join("\n\n"))
}

/// Read one briefing from the lobby's shared archive without copying the PRJ.
pub(crate) fn orders_from(bytes: &[u8], name: &str) -> Option<String> {
    decode_orders(bwd_from(bytes, name)?)
}

/// `scene`'s starmate limit from the lobby's shared archive, as
/// [`Archive`]'s own.
pub(crate) fn starmate_limit_from(bytes: &[u8], scene: &str) -> Option<i32> {
    use mercs_formats::starmates;
    starmates::limit(bwd_from(bytes, &starmates::resource_of(scene))?)
}

/// One `BWD` resource's content by name.
fn bwd_from<'a>(bytes: &'a [u8], name: &str) -> Option<&'a [u8]> {
    let group = prj_directory::parse_group(bytes, "BWD").ok()?;
    let id = group
        .symbols
        .iter()
        .find(|s| s.name.eq_ignore_ascii_case(name))?
        .resource_id;
    let entry = group.resources.iter().find(|e| e.id == id)?;
    prj_directory::resource_content(bytes, entry).ok()
}

impl Archive {
    /// Index the two groups the campaign reads. The bytes are kept, so the
    /// archive is read once and resources are sliced from it.
    pub fn open(bytes: Vec<u8>) -> Result<Self, ArchiveError> {
        let index =
            |tag: &'static str| -> Result<BTreeMap<String, PrjResourceEntry>, ArchiveError> {
                let group = prj_directory::parse_group(&bytes, tag)
                    .map_err(|_| ArchiveError::Group(tag))?;
                let names: BTreeMap<u16, String> = group
                    .symbols
                    .iter()
                    .map(|s| (s.resource_id, s.name.to_ascii_lowercase()))
                    .collect();
                Ok(group
                    .resources
                    .iter()
                    .filter_map(|entry| names.get(&entry.id).map(|n| (n.clone(), entry.clone())))
                    .collect())
            };
        let bwd = index("BWD")?;
        let mek = index("MEK")?;
        let mut archive = Self {
            variants: BTreeMap::new(),
            bytes,
            bwd,
            mek,
            random_catalog: None,
        };
        if let Ok(profile) = mercs_addons::active() {
            archive.add_variants(profile);
        }
        Ok(archive)
    }

    fn add_variants(&mut self, profile: &mercs_addons::Resolved) {
        use mercs_campaign::{catalog::chassis_by_key, lab};
        for (alias, variant) in profile.variants() {
            if self.mek.contains_key(alias) {
                continue;
            }
            let (Some(chassis), Some(config)) = (
                chassis_by_key(&alias[..3]),
                self.mek(variant.base())
                    .and_then(|base| variant.apply(base)),
            ) else {
                continue;
            };
            if chassis.tonnage == config.tonnage
                && lab::remaining_tonnage(&config, chassis.technology_base) >= 0
                && (1..=3).all(|i| {
                    let section = &config.pieces[i];
                    lab::armour_ceiling(config.tonnage, i)
                        .is_some_and(|cap| section.armor.saturating_add(section.rear_armor) <= cap)
                })
            {
                self.variants.insert(alias.to_owned(), config);
            }
        }
    }

    /// Bind runtime catalog strings from the user's supported original shell.
    pub fn with_random_catalog(mut self, bytes: &[u8]) -> Result<Self, String> {
        self.random_catalog = Some(mercs_campaign::random_contract::Catalog::from_shell(bytes)?);
        Ok(self)
    }

    /// The archive's bytes, for the client's own readers (the mission
    /// assembler, the chassis models).
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Stock configuration names, then valid profile variants, each sorted.
    pub fn configurations(&self) -> impl Iterator<Item = &str> {
        self.mek
            .keys()
            .chain(self.variants.keys())
            .map(String::as_str)
    }

    /// Whether the `BWD` group carries a resource of this name: a story
    /// scene the mission assembler can be asked for.
    #[must_use]
    pub fn has_scene(&self, name: &str) -> bool {
        self.bwd.contains_key(&name.to_ascii_lowercase())
    }

    fn bwd_content(&self, name: &str) -> Option<&[u8]> {
        let entry = self.bwd.get(&name.to_ascii_lowercase())?;
        prj_directory::resource_content(&self.bytes, entry).ok()
    }
}

/// A personnel record's text. The bytes are Windows-1252 as the campaign's
/// other prose is (the biographies write their apostrophes as `0x92`), so
/// they go through the one decoder; read as UTF-8 each became U+FFFD.
fn text(bytes: &[u8]) -> String {
    mercs_campaign::authored::decode(bytes)
}

impl ResourceSource for Archive {
    fn random_catalog(&self) -> Option<&mercs_campaign::random_contract::Catalog> {
        self.random_catalog.as_ref()
    }
    fn random_bwd(&self, name: &str) -> Option<Vec<u8>> {
        if !name.is_ascii() {
            return None;
        }
        self.bwd_content(&name[..name.len().min(8)])
            .map(<[u8]>::to_vec)
            .or_else(|| {
                if name.eq_ignore_ascii_case("userstar") {
                    mercs_campaign::random_contract::disc_anchor(&mercs_addons::sha(&self.bytes))
                } else {
                    None
                }
            })
    }
    fn random_seed(&self) -> u32 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| (d.as_millis() % 256_000_000) as u32)
    }

    fn briefing_orders(&self, name: &str) -> Option<String> {
        let bytes = self.bwd_content(name)?;
        decode_orders(bytes)
    }
    fn definition(&self, name: &str) -> Option<Definition> {
        campaign::parse(self.bwd_content(name)?).ok()
    }

    fn starmate_limit(&self, scene: &str) -> Option<i32> {
        use mercs_formats::starmates;
        starmates::limit(self.bwd_content(&starmates::resource_of(scene))?)
    }

    fn mek(&self, name: &str) -> Option<MekConfig> {
        let key = name.to_ascii_lowercase();
        if let Some(config) = self.variants.get(&key) {
            return Some(config.clone());
        }
        let entry = self.mek.get(&key)?;
        let content = prj_directory::resource_content(&self.bytes, entry).ok()?;
        mek::parse(content).ok()
    }

    fn person(&self, name: &str) -> Option<AuthoredPerson> {
        let content = self.bwd_content(name)?;
        if content.len() < 12 {
            return None;
        }
        let total = u32::from_le_bytes([content[4], content[5], content[6], content[7]]) as usize;
        let chunks = content.get(12..total.min(content.len()))?;
        let resource = personnel::parse_authored(chunks).ok()?;
        let record = resource.records.first()?;
        let span = |s: personnel::ContentSpan| text(&chunks[s.offset..s.end()]);
        Some(AuthoredPerson {
            family: match record.family {
                PersonnelFamily::A => Family::Crew,
                PersonnelFamily::B => Family::Support,
            },
            name: span(record.name),
            attributes: record.attributes.0,
            salary: record.salary_rate,
            text_a: span(record.text_3c),
            text_b: span(record.text_4c),
            biography: record.description.map(|d| span(d.body)).unwrap_or_default(),
        })
    }
}

#[cfg(test)]
#[test]
fn addon_variant_cycles_in_instant_action_and_preserves_lab_mass() {
    use crate::instant_action::SetupPage;
    use mercs_addons::{Package, Resolved};
    use mercs_campaign::lab;
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/addons/samples/keel");
    let profile = Resolved::resolve(vec![Package::open(&folder).unwrap()]).unwrap();
    let mut bytes = vec![0; mek::FIXED_LEN + mek::VARIABLE_RECORD_LEN + mek::TRAILER_LEN];
    bytes[0] = 75;
    bytes[4] = 3;
    bytes[16] = 1;
    for i in 1..=3 {
        let offset = mek::HEADER_LEN + i * mek::PIECE_LEN;
        bytes[offset] = 12;
        bytes[offset + 4] = 2;
    }
    let entry = PrjResourceEntry {
        id: 1,
        stored_offset: 0,
        stored_size: bytes.len() as u32,
        content_offset: 0,
        content_size: bytes.len() as u32,
        legacy_read_size: bytes.len() as u32,
    };
    let mut source = Archive {
        random_catalog: None,
        variants: BTreeMap::new(),
        bytes,
        bwd: BTreeMap::new(),
        mek: BTreeMap::from([("tbr00std".into(), entry)]),
    };
    assert!(source.mek("tbrzkeel").is_none());
    source.add_variants(&profile);
    let mut page = SetupPage::new(&source, source.configurations(), 13);
    assert_eq!(page.setup().player, ["tbr00std"]);
    page.cycle_variant(0, 1);
    assert_eq!(page.setup().player, ["tbrzkeel"]);
    let stock = source.mek("tbr00std").unwrap();
    let variant = source.mek("TBRZKEEL").unwrap();
    assert_eq!(variant.display_name, "Keel");
    assert_eq!(variant.weapons, stock.weapons);
    assert_eq!(
        lab::consumed_tonnage(&variant, 0),
        lab::consumed_tonnage(&stock, 0)
    );
    assert_eq!(
        (variant.pieces[2].armor, variant.pieces[2].rear_armor),
        (9, 5)
    );
    source.variants.clear();
    source.bytes[mek::HEADER_LEN + mek::PIECE_LEN] = 1;
    source.add_variants(&profile);
    assert!(source.mek("tbrzkeel").is_none());
    source.bytes[mek::HEADER_LEN + mek::PIECE_LEN] = 40;
    source.add_variants(&profile);
    assert!(source.mek("tbrzkeel").is_none());
}

/// **Instant Action's lists offer the original's `00std` to `49std`** of
/// every chassis, and an add-on's variants, by their names: an archive of five
/// Timber Wolf configurations offers the standard two, in the cycle and the
/// list alike, and keeps the other three for a saved design built on one.
#[cfg(test)]
#[test]
fn instant_action_offers_standard_configurations_alone() {
    use crate::instant_action::{Point, SetupPage, offered};
    let mut bytes = vec![0; mek::FIXED_LEN + mek::VARIABLE_RECORD_LEN + mek::TRAILER_LEN];
    bytes[0] = 75;
    bytes[4] = 3;
    bytes[16] = 1;
    let entry = PrjResourceEntry {
        id: 1,
        stored_offset: 0,
        stored_size: bytes.len() as u32,
        content_offset: 0,
        content_size: bytes.len() as u32,
        legacy_read_size: bytes.len() as u32,
    };
    let names = ["tbr00std", "tbr01std", "tbr00trn", "tbrfastd", "tbr50std"];
    let source = Archive {
        random_catalog: None,
        variants: BTreeMap::new(),
        bytes,
        bwd: BTreeMap::new(),
        mek: names.iter().map(|n| ((*n).into(), entry.clone())).collect(),
    };
    let mut page = SetupPage::new(&source, source.configurations(), 1);
    let wolf = &page.roster[0];
    assert_eq!(wolf.variants, ["tbr00std", "tbr01std"]);
    assert_eq!(wolf.unlisted, ["tbr00trn", "tbr50std", "tbrfastd"]);
    page.cycle_variant(0, 1);
    page.cycle_variant(0, 1);
    assert_eq!(page.setup().player, ["tbr00std"], "two steps round");
    page.cycle_variant(0, -1);
    assert_eq!(page.setup().player, ["tbr01std"], "and back to the last");
    // A saved design's base still has a point, which the cycle leaves.
    let base = page.point_of("TBR50STD").expect("held");
    assert_eq!(
        base,
        Point::Mech {
            chassis: 0,
            variant: 3
        }
    );
    page.set_point(0, base);
    assert_eq!(page.setup().player, ["tbr50std"]);
    page.cycle_variant(0, 1);
    assert_eq!(page.setup().player, ["tbr00std"]);
    // The rule, by the name alone: the original's `00std` to `49std`, and
    // an add-on's variant (`xxxz` and its four-character code).
    for name in ["tbr00std", "tbr49std", "ELE02STD", "tbrzkeel", "atlz0001"] {
        assert!(offered(name), "{name}");
    }
    for name in [
        "tbr00trn", "frm02trn", "TBRFASTD", "atl50std", "jnr00TRN", "cmd51std", "jen53std",
        "jenfbstd", "pntfdstd", "frm01afu", "ele00spc",
    ] {
        assert!(!offered(name), "{name}");
    }
}

/// **The archive's lists, chassis by chassis** (the census of 2026-12-21):
/// the Timber Wolf offers `tbr00std` to `tbr04std` and nothing else; no
/// chassis offers a training, `fastd`, `50std` to `53std`, `fbstd` to
/// `fdstd`, `01afu` or `00spc` configuration (92 of the 219 its 62 chassis
/// hold), and every one of the 62 is still offered: the six that held the
/// last four kinds keep their `00std` to `49std`.
#[test]
#[ignore = "needs MERCS_PRJ"]
fn instant_action_lists_of_the_archive() {
    use crate::instant_action::SetupPage;
    let path = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
    let archive = Archive::open(std::fs::read(&path).unwrap()).unwrap();
    let mut page = SetupPage::new(&archive, archive.configurations(), 1);
    // The census of the four kinds left out last: each configuration, its
    // chassis, and how many configurations that chassis offers without it.
    let later = |name: &str| {
        matches!(
            &name[3..],
            "51std" | "52std" | "53std" | "fbstd" | "fcstd" | "fdstd" | "01afu" | "00spc"
        )
    };
    let mut census = 0;
    for chassis in &page.roster {
        let without: Vec<&String> = chassis.variants.iter().filter(|v| !later(v)).collect();
        for name in chassis.variants.iter().chain(&chassis.unlisted) {
            if later(name) {
                census += 1;
                println!(
                    "CENSUS {name} chassis {}: {} offered without it {:?}",
                    chassis.key,
                    without.len(),
                    without
                );
            }
        }
    }
    println!("CENSUS {census} configurations of the four kinds");
    assert_eq!(census, 21);
    let lists: Vec<(&str, Vec<&str>)> = ["cmd", "jen", "pnt", "frm", "ktf", "ele"]
        .into_iter()
        .map(|key| {
            let chassis = page.roster.iter().find(|c| c.key == key).expect(key);
            (key, chassis.variants.iter().map(String::as_str).collect())
        })
        .collect();
    assert_eq!(
        lists,
        [
            ("cmd", vec!["cmd00std"]),
            ("jen", vec!["jen00std"]),
            ("pnt", vec!["pnt00std"]),
            (
                "frm",
                vec!["frm00std", "frm01std", "frm02std", "frm03std", "frm04std"]
            ),
            (
                "ktf",
                vec!["ktf00std", "ktf01std", "ktf02std", "ktf03std", "ktf04std"]
            ),
            ("ele", vec!["ele00std", "ele01std", "ele02std"]),
        ]
    );
    let wolf = page.roster.iter().find(|c| c.key == "tbr").unwrap();
    assert_eq!(
        wolf.variants,
        ["tbr00std", "tbr01std", "tbr02std", "tbr03std", "tbr04std"]
    );
    let mut cycle = Vec::new();
    for _ in 0..6 {
        cycle.extend(page.setup().player);
        page.cycle_variant(0, 1);
    }
    assert_eq!(
        cycle,
        [
            "tbr00std", "tbr01std", "tbr02std", "tbr03std", "tbr04std", "tbr00std"
        ]
    );
    page.cycle_variant(0, -1);
    assert_eq!(page.setup().player, ["tbr00std"]);
    page.cycle_variant(0, -1);
    assert_eq!(page.setup().player, ["tbr04std"], "left from the first");
    let offered: Vec<&String> = page.roster.iter().flat_map(|c| &c.variants).collect();
    let unlisted: Vec<&String> = page.roster.iter().flat_map(|c| &c.unlisted).collect();
    println!(
        "Instant Action: {} chassis, {} configurations offered, {} unlisted",
        page.roster.len(),
        offered.len(),
        unlisted.len()
    );
    for name in &offered {
        let tail = name.as_bytes();
        assert!(
            tail[3..5].iter().all(u8::is_ascii_digit) && tail[3] <= b'4' && name.ends_with("std"),
            "{name} is offered"
        );
    }
    for left in [
        "cmd51std", "jen53std", "pntfdstd", "frm01afu", "ktf01afu", "ele00spc",
    ] {
        assert!(!offered.iter().any(|o| *o == left), "{left} is offered");
        assert!(unlisted.iter().any(|u| *u == left), "{left} is held");
    }
    // 21 more leave the lists than item 109's 71, and no chassis goes.
    assert_eq!(
        (page.roster.len(), offered.len(), unlisted.len()),
        (62, 127, 92)
    );
}

#[test]
#[ignore = "requires an isolated local game folder"]
fn verified_disc_launch() {
    let path = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
    let archive = Archive::open(std::fs::read(&path).unwrap())
        .unwrap()
        .with_random_catalog(&std::fs::read(path.with_file_name("MW2SHELL.DLL")).unwrap())
        .unwrap();
    for seed in [42, 720, 105] {
        let mut shell = crate::Shell::new(crate::saves::SaveStore::new(
            std::env::temp_dir().join("ia-test"),
        ));
        shell.open_instant_action_setup(&archive, seed);
        let result = shell.launch_instant_action(&archive);
        assert!(
            matches!(result, crate::Effect::InstantActionMission(_)),
            "seed {seed}: {:?}",
            shell.instant_action.and_then(|s| s.refusal)
        );
        println!("Instant Action built with seed {seed}");
    }
}
