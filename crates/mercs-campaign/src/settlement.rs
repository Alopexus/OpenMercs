//! Mission-result settlement: the payment, the periodic expense, the
//! mutation order, and the cleanup.
//!
//! [The mission result specification](../../../docs/behavior/campaign-mission-result.md),
//! every rule of which is a pure function here over the simulation's own
//! result and handoff values, with the balance mutation applied by
//! [`settle`] in the recovered order: pay, then expense, then cleanup. That
//! order is observable because later steps read the intermediate balance.
//!
//! **The oddities are kept, each with its citation.** The per-objective
//! test is `outcome != 0`, not `== 1`. The expense sum carries a literal
//! `+1` that an independent display path reproduces. Family A's salaries
//! skip the player's own record and family B's are summed unconditionally.
//! Nothing clamps, nothing saturates, and every step is signed 32-bit with
//! wraparound. Novice mode reaches the same accumulators and applies none
//! of them, which is why the arithmetic and the application are separate
//! functions.
//!
//! **Nothing on this path writes a personnel field.** The one callee the
//! specification had not read is empty (2026-09-11). Deletion is the only
//! effect a mission has on a person.

use mercs_formats::mek::MekConfig;
use mercs_sim::result::{CareerHandoff, MissionResult};

use crate::career::{Career, Contract, Identity, Mode};

// **`ENDING_THRESHOLD` was here and is deleted (2026-09-13).** It was
// `15_000_000` with the ending-selection rule in its doc comment, it had no
// caller, and it was a second copy of `crate::ending::RICH_THRESHOLD`, which
// is the one the ending actually selects on: `ending::resource` compares the
// net worth against it, and the shell shows it as `EndingView::threshold`,
// set in `Shell::ending_view`. Two constants for one recovered number is one
// of them going stale unnoticed.
//
// **By symbol, not by line.** This comment first cited those three sites as
// `ending.rs:17`, `shell.rs:1427` and `:1931`, and two of the three were
// already wrong on the day they were written — a line citation into another
// crate rots on every commit to that crate, and there is no compiler and no
// test that notices. A symbol name does not rot, and `grep -rn
// RICH_THRESHOLD crates/` finds all four sites in one command.

/// **A developer cheat, not a scenario rule, and deliberately not bound.**
/// The debrief constructor `0x1001EDE1` adds `50,000,000` to the balance
/// when the T, O, B and Y keys are all held as it builds the screen
/// (`GetAsyncKeyState` on `0x54`, `0x4F`, `0x42`, `0x59`), in any mode and
/// for any outcome.
///
/// **Corrected 2026-09-23.** This comment and the mission result
/// specification called it one of the scenario-specific branches, gated on
/// a scenario name that was "not recovered", and waited for that name before
/// wiring it. There is no name to wait for. The scenario-specific branch the
/// specification meant is a different one: it pays `contract_award_a` on
/// `lut1scn1` and has nothing to do with this constant.
///
/// Kept because it is the original's number and a cheat is a thing a
/// classic configuration might one day offer; nothing calls it.
pub const SCENARIO_BONUS: i32 = 50_000_000;

/// The gross payment for a mission, `0x1001BB15`: the objective rates by
/// kind for every objective whose outcome is not zero, plus the kill bonus
/// in career mode at the kind-4 rate. Kinds 0 and 8 pay nothing by design.
#[must_use]
pub fn payment(
    result: &MissionResult,
    handoff: CareerHandoff,
    contract: &Contract,
    mode: Mode,
) -> i32 {
    let mut gross: i32 = 0;
    for objective in &result.objectives {
        if !objective.succeeded {
            continue;
        }
        let rate = match objective.kind {
            1 => contract.objective_rates[0],
            2 => contract.objective_rates[1],
            4 => contract.objective_rates[2],
            _ => 0,
        };
        gross = gross.wrapping_add(rate);
    }
    let kills = handoff.confirmed_kills();
    if mode == Mode::MercenaryCommander && kills > 0 {
        let bonus = i32::try_from(kills)
            .unwrap_or(i32::MAX)
            .wrapping_mul(contract.objective_rates[2]);
        gross = gross.wrapping_add(bonus);
    }
    gross
}

/// The contract compensation, `0x1001E89A`: `contract_award_a` when the
/// mission succeeded (outcome code 2), `contract_award_b` when it failed
/// (0, 3 or 4), and nothing for any other code, in career mode only.
///
/// **This is the pay the contracts board shows.** The random-contract
/// generator `0x1004F490` prints `award_a` as the offer's *Maximum Pay …
/// plus bounty and bonus* (with *Minimum Pay: Bounty*), the briefing's
/// *Mission Pay*, and the success text's *compensation … deposited*. The
/// debrief text builder `0x1001B7E0` prints it as *Contract compensation*
/// and adds it to the income that `0x1001D1D3` puts on the balance, so it
/// comes on top of [`payment`]'s objective rates and kills. It was missing
/// here until 2026-09-23, when a recon contract offered at 400,000 paid
/// 225,000.
///
/// Novice mode's screen `0x1001E6BA` never sets it; the debrief
/// constructor `0x1001EDE1` zeroes it first. The success test at
/// `0x1001B550` that could send a code-2 mission down the award-B branch
/// is `return 0`, so code 2 always pays award A.
#[must_use]
pub fn compensation(result: &MissionResult, contract: &Contract, mode: Mode) -> i32 {
    if mode != Mode::MercenaryCommander {
        return 0;
    }
    match result.class() {
        mercs_sim::result::OutcomeClass::Success => contract.award_a,
        mercs_sim::result::OutcomeClass::Failure => contract.award_b,
        mercs_sim::result::OutcomeClass::Unrecognised => 0,
    }
}

/// The same settlement expense split into player-facing lines. Rates are not
/// changed; totals preserve the original signed/wrapping arithmetic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ExpenseBreakdown {
    pub mechs: i32,
    pub fixed: i32,
    pub crew: i32,
    pub support: i32,
}
pub fn expense_breakdown(career: &Career, contract: &Contract) -> ExpenseBreakdown {
    let rates = career.expense_rates;
    let period = contract.expense_period_multiplier;
    ExpenseBreakdown {
        mechs: rates
            .per_mech_a
            .wrapping_add(rates.per_mech_b)
            .wrapping_mul(career.hangar.len() as i32)
            .wrapping_mul(period),
        fixed: rates
            .flat_a
            .wrapping_add(rates.flat_b)
            .wrapping_add(rates.flat_c)
            .wrapping_add(1)
            .wrapping_mul(period),
        crew: career
            .crew
            .iter()
            .filter(|p| !p.is_player)
            .fold(0i32, |n, p| n.wrapping_add(p.salary))
            .wrapping_mul(period),
        support: career
            .support
            .iter()
            .fold(0i32, |n, p| n.wrapping_add(p.salary))
            .wrapping_mul(period),
    }
}

/// The periodic expense, `0x1001B6FF`, in the recovered order with its
/// literal `+1`, the player's salary skipped, family B's summed without a
/// filter, and the whole multiplied by the contract's period.
#[must_use]
pub fn expenses(career: &Career, contract: &Contract) -> i32 {
    let mechs = i32::try_from(career.hangar.len()).unwrap_or(i32::MAX);
    let rates = career.expense_rates;
    let mut acc = rates.per_mech_a.wrapping_mul(mechs);
    acc = acc
        .wrapping_add(rates.per_mech_b.wrapping_mul(mechs))
        .wrapping_add(1);
    acc = acc.wrapping_add(rates.flat_a);
    acc = acc.wrapping_add(rates.flat_b);
    acc = acc.wrapping_add(rates.flat_c);
    for person in &career.crew {
        if !person.is_player {
            acc = acc.wrapping_add(person.salary);
        }
    }
    for support in &career.support {
        acc = acc.wrapping_add(support.salary);
    }
    acc.wrapping_mul(contract.expense_period_multiplier)
}

/// The Mech-destroyed predicate at `0x1004A391`, on the live record: the
/// head or the centre torso with internal structure, front armour and rear
/// armour all exactly zero. A negative value in any of the three does not
/// satisfy it.
#[must_use]
pub fn mech_destroyed(config: &MekConfig) -> bool {
    let zeroed = |index: usize| {
        config
            .pieces
            .get(index)
            .is_some_and(|piece| piece.internal == 0 && piece.armor == 0 && piece.rear_armor == 0)
    };
    zeroed(0) || zeroed(2)
}

/// What the cleanup at `0x1001CCBD` did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cleanup {
    /// Mechs freed, each with the crew record that went with it.
    pub mechs_lost: Vec<Identity>,
    pub crew_lost: Vec<Identity>,
    /// Family B records whose generated file the original unlinks, by
    /// chassis key, whether or not the record itself is freed.
    pub support_files_unlinked: Vec<String>,
    pub support_removed: Vec<Identity>,
}

/// The cleanup's two loops. Loop 1: every non-player crew member whose Mech
/// is destroyed loses the Mech and is lost with it, three records for one
/// in the original. Loop 2: every selected family B record has its file
/// unlinked, and is freed only when its own removal flag is set.
pub fn cleanup(career: &mut Career) -> Cleanup {
    let mut done = Cleanup::default();
    let mut lost_mechs = Vec::new();
    let mut lost_crew = Vec::new();
    for person in &career.crew {
        if person.is_player {
            continue;
        }
        let Some(person_id) = person.identity else {
            continue;
        };
        let destroyed = career
            .hangar
            .iter()
            .find(|mech| mech.assigned_crew == Some(person_id))
            .filter(|mech| mech_destroyed(&mech.config));
        if let Some(mech) = destroyed {
            if let Some(mech_id) = mech.identity {
                lost_mechs.push(mech_id);
            }
            lost_crew.push(person_id);
        }
    }
    career
        .hangar
        .retain(|mech| !mech.identity.is_some_and(|id| lost_mechs.contains(&id)));
    career
        .crew
        .retain(|person| !person.identity.is_some_and(|id| lost_crew.contains(&id)));
    done.mechs_lost = lost_mechs;
    done.crew_lost = lost_crew;
    let mut removed = Vec::new();
    for support in &career.support {
        if support.selected {
            done.support_files_unlinked
                .push(support.chassis_key.clone());
            if support.removal
                && let Some(id) = support.identity
            {
                removed.push(id);
            }
        }
    }
    career
        .support
        .retain(|support| !support.identity.is_some_and(|id| removed.contains(&id)));
    done.support_removed = removed;
    done
}

/// One settlement, applied or computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settlement {
    /// [`payment`]: the objective rates and the kill bonus.
    pub gross_payment: i32,
    /// [`compensation`]: the contract's award for this outcome.
    pub compensation: i32,
    pub confirmed_kills: u32,
    pub expenses: i32,
    pub balance_before: i32,
    pub balance_after: i32,
    /// False in novice mode, which computes and leaves the balance alone.
    pub applied: bool,
    pub cleanup: Cleanup,
}

/// The career mutation of `0x1001D1D3` after a debrief, in order: the
/// income (the gross payment and the compensation, which the debrief has
/// already summed into one accumulator) added, the expense subtracted, the
/// cleanup run. Novice mode
/// reaches the same accumulators, runs the cleanup, and changes no money.
/// The successor selection that follows is the progression module's.
pub fn settle(
    career: &mut Career,
    contract: &mut Contract,
    result: &MissionResult,
    handoff: CareerHandoff,
) -> Settlement {
    let gross = payment(result, handoff, contract, career.mode);
    let compensation = compensation(result, contract, career.mode);
    let expense = expenses(career, contract);
    let before = career.balance;
    let applied = career.mode == Mode::MercenaryCommander;
    if applied {
        career.balance = career
            .balance
            .wrapping_add(gross.wrapping_add(compensation))
            .wrapping_sub(expense);
    }
    let cleanup = cleanup(career);
    contract.mission_pending = false;
    contract.last_mission_success =
        matches!(result.class(), mercs_sim::result::OutcomeClass::Success);
    Settlement {
        gross_payment: gross,
        compensation,
        confirmed_kills: handoff.confirmed_kills(),
        expenses: expense,
        balance_before: before,
        balance_after: career.balance,
        applied,
        cleanup,
    }
}

/// The objective time display quirk: minutes and seconds from a signed
/// count, the hours computed and discarded, so an hour prints as zero. A
/// negative time has no number; the caller prints a placeholder.
///
/// **Found with no caller, and wired the same day** (2026-09-13). The
/// debrief's objective row in `mercs-client`'s campaign screens used to
/// format the time inline as `objective.elapsed_seconds / 60` with **no
/// `% 60`**, so an objective at 3,600 seconds printed `60:00` where the
/// original and
/// [the specification](../../../docs/behavior/campaign-mission-result.md)
/// both print `0:00`. That row calls this function now, and reads `None` as
/// the placeholder rather than testing `>= 0` by hand.
///
/// `grep -rn "settlement::display_time" crates/` is the check, and it is
/// the form this comment should always have had: it used to cite the row by
/// line number in another crate, which was stale before the day was out.
#[must_use]
pub fn display_time(seconds: i32) -> Option<(i32, i32)> {
    if seconds < 0 {
        return None;
    }
    Some(((seconds / 60) % 60, seconds % 60))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::{ExpenseRates, Mech, Person, Support};
    use mercs_formats::mek::MekPiece;
    use mercs_sim::result::{OUTCOME_SUCCESS, ObjectiveResult};

    fn config(head_internal: i32) -> MekConfig {
        MekConfig {
            tonnage: 50,
            movement: 4,
            jump: 0,
            base_cooling: 10,
            weapon_count: 0,
            ammunition_count: 0,
            pieces: (0..8)
                .map(|i| MekPiece {
                    armor: if i == 0 { 0 } else { 10 },
                    rear_armor: if i == 0 { 0 } else { -1 },
                    internal: if i == 0 { head_internal } else { 8 },
                    critical_slots: [0; 12],
                    critical_slot_count: 6,
                    location_metadata: 0,
                })
                .collect(),
            weapons: vec![],
            ammunition: vec![],
            display_name: String::new(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        }
    }

    fn mech(identity: i32, crew: Option<i32>, head_internal: i32) -> Mech {
        Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: Some(identity),
            chassis_key: "tbr".into(),
            designation: "tbr00std".into(),
            era_year: 3050,
            technology_base: 1,
            assigned_crew: crew,
            pending_change: false,
            lab_committed: false,
            config: config(head_internal),
        }
    }

    fn person(identity: i32, salary: i32, assigned: Option<i32>) -> Person {
        Person {
            resource: None,
            name: String::new(),
            identity: Some(identity),
            assigned_mech: assigned,
            attributes: [0; 8],
            salary,
            text_a: String::new(),
            text_b: String::new(),
            biography: String::new(),
            is_player: false,
        }
    }

    fn objective(kind: u8, succeeded: bool) -> ObjectiveResult {
        ObjectiveResult {
            succeeded,
            kind,
            unknown_08: -1,
            elapsed_seconds: 10,
            mandatory: true,
            description: String::new(),
        }
    }

    fn result(outcome: i32, objectives: Vec<ObjectiveResult>) -> MissionResult {
        MissionResult {
            tag: *b"MRES",
            outcome_code: outcome,
            unknown_08: -1,
            unknown_0c: -1,
            objectives,
        }
    }

    fn contract() -> Contract {
        Contract {
            generated: None,
            definition: "camp".into(),
            campaign_year: 3050,
            header_scalar: 0,
            award_a: 0,
            award_b: 0,
            objective_rates: [100_000, 50_000, 25_000],
            expense_period_multiplier: 3,
            campaign_type_selector: 1,
            scenario: String::new(),
            presentation_names: Default::default(),
            success_successors: vec![],
            failure_successors: vec![],
            news_text: String::new(),
            body_text: String::new(),
            offered: Default::default(),
            offers: vec![],
            chosen_offer: None,
            board_open: false,
            mission_pending: true,
            last_mission_success: false,
        }
    }

    /// Kinds 1, 2 and 4 pay their rates, 0 and 8 pay nothing, and any
    /// nonzero outcome pays; kills pay at the kind-4 rate in career mode
    /// and never in novice mode.
    #[test]
    fn the_payment_rule_pays_by_kind_and_kills_at_the_kind_four_rate() {
        let result = result(
            OUTCOME_SUCCESS,
            vec![
                objective(1, true),
                objective(2, true),
                objective(4, true),
                objective(0, true),
                objective(8, true),
                objective(1, false),
            ],
        );
        let handoff = CareerHandoff {
            status: 4,
            kills_first: 3,
            kills_second: 1,
        };
        let contract = contract();
        assert_eq!(
            payment(&result, handoff, &contract, Mode::MercenaryCommander),
            100_000 + 50_000 + 25_000 + 4 * 25_000
        );
        assert_eq!(
            payment(&result, handoff, &contract, Mode::Mercenary),
            175_000,
            "novice mode reaches the accumulator without the kill bonus"
        );
        // The two kill counts are widened before the sum.
        let wide = CareerHandoff {
            status: 4,
            kills_first: 65_535,
            kills_second: 1,
        };
        assert_eq!(wide.confirmed_kills(), 65_536);
    }

    /// The expense expression to the letter: both per-Mech terms, the
    /// literal `+1`, the three flat rates, the player exempt, family B
    /// unfiltered, then the multiplier.
    #[test]
    fn the_expense_carries_its_literal_plus_one_and_its_asymmetry() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        career.expense_rates = ExpenseRates::NEW_CAREER;
        career.hangar.push(mech(1, None, 8));
        career.hangar.push(mech(2, None, 8));
        career.crew.push(person(3, 1_000, None));
        career.support.push(Support {
            resource: None,
            name: String::new(),
            identity: Some(4),
            salary: 400,
            selected: true,
            attributes: [0; 8],
            text: String::new(),
            chassis_key: "tbr00".into(),
            removal: false,
            biography: String::new(),
        });
        let contract = contract();
        let per_mech = 10_000 * 2 + 2_000 * 2 + 1;
        let expected = (per_mech + 1_000 + 500 + 720 + 1_000 + 400) * 3;
        assert_eq!(expenses(&career, &contract), expected);
    }

    /// The order: pay, then expense, then cleanup; and the balance can go
    /// negative with nothing clamping it. Novice mode applies none of it.
    #[test]
    fn settlement_applies_in_order_and_never_clamps() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 1_000);
        career.hangar.push(mech(1, Some(2), 8));
        career.crew.push(person(2, 500, Some(1)));
        let mut contract = contract();
        let result = result(OUTCOME_SUCCESS, vec![objective(1, true)]);
        let handoff = CareerHandoff {
            status: 4,
            kills_first: 0,
            kills_second: 0,
        };
        let settlement = settle(&mut career, &mut contract, &result, handoff);
        let expense = (10_000 + 2_000 + 1 + 1_000 + 500 + 720 + 500) * 3;
        assert_eq!(settlement.gross_payment, 100_000);
        assert_eq!(settlement.expenses, expense);
        assert_eq!(settlement.balance_before, 1_000);
        assert_eq!(settlement.balance_after, 1_000 + 100_000 - expense);
        assert!(settlement.applied);
        assert_eq!(career.balance, settlement.balance_after);
        assert!(!contract.mission_pending);
        assert!(contract.last_mission_success);
        // Negative and unclamped.
        let mut poor = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        poor.hangar.push(mech(1, None, 8));
        let empty = self::result(0, vec![]);
        let settlement = settle(&mut poor, &mut contract, &empty, handoff);
        assert!(settlement.balance_after < 0);
        assert_eq!(poor.balance, settlement.balance_after);
        assert!(!contract.last_mission_success);
        // Novice mode computes and leaves the balance alone.
        let mut novice = Career::new(Mode::Mercenary, "s", "u", "p", 0);
        novice.hangar.push(mech(1, None, 8));
        let settlement = settle(&mut novice, &mut contract, &result, handoff);
        assert!(!settlement.applied);
        assert_eq!(novice.balance, 0);
        assert_eq!(settlement.gross_payment, 100_000);
    }

    /// The owner's recon contract of 2026-09-23 (`Ran4Cam1`): offered on the
    /// board at its `award_a` of 400,000, flown with two objectives and three
    /// kills, and paid 225,000 because the compensation was missing. The
    /// original's debrief adds `award_a` on success, `award_b` on a failure
    /// code, nothing on an unrecognised code, and nothing in novice mode.
    #[test]
    fn a_contract_pays_the_award_the_board_shows_on_top_of_rates_and_kills() {
        let board = 400_000;
        let mut recon = contract();
        recon.award_a = board;
        recon.award_b = 60_000;
        let flown = result(
            OUTCOME_SUCCESS,
            vec![objective(1, true), objective(2, true)],
        );
        let three_kills = CareerHandoff {
            status: 4,
            kills_first: 2,
            kills_second: 1,
        };
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 1_791_674);
        let expense = expenses(&career, &recon);
        let settlement = settle(&mut career, &mut recon, &flown, three_kills);
        assert_eq!(settlement.gross_payment, 150_000 + 3 * 25_000);
        assert_eq!(settlement.compensation, board);
        assert_eq!(
            settlement.balance_after,
            1_791_674 + board + 150_000 + 3 * 25_000 - expense
        );
        assert_eq!(career.balance, settlement.balance_after);

        for failure in mercs_sim::result::OUTCOME_FAILURES {
            let failed = result(failure, vec![objective(1, true)]);
            assert_eq!(
                compensation(&failed, &recon, Mode::MercenaryCommander),
                60_000,
                "code {failure} pays award B"
            );
        }
        let unrecognised = result(1, vec![]);
        assert_eq!(
            compensation(&unrecognised, &recon, Mode::MercenaryCommander),
            0
        );
        assert_eq!(compensation(&flown, &recon, Mode::Mercenary), 0);
    }

    /// The cleanup: a destroyed Mech takes its crew with it; a Mech with
    /// no crew stays even when destroyed; the predicate is exact zero.
    #[test]
    fn the_cleanup_frees_a_destroyed_mech_and_its_crew() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        career.hangar.push(mech(1, Some(2), 0));
        career.hangar.push(mech(3, None, 0));
        career.hangar.push(mech(4, Some(5), -1));
        career.crew.push(person(2, 0, Some(1)));
        career.crew.push(person(5, 0, Some(4)));
        career.support.push(Support {
            resource: None,
            name: String::new(),
            identity: Some(6),
            salary: 0,
            selected: true,
            attributes: [0; 8],
            text: String::new(),
            chassis_key: "tbr00".into(),
            removal: true,
            biography: String::new(),
        });
        career.support.push(Support {
            resource: None,
            name: String::new(),
            identity: Some(7),
            salary: 0,
            selected: true,
            attributes: [0; 8],
            text: String::new(),
            chassis_key: "atl00".into(),
            removal: false,
            biography: String::new(),
        });
        let done = cleanup(&mut career);
        assert_eq!(done.mechs_lost, [1]);
        assert_eq!(done.crew_lost, [2]);
        assert_eq!(career.hangar.len(), 2, "the crewless wreck and the -1 stay");
        assert!(career.crew.iter().all(|p| p.identity != Some(2)));
        assert_eq!(done.support_files_unlinked, ["tbr00", "atl00"]);
        assert_eq!(done.support_removed, [6]);
        assert_eq!(career.support.len(), 1);
        assert!(mech_destroyed(&config(0)));
        assert!(!mech_destroyed(&config(-1)));
    }

    #[test]
    fn the_time_display_wraps_the_hour_and_has_no_number_for_a_negative() {
        assert_eq!(display_time(3_600), Some((0, 0)));
        assert_eq!(display_time(3_661), Some((1, 1)));
        assert_eq!(display_time(-1), None);
    }
}
