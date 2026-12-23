//! The career's four lifetimes as four types.
//!
//! [The career state specification](../../../docs/behavior/campaign-career-state.md)
//! finds four lifetimes mixed in the original's one `0x2E63`-byte record
//! and says a new engine should not inherit the mixture. So:
//!
//! - [`Career`] is the **durable** state, which persists across every
//!   contract: the balance, the identity issuer, the hangar, both personnel
//!   collections, the inventory, the named-scenario completion flags, free
//!   play, the roster limit, and the five expense rates the new-career
//!   initialiser writes once;
//! - [`Contract`] is the **current contract**, replaced wholesale when a
//!   campaign definition loads: the awards and objective rates, the period
//!   multiplier, the successor lists, the texts, the scenario, and the
//!   offered half, which the progression specification establishes is the
//!   definition's and not the player's;
//! - [`Launch`] is what **crosses to the simulation** for one mission, and
//!   is rebuilt from the other two rather than persisted;
//! - the original's screen ids and refresh flags get **no type at all**;
//!   where a career resumes is a phase of the contract.
//!
//! Records the original keeps as two families with three different meanings
//! for adjacency are kept here as what they are: an owned Mech is one
//! [`Mech`] (the original's A record; its mirror is derivable and not
//! kept), the two personnel collections are [`Person`] and [`Support`]
//! (independent, never paired, per
//! [the personnel specification](../../../docs/behavior/campaign-personnel.md)),
//! and the inventory is one collection of [`Item`]s whose class says which
//! of the original's two arrays each would have been in.
//!
//! **Numbers here are the specification's.** The capacities, the rates and
//! the starting balance each cite the section they come from, and each has
//! a test. Nothing in this module moves money or a record: those rules are
//! milestone 2's, as functions over these types.

use mercs_formats::mek::MekConfig;

use crate::ruleset::Ruleset;

/// A record identity, allocated from the career's one counter across the
/// hangar and both personnel collections. Identities are unique across all
/// three and dense in none of them.
pub type Identity = i32;

/// The two career modes the original's main menu names, which are its shell
/// modes 0 and 1. Instant action, shell mode 2, has no career.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// *Mercenary*: the linear novice mode. Starts with a zero balance,
    /// bulk-hires the whole offered roster, and commits lab work free.
    Mercenary,
    /// *Mercenary Commander*: the career, with finances and a choice of
    /// contracts. Starts with the first definition's `contract_award_a`.
    MercenaryCommander,
}

impl Mode {
    /// The original's `shell_mode` value at career `+0x23BB`.
    #[must_use]
    pub fn shell_mode(self) -> i32 {
        match self {
            Self::Mercenary => 0,
            Self::MercenaryCommander => 1,
        }
    }

    #[must_use]
    pub fn from_shell_mode(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Mercenary),
            1 => Some(Self::MercenaryCommander),
            _ => None,
        }
    }
}

/// The five expense rates the new-career initialiser writes, in career
/// mode only, each with exactly one writer (career state, *New-career
/// initialization*). The reading of the five as distinct cost categories
/// is `probable`; the values are `confirmed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpenseRates {
    /// Per owned Mech, career `+0x23A3`.
    pub per_mech_a: i32,
    /// Per owned Mech, the second family, career `+0x23A7`.
    pub per_mech_b: i32,
    pub flat_a: i32,
    pub flat_b: i32,
    pub flat_c: i32,
}

impl ExpenseRates {
    /// The initialiser's defaults.
    pub const NEW_CAREER: Self = Self {
        per_mech_a: 10_000,
        per_mech_b: 2_000,
        flat_a: 1_000,
        flat_b: 500,
        flat_c: 720,
    };
}

/// The roster size limit at career start; raised to 4 elsewhere, and what
/// it bounds beyond the family B toggle is open (career state, *Remaining
/// unknowns*).
pub const ROSTER_SIZE_LIMIT_INITIAL: i32 = 3;
/// The named-scenario table's size, one completion flag each.
pub const NAMED_SCENARIOS: usize = 23;
/// The hangar's capacity: a purchase is refused when the count *equals*
/// this, an equality and not a bound (lab transactions, *Mech bay*).
pub const HANGAR_CAPACITY: usize = 12;
/// Hired crew, family A: hire admitted while the count is below this.
pub const CREW_CAPACITY: usize = 8;
/// Family B: hire admitted while the count is below this.
pub const SUPPORT_CAPACITY: usize = 1;
/// The dropship's carrying capacity in critical slots (lab transactions,
/// *Equipment store*).
///
/// **The original's is 200; this is far higher, in both presets**
/// (decided 2026-12-23). 4,000 is what the co-operative lobby can carry: it sends a player the
/// whole inventory in one record of at most 64 KiB
/// ([`crate::save::coop_inventory_bytes`]), 4,368 items, and a salvage
/// return and a contract's award may go a little over the limit.
pub const DROPSHIP_CAPACITY_SLOTS: i32 = 4_000;
/// The attribute block's width, exported to the simulation as eight `i16`.
pub const ATTRIBUTE_SLOTS: usize = 8;

/// The durable career.
#[derive(Debug, Clone, PartialEq)]
pub struct Career {
    pub records: crate::records::CareerRecords,
    pub deployment: crate::deployment::Deployment,
    /// Optional player-authored company insignia, outside the compatibility rules.
    pub crest: Option<crate::crest::CompanyCrest>,
    /// Each owned Mech's livery where the player chose one (ADR 0043), by
    /// identity. See [`crate::livery`].
    pub liveries: std::collections::BTreeMap<Identity, crate::livery::Livery>,
    /// **The names the player gave owned Mechs** (tester feedback item 41,
    /// ADR 0290), by identity, as [`Self::liveries`] keeps a livery: the
    /// name stays with the Mech through a repair, a refit, a lance and a
    /// mission because its identity does. OpenMercs's own: the original
    /// names a Mech by its configuration only. Saved in the `MNAM` chunk
    /// only when it holds one; set through [`Self::rename_mech`].
    pub mech_names: std::collections::BTreeMap<Identity, String>,
    /// The co-operative campaign's players (ADR 0222), empty in single
    /// player; saved in the `COOP` chunk only when it holds one.
    pub coop: crate::coop::CoopRoster,
    /// The career's date (tester feedback item 17), saved in the `CLND`
    /// chunk. `None` only in a career saved before the calendar, until the
    /// shell gives it one from what that career can still show.
    pub calendar: Option<crate::calendar::Calendar>,
    pub pending_salvage: Vec<crate::salvage::Recovery>,
    pub mode: Mode,
    /// The save slot's display name, career `+0x0002`.
    pub slot_name: String,
    /// The player's company or unit, career `+0x0102`.
    pub unit_name: String,
    /// Signed and never clamped: the periodic expense can drive it negative.
    pub balance: i32,
    /// The identity issuer, career `+0x015E`: monotonic, never reused, one
    /// counter for the hangar and both personnel collections. Persisted as
    /// a value in its own right and never reconstructed from the records.
    pub identifier_counter: Identity,
    pub expense_rates: ExpenseRates,
    pub roster_size_limit: i32,
    /// Owned Mechs, at most [`HANGAR_CAPACITY`] by the bay's gate.
    pub hangar: Vec<Mech>,
    /// Personnel family A: hired crew and the player's own record.
    pub crew: Vec<Person>,
    /// Personnel family B, whose gameplay noun is still open.
    pub support: Vec<Support>,
    /// Owned inventory, both of the original's class-split arrays.
    pub inventory: Vec<Item>,
    /// One flag per entry of the 23-entry named-scenario table.
    pub named_scenario_completion: [bool; NAMED_SCENARIOS],
    pub free_play_unlocked: bool,
    /// Set by two of the four selector cases after a debrief.
    pub terminated: bool,
}

impl Career {
    /// A new career, as the initialiser at `0x1006CBB4` makes one: the
    /// five rates and the roster limit, the starting balance by mode, and
    /// the player's own record, created at `0x1005B744` with every
    /// attribute at `-1` and no salary, which is what makes the player
    /// deploy with the default vector and cost nothing.
    ///
    /// `first_award_a` is the first definition's `contract_award_a`, which
    /// seeds the balance in career mode and nothing in novice mode.
    #[must_use]
    pub fn new(
        mode: Mode,
        slot_name: &str,
        unit_name: &str,
        player_name: &str,
        first_award_a: i32,
    ) -> Self {
        let mut career = Self {
            records: Default::default(),
            deployment: Default::default(),
            crest: None,
            liveries: Default::default(),
            mech_names: Default::default(),
            coop: Default::default(),
            calendar: None,
            pending_salvage: Vec::new(),
            mode,
            slot_name: slot_name.to_owned(),
            unit_name: unit_name.to_owned(),
            balance: match mode {
                Mode::Mercenary => 0,
                Mode::MercenaryCommander => first_award_a,
            },
            identifier_counter: 0,
            expense_rates: ExpenseRates::NEW_CAREER,
            roster_size_limit: ROSTER_SIZE_LIMIT_INITIAL,
            hangar: Vec::new(),
            crew: Vec::new(),
            support: Vec::new(),
            inventory: Vec::new(),
            named_scenario_completion: [false; NAMED_SCENARIOS],
            free_play_unlocked: false,
            terminated: false,
        };
        let identity = career.allocate_identity();
        career.crew.push(Person {
            resource: None,
            name: player_name.to_owned(),
            identity: Some(identity),
            assigned_mech: None,
            attributes: [-1; ATTRIBUTE_SLOTS],
            salary: 0,
            text_a: String::new(),
            text_b: String::new(),
            biography: String::new(),
            is_player: true,
        });
        career
    }

    /// The allocator at `0x10048D73`: returns the counter and post-increments
    /// it. Never decreases; released identities are never reused.
    pub fn allocate_identity(&mut self) -> Identity {
        let identity = self.identifier_counter;
        self.identifier_counter += 1;
        identity
    }

    /// The player's own record, looked up by its marker and never by
    /// position, as the two lookups at `0x1004A254` and `0x1004A2B4` do.
    #[must_use]
    pub fn player(&self) -> Option<&Person> {
        self.crew.iter().find(|person| person.is_player)
    }

    /// **The name the player gave the Mech of `identity`**, if any. `None`
    /// for an offered Mech, which has no identity.
    #[must_use]
    pub fn given_name(&self, identity: Option<Identity>) -> Option<&str> {
        self.mech_names.get(&identity?).map(String::as_str)
    }

    /// **What the shell calls `mech`**: the name the player gave it, else
    /// its model's own ([`Mech::model_name`]).
    #[must_use]
    pub fn mech_name(&self, mech: &Mech) -> String {
        self.given_name(mech.identity)
            .unwrap_or_else(|| mech.model_name())
            .to_owned()
    }

    /// **Give the owned Mech of `identity` a name** (ADR 0290): trimmed, at
    /// most [`MECH_NAME_LIMIT`] characters of the shell's glyphs
    /// ([`mech_name_glyph`]). An empty name forgets the given one, and the
    /// Mech is called by its designation again. A refusal changes nothing.
    pub fn rename_mech(&mut self, identity: Identity, name: &str) -> Result<(), RenameRefusal> {
        if !self.hangar.iter().any(|m| m.identity == Some(identity)) {
            return Err(RenameRefusal::NoSuchMech);
        }
        let name = name.trim();
        if let Some(glyph) = name.chars().find(|&c| !mech_name_glyph(c)) {
            return Err(RenameRefusal::Glyph(glyph));
        }
        if name.chars().count() > MECH_NAME_LIMIT {
            return Err(RenameRefusal::TooLong);
        }
        if name.is_empty() {
            self.mech_names.remove(&identity);
        } else {
            self.mech_names.insert(identity, name.to_owned());
        }
        Ok(())
    }
}

/// The most characters a Mech's given name takes (ADR 0290).
pub const MECH_NAME_LIMIT: usize = 24;

/// **Whether a Mech's given name may hold `glyph`**: the printable ASCII the
/// shell's faces and its on-screen keys carry, the space among them.
#[must_use]
pub fn mech_name_glyph(glyph: char) -> bool {
    matches!(glyph, ' '..='~')
}

/// **Why a Mech's name was not taken** ([`Career::rename_mech`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenameRefusal {
    /// The company owns no Mech of that identity.
    NoSuchMech,
    /// Longer than [`MECH_NAME_LIMIT`] characters.
    TooLong,
    /// A character the shell cannot draw ([`mech_name_glyph`]).
    Glyph(char),
}

/// **A Mech's name and its rules, for its own chunk of a save**: whether
/// `name` is one [`Career::rename_mech`] could have stored, trimmed and
/// non-empty.
#[must_use]
pub fn stored_mech_name(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && name.chars().count() <= MECH_NAME_LIMIT
        && name.chars().all(mech_name_glyph)
}

/// One owned or offered Mech: the original's live A record, with the
/// mirror it regenerates at every commit left derivable rather than kept.
///
/// The configuration is the archive's own [`MekConfig`]; whether the
/// original's `0x9D3` record shares its critical-slot namespace is research
/// item R3 of the plan and milestone 2's first question.
#[derive(Debug, Clone, PartialEq)]
pub struct Mech {
    /// `None` while offered; allocated when bought, or when the novice
    /// mode issues it.
    pub identity: Option<Identity>,
    /// The chassis catalog key, primary `+0x99C`.
    pub chassis_key: String,
    /// The unit designation, primary `+0x9A3`.
    pub designation: String,
    /// The unit's era year, primary `+0x9C3`, which the era matrix values
    /// against the career's year.
    pub era_year: i32,
    /// The technology-base flag, primary `+0x9CF`, of which only bits 0
    /// and 1 are meaningful.
    pub technology_base: i32,
    /// The crew record's identity assigned to this Mech, matched against
    /// the person's own identity and never resolved by position.
    pub assigned_crew: Option<Identity>,
    /// The lab's pending-change flag, primary `+0x9CC`.
    pub pending_change: bool,
    /// Primary `+0x994`: set by the lab's accept (`0x10011C64`,
    /// `0x10018E95`) and cleared by the `MEK` builder, and nothing else
    /// writes it. The novice mode keeps a Mech across its reset and its
    /// issue only while this is set.
    pub lab_committed: bool,
    pub config: MekConfig,
    /// Accepted front/rear/internal repair targets, captured before damage.
    /// Old saves use the archive fallback; component targets are below.
    pub repair_levels: Option<[[i32; 3]; 8]>,
    /// Accepted component layout retained across losses for repair/refit.
    pub repair_config: Option<MekConfig>,
    /// **Each weapon group's fire mode, as set in the Mechlab** (tester
    /// feedback item 23): `true` a group in group fire, `false` in chain
    /// fire, which is the shipped state and every Mech's until it is set.
    /// OpenMercs's own: the original keeps no mode with a Mech. The groups
    /// themselves are the configuration's
    /// (`MekWeapon::constructor_selector`). A launch seats the player with
    /// these under the rules that give each group its own mode (`RULE` 135
    /// on); under every other rule they are unread.
    pub group_fire: [bool; WEAPON_GROUPS],
    /// **Each weapon's groups where they are not its one group** (tester
    /// feedback item 29, `RULE` 142): a weapon in several groups or in none,
    /// a bit a group (bit 0 group 1), by the weapon's equipment code
    /// (`MekWeapon::equipment_code`, what a mission's slot carries too). A
    /// weapon with no entry is in its configuration's one group
    /// (`MekWeapon::constructor_selector`), so a Mech nobody has set has
    /// none and its record is what it was. Flown under the rules that give
    /// a weapon several groups; under every other rule unread.
    pub weapon_sets: std::collections::BTreeMap<u32, u8>,
    /// **The fitted parts that are damaged** (ADR 0336), each by its critical
    /// code: a weapon, a heat sink, a jump jet or CASE as the wreck the Mech
    /// was stored from had it. Such a part does nothing in flight
    /// ([`Self::flown_config`]), is mended in place by the repair bay, and
    /// comes off damaged. The original has no place for it: its wreck's
    /// marks (`+0x4E8`) end with the salvage. Ammunition is never damaged.
    pub damaged_parts: std::collections::BTreeSet<u16>,
}

impl Mech {
    /// **The damaged parts that are still fitted**, by critical code.
    pub fn fitted_damaged(&self) -> impl Iterator<Item = u16> + '_ {
        self.damaged_parts
            .iter()
            .copied()
            .filter(|&code| self.carries(code))
    }

    fn carries(&self, code: u16) -> bool {
        self.config
            .pieces
            .iter()
            .any(|piece| piece.active_critical_slots().contains(&code))
    }

    /// Lets go the marks of parts no longer fitted: whatever takes a part's
    /// place, or its code, is another part.
    pub fn forget_lost_damage(&mut self) {
        if !self.damaged_parts.is_empty() {
            self.damaged_parts = self.fitted_damaged().collect();
        }
    }

    /// How many of its weapons are damaged and will not fire.
    #[must_use]
    pub fn damaged_weapons(&self) -> usize {
        self.fitted_damaged().filter(|code| *code < 7000).count()
    }

    /// **The configuration it flies with**: its own, without the damaged
    /// sinks, jets and CASE, whose cells are as empty as a lost part's and
    /// whose cooling and lift are gone. A damaged weapon keeps its place,
    /// for the launch to put out of action and the display to show so.
    #[must_use]
    pub fn flown_config(&self) -> MekConfig {
        let mut config = self.config.clone();
        let sink = if crate::lab::has_double_heat_sinks(&config) {
            2
        } else {
            1
        };
        for code in self.fitted_damaged().filter(|code| *code >= 7000) {
            match code / 50 * 50 {
                8000 => config.base_cooling = (config.base_cooling - sink).max(0),
                8500 => config.jump = (config.jump - 1).max(0),
                _ => {}
            }
            for piece in &mut config.pieces {
                let active = piece.active_critical_slots().len();
                for cell in &mut piece.critical_slots[..active] {
                    if *cell == code {
                        *cell = 0;
                        if code / 50 * 50 == 9550 {
                            piece.location_metadata &= !0x100;
                        }
                    }
                }
            }
        }
        config
    }
    /// **The model's own name**: its configuration's (`DC Awesome`, what
    /// the archive or a salvage gave it), else its designation. What the
    /// shell shows beside a name the player gave it.
    #[must_use]
    pub fn model_name(&self) -> &str {
        let name = self.config.display_name.trim();
        if name.is_empty() {
            &self.designation
        } else {
            &self.config.display_name
        }
    }

    /// **Weapon `index`'s groups**, a bit a group: its entry in
    /// [`Self::weapon_sets`], else its configuration's one group. `0` for
    /// no such weapon.
    #[must_use]
    pub fn weapon_set(&self, index: usize) -> u8 {
        self.config.weapons.get(index).map_or(0, |weapon| {
            self.weapon_sets
                .get(&weapon.equipment_code)
                .copied()
                .unwrap_or_else(|| one_group_set(weapon.constructor_selector()))
        })
    }

    /// **The sets this Mech carries that are not their weapon's one group**,
    /// by equipment code, in code order, for the weapons it has fitted:
    /// what a save, a launch and a co-op record write. Empty for a Mech
    /// nobody has set.
    #[must_use]
    pub fn shared_weapon_sets(&self) -> Vec<(u32, u8)> {
        let mut sets: Vec<(u32, u8)> = self
            .config
            .weapons
            .iter()
            .filter_map(|weapon| {
                let set = *self.weapon_sets.get(&weapon.equipment_code)?;
                (set != one_group_set(weapon.constructor_selector()))
                    .then_some((weapon.equipment_code, set))
            })
            .collect();
        sets.sort_unstable();
        sets.dedup_by_key(|(code, _)| *code);
        sets
    }

    /// **[`Self::shared_weapon_sets`] with the lost weapons' too**: what a
    /// save writes, so a weapon a repair will bring back comes back in its
    /// groups across a save as well.
    #[must_use]
    pub fn kept_weapon_sets(&self) -> Vec<(u32, u8)> {
        let mut sets = self.shared_weapon_sets();
        let lost = self.repair_config.iter().flat_map(|c| &c.weapons);
        for weapon in lost {
            let code = weapon.equipment_code;
            if self.config.weapons.iter().all(|w| w.equipment_code != code)
                && let Some(&set) = self.weapon_sets.get(&code)
                && set != one_group_set(weapon.constructor_selector())
            {
                sets.push((code, set));
            }
        }
        sets.sort_unstable();
        sets.dedup_by_key(|(code, _)| *code);
        sets
    }
}

/// **How a Mech's weapons are grouped, apart from everything else it is**:
/// each group's fire mode, and each weapon's one group and set. What the
/// Mechlab may change where a refit is shut ([`crate::lab::commit_groups`])
/// and what a flight brings home.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WeaponGrouping {
    pub group_fire: [bool; WEAPON_GROUPS],
    pub weapons: Vec<GroupedWeapon>,
}

/// One weapon of a [`WeaponGrouping`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GroupedWeapon {
    /// The weapon's equipment code (`MekWeapon::equipment_code`).
    pub code: u32,
    /// Its one group from zero, the configuration's selector.
    pub group: u8,
    /// Its groups, a bit a group ([`Mech::weapon_sets`]).
    pub set: u8,
}

impl Mech {
    /// This Mech's own grouping, a weapon at a time as they are fitted.
    #[must_use]
    pub fn grouping(&self) -> WeaponGrouping {
        WeaponGrouping {
            group_fire: self.group_fire,
            weapons: self
                .config
                .weapons
                .iter()
                .enumerate()
                .map(|(index, weapon)| GroupedWeapon {
                    code: weapon.equipment_code,
                    group: weapon.constructor_selector() as u8,
                    set: self.weapon_set(index),
                })
                .collect(),
        }
    }

    /// **Take `grouping` and nothing else**: the modes, each weapon's one
    /// group (in the configuration, and in the layout a repair restores, so
    /// a weapon lost comes back in its groups) and its set. A weapon the
    /// grouping does not name keeps what it had.
    pub fn regroup(&mut self, grouping: &WeaponGrouping) {
        self.group_fire = grouping.group_fire;
        for config in std::iter::once(&mut self.config).chain(&mut self.repair_config) {
            let mut taken = vec![false; grouping.weapons.len()];
            for weapon in &mut config.weapons {
                // The next of its code, so two weapons that share one
                // (an archive's oddity) keep their order.
                let Some(at) = (0..taken.len())
                    .find(|&i| !taken[i] && grouping.weapons[i].code == weapon.equipment_code)
                else {
                    continue;
                };
                taken[at] = true;
                let group = u32::from(grouping.weapons[at].group);
                // The default selector reads as the first group: left as
                // it is where that is the group.
                if (group as usize) < WEAPON_GROUPS && weapon.constructor_selector() != group {
                    weapon.mount_metadata = (weapon.mount_metadata & !0x0f00) | (group << 8);
                }
            }
        }
        for weapon in &grouping.weapons {
            let set = weapon.set & ((1 << WEAPON_GROUPS) - 1);
            if set == one_group_set(u32::from(weapon.group)) {
                self.weapon_sets.remove(&weapon.code);
            } else {
                self.weapon_sets.insert(weapon.code, set);
            }
        }
    }
}

/// The set of one group, a bit a group: what a weapon with no entry in
/// [`Mech::weapon_sets`] is in.
#[must_use]
pub fn one_group_set(selector: u32) -> u8 {
    u8::try_from(selector).map_or(0, mercs_sim::group_keys::set_of)
}

/// The weapon groups a Mech's weapons are put in: the simulation's five.
pub const WEAPON_GROUPS: usize = mercs_sim::group_keys::WEAPON_GROUPS;

/// Personnel family A: a crew member, or the player's own record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// The authored archive resource this record was built from, when it
    /// was; the player's record has none, and an imported one may not.
    pub resource: Option<String>,
    pub name: String,
    /// `None` while offered; allocated at hire.
    pub identity: Option<Identity>,
    /// The Mech this person crews, by the Mech's identity; cleared at hire
    /// and by a sale.
    pub assigned_mech: Option<Identity>,
    /// The eight slots exported to the simulation; a negative slot takes
    /// the default table's value at deploy.
    pub attributes: [i16; ATTRIBUTE_SLOTS],
    /// Per expense period, summed at settlement; the player's is zero and
    /// exempt anyway.
    pub salary: i32,
    pub text_a: String,
    pub text_b: String,
    pub biography: String,
    /// The marker at `+0x2064`, written once on the player's own record and
    /// used as the lookup key for it.
    pub is_player: bool,
}

/// Personnel family B: an independent collection, never a pair with A.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Support {
    pub resource: Option<String>,
    pub name: String,
    pub identity: Option<Identity>,
    /// Per expense period, summed unconditionally.
    pub salary: i32,
    /// The roster screen's selection toggle, `+0x2C`.
    pub selected: bool,
    pub attributes: [i16; ATTRIBUTE_SLOTS],
    pub text: String,
    /// The five-character chassis key the cleanup builds a generated file
    /// name from.
    pub chassis_key: String,
    /// The removal flag, `+0x5D`: the record is freed at cleanup when set.
    pub removal: bool,
    pub biography: String,
}

/// An inventory record's class, which namespaces its catalog index and
/// selects which of the original's two arrays it lived in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemClass {
    Weapon,
    Ammunition,
    Equipment,
}

impl ItemClass {
    /// The original's class byte at inventory `+0x08`.
    #[must_use]
    pub fn code(self) -> u8 {
        match self {
            Self::Weapon => 0,
            Self::Ammunition => 1,
            Self::Equipment => 2,
        }
    }

    #[must_use]
    pub fn from_code(code: u8) -> Option<Self> {
        match code {
            0 => Some(Self::Weapon),
            1 => Some(Self::Ammunition),
            2 => Some(Self::Equipment),
            _ => None,
        }
    }
}

/// One inventory record, owned or offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub class: ItemClass,
    /// The catalog index within the class's own namespace.
    pub catalog_index: i32,
    /// The stored currency value every pricing path reads, set when the
    /// record is created and never rewritten, not even by repair.
    pub value: i32,
    /// The installed handle, `+0x0A`, cleared when a weapon is sold.
    pub installed: Option<i32>,
    /// The needs-repair indicator for weapons and equipment; ammunition
    /// never tests it.
    pub damaged: bool,
}

/// The offered half: contract-scoped, rebuilt by every definition, and
/// discarded with it. A record the player took has already moved out.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Offered {
    pub mechs: Vec<Mech>,
    pub crew: Vec<Person>,
    pub support: Vec<Support>,
    pub items: Vec<Item>,
}

/// One contract offer: a successor definition as it stands, with the
/// faction its header names. Random offers retain a complete generated mission
/// so the board, departure and a reloaded flight use the same resources.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub generated: Option<crate::random_contract::Generated>,
    pub generation_error: Option<String>,
    pub definition: String,
    pub faction: String,
    pub random: bool,
    pub launchable: bool,
}

/// The current contract: everything a campaign definition writes, plus
/// where the career stands within it.
#[derive(Debug, Clone, PartialEq)]
pub struct Contract {
    pub generated: Option<crate::random_contract::Generated>,
    /// The definition's archive resource name.
    pub definition: String,
    /// Declared by every definition. It prices the market and seeds the
    /// generator and never advances; the career's date is
    /// [`Career::calendar`].
    pub campaign_year: i32,
    /// Career `+0x0126`, populated from the header chunk with no recovered
    /// consumer; carried as it is.
    pub header_scalar: i32,
    pub award_a: i32,
    pub award_b: i32,
    /// The award per successful objective of kinds 1, 2 and 4; the third is
    /// also the per-confirmed-kill rate.
    pub objective_rates: [i32; 3],
    pub expense_period_multiplier: i32,
    /// Observed 0 through 4; chooses which definition loads after a debrief.
    pub campaign_type_selector: i32,
    /// The scene resource the contract's mission launches.
    pub scenario: String,
    pub presentation_names: [String; 6],
    /// At most ten each, of resource names.
    pub success_successors: Vec<String>,
    pub failure_successors: Vec<String>,
    pub news_text: String,
    pub body_text: String,
    pub offered: Offered,
    /// The offers generated for this contract, as values rather than seeds.
    pub offers: Vec<Offer>,
    pub chosen_offer: Option<usize>,
    /// The original's `+0x239D`: between contracts, with the board open.
    /// Set at career start and by the selector cases that end a contract.
    pub board_open: bool,
    /// A mission has been launched and its result not yet settled. A save
    /// is never taken in this state.
    pub mission_pending: bool,
    /// The flag at `+0x239C` that selects the successor list.
    pub last_mission_success: bool,
}

/// One lance slot of a launch: a Mech and the person crewing it, with the
/// attribute block as the deploy chain leaves it.
#[derive(Debug, Clone, PartialEq)]
pub struct LanceSlot {
    pub mech: Mech,
    pub person: Option<Identity>,
    /// **The pilot's name**, for the target readout's own pilot line.
    ///
    /// The identity above resolves against the career and the simulation has
    /// no career, so the name has to cross the seam with the launch rather
    /// than be looked up on the far side. An authored actor gets the same
    /// string from its spawn record's `+0x4C`; see
    /// `mercs_assets::mission_runtime::AssemblyReport::actor_pilots`.
    pub person_name: String,
    pub attributes: [i16; ATTRIBUTE_SLOTS],
    /// **What the Mech wears when it is drawn remade** (ADR 0043): its
    /// scheme's name and its number, the defaults filled in, and its
    /// windscreen's coating where one was chosen. It crosses with the launch
    /// as the pilot's name does. `None` for a Mech the career does not own.
    pub livery: Option<(String, u8, Option<String>)>,
}

/// What crosses to the simulation for one mission. Rebuilt from the career
/// and the contract at launch; never persisted. Its construction, the deploy
/// chain and the star index are milestone 3's.
#[derive(Debug, Clone, PartialEq)]
pub struct Launch {
    pub generated: Option<crate::random_contract::Generated>,
    pub crest: Option<crate::crest::CompanyCrest>,
    pub scene: String,
    pub player: LanceSlot,
    /// Up to three lance mates.
    pub lance: Vec<LanceSlot>,
    /// **The hired aerotech pilot and the fighter he flies** (`RULE` 149,
    /// ADR 0321), where he comes. Never one of [`Self::lance`]: he stands at
    /// formation slot 4 whatever the lance's size, and a mate's record is
    /// looked up as `lance[slot - 1]`.
    pub aerotech: Option<LanceSlot>,
    /// Which star the result block will describe.
    pub star_index: i32,
    pub ruleset: Ruleset,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_career_starts_with_the_initialisers_rates_and_limit() {
        let career = Career::new(Mode::MercenaryCommander, "slot", "unit", "pilot", 250_000);
        assert_eq!(career.expense_rates, ExpenseRates::NEW_CAREER);
        assert_eq!(career.expense_rates.per_mech_a, 10_000);
        assert_eq!(career.expense_rates.per_mech_b, 2_000);
        assert_eq!(career.expense_rates.flat_a, 1_000);
        assert_eq!(career.expense_rates.flat_b, 500);
        assert_eq!(career.expense_rates.flat_c, 720);
        assert_eq!(career.roster_size_limit, 3);
        assert!(career.named_scenario_completion.iter().all(|done| !done));
        assert!(!career.free_play_unlocked && !career.terminated);
    }

    /// Mode 0 sets the balance to zero; mode 1 to the first definition's
    /// `contract_award_a`.
    #[test]
    fn the_starting_balance_follows_the_mode() {
        assert_eq!(
            Career::new(Mode::Mercenary, "s", "u", "p", 250_000).balance,
            0
        );
        assert_eq!(
            Career::new(Mode::MercenaryCommander, "s", "u", "p", 250_000).balance,
            250_000
        );
    }

    /// The player's record: every slot `-1`, no salary, the marker set, and
    /// the first identity the counter issues.
    #[test]
    fn the_players_own_record_is_created_with_the_career() {
        let career = Career::new(Mode::MercenaryCommander, "s", "u", "Natasha", 0);
        let player = career.player().expect("the player's record");
        assert_eq!(player.name, "Natasha");
        assert_eq!(player.attributes, [-1; 8]);
        assert_eq!(player.salary, 0);
        assert!(player.is_player);
        assert_eq!(player.identity, Some(0));
        assert_eq!(player.assigned_mech, None);
        assert_eq!(career.identifier_counter, 1);
    }

    /// One counter, post-incremented, never reused.
    #[test]
    fn identities_are_issued_in_order_and_never_reused() {
        let mut career = Career::new(Mode::Mercenary, "s", "u", "p", 0);
        assert_eq!(career.allocate_identity(), 1);
        assert_eq!(career.allocate_identity(), 2);
        career.crew.clear();
        assert_eq!(career.allocate_identity(), 3);
    }

    #[test]
    fn the_modes_and_classes_round_trip_their_codes() {
        for mode in [Mode::Mercenary, Mode::MercenaryCommander] {
            assert_eq!(Mode::from_shell_mode(mode.shell_mode()), Some(mode));
        }
        assert_eq!(Mode::from_shell_mode(2), None);
        for class in [
            ItemClass::Weapon,
            ItemClass::Ammunition,
            ItemClass::Equipment,
        ] {
            assert_eq!(ItemClass::from_code(class.code()), Some(class));
        }
        assert_eq!(ItemClass::from_code(3), None);
    }

    #[test]
    fn the_capacities_are_the_specifications() {
        assert_eq!(HANGAR_CAPACITY, 12);
        assert_eq!(CREW_CAPACITY, 8);
        assert_eq!(SUPPORT_CAPACITY, 1);
        // The original's is 200.
        assert_eq!(DROPSHIP_CAPACITY_SLOTS, 4_000);
        assert_eq!(NAMED_SCENARIOS, 23);
    }
}
