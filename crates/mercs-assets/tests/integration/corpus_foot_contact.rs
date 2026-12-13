//! The root translation channel, and the grounding that cancels it.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration corpus_foot_contact:: -- --ignored --nocapture
//! ```
//!
//! **What this suite exists to prevent.** A walking Mech was reported wrong on
//! three chassis families and correct on three others, and the difference was
//! read off a six-row table of entry offsets — a correlation that predicted
//! every flight report and produced a fix that made all six worse. The
//! properties here are what that table was a shadow of, measured over the whole
//! corpus instead of six rows. See `docs/behavior/animation.md`.

use mercs_assets::{chassis_animation, chassis_model, pose};
use mercs_formats::anim::{Axis, ChannelKind};
use mercs_formats::prj_directory;

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set; point it at an archive");
    match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => panic!("MERCS_PRJ is set to {path:?} but could not be read: {error}"),
    }
}

/// Every model that binds a walk cycle, with its geometry resolved.
fn animating_models(bytes: &[u8]) -> Vec<(String, chassis_model::ChassisModel)> {
    let group = prj_directory::parse_group(bytes, "BWD").expect("the archive carries a BWD group");
    let mut out = Vec::new();
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if chassis_animation::animation(bytes, &name).is_none() {
            continue;
        }
        let model = chassis_model::geometry(bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() {
            continue;
        }
        out.push((name, model));
    }
    out
}

/// **Translation is a root channel and rotation is not.**
///
/// This is the structural fact the whole diagnosis rests on: a channel that
/// only ever drives the model root is not the same kind of quantity as one
/// spread across a skeleton, and the original need not — and does not — apply
/// the two the same way.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn every_translation_binding_in_the_corpus_drives_the_model_root() {
    let bytes = archive();
    let mut translations = 0usize;
    let mut rotations = 0usize;
    let mut rotated_nodes = std::collections::BTreeSet::new();
    let mut non_x_nodes = std::collections::BTreeSet::new();
    let (mut rotate_x, mut rotate_y, mut rotate_z) = (0usize, 0usize, 0usize);
    let mut models = 0usize;

    let group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    for symbol in &group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        models += 1;
        for track in &animation.tracks {
            match track.kind {
                Some(ChannelKind::Translate(axis)) => {
                    translations += 1;
                    assert_eq!(
                        track.node_key, 1,
                        "{name}: a translate {axis:?} binding drives node {} and not the root",
                        track.node_key
                    );
                    assert_ne!(
                        axis,
                        Axis::Z,
                        "{name}: the corpus carries no forward translation, so this is not root motion"
                    );
                }
                Some(ChannelKind::Rotate(axis)) => {
                    rotations += 1;
                    rotated_nodes.insert(track.node_key);
                    match axis {
                        Axis::X => rotate_x += 1,
                        Axis::Y => rotate_y += 1,
                        Axis::Z => rotate_z += 1,
                    }
                    if axis != Axis::X {
                        // Every leg joint in the corpus rotates about X. The
                        // other axes reach the head and torso mounts only, so
                        // the chirality table's negations cannot be what is
                        // wrong with a leg.
                        non_x_nodes.insert(track.node_key);
                    }
                }
                None => {}
            }
        }
    }

    assert_eq!(models, 112, "models binding a walk cycle");
    assert_eq!(translations, 105, "translation bindings, all on node 1");
    assert_eq!(rotations, 705, "rotation bindings");
    assert_eq!(
        rotated_nodes.len(),
        24,
        "rotation spreads over the skeleton: {rotated_nodes:?}"
    );
    // **No rotation about Z exists anywhere in the corpus**, and rotation about
    // Y reaches only the head and torso mounts. So of the chirality table's
    // three negations — translate X, rotate Y, rotate Z — one is unreachable
    // and neither of the others can touch a leg.
    assert_eq!(rotate_z, 0, "no rotation about Z is bound anywhere");
    assert_eq!(rotate_x, 668);
    assert_eq!(rotate_y, 37);
    assert_eq!(
        non_x_nodes,
        [10, 12, 14].into_iter().collect(),
        "rotation off the X axis reaches only the head and torso mounts"
    );
    println!(
        "{translations} translation bindings on node 1 alone; {rotations} rotation bindings over {} nodes ({rotate_x} about X, {rotate_y} about Y, {rotate_z} about Z)",
        rotated_nodes.len()
    );
}

/// Audit step: 5 tests folded into one; each block is one of them, named in its
/// assertion messages.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_animating_models_hold() {
    let bytes = archive();
    let animating = animating_models(&bytes);
    // the_vertical_channel_and_the_named_feet_are_the_same_models
    // **A model has a vertical root channel exactly when it has feet.**
    //
    // 63 models both ways, none either way, and the other 49 — the aircraft,
    // hover, tank and truck families — have neither. That is what licenses
    // [`chassis_model::FOOT_PART_SUFFIXES`] as a stand-in for the two authored
    // foot nodes the original keeps at `actor->[0xD90]`/`[0xD94]`.
    {
        let (mut both, mut neither) = (0usize, 0usize);

        for (name, model) in &animating {
            let animation = chassis_animation::animation(&bytes, name).expect("checked above");
            let has_channel = animation
                .tracks
                .iter()
                .any(|t| t.kind == Some(ChannelKind::Translate(Axis::Y)));
            let feet = model.foot_parts();
            assert_eq!(
                has_channel,
                !feet.is_empty(),
                "the_vertical_channel_and_the_named_feet_are_the_same_models: {name}: vertical channel {has_channel}, {} foot parts",
                feet.len()
            );
            if has_channel {
                both += 1;
                assert!(
                    matches!(feet.len(), 2 | 4 | 8),
                    "the_vertical_channel_and_the_named_feet_are_the_same_models: {name}: {} foot parts is not a symmetric pair, quad or octet",
                    feet.len()
                );
            } else {
                neither += 1;
            }
        }
        assert_eq!(
            (both, neither),
            (63, 49),
            "the_vertical_channel_and_the_named_feet_are_the_same_models"
        );
        println!("{both} models walk and have feet, {neither} do neither");
    }
    // a_chassis_rests_on_its_soles
    // **Every shipped chassis is authored with its soles on `y = 0`.**
    //
    // This is what makes grounding a no-op at rest, and it is why the handover's
    // lead — "does a chassis's authored geometry already stand in its walking
    // posture" — cannot be what separates the families: it is true of all of them.
    {
        let mut checked = 0usize;

        for (name, model) in &animating {
            let feet = model.foot_parts();
            if feet.is_empty() {
                continue;
            }
            checked += 1;
            let sole = feet
                .iter()
                .filter_map(|&index| model.part_bounds.get(index))
                .map(|bounds| bounds.min[1])
                .fold(f32::MAX, f32::min);
            assert!(
                sole.abs() <= 2.0,
                "a_chassis_rests_on_its_soles: {name}: the lowest sole rests at {sole}, not on the ground"
            );
            // And the soles are the lowest thing on the model, or level with it.
            assert!(
                sole - model.min_y <= 2.0,
                "a_chassis_rests_on_its_soles: {name}: soles at {sole} but the model reaches {}",
                model.min_y
            );

            // The rest pose therefore needs no lift at all.
            let lift = pose::foot_contact_lift(model, &pose::Pose::rest(model));
            assert!(
                lift.abs() <= 2.0,
                "a_chassis_rests_on_its_soles: {name}: grounding an unposed model moved it by {lift}"
            );
        }
        assert!(
            checked >= 63,
            "a_chassis_rests_on_its_soles: only {checked} chassis checked"
        );
        println!("{checked} chassis rest on their soles, and grounding an unposed one is a no-op");
    }
    // a_walking_chassis_puts_its_feet_on_the_ground
    // **A walking chassis puts its feet on the ground.**
    //
    // This is the property the whole investigation was chasing, and it is what
    // carrying a node's frame into world axes bought. Before that conversion the
    // `DIREANIM` chassis held their soles above `+100` at every point in the cycle
    // — they never touched down once — and `MADDANIM`'s and `DIRANIM2`'s reached
    // `+189` to `+232`.
    //
    // Bounded rather than exact because six chassis still never bring a sole near
    // the model's own floor; naming them is the point.
    //
    // **This is not the same defect as the dip**, and 2026-09-11 separated them.
    // `foot_contact_lift` puts whatever the lowest foot vertex is on the ground
    // every tick, so a sole that stays high in *model* space is drawn correctly
    // anyway — it only says the authored cycle never brings that foot to the
    // model origin. The dip is what actually buries geometry, and that is down to
    // one chassis. The ankle fix moved `strmcrow` from `+100` to `+77` and
    // `warhawk` from `+66` to `+61` here without taking either off the list;
    // `cauldron`, `mauler`, `thug` and `awesome` are untouched by it and are the
    // remaining lead. See
    // [`a_few_chassis_still_dip_a_joint_below_their_own_sole`].
    {
        let mut airborne = Vec::new();
        let mut checked = 0usize;

        for (name, model) in &animating {
            if model.foot_parts().is_empty() {
                continue;
            }
            let animation = chassis_animation::animation(&bytes, name).expect("checked above");
            checked += 1;
            let (highest_sole, _) = planted_extremes(model, &animation);
            if highest_sole > 40.0 {
                airborne.push((name, highest_sole));
            }
        }

        airborne.sort_by(|a, b| b.1.total_cmp(&a.1));
        println!("{checked} walking chassis; {} never plant:", airborne.len());
        for (name, sole) in &airborne {
            println!("  {name:<10} highest sole {sole:+.0}");
        }
        assert_eq!(checked, 63, "a_walking_chassis_puts_its_feet_on_the_ground");
        assert!(
            airborne.len() <= 6,
            "a_walking_chassis_puts_its_feet_on_the_ground: {} chassis never bring a sole within 40 units of the ground: {airborne:?}",
            airborne.len()
        );
    }
    // every_ankle_part_in_the_corpus
    // Every `ANKL` part in the corpus, and how far its geometry reaches at rest
    // relative to the model's own lowest point.
    {
        let (mut on_the_ground, mut above_it, mut models) = (0usize, 0usize, 0usize);
        let mut without_a_toe = Vec::new();
        for (name, model) in &animating {
            let rest = pose::Pose::rest(model);
            let mut ankles = Vec::new();
            let mut has_toe = false;
            for (index, part) in model.part_nodes.iter().enumerate() {
                let Some(label) = model.part_names.get(index) else {
                    continue;
                };
                let upper = label.to_ascii_uppercase();
                if upper.contains("TOE") || upper.contains("FOOT") {
                    has_toe = true;
                }
                if !upper.contains("ANKL") {
                    continue;
                }
                let Some(transform) = rest.transforms.get(index) else {
                    continue;
                };
                let mut low = f64::MAX;
                for triangle in &model.triangles[part.triangles.clone()] {
                    for vertex in triangle {
                        low = low.min(
                            transform.transform_point([
                                f64::from(vertex.x),
                                f64::from(vertex.y),
                                f64::from(vertex.z),
                            ])[1],
                        );
                    }
                }
                if low.is_finite() {
                    ankles.push((label.clone(), low - f64::from(model.min_y)));
                }
            }
            if ankles.is_empty() {
                continue;
            }
            models += 1;
            if !has_toe {
                without_a_toe.push(name.clone());
            }
            let worst = ankles.iter().map(|(_, d)| *d).fold(f64::MAX, f64::min);
            if worst <= 2.0 {
                on_the_ground += 1
            } else {
                above_it += 1
            }
            println!(
                "{name:<10} {:>2} ankle parts, lowest {worst:+6.0} above the model's own floor",
                ankles.len()
            );
        }
        println!(
            "{models} models carry an ankle part: {on_the_ground} reach the floor, {above_it} do not"
        );
        println!("with an ankle and no toe: {without_a_toe:?}");

        // **The rule the suffix list rests on.** An ankle that did not reach the
        // floor would be a real ankle, above the foot, and calling it a foot part
        // would ground the Mech on its shin.
        assert_eq!(
            above_it, 0,
            "every_ankle_part_in_the_corpus: a model carries an ankle that does not reach its own floor; \
         `FOOT_PART_SUFFIXES` should not be calling it a foot"
        );
        assert!(
            without_a_toe.is_empty(),
            "every_ankle_part_in_the_corpus: a model has an ankle and no toe: {without_a_toe:?} — adding the ankle \
         suffix would then change which models name a foot part at all"
        );
        assert_eq!(
            models, 3,
            "every_ankle_part_in_the_corpus: the ankle families are strmcrow, warhawk and direwolf"
        );
    }
    // a_few_chassis_still_dip_a_joint_below_their_own_sole
    // **What is still wrong, recorded so it is not mistaken for fixed.**
    //
    // A joint above the foot cannot pass under it, and on one chassis one still
    // does. Before the frame conversion this was six chassis and the worst was
    // `-211`; then four and `-74`; **since 2026-09-11 it is one and `-7`**,
    // because the `DIREANIM` families' ankle *is* their heel and was not being
    // counted as a foot part. See `ChassisModel::foot_parts` and
    // [`every_ankle_part_in_the_corpus`].
    //
    // What is left is `kodiak`, whose lower leg passes seven units under its own
    // toes — six-tenths of a percent of an eleven-metre Mech, and a different
    // question from the one this test was opened for. If this starts failing
    // because the count has *fallen*, the lead it records has been closed and the
    // test has been overtaken — update it rather than restoring the old number.
    {
        let mut dipping = Vec::new();

        for (name, model) in &animating {
            if model.foot_parts().is_empty() {
                continue;
            }
            let animation = chassis_animation::animation(&bytes, name).expect("checked above");
            let (_, deepest) = planted_extremes(model, &animation);
            if deepest < 0.0 {
                dipping.push((name, deepest));
            }
        }

        dipping.sort_by(|a, b| a.1.total_cmp(&b.1));
        println!(
            "{} chassis dip a joint below their own sole:",
            dipping.len()
        );
        for (name, deepest) in &dipping {
            println!("  {name:<10} {deepest:+.0}");
        }
        assert!(
            dipping.len() <= 1,
            "a_few_chassis_still_dip_a_joint_below_their_own_sole: {} chassis dip below their sole, up from one: {dipping:?}",
            dipping.len()
        );
        let worst = dipping.first().map_or(0.0, |row| row.1);
        assert!(
            worst > -20.0,
            "a_few_chassis_still_dip_a_joint_below_their_own_sole: the worst dip is {worst}, worse than the -7 this records"
        );

        // The chassis flown correct must stay clear by a wide margin — measured
        // against their own height, because an Elemental is 301 units tall against
        // a Hellbringer's 1,109 and a fixed threshold is not the same question.
        for name in ["hellbrgr", "jenner", "assassin", "elementa"] {
            let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
            let animation = chassis_animation::animation(&bytes, name).expect("a walking chassis");
            let (_, deepest) = planted_extremes(&model, &animation);
            let floor = 0.03 * f64::from(model.height());
            assert!(
                deepest > floor,
                "a_few_chassis_still_dip_a_joint_below_their_own_sole: {name} was flown correct but a joint reaches {deepest} below its sole,              inside the {floor:.0} its height allows"
            );
        }
    }
}

/// The lowest sole and the lowest non-foot part, over one walk cycle, with the
/// model grounded on its soles each tick.
fn planted_extremes(
    model: &chassis_model::ChassisModel,
    animation: &chassis_animation::ChassisAnimation,
) -> (f64, f64) {
    let feet = model.foot_parts();
    let mut actor = chassis_animation::ActorAnimation::new(animation);
    let mut highest_sole = f64::MIN;
    let mut deepest = f64::MAX;
    for tick in 0..400 {
        actor.advance(animation, tick, 0.020, false);
        // Let the entry chain finish and the loop settle first.
        if tick < 150 {
            continue;
        }
        let posed = actor.pose(model, animation);
        let (mut low_foot, mut low_other) = (f64::MAX, f64::MAX);
        for (index, part) in model.part_nodes.iter().enumerate() {
            let Some(transform) = posed.transforms.get(index) else {
                continue;
            };
            let mut low = f64::MAX;
            for triangle in &model.triangles[part.triangles.clone()] {
                for vertex in triangle {
                    low = low.min(
                        transform.transform_point([
                            f64::from(vertex.x),
                            f64::from(vertex.y),
                            f64::from(vertex.z),
                        ])[1],
                    );
                }
            }
            if !low.is_finite() {
                continue;
            }
            if feet.contains(&index) {
                low_foot = low_foot.min(low);
            } else {
                low_other = low_other.min(low);
            }
        }
        highest_sole = highest_sole.max(low_foot);
        deepest = deepest.min(low_other - low_foot);
    }
    (highest_sole, deepest)
}

/// **Which part dips, and when** — the diagnostic the two outstanding chassis
/// needed, because "a joint below the sole" does not say which joint.
///
/// Prints, for every chassis that dips, the part that reaches deepest, how far
/// below the planted sole it goes, and the tick of the cycle it happens on.
/// Asserts nothing beyond the dip already asserted next door: it is here to be
/// read.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn which_part_dips_below_the_sole() {
    let bytes = archive();
    for (name, model) in animating_models(&bytes) {
        if model.foot_parts().is_empty() {
            continue;
        }
        let animation = chassis_animation::animation(&bytes, &name).expect("checked above");
        let animation = &animation;
        let model = &model;
        let feet = model.foot_parts();
        let mut actor = chassis_animation::ActorAnimation::new(animation);
        let mut worst: Option<(f64, usize, i32, f64)> = None;
        for tick in 0..400 {
            actor.advance(animation, tick, 0.020, false);
            if tick < 150 {
                continue;
            }
            let posed = actor.pose(model, animation);
            let mut low_foot = f64::MAX;
            let mut lows: Vec<(usize, f64)> = Vec::new();
            for (index, part) in model.part_nodes.iter().enumerate() {
                let Some(transform) = posed.transforms.get(index) else {
                    continue;
                };
                let mut low = f64::MAX;
                for triangle in &model.triangles[part.triangles.clone()] {
                    for vertex in triangle {
                        low = low.min(
                            transform.transform_point([
                                f64::from(vertex.x),
                                f64::from(vertex.y),
                                f64::from(vertex.z),
                            ])[1],
                        );
                    }
                }
                if !low.is_finite() {
                    continue;
                }
                if feet.contains(&index) {
                    low_foot = low_foot.min(low);
                } else {
                    lows.push((index, low));
                }
            }
            for (index, low) in lows {
                let dip = low - low_foot;
                if worst.is_none_or(|(seen, ..)| dip < seen) {
                    worst = Some((dip, index, tick, low_foot));
                }
            }
        }
        let Some((dip, index, tick, sole)) = worst else {
            continue;
        };
        if dip >= 0.0 {
            continue;
        }
        let part = model
            .part_names
            .get(index)
            .map_or("<unnamed>", String::as_str);
        let node = model.part_nodes.get(index).map_or(0, |node| node.node_key);
        let parent = model.part_nodes.get(index).and_then(|node| node.parent_key);
        println!(
            "{name:<10} {dip:+7.0} below the sole  part {part:<14} node {node} parent {parent:?}  at tick {tick}, sole {sole:+.0}"
        );
    }
}

/// **The authored vertical bias is a continuum, so no per-resource rule can be
/// right.**
///
/// Integrated over the walk segment the corpus runs from `0` to `+298`, with 22
/// of 46 resources lifting the hips more than 20 units above the authored
/// stance. A reimplementation that renders the channel has to explain all of
/// them, not the three that were flown.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_authored_vertical_bias_is_a_continuum() {
    use mercs_formats::anim;

    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "ANIM").expect("ANIM");
    let mut walk_maxima = Vec::new();

    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(resource) = anim::parse(content) else {
            continue;
        };
        let vertical: Vec<&anim::AnimTrack> = resource
            .tracks
            .iter()
            .filter(|t| t.kind == Some(ChannelKind::Translate(Axis::Y)))
            .collect();
        assert!(
            vertical.len() <= 1,
            "a resource carries at most one vertical channel"
        );
        let Some(track) = vertical.first() else {
            continue;
        };

        // Walk down the key array, resetting the running total at each TARGET —
        // a segment opens with its channel at zero.
        let (mut running, mut walk_max, mut in_walk) = (0i64, 0i64, false);
        for (index, key) in resource.keys.iter().enumerate() {
            if key.flags & 0x001 != 0 {
                running = 0;
                in_walk = key.bytes[0] == 0;
            }
            running += i64::from(track.samples.get(index).copied().unwrap_or(0));
            if in_walk {
                walk_max = walk_max.max(running);
            }
        }
        walk_maxima.push(walk_max);
    }

    walk_maxima.sort_unstable();
    let lifted = walk_maxima.iter().filter(|&&m| m > 20).count();
    assert_eq!(
        walk_maxima.len(),
        32,
        "resources carrying a vertical channel"
    );
    assert_eq!(*walk_maxima.last().expect("non-empty"), 298);
    assert_eq!(walk_maxima[0], 0);
    assert_eq!(lifted, 18, "resources lifting the hips more than 20 units");
    println!(
        "walk-segment maxima span {} .. {}, {lifted} of {} above 20",
        walk_maxima[0],
        walk_maxima.last().expect("non-empty"),
        walk_maxima.len()
    );
}

/// **Every walking chassis comes back to a stop, whatever order the gaits were
/// asked for in.**
///
/// A flight found a Timber Wolf that had gone into reverse and back to forward
/// never settling. The cause was the tracks coming out of lockstep: they share
/// one key array, the state machine's jumps are decided from `gait.current`,
/// and the primary track wrote it before the rest were evaluated — so the
/// others saw a state that had already moved, could not fire their own JCHG,
/// and searched for a `FROM` matching the state being *entered* rather than the
/// one being left. The geometry then played the reverse segment while the gait
/// said walk, and a secondary track that ran off the end stamped `current = 0`
/// over it.
///
/// **All 3,249 toggle timings failed on `TIMBRWLF` and none on the other three
/// checked**, which is why one flight found it and the earlier forward-only
/// sweep did not. This is the general form: reverse and back, at sixteen
/// different phases, on every chassis that walks.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn a_chassis_settles_after_reverse_whatever_the_timing() {
    use mercs_sim::animation as evaluator;

    let bytes = archive();
    let mut checked = 0usize;
    let mut worst = (0i32, String::new());
    let mut stuck = Vec::new();

    for (name, model) in animating_models(&bytes) {
        if model.foot_parts().is_empty() {
            continue;
        }
        let animation = chassis_animation::animation(&bytes, &name).expect("checked above");
        checked += 1;
        let period = animation.period.max(1);
        for into_reverse in (0..period).step_by((period as usize / 4).max(1)) {
            for back_to_forward in (0..period).step_by((period as usize / 4).max(1)) {
                let reverse_at = 400 + into_reverse;
                let forward_at = reverse_at + 400 + back_to_forward;
                let stop_at = forward_at + 400;
                let mut actor = chassis_animation::ActorAnimation::new(&animation);
                let mut settled = None;
                for tick in 0..(stop_at + 4000) {
                    let (throttle, reverse) = if tick < reverse_at {
                        (0.790_f32, false)
                    } else if tick < forward_at {
                        (0.790, true)
                    } else if tick < stop_at {
                        (0.790, false)
                    } else {
                        (0.0, false)
                    };
                    actor.advance(&animation, tick, throttle, reverse);
                    if tick > stop_at && actor.primary_key() == evaluator::NO_KEY {
                        settled = Some(tick - stop_at);
                        break;
                    }
                }
                match settled {
                    Some(delay) => {
                        if delay > worst.0 {
                            worst = (delay, name.clone());
                        }
                    }
                    None => stuck.push((name.clone(), into_reverse, back_to_forward)),
                }
            }
        }
    }

    println!(
        "{checked} walking chassis swept; slowest settle {} ticks on {}",
        worst.0, worst.1
    );
    assert_eq!(checked, 63);
    assert!(
        stuck.is_empty(),
        "{} chassis/timing pairs never settle, e.g. {:?}",
        stuck.len(),
        &stuck[..stuck.len().min(6)]
    );
}
