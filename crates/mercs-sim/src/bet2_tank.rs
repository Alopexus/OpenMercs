//! **bet2's friendly tank: on its way when its orders send it, its armour
//! doubled** (wave 5, R15; the owner's Q6c of stage 11: "on bet2 I'm unable
//! to get to that friendly tank in time before it's destroyed by the 3
//! hostile vehicles around it. It might need to be either made a bit
//! tougher (double armour?) or it needs to get moving towards Nav Alpha
//! (which is a real nav point in that mission, at least from the player's
//! perspective and so the tank should be able to use it too)", and asked
//! which: "Both.").
//!
//! **What both builds do.** bet2scn1's group 4 is one `tanka`, the
//! player-aligned *Draconis MBT* at (985, 0) m among three opposing LBTs
//! (group 2) 115 to 200 m off; the player's group 0 record 2 (kind `0x4`)
//! binds it to protect. Its own table: record 1 (kind `0x2`, mode 1, 30 s)
//! against the three LBTs; then record 2 (kind `0x100`, mode 2) direct to
//! marker 9, by the player's start ((27, 1063) m, in use, 67 m from the
//! unused marker 0 "Nav Alpha" at (0, 1000) m); record 3 the LBTs again (60
//! s); records 4 and 5 direct to markers 10 and 11 further north. The tank
//! turns on whichever LBT last hit it, saving the excursion it was on, and
//! both builds' record change (`0x1000BA52`, through `0x1000AE8F`) moves no
//! actor holding a saved excursion: at 31 s record 2 comes and the tank
//! fights on. In the owner's stage 11 flight it fought to 35 s, fled with
//! its weapons gone and was destroyed at 50 s, 770 m from him. Nothing ever
//! sent it toward the player.
//!
//! **The departures** (both presets; `RULE` version 66, a placeholder):
//! - [`TankDrive::Ordered`] (`Rules::tank_drive`): a record change of a
//!   go-direct kind (`0x20`, `0x100`, `0x200`, `0x400`) clears the tank's
//!   saved excursion first, so it takes the order as it comes (record 2 at
//!   31 s: idle, then go-direct to marker 9, toward the player's start and
//!   Nav Alpha). [`TankDrive::Held`] is both builds'. **Since R15s it
//!   fights on its way** ([`TankDrive::Fighting`], both presets): both
//!   builds hold fire in go-direct (their shared recon, patrol and go-direct
//!   arm writes no trigger, 16-bit `0x10009DB2`, 8-bit `0x10006A10`; the
//!   trigger is written only by the target and attack paths), so R15's tank
//!   drove with its turret silent. Now its turret, turning all the way
//!   round ([`TURRET_LIMIT_DEGREES`]; its chassis' torso limit is 90 and the
//!   LBTs chase it from behind), aims and fires at the attacker it is on
//!   through the attack state's own aim and fire gate.
//! - [`TankArmour`] (`Rules::tank_armour`): at the mission's start, live,
//!   built and undamaged alike, never its structure. **Since R15s every
//!   section's rear armour is set to its front's, then both four times**
//!   ([`TankArmour::RearAsFront`], [`ARMOUR_QUARTERS`], both presets; the
//!   owner: "giving it's rear the same armour as it's front at a smaller
//!   factor makes more sense"). Its rear is authored 0 on five of its
//!   eight sections, which is why R15r needed twenty times
//!   ([`TankArmour::Times`]; twice in R15's first build; their recordings
//!   keep them). [`TankArmour::AsAuthored`] is both builds'.
//!
//! **Measured** (R15s, `r15_tank_tests`, fighting on its way). A scripted
//! pilot walks at the owner's pace (11.9 m/s) straight for the tank. Rear
//! as front x1 dies at 35.6 s (Enhanced) and 72.6 s (Classic); x2 lives on
//! Enhanced and dies at 85.3 s on Classic, before the pilot arrives
//! (105.6 s). **x3 and x4 live in both presets**, and the secondary
//! objective (the player's record 2, completed by record 10 when the three
//! LBTs die) succeeds at 192.7 s (Enhanced) and 206.1 s (Classic). Ignored,
//! it dies on Classic at 155.2 s (x3) and 369.0 s (x4), but not on Enhanced
//! within 600 s at x2 to x4: its turret kills one LBT at 34.9 s, another
//! flees and the third stays about a kilometre behind. (That flee is no
//! table's rule but both builds' withdrawal of a disarmed vehicle, and since
//! R15t bet2's LBTs never take it: [`crate::bet2_lbts`]; measured again
//! there, an ignored tank at x4 outlives 600 s in both presets.)
//!
//! **Its turret went silent again, and why** (R15u). From R19r's flee
//! (`RULE` 71: a disarmed LBT's flee holds, where before it flipped back
//! to attack every tick) the tank no longer splits its fire between that
//! LBT and another: its fight spends all 20 of its AC10's rounds by about
//! 18 s, and on its way its small laser (90 m) never reaches the LBTs
//! trailing it at 120 to 200 m. The aim and fire gate passed on every
//! opportunity; the weapon choice found nothing to fire. Under
//! [`TankDrive::Armed`] (`RULE` 75, a placeholder, both presets) each
//! go-direct order fills its bins back to the rounds it was built with
//! ([`rearm`]), so its turret fires on its way again; its fight is
//! untouched. [`TankDrive::Fighting`] stays for the recordings made at 66
//! to 74.
//!
//! **The owner's tuning** (`RULE` 79, 2026-10-25; the sweep in
//! `docs/wave5/bet2-tank-tuning.md`): dead when ignored at about 155 s,
//! alive when he arrives at his pace, never winning alone. Its AC10 kills
//! the first LBT on 16 of its 20 rounds by 16 s. Classic keeps that and
//! takes half its rounds back on its way, at x1.75. Enhanced takes
//! [`TankDrive::Split`]: ten rounds into one LBT, ten into a second
//! ([`split_fire`]), none back, so all three LBTs chase it and it needs
//! x5.25.
//!
//! Every recording made before the version, `MERCS_TANK_DRIVE=held` and
//! `MERCS_TANK_ARMOUR=authored` keep both builds'.

use crate::mission_runtime::MissionRuntime;
use mercs_maths::Maths;

/// **What bet2's friendly tank's armour is.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TankArmour {
    /// Both builds': its chassis' own.
    #[default]
    AsAuthored,
    /// That many times its chassis' own, front and rear: 2 in R15's first
    /// build, 20 in R15r's (their recordings keep them).
    Times(u8),
    /// R15s (the owner: "giving it's rear the same armour as it's front at
    /// a smaller factor makes more sense"): every section's rear armour set
    /// to its front's, then both times that many **quarters** (R15u;
    /// [`ARMOUR_QUARTERS`] in both presets).
    RearAsFront(u16),
}

impl TankArmour {
    /// What the armour is multiplied by (1 as authored).
    #[must_use]
    pub fn factor(self) -> f32 {
        match self {
            TankArmour::AsAuthored => 1.0,
            TankArmour::Times(k) => f32::from(k.max(1)),
            TankArmour::RearAsFront(q) => f32::from(q.max(1)) / 4.0,
        }
    }

    /// Whether this armour touches the tank at all.
    #[must_use]
    pub fn changes(self) -> bool {
        match self {
            TankArmour::AsAuthored => false,
            TankArmour::Times(k) => k > 1,
            TankArmour::RearAsFront(_) => true,
        }
    }
}

/// **When bet2's friendly tank takes an order that sends it somewhere.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TankDrive {
    /// Both builds': only once it is out of the excursion it is holding.
    #[default]
    Held,
    /// R15's: as the order comes, its excursion cleared; on its way it
    /// holds fire, as every actor in go-direct does in both builds (their
    /// shared recon, patrol and go-direct arm writes no trigger: 16-bit
    /// `0x10009DB2`, 8-bit `0x10006A10`).
    Ordered,
    /// R15s (the owner: "It has a turret, so it should be aiming that at
    /// the hostiles and fighting back while moving in the player's
    /// direction"): as [`TankDrive::Ordered`], and on its way its turret
    /// aims and fires at the last unit whose damage reached it
    /// ([`crate::mech::MechState::last_damaged_by`]) through the attack
    /// state's own aim and fire gate. **Its turret had nothing to fire once
    /// the LBTs stopped flipping in and out of flee** (R15u): its fight spends
    /// every AC10 round by about 18 s, and its small laser reaches 90 m while
    /// the LBTs trail it at 120 to 200 m. Kept for the recordings made at
    /// `RULE` 66 to 72.
    Fighting,
    /// R15u (`RULE` 75, a placeholder): as [`TankDrive::Fighting`], and each
    /// time its order sends it on its way its ammunition bins are filled
    /// back to the rounds it was built with ([`rearm`]), so its turret has
    /// rounds to fire on its way. Its fight before that is untouched.
    Armed,
    /// R15u's ration (a lever value, `RULE` 75; the owner: "It also needs
    /// to live long enough to be saved by the player. It's about finding
    /// that sweet spot."): as [`TankDrive::Armed`], its bins filled to that
    /// many quarters (1 to 3) of the rounds it was built with, never below
    /// what it still has.
    Rationed(u8),
    /// The owner's tuning (`RULE` 79, Enhanced's): as [`TankDrive::Fighting`],
    /// no rounds back on its way, and its fight turns on a second LBT once
    /// half its built rounds are spent ([`split_fire`]), so no LBT dies in
    /// it and all three are left for the player.
    Split,
}

impl TankDrive {
    /// Whether the order breaks it off its excursion.
    #[must_use]
    pub fn breaks_off(self) -> bool {
        matches!(
            self,
            TankDrive::Ordered
                | TankDrive::Fighting
                | TankDrive::Armed
                | TankDrive::Rationed(_)
                | TankDrive::Split
        )
    }

    /// Whether its turret aims and fires on its way.
    #[must_use]
    pub fn fights(self) -> bool {
        matches!(
            self,
            TankDrive::Fighting | TankDrive::Armed | TankDrive::Rationed(_) | TankDrive::Split
        )
    }

    /// Whether its fight splits its rounds between two LBTs.
    #[must_use]
    pub fn splits(self) -> bool {
        self == TankDrive::Split
    }

    /// How many quarters of its built rounds its go-direct order fills its
    /// bins to: 4 armed, 1 to 3 rationed, 0 otherwise.
    #[must_use]
    pub fn rearm_quarters(self) -> u8 {
        match self {
            TankDrive::Armed => 4,
            TankDrive::Rationed(q) => q.clamp(1, 3),
            _ => 0,
        }
    }
}

/// The scenes and groups the two rules reach: bet2's friendly tank, group 4
/// (the owner named it alone).
pub const TANKS: &[(&str, u8)] = &[("bet2scn1", 4)];

/// How far the tank's turret turns either way under [`TankDrive::Fighting`]
/// (its chassis' torso limit is 90).
pub const TURRET_LIMIT_DEGREES: f32 = 180.0;

/// What both presets multiply the tank's armour by, its rear as its front,
/// in quarters (16, four times: R15s's, one step above its threshold of 3;
/// see the module doc).
pub const ARMOUR_QUARTERS: u16 = 16;

/// **The two rules for `scene`, once, at the mission's start** (before its
/// first tick): under [`TankArmour::Times`] every class 4 AI actor of a
/// group [`TANKS`] names for the scene has its armour multiplied; under
/// [`TankDrive::Ordered`] the runtime is told which group's record changes
/// break its actors off ([`MissionRuntime::tank_drive_group`]). Returns the
/// AI slots whose armour it multiplied.
pub fn apply(
    runtime: &mut MissionRuntime,
    scene: &str,
    armour: TankArmour,
    drive: TankDrive,
) -> Vec<usize> {
    let group = TANKS
        .iter()
        .find(|(s, _)| s.eq_ignore_ascii_case(scene))
        .map(|(_, g)| *g);
    runtime.tank_drive_group = group.filter(|_| drive.breaks_off());
    runtime.tank_fights_on_its_way = group.is_some() && drive.fights();
    runtime.tank_rearms = if group.is_some() {
        drive.rearm_quarters()
    } else {
        0
    };
    // Under `Split` its fight turns at half the rounds it was built with.
    runtime.tank_split_at = group.filter(|_| drive.splits()).and_then(|group| {
        let tank = runtime.ai.iter().find(|a| {
            a.group == group && a.mech.spec.actor_class == crate::mech::REVERSE_COUPLED_CLASS
        })?;
        let built: i32 = tank
            .mech
            .spec
            .ammunition
            .iter()
            .filter(|b| b.rounds != crate::ammunition::UNLIMITED)
            .map(|b| b.rounds)
            .sum();
        Some((group, built / 2))
    });
    // Its turret turns all the way round under `Fighting`: the chassis' torso
    // limit is 90 degrees, and the LBTs that chase it sit behind it.
    if runtime.tank_fights_on_its_way {
        for actor in &mut runtime.ai {
            if Some(actor.group) == group
                && actor.mech.spec.actor_class == crate::mech::REVERSE_COUPLED_CLASS
            {
                actor.mech.spec.torso_pan_limit_degrees = TURRET_LIMIT_DEGREES;
            }
        }
    }
    let mut scaled = Vec::new();
    if !armour.changes() {
        return scaled;
    }
    for (slot, actor) in runtime.ai.iter_mut().enumerate() {
        if Some(actor.group) == group
            && actor.mech.spec.actor_class == crate::mech::REVERSE_COUPLED_CLASS
        {
            if matches!(armour, TankArmour::RearAsFront(_)) {
                rear_as_front(&mut actor.mech);
            }
            crate::difficulty::scale_armour(&mut actor.mech, armour.factor());
            scaled.push(slot);
        }
    }
    scaled
}

/// Every section's rear armour set to its front's: built, live, undamaged
/// and at death alike, before any factor.
pub fn rear_as_front(mech: &mut crate::mech::MechState) {
    let built = mech.spec.sections.iter_mut();
    let live = mech.sections.iter_mut();
    let undamaged = mech.undamaged.iter_mut();
    for section in built.chain(live).chain(undamaged) {
        section.rear_armor = section.front_armor;
    }
    if let Some(at_death) = &mut mech.sections_at_death {
        for section in at_death {
            section.rear_armor = section.front_armor;
        }
    }
}

/// **Group `group`'s record change has broken it off for a go-direct
/// order** ([`breaks_off`]): under [`TankDrive::Armed`] and
/// [`TankDrive::Rationed`] ([`MissionRuntime::tank_rearms`]) every live
/// class 4 actor of the group has each ammunition bin filled back to the
/// rounds its chassis was built with ([`crate::mech::ChassisSpec::ammunition`]),
/// or to that many quarters of them (rounded, at least one), never below
/// what it still has. Returns how many bins it filled; nothing under any
/// other drive.
pub fn rearm(runtime: &mut MissionRuntime, group: u8) -> usize {
    let quarters = i32::from(runtime.tank_rearms.min(4));
    if quarters == 0 || runtime.tank_drive_group != Some(group) {
        return 0;
    }
    let mut filled = 0;
    for actor in &mut runtime.ai {
        if actor.group != group
            || actor.mech.destroyed
            || actor.mech.spec.actor_class != crate::mech::REVERSE_COUPLED_CLASS
        {
            continue;
        }
        let mech = &mut actor.mech;
        for bin in &mut mech.ammunition {
            let built = mech
                .spec
                .ammunition
                .iter()
                .find(|b| b.class_index == bin.class_index)
                .map(|b| b.rounds);
            let ration = built
                .filter(|rounds| *rounds != crate::ammunition::UNLIMITED && *rounds > 0)
                .map(|rounds| ((rounds * quarters + 2) / 4).max(1));
            if let Some(rounds) = ration
                && bin.rounds < rounds
            {
                bin.rounds = rounds;
                filled += 1;
            }
        }
    }
    runtime.tank_rearmed += filled;
    filled
}

/// **What AI actor `index`, on its way under [`TankDrive::Fighting`], turns
/// its turret on**: bet2's tank's group, in go-direct. It keeps the attacker
/// it is on while that one stands, and otherwise takes the last unit whose
/// damage reached it, so the turret settles rather than swinging to each
/// new hit. The runtime's default (both builds') is never.
pub fn fights_on_its_way(runtime: &mut MissionRuntime, index: usize) -> Option<u16> {
    if !runtime.tank_fights_on_its_way {
        return None;
    }
    let actor = runtime.ai.get(index)?;
    if Some(actor.group) != runtime.tank_drive_group {
        return None;
    }
    let last = actor
        .mech
        .last_damaged_by
        .and_then(|h| u16::try_from(h).ok());
    let standing = |runtime: &MissionRuntime, handle: u16| {
        runtime.ai.iter().any(|a| {
            !a.mech.destroyed
                && runtime
                    .actor_handles
                    .get(a.actor_index)
                    .copied()
                    .flatten()
                    .is_some_and(|h| h.0 == handle)
        })
    };
    let kept = runtime
        .tank_turret_target
        .filter(|(at, handle)| *at == index && standing(runtime, *handle))
        .map(|(_, handle)| handle);
    let target = kept.or(last.filter(|h| standing(runtime, *h)))?;
    runtime.tank_turret_target = Some((index, target));
    Some(target)
}

/// **The owner's split** ([`TankDrive::Split`]; the owner: "have it change
/// target to dispense half of it's AC10 payload into one of the LBT's and
/// the other half into a second, drawing the fight out a bit more"): AI
/// actor `index`, of the group [`MissionRuntime::tank_split_at`] names, in
/// its fight (the attack state), spends its rounds down to that mark on the
/// actor it is on, then turns on the nearest other standing actor of that
/// one's group and holds it while it stands. It turns once, the first time
/// its rounds reach the mark: a latch, so the rule is the same at any
/// number of updates a frame. Nothing for any other actor, and nothing by
/// default.
pub fn split_fire(runtime: &mut MissionRuntime, index: usize) {
    let Some((group, at)) = runtime.tank_split_at else {
        return;
    };
    let Some(actor) = runtime.ai.get(index) else {
        return;
    };
    if actor.group != group || actor.mech.destroyed {
        return;
    }
    let handle_of = |runtime: &MissionRuntime, slot: usize| {
        runtime
            .actor_handles
            .get(runtime.ai[slot].actor_index)
            .copied()
            .flatten()
            .map(|h| h.0)
    };
    let standing = |runtime: &MissionRuntime, handle: u16| {
        (0..runtime.ai.len())
            .find(|&s| !runtime.ai[s].mech.destroyed && handle_of(runtime, s) == Some(handle))
    };
    if let Some((holder, held)) = runtime.tank_split_held
        && holder == index
    {
        if standing(runtime, held).is_some() {
            hold(runtime, index, held);
        } else {
            runtime.tank_split_held = None;
        }
        return;
    }
    if runtime.tank_split_done {
        return;
    }
    let rounds: i32 = actor
        .mech
        .ammunition
        .iter()
        .filter(|b| b.rounds != crate::ammunition::UNLIMITED)
        .map(|b| b.rounds)
        .sum();
    if rounds > at {
        return;
    }
    let current = actor.rules.targets.working;
    let from = actor.mech.position;
    runtime.tank_split_done = true;
    let Some(first) = standing(runtime, current) else {
        return;
    };
    let quarry = runtime.ai[first].group;
    let next = (0..runtime.ai.len())
        .filter(|&s| s != first && runtime.ai[s].group == quarry && !runtime.ai[s].mech.destroyed)
        .filter_map(|s| {
            let p = runtime.ai[s].mech.position;
            Some((
                (p.x - from.x).hypotenuse(p.z - from.z),
                handle_of(runtime, s)?,
            ))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, handle)) = next {
        runtime.tank_split_held = Some((index, handle));
        hold(runtime, index, handle);
    }
}

/// Its working and persistent targets on `handle`, and the enemy a
/// navigating manoeuvre aims at.
fn hold(runtime: &mut MissionRuntime, index: usize, handle: u16) {
    let actor = &mut runtime.ai[index];
    actor.rules.targets.working = handle;
    actor.rules.targets.persistent = handle;
    if let Some(enemy) = &mut actor.manoeuvre.saved_enemy {
        enemy.0 = handle;
    }
}

/// **Whether group `group`'s change to record `record` of star `star`
/// breaks its actors off a saved excursion**: under [`TankDrive::Ordered`]
/// for the tank's group ([`MissionRuntime::tank_drive_group`]), where the
/// record is of a go-direct kind.
#[must_use]
pub fn breaks_off(runtime: &MissionRuntime, group: u8, star: usize, record: Option<usize>) -> bool {
    runtime.tank_drive_group == Some(group)
        && record
            .and_then(|record| runtime.mission.spec.stars.get(star)?.objectives.get(record))
            .is_some_and(|o| matches!(o.kind_mask, 0x20 | 0x100 | 0x200 | 0x400))
}
