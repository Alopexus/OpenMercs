//! What a decoded chassis model tells the simulation.
//!
//! Two quantities cross this seam: the volume a shot is tested against, and the
//! point a shot leaves from. Both are measured from the same model and both are
//! wanted by the client, the soak and the archive-backed fight tests.
//!
//! **They live here because there were already three copies of the first one.**
//! `mercs-sim` may not decode an archive and `mercs-assets` may not know what the
//! projectile pool wants, so a conversion between them has exactly one legal home
//! and this is it — the same reasoning that moved the HUD's damage mapping into
//! [`crate::hud`], and for the same reason: **two conversions of one quantity
//! drift, and the drift is invisible from either side.** The pair had already
//! started to: the client filled a hit volume for the player from a separately
//! reported chassis name, and neither test did.

use mercs_maths::Maths;
use std::collections::HashMap;

use mercs_assets::chassis_model::{self, ChassisModel};
use mercs_assets::mission_runtime::AssemblyReport;
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{ActorVolume, FireOrigins};

/// A decoded model's hit volume, in the shape the pool wants.
///
/// `None` for a chassis whose geometry did not resolve, which falls back to the
/// caller-supplied cube rather than to a box of no size — a zero volume would
/// make that actor unhittable, which is a worse failure than an over-generous one.
#[must_use]
pub fn actor_volume(model: &ChassisModel) -> Option<ActorVolume> {
    if model.is_empty() || model.bounds.is_empty() {
        return None;
    }
    let centre = model.bounds.centre();
    let half = model.bounds.half_extents();
    Some(ActorVolume {
        centre: vector(centre),
        half_extents: vector(half),
        sphere_centre: vector(model.sphere_centre),
        sphere_radius: model.sphere_radius,
    })
}

/// A decoded model's authored fire origins, in the shape the runtime wants.
///
/// `None` for a chassis that authors none at all, which is one Mech-shaped
/// resource of the sixty-four — `BODYSUIT`, an unarmed figure — and every building
/// and piece of scenery. Those fall back to the caller's stand-in height.
///
/// A chassis that authors *some* is carried, holes and all: the runtime falls back
/// per weapon, so a mount in an unauthored location does not cost the ones beside
/// it their real muzzles.
#[must_use]
pub fn fire_origins(model: &ChassisModel) -> Option<FireOrigins> {
    // **The aim node counts as authored geometry too.** A chassis with an
    // `EYEO` and no fire origin at all would otherwise lose the node the
    // convergence ray is cast from, and fall back to firing from a stand-in
    // height along a ray cast from the same stand-in height.
    if model.fire_origins.iter().all(Option::is_none) && model.eye_origin.is_none() {
        return None;
    }
    Some(FireOrigins {
        locations: model.fire_origins.map(|origin| origin.map(vector)),
        // The skeleton: the torso pivot and which origins hang off it, so a
        // muzzle composes the torso's pan and tilt about the pivot.
        torso_pivot: model.torso_pivot().map(vector),
        torso_hung: std::array::from_fn(|location| model.fire_origin_hangs_off_torso(location)),
        // **And the aim node**, which is the same `EYEO` the cockpit camera
        // sits at: the direction helper reads every shot's facing off it, so
        // an aim ray cast from it is cast from where the crosshair looks. See
        // [`CockpitEye`] and `mercs_sim::convergence`.
        aim_origin: model.eye_origin.map(vector),
        aim_hung: model.eye_hangs_off_torso(),
        tilt_pivot: None,
        tilt_hung: [false; mercs_sim::mech::SECTION_COUNT],
        aim_tilt_hung: false,
        // **The second aim node**, which the aim elevates: a Mech's arms.
        elevation_origin: model.elevation_origin().map(vector),
        elevation_hung: model.elevation_hangs_off_torso(),
        // Which muzzles the elevation turns: those under the second `THNG`
        // node, the same node an emplacement's tilt turns.
        elevation_sections: std::array::from_fn(|location| {
            model.fire_origin_hangs_off_tilt(location)
        }),
    })
}

/// Where the shots of an actor **that is not a Mech** leave it: [`fire_origins`]
/// with the mount node standing in for the torso, so a muzzle on an
/// emplacement's gun or a tank's turret turns with the pan and tilt about the
/// mount. See
/// [`ChassisModel::mount_nodes`](mercs_assets::chassis_model::ChassisModel::mount_nodes).
#[must_use]
pub fn mount_fire_origins(model: &ChassisModel) -> Option<FireOrigins> {
    let mut origins = fire_origins(model)?;
    origins.torso_pivot = model.mount_pivot().map(vector);
    origins.torso_hung =
        std::array::from_fn(|location| model.fire_origin_hangs_off_mount(location));
    origins.aim_hung = model.eye_hangs_off_mount();
    origins.elevation_hung = model.elevation_hangs_off_mount();
    Some(origins)
}

/// Where an **emplacement's** shots leave it: [`mount_fire_origins`] with the
/// tilt taken about the tilt node, for the origins that hang off it, as the
/// class 3 physical update turns the two nodes. See
/// [`ChassisModel::tilt_pivot`](mercs_assets::chassis_model::ChassisModel::tilt_pivot).
#[must_use]
pub fn emplacement_fire_origins(model: &ChassisModel) -> Option<FireOrigins> {
    let mut origins = mount_fire_origins(model)?;
    origins.tilt_pivot = model.tilt_pivot().map(vector);
    origins.tilt_hung = std::array::from_fn(|location| model.fire_origin_hangs_off_tilt(location));
    origins.aim_tilt_hung = model.eye_hangs_off_tilt();
    // The tilt node is the second registration, and the tilt turns it.
    origins.elevation_origin = None;
    origins.elevation_sections = [false; mercs_sim::mech::SECTION_COUNT];
    Some(origins)
}

fn vector(values: [f32; 3]) -> Vector3 {
    Vector3 {
        x: values[0],
        y: values[1],
        z: values[2],
    }
}

/// Where a chassis's pilot sits: the authored aim node, and the pivot it
/// turns about.
///
/// **Recovered, and it is the same node the guns aim by.** The `EYEO` marker
/// names one node per chassis; the loader stores it on the actor's object at
/// `+0x44`, the projectile direction helper reads every shot's facing off
/// it, and the view fill (`0x100235E1`) positions the cockpit camera at its
/// world matrix's origin. So the eye and the fire's centre line share one
/// node, and a reticle drawn where the eye's aim points is where the fire
/// goes — less each muzzle's own offset from that node, which is the
/// original's parallax too. On a Timber Wolf the node sits at `(8, 821,
/// 206)` in the chassis's frame, 123 units below the head's fire origin and
/// 171 above the torso pivot; the client's earlier nine-tenths of the model's
/// height put the eye 219 units higher, and every arm-mounted shot read as
/// passing well under the crosshair at fighting range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CockpitEye {
    /// The aim node, in the chassis's frame, relative to the feet.
    pub origin: Vector3,
    /// The torso node the eye turns about, where the node hangs off the
    /// torso and the model measured one; `None` turns the eye about the
    /// feet by the pan alone, with no tilt, as a muzzle with no pivot does.
    pub pivot: Option<Vector3>,
}

impl CockpitEye {
    /// The eye in the chassis's frame with the torso panned and tilted: the
    /// same composition a torso-hung muzzle takes
    /// ([`mercs_sim::projectiles::torso_hung_point`]). The leg heading and
    /// the body's pitch are applied after, by the camera.
    #[must_use]
    pub fn offset(&self, pan_degrees: f32, pitch_degrees: f32) -> Vector3 {
        self.carry(self.origin, pan_degrees, pitch_degrees)
    }

    /// The same composition applied to **any** point of the chassis.
    ///
    /// **For what is rigid to the eye**, which is the three-dimensional
    /// cockpit: the eye node hangs off the torso node, and the cockpit shell
    /// *is* that node, so the two are one body and a client that carries them
    /// by different arithmetic has the cockpit swinging about the view. Frame
    /// pass 7 cannot show that fault because the original reads the camera off
    /// the same node's world matrix; this client composes the eye from the
    /// authored origin, so what draws the cockpit has to compose it the same
    /// way. See `mercs-client`'s `Client::cockpit_faces`.
    #[must_use]
    pub fn carry(&self, point: Vector3, pan_degrees: f32, pitch_degrees: f32) -> Vector3 {
        match self.pivot {
            Some(pivot) => {
                mercs_sim::projectiles::torso_hung_point(point, pivot, pan_degrees, pitch_degrees)
            }
            None => {
                let (sin, cos) = pan_degrees.to_radians().sine_cosine();
                Vector3 {
                    x: point.x * cos + point.z * sin,
                    y: point.y,
                    z: -point.x * sin + point.z * cos,
                }
            }
        }
    }
}

/// A decoded model's authored cockpit eye, in the shape the camera wants.
///
/// `None` for a chassis that authors no `EYEO` — scenery, and a model that did
/// not resolve — which the client falls back from to a fraction of the model's
/// height, labelled as the stand-in it is.
#[must_use]
pub fn cockpit_eye(model: &ChassisModel) -> Option<CockpitEye> {
    let origin = vector(model.eye_origin?);
    let pivot = model
        .torso_pivot()
        .filter(|_| model.eye_hangs_off_torso())
        .map(vector);
    Some(CockpitEye { origin, pivot })
}

/// **Where the flight's rule places a chassis's root** (`RULE` 106, ADR
/// 0213): the runtime's [`mercs_sim::chassis_roots::ChassisRoots`] as the
/// loader takes it. Every load of a chassis for a mission asks this, so a
/// model, its wreck and its cockpit agree.
#[must_use]
pub fn root_place(runtime: &MissionRuntime) -> chassis_model::RootPlace {
    match runtime.chassis_roots {
        mercs_sim::chassis_roots::ChassisRoots::Authored => chassis_model::RootPlace::Authored,
        mercs_sim::chassis_roots::ChassisRoots::OnOrigin => chassis_model::RootPlace::OnOrigin,
    }
}

/// Give every placed actor the hit volume and the fire origins of its own chassis.
///
/// **Both, together, from one decode.** They are two readings of the same model
/// and a caller that took one and not the other would get a Mech that is hit
/// where it stands and fires from somewhere else. The client, the soak and the
/// fight tests all want exactly this, and had three copies of half of it.
///
/// Without the volumes the pool falls back to a thirty-metre cube around each
/// actor's feet; without the origins every shot in the world leaves the centre
/// line at one shared height. Both fallbacks are `StandIns` fields and both are
/// visibly not what a player sees.
///
/// Models are decoded once per distinct chassis and **returned**, because a
/// caller that draws them wants the same ones: decoding a lance's `POLY` groups
/// twice at startup is the same answer at twice the cost.
pub fn measure_actors(
    archive: &[u8],
    runtime: &mut MissionRuntime,
    report: &AssemblyReport,
) -> HashMap<String, ChassisModel> {
    // Decoded once per distinct chassis, before anything is measured. A lance
    // usually flies one Mech, and re-walking the `POLY` group per member is the
    // same answer at four times the cost.
    let mut models: HashMap<String, ChassisModel> = HashMap::new();
    for name in report
        .actor_chassis
        .iter()
        .chain(std::iter::once(&report.player_chassis))
    {
        if name.is_empty() || models.contains_key(name) {
            continue;
        }
        models.insert(
            name.clone(),
            chassis_model::geometry_placed(
                archive,
                name,
                chassis_model::NEAREST_DETAIL_LEVEL,
                root_place(runtime),
            ),
        );
    }

    // **Where each vehicle's model frame rests**, off its own root. A Mech's
    // position is its feet and keeps a rest height of zero; see
    // `ChassisSpec::rest_height`.
    // **And where its model starts over that frame**, its lowest vertex
    // (`ChassisSpec::model_floor`): the two together say whether the craft
    // is drawn off the ground, which is what `MechState::flies` asks (V9).
    // **And where its wreck starts** (`ChassisSpec::wreck_floor`), the same
    // at the level a wreck is drawn at, or the first where the chassis has
    // no second: what a flyer's falling wreck comes to rest by (V10).
    let mut wrecks: HashMap<String, Option<f32>> = HashMap::new();
    let place = root_place(runtime);
    for actor in &mut runtime.ai {
        if !actor.mech.is_shared_family_vehicle() {
            continue;
        }
        let name = report.actor_chassis.get(actor.actor_index);
        let model = name.and_then(|name| models.get(name));
        if let Some(root) = model.and_then(ChassisModel::root_height) {
            actor.mech.spec.rest_height = actor.mech.spec.vertical_extent - root;
        }
        if let Some(floor) = model.and_then(model_floor) {
            actor.mech.spec.model_floor = floor;
            actor.mech.spec.wreck_floor = floor;
        }
        if let Some(name) = name {
            let wreck = *wrecks.entry(name.clone()).or_insert_with(|| {
                model_floor(&chassis_model::geometry_placed(
                    archive,
                    name,
                    chassis_model::WRECK_DETAIL_LEVEL,
                    place,
                ))
            });
            if let Some(floor) = wreck {
                actor.mech.spec.wreck_floor = floor;
            }
        }
    }

    runtime.actor_volumes = report
        .actor_chassis
        .iter()
        .map(|name| models.get(name).and_then(actor_volume))
        .collect();
    runtime.actor_muzzles = report
        .actor_chassis
        .iter()
        .enumerate()
        .map(|(index, name)| {
            let model = models.get(name)?;
            let mech = runtime
                .ai
                .iter()
                .find(|actor| actor.actor_index == index)
                .map(|actor| &actor.mech);
            if mech.is_some_and(mercs_sim::mech::MechState::is_emplacement) {
                emplacement_fire_origins(model)
            } else if mech.is_some_and(mercs_sim::mech::MechState::turns_about_mount) {
                mount_fire_origins(model)
            } else {
                fire_origins(model)
            }
        })
        .collect();

    // The player is one of the placed actors and their chassis is reported apart
    // from the rest, so their entry has to be filled from the other name.
    for (p, pilot) in runtime.pilots.iter().enumerate() {
        let Some(index) = pilot.actor_index else {
            continue;
        };
        let chassis = report
            .pilot_chassis
            .get(p)
            .unwrap_or(&report.player_chassis);
        let model = models.get(chassis);
        if let Some(slot) = runtime.actor_volumes.get_mut(index)
            && slot.is_none()
        {
            *slot = model.and_then(actor_volume);
        }
        if let Some(slot) = runtime.actor_muzzles.get_mut(index)
            && slot.is_none()
        {
            *slot = model.and_then(fire_origins);
        }
    }

    // **The nuke markers**, which every sweep passes through under the owner's
    // correction (`MissionRuntime::nuke_markers_pass_through`). The player is
    // never one.
    runtime.nuke_markers = report
        .actor_chassis
        .iter()
        .enumerate()
        .map(|(index, name)| {
            runtime.pilot_of_actor(index).is_none() && models.get(name).is_some_and(is_flat_marker)
        })
        .collect();

    // **And the extent the identification range is built from**, which is not a
    // reading of any of the models decoded above. See [`measure_actor_extents`].
    measure_actor_extents(runtime);
    models
}

/// **A chassis model's lowest vertex over its frame**, the
/// `mercs_sim::mech::ChassisSpec::model_floor` [`measure_actors`] writes;
/// `None` for a model with no triangles.
#[must_use]
pub fn model_floor(model: &ChassisModel) -> Option<f32> {
    model
        .triangles
        .iter()
        .flatten()
        .map(|vertex| vertex.y)
        .reduce(f32::min)
}

/// **Whether a chassis model is a flat marker**: geometry that draws nothing,
/// every vertex at one height.
///
/// The one chassis the archive authors so is `DUMBFUCK`, one triangle at
/// height 0, which sixteen spawn records (label *Boom*, contact flags
/// `0x0C00`, all in the `*NUKn` resources) place as a scripted nuke's
/// invisible anchor (`docs/behavior/actor-collision.md`, *An invisible actor
/// still blocks*). A model with no triangles at all is not one: the client
/// draws a stand-in box for it, so it is seen.
///
/// **The model rather than the contact flags** because the hidden bit
/// `0x0800` also rides on `spa2scn1`'s three hidden Merc Mechs, which are
/// drawn and must stay solid; and the model is the reason the marker is a
/// problem at all: it is a volume nobody can see.
#[must_use]
pub fn is_flat_marker(model: &ChassisModel) -> bool {
    let mut heights = model.triangles.iter().flatten().map(|vertex| vertex.y);
    let Some(first) = heights.next() else {
        return false;
    };
    heights.all(|y| y == first)
}

/// Give every placed actor the chassis extent its identification range is built
/// from.
///
/// **Recovered, and it is *not* the static contact's quantity.** The actor arm of
/// the identification step `0x10067668` reads no extent off the contact record at
/// all: it follows the actor object's `+0x20` to that actor's movement object and
/// adds the float at `+0xE1C` to the `20,000` base, so the predicate is
/// `horizontal < 20000.0 + movement->[0xE1C]`. `+0xE1C` is `MGEO` field 6 — the
/// collision sweep's authored half-width, pinned at both ends of the debug
/// console's seven-pointer run (`docs/behavior/actor-collision.md`) and already
/// decoded by this project as [`mercs_sim::mech::ChassisSpec::collision_radius`].
/// The static arm two branches below **is** the one that reads a record field,
/// `+0x10`, and that field is the bounding sphere [`measure_statics`] writes.
///
/// So the two families measure different things, and the sentence that used to
/// stand in [`measure_statics`] — that an actor's extent and a static's are one
/// quantity — was one sentence too far. An actor's is authored per chassis; a
/// static's is measured off its model.
///
/// **Nothing is decoded for this.** Every spec is already on the runtime by the
/// time a mission is assembled, so this only mirrors `collision_radius` into the
/// contact record the identification step reads. It is idempotent, and
/// [`measure_actors`] calls it so that the callers of that pair get it without
/// having to know it exists.
///
/// **What it costs to live here.** A caller that assembles a runtime and never
/// runs [`measure_actors`] keeps the zero `mercs_assets::instantiate` writes, and
/// a zero gives the bare `20,000` — a flat 200 m for every chassis, which is what
/// every actor had before this existed. `mercs-assets`' own `assemble` is the
/// leak-free home, because that is where the spec and the handle are both in hand
/// and every caller passes through it; this crate is only where the seam's static
/// half already lived.
///
/// **The spread, from the census rather than from a prose table.**
/// `cargo test -p mercs-assets --test integration corpus_chassis:: -- --ignored --nocapture`
/// walks the archive and prints it per class; for class 1, the Mechs, it is
/// `n=67 min=100 median=590 max=890`. So a Mech identifies between 201.0 m and
/// 208.9 m — 7.9 m across the whole class, of which 6.85 m separates an `ATLAS`
/// (810) from `BODYARMR` (125). Four class-1 records sit under Mech scale —
/// `DUMBFUCK` at 100, `BODYARMR` at 125, `ELEMENTA` and `ELEMENTL` at 170 — and
/// the minimum belongs to the first of those, not to the battle armour; the other
/// 63 fall between 440 and 890.
///
/// **STAND-IN: a non-Mech actor keeps the flat 200 m, and that is the unrecovered
/// half of this rule.** Only a class-1 spawn is ever built into a `Mech`. Every
/// builder in `mercs_assets::mission_runtime` drops a spawn whose
/// `actor_class != 1` — `spawnable_mechs`, `mech_from_pair`, `mech_from_config`,
/// the AI spawn loop and `player_mech`, five sites carrying the same comment —
/// deliberately, with the archive behind it, and not as a gap. So a vehicle,
/// tank, turret, building, aircraft, submarine or dropship contact — which is
/// what the other classes are, by the names the census walks — has no spec to
/// read a `collision_radius` off, keeps the zero, and gets the bare `20,000`.
///
/// The original gives it `20,000 + its own +0xE1C`, and those records reach far
/// wider than a Mech's. The same census, per class: `2` max 4,000; `3` max 3,200;
/// `4` max 1,500; `5` max 12,000; `8` max 3,200. So the widest of them is
/// identified at 320 m where this project identifies it at 200 m — the recovered
/// range is up to 60% longer than the one these contacts keep, and that gap is
/// silent because nothing about a flat extent looks wrong.
///
/// **What retires it**: building non-Mech actors, so that their spawns carry a
/// spec like a Mech's; or, short of that, carrying each spawn's authored `+0xE1C`
/// — which `mercs_assets::chassis::actor_data_from_bwd` already decodes for every
/// class — into the contact without building anything.
///
/// Returns how many contacts were given one.
pub fn measure_actor_extents(runtime: &mut MissionRuntime) -> usize {
    // Gathered before anything is written, because the contact each one lands in
    // is reached through the same runtime the specs are read from.
    let mut extents: Vec<(usize, f32)> = Vec::with_capacity(runtime.ai.len() + 1);
    // **The player is one of the placed actors and is not among `ai`** — the
    // assembler takes their spawn off the list before building it — so their
    // contact is filled from their own Mech, and from the one `--mech` swapped
    // in where the client swapped one.
    extents.extend(
        runtime
            .pilots
            .iter()
            .filter_map(|pilot| Some((pilot.actor_index?, pilot.mech.spec.collision_radius))),
    );
    extents.extend(
        runtime
            .ai
            .iter()
            .map(|actor| (actor.actor_index, actor.mech.spec.collision_radius)),
    );

    let mut measured = 0;
    for (actor_index, radius) in extents {
        // The handle rather than the index: an actor has to reach the same world
        // object it spawned as, which is what `actor_handles` is for.
        let Some(Some(handle)) = runtime.actor_handles.get(actor_index).copied() else {
            continue;
        };
        if let Some(contact) = runtime.world.actors.get_mut(i32::from(handle.slot())) {
            contact.chassis_extent = radius;
            measured += 1;
        }
    }
    measured
}

/// Give every placed static contact the extent of the body it stands in.
///
/// **Recovered, not chosen.** The runtime loop at `0x10073B32` walks every static
/// contact each census, resolves its world-object handle at record `+0x04`,
/// follows the object's `+0x6C` to its model record, and stores
/// `(int)*(float*)(model + 0x40)` into the contact's extent at `+0x10`. That float
/// is written in one place, by the bounding-sphere builder at `0x10003EFA`, which
/// is the same measurement [`actor_volume`] already carries as `sphere_radius`.
///
/// **This is the static's quantity and not the actor's**, and that sentence used
/// to stop one short of saying so: the identification predicate adds `20,000` to
/// each family, but it reads the two out of different places. A static's comes off
/// this record field; an actor's is the authored `MGEO` half-width the actor arm
/// of `0x10067668` follows a pointer to. See [`measure_actor_extents`].
///
/// The truncation is the original's: `0x100865DC` is a float-to-integer
/// conversion and the field is an `i32`, so a sphere of `2,999.9` gives an extent
/// of `2,999` and not `3,000`.
///
/// A contact whose placement is not in `world` keeps whatever it had. That is not
/// a fallback to be tuned: an extent of zero gives the identification range's bare
/// `20,000`, which is the same range every static had before this existed.
///
/// Returns how many contacts were given one, so a caller can report the join
/// rather than assume it.
pub fn measure_statics(
    world: &crate::world::MissionWorld,
    runtime: &mut MissionRuntime,
    report: &AssemblyReport,
) -> usize {
    let mut measured = 0;
    for placed in &report.statics {
        let Some(body) = world
            .bodies
            .get(&(placed.resource.clone(), placed.placement_key))
        else {
            continue;
        };
        let Some(contact) = runtime
            .world
            .statics
            .get_mut(i32::from(placed.handle.slot()))
        else {
            continue;
        };
        contact.extent = body.radius as i32;
        measured += 1;
    }
    measured
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **Two eights that have to be the same eight.** The body-location count is
    /// declared in `mercs-formats`, which specifies the chunk, and again in
    /// `mercs-sim` as the damage section count — and the two crates cannot see each
    /// other. The conversion above already fails to compile if they diverge, which
    /// is the real guard; this says why, so the next reader gets a sentence rather
    /// than a mismatched-array-length error.
    #[test]
    fn the_body_location_count_is_one_number() {
        assert_eq!(
            mercs_formats::bwd_scene::FIRE_ORIGIN_COUNT,
            mercs_sim::mech::SECTION_COUNT,
            "the archive's fire-origin count and the simulation's section count \
             have come apart"
        );
    }

    /// A chassis that resolved to nothing has no muzzles and no volume, and both
    /// have to say so rather than answering with a point at the origin. **A zero
    /// volume is unhittable and a zero origin is on the floor**, and each is worse
    /// than the fallback the caller already has for exactly this.
    #[test]
    fn an_empty_model_declines_both_measurements() {
        let model = ChassisModel::default();
        assert!(actor_volume(&model).is_none());
        assert!(fire_origins(&model).is_none());
    }

    /// A chassis that authors *some* origins is carried, holes and all. The runtime
    /// falls back per weapon, so a mount in an unauthored location must not cost the
    /// ones beside it their real muzzles.
    #[test]
    fn a_partly_authored_chassis_is_carried_with_its_holes() {
        let mut model = ChassisModel::default();
        model.fire_origins[5] = Some([1.0, 2.0, 3.0]);
        let origins = fire_origins(&model).expect("one authored origin is enough");
        assert_eq!(
            origins.locations[5],
            Some(Vector3 {
                x: 1.0,
                y: 2.0,
                z: 3.0
            })
        );
        assert!(origins.locations[4].is_none());
    }

    /// **The eye composes as a torso-hung muzzle does.** With the legs at
    /// heading zero `FireOrigins::offset` is the same composition, and the
    /// two agree to within a rounding — the muzzle path's own arithmetic is
    /// left alone so the soak's fingerprint stands; a model with no eye node
    /// declines.
    #[test]
    fn the_cockpit_eye_turns_about_the_pivot_as_a_muzzle_does() {
        let mut model = ChassisModel::default();
        assert!(cockpit_eye(&model).is_none(), "no EYEO, no eye");

        model.eye_origin = Some([8.0, 821.0, 206.0]);
        let eye = CockpitEye {
            origin: Vector3 {
                x: 8.0,
                y: 821.0,
                z: 206.0,
            },
            pivot: Some(Vector3 {
                x: 7.0,
                y: 650.0,
                z: 8.0,
            }),
        };
        let mut origins = FireOrigins::none();
        origins.locations[0] = Some(eye.origin);
        origins.torso_pivot = eye.pivot;
        origins.torso_hung[0] = true;
        for (pan, pitch) in [(0.0, 0.0), (30.0, 12.0), (-50.0, -15.0), (170.0, 20.0)] {
            let muzzle = origins
                .offset(Some(0), pan, 0.0, pitch)
                .expect("hung origin");
            let placed = eye.offset(pan, pitch);
            assert!(
                (placed.x - muzzle.x).abs() < 1e-3
                    && (placed.y - muzzle.y).abs() < 1e-3
                    && (placed.z - muzzle.z).abs() < 1e-3,
                "pan {pan} pitch {pitch}: {placed:?} against {muzzle:?}"
            );
        }
        // Level and centred, the eye is where the node is.
        assert_eq!(eye.offset(0.0, 0.0), eye.origin);
        // Tilted up, a node ahead of the pivot rises.
        assert!(eye.offset(0.0, 20.0).y > eye.origin.y);

        // Without a pivot the eye turns about the feet and does not tilt.
        let unpivoted = CockpitEye { pivot: None, ..eye };
        let turned = unpivoted.offset(90.0, 30.0);
        assert!((turned.x - 206.0).abs() < 1e-3 && (turned.z + 8.0).abs() < 1e-3);
        assert_eq!(turned.y, 821.0);
    }
}
