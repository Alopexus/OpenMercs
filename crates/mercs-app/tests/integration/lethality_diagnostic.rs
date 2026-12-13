#![cfg_attr(not(feature = "instruments"), allow(dead_code, unused_imports))]
//! **What one shot can do to a fresh Mech**, and which shots can end a mission
//! on the spot.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test --release -p mercs-app --test integration lethality_diagnostic:: -- --ignored --nocapture
//! ```
//!
//! The owner flew a fresh Timber Wolf, took the first shot an enemy Hellbringer
//! fired, and died on the spot with no computer line. **An instant, silent
//! death is a specific path** rather than a lot of damage: the cockpit critical
//! at `0x10037664` destroys the Mech with no message, no gate and no state, and
//! it is reached from the breach-critical attempts a section runs when a hit
//! takes the last of its armour with structure still behind it.
//!
//! So this measures the two links of that chain separately, because they fail
//! differently: **can one weapon breach a fresh section**, and **once breached,
//! how often does a section kill outright**. Both are computed from the
//! archive's own numbers rather than from a fight, so the answer does not
//! depend on where anybody was standing.

use crate::common::archive;
use mercs_assets::mission_runtime as assembly;
use mercs_sim::mech::{ChassisSpec, SECTION_COUNT};
use mercs_sim::weapons::WeaponClass;

fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// The durability lever the client ships at, ADR 0014's doubling.
const SHIPPED_DURABILITY: f32 = 2.0;

/// The eight body locations, in the order a Mech's section array keeps them
/// ([`mercs_sim::damage::BodyLocation`]). **The left torso is second**: this
/// list had the two torsos the other way round until 2026-09-19.
const SECTION_NAMES: [&str; SECTION_COUNT] = [
    "head",
    "left torso",
    "centre torso",
    "right torso",
    "left arm",
    "right arm",
    "left leg",
    "right leg",
];

/// Build one `(chassis, configuration)` pair the archive actually spawns.
fn build_at(bytes: &[u8], chassis: &str, durability: f32) -> Option<(String, ChassisSpec)> {
    let pairs = assembly::spawnable_mechs(bytes);
    let pair = pairs
        .iter()
        .find(|pair| pair.chassis.eq_ignore_ascii_case(chassis))?;
    let mech = assembly::mech_from_pair(
        bytes,
        &pair.chassis,
        &pair.configuration,
        &catalog,
        durability,
    )?;
    Some((pair.display_name.clone(), mech.spec))
}

fn build(bytes: &[u8], chassis: &str) -> Option<(String, ChassisSpec)> {
    build_at(bytes, chassis, SHIPPED_DURABILITY)
}

/// **Which sections one shot can strip**, for the pairing the owner flew.
///
/// A breach is what opens the critical attempts, so a section no single weapon
/// can strip cannot produce an instant death however unlucky the draws are.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn what_one_shot_can_breach_on_a_fresh_mech() {
    let bytes = archive();
    let target = std::env::var("MERCS_TARGET").unwrap_or_else(|_| "timbrwlf".to_string());
    let shooter = std::env::var("MERCS_SHOOTER").unwrap_or_else(|_| "hellbrgr".to_string());

    let (target_name, target_spec) =
        build(&bytes, &target).unwrap_or_else(|| panic!("{target} is not a spawnable chassis"));
    let (shooter_name, shooter_spec) =
        build(&bytes, &shooter).unwrap_or_else(|| panic!("{shooter} is not a spawnable chassis"));

    println!("a fresh {target_name} under fire from a {shooter_name}");
    println!("  durability lever: x{SHIPPED_DURABILITY}");

    // The shooter's weapons, and the worst single shot each can land. A cycle
    // that launches several projectiles lands them one at a time, so the
    // per-projectile figure is what a section actually takes at once.
    println!("  the shooter's weapons, worst single impact first:");
    let mut shots: Vec<(f32, f32, String)> = shooter_spec
        .weapons
        .iter()
        .map(|mount| {
            let class = mount.class;
            let name = mount
                .catalog_index
                .map_or_else(|| "?".to_string(), |index| format!("catalog {index}"));
            (
                class.damage_per_projectile,
                class.damage_per_projectile * class.projectiles_per_cycle as f32,
                name,
            )
        })
        .collect();
    shots.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (per_projectile, per_cycle, name) in &shots {
        println!("    {per_projectile:>6.1} per impact, {per_cycle:>6.1} per cycle   {name}");
    }
    let worst_impact = shots.first().map_or(0.0, |shot| shot.0);
    let worst_cycle = shots.iter().map(|shot| shot.1).fold(0.0f32, f32::max);

    // And what each of the target's sections has in front of its structure.
    println!("  the target's armour, and what it takes to breach it:");
    let mut breachable = Vec::new();
    for (index, name) in SECTION_NAMES.iter().enumerate() {
        let section = target_spec.sections[index];
        let one_shot = worst_impact >= section.front_armor;
        let one_cycle = worst_cycle >= section.front_armor;
        println!(
            "    {name:>13}  front {:>6.1}  rear {:>6.1}  structure {:>6.1}   {}",
            section.front_armor,
            section.rear_armor,
            section.internal,
            match (one_shot, one_cycle) {
                (true, _) => "ONE IMPACT BREACHES IT",
                (false, true) => "one full cycle breaches it",
                (false, false) => "-",
            }
        );
        if one_shot {
            breachable.push(*name);
        }
    }
    println!(
        "  worst single impact {worst_impact:.1}, worst full cycle {worst_cycle:.1}; \
sections one impact can strip: {breachable:?}"
    );

    // **The head is the one that matters**, because its critical list is where
    // the cockpit lives and the cockpit critical kills with no message.
    let head = target_spec.sections[0];
    let head_slots = &target_spec.critical_slots[0];
    println!(
        "  the head holds {} critical assignments: {head_slots:?}",
        head_slots.len()
    );
    println!(
        "  so a head breach needs {:.1} and the worst thing this shooter has is {worst_impact:.1}",
        head.front_armor
    );

    // **And how many hits the head takes at either setting of the lever**,
    // because the answer to *could one shot have done it* turns on which the
    // pilot was flying. The head is the only section small enough for the
    // question to be close.
    println!("  the head, hit by the worst thing this shooter has ({worst_impact:.1} a time):");
    for durability in [1.0, SHIPPED_DURABILITY] {
        let Some((_, spec)) = build_at(&bytes, &target, durability) else {
            continue;
        };
        let head = spec.sections[0];
        let to_breach = (head.front_armor / worst_impact).ceil() as i32;
        let total = head.front_armor + head.internal;
        let to_destroy = (total / worst_impact).ceil() as i32;
        println!(
            "    x{durability}  armour {:>5.1}  structure {:>5.1}   {to_breach} hits to breach it, {to_destroy} to take it off",
            head.front_armor, head.internal
        );
    }

    // Nothing is asserted about the numbers themselves — they are the
    // archive's. What is asserted is that the question was answerable: a
    // shooter with no weapons or a target with no armour would make the whole
    // report meaningless.
    assert!(worst_impact > 0.0, "the shooter has no weapon that lands");
    assert!(
        target_spec.sections.iter().any(|s| s.front_armor > 0.0),
        "the target has no armour anywhere"
    );
}

/// **How often a breached section kills outright**, over the recovered draws.
///
/// `0x10037E7A` runs `rand(0..4)` attempts, each taking `rand(0..99)`: below 20
/// it hits a random one of the section's active assignments, and a draw of
/// exactly 12 destroys the section instead. The cockpit assignment kills the
/// Mech with no message.
///
/// This walks the real generator rather than reasoning about the odds, because
/// the bound is **re-drawn at every check** — the loop's own condition — and
/// that is not a distribution anybody should be estimating by hand.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn how_often_a_breached_head_kills_outright() {
    let bytes = archive();
    let target = std::env::var("MERCS_TARGET").unwrap_or_else(|_| "timbrwlf".to_string());
    let (target_name, spec) =
        build(&bytes, &target).unwrap_or_else(|| panic!("{target} is not a spawnable chassis"));

    // The cockpit's own family, as `critical_hit` selects on it: the code
    // divided by 100.
    const COCKPIT_FAMILY: u16 = 77;
    let head_slots = &spec.critical_slots[0];
    let cockpit_slots = head_slots
        .iter()
        .filter(|code| *code / 100 == COCKPIT_FAMILY)
        .count();

    let trials = 100_000;
    let mut random = mercs_sim::random::ClassicRandom::new();
    let mut killed = 0u64;
    let mut section_lost = 0u64;
    for _ in 0..trials {
        let mut attempt = 0;
        let mut active: Vec<u16> = head_slots.clone();
        loop {
            if attempt >= random.modulo(5) {
                break;
            }
            attempt += 1;
            let draw = random.modulo(100);
            if draw >= 20 || active.is_empty() {
                continue;
            }
            if draw == 12 {
                section_lost += 1;
                break;
            }
            let slot = random.modulo(active.len() as i32) as usize;
            if active[slot] / 100 == COCKPIT_FAMILY {
                killed += 1;
                break;
            }
            active.remove(slot);
        }
    }

    println!("a breached head on a fresh {target_name}");
    println!(
        "  {} assignments, {cockpit_slots} of them the cockpit",
        head_slots.len()
    );
    println!(
        "  over {trials} breaches: {killed} killed outright ({:.2}%), \
{section_lost} lost the head to the 12 ({:.2}%)",
        100.0 * killed as f64 / f64::from(trials),
        100.0 * section_lost as f64 / f64::from(trials)
    );

    // **The identity that keeps this honest**: a head with no cockpit
    // assignment cannot produce a silent death, and one that has it must.
    if cockpit_slots == 0 {
        assert_eq!(
            killed, 0,
            "no cockpit assignment, so no breach can kill outright"
        );
    } else {
        assert!(
            killed > 0,
            "the head carries the cockpit and not one of {trials} breaches reached it"
        );
    }
}
