//! The per-node association a pose needs, against the original archive.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_part_nodes:: -- --ignored --nocapture
//! ```
//!
//! **What this suite exists to prevent.** This project bakes a chassis at load:
//! every placement is flattened into one world-axis triangle list, which is
//! right for a Mech that never articulates and useless for one that does. The
//! original keeps one geometry block per node and re-skins it from the node's
//! world matrix, so a pose reaches the screen with no further work — see
//! `docs/reverse-engineering/node-transform-readers.md`. Restoring the
//! association is only worth anything if it actually reaches the geometry an
//! `ANIM` binding names, and that is what the last test here checks.

use mercs_assets::chassis_model;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// The recorded ranges **partition** the flattened arrays: every triangle and
/// every face is owned by exactly one part, with no gap and no overlap.
///
/// This is the property that makes the association trustworthy. A pose applies
/// a transform to a run of triangles, so a triangle owned by no part would never
/// move and a triangle owned by two would move twice.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_part_ranges_partition_the_model() {
    let bytes = archive();
    let mut checked = 0usize;

    for name in [
        "jenner", "maddog", "timbrwlf", "atlas", "firemoth", "warhawk",
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.triangles.is_empty() {
            continue;
        }
        checked += 1;

        assert_eq!(
            model.part_nodes.len(),
            model.parts,
            "{name}: one node record per contributing part"
        );
        assert_eq!(model.part_nodes.len(), model.part_names.len());

        let mut triangle_cursor = 0usize;
        let mut face_cursor = 0usize;
        for (part, label) in model.part_nodes.iter().zip(&model.part_names) {
            assert_eq!(
                part.triangles.start, triangle_cursor,
                "{name} part {label}: triangle ranges should be contiguous"
            );
            assert_eq!(
                part.faces.start, face_cursor,
                "{name} part {label}: face ranges should be contiguous"
            );
            assert!(part.triangles.end >= part.triangles.start);
            triangle_cursor = part.triangles.end;
            face_cursor = part.faces.end;
        }
        assert_eq!(
            triangle_cursor,
            model.triangles.len(),
            "{name}: the parts should account for every triangle"
        );
        assert_eq!(
            face_cursor,
            model.faces.len(),
            "{name}: the parts should account for every face"
        );
    }

    assert!(checked >= 5, "expected several chassis to compose");
}

/// A transform at the root moves the whole Mech; one at a leg moves the leg and
/// nothing above it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_subtree_walk_moves_a_limb_and_not_the_body() {
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "jenner", chassis_model::NEAREST_DETAIL_LEVEL);
    assert!(!model.part_nodes.is_empty(), "the Jenner should compose");

    // Node 1 is the root every chassis binds its first two tracks to.
    let whole = model.parts_moved_by_binding(1);
    assert_eq!(
        whole.len(),
        model.part_nodes.len(),
        "a transform at the root should move every part"
    );

    // The Jenner's left leg chain is 4 -> 5, 6 -> 7; see docs/formats/anim.md.
    let leg = model.parts_moved_by_binding(4);
    assert!(!leg.is_empty(), "node 4 should own or parent some geometry");
    assert!(
        leg.len() < whole.len(),
        "a leg should move less than the whole Mech"
    );

    // The right leg is disjoint from the left.
    let other = model.parts_moved_by_binding(8);
    if !other.is_empty() {
        assert!(
            leg.iter().all(|index| !other.contains(index)),
            "the two leg chains should not share geometry"
        );
    }
}

/// **The self-parenting record does not hang the walk.**
///
/// `WARHAWK` node 0's attachment equals its own instance key — the only such
/// record among the archive's 18,903. An unbounded parent walk loops on it
/// forever, which is why [`chassis_model::MAX_ATTACHMENT_DEPTH`] exists.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_self_parenting_record_terminates() {
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "warhawk", chassis_model::NEAREST_DETAIL_LEVEL);
    assert!(!model.part_nodes.is_empty(), "the Warhawk should compose");

    // Every node key in the model, walked from every other. If the guard were
    // missing, one of these would not return.
    for part in &model.part_nodes {
        let _ = model.parts_moved_by(part.node_key);
    }
    let _ = model.parts_moved_by(0);
}

/// **The payoff: an `ANIM` binding's node key reaches real geometry.**
///
/// A `TSK\0` binding names a node instance key, and this association is only
/// worth having if that key resolves to triangles. The Jenner's animated set is
/// the root plus both complete leg chains — `1`, `4 -> 5, 6 -> 7`, `8 -> 9,
/// 10 -> 11` — so every one of those keys must move something.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_animated_node_of_a_jenner_moves_geometry() {
    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "jenner", chassis_model::NEAREST_DETAIL_LEVEL);
    assert!(!model.part_nodes.is_empty(), "the Jenner should compose");

    // The ten bindings JENNER authors, in track order.
    const ANIMATED: [i32; 10] = [1, 1, 4, 5, 6, 7, 8, 9, 10, 11];

    for key in ANIMATED {
        let moved = model.parts_moved_by_binding(key);
        assert!(
            !moved.is_empty(),
            "node {key} is animated but moves no geometry; the binding would be inert"
        );
    }

    // And the torso, which the Jenner does *not* animate, must not be reachable
    // from a leg -- otherwise a leg rotation would drag the body with it.
    let left_leg = model.parts_moved_by_binding(4);
    let right_leg = model.parts_moved_by_binding(8);
    let everything = model.parts_moved_by_binding(1);
    assert!(
        left_leg.len() + right_leg.len() < everything.len(),
        "the two legs together should not account for the whole model"
    );
}

/// **A rest pose changes nothing, and a leg pose changes only the leg.**
///
/// This is the property that lets the pose path replace the flat draw without
/// anyone having to trust it: with no channels the composed transform is the
/// identity for every part, so a caller that routes through the pose gets the
/// same vertices it got before. And a rotation at one leg must leave every
/// triangle outside that leg's subtree bit-identical — if it does not, the
/// subtree walk is wrong and the Mech will come apart when it walks.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_rest_pose_is_a_no_op_and_a_leg_pose_is_local() {
    use mercs_assets::pose::{self, Channel};
    use mercs_formats::anim::{Axis, ChannelKind};

    let bytes = archive();
    let model = chassis_model::geometry(&bytes, "jenner", chassis_model::NEAREST_DETAIL_LEVEL);
    assert!(!model.part_nodes.is_empty(), "the Jenner should compose");

    let rest = pose::compose(&model, &[]);
    assert!(rest.is_rest(), "no channels should mean no movement");

    // Bend the left upper leg. Node 4 is animated by the Jenner's track 2.
    let bent = pose::compose(
        &model,
        &[Channel {
            node_key: 4,
            kind: ChannelKind::Rotate(Axis::X),
            value: 20.0,
        }],
    );
    assert!(!bent.is_rest(), "a bent leg should move something");

    let moved: Vec<usize> = model.parts_moved_by_binding(4);
    let mut changed = 0usize;
    for (index, part) in model.part_nodes.iter().enumerate() {
        let transform = &bent.transforms[index];
        let is_identity = transform.rows == mercs_formats::bwd_scene::Matrix4::IDENTITY.rows;
        if moved.contains(&index) {
            assert!(
                !is_identity,
                "part {} is in the leg's subtree and should move",
                model.part_names[index]
            );
            changed += 1;
        } else {
            assert!(
                is_identity,
                "part {} is outside the leg and must not move",
                model.part_names[index]
            );
        }
        // The part's own triangles are the ones the transform governs.
        assert!(part.triangles.end <= model.triangles.len());
    }

    assert!(changed >= 2, "the leg chain should carry several parts");
    assert!(
        changed < model.part_nodes.len(),
        "a leg is not the whole Mech"
    );
}

/// **A node's pivot sits inside the geometry it moves.**
///
/// This is the property that would have caught the frame error, and it needs no
/// animation at all. [`chassis_model::ChassisModel::node_worlds`] is the basis a
/// pose conjugates through, so it has to be in the same axes as
/// [`chassis_model::ChassisModel::triangles`]; the resolver hands its matrices
/// back in the mesh builder's basis and only the vertices were being carried the
/// rest of the way. The symptom was every pivot mirrored in `X` and `Z` against
/// its own part — a hinge on the wrong side of the body — which was invisible on
/// a chassis whose joints sit near the centre line and ruinous on one whose do
/// not, because the error is exactly twice the pivot's `Z`.
///
/// **109 of 112 animating models were mirrored; one is.** The survivor is
/// `KITFOX`, whose two shoulder pods really are authored across the centre line.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_pivot_sits_in_the_part_it_moves() {
    use mercs_formats::prj_directory;

    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("the archive carries a BWD group");
    let mut mirrored = Vec::new();
    let mut worst_leg = (0.0_f32, String::new(), String::new());
    let mut checked = 0usize;

    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if mercs_assets::chassis_animation::animation(&bytes, &name).is_none() {
            continue;
        }
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() {
            continue;
        }
        checked += 1;

        for (index, part) in model.part_nodes.iter().enumerate() {
            let (Some(world), Some(bounds)) = (
                model.node_worlds.get(&part.node_key),
                model.part_bounds.get(index),
            ) else {
                continue;
            };
            if bounds.is_empty() {
                continue;
            }
            #[allow(clippy::cast_possible_truncation)]
            let pivot = [
                world.rows[0][3] as f32,
                world.rows[1][3] as f32,
                world.rows[2][3] as f32,
            ];
            let centre = bounds.centre();

            // A mirrored placement puts the pivot on the far side of the centre
            // line from the part it owns. The 20-unit guard keeps parts that
            // straddle the centre out of it.
            if centre[0].abs() > 20.0
                && pivot[0].abs() > 20.0
                && centre[0].signum() != pivot[0].signum()
            {
                mirrored.push(format!("{name}/{}", model.part_names[index]));
            }

            // A leg part is a hinge and its pivot belongs on it. Measured against
            // the model's own height, because chassis differ by a factor of four.
            let upper = model.part_names[index].to_ascii_uppercase();
            if !(upper.contains("ULEG") || upper.contains("LLEG") || upper.contains("ANKL")) {
                continue;
            }
            // **`Y` and `Z` only.** Every leg rotation in the corpus is about
            // `X`, and a rotation about `X` is indifferent to where its pivot
            // sits along `X` — so an inboard hip is an authoring choice and not
            // a defect. `STRMCROW`'s is 91 units inboard of its own thigh and
            // moves nothing.
            let mut outside = 0.0_f32;
            for axis in [1_usize, 2] {
                outside = outside.max(
                    (bounds.min[axis] - pivot[axis])
                        .max(pivot[axis] - bounds.max[axis])
                        .max(0.0),
                );
            }
            let relative = outside / model.height().max(1.0);
            if relative > worst_leg.0 {
                worst_leg = (relative, name.clone(), model.part_names[index].clone());
            }
        }
    }

    println!("{checked} animating models checked");
    println!("pivots mirrored against their own part: {mirrored:?}");
    println!(
        "worst leg pivot outside its own box: {:.1}% of model height, {} {}",
        100.0 * worst_leg.0,
        worst_leg.1,
        worst_leg.2
    );

    assert_eq!(checked, 112);
    assert!(
        mirrored.len() <= 2,
        "{} pivots are mirrored against the geometry they move: {mirrored:?}",
        mirrored.len()
    );
    assert!(
        worst_leg.0 < 0.05,
        "a leg pivot sits {:.1}% of the model's height outside its own part: {} {}",
        100.0 * worst_leg.0,
        worst_leg.1,
        worst_leg.2
    );
}

/// **The torso node, identified two independent ways, agreeing every time.**
///
/// The physical update sends the torso articulation to "one model child"
/// (`docs/behavior/articulated-controls-and-jump-jets.md`), and which child was
/// left open as model-format work.
/// [`chassis_model::ChassisModel::named_torso_node`] answers it structurally:
/// the ancestor of the cockpit that hangs off the hips.
///
/// The check is that a *second*, unrelated identification picks the same node.
/// 37 of the 112 models that bind a walk cycle also bind a `Rotate(Y)` channel,
/// and a torso yaw is exactly what a walk cycle would put there — a Mech's
/// upper body counter-rotating against its stride. **On all 37 the two agree,
/// with no disagreements.** The structural rule then covers 68 more models that
/// carry no yaw track. The 7 with neither are the tanks and vehicles, plus
/// `CICADA`, whose model root *is* its body — `CC1_HEAD` is node 1 with the
/// legs hanging off it, so it has no separate torso by name.
///
/// **The node the articulation turns is pinned beside it.**
/// [`chassis_model::ChassisModel::torso_node`] was the name rule until
/// `d1396b1e` (2026-09-18, the owner's call: the original's node) made it the
/// chassis's first `THNG` registration, with the name rule only for a model
/// that registers none. It agrees with the walk cycle on the same 37 and
/// reaches six models the name rule does not: `CICADA`, whose registration is
/// its root, so its legs turn with its body as in the original; `DUMBFUCK`; and
/// the tanks `TANKA`, `TANKC`, `TANKE` and `TANKG` (on `TANKA` the registration
/// is the turret, `KA1TURRT`). That leaves `VEHICLEA` alone with neither. The
/// name rule's 68 and 7 were this test's pins before `d1396b1e`, and the
/// archive still gives them. The name rule's counts are the control
/// (an unrelated structure agreeing with the walk cycle); the registration's
/// are what a pose turns.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_torso_node_is_the_one_the_walk_cycle_yaws() {
    use mercs_assets::chassis_animation;
    use mercs_formats::anim::{Axis, ChannelKind};
    use mercs_formats::prj_directory;

    /// One identification of the torso against the walk cycle's yaw node.
    #[derive(Default)]
    struct Census {
        agree: usize,
        alone: usize,
        neither: Vec<String>,
        disagree: Vec<(String, i32, Option<i32>)>,
    }
    impl Census {
        fn count(&mut self, name: &str, yawed: Option<i32>, torso: Option<i32>) {
            match (yawed, torso) {
                (Some(yaw), Some(torso)) if yaw == torso => self.agree += 1,
                (Some(yaw), torso) => self.disagree.push((name.to_string(), yaw, torso)),
                (None, Some(_)) => self.alone += 1,
                (None, None) => self.neither.push(name.to_string()),
            }
        }
    }

    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "BWD").expect("the archive carries a BWD group");
    // The name rule, and the node the articulation turns.
    let (mut named, mut turned) = (Census::default(), Census::default());
    // Models the registration gives a torso the name rule finds none on.
    let mut registered_only = Vec::new();
    let mut checked = 0usize;

    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() {
            continue;
        }
        checked += 1;

        let yawed: Option<i32> = animation
            .tracks
            .iter()
            .find(|track| track.kind == Some(ChannelKind::Rotate(Axis::Y)))
            .map(|track| track.node_key);

        named.count(&name, yawed, model.named_torso_node());
        turned.count(&name, yawed, model.torso_node());
        if model.named_torso_node().is_none() && model.torso_node().is_some() {
            registered_only.push(name);
        }
    }

    println!(
        "{checked} animating models, by the name rule: {} agree, {} structural only, {} neither",
        named.agree,
        named.alone,
        named.neither.len()
    );
    println!("  the models with no torso by name: {:?}", named.neither);
    println!(
        "by the node that turns: {} agree, {} without a yaw track, {} neither: {:?}",
        turned.agree,
        turned.alone,
        turned.neither.len(),
        turned.neither
    );
    println!("  a registered torso and none by name: {registered_only:?}");
    assert_eq!(checked, 112);
    // The name rule, the control: an unrelated structure agrees with the walk
    // cycle every time.
    assert!(
        named.disagree.is_empty(),
        "the walk cycle's yaw node and the structural torso disagree: {:?}",
        named.disagree
    );
    assert_eq!(named.agree, 37, "models identifying the torso both ways");
    assert_eq!(named.alone, 68, "models identified structurally alone");
    assert_eq!(
        named.neither.len(),
        7,
        "models with no torso by name: {:?}",
        named.neither
    );
    // Five tanks and vehicles, plus `DUMBFUCK` — and `CICADA`, whose model root
    // *is* its body: `CC1_HEAD` is node 1 and the legs hang off it, so it has no
    // separate torso by name.
    assert!(named.neither.iter().any(|name| name == "cicada"));
    // The node that turns (`d1396b1e`, the first `THNG` registration): the
    // same 37 agree, and it reaches the six the name rule cannot.
    assert!(
        turned.disagree.is_empty(),
        "the walk cycle's yaw node and the registered torso disagree: {:?}",
        turned.disagree
    );
    assert_eq!(
        turned.agree, 37,
        "the registration agrees with the walk cycle"
    );
    assert_eq!(turned.alone, 74, "registered torsos with no yaw track");
    assert_eq!(turned.neither, ["vehiclea"], "models with no torso at all");
    assert_eq!(
        registered_only,
        ["cicada", "dumbfuck", "tanka", "tankc", "tanke", "tankg"],
        "a registered torso where the name rule finds none"
    );

    // And the torso owns the upper body rather than the legs — the property
    // that makes twisting it right rather than merely non-empty.
    for name in ["hellbrgr", "warhawk", "timbrwlf", "atlas"] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let torso = model.torso_node().expect("a Mech has a torso");
        let owned: Vec<&str> = model
            .parts_moved_by_binding(torso)
            .iter()
            .filter_map(|&index| model.part_names.get(index).map(String::as_str))
            .collect();
        let upper = owned.join(" ").to_ascii_uppercase();
        assert!(
            upper.contains("WINSH") && upper.contains("LARM") && upper.contains("RARM"),
            "{name}: the torso should carry the cockpit and both arms, it carries {owned:?}"
        );
        assert!(
            !upper.contains("ULEG") && !upper.contains("TOE") && !upper.contains("FOOT"),
            "{name}: the torso must not carry a leg, it carries {owned:?}"
        );
    }
}
