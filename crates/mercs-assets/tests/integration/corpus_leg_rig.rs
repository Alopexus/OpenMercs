//! **The rig census**: the two legs of every walking chassis, read from the
//! node tree by [`mercs_assets::gait::read_legs`], for the Enhanced gait of
//! `docs/PLAN_MECH_IK.md`.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_leg_rig:: -- --ignored --nocapture
//! ```
//!
//! The rule must read every chassis or name the one it cannot: there is no
//! silent fallback (memory note `corpus-census-before-trusting-a-field`). The
//! leg shapes and the odd cases are asserted as named lists, so a change in
//! the rule or the archive shows up as a name, not as a count.

use std::collections::BTreeSet;

use mercs_assets::gait::{self, FootKind, KneeSide, LegRig};
use mercs_assets::{chassis_animation, chassis_model, lod, pose::Pose};
use mercs_formats::prj_directory;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// Every model that binds a walk cycle and names a foot part: the 63 that
/// `corpus_foot_contact.rs` finds both ways.
fn walking_models(bytes: &[u8]) -> Vec<(String, chassis_model::ChassisModel)> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("the archive carries a BWD group");
    let mut out = Vec::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if chassis_animation::animation(bytes, &name).is_none() {
            continue;
        }
        let model = chassis_model::geometry(bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() || model.foot_parts().is_empty() {
            continue;
        }
        out.push((name, model));
    }
    out
}

/// The seed's poses: the walk, the run and the reverse loops, each played
/// past its entry chain, as `corpus_foot_contact.rs` plays them.
fn cycle_poses(
    model: &chassis_model::ChassisModel,
    animation: &chassis_animation::ChassisAnimation,
) -> Vec<Pose> {
    let mut poses = Vec::new();
    for (speed, reverse) in [(0.020_f32, false), (0.031_25, false), (0.020, true)] {
        let mut actor = chassis_animation::ActorAnimation::new(animation);
        for tick in 0..500 {
            actor.advance(animation, tick, speed, reverse);
            if tick >= 150 {
                poses.push(actor.pose(model, animation));
            }
        }
    }
    poses
}

/// The share of the chain the knee may cross its own line by before the
/// census names the chassis. A forward knee that straightens at rest sits a
/// few per cent behind it on most chassis.
const CROSSING_NAMED: f32 = 0.10;

/// How far ahead of the hip a foot may stand at rest, as a share of the
/// chain, before the census names the chassis.
const LEAD_NAMED: f32 = 0.35;

/// Legs shorter than this (model units) are infantry, not Mechs.
const INFANTRY_CHAIN: f32 = 200.0;

/// One chassis's census entry.
struct Entry {
    name: String,
    legs: [LegRig; 2],
    knee: [gait::KneeReading; 2],
    ankle: Option<(f32, f32)>,
    lead: f32,
    sole: (usize, f32, f32),
    knee_caps: bool,
    body_root: bool,
}

fn census(bytes: &[u8]) -> (Vec<Entry>, Vec<(String, gait::RigUnread)>) {
    let mut entries = Vec::new();
    let mut unread = Vec::new();
    for (name, model) in walking_models(bytes) {
        let animation = chassis_animation::animation(bytes, &name).expect("walks");
        let legs = match gait::read_legs(&model) {
            Ok(legs) => legs,
            Err(why) => {
                unread.push((name, why));
                continue;
            }
        };
        let poses = cycle_poses(&model, &animation);
        let knee = [
            gait::read_knee_side(&legs[0], &poses),
            gait::read_knee_side(&legs[1], &poses),
        ];
        let ankle = (legs[0].joints.len() > 2).then(|| {
            poses
                .iter()
                .filter_map(|pose| legs[0].ankle_offset(pose))
                .fold((f32::MAX, f32::MIN), |(lo, hi), a| (lo.min(a), hi.max(a)))
        });
        let points = legs[0].rest_points();
        let lead = (points[points.len() - 1][2] - points[0][2]) / legs[0].chain_length();
        let sole_points = legs[0].sole_points(&model, 3.0);
        let heel = sole_points.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        let toe = sole_points.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
        let suffixes: Vec<String> = model
            .part_names
            .iter()
            .map(|n| lod::parse(n).map_or_else(|| n.clone(), |d| d.part))
            .collect();
        let knee_caps = suffixes.iter().any(|s| s == "LKNEE" || s == "RKNEE");
        // The torso the twist turns is node 1 itself, the legs' parent.
        let body_root = model.torso_node() == Some(1);
        entries.push(Entry {
            name,
            legs,
            knee,
            ankle,
            lead,
            sole: (sole_points.len(), heel, toe),
            knee_caps,
            body_root,
        });
    }
    (entries, unread)
}

fn names(entries: &[Entry], keep: impl Fn(&Entry) -> bool) -> BTreeSet<String> {
    entries
        .iter()
        .filter(|e| keep(e))
        .map(|e| e.name.clone())
        .collect()
}

fn set(list: &[&str]) -> BTreeSet<String> {
    list.iter().map(|s| (*s).to_string()).collect()
}

/// **Every walking chassis's legs read, and each is a chain the solve can
/// take**: two legs, two or three positive segments, a hinge on the model's
/// `X`, the knee bending the same way on both sides, and a footprint.
///
/// Prints the census table the plan's report carries.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_walking_chassis_has_two_legs_the_rule_reads() {
    let bytes = archive();
    let (entries, unread) = census(&bytes);

    // The rule's named exceptions: none today. A chassis the rule cannot
    // read goes here by name, with its reason, never into a fallback.
    let expected_unread: [&str; 0] = [];
    assert_eq!(
        unread.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>(),
        expected_unread,
        "chassis the rule cannot read: {unread:?}"
    );
    assert_eq!(entries.len(), 63, "walking chassis");

    println!(
        "chassis   shape                 segments      knee L (least..most)  lead  sole n heel..toe  notes"
    );
    for entry in &entries {
        for leg in &entry.legs {
            let lengths = leg.segment_lengths();
            assert!(
                matches!(lengths.len(), 2 | 3),
                "{}: {} segments",
                entry.name,
                lengths.len()
            );
            assert!(
                lengths.iter().all(|&l| l > 1.0),
                "{}: segment lengths {lengths:?}",
                entry.name
            );
            assert!(
                leg.hinge[0].abs() > 0.9998,
                "{}: the hinge {:?} is off the model's X",
                entry.name,
                leg.hinge
            );
            assert!(
                entry.sole.0 >= 3,
                "{}: a footprint of {} points",
                entry.name,
                entry.sole.0
            );
        }
        assert_eq!(
            entry.knee[0].side, entry.knee[1].side,
            "{}: the two knees bend different ways",
            entry.name
        );
        assert_eq!(
            entry.legs[0].joints.len(),
            entry.legs[1].joints.len(),
            "{}: the legs differ",
            entry.name
        );

        let leg = &entry.legs[0];
        let shape = match (entry.knee[0].side, leg.joints.len()) {
            (KneeSide::Forward, 2) => "forward knee",
            (KneeSide::Reverse, 2) => "reverse knee",
            (KneeSide::Reverse, _) => "reverse knee + ankle",
            (KneeSide::Forward, _) => "forward knee + ankle",
        };
        let segments: Vec<String> = leg
            .segment_lengths()
            .iter()
            .map(|l| format!("{l:.0}"))
            .collect();
        let mut notes = Vec::new();
        if leg.foot_kind == FootKind::TwinToes {
            notes.push("twin toes".to_string());
        }
        if let Some(mount) = &leg.hip_mount {
            notes.push(format!("hip mount {}", mount.name));
        }
        if let Some((lo, hi)) = entry.ankle {
            notes.push(format!("ankle {lo:.0}..{hi:.0}"));
        }
        let crossing = entry.knee[0].crossing(leg.chain_length());
        if crossing > CROSSING_NAMED {
            notes.push(format!("knee crosses {:.0}%", crossing * 100.0));
        }
        if entry.lead > LEAD_NAMED {
            notes.push(format!("foot leads hip {:.0}%", entry.lead * 100.0));
        }
        if entry.knee_caps {
            notes.push("knee caps".to_string());
        }
        if entry.body_root {
            notes.push("legs hang off the torso node".to_string());
        }
        if leg.chain_length() < INFANTRY_CHAIN {
            notes.push("infantry scale".to_string());
        }
        let feet = leg
            .foot
            .iter()
            .map(|j| j.name.as_str())
            .collect::<Vec<_>>()
            .join("+");
        notes.push(format!("foot {feet}"));
        println!(
            "{:<9} {:<21} {:<13} {:>5.0}..{:<5.0}         {:>4.0}% {:>3} {:>5.0}..{:<5.0} {}",
            entry.name,
            shape,
            segments.join("/"),
            entry.knee[0].least,
            entry.knee[0].most,
            entry.lead * 100.0,
            entry.sole.0,
            entry.sole.1,
            entry.sole.2,
            notes.join("; ")
        );
    }

    // the_leg_shapes_are_these
    // **The leg shapes, by name.** The knee's side is read from the seed, so
    // this list is a measurement, not a table the rule consults; it is asserted
    // so a change shows up as a name. The owner's own reading agrees on the four
    // he named: the Catapult and the Timber Wolf on reverse knees, the
    // Commando and the Jenner on forward knees.
    {
        let reverse = names(&entries, |e| {
            e.knee[0].side == KneeSide::Reverse && e.legs[0].joints.len() == 2
        });
        let ankle = names(&entries, |e| e.legs[0].joints.len() == 3);
        let forward = names(&entries, |e| {
            e.knee[0].side == KneeSide::Forward && e.legs[0].joints.len() == 2
        });
        println!("reverse knee: {reverse:?}");
        println!("ankle: {ankle:?}");
        println!("forward knee: {} chassis", forward.len());

        for owner_named in ["catapult", "timbrwlf"] {
            assert!(
                reverse.contains(owner_named),
                "the_leg_shapes_are_these: {owner_named} is not a reverse knee"
            );
        }
        for owner_named in ["commando", "jenner"] {
            assert!(
                forward.contains(owner_named),
                "the_leg_shapes_are_these: {owner_named} is not a forward knee"
            );
        }
        assert_eq!(
            reverse,
            set(&[
                "catapult", "cauldron", "flashman", "kitfox", "lineback", "maddog", "mongoose",
                "nova", "raven", "thug", "timbrwlf",
            ]),
            "the_leg_shapes_are_these",
        );
        assert_eq!(
            ankle,
            set(&["direwolf", "strmcrow", "warhawk"]),
            "the_leg_shapes_are_these"
        );
        assert!(
            entries
                .iter()
                .filter(|e| ankle.contains(&e.name))
                .all(|e| e.knee[0].side == KneeSide::Reverse),
            "the_leg_shapes_are_these: every ankle chassis walks on a reverse knee"
        );
        assert_eq!(forward.len(), 63 - 11 - 3, "the_leg_shapes_are_these");
    }
    // the_odd_cases_are_these
    // **The odd cases, by name**: each needs the solve to do something the
    // plain two-segment leg does not, and each gets a bench still.
    {
        // Two toes side by side under the shin: the end point is their midpoint
        // and each toe keeps its own cycle.
        assert_eq!(
            names(&entries, |e| e.legs[0].foot_kind == FootKind::TwinToes),
            set(&[
                "catapult", "crab", "hellbrgr", "maddog", "mongoose", "timbrwlf"
            ]),
            "the_odd_cases_are_these",
        );
        // A node between the hips and the thigh.
        assert_eq!(
            names(&entries, |e| e.legs[0].hip_mount.is_some()),
            set(&["kitfox"]),
            "the_odd_cases_are_these"
        );
        // The legs hang off the body itself, which the torso twist
        // turns (the original turns the Cicada's legs with its body).
        assert_eq!(
            names(&entries, |e| e.body_root),
            set(&["cicada"]),
            "the_odd_cases_are_these"
        );
        // Knee caps hanging off the thigh, outside the chain.
        assert_eq!(
            names(&entries, |e| e.knee_caps),
            set(&["firemoth", "jenner"]),
            "the_odd_cases_are_these"
        );
        // A knee that crosses its own line by a tenth of the chain or more over
        // the cycle: the seed flips the branch mid-stride.
        let crossing = names(&entries, |e| {
            e.knee[0].crossing(e.legs[0].chain_length()) > CROSSING_NAMED
        });
        println!("knee crosses: {crossing:?}");
        assert_eq!(
            crossing,
            set(&["kodiak", "rakshasa"]),
            "the_odd_cases_are_these"
        );
        // A foot planted far ahead of its hip at rest.
        let leading = names(&entries, |e| e.lead > LEAD_NAMED);
        println!("foot leads: {leading:?}");
        assert_eq!(
            leading,
            set(&["crab", "flashman", "rakshasa"]),
            "the_odd_cases_are_these"
        );
        let infantry = names(&entries, |e| e.legs[0].chain_length() < INFANTRY_CHAIN);
        println!("infantry: {infantry:?}");
        assert_eq!(
            infantry,
            set(&["bodyarmr", "elementa", "elementl"]),
            "the_odd_cases_are_these"
        );
    }
}

/// **The seed's loops** (`docs/PLAN_MECH_IK.md`, M1 step 1): every walking
/// chassis's walk, run and reverse loops read at a continuous phase
/// ([`gait::seed::SeedLoop`]), and what each does with its feet
/// ([`gait::cycle::measure`]): the duty, the stride that makes a foot hold
/// still, the step's height, the footstep keys against the measured
/// touch-downs, the loop's drift and the original's hip bob.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_seed_loops_are_these() {
    use gait::seed::{SeedLoop, Segment};
    let bytes = archive();
    let mut unread = Vec::new();
    let mut rows = 0;
    println!(
        "chassis   loop     keys  sec   drift  duty  stride  sweep  lift L/R   td R  steps(0x800)       hips mean/bob/pitch"
    );
    for (name, model) in walking_models(&bytes) {
        let animation = chassis_animation::animation(&bytes, &name).expect("walks");
        let Ok(legs) = gait::read_legs(&model) else {
            continue;
        };
        for segment in Segment::ALL {
            let Some(seed) = SeedLoop::read(&animation, segment) else {
                unread.push(format!("{name} {}", segment.name()));
                continue;
            };
            let t = gait::cycle::measure(&model, &legs, &animation, &seed);
            let steps: Vec<String> = seed
                .footsteps
                .iter()
                .map(|p| format!("{:.2}", gait::seed::wrap(p - t.feet[0].touch_down)))
                .collect();
            println!(
                "{name:<9} {:<8} {:>4} {:>5.2} {:>6.0} {:>5.2} {:>7.0} {:>6.0} {:>4.0}/{:<4.0} {:>5.2}  {:<18} {:>5.0}/{:>4.0}/{:>5.1}",
                segment.name(),
                seed.len(),
                seed.seconds,
                seed.worst_drift(),
                t.duty,
                t.stride,
                (t.feet[0].sweep + t.feet[1].sweep) * 0.5,
                t.feet[0].lift,
                t.feet[1].lift,
                t.right_touch_down(),
                steps.join(" "),
                t.hips_mean,
                t.hips_bob,
                t.hips_pitch,
            );
            assert!(t.stride.is_finite() && t.stride > 0.0, "{name} {segment:?}");
            rows += 1;
        }
    }
    println!("{rows} loops read; unread: {unread:?}");
    assert!(rows > 150, "{rows}");
}
