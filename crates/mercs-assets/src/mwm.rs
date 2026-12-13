//! The MercNet maps as an asset source over the archive.
//!
//! A map's `.MWM` (a tar archive, [`mercs_formats::mwm`]) holds its own `BWD`
//! resources and nothing else the world draws: every `POLY`, `CEL` and `PAL`,
//! the planet's surface library, the sky and the Mechs come from `MW2.PRJ`.
//!
//! **The archive wins; the map fills in beneath it.** The shell starts the
//! simulation with `<id>scn1 -T=MISSIONS\<id>.mwm`; the simulation opens the tar
//! itself and, for every `BWD` name, looks in the archive's name table first and
//! in the tar's members second (`0x10013AC0`, `0x10061C9E`; see
//! `docs/behavior/netmech.md`). An include neither holds falls back to a loose
//! `<name>.BWD` in the working directory, which is how the shell's per-player
//! `en00star`..`en07star` arrive. The order matters on shipped data once: BAS1's
//! `br0npal1` differs from the archive's (its palette slots 12 to 15 name `PAL`
//! 110 in the map, 108 in the archive), and the original flies the archive's.
//!
//! Two shapes, for the two ways the workspace reads `BWD` resources:
//!
//! - [`MercNetMap::layer_under`] adds the map's resources beneath the
//!   folded-name map [`crate::mission_runtime::bwd_resources`] returns, which is
//!   what a closure walk and the mission build read.
//! - [`MwmSource`] is an [`AssetSource`] for the `BWD` group, pushed beneath an
//!   [`crate::ArchiveSource`] in an [`crate::AssetResolver`] (`push_base` after
//!   the archive).
//!
//! **Where the players stand** (phase 2): no map's groups hold a spawn. Each
//! group `g` has a start file `<id>st<g>1` holding one `NAVP` marker of group
//! `g` (its position and its `16.16` heading), which group `g`'s mission table
//! binds as objective zero, so the ordinary group placement stands the group
//! there; and the scene includes `en<gg>star` for each group, the star file
//! the shell writes at launch with that group's Mechs in it. [`star_files`]
//! writes those, and [`MercNetMap::seat`] lays a map and its pilots' star
//! files beneath the archive.
//!
//! Nothing in this module is reachable from a single-player load: nothing
//! calls it but a caller that asked for a map.

mod arena;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mercs_formats::bwd::{self, NavigationMarkerRecord};
use mercs_formats::bwd_graph;
use mercs_formats::mwm::{self, MwmArchive, MwmError};

use crate::{AssetError, AssetKey, AssetSource};

/// The install tree's directory of map archives, beside `MW2.PRJ`.
pub const MAP_DIRECTORY: &str = "Missions";

/// The archive group a map's members stand in.
pub const MAP_GROUP: &str = "BWD";

/// One map: its archive file's stem (`BAS1`), where it was read from, and its
/// members.
#[derive(Debug, Clone)]
pub struct MercNetMap {
    pub id: String,
    pub path: PathBuf,
    pub archive: MwmArchive,
}

/// What laying a map beneath a resource map did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layered {
    /// Folded names the map added, which the archive does not hold.
    pub added: Vec<String>,
    /// Folded names both hold whose bytes are the same.
    pub identical: Vec<String>,
    /// Folded names both hold whose bytes differ; the archive's are kept, as
    /// the original keeps them.
    pub shadowed: Vec<String>,
}

#[derive(Debug)]
pub enum MapError {
    Io(std::io::Error),
    Tar(MwmError),
}

impl std::fmt::Display for MapError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MapError::Io(error) => write!(f, "{error}"),
            MapError::Tar(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for MapError {}

impl MercNetMap {
    /// Read one map archive.
    ///
    /// # Errors
    ///
    /// The file could not be read, or is not a tar archive this reader takes.
    pub fn read(path: &Path) -> Result<Self, MapError> {
        let bytes = std::fs::read(path).map_err(MapError::Io)?;
        Self::from_bytes(path, &bytes)
    }

    /// Parse exactly the bytes the network identity hashes.
    pub fn from_bytes(path: &Path, bytes: &[u8]) -> Result<Self, MapError> {
        let archive = mwm::parse(bytes).map_err(MapError::Tar)?;
        let id = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().to_ascii_uppercase())
            .unwrap_or_default();
        Ok(Self {
            id,
            path: path.to_path_buf(),
            archive,
        })
    }

    /// The map's `BWD` members keyed by folded name, as
    /// [`crate::mission_runtime::bwd_resources`] keys the archive's.
    #[must_use]
    pub fn bwd_resources(&self) -> BTreeMap<String, Vec<u8>> {
        self.archive
            .bwd_members()
            .map(|(stem, bytes)| (bwd_graph::fold_name(stem), bytes.to_vec()))
            .collect()
    }

    /// Add the map's `BWD` resources beneath `resources`: a name `resources`
    /// already holds keeps its bytes, as the simulation looks in the archive
    /// before the tar.
    pub fn layer_under(&self, resources: &mut BTreeMap<String, Vec<u8>>) -> Layered {
        let mut layered = Layered::default();
        for (name, bytes) in self.bwd_resources() {
            match resources.get(&name) {
                None => {
                    layered.added.push(name.clone());
                    resources.insert(name, bytes);
                }
                Some(existing) if *existing == bytes => layered.identical.push(name),
                Some(_) => layered.shadowed.push(name),
            }
        }
        layered
    }

    /// The scene the simulation loads as the root, `<id>scn1`: the shell
    /// names it on the command line. The `basewarN`, `fre4allN` and
    /// `falldown` members that include it, and `<id>map1`, are never loaded.
    #[must_use]
    pub fn scene(&self) -> String {
        bwd_graph::fold_name(&format!("{}scn1", self.id))
    }

    /// The map's display name: the first line of its `<id>name.txt`. Every
    /// shipped name file carries a second line, `&X`, which is not part of the
    /// name.
    #[must_use]
    pub fn display_name(&self) -> Option<String> {
        self.text("name")
            .map(|text| text.lines().next().unwrap_or_default().to_string())
    }

    /// One of the map's text members by its suffix (`name`, `brf0`, `lim1`...).
    #[must_use]
    pub fn text(&self, suffix: &str) -> Option<String> {
        self.archive
            .text(&format!("{}{suffix}.txt", self.id.to_ascii_lowercase()))
    }

    /// **The map's starts**, one per group in group order: each start file
    /// `<id>st<g>1`'s marker. Eight on a free-for-all map, two on a team map.
    #[must_use]
    pub fn starts(&self) -> Vec<Start> {
        let members = self.bwd_resources();
        (0..STAR_FILES)
            .filter_map(|group| {
                let resource = bwd_graph::fold_name(&format!("{}st{group}1", self.id));
                let bytes = members.get(&resource)?;
                let file = bwd::parse(bytes).ok()?;
                let marker = bwd::navigation_markers(bytes, &file)
                    .ok()?
                    .into_iter()
                    .next()?;
                Some(Start {
                    group,
                    resource,
                    marker,
                })
            })
            .collect()
    }

    /// **Whether the map is free for all** (its `lim0`'s mode word, `FREE`
    /// or `TEAM`; netmech.md, *Maps*): nine of the thirteen shipped maps,
    /// each with eight starts. A map with no `lim0` is free for all when it
    /// has more than a team map's two starts.
    #[must_use]
    pub fn free_for_all(&self) -> bool {
        match self.text("lim0") {
            Some(text) => text
                .split_whitespace()
                .next()
                .is_some_and(|word| word.eq_ignore_ascii_case("FREE")),
            None => self.starts().len() > 2,
        }
    }

    /// **The map seated**: its `BWD` members beneath `resources`
    /// ([`Self::layer_under`]), and beneath both the star file of every group
    /// a seat names ([`star_files`]), as the simulation finds a loose include
    /// last. The assembly seats pilots in spawn order, star file by star file,
    /// so seat `p` is pilot `p` when the seats come in group order, which is
    /// asked.
    ///
    /// # Errors
    ///
    /// A seat names a group the map has no start for, or comes before a seat
    /// of a lower group.
    pub fn seat(
        &self,
        resources: &mut BTreeMap<String, Vec<u8>>,
        seats: &[Seat],
    ) -> Result<Layered, SeatError> {
        let starts: Vec<u8> = self.starts().iter().map(|start| start.group).collect();
        for (at, seat) in seats.iter().enumerate() {
            if !starts.contains(&seat.group) {
                return Err(SeatError::NoStart {
                    seat: at,
                    group: seat.group,
                });
            }
            if at > 0 && seat.group < seats[at - 1].group {
                return Err(SeatError::OutOfOrder { seat: at });
            }
        }
        let mut layered = self.layer_under(resources);
        for (name, bytes) in star_files(seats) {
            match resources.entry(name.clone()) {
                std::collections::btree_map::Entry::Occupied(_) => layered.shadowed.push(name),
                std::collections::btree_map::Entry::Vacant(slot) => {
                    slot.insert(bytes);
                    layered.added.push(name);
                }
            }
        }
        Ok(layered)
    }
}

/// The star files a scene can include, `en00star` to `en07star`: the shell
/// writes one per group (`0x100387D0`), and a map seats at most eight.
pub const STAR_FILES: u8 = 8;

/// **The group each seat flies in** (ADR 0133, a labelled stand-in: the
/// owner places the real extra starts later). A seat stands at its
/// [`Seat::group`]'s start, as [`MercNetMap::seat`] writes it: the first
/// of a group at the start itself, each later one in the group's
/// formation beside it (the start's star file's next record). On a team
/// map every seat keeps his squad's group. **On a free-for-all map a seat
/// past the first of his start's group is given a group of his own**, the
/// next from [`STAR_FILES`] (8) up to the sixteen groups
/// (`mercs_sim::formation::GROUP_CAPACITY`), in seat order, so the ninth
/// to sixteenth pilots on a map of eight starts are every other pilot's
/// enemy, not a groupmate's friend; a seat past the sixteen groups keeps
/// his start's. The server and every client derive it from the same map
/// and seats, so the wire carries nothing new.
#[must_use]
pub fn own_groups(seats: &[Seat], free_for_all: bool) -> Vec<u8> {
    let capacity = u8::try_from(mercs_sim::formation::GROUP_CAPACITY).unwrap_or(u8::MAX);
    let mut taken: Vec<u8> = Vec::new();
    let mut next = STAR_FILES;
    seats
        .iter()
        .map(|seat| {
            if !free_for_all || !taken.contains(&seat.group) {
                taken.push(seat.group);
                return seat.group;
            }
            while taken.contains(&next) {
                next = next.saturating_add(1);
            }
            if next >= capacity {
                return seat.group;
            }
            taken.push(next);
            next
        })
        .collect()
}

/// One group's start: its start file's folded name and its one marker, in
/// the file's own frame (`instantiate::marker_position` puts it in the
/// scene's, as the group placement does).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub group: u8,
    pub resource: String,
    pub marker: NavigationMarkerRecord,
}

/// **A pilot's seat on a map**: the group he flies in (on a free-for-all map
/// his own, on a team map his squad's) and the Mech his star file names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seat {
    pub group: u8,
    /// The chassis `BWD` resource (`timbrwlf`), at most eight bytes.
    pub chassis: String,
    /// The `MEK` configuration (`tbr00std`), at most eight bytes.
    pub configuration: String,
    /// What the HUD calls the Mech (the spawn's `+0x36`), at most 21 bytes.
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SeatError {
    NoStart { seat: usize, group: u8 },
    OutOfOrder { seat: usize },
}

impl std::fmt::Display for SeatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SeatError::NoStart { seat, group } => {
                write!(f, "seat {seat} names group {group}, which has no start")
            }
            SeatError::OutOfOrder { seat } => {
                write!(f, "seat {seat} comes before a seat of a lower group")
            }
        }
    }
}

impl std::error::Error for SeatError {}

/// A star file's folded name, `en<gg>star`.
#[must_use]
pub fn star_name(group: u8) -> String {
    format!("en{group:02}star")
}

/// **The star files the shell would write** for `seats`, one per group named,
/// keyed by folded name. Each is the form the random mission generator's
/// leftovers beside `MW2.PRJ` show (`userstar.bwd`, `en01star.bwd`: a `REV`
/// of `1.22`, an empty `DTBL`, then one 100-byte `GPS` record per Mech),
/// with every seat of the group in order, the first its formation anchor.
///
/// Each record **selects its group as the player's** (`+0x0E` of zero, as
/// `userstar` does): the original reads a player's group from his star
/// file's record with role zero (`0x100732E9`), and on a server every pilot
/// is a player. The chassis is named, not numbered: `+0x08` and `+0x0A` are
/// `-1`, the by-name sentinel, where the generator's leftovers carry the
/// archive's identifiers (this project resolves a spawn's chassis by name).
/// The serialized state is zero (no AI flies it), the objective-kind mask
/// `6` and the contact flags `0x0400`, as `userstar` and 450 of the 469
/// shipped spawns.
#[must_use]
pub fn star_files(seats: &[Seat]) -> BTreeMap<String, Vec<u8>> {
    let mut by_group: BTreeMap<u8, Vec<&Seat>> = BTreeMap::new();
    for seat in seats {
        by_group.entry(seat.group).or_default().push(seat);
    }
    by_group
        .into_iter()
        .map(|(group, seats)| {
            let records: Vec<Vec<u8>> = seats
                .iter()
                .enumerate()
                .map(|(at, seat)| spawn_record(seat, at == 0))
                .collect();
            (star_name(group), star_file(&records))
        })
        .collect()
}

const STAR_REVISION: &[u8; 4] = b"1.22";

fn chunk(tag: &[u8; 4], size: usize) -> Vec<u8> {
    let mut bytes = vec![0; size];
    bytes[..4].copy_from_slice(tag);
    bytes[4..8].copy_from_slice(&u32::try_from(size).unwrap_or(u32::MAX).to_le_bytes());
    bytes
}

/// `text` into `field`, cut to leave the field's terminator.
fn put_text(field: &mut [u8], text: &str) {
    let room = field.len().saturating_sub(1);
    for (out, byte) in field.iter_mut().zip(text.bytes().take(room)) {
        *out = byte;
    }
}

fn spawn_record(seat: &Seat, anchor: bool) -> Vec<u8> {
    let mut record = chunk(b"GPS\0", bwd::ACTOR_SPAWN_CHUNK_LEN);
    record[0x08..0x0C].copy_from_slice(&[0xFF; 4]);
    record[0x0C] = seat.group;
    record[0x0D] = u8::from(anchor);
    record[0x0E] = 0;
    record[0x20..0x22].copy_from_slice(&6_u16.to_le_bytes());
    record[0x22..0x24].copy_from_slice(&0x0400_u16.to_le_bytes());
    put_text(&mut record[0x24..0x2D], &seat.chassis);
    put_text(&mut record[0x2D..0x36], &seat.configuration);
    put_text(&mut record[0x36..0x4C], &seat.label);
    record
}

fn star_file(records: &[Vec<u8>]) -> Vec<u8> {
    let mut revision = chunk(b"REV\0", 12);
    revision[8..12].copy_from_slice(STAR_REVISION);
    let budget = chunk(b"DTBL", bwd::BUDGET_CHUNK_LEN);
    let chunks: Vec<&[u8]> = [revision.as_slice(), budget.as_slice()]
        .into_iter()
        .chain(records.iter().map(Vec::as_slice))
        .collect();
    let size = bwd::HEADER_LEN + chunks.iter().map(|c| c.len()).sum::<usize>();
    let largest = chunks.iter().map(|c| c.len()).max().unwrap_or(0);
    let mut out = Vec::with_capacity(size);
    out.extend_from_slice(b"BWD\0");
    out.extend_from_slice(&u32::try_from(size).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(&u32::try_from(largest).unwrap_or(u32::MAX).to_le_bytes());
    for chunk in chunks {
        out.extend_from_slice(chunk);
    }
    out
}

/// Every map archive in the `Missions` directory beside `archive`, in name
/// order. The directory's and the files' case are not relied on.
#[must_use]
pub fn maps_beside_archive(archive: &Path) -> Vec<PathBuf> {
    let Some(parent) = archive.parent() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(parent) else {
        return Vec::new();
    };
    let Some(directory) = entries.flatten().map(|e| e.path()).find(|path| {
        path.is_dir()
            && path
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case(MAP_DIRECTORY))
    }) else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut maps: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("mwm"))
        })
        .collect();
    maps.sort();
    maps
}

/// A map as an [`AssetSource`] for the `BWD` group: push it beneath the
/// archive, which the simulation searches first.
pub struct MwmSource {
    label: String,
    resources: BTreeMap<String, Vec<u8>>,
}

impl MwmSource {
    #[must_use]
    pub fn new(map: &MercNetMap) -> Self {
        Self {
            label: format!("{}.MWM", map.id),
            resources: map.bwd_resources(),
        }
    }
}

impl AssetSource for MwmSource {
    fn describe(&self) -> &str {
        &self.label
    }

    fn load(&self, key: &AssetKey) -> Option<Result<Vec<u8>, AssetError>> {
        if key.group != MAP_GROUP {
            return None;
        }
        self.resources
            .get(&bwd_graph::fold_name(&key.name))
            .cloned()
            .map(Ok)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AssetResolver;
    use mercs_formats::mwm::MwmMember;

    fn map(members: &[(&str, &[u8])]) -> MercNetMap {
        MercNetMap {
            id: "BAS1".into(),
            path: PathBuf::from("Missions/BAS1.MWM"),
            archive: MwmArchive {
                members: members
                    .iter()
                    .map(|(name, bytes)| MwmMember {
                        name: (*name).into(),
                        bytes: bytes.to_vec(),
                    })
                    .collect(),
            },
        }
    }

    #[test]
    fn a_map_lays_its_bwd_members_beneath_the_archive_and_says_how() {
        let map = map(&[
            ("bas1name.txt", b"Commander's Honor\r\n"),
            ("bas1scn1.bwd", b"scene"),
            ("mercxpl1.bwd", b"same"),
            ("SKYDOME.BWD", b"mine"),
        ]);
        let mut resources = BTreeMap::new();
        resources.insert("mercxpl1".to_string(), b"same".to_vec());
        resources.insert("skydome".to_string(), b"archive".to_vec());
        resources.insert("sig1map1".to_string(), b"kept".to_vec());
        let layered = map.layer_under(&mut resources);
        assert_eq!(layered.added, ["bas1scn1"]);
        assert_eq!(layered.identical, ["mercxpl1"]);
        assert_eq!(layered.shadowed, ["skydome"]);
        assert_eq!(resources["bas1scn1"], b"scene");
        assert_eq!(resources["skydome"], b"archive");
        assert_eq!(resources["sig1map1"], b"kept");
        assert_eq!(map.scene(), "bas1scn1");
        // Text members are the shell's, not resources.
        assert!(!resources.contains_key("bas1name"));
        assert_eq!(map.display_name().as_deref(), Some("Commander's Honor"));
    }

    #[test]
    fn a_map_source_beneath_the_archive_answers_what_the_archive_lacks() {
        /// The archive: `BWD/SKYDOME`, `BWD/BR0NPAL1` and any `POLY`.
        struct Archive;
        impl AssetSource for Archive {
            fn describe(&self) -> &str {
                "MW2.PRJ"
            }
            fn load(&self, key: &AssetKey) -> Option<Result<Vec<u8>, AssetError>> {
                let held = key.group == "POLY"
                    || (key.group == "BWD" && ["SKYDOME", "BR0NPAL1"].contains(&key.name.as_str()));
                held.then(|| Ok(b"archive".to_vec()))
            }
        }
        let mut resolver = AssetResolver::new();
        resolver.push_base(Box::new(Archive));
        resolver.push_base(Box::new(MwmSource::new(&map(&[
            ("bas1scn1.bwd", b"scene"),
            ("br0npal1.bwd", b"the map's"),
        ]))));
        let (bytes, from) = resolver.load(&AssetKey::new("BWD", "BAS1SCN1")).unwrap();
        assert_eq!((bytes.as_slice(), from), (&b"scene"[..], "BAS1.MWM"));
        let (bytes, from) = resolver.load(&AssetKey::new("BWD", "BR0NPAL1")).unwrap();
        assert_eq!((bytes.as_slice(), from), (&b"archive"[..], "MW2.PRJ"));
        let (_, from) = resolver.load(&AssetKey::new("BWD", "SKYDOME")).unwrap();
        assert_eq!(from, "MW2.PRJ");
        assert!(resolver.load(&AssetKey::new("BWD", "EN00STAR")).is_err());
    }

    fn seat(group: u8, chassis: &str, configuration: &str) -> Seat {
        Seat {
            group,
            chassis: chassis.into(),
            configuration: configuration.into(),
            label: format!("Pilot {group}"),
        }
    }

    /// A start file as the maps carry it: `REV`, `DTBL`, one `NAVP` of
    /// `group` at `(x, y, z)` facing `heading` degrees.
    fn start_file(group: u8, x: i32, y: i32, z: i32, heading: i32) -> Vec<u8> {
        let mut marker = chunk(b"NAVP", bwd::NAV_POINT_CHUNK_LEN);
        marker[0x08..0x0C].copy_from_slice(&x.to_le_bytes());
        marker[0x0C..0x10].copy_from_slice(&y.to_le_bytes());
        marker[0x10..0x14].copy_from_slice(&z.to_le_bytes());
        marker[0x14..0x18].copy_from_slice(&(heading << 16).to_le_bytes());
        marker[0x1E..0x20].copy_from_slice(&i16::from(group).to_le_bytes());
        marker[0x20..0x22].copy_from_slice(&100_u16.to_le_bytes());
        star_file(&[marker])
    }

    #[test]
    fn a_star_file_holds_its_groups_seats_in_order_each_selecting_its_group() {
        let files = star_files(&[
            seat(0, "timbrwlf", "tbr00std"),
            seat(2, "catapult", "cat00std"),
            seat(2, "a-very-long-name", "crb00std"),
        ]);
        assert_eq!(
            files.keys().collect::<Vec<_>>(),
            ["en00star", "en02star"],
            "one file per group named"
        );
        // One record: 152 bytes, as the generator's leftovers.
        assert_eq!(files["en00star"].len(), 152);
        let bytes = &files["en02star"];
        let file = bwd::parse(bytes).expect("a BWD");
        let tags: Vec<&str> = file.chunks.iter().map(|c| c.tag.as_str()).collect();
        assert_eq!(tags, ["REV\0", "DTBL", "GPS\0", "GPS\0"]);
        let records = bwd::actor_spawn_records(bytes, &file).expect("spawns");
        let read: Vec<_> = records
            .iter()
            .map(|r| {
                (
                    r.authored_group_index,
                    r.formation_anchor,
                    r.selects_player_group(),
                    r.resource_name.as_str(),
                    r.configuration_name.as_str(),
                    r.label_a.as_str(),
                    r.authored_flags,
                    r.authored_kind_mask,
                    r.resource_id,
                )
            })
            .collect();
        assert_eq!(
            read,
            [
                (
                    2, true, true, "catapult", "cat00std", "Pilot 2", 0x0400, 6, -1
                ),
                (
                    2, false, true, "a-very-l", "crb00std", "Pilot 2", 0x0400, 6, -1
                ),
            ]
        );
        assert_eq!(
            bwd::classify_reference(records[0].resource_id, &records[0].resource_name),
            bwd::ReferenceResolution::ByName
        );
    }

    /// **A star file is the random generator's `userstar`, but for the
    /// chassis's identifier**: the leftover beside `MW2.PRJ` (a Catapult
    /// `CAT00std` called `MechWarrior` in group 0) and ours for the same seat
    /// agree byte for byte outside `+0x08..+0x0C` of the `GPS` record, where
    /// the generator numbers the chassis and this project names it (`-1`).
    #[test]
    #[ignore = "needs an original install tree; set MERCS_PRJ"]
    fn a_star_file_is_the_generators_userstar_but_for_the_chassis_identifier() {
        let archive = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
        let leftover = std::fs::read(Path::new(&archive).with_file_name("userstar.bwd"))
            .expect("userstar.bwd beside MW2.PRJ");
        let ours = &star_files(&[Seat {
            group: 0,
            chassis: "catapult".into(),
            configuration: "CAT00std".into(),
            label: "MechWarrior".into(),
        }])["en00star"];
        assert_eq!(ours.len(), leftover.len());
        let record = 12 + 12 + bwd::BUDGET_CHUNK_LEN;
        let differing: Vec<usize> = (0..ours.len())
            .filter(|at| ours[*at] != leftover[*at])
            .collect();
        assert!(
            differing
                .iter()
                .all(|at| (record + 0x08..record + 0x0C).contains(at)),
            "bytes differ at {differing:x?}"
        );
    }

    #[test]
    fn a_map_seats_its_pilots_at_its_starts_in_group_order() {
        let map = map(&[
            ("bas1scn1.bwd", b"scene"),
            ("bas1st01.bwd", &start_file(0, 0, 14_500, -50_000, 0)),
            ("bas1st11.bwd", &start_file(1, 0, 12_000, 50_000, 180)),
        ]);
        let starts = map.starts();
        assert_eq!(
            starts
                .iter()
                .map(|s| (
                    s.group,
                    s.resource.as_str(),
                    s.marker.position_z,
                    s.marker.scalar_16_16 >> 16
                ))
                .collect::<Vec<_>>(),
            [(0, "bas1st01", -50_000, 0), (1, "bas1st11", 50_000, 180)]
        );

        let mut resources = BTreeMap::new();
        let seats = [
            seat(0, "timbrwlf", "tbr00std"),
            seat(1, "catapult", "cat00std"),
        ];
        let layered = map.seat(&mut resources, &seats).expect("seated");
        assert!(layered.added.contains(&"en00star".to_string()));
        assert!(layered.added.contains(&"en01star".to_string()));
        assert_eq!(resources["bas1scn1"], b"scene");

        assert_eq!(
            map.seat(&mut BTreeMap::new(), &[seat(2, "timbrwlf", "tbr00std")]),
            Err(SeatError::NoStart { seat: 0, group: 2 })
        );
        assert_eq!(
            map.seat(&mut BTreeMap::new(), &[seats[1].clone(), seats[0].clone()]),
            Err(SeatError::OutOfOrder { seat: 1 })
        );
    }

    /// **Seats past the starts** (ADR 0133): on a free-for-all map each
    /// seat after the first of its start's group is given the next group
    /// from eight, in seat order, until the sixteen groups are spent; on a
    /// team map every seat keeps his squad's. The mode is `lim0`'s word.
    #[test]
    fn seats_past_the_starts_fly_in_groups_of_their_own() {
        let pairs: Vec<Seat> = (0..16)
            .map(|p| seat(p / 2, "timbrwlf", "tbr00std"))
            .collect();
        assert_eq!(
            own_groups(&pairs, true),
            [0, 8, 1, 9, 2, 10, 3, 11, 4, 12, 5, 13, 6, 14, 7, 15]
        );
        assert_eq!(
            own_groups(&pairs, false),
            pairs.iter().map(|s| s.group).collect::<Vec<_>>(),
            "a team map's squads"
        );
        let eight: Vec<Seat> = (0..8).map(|p| seat(p, "timbrwlf", "tbr00std")).collect();
        assert_eq!(own_groups(&eight, true), [0, 1, 2, 3, 4, 5, 6, 7]);
        let crowded: Vec<Seat> = (0..20).map(|_| seat(0, "timbrwlf", "tbr00std")).collect();
        let groups = own_groups(&crowded, true);
        assert_eq!(&groups[..9], [0, 8, 9, 10, 11, 12, 13, 14, 15]);
        assert!(groups[9..].iter().all(|g| *g == 0), "past sixteen groups");

        let free = map(&[("bas1lim0.txt", b"FREE\r\nMAXPLAYERS 8\r\n")]);
        let team = map(&[("bas1lim0.txt", b"TEAM\r\nMAXPLAYERS 8\r\n")]);
        assert!(free.free_for_all());
        assert!(!team.free_for_all());
        assert!(!map(&[]).free_for_all(), "no lim0, no starts");
    }

    #[test]
    fn no_missions_directory_finds_no_maps() {
        assert!(maps_beside_archive(Path::new("no-such-place/MW2.PRJ")).is_empty());
    }
}
