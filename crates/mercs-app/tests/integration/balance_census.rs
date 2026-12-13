//! **The balance pass's census** (`RULE` 96, ADR 0176): what
//! `WeaponPace::Rebalanced`, Enhanced's from 96, changes against
//! `WeaponPace::Retimed`, Enhanced's before it and the control, and against
//! the records as recovered, Classic's.
//!
//! ```text
//! cargo test -p mercs-app --test integration balance_census:: -- --nocapture
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --test integration balance_census:: -- --ignored --nocapture
//! ```
//!
//! **The fight suites fly no flight rules**: they build their runtimes
//! without `FlightRules`, so a green fight suite says nothing about a pace.
//! This census reads the paced classes directly.
//!
//! The first test needs no archive: every catalog record's damage, cycle
//! and offered range under each pace, and a check that a record differs
//! between `retimed` and `rebalanced` only where the balance pass's table
//! has its row. The second reads the archive's Mechs: for each spawnable
//! Mech that mounts an AC/10, an AC/20 or a Gauss rifle, the time its
//! ballistics alone take to strip a fresh target's centre torso (its front
//! armour and structure, at Enhanced's durability, 1.0), every round
//! landing there, from a standing start with every weapon ready, without
//! heat, ammunition or misses. It is the weapons' arithmetic on the
//! archive's own loadouts and armour, not a fight.
//!
//! The third does the same for the other weapons
//! (`docs/BALANCE_PROPOSAL_OTHER_WEAPONS.md`) against the whole target
//! (every section's front armour and structure): the proposal's yardstick
//! weapons one at a time, then each spawnable Mech that mounts a missile,
//! machine gun, pulse laser or PPC the pass changes, with its whole
//! loadout. Each twice: cold (heat not counted) and riding the overheat
//! line (a cycle opens only while the Mech's heat plus the cycle's stays
//! under 80, the Mech's own dissipation; one weapon alone takes ten single
//! sinks), which is where a pulse laser's burst and an LRM's new heat show.

use crate::common::archive;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::heat::OVERHEAT_THRESHOLD;
use mercs_sim::mech::ChassisSpec;
use mercs_sim::weapon_catalog::{CATALOG_LEN, entry_at, index_of};
use mercs_sim::weapons::{
    RANGED, REBALANCED, WeaponClass, WeaponPace, paced, range_row, rebalance,
};

/// The simulation's ticks a second.
const TICKS_PER_SECOND: f32 = 181.0;
/// World units a metre.
const UNITS_PER_METRE: f32 = 100.0;
/// The three paces, the control first.
const PACES: [WeaponPace; 3] = [
    WeaponPace::Recovered,
    WeaponPace::Retimed,
    WeaponPace::Rebalanced,
];
/// The centre torso's index in a Mech's sections.
const CENTRE_TORSO: usize = 2;
/// Enhanced's durability (`Rules::ENHANCED.durability_scale`).
const ENHANCED_DURABILITY: f32 = 1.0;
/// How long a matchup is followed before it is called a stand-off.
const LONGEST_SECONDS: f32 = 600.0;

/// A record's figures; its cycle first round to first round
/// (`WeaponClass::period_ticks`), so a salvo's is the recycle plus every
/// missile's cadence.
fn figures(class: &WeaponClass) -> String {
    let cycle = class.period_ticks() as f32 / TICKS_PER_SECOND;
    let volley = class.damage_per_projectile * class.projectiles_per_cycle.max(1) as f32;
    format!(
        "{:>5.1} x{:<2} {:>5.2} s {:>5.2}/s {:>6.0} m {:>4.1} heat",
        class.damage_per_projectile,
        class.projectiles_per_cycle,
        cycle,
        volley / cycle.max(f32::EPSILON),
        class.maximum_range_units.min(9_999_900.0) / UNITS_PER_METRE,
        class.heat_per_shot,
    )
}

/// **Every record under each pace**, and the balance pass changes a record
/// only where its table has a row.
#[test]
fn every_record_under_each_pace() {
    println!(
        "record     index | recovered: damage x shots, cycle, dmg/s, offered range, heat | retimed | rebalanced"
    );
    let mut changed = Vec::new();
    for index in 0..CATALOG_LEN as u32 {
        let entry = entry_at(index).expect("a record");
        let [recovered, retimed, rebalanced] =
            PACES.map(|pace| paced(entry.class, Some(index), pace));
        let mark = if retimed == rebalanced { " " } else { "*" };
        println!(
            "{mark}{:<9} {index:>5} | {} | {} | {}",
            entry.name,
            figures(&recovered),
            figures(&retimed),
            figures(&rebalanced)
        );
        if retimed != rebalanced {
            changed.push(entry.name);
            assert!(rebalance(index).is_some(), "{} has no row", entry.name);
        }
    }
    println!(
        "{} records changed from retimed by the balance pass ({} rows): {changed:?}",
        changed.len(),
        REBALANCED.len()
    );
}

/// **The range pass's census** (`RULE` 103, ADR 0205): every record whose
/// class `WeaponPace::Ranged`, Enhanced's from 103, changes from
/// `WeaponPace::Rebalanced`, Enhanced's at 96 to 102 and the control, with
/// its figures under each and its heat a cycle and a second; and a check
/// that a record differs only where the range pass's table has its row,
/// and that every row changes its record.
#[test]
fn every_record_under_the_range_pass() {
    println!(
        "record     index | rebalanced: damage x shots, cycle, dmg/s, offered range, heat a shot | ranged | heat a cycle, heat/s: rebalanced -> ranged"
    );
    let mut changed = Vec::new();
    for index in 0..CATALOG_LEN as u32 {
        let entry = entry_at(index).expect("a record");
        let [rebalanced, ranged] = [WeaponPace::Rebalanced, WeaponPace::Ranged]
            .map(|pace| paced(entry.class, Some(index), pace));
        assert_eq!(
            rebalanced != ranged,
            range_row(index).is_some(),
            "{} changes where it has a row",
            entry.name
        );
        if rebalanced == ranged {
            continue;
        }
        changed.push(entry.name);
        let heat = |c: &WeaponClass| {
            let cycle = c.heat_per_shot * c.projectiles_per_cycle.max(1) as f32;
            (cycle, cycle * TICKS_PER_SECOND / c.period_ticks() as f32)
        };
        let (before, before_rate) = heat(&rebalanced);
        let (after, after_rate) = heat(&ranged);
        println!(
            "*{:<9} {index:>5} | {} | {} | {before:.1}, {before_rate:.2}/s -> {after:.1}, {after_rate:.2}/s",
            entry.name,
            figures(&rebalanced),
            figures(&ranged),
        );
    }
    println!(
        "{} records changed from rebalanced by the range pass ({} rows): {changed:?}",
        changed.len(),
        RANGED.len()
    );
    assert_eq!(changed.len(), RANGED.len());
}

/// When `weapons` (each its class, opening a cycle from tick 0 as soon as
/// it is ready, its shots `cadence` apart, its cycles `period_ticks` apart)
/// have done `total` damage, in seconds. With `cooling` (the Mech's
/// dissipation a tick) a weapon opens a cycle only while the Mech's heat
/// plus the cycle's stays under the overheat line (80): a pilot riding the
/// line; without it heat is not counted.
fn time_to(total: f32, weapons: &[WeaponClass], cooling: Option<f32>) -> Option<f32> {
    run(weapons, cooling, true, |done, _| done >= total)
}

/// How long `weapons` fire, every cycle as soon as it is ready and heat
/// not held back, before the Mech's heat reaches the overheat line (80)
/// with `cooling` a tick, in seconds; `None` for never.
fn time_to_overheat(weapons: &[WeaponClass], cooling: f32) -> Option<f32> {
    run(weapons, Some(cooling), false, |_, heat| {
        heat >= OVERHEAT_THRESHOLD
    })
}

/// The firing loop of [`time_to`] and [`time_to_overheat`]: `held` holds a
/// cycle back while it would take the heat over the line; `stop` sees the
/// damage done and the heat after each tick.
fn run(
    weapons: &[WeaponClass],
    cooling: Option<f32>,
    held: bool,
    stop: impl Fn(f32, f32) -> bool,
) -> Option<f32> {
    struct Gun {
        class: WeaponClass,
        ready_at: i32,
        shots_left: i32,
        next_shot: i32,
    }
    let mut guns: Vec<_> = weapons
        .iter()
        .map(|&class| Gun {
            class,
            ready_at: 0,
            shots_left: 0,
            next_shot: 0,
        })
        .collect();
    let longest = (LONGEST_SECONDS * TICKS_PER_SECOND) as i32;
    let mut done = 0.0;
    let mut heat = 0.0_f32;
    for tick in 0..longest {
        if let Some(cooling) = cooling {
            heat = (heat - cooling).max(0.0);
        }
        for gun in &mut guns {
            let shots = gun.class.projectiles_per_cycle.max(1);
            if gun.shots_left == 0 && tick >= gun.ready_at {
                let cycle_heat = gun.class.heat_per_shot * shots as f32;
                if cooling.is_none() || !held || heat + cycle_heat < OVERHEAT_THRESHOLD {
                    gun.shots_left = shots;
                    gun.next_shot = tick;
                    gun.ready_at = tick + gun.class.period_ticks().max(1);
                }
            }
            if gun.shots_left > 0 && tick == gun.next_shot {
                done += gun.class.damage_per_projectile;
                heat += gun.class.heat_per_shot;
                gun.shots_left -= 1;
                gun.next_shot += gun.class.cadence_ticks.max(1);
            }
        }
        if stop(done, heat) {
            return Some(tick as f32 / TICKS_PER_SECOND);
        }
    }
    None
}

/// Whether a record is one the ballistics proposal changes the strike of:
/// an AC/10, an AC/20 or a Gauss rifle.
fn heavy_ballistic(class: &WeaponClass) -> bool {
    class.impact_effect == 11 && (class.weapon_type == 7 || class.damage_per_projectile >= 10.0)
}

/// Every spawnable Mech the archive builds: its pair, its spec and its
/// dissipation a tick.
fn built(bytes: &[u8]) -> Vec<(assembly::SpawnableMech, ChassisSpec, f32)> {
    let catalog = |index: u32| mercs_sim::weapon_catalog::class(index);
    assembly::spawnable_mechs(bytes)
        .into_iter()
        .filter_map(|pair| {
            let mech = assembly::mech_from_pair(
                bytes,
                &pair.chassis,
                &pair.configuration,
                &catalog,
                ENHANCED_DURABILITY,
            )?;
            let cooling = mech.heat.dissipation_per_tick;
            Some((pair, mech.spec, cooling))
        })
        .collect()
}

/// The targets: the most spawned Mech of each weight class, its name and
/// its centre torso's front armour and structure, or with `whole` every
/// section's (front armour and structure summed: the whole Mech stripped).
fn targets(
    built: &[(assembly::SpawnableMech, ChassisSpec, f32)],
    whole: bool,
) -> Vec<(String, f32)> {
    let mut targets = Vec::new();
    for (light, heavy, class) in [
        (0, 39, "light"),
        (40, 59, "medium"),
        (60, 79, "heavy"),
        (80, 200, "assault"),
    ] {
        if let Some((pair, spec, _)) = built
            .iter()
            .filter(|(pair, ..)| (light..=heavy).contains(&pair.tonnage))
            .max_by_key(|(pair, ..)| pair.spawns)
        {
            let name = format!("{} ({})", pair.display_name, pair.chassis);
            if whole {
                let total: f32 = spec
                    .sections
                    .iter()
                    .map(|s| s.front_armor + s.internal)
                    .sum();
                println!(
                    "target ({class}): {name} {} t, every section's armour and structure = {total:.0}",
                    pair.tonnage
                );
                targets.push((name, total));
                continue;
            }
            let section = spec.sections[CENTRE_TORSO];
            let total = section.front_armor + section.internal;
            println!(
                "target ({class}): {} {} t, centre torso {:.0} armour + {:.0} structure = {total:.0}",
                pair.display_name, pair.tonnage, section.front_armor, section.internal
            );
            targets.push((pair.display_name.clone(), total));
        }
    }
    targets
}

/// **Time to strip a fresh centre torso**, each spawnable Mech mounting a
/// heavy ballistic against the most spawned Mech of each weight class,
/// with its autocannons and Gauss rifles alone, under each pace.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn time_to_strip_a_centre_torso_with_the_ballistics() {
    let bytes = archive();
    let built = built(&bytes);
    let targets = targets(&built, false);
    println!(
        "shooter (its ballistics) -> target: seconds recovered / retimed / rebalanced (rebalanced against retimed)"
    );
    let mut faster = 0;
    let mut matchups = 0;
    for (pair, spec, _) in &built {
        let mounts: Vec<_> = spec
            .weapons
            .iter()
            .filter(|mount| mount.class.impact_effect == 11)
            .collect();
        if !mounts.iter().any(|mount| heavy_ballistic(&mount.class)) {
            continue;
        }
        let names: Vec<_> = mounts
            .iter()
            .filter_map(|mount| mount.catalog_index.and_then(entry_at))
            .map(|entry| entry.name)
            .collect();
        for (target, total) in &targets {
            let [recovered, retimed, rebalanced] = PACES.map(|pace| {
                let classes: Vec<_> = mounts
                    .iter()
                    .map(|mount| paced(mount.class, mount.catalog_index, pace))
                    .collect();
                time_to(*total, &classes, None)
            });
            let show =
                |t: Option<f32>| t.map_or_else(|| "never".to_string(), |t| format!("{t:.1}"));
            let ratio = match (retimed, rebalanced) {
                (Some(a), Some(b)) if a > 0.0 => format!("x{:.2}", b / a),
                _ => "-".to_string(),
            };
            println!(
                "  {} {} t ({}) -> {target}: {} / {} / {} ({ratio})",
                pair.display_name,
                pair.tonnage,
                names.join(" "),
                show(recovered),
                show(retimed),
                show(rebalanced)
            );
            matchups += 1;
            let as_fast = match (rebalanced, retimed) {
                (Some(b), Some(a)) => b <= a,
                (_, None) => true,
                (None, Some(_)) => false,
            };
            faster += usize::from(as_fast);
        }
    }
    println!("{faster} of {matchups} matchups as fast or faster under the balance pass");
    assert!(matchups > 0, "the archive has Mechs with heavy ballistics");
    assert_eq!(faster, matchups, "no matchup slows under the balance pass");
}

/// Ten single heat sinks' dissipation a tick (1.38 a second,
/// `docs/behavior/heat.md`), for a weapon measured alone.
const TEN_SINKS: f32 = 1.38 / TICKS_PER_SECOND;

/// The other weapons' family of a record with a row, or `None` for the
/// ballistics' (impact 11) and a record with no row.
fn other_family(index: Option<u32>) -> Option<&'static str> {
    let index = index?;
    rebalance(index)?;
    let class = entry_at(index)?.class;
    match (class.weapon_type, class.impact_effect) {
        (_, 11) => None,
        (_, 3) if class.damage_per_projectile < 1.5 => Some("LRM"),
        (_, 3) => Some("SRM"),
        (5, 5) => Some("MG"),
        (0..=2, _) => Some("pulse"),
        (6, _) => Some("PPC"),
        _ => Some("other"),
    }
}

/// `t` in seconds, or "never".
fn show(t: Option<f32>) -> String {
    t.map_or_else(|| "never".to_string(), |t| format!("{t:.1}"))
}

/// `b` against `a`, as a factor.
fn ratio(a: Option<f32>, b: Option<f32>) -> String {
    match (a, b) {
        (Some(a), Some(b)) if a > 0.0 => format!("x{:.2}", b / a),
        _ => "-".to_string(),
    }
}

/// **Time to strip a whole Mech with the other weapons**: the proposal's
/// yardstick weapons alone (ten sinks; and how long each fires without a
/// pause before 80 heat), then each spawnable Mech that mounts a record
/// the other weapons' rows change, its whole loadout, against the most
/// spawned Mech of each weight class, every section's front armour and
/// structure (a centre torso alone falls to most loadouts' first volley);
/// cold and riding the overheat line, under each pace. A Mech whose
/// changed records are only missiles and PPCs is never slower cold under
/// the pass; the pulse lasers and machine guns are meant to be slower, and
/// are counted.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn time_to_strip_a_whole_mech_with_the_other_weapons() {
    let bytes = archive();
    let built = built(&bytes);
    let targets = targets(&built, true);
    println!(
        "weapon alone -> target: cold recovered / retimed / rebalanced (rebalanced against retimed) | at the heat line, ten sinks, the same"
    );
    for name in [
        "LRM20", "cLRM20", "LRM10", "SRM6", "SRM2", "SSRM2", "cSSRM6", "MGun", "SLAS", "SPLAS",
        "MLAS", "MPLAS", "cMPLAS", "LLAS", "LPLAS", "erLLAS", "PPC", "erPPC", "cerPPC", "AC10",
        "AC20", "GAUSS",
    ] {
        let index = index_of(name).expect(name);
        let class = entry_at(index).expect(name).class;
        let burst =
            PACES.map(|pace| time_to_overheat(&[paced(class, Some(index), pace)], TEN_SINKS));
        println!(
            "  {name:<7} fired without a pause reaches 80 heat on ten sinks in: {} / {} / {} s",
            show(burst[0]),
            show(burst[1]),
            show(burst[2]),
        );
        for (target, total) in &targets {
            let [cold, hot] = [None, Some(TEN_SINKS)].map(|cooling| {
                PACES.map(|pace| time_to(*total, &[paced(class, Some(index), pace)], cooling))
            });
            println!(
                "  {name:<7} -> {target}: {} / {} / {} ({}) | {} / {} / {} ({})",
                show(cold[0]),
                show(cold[1]),
                show(cold[2]),
                ratio(cold[1], cold[2]),
                show(hot[0]),
                show(hot[1]),
                show(hot[2]),
                ratio(hot[1], hot[2]),
            );
        }
    }
    println!(
        "shooter (its changed records) -> target: cold r / t / b (b against t) | at the heat line, its own dissipation, the same"
    );
    let mut matchups = 0;
    let mut cold_faster = 0;
    let mut hot_faster = 0;
    let mut slower_without_pulse_or_mg = Vec::new();
    for (pair, spec, cooling) in &built {
        let families: Vec<_> = spec
            .weapons
            .iter()
            .filter_map(|mount| other_family(mount.catalog_index))
            .collect();
        if families.is_empty() {
            continue;
        }
        let only_missiles_and_ppcs = families.iter().all(|f| matches!(*f, "LRM" | "SRM" | "PPC"));
        let names: Vec<_> = spec
            .weapons
            .iter()
            .filter(|mount| other_family(mount.catalog_index).is_some())
            .filter_map(|mount| mount.catalog_index.and_then(entry_at))
            .map(|entry| entry.name)
            .collect();
        for (target, total) in &targets {
            let [cold, hot] = [None, Some(*cooling)].map(|cooling| {
                PACES.map(|pace| {
                    let classes: Vec<_> = spec
                        .weapons
                        .iter()
                        .map(|mount| paced(mount.class, mount.catalog_index, pace))
                        .collect();
                    time_to(*total, &classes, cooling)
                })
            });
            println!(
                "  {} {} t ({}) -> {target}: {} / {} / {} ({}) | {} / {} / {} ({})",
                pair.display_name,
                pair.tonnage,
                names.join(" "),
                show(cold[0]),
                show(cold[1]),
                show(cold[2]),
                ratio(cold[1], cold[2]),
                show(hot[0]),
                show(hot[1]),
                show(hot[2]),
                ratio(hot[1], hot[2]),
            );
            matchups += 1;
            let as_fast = |a: Option<f32>, b: Option<f32>| match (b, a) {
                (Some(b), Some(a)) => b <= a,
                (_, None) => true,
                (None, Some(_)) => false,
            };
            cold_faster += usize::from(as_fast(cold[1], cold[2]));
            hot_faster += usize::from(as_fast(hot[1], hot[2]));
            if only_missiles_and_ppcs && !as_fast(cold[1], cold[2]) {
                slower_without_pulse_or_mg.push(format!("{} -> {target}", pair.display_name));
            }
        }
    }
    println!(
        "{matchups} matchups: {cold_faster} as fast or faster cold, {hot_faster} at the heat line, under the balance pass"
    );
    assert!(matchups > 0, "the archive has Mechs with the other weapons");
    assert!(
        slower_without_pulse_or_mg.is_empty(),
        "missiles and PPCs alone never slow a loadout cold: {slower_without_pulse_or_mg:?}"
    );
}

/// **What a placed impact effect's splash delivers to one Mech inside its
/// reach over its whole life**, in points: the record's damage a tick over
/// its lifetime, in [`mercs_sim::effects::SPLASH_TOTAL_SHARE`] shares, with
/// single player's bypass byte set (every damaging record sweeps).
/// `None` for an effect that does not damage.
fn splash_a_burst(effect: i32) -> Option<f32> {
    let record = usize::try_from(effect)
        .ok()
        .and_then(|index| mercs_sim::effects::TABLE.get(index))?;
    record.damages.then_some(
        record.damage_per_tick
            * record.lifetime_ticks as f32
            * mercs_sim::effects::SPLASH_TOTAL_SHARE,
    )
}

/// **Every record by its effective range** (item 14 of the next ten, the
/// owner: "effective weapon range of all weapons needs to be considered and
/// factored in for damage values, cycle times, DPS"): Enhanced's figures
/// under the balance pass (`WeaponPace::Rebalanced`, Enhanced's at 96 to
/// 102) and under the range pass (`WeaponPace::Ranged`, from 103, ADR
/// 0205), each line led by its pace, and Classic's cycle and direct damage
/// a second beside them. A cycle is first round to first
/// round. The ranges are the record's minimum, the band it is offered in
/// (`maximum_range_units`: the AI's selection, the lock, the HUD's band) and
/// its reach (speed times lifetime, where the shot dies; a falling shot
/// drops before it), with the flight time to the offered maximum. The splash
/// is the impact effect's, one burst on one Mech for its whole life: the
/// spawner places at most three of an effect within 5 m
/// (`mercs_sim::effects::CROWD_LIMIT`), so a salvo's bursts on one Mech are
/// capped by how many are live at once, not by its missile count.
#[test]
fn every_record_by_effective_range() {
    println!(
        "pace | record | index | damage x shots | cycle s | dmg/s | heat a cycle | heat/s | dmg/heat | min m | offered m | reach m | speed m/s | flight s | falls | guided | effect | splash a burst | burst s | classic cycle s | classic dmg/s"
    );
    let columns = [
        ("rebalanced", WeaponPace::Rebalanced),
        ("ranged", WeaponPace::Ranged),
    ];
    for (pace, index) in columns
        .into_iter()
        .flat_map(|column| (0..CATALOG_LEN as u32).map(move |index| (column, index)))
    {
        let (pace, column) = pace;
        let entry = entry_at(index).expect("a record");
        let enhanced = paced(entry.class, Some(index), column);
        let classic = paced(entry.class, Some(index), WeaponPace::Recovered);
        let shots = enhanced.projectiles_per_cycle.max(1) as f32;
        let cycle = enhanced.period_ticks() as f32 / TICKS_PER_SECOND;
        let volley = enhanced.damage_per_projectile * shots;
        let heat = enhanced.heat_per_shot * shots;
        let dps = volley / cycle.max(f32::EPSILON);
        let heat_rate = heat / cycle.max(f32::EPSILON);
        let per_heat = if heat > 0.0 {
            format!("{:.2}", volley / heat)
        } else {
            "cold".to_owned()
        };
        let speed = enhanced.projectile_speed * TICKS_PER_SECOND / UNITS_PER_METRE;
        let offered = enhanced.maximum_range_units.min(9_999_900.0) / UNITS_PER_METRE;
        let flight = if speed > 0.0 { offered / speed } else { 0.0 };
        let (splash, burst) = match splash_a_burst(enhanced.impact_effect) {
            Some(points) => {
                let record = &mercs_sim::effects::TABLE[enhanced.impact_effect as usize];
                (
                    format!("{points:.2}"),
                    format!("{:.2}", record.lifetime_ticks as f32 / TICKS_PER_SECOND),
                )
            }
            None => ("none".to_owned(), "-".to_owned()),
        };
        let classic_cycle = classic.period_ticks() as f32 / TICKS_PER_SECOND;
        let classic_dps = classic.damage_per_projectile
            * classic.projectiles_per_cycle.max(1) as f32
            / classic_cycle.max(f32::EPSILON);
        println!(
            "{pace} | {} | {index} | {:.1} x{} | {cycle:.2} | {dps:.2} | {heat:.1} | {heat_rate:.2} | {per_heat} | {:.0} | {offered:.0} | {:.0} | {speed:.0} | {flight:.2} | {} | {} | {} | {splash} | {burst} | {classic_cycle:.2} | {classic_dps:.2}",
            entry.name,
            enhanced.damage_per_projectile,
            enhanced.projectiles_per_cycle,
            enhanced.minimum_range_units / UNITS_PER_METRE,
            enhanced.range_units() / UNITS_PER_METRE,
            enhanced.falls_under_gravity,
            enhanced.guided,
            enhanced.impact_effect,
        );
    }
    // The missile impact's burst, the LRMs' and SRMs' effect 3: 1/256 a tick
    // for 253 ticks in 7.5 shares.
    let burst = splash_a_burst(3).expect("effect 3 damages");
    assert!((burst - 7.41).abs() < 0.01, "{burst}");
}
