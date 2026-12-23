//! Local, career-independent designs for the two roster pickers.
//! A file contains a stock reference and validated MechLab changes.
//! It never supplies an executable, a career record or authority to change a seat.
use crate::lab_edits as edits;
use mercs_campaign::{
    career::{Item, ItemClass, Launch, Mech, Mode},
    catalog,
    coop::LabEdit,
    lab,
    livery::{COMPANY_SCHEME, Livery},
    progression::ResourceSource,
};
use mercs_net::{
    coop::{CoopRequest, MAX_EDITS},
    identity::sha256,
};
use mercs_sim::group_keys::WEAPON_GROUPS;
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

const MAGIC: &[u8; 8] = b"OMDES01\n";
/// **Version 2** (tester feedback item 31): the copy was made in a lab that
/// holds the parts catalogue ([`catalogue`]), so an edit that fits a part
/// names its place in that list. A version 1 file was made in a lab holding
/// nothing but what the copy removed, and is still read that way.
const MAGIC_CATALOGUE: &[u8; 8] = b"OMDES02\n";
/// **Version 3** (tester feedback item 29): a design with a weapon in
/// several groups or in none. Its edits hold the lab's set edits (wire kind
/// 9), which a version 1 or 2 reader does not know, so a version 3 file
/// says so before them; one byte after the magic says whose lab the copy
/// was made in (0 version 1's, 1 the catalogue's), the rest is version 2's
/// layout. Written only where a design has a shared group, so every other
/// design is written as version 1 or 2 as before.
const MAGIC_SHARED: &[u8; 8] = b"OMDES03\n";
/// **Version 4** (ADR 0285): a design whose heat sinks' kind was set by
/// the lab's switch. Its edits hold that edit (wire kind 10), which a
/// reader of versions 1 to 3 does not know, so the file says so before
/// them. The layout is version 3's, lab byte and all, and a version 4
/// reader knows the set edits too. Written only where a design has the
/// switch's edit, so every other design is written as before.
const MAGIC_SINKS: &[u8; 8] = b"OMDES04\n";
/// **Version 5** (ADR 0286, 0287): a design whose armour or structure was
/// set by the lab's switches, or that wears a livery. Its edits hold the
/// switches' edits (wire kinds 11 and 12), which a reader of versions 1 to 4
/// does not know, so the file says so before them. The layout is version
/// 4's, lab byte and all, with the livery after the lab byte: the scheme's
/// name (a byte of length, then its bytes; length 0 the default), the unit
/// number (one byte, [`NO_NUMBER`] the default) and the windscreen coating's
/// name (as the scheme's). Written only where a design has one of the
/// switches' edits or a livery, so every other design is written as before.
const MAGIC_SWITCHES: &[u8; 8] = b"OMDES05\n";
const MAX_BYTES: usize = 16 * 1024;
/// A version 5 file's unit number when the design leaves it to its seat.
const NO_NUMBER: u8 = 0xFF;
/// **Why a design's livery is refused**: a scheme or a coating the game
/// does not offer ([`Livery::offered`]).
pub const NOT_OFFERED: &str = "The game does not offer that paint.";

#[derive(Clone, Debug)]
pub struct Draft {
    stock: Mech,
    working: lab::WorkingCopy,
    changes: Vec<LabEdit>,
    pub modes: [bool; WEAPON_GROUPS],
    /// The copy's lab holds the parts catalogue (version 2 of the file).
    catalogue: bool,
    /// **What it wears** (ADR 0287): its scheme, number and coating, the
    /// defaults `None`. Not an edit: paint is not a refit.
    livery: Livery,
}

/// **The parts a working copy's lab offers**: every weapon a Mech mounts, a
/// ton of ammunition for each that uses it, and the equipment the lab fits
/// by hand (single and double heat sinks, CASE, a jump jet, MASC). The lab
/// is a Mercenary-mode one: it charges nothing, and fitting a part does not
/// use it up, so one of each is all of them.
///
/// **The order is part of the design file's format.** A version 2 file's
/// edits name a part by its place here: add to the end, never reorder.
#[must_use]
pub fn catalogue() -> Vec<Item> {
    let part = |class, catalog_index| Item {
        class,
        catalog_index,
        value: 0,
        installed: None,
        damaged: false,
    };
    // Not for a Mech's lab: the nuclear missile (30) and the torpedo (32).
    let weapons = || (0..catalog::SHELL_WEAPONS.len() as i32).filter(|i| !matches!(i, 30 | 32));
    weapons()
        .map(|i| part(ItemClass::Weapon, i))
        .chain(
            weapons()
                .filter(|&i| catalog::SHELL_WEAPONS[i as usize].ammunition_per_ton > 0)
                .map(|i| part(ItemClass::Ammunition, i)),
        )
        .chain([1, 2, 5, 6, 10].map(|i| part(ItemClass::Equipment, i)))
        .collect()
}

fn stock_hash(stock: &Mech) -> [u8; 32] {
    sha256(&mercs_campaign::save::encode_coop_mech(stock, &[]).0)
}

/// Match every word, in any order, against a chassis, variant or saved name.
#[must_use]
pub fn matches(query: &str, chassis: &str, variant: &str, title: &str) -> bool {
    let row = format!("{chassis} {variant} {title}").to_lowercase();
    query
        .split_whitespace()
        .all(|word| row.contains(&word.to_lowercase()))
}

impl Draft {
    /// A new copy of `variant`'s stock design, its lab holding the parts
    /// catalogue.
    pub fn new(source: &impl ResourceSource, variant: &str) -> Result<Self, String> {
        Self::build(source, variant, true)
    }

    /// **A copy made by doing `edits` again on the stock design**, as the
    /// campaign's Mechlab recorded them ([`mercs_shell::Shell::lab_edits`]):
    /// the design a working copy's lab session leaves. `like` is the copy
    /// the session opened, whose lab (with the catalogue or without) the
    /// edits were made in. The groups' fire modes are the Mech's own.
    pub fn replay(
        source: &impl ResourceSource,
        like: &Self,
        edits: &[LabEdit],
    ) -> Result<Self, String> {
        let mut draft = Self::build(source, &like.stock.designation, like.catalogue)?;
        draft.livery.clone_from(&like.livery);
        for edit in edits {
            draft.edit(*edit)?;
        }
        draft.modes = draft.working.mech.group_fire;
        Ok(draft)
    }

    fn build(source: &impl ResourceSource, variant: &str, catalogue: bool) -> Result<Self, String> {
        if variant.len() != 8 || !variant.is_ascii() {
            return Err("Invalid variant code.".into());
        }
        let designation = variant.to_ascii_lowercase();
        let row = catalog::chassis_by_key(&designation[..3]).ok_or("Unknown chassis.")?;
        let config = source
            .mek(&designation)
            .ok_or("This variant or its add-on is unavailable.")?;
        if row.tonnage != config.tonnage || config.pieces.len() != 8 {
            return Err("Chassis and configuration disagree.".into());
        }
        let stock = Mech {
            identity: None,
            assigned_crew: None,
            chassis_key: row.key.into(),
            designation,
            technology_base: row.technology_base,
            era_year: 0,
            pending_change: false,
            lab_committed: false,
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            config,
        };
        let parts = if catalogue {
            self::catalogue()
        } else {
            Vec::new()
        };
        // A design's lab, its heat sinks' kind set by the lab's switch. A
        // copy here is made by doing stored edits again, and a design saved
        // before ADR 0285 may have changed its kind the original's way, or
        // before item 62 taken a ferro-fibrous or endo steel slot out by hand.
        let working = lab::WorkingCopy::new(&stock, &parts, Mode::Mercenary)
            .for_a_design()
            .first_sink_deciding()
            .kind_cleared_by_hand();
        Ok(Self {
            stock,
            working,
            changes: vec![],
            modes: [false; WEAPON_GROUPS],
            catalogue,
            livery: Livery::default(),
        })
    }

    /// **What the design wears** (ADR 0287), the defaults `None`.
    #[must_use]
    pub fn livery(&self) -> &Livery {
        &self.livery
    }

    /// Paint the design: only what the game offers ([`Livery::offered`]);
    /// a refusal changes nothing.
    pub fn set_livery(&mut self, livery: Livery) -> Result<(), String> {
        if !livery.offered() {
            return Err(NOT_OFFERED.into());
        }
        self.livery = livery;
        Ok(())
    }

    #[must_use]
    pub fn preview(&self) -> &lab::WorkingCopy {
        &self.working
    }

    /// The stock design this copy was made from, as it ships: what a
    /// screen compares the copy with to list its changes.
    #[must_use]
    pub fn stock(&self) -> &Mech {
        &self.stock
    }

    /// The edits that make this copy from its stock design, in order.
    #[must_use]
    pub fn edits(&self) -> &[LabEdit] {
        &self.changes
    }

    /// The parts this copy's lab starts with: the catalogue, or nothing
    /// for a copy read from a version 1 file.
    #[must_use]
    pub fn parts(&self) -> Vec<Item> {
        if self.catalogue {
            catalogue()
        } else {
            Vec::new()
        }
    }

    pub fn edit(&mut self, edit: LabEdit) -> Result<(), String> {
        if self.changes.len() >= MAX_EDITS {
            return Err("Design edit limit reached.".into());
        }
        edit.apply(&mut self.working).map_err(|e| e.detail())?;
        self.changes.push(edit);
        Ok(())
    }

    /// Group numbers in the file and editor are one-based. Keep all unrelated
    /// metadata and identify entries by their code even after a reorder.
    pub fn assign(&mut self, code: u32, group: u8) -> Result<(), String> {
        if !(1..=WEAPON_GROUPS).contains(&usize::from(group)) {
            return Err("Choose a group between 1 and 5.".into());
        }
        let weapon = self
            .working
            .mech
            .config
            .weapons
            .iter_mut()
            .find(|w| w.equipment_code == code)
            .ok_or("This entry is no longer installed.")?;
        // Some stock entries encode the first group with the default
        // selector (0xf). Keep that byte when reading an unchanged group.
        if weapon.constructor_selector() != u32::from(group - 1) {
            weapon.mount_metadata = (weapon.mount_metadata & !0xf00) | (u32::from(group - 1) << 8);
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.working.distribution.is_some() {
            return Err("Finish the refit first.".into());
        }
        let m = &self.working.mech;
        if lab::remaining_tonnage(&m.config, m.technology_base) < 0 {
            return Err("Design exceeds the chassis tonnage.".into());
        }
        Ok(())
    }

    /// Apply to one unowned Instant Action slot, preserving the launch's
    /// identity, other seats and mission. Return the preferences separately.
    pub fn apply_to(
        &self,
        launch: &mut Launch,
        index: usize,
    ) -> Result<[bool; WEAPON_GROUPS], String> {
        self.validate()?;
        if launch.generated.is_none() || launch.player.mech.identity.is_some() {
            return Err("Choose an Instant Action roster.".into());
        }
        let seat = std::iter::once(&mut launch.player)
            .chain(launch.lance.iter_mut())
            .nth(index)
            .ok_or("No such roster slot.")?;
        if seat.mech.identity.is_some()
            || seat.mech.designation != self.stock.designation
            || seat.mech.config != self.stock.config
        {
            return Err("The selected slot has changed.".into());
        }
        seat.mech.config.clone_from(&self.working.mech.config);
        // Its weapons' groups (item 29), flown under `RULE` 142.
        seat.mech
            .weapon_sets
            .clone_from(&self.working.mech.weapon_sets);
        // **Its livery** (ADR 0287), the defaults filled in as a career's
        // are: the company's scheme, the seat's place for its number.
        if !self.livery.is_default() {
            seat.livery = Some((
                self.livery
                    .scheme
                    .clone()
                    .unwrap_or_else(|| COMPANY_SCHEME.to_owned()),
                self.livery
                    .number
                    .unwrap_or_else(|| u8::try_from(index + 1).unwrap_or(1)),
                self.livery.visor.clone(),
            ));
        }
        if index == 0 {
            mercs_session::launch::player_modes(launch, self.modes);
        }
        Ok(self.modes)
    }

    pub fn apply_enemy(
        &self,
        launch: &mut Launch,
        index: usize,
        expected: &str,
    ) -> Result<(), String> {
        self.validate()?;
        if launch.scene != mercs_campaign::instant_action::SCENE
            || launch.player.mech.identity.is_some()
            || !expected.eq_ignore_ascii_case(&self.stock.designation)
        {
            return Err("The selected enemy slot has changed.".into());
        }
        mercs_session::launch::enemy_design(launch, index, &self.working.mech)
    }

    /// Never silently substitute the base variant for a customised design.
    /// Match the host's actual configuration before accepting its seat.
    pub fn matches_seat(&self, offered: &Mech) -> bool {
        self.validate().is_ok()
            && self
                .stock
                .designation
                .eq_ignore_ascii_case(&offered.designation)
            && self.working.mech.config == offered.config
    }

    fn encode(&self, title: &str) -> Result<Vec<u8>, String> {
        self.validate()?;
        if title.trim().is_empty() || title.len() > 96 || title.chars().any(char::is_control) {
            return Err("Choose a non-empty name of at most 96 bytes.".into());
        }
        let shared = !self.working.mech.shared_weapon_sets().is_empty();
        let has = |kind: fn(&LabEdit) -> bool| self.changes.iter().any(kind);
        let sinks = has(|edit| matches!(edit, LabEdit::HeatSinks { .. }));
        let switches = has(|edit| {
            matches!(
                edit,
                LabEdit::FerroFibrous { .. } | LabEdit::EndoSteel { .. }
            )
        }) || !self.livery.is_default();
        // The lowest version that holds the design. Version 5's own fields,
        // when it has any, follow its lab byte.
        let mut data = if switches || sinks || shared {
            let mut data = if switches {
                MAGIC_SWITCHES
            } else if sinks {
                MAGIC_SINKS
            } else {
                MAGIC_SHARED
            }
            .to_vec();
            data.push(u8::from(self.catalogue));
            if switches {
                let name = |data: &mut Vec<u8>, name: &Option<String>| {
                    let name = name.as_deref().unwrap_or_default();
                    data.push(u8::try_from(name.len()).unwrap_or(0));
                    data.extend(name.as_bytes());
                };
                name(&mut data, &self.livery.scheme);
                data.push(self.livery.number.unwrap_or(NO_NUMBER));
                name(&mut data, &self.livery.visor);
            }
            data
        } else if self.catalogue {
            MAGIC_CATALOGUE.to_vec()
        } else {
            MAGIC.to_vec()
        };
        data.extend(self.stock.designation.as_bytes());
        data.extend(stock_hash(&self.stock));
        data.push(u8::try_from(title.len()).unwrap());
        data.extend(title.as_bytes());
        data.extend(self.modes.map(u8::from));
        let rows = &self.working.mech.config.weapons;
        data.push(u8::try_from(rows.len()).map_err(|_| "Too many entries.")?);
        for row in rows {
            data.extend(row.equipment_code.to_le_bytes());
            data.push(u8::try_from(row.constructor_selector() + 1).unwrap());
        }
        data.extend(
            CoopRequest::Refit {
                edits: self.changes.iter().copied().map(edits::to_wire).collect(),
            }
            .encode(),
        );
        data.extend(sha256(&data));
        if data.len() > MAX_BYTES {
            return Err("Design is too large.".into());
        }
        Ok(data)
    }

    /// **The design file's bytes, as a join carries them**
    /// ([`mercs_net::msg::ClientHello::design`], protocol 30): what
    /// [`Self::save`] writes, named `title`.
    pub fn to_bytes(&self, title: &str) -> Result<Vec<u8>, String> {
        self.encode(title)
    }

    /// **The Mech this design flies**: the stock Mech with the copy's
    /// configuration, its weapons' groups, these fire modes and its own
    /// armour as what a repair restores, as the lab's commit leaves a
    /// career's Mech ([`lab::commit`]).
    #[must_use]
    pub fn mech(&self) -> Mech {
        let mut mech = self.working.mech.clone();
        mech.group_fire = self.modes;
        mech.repair_levels = Some(lab::repair_levels(&mech.config));
        mech.pending_change = false;
        mech
    }

    /// Save as a new file by default; see [`write_file`].
    pub fn save(&self, path: &Path, title: &str, overwrite: bool) -> Result<(), String> {
        let bytes = self.encode(title)?;
        write_file(path, &bytes, overwrite).map_err(|e| e.to_string())
    }

    pub fn load(source: &impl ResourceSource, path: &Path) -> Result<(String, Self), String> {
        let mut bytes = Vec::new();
        fs::File::open(path)
            .and_then(|f| f.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
            .map_err(|e| e.to_string())?;
        Self::decode(source, &bytes)
    }

    fn decode(source: &impl ResourceSource, bytes: &[u8]) -> Result<(String, Self), String> {
        const INVALID: &str = "Invalid or damaged design.";
        if bytes.len() > MAX_BYTES || bytes.len() < 32 {
            return Err(INVALID.into());
        }
        let (body, digest) = bytes.split_at(bytes.len() - 32);
        if sha256(body) != digest {
            return Err(INVALID.into());
        }
        let five = body.starts_with(MAGIC_SWITCHES);
        let (mut input, catalogue) = if let Some(rest) = body
            .strip_prefix(MAGIC_SWITCHES)
            .or_else(|| body.strip_prefix(MAGIC_SINKS))
            .or_else(|| body.strip_prefix(MAGIC_SHARED))
        {
            match rest.split_first() {
                Some((0, rest)) => (rest, false),
                Some((1, rest)) => (rest, true),
                _ => return Err(INVALID.into()),
            }
        } else {
            match body.strip_prefix(MAGIC_CATALOGUE) {
                Some(rest) => (rest, true),
                None => (
                    body.strip_prefix(MAGIC)
                        .ok_or("Unsupported design version.")?,
                    false,
                ),
            }
        };
        let mut take = |n| {
            let (head, tail) = input.split_at_checked(n).ok_or(INVALID)?;
            input = tail;
            Ok::<_, &str>(head)
        };
        // Version 5's livery, after the lab byte.
        let mut livery = Livery::default();
        if five {
            fn name<'a>(
                take: &mut impl FnMut(usize) -> Result<&'a [u8], &'static str>,
            ) -> Result<Option<String>, String> {
                let len = usize::from(take(1)?[0]);
                let bytes = take(len)?;
                (len > 0)
                    .then(|| std::str::from_utf8(bytes).map(str::to_owned))
                    .transpose()
                    .map_err(|_| INVALID.to_owned())
            }
            livery.scheme = name(&mut take)?;
            livery.number = Some(take(1)?[0]).filter(|&n| n != NO_NUMBER);
            livery.visor = name(&mut take)?;
        }
        let variant = std::str::from_utf8(take(8)?).map_err(|_| INVALID)?;
        let mut draft = Self::build(source, variant, catalogue)?;
        draft.set_livery(livery)?;
        if take(32)? != stock_hash(&draft.stock) {
            return Err("The base variant has changed.".into());
        }
        let len = usize::from(take(1)?[0]);
        let title = std::str::from_utf8(take(len)?)
            .map_err(|_| INVALID)?
            .to_string();
        for value in &mut draft.modes {
            *value = match take(1)?[0] {
                0 => false,
                1 => true,
                _ => return Err(INVALID.into()),
            };
        }
        let count = usize::from(take(1)?[0]);
        let groups = take(5 * count)?;
        let CoopRequest::Refit { edits } = CoopRequest::decode(input).map_err(|_| INVALID)? else {
            return Err(INVALID.into());
        };
        for edit in edits::all_from_wire(&edits).ok_or(INVALID)? {
            draft.edit(edit)?;
        }
        for row in groups.chunks_exact(5) {
            draft.assign(u32::from_le_bytes(row[..4].try_into().unwrap()), row[4])?;
        }
        if draft.encode(&title)? != bytes {
            return Err(INVALID.into());
        }
        Ok((title, draft))
    }
}

/// **A design file's bytes written at `path`**, with nothing but what an
/// Android app may do in its own storage: create, write, rename, remove.
///
/// A new design (`overwrite` false) never replaces a file: the name is
/// created only if nothing has it, and the bytes go straight into it; a
/// write that fails removes what it made. (It once wrote a sibling and
/// hard-linked it into place. Android's SELinux policy refuses every
/// untrusted app a hard link, "Permission denied", so no design could be
/// saved on a phone.) Cut short by a crash, the file is incomplete, which
/// its digest makes read as damaged, never as another design.
///
/// A confirmed replacement (`overwrite` true) writes a complete sibling
/// first and renames it over the old file, as a career is saved, so a
/// failed write keeps the old design.
pub fn write_file(path: &Path, bytes: &[u8], overwrite: bool) -> std::io::Result<()> {
    if !overwrite {
        let mut file = fs::File::create_new(path)?;
        let result = file.write_all(bytes).and_then(|()| file.sync_all());
        drop(file);
        if result.is_err() {
            let _ = fs::remove_file(path);
        }
        return result;
    }
    let tmp = path.with_extension(format!("{}.pending", std::process::id()));
    let result = (|| {
        let mut file = fs::File::create_new(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

/// **A joiner's design judged by the server** (protocol 30): the design
/// file read as the lab reads one ([`Draft::load`]), which builds the stock
/// configuration it names from the server's own archive, refuses one whose
/// stock has changed, does every edit again under the lab's rules
/// ([`LabEdit::apply`], with the parts catalogue the server holds), sets the
/// weapons' groups and refuses bytes it would not write itself; then the
/// lab's own gate on leaving ([`lab::accept`]: the tonnage). The answer is the
/// Mech the server derived, never one taken from the bytes, or the lab's
/// words for why not.
pub fn judge(source: &impl ResourceSource, bytes: &[u8]) -> Result<(String, Mech, Livery), String> {
    let (title, draft) = Draft::decode(source, bytes)?;
    let mech = draft.mech();
    let consumed = lab::consumed_tonnage(&mech.config, mech.technology_base);
    match lab::accept(
        &mech.config,
        &draft.stock.config,
        true,
        consumed,
        0,
        Mode::Mercenary,
    ) {
        lab::Accept::Committed { .. } => Ok((title, mech, draft.livery)),
        _ => Err("Design exceeds the chassis tonnage.".into()),
    }
}

/// **The words a refusal for Clan technology begins with** (a server
/// started with `mercs-server --no-clan`, ADR 0296). A client tells such a
/// refusal by them from the lab's own.
pub const NO_CLAN: &str = "This server bars Clan Mechs and technology";

/// The technology base the chassis table and the weapons table mark the
/// Clan's with (`+0x20` of a chassis row, `+0x3C` of a weapon row; the
/// Inner Sphere's is 1, the aerospace rows' 2).
pub const CLAN_TECHNOLOGY: i32 = 0;

/// Whether the weapons table marks row `index` the Clan's.
fn clan_row(index: usize) -> bool {
    catalog::SHELL_WEAPONS
        .get(index)
        .is_some_and(|row| row.technology_base == CLAN_TECHNOLOGY)
}

/// The Clan rows among `weapon_classes` (a configuration's weapons) and
/// `weapon_codes` (its ammunition's weapons, `weapon_code / 100` the row),
/// each once, in the table's order.
fn clan_rows(
    weapon_classes: impl Iterator<Item = u32>,
    weapon_codes: impl Iterator<Item = u32>,
) -> Vec<usize> {
    let mut parts: Vec<usize> = weapon_classes
        .map(|class| class as usize)
        .chain(weapon_codes.map(|code| (code / 100) as usize))
        .filter(|&index| clan_row(index))
        .collect();
    parts.sort_unstable();
    parts.dedup();
    parts
}

/// **The Clan rows of the weapons table that `mech` mounts**: its weapons'
/// classes and its ammunition's weapons, each once, in the table's order.
/// The equipment the lab fits by hand (heat sinks, CASE, jump jets, MASC)
/// has no technology in the data and is never among them.
#[must_use]
pub fn clan_parts(mech: &Mech) -> Vec<usize> {
    clan_rows(
        mech.config.weapons.iter().map(|w| w.weapon_class),
        mech.config.ammunition.iter().map(|a| a.weapon_code),
    )
}

/// **The refusal's sentence**: a chassis whose technology base is the
/// Clan's, else the Clan parts it mounts (`parts`), else none. The Mech is
/// named by its configuration's code (`TBR00STD`): the configurations' own
/// display names are often a variant's ("Primary Config"), and the client
/// names the chassis beside the sentence.
fn clan_sentence(technology_base: i32, parts: &[usize], code: &str) -> Option<String> {
    let code = code.trim().to_uppercase();
    if technology_base == CLAN_TECHNOLOGY {
        return Some(format!("{NO_CLAN}, and {code} is a Clan Mech."));
    }
    if parts.is_empty() {
        return None;
    }
    let names: Vec<String> = parts
        .iter()
        .map(|&index| format!("Clan {}", mercs_shell::shell::weapon_name(index as u32)))
        .collect();
    Some(format!(
        "{NO_CLAN}, and {code} mounts {}.",
        names.join(", ")
    ))
}

/// **Why a server that bars Clan technology refuses `mech`** (`mercs-server
/// --no-clan`, ADR 0296), or `None` for a Mech it seats: a chassis whose
/// own technology base is the Clan's, or any Clan weapon or ammunition it
/// mounts, each in one plain sentence beginning [`NO_CLAN`]. A design the
/// server derived and a stock Mech are judged alike.
#[must_use]
pub fn clan_refusal(mech: &Mech) -> Option<String> {
    clan_sentence(mech.technology_base, &clan_parts(mech), &mech.designation)
}

/// **[`clan_refusal`] for a stock configuration** by its code
/// (`tbr00std`): its chassis's technology base from the chassis table, its
/// weapons and ammunition from `source`'s configuration (an add-on's
/// variant included). A code the chassis table does not know is not
/// refused here: the seat it asks for is the server's to give.
#[must_use]
pub fn stock_clan_refusal(source: &impl ResourceSource, code: &str) -> Option<String> {
    let code = code.trim().to_ascii_lowercase();
    let row = catalog::chassis_by_key(code.get(..3)?)?;
    let parts = source.mek(&code).map_or_else(Vec::new, |config| {
        clan_rows(
            config.weapons.iter().map(|w| w.weapon_class),
            config.ammunition.iter().map(|a| a.weapon_code),
        )
    });
    clan_sentence(row.technology_base, &parts, &code)
}

/// **A design's bytes made without the lab** (a test's lever, the hostile
/// client): `variant`'s stock, then `edits` as they are given, the file
/// written as [`Draft::to_bytes`] writes it, nothing checked, so a server's
/// judgement of a design the lab would never make can be tested.
#[doc(hidden)]
pub fn forge(
    source: &impl ResourceSource,
    variant: &str,
    edits: &[mercs_net::coop::WireEdit],
) -> Result<Vec<u8>, String> {
    let draft = Draft::build(source, variant, true)?;
    let mut data = MAGIC_CATALOGUE.to_vec();
    data.extend(draft.stock.designation.as_bytes());
    data.extend(stock_hash(&draft.stock));
    let title = "Forged";
    data.push(title.len() as u8);
    data.extend(title.as_bytes());
    data.extend([0u8; WEAPON_GROUPS]);
    let rows = &draft.working.mech.config.weapons;
    data.push(u8::try_from(rows.len()).map_err(|_| "Too many entries.")?);
    for row in rows {
        data.extend(row.equipment_code.to_le_bytes());
        data.push(u8::try_from(row.constructor_selector() + 1).unwrap_or(1));
    }
    data.extend(
        CoopRequest::Refit {
            edits: edits.to_vec(),
        }
        .encode(),
    );
    data.extend(sha256(&data));
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_matches_split_names_and_codes() {
        assert!(matches("WOLF tbr", "Timber Wolf", "TBR00STD", ""));
        assert!(matches("blue", "Timber Wolf", "TBR00STD", "Blue Bay"));
        assert!(!matches("blue", "Timber Wolf", "TBR00STD", ""));
    }

    /// **A design file is written whole, a new one never over another**,
    /// with no file left beside it: a new name is made and filled; the same
    /// name again is refused and the first file kept; a confirmed
    /// replacement replaces it; nothing else is left in the folder.
    #[test]
    fn a_design_file_is_written_whole_and_a_new_one_never_replaces_another() {
        let folder = std::env::temp_dir().join(format!("omd-write-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let path = folder.join("brawler.omd");
        write_file(&path, b"first", false).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"first");
        let again = write_file(&path, b"second", false).unwrap_err();
        assert_eq!(again.kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&path).unwrap(), b"first", "the first is kept");
        write_file(&path, b"third", true).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"third");
        let names: Vec<_> = fs::read_dir(&folder)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["brawler.omd"], "no sibling left");
        // Into a folder that is not there: refused, and nothing made.
        let missing = folder.join("missing").join("x.omd");
        assert!(write_file(&missing, b"x", false).is_err());
        assert!(write_file(&missing, b"x", true).is_err());
        assert!(!folder.join("missing").exists());
        let _ = fs::remove_dir_all(&folder);
    }

    /// The catalogue's order is the version 2 file's: every weapon but the
    /// two no Mech mounts, then their ammunition, then the five pieces of
    /// equipment the lab fits by hand.
    #[test]
    fn the_parts_catalogue_keeps_its_order() {
        let parts = catalogue();
        let weapons: Vec<i32> = parts
            .iter()
            .filter(|p| p.class == ItemClass::Weapon)
            .map(|p| p.catalog_index)
            .collect();
        assert_eq!(weapons.len(), 64);
        assert_eq!(weapons[..3], [0, 1, 2]);
        assert!(!weapons.contains(&30) && !weapons.contains(&32));
        assert_eq!(
            parts[..64]
                .iter()
                .filter(|p| p.class == ItemClass::Weapon)
                .count(),
            64
        );
        let ammunition = parts
            .iter()
            .filter(|p| p.class == ItemClass::Ammunition)
            .count();
        assert_eq!(ammunition, 46, "one for each weapon that uses it");
        let tail: Vec<_> = parts[64 + ammunition..]
            .iter()
            .map(|p| (p.class, p.catalog_index))
            .collect();
        assert_eq!(
            tail,
            [1, 2, 5, 6, 10].map(|i| (ItemClass::Equipment, i)),
            "and the equipment last"
        );
        assert!(parts.iter().all(|p| p.value == 0 && !p.damaged));
    }

    /// **A Batch 4 design file still loads, and a new copy fits from the
    /// catalogue.** A version 1 file was made in a lab holding only what the
    /// copy removed, so its edits name parts by their place in that; it is
    /// read and written back the same way. A new copy's lab holds the
    /// catalogue, its file says so (version 2), and a part fitted from the
    /// catalogue stays in it. The lab's own record of edits, done again,
    /// makes the same design.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn a_version_1_design_still_loads_and_a_new_copy_fits_from_the_catalogue() {
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let first_weapon = |draft: &Draft| {
            let config = &draft.preview().mech.config;
            let gun = &config.weapons[0];
            config
                .pieces
                .iter()
                .enumerate()
                .find_map(|(section, piece)| {
                    piece
                        .active_critical_slots()
                        .iter()
                        .position(|&v| u32::from(v) == gun.equipment_code)
                        .map(|slot| (section, slot))
                })
                .expect("the first weapon's place")
        };
        // Version 1: nothing in the lab until something is removed.
        let mut old = Draft::build(&archive, "tbr00std", false).unwrap();
        assert!(old.parts().is_empty() && old.preview().inventory.is_empty());
        let (section, slot) = first_weapon(&old);
        old.edit(LabEdit::Remove { section, slot }).unwrap();
        assert_eq!(old.preview().inventory.len(), 1);
        old.edit(LabEdit::Place {
            inventory_index: 0,
            section,
        })
        .unwrap();
        let path = std::env::temp_dir().join(format!("omd-v1-{}.omd", std::process::id()));
        old.save(&path, "Batch four", true).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(MAGIC), "written as version 1");
        let (title, restored) = Draft::load(&archive, &path).unwrap();
        assert_eq!(title, "Batch four");
        assert_eq!(restored.preview(), old.preview());
        assert!(restored.parts().is_empty(), "and read as version 1");
        restored.save(&path, "Batch four", true).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            bytes,
            "saved again, the same file"
        );

        // Version 2: the catalogue, and a part fitted from it.
        let mut new = Draft::new(&archive, "tbr00std").unwrap();
        let parts = new.parts();
        assert_eq!(parts, catalogue());
        assert_eq!(new.preview().inventory, parts);
        let (section, slot) = first_weapon(&new);
        new.edit(LabEdit::Remove { section, slot }).unwrap();
        // A Clan machine gun (catalogue place 10) where the weapon was.
        assert_eq!(parts[10].catalog_index, 10);
        new.edit(LabEdit::Place {
            inventory_index: 10,
            section,
        })
        .unwrap();
        assert_eq!(
            new.preview().inventory[..parts.len()],
            parts[..],
            "fitting a part does not use the catalogue up"
        );
        new.edit(LabEdit::GroupFire {
            group: 2,
            group_fire: true,
        })
        .unwrap();
        new.modes = new.preview().mech.group_fire;
        new.save(&path, "Catalogue", true).unwrap();
        assert!(fs::read(&path).unwrap().starts_with(MAGIC_CATALOGUE));
        let (_, restored) = Draft::load(&archive, &path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(restored.preview(), new.preview());
        assert_eq!(restored.modes, new.modes);
        // The lab's record, done again on the stock design.
        let replayed = Draft::replay(&archive, &new, new.edits()).unwrap();
        assert_eq!(replayed.preview(), new.preview());
        assert_eq!(replayed.modes, [false, false, true, false, false]);
        // And a version 1 copy's record is done again in a version 1 lab.
        let replayed = Draft::replay(&archive, &old, old.edits()).unwrap();
        assert_eq!(replayed.preview(), old.preview());
        assert!(replayed.parts().is_empty());
    }

    /// **The design lab offers both technologies and fits either on either**
    /// (the owner, 19 December 2026: "do we currently list Clan equipment
    /// as selectable options that can be mounted on the selected mech?
    /// (Inner Sphere Mechs and Clan mechs?)"). On a Timber Wolf and on an
    /// Orion of the same 75 tons, as the lab draws them: every part of the
    /// catalogue is listed, each weapon and ton of ammunition marked Clan or
    /// Inner Sphere by its own row; with the stock weapons and ammunition
    /// stripped (each removal taken, none refused), every weapon fits
    /// somewhere but the two the chassis has no room for, every ton of
    /// ammunition fits, and a Clan and an Inner Sphere weapon, each with its
    /// ammunition, are fitted for real. The equipment answers as the lab's
    /// rules say, each refusal with its reason.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn the_design_lab_lists_clan_and_inner_sphere_parts_and_fits_them_on_either() {
        use mercs_shell::shell::LabInventoryLine;
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let parts = catalogue();
        for (code, technology) in [("tbr00std", 0), ("ori00std", 1)] {
            let draft = Draft::new(&archive, code).unwrap();
            assert_eq!(draft.stock().technology_base, technology);
            let mut lab = mercs_shell::Shell::design_lab(
                mercs_shell::saves::SaveStore::new(
                    std::env::temp_dir().join(format!("omd-tech-{}", std::process::id())),
                ),
                draft.stock().clone(),
                draft.parts(),
                "YOU",
                code,
            );
            // Strip every weapon and ammunition bin.
            loop {
                let bench = lab.lab_bench().unwrap().config.clone();
                let Some((section, slot)) =
                    bench.pieces.iter().enumerate().take(8).find_map(|(s, p)| {
                        p.active_critical_slots()
                            .iter()
                            .position(|&c| c != 0 && c != u16::MAX && !(7000..10000).contains(&c))
                            .map(|slot| (s, slot))
                    })
                else {
                    break;
                };
                let before = lab.lab_edits().len();
                let _ = lab.lab_remove(section, slot);
                assert_eq!(
                    lab.lab_edits().len(),
                    before + 1,
                    "{code}: removing {} refused: {:?}",
                    bench.pieces[section].critical_slots[slot],
                    lab.notice
                );
            }
            let view = lab.mechlab_view(&archive);
            let listed: Vec<&LabInventoryLine> = view.inventory[..parts.len()].iter().collect();
            let mut unfit = Vec::new();
            for (line, part) in listed.iter().zip(&parts) {
                if part.class != ItemClass::Equipment {
                    let row = &catalog::SHELL_WEAPONS[part.catalog_index as usize];
                    let mark = if row.technology_base == 0 {
                        "Clan · "
                    } else {
                        "Inner Sphere · "
                    };
                    assert!(
                        line.detail.starts_with(mark),
                        "{code}: {} is marked {:?}",
                        line.label,
                        line.detail
                    );
                }
                if line.section_refusals.iter().all(Option::is_some) {
                    unfit.push(format!(
                        "{} ({})",
                        line.label,
                        line.section_refusals.iter().flatten().next().unwrap()
                    ));
                }
            }
            eprintln!(
                "design lab {code}: listed {}, nowhere to fit: {unfit:?}",
                listed.len()
            );
            assert_eq!(listed.len(), 115, "{code}: the whole catalogue");
            // Nothing is refused for its technology: what does not fit has
            // no room, or is the Mech's other kind of sink, or is CASE a
            // Clan chassis already holds. The Timber Wolf's ferro-fibrous
            // and endo steel slots make way (item 62), so its stripped
            // arms take either AC/20, which its stock slots once refused.
            let expected: &[&str] = if technology == 0 {
                &[
                    "Single heat sink (This Mech is set to double heat sinks. Switch it to singles in Whole Mech first.)",
                    "CASE (Clan chassis already contain CASE.)",
                ]
            } else {
                &[
                    "Double heat sink (This Mech is set to single heat sinks. Switch it to doubles in Whole Mech first.)",
                ]
            };
            assert_eq!(unfit, expected, "{code}");
            // A Clan and an Inner Sphere weapon, each with its ammunition.
            for name in ["aclrm10", "ailrm10"] {
                let weapon = catalog::SHELL_WEAPONS
                    .iter()
                    .position(|w| w.name == name)
                    .unwrap() as i32;
                for class in [ItemClass::Weapon, ItemClass::Ammunition] {
                    let at = parts
                        .iter()
                        .position(|p| p.class == class && p.catalog_index == weapon)
                        .unwrap();
                    let section = lab.mechlab_view(&archive).inventory[at]
                        .section_refusals
                        .iter()
                        .position(Option::is_none)
                        .unwrap_or_else(|| panic!("{code}: {name} {class:?} fits nowhere"));
                    let before = lab.lab_edits().len();
                    let _ = lab.lab_place(at, section);
                    assert_eq!(
                        lab.lab_edits().len(),
                        before + 1,
                        "{code}: {name} {class:?}"
                    );
                }
            }
            let fitted = &lab.lab_bench().unwrap().config;
            assert_eq!(fitted.weapons.len(), 2, "{code}");
            assert_eq!(fitted.ammunition.len(), 2, "{code}");
            // The equipment, as the lab answers it here.
            let view = lab.mechlab_view(&archive);
            let equipment: Vec<String> = view.inventory[parts.len() - 5..parts.len()]
                .iter()
                .map(|line| {
                    format!(
                        "{}: {}",
                        line.label,
                        line.section_refusals
                            .iter()
                            .position(Option::is_none)
                            .map_or_else(
                                || line.section_refusals[0].unwrap_or("").to_owned(),
                                |s| format!("fits section {s}")
                            )
                    )
                })
                .collect();
            eprintln!("design lab {code}: equipment {equipment:?}");
        }
    }

    /// **A design with a shared group is version 3** (tester feedback item
    /// 29): a weapon in groups 1 and 3 and one in none, set by the lab's set
    /// edits, are written as version 3 (a reader of 1 or 2 refuses it by its
    /// version, not as damaged), read back with both sets, saved again the
    /// same, replayed from the lab's record and put on a roster slot. A
    /// version 1 copy with a set says so in its lab byte. The same design
    /// with its sets taken out again is a version 2 file once more.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn a_design_with_a_shared_group_is_version_3_and_others_are_not() {
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let path = std::env::temp_dir().join(format!("omd-v3-{}.omd", std::process::id()));
        let mut new = Draft::new(&archive, "tbr00std").unwrap();
        new.edit(LabEdit::WeaponGroups {
            weapon: 0,
            set: 0b101,
        })
        .unwrap();
        new.edit(LabEdit::WeaponGroups { weapon: 1, set: 0 })
            .unwrap();
        new.save(&path, "Shared", true).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(MAGIC_SHARED), "written as version 3");
        assert_eq!(bytes[MAGIC_SHARED.len()], 1, "in the catalogue's lab");
        let (title, restored) = Draft::load(&archive, &path).unwrap();
        assert_eq!(title, "Shared");
        assert_eq!(restored.preview(), new.preview());
        assert_eq!(restored.preview().mech.weapon_set(0), 0b101);
        assert_eq!(restored.preview().mech.weapon_set(1), 0);
        restored.save(&path, "Shared", true).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            bytes,
            "saved again, the same file"
        );
        let replayed = Draft::replay(&archive, &new, new.edits()).unwrap();
        assert_eq!(replayed.preview(), new.preview());
        // A version 1 copy's lab with a set.
        let mut old = Draft::build(&archive, "tbr00std", false).unwrap();
        old.edit(LabEdit::WeaponGroups { weapon: 2, set: 0 })
            .unwrap();
        old.save(&path, "Old lab", true).unwrap();
        let old_bytes = fs::read(&path).unwrap();
        assert!(old_bytes.starts_with(MAGIC_SHARED));
        assert_eq!(old_bytes[MAGIC_SHARED.len()], 0, "in version 1's lab");
        let (_, back) = Draft::load(&archive, &path).unwrap();
        assert!(back.parts().is_empty() && back.preview().mech.weapon_set(2) == 0);
        // Its sets taken out again: version 2 once more.
        new.edit(LabEdit::WeaponGroups {
            weapon: 0,
            set: 0b1,
        })
        .unwrap();
        new.edit(LabEdit::WeaponGroups {
            weapon: 1,
            set: 0b1,
        })
        .unwrap();
        new.save(&path, "Plain", true).unwrap();
        assert!(fs::read(&path).unwrap().starts_with(MAGIC_CATALOGUE));
        fs::remove_file(&path).unwrap();
    }

    /// **A design whose sinks were set by the lab's switch is version 4**
    /// (ADR 0285): a Timber Wolf's doubles switched to singles and a single
    /// fitted is written as version 4, read back the same Mech and saved
    /// again the same file; without the switch's edit it is version 2. A
    /// design that changed its kind the original's way, its sinks taken off
    /// by hand and the other kind fitted, as a lab before ADR 0285 allowed,
    /// is still read, and is still a version 2 file.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn a_design_with_switched_sinks_is_version_4_and_an_older_one_still_loads() {
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let path = std::env::temp_dir().join(format!("omd-v4-{}.omd", std::process::id()));
        let single = catalogue()
            .iter()
            .position(|p| p.class == ItemClass::Equipment && p.catalog_index == 1)
            .unwrap();
        let sinks = |draft: &Draft| -> Vec<(usize, usize)> {
            draft
                .preview()
                .mech
                .config
                .pieces
                .iter()
                .enumerate()
                .flat_map(|(section, piece)| {
                    piece
                        .active_critical_slots()
                        .iter()
                        .enumerate()
                        .filter(|(_, code)| **code / 100 == 80)
                        .map(move |(slot, _)| (section, slot))
                        .collect::<Vec<_>>()
                })
                .collect()
        };

        let mut new = Draft::new(&archive, "tbr00std").unwrap();
        assert!(lab::has_double_heat_sinks(&new.preview().mech.config));
        let (section, _) = sinks(&new)[0];
        new.edit(LabEdit::HeatSinks { double: false }).unwrap();
        assert!(sinks(&new).is_empty(), "the switch takes the doubles off");
        assert_eq!(new.preview().mech.config.base_cooling, 10);
        new.edit(LabEdit::Place {
            inventory_index: single,
            section,
        })
        .unwrap();
        assert_eq!(new.preview().mech.config.base_cooling, 11);
        new.save(&path, "Singles", true).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(MAGIC_SINKS), "written as version 4");
        let (title, restored) = Draft::load(&archive, &path).unwrap();
        assert_eq!(title, "Singles");
        assert_eq!(restored.preview(), new.preview());
        restored.save(&path, "Singles", true).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            bytes,
            "saved again, the same file"
        );
        let replayed = Draft::replay(&archive, &new, new.edits()).unwrap();
        assert_eq!(replayed.preview(), new.preview());

        // The original's way, as a design saved before the switch has it.
        let mut old = Draft::new(&archive, "tbr00std").unwrap();
        while let Some(&(section, slot)) = sinks(&old).first() {
            old.edit(LabEdit::Remove { section, slot }).unwrap();
        }
        old.edit(LabEdit::Place {
            inventory_index: single,
            section,
        })
        .unwrap();
        assert_eq!(old.preview().mech.config, new.preview().mech.config);
        old.save(&path, "By hand", true).unwrap();
        assert!(fs::read(&path).unwrap().starts_with(MAGIC_CATALOGUE));
        let (_, back) = Draft::load(&archive, &path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(back.preview().mech.config, new.preview().mech.config);
    }

    /// **A design whose armour or structure was set by the lab's switches
    /// is version 5** (ADR 0286): a Timber Wolf's armour and structure
    /// switched is written as version 5 in the catalogue's lab, read back
    /// the same Mech, saved again the same file, done again the same, and
    /// judged by the server the Mech it is. The same file under version 4's
    /// header is refused. A design with the heat-sink switch alone is still
    /// version 4, and one with neither is still version 2.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn a_design_with_switched_armour_or_structure_is_version_5_and_older_ones_still_load() {
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let path = std::env::temp_dir().join(format!("omd-v5-{}.omd", std::process::id()));
        let mut new = Draft::new(&archive, "tbr00std").unwrap();
        let config = &new.preview().mech.config;
        let (ferro, endo) = (lab::has_ferro_fibrous(config), lab::has_endo_steel(config));
        println!("tbr00std ships ferro-fibrous {ferro}, endo steel {endo}");
        let tons = |draft: &Draft| {
            let mech = &draft.preview().mech;
            lab::tonnage(&mech.config, mech.technology_base)
        };
        let structure = tons(&new).structure;
        new.edit(LabEdit::EndoSteel { on: !endo }).unwrap();
        new.edit(LabEdit::FerroFibrous { on: !ferro }).unwrap();
        let config = &new.preview().mech.config;
        assert_eq!(lab::has_endo_steel(config), !endo);
        assert_eq!(lab::has_ferro_fibrous(config), !ferro);
        assert_eq!(
            tons(&new).structure,
            if endo { structure * 2 } else { structure / 2 }
        );
        if new.validate().is_err() {
            // Back to standard may leave the copy over its tonnage: take
            // armour off until it is not, as a designer would.
            while new.validate().is_err() {
                new.edit(LabEdit::ArmourAllowance { delta: -1 }).unwrap();
            }
        }
        new.save(&path, "Switched", true).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(MAGIC_SWITCHES), "written as version 5");
        assert_eq!(bytes[MAGIC_SWITCHES.len()], 1, "in the catalogue's lab");
        let (title, restored) = Draft::load(&archive, &path).unwrap();
        assert_eq!(title, "Switched");
        assert_eq!(restored.preview(), new.preview());
        restored.save(&path, "Switched", true).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            bytes,
            "saved again, the same file"
        );
        let replayed = Draft::replay(&archive, &new, new.edits()).unwrap();
        assert_eq!(replayed.preview(), new.preview());
        let (_, judged, _) = judge(&archive, &bytes).unwrap();
        assert_eq!(judged.config, new.preview().mech.config);

        // Version 4's header on a version 5 design: refused.
        let mut older = bytes[..bytes.len() - 32].to_vec();
        older[..8].copy_from_slice(MAGIC_SINKS);
        older.extend(sha256(&older));
        assert!(Draft::decode(&archive, &older).is_err());

        // The heat-sink switch alone, and no switch: as before.
        let mut sinks = Draft::new(&archive, "tbr00std").unwrap();
        sinks.edit(LabEdit::HeatSinks { double: false }).unwrap();
        sinks.save(&path, "Sinks", true).unwrap();
        assert!(fs::read(&path).unwrap().starts_with(MAGIC_SINKS));
        let (_, back) = Draft::load(&archive, &path).unwrap();
        assert_eq!(back.preview(), sinks.preview());
        let mut plain = Draft::new(&archive, "tbr00std").unwrap();
        plain.edit(LabEdit::ArmourAllowance { delta: -1 }).unwrap();
        plain.save(&path, "Plain", true).unwrap();
        assert!(fs::read(&path).unwrap().starts_with(MAGIC_CATALOGUE));
        let (_, back) = Draft::load(&archive, &path).unwrap();
        fs::remove_file(&path).unwrap();
        assert_eq!(back.preview(), plain.preview());
    }

    /// **A design wears a livery** (ADR 0287): a camouflage scheme, a unit
    /// number and a windscreen coating the game offers, set on the copy,
    /// written in version 5 after the lab byte, read back the same, saved
    /// again the same file, kept when the lab's edits are done again,
    /// judged by the server with the Mech, and put on the Instant Action seat
    /// the design is applied to. A scheme or a coating the game does not
    /// offer is refused by the copy and, in a file, by the reader (the
    /// server's judge). A design with a switch and no livery is version 5
    /// with the defaults; one with neither is version 2, as before.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn a_design_keeps_its_livery_in_version_5_and_a_livery_not_offered_is_refused() {
        use mercs_campaign::livery::Livery;
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let path = std::env::temp_dir().join(format!("omd-livery-{}.omd", std::process::id()));
        let worn = Livery {
            scheme: Some("desert".into()),
            number: Some(7),
            visor: Some("gold".into()),
        };
        let mut new = Draft::new(&archive, "tbr00std").unwrap();
        assert_eq!(new.livery(), &Livery::default(), "a new copy wears none");
        new.set_livery(worn.clone()).unwrap();
        new.edit(LabEdit::ArmourAllowance { delta: -1 }).unwrap();
        new.save(&path, "Painted", true).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(MAGIC_SWITCHES), "written as version 5");
        let (title, restored) = Draft::load(&archive, &path).unwrap();
        assert_eq!(title, "Painted");
        assert_eq!(restored.livery(), &worn);
        assert_eq!(restored.preview(), new.preview());
        restored.save(&path, "Painted", true).unwrap();
        assert_eq!(
            fs::read(&path).unwrap(),
            bytes,
            "saved again, the same file"
        );
        let replayed = Draft::replay(&archive, &new, new.edits()).unwrap();
        assert_eq!(
            replayed.livery(),
            &worn,
            "kept when the edits are done again"
        );
        let (_, judged, livery) = judge(&archive, &bytes).unwrap();
        assert_eq!(livery, worn, "the server's judge reads it");
        assert_eq!(judged.config, new.preview().mech.config);

        // Only what the game offers: a copy refuses it, and so does a file
        // whose scheme was changed to one the game does not have.
        for refused in [
            Livery {
                scheme: Some("chrome".into()),
                ..Livery::default()
            },
            Livery {
                visor: Some("mirror".into()),
                ..Livery::default()
            },
            Livery {
                number: Some(100),
                ..Livery::default()
            },
        ] {
            assert!(new.set_livery(refused.clone()).is_err(), "{refused:?}");
        }
        assert_eq!(new.livery(), &worn, "a refused livery changes nothing");
        let at = bytes
            .windows(6)
            .position(|w| w == b"desert")
            .expect("the scheme's name in the file");
        let mut forged = bytes[..bytes.len() - 32].to_vec();
        forged[at..at + 6].copy_from_slice(b"chrome");
        forged.extend(sha256(&forged));
        let why = judge(&archive, &forged).unwrap_err();
        println!("a scheme the game does not offer: {why}");
        assert!(why.contains("paint"), "{why}");

        // A switch and no livery: version 5, the defaults written.
        let mut switched = Draft::new(&archive, "tbr00std").unwrap();
        let ferro = lab::has_ferro_fibrous(&switched.preview().mech.config);
        switched.edit(LabEdit::FerroFibrous { on: !ferro }).unwrap();
        while switched.validate().is_err() {
            switched
                .edit(LabEdit::ArmourAllowance { delta: -1 })
                .unwrap();
        }
        switched.save(&path, "Switched", true).unwrap();
        let file = fs::read(&path).unwrap();
        assert!(file.starts_with(MAGIC_SWITCHES));
        let (_, back) = Draft::load(&archive, &path).unwrap();
        assert_eq!(back.livery(), &Livery::default());
        assert_eq!(back.preview(), switched.preview());
        // Neither: version 2.
        let mut plain = Draft::new(&archive, "tbr00std").unwrap();
        plain.edit(LabEdit::ArmourAllowance { delta: -1 }).unwrap();
        plain.save(&path, "Plain", true).unwrap();
        assert!(fs::read(&path).unwrap().starts_with(MAGIC_CATALOGUE));
        fs::remove_file(&path).unwrap();
    }

    /// **An Instant Action seat wears its design's livery** (ADR 0287): the
    /// player's seat and a lance mate's take the scheme, the number and the
    /// coating, the defaults filled in (the company's scheme, the seat's
    /// place); a design with no livery leaves the seat's as it was.
    #[test]
    #[ignore = "needs original MERCS_PRJ and its catalogue"]
    fn an_instant_action_seat_wears_its_designs_livery() {
        use mercs_campaign::{
            instant_action::{self, EnemyPick, EnemySkill, Setup},
            livery::{COMPANY_SCHEME, Livery},
            ruleset::Ruleset,
        };
        let p = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let archive = mercs_shell::Archive::open(fs::read(&p).unwrap())
            .unwrap()
            .with_random_catalog(&fs::read(p.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let setup = Setup {
            player: vec!["tbr00std".into(), "cmd00std".into()],
            enemy: vec![EnemyPick::Random],
            mission: 0,
            difficulty: 0,
            planet: None,
            seed: 5,
        };
        let mut launch =
            instant_action::build(&setup, EnemySkill::Page, &archive, Ruleset::ENHANCED)
                .unwrap()
                .launch;
        assert_eq!(launch.player.livery, None);
        let mut player = Draft::new(&archive, "tbr00std").unwrap();
        player
            .set_livery(Livery {
                scheme: Some("night".into()),
                number: None,
                visor: Some("cobalt".into()),
            })
            .unwrap();
        player.apply_to(&mut launch, 0).unwrap();
        assert_eq!(
            launch.player.livery,
            Some(("night".into(), 1, Some("cobalt".into())))
        );
        let mut mate = Draft::new(&archive, "cmd00std").unwrap();
        mate.set_livery(Livery {
            number: Some(42),
            ..Livery::default()
        })
        .unwrap();
        mate.apply_to(&mut launch, 1).unwrap();
        assert_eq!(
            launch.lance[0].livery,
            Some((COMPANY_SCHEME.into(), 42, None))
        );
        let before = launch.clone();
        Draft::new(&archive, "cmd00std")
            .unwrap()
            .apply_to(&mut launch, 1)
            .unwrap();
        assert_eq!(launch, before, "a design with no livery leaves the seat's");
    }

    /// **A design made before a design's ferro-fibrous and endo steel slots
    /// made way still loads** (tester feedback item 62): a version 2 copy
    /// of a shipped Mech that carries one of the kinds, whose first edit
    /// took one of its slots out by hand (which cleared the kind and put a
    /// kit in the lab's stock) and whose armour then came down to the
    /// tonnage, is read back the same Mech, saved again the same file and
    /// judged by the server. The lab refuses that removal today; a stored
    /// design's edits are done again under the rule they were made under.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn an_older_design_that_removed_a_reserved_slot_by_hand_still_loads() {
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let path = std::env::temp_dir().join(format!("omd-older-{}.omd", std::process::id()));
        let variants: Vec<String> = archive.configurations().map(str::to_owned).collect();
        let (mut loaded, mut skipped) = (0, 0);
        for variant in &variants {
            let Ok(mut draft) = Draft::new(&archive, variant) else {
                continue;
            };
            let Some((section, slot, code)) = draft
                .preview()
                .mech
                .config
                .pieces
                .iter()
                .enumerate()
                .find_map(|(section, piece)| {
                    let slot = piece
                        .active_critical_slots()
                        .iter()
                        .position(|c| matches!(c / 10, 900 | 950))?;
                    Some((section, slot, piece.critical_slots[slot]))
                })
            else {
                continue;
            };
            draft
                .edit(LabEdit::Remove { section, slot })
                .unwrap_or_else(|why| panic!("{variant}: {why}"));
            let config = &draft.preview().mech.config;
            assert!(
                if code / 10 == 900 {
                    !lab::has_endo_steel(config)
                } else {
                    !lab::has_ferro_fibrous(config)
                },
                "{variant}: the kind cleared"
            );
            assert_eq!(
                draft.preview().inventory.len(),
                catalogue().len() + 1,
                "{variant}: a kit in the lab's stock"
            );
            while draft.validate().is_err() {
                if draft.edit(LabEdit::ArmourAllowance { delta: -1 }).is_err() {
                    break;
                }
            }
            if draft.validate().is_err() {
                skipped += 1;
                continue;
            }
            draft.save(&path, "Older", true).unwrap();
            let bytes = fs::read(&path).unwrap();
            assert!(bytes.starts_with(MAGIC_CATALOGUE), "{variant}: version 2");
            let (_, back) =
                Draft::load(&archive, &path).unwrap_or_else(|why| panic!("{variant}: {why}"));
            assert_eq!(back.preview(), draft.preview(), "{variant}");
            back.save(&path, "Older", true).unwrap();
            assert_eq!(fs::read(&path).unwrap(), bytes, "{variant}: the same file");
            let (_, judged, _) =
                judge(&archive, &bytes).unwrap_or_else(|why| panic!("{variant}: {why}"));
            assert_eq!(judged.config, draft.preview().mech.config);
            loaded += 1;
        }
        let _ = fs::remove_file(&path);
        println!(
            "older designs with a reserved slot removed by hand: {loaded} loaded, {skipped} over their tonnage"
        );
        assert!(loaded >= 50, "{loaded}");
    }

    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn custom_xl_reopens_with_equipment_and_groups_intact() {
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        for variant in ["cmd00std", "tbr00std"] {
            let mut draft = Draft::new(&archive, variant).unwrap();
            if lab::has_alternate_engine(&draft.preview().mech.config) {
                draft
                    .edit(LabEdit::AlternateEngine { alternate: false })
                    .unwrap();
            }
            let code = draft.preview().mech.config.weapons[0].equipment_code;
            draft.assign(code, 5).unwrap();
            draft.modes[4] = true;
            let standard = draft.preview().mech.config.clone();
            draft
                .edit(LabEdit::AlternateEngine { alternate: true })
                .unwrap();
            let path =
                std::env::temp_dir().join(format!("xl-{variant}-{}.omd", std::process::id()));
            draft.save(&path, "XL", true).unwrap();
            let (_, mut restored) = Draft::load(&archive, &path).unwrap();
            fs::remove_file(path).unwrap();
            assert_eq!(restored.preview(), draft.preview());
            assert_eq!(restored.modes, draft.modes);
            restored
                .edit(LabEdit::AlternateEngine { alternate: false })
                .unwrap();
            assert_eq!(restored.preview().mech.config, standard);
        }
    }

    #[test]
    #[ignore = "needs the original MERCS_PRJ"]
    fn saved_designs_reach_only_their_ia_slots_after_launch_round_trip() {
        use mercs_campaign::{
            instant_action::{self, EnemyPick, EnemySkill, Setup},
            ruleset::Ruleset,
            save,
        };
        let p = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let source = mercs_shell::Archive::open(fs::read(&p).unwrap())
            .unwrap()
            .with_random_catalog(&fs::read(p.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let setup = Setup {
            player: vec!["tbr00std".into(), "cmd00std".into()],
            enemy: vec![
                EnemyPick::Mech("cmd00std".into()),
                EnemyPick::Mech("cmd00std".into()),
            ],
            mission: 0,
            difficulty: 1,
            planet: None,
            seed: 5,
        };
        let mut launch =
            instant_action::build(&setup, EnemySkill::Page, &source, Ruleset::ENHANCED)
                .unwrap()
                .launch;
        let mut player = Draft::new(&source, "tbr00std").unwrap();
        player.modes[3] = true;
        player.apply_to(&mut launch, 0).unwrap();
        let mut enemy = Draft::new(&source, "cmd00std").unwrap();
        let code = enemy.preview().mech.config.weapons[0].equipment_code;
        enemy.assign(code, 5).unwrap();
        enemy.apply_enemy(&mut launch, 1, "cmd00std").unwrap();
        let restored = save::decode_launch(&save::encode_launch(&launch)).unwrap();
        let rules = mercs_session::rules::FlightRules::of(restored.ruleset);
        let built = mercs_session::assembly::assemble(
            source.bytes(),
            &[],
            None,
            Some(&restored),
            &rules,
            mercs_session::world_repair::options(&rules),
        )
        .unwrap();
        assert_eq!(
            built.session.runtime.pilots[0].group_fire_by_group,
            player.modes
        );
        let mut matched = [false; 2];
        for a in &built.session.runtime.ai {
            let label = &built.report.actor_labels[a.actor_index];
            if let Some(i) = ["Enemy 1", "Enemy 2"].iter().position(|name| label == name) {
                matched[i] = true;
                assert_eq!(a.mech.slots[0].mount.group == 4, i == 1);
            }
        }
        assert_eq!(matched, [true, true]);
    }

    #[test]
    #[ignore = "needs original MERCS_PRJ and its catalogue"]
    fn design_round_trip_is_isolated_and_requires_the_correct_seat() {
        use mercs_campaign::{
            instant_action::{self, EnemyPick, EnemySkill, Setup},
            ruleset::Ruleset,
        };
        let p = std::path::PathBuf::from(std::env::var_os("MERCS_PRJ").unwrap());
        let archive = mercs_shell::Archive::open(fs::read(&p).unwrap())
            .unwrap()
            .with_random_catalog(&fs::read(p.with_file_name("MW2SHELL.DLL")).unwrap())
            .unwrap();
        let setup = Setup {
            player: vec!["tbr00std".into(), "cmd00std".into()],
            enemy: vec![EnemyPick::Random],
            mission: 0,
            difficulty: 0,
            planet: None,
            seed: 5,
        };
        let mut launch =
            instant_action::build(&setup, EnemySkill::Page, &archive, Ruleset::ENHANCED)
                .unwrap()
                .launch;
        let initial = launch.clone();
        let mut draft = Draft::new(&archive, "tbr00std").unwrap();
        let code = draft.preview().mech.config.weapons[0].equipment_code;
        assert!(draft.assign(code, 6).is_err());
        draft
            .edit(LabEdit::Armour {
                section: 1,
                side: lab::ArmourSide::Front,
                delta: -1,
            })
            .unwrap();
        draft.assign(code, 5).unwrap();
        draft.modes[4] = true;
        let file = std::env::temp_dir().join(format!("om-draft-{}.omd", std::process::id()));
        draft.save(&file, "Test", false).unwrap();
        assert!(draft.save(&file, "Duplicate", false).is_err());
        let (name, loaded) = Draft::load(&archive, &file).unwrap();
        assert_eq!(name, "Test");
        assert_eq!(draft.preview(), loaded.preview());
        assert!(!loaded.matches_seat(&launch.player.mech));
        assert!(loaded.apply_to(&mut launch, 1).is_err());
        assert_eq!(launch, initial);
        assert!(loaded.apply_to(&mut launch, 0).unwrap()[4]);
        assert!(loaded.matches_seat(&launch.player.mech));
        assert_eq!(launch.lance, initial.lance);
        assert_eq!(
            launch.player.mech.config.weapons[0].constructor_selector(),
            4
        );
        assert_eq!(archive.mek("tbr00std").unwrap(), initial.player.mech.config);
        let mut bytes = fs::read(&file).unwrap();
        bytes[0] ^= 1;
        assert!(Draft::decode(&archive, &bytes).is_err());
        fs::remove_file(file).unwrap();
    }

    /// **The sentences a server barring Clan technology says** (ADR 0296),
    /// from the tables alone: a Clan chassis by its technology base, an
    /// Inner Sphere one by the Clan rows it mounts (a weapon and a ton of
    /// another's ammunition), an aerospace row's base (2) not the Clan's.
    #[test]
    fn a_clan_chassis_or_a_clan_part_is_said_in_one_sentence() {
        assert_eq!(
            clan_sentence(0, &[], "tbr00std").as_deref(),
            Some("This server bars Clan Mechs and technology, and TBR00STD is a Clan Mech.")
        );
        assert_eq!(clan_sentence(1, &[], "ori00std"), None);
        assert_eq!(clan_sentence(2, &[], "aro00std"), None);
        let llas = catalog::SHELL_WEAPONS
            .iter()
            .position(|w| w.name == "acllas")
            .unwrap();
        let lrm = catalog::SHELL_WEAPONS
            .iter()
            .position(|w| w.name == "aclrm10")
            .unwrap();
        let is_lrm = catalog::SHELL_WEAPONS
            .iter()
            .position(|w| w.name == "ailrm10")
            .unwrap();
        // The Inner Sphere's own rows are no Clan parts.
        let rows = clan_rows(
            [is_lrm as u32, llas as u32].into_iter(),
            [lrm as u32 * 100 + 3, is_lrm as u32 * 100].into_iter(),
        );
        assert_eq!(rows, [lrm, llas]);
        assert_eq!(
            clan_sentence(1, &[llas], "ori00std").as_deref(),
            Some(
                "This server bars Clan Mechs and technology, and ORI00STD mounts Clan ER large laser."
            )
        );
        assert!(
            clan_sentence(1, &rows, "ori00std")
                .unwrap()
                .ends_with("mounts Clan LRM 10, Clan ER large laser.")
        );
    }

    /// **The census the Clan switch decides by** (ADR 0296): every row of
    /// the weapons table and the chassis table by its technology base, and
    /// every configuration the archive ships (with the active add-ons'
    /// variants) by its chassis's base and the Clan rows it mounts. Printed
    /// for the decision record; asserted where the switch depends on it.
    #[test]
    #[ignore = "needs MERCS_PRJ"]
    fn the_census_of_clan_chassis_and_parts_over_every_shipped_mech() {
        let archive =
            mercs_shell::Archive::open(fs::read(std::env::var_os("MERCS_PRJ").unwrap()).unwrap())
                .unwrap();
        let by_base = |bases: &mut dyn Iterator<Item = i32>| {
            let mut counts = std::collections::BTreeMap::new();
            for base in bases {
                *counts.entry(base).or_insert(0) += 1;
            }
            counts
        };
        let weapons = by_base(&mut catalog::SHELL_WEAPONS.iter().map(|w| w.technology_base));
        let chassis = by_base(&mut catalog::CHASSIS.iter().map(|c| c.technology_base));
        eprintln!("census: weapons table by technology base {weapons:?}");
        eprintln!("census: chassis table by technology base {chassis:?}");
        let mut ammunition_rows = catalog::SHELL_WEAPONS
            .iter()
            .filter(|w| w.ammunition_per_ton > 0)
            .map(|w| w.technology_base);
        let ammunition = by_base(&mut ammunition_rows);
        eprintln!("census: rows with ammunition by technology base {ammunition:?}");
        let (mut codes, mut unknown) = (std::collections::BTreeMap::new(), Vec::new());
        let (mut is_with_clan, mut clan_with_is) = (Vec::new(), Vec::new());
        for code in archive.configurations() {
            let Some(row) = code.get(..3).and_then(catalog::chassis_by_key) else {
                unknown.push(code.to_owned());
                continue;
            };
            *codes.entry(row.technology_base).or_insert(0) += 1;
            let config = archive.mek(code).unwrap();
            let clan = clan_rows(
                config.weapons.iter().map(|w| w.weapon_class),
                config.ammunition.iter().map(|a| a.weapon_code),
            );
            let all = config.weapons.len() + config.ammunition.len();
            let refused = stock_clan_refusal(&archive, code);
            match row.technology_base {
                CLAN_TECHNOLOGY => {
                    assert!(
                        refused
                            .as_deref()
                            .is_some_and(|s| s.ends_with("is a Clan Mech.")),
                        "{code}: {refused:?}"
                    );
                    if clan.len() < all && all > 0 {
                        let rows: Vec<usize> = config
                            .weapons
                            .iter()
                            .map(|w| w.weapon_class as usize)
                            .filter(|&i| !clan_row(i))
                            .collect();
                        if !rows.is_empty() {
                            clan_with_is.push(format!("{code} {rows:?}"));
                        }
                    }
                }
                _ => {
                    if clan.is_empty() {
                        assert_eq!(refused, None, "{code}");
                    } else {
                        is_with_clan.push(format!("{code} {clan:?}"));
                        assert!(refused.is_some(), "{code}");
                    }
                }
            }
        }
        eprintln!(
            "census: {} configurations, by their chassis's technology base {codes:?}; no chassis row {unknown:?}",
            codes.values().sum::<i32>() + unknown.len() as i32
        );
        eprintln!(
            "census: Inner Sphere configurations mounting a Clan row: {} {is_with_clan:?}",
            is_with_clan.len()
        );
        eprintln!(
            "census: Clan configurations mounting an Inner Sphere weapon: {} {clan_with_is:?}",
            clan_with_is.len()
        );
        eprintln!(
            "census: tbr00std {:?}; urb50std {:?}; ori00std {:?}",
            stock_clan_refusal(&archive, "tbr00std"),
            stock_clan_refusal(&archive, "urb50std"),
            stock_clan_refusal(&archive, "ori00std")
        );
        assert!(stock_clan_refusal(&archive, "tbr00std").is_some());
        // The one stock Inner Sphere configuration with a Clan part (a
        // mission's UrbanMech with a Clan ER small laser) is refused by it.
        assert_eq!(
            stock_clan_refusal(&archive, "urb50std").as_deref(),
            Some(
                "This server bars Clan Mechs and technology, and URB50STD mounts Clan ER small laser."
            )
        );
        assert_eq!(stock_clan_refusal(&archive, "ori00std"), None);
        assert_eq!(stock_clan_refusal(&archive, "cat00std"), None);
    }
}
