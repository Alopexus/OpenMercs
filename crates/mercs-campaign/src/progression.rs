//! Contract progression: a definition into a contract, the starting lists
//! into a career, the offers, and what a debrief selects next.
//!
//! [The contract progression specification](../../../docs/behavior/campaign-contract-progression.md)
//! with its amendment of 2026-09-11, and
//! [the campaign definition format](../../../docs/formats/campaign-definition.md).
//! Every rule here is the loader's, the offer builder's or the post-debrief
//! selector's, read to the instruction and cited on the function.
//!
//! **The archive is the caller's.** This crate reads no resource itself; a
//! [`ResourceSource`] hands it a parsed definition, a `MEK` configuration or
//! an authored person by name, and a missing resource is skipped exactly
//! where the loader skips it.
//!
//! Random contracts carry a generated mission snapshot beside their authored
//! economic terms. A missing supported catalog/resource leaves an explicit
//! unavailable offer. See `behavior/campaign-random-contracts.md`.

use mercs_formats::campaign::{Definition, StartingItem};
use mercs_formats::mek::MekConfig;

use crate::career::{
    ATTRIBUTE_SLOTS, Career, Contract, Identity, Item, ItemClass, Mech, Mode, NAMED_SCENARIOS,
    Offer, Offered, Person, Support,
};
use crate::catalog::{self, CodeClass};

/// Which personnel family an authored resource carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Crew,
    Support,
}

/// An authored person, decoded by the caller from a `PILT` or `TECH`
/// resource. The names and texts are the archive's and stay in the user's
/// own process and save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthoredPerson {
    pub family: Family,
    pub name: String,
    pub attributes: [i16; ATTRIBUTE_SLOTS],
    pub salary: i32,
    pub text_a: String,
    pub text_b: String,
    pub biography: String,
}

/// What the campaign asks of the archive.
pub trait ResourceSource {
    fn random_catalog(&self) -> Option<&crate::random_contract::Catalog> {
        None
    }
    fn random_bwd(&self, _name: &str) -> Option<Vec<u8>> {
        None
    }
    fn random_seed(&self) -> u32 {
        0
    }

    /// Authored ORDR text, when the source supplies briefing resources.
    fn briefing_orders(&self, _name: &str) -> Option<String> {
        None
    }
    /// A campaign definition by resource name, compared without regard to
    /// case.
    fn definition(&self, name: &str) -> Option<Definition>;
    /// A `MEK` configuration by resource name.
    fn mek(&self, name: &str) -> Option<MekConfig>;
    /// A `PILT` or `TECH` resource by name.
    fn person(&self, name: &str) -> Option<AuthoredPerson>;
    /// The starmates `scene`'s briefing resource allows
    /// (`mercs_formats::starmates`); `None` where it has none.
    fn starmate_limit(&self, _scene: &str) -> Option<i32> {
        None
    }
}

/// The name the debrief tests a failure successor against, and answers by
/// ending the career.
pub const DEATH: &str = "DEATH";

/// The 23-entry named-scenario table at `0x100AB918`, in table order: scene
/// resource names, each turned into a definition name for free play by
/// replacing `SCN` with `cam`.
pub const NAMED_SCENARIOS_TABLE: [&str; NAMED_SCENARIOS] = [
    "mcc1SCN1", "bet1SCN1", "spa1SCN1", "iva1SCN1", "gra1SCN1", "sol1scn1", "sig1SCN1", "wol1scn1",
    "Out1SCN1", "lut1scn1", "big1scn1", "buz1scn1", "dom1scn1", "dou1scn1", "dow2scn1", "myb1scn1",
    "rec1scn1", "rev1scn1", "rog1scn1", "sur1scn1", "wou1scn1", "med1scn1", "mou1scn1",
];

/// The definition each shell mode opens on.
#[must_use]
pub fn start_definition(mode: Mode) -> &'static str {
    match mode {
        Mode::Mercenary => "NOVICE",
        Mode::MercenaryCommander => "CAMP",
    }
}

/// Whether a definition name is a random contract's: the loader's test is
/// a substring match on `RAN` after upper-casing.
#[must_use]
pub fn is_random(name: &str) -> bool {
    name.to_ascii_uppercase().contains("RAN")
}

/// The scene a random contract launches: `ran<d>scn1`, `d` the name's
/// fourth character read as a decimal digit, zero when it is not one.
#[must_use]
pub fn random_scene(name: &str) -> String {
    let digit = name
        .as_bytes()
        .get(3)
        .filter(|b| b.is_ascii_digit())
        .map_or(0, |b| b - b'0');
    format!("ran{digit}scn1")
}

/// The lists a definition hands over whole when a career is founded on it.
/// After a win they are the contract's salvage, each record at its chance:
/// [`crate::awards`].
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StartingLists {
    pub mechs: Vec<Mech>,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProgressionError {
    /// The definition has no header chunk.
    NoHeader,
    /// A successor list the selector needed was empty.
    NoSuccessor,
    /// The named definition is not in the archive.
    MissingDefinition(String),
}

impl std::fmt::Display for ProgressionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoHeader => write!(f, "the campaign definition has no header"),
            Self::NoSuccessor => write!(f, "the successor list the selector needs is empty"),
            Self::MissingDefinition(name) => {
                write!(f, "the campaign definition {name} is not on file")
            }
        }
    }
}

impl std::error::Error for ProgressionError {}

/// A Mech record from a `MEK` name, as `0x10047700` builds one: the key is
/// the name's first three characters, the designation the name, the
/// technology base the chassis catalog's for that key or 1 when the key
/// has no row, and the configuration the `MEK`'s own.
pub(crate) fn mech_from_mek(name: &str, config: MekConfig, era_year: i32) -> Mech {
    let chassis_key: String = name.chars().take(3).collect();
    let technology_base =
        catalog::chassis_by_key(&chassis_key).map_or(1, |row| row.technology_base);
    Mech {
        repair_levels: None,
        repair_config: None,
        group_fire: Default::default(),
        weapon_sets: Default::default(),
        damaged_parts: Default::default(),
        identity: None,
        chassis_key,
        designation: name.to_owned(),
        era_year,
        technology_base,
        assigned_crew: None,
        pending_change: false,
        lab_committed: false,
        config,
    }
}

/// The value the loader writes on a weapon record: the table's purchase
/// value, or 10,000 when that is not positive (`0x100268B0`).
fn weapon_value(row: i32) -> i32 {
    let value = usize::try_from(row)
        .ok()
        .and_then(|i| catalog::SHELL_WEAPONS.get(i))
        .map_or(0, |w| w.purchase_value);
    if value < 1 { 10_000 } else { value }
}

/// The same for ammunition (`0x10026902`).
fn ammunition_value(row: i32) -> i32 {
    let value = usize::try_from(row)
        .ok()
        .and_then(|i| catalog::SHELL_WEAPONS.get(i))
        .map_or(0, |w| w.ammunition_value);
    if value < 1 { 10_000 } else { value }
}

fn person_from_authored(name: &str, authored: AuthoredPerson) -> Person {
    Person {
        resource: Some(name.to_owned()),
        name: authored.name,
        identity: None,
        assigned_mech: None,
        attributes: authored.attributes,
        salary: authored.salary,
        text_a: authored.text_a,
        text_b: authored.text_b,
        biography: authored.biography,
        is_player: false,
    }
}

fn support_from_authored(name: &str, authored: AuthoredPerson) -> Support {
    Support {
        resource: Some(name.to_owned()),
        name: authored.name,
        identity: None,
        salary: authored.salary,
        selected: false,
        attributes: authored.attributes,
        text: authored.text_a,
        chassis_key: authored.text_b,
        removal: false,
        biography: authored.biography,
    }
}

/// **How many double heat sinks a market stocks for each one its
/// definition lists** (ADR 0285, a departure in both rulesets): three. In
/// the original the upgrade kit made a double of every fitted single, so a
/// market needed to sell few: 59 of the archive's 173 definitions list one
/// (one of them four) and no other lists any. A kit now returns the sinks
/// as they were and makes no double, and the markets carry the difference.
pub const DOUBLE_SINKS_STOCKED: usize = 3;

/// An `SWNL` record as the loader classifies and values it. `None` for an
/// empty code and for an equipment code of no family.
pub(crate) fn listed_item(listed: &StartingItem) -> Option<Item> {
    let class = match catalog::classify(listed.code) {
        CodeClass::Weapon => ItemClass::Weapon,
        CodeClass::Ammunition => ItemClass::Ammunition,
        CodeClass::Equipment => ItemClass::Equipment,
        CodeClass::Empty => return None,
    };
    // A weapon's index is the raw code; the other two resolve, and an
    // equipment code with no family is refused rather than kept.
    let catalog_index = match class {
        ItemClass::Weapon => listed.code,
        _ => i32::try_from(catalog::resolve(listed.code)?).unwrap_or(i32::MAX),
    };
    let value = match class {
        ItemClass::Weapon => weapon_value(listed.code),
        ItemClass::Ammunition => ammunition_value(catalog_index),
        ItemClass::Equipment => listed.value,
    };
    Some(Item {
        class,
        catalog_index,
        value,
        installed: None,
        damaged: false,
    })
}

/// A contract from a definition, as the loader at `0x1006B879` fills the
/// career record and the offered lists. The starting lists come back
/// beside it for a career being created; every later load leaves them in the
/// definition, where [`crate::awards`] reads them after a win.
pub fn contract_from_definition(
    name: &str,
    definition: &Definition,
    source: &impl ResourceSource,
) -> Result<(Contract, StartingLists), ProgressionError> {
    let header = definition
        .header
        .as_ref()
        .ok_or(ProgressionError::NoHeader)?;
    let mut offered = Offered::default();
    for sale in &definition.mechs_for_sale {
        if let Some(config) = source.mek(&sale.mek_name) {
            offered
                .mechs
                .push(mech_from_mek(&sale.mek_name, config, sale.era_year));
        }
    }
    for weapon in &definition.weapons_for_sale {
        offered.items.push(Item {
            class: ItemClass::Weapon,
            catalog_index: weapon.weapon_row,
            value: weapon_value(weapon.weapon_row),
            installed: None,
            damaged: false,
        });
    }
    for equipment in &definition.equipment_for_sale {
        let stocked = if equipment.refit_action == 2 {
            DOUBLE_SINKS_STOCKED
        } else {
            1
        };
        for _ in 0..stocked {
            offered.items.push(Item {
                class: ItemClass::Equipment,
                catalog_index: equipment.refit_action,
                value: equipment.value,
                installed: Some(equipment.words[0]).filter(|w| *w != -1),
                damaged: false,
            });
        }
    }
    for ammunition in &definition.ammunition_for_sale {
        for _ in 0..ammunition.count.max(0) {
            offered.items.push(Item {
                class: ItemClass::Ammunition,
                catalog_index: ammunition.weapon_row,
                value: ammunition_value(ammunition.weapon_row),
                installed: None,
                damaged: false,
            });
        }
    }
    for crew in &definition.crew_offered {
        if let Some(authored) = source.person(crew) {
            offered.crew.push(person_from_authored(crew, authored));
        }
    }
    for support in &definition.support_offered {
        if let Some(authored) = source.person(support) {
            offered
                .support
                .push(support_from_authored(support, authored));
        }
    }
    let mut starting = StartingLists::default();
    for start in &definition.starting_mechs {
        if let Some(config) = source.mek(&start.mek_name) {
            starting
                .mechs
                .push(mech_from_mek(&start.mek_name, config, start.era_year));
        }
    }
    starting
        .items
        .extend(definition.starting_items.iter().filter_map(listed_item));
    let scenario = if is_random(name) {
        random_scene(name)
    } else {
        header.scenario.clone()
    };
    let contract = Contract {
        generated: None,
        definition: name.to_owned(),
        campaign_year: header.campaign_year,
        header_scalar: header.scalar_126,
        award_a: header.award_a,
        award_b: header.award_b,
        objective_rates: header.objective_rates,
        expense_period_multiplier: header.expense_period_multiplier,
        campaign_type_selector: header.campaign_type_selector,
        scenario,
        presentation_names: header.presentation_names.clone(),
        success_successors: definition.success_successors.clone(),
        failure_successors: definition.failure_successors.clone(),
        news_text: crate::authored::decode(&definition.news),
        body_text: crate::authored::decode(&definition.body),
        offered,
        offers: Vec::new(),
        chosen_offer: None,
        board_open: false,
        mission_pending: false,
        last_mission_success: false,
    };
    Ok((contract, starting))
}

/// A new career on its mode's start definition: the career as the
/// initialiser makes one, the contract from the definition, and the
/// starting lists moved into the owned collections in career mode, each
/// Mech given a fresh identity. Mode 0 keeps its starting lists in the
/// definition's own hands, as the original does nothing with them there.
pub fn start_career(
    mode: Mode,
    slot_name: &str,
    unit_name: &str,
    player_name: &str,
    source: &impl ResourceSource,
) -> Result<(Career, Contract), ProgressionError> {
    let name = start_definition(mode);
    let definition = source
        .definition(name)
        .ok_or_else(|| ProgressionError::MissingDefinition(name.to_owned()))?;
    let (mut contract, starting) = contract_from_definition(name, &definition, source)?;
    let mut career = Career::new(mode, slot_name, unit_name, player_name, contract.award_a);
    if mode == Mode::MercenaryCommander {
        for mut mech in starting.mechs {
            mech.identity = Some(career.allocate_identity());
            career.hangar.push(mech);
        }
        career.inventory.extend(starting.items);
        contract.board_open = true;
    }
    Ok((career, contract))
}

/// Load the next definition into a career's contract, discarding the
/// previous offered half and the definition's starting lists.
pub fn load_definition(
    name: &str,
    source: &impl ResourceSource,
) -> Result<Contract, ProgressionError> {
    let definition = source
        .definition(name)
        .ok_or_else(|| ProgressionError::MissingDefinition(name.to_owned()))?;
    contract_from_definition(name, &definition, source).map(|(contract, _)| contract)
}

/// The offers a board shows, as the builder at `0x1000A530` draws them:
/// under free play, up to three named scenarios not yet completed and then
/// three random contracts; otherwise the successor list the last mission's
/// outcome selects. Random offers each carry their own generated snapshot.
///
/// **The named offers are a departure** (ADR 0297): the original's builder
/// writes its random contracts over them, so its free-play board is the
/// three random contracts alone. Each entry is offered as
/// [`named_scenarios::offered_name`](crate::named_scenarios::offered_name)
/// gives it.
pub fn offers(career: &Career, contract: &Contract, source: &impl ResourceSource) -> Vec<Offer> {
    let mut names: Vec<String> = Vec::new();
    if career.free_play_unlocked {
        for index in 0..NAMED_SCENARIOS_TABLE.len() {
            if names.len() >= 3 {
                break;
            }
            if !career.named_scenario_completion[index] {
                names.push(crate::named_scenarios::offered_name(index, source));
            }
        }
        // The builder writes `RAN1cam1` three times, its `rand() % 9` unused.
        names.extend(std::iter::repeat_n("RAN1cam1".to_owned(), 3));
    } else if contract.last_mission_success {
        names.extend(contract.success_successors.iter().cloned());
    } else {
        names.extend(contract.failure_successors.iter().cloned());
    }
    let mut rng = crate::random_contract::Rng(source.random_seed());
    names
        .into_iter()
        .map(|definition| {
            let random = is_random(&definition);
            let mut faction = source
                .definition(&definition)
                .and_then(|d| d.header.map(|h| h.faction().to_owned()))
                .unwrap_or_default();
            let (generated, generation_error) = if random {
                match crate::random_contract::generate(
                    &definition,
                    contract.campaign_year,
                    rng.next(),
                    source,
                ) {
                    Ok(g) => {
                        faction.clone_from(&g.faction);
                        (Some(g), None)
                    }
                    Err(e) => (None, Some(e)),
                }
            } else {
                (None, None)
            };
            let launchable = !random || generated.is_some();
            Offer {
                generated,
                generation_error,
                definition,
                faction,
                random,
                launchable,
            }
        })
        .collect()
}

/// What the post-debrief selector at `0x1001D1D3` does after settlement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// Load this definition as the next contract.
    Load(String),
    /// The contract is over; the board opens on the successor list.
    Board,
    /// The failure successor is `DEATH`: the career ends.
    Ending,
    /// The novice mode's reset: keep only the Mechs the lab has committed
    /// and return the player to an empty roster. The original then goes
    /// through Starport to the dropship, whose `C016` loads the first
    /// success successor and runs [`issue_novice`].
    NoviceReset,
    /// The selector value falls through the switch and changes nothing.
    Unchanged,
}

/// The selector's cases, in career mode: 0 loads the first success
/// successor whatever the outcome; 1 branches on the outcome, `DEATH`
/// ending the career; 2 ends the contract either way, `DEATH` ending the
/// career on failure; 3 loads on success and opens the board on failure;
/// anything else falls through. In novice mode only case 1's success loads,
/// and cases 2 and 3 run the roster reset on success.
pub fn after_debrief(
    career: &Career,
    contract: &Contract,
    success: bool,
) -> Result<Next, ProgressionError> {
    selected(
        career.mode,
        contract.campaign_type_selector,
        success,
        &contract.success_successors,
        &contract.failure_successors,
    )
}

/// [`after_debrief`]'s rule on its five inputs, so the board can ask what a
/// definition it has not loaded would select.
pub fn selected(
    mode: Mode,
    selector: i32,
    success: bool,
    success_successors: &[String],
    failure_successors: &[String],
) -> Result<Next, ProgressionError> {
    let first = |list: &[String]| list.first().cloned().ok_or(ProgressionError::NoSuccessor);
    let is_death = |list: &[String]| list.first().is_some_and(|n| n.eq_ignore_ascii_case(DEATH));
    match mode {
        Mode::Mercenary => Ok(match (selector, success) {
            (1, true) => Next::Load(first(success_successors)?),
            (2 | 3, true) => Next::NoviceReset,
            _ => Next::Unchanged,
        }),
        Mode::MercenaryCommander => Ok(match (selector, success) {
            (0, _) => Next::Load(first(success_successors)?),
            (1, true) => Next::Load(first(success_successors)?),
            (1, false) => {
                if is_death(failure_successors) {
                    Next::Ending
                } else {
                    Next::Load(first(failure_successors)?)
                }
            }
            (2, false) if is_death(failure_successors) => Next::Ending,
            (2, _) => Next::Board,
            (3, true) => Next::Load(first(success_successors)?),
            (3, false) => Next::Board,
            _ => Next::Unchanged,
        }),
    }
}

/// Where a deployment can lead, read off the definitions without flying it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Aftermath {
    /// Each board the deployment can end on, as the definitions it would
    /// offer, in the order the walk met them and without repeats.
    pub boards: Vec<Vec<String>>,
    /// One outcome on the way ends the career.
    pub may_end_career: bool,
    /// The deployment reaches the story's last contract.
    pub completes_story: bool,
    /// A definition on the way is missing or names no successor, so what
    /// follows it is not known.
    pub unresolved: bool,
}

/// **What taking the contract `root` leads to** in the career mode: every
/// definition its missions can load, over both outcomes of each, down to the
/// boards they open. The rule is [`selected`], the same one the debrief
/// applies, and the story's last contract is the selector the shell answers
/// with its completion (`campaign_type_selector` 4). Nothing is loaded into
/// the career and no offer is generated.
pub fn aftermath(root: &str, source: &impl ResourceSource) -> Aftermath {
    let mut aftermath = Aftermath::default();
    let mut seen = std::collections::BTreeSet::new();
    let mut queue = vec![root.to_ascii_lowercase()];
    while let Some(name) = queue.pop() {
        // The shipped stories stay well under this; a cycle is cut by `seen`.
        if !seen.insert(name.clone()) || seen.len() > 64 {
            continue;
        }
        let Some(definition) = source.definition(&name) else {
            aftermath.unresolved = true;
            continue;
        };
        let Some(header) = &definition.header else {
            aftermath.unresolved = true;
            continue;
        };
        if header.campaign_type_selector == 4 {
            aftermath.completes_story = true;
            continue;
        }
        for success in [true, false] {
            match selected(
                Mode::MercenaryCommander,
                header.campaign_type_selector,
                success,
                &definition.success_successors,
                &definition.failure_successors,
            ) {
                Ok(Next::Load(next)) => queue.push(next.to_ascii_lowercase()),
                Ok(Next::Board) => {
                    let board = if success {
                        definition.success_successors.clone()
                    } else {
                        definition.failure_successors.clone()
                    };
                    if !aftermath.boards.contains(&board) {
                        aftermath.boards.push(board);
                    }
                }
                Ok(Next::Ending) => aftermath.may_end_career = true,
                Ok(Next::NoviceReset | Next::Unchanged) | Err(_) => aftermath.unresolved = true,
            }
        }
    }
    aftermath
}

/// A definition's verified work period, read from its own body
/// ([`crate::calendar::window`]). A random contract's template is never
/// read: its offer is a generated mission, which lasts one month.
pub fn window_of(name: &str, source: &impl ResourceSource) -> Option<crate::calendar::Window> {
    if is_random(name) {
        return None;
    }
    let definition = source.definition(name)?;
    crate::calendar::window(&crate::authored::decode(&definition.body))
}

/// What kind of time an offer takes: a generated mission's month, an
/// authored contract's own dates, or no dates on record.
pub fn offer_job(offer: &Offer, source: &impl ResourceSource) -> crate::calendar::Job {
    if offer.random {
        crate::calendar::Job::Generated
    } else {
        window_of(&offer.definition, source).map_or(
            crate::calendar::Job::Undated,
            crate::calendar::Job::Authored,
        )
    }
}

/// The same for the deployment under way, whose dates are its root's: the
/// definition the company departed on, whatever successor it flies now.
pub fn deployment_job(
    career: &Career,
    contract: &Contract,
    source: &impl ResourceSource,
) -> crate::calendar::Job {
    if contract.generated.is_some() {
        return crate::calendar::Job::Generated;
    }
    let root = career
        .deployment
        .root
        .as_deref()
        .unwrap_or(&contract.definition);
    window_of(root, source).map_or(
        crate::calendar::Job::Undated,
        crate::calendar::Job::Authored,
    )
}

/// The novice reset of `0x1001C7CD` and `0x1001C8F6`: the hangar keeps only
/// the Mechs whose lab gate is set, and the roster keeps only the player,
/// unassigned. The original leaves a kept Mech's crew handle alone; nobody
/// it could name is left, so it is cleared here with the player's seat.
pub fn novice_reset(career: &mut Career) {
    career.hangar.retain(|mech| mech.lab_committed);
    let player = career.crew.iter().find(|p| p.is_player).cloned();
    career.crew.clear();
    if let Some(mut player) = player {
        player.assigned_mech = None;
        career.crew.push(player);
    }
    for mech in &mut career.hangar {
        mech.assigned_crew = None;
    }
}

/// The novice mode's issue: the definition's offered lists handed to the
/// company whole, because a linear career has no market. Registration
/// (`0x1005B744`) runs it on `NOVICE`, and the dropship's `C016` runs it
/// after every definition it loads in mode 0.
///
/// - `0x10049411`: the hangar keeps only its lab-committed Mechs, then
///   every offered Mech joins it, uncrewed, with its own identity (the
///   original's `MEK` builder gives each one at load; this project gives it
///   here, as the bay does).
/// - `0x10049399`: the bulk hire of the offered crew.
/// - `0x100495AF`: every offered item joins the inventory with its
///   condition field cleared. Nothing removes items, so the inventory grows
///   by each definition's whole stock.
///
/// A seat on a Mech that leaves is cleared; the original leaves the
/// person's handle dangling, and no path it takes reaches one.
pub fn issue_novice(career: &mut Career, offered: &mut Offered) {
    career.hangar.retain(|mech| mech.lab_committed);
    let kept: Vec<Identity> = career.hangar.iter().filter_map(|m| m.identity).collect();
    for person in &mut career.crew {
        if person.assigned_mech.is_some_and(|id| !kept.contains(&id)) {
            person.assigned_mech = None;
        }
    }
    for mut mech in offered.mechs.drain(..) {
        mech.identity = Some(career.allocate_identity());
        mech.assigned_crew = None;
        mech.lab_committed = false;
        career.hangar.push(mech);
    }
    crate::personnel::bulk_hire_novice(career, offered);
    for mut item in offered.items.drain(..) {
        item.damaged = false;
        career.inventory.push(item);
    }
}

/// The definition the dropship's `C016` loads in mode 0 with no board
/// open: the first name on the list the last outcome selects, `+0x239C`
/// choosing the list and `+0x239E`, never set without a board, the entry.
#[must_use]
pub fn novice_dropship_definition(contract: &Contract) -> Option<&str> {
    let list = if contract.last_mission_success {
        &contract.success_successors
    } else {
        &contract.failure_successors
    };
    list.first()
        .map(String::as_str)
        .filter(|name| !name.eq_ignore_ascii_case(DEATH))
}

/// Load authored economic/progression terms, then attach the reviewed mission.
pub fn load_offer(
    offer: &Offer,
    source: &impl ResourceSource,
) -> Result<Contract, ProgressionError> {
    let mut contract = load_definition(&offer.definition, source)?;
    contract.generated.clone_from(&offer.generated);
    if let Some(g) = &offer.generated {
        contract.campaign_year = g.year;
        contract.body_text.clone_from(&g.briefing);
        contract.presentation_names[4].clone_from(&g.faction);
    }
    Ok(contract)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_formats::campaign::{
        AmmunitionForSale, EquipmentForSale, Header, MechForSale, StartingItem, StartingMech,
        WeaponForSale,
    };
    use mercs_formats::mek::{MekAmmunition, MekPiece, MekWeapon};
    use std::collections::HashMap;

    fn config(name: &str) -> MekConfig {
        MekConfig {
            tonnage: 50,
            movement: 4,
            jump: 0,
            base_cooling: 10,
            weapon_count: 1,
            ammunition_count: 1,
            pieces: (0..8)
                .map(|i| MekPiece {
                    armor: 10 + i,
                    rear_armor: -1,
                    internal: 8,
                    critical_slots: [0; 12],
                    critical_slot_count: 6,
                    location_metadata: 0,
                })
                .collect(),
            weapons: vec![MekWeapon {
                equipment_code: 3501,
                weapon_class: 35,
                instance: 1,
                mount_metadata: 0,
            }],
            ammunition: vec![MekAmmunition {
                ammunition_code: 4801,
                weapon_code: 4801,
            }],
            display_name: name.to_owned(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        }
    }

    fn header(selector: i32, scenario: &str) -> Header {
        Header {
            campaign_type_selector: selector,
            campaign_year: 3050,
            scalar_126: 0,
            scenario: scenario.to_owned(),
            presentation_names: [
                String::new(),
                String::new(),
                String::new(),
                String::new(),
                "FEDCOM".to_owned(),
                String::new(),
            ],
            award_a: 250_000,
            award_b: 0,
            expense_period_multiplier: 1,
            objective_rates: [100_000, 50_000, 25_000],
        }
    }

    #[derive(Default)]
    struct Source {
        definitions: HashMap<String, Definition>,
        meks: HashMap<String, MekConfig>,
        people: HashMap<String, AuthoredPerson>,
    }

    impl ResourceSource for Source {
        fn definition(&self, name: &str) -> Option<Definition> {
            self.definitions.get(&name.to_ascii_lowercase()).cloned()
        }
        fn mek(&self, name: &str) -> Option<MekConfig> {
            self.meks.get(&name.to_ascii_lowercase()).cloned()
        }
        fn person(&self, name: &str) -> Option<AuthoredPerson> {
            self.people.get(&name.to_ascii_lowercase()).cloned()
        }
    }

    fn source() -> Source {
        let mut source = Source::default();
        let camp = Definition {
            header: Some(header(3, "mcc1scn1")),
            success_successors: vec!["tra1cam1".into(), "bet1cam1".into(), "ran1cam1".into()],
            failure_successors: vec![],
            news: b"news".to_vec(),
            body: b"body".to_vec(),
            mechs_for_sale: vec![
                MechForSale {
                    mek_name: "Urb00std".into(),
                    scalar_998: 0,
                    era_year: 3044,
                },
                MechForSale {
                    mek_name: "missing".into(),
                    scalar_998: 0,
                    era_year: 3044,
                },
            ],
            weapons_for_sale: vec![WeaponForSale {
                weapon_row: 51,
                value: 7500,
                year: 3044,
            }],
            equipment_for_sale: vec![EquipmentForSale {
                refit_action: 6,
                value: 10_000,
                words: [0, 0, 0],
            }],
            ammunition_for_sale: vec![AmmunitionForSale {
                weapon_row: 38,
                count: 3,
                value: 30_000,
                year: 3044,
            }],
            crew_offered: vec!["pilot1".into(), "nobody".into()],
            support_offered: vec!["tech1".into()],
            starting_mechs: vec![StartingMech {
                mek_name: "ply00std".into(),
                chance: 100,
                scalar_998: 2_000_000,
                era_year: 3039,
            }],
            starting_items: vec![
                StartingItem {
                    code: 56,
                    chance: 100,
                    value: 40_000,
                    year: 3039,
                },
                StartingItem {
                    code: 400_000,
                    chance: 100,
                    value: 27_000,
                    year: 3039,
                },
                StartingItem {
                    code: 7850,
                    chance: 0,
                    value: 0,
                    year: 3039,
                },
                StartingItem {
                    code: 0,
                    chance: 0,
                    value: 0,
                    year: 3039,
                },
            ],
            unknown: vec![],
            residue: vec![],
            truncated_tail: None,
        };
        source.definitions.insert("camp".into(), camp);
        let death = Definition {
            header: Some(header(1, "lut4scn1")),
            success_successors: vec!["lut3cam1".into()],
            failure_successors: vec!["DEATH".into()],
            ..Definition::default()
        };
        source.definitions.insert("lut4cam1".into(), death);
        let novice = Definition {
            header: Some(header(3, "mcc1scn1")),
            starting_mechs: vec![StartingMech {
                mek_name: "ply00std".into(),
                chance: 0,
                scalar_998: 0,
                era_year: 3039,
            }],
            ..Definition::default()
        };
        source.definitions.insert("novice".into(), novice);
        source.meks.insert("urb00std".into(), config("Urban Mech"));
        source.meks.insert("ply00std".into(), config("Player"));
        source.people.insert(
            "pilot1".into(),
            AuthoredPerson {
                family: Family::Crew,
                name: "P".into(),
                attributes: [2, 300, 500, 500, 3, 0, 4, 4],
                salary: 1000,
                text_a: "a".into(),
                text_b: "b".into(),
                biography: "bio".into(),
            },
        );
        source.people.insert(
            "tech1".into(),
            AuthoredPerson {
                family: Family::Support,
                name: "T".into(),
                attributes: [-1; 8],
                salary: 400,
                text_a: "t".into(),
                text_b: "tbr00".into(),
                biography: String::new(),
            },
        );
        source
    }

    /// **A market stocks three double heat sinks for each one its
    /// definition lists** (ADR 0285), and one of everything else it lists,
    /// the kits and the single sink among them.
    #[test]
    fn a_market_stocks_three_doubles_for_each_one_listed() {
        let source = source();
        let mut definition = source.definition("CAMP").unwrap();
        definition.equipment_for_sale = [1, 2, 3, 4, 2]
            .into_iter()
            .map(|refit_action| EquipmentForSale {
                refit_action,
                value: 10_000,
                words: [0, 0, 0],
            })
            .collect();
        let (contract, _) = contract_from_definition("CAMP", &definition, &source).unwrap();
        let stocked = |index| {
            contract
                .offered
                .items
                .iter()
                .filter(|i| i.class == ItemClass::Equipment && i.catalog_index == index)
                .count()
        };
        assert_eq!(stocked(2), 2 * DOUBLE_SINKS_STOCKED);
        assert_eq!(DOUBLE_SINKS_STOCKED, 3);
        assert_eq!([stocked(1), stocked(3), stocked(4)], [1, 1, 1]);
    }

    /// The loader's fill: a Mech from a MEK with the key, designation and
    /// technology base the builder sets; a missing MEK skipped; weapon and
    /// ammunition values overwritten from the table; one record per unit
    /// of ammunition; a missing person skipped.
    #[test]
    fn a_contract_is_filled_as_the_loader_fills_it() {
        let source = source();
        let definition = source.definition("CAMP").unwrap();
        let (contract, starting) = contract_from_definition("CAMP", &definition, &source).unwrap();
        assert_eq!(contract.scenario, "mcc1scn1");
        assert_eq!(contract.campaign_type_selector, 3);
        assert_eq!(contract.news_text, "news");
        assert_eq!(contract.presentation_names[4], "FEDCOM");
        assert_eq!(contract.offered.mechs.len(), 1);
        let urb = &contract.offered.mechs[0];
        assert_eq!(urb.chassis_key, "Urb");
        assert_eq!(urb.designation, "Urb00std");
        assert_eq!(urb.era_year, 3044);
        assert_eq!(
            urb.technology_base,
            catalog::chassis_by_key("urb").unwrap().technology_base
        );
        assert_eq!(urb.identity, None);
        let items = &contract.offered.items;
        assert_eq!(items.len(), 1 + 1 + 3);
        assert_eq!(items[0].class, ItemClass::Weapon);
        assert_eq!(items[0].value, catalog::SHELL_WEAPONS[51].purchase_value);
        assert_eq!(items[1].class, ItemClass::Equipment);
        assert_eq!(items[1].value, 10_000);
        assert!(items[2..].iter().all(|i| i.class == ItemClass::Ammunition
            && i.catalog_index == 38
            && i.value == catalog::SHELL_WEAPONS[38].ammunition_value));
        assert_eq!(contract.offered.crew.len(), 1);
        assert_eq!(contract.offered.crew[0].resource.as_deref(), Some("pilot1"));
        assert_eq!(contract.offered.support[0].chassis_key, "tbr00");
        // The starting lists: a Mech, a weapon by raw code, an ammunition
        // by resolved row, an engine by family, and an empty code dropped.
        assert_eq!(starting.mechs.len(), 1);
        assert_eq!(starting.items.len(), 3);
        assert_eq!(
            (starting.items[0].class, starting.items[0].catalog_index),
            (ItemClass::Weapon, 56)
        );
        assert_eq!(
            (starting.items[1].class, starting.items[1].catalog_index),
            (ItemClass::Ammunition, 39)
        );
        assert_eq!(
            (starting.items[2].class, starting.items[2].catalog_index),
            (ItemClass::Equipment, 17)
        );
    }

    /// A career mode start moves the starting Mech into the hangar with a
    /// fresh identity and opens the board; the novice start keeps nothing.
    #[test]
    fn a_new_career_takes_its_starting_lists_in_career_mode_only() {
        let source = source();
        let (career, contract) =
            start_career(Mode::MercenaryCommander, "s", "u", "p", &source).unwrap();
        assert_eq!(career.balance, 250_000);
        assert_eq!(career.hangar.len(), 1);
        assert_eq!(
            career.hangar[0].identity,
            Some(1),
            "the player's record took 0"
        );
        assert_eq!(career.inventory.len(), 3);
        assert!(contract.board_open);
        assert_eq!(contract.definition, "CAMP");
        let (career, contract) = start_career(Mode::Mercenary, "s", "u", "p", &source).unwrap();
        assert_eq!(career.balance, 0);
        assert!(career.hangar.is_empty());
        assert!(!contract.board_open);
        assert_eq!(contract.definition, "NOVICE");
    }

    #[test]
    fn random_contracts_without_source_data_are_named_and_not_launchable() {
        assert!(is_random("RAN3CAM1"));
        assert!(is_random("ran1cam1"));
        assert!(
            is_random("GRANCAM1"),
            "the loader's substring test catches this too"
        );
        assert!(!is_random("BET1CAM1"));
        assert_eq!(random_scene("RAN3CAM1"), "ran3scn1");
        assert_eq!(random_scene("RANACAM1"), "ran0scn1");
        let source = source();
        let (career, contract) =
            start_career(Mode::MercenaryCommander, "s", "u", "p", &source).unwrap();
        let mut contract = contract;
        contract.last_mission_success = true;
        let offers = offers(&career, &contract, &source);
        assert_eq!(offers.len(), 3);
        assert!(offers[0].launchable && offers[1].launchable && !offers[2].launchable);
        assert!(offers[2].random);
        assert_eq!(offers[0].faction, "", "tra1cam1 is not in this source");
        // Failure selects the failure list, which CAMP does not have.
        contract.last_mission_success = false;
        assert!(super::offers(&career, &contract, &source).is_empty());
    }

    #[test]
    fn free_play_offers_uncompleted_named_scenarios_and_three_randoms() {
        let source = source();
        let (mut career, contract) =
            start_career(Mode::MercenaryCommander, "s", "u", "p", &source).unwrap();
        career.free_play_unlocked = true;
        career.named_scenario_completion[0] = true;
        let offers = offers(&career, &contract, &source);
        let names: Vec<&str> = offers.iter().map(|o| o.definition.as_str()).collect();
        assert_eq!(
            names,
            [
                "bet1cam1", "spa1cam1", "iva1cam1", "RAN1cam1", "RAN1cam1", "RAN1cam1"
            ]
        );
    }

    /// The selector's cases, career mode.
    #[test]
    fn the_selector_chooses_as_the_debrief_does() {
        let source = source();
        let (career, _) = start_career(Mode::MercenaryCommander, "s", "u", "p", &source).unwrap();
        let mut contract = load_definition("lut4cam1", &source).unwrap();
        contract.campaign_type_selector = 1;
        assert_eq!(
            after_debrief(&career, &contract, true),
            Ok(Next::Load("lut3cam1".into()))
        );
        assert_eq!(after_debrief(&career, &contract, false), Ok(Next::Ending));
        contract.campaign_type_selector = 0;
        assert_eq!(
            after_debrief(&career, &contract, false),
            Ok(Next::Load("lut3cam1".into()))
        );
        contract.campaign_type_selector = 2;
        assert_eq!(after_debrief(&career, &contract, true), Ok(Next::Board));
        assert_eq!(after_debrief(&career, &contract, false), Ok(Next::Ending));
        contract.failure_successors = vec!["bet1cam1".into()];
        assert_eq!(after_debrief(&career, &contract, false), Ok(Next::Board));
        contract.campaign_type_selector = 3;
        assert_eq!(
            after_debrief(&career, &contract, true),
            Ok(Next::Load("lut3cam1".into()))
        );
        assert_eq!(after_debrief(&career, &contract, false), Ok(Next::Board));
        contract.campaign_type_selector = 4;
        assert_eq!(after_debrief(&career, &contract, true), Ok(Next::Unchanged));
        contract.campaign_type_selector = 0;
        contract.success_successors.clear();
        assert_eq!(
            after_debrief(&career, &contract, true),
            Err(ProgressionError::NoSuccessor)
        );
        // Novice mode.
        let (novice, mut contract) = start_career(Mode::Mercenary, "s", "u", "p", &source).unwrap();
        contract.success_successors = vec!["novice1".into()];
        contract.campaign_type_selector = 1;
        assert_eq!(
            after_debrief(&novice, &contract, true),
            Ok(Next::Load("novice1".into()))
        );
        assert_eq!(
            after_debrief(&novice, &contract, false),
            Ok(Next::Unchanged)
        );
        contract.campaign_type_selector = 2;
        assert_eq!(
            after_debrief(&novice, &contract, true),
            Ok(Next::NoviceReset)
        );
    }

    /// The board's walk: a chain's loads are followed over both outcomes to
    /// the boards they open, an ending is named, and nothing is generated.
    #[test]
    fn the_aftermath_of_a_contract_is_every_board_it_can_end_on() {
        let mut source = source();
        let chain = |selector, success: &[&str], failure: &[&str]| Definition {
            header: Some(header(selector, "bet1scn1")),
            success_successors: success.iter().map(|s| (*s).to_owned()).collect(),
            failure_successors: failure.iter().map(|s| (*s).to_owned()).collect(),
            ..Definition::default()
        };
        let mut add = |name: &str, definition: Definition| {
            source.definitions.insert(name.into(), definition);
        };
        add("bet1cam1", chain(1, &["bet2cam1"], &["bet4cam1"]));
        add("bet2cam1", chain(1, &["bet3cam1"], &["bet5cam1"]));
        add("bet4cam1", chain(1, &["bet3cam1"], &["bet5cam1"]));
        add(
            "bet3cam1",
            chain(2, &["Mcc1Cam1", "Ran3Cam1"], &["Mcc1Cam1", "Ran3Cam1"]),
        );
        add(
            "bet5cam1",
            chain(2, &["Mcc1Cam1", "Ran3Cam1"], &["TraWCam1"]),
        );
        add(
            "ran1cam1",
            chain(2, &["Tra1Cam1", "Ran2Cam1"], &["Tra1Cam1", "Ran2Cam1"]),
        );
        add("gra4cam1", chain(2, &["Sol1Cam1"], &["DEATH"]));
        add("lut3cam1", chain(1, &["lut4cam1"], &["lut4cam1"]));
        let after = aftermath("BET1CAM1", &source);
        assert_eq!(
            after.boards,
            [
                vec!["Mcc1Cam1".to_owned(), "Ran3Cam1".to_owned()],
                vec!["TraWCam1".to_owned()],
            ]
        );
        assert!(!after.may_end_career && !after.completes_story && !after.unresolved);
        let after = aftermath("ran1cam1", &source);
        assert_eq!(
            after.boards,
            [vec!["Tra1Cam1".to_owned(), "Ran2Cam1".to_owned()]]
        );
        let after = aftermath("gra4cam1", &source);
        assert!(after.may_end_career);
        assert_eq!(after.boards, [vec!["Sol1Cam1".to_owned()]]);
        // LUT4CAM1 in the fixture is the story's last (selector 1 there, so
        // made 4 here), and a missing definition is unknown, not a board.
        let mut last = source.definition("lut4cam1").unwrap();
        last.header.as_mut().unwrap().campaign_type_selector = 4;
        source.definitions.insert("lut4cam1".into(), last);
        let after = aftermath("lut3cam1", &source);
        assert!(after.completes_story && after.boards.is_empty());
        assert!(aftermath("nosuch", &source).unresolved);
    }

    /// A contract's dates are its own body's, a random offer is a generated
    /// month, and a deployment's dates are its root's.
    #[test]
    fn a_jobs_time_is_its_generated_month_or_its_roots_own_dates() {
        use crate::calendar::{Date, Job, Window};
        let mut source = source();
        let dated = Definition {
            header: Some(header(1, "bet1scn1")),
            body: b"\\lTITLE\\n\nCOMSTAR CONTRACT EVALUATION\\n\n\\tBegin Date:\\t\\tAugust 1, 3044\\n\n\\tEnd Date:\\t\\tDecember 15, 3044\\n\n".to_vec(),
            success_successors: vec!["bet2cam1".into()],
            ..Definition::default()
        };
        source.definitions.insert("bet1cam1".into(), dated.clone());
        source.definitions.insert("ranvcam1".into(), dated);
        source.definitions.insert(
            "bet2cam1".into(),
            Definition {
                header: Some(header(2, "bet2scn1")),
                ..Definition::default()
            },
        );
        let window = Window {
            begin: Date::new(3044, 8, 1).unwrap(),
            end: Date::new(3044, 12, 15).unwrap(),
        };
        assert_eq!(window_of("BET1CAM1", &source), Some(window));
        assert_eq!(window_of("bet2cam1", &source), None);
        assert_eq!(
            window_of("ranvcam1", &source),
            None,
            "a template is not read"
        );
        let offer = |definition: &str, random| Offer {
            generated: None,
            generation_error: None,
            definition: definition.into(),
            faction: String::new(),
            random,
            launchable: true,
        };
        assert_eq!(
            offer_job(&offer("bet1cam1", false), &source),
            Job::Authored(window)
        );
        assert_eq!(offer_job(&offer("bet2cam1", false), &source), Job::Undated);
        assert_eq!(offer_job(&offer("ranvcam1", true), &source), Job::Generated);
        // The second mission of the deployment still answers with the root's.
        let (mut career, _) =
            start_career(Mode::MercenaryCommander, "s", "u", "p", &source).unwrap();
        career.deployment.depart("bet1cam1".into()).unwrap();
        let second = load_definition("bet2cam1", &source).unwrap();
        assert_eq!(
            deployment_job(&career, &second, &source),
            Job::Authored(window)
        );
    }

    /// The reset keeps what the lab committed, not what flew: `+0x994` is
    /// written by the lab's accept and nothing else.
    #[test]
    fn the_novice_reset_keeps_lab_committed_mechs_and_the_player_alone() {
        let source = source();
        let (mut career, _) =
            start_career(Mode::MercenaryCommander, "s", "u", "p", &source).unwrap();
        career.hangar[0].lab_committed = true;
        let kept = career.hangar[0].identity.unwrap();
        let mut flown = career.hangar[0].clone();
        flown.identity = Some(career.allocate_identity());
        flown.lab_committed = false;
        career.hangar.push(flown);
        let player = career.player().unwrap().identity.unwrap();
        crate::personnel::assign(&mut career, player, kept).unwrap();
        career.crew.push(person_from_authored(
            "pilot1",
            source.person("pilot1").unwrap(),
        ));
        novice_reset(&mut career);
        assert_eq!(career.hangar.len(), 1);
        assert_eq!(career.hangar[0].identity, Some(kept));
        assert_eq!(career.hangar[0].assigned_crew, None);
        assert_eq!(career.crew.len(), 1);
        assert!(career.crew[0].is_player);
        assert_eq!(career.crew[0].assigned_mech, None);
    }

    /// The novice issue hands a definition's offered lists over whole: the
    /// Mechs uncrewed with fresh identities, the crew hired, the items
    /// appended. A second issue replaces every Mech the lab has not
    /// committed, takes the seat with it, and adds to the inventory.
    #[test]
    fn the_novice_issue_hands_over_the_offered_lists() {
        let source = source();
        let (mut career, _) = start_career(Mode::Mercenary, "s", "u", "p", &source).unwrap();
        let mut camp = load_definition("CAMP", &source).unwrap();
        issue_novice(&mut career, &mut camp.offered);
        assert!(camp.offered.mechs.is_empty());
        assert!(camp.offered.items.is_empty());
        assert!(camp.offered.crew.is_empty());
        assert_eq!(camp.offered.support.len(), 1, "support is not issued");
        assert_eq!(career.hangar.len(), 1);
        assert_eq!(career.hangar[0].designation, "Urb00std");
        assert_eq!(career.hangar[0].assigned_crew, None);
        assert_eq!(career.inventory.len(), 5);
        assert_eq!(career.crew.len(), 2);
        assert_eq!(career.balance, 0, "nothing is charged");
        let player = career.player().unwrap().identity.unwrap();
        let player_mech = career.hangar[0].identity.unwrap();
        crate::personnel::assign(&mut career, player, player_mech).unwrap();

        let mut again = load_definition("CAMP", &source).unwrap();
        issue_novice(&mut career, &mut again.offered);
        assert_eq!(career.hangar.len(), 1, "the uncommitted Mech is replaced");
        assert_ne!(career.hangar[0].identity, Some(player_mech));
        assert_eq!(career.player().unwrap().assigned_mech, None);
        assert_eq!(career.inventory.len(), 10, "items accumulate");

        career.hangar[0].lab_committed = true;
        let committed = career.hangar[0].identity;
        let mut third = load_definition("CAMP", &source).unwrap();
        issue_novice(&mut career, &mut third.offered);
        assert_eq!(career.hangar.len(), 2);
        assert_eq!(career.hangar[0].identity, committed);
        assert!(!career.hangar[1].lab_committed);
    }

    /// The dropship's load in mode 0: the list the last outcome selects,
    /// its first entry, and nothing for an empty list or `DEATH`.
    #[test]
    fn the_novice_dropship_loads_the_selected_lists_first_entry() {
        let source = source();
        let (_, mut contract) = start_career(Mode::Mercenary, "s", "u", "p", &source).unwrap();
        contract.success_successors = vec!["Novice1".into(), "other".into()];
        contract.failure_successors = vec!["DEATH".into()];
        contract.last_mission_success = true;
        assert_eq!(novice_dropship_definition(&contract), Some("Novice1"));
        contract.last_mission_success = false;
        assert_eq!(novice_dropship_definition(&contract), None);
        contract.failure_successors.clear();
        assert_eq!(novice_dropship_definition(&contract), None);
    }
}
