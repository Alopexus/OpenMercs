//! **The hired aerotech pilot's place in a launch** (`RULE` 149, ADR 0321;
//! the owner, 23 December 2026: "Build the original's fighter with its
//! faults fixed, single player first").
//!
//! What the original's shell does with him, and the faults this mends, are
//! in `docs/behavior/hired-aerotechs.md`. In short: a mission authors how
//! many starmates it allows ([`mercs_formats::starmates`]), and he may be
//! assigned where that is [`STARMATES`] or more. The original then put him
//! after the wingmen in a file of three places, so a lance of three left him
//! behind unsaid, and gave him the block of the last lance member it had
//! matched. Here he has a place of his own ([`Launch::aerotech`]) and his own
//! block.
//!
//! [`Launch::aerotech`]: crate::career::Launch::aerotech

use crate::career::{Career, Contract, LanceSlot};
use crate::progression::{ResourceSource, mech_from_mek};
use crate::ruleset::{HiredFighter, Rules};

/// The starmates a mission must allow for him to come: the test of the duty
/// screen's row (`0x10024200`, `0x1002426A`, `0x1002439F`).
pub const STARMATES: i32 = 3;

/// His formation slot, the group leader's.
pub const FORMATION_SLOT: i32 = 4;

/// The starmates `contract`'s mission allows. A generated contract has no
/// briefing resource, so it allows what a scene without one does.
#[must_use]
pub fn starmates(contract: &Contract, source: &impl ResourceSource) -> i32 {
    let authored = if contract.generated.is_some() {
        None
    } else {
        source.starmate_limit(&contract.scenario)
    };
    authored.unwrap_or(mercs_formats::starmates::UNAUTHORED)
}

/// **Whether a hired aerotech pilot may fly `contract`'s mission.**
#[must_use]
pub fn may_fly(contract: &Contract, source: &impl ResourceSource) -> bool {
    starmates(contract, source) >= STARMATES
}

/// Whether he is kept from a mission he would otherwise fly, so that his
/// salary is not charged for it: the rule is on and the mission bars him.
/// Without the rule the salary is as it was.
#[must_use]
pub fn barred(rules: &Rules, contract: &Contract, source: &impl ResourceSource) -> bool {
    rules.hired_fighter == HiredFighter::Flown && !may_fly(contract, source)
}

/// The eight fighters: the name a pilot's record gives his, which a readout
/// shows, and the archive's chassis. (The shell's own table spells the second
/// `riever`, which names none.)
pub const FIGHTERS: [(&str, &str); 8] = [
    ("Stuka", "stuka"),
    ("Reiver", "reiver"),
    ("Slayer", "slayer"),
    ("Thrush", "thrush"),
    ("Chippewa", "chippewa"),
    ("Stingray", "stingray"),
    ("Shilone", "shilone"),
    ("Sholagar", "sholagar"),
];

/// The fighter called `name`, compared without regard to case: its name and
/// its chassis.
#[must_use]
pub fn fighter(name: &str) -> Option<(&'static str, &'static str)> {
    let name = name.trim();
    FIGHTERS
        .into_iter()
        .find(|(said, _)| said.eq_ignore_ascii_case(name))
}

/// **The seat of the pilot assigned to this mission**, where he comes: the
/// configuration his record names, whole each time (the original deletes the
/// file a mission damaged), and his own attribute block. The configuration's
/// display name is the fighter his record's text names, which is the one he
/// flies from `RULE` 150 (`HiredModel::Own`); the original loses it.
#[must_use]
pub fn seat(
    rules: &Rules,
    career: &Career,
    contract: &Contract,
    source: &impl ResourceSource,
) -> Option<LanceSlot> {
    if rules.hired_fighter != HiredFighter::Flown || !may_fly(contract, source) {
        return None;
    }
    let pilot = career.support.iter().find(|pilot| pilot.selected)?;
    let config = source.mek(&pilot.chassis_key)?;
    let mut mech = mech_from_mek(&pilot.chassis_key, config, contract.campaign_year);
    // The archive calls all eight fighters "Aerospace Fighter".
    let own = fighter(&pilot.text).map(|(name, _)| name.to_owned());
    if let Some(fighter) = own.or_else(|| fighter_name(&mech.chassis_key)) {
        mech.config.display_name = fighter;
    }
    Some(LanceSlot {
        mech,
        person: pilot.identity,
        person_name: pilot.name.clone(),
        attributes: crate::personnel::deploy_attributes(&pilot.attributes, 0, FORMATION_SLOT),
        livery: None,
    })
}

/// The fighter a configuration's key stands for in the chassis table, as a
/// readout shows it: the first `aro` row, the Stuka's. For a pilot whose text
/// names no fighter.
fn fighter_name(key: &str) -> Option<String> {
    let stem = crate::catalog::chassis_by_key(key)?.stem;
    let mut letters = stem.chars();
    let first = letters.next()?.to_ascii_uppercase();
    Some(std::iter::once(first).chain(letters).collect())
}

/// The settlement's expenses, without his salary where he was [`barred`].
#[must_use]
pub fn expenses(career: &Career, contract: &Contract, barred: bool) -> i32 {
    let expenses = crate::settlement::expenses(career, contract);
    if barred {
        expenses.wrapping_sub(crate::settlement::expense_breakdown(career, contract).support)
    } else {
        expenses
    }
}
