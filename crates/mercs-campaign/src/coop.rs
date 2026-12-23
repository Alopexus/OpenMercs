//! **The co-operative campaign's roster** (ADR 0222 §3 and §5): the players
//! who join a commander's career, each a crew record of that career bound to
//! the player's identity key, with the refit allowance the commander sets.
//!
//! Every function here is a pure rule over a [`Career`]; the lobby and the
//! network are `mercs-coop`'s. Nothing in single player calls them, and a
//! career with no joiner writes no `COOP` chunk, so a single-player save is
//! byte for byte what it was.

use crate::{
    career::{ATTRIBUTE_SLOTS, CREW_CAPACITY, Career, Identity, Mech, Mode, Person},
    lab, personnel, settlement,
};
use mercs_formats::mek::MekConfig;

/// A player's identity key (ADR 0112: a name and a keypair the client makes
/// on its first run), the public half.
pub type PlayerKey = [u8; 32];

/// The longest display name a joiner's crew record takes, in bytes of UTF-8:
/// the network's own limit (`mercs_net::msg::MAX_NAME_BYTES`).
pub const NAME_LIMIT: usize = 32;

/// What a player may spend on refits of their own Mech in one contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Allowance {
    /// At most this many C-bills; zero (the default for a new joiner) lets
    /// them refit nothing until the commander says otherwise.
    Limit(i32),
    /// Whatever the company's balance pays for.
    Unlimited,
}

impl Default for Allowance {
    fn default() -> Self {
        Self::Limit(0)
    }
}

/// One player in the commander's career.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joiner {
    pub key: PlayerKey,
    /// Their crew record's identity; the record holds their name and the
    /// Mech they are assigned (`Person::assigned_mech`).
    pub crew: Identity,
    pub allowance: Allowance,
    /// Spent of the allowance in the current contract.
    pub spent: i32,
    /// Co-op missions flown and kills made, over the career.
    pub missions: u32,
    pub kills: u32,
}

impl Joiner {
    /// What the allowance has left this contract; `None` when unlimited.
    #[must_use]
    pub fn allowance_left(&self) -> Option<i32> {
        match self.allowance {
            Allowance::Limit(limit) => Some(limit.saturating_sub(self.spent).max(0)),
            Allowance::Unlimited => None,
        }
    }
}

/// The joiners of a career, in the order they were admitted.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoopRoster {
    pub joiners: Vec<Joiner>,
}

impl CoopRoster {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.joiners.is_empty()
    }

    #[must_use]
    pub fn by_key(&self, key: &PlayerKey) -> Option<&Joiner> {
        self.joiners.iter().find(|j| &j.key == key)
    }

    #[must_use]
    pub fn by_crew(&self, crew: Identity) -> Option<&Joiner> {
        self.joiners.iter().find(|j| j.crew == crew)
    }

    fn by_key_mut(&mut self, key: &PlayerKey) -> Option<&mut Joiner> {
        self.joiners.iter_mut().find(|j| &j.key == key)
    }
}

/// Why a co-op rule refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoopRefusal {
    /// This key already has a crew record, the identity given.
    AlreadyAdmitted(Identity),
    /// The crew holds its eight.
    CrewFull,
    /// The name is empty once trimmed.
    NoName,
    /// No joiner has this key (or their crew record is gone).
    NotAdmitted,
    /// No Mech with this identity in the bay.
    NoSuchMech,
    /// The commander's own Mech is not given to a player.
    CommandersMech,
    /// The Mech is already the player's.
    AlreadyTheirs,
}

/// A display name as a crew record takes it: trimmed, and cut at a character
/// boundary to [`NAME_LIMIT`] bytes.
#[must_use]
pub fn crew_name(name: &str) -> String {
    let name = name.trim();
    let mut end = name.len().min(NAME_LIMIT);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name[..end].to_owned()
}

/// **Admit a new player** (ADR 0222 §3): a crew record under their name, with
/// no fee and no salary, its attributes the default table's at deploy (every
/// slot negative), bound to their key. Refused when the key is already
/// admitted (its record's identity given, for a rejoin), the crew is full, or
/// the name is empty.
pub fn admit(career: &mut Career, key: PlayerKey, name: &str) -> Result<Identity, CoopRefusal> {
    if let Some(crew) = crew_of(career, &key) {
        return Err(CoopRefusal::AlreadyAdmitted(crew));
    }
    // A joiner whose record has gone (lost, released) is forgotten first.
    tidy(career);
    if career.crew.len() >= CREW_CAPACITY {
        return Err(CoopRefusal::CrewFull);
    }
    let name = crew_name(name);
    if name.is_empty() {
        return Err(CoopRefusal::NoName);
    }
    let identity = career.allocate_identity();
    career.crew.push(Person {
        resource: None,
        name,
        identity: Some(identity),
        assigned_mech: None,
        attributes: [-1; ATTRIBUTE_SLOTS],
        salary: 0,
        text_a: String::new(),
        text_b: String::new(),
        biography: String::new(),
        is_player: false,
    });
    career.coop.joiners.push(Joiner {
        key,
        crew: identity,
        allowance: Allowance::default(),
        spent: 0,
        missions: 0,
        kills: 0,
    });
    Ok(identity)
}

/// A joiner's crew record's identity, if they are admitted and the record is
/// still in the career: how a returning player is known (a rejoin).
#[must_use]
pub fn crew_of(career: &Career, key: &PlayerKey) -> Option<Identity> {
    let crew = career.coop.by_key(key)?.crew;
    career
        .crew
        .iter()
        .any(|p| p.identity == Some(crew) && !p.is_player)
        .then_some(crew)
}

/// The Mech a joiner is assigned, by its identity.
#[must_use]
pub fn mech_of(career: &Career, key: &PlayerKey) -> Option<Identity> {
    let crew = crew_of(career, key)?;
    career
        .crew
        .iter()
        .find(|p| p.identity == Some(crew))
        .and_then(|p| p.assigned_mech)
}

/// Forget the joiners whose crew record is no longer in the career.
pub fn tidy(career: &mut Career) {
    let crew: Vec<Identity> = career
        .crew
        .iter()
        .filter(|p| !p.is_player)
        .filter_map(|p| p.identity)
        .collect();
    career.coop.joiners.retain(|j| crew.contains(&j.crew));
}

/// Whether `mech` is in the bay and is not the commander's own.
fn mech_for_a_player(career: &Career, mech: Identity) -> Result<(), CoopRefusal> {
    let Some(found) = career.hangar.iter().find(|m| m.identity == Some(mech)) else {
        return Err(CoopRefusal::NoSuchMech);
    };
    let commanders = career.player().and_then(|p| p.identity);
    if found.assigned_crew.is_some() && found.assigned_crew == commanders {
        return Err(CoopRefusal::CommandersMech);
    }
    Ok(())
}

/// **The commander assigns a player a Mech** from the bay (ADR 0222 §5),
/// through the career's own seating ([`personnel::assign`]): whoever crewed
/// it before is unseated, and the player's previous Mech goes back to the bay
/// unassigned.
pub fn assign(career: &mut Career, key: &PlayerKey, mech: Identity) -> Result<(), CoopRefusal> {
    let crew = crew_of(career, key).ok_or(CoopRefusal::NotAdmitted)?;
    mech_for_a_player(career, mech)?;
    personnel::assign(career, crew, mech).map_err(|refusal| match refusal {
        personnel::AssignRefusal::NoSuchPerson => CoopRefusal::NotAdmitted,
        personnel::AssignRefusal::NoSuchMech => CoopRefusal::NoSuchMech,
    })
}

/// The commander takes a player's Mech back to the bay.
pub fn unassign(career: &mut Career, key: &PlayerKey) -> Result<(), CoopRefusal> {
    let crew = crew_of(career, key).ok_or(CoopRefusal::NotAdmitted)?;
    personnel::unassign(career, crew);
    Ok(())
}

/// **The hovercraft lent to a player the commander gave no Mech** (ADR
/// 0332): the Savannah Master the archive's scenes fly, by its configuration.
pub const LOAN: &str = "sva00std";
/// What every page and readout calls it: the configuration calls itself an
/// UrbanMech.
pub const LOAN_NAME: &str = "Savannah Master";

/// **The loan as a lance place carries it**, `config` the archive's own. It
/// has no identity, so no bay, save, price or settlement can hold it.
#[must_use]
pub fn loan(mut config: MekConfig) -> Mech {
    LOAN_NAME.clone_into(&mut config.display_name);
    Mech {
        repair_levels: None,
        repair_config: None,
        group_fire: Default::default(),
        weapon_sets: Default::default(),
        damaged_parts: Default::default(),
        identity: None,
        chassis_key: LOAN[..3].to_owned(),
        designation: LOAN.to_owned(),
        era_year: 3050,
        technology_base: 1,
        assigned_crew: None,
        pending_change: false,
        lab_committed: false,
        config,
    }
}

/// Whether a launched Mech is the loan and no Mech of the company's.
#[must_use]
pub fn is_loan(mech: &Mech) -> bool {
    mech.identity.is_none() && mech.designation == LOAN
}

/// Whether a Mech stands free in the bay for the commander to assign:
/// crewed by nobody and not a wreck.
#[must_use]
pub fn a_mech_stands_free(career: &Career) -> bool {
    career
        .hangar
        .iter()
        .filter(|m| m.identity.is_some() && m.assigned_crew.is_none())
        .any(|m| !settlement::mech_destroyed(&m.config))
}

/// **The `connected` players who have no Mech**, in the roster's order: each
/// flies the loan, whether or not one stands free in the bay, so that nobody
/// is left behind by an oversight.
#[must_use]
pub fn owed_a_loan(career: &Career, connected: &[PlayerKey]) -> Vec<PlayerKey> {
    career
        .coop
        .joiners
        .iter()
        .map(|j| j.key)
        .filter(|key| connected.contains(key))
        .filter(|key| crew_of(career, key).is_some() && mech_of(career, key).is_none())
        .collect()
}

/// Whether a player may ask the commander for `mech` (the request itself is
/// the lobby's, kept until he answers it).
pub fn may_ask(career: &Career, key: &PlayerKey, mech: Identity) -> Result<(), CoopRefusal> {
    crew_of(career, key).ok_or(CoopRefusal::NotAdmitted)?;
    mech_for_a_player(career, mech)?;
    if mech_of(career, key) == Some(mech) {
        return Err(CoopRefusal::AlreadyTheirs);
    }
    Ok(())
}

/// The commander sets a player's refit allowance; a negative limit is zero.
pub fn set_allowance(
    career: &mut Career,
    key: &PlayerKey,
    allowance: Allowance,
) -> Result<(), CoopRefusal> {
    crew_of(career, key).ok_or(CoopRefusal::NotAdmitted)?;
    let joiner = career
        .coop
        .by_key_mut(key)
        .ok_or(CoopRefusal::NotAdmitted)?;
    joiner.allowance = match allowance {
        Allowance::Limit(limit) => Allowance::Limit(limit.max(0)),
        Allowance::Unlimited => Allowance::Unlimited,
    };
    Ok(())
}

/// A contract accepted: every allowance starts afresh.
pub fn start_contract(career: &mut Career) {
    for joiner in &mut career.coop.joiners {
        joiner.spent = 0;
    }
}

/// A refit's cost charged to a player's allowance (the company's balance is
/// the Mechlab's own commit's to debit).
pub fn charge(career: &mut Career, key: &PlayerKey, cost: i32) -> Result<(), CoopRefusal> {
    let joiner = career
        .coop
        .by_key_mut(key)
        .ok_or(CoopRefusal::NotAdmitted)?;
    joiner.spent = joiner.spent.saturating_add(cost.max(0));
    Ok(())
}

/// A co-op mission flown by a player, with their kills in it.
pub fn record_mission(career: &mut Career, key: &PlayerKey, kills: u32) -> Result<(), CoopRefusal> {
    let joiner = career
        .coop
        .by_key_mut(key)
        .ok_or(CoopRefusal::NotAdmitted)?;
    joiner.missions = joiner.missions.saturating_add(1);
    joiner.kills = joiner.kills.saturating_add(kills);
    Ok(())
}

/// **The commander lets a player go**: their Mech back to the bay, their crew
/// record and their place in the roster gone. Unlike
/// [`personnel::release_crew`], the record does not go to the hiring half: a
/// player is not for hire. Returns whether there was such a player.
pub fn dismiss(career: &mut Career, key: &PlayerKey) -> bool {
    let Some(joiner) = career.coop.by_key(key).cloned() else {
        return false;
    };
    personnel::unassign(career, joiner.crew);
    career
        .crew
        .retain(|p| p.is_player || p.identity != Some(joiner.crew));
    career.coop.joiners.retain(|j| &j.key != key);
    true
}

/// What becomes of a player's Mech after a co-op mission (ADR 0222 §9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    /// It comes home in the state the mission left it, destroyed or not.
    Home,
    /// Its centre torso, the engine's place, was zeroed: the Mech is lost
    /// (its wreck may still be salvage on a success, as single player's).
    Lost,
}

/// Whether section `index` is zeroed as the recovered destroyed predicate
/// (`settlement::mech_destroyed`, `0x1004A391`) reads one: internal, armour
/// and rear armour all exactly zero.
#[must_use]
pub fn section_zeroed(config: &MekConfig, index: usize) -> bool {
    config
        .pieces
        .get(index)
        .is_some_and(|p| p.internal == 0 && p.armor == 0 && p.rear_armor == 0)
}

/// The centre torso's section index.
pub const CENTRE_TORSO: usize = 2;

/// **The engine rule** (the owner's answer, 2026-11-29): a player's Mech is
/// lost when its centre torso is zeroed; a Mech whose head alone is zeroed,
/// or any other, comes home.
#[must_use]
pub fn fate(config: &MekConfig) -> Fate {
    if section_zeroed(config, CENTRE_TORSO) {
        Fate::Lost
    } else {
        Fate::Home
    }
}

/// **One Mechlab edit**, as a player's Mechlab made it on their own machine
/// and the host replays it (ADR 0222 §5): each is one of
/// [`lab::WorkingCopy`]'s public edits, so a refit the host accepts is one
/// the Mechlab itself makes, item for item out of the company's inventory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabEdit {
    ArmourAllowance {
        delta: i32,
    },
    Armour {
        section: usize,
        side: lab::ArmourSide,
        delta: i32,
    },
    Movement {
        movement: i32,
    },
    Remove {
        section: usize,
        slot: usize,
    },
    Place {
        inventory_index: usize,
        section: usize,
    },
    AssignRefit {
        section: usize,
    },
    AlternateEngine {
        alternate: bool,
    },
    /// A fitted weapon put in a weapon group (item 23): its place in the
    /// configuration's weapons, and the group from zero.
    WeaponGroup {
        weapon: usize,
        group: usize,
    },
    /// A weapon group's fire mode (item 23).
    GroupFire {
        group: usize,
        group_fire: bool,
    },
    /// The heat sinks' kind set by a design's lab (ADR 0285): double, or
    /// single. A career's lab refuses it: there a kit changes the kind.
    HeatSinks {
        double: bool,
    },
    /// A fitted weapon's groups, several or none (item 29, `RULE` 142):
    /// its place in the configuration's weapons, and its set, a bit a group.
    WeaponGroups {
        weapon: usize,
        set: u8,
    },
    /// The armour set by a design's lab (ADR 0286): ferro-fibrous, or
    /// standard. In a career's lab the kit changes it, and standard is its
    /// row's RETURN KIT (ADR 0295).
    FerroFibrous {
        on: bool,
    },
    /// The internal structure set by a design's lab (ADR 0286): endo
    /// steel, or standard; in a career's, standard returns the kit.
    EndoSteel {
        on: bool,
    },
}

impl LabEdit {
    /// Whether the edit sets a weapon's groups or a group's fire mode: free
    /// and weightless, and open where a refit is shut.
    #[must_use]
    pub fn sets_groups(&self) -> bool {
        matches!(
            self,
            Self::WeaponGroup { .. } | Self::WeaponGroups { .. } | Self::GroupFire { .. }
        )
    }

    /// The edit made on a working copy, as the Mechlab makes it: the host's
    /// replay and the player's own lab (which records what it applies) call
    /// the same.
    pub fn apply(self, working: &mut lab::WorkingCopy) -> Result<(), lab::EditRefusal> {
        match self {
            Self::ArmourAllowance { delta } => working.adjust_armour_allowance(delta),
            Self::Armour {
                section,
                side,
                delta,
            } => working.adjust_armour(section, side, delta),
            Self::Movement { movement } => working.set_movement(movement),
            Self::Remove { section, slot } => working.remove_critical(section, slot),
            Self::Place {
                inventory_index,
                section,
            } => working.place_critical(inventory_index, section),
            Self::AssignRefit { section } => working.assign_refit(section),
            Self::AlternateEngine { alternate } => working.set_alternate_engine(alternate),
            Self::WeaponGroup { weapon, group } => working.set_weapon_group(weapon, group),
            Self::GroupFire { group, group_fire } => working.set_group_fire(group, group_fire),
            Self::WeaponGroups { weapon, set } => working.set_weapon_groups(weapon, set),
            Self::HeatSinks { double } => working.set_heat_sink_kind(double),
            Self::FerroFibrous { on } => working.set_ferro_fibrous(on),
            Self::EndoSteel { on } => working.set_endo_steel(on),
        }
    }
}

/// Why the host refused a player's refit; nothing was written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefitRefusal {
    NotAdmitted,
    /// The player has no Mech assigned.
    NoMech,
    /// Edit `index` was refused by the Mechlab.
    Edit {
        index: usize,
        refusal: lab::EditRefusal,
    },
    /// A distributed refit was begun and not finished.
    IncompleteRefit,
    /// The edits change nothing.
    NoChange,
    OverTonnage,
    /// More than the player's allowance has left this contract.
    OverAllowance {
        cost: i32,
        left: i32,
    },
    /// More than the company's balance.
    Unaffordable {
        cost: i32,
        balance: i32,
    },
}

/// **The host judges a player's refit** (ADR 0222 §5): the edits replayed in
/// order on a working copy of the player's Mech against the company's
/// inventory, then the Mechlab's own gate and commit (tonnage, the balance)
/// with the player's allowance checked before it; on success the company
/// pays, the inventory is the working copy's, and the cost is charged to the
/// allowance. Returns the cost.
pub fn judge_refit(
    career: &mut Career,
    key: &PlayerKey,
    edits: &[LabEdit],
) -> Result<i32, RefitRefusal> {
    crew_of(career, key).ok_or(RefitRefusal::NotAdmitted)?;
    let mech = mech_of(career, key).ok_or(RefitRefusal::NoMech)?;
    let index = career
        .hangar
        .iter()
        .position(|m| m.identity == Some(mech))
        .ok_or(RefitRefusal::NoMech)?;
    let mode = career.mode;
    let mut working = lab::WorkingCopy::new(&career.hangar[index], &career.inventory, mode);
    // A refit recorded before ADR 0295 is done again as it was made: a
    // reserved slot taken out by hand clears its kind (a lab since refuses
    // that edit, so no later refit holds one), and a kit is assigned by
    // hand where the refit holds the assignments (no later refit does).
    working.set_kind_cleared_by_hand(true);
    working.set_refits_assigned_by_hand(
        edits
            .iter()
            .any(|edit| matches!(edit, LabEdit::AssignRefit { .. })),
    );
    for (at, edit) in edits.iter().enumerate() {
        edit.apply(&mut working)
            .map_err(|refusal| RefitRefusal::Edit { index: at, refusal })?;
    }
    if working.distribution.is_some() {
        return Err(RefitRefusal::IncompleteRefit);
    }
    if !working.mech.pending_change {
        return Err(RefitRefusal::NoChange);
    }
    if mode == Mode::MercenaryCommander {
        let cost = lab::customisation_cost(&working.mech.config, &career.hangar[index].config);
        let left = career
            .coop
            .by_key(key)
            .and_then(Joiner::allowance_left)
            .unwrap_or(i32::MAX);
        if cost > left {
            return Err(RefitRefusal::OverAllowance { cost, left });
        }
    }
    let balance = career.balance;
    let mut paid = balance;
    match lab::commit(&mut career.hangar[index], &working.mech, &mut paid, mode) {
        lab::Accept::Committed { cost } => {
            career.balance = paid;
            career.inventory = working.inventory;
            charge(career, key, cost).map_err(|_| RefitRefusal::NotAdmitted)?;
            Ok(cost)
        }
        lab::Accept::NothingPending => Err(RefitRefusal::NoChange),
        lab::Accept::OverTonnage => Err(RefitRefusal::OverTonnage),
        lab::Accept::Unaffordable { cost } => Err(RefitRefusal::Unaffordable { cost, balance }),
    }
}

/// **The host judges a player's weapon groups where a refit is shut**
/// (between the missions of a contract): the edits, each one of groups
/// ([`LabEdit::sets_groups`], the caller's gate), replayed on his Mech and
/// the groups alone kept ([`lab::commit_groups`]). Nothing is charged to the company or to his
/// allowance.
pub fn judge_groups(
    career: &mut Career,
    key: &PlayerKey,
    edits: &[LabEdit],
) -> Result<(), RefitRefusal> {
    crew_of(career, key).ok_or(RefitRefusal::NotAdmitted)?;
    let mech = mech_of(career, key).ok_or(RefitRefusal::NoMech)?;
    let owned = career
        .hangar
        .iter_mut()
        .find(|m| m.identity == Some(mech))
        .ok_or(RefitRefusal::NoMech)?;
    let mut working = lab::WorkingCopy::new(owned, &[], career.mode);
    for (at, edit) in edits.iter().enumerate() {
        edit.apply(&mut working)
            .map_err(|refusal| RefitRefusal::Edit { index: at, refusal })?;
    }
    match lab::commit_groups(owned, &working.mech) {
        lab::Accept::NothingPending => Err(RefitRefusal::NoChange),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{Mech, Mode};
    use mercs_formats::mek::{MekConfig, MekPiece};

    fn key(n: u8) -> PlayerKey {
        [n; 32]
    }

    /// Eight sections with armour and structure, no weapons.
    pub(crate) fn config() -> MekConfig {
        let pieces = (0..8u16)
            .map(|index| MekPiece {
                armor: 20,
                rear_armor: if (1..=3).contains(&index) { 6 } else { -1 },
                internal: 10,
                critical_slots: [0; 12],
                critical_slot_count: if index == 0 || index >= 6 { 6 } else { 12 },
                location_metadata: index,
            })
            .collect();
        MekConfig {
            tonnage: 35,
            movement: 7,
            jump: 5,
            base_cooling: 10,
            weapon_count: 0,
            ammunition_count: 0,
            pieces,
            weapons: Vec::new(),
            ammunition: Vec::new(),
            display_name: "jr7-d".into(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        }
    }

    fn mech(identity: Identity) -> Mech {
        Mech {
            identity: Some(identity),
            chassis_key: "jenner".into(),
            designation: "JR7-D".into(),
            era_year: 3050,
            technology_base: 0,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: config(),
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
        }
    }

    /// A career with the commander in Mech 100 and two spare Mechs, 101, 102.
    fn career() -> Career {
        let mut career = Career::new(Mode::MercenaryCommander, "slot", "Unit", "Commander", 1000);
        let commander = career.player().and_then(|p| p.identity).unwrap();
        for identity in [100, 101, 102] {
            career.hangar.push(mech(identity));
        }
        personnel::assign(&mut career, commander, 100).unwrap();
        career
    }

    /// **Who is owed the loan** (ADR 0332): each connected player without a
    /// Mech, whether or not one stands free in the bay, so that nobody is
    /// left behind by an oversight; and the loan is no Mech of the career's.
    #[test]
    fn a_player_without_a_mech_is_owed_a_loan() {
        let mut career = career();
        for n in 1..=3 {
            admit(&mut career, key(n), "Pilot").unwrap();
        }
        let all = [key(3), key(2), key(1)];
        // Two Mechs stand free, and nobody has been given either.
        assert!(a_mech_stands_free(&career));
        assert_eq!(owed_a_loan(&career, &all), [key(1), key(2), key(3)]);
        // Each one given ends its player's loan, and no other's.
        assign(&mut career, &key(3), 101).unwrap();
        assert_eq!(owed_a_loan(&career, &all), [key(1), key(2)]);
        assign(&mut career, &key(1), 102).unwrap();
        assert_eq!(owed_a_loan(&career, &all), [key(2)]);
        assert!(!a_mech_stands_free(&career));
        // One who is away flies nothing.
        assert!(owed_a_loan(&career, &[key(1), key(3)]).is_empty());
        // Taken back, his Mech is free to assign, unless it is a wreck.
        unassign(&mut career, &key(1)).unwrap();
        assert_eq!(owed_a_loan(&career, &all), [key(1), key(2)]);
        assert!(a_mech_stands_free(&career));
        for piece in &mut career.hangar[2].config.pieces {
            (piece.armor, piece.rear_armor, piece.internal) = (0, 0, 0);
        }
        assert!(!a_mech_stands_free(&career));
        let lent = loan(config());
        assert!(is_loan(&lent) && !is_loan(&career.hangar[0]));
        assert_eq!(lent.config.display_name, LOAN_NAME);
        assert_eq!(career.mech_name(&lent), LOAN_NAME);
    }

    #[test]
    fn a_joiner_is_admitted_as_a_crew_record_with_no_salary() {
        let mut career = career();
        let crew = admit(&mut career, key(1), "  Natasha  ").unwrap();
        let person = career
            .crew
            .iter()
            .find(|p| p.identity == Some(crew))
            .unwrap();
        assert_eq!(person.name, "Natasha");
        assert_eq!(person.salary, 0);
        assert!(!person.is_player);
        assert!(person.resource.is_none());
        assert!(person.attributes.iter().all(|&a| a < 0));
        assert_eq!(crew_of(&career, &key(1)), Some(crew));
        let joiner = career.coop.by_key(&key(1)).unwrap();
        assert_eq!(joiner.allowance, Allowance::Limit(0));
        assert_eq!(joiner.allowance_left(), Some(0));
    }

    #[test]
    fn a_known_key_is_not_admitted_twice() {
        let mut career = career();
        let crew = admit(&mut career, key(1), "Natasha").unwrap();
        assert_eq!(
            admit(&mut career, key(1), "Natasha again"),
            Err(CoopRefusal::AlreadyAdmitted(crew))
        );
        assert_eq!(career.coop.joiners.len(), 1);
    }

    #[test]
    fn a_full_crew_and_an_empty_name_are_refused() {
        let mut career = career();
        assert_eq!(admit(&mut career, key(9), "   "), Err(CoopRefusal::NoName));
        for n in 1..CREW_CAPACITY as u8 {
            admit(&mut career, key(n), &format!("P{n}")).unwrap();
        }
        assert_eq!(career.crew.len(), CREW_CAPACITY);
        assert_eq!(
            admit(&mut career, key(99), "One more"),
            Err(CoopRefusal::CrewFull)
        );
    }

    #[test]
    fn a_long_name_is_cut_at_a_character_boundary() {
        let name = "é".repeat(40);
        let cut = crew_name(&name);
        assert!(cut.len() <= NAME_LIMIT);
        assert_eq!(cut, "é".repeat(16));
    }

    #[test]
    fn the_commander_assigns_and_takes_back_a_mech() {
        let mut career = career();
        let crew = admit(&mut career, key(1), "Natasha").unwrap();
        assign(&mut career, &key(1), 101).unwrap();
        assert_eq!(mech_of(&career, &key(1)), Some(101));
        let m = career
            .hangar
            .iter()
            .find(|m| m.identity == Some(101))
            .unwrap();
        assert_eq!(m.assigned_crew, Some(crew));
        // Another Mech: the first goes back to the bay.
        assign(&mut career, &key(1), 102).unwrap();
        assert_eq!(mech_of(&career, &key(1)), Some(102));
        let m = career
            .hangar
            .iter()
            .find(|m| m.identity == Some(101))
            .unwrap();
        assert_eq!(m.assigned_crew, None);
        unassign(&mut career, &key(1)).unwrap();
        assert_eq!(mech_of(&career, &key(1)), None);
    }

    #[test]
    fn the_commanders_mech_and_unknown_mechs_are_not_given() {
        let mut career = career();
        admit(&mut career, key(1), "Natasha").unwrap();
        assert_eq!(
            assign(&mut career, &key(1), 100),
            Err(CoopRefusal::CommandersMech)
        );
        assert_eq!(
            assign(&mut career, &key(1), 777),
            Err(CoopRefusal::NoSuchMech)
        );
        assert_eq!(
            assign(&mut career, &key(2), 101),
            Err(CoopRefusal::NotAdmitted)
        );
        // The commander still has his.
        let commander = career.player().unwrap();
        assert_eq!(commander.assigned_mech, Some(100));
    }

    #[test]
    fn a_player_may_ask_for_another_mech_but_not_their_own() {
        let mut career = career();
        admit(&mut career, key(1), "Natasha").unwrap();
        assign(&mut career, &key(1), 101).unwrap();
        assert_eq!(may_ask(&career, &key(1), 102), Ok(()));
        assert_eq!(
            may_ask(&career, &key(1), 101),
            Err(CoopRefusal::AlreadyTheirs)
        );
        assert_eq!(
            may_ask(&career, &key(1), 100),
            Err(CoopRefusal::CommandersMech)
        );
    }

    #[test]
    fn an_allowance_is_spent_and_starts_afresh_with_a_contract() {
        let mut career = career();
        admit(&mut career, key(1), "Natasha").unwrap();
        set_allowance(&mut career, &key(1), Allowance::Limit(50_000)).unwrap();
        charge(&mut career, &key(1), 20_000).unwrap();
        assert_eq!(
            career.coop.by_key(&key(1)).unwrap().allowance_left(),
            Some(30_000)
        );
        charge(&mut career, &key(1), 40_000).unwrap();
        assert_eq!(
            career.coop.by_key(&key(1)).unwrap().allowance_left(),
            Some(0)
        );
        start_contract(&mut career);
        assert_eq!(
            career.coop.by_key(&key(1)).unwrap().allowance_left(),
            Some(50_000)
        );
        set_allowance(&mut career, &key(1), Allowance::Limit(-5)).unwrap();
        assert_eq!(
            career.coop.by_key(&key(1)).unwrap().allowance,
            Allowance::Limit(0)
        );
        set_allowance(&mut career, &key(1), Allowance::Unlimited).unwrap();
        assert_eq!(career.coop.by_key(&key(1)).unwrap().allowance_left(), None);
    }

    #[test]
    fn missions_and_kills_add_up() {
        let mut career = career();
        admit(&mut career, key(1), "Natasha").unwrap();
        record_mission(&mut career, &key(1), 2).unwrap();
        record_mission(&mut career, &key(1), 3).unwrap();
        let joiner = career.coop.by_key(&key(1)).unwrap();
        assert_eq!((joiner.missions, joiner.kills), (2, 5));
    }

    #[test]
    fn a_dismissed_player_leaves_no_record_and_is_not_for_hire() {
        let mut career = career();
        let crew = admit(&mut career, key(1), "Natasha").unwrap();
        assign(&mut career, &key(1), 101).unwrap();
        assert!(dismiss(&mut career, &key(1)));
        assert!(career.coop.is_empty());
        assert!(!career.crew.iter().any(|p| p.identity == Some(crew)));
        let m = career
            .hangar
            .iter()
            .find(|m| m.identity == Some(101))
            .unwrap();
        assert_eq!(m.assigned_crew, None);
        assert!(!dismiss(&mut career, &key(1)));
    }

    #[test]
    fn a_joiner_whose_record_is_gone_is_forgotten_and_may_be_admitted_again() {
        let mut career = career();
        let crew = admit(&mut career, key(1), "Natasha").unwrap();
        career.crew.retain(|p| p.identity != Some(crew));
        assert_eq!(crew_of(&career, &key(1)), None);
        let again = admit(&mut career, key(1), "Natasha").unwrap();
        assert_ne!(again, crew);
        assert_eq!(career.coop.joiners.len(), 1);
    }

    /// A career with Natasha admitted in Mech 101, the company rich.
    fn refitting() -> Career {
        let mut career = career();
        career.balance = 10_000_000;
        admit(&mut career, key(1), "Natasha").unwrap();
        assign(&mut career, &key(1), 101).unwrap();
        career
    }

    const STRIP: [LabEdit; 2] = [
        LabEdit::Armour {
            section: 1,
            side: lab::ArmourSide::Front,
            delta: -1,
        },
        LabEdit::Armour {
            section: 1,
            side: lab::ArmourSide::Front,
            delta: -1,
        },
    ];

    /// What the Mechlab charges for [`STRIP`] on Mech 101.
    fn strip_cost(career: &Career) -> i32 {
        let mech = career
            .hangar
            .iter()
            .find(|m| m.identity == Some(101))
            .unwrap();
        let mut working = lab::WorkingCopy::new(mech, &career.inventory, career.mode);
        for edit in STRIP {
            edit.apply(&mut working).unwrap();
        }
        lab::customisation_cost(&working.mech.config, &mech.config)
    }

    #[test]
    fn a_refit_within_the_allowance_commits_and_the_company_pays() {
        let mut career = refitting();
        set_allowance(&mut career, &key(1), Allowance::Unlimited).unwrap();
        let cost = strip_cost(&career);
        assert!(cost > 0, "taking armour off is charged");
        let balance = career.balance;
        assert_eq!(judge_refit(&mut career, &key(1), &STRIP), Ok(cost));
        assert_eq!(career.balance, balance - cost);
        let mech = career
            .hangar
            .iter()
            .find(|m| m.identity == Some(101))
            .unwrap();
        assert_eq!(mech.config.pieces[1].armor, 18);
        assert!(mech.lab_committed && !mech.pending_change);
        assert_eq!(career.coop.by_key(&key(1)).unwrap().spent, cost);
    }

    #[test]
    fn a_refit_over_the_allowance_or_the_balance_writes_nothing() {
        let mut career = refitting();
        let cost = strip_cost(&career);
        set_allowance(&mut career, &key(1), Allowance::Limit(cost - 1)).unwrap();
        let before = career.clone();
        assert_eq!(
            judge_refit(&mut career, &key(1), &STRIP),
            Err(RefitRefusal::OverAllowance {
                cost,
                left: cost - 1
            })
        );
        assert_eq!(career, before);
        set_allowance(&mut career, &key(1), Allowance::Unlimited).unwrap();
        career.balance = cost - 1;
        let before = career.clone();
        assert!(matches!(
            judge_refit(&mut career, &key(1), &STRIP),
            Err(RefitRefusal::Unaffordable { .. })
        ));
        assert_eq!(career, before);
    }

    #[test]
    fn an_edit_the_mechlab_refuses_and_an_empty_refit_are_refused() {
        let mut career = refitting();
        set_allowance(&mut career, &key(1), Allowance::Unlimited).unwrap();
        let before = career.clone();
        let bad = [
            STRIP[0],
            LabEdit::Remove {
                section: 9,
                slot: 0,
            },
        ];
        assert_eq!(
            judge_refit(&mut career, &key(1), &bad),
            Err(RefitRefusal::Edit {
                index: 1,
                // The Mechlab's own answer for a slot that is not there.
                refusal: lab::EditRefusal::NoSuchItem
            })
        );
        assert_eq!(
            judge_refit(&mut career, &key(1), &[]),
            Err(RefitRefusal::NoChange)
        );
        assert_eq!(career, before);
        assert_eq!(
            judge_refit(&mut career, &key(2), &STRIP),
            Err(RefitRefusal::NotAdmitted)
        );
        unassign(&mut career, &key(1)).unwrap();
        assert_eq!(
            judge_refit(&mut career, &key(1), &STRIP),
            Err(RefitRefusal::NoMech)
        );
    }

    fn kit(catalog_index: i32) -> crate::career::Item {
        crate::career::Item {
            class: crate::career::ItemClass::Equipment,
            catalog_index,
            value: crate::catalog::market_equipment_value(catalog_index).unwrap(),
            installed: None,
            damaged: false,
        }
    }

    /// Each section's count of `code` on Mech 101.
    fn per_section(career: &Career, code: u16) -> Vec<usize> {
        career
            .hangar
            .iter()
            .find(|m| m.identity == Some(101))
            .unwrap()
            .config
            .pieces
            .iter()
            .map(|p| {
                p.active_critical_slots()
                    .iter()
                    .filter(|c| **c == code)
                    .count()
            })
            .collect()
    }

    /// **A crew member's refit recorded before a career's kits reserved
    /// their slots still replays as it was made** (ADR 0295): the kit
    /// fitted and its criticals assigned one at a time, each to the first
    /// empty slot of the section chosen, and later a slot taken out by
    /// hand, which cleared the kind and gave the kit back.
    #[test]
    fn a_crew_refit_recorded_with_slots_assigned_by_hand_replays_as_made() {
        let mut career = refitting();
        set_allowance(&mut career, &key(1), Allowance::Unlimited).unwrap();
        career.inventory.push(kit(8));
        let mut edits = vec![LabEdit::Place {
            inventory_index: 0,
            section: 0,
        }];
        edits.extend([1, 1, 1, 1, 4, 4, 0].map(|section| LabEdit::AssignRefit { section }));
        judge_refit(&mut career, &key(1), &edits).unwrap();
        assert_eq!(per_section(&career, 9000), [1, 4, 0, 0, 2, 0, 0, 0]);
        assert!(career.inventory.is_empty(), "the kit used");
        let taken_out = [LabEdit::Remove {
            section: 4,
            slot: 0,
        }];
        judge_refit(&mut career, &key(1), &taken_out).unwrap();
        assert_eq!(per_section(&career, 9000), [0; 8]);
        assert_eq!(career.inventory, [kit(8)], "the kit back");
    }

    /// **A crew member's kit reserves its slots at the host** (ADR 0295):
    /// the kit's one edit, by the reserved slots' order, and the STRUCTURE
    /// row's edit to standard handing it back.
    #[test]
    fn a_crew_members_kit_reserves_its_slots_and_its_row_hands_it_back() {
        let mut career = refitting();
        set_allowance(&mut career, &key(1), Allowance::Unlimited).unwrap();
        career.inventory.push(kit(8));
        let fit = [LabEdit::Place {
            inventory_index: 0,
            section: 0,
        }];
        judge_refit(&mut career, &key(1), &fit).unwrap();
        assert_eq!(per_section(&career, 9000), [0, 0, 7, 0, 0, 0, 0, 0]);
        assert!(career.inventory.is_empty(), "the kit used");
        judge_refit(&mut career, &key(1), &[LabEdit::EndoSteel { on: false }]).unwrap();
        assert_eq!(per_section(&career, 9000), [0; 8]);
        assert_eq!(career.inventory, [kit(8)], "the kit back");
    }

    #[test]
    fn the_centre_torso_decides_a_mechs_fate_and_the_head_does_not() {
        let zero = |config: &mut MekConfig, index: usize| {
            let p = &mut config.pieces[index];
            (p.armor, p.rear_armor, p.internal) = (0, 0, 0);
        };
        assert_eq!(fate(&config()), Fate::Home);
        let mut head = config();
        zero(&mut head, 0);
        assert!(crate::settlement::mech_destroyed(&head));
        assert_eq!(fate(&head), Fate::Home);
        let mut centre = config();
        zero(&mut centre, CENTRE_TORSO);
        assert!(crate::settlement::mech_destroyed(&centre));
        assert_eq!(fate(&centre), Fate::Lost);
        // A leg gone is not destroyed, and comes home.
        let mut leg = config();
        zero(&mut leg, 6);
        assert!(!crate::settlement::mech_destroyed(&leg));
        assert_eq!(fate(&leg), Fate::Home);
        // Negative armour is not zero, as the recovered predicate reads it.
        let mut torn = config();
        zero(&mut torn, CENTRE_TORSO);
        torn.pieces[CENTRE_TORSO].rear_armor = -1;
        assert_eq!(fate(&torn), Fate::Home);
    }
}
