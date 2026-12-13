#![cfg(feature = "instruments")]
// An instrument (the tests' audit, 2026-12-08): out of the suite, kept behind the
// crate's `instruments` feature; run it with `--features instruments -- --ignored`.
//! Scratch diagnostic: what each chassis's animation actually binds to.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-assets --test integration anim_diagnose:: -- --ignored --nocapture
//! ```

use mercs_assets::{chassis_animation, chassis_model};

fn archive() -> Vec<u8> {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ is not set");
    std::fs::read(&path).expect("archive should read")
}

#[test]
#[ignore = "diagnostic"]
fn what_each_chassis_binds() {
    let bytes = archive();
    // Two the owner reports correct, three reported wrong.
    for name in [
        "hellbrgr", "warhawk", "strmcrow", "direwolf", "timbrwlf", "jenner",
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            println!("{name}: no animation");
            continue;
        };
        println!(
            "\n=== {name}: {} tracks, {} keys, period {}, base 0x{:X}, {} parts",
            animation.tracks.len(),
            animation.keys.len(),
            animation.period,
            model.node_namespace_base,
            model.part_nodes.len()
        );
        for (index, track) in animation.tracks.iter().enumerate() {
            let resolved = model.node_key_for_binding(track.node_key);
            let known = model.node_worlds.contains_key(&resolved);
            let moved = model.parts_moved_by_binding(track.node_key);
            let owner = model
                .part_at_node(resolved)
                .and_then(|_| {
                    model
                        .part_nodes
                        .iter()
                        .position(|p| p.node_key == resolved)
                        .and_then(|i| model.part_names.get(i))
                })
                .map_or("-".to_string(), std::clone::Clone::clone);
            let names: Vec<&str> = moved
                .iter()
                .filter_map(|&i| model.part_names.get(i).map(String::as_str))
                .collect();
            println!(
                "  t{index:<2} node {:<3} kind {:?}  node_known={known}  own={owner:<9} moves {:?}",
                track.node_key, track.kind, names
            );
        }
        // Which model nodes carry geometry but no track.
        let bound: Vec<i32> = animation
            .tracks
            .iter()
            .map(|t| model.node_key_for_binding(t.node_key))
            .collect();
        let untracked: Vec<&str> = model
            .part_nodes
            .iter()
            .enumerate()
            .filter(|(_, p)| !bound.contains(&p.node_key))
            .filter_map(|(i, _)| model.part_names.get(i).map(String::as_str))
            .collect();
        println!("  untracked parts: {untracked:?}");
    }
}

/// Play each chassis for a while and report what its channels accumulate.
#[test]
#[ignore = "diagnostic"]
fn what_each_chassis_accumulates() {
    let bytes = archive();
    for name in ["hellbrgr", "jenner", "warhawk", "strmcrow", "timbrwlf"] {
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        for (label, throttle) in [("walk", 0.020_f32), ("run", 0.790_f32)] {
            let mut actor = chassis_animation::ActorAnimation::new(&animation);
            let mut extremes = vec![(0.0_f32, 0.0_f32); animation.tracks.len()];
            for tick in 0..2000 {
                actor.advance(&animation, tick, throttle, false);
                let pose_values = actor.channel_values();
                for (index, &value) in pose_values.iter().enumerate() {
                    let scaled = match animation.tracks[index].kind {
                        Some(k) if k.is_rotation() => value / 65_536.0,
                        _ => value,
                    };
                    extremes[index].0 = extremes[index].0.min(scaled);
                    extremes[index].1 = extremes[index].1.max(scaled);
                }
            }
            let summary: Vec<String> = extremes
                .iter()
                .map(|(lo, hi)| format!("{lo:+.0}/{hi:+.0}"))
                .collect();
            println!(
                "{name:<9} {label:<4} gait {:>2}  {}",
                actor.current_gait(),
                summary.join(" ")
            );
        }
    }
}

/// **The lead.** Does a chassis's authored geometry already stand in its
/// walking posture?
///
/// If it does, the entry chain double-applies that posture and the body rides
/// high by exactly the entry's displacement. The check needs no flight: measure
/// where the lowest vertex sits at rest, where it sits once the entry chain has
/// run, and where it sits across the loop.
///
/// Parts are measured through their own boxes rather than their triangles: an
/// axis-aligned box's transformed corners bound the transformed geometry, and
/// eight points per part is cheap enough to run every tick.
#[test]
#[ignore = "diagnostic"]
fn does_the_rest_geometry_already_stand_in_the_walking_posture() {
    let bytes = archive();
    for name in [
        "hellbrgr", "assassin", "elementa", "jenner", "timbrwlf", "maddog", "cauldron", "direwolf",
        "warhawk", "strmcrow",
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            println!("{name}: no animation");
            continue;
        };
        println!(
            "\n=== {name}: rest span {:+.0}..{:+.0}, {} parts, period {}",
            model.min_y,
            model.max_y,
            model.part_nodes.len(),
            animation.period
        );

        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        let mut trace = Vec::new();
        for tick in 0..400 {
            actor.advance(&animation, tick, 0.020, false);
            let pose = actor.pose(&model, &animation);
            let (lo, hi) = posed_span(&model, &pose);
            trace.push((
                tick,
                actor.current_gait(),
                root_vertical(&animation, &actor),
                lo,
                hi,
            ));
        }

        // The first ticks show the entry chain arriving; print every tick where
        // the floor actually moves so the entry's shape is visible.
        let mut last = f64::NAN;
        for &(tick, gait, root, lo, hi) in trace.iter().take(120) {
            if (lo - last).abs() < 0.5 {
                continue;
            }
            last = lo;
            println!(
                "  t{tick:<3} gait {gait:>2}  root_dy {root:+7.1}  floor {lo:+8.1}  top {hi:+8.1}"
            );
        }
        let steady: Vec<_> = trace.iter().skip(150).collect();
        let lo = steady.iter().map(|t| t.3).fold(f64::MAX, f64::min);
        let hi = steady.iter().map(|t| t.3).fold(f64::MIN, f64::max);
        println!(
            "  steady floor range {lo:+.1} .. {hi:+.1}   (rest floor {:+.1})",
            model.min_y
        );
    }
}

/// The accumulated value of every vertical translation channel on the model's
/// root, which is what the entry-offset table measures.
fn root_vertical(
    animation: &mercs_assets::chassis_animation::ChassisAnimation,
    actor: &mercs_assets::chassis_animation::ActorAnimation,
) -> f32 {
    use mercs_formats::anim::{Axis, ChannelKind};
    animation
        .tracks
        .iter()
        .zip(actor.channel_values())
        .filter(|(track, _)| track.kind == Some(ChannelKind::Translate(Axis::Y)))
        .map(|(_, &value)| value)
        .sum()
}

/// The lowest and highest `y` a posed model reaches, bounded through each
/// part's own box.
fn posed_span(
    model: &mercs_assets::chassis_model::ChassisModel,
    pose: &mercs_assets::pose::Pose,
) -> (f64, f64) {
    let mut lo = f64::MAX;
    let mut hi = f64::MIN;
    for (index, bounds) in model.part_bounds.iter().enumerate() {
        if bounds.is_empty() {
            continue;
        }
        let Some(transform) = pose.transforms.get(index) else {
            continue;
        };
        for corner in 0..8_usize {
            let point = [
                f64::from(if corner & 1 == 0 {
                    bounds.min[0]
                } else {
                    bounds.max[0]
                }),
                f64::from(if corner & 2 == 0 {
                    bounds.min[1]
                } else {
                    bounds.max[1]
                }),
                f64::from(if corner & 4 == 0 {
                    bounds.min[2]
                } else {
                    bounds.max[2]
                }),
            ];
            let moved = transform.transform_point(point);
            lo = lo.min(moved[1]);
            hi = hi.max(moved[1]);
        }
    }
    (lo, hi)
}

/// Which channels lift the body: the translations, or the rotations?
///
/// The floor range measured above separates the six families cleanly, so the
/// next question is which half of the pose it comes from. Compose the same
/// accumulated values three ways — everything, translations only, rotations
/// only — and read off the floor each produces.
#[test]
#[ignore = "diagnostic"]
fn which_channels_lift_the_body() {
    use mercs_assets::pose::Channel;
    use mercs_formats::anim::{self, ChannelKind};

    let bytes = archive();
    println!(
        "{:<9} {:>7} {:<22} {:<22} {:<22}",
        "chassis", "rest", "all", "translations only", "rotations only"
    );
    for name in [
        "hellbrgr", "assassin", "elementa", "jenner", "timbrwlf", "maddog", "cauldron", "direwolf",
        "warhawk", "strmcrow",
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        // (all, translations, rotations)
        let mut ranges = [(f64::MAX, f64::MIN); 3];
        for tick in 0..400 {
            actor.advance(&animation, tick, 0.020, false);
            if tick < 150 {
                continue;
            }
            for (slot, want_rotation) in [(0_usize, None), (1, Some(false)), (2, Some(true))] {
                let channels: Vec<Channel> = animation
                    .tracks
                    .iter()
                    .zip(actor.channel_values())
                    .filter_map(|(track, &value)| {
                        let kind = track.kind?;
                        if want_rotation.is_some_and(|want| want != kind.is_rotation()) {
                            return None;
                        }
                        Some(Channel {
                            node_key: track.node_key,
                            kind,
                            value: if kind.is_rotation() {
                                value * anim::ROTATION_SCALE
                            } else {
                                value
                            },
                        })
                    })
                    .collect();
                let (lo, hi) = posed_span(&model, &mercs_assets::pose::compose(&model, &channels));
                ranges[slot].0 = ranges[slot].0.min(lo);
                ranges[slot].1 = ranges[slot].1.max(lo);
                let _ = hi;
            }
        }
        let show = |r: (f64, f64)| format!("{:+.0} .. {:+.0}", r.0, r.1);
        println!(
            "{name:<9} {:>7.0} {:<22} {:<22} {:<22}",
            model.min_y,
            show(ranges[0]),
            show(ranges[1]),
            show(ranges[2])
        );
        // And the per-track picture for the translations.
        for (track, &value) in animation.tracks.iter().zip(actor.channel_values()) {
            if matches!(track.kind, Some(ChannelKind::Translate(_))) {
                let resolved = model.node_key_for_binding(track.node_key);
                let owner = model
                    .part_nodes
                    .iter()
                    .position(|p| p.node_key == resolved)
                    .and_then(|i| model.part_names.get(i))
                    .map_or("-", String::as_str);
                println!(
                    "    node {:<3} {:?} final {value:+.1}  own={owner}",
                    track.node_key, track.kind
                );
            }
        }
    }
}

/// The hips' vertical channel, key by key, against the key array's flags.
///
/// One translation channel exists per chassis and it is the whole of the
/// difference between the families, so this prints its authored samples beside
/// the segment structure they run over.
#[test]
#[ignore = "diagnostic"]
fn the_hip_vertical_track_key_by_key() {
    use mercs_formats::anim::{Axis, ChannelKind};
    use mercs_sim::animation as evaluator;

    let bytes = archive();
    for name in [
        "hellbrgr", "elementa", "jenner", "timbrwlf", "cauldron", "warhawk",
    ] {
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        let Some(hips) = animation
            .tracks
            .iter()
            .find(|t| t.kind == Some(ChannelKind::Translate(Axis::Y)))
        else {
            println!("{name}: no vertical translation");
            continue;
        };
        println!(
            "\n=== {name}: {} keys, {} samples, period {}",
            animation.keys.len(),
            hips.samples.len(),
            animation.period
        );
        let mut running = 0_i64;
        for (index, key) in animation.keys.iter().enumerate() {
            let sample = hips.samples.get(index).copied().unwrap_or(0);
            running += i64::from(sample);
            let mut marks = Vec::new();
            for (bit, tag) in [
                (evaluator::TARGET, "TARGET"),
                (evaluator::LOOP_START, "LOOPSTART"),
                (evaluator::LOOP_CONDITIONAL, "LOOPCOND"),
                (0x008, "LOOPUNC"),
                (0x010, "BIT1"),
                (0x040, "JEQ"),
                (0x080, "JCHG"),
                (0x100, "JSTOP"),
                (0x200, "FROM"),
                (0x400, "END"),
                (0x800, "FOOT"),
            ] {
                if key.flags & bit != 0 {
                    marks.push(tag);
                }
            }
            println!(
                "  k{index:<2} flags 0x{:03X} b{:?}  dy {sample:+6}  running {running:+6}   {}",
                key.flags,
                key.states,
                marks.join(" ")
            );
        }
    }
}

/// The floor, measured on real vertices rather than transformed boxes, and the
/// feet measured on their own.
///
/// A box's transformed corners bound a rotated part very loosely, so the
/// earlier ranges could be an artefact of the proxy. This one transforms every
/// vertex.
#[test]
#[ignore = "diagnostic"]
fn where_the_feet_actually_are() {
    let bytes = archive();
    for name in [
        "hellbrgr", "elementa", "jenner", "timbrwlf", "maddog", "cauldron", "direwolf", "warhawk",
        "strmcrow",
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        let feet: Vec<usize> = model
            .part_names
            .iter()
            .enumerate()
            .filter(|(_, n)| {
                let n = n.to_ascii_uppercase();
                n.contains("FOOT") || n.contains("FT") || n.contains("TOE")
            })
            .map(|(i, _)| i)
            .collect();
        let foot_names: Vec<&str> = feet
            .iter()
            .filter_map(|&i| model.part_names.get(i).map(String::as_str))
            .collect();

        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        let mut whole = (f64::MAX, f64::MIN);
        let mut foot = (f64::MAX, f64::MIN);
        for tick in 0..400 {
            actor.advance(&animation, tick, 0.020, false);
            if tick < 150 {
                continue;
            }
            let pose = actor.pose(&model, &animation);
            let mut tick_lo = f64::MAX;
            let mut foot_lo = f64::MAX;
            for (index, part) in model.part_nodes.iter().enumerate() {
                let Some(transform) = pose.transforms.get(index) else {
                    continue;
                };
                for triangle in &model.triangles[part.triangles.clone()] {
                    for vertex in triangle {
                        let y = transform.transform_point([
                            f64::from(vertex.x),
                            f64::from(vertex.y),
                            f64::from(vertex.z),
                        ])[1];
                        tick_lo = tick_lo.min(y);
                        if feet.contains(&index) {
                            foot_lo = foot_lo.min(y);
                        }
                    }
                }
            }
            whole.0 = whole.0.min(tick_lo);
            whole.1 = whole.1.max(tick_lo);
            if foot_lo.is_finite() {
                foot.0 = foot.0.min(foot_lo);
                foot.1 = foot.1.max(foot_lo);
            }
        }
        println!(
            "{name:<9} rest {:+5.0}  lowest vertex over the cycle {:+7.1} .. {:+7.1}   feet {:+7.1} .. {:+7.1}  {foot_names:?}",
            model.min_y, whole.0, whole.1, foot.0, foot.1
        );
    }
}

/// Is the hips node the model's root, and where does the model rest?
#[test]
#[ignore = "diagnostic"]
fn what_the_hips_node_is() {
    let bytes = archive();
    for name in ["hellbrgr", "jenner", "timbrwlf", "cauldron", "warhawk"] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let base = model.node_namespace_base;
        let hips = base + 1;
        let parent = model.node_parents.get(&hips);
        let moved = model.parts_moved_by_binding(1);
        let world = model.node_worlds.get(&hips);
        println!(
            "\n=== {name}: base 0x{base:X}, hips node 0x{hips:X}, parent {parent:?}, moves {}/{} parts",
            moved.len(),
            model.part_nodes.len()
        );
        if let Some(world) = world {
            println!(
                "  hips world translation {:?}",
                [world.rows[0][3], world.rows[1][3], world.rows[2][3]]
            );
        }
        // Every node that is nobody's child.
        let roots: Vec<i32> = model
            .node_worlds
            .keys()
            .filter(|k| !model.node_parents.contains_key(k))
            .copied()
            .collect();
        println!("  parentless nodes: {roots:?}");
        // Rest heights, whole model and feet.
        for (index, name_of) in model.part_names.iter().enumerate() {
            let bounds = &model.part_bounds[index];
            let upper = name_of.to_ascii_uppercase();
            if upper.contains("FOOT") || upper.contains("TOE") || upper.contains("HIP") {
                println!(
                    "  {name_of:<10} node {:<7} rest y {:+7.1} .. {:+7.1}",
                    model.part_nodes[index].node_key, bounds.min[1], bounds.max[1]
                );
            }
        }
    }
}

/// **A corpus property, not a six-resource correlation.**
///
/// For every `ANIM` resource, run the vertical translation channel over the
/// whole key array and report the extremes it reaches. If the authored rest
/// stance is the top of the walk bob — which is what every model's feet resting
/// on `y = 0` implies — the maximum should be at or near zero for every
/// resource, and the resources where it is not are the anomaly.
#[test]
#[ignore = "diagnostic"]
fn how_high_every_resource_lifts_its_hips() {
    use mercs_formats::anim::{self, Axis, ChannelKind};
    use mercs_formats::prj_directory;

    let bytes = archive();
    let group = prj_directory::parse_group(&bytes, "ANIM").expect("ANIM group");
    let mut rows = Vec::new();
    for entry in &group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(resource) = anim::parse(content) else {
            continue;
        };
        let name = group
            .symbols
            .iter()
            .find(|s| s.resource_id == entry.id)
            .map_or("-", |s| s.name.as_str())
            .to_string();
        let verticals: Vec<&anim::AnimTrack> = resource
            .tracks
            .iter()
            .filter(|t| t.kind == Some(ChannelKind::Translate(Axis::Y)))
            .collect();
        if verticals.is_empty() {
            rows.push((name, resource.keys.len(), 0, 0_i64, 0_i64, 0_i64));
            continue;
        }
        // Accumulate straight down the key array, resetting at each TARGET —
        // which is where a segment starts and where the running total is zero.
        let mut lo = 0_i64;
        let mut hi = 0_i64;
        let mut running = 0_i64;
        let mut walk_hi = i64::MIN;
        let mut in_walk = false;
        for (index, key) in resource.keys.iter().enumerate() {
            if key.flags & 0x001 != 0 {
                running = 0;
                in_walk = key.bytes[0] == 0;
            }
            running += verticals
                .iter()
                .map(|t| i64::from(t.samples.get(index).copied().unwrap_or(0)))
                .sum::<i64>();
            lo = lo.min(running);
            hi = hi.max(running);
            if in_walk {
                walk_hi = walk_hi.max(running);
            }
        }
        rows.push((
            name,
            resource.keys.len(),
            verticals.len(),
            lo,
            hi,
            if walk_hi == i64::MIN { 0 } else { walk_hi },
        ));
    }
    rows.sort_by_key(|r| -r.4);
    println!(
        "{:<10} {:>5} {:>4} {:>7} {:>7} {:>9}",
        "resource", "keys", "vY", "min", "max", "walk max"
    );
    for (name, keys, count, lo, hi, walk_hi) in &rows {
        println!("{name:<10} {keys:>5} {count:>4} {lo:>7} {hi:>7} {walk_hi:>9}");
    }
    let lifted = rows.iter().filter(|r| r.4 > 20).count();
    println!(
        "\n{lifted} of {} resources ever lift the hips above rest by more than 20 units",
        rows.len()
    );
}

/// Across every model that binds a walk cycle: which node does each channel
/// kind drive?
///
/// If translation is exclusively a **root** channel while rotation is spread
/// across the skeleton, the two are not the same kind of quantity and the
/// original need not apply them the same way.
#[test]
#[ignore = "diagnostic"]
fn which_nodes_each_channel_kind_drives() {
    use mercs_formats::anim::{self, ChannelKind};
    use mercs_formats::{bwd, prj_directory};
    use std::collections::BTreeMap;

    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let anim_group = prj_directory::parse_group(&bytes, "ANIM").expect("ANIM");

    // kind -> node key -> how many bindings
    let mut census: BTreeMap<String, BTreeMap<i32, usize>> = BTreeMap::new();
    let mut models = 0_usize;
    for entry in &bwd_group.resources {
        let Ok(content) = prj_directory::resource_content(&bytes, entry) else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let mut reference = None;
        let mut bindings = Vec::new();
        for chunk in &file.chunks {
            let Ok(start) = usize::try_from(chunk.offset) else {
                continue;
            };
            let start = start + 8;
            let Some(end) = usize::try_from(chunk.size)
                .ok()
                .and_then(|s| s.checked_sub(8))
                .and_then(|s| start.checked_add(s))
            else {
                continue;
            };
            let Some(payload) = content.get(start..end) else {
                continue;
            };
            match chunk.tag.as_str() {
                "ANIM" => reference = anim::parse_reference(payload).ok(),
                "TSK\u{0}" => {
                    if let Some(binding) = anim::parse_task(payload)
                        .ok()
                        .and_then(|task| task.animation_binding())
                    {
                        bindings.push(binding);
                    }
                }
                _ => {}
            }
        }
        let (Some(reference), false) = (reference, bindings.is_empty()) else {
            continue;
        };
        let Some(bound) = anim_group
            .resources
            .iter()
            .find(|r| i32::from(r.id) == i32::from(reference.id))
        else {
            continue;
        };
        let Some(resource) = prj_directory::resource_content(&bytes, bound)
            .ok()
            .and_then(|c| anim::parse(c).ok())
        else {
            continue;
        };
        models += 1;
        for binding in &bindings {
            let Some(track) = usize::try_from(binding.track)
                .ok()
                .and_then(|i| resource.tracks.get(i))
            else {
                continue;
            };
            let label = match track.kind {
                Some(ChannelKind::Translate(axis)) => format!("translate {axis:?}"),
                Some(ChannelKind::Rotate(axis)) => format!("rotate    {axis:?}"),
                None => "no kind".to_string(),
            };
            *census
                .entry(label)
                .or_default()
                .entry(binding.node_key)
                .or_default() += 1;
        }
    }
    println!("{models} models bind a walk cycle\n");
    for (kind, nodes) in &census {
        let total: usize = nodes.values().sum();
        let mut listed: Vec<(i32, usize)> = nodes.iter().map(|(&k, &v)| (k, v)).collect();
        listed.sort_by_key(|&(_, count)| std::cmp::Reverse(count));
        let head: Vec<String> = listed
            .iter()
            .take(8)
            .map(|(node, count)| format!("{node}x{count}"))
            .collect();
        println!(
            "{kind:<14} {total:>5} bindings over {:>2} distinct nodes: {}",
            nodes.len(),
            head.join(" ")
        );
    }
}

/// Do all walking chassis carry an identifiable pair of feet, and is the
/// lowest posed vertex one of them?
#[test]
#[ignore = "diagnostic"]
fn every_walking_chassis_has_nameable_feet() {
    use mercs_formats::prj_directory;

    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let mut without = Vec::new();
    let mut counts = std::collections::BTreeMap::new();
    let mut checked = 0;
    for symbol in &bwd_group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if chassis_animation::animation(&bytes, &name).is_none() {
            continue;
        }
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() {
            continue;
        }
        checked += 1;
        let feet: Vec<&String> = model
            .part_names
            .iter()
            .filter(|n| {
                let n = n.to_ascii_uppercase();
                n.contains("FOOT") || n.contains("TOE")
            })
            .collect();
        *counts.entry(feet.len()).or_insert(0_usize) += 1;
        if feet.is_empty() {
            without.push((name.clone(), model.part_names.clone()));
        }
    }
    println!("{checked} animating models checked");
    println!("parts matching FOOT/TOE, by count: {counts:?}");
    for (name, parts) in without.iter().take(8) {
        println!("  no feet: {name:<10} {parts:?}");
    }
}

/// **A model has a vertical root channel exactly when it has feet.**
#[test]
#[ignore = "diagnostic"]
fn the_vertical_channel_and_the_feet_are_the_same_set() {
    use mercs_formats::anim::{Axis, ChannelKind};
    use mercs_formats::prj_directory;

    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let (mut both, mut channel_only, mut feet_only, mut neither) = (0, Vec::new(), Vec::new(), 0);
    for symbol in &bwd_group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() {
            continue;
        }
        let has_channel = animation
            .tracks
            .iter()
            .any(|t| t.kind == Some(ChannelKind::Translate(Axis::Y)));
        let has_feet = model.part_names.iter().any(|n| {
            let n = n.to_ascii_uppercase();
            n.contains("FOOT") || n.contains("TOE")
        });
        match (has_channel, has_feet) {
            (true, true) => both += 1,
            (true, false) => channel_only.push(name),
            (false, true) => feet_only.push(name),
            (false, false) => neither += 1,
        }
    }
    println!(
        "both {both}, channel but no feet {channel_only:?}, feet but no channel {feet_only:?}, neither {neither}"
    );
}

/// Every distinct foot part suffix in the corpus, so the closed list is closed.
#[test]
#[ignore = "diagnostic"]
fn every_foot_part_suffix() {
    use mercs_formats::prj_directory;
    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let mut suffixes: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for symbol in &bwd_group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if chassis_animation::animation(&bytes, &name).is_none() {
            continue;
        }
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        for part in &model.part_names {
            let upper = part.to_ascii_uppercase();
            if !(upper.contains("FOOT") || upper.contains("TOE")) {
                continue;
            }
            let key = mercs_assets::lod::parse(part).map_or(upper, |d| d.part.to_ascii_uppercase());
            *suffixes.entry(key).or_default() += 1;
        }
    }
    println!("{suffixes:?}");
}

/// What is below the feet, and by how much, once a chassis is grounded.
#[test]
#[ignore = "diagnostic"]
fn what_hangs_below_the_soles() {
    let bytes = archive();
    for name in [
        "hellbrgr", "jenner", "timbrwlf", "cauldron", "direwolf", "warhawk", "strmcrow",
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        let feet = model.foot_parts();
        println!(
            "\n=== {name}: parts {:?}\n  feet {:?}",
            model.part_names,
            feet.iter()
                .map(|&i| &model.part_names[i])
                .collect::<Vec<_>>()
        );
        let mut worst: Vec<(f64, usize)> = Vec::new();
        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        for tick in 0..400 {
            actor.advance(&animation, tick, 0.020, false);
            if tick < 150 {
                continue;
            }
            let posed = actor.pose(&model, &animation);
            let lift = f64::from(mercs_assets::pose::foot_contact_lift(&model, &posed));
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
                if low.is_finite() {
                    let grounded = low + lift;
                    if worst.len() <= index {
                        worst.resize(index + 1, (f64::MAX, 0));
                    }
                    worst[index].0 = worst[index].0.min(grounded);
                    worst[index].1 = index;
                }
            }
        }
        let mut ranked: Vec<(usize, f64)> = worst
            .iter()
            .enumerate()
            .filter(|(_, (v, _))| v.is_finite())
            .map(|(i, (v, _))| (i, *v))
            .collect();
        ranked.sort_by(|a, b| a.1.total_cmp(&b.1));
        for (index, low) in ranked.iter().take(5) {
            println!(
                "  {:<10} lowest grounded {low:+8.1}",
                model.part_names[*index]
            );
        }
    }
}

/// **The bounce.** Where each foot's sole is, tick by tick.
///
/// A walk keeps one foot planted, so the *lower* of the two soles should hold
/// still while the other swings. Grounding follows the lower sole, so whatever
/// the lower sole does, the body now does too — if it swings, the body bounces
/// by exactly that much.
#[test]
#[ignore = "diagnostic"]
fn where_each_sole_goes_over_a_cycle() {
    let bytes = archive();
    for (name, throttle) in [
        ("hellbrgr", 0.020_f32),
        ("hellbrgr", 0.790),
        ("warhawk", 0.020),
        ("warhawk", 0.790),
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        // Group the foot parts into a left set and a right set.
        let feet = model.foot_parts();
        let mut left = Vec::new();
        let mut right = Vec::new();
        for index in feet {
            let part = model.part_names[index].to_ascii_uppercase();
            let side = mercs_assets::lod::parse(&part).map(|d| d.part);
            match side.as_deref().and_then(|p| p.chars().next()) {
                Some('L') => left.push(index),
                Some('R') => right.push(index),
                _ => {}
            }
        }

        let sole = |pose: &mercs_assets::pose::Pose, parts: &[usize]| {
            let mut low = f64::MAX;
            for &index in parts {
                let (Some(part), Some(transform)) =
                    (model.part_nodes.get(index), pose.transforms.get(index))
                else {
                    continue;
                };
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
            }
            low
        };

        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        let mut lower = (f64::MAX, f64::MIN);
        let mut trace = Vec::new();
        for tick in 0..500 {
            actor.advance(&animation, tick, throttle, false);
            if tick < 200 {
                continue;
            }
            let posed = actor.pose(&model, &animation);
            let (l, r) = (sole(&posed, &left), sole(&posed, &right));
            let low = l.min(r);
            lower.0 = lower.0.min(low);
            lower.1 = lower.1.max(low);
            trace.push((tick, actor.primary_key(), l, r, low));
        }
        println!(
            "\n=== {name} throttle {throttle}: lower sole swings {:+.0} .. {:+.0}  (that is the bounce)",
            lower.0, lower.1
        );
        for (tick, key, l, r, low) in trace.iter().step_by(8).take(24) {
            println!("  t{tick:<3} k{key:<3} left {l:+8.1}  right {r:+8.1}  lower {low:+8.1}");
        }
    }
}

/// **The stop.** Which segment is the cycle in once the throttle goes to zero?
///
/// The walk, run and reverse segments share one key array — keys 0..11, 12..19
/// and 20..31 — so the key index says which one is actually playing, and the
/// gait field alone does not.
#[test]
#[ignore = "diagnostic"]
fn what_the_cycle_does_when_the_throttle_goes_to_zero() {
    let bytes = archive();
    for name in ["warhawk", "hellbrgr"] {
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        println!("\n=== {name}: {} keys", animation.keys.len());
        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        let mut last = (i32::MIN, i8::MIN, i8::MIN);
        for tick in 0..3000 {
            // Run for 400 ticks, then stop dead.
            let throttle = if tick < 400 { 0.790_f32 } else { 0.0 };
            actor.advance(&animation, tick, throttle, false);
            let now = (
                actor.primary_key(),
                actor.current_gait(),
                actor.requested_gait(),
            );
            if now == last {
                continue;
            }
            last = now;
            let segment = match now.0 {
                0..=11 => "walk",
                12..=19 => "run",
                20..=31 => "REVERSE",
                _ => "-",
            };
            println!(
                "  t{tick:<3} throttle {throttle:.2}  key {:<3} {segment:<7} current {:>2} requested {:>2}",
                now.0, now.1, now.2
            );
        }
    }
}

/// **One joint at a time.** Which rotation flings the foot?
///
/// The angles are ordinary and the rigging maps sensibly, so if a leg still
/// throws its foot 600 units up the fault is in how one joint composes. Drive
/// each track alone, at the extreme it actually reaches, and read off what that
/// does to the sole and to the joint's own pivot.
#[test]
#[ignore = "diagnostic"]
fn one_joint_at_a_time() {
    use mercs_assets::pose::Channel;
    use mercs_formats::anim;

    let bytes = archive();
    for name in ["hellbrgr", "warhawk"] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        println!("\n=== {name}");

        // Each track's extremes over a cycle, so each joint is driven to a
        // value it genuinely reaches rather than an invented one.
        let mut extremes = vec![(0.0_f32, 0.0_f32); animation.tracks.len()];
        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        for tick in 0..600 {
            actor.advance(&animation, tick, 0.020, false);
            for (index, &value) in actor.channel_values().iter().enumerate() {
                extremes[index].0 = extremes[index].0.min(value);
                extremes[index].1 = extremes[index].1.max(value);
            }
        }

        for (index, track) in animation.tracks.iter().enumerate() {
            let Some(kind) = track.kind else { continue };
            let resolved = model.node_key_for_binding(track.node_key);
            let owner = model
                .part_nodes
                .iter()
                .position(|p| p.node_key == resolved)
                .and_then(|i| model.part_names.get(i))
                .map_or("-", String::as_str);
            let pivot = model
                .node_worlds
                .get(&resolved)
                .map_or([0.0; 3], |w| [w.rows[0][3], w.rows[1][3], w.rows[2][3]]);

            // Drive this one channel to its most negative and most positive.
            let mut worst = (0.0_f64, 0.0_f64);
            for extreme in [extremes[index].0, extremes[index].1] {
                let scaled = if kind.is_rotation() {
                    extreme * anim::ROTATION_SCALE
                } else {
                    extreme
                };
                let posed = mercs_assets::pose::compose(
                    &model,
                    &[Channel {
                        node_key: track.node_key,
                        kind,
                        value: scaled,
                    }],
                );
                let (lo, hi) = posed_span(&model, &posed);
                worst.0 = worst.0.min(lo);
                worst.1 = worst.1.max(hi);
            }
            println!(
                "  t{index:<2} node {:<3} {:<14} own={owner:<9} pivot y {:+7.1}  \
                 range {:+7.1}..{:+7.1} deg  -> model spans {:+8.1}..{:+8.1}",
                track.node_key,
                format!("{kind:?}"),
                pivot[1],
                extremes[index].0
                    * if kind.is_rotation() {
                        anim::ROTATION_SCALE
                    } else {
                        1.0
                    },
                extremes[index].1
                    * if kind.is_rotation() {
                        anim::ROTATION_SCALE
                    } else {
                        1.0
                    },
                worst.0,
                worst.1
            );
        }
    }
}

/// **Does the leg fold the wrong way?**
///
/// Both of a Warhawk's feet sit high at once — a common-mode lift, which is
/// what a leg curling up rather than extending would produce, and it would also
/// fold the ankle under the sole. So: negate every leg rotation and see whether
/// the feet plant and the ankle clears. A hypothesis test, not a fix.
#[test]
#[ignore = "diagnostic"]
fn what_negating_the_leg_rotations_does() {
    use mercs_assets::pose::Channel;
    use mercs_formats::anim;

    let bytes = archive();
    println!(
        "{:<9} {:<10} {:>22} {:>22}",
        "chassis", "rotations", "lower sole over cycle", "deepest non-foot"
    );
    for name in [
        "hellbrgr", "jenner", "elementa", "timbrwlf", "cauldron", "warhawk", "strmcrow",
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        let feet = model.foot_parts();

        for (label, negate) in [("as authored", false), ("negated", true)] {
            let mut actor = chassis_animation::ActorAnimation::new(&animation);
            let mut sole = (f64::MAX, f64::MIN);
            let mut deepest = f64::MAX;
            for tick in 0..500 {
                actor.advance(&animation, tick, 0.020, false);
                if tick < 200 {
                    continue;
                }
                let channels: Vec<Channel> = animation
                    .tracks
                    .iter()
                    .zip(actor.channel_values())
                    .filter_map(|(track, &value)| {
                        let kind = track.kind?;
                        // Only the leg joints: every rotation below the hips.
                        let leg = kind.is_rotation() && track.node_key != 1;
                        let scaled = if kind.is_rotation() {
                            value * anim::ROTATION_SCALE
                        } else {
                            value
                        };
                        Some(Channel {
                            node_key: track.node_key,
                            kind,
                            value: if negate && leg { -scaled } else { scaled },
                        })
                    })
                    .collect();
                let posed = mercs_assets::pose::compose(&model, &channels);

                let mut low_foot = f64::MAX;
                let mut low_other = f64::MAX;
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
                // Ground on the sole, then see what is left below it.
                sole.0 = sole.0.min(low_foot);
                sole.1 = sole.1.max(low_foot);
                deepest = deepest.min(low_other - low_foot);
            }
            println!(
                "{name:<9} {label:<10} {:>10.0} ..{:>10.0} {:>22.0}",
                sole.0, sole.1, deepest
            );
        }
    }
}

/// **Is every node's world matrix actually rigid?**
///
/// `pose::rigid_inverse` inverts by transposing the linear part, which is the
/// inverse only if that part is orthonormal. If a placement carries a scale the
/// conjugation `W R W^-1` is wrong — and wrong by a *different* amount for a
/// parent than for its child, which would pull a limb apart at the shared
/// joint. The owner reports exactly that at the knee.
#[test]
#[ignore = "diagnostic"]
fn are_the_node_world_matrices_orthonormal() {
    use mercs_formats::prj_directory;

    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let mut worst_overall = (0.0_f64, String::new(), 0_i32);
    let mut offenders = 0usize;
    let mut checked = 0usize;

    for symbol in &bwd_group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if chassis_animation::animation(&bytes, &name).is_none() {
            continue;
        }
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() {
            continue;
        }
        checked += 1;
        let mut worst = (0.0_f64, 0_i32, [0.0_f64; 3], 0.0_f64);
        for (&key, world) in &model.node_worlds {
            // Row lengths, which are the scale factors of an orthogonal basis.
            let mut lengths = [0.0_f64; 3];
            for (row, length) in lengths.iter_mut().enumerate() {
                *length = (0..3)
                    .map(|c| world.rows[row][c].powi(2))
                    .sum::<f64>()
                    .sqrt();
            }
            // Off-diagonal dot products, which are zero for an orthogonal basis.
            let mut skew = 0.0_f64;
            for a in 0..3 {
                for b in (a + 1)..3 {
                    let dot: f64 = (0..3).map(|c| world.rows[a][c] * world.rows[b][c]).sum();
                    skew = skew.max(dot.abs());
                }
            }
            let deviation = lengths.iter().map(|l| (l - 1.0).abs()).fold(skew, f64::max);
            if deviation > worst.0 {
                let determinant = world.rows[0][0]
                    * (world.rows[1][1] * world.rows[2][2] - world.rows[1][2] * world.rows[2][1])
                    - world.rows[0][1]
                        * (world.rows[1][0] * world.rows[2][2]
                            - world.rows[1][2] * world.rows[2][0])
                    + world.rows[0][2]
                        * (world.rows[1][0] * world.rows[2][1]
                            - world.rows[1][1] * world.rows[2][0]);
                worst = (deviation, key, lengths, determinant);
            }
        }
        if worst.0 > 1e-6 {
            offenders += 1;
            if worst.0 > worst_overall.0 {
                worst_overall = (worst.0, name.clone(), worst.1);
            }
        }
        if matches!(
            name.as_str(),
            "warhawk" | "hellbrgr" | "strmcrow" | "jenner" | "cauldron" | "timbrwlf" | "direwolf"
        ) {
            println!(
                "{name:<10} worst node 0x{:X}  deviation {:.6}  row lengths {:?}  det {:+.4}",
                worst.1, worst.0, worst.2, worst.3
            );
        }
    }
    println!("\n{offenders} of {checked} animating models carry a non-rigid node matrix");
    println!("worst overall: {worst_overall:?}");
}

/// **Do a parent and its child agree at their shared joint?**
///
/// Two parts joined at a pivot must map that pivot to the same point, whatever
/// either of them is rotating by. If they do not, the limb comes apart — and
/// the arithmetic says they cannot disagree unless the conjugation is broken,
/// so measuring the gap says how broken.
#[test]
#[ignore = "diagnostic"]
fn how_far_a_knee_comes_apart() {
    let bytes = archive();
    for name in [
        "hellbrgr", "jenner", "timbrwlf", "cauldron", "warhawk", "strmcrow",
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        // Every parent/child pair among the parts that carry geometry.
        let pairs: Vec<(usize, usize, i32)> = model
            .part_nodes
            .iter()
            .enumerate()
            .filter_map(|(child, part)| {
                let parent_key = *model.node_parents.get(&part.node_key)?;
                let parent = model
                    .part_nodes
                    .iter()
                    .position(|p| p.node_key == parent_key)?;
                Some((parent, child, part.node_key))
            })
            .collect();

        let mut worst = (0.0_f64, String::new());
        for tick in 0..500 {
            actor.advance(&animation, tick, 0.020, false);
            if tick < 200 {
                continue;
            }
            let posed = actor.pose(&model, &animation);
            for &(parent, child, joint) in &pairs {
                // The child's own pivot, in model space.
                let Some(world) = model.node_worlds.get(&joint) else {
                    continue;
                };
                let pivot = [world.rows[0][3], world.rows[1][3], world.rows[2][3]];
                let (Some(a), Some(b)) =
                    (posed.transforms.get(parent), posed.transforms.get(child))
                else {
                    continue;
                };
                let (pa, pb) = (a.transform_point(pivot), b.transform_point(pivot));
                let gap =
                    ((pa[0] - pb[0]).powi(2) + (pa[1] - pb[1]).powi(2) + (pa[2] - pb[2]).powi(2))
                        .sqrt();
                if gap > worst.0 {
                    worst = (
                        gap,
                        format!("{} / {}", model.part_names[parent], model.part_names[child]),
                    );
                }
            }
        }
        println!("{name:<10} worst joint gap {:8.1} at {}", worst.0, worst.1);
    }
}

/// **The crouch.** Where do the hips sit once the model is grounded?
///
/// Grounding puts the lowest sole on the floor, so the hips end up at their
/// authored height minus however far the leg rotations have lifted that sole.
/// Legs that curl therefore read as a Mech squatting.
#[test]
#[ignore = "diagnostic"]
fn how_far_the_hips_drop_once_grounded() {
    let bytes = archive();
    for name in [
        "hellbrgr", "jenner", "timbrwlf", "cauldron", "warhawk", "strmcrow",
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        let hips_node = model.node_key_for_binding(1);
        let hips_rest = model
            .node_worlds
            .get(&hips_node)
            .map_or(0.0, |world| world.rows[1][3]);
        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        let mut hips = (f64::MAX, f64::MIN);
        for tick in 0..500 {
            actor.advance(&animation, tick, 0.020, false);
            if tick < 200 {
                continue;
            }
            let posed = actor.pose(&model, &animation);
            let lift = f64::from(mercs_assets::pose::foot_contact_lift(&model, &posed));
            let moved = posed.transforms[0].transform_point([0.0, hips_rest, 0.0])[1] + lift;
            hips.0 = hips.0.min(moved);
            hips.1 = hips.1.max(moved);
        }
        println!(
            "{name:<10} hips stand at {hips_rest:6.0}, grounded they sit {:6.0} .. {:6.0}  \
             deepest crouch {:5.0} ({:.0}% of stance height)",
            hips.0,
            hips.1,
            hips_rest - hips.0,
            100.0 * (hips_rest - hips.0) / hips_rest
        );
    }
}

/// **Is a node's frame in the same basis as the geometry it moves?**
///
/// The conjugation `W R W^-1` reads `W` as the node's frame *in model space*,
/// and the vertices are in world axes — which the loader reaches by negating
/// `X`. If the placement matrices did not take that same negation, a rotation
/// would be applied in a mirrored frame, and the visible sense of it would flip
/// or not depending on how each node happens to be oriented. That is exactly
/// the shape of a defect that inverts some chassis and not others.
///
/// The check needs no animation: a node's pivot should sit inside, or very
/// near, the geometry it owns.
#[test]
#[ignore = "diagnostic"]
fn does_each_pivot_sit_in_its_own_part() {
    use mercs_formats::prj_directory;

    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let mut worst_overall: (f32, String, String) = (0.0, String::new(), String::new());
    let mut mirrored_models = Vec::new();
    let mut checked = 0usize;

    for symbol in &bwd_group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        if chassis_animation::animation(&bytes, &name).is_none() {
            continue;
        }
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() {
            continue;
        }
        checked += 1;
        let mut mirrored = 0usize;
        let show = matches!(
            name.as_str(),
            "hellbrgr" | "jenner" | "warhawk" | "strmcrow"
        );
        if show {
            println!("\n=== {name}");
        }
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
            // How far outside its own part's box the pivot falls, per axis.
            let mut outside = [0.0_f32; 3];
            for axis in 0..3 {
                outside[axis] = (bounds.min[axis] - pivot[axis])
                    .max(pivot[axis] - bounds.max[axis])
                    .max(0.0);
            }
            let far = outside[0].max(outside[1]).max(outside[2]);
            // A mirrored placement shows as the pivot sitting on the far side
            // in X while the part's own box is entirely on the other.
            let centre = bounds.centre();
            let flipped = centre[0].abs() > 20.0
                && pivot[0].abs() > 20.0
                && centre[0].signum() != pivot[0].signum();
            if flipped {
                mirrored += 1;
            }
            if far > worst_overall.0 {
                worst_overall = (far, name.clone(), model.part_names[index].clone());
            }
            if show {
                println!(
                    "  {:<10} node {:<3} pivot [{:+7.0} {:+7.0} {:+7.0}]  box x [{:+6.0} {:+6.0}] \
                     z [{:+6.0} {:+6.0}]  outside {far:6.0}{}",
                    model.part_names[index],
                    part.node_key,
                    pivot[0],
                    pivot[1],
                    pivot[2],
                    bounds.min[0],
                    bounds.max[0],
                    bounds.min[2],
                    bounds.max[2],
                    if flipped { "  MIRRORED" } else { "" }
                );
            }
        }
        if mirrored > 0 {
            mirrored_models.push((name, mirrored));
        }
    }
    println!("\n{checked} models checked");
    println!("worst pivot-outside-its-part: {worst_overall:?}");
    println!(
        "models with a pivot mirrored in X against its own geometry: {}",
        mirrored_models.len()
    );
    for (name, count) in mirrored_models.iter().take(10) {
        println!("  {name}: {count}");
    }
}

/// How deep is each chassis's leg chain, against whether it walks correctly?
#[test]
#[ignore = "diagnostic"]
fn how_deep_is_each_leg() {
    let bytes = archive();
    for (name, correct) in [
        ("hellbrgr", true),
        ("assassin", true),
        ("jenner", true),
        ("elementa", true),
        ("timbrwlf", false),
        ("maddog", false),
        ("cauldron", false),
        ("direwolf", false),
        ("warhawk", false),
        ("strmcrow", false),
    ] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() {
            continue;
        }
        // The deepest chain that ends at a foot part.
        let mut deepest = 0usize;
        let mut path = String::new();
        for index in model.foot_parts() {
            let mut names = Vec::new();
            let mut key = model.part_nodes[index].node_key;
            for _ in 0..16 {
                if let Some(position) = model.part_nodes.iter().position(|p| p.node_key == key) {
                    names.push(model.part_names[position].clone());
                }
                match model.node_parents.get(&key) {
                    Some(&parent) if parent != key => key = parent,
                    _ => break,
                }
            }
            if names.len() > deepest {
                deepest = names.len();
                names.reverse();
                path = names.join(" -> ");
            }
        }
        println!("{name:<10} correct={correct:<5} leg depth {deepest}  {path}");
    }
}

/// Across every walking chassis: does the sole reach the ground, and does
/// anything above it dip below?
#[test]
#[ignore = "diagnostic"]
fn the_whole_corpus_planted() {
    use mercs_formats::prj_directory;

    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let mut rows = Vec::new();
    for symbol in &bwd_group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        let feet = model.foot_parts();
        if feet.is_empty() {
            continue;
        }
        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        let mut highest_sole = f64::MIN;
        let mut deepest = f64::MAX;
        for tick in 0..400 {
            actor.advance(&animation, tick, 0.020, false);
            if tick < 150 {
                continue;
            }
            let posed = actor.pose(&model, &animation);
            let mut low_foot = f64::MAX;
            let mut low_other = f64::MAX;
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
        rows.push((name, highest_sole, deepest));
    }
    rows.sort_by(|a, b| a.2.total_cmp(&b.2));
    println!(
        "{:<10} {:>14} {:>18}",
        "chassis", "highest sole", "deepest non-foot"
    );
    for (name, sole, deep) in &rows {
        println!("{name:<10} {sole:>14.0} {deep:>18.0}");
    }
    println!("\n{} chassis", rows.len());
    println!(
        "soles never reaching the ground (highest > 40): {}",
        rows.iter().filter(|r| r.1 > 40.0).count()
    );
    println!(
        "something below the sole (deepest < 0): {}",
        rows.iter().filter(|r| r.2 < 0.0).count()
    );
}

/// **Does the cycle come out of run?** Traced under several throttle profiles.
///
/// The three gaits share one key array, so the key index is the only thing that
/// says which segment is actually playing. A run segment that never reaches its
/// exit key holds forever.
#[test]
#[ignore = "diagnostic"]
fn does_the_run_segment_ever_let_go() {
    use mercs_sim::animation as evaluator;

    let bytes = archive();
    for name in ["timbrwlf", "maddog", "hellbrgr", "warhawk"] {
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        for (label, decay) in [("cut to zero", 0.0_f32), ("ramp down", 0.97)] {
            let mut actor = chassis_animation::ActorAnimation::new(&animation);
            let mut throttle = 0.790_f32;
            let mut last = (i32::MIN, i8::MIN, i8::MIN);
            let mut settled_at = None;
            let mut log = Vec::new();
            for tick in 0..4000 {
                if tick >= 600 {
                    throttle = if decay == 0.0 { 0.0 } else { throttle * decay };
                }
                actor.advance(&animation, tick, throttle, false);
                let now = (
                    actor.primary_key(),
                    actor.current_gait(),
                    actor.requested_gait(),
                );
                if now != last {
                    last = now;
                    let segment = match now.0 {
                        0..=11 => "walk",
                        12..=19 => "RUN",
                        20..=31 => "reverse",
                        _ => "stopped",
                    };
                    log.push(format!(
                        "t{tick} thr {throttle:.3} key {} {segment} cur {} req {}",
                        now.0, now.1, now.2
                    ));
                }
                if actor.primary_key() == evaluator::NO_KEY && tick > 600 {
                    settled_at = Some(tick);
                    break;
                }
            }
            match settled_at {
                Some(tick) => println!("{name:<9} {label:<12} settles at t{tick}"),
                None => {
                    println!("{name:<9} {label:<12} **NEVER SETTLES**");
                    for line in log.iter().rev().take(8).rev() {
                        println!("      {line}");
                    }
                }
            }
        }
    }
}

/// **Sweep the moment the throttle is released across a whole key period.**
///
/// "It can get stuck" is a phase-dependent latch, and a single release tick
/// cannot find one. This releases at every tick of two full keyframe periods
/// and reports any phase that never reaches the stop.
#[test]
#[ignore = "diagnostic"]
fn is_settling_after_a_run_phase_dependent() {
    use mercs_sim::animation as evaluator;

    let bytes = archive();
    for name in [
        "timbrwlf", "maddog", "hellbrgr", "warhawk", "cauldron", "strmcrow",
    ] {
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        let span = (animation.period * 2).max(1);
        let mut stuck = Vec::new();
        let mut slowest = 0;
        for offset in 0..span {
            let release = 600 + offset;
            let mut actor = chassis_animation::ActorAnimation::new(&animation);
            let mut settled = None;
            for tick in 0..6000 {
                let throttle = if tick < release { 0.790_f32 } else { 0.0 };
                actor.advance(&animation, tick, throttle, false);
                if tick > release && actor.primary_key() == evaluator::NO_KEY {
                    settled = Some(tick - release);
                    break;
                }
            }
            match settled {
                Some(delay) => slowest = slowest.max(delay),
                None => stuck.push(offset),
            }
        }
        if stuck.is_empty() {
            println!(
                "{name:<9} period {:<3} every one of {span} release phases settles, slowest {slowest} ticks",
                animation.period
            );
        } else {
            println!(
                "{name:<9} period {:<3} **{} of {span} release phases NEVER settle**: {:?}",
                animation.period,
                stuck.len(),
                &stuck[..stuck.len().min(12)]
            );
        }
    }
}

/// **Which node is the torso?**
///
/// The physical update sends `(pitch, yaw, roll)` to "one model child"
/// (`docs/behavior/articulated-controls-and-jump-jets.md`) and this project
/// sends it only to the camera. Finding that child is model-format work, which
/// the node hierarchy now supports.
///
/// Two candidate identifications, printed side by side: the node the walk
/// cycle binds a `Rotate(Y)` to, and the node that is the upper body's root —
/// the ancestor of the head that hangs directly off the hips.
#[test]
#[ignore = "diagnostic"]
fn which_node_is_the_torso() {
    use mercs_formats::anim::{Axis, ChannelKind};
    use mercs_formats::prj_directory;

    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD");
    let mut agree = 0usize;
    let mut disagree = Vec::new();
    let mut no_yaw = 0usize;
    let mut no_head = Vec::new();
    let mut checked = 0usize;

    for symbol in &bwd_group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        if model.part_names.is_empty() {
            continue;
        }
        checked += 1;
        let base = model.node_namespace_base;

        // Candidate 1: the walk cycle's own yaw channel.
        let yawed: Vec<i32> = animation
            .tracks
            .iter()
            .filter(|t| t.kind == Some(ChannelKind::Rotate(Axis::Y)))
            .map(|t| t.node_key)
            .collect();

        // Candidate 2: walk up from the head to the child of the hips.
        let head = model
            .part_names
            .iter()
            .position(|n| n.to_ascii_uppercase().ends_with("_HEAD"))
            .or_else(|| {
                model
                    .part_names
                    .iter()
                    .position(|n| n.to_ascii_uppercase().ends_with("WINSH"))
            });
        let upper_root = head.and_then(|index| {
            let mut key = model.part_nodes[index].node_key;
            let mut previous = key;
            for _ in 0..16 {
                match model.node_parents.get(&key) {
                    Some(&parent) if parent != key => {
                        previous = key;
                        key = parent;
                    }
                    _ => break,
                }
            }
            // `key` is now the root (the hips); `previous` is its child on the
            // path to the head.
            if key == base + 1 {
                Some(previous - base)
            } else {
                None
            }
        });

        let show = matches!(
            name.as_str(),
            "hellbrgr" | "warhawk" | "atlas" | "anihilat" | "cicada"
        );
        if show {
            let owned: Vec<&str> = upper_root
                .map(|node| model.parts_moved_by_binding(node))
                .unwrap_or_default()
                .iter()
                .filter_map(|&i| model.part_names.get(i).map(String::as_str))
                .collect();
            println!(
                "{name:<10} yaw track {yawed:?}  upper-body root {upper_root:?}  owns {owned:?}"
            );
        }

        match (yawed.first(), upper_root) {
            (Some(&yaw), Some(root)) if yaw == root => agree += 1,
            (Some(&yaw), Some(root)) => disagree.push((name.clone(), yaw, root)),
            (Some(&yaw), None) => disagree.push((name.clone(), yaw, -1)),
            (None, Some(_)) => no_yaw += 1,
            (None, None) => no_head.push(name.clone()),
        }
    }

    println!("\n{checked} animating models");
    println!("yaw track and upper-body root agree: {agree}");
    println!("disagree: {disagree:?}");
    println!("no yaw track but an upper-body root was found: {no_yaw}");
    println!(
        "neither: {} {:?}",
        no_head.len(),
        &no_head[..no_head.len().min(8)]
    );
}

/// The one chassis whose head the torso rule cannot find.
#[test]
#[ignore = "diagnostic"]
fn what_the_annihilator_calls_its_head() {
    let bytes = archive();
    for name in ["anihilat", "cicada"] {
        let model = chassis_model::geometry(&bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
        println!("\n=== {name}: base 0x{:X}", model.node_namespace_base);
        for (index, part) in model.part_nodes.iter().enumerate() {
            println!(
                "  {:<10} node {:<3} parent {:?}",
                model.part_names[index],
                part.node_key - model.node_namespace_base,
                part.parent_key.map(|k| k - model.node_namespace_base)
            );
        }
    }
}

/// **Reverse, then forward, then stop.** Does the cycle still settle?
///
/// The earlier sweep only ever went forward and released. A flight found that
/// going into reverse, walking, coming back to forward and then stopping leaves
/// the animation running.
#[test]
#[ignore = "diagnostic"]
fn does_the_cycle_settle_after_a_reverse() {
    use mercs_sim::animation as evaluator;

    let bytes = archive();
    for name in ["timbrwlf", "hellbrgr", "warhawk", "strmcrow", "jenner"] {
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        // Four scripts, each ending with the throttle at zero and reverse off.
        for (label, script) in [
            ("forward, stop", vec![(0.790_f32, false), (0.0, false)]),
            ("reverse, stop", vec![(0.790, true), (0.0, false)]),
            (
                "fwd, rev, fwd, stop",
                vec![(0.790, false), (0.790, true), (0.790, false), (0.0, false)],
            ),
            (
                "fwd, rev, stop w/ latch",
                vec![(0.790, false), (0.790, true), (0.0, true)],
            ),
        ] {
            let phase = 600;
            let mut actor = chassis_animation::ActorAnimation::new(&animation);
            let last_phase_start = (script.len() as i32 - 1) * phase;
            let mut settled = None;
            let mut trail = Vec::new();
            for tick in 0..12_000 {
                let index = ((tick / phase) as usize).min(script.len() - 1);
                let (throttle, reverse) = script[index];
                actor.advance(&animation, tick, throttle, reverse);
                if tick > last_phase_start {
                    if actor.primary_key() == evaluator::NO_KEY {
                        settled = Some(tick - last_phase_start);
                        break;
                    }
                    if trail.last().map(|&(k, _, _)| k) != Some(actor.primary_key()) {
                        trail.push((
                            actor.primary_key(),
                            actor.current_gait(),
                            actor.requested_gait(),
                        ));
                    }
                }
            }
            match settled {
                Some(delay) => {
                    println!("{name:<9} {label:<24} settles {delay} ticks after the stop")
                }
                None => {
                    let cycle: Vec<i32> = trail.iter().rev().take(8).rev().map(|t| t.0).collect();
                    println!(
                        "{name:<9} {label:<24} **NEVER SETTLES** — looping keys {cycle:?}, gait {:?}",
                        trail.last()
                    );
                }
            }
        }
    }
}

/// Sweep *when* the reverse toggles happen, across a whole key period each.
#[test]
#[ignore = "diagnostic"]
fn sweep_the_reverse_toggle_timing() {
    use mercs_sim::animation as evaluator;

    let bytes = archive();
    for name in ["timbrwlf", "hellbrgr", "warhawk", "jenner"] {
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        let period = animation.period.max(1);
        let mut stuck: Vec<(i32, i32)> = Vec::new();
        let mut worst = 0;
        for into_reverse in 0..period {
            for back_to_forward in 0..period {
                let reverse_at = 400 + into_reverse;
                let forward_at = reverse_at + 400 + back_to_forward;
                let stop_at = forward_at + 400;
                let mut actor = chassis_animation::ActorAnimation::new(&animation);
                let mut settled = None;
                for tick in 0..(stop_at + 3000) {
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
                    Some(delay) => worst = worst.max(delay),
                    None => stuck.push((into_reverse, back_to_forward)),
                }
            }
        }
        if stuck.is_empty() {
            println!(
                "{name:<9} period {period:<3} all {} timings settle, worst {worst} ticks",
                period * period
            );
        } else {
            println!(
                "{name:<9} period {period:<3} **{} of {} timings NEVER SETTLE**, e.g. {:?}",
                stuck.len(),
                period * period,
                &stuck[..stuck.len().min(6)]
            );
        }
    }
}

/// Where the Timber Wolf latches after a reverse.
#[test]
#[ignore = "diagnostic"]
fn where_the_reverse_latches() {
    let bytes = archive();
    for name in ["timbrwlf", "hellbrgr"] {
        let Some(animation) = chassis_animation::animation(&bytes, name) else {
            continue;
        };
        println!("\n=== {name} (period {})", animation.period);
        let mut actor = chassis_animation::ActorAnimation::new(&animation);
        let mut last = (i32::MIN, i8::MIN, i8::MIN);
        for tick in 0..2600 {
            let (throttle, reverse) = if tick < 400 {
                (0.790_f32, false)
            } else if tick < 800 {
                (0.790, true)
            } else if tick < 1200 {
                (0.790, false)
            } else {
                (0.0, false)
            };
            actor.advance(&animation, tick, throttle, reverse);
            let now = (
                actor.primary_key(),
                actor.current_gait(),
                actor.requested_gait(),
            );
            if now == last {
                continue;
            }
            last = now;
            let segment = match now.0 {
                0..=11 => "walk",
                12..=19 => "run",
                20..=31 => "REVERSE",
                _ => "stopped",
            };
            println!(
                "  t{tick:<5} thr {throttle:.2} rev {reverse:<5} key {:<3} {segment:<8} cur {:>2} req {:>2}",
                now.0, now.1, now.2
            );
        }
    }
}

/// **Where the lower sole sits under the stance reading**, at walk and at run.
///
/// The reading (`docs/behavior/animation.md`, *Why the original never sees
/// it*): the root is drawn at the actor origin, the origin rests `MGEO` field 0
/// above the support, and the root channel rides on top as the evaluator adds
/// it. A standing chassis's soles then sit field 0 less key 1's authored height
/// off the ground, and this adds the posed walk cycle to that.
///
/// Printed per chassis, highest walking sole first: the standing residual,
/// then the lower sole's range over the whole run and from tick 1,000 on, at
/// a walk (throttle `0.020`) and at a run (`0.790`).
#[test]
#[ignore = "diagnostic"]
fn the_lower_sole_under_the_stance_reading() {
    use mercs_assets::{chassis, pose};
    use mercs_formats::anim::{Axis, ChannelKind};
    use mercs_formats::prj_directory;

    fn content<'a>(
        archive: &'a [u8],
        group: &prj_directory::PrjGroupIndex,
        name: &str,
    ) -> Option<&'a [u8]> {
        let id = group
            .symbols
            .iter()
            .find(|s| s.name.eq_ignore_ascii_case(name))?
            .resource_id;
        let entry = group.resources.iter().find(|e| e.id == id)?;
        prj_directory::resource_content(archive, entry).ok()
    }

    let bytes = archive();
    let bwd_group = prj_directory::parse_group(&bytes, "BWD").expect("BWD group");
    let mgeo_group = prj_directory::parse_group(&bytes, "MGEO").expect("MGEO group");
    let mut definitions = std::collections::BTreeMap::new();
    for symbol in &mgeo_group.symbols {
        if let Some(record) =
            content(&bytes, &mgeo_group, &symbol.name).and_then(chassis::model_definition)
        {
            definitions.insert(symbol.name.to_ascii_uppercase(), record);
        }
    }
    let lookup = |name: &str| definitions.get(&name.to_ascii_uppercase()).copied();

    let mut rows = Vec::new();
    for symbol in &bwd_group.symbols {
        let name = symbol.name.to_ascii_lowercase();
        let Some(animation) = chassis_animation::animation(&bytes, &name) else {
            continue;
        };
        if !animation
            .tracks
            .iter()
            .any(|track| track.kind == Some(ChannelKind::Translate(Axis::Y)))
        {
            continue;
        }
        let model = chassis_model::geometry(&bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        let Some(field_0) = content(&bytes, &bwd_group, &name)
            .and_then(|bwd| chassis::actor_data_from_bwd(bwd, &lookup).ok())
            .map(|data| f64::from(data.vertical_extent))
        else {
            println!("{name}: no MGEO field 0");
            continue;
        };
        let Some(root) = model.node_worlds.get(&model.node_key_for_binding(1)) else {
            println!("{name}: no key 1");
            continue;
        };
        let standing = field_0 - root.transform_point([0.0, 0.0, 0.0])[1];

        let mut gaits = Vec::new();
        for throttle in [0.020_f32, 0.790] {
            let mut actor = chassis_animation::ActorAnimation::new(&animation);
            let (mut low, mut high) = (f64::MAX, f64::MIN);
            let (mut steady_low, mut steady_high) = (f64::MAX, f64::MIN);
            for tick in 0..3000 {
                actor.advance(&animation, tick, throttle, false);
                let lift = pose::foot_contact_lift(&model, &actor.pose(&model, &animation));
                let sole = standing - f64::from(lift);
                low = low.min(sole);
                high = high.max(sole);
                if tick >= 1000 {
                    steady_low = steady_low.min(sole);
                    steady_high = steady_high.max(sole);
                }
            }
            gaits.push((actor.current_gait(), low, high, steady_low, steady_high));
        }
        rows.push((name, standing, gaits));
    }

    rows.sort_by(|a, b| b.2[0].4.total_cmp(&a.2[0].4));
    for (name, standing, gaits) in &rows {
        let columns: Vec<String> = gaits
            .iter()
            .map(|(gait, low, high, steady_low, steady_high)| {
                format!(
                    "gait {gait:>2} all {low:+5.0}..{high:+5.0} steady {steady_low:+5.0}..{steady_high:+5.0}"
                )
            })
            .collect();
        println!(
            "{name:<9} standing {standing:+5.0} | walk {} | run {}",
            columns[0], columns[1]
        );
    }
    println!("{} walking chassis", rows.len());
}
