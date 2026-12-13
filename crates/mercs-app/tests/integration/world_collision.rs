//! **What the world collides with** (wave 5's W15; `RULE` version 55, a
//! placeholder; both presets): mcc1scn1's destroyed wall sections let a Mech
//! through, and spa3scn1's cave holds one walked into its walls.
//!
//! ```text
//! MERCS_PRJ=".../MW2.PRJ" cargo test -p mercs-app --release --test integration world_collision:: -- --ignored --nocapture
//! ```
//!
//! The owner's notes to stage 9: "destroyed wall sections of the base on
//! mcc1scn1 continue to block the player (and other mechs) from traversing
//! even once they are gone" (Q19), and spa3's cave, where "it is currently
//! possible to push through the walls ... The AI can seemingly do this too,
//! and some times shifts to the platform above the cave" (Q18); in Classic
//! too. Both builds' removal deletes a destroyed static's node from the
//! lists the swept query and the support walk, and their support descent
//! takes a polygon only where its plane faces up; this project swept and
//! stood on a destroyed static, and stood an actor on an overhang's
//! underside. See `mercs_sim::world_collision`. Each walk below runs under
//! `WorldCollision::Before` (this project before version 55) as the control
//! that must fail, and under `WorldCollision::Recovered`.

use crate::common::{archive, stand_ins};
use mercs_app::geometry::measure_actors;
use mercs_app::world::{self, MissionWorld};
use mercs_assets::mission_runtime::{self as assembly, PlacedStatic};
use mercs_sim::mech::MechInput;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::world_collision::WorldCollision;

struct Scene {
    runtime: MissionRuntime,
    world: MissionWorld,
    statics: Vec<PlacedStatic>,
}

/// A scene assembled as the archive tests assemble one, its world installed.
fn scene(bytes: &[u8], name: &str) -> Option<Scene> {
    let resources = assembly::bwd_resources(bytes);
    let closure = assembly::closure_of(&resources, name);
    let groups = mercs_assets::groups::assemble(&closure, |_| None);
    let catalog = |class: u32| mercs_sim::weapon_catalog::class(class);
    let (mut runtime, report) =
        assembly::assemble(bytes, &closure, &groups, &catalog, stand_ins())?;
    measure_actors(bytes, &mut runtime, &report);
    let world = world::assemble(bytes, &closure);
    world.install(&mut runtime, &report.statics);
    Some(Scene {
        runtime,
        world,
        statics: report.statics,
    })
}

/// The scenery pieces placed at `key` in `resource`.
fn pieces(s: &Scene, resource: &str, key: i16) -> Vec<usize> {
    s.world
        .scenery_keys
        .iter()
        .enumerate()
        .filter(|(_, (r, k))| r == resource && *k == key)
        .map(|(i, _)| i)
        .collect()
}

/// The player set down at `at`, facing `heading`, at rest, as it spawned.
fn place(rt: &mut MissionRuntime, fresh: &mercs_sim::mech::MechState, at: Vector3, heading: f32) {
    rt.pilots[0].mech = fresh.clone();
    rt.pilots[0].collision = Default::default();
    rt.pilots[0].mech.position = at;
    rt.pilots[0].previous_position = at;
    rt.pilots[0].mech.heading_degrees = heading;
    rt.pilots[0].mech.previous_heading_degrees = heading;
    rt.pilots[0].mech.power = mercs_sim::movement::PowerState::default();
}

/// Full throttle ahead.
fn full() -> MechInput {
    MechInput {
        throttle: 1.0,
        ..MechInput::default()
    }
}

/// What a walk west through mcc1scn1's wall section `key` came to: how far
/// west the player reached, its world contacts, whether the section was
/// destroyed, and the support at the section's middle just under its top.
struct WallWalk {
    west: f32,
    contacts: u32,
    destroyed: bool,
    support_under_top: f32,
    wall: mercs_sim::projectiles::Target,
}

/// A walk west at full throttle from 1,600 units east of wall section
/// `key`'s middle (`MCC1ARE1`, a "Fortified Wall" box 5.3 m thick and
/// 53.6 m tall), with the section destroyed first if `destroy`.
fn walk_west_through(rule: WorldCollision, key: i16, destroy: bool) -> WallWalk {
    let bytes = archive();
    let mut s = scene(&bytes, "mcc1scn1").expect("mcc1scn1 assembles");
    let index = pieces(&s, "MCC1ARE1", key)[0];
    let rt = &mut s.runtime;
    rt.world_collision = rule;
    let wall = rt.scenery[index];
    let destroyed = destroy && rt.destroy_static_for_review(index);
    let fresh = rt.pilots[0].mech.clone();
    let middle = Vector3 {
        x: (wall.min.x + wall.max.x) * 0.5,
        y: 0.0,
        z: (wall.min.z + wall.max.z) * 0.5,
    };
    place(
        rt,
        &fresh,
        Vector3 {
            x: wall.max.x + 1_600.0,
            ..middle
        },
        -90.0,
    );
    let (mut west, mut contacts) = (f32::MAX, 0u32);
    let mut previous = rt.pilots[0].collision.consecutive;
    for _ in 0..1_500 {
        rt.step(&full());
        west = west.min(rt.pilots[0].mech.position.x);
        if rt.pilots[0].collision.consecutive == previous + 1
            && rt.pilots[0].collision.partner.is_none()
        {
            contacts += 1;
        }
        previous = rt.pilots[0].collision.consecutive;
    }
    let support_under_top = rt.support.height_at(middle.x, middle.z, wall.max.y - 500.0);
    println!(
        "{rule:?}, wall {key} (x {:.0}..{:.0}, top {:.0}), destroyed {destroyed}: the player came to x {west:.0} with {contacts} world contacts; the support under its top {support_under_top:.0}",
        wall.min.x, wall.max.x, wall.max.y
    );
    WallWalk {
        west,
        contacts,
        destroyed,
        support_under_top,
        wall,
    }
}

/// **A destroyed wall section lets a Mech through, under the recovery**:
/// the owner's wall (`MCC1ARE1` key 31, which his flight pressed 62 times
/// from tick 46,729 after he destroyed it) walked through once destroyed,
/// its box's top gone from the support; under the rules before, the same
/// walk is held at the wall it no longer is (the control). Standing, it
/// holds the walk under both; so does an indestructible section (key 34,
/// no hit points), which the hook cannot destroy.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn mcc1s_destroyed_wall_lets_a_mech_through() {
    for rule in [WorldCollision::Before, WorldCollision::Recovered] {
        let standing = walk_west_through(rule, 31, false);
        assert!(!standing.destroyed);
        assert!(
            standing.west > standing.wall.max.x && standing.contacts > 100,
            "{rule:?}: the standing wall holds the walk"
        );
        assert_eq!(standing.support_under_top, standing.wall.max.y);
        let gone = walk_west_through(rule, 31, true);
        assert!(gone.destroyed, "the hook destroys it");
        match rule {
            WorldCollision::Before => {
                assert!(
                    gone.west > gone.wall.max.x && gone.contacts > 100,
                    "before: held at the destroyed wall (the owner's report)"
                );
                assert_eq!(gone.support_under_top, gone.wall.max.y);
            }
            WorldCollision::Recovered => {
                assert!(
                    gone.west < gone.wall.min.x - 2_000.0,
                    "recovered: walked through, to x {}",
                    gone.west
                );
                assert!(gone.support_under_top < gone.wall.max.y, "its top is gone");
            }
        }
        let indestructible = walk_west_through(rule, 34, true);
        assert!(!indestructible.destroyed, "no hit points: not destroyed");
        assert!(indestructible.west > indestructible.wall.max.x);
    }
}

/// **The fix's reach**: every destructible static (hit points above zero)
/// whose standing subtree collides, over every mission scene, by name; how
/// many stand over ten metres (out of the support's band from the ground,
/// so only the sweep held a Mech at them), and how many have a destroyed
/// form that collides itself (over a metre tall), which stays solid as
/// both builds reveal it. The counts are this archive's, measured.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_destructible_statics_that_collide() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let (mut scenes, mut objects, mut colliders, mut tall, mut forms_solid) = (0, 0, 0, 0, 0);
    for name in assembly::mission_scenes(&resources) {
        let Some(s) = scene(&bytes, &name) else {
            continue;
        };
        let rt = &s.runtime;
        let mut by_name: std::collections::BTreeMap<String, (u32, u32, u32)> = Default::default();
        for placed in s.statics.iter().filter(|p| p.hit_points > 0) {
            let Some(subtree) = rt
                .static_subtrees
                .iter()
                .find(|t| t.handle == placed.handle)
            else {
                continue;
            };
            if subtree.colliders.is_empty() {
                continue;
            }
            let height = subtree
                .colliders
                .iter()
                .map(|&i| rt.scenery[i].max.y - rt.scenery[i].min.y)
                .fold(0.0_f32, f32::max);
            let form_solid = placed.destroyed_placement_key >= 0
                && s.world.scenery_keys.iter().enumerate().any(|(i, (r, k))| {
                    *r == placed.resource
                        && (*k == placed.destroyed_placement_key
                            || s.world.placement_parents.get(&(r.clone(), *k))
                                == Some(&placed.destroyed_placement_key))
                        && rt.scenery[i].max.y - rt.scenery[i].min.y > 100.0
                });
            let entry = by_name.entry(placed.name.clone()).or_default();
            entry.0 += 1;
            entry.1 += u32::from(height > 1_000.0);
            entry.2 += u32::from(form_solid);
            objects += 1;
            colliders += subtree.colliders.len();
            tall += u32::from(height > 1_000.0);
            forms_solid += u32::from(form_solid);
        }
        if by_name.is_empty() {
            continue;
        }
        scenes += 1;
        let list: Vec<String> = by_name
            .iter()
            .map(|(n, (c, t, f))| format!("{n:?} x{c} (over 10 m {t}, form solid {f})"))
            .collect();
        println!("{name}: {}", list.join("; "));
    }
    println!(
        "census: {objects} destructible statics with colliders in {scenes} scenes, {colliders} colliders, {tall} over 10 m tall, {forms_solid} whose destroyed form collides over 1 m"
    );
    assert_eq!(
        (objects, scenes, colliders, tall, forms_solid),
        (770, 52, 823, 400, 415)
    );
}

/// **spa3's pace for the cave's walks** (wave 5's R17): the runtime this
/// assembly builds runs at both builds' (no pace gravity, as every recording
/// before `RULE` 69); `MERCS_SPA3_PACE=ground` (or `on`) runs it at the
/// ground maps' pace as both presets now fly spa3, and a share from 2 to 99
/// at that share of both builds' speed.
fn spa3_pace(rt: &mut MissionRuntime) {
    use mercs_sim::spa3_pace::Spa3Pace;
    let pace = match std::env::var("MERCS_SPA3_PACE").as_deref() {
        Ok("ground" | "on") => Spa3Pace::Ground,
        Ok(p) => p.parse().map_or(Spa3Pace::Original, Spa3Pace::Percent),
        Err(_) => Spa3Pace::Original,
    };
    rt.pace_gravity = pace.pace_gravity("spa3scn1", rt.gravity);
    println!(
        "spa3 pace {pace:?}: movement over {:?} g; the player's movement {}, jump {}",
        rt.pace_gravity.map(|g| g.multiplier()),
        rt.pilots[0].mech.spec.movement,
        rt.pilots[0].mech.spec.jump
    );
}

/// The winding normal's `y` (`mercs_sim::projectiles`' `winding_normal`,
/// unnormalised): up where it is positive.
fn normal_y(p: &[Vector3; 3]) -> f32 {
    let [a, b, c] = p;
    (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z)
}

fn over(p: &[Vector3; 3], x: f32, z: f32) -> bool {
    let [a, b, c] = p;
    let area = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
    if area.abs() < 1e-3 {
        return false;
    }
    let u = ((b.x - x) * (c.z - z) - (c.x - x) * (b.z - z)) / area;
    let v = ((c.x - x) * (a.z - z) - (a.x - x) * (c.z - z)) / area;
    u >= 0.0 && v >= 0.0 && u + v <= 1.0
}

/// **spa3scn1's cave holds a Mech walked into its walls, under the
/// recovery.** The cave is `SPA3ARE1` key 5 (its floor, 137 units, and the
/// ramps to the spawn's ledge) and key 6 (its walls, which overhang the
/// floor). From every flat floor triangle's middle that stands on the floor
/// itself (no higher surface in the band over it), sixteen walks at full
/// throttle for 1,200 ticks, each from the Mech as it spawned, the AI
/// parked far off. A walk escapes when the Mech is set up more than three
/// metres in one tick past its first few ticks (an overhang's underside, the
/// owner's tick 12,576), stays under the floor plane over ten ticks (the
/// ice slab's underside, where his flight ended), or leaves the cave's
/// footprint. Under the rules before, walks escape (the control); under the
/// recovery, none.
fn spa3s_cave_holds_a_mech_walked_into_its_walls(bytes: &[u8]) {
    for rule in [WorldCollision::Before, WorldCollision::Recovered] {
        let mut s = scene(bytes, "spa3scn1").expect("spa3scn1 assembles");
        let polygons_of = |pieces: &[usize], rt: &MissionRuntime| -> Vec<[Vector3; 3]> {
            pieces
                .iter()
                .flat_map(|&i| {
                    let r = rt.scenery[i].polygons.expect("a mesh");
                    rt.scenery_polygons[r.start as usize..(r.start + r.count) as usize].to_vec()
                })
                .collect()
        };
        let floor = polygons_of(&pieces(&s, "SPA3ARE1", 5), &s.runtime);
        let walls = polygons_of(&pieces(&s, "SPA3ARE1", 6), &s.runtime);
        assert!(!floor.is_empty() && !walls.is_empty(), "the cave's pieces");
        let overhangs = walls.iter().filter(|p| normal_y(p) < 0.0).count();
        let footprint: Vec<[Vector3; 3]> = floor.iter().chain(&walls).copied().collect();
        let rt = &mut s.runtime;
        rt.world_collision = rule;
        rt.support.set_from_above(true);
        spa3_pace(rt);
        let starts: Vec<Vector3> = floor
            .iter()
            .filter(|p| normal_y(p) > 0.0 && p.iter().all(|v| (v.y - 137.0).abs() < 1.0))
            .map(|p| Vector3 {
                x: (p[0].x + p[1].x + p[2].x) / 3.0,
                y: 137.0,
                z: (p[0].z + p[1].z + p[2].z) / 3.0,
            })
            .filter(|p| rt.support.height_at(p.x, p.z, p.y) == 137.0)
            .collect();
        for actor in &mut rt.ai {
            actor.mech.position.x += 1_000_000.0;
        }
        let fresh = rt.pilots[0].mech.clone();
        let (mut walks, mut moved, mut escaped, mut lifted, mut under, mut out) =
            (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
        let mut examples = Vec::new();
        for start in &starts {
            for bearing in 0..16 {
                let heading = bearing as f32 * 22.5 - 180.0;
                place(rt, &fresh, *start, heading);
                walks += 1;
                let (mut left, mut lift, mut low) = (false, false, false);
                let (mut previous_y, mut below) = (start.y, 0);
                for tick in 0..1_200 {
                    rt.step(&full());
                    let p = rt.pilots[0].mech.position;
                    lift |= tick > 4 && p.y - previous_y > 300.0;
                    below = if p.y < 0.0 { below + 1 } else { 0 };
                    low |= below > 10;
                    left |= !footprint.iter().any(|t| over(t, p.x, p.z));
                    previous_y = p.y;
                }
                let (dx, dz) = (
                    rt.pilots[0].mech.position.x - start.x,
                    rt.pilots[0].mech.position.z - start.z,
                );
                moved += u32::from(dx.hypot(dz) > 1_000.0);
                lifted += u32::from(lift);
                under += u32::from(low);
                out += u32::from(left);
                if lift || low || left {
                    escaped += 1;
                    if examples.len() < 5 {
                        examples.push(format!(
                            "from ({:.0}, {:.0}) heading {heading}: lifted {lift}, under {low}, out {left}, ended ({:.0}, {:.0}, {:.0})",
                            start.x,
                            start.z,
                            rt.pilots[0].mech.position.x,
                            rt.pilots[0].mech.position.y,
                            rt.pilots[0].mech.position.z
                        ));
                    }
                }
            }
        }
        println!(
            "spa3scn1 {rule:?}: {} of the walls' {} triangles overhang; {walks} walks from {} floor points, {moved} moved over 10 m, {escaped} escaped (lifted {lifted}, under the floor {under}, out of the cave {out})",
            overhangs,
            walls.len(),
            starts.len()
        );
        for line in examples {
            println!("  {line}");
        }
        assert!(walks >= 300 && moved + 10 >= walks, "the walks walked");
        match rule {
            WorldCollision::Before => assert!(escaped > 0, "the control: walks escape"),
            WorldCollision::Recovered => assert_eq!(escaped, 0, "none escapes"),
        }
    }
}

/// **The facing rule's reach**: per mission scene, the support's polygons
/// whose plane faces down (or stands on edge), and of them how many lie
/// reach the support's ten-metre band over the surface under them (an
/// upward polygon or box, else the floor plane) at their middle or near a
/// corner, where an actor could have been set on one before version 55. A
/// count, printed.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_support_s_downward_polygons() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let (mut scenes, mut down, mut within) = (0u32, 0usize, 0usize);
    for name in assembly::mission_scenes(&resources) {
        let Some(s) = scene(&bytes, &name) else {
            continue;
        };
        let mut support = s.runtime.support.clone();
        support.set_from_above(true);
        let polygons = support.polygons();
        let (mut d, mut w) = (0usize, 0usize);
        for p in polygons.iter().filter(|p| normal_y(p) <= 0.0) {
            d += 1;
            let centre = [
                (p[0].x + p[1].x + p[2].x) / 3.0,
                (p[0].y + p[1].y + p[2].y) / 3.0,
                (p[0].z + p[1].z + p[2].z) / 3.0,
            ];
            // Its middle and each corner a tenth of the way in: a large
            // overhang may reach the band near its foot alone.
            let reaches = std::iter::once(centre)
                .chain(p.iter().map(|v| {
                    [
                        v.x + (centre[0] - v.x) * 0.1,
                        v.y + (centre[1] - v.y) * 0.1,
                        v.z + (centre[2] - v.z) * 0.1,
                    ]
                }))
                .any(|[x, y, z]| {
                    let floor = support.height_below(x, z, y);
                    y > floor && y - floor <= mercs_sim::support::SUPPORT_BAND
                });
            w += usize::from(reaches);
        }
        if d > 0 {
            scenes += 1;
            down += d;
            within += w;
            println!(
                "{name}: {d} of {} support polygons face down or stand on edge, {w} of them within the band over the surface under them",
                polygons.len()
            );
        }
    }
    println!(
        "census: {down} downward support polygons in {scenes} scenes, {within} within the band over the surface under them"
    );
}

/// **The owner's condition on the upward-face rule** (his answer to W15's
/// question 2: "as long as it doesn't allow the player or AI to go out of
/// bounds"): on spa3scn1, a Mech that jumps from the floor at the walls and
/// lands on a steep upward face (as his Classic jump did, 9 m up the west
/// wall), then walks, jumps again or is turned on from there, never leaves
/// the cave, goes under its floor or reaches the deck above. From every
/// floor point of the walk test, sixteen bearings, each a sequence of
/// jumps and walks (jump at full throttle 300 ticks, walk 300, turn a
/// quarter and jump again 300, walk 300, turn back and jump 300, walk
/// 300), from the Mech as it spawned. Counted: escapes (out of the cave's
/// footprint, under the floor plane over ten ticks, or over 100 m, the
/// deck), landings on a wall face (supported more than 3 m over the floor),
/// and the highest point reached.
fn spa3s_cave_holds_a_mech_that_jumps_onto_its_walls(bytes: &[u8]) {
    for rule in [WorldCollision::Before, WorldCollision::Recovered] {
        let mut s = scene(bytes, "spa3scn1").expect("spa3scn1 assembles");
        let polygons_of = |pieces: &[usize], rt: &MissionRuntime| -> Vec<[Vector3; 3]> {
            pieces
                .iter()
                .flat_map(|&i| {
                    let r = rt.scenery[i].polygons.expect("a mesh");
                    rt.scenery_polygons[r.start as usize..(r.start + r.count) as usize].to_vec()
                })
                .collect()
        };
        let floor = polygons_of(&pieces(&s, "SPA3ARE1", 5), &s.runtime);
        let walls = polygons_of(&pieces(&s, "SPA3ARE1", 6), &s.runtime);
        let footprint: Vec<[Vector3; 3]> = floor.iter().chain(&walls).copied().collect();
        let rt = &mut s.runtime;
        rt.world_collision = rule;
        rt.support.set_from_above(true);
        spa3_pace(rt);
        let starts: Vec<Vector3> = floor
            .iter()
            .filter(|p| normal_y(p) > 0.0 && p.iter().all(|v| (v.y - 137.0).abs() < 1.0))
            .map(|p| Vector3 {
                x: (p[0].x + p[1].x + p[2].x) / 3.0,
                y: 137.0,
                z: (p[0].z + p[1].z + p[2].z) / 3.0,
            })
            .filter(|p| rt.support.height_at(p.x, p.z, p.y) == 137.0)
            .collect();
        for actor in &mut rt.ai {
            actor.mech.position.x += 1_000_000.0;
        }
        let fresh = rt.pilots[0].mech.clone();
        let (mut runs, mut escaped, mut on_walls, mut highest) = (0u32, 0u32, 0u32, f32::MIN);
        let mut examples = Vec::new();
        for start in &starts {
            for bearing in 0..16 {
                let heading = bearing as f32 * 22.5 - 180.0;
                place(rt, &fresh, *start, heading);
                runs += 1;
                let (mut left, mut low, mut deck, mut wall) = (false, false, false, false);
                let mut below = 0;
                for (phase, turn) in [0.0, 0.0, 90.0, 0.0, -90.0, 0.0].into_iter().enumerate() {
                    if turn != 0.0 {
                        rt.pilots[0].mech.heading_degrees += turn;
                        rt.pilots[0].mech.previous_heading_degrees =
                            rt.pilots[0].mech.heading_degrees;
                    }
                    let input = MechInput {
                        throttle: 1.0,
                        jump: phase % 2 == 0,
                        ..MechInput::default()
                    };
                    for _ in 0..300 {
                        rt.step(&input);
                        let p = rt.pilots[0].mech.position;
                        highest = highest.max(p.y);
                        below = if p.y < 0.0 { below + 1 } else { 0 };
                        low |= below > 10;
                        deck |= p.y > 10_000.0;
                        left |= !footprint.iter().any(|t| over(t, p.x, p.z));
                        wall |= rt.pilots[0].mech.supported && p.y > 137.0 + 300.0 && {
                            // On a wall face, not the floor's ramps: the
                            // floor's own height under it is lower.
                            let floor_here = floor
                                .iter()
                                .filter(|t| normal_y(t) > 0.0 && over(t, p.x, p.z))
                                .map(|t| (t[0].y + t[1].y + t[2].y) / 3.0)
                                .fold(f32::MIN, f32::max);
                            p.y > floor_here + 300.0
                        };
                    }
                }
                on_walls += u32::from(wall);
                if left || low || deck {
                    escaped += 1;
                    if examples.len() < 5 {
                        examples.push(format!(
                            "from ({:.0}, {:.0}) heading {heading}: out {left}, under {low}, deck {deck}, ended ({:.0}, {:.0}, {:.0})",
                            start.x,
                            start.z,
                            rt.pilots[0].mech.position.x,
                            rt.pilots[0].mech.position.y,
                            rt.pilots[0].mech.position.z
                        ));
                    }
                }
            }
        }
        println!(
            "spa3scn1 jumps {rule:?}: {runs} runs from {} floor points, highest {highest:.0}, {on_walls} stood on a wall face over 3 m up, {escaped} escaped",
            starts.len()
        );
        for line in examples {
            println!("  {line}");
        }
        // **spa3's own player chassis has no jets** (movement 5, jump 0), so
        // these "jumps" rise only by riding the walls at full throttle: 67.8 m
        // at both builds' pace, 13.8 m at the ground pace (R17), where the
        // guard asks for 15 m. It holds at both builds' pace, as recorded.
        if rt.pace_gravity.is_none() {
            assert!(highest > 1_500.0, "the jumps jumped");
        }
        if rule == WorldCollision::Recovered {
            assert_eq!(escaped, 0, "none escapes under the rule");
        }
    }
}

/// **spa3scn1's cave holds a Mech walked or jumped into its walls** (the tests'
/// audit, C152): the two checks above, `spa3s_cave_holds_a_mech_walked_into_its_walls`
/// and `spa3s_cave_holds_a_mech_that_jumps_onto_its_walls`, one test over one
/// archive read. Each still assembles its own scene (the walks leave the runtime
/// ticked and its Mech marked, and the jumps start from the Mech as it spawned),
/// so every figure each printed before is unchanged. Each prints its name first, so
/// a failure's captured output names it.
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn spa3s_cave_holds_a_mech_walked_and_jumped_into_its_walls() {
    let bytes = archive();
    println!("spa3 cave: spa3s_cave_holds_a_mech_walked_into_its_walls");
    spa3s_cave_holds_a_mech_walked_into_its_walls(&bytes);
    println!("spa3 cave: spa3s_cave_holds_a_mech_that_jumps_onto_its_walls");
    spa3s_cave_holds_a_mech_that_jumps_onto_its_walls(&bytes);
}

/// **The upward-face rule's other maps, by the owner's condition**: per
/// mission scene with relief off, the steep upward support faces (normal
/// `y` above zero and under 0.7071, the ground contact's 45 degrees: a
/// face an actor is stood on but cannot walk), and of them how many lie
/// within the support's ten-metre band over the surface under them, which a
/// jump or a push can land an actor on. A census, printed and flagged, not
/// a rule: what lies over such a face (a wall top, an enclosure's rim, the
/// map's edge) is each map's own.
#[cfg(feature = "instruments")]
#[test]
#[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
fn the_support_s_steep_upward_faces() {
    let bytes = archive();
    let resources = assembly::bwd_resources(&bytes);
    let (mut scenes, mut steep, mut within) = (0u32, 0usize, 0usize);
    for name in assembly::mission_scenes(&resources) {
        let Some(s) = scene(&bytes, &name) else {
            continue;
        };
        let mut support = s.runtime.support.clone();
        support.set_from_above(true);
        let polygons = support.polygons();
        let (mut n, mut w) = (0usize, 0usize);
        for p in polygons.iter() {
            let [a, b, c] = p;
            let nx = (b.y - a.y) * (c.z - a.z) - (b.z - a.z) * (c.y - a.y);
            let ny = normal_y(p);
            let nz = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
            let length = (nx * nx + ny * ny + nz * nz).sqrt();
            if length <= 0.0 || ny <= 0.0 || ny / length >= std::f32::consts::FRAC_1_SQRT_2 {
                continue;
            }
            n += 1;
            let (x, y, z) = (
                (a.x + b.x + c.x) / 3.0,
                (a.y + b.y + c.y) / 3.0,
                (a.z + b.z + c.z) / 3.0,
            );
            let under = support.height_below(x, z, y - 1.0);
            if y - under <= mercs_sim::support::SUPPORT_BAND {
                w += 1;
            }
        }
        if n > 0 {
            scenes += 1;
            steep += n;
            within += w;
            println!(
                "{name}: {n} steep upward support faces of {}, {w} within the band over the surface under them",
                polygons.len()
            );
        }
    }
    println!(
        "census: {steep} steep upward support faces in {scenes} scenes, {within} within the band over the surface under them"
    );
}
