//! **`--make-checklist-saves`: careers part-way through the campaign, one per
//! part of the flight checklist.**
//!
//! A new career spends its first half-hour on training contracts with one
//! Mech and nobody to hire, and most of the checklist needs a lance, a board
//! with a random offer on it, or a linear chain about to end. This plays the
//! careers forward through the shell's own methods and saves them where the
//! client looks, so a flight starts at the thing being checked.
//!
//! # Played, not written
//!
//! Every step is a method a screen calls: found, accept, depart, launch,
//! return, continue, hire, buy, assign. Each mission comes back as a success
//! built from **the scene's own objective table**, the player group's visible
//! records with their authored result kinds, as the career walk in
//! `career_tests.rs` does. So the pay, the dispatches, the salvage and the
//! debrief records are the campaign engine's own. Nothing writes the save
//! format by hand.
//!
//! **Two things are set rather than earned.** The first is the Mechs' money.
//! Offered Mechs cost 3 to 8 million C-bills, and the career has earned about
//! 1.8 million by the stop board. So each Mech is bought through BUY on a
//! grant of exactly its price, and the balance left is what the contracts
//! earned.
//!
//! The second is the random offer's seed. The board seeds its random offer
//! from the clock, so the kind of mission is luck. The two Commander saves
//! differ only in that offer. Each is regenerated through
//! `random_contract::generate`, as the board does, with the first seed from 1
//! that makes a Defend mission or a Reconnaissance one.
//!
//! # The saves
//!
//! - `checklist-defend` and `checklist-recon`: a Commander career at the
//!   board that offers `Mcc1Cam1`, whose briefing names the company's
//!   DropShip. Three pilots are hired and two are seated, in Mechs of one
//!   tonnage. The hangar holds four Mechs, so the third pilot can be seated
//!   on Personnel, and the board still offers two pilots to hire. The random
//!   offer is Defend in one save and Reconnaissance in the other.
//! - `checklist-sig2`: the same career carried on to `sig2cam1`, deployed. Its
//!   scene is one of the four with their own player roster.
//! - `checklist-starport`: the same career docked at the board after
//!   `sig3cam1`, in 3049: the first Starport that offers support staff and
//!   sells the heat-sink, endo steel and ferro-fibrous kits, with a balance
//!   earned by the contracts that affords an XL engine and both armour
//!   refits. Its story contract, `Wol1Cam1`, allows salvage on every mission.
//!   For the refit flight (M4/M5) and support staff and salvage (M6).
//! - `checklist-finale`: the same career on `lut4cam1`, the story's last
//!   contract, one flight from the ending movie, the choice between free play
//!   and retirement, and free play's own board (M7 and random breadth).
//! - `checklist-linear`: a Mercenary career deployed on `Novice3`, the player
//!   seated. One mission within the chain, then `Novice4`, the chain's end.
//!
//! # The owner's saves are not touched
//!
//! Founding, departing and settling all write the autosave. The walk runs in
//! a scratch directory and is verified there, launching each save once. Only
//! the `checklist-*` files are copied into `MERCS_SAVES`. Running it again
//! replaces them and nothing else.

use crate::campaign::{data_dir, env_path};
use mercs_assets::mission_runtime as assembly;
use mercs_campaign::career::{ItemClass, Mode};
use mercs_campaign::progression::ResourceSource;
use mercs_campaign::random_contract;
use mercs_formats::mtbl::{ObjectiveRequirement, ObjectiveVisibility};
use mercs_shell::saves::SaveStore;
use mercs_shell::shell::{MissionReturn, PILOT_ALIVE};
use mercs_shell::{Archive, Effect, Screen, Shell, Tab};
use mercs_sim::result::{CareerHandoff, MissionResult};
use std::collections::BTreeMap;

/// The board the Commander saves stand at: its story offer's briefing,
/// `mcc1brf1`, names the company's DropShip (checklist A6).
const COMMANDER_BOARD: &str = "Mcc1Cam1";
/// The Commander career's second stop, deployed: `sig2scn1` has its own
/// player roster and an escort the lance forms up behind (A2 and A7).
const OWN_ROSTER_CONTRACT: &str = "sig2cam1";
/// The linear save's contract: one mission inside the chain, then Novice4 ends
/// it (A5).
const LINEAR_CONTRACT: &str = "Novice3";
/// The market's refit kits: endo steel and ferro-fibrous armour, the two the
/// checklist's refit flight needs and only later boards sell.
const ENDO_KIT: i32 = 8;
const FERRO_KIT: i32 = 7;
/// The story's last contract. Flying it plays the ending movie and offers
/// the choice between free play and retirement.
const FINALE_CONTRACT: &str = "lut4cam1";
/// Hired pilots: two seated, one left for Personnel. Three is the lance cap
/// the checklist asks about in A7.
const PILOTS: usize = 3;
/// Contracts the walk may fly before it gives up looking for a stop.
const HOPS: usize = 60;

pub fn make_checklist_saves(bytes: Vec<u8>, path: &str) {
    let archive = match Archive::open(bytes) {
        Ok(archive) => crate::campaign::bind_random_catalog(archive, path),
        Err(error) => {
            println!("checklist: the archive could not be indexed: {error}");
            return;
        }
    };
    if archive.random_catalog().is_none() {
        println!("checklist: the random catalog is missing; MW2SHELL.DLL must sit beside MW2.PRJ");
        return;
    }
    let walk = Walk {
        archive: &archive,
        resources: assembly::bwd_resources(archive.bytes()),
    };
    let destination = SaveStore::new(SaveStore::root_from(env_path("MERCS_SAVES"), data_dir()));
    let work = SaveStore::new(
        std::env::temp_dir().join(format!("mercs-checklist-{}", std::process::id())),
    );
    let _ = std::fs::remove_dir_all(work.root());

    let result = walk
        .commander(&work)
        .and_then(|mut slots| {
            slots.extend(walk.linear(&work)?);
            Ok(slots)
        })
        .and_then(|slots| {
            for slot in &slots {
                walk.verify(&work, slot)?;
            }
            Ok(slots)
        });
    match result {
        Ok(slots) => {
            for slot in &slots {
                let to = destination.path_of(slot);
                if let Err(error) = std::fs::create_dir_all(destination.root())
                    .and_then(|()| std::fs::copy(work.path_of(slot), &to))
                {
                    println!("checklist: {} could not be written: {error}", to.display());
                    break;
                }
                println!("checklist: wrote {}", to.display());
            }
        }
        Err(error) => println!("checklist: stopped: {error}"),
    }
    let _ = std::fs::remove_dir_all(work.root());
}

/// **The `checklist-defend` career, unsaved**: a Commander company at the
/// `Mcc1Cam1` board with three pilots hired, two seated, and a Mech free for
/// the third. For a test that wants the owner's lance without the owner's
/// save file. `work` takes the autosaves the walk writes.
#[cfg(test)]
pub(crate) fn commander_lance(archive: &Archive, work: &SaveStore) -> Result<Shell, String> {
    Walk {
        archive,
        resources: assembly::bwd_resources(archive.bytes()),
    }
    .commander_lance(work)
}

/// **The `checklist-starport` career, saved as `slot` in `work`**: the
/// Commander company docked at the Starport after `sig3cam1`, `Wol1Cam1`
/// offered. For a test that wants the owner's `Before_Mission` without his
/// save file (the archive suite has none).
#[cfg(test)]
pub(crate) fn starport_career(
    archive: &Archive,
    work: &SaveStore,
    slot: &str,
) -> Result<Shell, String> {
    let walk = Walk {
        archive,
        resources: assembly::bwd_resources(archive.bytes()),
    };
    let mut shell = walk.commander_lance(work)?;
    walk.fly_until(&mut shell, at_the_starport)?;
    save(&mut shell, slot)?;
    Ok(shell)
}

/// **A career docked at its board, taken to the story contract's briefing**
/// with the player seated, as the walk does before each mission (what the
/// owner's `Before_Mission_Assault` already was when he saved it).
#[cfg(test)]
pub(crate) fn to_the_story_briefing(archive: &Archive, shell: &mut Shell) -> Result<(), String> {
    let story = shell
        .contract
        .as_ref()
        .and_then(|c| c.offers.iter().position(|o| !o.random && o.launchable))
        .ok_or("the board has no launchable story offer")?;
    shell.select_offer(story);
    to_briefing(shell, archive);
    seat_the_player(shell)
}

/// The first Starport that offers support staff and sells the endo steel and
/// ferro-fibrous kits.
fn at_the_starport(shell: &Shell) -> bool {
    !shell.deployed()
        && shell.contract.as_ref().is_some_and(|c| {
            c.board_open
                && !c.offered.support.is_empty()
                && [ENDO_KIT, FERRO_KIT].iter().all(|kit| {
                    c.offered.items.iter().any(|item| {
                        item.class == ItemClass::Equipment && item.catalog_index == *kit
                    })
                })
        })
}

struct Walk<'a> {
    archive: &'a Archive,
    resources: BTreeMap<String, Vec<u8>>,
}

impl Walk<'_> {
    /// The Commander career: to the `Mcc1Cam1` board with a lance, saved
    /// twice with its random offer pinned, then on to `sig2cam1`.
    fn commander(&self, work: &SaveStore) -> Result<Vec<String>, String> {
        let mut shell = self.commander_lance(work)?;
        let mut slots = Vec::new();
        for (slot, task) in [
            ("checklist-defend", "Defend"),
            ("checklist-recon", "Reconnaissance"),
        ] {
            let seed = self.pin_random_offer(&mut shell, task)?;
            println!("checklist: {slot}: the random offer is {task}, seed {seed}");
            save(&mut shell, slot)?;
            slots.push(slot.to_owned());
        }
        self.fly_until(&mut shell, |shell| {
            shell.deployed()
                && shell
                    .contract
                    .as_ref()
                    .is_some_and(|c| c.definition.eq_ignore_ascii_case(OWN_ROSTER_CONTRACT))
        })?;
        save(&mut shell, "checklist-sig2")?;
        slots.push("checklist-sig2".to_owned());

        // On to the first Starport that both offers support staff and sells
        // the endo steel and ferro-fibrous kits, which only boards from 3049
        // on carry. It is the board after `sig3cam1`, and its story contract,
        // `Wol1Cam1`, allows salvage on every mission.
        self.fly_until(&mut shell, at_the_starport)?;
        save(&mut shell, "checklist-starport")?;
        slots.push("checklist-starport".to_owned());

        // On to the finale, standing on it: one flight from the story's end.
        self.fly_until(&mut shell, |shell| {
            shell
                .contract
                .as_ref()
                .is_some_and(|c| c.definition.eq_ignore_ascii_case(FINALE_CONTRACT))
                && shell.screen == Screen::Bridge
        })?;
        save(&mut shell, "checklist-finale")?;
        slots.push("checklist-finale".to_owned());
        Ok(slots)
    }

    /// Found, fly to the `Mcc1Cam1` board, hire, buy and seat.
    fn commander_lance(&self, work: &SaveStore) -> Result<Shell, String> {
        let mut shell = self.found(work, Mode::MercenaryCommander, "Checklist Lance")?;
        self.fly_until(&mut shell, |shell| {
            shell.contract.as_ref().is_some_and(|c| {
                c.board_open && c.offers.iter().any(|o| o.definition == COMMANDER_BOARD)
            }) && !shell.deployed()
        })?;
        self.hire(&mut shell)?;
        if hired(&shell) < PILOTS {
            return Err(format!("only {} pilots were on offer", hired(&shell)));
        }
        self.buy_and_seat(&mut shell)?;
        Ok(shell)
    }

    /// The linear career: deployed on Novice3, the player in a Mech.
    fn linear(&self, work: &SaveStore) -> Result<Vec<String>, String> {
        let mut shell = self.found(work, Mode::Mercenary, "Checklist Novice")?;
        self.fly_until(&mut shell, |shell| {
            shell.deployed()
                && shell
                    .contract
                    .as_ref()
                    .is_some_and(|c| c.definition.eq_ignore_ascii_case(LINEAR_CONTRACT))
        })?;
        seat_the_player(&mut shell)?;
        save(&mut shell, "checklist-linear")?;
        // Past the save, in the scratch directory only: where the chain ends,
        // since the checklist tells the owner to expect it after Novice4.
        for _ in 0..2 {
            let flown = self.fly(&mut shell)?;
            let career = shell.career.as_ref().unwrap();
            println!(
                "checklist: checklist-linear, flying on: after {flown} the player is {}, \
                 the hangar holds {:?}",
                if career.player().unwrap().assigned_mech.is_some() {
                    "seated"
                } else {
                    "unseated"
                },
                career
                    .hangar
                    .iter()
                    .map(|m| m.designation.as_str())
                    .collect::<Vec<_>>()
            );
        }
        Ok(vec!["checklist-linear".to_owned()])
    }

    fn found(&self, work: &SaveStore, mode: Mode, unit: &str) -> Result<Shell, String> {
        let mut shell = Shell::new(work.clone());
        shell.new_career();
        shell.form.mode = mode;
        shell.form.unit_name = unit.into();
        shell.form.player_name = "Kell".into();
        if !matches!(shell.found_company(self.archive), Effect::Saved(_)) {
            return Err(format!("{unit} would not be founded: {:?}", shell.notice));
        }
        finish_cinematics(&mut shell);
        Ok(shell)
    }

    /// Fly the story's successes until `stop` holds, and print the path.
    fn fly_until(&self, shell: &mut Shell, stop: impl Fn(&Shell) -> bool) -> Result<(), String> {
        let mut path = Vec::new();
        for _ in 0..HOPS {
            if stop(shell) {
                println!("checklist: flew {}", path.join(" > "));
                return Ok(());
            }
            path.push(self.fly(shell)?);
        }
        Err(format!(
            "no stop after {HOPS} contracts: {}",
            path.join(" > ")
        ))
    }

    /// One mission of whatever the shell holds, taking the story offer on an
    /// open board, returned as a success with no damage.
    fn fly(&self, shell: &mut Shell) -> Result<String, String> {
        if shell.contract.as_ref().is_some_and(|c| c.board_open) && !shell.deployed() {
            if shell.career.as_ref().unwrap().mode == Mode::MercenaryCommander {
                self.hire(shell)?;
            }
            let story = shell
                .contract
                .as_ref()
                .and_then(|c| c.offers.iter().position(|o| !o.random && o.launchable))
                .ok_or("the board has no launchable story offer")?;
            shell.select_offer(story);
        }
        to_briefing(shell, self.archive);
        seat_the_player(shell)?;
        let Effect::Launch(launch) = shell.launch() else {
            return Err(format!("no launch: {:?}", shell.notice));
        };
        let definition = shell.contract.as_ref().unwrap().definition.clone();
        shell.mission_returned(MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: Vec::new(),
            recovery: Vec::new(),
            result: scene_result(&self.resources, &launch.scene, true),
            handoff: CareerHandoff {
                status: PILOT_ALIVE,
                kills_first: 2,
                kills_second: 0,
            },
            damage: Vec::new(),
        });
        if shell.screen != Screen::Debrief {
            return Err(format!("{definition} did not settle: {:?}", shell.notice));
        }
        shell.continue_from_debrief(self.archive);
        finish_cinematics(shell);
        while shell.screen == Screen::Salvage {
            shell.accept_salvage_leaving_the_rest();
            shell.continue_from_debrief(self.archive);
            finish_cinematics(shell);
        }
        Ok(definition)
    }

    /// Hire from the board, through the Personnel screen, until the company
    /// has `PILOTS` besides the commander or the board has nobody left.
    fn hire(&self, shell: &mut Shell) -> Result<(), String> {
        shell.select_tab(Tab::Personnel);
        while hired(shell) < PILOTS
            && shell
                .contract
                .as_ref()
                .is_some_and(|c| !c.offered.crew.is_empty())
        {
            let before = hired(shell);
            shell.hire_crew(0);
            if hired(shell) == before {
                return Err(format!("the hire was refused: {:?}", shell.notice));
            }
            let person = shell.career.as_ref().unwrap().crew.last().unwrap();
            println!(
                "checklist: hired {} ({:?}), salary {}",
                person.name, person.attributes, person.salary
            );
        }
        Ok(())
    }

    /// Buy a Mech for each hired pilot through the Hangar's BUY, then seat all
    /// but the last pilot. The two seated pilots get Mechs of one tonnage, so
    /// what differs between them in flight is the pilot (checklist A1). Each
    /// purchase is funded by a grant of its price; see the header.
    fn buy_and_seat(&self, shell: &mut Shell) -> Result<(), String> {
        shell.select_tab(Tab::Hangar);
        let year = shell.contract.as_ref().unwrap().campaign_year;
        let mut offered: Vec<(i32, String)> = shell
            .contract
            .as_ref()
            .unwrap()
            .offered
            .mechs
            .iter()
            .map(|m| (m.config.tonnage, m.designation.clone()))
            .collect();
        offered.sort_by(|a, b| b.cmp(a));
        // The heaviest tonnage offered twice, then the heaviest Mech no
        // heavier than that pair.
        let pair = offered
            .windows(2)
            .position(|w| w[0].0 == w[1].0)
            .ok_or("the board offers no two Mechs of one tonnage")?;
        let mut picks = vec![offered[pair].1.clone(), offered[pair + 1].1.clone()];
        picks.extend(
            offered
                .iter()
                .find(|(tons, name)| *tons <= offered[pair].0 && !picks.contains(name))
                .map(|(_, name)| name.clone()),
        );
        let mut bought = Vec::new();
        for name in picks.iter().take(PILOTS) {
            let contract = shell.contract.as_ref().unwrap();
            let index = contract
                .offered
                .mechs
                .iter()
                .position(|m| &m.designation == name)
                .unwrap();
            let price = mercs_campaign::lab::bay_price(&contract.offered.mechs[index], year);
            let earned = shell.career.as_ref().unwrap().balance;
            shell.career.as_mut().unwrap().balance = earned + price;
            shell.buy_mech(index);
            let career = shell.career.as_ref().unwrap();
            if career.balance != earned {
                return Err(format!("the bay refused {name}: {:?}", shell.notice));
            }
            println!("checklist: bought {name} for {price} on a grant of the same");
            bought.push(career.hangar.last().unwrap().identity.unwrap());
        }
        if bought.len() < PILOTS {
            return Err(format!("only {} Mechs could be chosen", bought.len()));
        }
        shell.select_tab(Tab::Personnel);
        let pilots: Vec<_> = shell
            .career
            .as_ref()
            .unwrap()
            .crew
            .iter()
            .filter(|p| !p.is_player)
            .filter_map(|p| p.identity)
            .collect();
        for (&person, &mech) in pilots.iter().zip(&bought).take(PILOTS - 1) {
            shell.assign(person, mech);
            let seated = shell
                .career
                .as_ref()
                .unwrap()
                .crew
                .iter()
                .any(|p| p.identity == Some(person) && p.assigned_mech == Some(mech));
            if !seated {
                return Err(format!("the assignment was refused: {:?}", shell.notice));
            }
        }
        Ok(())
    }

    /// Regenerate the board's random offer from the first seed that makes a
    /// `task` mission, as the board's own generator would with that seed.
    fn pin_random_offer(&self, shell: &mut Shell, task: &str) -> Result<u32, String> {
        let contract = shell.contract.as_mut().ok_or("no contract")?;
        let year = contract.campaign_year;
        let offer = contract
            .offers
            .iter_mut()
            .find(|o| o.random)
            .ok_or("the board has no random offer")?;
        for seed in 1..10_000 {
            let Ok(generated) =
                random_contract::generate(&offer.definition, year, seed, self.archive)
            else {
                continue;
            };
            if generated.briefing.starts_with(task) {
                offer.faction.clone_from(&generated.faction);
                offer.generated = Some(generated);
                offer.generation_error = None;
                offer.launchable = true;
                return Ok(seed);
            }
        }
        Err(format!("no seed below 10000 makes a {task} mission"))
    }

    /// Load `slot` into a fresh shell and take it to a launch: the random
    /// offer where there is one, otherwise whatever the save holds.
    fn verify(&self, work: &SaveStore, slot: &str) -> Result<(), String> {
        let mut shell = Shell::new(work.clone());
        shell.install(work.load(slot).map_err(|e| format!("{slot}: {e}"))?);
        let career = shell.career.as_ref().unwrap();
        let summary = format!(
            "{slot}: {} on {}, {} C-bills, {} Mechs, {} crew ({} seated), {} missions flown",
            career.unit_name,
            shell.contract.as_ref().unwrap().definition,
            career.balance,
            career.hangar.len(),
            career.crew.len() - 1,
            career
                .crew
                .iter()
                .filter(|p| !p.is_player && p.assigned_mech.is_some())
                .count(),
            career.records.missions_flown,
        );
        if let Some(offer) = shell
            .contract
            .as_ref()
            .and_then(|c| c.offers.iter().position(|o| o.random))
        {
            shell.select_offer(offer);
        }
        to_briefing(&mut shell, self.archive);
        let Effect::Launch(launch) = shell.launch() else {
            return Err(format!("{slot} would not launch: {:?}", shell.notice));
        };
        let briefing = shell
            .contract
            .as_ref()
            .and_then(|c| c.generated.as_ref())
            .map(|g| format!(", {}", g.briefing.lines().next().unwrap_or_default()))
            .unwrap_or_default();
        println!(
            "checklist: {summary}; launches {} as {} with {:?}{briefing}",
            launch.scene,
            launch.player.mech.designation,
            launch
                .lance
                .iter()
                .map(|seat| format!("{} in {}", seat.person_name, seat.mech.designation))
                .collect::<Vec<_>>()
        );
        Ok(())
    }
}

fn hired(shell: &Shell) -> usize {
    shell
        .career
        .as_ref()
        .map_or(0, |c| c.crew.iter().filter(|p| !p.is_player).count())
}

/// The duty roster, as a linear pilot uses it: the player takes the first
/// Mech nobody sits in. Commander careers keep their seat and pass through.
fn seat_the_player(shell: &mut Shell) -> Result<(), String> {
    let career = shell.career.as_ref().unwrap();
    let player = career.player().ok_or("no player record")?;
    if player.assigned_mech.is_some() {
        return Ok(());
    }
    let person = player.identity.unwrap();
    let mech = career
        .hangar
        .iter()
        .find(|m| m.assigned_crew.is_none())
        .and_then(|m| m.identity)
        .ok_or("no free Mech for the player")?;
    shell.assign(person, mech);
    if shell
        .career
        .as_ref()
        .unwrap()
        .player()
        .unwrap()
        .assigned_mech
        == Some(mech)
    {
        Ok(())
    } else {
        Err(format!("the player was not seated: {:?}", shell.notice))
    }
}

fn save(shell: &mut Shell, slot: &str) -> Result<(), String> {
    shell.select_tab(Tab::Contracts);
    shell.set_slot_name(slot);
    match shell.save_here() {
        Effect::Saved(_) => Ok(()),
        other => Err(format!("{slot} was refused: {other:?} {:?}", shell.notice)),
    }
}

fn to_briefing(shell: &mut Shell, source: &Archive) {
    shell.select_tab(Tab::Contracts);
    if shell.contract_to_choose() {
        shell.select_offer(0);
    }
    shell.accept_offer(source);
    if shell.screen == Screen::Departure {
        shell.depart(source);
        shell.finish_takeoff();
        shell.accept_offer(source);
    }
}

fn finish_cinematics(shell: &mut Shell) {
    for _ in 0..8 {
        if shell.cinematic().is_none() {
            return;
        }
        shell.finish_cinematic();
    }
}

/// The result a flight of `scene` returns: the player group's visible
/// records, as `MissionResult::from_star` emits them, with their authored
/// result kinds.
pub(crate) fn scene_result(
    resources: &BTreeMap<String, Vec<u8>>,
    scene: &str,
    succeed: bool,
) -> MissionResult {
    let closure = assembly::closure_of(resources, scene);
    let tables = assembly::mission_tables(&closure);
    let table = tables
        .iter()
        .find(|t| t.group_index == 0)
        .or(tables.first());
    let objectives = table
        .map(|t| {
            t.records
                .iter()
                .filter(|r| r.visibility == ObjectiveVisibility::Visible)
                .map(|r| {
                    let mandatory = r.requirement == ObjectiveRequirement::Mandatory;
                    mercs_sim::result::ObjectiveResult {
                        succeeded: succeed || !mandatory,
                        kind: r.result_kind,
                        unknown_08: -1,
                        elapsed_seconds: 120,
                        mandatory,
                        description: r.description.clone(),
                    }
                })
                .collect()
        })
        .unwrap_or_default();
    MissionResult {
        tag: *b"MRES",
        outcome_code: if succeed {
            mercs_sim::result::OUTCOME_SUCCESS
        } else {
            3
        },
        unknown_08: -1,
        unknown_0c: -1,
        objectives,
    }
}
