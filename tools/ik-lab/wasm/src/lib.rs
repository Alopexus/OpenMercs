//! **The Mech IK lab's module**: the game's planted walk
//! ([`mercs_assets::gait::walk`]) and its recovered cycle
//! ([`mercs_assets::chassis_animation::ActorAnimation`]) driven from the
//! page, a frame at a time, with the bench's measurements
//! (`corpus_planted_walk.rs`) taken on every frame.
//!
//! The ABI is plain C over the module's memory, no bindings generator: the
//! page allocates with [`lab_alloc`], passes `(pointer, length)`, and reads
//! each call's results back from two buffers, a UTF-8 JSON text
//! ([`lab_text_ptr`]) and an `f32` array ([`lab_floats_ptr`]).

use std::cell::RefCell;
use std::collections::BTreeMap;

use mercs_assets::camouflage;
use mercs_assets::chassis_animation::{self, ActorAnimation, ChassisAnimation};
use mercs_assets::chassis_model::{self, ChassisModel};
use mercs_assets::face_images::{self, ImageBindings};
use mercs_assets::gait::walk::{self, Gait, GaitFrame, GaitInput, GaitRig, Tuning};
use mercs_assets::gait::{self, LegRig};
use mercs_assets::mission_runtime as assembly;
use mercs_assets::pose::{self, Pose};
use mercs_formats::prj_directory;
use mercs_render::palette_shade;
use mercs_sim::movement;
use serde_json::{Value, json};

pub mod drive;
pub mod ground;
pub mod measure;
pub mod remade;
pub mod tuning;

use ground::Ground;
use measure::Place;

/// The mission's tick rate: the recovered cycle advances on it.
pub const TICKS_PER_SECOND: f32 = gait::seed::TICKS_PER_SECOND;

/// The scene whose image registry the Mechs bind through, as the hangar's
/// (`hangar/mod.rs`'s `REGISTRY_SCENE`).
const REGISTRY_SCENE: &str = "rec1scn1";

/// The team whose paint the archive's faces are coloured in.
const TEAM: u32 = 0;

/// The bench's leg colours (`gait_review.rs`'s `draw_model`), for faces the
/// archive gives no image.
const LEG_COLOURS: [[u8; 3]; 3] = [[150, 170, 215], [220, 175, 140], [175, 175, 175]];

struct Archive {
    bytes: Vec<u8>,
    /// The walking chassis, by lower-case name.
    names: Vec<String>,
    bindings: Option<ImageBindings>,
    /// The hangar registry's camouflage table: a face's word as an actor of
    /// team [`TEAM`] wears it.
    camo: Option<mercs_formats::camo::CamoTable>,
    /// The scene's base palette (its `PALG`'s first slot, as
    /// `palette_flash::slots_for` reads it), widened: a class 0 or 1 face's
    /// colour.
    palette: Option<[[u8; 3]; 256]>,
    /// Each bound image's mean colour, by slot.
    image_colours: BTreeMap<usize, Option<[u8; 3]>>,
}

/// The remade package of the chosen chassis, read and rigged.
struct RemadeRig {
    package: remade::Remade,
    pivoted: ChassisModel,
    rig: GaitRig,
    soles: [Vec<(usize, [f32; 3])>; 2],
}

/// The chosen chassis.
struct Chassis {
    name: String,
    model: ChassisModel,
    animation: ChassisAnimation,
    rig: GaitRig,
    soles: [Vec<(usize, [f32; 3])>; 2],
    leg_of: Vec<u8>,
    remade: Option<RemadeRig>,
    use_remade: bool,
    /// The radius the simulation's sweeps measure the chassis by, its
    /// authored `collision_radius`: where the drive stops it short of an
    /// obstacle.
    radius: f32,
}

#[derive(Default, Clone, Copy)]
struct FootMeasure {
    /// Where the sole's middle came down, world, this stance.
    down_at: Option<[f32; 3]>,
    /// The slide through this stance so far.
    slide: f32,
    /// The most since the measures were reset.
    slide_max: f32,
    buried_max: f32,
    hanging_max: f32,
    /// Where the sole's heel and toe tips came down, world, this stance:
    /// a foot turned on the spot slides its tips, not its middle.
    ends_at: Option<[[f32; 3]; 2]>,
    /// The most either tip has slid this stance, and since the reset.
    corner: f32,
    corner_max: f32,
    /// How far the heel-to-toe line has turned this stance, degrees, and
    /// the most since the reset.
    twist: f32,
    twist_max: f32,
}

struct Session {
    gait: Gait,
    actor: ActorAnimation,
    tick: i32,
    tick_time: f32,
    /// The feet's place under the centre's x and z, and the heading.
    x: f32,
    z: f32,
    heading: f32,
    /// The world velocity under a lagged drive (`lab_step`'s `lag`).
    velocity: [f32; 2],
    tuning: Tuning,
    ground: Ground,
    /// Stand the gait's origin on the model's feet offset, as the client's
    /// `Client::step_mech_gaits` does (`position.y = feet + feet_offset`);
    /// off, the corpus's (`position.y = ground`).
    lift_origin: bool,
    /// The ghost's place across from the planted Mech, model units.
    ghost_offset: f32,
    feet: [FootMeasure; 2],
    frames: u64,
    /// Something to run into ([`lab_obstacle`]).
    obstacle: Option<Obstacle>,
    /// The simulation's drive ([`lab_set_drive`]): `None` drives as the lab
    /// always has, from `lab_step`'s speed and turn.
    sim: Option<drive::SimDrive>,
    /// The controls the simulation's drive reads ([`lab_controls`]).
    controls: drive::Controls,
    /// More than [`AIRBORNE_UNITS`] over the ground at the last frame with
    /// no leap (`Tuning::leap` 0): the walk let go, the Mech drawn on the
    /// recovered cycle.
    let_go: bool,
}

/// **The client's let-go** (`main.rs`'s `AIRBORNE_UNITS`): with no leap
/// (`Tuning::leap` 0), a Mech whose feet are more than this over the ground
/// under it is drawn on the recovered cycle, its planted walk dropped and
/// started afresh on landing.
pub const AIRBORNE_UNITS: f32 = 60.0;

/// The lab's choice of drive and the world the simulation's runs in.
#[derive(Debug, Clone, Copy, PartialEq)]
struct DriveSettings {
    simulated: bool,
    /// The map's gravity multiplier (0.3 to 1.2 across the archive).
    gravity: f32,
    climb_divisor: f32,
    /// A jump rating replacing the chassis's own; 0 keeps the stock one.
    jump: i32,
    /// The slope pull (`RULE` 99, ADR 0174), as the game drives under both
    /// presets since round eleven ([`lab_slope_pull`]); off by default, the
    /// drive the lab's checks were set on.
    pull: bool,
}

impl Default for DriveSettings {
    fn default() -> Self {
        Self {
            simulated: false,
            gravity: 1.0,
            climb_divisor: drive::CLIMB_DIVISOR,
            jump: 0,
            pull: false,
        }
    }
}

/// **What the drive can run into**: a plane across the way, its point and
/// its normal (toward the side the Mech comes from), met as the simulation
/// meets a wall or another Mech.
#[derive(Debug, Clone, Copy)]
struct Obstacle {
    /// A wall (`mercs_sim::collision::classic_world_contact`: the velocity
    /// the incoming direction reflected off it at a quarter of the speed,
    /// against it) or a Mech (the actor sweep: thrown back along the normal,
    /// at [`MECH_BOUNCE`] of the speed).
    wall: bool,
    at: [f32; 2],
    normal: [f32; 2],
}

/// The share of its speed a Mech run into another is thrown back at: 0.8 and
/// 0.97 measured on `bet1scn1` (`what_the_walk_is_fed_through_a_collision`).
const MECH_BOUNCE: f32 = 0.9;

impl Session {
    fn new(animation: &ChassisAnimation, tuning: Tuning, ground: Ground) -> Self {
        Self {
            gait: Gait::new(),
            actor: ActorAnimation::new(animation),
            tick: 0,
            tick_time: 0.0,
            x: 0.0,
            z: 0.0,
            heading: 0.0,
            velocity: [0.0; 2],
            tuning,
            ground,
            lift_origin: true,
            ghost_offset: 0.0,
            feet: [FootMeasure::default(); 2],
            frames: 0,
            obstacle: None,
            sim: None,
            controls: drive::Controls::default(),
            let_go: false,
        }
    }
}

#[derive(Default)]
struct Lab {
    archive: Option<Archive>,
    chassis: Option<Chassis>,
    session: Option<Session>,
    text: Vec<u8>,
    floats: Vec<f32>,
    tuning: Option<Tuning>,
    ground: Option<Ground>,
    drive: DriveSettings,
}

/// Put the session under the simulation's drive where the lab asks for it:
/// a Mech for the chosen chassis standing where the session's stands,
/// facing its way. `None` under the lab's drive, or where the archive names
/// no configuration for the chassis.
fn start_sim(lab: &mut Lab) {
    let (Some(archive), Some(chassis), Some(s)) = (
        lab.archive.as_ref(),
        lab.chassis.as_ref(),
        lab.session.as_mut(),
    ) else {
        return;
    };
    let d = lab.drive;
    s.sim = if d.simulated {
        drive::mech(
            &archive.bytes,
            &chassis.name,
            d.jump,
            d.gravity,
            d.climb_divisor,
        )
        .map(|mut mech| {
            mech.position.x = s.x;
            mech.position.y = s.ground.height(s.x, s.z);
            mech.position.z = s.z;
            mech.heading_degrees = s.heading;
            mech.previous_heading_degrees = s.heading;
            let mut sim = drive::SimDrive::new(mech);
            sim.set_pull(d.pull);
            sim
        })
    } else {
        None
    };
    s.velocity = [0.0; 2];
    s.let_go = false;
}

thread_local! {
    static LAB: RefCell<Lab> = RefCell::new(Lab::default());
}

fn with<R>(f: impl FnOnce(&mut Lab) -> R) -> R {
    LAB.with(|lab| f(&mut lab.borrow_mut()))
}

fn say(lab: &mut Lab, value: &Value) {
    lab.text = value.to_string().into_bytes();
}

/// # Safety
/// `ptr` and `len` name bytes the page wrote with [`lab_alloc`].
unsafe fn bytes<'a>(ptr: *const u8, len: usize) -> &'a [u8] {
    if ptr.is_null() || len == 0 {
        return &[];
    }
    // SAFETY: the caller's allocation, `len` long.
    unsafe { std::slice::from_raw_parts(ptr, len) }
}

unsafe fn text<'a>(ptr: *const u8, len: usize) -> &'a str {
    // SAFETY: as `bytes`.
    std::str::from_utf8(unsafe { bytes(ptr, len) }).unwrap_or("")
}

// ---------------------------------------------------------------- memory

/// Allocate `len` bytes for the page to write into.
#[unsafe(no_mangle)]
pub extern "C" fn lab_alloc(len: usize) -> *mut u8 {
    let mut buffer = Vec::<u8>::with_capacity(len.max(1));
    let ptr = buffer.as_mut_ptr();
    std::mem::forget(buffer);
    ptr
}

/// Free what [`lab_alloc`] gave, unless a call took it.
///
/// # Safety
/// `ptr` came from [`lab_alloc`] with this `len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lab_free(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        // SAFETY: allocated by `lab_alloc` with capacity `len.max(1)`.
        drop(unsafe { Vec::from_raw_parts(ptr, 0, len.max(1)) });
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn lab_text_ptr() -> *const u8 {
    with(|lab| lab.text.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn lab_text_len() -> usize {
    with(|lab| lab.text.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn lab_floats_ptr() -> *const f32 {
    with(|lab| lab.floats.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn lab_floats_len() -> usize {
    with(|lab| lab.floats.len())
}

// ---------------------------------------------------------------- archive

/// Whether `name` is a walking chassis, as the corpus counts one: a cycle,
/// a model with feet, and legs the rig reads.
fn walks(bytes: &[u8], name: &str) -> bool {
    let Some(animation) = chassis_animation::animation(bytes, name) else {
        return false;
    };
    let model = chassis_model::geometry(bytes, name, chassis_model::NEAREST_DETAIL_LEVEL);
    if model.part_names.is_empty() || model.foot_parts().is_empty() {
        return false;
    }
    GaitRig::new(&model, &animation).is_ok()
}

/// **Take the archive** the page wrote into the module's memory (`ptr` from
/// [`lab_alloc`], `len` bytes; the module keeps it). `names`, a JSON list of
/// chassis names, skips the census (the page caches it); empty, every BWD
/// symbol is tried. `colours` non-zero binds the Mechs' images (for the
/// faces' colours). Text: `{chassis: [...]}`.
///
/// # Safety
/// `ptr` came from [`lab_alloc`] with `len`; `names` is the page's.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lab_load_archive(
    ptr: *mut u8,
    len: usize,
    names_ptr: *const u8,
    names_len: usize,
    colours: i32,
) -> i32 {
    // SAFETY: allocated by `lab_alloc` with capacity `len`, all written.
    let bytes = unsafe { Vec::from_raw_parts(ptr, len, len.max(1)) };
    // SAFETY: the page's text.
    let given: Vec<String> =
        serde_json::from_str(unsafe { text(names_ptr, names_len) }).unwrap_or_default();
    with(|lab| {
        let Ok(group) = prj_directory::parse_group(&bytes, "BWD") else {
            say(lab, &json!({"error": "the archive has no BWD group"}));
            return 0;
        };
        let names: Vec<String> = if given.is_empty() {
            let mut names: Vec<String> = group
                .symbols
                .iter()
                .map(|s| s.name.to_ascii_lowercase())
                .filter(|name| walks(&bytes, name))
                .collect();
            names.dedup();
            names
        } else {
            given
        };
        let (bindings, camo, palette) = if colours != 0 {
            let resources = assembly::bwd_resources(&bytes);
            let closure = assembly::closure_of(&resources, REGISTRY_SCENE);
            let registry = face_images::registry_from_closure(&closure);
            (
                Some(face_images::bind(&bytes, &registry)),
                Some(camouflage::table(&closure)),
                scene_palette(&bytes, &closure),
            )
        } else {
            (None, None, None)
        };
        say(
            lab,
            &json!({
                "chassis": names,
                "images": bindings.as_ref().map_or(0, |b| b.images().len()),
            }),
        );
        let count = names.len() as i32;
        lab.archive = Some(Archive {
            bytes,
            names,
            bindings,
            camo,
            palette,
            image_colours: BTreeMap::new(),
        });
        lab.chassis = None;
        lab.session = None;
        count
    })
}

/// Which leg moves each part: 0 left, 1 right, 2 neither
/// (`gait_review.rs`'s `part_legs`).
fn part_legs(model: &ChassisModel, legs: &[LegRig; 2]) -> Vec<u8> {
    let mut out = vec![2_u8; model.part_nodes.len()];
    for (index, leg) in legs.iter().enumerate() {
        let root = leg.hip_mount.as_ref().unwrap_or(&leg.joints[0]);
        for part in model.parts_moved_by_binding(root.node) {
            out[part] = index as u8;
        }
    }
    out
}

fn leg_info(rig: &GaitRig) -> Value {
    Value::Array(
        rig.legs
            .iter()
            .map(|leg| {
                json!({
                    "side": leg.side.letter().to_string(),
                    "joints": leg.joints.iter().map(|j| j.name.clone()).collect::<Vec<_>>(),
                    "chain": leg.chain_length(),
                    "segments": leg.segment_lengths(),
                })
            })
            .collect(),
    )
}

/// **The chassis's stock top speed**, units a second: its standard
/// configuration's movement times 300, the drive's full throttle
/// (`mercs_sim::movement`, `classic_commanded_speed`). The configuration is
/// [`drive::stock`]'s. `None` where nothing names it.
fn stock_speed(archive: &[u8], name: &str) -> Option<f32> {
    drive::stock(archive, name).map(|stock| stock.movement as f32 * 300.0)
}

/// **Choose a chassis**: its model, cycle and rig built, and a new walk
/// started. Text: what the page needs to know of it.
///
/// # Safety
/// `ptr` and `len` name the page's text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lab_select(ptr: *const u8, len: usize) -> i32 {
    // SAFETY: the page's text.
    let name = unsafe { text(ptr, len) }.to_ascii_lowercase();
    with(|lab| {
        let Some(archive) = lab.archive.as_ref() else {
            say(lab, &json!({"error": "no archive"}));
            return 0;
        };
        let Some(animation) = chassis_animation::animation(&archive.bytes, &name) else {
            say(lab, &json!({"error": format!("{name} has no walk cycle")}));
            return 0;
        };
        let model =
            chassis_model::geometry(&archive.bytes, &name, chassis_model::NEAREST_DETAIL_LEVEL);
        let rig = match GaitRig::new(&model, &animation) {
            Ok(rig) => rig,
            Err(why) => {
                say(lab, &json!({"error": format!("{name}: {why:?}")}));
                return 0;
            }
        };
        let soles = measure::soles(&model, &rig.legs);
        let leg_of = part_legs(&model, &rig.legs);
        let tuning = *lab.tuning.get_or_insert_with(Tuning::default);
        let ground = *lab.ground.get_or_insert(Ground::Flat);
        let walk = rig.walk_stride() * rig.hz_floor * 2.0;
        let radius = assembly::chassis_actor_data(&archive.bytes, &name)
            .map_or(0.0, |actor| actor.collision_radius);
        let info = json!({
            "name": name,
            "parts": model.part_names,
            "feet_offset": model.feet_offset(),
            "min_y": model.min_y,
            "max_y": model.max_y,
            "legs": leg_info(&rig),
            "walk_stride": rig.walk_stride(),
            "foot_offset": [rig.foot_offset(0), rig.foot_offset(1)],
            "hz_floor": rig.hz_floor,
            "walk_speed": walk,
            "stock_speed": stock_speed(&archive.bytes, &name),
            "collision_radius": radius,
            "timings": rig.timings().iter().map(|t| json!({
                "stride": t.stride, "duty": t.duty,
                "lift": [t.feet[0].lift, t.feet[1].lift], "hips_bob": t.hips_bob,
                "centre": [t.feet[0].centre, t.feet[1].centre], "right_down": t.right_touch_down(),
            })).collect::<Vec<_>>(),
            "sole_points": [soles[0].len(), soles[1].len()],
        });
        lab.session = Some(Session::new(&animation, tuning, ground));
        lab.chassis = Some(Chassis {
            name,
            model,
            animation,
            rig,
            soles,
            leg_of,
            remade: None,
            use_remade: false,
            radius,
        });
        start_sim(lab);
        say(lab, &info);
        1
    })
}

/// The scene's base palette: the last `PALG` record in its closure, its
/// first slot (`restored_images::SCENERY_PALETTE_SLOT`), from the `PAL`
/// group.
fn scene_palette(bytes: &[u8], closure: &[(String, Vec<u8>)]) -> Option<[[u8; 3]; 256]> {
    use mercs_formats::bwd;
    let mut slots = None;
    for (_, content) in closure {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        if let Ok(records) = bwd::palette_group_records(content, &file)
            && let Some(last) = records.last()
        {
            slots = Some(last.slots);
        }
    }
    let id = u16::try_from(slots?[0]).ok()?;
    let group = prj_directory::parse_group(bytes, "PAL").ok()?;
    let entry = group.resources.iter().find(|e| e.id == id)?;
    let content = prj_directory::resource_content(bytes, entry).ok()?;
    let palette = mercs_formats::palette::parse_pal(content).ok()?;
    Some(palette.widened_table())
}

fn image_colour(archive: &mut Archive, slot: usize) -> Option<[u8; 3]> {
    if let Some(c) = archive.image_colours.get(&slot) {
        return *c;
    }
    let colour = archive.bindings.as_ref().and_then(|b| {
        let image = &b.images().get(slot)?.decoded.image;
        // Over the texels drawn at all, or every texel where the decode
        // keeps no alpha.
        let mean = |opaque: bool| {
            let (mut sum, mut n) = ([0_u64; 3], 0_u64);
            for texel in image.pixels.chunks_exact(4) {
                if opaque && texel[3] == 0 {
                    continue;
                }
                for c in 0..3 {
                    sum[c] += u64::from(texel[c]);
                }
                n += 1;
            }
            (n > 0).then(|| sum.map(|s| (s / n) as u8))
        };
        mean(true).or_else(|| mean(false))
    });
    archive.image_colours.insert(slot, colour);
    colour
}

/// **The chosen chassis's archive geometry**, for the draw: floats
/// `[parts, per part: leg (0 left, 1 right, 2 neither), triangles, per
/// triangle three corners' xyz and an rgb 0..1]`, rest pose, model space.
/// Each face takes its image's mean colour where the hangar's registry binds
/// one, else the bench's colour for its leg.
#[unsafe(no_mangle)]
pub extern "C" fn lab_geometry() -> i32 {
    with(|lab| {
        let (Some(archive), Some(chassis)) = (lab.archive.as_mut(), lab.chassis.as_ref()) else {
            return 0;
        };
        let model = &chassis.model;
        let mut out = vec![model.part_nodes.len() as f32];
        let (mut bound, mut flat) = (0_u32, 0_u32);
        let mut classes = [0_u32; 16];
        for (index, part) in model.part_nodes.iter().enumerate() {
            let leg = chassis.leg_of[index];
            out.push(f32::from(leg));
            let count_at = out.len();
            out.push(0.0);
            let mut count = 0_u32;
            for face in model.faces.get(part.faces.clone()).into_iter().flatten() {
                if face.corner_count < 3 {
                    continue;
                }
                let word = archive.camo.as_ref().map_or(face.surface_word, |table| {
                    camouflage::actor_word(face.surface_word, table, TEAM)
                });
                classes[usize::from(word >> 12)] += 1;
                let palette = archive.palette.as_ref().and_then(|table| {
                    palette_shade::entry_in_full_light(word).map(|e| table[usize::from(e)])
                });
                let colour = palette.or_else(|| {
                    archive
                        .bindings
                        .as_ref()
                        .and_then(|b| b.resolve(word).ok())
                        .and_then(|slot| image_colour(archive, slot))
                });
                if colour.is_some() {
                    bound += 1;
                } else {
                    flat += 1;
                }
                let colour = colour.unwrap_or(LEG_COLOURS[usize::from(leg.min(2))]);
                let c = face.corners;
                for k in 1..face.corner_count - 1 {
                    for v in [c[0], c[k], c[k + 1]] {
                        out.extend_from_slice(&[v.x, v.y, v.z]);
                    }
                    out.extend(colour.iter().map(|&c| f32::from(c) / 255.0));
                    count += 1;
                }
            }
            out[count_at] = count as f32;
        }
        lab.floats = out;
        let info = json!({
            "faces_coloured": bound, "faces_flat": flat, "classes": classes,
            "palette": archive.palette.is_some(),
        });
        say(lab, &info);
        1
    })
}

/// **Read the chosen chassis's remade package** (`remake.json` and
/// `model.glb`, as the page fetched them): its parts placed, its hinges and
/// soles found, and its rig built on the model moved to them, as the client
/// does for a Mech it draws remade. Floats: `[parts, per part: archive
/// index, vertices, indices, positions, normals, uvs, indices]`, in the
/// archive's axes.
///
/// # Safety
/// The pointers name the page's bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lab_remade(
    manifest_ptr: *const u8,
    manifest_len: usize,
    glb_ptr: *const u8,
    glb_len: usize,
) -> i32 {
    // SAFETY: the page's bytes.
    let (manifest, glb) = unsafe { (bytes(manifest_ptr, manifest_len), bytes(glb_ptr, glb_len)) };
    with(|lab| {
        let Some(chassis) = lab.chassis.as_mut() else {
            say(lab, &json!({"error": "no chassis"}));
            return 0;
        };
        let package = match remade::load(&chassis.model, manifest, glb) {
            Ok(p) => p,
            Err(why) => {
                say(lab, &json!({"error": why}));
                return 0;
            }
        };
        let pivoted = gait::pivoted(&chassis.model, &package.pivots);
        // The client's rule (`mech_gait::timed_on_archive`): a chassis with a
        // hinge moved past the fit's cap (40.5; the Panther's knees) has its
        // loops timed on the archive's hinges, every other on its own.
        let moved_past_cap = |key: &i32| {
            package.pivots.get(key).is_some_and(|at| {
                chassis.model.node_origins.get(key).is_some_and(|was| {
                    let d = [at[0] - was[0], at[1] - was[1], at[2] - was[2]];
                    (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() > 40.5
                })
            })
        };
        let past_cap = package.pivots.keys().any(moved_past_cap);
        // The knees follow the seed only where a leg's own hip or knee moved
        // past the cap (`mech_gait::leg_hinge_past_cap`, 2026-11-22): the
        // Atlas's heels moved 117.2 under its knees, and following, its
        // standing knee shook 10 on a 4-frame cycle.
        let knees_past_cap = gait::read_legs(&chassis.model).is_ok_and(|legs| {
            legs.iter()
                .flat_map(|leg| leg.hip_mount.iter().chain(leg.joints.iter().take(2)))
                .filter_map(|joint| chassis.model.part_nodes.get(joint.part).map(|n| n.node_key))
                .any(|key| moved_past_cap(&key))
        });
        let timed_on = if past_cap { &chassis.model } else { &pivoted };
        let rig = match GaitRig::with_hinges(
            timed_on,
            &pivoted,
            &chassis.animation,
            Some(&package.soles),
        ) {
            Ok(mut rig) => {
                // And its knees on the seed's side (`mech_gait::knee_follows_seed`),
                // its first step from standing set to its feet (every remade
                // chassis, `mech_gait::first_step_to_feet`).
                // Only where a knee rests bent across its line from the cycle's
                // side (`GaitRig::knee_rests_across`, 2026-12-02): the Crab's
                // hips moved 49.7, its legs rest near straight, and following,
                // they shook at rest.
                let across = rig.knee_rests_across();
                rig.set_knee_follows_seed(knees_past_cap && across > walk::KNEE_FOLLOWS_ACROSS);
                rig.set_first_step_to_feet(true);
                rig
            }
            Err(why) => {
                say(lab, &json!({"error": format!("the remade rig: {why:?}")}));
                return 0;
            }
        };
        let soles = measure::split_soles(&rig.legs, &package.soles);
        // In the archive's axes, as the mission's device holds them
        // (`remake_mission.rs`'s `model_of`): the package's parts are in the
        // bay's, turned about `y` from the archive's.
        let back = |p: &[f32; 3]| [-p[0], p[1], -p[2]];
        let mut out = vec![package.parts.len() as f32];
        for part in &package.parts {
            out.push(part.index as f32);
            out.push(part.positions.len() as f32);
            out.push(part.indices.len() as f32);
            out.extend(part.positions.iter().flat_map(back));
            out.extend(part.normals.iter().flat_map(back));
            out.extend(part.uvs.iter().flatten());
            out.extend(part.indices.iter().map(|&i| i as f32));
        }
        let info = json!({
            "parts": package.parts.len(),
            "moved": package.moved,
            "soles": package.soles.len(),
            "sole_points": [soles[0].len(), soles[1].len()],
            "legs": leg_info(&rig),
            "walk_stride": rig.walk_stride(),
            "foot_offset": [rig.foot_offset(0), rig.foot_offset(1)],
            // Its own walk, which the page sets on its sliders.
            "gait": package.gait,
        });
        chassis.remade = Some(RemadeRig {
            package,
            pivoted,
            rig,
            soles,
        });
        lab.floats = out;
        say(lab, &info);
        1
    })
}

/// Walk the remade rig (`on` non-zero) or the archive's; the walk starts
/// again either way.
#[unsafe(no_mangle)]
pub extern "C" fn lab_use_remade(on: i32) -> i32 {
    with(|lab| {
        let Some(chassis) = lab.chassis.as_mut() else {
            return 0;
        };
        chassis.use_remade = on != 0 && chassis.remade.is_some();
        let used = i32::from(chassis.use_remade);
        if let Some(session) = lab.session.as_mut() {
            session.gait = Gait::new();
            session.feet = [FootMeasure::default(); 2];
        }
        used
    })
}

// ---------------------------------------------------------------- driving

/// Start the walk again at the origin, facing `+z`.
#[unsafe(no_mangle)]
pub extern "C" fn lab_reset() {
    with(|lab| {
        let (Some(chassis), Some(session)) = (lab.chassis.as_ref(), lab.session.as_mut()) else {
            return;
        };
        let keep = (session.lift_origin, session.ghost_offset, session.controls);
        *session = Session::new(&chassis.animation, session.tuning, session.ground);
        (session.lift_origin, session.ghost_offset, session.controls) = keep;
        start_sim(lab);
    });
}

/// **The drive**: `simulated` non-zero moves the Mech by the simulation's
/// own `MechState` ([`drive`]: its throttle ramp, turn, jets, gravity, the
/// walk-off and the fall), read from [`lab_controls`], on a world of
/// `gravity` times the standard and `climb_divisor` (0: 50,000), the
/// chassis's jump rating replaced by `jump` where above 0; zero, the lab's
/// own drive from `lab_step`'s speed and turn (the default). The Mech is
/// started again where it stands. Text: the Mech's drive (`movement`,
/// `jump`, `jump_acceleration` a tick squared, `gravity`, `top`, units a
/// second), or `{simulated: false}`.
#[unsafe(no_mangle)]
pub extern "C" fn lab_set_drive(
    simulated: i32,
    gravity: f32,
    climb_divisor: f32,
    jump: i32,
) -> i32 {
    with(|lab| {
        lab.drive = DriveSettings {
            simulated: simulated != 0,
            gravity: if gravity > 0.0 { gravity } else { 1.0 },
            climb_divisor: if climb_divisor > 0.0 {
                climb_divisor
            } else {
                drive::CLIMB_DIVISOR
            },
            jump: jump.max(0),
            pull: lab.drive.pull,
        };
        start_sim(lab);
        let info = match lab.session.as_ref().and_then(|s| s.sim.as_ref()) {
            Some(sim) => {
                let m = &sim.mech;
                let capacity = movement::classic_movement_capacity(m.spec.movement, m.gravity);
                json!({
                    "simulated": true,
                    "movement": m.spec.movement,
                    "jump": m.spec.jump,
                    "jump_acceleration": m.jump_acceleration,
                    "gravity": m.gravity.magnitude(),
                    "top": movement::classic_commanded_speed(1.0, capacity) * TICKS_PER_SECOND,
                })
            }
            None => {
                json!({"simulated": false, "error": lab.drive.simulated.then_some("no configuration")})
            }
        };
        say(lab, &info);
        i32::from(lab.session.as_ref().is_some_and(|s| s.sim.is_some()))
    })
}

/// **The slope pull** (`RULE` 99, ADR 0174) under the simulation's drive:
/// `on` non-zero pulls the Mech along a slope past 7.2 degrees as the game
/// does under both presets since round eleven (about 8.7 HUD kph faster
/// down 20 degrees, slower up); zero, the level drive the lab's checks were
/// set on (the default). Kept across [`lab_set_drive`] and restarts; read
/// at the next start of the drive (it starts the Mech again where it
/// stands). Returns the setting.
#[unsafe(no_mangle)]
pub extern "C" fn lab_slope_pull(on: i32) -> i32 {
    with(|lab| {
        lab.drive.pull = on != 0;
        if let Some(sim) = lab.session.as_mut().and_then(|s| s.sim.as_mut()) {
            sim.set_pull(on != 0);
        }
        i32::from(lab.drive.pull)
    })
}

/// **The controls** the simulation's drive reads each tick: `throttle`
/// signed (negative is reverse), `turn` the stick (-1 to 1: +1 turns +90
/// degrees a second), `jets` 0 off, 1 up, 2 forward, 3 back, 4 left,
/// 5 right. Ignored under the lab's drive.
#[unsafe(no_mangle)]
pub extern "C" fn lab_controls(throttle: f32, turn: f32, jets: i32) {
    with(|lab| {
        if let Some(s) = lab.session.as_mut() {
            s.controls = drive::Controls {
                throttle,
                turn,
                jets: drive::Jets::from_code(jets),
            };
        }
    });
}

/// **Something to run into**, `distance` ahead of the Mech across its
/// heading: `kind` 1 a wall, 2 another Mech; 0 takes it away. The drive
/// meets it as the simulation does (`Obstacle`), under the speed ramp
/// (`lab_step`'s `lag`, which carries the velocity a collision leaves).
#[unsafe(no_mangle)]
pub extern "C" fn lab_obstacle(kind: i32, distance: f32) {
    with(|lab| {
        let Some(s) = lab.session.as_mut() else {
            return;
        };
        s.obstacle = (kind == 1 || kind == 2).then(|| {
            let (hs, hc) = s.heading.to_radians().sin_cos();
            Obstacle {
                wall: kind == 1,
                at: [s.x + hs * distance, s.z + hc * distance],
                normal: [-hs, -hc],
            }
        });
    });
}

/// Clear the measures (slide, bury and hang so far), keeping the walk.
#[unsafe(no_mangle)]
pub extern "C" fn lab_measure_reset() {
    with(|lab| {
        if let Some(session) = lab.session.as_mut() {
            session.feet = [FootMeasure::default(); 2];
        }
    });
}

/// `lift_origin`: the gait's origin on the feet offset, as the client
/// (non-zero) or on the ground, as the corpus. `ghost_offset`: the ghost's
/// place across, model units (zero overlays it).
#[unsafe(no_mangle)]
pub extern "C" fn lab_set_options(lift_origin: i32, ghost_offset: f32) {
    with(|lab| {
        if let Some(session) = lab.session.as_mut() {
            session.lift_origin = lift_origin != 0;
            session.ghost_offset = ghost_offset;
        }
    });
}

/// The ground: 0 flat, 1 ramp, 2 steps, 3 hill, 4 bumps.
#[unsafe(no_mangle)]
pub extern "C" fn lab_set_ground(code: i32, amplitude: f32, wavelength: f32) {
    with(|lab| {
        let ground = Ground::from_code(code, amplitude, wavelength);
        lab.ground = Some(ground);
        if let Some(session) = lab.session.as_mut() {
            session.ground = ground;
        }
    });
}

/// The ground's heights on a grid: `nx * nz` floats, row by row in `z`,
/// from `(x0, z0)` at `step`.
#[unsafe(no_mangle)]
pub extern "C" fn lab_ground_grid(x0: f32, z0: f32, step: f32, nx: u32, nz: u32) -> i32 {
    with(|lab| {
        let ground = lab.ground.unwrap_or(Ground::Flat);
        let mut out = Vec::with_capacity((nx * nz) as usize);
        for j in 0..nz {
            for i in 0..nx {
                out.push(ground.height(x0 + i as f32 * step, z0 + j as f32 * step));
            }
        }
        lab.floats = out;
        1
    })
}

/// The ground's height at one point.
#[unsafe(no_mangle)]
pub extern "C" fn lab_ground_height(x: f32, z: f32) -> f32 {
    with(|lab| lab.ground.unwrap_or(Ground::Flat).height(x, z))
}

/// **The walk-run share** the client feeds the gait at `throttle_ramp`
/// (`mech_gait::run_share`, the same arithmetic on the same constants).
#[unsafe(no_mangle)]
pub extern "C" fn lab_run_share(throttle_ramp: f32) -> f32 {
    run_share(throttle_ramp)
}

/// `mercs-client/src/mech_gait.rs`'s `run_share`.
pub fn run_share(throttle_ramp: f32) -> f32 {
    let excess = movement::classic_gait_throttle(throttle_ramp) - movement::GAIT_SPEED_OFFSET;
    let band = movement::GAIT_NORMAL_BAND_LIMIT - movement::GAIT_SLOW_BAND_LIMIT;
    let width = band * 0.2;
    let t = ((excess - (movement::GAIT_NORMAL_BAND_LIMIT - width)) / (2.0 * width)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The tuning's fields: text `[{name, folder, min, max, step, lever, help,
/// default, value}]`.
#[unsafe(no_mangle)]
pub extern "C" fn lab_tuning_fields() -> i32 {
    with(|lab| {
        let base = Tuning::default();
        let now = lab.tuning.unwrap_or_default();
        let fields: Vec<Value> = tuning::fields()
            .iter()
            .map(|f| {
                json!({
                    "name": f.name, "folder": f.folder, "min": f.min, "max": f.max,
                    "step": f.step, "lever": tuning::lever(f.name), "help": f.help,
                    "default": (f.get)(&base), "value": (f.get)(&now),
                })
            })
            .collect();
        say(lab, &Value::Array(fields));
        1
    })
}

/// Set the tuning from a JSON object of field names and values; fields it
/// does not name keep theirs. Text: the tuning now.
///
/// # Safety
/// The page's text.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lab_set_tuning(ptr: *const u8, len: usize) -> i32 {
    // SAFETY: the page's text.
    let given: Value = serde_json::from_str(unsafe { text(ptr, len) }).unwrap_or(Value::Null);
    with(|lab| {
        let mut t = lab.tuning.unwrap_or_default();
        for f in tuning::fields() {
            if let Some(v) = given.get(f.name).and_then(Value::as_f64) {
                (f.set)(&mut t, v as f32);
            }
        }
        lab.tuning = Some(t);
        if let Some(session) = lab.session.as_mut() {
            session.tuning = t;
        }
        let now: serde_json::Map<String, Value> = tuning::fields()
            .iter()
            .map(|f| (f.name.to_owned(), json!((f.get)(&t))))
            .collect();
        say(lab, &Value::Object(now));
        1
    })
}

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
unsafe extern "C" {
    /// The page's clock, milliseconds (`performance.now`).
    fn lab_now() -> f64;
}

/// Milliseconds on the page's clock: what `Gait::step` alone costs.
fn now_ms() -> f64 {
    #[cfg(target_arch = "wasm32")]
    {
        // SAFETY: the page provides it (`lab-api.js`), no arguments.
        unsafe { lab_now() }
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::sync::OnceLock;
        static START: OnceLock<std::time::Instant> = OnceLock::new();
        START
            .get_or_init(std::time::Instant::now)
            .elapsed()
            .as_secs_f64()
            * 1000.0
    }
}

/// A 3x4 row-major world matrix: `T(at) Ry(heading) T(0, lift, 0) A`.
fn world_rows(place: &Place, lift: f32, affine: Option<[[f64; 4]; 3]>, out: &mut Vec<f32>) {
    let a = affine.unwrap_or([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ]);
    let (s, c) = (f64::from(place.sin), f64::from(place.cos));
    let r = [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]];
    let p = place.position.map(f64::from);
    for row in 0..3 {
        for col in 0..4 {
            let mut v: f64 = (0..3).map(|k| r[row][k] * a[k][col]).sum();
            if col == 3 {
                v += r[row][1] * f64::from(lift) + p[row];
            }
            out.push(v as f32);
        }
    }
}

/// The pelvis's place: the middle of the two hips, posed.
fn pelvis(rig: &GaitRig, pose: &Pose) -> [f32; 3] {
    let a = gait::posed(pose, rig.legs[0].joints[0].part, rig.legs[0].joints[0].rest);
    let b = gait::posed(pose, rig.legs[1].joints[0].part, rig.legs[1].joints[0].rest);
    [
        (a[0] + b[0]) * 0.5,
        (a[1] + b[1]) * 0.5,
        (a[2] + b[2]) * 0.5,
    ]
}

/// **One frame**: the Mech moved `speed * dt` along its heading and turned
/// by `turn_rate * dt` degrees, its planted walk stepped by the game's
/// `Gait::step`, and the recovered cycle advanced on the mission's ticks at
/// `throttle_ramp` (signed: negative is reverse) for the ghost. Floats: per
/// archive part, the planted pose's 3x4 world matrix, then per part the
/// ghost's. Text: the frame's readouts and measures.
///
/// `lag`, seconds: zero moves the Mech along its heading at `speed` at
/// once; above it, as the simulation drives, the velocity follows `speed`
/// along the heading with this time constant (its speed ramp's 90.5 ticks,
/// half a second), so a Mech turning hard goes off the way it faces, and
/// the gait is given the speed along and across the heading as the client
/// measures them.
///
/// Under the simulation's drive ([`lab_set_drive`]) `speed`, `turn_rate`,
/// `run_share`, `throttle_ramp` and `lag` are not read: the Mech goes as its
/// `MechState` takes it from [`lab_controls`], with no stop at a ledge (it
/// walks off and falls), and with no leap is let go above [`AIRBORNE_UNITS`].
#[unsafe(no_mangle)]
pub extern "C" fn lab_step(
    dt: f32,
    speed: f32,
    turn_rate: f32,
    run_share: f32,
    throttle_ramp: f32,
    lag: f32,
) -> i32 {
    with(|lab| {
        let (Some(chassis), Some(s)) = (lab.chassis.as_ref(), lab.session.as_mut()) else {
            return 0;
        };
        let rig = match (&chassis.remade, chassis.use_remade) {
            (Some(r), true) => &r.rig,
            _ => &chassis.rig,
        };
        let ground_kind = s.ground;
        let ground = move |x: f32, z: f32| ground_kind.height(x, z);

        // Under the simulation's drive: its `MechState` stepped on the
        // mission's ticks, and the walk fed as the client feeds it (the
        // speed along and across the heading and the turn measured from
        // where the origin went, the command, the run share from its
        // throttle ramp).
        if let Some(sim) = s.sim.as_mut() {
            let was = (s.x, s.z, s.heading);
            sim.advance(dt, s.controls, &ground);
            if let Some(o) = s.obstacle {
                let m = &mut sim.mech;
                let v = [m.motion_x.velocity, m.motion_z.velocity];
                if let Some((at, v)) =
                    meet_obstacle(&o, chassis.radius, [m.position.x, m.position.z], v)
                {
                    (m.position.x, m.position.z) = (at[0], at[1]);
                    (m.motion_x.velocity, m.motion_z.velocity) = (v[0], v[1]);
                }
            }
            let p = sim.position();
            (s.x, s.z, s.heading) = (p[0], p[2], sim.mech.heading_degrees);
            s.velocity = sim.velocity();
            let (hs, hc) = s.heading.to_radians().sin_cos();
            let d = [p[0] - was.0, p[2] - was.1];
            // The simulation's time this frame, its ticks over 181, as the
            // client times the walk (`Client::step_mech_gaits`, the tick
            // over the tick rate): a 60th of a second holds 3 or 4 ticks,
            // and the travel over the frame's own time read a third faster
            // every fourth frame, a shove at a run.
            let dt = sim.ticks as f32 / TICKS_PER_SECOND;
            let per = 1.0 / dt.max(1e-6);
            let turned = (s.heading - was.2 + 540.0).rem_euclid(360.0) - 180.0;
            let ramp = sim.mech.throttle_ramp.current;
            let fed = Fed {
                speed: (d[0] * hs + d[1] * hc) * per,
                drift: (d[0] * hc - d[1] * hs) * per,
                turn_rate: turned * per,
                run_share: crate::run_share(ramp),
                commanded: sim.commanded(),
                throttle_ramp: if sim.mech.reverse_direction {
                    -ramp
                } else {
                    ramp
                },
                feet_y: p[1],
                jets: sim.mech.jets_firing,
                supported: sim.mech.supported,
                climb: sim.climb(),
            };
            return frame_out(lab, dt, fed);
        }

        // The drive: along the heading, then the turn; or, lagged, the
        // velocity eased toward the heading's and the turn. The speed asked
        // for is the throttle's command, which an obstacle does not change.
        let commanded = speed;
        let was = [s.x, s.z];
        let (hs, hc) = s.heading.to_radians().sin_cos();
        let (speed, drift) = if lag > 0.0 {
            let k = 1.0 - (-dt / lag).exp();
            s.velocity[0] += (speed * hs - s.velocity[0]) * k;
            s.velocity[1] += (speed * hc - s.velocity[1]) * k;
            s.x += s.velocity[0] * dt;
            s.z += s.velocity[1] * dt;
            s.heading += turn_rate * dt;
            let (hs, hc) = s.heading.to_radians().sin_cos();
            let [vx, vz] = s.velocity;
            (vx * hs + vz * hc, vx * hc - vz * hs)
        } else {
            s.x += speed * dt * hs;
            s.z += speed * dt * hc;
            s.heading += turn_rate * dt;
            s.velocity = [speed * hs, speed * hc];
            (speed, 0.0)
        };
        // The lab has no fall: where the simulation would drop a Mech whose
        // centre crossed a drop deeper than a leg (`mercs_sim::walk_off`),
        // the body stops at the edge, still going, rather than standing its
        // centre on the ground below with a foot propping it on the top.
        let (speed, drift) =
            if ground(s.x, s.z) < ground(was[0], was[1]) - rig.legs[0].chain_length() {
                s.x = was[0];
                s.z = was[1];
                s.velocity = [0.0, 0.0];
                (0.0, 0.0)
            } else {
                (speed, drift)
            };
        // The obstacle met as the simulation meets it, and the walk told the
        // speed as the client measures it, from where the body went.
        let met = s
            .obstacle
            .and_then(|o| meet_obstacle(&o, chassis.radius, [s.x, s.z], s.velocity));
        let (speed, drift) = match met {
            Some((at, v)) => {
                [s.x, s.z] = at;
                s.velocity = v;
                let (hs, hc) = s.heading.to_radians().sin_cos();
                let moved = [(s.x - was[0]) / dt.max(1e-6), (s.z - was[1]) / dt.max(1e-6)];
                (moved[0] * hs + moved[1] * hc, moved[0] * hc - moved[1] * hs)
            }
            None => (speed, drift),
        };
        let fed = Fed {
            speed,
            drift,
            turn_rate,
            run_share,
            commanded,
            throttle_ramp,
            feet_y: ground(s.x, s.z),
            // The lab's own drive has no jets: always on its ground.
            jets: false,
            supported: true,
            climb: 0.0,
        };
        frame_out(lab, dt, fed)
    })
}

/// **The obstacle met as the simulation meets it**: the Mech at `at`
/// stopped its own radius short of it (the sweep measures two actors by the
/// sum of their radii, the obstacle's in its place; a wall by the actor's
/// own extent), and its velocity (any unit) reflected off a wall at a
/// quarter of the speed or thrown back from a Mech. `None` where it has not
/// reached it.
fn meet_obstacle(
    o: &Obstacle,
    radius: f32,
    at: [f32; 2],
    v: [f32; 2],
) -> Option<([f32; 2], [f32; 2])> {
    let into = (at[0] - o.at[0]) * o.normal[0] + (at[1] - o.at[1]) * o.normal[1] - radius;
    if into >= 0.0 {
        return None;
    }
    let at = [at[0] - into * o.normal[0], at[1] - into * o.normal[1]];
    let [vx, vz] = v;
    let speed = vx.hypot(vz);
    let v = if o.wall && speed > 0.0 {
        let d = [vx / speed, vz / speed];
        let twice = 2.0 * (o.normal[0] * d[0] + o.normal[1] * d[1]);
        let r = [d[0] - twice * o.normal[0], d[1] - twice * o.normal[1]];
        [r[0] * -speed / 4.0, r[1] * -speed / 4.0]
    } else {
        [
            o.normal[0] * speed * MECH_BOUNCE,
            o.normal[1] * speed * MECH_BOUNCE,
        ]
    };
    Some((at, v))
}

/// What a frame's drive feeds the walk and the ghost.
struct Fed {
    /// Along and across the heading, units a second.
    speed: f32,
    drift: f32,
    /// Degrees a second.
    turn_rate: f32,
    run_share: f32,
    /// The throttle's speed, units a second.
    commanded: f32,
    /// The ghost's cycle's throttle (signed: negative in reverse).
    throttle_ramp: f32,
    /// The feet's height: the ground under them, or the simulation's.
    feet_y: f32,
    /// The jets firing, on its ground, and the vertical speed (u/s): the
    /// walk's skate.
    jets: bool,
    supported: bool,
    climb: f32,
}

/// **The rest of a frame**, once the drive has moved the Mech: its planted
/// walk stepped (or, more than [`AIRBORNE_UNITS`] over the ground, let go
/// and drawn on the recovered cycle, as the client draws it), the ghost,
/// the measures, the matrices and the readout.
fn frame_out(lab: &mut Lab, dt: f32, fed: Fed) -> i32 {
    let (Some(chassis), Some(s)) = (lab.chassis.as_ref(), lab.session.as_mut()) else {
        return 0;
    };
    {
        let (rig, model, soles) = match (&chassis.remade, chassis.use_remade) {
            (Some(r), true) => (&r.rig, &r.pivoted, &r.soles),
            _ => (&chassis.rig, &chassis.model, &chassis.soles),
        };
        let ground_kind = s.ground;
        let ground = move |x: f32, z: f32| ground_kind.height(x, z);
        let Fed {
            speed,
            drift,
            turn_rate,
            run_share,
            commanded,
            throttle_ramp,
            feet_y,
            jets,
            supported,
            climb,
        } = fed;
        let below = ground(s.x, s.z);
        let origin_y = if s.lift_origin {
            feet_y + chassis.model.feet_offset()
        } else {
            feet_y
        };
        let position = [s.x, origin_y, s.z];
        let input = GaitInput {
            dt,
            position,
            heading_degrees: s.heading,
            speed,
            drift,
            turn_rate,
            run_share,
            commanded,
            jets,
            supported,
            climb,
            torso: &[],
        };
        // More than the client's 60 over the ground (the simulation's drive
        // alone leaves it) and no leap (`Tuning::leap` 0): the walk let go
        // and the Mech drawn on the recovered cycle at its height, its feet
        // on the cycle's contact lift, as `Client::step_mech_gaits` and the
        // draw do; the walk started afresh on landing. With the leap the
        // walk draws it in the air.
        s.let_go = s.sim.is_some() && s.tuning.leap <= 0.0 && feet_y - below > AIRBORNE_UNITS;
        let started = now_ms();
        let (pose, frame, place) = if s.let_go {
            s.gait = Gait::new();
            let (pose, lift) = recovered_pose(chassis, &s.actor);
            let place = Place::new([s.x, feet_y + lift, s.z], s.heading);
            (pose, GaitFrame::default(), place)
        } else {
            let (pose, frame) =
                s.gait
                    .step(rig, model, &chassis.animation, &input, &ground, &s.tuning);
            (pose, frame, Place::new(position, s.heading))
        };
        let solve_us = (now_ms() - started) * 1000.0;
        s.frames += 1;

        // The bench's measures, per foot.
        let mut feet = Vec::new();
        for leg in 0..2 {
            let (mid, low) = measure::sole_at(&pose, &soles[leg]);
            let world = place.world(mid);
            let ends = measure::sole_ends(&soles[leg])
                .map(|(part, p)| place.world(gait::posed(&pose, part, p)));
            let gap = measure::sole_gap(&pose, &soles[leg], &place, &ground);
            let m = &mut s.feet[leg];
            if frame.down[leg] {
                m.buried_max = m.buried_max.max(-gap);
                m.hanging_max = m.hanging_max.max(gap);
                match m.ends_at {
                    None => {
                        m.ends_at = Some(ends);
                        m.corner = 0.0;
                        m.twist = 0.0;
                    }
                    Some(from) => {
                        let moved =
                            |k: usize| (ends[k][0] - from[k][0]).hypot(ends[k][2] - from[k][2]);
                        m.corner = moved(0).max(moved(1));
                        let yaw = |e: [[f32; 3]; 2]| (e[1][0] - e[0][0]).atan2(e[1][2] - e[0][2]);
                        let turn = (yaw(ends) - yaw(from) + std::f32::consts::PI)
                            .rem_euclid(std::f32::consts::TAU)
                            - std::f32::consts::PI;
                        m.twist = turn.abs().to_degrees();
                        m.corner_max = m.corner_max.max(m.corner);
                        m.twist_max = m.twist_max.max(m.twist);
                    }
                }
                match m.down_at {
                    None => {
                        m.down_at = Some(world);
                        m.slide = 0.0;
                    }
                    Some(from) => {
                        m.slide = (world[0] - from[0]).hypot(world[2] - from[2]);
                        m.slide_max = m.slide_max.max(m.slide);
                    }
                }
            } else {
                m.down_at = None;
                m.ends_at = None;
            }
            feet.push(json!({
                "down": frame.down[leg],
                "plant": frame.plants[leg],
                "clamped": frame.clamped[leg],
                "foothold": frame.footholds[leg],
                "sole": world,
                "low": place.world([mid[0], low, mid[2]])[1],
                "gap": gap,
                "slide": m.slide,
                "slide_max": m.slide_max,
                "buried_max": m.buried_max,
                "hanging_max": m.hanging_max,
                "corner": m.corner,
                "corner_max": m.corner_max,
                "twist": m.twist,
                "twist_max": m.twist_max,
                // The leg's joints as solved, hip first, world.
                "chain": rig.legs[leg].posed_points(&pose).iter().map(|&p| place.world(p)).collect::<Vec<_>>(),
                // The heel-to-toe line's heading, degrees.
                "yaw": (ends[1][0] - ends[0][0]).atan2(ends[1][2] - ends[0][2]).to_degrees(),
                // The sole's heel and toe tips, world: its pitch.
                "ends": ends,
            }));
        }

        // The ghost: the recovered cycle on the mission's ticks.
        s.tick_time += dt;
        let tick_seconds = 1.0 / TICKS_PER_SECOND;
        while s.tick_time >= tick_seconds {
            s.tick_time -= tick_seconds;
            s.tick += 1;
            s.actor.advance(
                &chassis.animation,
                s.tick,
                movement::classic_gait_throttle(throttle_ramp.abs()),
                throttle_ramp < 0.0,
            );
        }
        let (ghost, ghost_lift) = recovered_pose(chassis, &s.actor);
        let across = place.world([s.ghost_offset, 0.0, 0.0]);
        let ghost_place = Place::new(
            [across[0], ground(across[0], across[2]), across[2]],
            s.heading,
        );
        let ghost_soles: Vec<Value> = (0..2)
            .map(|leg| {
                let (mid, _) = measure::sole_at(&ghost, &soles[leg]);
                let mut p = ghost_place;
                p.position[1] += ghost_lift;
                json!({
                    "sole": p.world(mid),
                    "gap": measure::sole_gap(&ghost, &soles[leg], &p, &ground),
                })
            })
            .collect();

        let n = chassis.model.part_nodes.len();
        let mut out = Vec::with_capacity(n * 24);
        for part in 0..n {
            world_rows(&place, 0.0, pose.affine(part), &mut out);
        }
        for part in 0..n {
            world_rows(&ghost_place, ghost_lift, ghost.affine(part), &mut out);
        }
        lab.floats = out;
        let pelvis = place.world(pelvis(rig, &pose));
        let ghost_pelvis = {
            let mut p = ghost_place;
            p.position[1] += ghost_lift;
            p.world(pelvis_of(rig, &ghost))
        };
        let standing = s.gait.standing();
        let readout = json!({
            "frame": s.frames,
            "solve_us": solve_us,
            "phase": s.gait.phase(),
            // The body's pitch and roll as drawn, degrees (a positive pitch
            // tips the nose down).
            "tip": s.gait.tip(),
            "settled": frame.settled,
            // The knees' stand-up and the standing cap (`Gait::standing`).
            "standing": { "pending": standing.0, "rise": standing.1, "release": standing.2, "reach": standing.3 },
            "position": [s.x, feet_y, s.z],
            "heading": s.heading,
            // The speed along the heading and across it (toward the model's +x)
            // the gait was given.
            "along": speed,
            "drift": drift,
            "pelvis": pelvis,
            "pelvis_above": pelvis[1] - below,
            "obstacle": s.obstacle.map(|o| json!({"wall": o.wall, "at": o.at, "normal": o.normal})),
            // The ground under the feet's place.
            "ground": below,
            "feet": feet,
            // The simulation's drive, where it moves the Mech: supported,
            // its vertical speed (u/s), the feet over the ground, the jets
            // asked for and firing, the fuel's share, and the walk's state.
            "drive": s.sim.as_ref().map(|sim| json!({
                "supported": sim.mech.supported,
                "climb": sim.climb(),
                "height": feet_y - below,
                "jets": s.controls.jets.name(),
                "firing": sim.mech.jets_firing,
                "fuel": sim.fuel(),
                "speed": sim.velocity()[0].hypot(sim.velocity()[1]),
                "commanded": commanded,
                "throttle": sim.mech.throttle_ramp.current,
                "ticks": sim.ticks,
                "gait": if s.let_go {
                    "let go"
                } else if frame.airborne {
                    "airborne"
                } else if frame.skating {
                    "skating"
                } else {
                    "walking"
                },
            })),
            "commanded": commanded,
            "ghost": {
                "feet": ghost_soles,
                "pelvis": ghost_pelvis,
                "gait": s.actor.current_gait(),
                "footsteps": s.actor.take_footsteps(),
            },
            "remade": chassis.use_remade,
            "chassis": chassis.name,
        });
        lab.text = readout.to_string().into_bytes();
        1
    }
}

/// **The recovered cycle's pose** where the actor's cycle stands, on the
/// remade hinges where the Mech is drawn remade, and the lift that stands
/// its feet on its origin: the model's feet offset and the cycle's contact
/// lift, as the client draws it.
fn recovered_pose(chassis: &Chassis, actor: &ActorAnimation) -> (Pose, f32) {
    match (&chassis.remade, chassis.use_remade) {
        (Some(r), true) => {
            let channels = actor.channels(&chassis.animation);
            let pose = pose::compose_about(&chassis.model, &channels, |key| {
                r.package.pivots.get(&key).copied()
            });
            let lift = chassis.model.feet_offset()
                + pose::contact_lift(&pose, r.package.soles.iter().copied());
            (pose, lift)
        }
        _ => {
            let pose = actor.pose(&chassis.model, &chassis.animation);
            let lift = chassis.model.feet_offset() + pose::foot_contact_lift(&chassis.model, &pose);
            (pose, lift)
        }
    }
}

fn pelvis_of(rig: &GaitRig, pose: &Pose) -> [f32; 3] {
    pelvis(rig, pose)
}

/// The chosen chassis's name, for a check.
#[unsafe(no_mangle)]
pub extern "C" fn lab_chassis_count() -> i32 {
    with(|lab| lab.archive.as_ref().map_or(0, |a| a.names.len() as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_run_share_is_the_clients() {
        assert_eq!(run_share(0.0), 0.0);
        assert_eq!(run_share(1.0), 1.0);
        let switch = movement::GAIT_NORMAL_BAND_LIMIT / movement::CLASSIC_THROTTLE_FULL_SCALE;
        assert!((run_share(switch) - 0.5).abs() < 0.01);
    }

    #[test]
    fn the_grounds_are_the_benchs() {
        assert_eq!(Ground::Ramp.height(0.0, 2_400.0), 400.0);
        assert_eq!(Ground::Steps.height(0.0, 2_000.0), 400.0);
        assert!((Ground::Hill.height(0.0, 2_000.0) - 700.0).abs() < 1e-3);
    }

    #[test]
    fn a_place_at_heading_zero_adds_the_position() {
        let place = Place::new([10.0, 2.0, -3.0], 0.0);
        assert_eq!(place.world([1.5, 2.5, 3.5]), [11.5, 4.5, 0.5]);
    }
}
