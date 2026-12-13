//! **FREB's bridges collide where they are drawn under both presets' rules**
//! (ADR 0203, `RULE` 102; the owner's net game on Curious Gorge, checklist 21: "FREB
//! seems to have some invisible platforms that block weapon fire and can be
//! stood upon by players along the sides of the bridges between the
//! plateaus").
//!
//! The platforms were the world boxes of 26 turned bridge decks:
//! `FREBARE1` lays each bridge as a run of kind-0 decks (30 x 60 x 1 m
//! slabs, their top 148.91 m up), and both original builds box a kind-0
//! node by its turned vertices' world box, which for a deck turned 20 to 50
//! degrees reaches up to 29.5 m beside it. Since `RULE` 102 (the owner's
//! "Classic too") a match under either preset's rules measures a standing
//! turned box in its own frame; only a Custom ruleset whose turned boxes are
//! `TurnedBoxes::World` keeps both builds' box, the control here
//! (`mercs_app::turned_boxes`, `mercs_session::net_game::turned_boxes`).
//!
//! Archive tests: `MERCS_PRJ` names the archive, the MercNet maps beside it.
//!
//! ```text
//! cargo test --release -p mercs-server --test freb_bridges -- --ignored --nocapture
//! ```

use mercs_app::input::ActionState;
use mercs_campaign::ruleset::{Rules, Ruleset, TurnedBoxes};
use mercs_server::world_view::WorldView;
use mercs_session::assembly::Assembled;
use mercs_sim::movement::Vector3;

fn archive() -> (String, Vec<u8>) {
    let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ names the archive");
    let bytes = std::fs::read(&path).expect("the archive");
    (path, bytes)
}

/// The match on MercNet map `id` for four pilots under `ruleset`, as
/// `mercs-server --map <id> --rules <...>` assembles it.
fn assemble(path: &str, bytes: &[u8], id: &str, ruleset: Ruleset) -> Assembled {
    let (map, _) = mercs_server::find_map(std::path::Path::new(path), id).expect("the map");
    let settings = mercs_server::match_settings(bytes, &map.scene(), "cat00std", ruleset)
        .expect("the configuration");
    let seats =
        mercs_server::map_seats(bytes, &map, 4, &["cat00std".to_owned()]).expect("the seats");
    mercs_session::net_game::assemble_match(bytes, &settings, &map, &seats, &[])
        .expect("the match assembles")
}

/// Both builds' world box round a turned box: Classic's rules but for
/// `RULE` 102's column, a Custom ruleset (the platforms' control).
fn world_boxes() -> Ruleset {
    Ruleset {
        rules: Rules {
            turned_boxes: TurnedBoxes::World,
            ..Rules::CLASSIC
        },
        ..Ruleset::CLASSIC
    }
}

/// The deck top, in world units: 148.91 m.
const DECK_TOP: f32 = 14_891.0;

/// **One turned deck**: its centre, its own across-axis (the 30 m one,
/// in the ground plane) and its along-axis (the 60 m one), from its
/// placement's frame, and its world box.
struct Deck {
    index: usize,
    key: i16,
    centre: Vector3,
    across: [f32; 2],
    along: [f32; 2],
    min: Vector3,
    max: Vector3,
}

/// FREB's turned decks, as the match's world places them.
fn turned_decks(built: &Assembled) -> Vec<Deck> {
    let world = &built.world;
    let mut decks = Vec::new();
    for (index, (resource, key)) in world.scenery_keys.iter().enumerate() {
        if resource != "FREBARE1" {
            continue;
        }
        let target = &built.session.runtime.scenery[index];
        // The decks are the thin slabs at the deck's top.
        if (target.max.y - DECK_TOP).abs() > 1.0 || target.max.y - target.min.y > 101.0 {
            continue;
        }
        let frame = world.placement_frames[&(resource.clone(), *key)].rows;
        let column = |c: usize| {
            let (x, z) = (frame[0][c] as f32, frame[2][c] as f32);
            let n = (x * x + z * z).sqrt();
            [x / n, z / n]
        };
        let (across, along) = (column(0), column(2));
        if across[0].abs() > 0.999 || across[1].abs() > 0.999 {
            continue;
        }
        decks.push(Deck {
            index,
            key: *key,
            centre: target.sphere_centre,
            across,
            along,
            min: target.min,
            max: target.max,
        });
    }
    decks
}

/// A point `metres` across `deck` from its middle and `along` metres
/// along it, at height `y`.
fn at(deck: &Deck, metres: f32, along: f32, y: f32) -> Vector3 {
    Vector3 {
        x: deck.centre.x + (deck.across[0] * metres + deck.along[0] * along) * 100.0,
        y,
        z: deck.centre.z + (deck.across[1] * metres + deck.along[1] * along) * 100.0,
    }
}

/// Whether the deck's own collider stops a shot from `from` to `to`.
fn stopped(built: &Assembled, deck: &Deck, from: Vector3, to: Vector3) -> bool {
    let runtime = &built.session.runtime;
    mercs_sim::projectiles::segment_hit(
        from,
        to,
        &runtime.scenery[deck.index],
        &runtime.scenery_polygons,
    )
    .is_some()
}

/// **Beside a turned deck, nothing under either preset's rules; the world
/// box only where a Custom ruleset keeps it.** For each of FREB's 26 turned
/// decks, 20 m across from its middle (5 m off its 15 m half width, inside
/// its world box), on the side over the gorge: under the world box (the
/// control, [`world_boxes`]) a Mech standing there at the deck's height is
/// held up at the deck's top, and a shot along the deck there is stopped by
/// it, as both original builds do; under Classic's and Enhanced's rules
/// neither (`RULE` 102). On the deck itself every ruleset holds a Mech up
/// and stops a shot dropped through it (the control that the deck still
/// collides).
#[test]
#[ignore = "needs an original MW2.PRJ and its MercNet maps; set MERCS_PRJ"]
fn freb_holds_nothing_up_and_stops_no_shot_beside_its_turned_bridges() {
    let (path, bytes) = archive();
    let classic = assemble(&path, &bytes, "FREB", Ruleset::CLASSIC);
    let enhanced = assemble(&path, &bytes, "FREB", Ruleset::ENHANCED);
    let world = assemble(&path, &bytes, "FREB", world_boxes());
    assert!(
        world.world.turned_boxes.is_empty(),
        "the control keeps the world boxes"
    );
    assert_eq!(
        classic.world.turned_boxes.len(),
        26,
        "Classic's turned decks"
    );
    assert_eq!(enhanced.world.turned_boxes.len(), 26, "the turned decks");
    let decks = turned_decks(&world);
    assert_eq!(decks.len(), 26, "FREB's turned decks");
    for built in [&classic, &enhanced] {
        assert_eq!(
            built.world.scenery_keys, world.world.scenery_keys,
            "the same pieces in the same order"
        );
    }
    let stand = DECK_TOP + 100.0;
    let mid = DECK_TOP - 50.0;
    let mut tested = 0;
    for deck in &decks {
        // The side over the gorge: where Enhanced's world holds nothing up
        // at the deck's height (a plateau's top is 12 cm over the deck's).
        let gorge = [20.0f32, -20.0].into_iter().find(|&metres| {
            let p = at(deck, metres, 0.0, stand);
            enhanced.session.runtime.support.height_at(p.x, p.z, p.y) < 10_000.0
        });
        let Some(metres) = gorge else {
            println!("deck {}: both sides over a plateau, not tested", deck.key);
            continue;
        };
        tested += 1;
        let beside = at(deck, metres, 0.0, stand);
        assert!(
            beside.x > deck.min.x
                && beside.x < deck.max.x
                && beside.z > deck.min.z
                && beside.z < deck.max.z,
            "deck {}: 20 m across is inside its world box",
            deck.key
        );
        let on = at(deck, 0.0, 0.0, stand);
        let (side_from, side_to) = (at(deck, metres, -25.0, mid), at(deck, metres, 25.0, mid));
        let (drop_from, drop_to) = (
            at(deck, 0.0, 0.0, DECK_TOP + 500.0),
            at(deck, 0.0, 0.0, DECK_TOP - 600.0),
        );
        for (label, built, beside_too) in [
            ("World", &world, true),
            ("Classic", &classic, false),
            ("Enhanced", &enhanced, false),
        ] {
            let support = &built.session.runtime.support;
            let beside_height = support.height_at(beside.x, beside.z, beside.y);
            let on_height = support.height_at(on.x, on.z, on.y);
            println!(
                "{label} deck {}: 20 m across held at {:.2} m, on the deck {:.2} m",
                deck.key,
                beside_height / 100.0,
                on_height / 100.0
            );
            assert_eq!(
                (beside_height - DECK_TOP).abs() < 1.0,
                beside_too,
                "{label} deck {}: held up 20 m across at {beside_height}",
                deck.key
            );
            assert!(
                (on_height - DECK_TOP).abs() < 1.0,
                "{label} deck {}: on the deck at {on_height}",
                deck.key
            );
            assert_eq!(
                stopped(built, deck, side_from, side_to),
                beside_too,
                "{label} deck {}: a shot 20 m across",
                deck.key
            );
            assert!(
                stopped(built, deck, drop_from, drop_to),
                "{label} deck {}: a shot dropped through the deck",
                deck.key
            );
        }
    }
    println!(
        "{tested} of {} turned decks tested over the gorge",
        decks.len()
    );
    assert!(tested >= 20, "{tested} decks over the gorge");
}

/// Pilot `p` put at `at`, standing, as `lag_hits` places one.
fn place(built: &mut Assembled, p: usize, at: Vector3) {
    let runtime = &mut built.session.runtime;
    {
        let m = &mut runtime.pilots[p].mech;
        m.position = at;
        m.integrated_position = at;
        runtime.pilots[p].previous_position = at;
    }
    let index = runtime.pilots[p].actor_index.expect("a placed pilot");
    if let Some(placement) = runtime.actors.get_mut(index) {
        placement.x = at.x;
        placement.y = at.y;
        placement.z = at.z;
    }
    if let Some(handle) = runtime.actor_handles[index] {
        runtime.world.set_position(handle, at);
    }
}

/// **Where he stood: a Mech beside a turned bridge falls into the gorge
/// under either preset's rules, and stands on air only on the world box.**
/// Pilot 0, powered up, is stood 20 m across from the middle of a turned
/// deck, over the gorge, at the deck's top, and the match stepped two
/// seconds with no input: under Classic's and Enhanced's rules he has
/// fallen (`RULE` 102); under the world box ([`world_boxes`], both builds')
/// he is still there, held by the deck's world box. Stood on the deck's
/// middle he stays under every ruleset (the control).
#[test]
#[ignore = "needs an original MW2.PRJ and its MercNet maps; set MERCS_PRJ"]
fn a_mech_beside_a_turned_bridge_falls_under_both_presets_and_stands_on_air_on_the_world_box() {
    let (path, bytes) = archive();
    for (label, ruleset, stays_beside) in [
        ("World", world_boxes(), true),
        ("Classic", Ruleset::CLASSIC, false),
        ("Enhanced", Ruleset::ENHANCED, false),
    ] {
        for (where_, across_metres) in [("beside", 20.0f32), ("on", 0.0)] {
            let mut built = assemble(&path, &bytes, "FREB", ruleset);
            let pilots = built.session.runtime.pilots.len();
            let mut world = WorldView::default();
            let idle = vec![ActionState::default(); pilots];
            let running = mercs_sim::movement::power::RUNNING;
            for _ in 0..2_000 {
                if built.session.runtime.pilots[0].mech.power.state == running {
                    break;
                }
                let _ = world.step(&mut built.session, &idle);
            }
            let decks = turned_decks(&built);
            // Deck 23, the north bridge's first, whose east side is over the
            // gorge (the plot's FREBARE1:23).
            let deck = decks.iter().find(|d| d.key == 23).expect("deck 23");
            let side = if across_metres == 0.0 {
                0.0
            } else {
                [across_metres, -across_metres]
                    .into_iter()
                    .find(|&m| {
                        // Not over a plateau, whose top is 12 cm over the
                        // deck's under either ruleset.
                        let p = at(deck, m, 0.0, DECK_TOP + 100.0);
                        built.session.runtime.support.height_at(p.x, p.z, p.y) < DECK_TOP + 1.0
                    })
                    .expect("a side over the gorge")
            };
            place(&mut built, 0, at(deck, side, 0.0, DECK_TOP));
            for _ in 0..364 {
                let _ = world.step(&mut built.session, &idle);
            }
            let y = built.session.runtime.pilots[0].mech.position.y;
            println!("{label}, {where_} deck 23: after 2 s at {:.2} m", y / 100.0);
            let stayed = (y - DECK_TOP).abs() < 100.0;
            let expected = stays_beside || across_metres == 0.0;
            assert_eq!(stayed, expected, "{label}, {where_}: at {y}");
        }
    }
}

/// A turned box collider: its resource, its key and its overhang in metres.
type Turned = (String, i16, f64);

/// The turned box colliders of `world`: each piece of kind 0 or 1 whose
/// placement is turned off the world's axes, with how far its world box's
/// farthest footprint corner lies outside its own frame's box, in metres
/// (measured from its drawn faces along its frame's axes).
fn turned_boxes(world: &mercs_app::world::MissionWorld) -> Vec<Turned> {
    let mut out = Vec::new();
    for (index, target) in world.scenery.iter().enumerate() {
        if target.polygons.is_some() {
            continue;
        }
        let Some(pair) = world.scenery_keys.get(index) else {
            continue;
        };
        let (Some(frame), Some(range)) = (
            world.placement_frames.get(pair),
            world.placement_faces.get(pair),
        ) else {
            continue;
        };
        let r = frame.rows;
        let axes: [[f64; 3]; 3] = std::array::from_fn(|c| {
            let v = [r[0][c], r[1][c], r[2][c]];
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
            [v[0] / n, v[1] / n, v[2] / n]
        });
        if axes[0][2].abs() <= 1e-3 || axes[0][0].abs() <= 1e-3 {
            continue;
        }
        let mut low = [f64::MAX; 3];
        let mut high = [f64::MIN; 3];
        let (mut x0, mut x1, mut z0, mut z1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for face in &world.faces[range.clone()] {
            for corner in &face.positions[..face.corners] {
                let p = [
                    f64::from(corner.x),
                    f64::from(corner.y),
                    f64::from(corner.z),
                ];
                for (axis, a) in axes.iter().enumerate() {
                    let d = p[0] * a[0] + p[1] * a[1] + p[2] * a[2];
                    low[axis] = low[axis].min(d);
                    high[axis] = high[axis].max(d);
                }
                x0 = x0.min(p[0]);
                x1 = x1.max(p[0]);
                z0 = z0.min(p[2]);
                z1 = z1.max(p[2]);
            }
        }
        if low[0] > high[0] {
            continue;
        }
        let mut overhang = 0.0f64;
        for (x, z) in [(x0, z0), (x0, z1), (x1, z0), (x1, z1)] {
            let u = x * axes[0][0] + z * axes[0][2];
            let w = x * axes[2][0] + z * axes[2][2];
            let du = (low[0] - u).max(u - high[0]).max(0.0);
            let dw = (low[2] - w).max(w - high[2]).max(0.0);
            overhang = overhang.max((du * du + dw * dw).sqrt() / 100.0);
        }
        out.push((pair.0.clone(), pair.1, overhang));
    }
    out
}

/// **Where a box collider is turned** (a census of both archives' worlds):
/// every campaign scene's and every MercNet map's box colliders whose
/// placement is turned about `y`, with the world box's overhang beside its
/// own. 76 in 16 of the 121 worlds, 72 overhanging by over a metre; FREB
/// is the only MercNet map with any (26, up to 29.5 m), and the campaign's
/// 50 in 15 scenes (up to 26.2 m, `lut4scn1`): since `RULE` 102 the 26
/// standing among them are measured in their own frame in both presets
/// ([`mercs_app::turned_boxes::TurnedBoxes::OwnFrame`]), and the 24 a path
/// task moves keep both builds' world box (`mercs-session`'s
/// `the_campaigns_turned_boxes`). This census reads every world with the
/// world box, the archive's own.
#[test]
#[ignore = "needs an original MW2.PRJ and its MercNet maps; set MERCS_PRJ"]
fn turned_box_colliders_census() {
    let (path, bytes) = archive();
    let resources = mercs_assets::mission_runtime::bwd_resources(&bytes);
    let mut worlds: Vec<(String, bool, Vec<Turned>)> = Vec::new();
    for scene in mercs_assets::mission_runtime::mission_scenes(&resources) {
        let closure = mercs_assets::mission_runtime::closure_of(&resources, &scene);
        let world = mercs_app::world::assemble(&bytes, &closure);
        worlds.push((scene, false, turned_boxes(&world)));
    }
    for map_path in mercs_assets::mwm::maps_beside_archive(std::path::Path::new(&path)) {
        let map = mercs_assets::mwm::MercNetMap::read(&map_path).expect("the map");
        let mut layered = resources.clone();
        map.layer_under(&mut layered);
        let closure = mercs_assets::mission_runtime::closure_of(&layered, &map.scene());
        let world = mercs_app::world::assemble(&bytes, &closure);
        worlds.push((map.scene(), true, turned_boxes(&world)));
    }
    let mut mercnet = Vec::new();
    let (mut scenes, mut pieces, mut over_metre) = (0, 0, 0);
    for (scene, is_map, turned) in &worlds {
        if turned.is_empty() {
            continue;
        }
        scenes += 1;
        pieces += turned.len();
        over_metre += turned.iter().filter(|t| t.2 > 1.0).count();
        let worst = turned.iter().map(|t| t.2).fold(0.0f64, f64::max);
        println!(
            "{scene}: {} turned box colliders, worst {worst:.1} m",
            turned.len()
        );
        if *is_map {
            mercnet.push((scene.clone(), turned.len(), (worst * 10.0).round() / 10.0));
        }
    }
    println!(
        "census: {pieces} turned box colliders in {scenes} of {} worlds, {over_metre} overhanging over 1 m",
        worlds.len()
    );
    assert_eq!(
        (pieces, scenes, worlds.len(), over_metre),
        (76, 16, 121, 72)
    );
    assert_eq!(mercnet, vec![("frebscn1".to_owned(), 26, 29.5)]);
}
