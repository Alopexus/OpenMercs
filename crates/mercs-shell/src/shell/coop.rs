//! **The co-op settlement** (ADR 0222 §9): single player's settlement,
//! unedited, with a co-op step around it. Every player is restored; a
//! player's Mech (the commander's included) is lost when its centre torso
//! is zeroed and comes home otherwise; the career's AI lance mates keep
//! single player's rule.
use super::*;
use mercs_campaign::coop::{self as rules, Fate, PlayerKey};

/// A player who flew a co-op mission, by key, with their kills in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoopFlown {
    pub key: PlayerKey,
    pub kills: u32,
}

/// A player's seat in the mission: their Mech, and their crew record (`None`
/// for the commander).
struct Seat {
    mech: Identity,
    crew: Option<Identity>,
}

/// The configuration a launched Mech comes home in, as single player's
/// write-back makes it.
fn coming_home(mech: &Mech, damage: &MechDamage) -> MekConfig {
    match &damage.configuration {
        Some(configuration) => configuration.clone(),
        None => {
            let mut config = mech.config.clone();
            apply_damage(&mut config, &damage.sections);
            config
        }
    }
}

impl Shell {
    /// The guest sees the commander's orders page without the private journal.
    pub fn coop_briefing(&self, archive: &[u8]) -> Option<(String, String)> {
        let contract = self.contract.as_ref()?;
        let names = authored::Names {
            player: &self.player_name(),
            company: &self.company_name(),
        };
        let orders = contract
            .generated
            .as_ref()
            .map(|g| g.briefing.clone())
            .or_else(|| {
                super::briefing_orders(contract, |name| crate::archive::orders_from(archive, name))
            });
        let page = match orders {
            Some(raw) => authored::briefing(&raw, names).0,
            None => authored::layout(
                &proofread::correct(&contract.definition, Field::Body, &contract.body_text),
                names,
            ),
        };
        Some((contract.scenario.clone(), authored::plain(&page)))
    }

    /// How many AI lancemates the contract's mission takes (ADR 0330), read
    /// from the lobby's archive.
    #[must_use]
    pub fn coop_lancemates(&self, archive: &[u8]) -> usize {
        let scene = self
            .contract
            .as_ref()
            .filter(|c| c.generated.is_none())
            .map(|c| &c.scenario);
        scene.map_or(lance_limit::LANCE, |scene| {
            lance_limit::lancemates(crate::archive::starmate_limit_from(archive, scene))
        })
    }

    /// **The briefing's lance while the commander hosts**: who
    /// [`Shell::coop_launch`] would seat with the `connected` players, and
    /// what the mission's limit leaves behind.
    #[must_use]
    pub fn coop_lance(
        &self,
        connected: &[PlayerKey],
        loan: Option<&Mech>,
        source: &impl ResourceSource,
    ) -> (Vec<LanceLine>, Option<String>) {
        let (Some(career), Some(contract)) = (&self.career, &self.contract) else {
            return Default::default();
        };
        let lancemates = if self.deployed() {
            lance_limit::of(contract, source)
        } else {
            lance_limit::LANCE
        };
        let supplied = Self::coop_supplies_craft(&contract.scenario);
        let flying = places(career, connected, supplied, loan, lancemates);
        let staying: Vec<&str> = ai_mates(career)
            .map(|(_, person, _)| person)
            .filter(|person| !flying.iter().any(|(_, p, _)| std::ptr::eq(*p, *person)))
            .map(|person| person.name.as_str())
            .collect();
        let mut line = lance_limit::line(lancemates, &staying);
        if let Some(line) = &mut line {
            line.push_str(" Other players always fly.");
        }
        let lines = career
            .player()
            .map(|person| (person, None))
            .into_iter()
            .chain(flying.iter().map(|(_, person, mech)| (*person, *mech)))
            .enumerate()
            .map(|(slot, (person, mech))| {
                let mut line = lance_line(career, person, slot);
                if let Some(mech) = mech.filter(|m| rules::is_loan(m)) {
                    line.mech = Some(format!("{} (on loan)", rules::LOAN_NAME));
                    line.tonnage = mech.config.tonnage;
                }
                line
            })
            .collect();
        (lines, line)
    }

    /// Only the two contract-supplied missions accept unassigned guests.
    #[must_use]
    pub fn coop_supplies_craft(scene: &str) -> bool {
        ["sig2scn1", "sig4scn1"]
            .iter()
            .any(|s| scene.eq_ignore_ascii_case(s))
    }

    /// **A co-op mission is over** (ADR 0222 §9): the commander's handoff
    /// settled as alive (no ejection or death movie, no career's end), each
    /// player who flew detached from a destroyed Mech so the recovered
    /// cleanup takes no crew with it, single player's settlement, then each
    /// player's Mech lost or brought home by its centre torso, the players'
    /// missions and kills recorded, and the autosave written again.
    ///
    /// Called off (`coop_called_off`), there is nothing to settle.
    pub fn coop_mission_returned(
        &mut self,
        mut returned: MissionReturn,
        flown: &[CoopFlown],
    ) -> Effect {
        if self.cinematic.is_some()
            || self.progression_pending()
            || !self.contract.as_ref().is_some_and(|c| c.mission_pending)
        {
            return self.refuse("No unsettled mission is awaiting this result.");
        }
        let Some(career) = self.career.as_mut() else {
            return self.refuse("No career is open.");
        };
        returned.handoff.status = PILOT_ALIVE;
        let mut seats = Vec::new();
        if let Some(mech) = career.player().and_then(|p| p.assigned_mech) {
            seats.push(Seat { mech, crew: None });
        }
        for player in flown {
            if let (Some(crew), Some(mech)) = (
                rules::crew_of(career, &player.key),
                rules::mech_of(career, &player.key),
            ) {
                seats.push(Seat {
                    mech,
                    crew: Some(crew),
                });
            }
        }
        let mut detached = Vec::new();
        for seat in &seats {
            let Some(crew) = seat.crew else { continue };
            let destroyed = career
                .hangar
                .iter()
                .find(|m| m.identity == Some(seat.mech))
                .zip(returned.damage.iter().find(|d| d.identity == seat.mech))
                .is_some_and(|(mech, damage)| {
                    settlement::mech_destroyed(&coming_home(mech, damage))
                });
            if destroyed {
                personnel::unassign(career, crew);
                detached.push((crew, seat.mech));
            }
        }
        let settled = self.settle_mission_return(returned);
        if !matches!(settled, Effect::Saved(_)) {
            return settled;
        }
        let Some(career) = self.career.as_mut() else {
            return settled;
        };
        let mut lost = Vec::new();
        for seat in &seats {
            let Some(index) = career
                .hangar
                .iter()
                .position(|m| m.identity == Some(seat.mech))
            else {
                continue;
            };
            if rules::fate(&career.hangar[index].config) == Fate::Lost {
                let name = career.mech_name(&career.hangar[index]);
                career.hangar.remove(index);
                for person in &mut career.crew {
                    if person.assigned_mech == Some(seat.mech) {
                        person.assigned_mech = None;
                    }
                }
                lost.push((seat.mech, name));
            } else if let Some(&(crew, mech)) = detached.iter().find(|(_, m)| *m == seat.mech) {
                let _ = personnel::assign(career, crew, mech);
            }
        }
        for player in flown {
            let _ = rules::record_mission(career, &player.key, player.kills);
        }
        if let Some(debrief) = self.debrief.as_mut() {
            for (id, name) in lost {
                debrief.settlement.cleanup.mechs_lost.push(id);
                debrief.mechs_lost.push(name);
            }
        }
        match self.write_slot(AUTOSAVE) {
            Ok(path) => Effect::Saved(path),
            Err(notice) => self.refuse(notice),
        }
    }

    /// **A player's refit, judged by the commander's shell** (ADR 0222 §5):
    /// only when the Mechlab's service is open to the company, no mission is
    /// in flight, and the commander has no Mechlab work of his own open (his
    /// draft holds a copy of the inventory, which his accept would write back
    /// over the player's); then the campaign's rule. Returns the cost.
    pub fn coop_refit(
        &mut self,
        key: &PlayerKey,
        edits: &[rules::LabEdit],
    ) -> Result<i32, CoopRefitRefusal> {
        // Weapon groups alone are open where a refit is shut, as in the
        // commander's own lab ([`Shell::groups_only`]).
        let groups_only =
            self.groups_only() && !edits.is_empty() && edits.iter().all(|e| e.sets_groups());
        if let Some(reason) = self.customise_refusal().filter(|_| !groups_only) {
            return Err(CoopRefitRefusal::Service(reason));
        }
        if self.contract.as_ref().is_some_and(|c| c.mission_pending) {
            return Err(CoopRefitRefusal::MissionInFlight);
        }
        if self.lab_working.is_some() {
            return Err(CoopRefitRefusal::CommanderInLab);
        }
        let career = self.career.as_mut().ok_or(CoopRefitRefusal::NoCareer)?;
        if groups_only {
            return rules::judge_groups(career, key, edits)
                .map(|()| 0)
                .map_err(CoopRefitRefusal::Rule);
        }
        rules::judge_refit(career, key, edits).map_err(CoopRefitRefusal::Rule)
    }

    /// Whether a player's refit may be sent now: [`Self::coop_refit`]'s
    /// gates before the campaign's rule, for the lobby to show.
    #[must_use]
    pub fn coop_refits_open(&self) -> bool {
        self.career.is_some()
            && self.service_refusal(Service::Customise).is_none()
            && !self.contract.as_ref().is_some_and(|c| c.mission_pending)
            && self.lab_working.is_none()
    }

    /// **Whether the company has an aerotech pilot a co-op mission leaves
    /// behind** (`RULE` 149): he flies in single player alone so far.
    #[must_use]
    pub fn aerotech_stays_in_coop(&self) -> bool {
        self.ruleset.rules.hired_fighter == mercs_campaign::ruleset::HiredFighter::Flown
            && self.career.as_ref().is_some_and(|c| !c.support.is_empty())
    }

    /// **The co-op launch** (ADR 0222 §7): single player's [`Launch`] with its
    /// lance filled first by the `connected` players who have a Mech, in the
    /// roster's order (including unassigned guests when the scene supplies
    /// their craft), then by the career's AI lance mates in crew order, up
    /// to three; and which lance places people fly. A player who is not
    /// connected flies nothing, and their Mech stays home. The same gates
    /// and the same state as [`Shell::launch`], which is not edited: with no
    /// player in the roster the launch is single player's own.
    ///
    /// A player the commander gave no Mech flies `loan`, the archive's
    /// Savannah Master ([`rules::owed_a_loan`], ADR 0332), after the players
    /// with a Mech and before the AI; `None` (an archive without one) leaves
    /// them behind. `lancemates` is how many AI mates the mission takes
    /// ([`Shell::coop_lancemates`]). The players are not counted against it
    /// and always fly.
    pub fn coop_launch(
        &mut self,
        connected: &[PlayerKey],
        loan: Option<&Mech>,
        lancemates: usize,
    ) -> Result<CoopLaunch, Effect> {
        if !self.deployed() {
            return Err(self.refuse("Depart Starport before launching a mission."));
        }
        if self.progression_pending() || self.has_salvage() {
            return Err(self.refuse("Resolve the previous mission before launching again."));
        }
        if self.lab_blocks_navigation() {
            return Err(Effect::None);
        }
        let (Some(career), Some(contract)) = (&self.career, &self.contract) else {
            return Err(self.refuse("No contract is open."));
        };
        if contract.mission_pending {
            return Err(self.refuse("A mission is already under way."));
        }
        if progression::is_random(&contract.definition) && contract.generated.is_none() {
            return Err(self.refuse("This random contract has no generated mission."));
        }
        let mut launch = match build_launch(career, contract, self.ruleset, lancemates) {
            Ok(launch) => launch,
            Err(notice) => return Err(self.refuse(notice)),
        };
        // Only these two scenes supply guest craft. The launch codec still
        // requires a complete Mech in each slot. An identity-free carrier
        // keeps an unassigned person in the roster without claiming a bay
        // Mech. seat_own_roster builds the actual craft from the archive.
        let supplied = Self::coop_supplies_craft(&launch.scene);
        let mut carrier = launch.player.mech.clone();
        carrier.identity = None;
        carrier.assigned_crew = None;
        let mut seats = Vec::new();
        launch.lance = places(career, connected, supplied, loan, lancemates)
            .into_iter()
            .enumerate()
            .map(|(index, (key, person, mech))| {
                if let Some(key) = key {
                    seats.push(CoopSeat {
                        lance_index: index,
                        key,
                    });
                }
                lance_slot(
                    career,
                    person,
                    mech.unwrap_or(&carrier).clone(),
                    index as i32 + 1,
                    launch.star_index,
                )
            })
            .collect();
        self.launched = std::iter::once(&launch.player)
            .chain(&launch.lance)
            .filter_map(|slot| slot.mech.identity)
            .collect();
        if let Some(career) = &mut self.career {
            career.deployment.launched.clone_from(&self.launched);
        }
        if let Some(contract) = &mut self.contract {
            contract.mission_pending = true;
        }
        // No aerotech pilot in co-op, and so no salary for the mission
        // (`RULE` 149).
        self.aerotech_barred = self.aerotech_stays_in_coop();
        self.screen = Screen::Mission;
        Ok(CoopLaunch { launch, seats })
    }
}

impl Shell {
    /// **The commander called his mission off** (ADR 0327): it goes back to
    /// before the launch for him and for every player, as an abort in single
    /// player does. Nothing is settled, paid, charged or counted, and the
    /// contract waits aboard the DropShip.
    pub fn coop_called_off(&mut self) -> Effect {
        if self.cinematic.is_some()
            || self.progression_pending()
            || !self.contract.as_ref().is_some_and(|c| c.mission_pending)
        {
            return self.refuse("No unsettled mission is awaiting this result.");
        }
        self.back_before_the_mission()
    }
}

/// What a player's lab says of a refit while the commander takes none.
pub const REFITS_SHUT: &str = "The commander takes no refits now. Weapon groups can still be sent.";

/// Why a player's part will not come off while the company's hold is full:
/// it is the commander's to empty, and adding a part needs no room in it.
pub const HOLD_FULL: &str =
    "The company's hold is full. The commander must sell parts before this one can come off.";

/// **A player's co-op Mechlab** (ADR 0222 §11, C12f): the state of a shell
/// made by [`Shell::coop_lab`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CoopLab {
    /// What the player's allowance has left this contract; `None` unlimited.
    pub allowance_left: Option<i32>,
    /// The edits ACCEPT kept for sending, taken once by the client.
    sent: Option<Vec<rules::LabEdit>>,
    /// BACK TO LOBBY pressed.
    leaving: bool,
    /// Opened while the commander takes no refits: the weapon groups and
    /// fire modes alone ([`Shell::coop_lab_groups_only`]).
    pub(super) groups_only: bool,
}

impl Shell {
    /// **A player's Mechlab** (ADR 0222 §11, C12f): a shell over a scratch
    /// career holding only their Mech and the company's inventory as the
    /// lobby shows them, opened at the MechLab on that Mech, its tab bar
    /// hidden. ACCEPT checks what the host will (the lab's gates, the
    /// balance, the allowance) on copies and keeps the edits made for the
    /// client to send ([`Shell::take_coop_refit`]); nothing is committed
    /// here, and its saves go to `store`, the caller's own folder, never the
    /// player's.
    #[must_use]
    pub fn coop_lab(
        store: SaveStore,
        unit_name: &str,
        balance: i32,
        mech: Mech,
        inventory: Vec<mercs_campaign::career::Item>,
        allowance_left: Option<i32>,
    ) -> Shell {
        let mut career = Career::new(
            Mode::MercenaryCommander,
            "co-op lab",
            unit_name,
            "Player",
            0,
        );
        career.balance = balance;
        career.inventory = inventory;
        career.hangar = vec![mech];
        let mut shell = Shell::new(store);
        shell.career = Some(career);
        shell.screen = Screen::MechLab;
        shell.selection.mech = 0;
        shell.lab_choosing = false;
        shell.coop_lab = Some(CoopLab {
            allowance_left,
            ..CoopLab::default()
        });
        shell.begin_mechlab();
        shell
    }

    /// **This player's lab opened while the lobby takes no refits**
    /// (aboard, between missions): it sets weapon groups and fire modes,
    /// which the commander's shell takes ([`Shell::coop_refit`]) or
    /// refuses with his reason.
    #[must_use]
    pub fn coop_lab_groups_only(mut self) -> Shell {
        if let Some(lab) = &mut self.coop_lab {
            lab.groups_only = true;
        }
        self
    }

    /// The co-op Mechlab's state, when this shell is one.
    #[must_use]
    pub fn coop_lab_state(&self) -> Option<&CoopLab> {
        self.coop_lab.as_ref()
    }

    /// Refresh the scratch career without losing the working edits. A
    /// queued acceptance used the previous funds and must be confirmed again.
    pub fn refresh_coop_funds(&mut self, balance: i32, left: Option<i32>) -> bool {
        let (Some(lab), Some(career)) = (&mut self.coop_lab, &mut self.career) else {
            return false;
        };
        if lab.allowance_left == left && career.balance == balance {
            return false;
        }
        career.balance = balance;
        lab.allowance_left = left;
        lab.sent = None;
        self.notice = Some("Refit funds changed. Review the cost before sending.".into());
        true
    }

    /// The edits ACCEPT kept, taken once.
    pub fn take_coop_refit(&mut self) -> Option<Vec<rules::LabEdit>> {
        self.coop_lab.as_mut().and_then(|l| l.sent.take())
    }

    /// BACK TO LOBBY: the client gives the player's own shell back.
    pub fn leave_coop_lab(&mut self) {
        if let Some(lab) = &mut self.coop_lab {
            lab.leaving = true;
        }
    }

    /// Whether BACK TO LOBBY was pressed.
    #[must_use]
    pub fn coop_lab_leaving(&self) -> bool {
        self.coop_lab.as_ref().is_some_and(|l| l.leaving)
    }

    /// The edits made since the working copy was made.
    #[must_use]
    pub fn lab_edits(&self) -> &[rules::LabEdit] {
        &self.lab_edits
    }

    /// ACCEPT in a co-op Mechlab: the host's own gates tried on copies, then
    /// the edits kept to be sent.
    pub(super) fn accept_coop_lab(&mut self) -> Effect {
        let (Some(career), Some(draft)) = (&self.career, &self.lab_working) else {
            return self.refuse("There is no working Mech.");
        };
        if draft.distribution.is_some() {
            return self.refuse(lab::EditRefusal::IncompleteRefit.message());
        }
        if !draft.mech.pending_change || self.lab_edits.is_empty() {
            return self.refuse("Nothing to send: the Mech is as the lobby gave it.");
        }
        let Some(owned) = career.hangar.first() else {
            return self.refuse("There is no working Mech.");
        };
        let cost = lab::customisation_cost(&draft.mech.config, &owned.config);
        if let Some(left) = self.coop_lab.as_ref().and_then(|l| l.allowance_left)
            && cost > left
        {
            return self.refuse(format!(
                "This refit costs {cost} C-bills; your allowance has {left} left."
            ));
        }
        let mut trial = owned.clone();
        let mut balance = career.balance;
        let decision = if self.groups_only() {
            lab::commit_groups(&mut trial, &draft.mech)
        } else {
            lab::commit(&mut trial, &draft.mech, &mut balance, career.mode)
        };
        match decision {
            lab::Accept::Committed { .. } => {}
            lab::Accept::NothingPending => {
                return self.refuse("Nothing to send: the Mech is as the lobby gave it.");
            }
            lab::Accept::OverTonnage => {
                return self.refuse("Over chassis tonnage. Remove weight before accepting.");
            }
            lab::Accept::Unaffordable { .. } => {
                return self.refuse("The company's balance will not cover this work.");
            }
        }
        let edits = self.lab_edits.clone();
        if let Some(lab) = &mut self.coop_lab {
            lab.sent = Some(edits);
        }
        self.notice = Some(format!(
            "Sent to the commander: {cost} C-bills of work, waiting for his answer."
        ));
        Effect::None
    }
}

/// A lance place's player, who has it and the Mech, `None` where the scene
/// supplies the craft.
type Place<'a> = (Option<PlayerKey>, &'a Person, Option<&'a Mech>);

/// The career's AI lance mates with a Mech, in crew order.
fn ai_mates(career: &Career) -> impl Iterator<Item = Place<'_>> {
    career
        .crew
        .iter()
        .filter(|p| !p.is_player)
        .filter(|p| {
            p.identity
                .is_none_or(|id| career.coop.by_crew(id).is_none())
        })
        .filter_map(|p| {
            let id = p.assigned_mech?;
            let mech = career.hangar.iter().find(|m| m.identity == Some(id))?;
            Some((None, p, Some(mech)))
        })
}

/// **Who takes a co-op mission's lance places**: the `connected` players in
/// the roster's order, those with a Mech or a craft of the scene's
/// (`supplied`) first, then those who fly `loan`; then the AI mates,
/// `lancemates` of them at most, up to three in all.
fn places<'a>(
    career: &'a Career,
    connected: &[PlayerKey],
    supplied: bool,
    loan: Option<&'a Mech>,
    lancemates: usize,
) -> Vec<Place<'a>> {
    let person_of = |key: &PlayerKey| {
        let id = rules::crew_of(career, key)?;
        career.crew.iter().find(|p| p.identity == Some(id))
    };
    let players = career
        .coop
        .joiners
        .iter()
        .filter(|j| connected.contains(&j.key))
        .filter_map(|j| {
            let person = person_of(&j.key)?;
            let mech = rules::mech_of(career, &j.key)
                .and_then(|id| career.hangar.iter().find(|m| m.identity == Some(id)));
            (mech.is_some() || supplied).then_some((Some(j.key), person, mech))
        });
    let lent = loan.filter(|_| !supplied).into_iter().flat_map(|loan| {
        rules::owed_a_loan(career, connected)
            .into_iter()
            .filter_map(move |key| Some((Some(key), person_of(&key)?, Some(loan))))
    });
    players
        .chain(lent)
        .chain(ai_mates(career).take(lancemates))
        .take(lance_limit::LANCE)
        .collect()
}

/// A lance place as single player's launch writes one (`build_launch`'s).
fn lance_slot(
    career: &Career,
    person: &Person,
    mech: Mech,
    lance_slot: i32,
    star_index: i32,
) -> LanceSlot {
    LanceSlot {
        livery: mech.identity.and_then(|id| {
            let (scheme, number) = mercs_campaign::livery::worn(career, id)?;
            Some((scheme, number, mercs_campaign::livery::visor(career, id)))
        }),
        mech,
        person: person.identity,
        person_name: person.name.clone(),
        attributes: personnel::deploy_attributes(&person.attributes, star_index, lance_slot),
    }
}

/// **A co-op mission's launch** and the lance places people fly.
#[derive(Debug, Clone, PartialEq)]
pub struct CoopLaunch {
    pub launch: Launch,
    pub seats: Vec<CoopSeat>,
}

/// A lance place a player flies: its index in `Launch::lance` and their key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoopSeat {
    pub lance_index: usize,
    pub key: PlayerKey,
}

/// Why the commander's shell refused a player's refit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoopRefitRefusal {
    NoCareer,
    /// The Mechlab's service is closed now (the deployment's reason).
    Service(&'static str),
    MissionInFlight,
    /// The commander's own Mechlab has work open.
    CommanderInLab,
    Rule(rules::RefitRefusal),
}

impl CoopRefitRefusal {
    /// The refusal as the player reads it on their lobby page.
    #[must_use]
    pub fn message(&self) -> String {
        use rules::RefitRefusal as R;
        match self {
            Self::NoCareer => "The commander has no career open.".into(),
            Self::Service(why) => (*why).into(),
            Self::MissionInFlight => "A mission is in flight.".into(),
            Self::CommanderInLab => {
                "The commander has his own Mechlab open; try again when he closes it.".into()
            }
            Self::Rule(R::NotAdmitted) => "You are not admitted to this crew.".into(),
            Self::Rule(R::NoMech) => "You have no Mech assigned.".into(),
            Self::Rule(R::Edit { index, refusal }) => {
                let why = match refusal {
                    lab::EditRefusal::Capacity => HOLD_FULL,
                    _ => refusal.message(),
                };
                format!("Edit {} was refused: {why}", index + 1)
            }
            Self::Rule(R::IncompleteRefit) => "A refit kit was begun and not finished.".into(),
            Self::Rule(R::NoChange) => "The edits change nothing.".into(),
            Self::Rule(R::OverTonnage) => "Over chassis tonnage.".into(),
            Self::Rule(R::OverAllowance { cost, left }) => {
                format!("Over your allowance: the work costs {cost}, {left} is left.")
            }
            Self::Rule(R::Unaffordable { cost, balance }) => {
                format!("The company cannot pay: the work costs {cost}, the balance is {balance}.")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::{deployment_tests::fixture, tests::NoSource};
    use mercs_formats::mek::MekPiece;

    fn config(name: &str) -> MekConfig {
        MekConfig {
            tonnage: 35,
            movement: 7,
            jump: 0,
            base_cooling: 10,
            weapon_count: 0,
            ammunition_count: 0,
            pieces: (0..8u16)
                .map(|index| MekPiece {
                    armor: 20,
                    rear_armor: if (1..=3).contains(&index) { 6 } else { 0 },
                    internal: 10,
                    critical_slots: [0; 12],
                    critical_slot_count: 6,
                    location_metadata: index,
                })
                .collect(),
            weapons: Vec::new(),
            ammunition: Vec::new(),
            display_name: name.into(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        }
    }

    fn zeroed(name: &str, sections: &[usize]) -> MekConfig {
        let mut config = config(name);
        for &index in sections {
            let p = &mut config.pieces[index];
            (p.armor, p.rear_armor, p.internal) = (0, 0, 0);
        }
        config
    }

    fn key(n: u8) -> PlayerKey {
        [n; 32]
    }

    /// A Mech of the bay with its own configuration, by identity.
    fn add_mech(career: &mut Career, name: &str) -> Identity {
        let identity = career.allocate_identity();
        career.hangar.push(Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(identity),
            chassis_key: "jr7".into(),
            designation: name.into(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: config(name),
        });
        identity
    }

    struct Company {
        shell: Shell,
        commander: Identity,
        commanders_mech: Identity,
        natasha: (Identity, Identity),
        kurt: (Identity, Identity),
        ai: (Identity, Identity),
    }

    /// A hired crew member in a Mech of their own.
    fn hire(career: &mut Career, name: &str) -> (Identity, Identity) {
        let crew = career.allocate_identity();
        career.crew.push(Person {
            resource: None,
            name: name.into(),
            identity: Some(crew),
            assigned_mech: None,
            attributes: [-1; mercs_campaign::career::ATTRIBUTE_SLOTS],
            salary: 0,
            text_a: String::new(),
            text_b: String::new(),
            biography: String::new(),
            is_player: false,
        });
        let mech = add_mech(career, &format!("{name}'s"));
        personnel::assign(career, crew, mech).unwrap();
        (crew, mech)
    }

    /// A player admitted, in a Mech of their own.
    fn join(career: &mut Career, n: u8, name: &str) -> (Identity, Identity) {
        let crew = rules::admit(career, key(n), name).unwrap();
        let mech = add_mech(career, &format!("{name}'s"));
        rules::assign(career, &key(n), mech).unwrap();
        (crew, mech)
    }

    /// A commander departed from the starport, ready to launch, with an AI
    /// lance mate hired first and then two players, each in a Mech of their
    /// own.
    fn grounded() -> Company {
        let mut shell = fixture();
        let career = shell.career.as_mut().unwrap();
        let commander = career.player().and_then(|p| p.identity).unwrap();
        let commanders_mech = career.player().and_then(|p| p.assigned_mech).unwrap();
        career.hangar[0].config = config("Commander's");
        let ai = hire(career, "Hired");
        let natasha = join(career, 1, "Natasha");
        let kurt = join(career, 2, "Kurt");
        shell.accept_offer(&NoSource);
        assert!(matches!(shell.depart(&NoSource), Effect::Saved(_)));
        shell.finish_takeoff();
        Company {
            shell,
            commander,
            commanders_mech,
            natasha,
            kurt,
            ai,
        }
    }

    /// [`grounded`], launched as single player launches.
    fn company() -> Company {
        let mut company = grounded();
        assert!(matches!(company.shell.launch(), Effect::Launch(_)));
        company
    }

    fn lance_mechs(launch: &Launch) -> Vec<Identity> {
        launch
            .lance
            .iter()
            .filter_map(|slot| slot.mech.identity)
            .collect()
    }

    #[test]
    fn guest_uses_the_same_orders_fallback_as_the_commander() {
        let mut shell = grounded().shell;
        shell.contract.as_mut().unwrap().body_text = "Guard the convoy.".into();
        let (_, orders) = shell.coop_briefing(&[]).unwrap();
        assert_eq!(
            orders,
            authored::plain(&shell.briefing_view(&NoSource).orders_page)
        );
        assert!(orders.contains("Guard the convoy."));
    }

    #[test]
    fn only_contract_craft_can_fill_an_unassigned_guest_seat() {
        for (scene, supplied) in [
            ("SIG2SCN1", true),
            ("sig4scn1", true),
            ("mcc4scn1", false),
            ("out3scn1", false),
            ("bet1scn1", false),
        ] {
            let Company {
                mut shell,
                natasha,
                kurt,
                ..
            } = grounded();
            shell.contract.as_mut().unwrap().scenario = scene.into();
            let career = shell.career.as_mut().unwrap();
            rules::unassign(career, &key(1)).unwrap();
            rules::admit(career, key(3), "Third").unwrap();
            let coop = shell
                .coop_launch(&[key(3), key(1), key(2)], None, lance_limit::LANCE)
                .unwrap();
            let keys: Vec<_> = coop.seats.iter().map(|s| s.key).collect();
            if supplied {
                assert_eq!(keys, [key(1), key(2), key(3)]);
                assert_eq!(coop.launch.lance[0].person, Some(natasha.0));
                assert_eq!(lance_mechs(&coop.launch), [kurt.1]);
                assert_eq!(coop.launch.lance[0].livery, None);
                assert_eq!(coop.launch.lance[2].mech.assigned_crew, None);
            } else {
                assert_eq!(keys, [key(2)]);
            }
            assert!(!shell.launched.contains(&natasha.1));
            assert_eq!(
                rules::mech_of(shell.career.as_ref().unwrap(), &key(1)),
                None
            );
        }
    }

    #[test]
    fn the_connected_players_fly_first_then_the_ai_up_to_three() {
        let Company {
            mut shell,
            natasha,
            kurt,
            ai,
            ..
        } = grounded();
        let coop = shell
            .coop_launch(&[key(2), key(1)], None, lance_limit::LANCE)
            .expect("a launch");
        // The roster's order, not the order connected; then the AI.
        assert_eq!(lance_mechs(&coop.launch), vec![natasha.1, kurt.1, ai.1]);
        assert_eq!(
            coop.seats,
            vec![
                CoopSeat {
                    lance_index: 0,
                    key: key(1)
                },
                CoopSeat {
                    lance_index: 1,
                    key: key(2)
                },
            ]
        );
        assert_eq!(coop.launch.lance[0].person, Some(natasha.0));
        assert_eq!(coop.launch.lance[0].person_name, "Natasha");
        assert_eq!(shell.screen, Screen::Mission);
        assert!(shell.contract.as_ref().unwrap().mission_pending);
        assert!(
            shell.coop_launch(&[], None, lance_limit::LANCE).is_err(),
            "a mission is under way"
        );
    }

    /// An archive whose missions take this many.
    struct Allows(i32);
    impl ResourceSource for Allows {
        fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
            None
        }
        fn mek(&self, _: &str) -> Option<MekConfig> {
            None
        }
        fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
            None
        }
        fn starmate_limit(&self, _: &str) -> Option<i32> {
            Some(self.0)
        }
    }

    /// Audit step: 2 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    /// **The mission's limit takes AI mates alone** (ADR 0330): on a mission
    /// that takes none, both players fly and the hired pilot stays, and the
    /// commander's briefing says so.
    #[test]
    fn a_missions_limit_never_keeps_a_player_out() {
        for (limit, connected, players, ai_flies) in [
            (0, vec![key(1), key(2)], 2, false),
            (0, vec![], 0, false),
            (1, vec![key(1)], 1, true),
            (3, vec![key(1)], 1, true),
        ] {
            let Company { mut shell, ai, .. } = grounded();
            let (lines, line) = shell.coop_lance(&connected, None, &Allows(limit));
            let coop = shell
                .coop_launch(&connected, None, lance_limit::lancemates(Some(limit)))
                .expect("a launch");
            assert_eq!(coop.seats.len(), players);
            assert_eq!(lance_mechs(&coop.launch).contains(&ai.1), ai_flies);
            let flying: Vec<&str> = lines[1..].iter().map(|l| l.pilot.as_str()).collect();
            let seated: Vec<&str> = coop
                .launch
                .lance
                .iter()
                .map(|s| s.person_name.as_str())
                .collect();
            assert_eq!(flying, seated, "the briefing says who flies");
            assert_eq!(line.is_some(), limit < 3);
            assert_eq!(line.is_some_and(|l| l.contains("Hired")), !ai_flies);
        }
    }

    #[test]
    fn the_coop_launch_seats_hold() {
        // a_player_not_connected_or_with_no_mech_stays_home
        {
            let Company {
                mut shell,
                natasha,
                kurt,
                ai,
                ..
            } = grounded();
            let career = shell.career.as_mut().unwrap();
            rules::admit(career, key(3), "Mechless").unwrap();
            let coop = shell
                .coop_launch(&[key(2), key(3)], None, lance_limit::LANCE)
                .expect("a launch");
            assert_eq!(
                lance_mechs(&coop.launch),
                vec![kurt.1, ai.1],
                "a_player_not_connected_or_with_no_mech_stays_home"
            );
            assert_eq!(
                coop.seats.len(),
                1,
                "a_player_not_connected_or_with_no_mech_stays_home"
            );
            assert!(
                !lance_mechs(&coop.launch).contains(&natasha.1),
                "a_player_not_connected_or_with_no_mech_stays_home"
            );
        }
        // three_players_leave_no_place_for_the_ai
        {
            let Company {
                mut shell,
                natasha,
                kurt,
                ..
            } = grounded();
            let career = shell.career.as_mut().unwrap();
            let third = join(career, 3, "Third");
            let coop = shell
                .coop_launch(&[key(1), key(2), key(3)], None, lance_limit::LANCE)
                .expect("a launch");
            assert_eq!(
                lance_mechs(&coop.launch),
                vec![natasha.1, kurt.1, third.1],
                "three_players_leave_no_place_for_the_ai"
            );
            assert_eq!(
                coop.seats.len(),
                3,
                "three_players_leave_no_place_for_the_ai"
            );
        }
    }

    /// **The loan** (ADR 0332): the player with no Mech flies it after the
    /// players who have one and before the AI, a Mech standing free or not,
    /// and never where the contract supplies the craft; and the company
    /// settles as if it had not flown.
    #[test]
    fn a_player_with_no_mech_flies_the_loan_and_the_company_never_owns_it() {
        let lent = rules::loan(config("UM-R60"));
        let unassigned = |scene: &str| {
            let company = grounded();
            let mut shell = company.shell;
            shell.contract.as_mut().unwrap().scenario = scene.into();
            let career = shell.career.as_mut().unwrap();
            rules::unassign(career, &key(1)).unwrap();
            (shell, company.natasha, company.kurt, company.ai)
        };
        // Natasha's own Mech stands free now, and the commander forgot it:
        // she flies all the same, and her Mech stays home.
        let (mut shell, natasha, kurt, ai) = unassigned("bet1scn1");
        let coop = shell
            .coop_launch(&[key(1), key(2)], Some(&lent), lance_limit::LANCE)
            .unwrap();
        let flies = |index: usize| &coop.launch.lance[index];
        assert_eq!(
            coop.seats
                .iter()
                .map(|s| (s.lance_index, s.key))
                .collect::<Vec<_>>(),
            [(0, key(2)), (1, key(1))]
        );
        assert!(rules::is_loan(&flies(1).mech));
        assert_eq!(flies(1).person, Some(natasha.0));
        assert_eq!(flies(1).livery, None);
        assert_eq!(lance_mechs(&coop.launch), [kurt.1, ai.1]);
        assert_eq!(shell.launched.len(), 3, "it is no company Mech's record");
        // Home: whatever became of it, nothing is lost, owed or kept.
        let before = shell.career.as_ref().unwrap();
        let contract = shell.contract.as_ref().unwrap();
        let expected = before.balance + contract.award_a - settlement::expenses(before, contract);
        let hangar = before.hangar.clone();
        let flown = [
            CoopFlown {
                key: key(1),
                kills: 2,
            },
            CoopFlown {
                key: key(2),
                kills: 0,
            },
        ];
        let effect = shell.coop_mission_returned(returned(PILOT_ALIVE, vec![]), &flown);
        assert!(matches!(effect, Effect::Saved(_)), "{effect:?}");
        let debrief = shell.debrief.as_ref().unwrap();
        assert!(debrief.mechs_lost.is_empty() && debrief.crew_lost.is_empty());
        let career = shell.career.as_ref().unwrap();
        assert_eq!(career.hangar, hangar);
        assert_eq!(career.balance, expected);
        assert_eq!(rules::mech_of(career, &key(1)), None);
        let record = career.coop.by_key(&key(1)).unwrap();
        assert_eq!((record.missions, record.kills), (1, 2));
        assert_eq!(&shell.store.load(AUTOSAVE).unwrap().career, career);
        // The contract's own craft where it supplies them.
        let (mut shell, ..) = unassigned("sig4scn1");
        let coop = shell
            .coop_launch(&[key(1)], Some(&lent), lance_limit::LANCE)
            .unwrap();
        assert!(coop.launch.lance.iter().all(|s| !rules::is_loan(&s.mech)));
        assert_eq!(coop.seats.len(), 1);
    }

    /// **The loan and the mission's limit together** (ADR 0330, 0332): on a
    /// mission that takes no AI mate, a player without a Mech still flies the
    /// loan beside one who has his own, the hired pilot stays, and the
    /// commander's briefing says the same.
    #[test]
    fn the_loan_flies_where_no_lancemate_may() {
        let lent = rules::loan(config("UM-R60"));
        for (limit, ai_flies) in [(0, false), (1, true)] {
            let Company { mut shell, ai, .. } = grounded();
            rules::unassign(shell.career.as_mut().unwrap(), &key(1)).unwrap();
            let connected = [key(1), key(2)];
            let (lines, _) = shell.coop_lance(&connected, Some(&lent), &Allows(limit));
            let coop = shell
                .coop_launch(
                    &connected,
                    Some(&lent),
                    lance_limit::lancemates(Some(limit)),
                )
                .expect("a launch");
            let seats: Vec<_> = coop.seats.iter().map(|s| (s.lance_index, s.key)).collect();
            assert_eq!(seats, [(0, key(2)), (1, key(1))], "limit {limit}");
            assert!(rules::is_loan(&coop.launch.lance[1].mech));
            assert_eq!(lance_mechs(&coop.launch).contains(&ai.1), ai_flies);
            assert_eq!(lines.len(), 1 + coop.launch.lance.len());
            assert_eq!(
                lines[2].mech.as_deref(),
                Some("Savannah Master (on loan)"),
                "the briefing names the loan"
            );
        }
    }

    #[test]
    fn with_no_player_the_coop_launch_is_single_players() {
        let ready = || {
            let mut shell = fixture();
            let career = shell.career.as_mut().unwrap();
            hire(career, "First");
            hire(career, "Second");
            shell.accept_offer(&NoSource);
            assert!(matches!(shell.depart(&NoSource), Effect::Saved(_)));
            shell.finish_takeoff();
            shell
        };
        let (mut shell, mut alone) = (ready(), ready());
        let Effect::Launch(single) = alone.launch() else {
            panic!("single player launches");
        };
        let coop = shell
            .coop_launch(&[], None, lance_limit::LANCE)
            .expect("a launch");
        assert_eq!(coop.launch, *single);
        assert!(coop.seats.is_empty());
        assert_eq!(shell.career, alone.career);
        assert_eq!(shell.launched, alone.launched);
    }

    #[test]
    fn a_coop_launch_from_the_starport_is_refused() {
        let mut shell = fixture();
        assert!(shell.coop_launch(&[], None, lance_limit::LANCE).is_err());
        assert!(!shell.contract.as_ref().unwrap().mission_pending);
    }

    fn returned(status: u8, damage: Vec<(Identity, MekConfig)>) -> MissionReturn {
        MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: Vec::new(),
            result: MissionResult {
                tag: *b"MRES",
                outcome_code: 2,
                unknown_08: -1,
                unknown_0c: -1,
                objectives: vec![],
            },
            handoff: CareerHandoff {
                status,
                kills_first: 0,
                kills_second: 0,
            },
            damage: damage
                .into_iter()
                .map(|(identity, configuration)| MechDamage {
                    grouping: None,
                    identity,
                    sections: Default::default(),
                    configuration: Some(configuration),
                })
                .collect(),
            recovery: vec![],
        }
    }

    fn crew(shell: &Shell, id: Identity) -> Option<&Person> {
        shell
            .career
            .as_ref()
            .unwrap()
            .crew
            .iter()
            .find(|p| p.identity == Some(id))
    }

    fn mech(shell: &Shell, id: Identity) -> Option<&Mech> {
        shell
            .career
            .as_ref()
            .unwrap()
            .hangar
            .iter()
            .find(|m| m.identity == Some(id))
    }

    /// **Each player's groups go to the Mech he flew**: the commander's and
    /// a guest's own, by identity; an AI mate's Mech keeps its own.
    #[test]
    fn a_coop_flights_weapon_groups_are_kept_a_player_a_mech() {
        use mercs_campaign::career::{GroupedWeapon, WeaponGrouping};
        let Company {
            mut shell,
            commanders_mech,
            natasha,
            ai,
            ..
        } = company();
        for mech in &mut shell.career.as_mut().unwrap().hangar {
            mech.config.weapons = vec![mercs_formats::mek::MekWeapon {
                equipment_code: 5601,
                weapon_class: 56,
                instance: 1,
                mount_metadata: 0,
            }];
        }
        let armed = |id| mech(&shell, id).unwrap().config.clone();
        let ids = [commanders_mech, natasha.1, ai.1];
        let mut returned = returned(PILOT_ALIVE, ids.map(|id| (id, armed(id))).to_vec());
        for (damage, set) in returned.damage.iter_mut().zip([0b10u8, 0b101]) {
            damage.grouping = Some(WeaponGrouping {
                group_fire: [false, false, false, set == 0b101, false],
                weapons: vec![GroupedWeapon {
                    code: 5601,
                    group: set.trailing_zeros() as u8,
                    set,
                }],
            });
        }
        let flown = [CoopFlown {
            key: key(1),
            kills: 0,
        }];
        assert!(matches!(
            shell.coop_mission_returned(returned, &flown),
            Effect::Saved(_)
        ));
        let sets = ids.map(|id| mech(&shell, id).unwrap().weapon_set(0));
        assert_eq!(sets, [0b10, 0b101, 0b1]);
        let modes = ids.map(|id| mech(&shell, id).unwrap().group_fire[3]);
        assert_eq!(modes, [false, true, false]);
    }

    #[test]
    fn a_head_comes_home_a_centre_torso_is_lost_and_every_player_is_restored() {
        let Company {
            mut shell,
            commander,
            commanders_mech,
            natasha,
            kurt,
            ai,
        } = company();
        let effect = shell.coop_mission_returned(
            returned(
                PILOT_DEAD,
                vec![
                    (commanders_mech, config("Commander's")),
                    (natasha.1, zeroed("Natasha's", &[0])),
                    (kurt.1, zeroed("Kurt's", &[2])),
                    (ai.1, zeroed("Hired's", &[0])),
                ],
            ),
            &[
                CoopFlown {
                    key: key(1),
                    kills: 2,
                },
                CoopFlown {
                    key: key(2),
                    kills: 1,
                },
            ],
        );
        assert!(matches!(effect, Effect::Saved(_)), "{effect:?}");
        // The commander dead: restored, no movie, the career goes on.
        assert!(shell.cinematic().is_none());
        assert_eq!(shell.screen, Screen::Debrief);
        assert_eq!(
            crew(&shell, commander).unwrap().assigned_mech,
            Some(commanders_mech)
        );
        // Natasha's head: her Mech comes home with its head at zero, hers.
        let home = mech(&shell, natasha.1).expect("a head comes home");
        assert!(settlement::mech_destroyed(&home.config));
        assert_eq!(home.assigned_crew, Some(natasha.0));
        assert_eq!(
            crew(&shell, natasha.0).unwrap().assigned_mech,
            Some(natasha.1)
        );
        // Kurt's centre torso: his Mech is lost, he is kept.
        assert!(mech(&shell, kurt.1).is_none());
        assert_eq!(crew(&shell, kurt.0).unwrap().assigned_mech, None);
        // The AI lance mate: single player's rule, lost with its Mech.
        assert!(mech(&shell, ai.1).is_none());
        assert!(crew(&shell, ai.0).is_none());
        // The debrief says both Mechs lost and the AI pilot.
        let debrief = shell.debrief.as_ref().unwrap();
        assert!(debrief.mechs_lost.contains(&"Kurt's".to_owned()));
        assert!(debrief.mechs_lost.contains(&"Hired's".to_owned()));
        assert_eq!(debrief.crew_lost, vec!["Hired".to_owned()]);
        // The players' missions and kills.
        let career = shell.career.as_ref().unwrap();
        let n = career.coop.by_key(&key(1)).unwrap();
        assert_eq!((n.missions, n.kills), (1, 2));
        let k = career.coop.by_key(&key(2)).unwrap();
        assert_eq!((k.missions, k.kills), (1, 1));
        // The autosave holds the career as it ends.
        let saved = shell.store.load(AUTOSAVE).unwrap();
        assert_eq!(&saved.career, career);
    }

    #[test]
    fn the_commander_ejected_is_restored_and_his_mech_follows_the_engine_rule() {
        for (sections, comes_home) in [(&[][..], true), (&[0][..], true), (&[2][..], false)] {
            let Company {
                mut shell,
                commander,
                commanders_mech,
                ..
            } = company();
            let effect = shell.coop_mission_returned(
                returned(
                    PILOT_EJECTED,
                    vec![(commanders_mech, zeroed("Commander's", sections))],
                ),
                &[],
            );
            assert!(matches!(effect, Effect::Saved(_)), "{effect:?}");
            assert!(shell.cinematic().is_none());
            assert_eq!(
                mech(&shell, commanders_mech).is_some(),
                comes_home,
                "{sections:?}"
            );
            assert_eq!(
                crew(&shell, commander).unwrap().assigned_mech,
                comes_home.then_some(commanders_mech)
            );
        }
    }

    #[test]
    fn a_player_who_did_not_fly_is_untouched() {
        let Company {
            mut shell, natasha, ..
        } = company();
        // Natasha did not fly: her seat and her record stay as they were.
        shell.coop_mission_returned(returned(PILOT_ALIVE, vec![]), &[]);
        assert_eq!(
            crew(&shell, natasha.0).unwrap().assigned_mech,
            Some(natasha.1)
        );
        let n = shell.career.as_ref().unwrap().coop.by_key(&key(1)).unwrap();
        assert_eq!(n.missions, 0);
    }

    #[test]
    fn supplied_craft_pay_the_company_once_and_save_the_unassigned_guests_record() {
        let Company { mut shell, .. } = grounded();
        let contract = shell.contract.as_mut().unwrap();
        contract.scenario = "sig2scn1".into();
        contract.award_a = 123_000;
        rules::unassign(shell.career.as_mut().unwrap(), &key(1)).unwrap();
        shell
            .coop_launch(&[key(1), key(2)], None, lance_limit::LANCE)
            .unwrap();
        let before = shell.career.as_ref().unwrap();
        let hangar = before.hangar.clone();
        let expected = before.balance + 123_000
            - settlement::expenses(before, shell.contract.as_ref().unwrap());
        let flown = [
            CoopFlown {
                key: key(1),
                kills: 2,
            },
            CoopFlown {
                key: key(2),
                kills: 1,
            },
        ];
        let settle = |s: &mut Shell| s.coop_mission_returned(returned(PILOT_ALIVE, vec![]), &flown);
        assert!(matches!(settle(&mut shell), Effect::Saved(_)));
        assert!(!matches!(settle(&mut shell), Effect::Saved(_)));
        let saved = shell.store.load(AUTOSAVE).unwrap().career;
        assert_eq!(shell.career.as_ref(), Some(&saved));
        assert_eq!(saved.hangar, hangar);
        assert_eq!(saved.balance, expected);
        assert_eq!(rules::mech_of(&saved, &key(1)), None);
        for guest in flown {
            let record = saved.coop.by_key(&guest.key).unwrap();
            assert_eq!((record.missions, record.kills), (1, guest.kills));
        }
    }

    #[test]
    fn a_second_result_is_refused() {
        let Company { mut shell, .. } = company();
        shell.coop_mission_returned(returned(PILOT_ALIVE, vec![]), &[]);
        let effect = shell.coop_mission_returned(returned(PILOT_ALIVE, vec![]), &[]);
        assert!(!matches!(effect, Effect::Saved(_)));
    }

    const STRIP: [rules::LabEdit; 1] = [rules::LabEdit::Armour {
        section: 1,
        side: lab::ArmourSide::Front,
        delta: -1,
    }];

    #[test]
    fn a_refit_waits_for_the_ground_and_for_the_commanders_own_lab() {
        // Deployed and in the air: refused by the deployment's own rule
        // (customisation at the starport only, in Commander mode).
        let Company { mut shell, .. } = company();
        assert!(matches!(
            shell.coop_refit(&key(1), &STRIP),
            Err(CoopRefitRefusal::Service(_))
        ));
        // In the hangar, between missions.
        let mut shell = fixture();
        let career = shell.career.as_mut().unwrap();
        career.balance = 10_000_000;
        rules::admit(career, key(1), "Natasha").unwrap();
        let mech = add_mech(career, "Natasha's");
        rules::assign(career, &key(1), mech).unwrap();
        rules::set_allowance(career, &key(1), rules::Allowance::Unlimited).unwrap();
        let commanders = career.hangar[0].clone();
        let inventory = career.inventory.clone();
        let mode = career.mode;
        shell.lab_working = Some(lab::WorkingCopy::new(&commanders, &inventory, mode));
        assert_eq!(
            shell.coop_refit(&key(1), &STRIP),
            Err(CoopRefitRefusal::CommanderInLab)
        );
        shell.lab_working = None;
        let cost = shell
            .coop_refit(&key(1), &STRIP)
            .expect("the refit commits");
        assert!(cost > 0);
        assert_eq!(mech_armour(&shell, mech), 19);
        assert_eq!(
            shell.coop_refit(&key(2), &STRIP),
            Err(CoopRefitRefusal::Rule(rules::RefitRefusal::NotAdmitted))
        );
    }

    /// **A full hold is why a player's part stays on, and his lab says so in
    /// words he can act on**: on the slot, in the bar and in the commander's
    /// answer to a refit that would go over it. Adding a part needs no room,
    /// so it goes on.
    #[test]
    fn a_full_hold_is_told_to_the_player_in_his_own_words() {
        use mercs_campaign::career::{DROPSHIP_CAPACITY_SLOTS, Item, ItemClass};
        let mut shell = fixture();
        let career = shell.career.as_mut().unwrap();
        career.balance = 10_000_000;
        rules::admit(career, key(1), "Natasha").unwrap();
        let mech = add_mech(career, "Natasha's");
        rules::assign(career, &key(1), mech).unwrap();
        rules::set_allowance(career, &key(1), rules::Allowance::Unlimited).unwrap();
        let owned = career.hangar.iter_mut().find(|m| m.identity == Some(mech));
        let owned = owned.unwrap();
        owned.config.pieces[1].critical_slots[0] = 5601;
        owned.config.weapons = vec![mercs_formats::mek::MekWeapon {
            equipment_code: 5601,
            weapon_class: 56,
            instance: 1,
            mount_metadata: 0,
        }];
        owned.config.weapon_count = 1;
        let record = owned.clone();
        let bin = Item {
            class: ItemClass::Ammunition,
            catalog_index: 35,
            value: 1_000,
            installed: None,
            damaged: false,
        };
        let off = [rules::LabEdit::Remove {
            section: 1,
            slot: 0,
        }];
        for (items, comes_off) in [
            (DROPSHIP_CAPACITY_SLOTS - 1, true),
            (DROPSHIP_CAPACITY_SLOTS, false),
        ] {
            let hold = vec![bin.clone(); usize::try_from(items).unwrap()];
            shell.career.as_mut().unwrap().inventory.clone_from(&hold);
            let store = SaveStore::new(std::env::temp_dir().join("mercs-coop-lab-full-test"));
            let mut lab_shell = Shell::coop_lab(store, "Company", 0, record.clone(), hold, Some(0));
            let said = lab_shell.mechlab_view(&NoSource).sections[1].criticals[0].remove_refusal;
            lab_shell.lab_remove(1, 0);
            if comes_off {
                assert_eq!((said, lab_shell.lab_edits().len()), (None, 1));
                continue;
            }
            assert_eq!(said, Some(HOLD_FULL));
            assert_eq!(lab_shell.notice.as_deref(), Some(HOLD_FULL));
            let refused = shell.coop_refit(&key(1), &off).unwrap_err().message();
            assert!(refused.contains(HOLD_FULL), "{refused}");
            // The commander's own lab keeps its words: the store is his.
            shell.screen = Screen::Bridge;
            shell.view_in_mechlab(1);
            shell.lab_remove(1, 0);
            assert!(
                shell
                    .notice
                    .as_deref()
                    .is_some_and(|n| n.contains("dropship"))
            );
        }
    }

    /// **Between the missions of a contract a player's lab sets his weapon
    /// groups**: opened while the lobby takes no refits, it takes the groups
    /// and the modes and nothing else, and the commander's shell keeps them
    /// with the player's own Mech at no charge, under Classic's rules too.
    /// In flight the commander refuses.
    #[test]
    fn aboard_a_players_groups_are_taken_and_his_refit_is_not() {
        let Company {
            mut shell, natasha, ..
        } = grounded();
        assert!(shell.deployed() && !shell.coop_refits_open());
        let career = shell.career.as_mut().unwrap();
        let index = career
            .hangar
            .iter()
            .position(|m| m.identity == Some(natasha.1))
            .unwrap();
        career.hangar[index].config.weapons = vec![mercs_formats::mek::MekWeapon {
            equipment_code: 5601,
            weapon_class: 56,
            instance: 1,
            mount_metadata: 0,
        }];
        let record = career.hangar[index].clone();
        let before = shell.career.clone().unwrap();
        let store = SaveStore::new(std::env::temp_dir().join("mercs-coop-lab-aboard-test"));
        let mut lab_shell = Shell::coop_lab(store, "Company", 0, record, Vec::new(), Some(0))
            .coop_lab_groups_only();
        let view = lab_shell.mechlab_view(&NoSource);
        assert!(view.groups_only && view.edit_refusal.is_some());
        lab_shell.lab_armour(1, lab::ArmourSide::Front, -1);
        assert!(lab_shell.take_notice().is_some() && lab_shell.lab_edits().is_empty());
        lab_shell.lab_weapon_groups(0, 0b110);
        lab_shell.lab_group_fire(1, true);
        lab_shell.accept_mechlab();
        let sent = lab_shell.take_coop_refit().expect("ACCEPT sends them");
        assert_eq!(sent.len(), 2);

        let mixed = [sent.as_slice(), &STRIP].concat();
        assert!(matches!(
            shell.coop_refit(&key(1), &mixed),
            Err(CoopRefitRefusal::Service(_))
        ));
        assert_eq!(shell.career.as_ref(), Some(&before), "all or nothing");
        shell.contract.as_mut().unwrap().mission_pending = true;
        assert_eq!(
            shell.coop_refit(&key(1), &sent),
            Err(CoopRefitRefusal::MissionInFlight)
        );
        shell.contract.as_mut().unwrap().mission_pending = false;
        let rules = shell.ruleset;
        shell.ruleset = mercs_campaign::ruleset::Ruleset::CLASSIC;
        let mut classic = before.clone();
        assert_eq!(shell.coop_refit(&key(1), &sent), Ok(0), "Classic");
        std::mem::swap(shell.career.as_mut().unwrap(), &mut classic);
        shell.ruleset = rules;
        assert_eq!(shell.coop_refit(&key(1), &sent), Ok(0));
        let mut expected = before.clone();
        let owned = &shell.career.as_ref().unwrap().hangar[index];
        assert_eq!(owned.weapon_set(0), 0b110);
        assert_eq!(owned.group_fire, [false, true, false, false, false]);
        expected.hangar[index].regroup(&owned.grouping());
        assert_eq!(shell.career, Some(expected), "his groups alone moved");
    }

    /// **C12f**: what a player's co-op Mechlab records, the host replays to
    /// the same Mech; ACCEPT sends instead of committing, and refuses over
    /// the allowance.
    #[test]
    fn a_players_lab_records_what_the_host_replays() {
        let mut shell = fixture();
        let career = shell.career.as_mut().unwrap();
        career.balance = 10_000_000;
        rules::admit(career, key(1), "Natasha").unwrap();
        let natashas = add_mech(career, "Natasha's");
        rules::assign(career, &key(1), natashas).unwrap();
        rules::set_allowance(career, &key(1), rules::Allowance::Unlimited).unwrap();
        let (record, inventory) = {
            let career = shell.career.as_ref().unwrap();
            let m = career
                .hangar
                .iter()
                .find(|m| m.identity == Some(natashas))
                .unwrap();
            (m.clone(), career.inventory.clone())
        };
        let store = SaveStore::new(std::env::temp_dir().join("mercs-coop-lab-test"));
        let mut lab_shell = Shell::coop_lab(
            store,
            "Co-op Company",
            10_000_000,
            record.clone(),
            inventory,
            None,
        );
        assert_eq!(lab_shell.screen, Screen::MechLab);
        assert!(!lab_shell.top_bar().shows_tabs, "no tabs in a player's lab");
        // Nothing done: nothing to send.
        lab_shell.accept_mechlab();
        assert!(lab_shell.take_coop_refit().is_none());
        for _ in 0..3 {
            lab_shell.lab_armour(1, lab::ArmourSide::Front, -1);
        }
        lab_shell.lab_armour(2, lab::ArmourSide::Rear, -1);
        assert_eq!(lab_shell.lab_edits().len(), 4);
        let working = lab_shell.lab_working.as_ref().unwrap().mech.config.clone();
        lab_shell.accept_mechlab();
        let sent = lab_shell.take_coop_refit().expect("ACCEPT keeps the edits");
        assert_eq!(sent.len(), 4);
        assert!(lab_shell.take_coop_refit().is_none(), "taken once");
        // Nothing committed in the player's lab.
        assert_eq!(
            lab_shell.career.as_ref().unwrap().hangar[0].config,
            record.config
        );
        // The host replays them to the same Mech.
        shell
            .coop_refit(&key(1), &sent)
            .expect("the host commits the refit");
        let home = mech(&shell, natashas).unwrap();
        assert_eq!(home.config.pieces, working.pieces);
        // Over the allowance: refused before sending.
        let store = SaveStore::new(std::env::temp_dir().join("mercs-coop-lab-test"));
        let mut tight = Shell::coop_lab(
            store,
            "Co-op Company",
            10_000_000,
            record,
            Vec::new(),
            Some(0),
        );
        tight.lab_armour(1, lab::ArmourSide::Front, -1);
        tight.accept_mechlab();
        assert!(tight.take_coop_refit().is_none(), "over the allowance");
        assert!(tight.refresh_coop_funds(10_000_000, Some(25_000)));
        tight.accept_mechlab();
        assert!(tight.refresh_coop_funds(10_000_000, Some(0)));
        assert!(
            tight.take_coop_refit().is_none(),
            "withdraw a stale acceptance"
        );
        tight.accept_mechlab();
        assert!(
            tight.take_coop_refit().is_none(),
            "zero still denies the draft"
        );
        assert!(tight.refresh_coop_funds(10_000_000, None));
        tight.accept_mechlab();
        assert!(!tight.refresh_coop_funds(10_000_000, None));
        assert_eq!(tight.take_coop_refit().unwrap().len(), 1);
        tight.leave_coop_lab();
        assert!(tight.coop_lab_leaving());
    }

    /// **A co-op player's lab sets his groups' fire modes** (item 32): the
    /// lobby's record shows the modes saved on his Mech, the lab offers
    /// them (no refusal), ACCEPT sends the edit with the refit, and the
    /// commander's shell keeps them with the Mech, which the lobby's
    /// record then carries and the co-op launch flies.
    #[test]
    fn a_players_lab_sets_fire_modes_the_host_keeps_and_launches() {
        let mut shell = fixture();
        let career = shell.career.as_mut().unwrap();
        career.balance = 10_000_000;
        rules::admit(career, key(1), "Natasha").unwrap();
        let natashas = add_mech(career, "Natasha's");
        rules::assign(career, &key(1), natashas).unwrap();
        rules::set_allowance(career, &key(1), rules::Allowance::Unlimited).unwrap();
        let home = |shell: &Shell| mech(shell, natashas).unwrap().clone();
        let mut saved = home(&shell);
        saved.group_fire = [false, false, false, false, true];
        let index = shell
            .career
            .as_ref()
            .unwrap()
            .hangar
            .iter()
            .position(|m| m.identity == Some(natashas))
            .unwrap();
        shell.career.as_mut().unwrap().hangar[index] = saved.clone();
        // The lobby's record, as the player's lab receives it.
        let (record, items) = mercs_campaign::save::encode_coop_mech(
            &saved,
            &shell.career.as_ref().unwrap().inventory,
        );
        let (received, inventory) =
            mercs_campaign::save::decode_coop_mech(&record, &items).unwrap();
        assert_eq!(received.group_fire, saved.group_fire, "the record's modes");
        let store = SaveStore::new(std::env::temp_dir().join("mercs-coop-lab-modes-test"));
        let mut lab_shell = Shell::coop_lab(
            store,
            "Co-op Company",
            10_000_000,
            received,
            inventory,
            None,
        );
        let view = lab_shell.mechlab_view(&NoSource);
        assert_eq!(view.group_fire, [false, false, false, false, true]);
        assert_eq!(view.fire_modes, super::super::mechlab::LabFireModes::CoOp);
        lab_shell.lab_group_fire(1, true);
        assert_eq!(lab_shell.take_notice(), None, "offered, not refused");
        assert_eq!(
            lab_shell.mechlab_view(&NoSource).group_fire,
            [false, true, false, false, true]
        );
        lab_shell.accept_mechlab();
        let sent = lab_shell.take_coop_refit().expect("ACCEPT sends the modes");
        assert_eq!(
            sent,
            [rules::LabEdit::GroupFire {
                group: 1,
                group_fire: true
            }]
        );
        let cost = shell
            .coop_refit(&key(1), &sent)
            .expect("the host commits the modes");
        assert_eq!(cost, 0, "a mode costs nothing");
        assert_eq!(home(&shell).group_fire, [false, true, false, false, true]);
        let (record, items) = mercs_campaign::save::encode_coop_mech(
            &home(&shell),
            &shell.career.as_ref().unwrap().inventory,
        );
        assert_eq!(
            mercs_campaign::save::decode_coop_mech(&record, &items)
                .unwrap()
                .0
                .group_fire,
            [false, true, false, false, true],
            "the lobby's record carries them back"
        );
        // A co-op launch flies the guest's Mech with its modes.
        let Company {
            mut shell, natasha, ..
        } = grounded();
        let index = shell
            .career
            .as_ref()
            .unwrap()
            .hangar
            .iter()
            .position(|m| m.identity == Some(natasha.1))
            .unwrap();
        shell.career.as_mut().unwrap().hangar[index].group_fire = [true, false, true, false, false];
        let launched = shell
            .coop_launch(&[key(1)], None, lance_limit::LANCE)
            .unwrap();
        let seat = launched.seats.iter().find(|s| s.key == key(1)).unwrap();
        assert_eq!(
            launched.launch.lance[seat.lance_index].mech.group_fire,
            [true, false, true, false, false]
        );
    }

    /// **A design's working copy** (item 31, `design_lab.rs`) is the
    /// career's lab on a Mech of nobody's, as a player's co-op lab is: it
    /// opens at the MechLab without the tab bar, charges nothing, records
    /// each edit and not one the lab refuses, offers a group's fire mode,
    /// keeps a part it fits (its inventory is a catalogue), and hands APPLY
    /// to its caller rather than committing anything.
    #[test]
    fn a_design_working_copy_is_the_careers_lab_and_commits_nothing() {
        use crate::shell::DesignAsk;
        let mut source = fixture();
        let career = source.career.as_mut().unwrap();
        let id = add_mech(career, "jr700std");
        let stock = career
            .hangar
            .iter()
            .find(|m| m.identity == Some(id))
            .unwrap()
            .clone();
        let part = mercs_campaign::career::Item {
            class: mercs_campaign::career::ItemClass::Weapon,
            catalog_index: 56,
            value: 0,
            installed: None,
            damaged: false,
        };
        let store = SaveStore::new(std::env::temp_dir().join("mercs-design-lab-test"));
        let mut lab = Shell::design_lab(store, stock.clone(), vec![part], "YOU", "Jenner JR7-D");
        assert_eq!(lab.screen, Screen::MechLab);
        assert_eq!(lab.design_lab_state().map(|l| l.slot.as_str()), Some("YOU"));
        assert!(!lab.top_bar().shows_tabs, "no tabs in a working copy's lab");
        let view = lab.mechlab_view(&NoSource);
        assert!(!view.choosing && !view.shows_balance);
        assert_eq!(view.charge, 0);
        assert!(view.cost_note.starts_with("Working copy"));
        // An edit is recorded, and one the lab refuses is not.
        let front = stock.config.pieces[1].armor;
        lab.lab_replay(rules::LabEdit::Armour {
            section: 1,
            side: lab::ArmourSide::Front,
            delta: -1,
        })
        .unwrap();
        assert_eq!(lab.lab_edits().len(), 1);
        assert_eq!(lab.lab_bench().unwrap().config.pieces[1].armor, front - 1);
        let refused = lab.lab_replay(rules::LabEdit::Remove {
            section: 0,
            slot: 99,
        });
        assert!(refused.is_err(), "{refused:?}");
        assert_eq!(lab.lab_edits().len(), 1);
        // A group's mode is offered here, as in a career's lab and unlike a
        // co-op player's.
        let _ = lab.lab_group_fire(1, true);
        assert_eq!(lab.lab_edits().len(), 2);
        assert!(lab.lab_bench().unwrap().group_fire[1]);
        // The heat sinks' kind is this lab's switch (ADR 0285), on record
        // as an edit; a career's lab offers none and fits a kit.
        let view = lab.mechlab_view(&NoSource);
        assert!(view.sink_switch && view.sink_refusal.is_none());
        let double = view.double_heat_sinks;
        let _ = lab.lab_heat_sinks(!double);
        assert_eq!(lab.lab_edits().len(), 3);
        assert_eq!(lab.mechlab_view(&NoSource).double_heat_sinks, !double);
        let _ = lab.lab_heat_sinks(!double);
        assert_eq!(lab.lab_edits().len(), 3, "the same kind again is refused");
        // The armour and the structure are this lab's switches too (ADR
        // 0286), each an edit, the tonnage moving as a career's kits move
        // it: 35 t's structure halved, 178 points at 17.92 a ton.
        let view = lab.mechlab_view(&NoSource);
        assert!(!view.ferro_fibrous && !view.endo_steel);
        assert_eq!(view.armour_refusal, None);
        assert_eq!(view.structure_refusal, None);
        let remaining = view.remaining;
        let _ = lab.lab_endo_steel(true);
        let _ = lab.lab_ferro_fibrous(true);
        assert_eq!(lab.lab_edits().len(), 5);
        let view = lab.mechlab_view(&NoSource);
        assert!(view.ferro_fibrous && view.endo_steel);
        assert_eq!(view.remaining - remaining, 175 + 100);
        // Their slots are reserved (item 62): shown as their kind, never in
        // the head, and taken out only by the switch.
        let reserved: Vec<_> = view
            .sections
            .iter()
            .flat_map(|s| s.criticals.iter().map(move |c| (s.index, c)))
            .filter(|(_, c)| c.reserved)
            .collect();
        assert!(!reserved.is_empty());
        for (section, line) in &reserved {
            assert_ne!(*section, 0, "never the head");
            assert!(
                line.label.contains("Endo") || line.label.contains("Ferro"),
                "{line:?}"
            );
            assert!(
                line.remove_refusal
                    .is_some_and(|why| why.contains("STRUCTURE") || why.contains("ARMOUR")),
                "{line:?}"
            );
        }
        let _ = lab.lab_endo_steel(true);
        assert_eq!(lab.lab_edits().len(), 5, "the same kind again is refused");
        let _ = lab.lab_endo_steel(false);
        assert!(!lab.mechlab_view(&NoSource).endo_steel);
        assert_eq!(lab.lab_edits().len(), 6);
        source.screen = Screen::MechLab;
        let view = source.mechlab_view(&NoSource);
        assert!(!view.sink_switch, "a career's lab fits a kit");
        let _ = source.lab_endo_steel(true);
        assert!(source.lab_edits().is_empty());
        assert!(
            source
                .notice
                .as_deref()
                .is_some_and(|n| n.contains("Endo steel kit")),
            "{:?}",
            source.notice
        );
        // ACCEPT is the frame's APPLY: asked once, nothing committed.
        let _ = lab.accept_mechlab();
        assert_eq!(lab.take_design_ask(), Some(DesignAsk::Apply));
        assert_eq!(lab.take_design_ask(), None);
        lab.ask_design_lab(DesignAsk::Cancel);
        assert_eq!(lab.take_design_ask(), Some(DesignAsk::Cancel));
        assert_eq!(lab.career.as_ref().unwrap().hangar[0], stock);
        assert_eq!(lab.career.as_ref().unwrap().inventory.len(), 1);
    }

    fn mech_armour(shell: &Shell, id: Identity) -> i32 {
        mech(shell, id).unwrap().config.pieces[1].armor
    }
}
