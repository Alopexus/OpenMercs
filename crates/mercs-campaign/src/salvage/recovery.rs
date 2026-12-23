//! Recovered from the salvage loader/handler; see campaign-salvage.md.
use crate::{
    career::{Career, Item, ItemClass, Mech},
    catalog, lab, personnel,
    progression::{self, ResourceSource},
};

/// A mission-end recovery record. Rolls are generated once and carried with the
/// record, so reopening the screen or loading a save never rerolls a wreck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recovery {
    pub chassis: String,
    pub label: String,
    pub sections: [[i32; 3]; 8],
    pub rolls: [u16; 96],
    pub gift: bool,
    /// **The company Mech this wreck was**, by the identity its launch
    /// carried (ADR 0290): set by the flight only where the wreck is that
    /// Mech for certain (the player's own seat, a lance seat the return
    /// reports the Mech's damage by), `None` for an enemy's, an ally's or a
    /// gift. Read once, by [`name_company_wrecks`] at the settlement, which
    /// takes it; never saved.
    pub company: Option<crate::career::Identity>,
    /// **The name the player gave that Mech** (ADR 0290), taken from the
    /// career at the settlement and saved with the pile (`SNAM`). The pile
    /// calls the wreck by it, and the Mech stored from it takes it.
    pub name: Option<String>,
}
/// **Carry each company wreck's given name onto its record** (ADR 0290), at
/// the settlement, while the career still holds the names of the Mechs the
/// mission lost: a record the flight tied to a company Mech
/// ([`Recovery::company`]) takes that Mech's name, if it had one, and lets
/// the identity go. A record tied to none takes none; nothing is matched by
/// chassis or by name.
pub fn name_company_wrecks(career: &Career, records: &mut [Recovery]) {
    for record in records {
        if let Some(identity) = record.company.take() {
            record.name = career.given_name(Some(identity)).map(str::to_owned);
        }
    }
}
/// **Whether a destroyed actor is a salvage candidate**: the original's rule
/// (`0x10059A10`, from full-unit destruction) of an own-side wreck, or an
/// enemy Mech the player killed, of the Mech class (`is_mech`, the raw
/// actor class 1); and, a decided departure in both rulesets (ADR 0308, the
/// owner's word of 2026-12-20), only where the wreck's `configuration` is a
/// Mech a player may own ([`catalog::a_players_mech`], the test
/// multiplayer's lists ask). The Mech class also holds the Elementals'
/// armour, the hovercraft, a Pegasus and some vehicles and scripted
/// stand-ins on a Mech's chassis, which the original would write to its
/// pile.
pub fn candidate_allowed(
    dead: bool,
    is_mech: bool,
    configuration: &str,
    own_side: bool,
    hostile: bool,
    killed_by_player: bool,
) -> bool {
    dead && is_mech
        && catalog::a_players_mech(configuration)
        && (own_side || (hostile && killed_by_player))
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SalvageCategory {
    Missile,
    Energy,
    Ballistic,
    Equipment,
    Ammunition,
    #[default]
    Mechs,
}
impl SalvageCategory {
    pub const ALL: [Self; 6] = [
        Self::Mechs,
        Self::Energy,
        Self::Ballistic,
        Self::Missile,
        Self::Equipment,
        Self::Ammunition,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Mechs => "MECHS",
            Self::Energy => "ENERGY",
            Self::Ballistic => "BALLISTIC",
            Self::Missile => "MISSILE",
            Self::Equipment => "EQUIPMENT",
            Self::Ammunition => "AMMO",
        }
    }
    fn index(self) -> usize {
        match self {
            Self::Missile => 0,
            Self::Energy => 1,
            Self::Ballistic => 2,
            Self::Equipment => 3,
            Self::Ammunition => 4,
            Self::Mechs => 5,
        }
    }
}
pub fn category(code: i32) -> Option<SalvageCategory> {
    let mut row = code / 100;
    if (1..=65).contains(&row) {
        if row > 34 {
            row -= 35;
        }
        if (0..10).contains(&row) || (31..35).contains(&row) {
            return Some(SalvageCategory::Missile);
        }
        if (10..20).contains(&row) {
            return Some(SalvageCategory::Ballistic);
        }
        if (20..28).contains(&row) {
            return Some(SalvageCategory::Energy);
        }
    } else if row >= 100 {
        return Some(SalvageCategory::Ammunition);
    }
    matches!(code / 10 * 10, 8000 | 8500 | 9550).then_some(SalvageCategory::Equipment)
}
/// The DropShip's hold: the take is refused when the slots would pass it
/// (201 in the original, whose hold is 200).
pub const HOLD_CAPACITY: i32 = crate::career::DROPSHIP_CAPACITY_SLOTS;
/// Parts of one category a visit may take: refused past 17 already taken.
pub const TAKE_LIMIT: usize = 18;
/// The hold slots a taken part adds: a weapon's critical slots, one for
/// anything else. `None` for a weapon row the catalogue does not hold.
pub fn hold_slots(item: &Item) -> Option<i32> {
    if item.class == ItemClass::Weapon {
        catalog::SHELL_WEAPONS
            .get(item.catalog_index as usize)
            .map(|w| w.critical_slots)
    } else {
        Some(1)
    }
}
pub fn used_capacity(career: &Career) -> i32 {
    career
        .inventory
        .iter()
        .map(|item| {
            if item.class == ItemClass::Ammunition {
                1
            } else if matches!(
                category(item.catalog_index * 100),
                Some(
                    SalvageCategory::Energy | SalvageCategory::Ballistic | SalvageCategory::Missile
                )
            ) {
                catalog::SHELL_WEAPONS
                    .get(item.catalog_index as usize)
                    .map_or(1, |w| w.critical_slots)
            } else {
                1
            }
        })
        .sum()
}
fn duplicate(items: &[Item], index: usize, damaged: bool) -> Option<usize> {
    let selected = items.get(index)?;
    let first = items
        .iter()
        .position(|i| i.class == selected.class && i.catalog_index == selected.catalog_index)?;
    Some(
        items
            .iter()
            .enumerate()
            .skip(first + 1)
            .find(|(_, i)| {
                i.class == selected.class
                    && i.catalog_index == selected.catalog_index
                    && i.damaged == damaged
            })
            .map_or(first, |(i, _)| i),
    )
}
pub fn item_category(item: &Item) -> Option<SalvageCategory> {
    match item.class {
        ItemClass::Ammunition => Some(SalvageCategory::Ammunition),
        ItemClass::Equipment => Some(SalvageCategory::Equipment),
        ItemClass::Weapon => category(item.catalog_index * 100),
    }
}
/// Salvage uses the shell's canonical bin codes, not the lab's expanded
/// calculation namespace. E.g. MEK 11001 stays bin 11001, catalogue row 10.
fn criticals(config: &mercs_formats::mek::MekConfig) -> [[i32; 12]; 8] {
    let mut bins = Vec::new();
    for ammo in &config.ammunition {
        let mut bin = (ammo.ammunition_code / 100 * 100 + 1) as i32;
        while bins.iter().any(|&(_, used)| used == bin) {
            bin += 1;
        }
        if bin % 100 < 21 {
            bins.push((ammo.ammunition_code, bin));
        }
    }
    let mut table = [[-1; 12]; 8];
    for (s, p) in config.pieces.iter().enumerate().take(8) {
        for (c, &code) in p.active_critical_slots().iter().enumerate() {
            table[s][c] = if code >= 10000 {
                bins.iter()
                    .find(|(mek, _)| *mek == u32::from(code))
                    .map_or(i32::from(code), |(_, bin)| *bin)
            } else {
                i32::from(code)
            };
        }
    }
    table
}
/// The original condition calculation consumes the MEK's packed maxima.
pub fn condition(piece: &mercs_formats::mek::MekPiece) -> u8 {
    if piece.armor <= 0 && piece.rear_armor <= 0 && piece.internal <= 0 {
        return 3;
    }
    let level = |armour: i32, maximum: i32| {
        if maximum == 0 {
            0
        } else {
            (15 - (piece.internal.max(0) + armour.max(0)) * 3 / maximum).clamp(0, 15)
        }
    };
    let worst = level(piece.armor, i32::from(piece.location_metadata & 15)).max(level(
        piece.rear_armor,
        i32::from((piece.location_metadata >> 4) & 15),
    ));
    if worst == 0 {
        0
    } else if worst < 12 {
        1
    } else {
        2
    }
}
/// -1 is the original threshold gap, 0 intact, 1 damaged, 2 destroyed.
pub fn yield_state(condition: u8, roll: u16, ammunition: bool) -> i8 {
    let roll = roll % 100;
    let damaged = if ammunition { 0 } else { 1 };
    match condition {
        0 => match roll {
            0..=20 => 2,
            21..=54 => damaged,
            55 => -1,
            _ => 0,
        },
        1 => match roll {
            0..=29 => 2,
            32..=64 => damaged,
            30 | 31 | 65 => -1,
            _ => 0,
        },
        2 => match roll {
            0..=45 => 2,
            46..=94 => damaged,
            95 => -1,
            _ => 0,
        },
        _ => 2,
    }
}
pub fn storable(conditions: [u8; 8], roll: u16) -> bool {
    if conditions[2] == 3 {
        return false;
    }
    let mut n = [0; 4];
    for c in conditions {
        n[usize::from(c.min(3))] += 1;
    }
    let [intact, light, heavy, lost] = n;
    if intact >= 7
        || (light == 1 && intact >= 6)
        || (light < 5 && intact >= 4 && intact + light >= 6)
        || (light < 6 && intact >= 2 && intact + light >= 6)
    {
        return true;
    }
    let chance = if (heavy == 1 && intact + light >= 6) || (light >= 1 && intact >= 6) {
        90
    } else if (2..=3).contains(&light) && intact >= 4 {
        80
    } else if (4..=5).contains(&light) && intact >= 4 {
        70
    } else if light >= 6 {
        60
    } else if heavy == 1 && intact + light >= 5 {
        50
    } else if (2..=3).contains(&heavy) && intact + light >= 4 {
        40
    } else if ((4..=5).contains(&heavy) && intact + light >= 4)
        || (1..=2).contains(&lost)
        || heavy > 6
    {
        30
    } else if lost >= 3 {
        5
    } else {
        0
    };
    roll % 100 < chance
}
#[derive(Debug, Clone, PartialEq)]
pub struct RecoveredPart {
    pub code: i32,
    pub category: SalvageCategory,
    pub state: i8,
    pub item: Item,
    pub cells: Vec<(usize, usize)>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    pub mech: Mech,
    pub storable: bool,
    pub parts: Vec<RecoveredPart>,
    /// The name the player gave the company Mech this wreck was
    /// ([`Recovery::name`]), which the Mech stored from it takes.
    pub name: Option<String>,
}
impl Candidate {
    pub fn from_record(
        record: &Recovery,
        index: usize,
        source: &impl ResourceSource,
    ) -> Option<Self> {
        // The loader overwrites the final three characters of an eight-byte
        // resource name. The installed records already end in "std".
        let name = format!("{}STD", record.chassis.chars().take(5).collect::<String>());
        let config = source.mek(&name)?;
        let year = catalog::chassis_by_key(&record.chassis.chars().take(3).collect::<String>())
            .map_or(3050, |c| c.year);
        let mut mech = progression::mech_from_mek(&name, config, year);
        mech.repair_levels = Some(lab::repair_levels(&mech.config));
        if !record.label.is_empty() {
            mech.config.display_name = record.label.clone();
        }
        if !record.gift {
            for (piece, damage) in mech.config.pieces.iter_mut().zip(record.sections) {
                piece.armor = damage[0];
                piece.rear_armor = damage[1];
                piece.internal = damage[2];
            }
        }
        let conditions = std::array::from_fn(|i| mech.config.pieces.get(i).map_or(3, condition));
        let can_store =
            record.gift || storable(conditions, record.rolls.get(index).copied().unwrap_or(99));
        let mut table = criticals(&mech.config);
        let original = table;
        let mut states = [[-1i8; 12]; 8];
        if !record.gift {
            for section in 0..8 {
                for slot in 0..if matches!(section, 0 | 6 | 7) { 6 } else { 12 } {
                    let code = table[section][slot];
                    if code < 0
                        || category(code / 100 * 100).is_none()
                        || states[section][slot] != -1
                    {
                        if conditions[section] == 3 {
                            table[section][slot] = 0;
                        }
                        continue;
                    }
                    let state = yield_state(
                        conditions[section],
                        record.rolls[slot + section * 8],
                        category(code) == Some(SalvageCategory::Ammunition),
                    );
                    for s in 0..8 {
                        for c in 0..12 {
                            if table[s][c] == code {
                                states[s][c] = state;
                                if state == 2 {
                                    table[s][c] = 0;
                                }
                            }
                        }
                    }
                }
            }
        }
        for section in 0..8 {
            if conditions[section] == 3 && !record.gift {
                table[section] = [0; 12];
            }
        }
        let mut parts = Vec::new();
        for s in 0..8 {
            for c in 0..12 {
                let code = table[s][c];
                if code <= 0 || parts.iter().any(|p: &RecoveredPart| p.code == code) {
                    continue;
                }
                let Some(category) = category(code) else {
                    continue;
                };
                let cells: Vec<_> = (0..8)
                    .flat_map(|s| (0..12).map(move |c| (s, c)))
                    .filter(|&(s, c)| table[s][c] == code)
                    .collect();
                let state = if cells.iter().any(|&(s, c)| states[s][c] == 1) {
                    1
                } else {
                    states[s][c]
                };
                let (class, row, value) = match category {
                    SalvageCategory::Ammunition => {
                        let row = (code - 10000) / 100;
                        let w = catalog::SHELL_WEAPONS.get(row as usize)?;
                        (ItemClass::Ammunition, row, w.ammunition_value)
                    }
                    SalvageCategory::Equipment => match code / 100 * 100 {
                        8000 => (
                            ItemClass::Equipment,
                            if cells.len() == 1 { 1 } else { 2 },
                            2000,
                        ),
                        8500 => (ItemClass::Equipment, 6, 10000),
                        9500 => (ItemClass::Equipment, 5, 50000),
                        _ => continue,
                    },
                    _ => {
                        let row = code / 100;
                        let w = catalog::SHELL_WEAPONS.get(row as usize)?;
                        (ItemClass::Weapon, row, w.purchase_value)
                    }
                };
                parts.push(RecoveredPart {
                    code,
                    category,
                    state,
                    item: Item {
                        class,
                        catalog_index: row,
                        value,
                        installed: None,
                        damaged: state == 1 && class != ItemClass::Ammunition,
                    },
                    cells,
                });
            }
        }
        let old_codes: std::collections::BTreeSet<i32> =
            original.into_iter().flatten().filter(|c| *c > 0).collect();
        let live_codes: std::collections::BTreeSet<i32> =
            table.into_iter().flatten().filter(|c| *c > 0).collect();
        let cooling = if lab::has_double_heat_sinks(&mech.config) {
            2
        } else {
            1
        };
        for code in old_codes.difference(&live_codes) {
            if code / 100 == 80 {
                mech.config.base_cooling = (mech.config.base_cooling - cooling).max(0);
            }
            if code / 100 == 85 {
                mech.config.jump = (mech.config.jump - 1).max(0);
            }
        }
        let stock = mech.config.clone();
        for (s, piece) in mech.config.pieces.iter_mut().enumerate().take(8) {
            for c in 0..12 {
                if original[s][c] > 0 && table[s][c] <= 0 {
                    piece.critical_slots[c] = 0;
                }
            }
        }
        rebuild(&mut mech.config);
        // **A destroyed section's fixed components are destroyed, to be
        // repaired, not gone** (tester feedback item 55). The record's B
        // twin keeps the stock criticals while A's destroyed sections are
        // emptied (`0x100675E8`), and the repair screen restores from owned
        // primary B (`0x1005EFD4` fetches it from `0x100CD10C` as its
        // reference). Building the hangar Mech from A alone lost them for
        // good: the lab counted their slots free and the bay could never
        // put them back. The repair reference carries them, as a company
        // Mech's does after a mission.
        let mut reference = mech.config.clone();
        let mut kept = false;
        for (target, wanted) in reference.pieces.iter_mut().zip(&stock.pieces).take(8) {
            for (cell, &code) in target.critical_slots.iter_mut().zip(&wanted.critical_slots) {
                if *cell == 0 && lab::fixed_component(code) {
                    *cell = code;
                    kept = true;
                }
            }
        }
        if kept {
            mech.repair_config = Some(reference);
        }
        Some(Self {
            mech,
            storable: can_store,
            parts,
            name: record.name.clone(),
        })
    }
}
impl Candidate {
    /// The parts on it that are damaged: TAKE brings them so, and a Mech
    /// stored from the wreck keeps them so.
    pub fn damaged_parts(&self) -> impl Iterator<Item = &RecoveredPart> {
        self.parts.iter().filter(|part| part.item.damaged)
    }

    /// `part` off the wreck: its slots empty, its records gone, the cooling
    /// or the jump it gave with it. Its repair reference lets it go too,
    /// where the wreck has one for its fixed components: a part taken off
    /// is not one lost, for the bay to put back.
    fn lift(&mut self, part: &RecoveredPart) {
        let cooling = if lab::has_double_heat_sinks(&self.mech.config) {
            2
        } else {
            1
        };
        for config in std::iter::once(&mut self.mech.config).chain(&mut self.mech.repair_config) {
            if part.code / 100 == 80 {
                config.base_cooling = (config.base_cooling - cooling).max(0);
            }
            if part.code / 100 == 85 {
                config.jump = (config.jump - 1).max(0);
            }
            for &(s, c) in &part.cells {
                config.pieces[s].critical_slots[c] = 0;
            }
            rebuild(config);
        }
        self.parts.retain(|p| p.code != part.code);
        self.mech.forget_lost_damage();
    }
}
fn rebuild(config: &mut mercs_formats::mek::MekConfig) {
    let live: Vec<u16> = config
        .pieces
        .iter()
        .flat_map(|p| p.active_critical_slots().iter().copied())
        .collect();
    config
        .weapons
        .retain(|w| live.contains(&(w.equipment_code as u16)));
    config
        .ammunition
        .retain(|a| live.contains(&(a.ammunition_code as u16)));
    config.weapon_count = config.weapons.len() as u32;
    config.ammunition_count = config.ammunition.len() as u32;
}
/// Whether a critical can be taken off a wreck at all: the engine, the
/// gyro, the cockpit and the actuators stay with the hull
/// (`Selected critical cannot be moved.`).
#[must_use]
pub fn movable(code: i32) -> bool {
    let family = code / 10 * 10;
    !((7000..=7900).contains(&family) || matches!(family, 9000 | 9500))
}

/// **What accepting a recovery now would keep and what it would leave on
/// the field** (tester feedback item 20), counted over the whole session
/// whatever a screen's filter shows.
///
/// A wreck that can be stored whole and its parts are one thing left, not
/// two: its parts go with it either way, so it is listed once, as a wreck,
/// with the parts still on it. Parts are counted on their own only for a
/// wreck that can only be stripped.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LeftBehind {
    /// Parts taken into the company's stores this visit.
    pub parts_taken: usize,
    /// Wrecks stored as Mechs this visit, by name.
    pub mechs_stored: Vec<String>,
    /// Wrecks that could be stored whole and are still on the pile: the
    /// name and the takeable parts still on it.
    pub wrecks: Vec<(String, usize)>,
    /// Takeable parts on wrecks that can only be stripped: the wreck's name
    /// and the count.
    pub parts: Vec<(String, usize)>,
    /// The company's own Mechs put on the pile this visit.
    pub company_mechs: Vec<String>,
    /// Items from the company's stores marked to leave.
    pub discarded: usize,
}

impl LeftBehind {
    /// Something would be abandoned.
    #[must_use]
    pub fn any(&self) -> bool {
        !(self.wrecks.is_empty()
            && self.parts.is_empty()
            && self.company_mechs.is_empty()
            && self.discarded == 0)
    }

    /// Nothing at all was taken from the recovery.
    #[must_use]
    pub fn everything(&self) -> bool {
        self.parts_taken == 0 && self.mechs_stored.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SalvageSession {
    pub original: Career,
    pub working: Career,
    pub candidates: Vec<Candidate>,
    pub discard: Vec<Item>,
    taken: [usize; 5],
}
impl SalvageSession {
    pub fn new(career: &Career, records: &[Recovery], source: &impl ResourceSource) -> Self {
        Self {
            original: career.clone(),
            working: career.clone(),
            candidates: records
                .iter()
                .enumerate()
                .filter_map(|(i, r)| Candidate::from_record(r, i, source))
                .collect(),
            discard: Vec::new(),
            taken: [0; 5],
        }
    }
    /// Parts taken this visit in `category`, against [`TAKE_LIMIT`].
    pub fn taken(&self, category: SalvageCategory) -> usize {
        self.taken.get(category.index()).copied().unwrap_or(0)
    }
    pub fn take(&mut self, candidate: usize, code: i32) -> Result<(), &'static str> {
        let part = self
            .candidates
            .get(candidate)
            .and_then(|c| c.parts.iter().find(|p| p.code == code))
            .cloned()
            .ok_or("Choose a recoverable part.")?;
        let capacity = hold_slots(&part.item).ok_or("Choose a recoverable part.")?;
        if used_capacity(&self.working) + capacity > HOLD_CAPACITY {
            return Err("Cannot store any more items on the dropship.");
        }
        if self.taken[part.category.index()] >= TAKE_LIMIT {
            return Err("Cannot store any more criticals in this category.");
        }
        if !movable(code) {
            return Err("Selected critical cannot be moved.");
        }
        self.candidates[candidate].lift(&part);
        self.working.inventory.push(part.item);
        self.taken[part.category.index()] += 1;
        Ok(())
    }
    pub fn leave_item(&mut self, index: usize) -> Result<(), &'static str> {
        let index =
            duplicate(&self.working.inventory, index, true).ok_or("Choose an owned item.")?;
        self.discard.push(self.working.inventory.remove(index));
        Ok(())
    }
    pub fn return_item(&mut self, index: usize) -> Result<(), &'static str> {
        let index = duplicate(&self.discard, index, false).ok_or("Choose a discarded item.")?;
        // 0x1006565A has no capacity gate: an intact later duplicate is preferred.
        self.working.inventory.push(self.discard.remove(index));
        Ok(())
    }
    pub fn leave_mech(&mut self, index: usize) -> Result<(), &'static str> {
        if self.working.hangar.len() <= 1 {
            return Err("Cannot discard the last remaining Mech.");
        }
        if index >= self.working.hangar.len() {
            return Err("Choose an owned Mech.");
        }
        let mut mech = self.working.hangar[index].clone();
        let source = MechSource(mech.config.clone());
        let record = Recovery {
            chassis: mech.chassis_key.clone(),
            label: mech.config.display_name.clone(),
            sections: [[0; 3]; 8],
            rolls: [99; 96],
            gift: true,
            company: None,
            name: None,
        };
        let mut candidate = Candidate::from_record(&record, 0, &source)
            .ok_or("This Mech cannot be added to the recovery pile.")?;
        self.working.hangar.remove(index);
        if let Some(id) = mech.assigned_crew {
            personnel::unassign(&mut self.working, id);
        }
        mech.assigned_crew = None;
        // Its damaged parts are damaged on the pile too (ADR 0336).
        for part in &mut candidate.parts {
            if mech
                .fitted_damaged()
                .any(|code| i32::from(code) == part.code)
            {
                part.state = 1;
                part.item.damaged = true;
                part.item.value = lab::damaged_part_value(part.item.class, part.item.catalog_index);
            }
        }
        candidate.mech = mech;
        self.candidates.push(candidate);
        Ok(())
    }
    /// **The wreck at `index` joins the hangar as a Mech**, its damaged
    /// parts still fitted and still damaged ([`Mech::damaged_parts`], ADR
    /// 0336). The original stores the wreck without reading its parts'
    /// states (`+0x4E8`, which only the take at `0x100645A0` reads), so its
    /// lab takes each off intact. Returns how many there are.
    pub fn store(&mut self, index: usize) -> Result<usize, &'static str> {
        let c = self
            .candidates
            .get(index)
            .ok_or("Choose a candidate Mech.")?;
        if !c.storable {
            return Err("This wreck can only be stripped for parts.");
        }
        if self.working.hangar.len() >= 12 {
            return Err("Cannot store any more Mechs.");
        }
        let marks: Vec<u16> = c
            .damaged_parts()
            .filter_map(|part| u16::try_from(part.code).ok())
            .collect();
        let Candidate { mut mech, name, .. } = self.candidates.remove(index);
        mech.damaged_parts.extend(marks);
        mech.forget_lost_damage();
        let count = mech.damaged_parts.len();
        let serial = (0..)
            .find(|n| {
                !self.working.hangar.iter().any(|m| {
                    m.designation.get(3..5).and_then(|s| s.parse::<i32>().ok()) == Some(*n)
                })
            })
            .unwrap();
        mech.designation = format!("{}{:02}MER.MEK", mech.chassis_key, serial);
        let identity = self.working.allocate_identity();
        // A company Mech taken back off the pile keeps its given name under
        // its new identity (ADR 0290), and so does the wreck of a named
        // company Mech lost in the mission; any other wreck has none.
        if let Some(name) = mech
            .identity
            .and_then(|old| self.working.mech_names.remove(&old))
            .or(name)
        {
            self.working.mech_names.insert(identity, name);
        }
        mech.identity = Some(identity);
        mech.assigned_crew = None;
        mech.pending_change = false;
        self.working.hangar.push(mech);
        Ok(count)
    }
    /// **What the pile calls `candidate`**: the name the player gave the
    /// company Mech it is (one left on the pile this visit, or one lost in
    /// the mission, ADR 0290), else its model's own.
    #[must_use]
    pub fn wreck_name(&self, candidate: &Candidate) -> String {
        candidate
            .name
            .clone()
            .unwrap_or_else(|| self.working.mech_name(&candidate.mech))
    }

    /// **`candidate`'s title on the pile's lists**: a given name with the
    /// model's own beside it (`Lucky Strike · Merc Hunchback`), else the
    /// model's own alone.
    #[must_use]
    pub fn wreck_title(&self, candidate: &Candidate) -> String {
        let model = candidate.mech.model_name();
        match candidate
            .name
            .as_deref()
            .or_else(|| self.working.given_name(candidate.mech.identity))
        {
            Some(name) => format!("{name} \u{b7} {model}"),
            None => model.to_owned(),
        }
    }

    /// What accepting now would keep and leave. See [`LeftBehind`].
    #[must_use]
    pub fn left_behind(&self) -> LeftBehind {
        let owned = |mech: &Mech| {
            mech.identity.is_some()
                && self
                    .original
                    .hangar
                    .iter()
                    .any(|m| m.identity == mech.identity)
        };
        let mut left = LeftBehind {
            parts_taken: self.taken.iter().sum(),
            mechs_stored: self
                .working
                .hangar
                .iter()
                .filter(|m| !owned(m))
                .map(|m| self.working.mech_name(m))
                .collect(),
            discarded: self.discard.len(),
            ..LeftBehind::default()
        };
        for candidate in &self.candidates {
            let name = self.wreck_name(candidate);
            let takeable = candidate.parts.iter().filter(|p| movable(p.code)).count();
            if owned(&candidate.mech) {
                left.company_mechs.push(name);
            } else if candidate.storable {
                left.wrecks.push((name, takeable));
            } else if takeable > 0 {
                left.parts.push((name, takeable));
            }
        }
        left
    }

    /// The career as accepting would make it, without consuming the draft:
    /// the caller saves it first and only then replaces the live career, so
    /// a save that fails leaves this session and the pending recovery
    /// exactly as they were. Refused where the career has changed under the
    /// session, as [`Self::commit`] refuses it.
    pub fn staged(&self, career: &Career) -> Result<Career, &'static str> {
        if *career != self.original {
            return Err("The career changed; reopen salvage to review it again.");
        }
        Ok(self.working.clone())
    }

    pub fn commit(self, career: &mut Career) -> Result<(), &'static str> {
        if *career != self.original {
            return Err("The career changed; reopen salvage to review it again.");
        }
        *career = self.working;
        Ok(())
    }
}

struct MechSource(mercs_formats::mek::MekConfig);
impl ResourceSource for MechSource {
    fn mek(&self, _: &str) -> Option<mercs_formats::mek::MekConfig> {
        Some(self.0.clone())
    }
    fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
        None
    }
    fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_formats::mek::{MekAmmunition, MekConfig, MekPiece, MekWeapon};
    fn source() -> MechSource {
        let mut pieces = vec![
            MekPiece {
                armor: 10,
                rear_armor: 0,
                internal: 5,
                critical_slots: [0; 12],
                critical_slot_count: 12,
                location_metadata: 3
            };
            8
        ];
        pieces[4].critical_slots[..5].copy_from_slice(&[2101, 2101, 12101, 8001, 8501]);
        MechSource(MekConfig {
            tonnage: 50,
            movement: 5,
            jump: 1,
            base_cooling: 11,
            weapon_count: 1,
            ammunition_count: 1,
            pieces,
            weapons: vec![MekWeapon {
                equipment_code: 2101,
                weapon_class: 21,
                instance: 1,
                mount_metadata: 0,
            }],
            ammunition: vec![MekAmmunition {
                ammunition_code: 12101,
                weapon_code: 2101,
            }],
            display_name: "Recovery fixture".into(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        })
    }
    fn record() -> Recovery {
        Recovery {
            chassis: "tbr00".into(),
            label: "Test wreck".into(),
            sections: [[10, 0, 5]; 8],
            rolls: [99; 96],
            gift: false,
            company: None,
            name: None,
        }
    }
    /// **A head shot leaves the cockpit to repair, not free slots** (tester
    /// feedback item 55). The wreck's head is emptied, as the original's A
    /// record is; its life support, sensors and cockpit stay in the repair
    /// reference, as its B twin keeps them, and the bay puts them back. A
    /// wreck with no section destroyed carries no reference.
    #[test]
    fn a_head_shot_wreck_keeps_its_fixed_components_to_repair() {
        let fixed = [7900, 7700, 7750, 0, 7700, 7900];
        let MechSource(mut config) = source();
        config.pieces[0].critical_slots[..6].copy_from_slice(&fixed);
        let source = MechSource(config);
        let intact = Candidate::from_record(&record(), 0, &source).unwrap();
        assert_eq!(intact.mech.config.pieces[0].critical_slots[..6], fixed);
        assert_eq!(intact.mech.repair_config, None);

        let mut shot = record();
        shot.sections[0] = [0, 0, 0];
        let candidate = Candidate::from_record(&shot, 0, &source).unwrap();
        let mech = &candidate.mech;
        assert_eq!(
            mech.config.pieces[0].critical_slots[..6],
            [0; 6],
            "destroyed with the head"
        );
        let reference = mech.repair_config.as_ref().expect("kept to repair");
        assert_eq!(reference.pieces[0].critical_slots[..6], fixed);
        assert_eq!(reference.pieces[1..], mech.config.pieces[1..]);
        assert_eq!(reference.weapons, mech.config.weapons);

        let career = Career::new(
            crate::career::Mode::MercenaryCommander,
            "s",
            "u",
            "p",
            10_000_000,
        );
        let mut target = reference.clone();
        for (piece, levels) in target
            .pieces
            .iter_mut()
            .zip(mech.repair_levels.expect("levels"))
        {
            [piece.armor, piece.rear_armor, piece.internal] = levels;
        }
        let mut head = [false; 8];
        head[0] = true;
        let plan = lab::repair_plan(&career, mech, &target, head);
        assert_eq!(plan.refusal, None);
        assert_eq!(plan.working.pieces[0].critical_slots[..6], fixed);
        assert_eq!(plan.needs.len(), 5, "{:?}", plan.needs);
    }

    #[test]
    fn yield_gaps_ammunition_and_whole_mech_gates_match_the_recovery() {
        for (condition, gaps) in [(0, vec![55]), (1, vec![30, 31, 65]), (2, vec![95])] {
            for gap in gaps {
                assert_eq!(yield_state(condition, gap, false), -1);
            }
        }
        assert_eq!(yield_state(0, 20, false), 2);
        assert_eq!(yield_state(0, 21, false), 1);
        assert_eq!(yield_state(0, 21, true), 0);
        assert_eq!(yield_state(1, 66, false), 0);
        assert_eq!(yield_state(2, 94, false), 1);
        assert_eq!(yield_state(2, 96, false), 0);
        assert_eq!(yield_state(3, 99, true), 2);
        let mut sections = [0; 8];
        sections[0] = 3;
        assert!(storable(sections, 99));
        sections[2] = 3;
        assert!(!storable(sections, 0));
        assert!(storable([1; 8], 59));
        assert!(!storable([1; 8], 60));
        let mech = "tbr00std";
        assert!(candidate_allowed(true, true, mech, true, false, false));
        assert!(candidate_allowed(true, true, mech, false, true, true));
        assert!(!candidate_allowed(true, true, mech, false, true, false));
        assert!(!candidate_allowed(true, true, mech, false, false, true));
        assert!(!candidate_allowed(true, false, mech, false, true, true));
        assert!(!candidate_allowed(false, true, mech, true, false, false));
    }
    /// **A wreck whose configuration is no Mech a player may own is no
    /// candidate** (ADR 0308), on the player's side or killed by him alike:
    /// its key has no chassis row. The archive's seven are in the client's
    /// salvage census.
    #[test]
    fn a_wreck_that_is_no_players_mech_is_no_candidate() {
        for configuration in ["zzz00std", "", "tb"] {
            assert!(!catalog::a_players_mech(configuration), "{configuration}");
            assert!(!candidate_allowed(
                true,
                true,
                configuration,
                true,
                false,
                false
            ));
            assert!(!candidate_allowed(
                true,
                true,
                configuration,
                false,
                true,
                true
            ));
        }
        for configuration in ["tbr00std", "TBR00STD", " atl00std "] {
            assert!(catalog::a_players_mech(configuration), "{configuration}");
            assert!(candidate_allowed(
                true,
                true,
                configuration,
                false,
                true,
                true
            ));
        }
    }
    #[test]
    fn grouped_recovery_is_copy_only_and_stripping_removes_the_launch_records() {
        let source = source();
        let record = record();
        let mut career = Career::new(crate::career::Mode::MercenaryCommander, "s", "u", "p", 1000);
        let before = career.clone();
        let mut session = SalvageSession::new(&career, &[record], &source);
        assert_eq!(session.candidates[0].parts.len(), 4);
        assert_eq!(
            session.candidates[0]
                .parts
                .iter()
                .find(|p| p.code == 12101)
                .unwrap()
                .item
                .catalog_index,
            21,
            "bin namespace uses /100"
        );
        session.take(0, 2101).unwrap();
        assert!(session.candidates[0].mech.config.weapons.is_empty());
        assert_eq!(session.working.inventory.len(), 1);
        assert_eq!(career, before);
        assert!(session.take(0, 2101).is_err());
        session.take(0, 8501).unwrap();
        assert_eq!(session.candidates[0].mech.config.jump, 0);
        session.store(0).unwrap();
        assert!(session.candidates.is_empty());
        assert!(session.working.hangar[0].assigned_crew.is_none());
        session.commit(&mut career).unwrap();
        assert_eq!(career.balance, before.balance);
        assert!(career.hangar[0].config.weapons.is_empty());
    }
    #[test]
    fn capacity_duplicate_preferences_and_return_without_a_gate_are_explicit() {
        let source = source();
        let mut career = Career::new(crate::career::Mode::MercenaryCommander, "s", "u", "p", 0);
        let ammo = Item {
            class: ItemClass::Ammunition,
            catalog_index: 40,
            value: 100,
            installed: None,
            damaged: false,
        };
        career.inventory = vec![ammo; HOLD_CAPACITY as usize];
        let mut session = SalvageSession::new(&career, &[record()], &source);
        let before = session.clone();
        assert!(session.take(0, 12101).is_err());
        assert_eq!(session, before);
        session.leave_item(0).unwrap();
        session.take(0, 12101).unwrap();
        assert_eq!(used_capacity(&session.working), HOLD_CAPACITY);
        session.return_item(0).unwrap();
        assert_eq!(
            used_capacity(&session.working),
            HOLD_CAPACITY + 1,
            "original return has no capacity veto"
        );
        let intact = Item {
            class: ItemClass::Weapon,
            catalog_index: 21,
            value: 55,
            installed: None,
            damaged: false,
        };
        let mut damaged = intact.clone();
        damaged.damaged = true;
        session.working.inventory = vec![intact.clone(), damaged.clone()];
        session.discard.clear();
        session.leave_item(0).unwrap();
        assert_eq!(session.discard, [damaged.clone()]);
        assert_eq!(
            session.working.inventory.as_slice(),
            std::slice::from_ref(&intact)
        );
        session.discard.push(intact.clone());
        session.return_item(0).unwrap();
        assert_eq!(session.discard, [damaged]);
    }
    #[test]
    fn the_eighteenth_taken_item_is_admitted_and_the_nineteenth_refused() {
        let source = source();
        let career = Career::new(crate::career::Mode::MercenaryCommander, "s", "u", "p", 0);
        let mut session = SalvageSession::new(&career, &vec![record(); 19], &source);
        for index in 0..18 {
            session.take(index, 2101).unwrap();
        }
        let before = session.clone();
        assert!(session.take(18, 2101).is_err());
        assert_eq!(session, before);
    }

    /// A wreck with its centre torso gone: it can only be stripped.
    fn hulk() -> Recovery {
        let mut record = record();
        record.label = "Hulk".into();
        record.sections[2] = [0, 0, 0];
        record
    }

    /// What accepting would leave, over the whole session: nothing taken,
    /// some taken, everything taken, a wreck stored whole, a gift, a company
    /// Mech on the pile and stores marked to leave.
    #[test]
    fn what_is_left_behind_is_counted_over_the_whole_session() {
        let source = source();
        let mut career = Career::new(crate::career::Mode::MercenaryCommander, "s", "u", "p", 0);
        for name in ["Own one", "Own two"] {
            let mut own = progression::mech_from_mek("hch00std", source.0.clone(), 3050);
            own.identity = Some(career.allocate_identity());
            own.config.display_name = name.into();
            career.hangar.push(own);
        }
        let mut gift = record();
        gift.gift = true;
        gift.label = "Gift".into();
        let records = [record(), hulk(), gift];
        let mut session = SalvageSession::new(&career, &records, &source);
        // Nothing taken: both storable wrecks with their four parts, and
        // the hulk's parts on their own.
        let left = session.left_behind();
        assert!(left.any() && left.everything());
        assert_eq!(
            left.wrecks,
            [("Test wreck".to_owned(), 4), ("Gift".to_owned(), 4)]
        );
        assert_eq!(left.parts, [("Hulk".to_owned(), 4)]);
        assert!(left.company_mechs.is_empty() && left.discarded == 0);
        // Some taken: a partial take is not "everything left".
        session.take(1, 2101).unwrap();
        let left = session.left_behind();
        assert!(left.any() && !left.everything());
        assert_eq!(
            (left.parts_taken, &left.parts[..]),
            (1, &[("Hulk".to_owned(), 3)][..])
        );
        // The hulk stripped bare is no longer something left.
        for code in [12101, 8001, 8501] {
            session.take(1, code).unwrap();
        }
        assert!(session.left_behind().parts.is_empty());
        // A wreck stored whole takes its parts with it: neither is left.
        session.store(0).unwrap();
        let left = session.left_behind();
        assert_eq!(left.mechs_stored, ["Test wreck"]);
        assert_eq!(left.wrecks, [("Gift".to_owned(), 4)]);
        // A wreck stripped of every part is still a wreck that could be
        // stored.
        for code in [2101, 12101, 8001, 8501] {
            session.take(1, code).unwrap();
        }
        assert_eq!(session.left_behind().wrecks, [("Gift".to_owned(), 0)]);
        session.store(1).unwrap();
        let left = session.left_behind();
        assert!(!left.any(), "{left:?}");
        assert_eq!(left.parts_taken, 8);
        // Company property: a Mech put on the pile and an item discarded.
        session.leave_mech(0).unwrap();
        session.leave_item(0).unwrap();
        let left = session.left_behind();
        assert!(left.any());
        assert_eq!(left.company_mechs, ["Own one"]);
        assert_eq!(left.discarded, 1);
        assert!(left.wrecks.is_empty() && left.parts.is_empty());
        assert_eq!(
            left.mechs_stored,
            ["Test wreck", "Gift"],
            "the company's own are not counted as stored"
        );
        // Staging does not consume the draft, twice gives the same career,
        // and a career changed under the session is refused.
        let staged = session.staged(&career).unwrap();
        assert_eq!(session.staged(&career).unwrap(), staged);
        assert_eq!(staged, session.working);
        let mut changed = career.clone();
        changed.balance += 1;
        assert!(session.staged(&changed).is_err());
        // The fixed criticals are never counted as recoverable.
        assert!(!movable(7001) && !movable(7905) && !movable(9001) && !movable(9503));
        assert!(movable(2101) && movable(8001) && movable(12101));
    }

    /// **A named Mech put on the pile and taken back keeps its name** (ADR
    /// 0290): the pile calls it by the name, and the new identity a stored
    /// Mech is given takes the name over. A wreck nobody named takes none.
    #[test]
    fn a_named_mech_left_and_stored_again_keeps_its_name() {
        let source = source();
        let mut career = Career::new(crate::career::Mode::MercenaryCommander, "s", "u", "p", 0);
        for _ in 0..2 {
            let mut own = progression::mech_from_mek("hch00std", source.0.clone(), 3050);
            own.identity = Some(career.allocate_identity());
            career.hangar.push(own);
        }
        let before = career.hangar[0].identity.unwrap();
        career.rename_mech(before, "Lucky Strike").unwrap();
        let mut session = SalvageSession::new(&career, &[record()], &source);
        session.leave_mech(0).unwrap();
        assert_eq!(session.left_behind().company_mechs, ["Lucky Strike"]);
        // The wreck is the first candidate, the company's Mech the second.
        session.store(1).unwrap();
        let back = session.working.hangar.last().unwrap();
        assert_ne!(
            back.identity,
            Some(before),
            "a stored Mech's identity is new"
        );
        assert_eq!(session.working.mech_name(back), "Lucky Strike");
        assert_eq!(session.working.mech_names.len(), 1, "one Mech, one name");
        session.store(0).unwrap();
        let wreck = session.working.hangar.last().unwrap();
        assert_eq!(session.working.given_name(wreck.identity), None);
        assert_eq!(career.mech_name(&career.hangar[0]), "Lucky Strike");
    }

    /// **A named Mech lost in a mission comes back from the pile under its
    /// name** (ADR 0290, the owner's decision of 20 December 2026). Two
    /// named Mechs of one model are lost with an enemy wreck of the same
    /// model and an unnamed company Mech: the settlement carries each name
    /// onto the record the flight tied to that Mech, by identity alone; the
    /// pile calls each wreck by its own name with the model beside it; each
    /// Mech stored takes its own; the enemy's and the unnamed one's take
    /// none.
    #[test]
    fn a_named_mech_lost_in_a_mission_is_salvaged_back_under_its_name() {
        let source = source();
        let mut career = Career::new(crate::career::Mode::MercenaryCommander, "s", "u", "p", 0);
        for _ in 0..4 {
            let mut own = progression::mech_from_mek("tbr00std", source.0.clone(), 3050);
            own.identity = Some(career.allocate_identity());
            career.hangar.push(own);
        }
        let ids: Vec<_> = career.hangar.iter().map(|m| m.identity.unwrap()).collect();
        career.rename_mech(ids[0], "Lucky Strike").unwrap();
        career.rename_mech(ids[1], "Second Wind").unwrap();
        career.rename_mech(ids[3], "Survivor").unwrap();
        let wreck = |company: Option<i32>, roll: u16| Recovery {
            company,
            rolls: [roll; 96],
            ..record()
        };
        // In the flight's order: the player's, the enemy's, the lance's.
        let mut pile = vec![
            wreck(Some(ids[0]), 99),
            wreck(None, 98),
            wreck(Some(ids[1]), 97),
            wreck(Some(ids[2]), 96),
        ];
        name_company_wrecks(&career, &mut pile);
        assert_eq!(
            pile.iter().map(|r| r.name.as_deref()).collect::<Vec<_>>(),
            [Some("Lucky Strike"), None, Some("Second Wind"), None]
        );
        assert!(
            pile.iter().all(|r| r.company.is_none()),
            "the identity is let go once read"
        );
        // The settlement's cleanup takes the lost Mechs out of the hangar.
        career.hangar.retain(|m| m.identity == Some(ids[3]));
        let mut session = SalvageSession::new(&career, &pile, &source);
        let names: Vec<_> = session
            .candidates
            .iter()
            .map(|c| session.wreck_name(c))
            .collect();
        assert_eq!(
            names,
            ["Lucky Strike", "Test wreck", "Second Wind", "Test wreck"]
        );
        assert_eq!(
            session.wreck_title(&session.candidates[0]),
            "Lucky Strike \u{b7} Test wreck"
        );
        assert_eq!(session.wreck_title(&session.candidates[1]), "Test wreck");
        assert_eq!(
            session
                .left_behind()
                .wrecks
                .iter()
                .map(|(name, _)| name.as_str())
                .collect::<Vec<_>>(),
            names
        );
        for _ in 0..4 {
            session.store(0).unwrap();
        }
        let stored: Vec<_> = session.working.hangar[1..]
            .iter()
            .map(|m| session.working.given_name(m.identity))
            .collect();
        assert_eq!(
            stored,
            [Some("Lucky Strike"), None, Some("Second Wind"), None]
        );
        assert_eq!(
            session
                .working
                .given_name(session.working.hangar[0].identity),
            Some("Survivor")
        );
        assert!(
            session.working.hangar[1..]
                .iter()
                .all(|m| !ids.contains(&m.identity.unwrap())),
            "a stored Mech's identity is new"
        );
        assert_eq!(session.left_behind().mechs_stored[0], "Lucky Strike");
    }

    /// **A named wreck stripped for parts or left behind takes its name with
    /// it**: nothing the company keeps is called by it.
    #[test]
    fn a_named_wreck_left_on_the_pile_takes_its_name_with_it() {
        let source = source();
        let mut career = Career::new(crate::career::Mode::MercenaryCommander, "s", "u", "p", 0);
        let mut own = progression::mech_from_mek("tbr00std", source.0.clone(), 3050);
        own.identity = Some(career.allocate_identity());
        career.hangar.push(own);
        let pile = vec![Recovery {
            name: Some("Lucky Strike".into()),
            ..record()
        }];
        let mut session = SalvageSession::new(&career, &pile, &source);
        assert_eq!(session.wreck_name(&session.candidates[0]), "Lucky Strike");
        session.take(0, 2101).unwrap();
        session.commit(&mut career).unwrap();
        assert!(
            career
                .hangar
                .iter()
                .all(|m| career.given_name(m.identity).is_none())
        );
    }
}
