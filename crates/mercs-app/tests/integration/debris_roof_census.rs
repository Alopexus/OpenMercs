//! **Census of debris bouncing off a roof on every map** (wave 5, R17c; the
//! owner's answer to R17b's third debris question: "Agreed, stop cards at
//! the roof, but do so for both enhanced and classic, as it reads as a bug
//! otherwise.", then "Bounce actually."; `mercs_sim::debris_roof`).
//!
//! **Ignored by default.** It needs the original `MW2.PRJ`:
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" [MERCS_DEBRIS_ROOF_CENSUS_OUT=<file.tsv>] cargo test -p mercs-app \
//!   --release --test integration debris_roof_census:: -- --ignored --nocapture
//! ```
//!
//! For each of the 108 mission scenes it assembles the mission and its
//! world as the archive tests do (the support and the scenery a shot stops
//! on, the original's, the ground relief off), and at every actor's start,
//! the player's and each AI slot's, set on the ground under it, throws four
//! bursts of eight debris cards from the mission's own effect pool (its
//! burst slots and their models' radii) at the map's gravity
//! (`DebrisGravity::Map`, both builds'), under both roof rules: through,
//! both builds' and the rule before `RULE` version 78, and bounced, the
//! owner's. Each run steps the pool tick by tick until every mover rests,
//! asking the ground as the runtime does and, under the bounce, the roof
//! through the runtime's own query (`debris_roof::underside` over the
//! scenery's spatial index). It reports, per scene, how high the highest
//! card rose above its start under each rule, how many casts the bounce
//! made, how many met a roof and how many cards were seen sent back down.
//!
//! What it finds is asserted: wherever no card met a roof, the bounce leaves
//! the throw exactly as it was (every card's resting place and the tick the
//! last came to rest), so every map without a roof over an actor's start
//! is unchanged; where one did, no card rose higher under the bounce than
//! through; spa3's cave turns cards back.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::common::stand_ins;
use mercs_app::world;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::debris_gravity::DebrisGravity;
use mercs_sim::debris_roof::{self, DebrisRoof, RoofTally};
use mercs_sim::effects::{BURST_INDEX, EffectPool};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::random::ClassicRandom;
use mercs_sim::scenery_search::TargetIndex;

/// World units a metre.
const UNITS_PER_METRE: f32 = 100.0;
/// The most ticks a run may take: a station's last card rests by 78 s
/// (14,200 ticks) on flat ground.
const MOST_TICKS: usize = 60_000;
/// Four bursts of eight.
const BURSTS: usize = 4;

/// What one burst of 32 came to under one rule.
#[derive(Debug, Clone, PartialEq)]
struct Throw {
    cards: usize,
    /// The highest any card rose above its start, units.
    highest: f32,
    /// The tick the last mover came to rest.
    rested: usize,
    /// Where every card came to rest (live or hidden, by slot), and every
    /// thrown body still known.
    resting: Vec<(usize, [u32; 3])>,
    tally: RoofTally,
    /// Cards seen sent back down (a live card rising on one tick and falling
    /// on the next faster than gravity alone turns it, on a tick the pool
    /// counted a bounce).
    stopped: usize,
}

fn throw(
    runtime: &MissionRuntime,
    template: &EffectPool,
    index: &TargetIndex,
    origin: Vector3,
    rule: DebrisRoof,
) -> Throw {
    let mut pool = template.clone();
    pool.set_debris_gravity(DebrisGravity::Map, runtime.gravity);
    pool.set_debris_roof(rule);
    let mut cards = 0;
    for _ in 0..BURSTS {
        if let mercs_sim::effects::SpawnOutcome::Burst(n) =
            pool.spawn(BURST_INDEX as i32, origin, None)
        {
            cards += n;
        }
    }
    let support = &runtime.support;
    let ground = |at: Vector3| support.height_at(at.x, at.z, at.y);
    let scenery = &runtime.scenery;
    let polygons = &runtime.scenery_polygons;
    let roof = |from: Vector3, to: Vector3| {
        debris_roof::underside(
            from,
            to,
            index.candidates(from, to, scenery.len()),
            scenery,
            polygons,
            |_| false,
        )
    };
    let mut random = ClassicRandom::new();
    let (mut highest, mut rested) = (f32::NEG_INFINITY, MOST_TICKS);
    let mut stopped_slots = std::collections::BTreeSet::new();
    let mut rising: BTreeMap<usize, f32> = BTreeMap::new();
    let turn = 1.5 * runtime.gravity.magnitude();
    for tick in 1..=MOST_TICKS {
        let bounces = pool.roof_tally().bounces;
        pool.advance_under(1, &ground, &roof, &mut random);
        for effect in pool.live() {
            if effect.index == BURST_INDEX {
                highest = highest.max(effect.position.y - origin.y);
            }
        }
        for (_, position) in pool.hidden_cards() {
            highest = highest.max(position.y - origin.y);
        }
        let bounced = pool.roof_tally().bounces > bounces;
        for (slot, effect) in pool.live_slots() {
            let Some(mover) = effect.mover else {
                rising.remove(&slot);
                continue;
            };
            if bounced
                && let Some(before) = rising.get(&slot)
                && mover.velocity.y < before - turn
            {
                stopped_slots.insert(slot);
            }
            if mover.velocity.y > 0.0 {
                rising.insert(slot, mover.velocity.y);
            } else {
                rising.remove(&slot);
            }
        }
        if pool.moving() == 0 {
            rested = tick;
            break;
        }
    }
    let bits = |p: Vector3| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()];
    let mut resting: Vec<(usize, [u32; 3])> = pool
        .live_slots()
        .filter(|(_, effect)| effect.index == BURST_INDEX)
        .map(|(slot, effect)| (slot, bits(effect.position)))
        .collect();
    resting.extend(pool.hidden_cards().map(|(slot, p)| (slot, bits(p))));
    Throw {
        cards,
        highest,
        rested,
        resting,
        tally: pool.roof_tally(),
        stopped: stopped_slots.len(),
    }
}

/// One scene's census.
#[derive(Debug, Default, Clone)]
struct Scene {
    starts: usize,
    cards: usize,
    through_highest: f32,
    stop_highest: f32,
    casts: u64,
    stops: u64,
    stopped: usize,
    starts_roofed: usize,
    /// Starts whose highest card the bounce kept lower than through, and the
    /// lowest such highest rise under the bounce (units): a roof over the
    /// start, not a card meeting an overhang on its way.
    lowered: usize,
    lowest_capped: f32,
}

#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn debris_bounces_off_a_roof_on_every_map() {
    let path = std::path::PathBuf::from(std::env::var("MERCS_PRJ").expect("MERCS_PRJ"));
    let bytes = std::fs::read(&path).expect("read the archive");
    let resources = assembly::bwd_resources(&bytes);
    let scenes = assembly::mission_scenes(&resources);
    assert_eq!(scenes.len(), 108, "every mission scene");
    let only = std::env::var("MERCS_DEBRIS_ROOF_SCENES").ok();

    let mut tsv = String::from(
        "scene\tmultiplier\tstarts\tcards\tthrough: highest rise m\tbounce: highest rise m\tcasts\tbounces\tcards sent down\tstarts where a card met a roof\tstarts whose highest card was lowered\tlowest such highest rise m\n",
    );
    let mut census: BTreeMap<String, Scene> = BTreeMap::new();
    for name in &scenes {
        if only
            .as_deref()
            .is_some_and(|list| !list.split(',').any(|s| s == name))
        {
            continue;
        }
        let closure = assembly::closure_of(&resources, name);
        let groups = mercs_assets::groups::assemble(&closure, |_| None);
        let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
        let Some((mut runtime, report)) =
            assembly::assemble(&bytes, &closure, &groups, &catalog, stand_ins())
        else {
            println!("debris roof census: {name}: does not assemble");
            continue;
        };
        let mission_world = world::assemble(&bytes, &closure);
        mission_world.install(&mut runtime, &report.statics);
        // As the runtime's step sets it (W15, `RULE` 55): only a face that
        // points up holds a card up.
        runtime
            .support
            .set_from_above(runtime.world_collision.supports_from_above());
        // The mission's own pool, its burst slots given their models' radii
        // as the client gives them.
        let library = mercs_assets::effects::effect_library(&closure);
        let models = mercs_app::effects::assemble(&bytes, &library);
        let mut template = runtime.effects.clone();
        for (slot, model) in models.slots.iter().enumerate() {
            if let Some(model) = model.and_then(|m| models.models.get(m)) {
                template.set_slot_radius(slot, model.origin_radius());
            }
        }
        let index = TargetIndex::new(&runtime.scenery);
        // Every actor's start, set on the ground under it, each once.
        let mut starts: Vec<Vector3> = Vec::new();
        let actors = std::iter::once(runtime.pilots[0].mech.position)
            .chain(runtime.ai.iter().map(|a| a.mech.position));
        for at in actors {
            let y = runtime.support.settling_height(at.x, at.z, at.y);
            let start = Vector3 { y, ..at };
            if !starts.iter().any(|s| {
                (s.x - start.x).abs() < 100.0
                    && (s.y - start.y).abs() < 100.0
                    && (s.z - start.z).abs() < 100.0
            }) {
                starts.push(start);
            }
        }
        let mut row = Scene {
            starts: starts.len(),
            through_highest: f32::NEG_INFINITY,
            stop_highest: f32::NEG_INFINITY,
            lowest_capped: f32::INFINITY,
            ..Scene::default()
        };
        for start in &starts {
            let through = throw(&runtime, &template, &index, *start, DebrisRoof::Through);
            let stop = throw(&runtime, &template, &index, *start, DebrisRoof::Bounces);
            assert_eq!(
                through.tally,
                RoofTally::default(),
                "{name}: through casts nothing"
            );
            row.cards += stop.cards;
            row.through_highest = row.through_highest.max(through.highest);
            row.stop_highest = row.stop_highest.max(stop.highest);
            row.casts += stop.tally.casts;
            row.stops += stop.tally.bounces;
            row.stopped += stop.stopped;
            if stop.tally.bounces == 0 {
                // No roof met: the throw exactly as before.
                assert_eq!(
                    (stop.highest, stop.rested, &stop.resting),
                    (through.highest, through.rested, &through.resting),
                    "{name} at {start:?}: no roof met, nothing changes"
                );
            } else {
                row.starts_roofed += 1;
                if stop.highest < through.highest {
                    row.lowered += 1;
                    row.lowest_capped = row.lowest_capped.min(stop.highest);
                }
                assert!(
                    stop.highest <= through.highest,
                    "{name} at {start:?}: a roof never lifts a card higher ({} against {})",
                    stop.highest,
                    through.highest
                );
                println!(
                    "debris roof census: {name} start ({:.0}, {:.0}, {:.0}): {} cards; highest {:.1} m through, {:.1} m bounced; {} casts, {} bounces, {} cards sent down; last at rest tick {} through, {} bounced",
                    start.x,
                    start.y,
                    start.z,
                    stop.cards,
                    through.highest / UNITS_PER_METRE,
                    stop.highest / UNITS_PER_METRE,
                    stop.tally.casts,
                    stop.tally.bounces,
                    stop.stopped,
                    through.rested,
                    stop.rested
                );
            }
        }
        let _ = writeln!(
            tsv,
            "{name}\t{:.6}\t{}\t{}\t{:.1}\t{:.1}\t{}\t{}\t{}\t{}\t{}\t{}",
            runtime.gravity.multiplier(),
            row.starts,
            row.cards,
            row.through_highest / UNITS_PER_METRE,
            row.stop_highest / UNITS_PER_METRE,
            row.casts,
            row.stops,
            row.stopped,
            row.starts_roofed,
            row.lowered,
            if row.lowered > 0 {
                format!("{:.1}", row.lowest_capped / UNITS_PER_METRE)
            } else {
                "-".to_string()
            }
        );
        census.insert(name.clone(), row);
    }
    print!("{tsv}");
    let roofed: Vec<&String> = census
        .iter()
        .filter(|(_, row)| row.stops > 0)
        .map(|(name, _)| name)
        .collect();
    let casts: u64 = census.values().map(|row| row.casts).sum();
    let stops: u64 = census.values().map(|row| row.stops).sum();
    println!(
        "debris roof census: {} scenes; {} with a card bounced off a roof ({}); {casts} casts, {stops} bounces in all",
        census.len(),
        roofed.len(),
        roofed
            .iter()
            .map(|name| name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    if let Ok(out) = std::env::var("MERCS_DEBRIS_ROOF_CENSUS_OUT") {
        std::fs::write(&out, &tsv).expect("write the census");
    }
    if let Some(spa3) = census.get("spa3scn1") {
        // In the cave the highest card turns back under its roof, about
        // 100 m up, where it rose over a kilometre through it.
        assert!(spa3.stops > 0, "spa3's cave turns cards back: {spa3:?}");
        assert!(spa3.lowered > 0, "{spa3:?}");
        assert!(spa3.lowest_capped < 150.0 * UNITS_PER_METRE, "{spa3:?}");
        assert!(spa3.through_highest > 1_000.0 * UNITS_PER_METRE, "{spa3:?}");
    }
}
