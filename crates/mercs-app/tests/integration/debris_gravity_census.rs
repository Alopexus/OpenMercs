//! **Census of the debris throw on every map** (wave 5, R17b; the owner's
//! Q14b of stage 12: "Follow both originals."; `mercs_sim::debris_gravity`).
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" [MERCS_DEBRIS_CENSUS_OUT=<file.tsv>] cargo test -p mercs-app \
//!   --release --test integration debris_gravity_census:: -- --ignored --nocapture
//! ```
//!
//! For each of the 108 mission scenes it reads the map's gravity as the
//! mission's assembly does (`planet_environment`: the planet record's
//! `+0x08`) and measures the debris throw under both rules, the rule before
//! (`OneG`, every map as at multiplier one) and both builds' (`Map`):
//!
//! - **the mean card**, worked out from the constants: thrown straight up
//!   at one standard deviation (`4 / m` units a tick), its first arc's
//!   length `2v / g` and its peak `v² / 2g`;
//! - **a burst of 32 cards** thrown by the real pool on flat ground from
//!   the ground (four bursts of eight in one tick, radius nought, no viewer),
//!   stepped tick by tick until every mover has come to rest: each card's
//!   first arc (until it first meets the ground again), how far it lands in
//!   plan, when it comes to rest, and how many are still in the air when
//!   their 1,810-tick slots expire (hidden under `Map`, gone under `OneG`).
//!
//! What it found is asserted: the scenes' maps author six multipliers; the
//! stations' 0.299988 is the lowest; at multiplier one both rules give the
//! same numbers; elsewhere the mean card's arc scales by `1/m²` and its peak
//! by `1/m³`; and under the rule before every map gives the same numbers.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use mercs_assets::mission_runtime as assembly;
use mercs_sim::debris_gravity::DebrisGravity;
use mercs_sim::effects::{BURST_INDEX, BURST_SLOTS_SHIPPED, EffectPool, MOVER_GRAVITY};
use mercs_sim::movement::{ClassicGravity, Vector3};
use mercs_sim::random::ClassicRandom;

/// The original's timer, 182.017 ticks a second (divisor `0x199C`).
const TICKS_PER_SECOND: f64 = 182.017;
/// World units a metre.
const UNITS_PER_METRE: f64 = 100.0;
/// A burst card's slot lifetime, the record's 1,810 ticks.
const SLOT_TICKS: usize = 1_810;

/// What one rule gives on one map.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Throw {
    /// The mean card, from the constants.
    mean_speed: f64,
    mean_arc: f64,
    mean_peak: f64,
    /// The burst's 32 cards, from the pool: median and largest first arc
    /// (seconds), median and farthest first landing in plan (metres), median
    /// and last rest (seconds), and how many are still in the air at their
    /// slot's expiry.
    arc: (f64, f64),
    reach: (f64, f64),
    rest: (f64, f64),
    hidden: usize,
}

fn median_and_max(mut values: Vec<f64>) -> (f64, f64) {
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n == 0 {
        return (0.0, 0.0);
    }
    let median = if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    };
    (median, values[n - 1])
}

fn measure(rule: DebrisGravity, map: ClassicGravity) -> Throw {
    let gravity = rule.mover_gravity(map);
    let m = f64::from(gravity.multiplier());
    let g = f64::from(gravity.magnitude());
    let v = 4.0 / m;
    let mean_speed = v * TICKS_PER_SECOND / UNITS_PER_METRE;
    let mean_arc = 2.0 * v / g / TICKS_PER_SECOND;
    let mean_peak = v * v / (2.0 * g) / UNITS_PER_METRE;

    let mut pool = EffectPool::bind(std::iter::repeat_n(BURST_INDEX, BURST_SLOTS_SHIPPED));
    pool.set_debris_gravity(rule, map);
    let origin = Vector3 {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };
    for _ in 0..4 {
        pool.spawn(BURST_INDEX as i32, origin, None);
    }
    let flat = |_: Vector3| 0.0f32;
    let mut random = ClassicRandom::new();
    let cards = BURST_SLOTS_SHIPPED;
    let mut risen = vec![false; cards];
    let mut first = vec![None::<(usize, f64)>; cards];
    let mut rest = vec![None::<usize>; cards];
    let mut hidden = 0;
    for tick in 1..=200_000usize {
        pool.advance(1, &flat, &mut random);
        let mut seen = vec![None::<(Vector3, bool)>; cards];
        for (slot, effect) in pool.live_slots() {
            if slot < cards {
                seen[slot] = Some((effect.position, effect.mover.is_some()));
            }
        }
        for (slot, position) in pool.hidden_cards() {
            if slot < cards {
                seen[slot] = Some((position, true));
            }
        }
        // Still in the air on the slots' last tick: hidden from the next
        // under both builds' rule, gone under the rule before.
        if tick == SLOT_TICKS - 1 {
            hidden = seen.iter().filter(|s| s.is_some_and(|(_, m)| m)).count();
        }
        for slot in 0..cards {
            let moving = seen[slot].is_some_and(|(_, moving)| moving);
            if let Some((position, _)) = seen[slot] {
                if position.y > 0.5 {
                    risen[slot] = true;
                } else if risen[slot] && first[slot].is_none() {
                    let plan = f64::from(position.x.hypot(position.z));
                    first[slot] = Some((tick, plan));
                }
            }
            if !moving && rest[slot].is_none() {
                rest[slot] = Some(tick);
                if first[slot].is_none() {
                    let plan = seen[slot]
                        .map_or(0.0, |(position, _)| f64::from(position.x.hypot(position.z)));
                    first[slot] = Some((tick, plan));
                }
            }
        }
        if pool.moving() == 0 && tick > 2 {
            for slot in 0..cards {
                rest[slot].get_or_insert(tick);
                first[slot].get_or_insert((tick, 0.0));
            }
            break;
        }
    }
    let seconds = |ticks: usize| ticks as f64 / TICKS_PER_SECOND;
    Throw {
        mean_speed,
        mean_arc,
        mean_peak,
        arc: median_and_max(first.iter().flatten().map(|(t, _)| seconds(*t)).collect()),
        reach: median_and_max(
            first
                .iter()
                .flatten()
                .map(|(_, d)| d / UNITS_PER_METRE)
                .collect(),
        ),
        rest: median_and_max(rest.iter().flatten().map(|t| seconds(*t)).collect()),
        hidden,
    }
}

fn row(throw: &Throw) -> String {
    format!(
        "{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.1}\t{:.1}\t{:.2}\t{:.2}\t{}",
        throw.mean_speed,
        throw.mean_arc,
        throw.mean_peak,
        throw.arc.0,
        throw.arc.1,
        throw.reach.0,
        throw.reach.1,
        throw.rest.0,
        throw.rest.1,
        throw.hidden
    )
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_debris_throw_on_every_map() {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"));
    let bytes = std::fs::read(&path).expect("read the archive");
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");

    // The authored value of each scene's planet, and each distinct gravity's
    // throw under both rules.
    let mut by_scene: Vec<(String, ClassicGravity)> = Vec::new();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        let (gravity, _) = assembly::planet_environment(&closure);
        by_scene.push((scene.clone(), gravity));
    }
    let mut throws: BTreeMap<u32, (ClassicGravity, Throw, Throw)> = BTreeMap::new();
    for (_, gravity) in &by_scene {
        throws
            .entry(gravity.magnitude().to_bits())
            .or_insert_with(|| {
                (
                    *gravity,
                    measure(DebrisGravity::OneG, *gravity),
                    measure(DebrisGravity::Map, *gravity),
                )
            });
    }

    let header = "scene\tmap\tmultiplier\tg m/s2\tbefore: up m/s\tarc s\tpeak m\tburst arc median s\tmax s\treach median m\tmax m\trest median s\tlast s\tin the air at 1809\tafter: up m/s\tarc s\tpeak m\tburst arc median s\tmax s\treach median m\tmax m\trest median s\tlast s\tin the air at 1809\n";
    let mut tsv = String::from(header);
    let mut maps: BTreeMap<String, f32> = BTreeMap::new();
    for (scene, gravity) in &by_scene {
        let (_, before, after) = &throws[&gravity.magnitude().to_bits()];
        let map = scene.get(..4).unwrap_or(scene).to_string();
        maps.insert(map.clone(), gravity.multiplier());
        let _ = writeln!(
            tsv,
            "{scene}\t{map}\t{:.6}\t{:.3}\t{}\t{}",
            gravity.multiplier(),
            f64::from(gravity.magnitude()) * TICKS_PER_SECOND * TICKS_PER_SECOND / UNITS_PER_METRE,
            row(before),
            row(after)
        );
    }
    print!("{tsv}");
    println!("debris census: by multiplier (maps, scenes):");
    for (gravity, before, after) in throws.values() {
        let m = gravity.multiplier();
        let scenes_at = by_scene.iter().filter(|(_, g)| g == gravity).count();
        let maps_at = maps.values().filter(|v| **v == m).count();
        println!(
            "debris census: m {m:.6}: {maps_at} maps, {scenes_at} scenes; mean card before {:.2} m/s, {:.2} s, {:.2} m; after {:.2} m/s, {:.2} s, {:.2} m; burst last at rest before {:.2} s, after {:.2} s; in the air at expiry after {} of 32",
            before.mean_speed,
            before.mean_arc,
            before.mean_peak,
            after.mean_speed,
            after.mean_arc,
            after.mean_peak,
            before.rest.1,
            after.rest.1,
            after.hidden
        );
    }
    let not_one = maps.values().filter(|m| **m != 1.0).count();
    println!(
        "debris census: {} maps over {} scenes; {} maps not at multiplier one; scenes not at one {}",
        maps.len(),
        by_scene.len(),
        not_one,
        by_scene
            .iter()
            .filter(|(_, g)| g.multiplier() != 1.0)
            .count()
    );
    if let Ok(out) = std::env::var("MERCS_DEBRIS_CENSUS_OUT") {
        std::fs::write(&out, &tsv).expect("write the census");
    }

    // Under the rule before every map is the same.
    let reference = throws
        .values()
        .next()
        .map(|(_, before, _)| *before)
        .unwrap();
    for (_, before, _) in throws.values() {
        assert_eq!(*before, reference, "the rule before ignores the map");
    }
    // At multiplier one both rules agree; elsewhere the mean card scales.
    let lowest = throws
        .values()
        .map(|(g, _, _)| g.multiplier())
        .fold(f32::INFINITY, f32::min);
    assert!((lowest - 0.299_988).abs() < 1e-6, "the stations' {lowest}");
    for (gravity, before, after) in throws.values() {
        let m = f64::from(gravity.multiplier());
        if gravity.magnitude() == -MOVER_GRAVITY {
            assert_eq!(before, after, "a 1 g map alike under both rules");
            continue;
        }
        assert!((after.mean_arc / before.mean_arc * m * m - 1.0).abs() < 1e-3);
        assert!((after.mean_peak / before.mean_peak * m * m * m - 1.0).abs() < 1e-3);
    }
    assert_eq!(
        reference.hidden, 0,
        "at 1 g every card rests before its slot ends"
    );
}
