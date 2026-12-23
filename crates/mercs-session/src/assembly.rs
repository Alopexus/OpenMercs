//! **A mission assembled for the simulation** (ADR 0111): the scene chosen
//! and assembled, the launch put in, the flight's rules installed, the
//! world, the relief and the roof tiers installed, in the phases of
//! [`Assembly`], which the client interleaves with its own presentation
//! and a server runs back to back.

use mercs_maths::Maths;
use std::collections::HashMap;

use mercs_app::controller::PlayerController;
use mercs_app::geometry::{measure_actors, measure_statics};
use mercs_app::world::{self, MissionWorld};
use mercs_app::world_repairs::AssembleOptions;
use mercs_assets::chassis_model::ChassisModel;
use mercs_assets::mission_runtime as assembly;
use mercs_campaign::career::Launch;
use mercs_sim::mission_runtime::{MissionRuntime, StandIns};
use mercs_sim::weapons::WeaponClass;

use crate::rules::FlightRules;

/// How far above its own feet an actor with **no authored fire origin** fires from.
///
/// **A fallback, and it used to be the muzzle.** A chassis authors a scene node per
/// body location and a weapon fires from the one its mount names, so this is
/// reached only by a chassis that authors none — every Mech-shaped resource in the
/// archive but `BODYSUIT` authors all eight.
///
/// It is not zero, because a zero puts every shot in the world at ground level:
/// the simulation reports an actor's position as a shot's origin and an actor's
/// position is the point its feet stand on. Eight metres is a Mech's torso, and a
/// Timber Wolf's model stands about 1,155 units.
pub const MUZZLE_HEIGHT: f32 = 800.0;

/// The soak's stand-ins, carried here for the same reason it carries them: the
/// hit volume and per-actor structure are not reproduced yet, and a client that
/// invented different numbers would be a second unlabelled set.
///
/// See `mercs_sim::mission_runtime::StandIns`.
/// **A lance to fly against, for the sessions that need one.**
///
/// `sig2scn1` is the **only** scene in the archive that seats an actor beside
/// the player: one wingman at formation slot 1, which is *Point 2*, the first
/// of the two points a lancemate report can be addressed to. Every other
/// scene leaves the player alone in his group, so a flight that wants to hear
/// a wingman has one mission to choose from.
///
/// `MERCS_LANCE=<n>` seats `n` of the mission's other actors beside the
/// player instead, at slots 1 upward, so any scene can be used. **This
/// invents a lance the mission does not author** and is a test lever, not a
/// reading: it is off unless asked for, it never runs in a test or the soak,
/// and it says exactly what it did.
///
/// A seated actor becomes a **real** lancemate: its group, its world
/// allegiance and its standing permission to acquire all move with it, so it
/// stops being a target and starts taking orders. Without the allegiance the
/// lance was still opposing and killing one was announced twice.
///
/// **A seated actor is also moved next to the player**, because otherwise it
/// is not: it stands at its own group's marker, which measured 59,000 units away
/// on `lut4scn1` — far past anything a flight can see, which is exactly what
/// made the first attempt at this look like a wingman ignoring its orders.
/// They are placed abreast, 2,000 units apart, on the player's right.
///
/// **And an actor the player's own star is bound to destroy is skipped.** The
/// second flight had one seated lancemate turn and kill the other, which is
/// not the acquisition — both are player-aligned, and the hostile selector
/// excludes the caller's own side. It is the **work assignment**: a group's
/// live record binds the handles its star is meant to destroy, and on
/// `lut4scn1` those bound handles are the first actors this lever reached for.
/// Pressed into the player's group, they inherited a record telling them to
/// destroy each other. Skipping them is the fix, and it is this lever's
/// problem rather than the command system's.
///
/// **The heaviest unbound actors are preferred**, because the first two left
/// on `lut4scn1` are a pair of Elementals — battle armour, which the archive
/// gives the same actor class as a Mech and which is not what a flight testing
/// a lance wants standing beside it. Tonnage is the ordering, so a Mech wins.
/// How far apart `MERCS_LANCE` stands the wingmen it seats.
pub const LANCE_SEAT_SPACING: f32 = 2_000.0;

pub fn lance_size() -> usize {
    crate::levers::var("MERCS_LANCE")
        .and_then(|value| value.trim().parse::<usize>().ok())
        .unwrap_or(0)
}

/// `MERCS_LANCE_VOICE=<v>` or `<slot>:<v>,<slot>:<v>` overrides which pilot
/// each point speaks as.
///
/// **Every shipped `GPS\0` record authors voice `0`**, so an archive
/// mission's whole lance speaks as *Repear* and one wingman sounds like any
/// other. The voices are authored per hired pilot in the campaign shell's
/// personnel records, which this project cannot yet run — so until it can,
/// this is the only way to hear that the table is being indexed at all rather
/// than a single line being hard-coded. See `mercs_sim::lance_voices`.
pub fn lance_voice_overrides() -> Vec<(i32, i32)> {
    let Some(value) = crate::levers::var("MERCS_LANCE_VOICE") else {
        return Vec::new();
    };
    let value = value.trim();
    // A bare number gives every addressable point that voice.
    if let Ok(voice) = value.parse::<i32>() {
        return vec![(1, voice), (2, voice)];
    }
    value
        .split(',')
        .filter_map(|pair| {
            let (slot, voice) = pair.split_once(':')?;
            Some((slot.trim().parse().ok()?, voice.trim().parse().ok()?))
        })
        .collect()
}

/// Seat a lance and give it voices, reporting what it did.
///
/// Both halves are no-ops unless their environment variable is set.
pub fn seat_lance(runtime: &mut mercs_sim::mission_runtime::MissionRuntime) {
    seat_lance_with(runtime, lance_size(), lance_voice_overrides());
}

/// Seat `wanted` lance mates and give the lance its voices; the
/// environment's form is [`seat_lance`], a campaign launch's is
/// `campaign::apply_launch`.
pub fn seat_lance_with(
    runtime: &mut mercs_sim::mission_runtime::MissionRuntime,
    wanted: usize,
    overrides: Vec<(i32, i32)>,
) {
    if wanted > 0 {
        let player_group = runtime.pilots[0].group;
        // Every handle the player's own star is bound to: the mission means
        // these to be destroyed, so one of them in the lance is a standing
        // order to kill a lancemate.
        let bound: std::collections::BTreeSet<u16> = runtime
            .mission
            .spec
            .stars
            .iter()
            .position(|star| star.group_index == i32::from(player_group))
            .and_then(|star| runtime.bound.get(star))
            .map(|objectives| {
                objectives
                    .iter()
                    .flat_map(|targets| targets.handles().iter().map(|handle| handle.0))
                    .collect()
            })
            .unwrap_or_default();
        // Heaviest first, so a Mech is seated ahead of battle armour.
        let mut candidates: Vec<usize> = (0..runtime.ai.len())
            .filter(|index| runtime.ai[*index].group != player_group)
            .collect();
        candidates.sort_by(|a, b| {
            runtime.ai[*b]
                .mech
                .spec
                .tonnage
                .cmp(&runtime.ai[*a].mech.spec.tonnage)
                .then(a.cmp(b))
        });
        let mut slot = 1;
        let mut seated = Vec::new();
        let mut skipped = 0usize;
        for index in candidates {
            if slot > wanted {
                break;
            }
            let handle = runtime
                .actor_handles
                .get(runtime.ai[index].actor_index)
                .copied()
                .flatten();
            if handle.is_some_and(|handle| bound.contains(&handle.0)) {
                skipped += 1;
                continue;
            }
            runtime.ai[index].group = player_group;
            runtime.ai[index].formation_slot = slot as i32;
            // A lancemate holds fire until told, which is what the spawn path
            // gives anyone on the player's side.
            runtime.ai[index].engage_at_will = false;
            // Beside the player, abreast and to the right, so a flight can
            // watch what the order does. The mission put this actor at its own
            // group's marker, which is nowhere near.
            let player = runtime.pilots[0].mech.position;
            let heading = runtime.pilots[0].mech.heading_degrees.to_radians();
            let offset = LANCE_SEAT_SPACING * slot as f32;
            runtime.ai[index].mech.position = mercs_sim::movement::Vector3 {
                x: player.x + heading.cosine() * offset,
                y: player.y,
                z: player.z - heading.sine() * offset,
            };
            runtime.ai[index].mech.heading_degrees = runtime.pilots[0].mech.heading_degrees;
            runtime.ai[index].mech.previous_heading_degrees =
                runtime.pilots[0].mech.heading_degrees;
            // And the world has to agree, or the lance stays a target: the
            // acquisition reads the actor object's allegiance, not the group.
            if let Some(handle) = handle
                && let Some(actor) = runtime.world.actors.get_mut(i32::from(handle.slot()))
            {
                actor.group = u32::from(player_group);
                actor.allegiance = Some(mercs_sim::ai::ActorAllegiance::PlayerAligned);
            }
            seated.push((index, slot));
            slot += 1;
        }
        println!(
            "MERCS_LANCE={wanted}: seated {seated:?} as (actor, formation slot), \
             player-aligned, holding fire and beside the player; \
             {skipped} skipped as targets the player's star is bound to destroy"
        );
    }

    // Whoever is standing in the lance now — authored or seated — takes a
    // voice, and the override wins over the record's.
    let player_group = runtime.pilots[0].group;
    let authored: Vec<(i32, i32)> = runtime
        .ai
        .iter()
        .filter(|actor| actor.group == player_group)
        .map(|actor| (actor.formation_slot, i32::from(actor.config.voice_index)))
        .collect();
    for (slot, voice) in &authored {
        runtime.lance_voices.assign(*slot, *voice);
    }
    for (slot, voice) in &overrides {
        if !runtime.lance_voices.assign(*slot, *voice) {
            println!("MERCS_LANCE_VOICE: slot {slot} takes no voice, refused");
        }
    }
    if !authored.is_empty() || !overrides.is_empty() {
        let points: Vec<(i32, Option<i32>)> = (1..=5)
            .map(|slot| (slot, runtime.lance_voices.voice_of(slot)))
            .collect();
        println!("lance points (slot, voice): {points:?}; only slots 1 and 2 can be spoken to");
    }
}

pub fn stand_ins(rules: &FlightRules) -> StandIns {
    StandIns {
        target_radius: 3_000.0,
        target_range: 10_000.0,
        destruction_threshold: 40.0,
        player_actor: 0,
        muzzle_height: MUZZLE_HEIGHT,
        // **No phantom target.** The soak needs one because it has no real
        // opposition; a client has actors, and a stand-in on the firing line eats
        // every shot about 36 ticks after it leaves the barrel.
        stand_in_actor: None,
        // **On**, because a Mech is the only obstacle this world has. There is no
        // terrain and the assembler places no static objects, so with this off the
        // recovered avoidance pass has nothing to find and every actor beelines.
        // What a probe hits, and what a hit is dismissed for, are both this
        // project's choices — see the field's own note.
        // Not recovered; the field the selection reads is not populated here.
        // `false` suppresses manoeuvre 5 rather than inventing a jump.
        // Off; the recovered yaw is 28,800 times full deflection against an
        // unclamped consumer, and the arm is gated behind a field nothing writes.
        ai_circle_strafe: false,
        // **The owner's rule, not the module's** (ADR 0013): a leg holds once
        // and goes the second time, at a cost measured in damage.
        // `MERCS_LEG_LOSS=classic` restores the module's own draw exactly.
        leg_loss: rules.leg_loss,
        // **The owner's rule, not the module's** (ADR 0016): the armour
        // facings turn with the torso, so what a Mech points at is what its
        // front armour meets. `MERCS_ARMOUR_FACING=classic` puts the legs back.
        facing_heading: rules.facing,
        // **The balance lever** (ADR 0014): 1.0 in both presets since `RULE`
        // version 39 (Enhanced's 2.0 before it); Custom's extra factor.
        durability_scale: rules.durability,
        // **The original's difficulty** (D6, ADR 0061 a placeholder): MEDIUM
        // in both presets; `MERCS_DIFFICULTY=easy|medium|hard|none`.
        difficulty: rules.difficulty,
        // **On, since 2026-09-08, at the owner's call.** The player starts
        // where his group was placed, as the mission has it. He stood at the
        // world origin until then, which nobody had noticed because
        // `lut4scn1`'s hostiles stand near the origin anyway, and which put
        // him inside `iva5scn1`'s terrain body. The reason it was held off,
        // `mission_collision`'s engagement guards, was never the client's:
        // every suite sets this field in its own stand-ins, the soak included,
        // so the default here moves no test. `MERCS_PLACE_PLAYER=0` is the
        // origin, kept as the lever for the flights that were made from it.
        place_player_at_spawn: crate::levers::var("MERCS_PLACE_PLAYER")
            .is_none_or(|value| value.trim() != "0"),
        // **On, a stand-in for the original's landing-damage gate**, which
        // stays shut until the first Mech is running: both builds drop every
        // actor its marker puts above its ground (G10's correction; the note
        // that blamed the support's coverage was wrong). Moot since `RULE`
        // 46 sets spawns on their ground; still spent by the drop
        // (`MERCS_SPAWN_DROP=fall`, a recording before 46).
        // `MERCS_SPAWN_FALL=harmful` charges the landing. See the field's
        // own note.
        spawn_fall_is_harmless: crate::levers::var("MERCS_SPAWN_FALL")
            .is_none_or(|value| value.trim() != "harmful"),
        // **The owner's rule, not the module's** (ADR 0018): a volley
        // converges on what the crosshair is over, so the one aiming
        // instrument the cockpit gives means what it shows.
        // `MERCS_CONVERGENCE=classic` restores the original's point, the aim
        // distance along the aim (ADR 0018, *What the creator does*).
        convergence: rules.convergence,
        convergence_minimum: convergence_minimum(),
        // **The owner's rule, not the module's**: an override episode that
        // finds no live ammunition takes a quarter of the centre torso's
        // structure, so a laser boat pays over four episodes instead of dying
        // on the first. `MERCS_HEAT_OVERRIDE=classic` restores the module's
        // arm, which kills it. See the field's own note.
        heat_override_penalty: heat_override_penalty(),
        heat_override_share: heat_override_share(),
        // **The owner's rule, not the module's** (ADR 0035): an AI holds
        // fire while a wall stands between it and its target, where the
        // original fires into it. `MERCS_AI_LINE_OF_FIRE=classic` fires.
        ai_needs_line_of_fire: rules.ai_needs_line_of_fire,
        // **The owner's rule, not the module's** (ADR 0036): an AI Mech walks
        // out of a burning wreck's blast, where nothing in the original sees
        // it. `MERCS_AI_WRECKS=classic` leaves it standing there.
        ai_clears_wrecks: rules.ai_clears_wrecks,
        // **The owner's rule, not the module's** (ADR 0041): a Mech or a
        // vehicle passes under a flying craft untouched, where the original
        // lets a DropShip crush it. `MERCS_FLYERS=classic` restores contact.
        flyers_give_way: rules.flyers_give_way,
        // **The owner's rule, not the module's** (ADR 0048): the ground
        // carries the relief, where the original's floor is flat. Off under
        // both presets until tuned; `MERCS_RELIEF=<strength>` turns it on.
        ground_relief: rules.ground_relief.is_some(),
        // **The owner's rule, not the module's** (ADR 0038): one `q` takes
        // what is under the crosshair, where the original validates before it
        // opens the gate. `MERCS_RETICLE=classic` restores the order.
        reticle_takes_first_press: rules.reticle_takes_first_press,
        // **The owner's rule, not the module's** (ADR 0051): a missile lock
        // is earned for any guided launcher the Mech carries, whatever is
        // selected, where the original earns it only for the selected weapon.
        // `MERCS_MISSILE_LOCK=classic` restores the selected weapon's.
        lock_with_any_launcher: rules.lock_with_any_launcher,
        // **The owner's rule, a correction in both presets** (ADR 0051's
        // sight-line section): no lock is earned or held while the ground or
        // a solid collider stands between the eye and the target, where the
        // original locks through anything; a NARC beacon's lock holds.
        // `MERCS_LOCK_SIGHT=classic` restores the original's.
        lock_needs_sight: rules.lock_needs_sight,
        // **The module's rule, built late**: a NARC hit plants its beacon.
        // Off only for a recording made before it (`RULE` version 20).
        narc_plants_beacon: rules.narc_plants_beacon,
        // **The owner's rule, not the module's**: with the group-fire toggle on
        // (`\`), a group command fires its whole group together, where the
        // module walks it one weapon at a time whatever the toggle says.
        // `MERCS_GROUP_FIRE=classic` restores the walk.
        group_volleys: !crate::levers::var("MERCS_GROUP_FIRE")
            .is_some_and(|value| value.trim().eq_ignore_ascii_case("classic")),
    }
}

/// What one override episode costs the centre torso, `MERCS_HEAT_OVERRIDE_SHARE`.
///
/// A third by default. **The owner asked for the penalty to be harsher than
/// the quarter he first set and did not settle on how much harsher**, so this
/// takes a fraction of the section's live maximum and a flight can compare a
/// third against a half rather than a document choosing. Anything unparseable,
/// non-finite or outside `(0, 1]` falls back to the default rather than to
/// nothing, because a share of zero is a penalty that does not exist.
pub fn heat_override_share() -> f32 {
    let Some(value) = crate::levers::var("MERCS_HEAT_OVERRIDE_SHARE") else {
        return mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE;
    };
    value
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|share| share.is_finite() && *share > 0.0 && *share <= 1.0)
        .unwrap_or(mercs_sim::mission_runtime::OVERRIDE_STRUCTURE_SHARE)
}

/// What an override episode costs a Mech with no ammunition,
/// `MERCS_HEAT_OVERRIDE`.
///
/// The owner's escalation by default. `classic` restores the recovered arm —
/// the walk that finds no bin destroys the Mech — which is the harsher of the
/// two and is kept so the recovery stays runnable rather than only written
/// down.
pub fn heat_override_penalty() -> mercs_sim::mission_runtime::HeatOverridePenalty {
    use mercs_sim::mission_runtime::HeatOverridePenalty;
    if crate::levers::var("MERCS_HEAT_OVERRIDE")
        .is_some_and(|value| value.eq_ignore_ascii_case("classic"))
    {
        HeatOverridePenalty::Classic
    } else {
        HeatOverridePenalty::CentreTorso
    }
}

/// The nearest a volley may converge, `MERCS_CONVERGENCE_MINIMUM`.
///
/// **The one invented number in ADR 0018, and the owner asked for it behind
/// its own switch** so it can be flown at several values rather than one
/// being chosen for him. It takes a distance in world units — a hundred to
/// the metre — or `off` for no floor at all. Anything unparseable falls back
/// to the default rather than to no floor, because a volley crossing in
/// front of the cockpit is the thing the floor exists to prevent.
pub fn convergence_minimum() -> f32 {
    let Some(value) = crate::levers::var("MERCS_CONVERGENCE_MINIMUM") else {
        return mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE;
    };
    let value = value.trim();
    if value.eq_ignore_ascii_case("off") {
        return 0.0;
    }
    value
        .parse::<f32>()
        .ok()
        .filter(|units| units.is_finite() && *units >= 0.0)
        .unwrap_or(mercs_sim::convergence::MINIMUM_CONVERGENCE_DISTANCE)
}

/// The chassis's own weapons, from the compiled 66-record catalog.
///
/// **No longer a stand-in.** Every Mech used to fire one representative energy
/// weapon, so an Awesome and a Jenner felt the same. The class half of an
/// authored equipment code indexes the catalog directly, and both halves of that
/// were recovered separately — see `mercs_sim::weapon_catalog`.
///
/// `None` for an index past the table, which is what an equipment code outside
/// the weapon range decodes to. The chassis reader counts those rather than
/// substituting something, because a Mech carrying a weapon it does not have is
/// worse than one carrying nothing.
pub fn catalog(class: u32) -> Option<WeaponClass> {
    mercs_sim::weapon_catalog::class(class)
}

/// **What the client does to the world as the session assembles it**:
/// reports it, and prepares it for drawing before anything binds an
/// image. A server does neither (`()`).
pub trait WorldHooks {
    /// The world just assembled, with the repairs it was assembled under.
    fn assembled(&mut self, _world: &MissionWorld, _repairs: AssembleOptions) {}
    /// The world after the corner marks, before anything binds an image.
    fn prepare(&mut self, _world: &mut MissionWorld, _rules: &FlightRules) {}
    /// Between the assembly's long pieces: the client's window may answer
    /// its desktop here during a load (ADR 0315). Nothing of the assembly
    /// is read or changed.
    fn between(&mut self) {}
}

impl WorldHooks for () {}

/// **The mission as [`start`] leaves it**: the runtime with the launch put
/// in, the assembly's report, the world, the scene's name and closure, the
/// team each group wears, and the actors the launch spawned for the lance.
pub struct Started {
    pub runtime: MissionRuntime,
    pub report: assembly::AssemblyReport,
    pub world: MissionWorld,
    pub scene: String,
    pub closure: Vec<(String, Vec<u8>)>,
    pub group_teams: Vec<Option<u32>>,
    pub lance_actors: Vec<(usize, usize)>,
    /// The archive's `BWD` resources and a generated contract's, which the
    /// scene's closure was taken from.
    pub resources: std::collections::BTreeMap<String, Vec<u8>>,
}

/// **The scene chosen and assembled**: the one the launch names, else the
/// first bare argument, else the first that assembles; its world assembled
/// under `repairs`; and a campaign launch put in (the career's Mech and the
/// lance). `None`, said, when no scene assembles.
pub fn start(
    bytes: &[u8],
    arguments: &[String],
    launch: Option<&Launch>,
    rules: &FlightRules,
    repairs: AssembleOptions,
    hooks: &mut dyn WorldHooks,
) -> Option<Started> {
    start_pilots(bytes, arguments, launch, rules, repairs, 1, hooks)
}

/// **[`start`] with `pilots` pilots** (phase 2): the scene's first `pilots`
/// spawns that are Mechs seated as pilots
/// ([`mercs_assets::mission_runtime::assemble_pilots`]); a scene with fewer
/// does not assemble. A campaign launch's Mech and lance are pilot 0's.
pub fn start_pilots(
    bytes: &[u8],
    arguments: &[String],
    launch: Option<&Launch>,
    rules: &FlightRules,
    repairs: AssembleOptions,
    pilots: usize,
    hooks: &mut dyn WorldHooks,
) -> Option<Started> {
    let beneath = std::collections::BTreeMap::new();
    let seats = vec![assembly::Occupant::Pilot; pilots.max(1)];
    start_on(
        bytes, &beneath, arguments, launch, rules, repairs, &seats, hooks,
    )
}

/// **[`start_pilots`] with `beneath` laid under the archive** (phase 2): a
/// `BWD` name the archive and the launch's generated contract lack is looked
/// up there, as the simulation searches a MercNet map's tar and then the
/// loose star files after the archive (`mercs_assets::mwm::MercNetMap::seat`
/// fills it). Empty, it is [`start_pilots`]. `seats` names each seat's
/// occupant, a pilot or a bot (D11,
/// [`mercs_assets::mission_runtime::assemble_seats`]).
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
pub fn start_on(
    bytes: &[u8],
    beneath: &std::collections::BTreeMap<String, Vec<u8>>,
    arguments: &[String],
    launch: Option<&Launch>,
    rules: &FlightRules,
    repairs: AssembleOptions,
    seats: &[assembly::Occupant],
    hooks: &mut dyn WorldHooks,
) -> Option<Started> {
    let mut resources = assembly::bwd_resources(bytes);
    if let Some(generated) = launch.and_then(|l| l.generated.as_ref()) {
        resources.extend(generated.resources.clone());
    }
    for (name, resource) in beneath {
        resources
            .entry(name.clone())
            .or_insert_with(|| resource.clone());
    }
    // The original shell supplies a player file outside the disc PRJ.
    // Leave existing resources and independent multiplayer seat data intact.
    if launch.is_some()
        && !resources.contains_key("userstar")
        && let Some(anchor) =
            mercs_campaign::random_contract::disc_anchor(&mercs_addons::sha(bytes))
    {
        resources.insert("userstar".into(), anchor);
    }
    // The first bare argument is the scene — skipping any that is a flag's value,
    // or `--mech tbr00std` would be read as a request for a scene called
    // `tbr00std` and nothing would assemble.
    let requested = arguments
        .iter()
        .enumerate()
        .find(|(at, a)| {
            !a.starts_with("--")
                && arguments
                    .get(at.wrapping_sub(1))
                    .is_none_or(|b| b != "--mech")
        })
        .map(|(_, a)| a.clone());
    // **A launch names the scene**, the contract's, over anything the
    // arguments say; the first flight found the build falling back to the
    // first scene that assembles.
    let requested = launch.map(|l| l.scene.clone()).or(requested);
    let candidates: Vec<String> = match &requested {
        Some(name) => vec![name.to_ascii_lowercase()],
        None => assembly::mission_scenes(&resources),
    };

    let mut started = None;
    for scene in &candidates {
        let mut closure = assembly::closure_of(&resources, scene);
        if closure.is_empty() {
            continue;
        }
        // **The formation wou1scn1 names** (`RULE` 156, ADR 0330, both
        // presets; an older recording and `MERCS_SCENE_FORMATIONS=authored`
        // none, as authored).
        mercs_assets::groups::load_standard_formations(
            &mut closure,
            &resources,
            rules.scene_formations,
        );
        hooks.between();
        let mut group_assembly = mercs_assets::groups::assemble(&closure, |_| None);
        hooks.between();
        // **Every formation member where both builds put it** (R14, both
        // presets, `RULE` 64 placeholder; an older recording and
        // `MERCS_FORMATION_FRAME=before` keep the slot unconverted).
        group_assembly.formation_frame = rules.formation_frame;
        // **lut1scn1's trap on its bait, its sweep alone** (`RULE` 146, ADR
        // 0309, both presets; an older recording and
        // `MERCS_TRAP_MARKERS=windows` keep both Windows releases' markers,
        // 1,300 m east of it, and `full` the DOS release's whole effect).
        group_assembly.trap_markers = rules.trap_markers;
        // **sol1scn1's three champions in their caves** (`RULE` 154, ADR
        // 0328, both presets; an older recording and
        // `MERCS_ARENA_STARTS=titanium` the 16-bit archive's, the middle).
        group_assembly.arena_starts = rules.arena_starts;
        // **A Clan Jenner on the Jenner IIC's chassis** (`RULE` 155, ADR
        // 0329, both presets; an older recording and
        // `MERCS_CLAN_JENNER=isjenner` the Inner Sphere's, as authored).
        group_assembly.set_clan_jenner(rules.clan_jenner);
        if let Some((runtime, report)) = assembly::assemble_seats(
            bytes,
            &closure,
            &group_assembly,
            &catalog,
            stand_ins(rules),
            seats,
        ) {
            println!("scene {scene}: {} actors placed", report.actors_live);
            println!(
                "formation frame: {:?} (MERCS_FORMATION_FRAME=before for every slot unconverted, the misread before RULE 64)",
                rules.formation_frame
            );
            println!(
                "trap markers: {:?} (Dos: lut1scn1's Boom groups on the bait, the DOS release's, their nukes' 100 m sweep alone dealing damage, RULE 146; MERCS_TRAP_MARKERS=windows for both Windows releases' markers, 1,300 m east, the rule before; full for the DOS release's whole effect)",
                rules.trap_markers
            );
            println!(
                "arena starts: {:?} (Dos: sol1scn1's three champions each in its cave, as the DOS release and the 8-bit Titanium have them, RULE 154; MERCS_ARENA_STARTS=titanium for the 16-bit archive's, together in the middle, the rule before)",
                rules.arena_starts
            );
            println!(
                "clan jenner: {:?} (Iic: dom1scn1's Clan Mech on the Jenner IIC's chassis, RULE 155; MERCS_CLAN_JENNER=isjenner for the Inner Sphere's, as every release has it, the rule before)",
                rules.clan_jenner
            );
            println!(
                "scene formations: {:?} (Standard: wou1scn1's lance stands in the formation it names, which it does not load, RULE 156; MERCS_SCENE_FORMATIONS=authored for none, every mate on the player's own spot, as every release has it, the rule before)",
                rules.scene_formations
            );
            println!(
                "player Mech {} from configuration {}, group {}",
                report.player_chassis, report.player_configuration, report.player_group
            );
            // The loadout size, because it is real now and it varies: a Timber
            // Wolf carries ten and a light chassis three. **Not the names** — a
            // `WeaponClass` does not identify its record, since the clan and
            // Inner Sphere variants of forty of the sixty-six differ only in the
            // range fields, which live on the catalog entry rather than on the
            // class. Naming them wants the chassis to carry its catalog indices.
            println!(
                "player weapons: {}, guided in slots {:?}",
                runtime.pilots[0].mech.spec.weapons.len(),
                runtime.pilots[0]
                    .mech
                    .spec
                    .weapons
                    .iter()
                    .enumerate()
                    .filter(|(_, mount)| mount.class.guided)
                    .map(|(index, _)| index)
                    .collect::<Vec<_>>()
            );
            // **The mission's own world**, from the same closure the actors came
            // from and while that closure is still in hand. One decode of each
            // `POLY` resource, shared across every placement naming it. See
            // `mercs_app::world` for which resources in a closure are the world.
            // The world's corrections (N02, A5) ride on the flight's rules:
            // the realigned hull's volumes are a rule; see `world_repair`.
            hooks.between();
            let mut world = world::assemble_with(bytes, &closure, repairs);
            hooks.between();
            // **A standing turned box collides as it is drawn** (`RULE` 102,
            // ADR 0203): its own frame's box in both columns; an older
            // recording and `MERCS_TURNED_BOXES=world` keep both builds'
            // world box round it. A box a path task moves keeps its world
            // box under either.
            println!(
                "turned boxes: {:?}, {} measured in their own frame (MERCS_TURNED_BOXES=world for both builds' world box, the rule before RULE 102: a box turned off the world's axes stops shots and holds a Mech up over the axis-aligned box round it)",
                repairs.turned_boxes,
                world.turned_boxes.len()
            );
            // **The terrain sheets held over the floor are set down** (`RULE`
            // 108, `mercs_app::sheet_floats`): in both columns; an older
            // recording and `MERCS_SHEET_FLOATS=authored` keep the archive's
            // placing.
            println!(
                "sheet floats: {:?}, {} sheets set down onto their floor{} (MERCS_SHEET_FLOATS=authored for the archive's placing, the rule before RULE 108: a mountain whose foot hangs over the floor, up to 0.43 m)",
                repairs.sheet_floats,
                world.set_down.len(),
                match (
                    world.set_down.iter().map(|s| s.drop).min(),
                    world.set_down.iter().map(|s| s.drop).max()
                ) {
                    (Some(low), Some(high)) => format!(", by {low} to {high} cm"),
                    _ => String::new(),
                }
            );
            // **A slender box collides as it is drawn** (`RULE` 113, ADR
            // 0234): in both columns; an older recording and
            // `MERCS_SLENDER_BOXES=boxed` keep both builds' world box.
            println!(
                "slender boxes: {:?}, {} drawn as they are (MERCS_SLENDER_BOXES=boxed for both builds' world box, the rule before RULE 113: a thin sloped piece, mou1scn1's dish arms, stops shots and Mechs and holds a Mech up over the whole box round its slope)",
                repairs.slender_boxes,
                world.slender_boxes.len()
            );
            // **A sealed box collides as it is drawn** (`RULE` 120, ADR
            // 0242): in both columns; an older recording and
            // `MERCS_SEALED_BOXES=boxed` keep both builds' world box.
            println!(
                "sealed boxes: {:?}, {} drawn as they are (MERCS_SEALED_BOXES=boxed for both builds' world box, the rule before RULE 120: a piece whose drawn shells are sealed, a DropShip's dome on its legs, stops shots and Mechs and holds a Mech up over the whole box round it)",
                repairs.sealed_boxes,
                world.sealed_boxes.len()
            );
            // **A sealed box's floor lowered** (`RULE` 122, ADR 0244): in
            // both columns; an older recording and `MERCS_SEALED_BOXES=5000`
            // keep `RULE` 120's.
            println!(
                "sealed floor: {:?} (MERCS_SEALED_BOXES=5000 for the rule before RULE 122: a sealed piece is drawn only where its box holds 5,000 m2 of floor with nothing drawn over it, the DropShips and two mounds)",
                repairs.sealed_floor
            );
            // **An open box collides as it is drawn** (`RULE` 123, ADR
            // 0245): in both columns; an older recording and
            // `MERCS_OPEN_BOXES=boxed` keep both builds' world box.
            println!(
                "open boxes: {:?} (MERCS_OPEN_BOXES=boxed for both builds' world box, the rule before RULE 123: a piece with an opening in the air stops shots and Mechs and holds a Mech up over the whole box round it)",
                repairs.open_boxes
            );
            // **An open box's floor lowered** (`RULE` 131, ADR 0257): in
            // both columns; an older recording and `MERCS_OPEN_BOXES=2000`
            // keep `RULE` 123's.
            println!(
                "open floor: {:?} (MERCS_OPEN_BOXES=2000 for the rule before RULE 131: a piece with an opening is drawn only where its box holds 2,000 m2 of free floor, the tanks on legs; lowered takes gra1scn1's piers too)",
                repairs.open_floor
            );
            // What the client reports of the world as assembled: its
            // repairs, the target anchor, the sky's bindings.
            hooks.assembled(&world, repairs);
            // **The sprite tool's corner marks**, cleared before anything
            // binds or uploads an image (ADR 0042). Classic keeps them.
            if rules.presentation.corner_marks == mercs_campaign::ruleset::CornerMarks::Cleared {
                let cleared = mercs_app::corner_marks::clear(&mut world.images);
                println!("corner marks: {cleared} texels cleared");
            } else {
                println!("corner marks: kept, as the original draws them");
            }
            // The client's own preparation of the world (the markings'
            // images) and the flight's presentation switches.
            hooks.prepare(&mut world, rules);
            for resource in &world.resources {
                println!(
                    "world {}: {} placed, {} triangles{}",
                    resource.name,
                    resource.placed,
                    resource.triangles,
                    if resource.backdrop { " (backdrop)" } else { "" }
                );
            }
            println!(
                "world: {} solid triangles, {} backdrop, {} unresolved",
                world.triangles.len(),
                world.backdrop.len(),
                world.unresolved_geometry()
            );
            // **Where the two halves of a world actually sit**, which
            // nothing reported and the third campaign flight needed: the
            // owner saw the skydome's mountain ring standing over the
            // training ground rather than around it. The dome is a world
            // object drawn at its authored transform (pass 4 of
            // `frame-draw-reach.md` translates nothing), so whether it is
            // centred on the terrain is a measurement, not a guess.
            {
                let span = |triangles: &[mercs_render::raster::Triangle]| {
                    let mut low = [f32::INFINITY; 3];
                    let mut high = [f32::NEG_INFINITY; 3];
                    for triangle in triangles {
                        for position in &triangle.positions {
                            let point = [position.x, position.y, position.z];
                            for axis in 0..3 {
                                low[axis] = low[axis].min(point[axis]);
                                high[axis] = high[axis].max(point[axis]);
                            }
                        }
                    }
                    (low, high)
                };
                let report = |what: &str, triangles: &[mercs_render::raster::Triangle]| {
                    if triangles.is_empty() {
                        return;
                    }
                    let (low, high) = span(triangles);
                    println!(
                        "world {what}: x {:.0}..{:.0} y {:.0}..{:.0} z {:.0}..{:.0}, centre ({:.0}, {:.0}, {:.0})",
                        low[0],
                        high[0],
                        low[1],
                        high[1],
                        low[2],
                        high[2],
                        f32::midpoint(low[0], high[0]),
                        f32::midpoint(low[1], high[1]),
                        f32::midpoint(low[2], high[2]),
                    );
                };
                report("ground", &world.triangles);
                report("backdrop", &world.backdrop);
                if !world.backdrop.is_empty() {
                    println!(
                        "world backdrop: node at ({:.0}, {:.0}, {:.0}), re-centred on the camera each frame as 0x10055758 does",
                        world.backdrop_origin[0],
                        world.backdrop_origin[1],
                        world.backdrop_origin[2],
                    );
                }
            }
            // **The collision categories the scene places**, which is how
            // the frame's passes are told apart: `0x90` is the far
            // scenery's one node and `0xA0` is the cockpit's
            // (`docs/reverse-engineering/frame-draw-reach.md`, passes 5
            // and 7). A census rather than a guess about which of them a
            // mission actually carries.
            {
                let mut census: std::collections::BTreeMap<u8, usize> =
                    std::collections::BTreeMap::new();
                for category in world.placement_categories.values() {
                    *census.entry(*category).or_default() += 1;
                }
                let listed: Vec<String> = census
                    .iter()
                    .map(|(category, count)| format!("{category:#04x}x{count}"))
                    .collect();
                println!("world: placement categories {}", listed.join(" "));
            }
            // Per group index, the team its `STAR` record gives it: the
            // camouflage key, carried out for the actors' faces.
            let group_teams: Vec<Option<u32>> = group_assembly
                .groups
                .iter()
                .map(|group| group.team_identity)
                .collect();
            started = Some((runtime, report, world, scene.clone(), closure, group_teams));
            break;
        }
    }
    let Some((mut runtime, mut report, world, scene, closure, group_teams)) = started else {
        eprintln!("no scene in the archive assembled into a runnable mission");
        return None;
    };

    // **A campaign launch replaces the scene's player Mech with the
    // career's, and seats the lance**, in every scene that includes
    // `userstar`. See `campaign::apply_launch` and
    // `campaign::career_lance_reaches`.
    let mut lance_actors = Vec::new();
    if let Some(launch) = launch {
        if crate::launch::career_lance_reaches(&closure) {
            lance_actors = crate::launch::apply_launch(
                &mut runtime,
                &mut report,
                bytes,
                launch,
                rules.durability,
            );
            // **The hired aerotech pilot** (`RULE` 149, ADR 0321), beside
            // whatever lance there is.
            if rules.hired_fighter == mercs_sim::hired_fighter::HiredFighter::Flown {
                crate::launch::seat_aerotech(
                    &mut runtime,
                    &mut report,
                    bytes,
                    launch,
                    rules.durability,
                    rules.hired_model,
                );
                // What he does with no order (`RULE` 150, ADR 0322).
                if let Some(fighter) = &mut runtime.hired_fighter {
                    fighter.conduct = rules.hired_conduct;
                }
            }
            // Sections the career's Mechs lost before are lost from the
            // start, as the original's start-of-mission sweep has them.
            crate::launch::apply_designs(&mut runtime, &report, bytes, launch, rules.durability)?;
            runtime.settle_launch_damage();
        } else {
            println!(
                "launch: {scene} authors its own player roster and includes no userstar; \
                 the scene's own Mech and allies fly, as in the original"
            );
        }
    }
    Some(Started {
        runtime,
        report,
        world,
        scene,
        closure,
        group_teams,
        lance_actors,
        resources,
    })
}

/// **The effect models bound to the mission's registry**, from the same
/// closure the pool was bound from. The runtime's pool took its slots from
/// `effect_library(closure)` in `mercs_assets::mission_runtime`, so the same
/// walk here yields the same slot order, and slot `n` of the pool is slot
/// `n` of this table. The pool's radii come from it ([`configure`]); the
/// client draws with it.
pub fn bind_effects(
    bytes: &[u8],
    closure: &[(String, Vec<u8>)],
    world: &MissionWorld,
) -> mercs_app::effects::BoundEffects {
    let library = mercs_assets::effects::effect_library(closure);
    let models = mercs_app::effects::assemble(bytes, &library);
    let bound = mercs_app::effects::bind(&models, &world.bindings, &world.image_index);
    let tags: usize = bound.sprites.iter().map(Vec::len).sum();
    let imaged: usize = bound
        .sprites
        .iter()
        .flatten()
        .filter(|sprite| sprite.image(None).is_some())
        .count();
    let animated: usize = bound
        .sprites
        .iter()
        .flatten()
        .filter(|sprite| sprite.frames.len() > 1)
        .count();
    println!(
        "effects: {} slots over {} models, {imaged} of {tags} sprite tags imaged, {animated} animated, {} unresolved",
        bound.slots.len(),
        models.models.len(),
        models.unresolved_slots()
    );
    bound
}

/// **What [`configure`] hands back**: the pilot's controller, each
/// chassis's model, and what each chassis's sections throw.
pub struct Configured {
    pub controller: PlayerController,
    pub models: HashMap<String, ChassisModel>,
    pub throw_lists: HashMap<
        String,
        [Vec<mercs_assets::chassis_model::PartThrow>; mercs_sim::mech::SECTION_COUNT],
    >,
}

/// **Which throws carry a chassis's muzzles**, the eight locations' and the
/// aim node's (`mercs_sim::thrown_muzzles::MuzzleCarriers`): `RULE` 95's
/// second column reads them for a weapon's own muzzle, and `RULE` 97's
/// borrowed muzzles for its side pair's or the aim node's.
#[must_use]
pub fn carriers_of(model: &ChassisModel) -> mercs_sim::thrown_muzzles::MuzzleCarriers {
    mercs_sim::thrown_muzzles::carriers(model.muzzle_carriers(), model.aim_node_carriers())
}

/// **The chassis pilot `p` flies**: the player's for pilot 0 (whose name
/// a `--mech` swap or a net game's seat rewrites), the report's own for
/// every other, as the hit volumes take it (`mercs_app::geometry`).
fn pilot_chassis(report: &assembly::AssemblyReport, p: usize) -> &str {
    if p == 0 {
        &report.player_chassis
    } else {
        report
            .pilot_chassis
            .get(p)
            .unwrap_or(&report.player_chassis)
    }
}

/// **The flight's rules into the runtime**: the Mech `requested_mech`
/// names in the player's place, the lance seated, the controller made, the
/// hit volumes and muzzles measured, every rule's switch set, and each
/// chassis's throws, pivots and landing nodes.
#[allow(clippy::too_many_lines, clippy::too_many_arguments)]
pub fn configure(
    bytes: &[u8],
    runtime: &mut MissionRuntime,
    report: &mut assembly::AssemblyReport,
    closure: &[(String, Vec<u8>)],
    scene: &str,
    requested_mech: &Option<String>,
    rules: &FlightRules,
    effects: &mercs_app::effects::BoundEffects,
) -> Configured {
    let view_record = closure
        .iter()
        .find_map(|(_, resource)| mercs_formats::bwd::parse_view(resource));
    // **The swap is of the chassis as well as the loadout**, because the two are
    // one thing: the `MEK` carries the jump rating and the weapons, the `BWD`
    // carries the geometry the renderer draws and the fire origins every shot
    // leaves from. Overriding the Mech and leaving the reported chassis behind
    // would fly a Jenner that looks like a Timber Wolf and fires from its
    // shoulders.
    // The pool's debris mover lands a card on its underside, half the model's
    // radius below its origin, and only the assembled models know the radius.
    effects.give_radii_to(&mut runtime.effects);
    // **Who is standing in the lance, and in whose voice.** Assembly assigns
    // the authored voices already; this re-applies them after any `--mech`
    // substitution and honours the two flight levers. See `seat_lance`.
    seat_lance(runtime);
    if let Some(name) = &requested_mech {
        let roster = assembly::spawnable_mechs(bytes);
        // Either half of the pair names it. Where several pairs share a name the
        // most-spawned wins, which is the one the archive flies most often.
        let chosen = roster
            .iter()
            .filter(|m| m.configuration == *name || m.chassis == *name)
            .max_by_key(|m| m.spawns)
            .cloned()
            // **A configuration no spawn flies** (the NARC Stalker,
            // `stk01std`, for the owner's beacon lock; wave 5's M6) stands on
            // the chassis its three-letter key names, as a career's does
            // (`campaign::chassis_of`).
            .or_else(|| {
                let key: String = name.chars().take(3).collect();
                (name.len() > 3).then(|| assembly::SpawnableMech {
                    chassis: crate::launch::chassis_of(bytes, &key, name).to_ascii_lowercase(),
                    configuration: name.clone(),
                    display_name: format!("{name}, a configuration no spawn flies"),
                    tonnage: 0,
                    jump: 0,
                    spawns: 0,
                })
            });
        match chosen.as_ref() {
            Some(entry) => {
                match assembly::mech_from_pair(
                    bytes,
                    &entry.chassis,
                    &entry.configuration,
                    &catalog,
                    rules.durability,
                ) {
                    Some(mech) => {
                        println!(
                            "flying {} ({} on {}), {} tonnes, jump {}",
                            entry.display_name,
                            entry.configuration,
                            entry.chassis,
                            mech.spec.tonnage,
                            mech.spec.jump
                        );
                        if mech.spec.jump <= 0 {
                            println!("  note: this chassis authors no jump jets");
                        }
                        // The mission's placement, startup and arrival policy survive
                        // an instant-action loadout override just as a career launch.
                        let mut mech = mech;
                        crate::launch::inherit_mission_spawn(&mut mech, &runtime.pilots[0].mech);
                        crate::launch::take_player_difficulty(&mut mech, runtime);
                        runtime.pilots[0].mech = mech;
                        if let Some(index) = runtime.pilots[0].actor_index
                            && let Some(slot) = report.actor_chassis.get_mut(index)
                        {
                            slot.clone_from(&entry.chassis);
                        }
                        report.player_chassis.clone_from(&entry.chassis);
                        report.player_configuration.clone_from(&entry.configuration);
                    }
                    None => {
                        eprintln!("--mech {name}: the pair did not decode; flying the mission's")
                    }
                }
            }
            None => eprintln!("--mech {name}: no such Mech; --mechs lists them"),
        }
    }

    let controller = PlayerController::new(runtime.pilots[0].mech.spec.torso_pan_limit_degrees);

    // **Every actor's hit volume and every muzzle, measured from its own chassis**,
    // and the models decoded once each on the way. Until this the pool swept a
    // thirty-metre cube centred on an actor's feet, so a shot within fifteen metres
    // of anybody's ankles landed, and every shot in the world left the centre line
    // at one shared height. Both are the measurements the original keeps on its
    // scene nodes; the models come back because the renderer wants the same ones.
    // **The speech option**, `[0x1008B8A8] & 2`, which the original gives its
    // own setter and opens set. It decides whether a computer or lance line is
    // *heard* or *printed* — never both — so turning it off is how the message
    // bar carries the chatter. `MERCS_SPEECH=0` clears it.
    runtime.speech = crate::levers::var("MERCS_SPEECH").is_none_or(|value| value.trim() != "0");
    // **A one-shot path that ends in flight flies on** once it stops beyond
    // the `VIEW` far, this project's, so a fighter authored to fly out of
    // sight does not hang inside this client's wider draw reach.
    // `MERCS_PATH_END=classic` leaves it where it stops, as the original does.
    runtime.path_fly_on = crate::levers::var("MERCS_PATH_END")
        .is_none_or(|value| value.trim() != "classic")
        .then(|| {
            view_record
                .unwrap_or(mercs_formats::bwd::ViewRecord::STATIC)
                .far as f32
        });
    // **Engaging the autopilot opens the throttle**, this project's; the
    // original leaves it to the pilot. `MERCS_AUTOPILOT_THROTTLE=classic`
    // keeps the original.
    runtime.autopilot_throttles_up = crate::levers::var("MERCS_AUTOPILOT_THROTTLE")
        .is_none_or(|value| value.trim() != "classic");
    // **Where a chassis's root stands over its origin** (`RULE` 106, ADR
    // 0213), before the models are measured: both columns move the
    // DropShip emplacement's root onto its origin, so its hull, its volume
    // and its muzzles stand where it is spawned, marked and locked; an
    // older recording and `MERCS_CHASSIS_ROOTS=authored` keep the archive's.
    runtime.chassis_roots = rules.chassis_roots;
    println!(
        "chassis roots: {:?} (MERCS_CHASSIS_ROOTS=authored for the archive's, the rule before RULE 106: the DropShip emplacement of out3scn1 and out4scn1 stands 93 m from its own origin)",
        rules.chassis_roots
    );
    // **What a rule-taken AI state entry does** (`RULE` 107, ADR 0214): both
    // columns take both builds' entry, which clears an actor's saved
    // excursion and expands the selector `0x2100` to its group's home; an
    // older recording and `MERCS_AI_ENTRY=held` keep the entry before.
    runtime.state_entry = rules.state_entry;
    println!(
        "AI state entry: {:?} (MERCS_AI_ENTRY=held for the rule before RULE 107: a saved excursion kept across a rule's entry, so an order could be refused for good, and the selector 0x2100 naming nothing: myb1scn1's escort stood after its first fight)",
        rules.state_entry
    );
    // **Where a rule that names the group's leader sends an actor** (`RULE`
    // 151, ADR 0323): in the player's group, to the player; an older
    // recording and `MERCS_LEADER_SELECTOR=slot` keep the raw word, which
    // reads as world slot 1.
    runtime.leader_selector = rules.leader_selector;
    let models = measure_actors(bytes, runtime, report);
    // **Mechs pass through the nuke markers** (the owner's correction, both
    // presets; `MERCS_NUKE_MARKERS=solid` and a recording before `RULE` 20
    // keep them solid). `measure_actors` has just named them.
    runtime.nuke_markers_pass_through = rules.nuke_markers_pass_through;
    if runtime.nuke_markers.contains(&true) {
        println!(
            "nuke markers: {} placed, {} (MERCS_NUKE_MARKERS=solid for the original's sweep)",
            runtime.nuke_markers.iter().filter(|m| **m).count(),
            if rules.nuke_markers_pass_through {
                "passed through"
            } else {
                "solid"
            }
        );
    }
    // **The missiles steer as the original's** (both presets, `RULE` 24;
    // `MERCS_MISSILE_AIM=sphere` and an older recording steer at the
    // sphere's centre, `strike` makes the arrival a hit).
    runtime.missile_aim = rules.missile_aim;
    println!(
        "missiles: {:?} (MERCS_MISSILE_AIM=sphere for the sphere's centre, strike for an arrival that strikes)",
        rules.missile_aim
    );
    // **A section a loadout authors empty stands until struck** (A7, both
    // presets, `RULE` 27; `MERCS_EMPTY_SECTIONS=lost` and an older
    // recording lose it on the first tick).
    runtime.empty_sections = rules.empty_sections;
    println!(
        "empty sections: {:?} (MERCS_EMPTY_SECTIONS=lost for the rule before RULE 27)",
        rules.empty_sections
    );
    // **A disable objective on a lost leg** (A8, Enhanced, `RULE` 28;
    // Classic, `MERCS_DISABLE_ON_LEG=deadline` and an older recording keep
    // the original's, a missed leg's deadline).
    runtime.disable_on_leg = rules.disable_on_leg;
    println!(
        "disable objectives: {:?} (MERCS_DISABLE_ON_LEG=deadline for the original's, a missed leg's deadline)",
        rules.disable_on_leg
    );
    // **The AI over the relief** (R8, Enhanced, `RULE` 29; Classic,
    // `MERCS_RELIEF_AI=recovered` and an older recording keep the recovered
    // rules).
    runtime.relief_ai.rule = rules.relief_ai;
    println!(
        "relief AI: {:?} (MERCS_RELIEF_AI=recovered for the original's: a crest holds an attacking actor's fire as long as its manoeuvre lasts)",
        rules.relief_ai
    );
    // **The AI's avoidance probe** (L10, Enhanced, `RULE` 37;
    // Classic, `MERCS_AI_PROBE=level` and an older recording keep the
    // recovered level probe).
    runtime.relief_ai.probe = rules.ai_probe;
    println!(
        "AI probe: {:?} (MERCS_AI_PROBE=level for the original's: level from an actor's feet, so a wall up a slope is never probed)",
        rules.ai_probe
    );
    // **The AI steers round an obstacle at speed** (R10, Enhanced, `RULE`
    // 50 placeholder; Classic, `MERCS_AI_STEERING=recovered` and an older
    // recording keep the recovered pass).
    runtime.relief_ai.steering = rules.ai_steering;
    println!(
        "AI steering: {:?} (MERCS_AI_STEERING=recovered for the original's: a quarter throttle while the way ahead is blocked, the steering handed back at the goal as soon as it clears)",
        rules.ai_steering
    );
    // **The recovered pass takes an obstacle's clear side** (R11, both
    // presets, `RULE` 54 placeholder; an older recording and the lever keep
    // both builds' turn toward its centre).
    runtime.relief_ai.obstacle_side = rules.obstacle_side;
    println!(
        "AI side: {:?} (MERCS_AI_SIDE=centre for both builds' turn toward a new obstacle's centre, the rules before RULE 54)",
        rules.obstacle_side
    );
    // **What the world's collision takes** (W15, both presets, `RULE` 55
    // placeholder; an older recording and `MERCS_WORLD_COLLISION=before`
    // keep this project's earlier rule).
    runtime.world_collision = rules.world_collision;
    println!(
        "world collision: {:?} (MERCS_WORLD_COLLISION=before for this project's earlier rule: a destroyed static still swept and stood on, an overhang stood on)",
        rules.world_collision
    );
    // **The recovered pass holds its course while the goal is blocked** (R11's follow-up,
    // both presets, `RULE` 56 placeholder; an older recording and the lever
    // keep both builds' hand-back).
    runtime.relief_ai.hold = rules.ai_hold;
    println!(
        "AI hold: {:?} (MERCS_AI_HOLD=handed for both builds' hand-back to the pursuit as soon as the way ahead clears, the rules before RULE 56)",
        rules.ai_hold
    );
    // **And probes past a short actor's size** (R11's second follow-up, both
    // presets, `RULE` 57 placeholder; an older recording and the lever keep
    // every probe from the actor's centre).
    runtime.relief_ai.reach = rules.ai_reach;
    println!(
        "AI reach: {:?} (MERCS_AI_REACH=centre for both builds' probe from every actor's centre, the rules before RULE 57)",
        rules.ai_reach
    );
    // **A splash's heat unread** (D9, both presets, `RULE` 59 placeholder;
    // an older recording and the lever keep the flamer's fire heating the
    // Mech it rides).
    runtime.splash_heat = rules.splash_heat;
    println!(
        "splash heat: {:?} (MERCS_SPLASH_HEAT=delivered for the rules before RULE 59: every fire a flamer or an inferno set heats the Mech it rides)",
        rules.splash_heat
    );
    // **A flamer or a PPC brings a Mech's heat no higher than 90** (D10, the
    // PPCs D10b's, both presets, `RULE` 65 placeholder; an older recording
    // and the lever keep every flamer's and PPC's hit whole).
    runtime.flamer_heat.cap = rules.flamer_heat_cap;
    println!(
        "flamer heat cap: {:?}, the flamers' and the PPCs' (MERCS_FLAMER_HEAT_CAP=off or MERCS_TARGET_HEAT_CAP=off for the rules before RULE 65: every flamer's and PPC's hit whole at any heat)",
        rules.flamer_heat_cap
    );
    // **A mission record that bound no target answered on its first
    // evaluation** (G13, both presets, `RULE` 61 placeholder; an older
    // recording and the lever keep it pending): spa3's and bet3's endings.
    runtime.unbound_targets = rules.unbound_targets;
    println!(
        "unbound targets: {:?} (MERCS_UNBOUND_TARGETS=pending for a record that bound nothing kept pending, the rules before RULE 61)",
        rules.unbound_targets
    );
    // **And the records bound under another key** (G13's correction, both
    // presets): mcc7's "Do not destroy POW Barracks" to the camp it places.
    let rebound = mercs_sim::unbound_targets::rebind(runtime, scene, &report.registrations);
    if !rebound.is_empty() {
        println!(
            "unbound targets: {} record(s) bound under another key {:?}",
            rebound.len(),
            rebound
                .iter()
                .map(|r| format!("group {} record {}", r.group, r.record))
                .collect::<Vec<_>>()
        );
    }
    // **The bindings corrected at the owner's word** (G14, both presets; a
    // lever only): dom1's "inspect the Leader", mcc4's POW Barracks.
    let corrections = crate::levers::binding_corrections_from(crate::levers::var);
    let corrected =
        mercs_sim::unbound_targets::correct(runtime, scene, &report.registrations, corrections);
    println!(
        "binding corrections: {corrections:?}, {} record(s) here bound {:?} (MERCS_BINDING_CORRECTIONS=authored binds the tables as both builds)",
        corrected.len(),
        corrected
            .iter()
            .map(|r| format!("group {} record {}", r.group, r.record))
            .collect::<Vec<_>>()
    );
    // **The flying craft** (R13, both presets, `RULE` 63 placeholder; an
    // older recording and the levers keep the rules before).
    runtime.craft_climb = rules.craft_climb;
    runtime.craft_patrol = rules.craft_patrol;
    runtime.craft_course = rules.craft_course;
    // The smoke from behind the engines (R18, both presets, `RULE` 70
    // placeholder; an older recording and the lever keep it at the nose).
    runtime.craft_trail = rules.craft_trail;
    println!(
        "flying craft: climb {:?}, waiting {:?}, course {:?}, smoke {:?} (MERCS_CRAFT_CLIMB=update, MERCS_CRAFT_PATROL=held, MERCS_CRAFT_COURSE=cached for the rules before RULE 63; MERCS_CRAFT_PATROL=aerodynes before RULE 70's clear ring; MERCS_CRAFT_PATROL=clear before RULE 73's climb out; MERCS_CRAFT_TRAIL=nose before RULE 70)",
        rules.craft_climb, rules.craft_patrol, rules.craft_course, rules.craft_trail
    );
    // **The pair test at the origins, the drawn flyers and the thrown head**
    // (V9, both presets, `RULE` 30 placeholder; an older recording and the
    // levers keep this project's earlier rules).
    runtime.pair_frame = rules.pair_frame;
    runtime.flyer_class = rules.flyer_class;
    runtime.head_throw = rules.head_throw;
    println!(
        "actor pair frame: {:?}, flyer class: {:?}, head kill: {:?} (MERCS_PAIR_FRAME=positions, MERCS_FLYER_CLASS=rest, MERCS_HEAD_THROW=kept for the rules before RULE 30)",
        rules.pair_frame, rules.flyer_class, rules.head_throw
    );
    // **A flyer killed in the air falls, and a Mech off a cliff's top falls
    // by gravity** (V10, both presets, `RULE` 32 placeholder; an older
    // recording and the levers keep the wreck hovering and the band on the
    // face).
    runtime.flyer_wrecks = rules.flyer_wrecks;
    runtime.walk_off = rules.walk_off;
    println!(
        "flyer wrecks: {:?}, walk-off: {:?} (MERCS_FLYER_WRECKS=hover, MERCS_WALK_OFF=follow for the rules before RULE 32)",
        rules.flyer_wrecks, rules.walk_off
    );
    // **A splash measures from the origin, and a wreck's fire follows it**
    // (V11, both presets, `RULE` 36 placeholder; an older recording and the
    // levers keep this project's rules before).
    runtime.splash_centre = rules.splash_centre;
    runtime.wreck_burn = rules.wreck_burn;
    println!(
        "splash centre: {:?}, wreck burn: {:?} (MERCS_SPLASH_CENTRE=position, MERCS_WRECK_BURN=at-death for the rules before RULE 36)",
        rules.splash_centre, rules.wreck_burn
    );
    // **The path tasks' corrections** (G8, both presets, `RULE` 38
    // placeholder; an older recording and `MERCS_PATH_REPAIRS=before` keep
    // the rules before).
    runtime.path_repairs = rules.path_repairs;
    println!(
        "path tasks: {:?} (MERCS_PATH_REPAIRS=before for the rules before RULE 38: a steep climb not a number, the fly-on in the authored frame, spa2's cages carrying their Mechs up)",
        rules.path_repairs
    );
    // **A splash reaches by the effect model's stored sphere, and a landing
    // is credited to the last to damage the Mech** (D7, both presets; the
    // sphere `RULE` 40 placeholder, the credit a lever only).
    runtime.effects.splash_sphere = rules.splash_sphere;
    runtime.landing_credit = crate::levers::landing_credit_from(crate::levers::var);
    println!(
        "splash sphere: {:?}, landing credit: {:?} (MERCS_SPLASH_SPHERE=origin for the rules before RULE 40; MERCS_LANDING_CREDIT=player for both builds' rule)",
        rules.splash_sphere, runtime.landing_credit
    );
    // **A wreck's blast credited to its killer, a wall's kill to the last to
    // damage the Mech** (D8, both presets; levers only, no `RULE` byte).
    runtime.blast_credit = crate::levers::blast_credit_from(crate::levers::var);
    runtime.collision_credit = crate::levers::collision_credit_from(crate::levers::var);
    println!(
        "blast credit: {:?}, collision credit: {:?} (MERCS_BLAST_CREDIT=wreck for the rule before; MERCS_COLLISION_CREDIT=nobody for both builds' rule)",
        runtime.blast_credit, runtime.collision_credit
    );
    // **An ammunition explosion credited to the blow that set it off** (G12,
    // both presets; a lever only, no `RULE` byte).
    runtime.ammunition_credit = crate::levers::ammunition_credit_from(crate::levers::var);
    println!(
        "ammunition credit: {:?} (MERCS_AMMUNITION_CREDIT=victim for the rule before: the exploding Mech's own)",
        runtime.ammunition_credit
    );
    // **The AI on the map's gravity, and spa2's drop finished** (G9, both
    // presets, `RULE` 43 placeholder; an older recording and the levers
    // keep the rules before).
    runtime.actor_gravity = rules.actor_gravity;
    runtime.spa2_repairs = rules.spa2_repairs;
    println!(
        "actor gravity: {:?}, spa2: {:?} (MERCS_ACTOR_GRAVITY=standard, MERCS_SPA2_REPAIRS=before for the rules before RULE 43: every AI actor on 1.0, spa2's Merc Mechs hidden for the mission and its carrier leaving at its authored speed)",
        rules.actor_gravity, rules.spa2_repairs
    );
    // **Spawns set on their ground** (G10, both presets, `RULE` 46
    // placeholder; an older recording and the lever keep both builds' drop).
    runtime.spawn_drop = rules.spawn_drop;
    println!(
        "spawn drop: {:?} (MERCS_SPAWN_DROP=fall for both builds' drop, the rules before RULE 46: an actor its marker puts above its ground falls from the first tick)",
        rules.spawn_drop
    );
    // **A start inside a building, beside it** (R11, both presets, `RULE` 54
    // placeholder; an older recording and the lever keep the authored start
    // and the push out through a wall).
    runtime.spawn_placement = rules.spawn_placement;
    println!(
        "spawn placement: {:?} (MERCS_SPAWN_PLACEMENT=authored for both builds' start, inside a building where its marker puts it)",
        rules.spawn_placement
    );
    // **A start inside any geometry, clear of it** (R12, both presets,
    // `RULE` 60 placeholder; an older recording and
    // `MERCS_SPAWN_PLACEMENT=beside` keep R11's start beside a building
    // alone).
    runtime.spawn_clear = rules.spawn_clear;
    println!(
        "spawn clear: {:?} (MERCS_SPAWN_PLACEMENT=beside for R11's start beside a building alone, the rule before RULE 60; MERCS_FIGHTER_START=authored for a fighter inside scenery where its marker puts it, the rule before RULE 76)",
        rules.spawn_clear
    );
    // **An AI jump kept from a gap it cannot turn in** (R12's follow-up,
    // both presets, `RULE` 62 placeholder; an older recording and the lever
    // keep both builds' push anywhere), **by the cheap test** (R15, `RULE`
    // 66 placeholder; a recording at 62 to 65 and the lever keep the
    // forecast).
    runtime.jump_landing = rules.jump_landing;
    println!(
        "AI jump landing: {:?} (MERCS_AI_JUMP=exact for R12's forecast, the rule from RULE 62 to 66; anywhere for both builds' jet pushing it anywhere, the rule before RULE 62)",
        rules.jump_landing
    );
    // **bet2's friendly tank on its way as its orders send it, its armour
    // twenty times** (R15, R15r, both presets, `RULE` 66 placeholder; an
    // older recording and the levers keep it held in its fight on its own
    // armour).
    let scaled = mercs_sim::bet2_tank::apply(runtime, scene, rules.tank_armour, rules.tank_drive);
    println!(
        "bet2 tank: drive {:?}, armour {:?}, armour multiplied for AI {:?}, ordered group {:?} (MERCS_TANK_DRIVE=held and MERCS_TANK_ARMOUR=authored for both builds', the rules before RULE 66)",
        rules.tank_drive, rules.tank_armour, scaled, runtime.tank_drive_group
    );
    // **bet2's three LBTs never flee** (R15t, both presets, `RULE` 72
    // placeholder; an older recording and the lever keep both builds'
    // withdrawal once none of their weapons can fire).
    let staying = mercs_sim::bet2_lbts::apply(runtime, scene, rules.lbt_flee);
    println!(
        "bet2 lbts: flee {:?}, the group that never flees {staying:?} (MERCS_LBT_FLEE=authored for both builds' withdrawal once none of their weapons can fire, the rule before RULE 72)",
        rules.lbt_flee
    );
    // **spa3's cave at the ground maps' pace** (R17, both presets, `RULE`
    // 69 placeholder; an older recording and the lever keep both builds'
    // pace, every actor's movement over the station's 0.3 g).
    runtime.pace_gravity = rules.spa3_pace.pace_gravity(scene, runtime.gravity);
    println!(
        "spa3 pace: {:?}, movement over {:?} g (MERCS_SPA3_PACE=original for both builds' pace, the rule before RULE 69: every actor's movement over the map's gravity)",
        rules.spa3_pace,
        runtime.pace_gravity.map(|g| g.multiplier())
    );
    // **The player attacks what his shot strikes or he touches** (R19, both
    // builds' rule in both presets, `RULE` 71 placeholder; an older
    // recording and the lever keep the stand-in's reticle).
    runtime.player_attack = rules.player_attack;
    println!(
        "player attack: {:?} (MERCS_PLAYER_ATTACK=aimed for the stand-in before RULE 71: the hostile under the reticle on a tick he fired)",
        rules.player_attack
    );
    // **Debris thrown and falling at the map's gravity** (R17b, both
    // builds' rule in both presets, `RULE` 74 placeholder; an older
    // recording and the lever keep the 1 g throw on every map).
    runtime
        .effects
        .set_debris_gravity(rules.debris_gravity, runtime.gravity);
    println!(
        "debris gravity: {:?}, movers at multiplier {} (MERCS_DEBRIS_GRAVITY=one for the rule before RULE 74: every card thrown and dropped as at 1 g, its mover dropped with its slot)",
        rules.debris_gravity,
        runtime.effects.debris_gravity().1.multiplier()
    );
    // **The state entry's two other writes of the order flags** (R19s, both
    // builds' in both presets, `RULE` 77 placeholder; an older recording
    // and the lever keep neither).
    runtime.entry_flags = rules.entry_flags;
    println!(
        "entry flags: {:?} (MERCS_ENTRY_FLAGS=before for the rule before RULE 77: neither dead's latch nor the player's group's mask)",
        rules.entry_flags
    );
    // **A rising debris card bounces off a roof** (R17c, the owner's departure
    // in both presets, `RULE` 78 placeholder; an older recording and the
    // lever let it rise through, as both builds).
    runtime.effects.set_debris_roof(rules.debris_roof);
    println!(
        "debris roof: {:?} (MERCS_DEBRIS_ROOF=through for both builds' rule before RULE 78: a card, a thrown part or a wreck's piece rising through anything above it)",
        rules.debris_roof
    );
    // **Whose stream the trail clouds draw from** (`RULE` 84, ADR 0111): the
    // simulation's in both presets, the presentation's in a net game.
    runtime.effects.set_cosmetic_draws(rules.cosmetic_draws);
    println!(
        "cosmetic draws: {:?} (RULE 84: a net game's trail clouds draw from the presentation's own stream, and a pool with no viewer places none; no lever)",
        rules.cosmetic_draws
    );
    // **Whether a jump leaves a rising slope** (`RULE` 89, ADR 0124): the
    // climb in both presets, the original's snap for an older recording.
    runtime.jump_lift = rules.jump_lift;
    println!(
        "jump lift: {:?} (RULE 89: a lifting jet's climb survives the ground snap, so a jump up a slope leaves it; Recovered for a recording before 89; no lever)",
        rules.jump_lift
    );
    // **Whether a slow walk-off is pushed out from the wall** (`RULE` 93,
    // ADR 0128): Enhanced's push; Classic, an older recording and
    // `MERCS_WALKOFF_PUSH=recovered` keep the original's drop.
    runtime.walkoff_push = rules.walkoff_push;
    println!(
        "walk-off push: {:?} (MERCS_WALKOFF_PUSH=recovered for the original's drop, the rule before RULE 93: a slow walk-off falls down the face it left)",
        rules.walkoff_push
    );
    // **Whether a missed missile lets go** (`RULE` 94, ADR 0163):
    // Enhanced's let-go; Classic, an older recording and
    // `MERCS_MISSILE_LET_GO=crawl` keep the original's crawl.
    runtime.missile_let_go = rules.missile_let_go;
    println!(
        "missile let-go: {:?} (MERCS_MISSILE_LET_GO=crawl for the original's crawl, the rule before RULE 94: a missile that passes its target turns round and hangs)",
        rules.missile_let_go
    );
    // **How a body hit picks its torso** (`RULE` 95, ADR 0167): the
    // original's draw off the shared stream in both presets; an older
    // recording and `MERCS_TORSO_DRAW=salted` keep the roll from the tick.
    runtime.torso_draw = rules.torso_draw;
    println!(
        "torso draw: {:?} (MERCS_TORSO_DRAW=salted for the roll from the tick, the rule before RULE 95: steady fire lands a body hit on one torso)",
        rules.torso_draw
    );
    // **A weapon whose muzzle hangs under a thrown part** (`RULE` 95's
    // second column, ADR 0167): destroyed with the part in both presets;
    // an older recording and `MERCS_THROWN_MUZZLES=fire` keep both builds'
    // rule, the weapon firing on from where the part was.
    runtime.thrown_muzzles = rules.thrown_muzzles;
    println!(
        "thrown muzzles: {:?} (MERCS_THROWN_MUZZLES=fire for both builds' rule, the one before RULE 95's second column: a weapon whose muzzle another section throws fires on)",
        rules.thrown_muzzles
    );
    // **A weapon with no muzzle of its own** (`RULE` 97, ADR 0177): its side
    // pair's muzzle, else the aim node, in both presets; an older recording
    // and `MERCS_MISSING_MUZZLES=stand-in` keep the stand-in height.
    runtime.missing_muzzles = rules.missing_muzzles;
    println!(
        "missing muzzles: {:?} (MERCS_MISSING_MUZZLES=stand-in for the stand-in height, the rule before RULE 97: a weapon in a location its chassis authors no muzzle for fires from 800 units over its actor)",
        rules.missing_muzzles
    );
    // **Where a weapon is mounted** (`RULE` 98, ADR 0178): both builds'
    // `MEK` join, the last location holding its code and a leg weapon as
    // its side torso, so it fires from that location's muzzle, in both
    // presets; an older recording and `MERCS_MEK_JOIN=first` keep the first
    // match.
    runtime.mek_join = rules.mek_join;
    println!(
        "MEK join: {:?} (MERCS_MEK_JOIN=first for the first match, the rule before RULE 98: a weapon whose code two locations hold is mounted in the first, a leg weapon in its leg)",
        rules.mek_join
    );
    // **The drive feels the slope it walks on** (`RULE` 99, ADR 0174):
    // gravity's pull along the heading's slope past the map's limit
    // (`runtime.slope_limit`, set where the mission is assembled), fought by
    // the drive, in both presets; an older recording and
    // `MERCS_SLOPE_PULL=level` walk level.
    runtime.slope_pull = rules.slope_pull;
    println!(
        "slope pull: {:?} (MERCS_SLOPE_PULL=level for no pull, the rule before RULE 99: a Mech keeps its speed up and down a slope)",
        rules.slope_pull
    );
    // **Whether a guided missile leads its target** (`RULE` 100, ADR 0199):
    // Enhanced's lead, every guided shot steering at where the actor it
    // carries will be when it arrives; Classic, an older recording and
    // `MERCS_MISSILE_LEAD=pursuit` keep the original's pursuit.
    runtime.missile_lead = rules.missile_lead;
    println!(
        "missile lead: {:?} (MERCS_MISSILE_LEAD=pursuit for the original's pursuit, the rule before RULE 100: a locked missile steers at where its target is and passes behind one crossing its line)",
        rules.missile_lead
    );
    // **Whose bursts the spawner's crowd counts for the splash** (`RULE`
    // 101, ADR 0204): Enhanced's each launcher's own, so launchers fired
    // together add up with the picture the original's; Classic, an older
    // recording and `MERCS_SPLASH_CROWD=shared` keep the original's one
    // crowd.
    runtime.splash_crowd = rules.splash_crowd;
    println!(
        "splash crowd: {:?} (MERCS_SPLASH_CROWD=shared for the original's one crowd, the rule before RULE 101: a fourth burst within 5 m is refused whoever fired it, so launchers fired together splash less than their sum)",
        rules.splash_crowd
    );
    // **What a shot under the floor plane meets where nothing is in the
    // support's band** (`RULE` 104, ADR 0210): Enhanced's the relief's own
    // height under it, so a shot over a relief basin more than 10 m deep
    // flies on; Classic, an older recording and `MERCS_SHOT_GROUND=plane`
    // keep both builds' plane at `y = 0`.
    runtime.shot_ground = rules.shot_ground;
    println!(
        "shot ground: {:?} (MERCS_SHOT_GROUND=plane for both builds' floor plane, the rule before RULE 104: a shot under y = 0 with nothing within 10 m of it strikes the plane, so one fired from a relief basin more than 10 m deep bursts at the tubes)",
        rules.shot_ground
    );
    // **What an actor's ground is where nothing is in the support's band
    // of it** (`RULE` 105, ADR 0212): Enhanced's the relief's own height
    // under it, so an actor in the air over a relief basin more than 9 m
    // deep falls to the relief; Classic, an older recording and
    // `MERCS_ACTOR_GROUND=plane` keep both builds' plane at `y = 0`.
    runtime.actor_ground = rules.actor_ground;
    println!(
        "actor ground: {:?} (MERCS_ACTOR_GROUND=plane for both builds' floor plane, the rule before RULE 105: an actor with nothing within 10 m under it stands on y = 0, so one coming down over a relief basin more than 9 m deep is caught on the plane over it)",
        rules.actor_ground
    );
    // **Where a height-pinned actor and an emplacement rest** (`RULE` 110,
    // ADR 0221): Enhanced's a pinned actor (raw classes 2 and 8) on the
    // plane and an emplacement set on its surface at the start; Classic, an
    // older recording and `MERCS_ACTOR_REST=before` keep both builds'.
    runtime.actor_rest = rules.actor_rest;
    println!(
        "actor rest: {:?} (MERCS_ACTOR_REST=before for both builds', the rule before RULE 110: a flyer over a relief basin left unsupported, an emplacement at its marker's height)",
        rules.actor_rest
    );
    // **How sharply a guided missile turns** (`RULE` 111, ADR 0226):
    // Enhanced's seeker pull scaled down on every guided shot but a
    // Streak's; Classic, an older recording and
    // `MERCS_MISSILE_AGILITY=recovered` keep both builds' seeker.
    runtime.missile_agility = rules.missile_agility;
    println!(
        "missile agility: {:?} (MERCS_MISSILE_AGILITY=recovered for both builds' seeker, the rule before RULE 111: a guided missile turns onto its target hard enough that no jump jet jukes it)",
        rules.missile_agility
    );
    // **The anti-missile system** (`RULE` 112, ADR 0227): both builds'
    // interceptor in Classic, Enhanced's odds in Enhanced; an older
    // recording and `MERCS_AMS=absent` fire an AMS as a gun that stops
    // nothing.
    runtime.anti_missile = rules.anti_missile;
    println!(
        "anti-missile system: {:?} (MERCS_AMS=absent for the rule before RULE 112: an AMS fired as a gun that stops nothing; recovered for both builds' odds, tuned for Enhanced's)",
        rules.anti_missile
    );
    // **Every mounted weapon paced** (the owner's departure in Enhanced's
    // column only, `RULE` 81 placeholder, rebalanced from `RULE` 96, ADR
    // 0176, ranged from `RULE` 103, ADR 0205; a recording made at 96 to 102
    // and `MERCS_WEAPON_PACE=rebalanced` keep the balance pass alone, one
    // made at 81 to 95 and `MERCS_WEAPON_PACE=retimed` the retiming;
    // Classic, an older recording and `MERCS_WEAPON_PACE=recovered` keep the
    // records as recovered): the
    // player's Mech and each AI actor's, lance mates and vehicles among them,
    // here after the launch has seated them all.
    runtime.set_weapon_pace(rules.weapon_pace);
    // A snapshot pinned by ADDONS for the lifetime of the process.
    // Every seat, prediction copy and AI gets the same variant, after
    // stock balance. Recovered records in Classic remain immutable.
    if rules.weapon_pace == mercs_sim::weapons::WeaponPace::Ranged
        && let Some(beam) = mercs_addons::active().ok().and_then(|a| a.beam())
    {
        for mech in runtime
            .pilots
            .iter_mut()
            .map(|p| &mut p.mech)
            .chain(runtime.ai.iter_mut().map(|a| &mut a.mech))
        {
            beam_mech(mech, beam);
        }
        println!(
            "Custom ADDONS: {} replaces MLAS ({} points, {} heat, {} ticks)",
            beam.name, beam.points, beam.heat, beam.cooldown
        );
    }
    println!(
        "weapon pace: {:?} (MERCS_WEAPON_PACE=rebalanced for the rule before RULE 103's range pass: the LRMs and SRMs on MechWarrior 5's cycles, the PPCs at 15 a bolt; retimed for the rule before RULE 96's balance pass; recovered for the records as recovered, the rule before RULE 81: Gauss and PPC at their own speed, the autocannons at their own cycle)",
        rules.weapon_pace
    );
    // **The jump gate a Mech's alone** (G11, both presets, `RULE` 49
    // placeholder; an older recording and the lever ask it of every class).
    runtime.manoeuvre_gate = rules.manoeuvre_gate;
    println!(
        "manoeuvre gate: {:?} (MERCS_MANOEUVRE_GATE=every for the rule before RULE 49: an aircraft attacking a static object took manoeuvre 0 and circled it in the unstick)",
        rules.manoeuvre_gate
    );
    // **A pilot's MASC** (`RULE` 147 and 148, ADRs 0319 and 0320: the
    // original's in Classic, MechWarrior Online's in Enhanced, an older
    // recording none): the runtime seats it on a pilot's Mech built with the
    // equipment.
    runtime.masc = rules.masc;
    println!(
        "MASC: {:?} (Online: MechWarrior Online's, a steady boost and a gauge that costs the legs, Enhanced's from RULE 148; Original: the original's, Classic's from RULE 148; Absent: the equipment does nothing, before RULE 147; MERCS_MASC=online|original|off)",
        rules.masc
    );
    // **An order that waits for a lost DropShip** (`RULE` 152, ADR 0324,
    // Enhanced's column; Classic and an older recording wait).
    runtime.craft_arrivals = rules.craft_arrivals;
    println!(
        "craft arrivals: {:?} (Granted: an order that waits for a DropShip to arrive goes on when a lost one would have, RULE 152; Awaited: it waits for good, Classic's and before RULE 152; MERCS_CRAFT_ARRIVALS=awaited|granted)",
        rules.craft_arrivals
    );
    // **A craft without its engines** (`RULE` 153, ADR 0325, Enhanced's
    // column; Classic's and an older recording's hovers).
    runtime.engine_loss = rules.engine_loss;
    println!(
        "engine loss: {:?} (Crashes: a fighter or a helicopter without its engines falls and is destroyed where it lands, in an atmosphere, RULE 153; Hovers: it hangs where it lost them, Classic's and before RULE 153; MERCS_ENGINE_LOSS=hovers|crashes)",
        rules.engine_loss
    );
    // **An AI ground actor that gets nowhere** (`RULE` 157, ADR 0331,
    // Enhanced's column; Classic's and an older recording's presses on).
    runtime.way_out = rules.way_out;
    println!(
        "way out: {:?} (BacksOff: an AI ground actor that drives and gets nowhere backs off and goes round, RULE 157; Presses: it presses on, Classic's and before RULE 157; MERCS_WAY_OUT=presses|backs-off)",
        rules.way_out
    );
    // **The held Mechs near one that is hit wake with it** (`RULE` 158, ADR
    // 0334, Enhanced's column), on the missions it is for.
    runtime.wake_together = if mercs_sim::wake_together::wakes_in(scene) {
        rules.wake_together
    } else {
        mercs_sim::wake_together::WakeTogether::Alone
    };
    println!(
        "waking: {:?} on {scene} (Together: a held Mech the player's side hits wakes the held ones within 600 m of it, RULE 158, the Luthien missions; Alone: each for itself, Classic's and before RULE 158; MERCS_WAKE_TOGETHER=alone|together)",
        runtime.wake_together
    );
    // **A Mech woken by an attack starts quickly** (`RULE` 159, ADR 0334,
    // Enhanced's column; Classic's and an older recording's from cold).
    runtime.quick_start = rules.quick_start;
    println!(
        "quick start: {:?} (Quick: a parked Mech woken by an attack is up in 3 s, RULE 159; Cold: in 6 to 8 as any start-up, Classic's and before RULE 159; MERCS_QUICK_START=cold|quick)",
        rules.quick_start
    );
    // **Damage falls off past the listed range** (`RULE` 160, ADR 0335,
    // Enhanced's column; Classic's and an older recording's is whole).
    runtime.range_falloff = rules.range_falloff;
    println!(
        "range fall-off: {:?} (Falls: a shot does its full damage to its listed range and a straight line less to nothing at twice it, a PPC's splash with it, RULE 160; Whole: all of it to the end of its flight, Classic's and before RULE 160; MERCS_RANGE_FALLOFF=whole|falls)",
        rules.range_falloff
    );
    // **An AI pilot answers fire from past his listed range** (`RULE` 161,
    // ADR 0335, Enhanced's column; Classic's and an older recording's not).
    runtime.long_fire = rules.long_fire;
    println!(
        "long fire: {:?} (Long: an AI pilot fires lasers, PPCs and Gauss rifles past their listed range at who attacked his group, to where a quarter of the damage is left, RULE 161; Listed: inside it alone, Classic's and before RULE 161; MERCS_LONG_FIRE=listed|long)",
        rules.long_fire
    );
    // **Craft of one flight keep their distance** (`RULE` 145, ADR 0288,
    // Enhanced's column; Classic and an older recording none), at the
    // session's distance (the stand-in, or the lever's).
    runtime.craft_spacing = rules.craft_spacing;
    runtime.craft_spacing_distance = crate::levers::craft_spacing_distance_from(crate::levers::var);
    println!(
        "craft spacing: {:?} at {:.0} m (Kept: a fighter gives way to another of its group within the distance, RULE 145; Off: nothing but their spheres, Classic's and before RULE 145; MERCS_CRAFT_SPACING=off|kept, MERCS_CRAFT_SPACING_DISTANCE in metres, stand-in {:.0})",
        rules.craft_spacing,
        runtime.craft_spacing_distance / 100.0,
        mercs_sim::craft_spacing::DISTANCE / 100.0,
    );
    // **The mission tables repaired** (G12, both presets, `RULE` 52
    // placeholder; an older recording and the lever keep them as authored).
    let repaired =
        mercs_sim::objective_repairs::apply(&mut runtime.mission, scene, rules.objective_repairs);
    println!(
        "objective repairs: {:?}, {} record(s) here no longer hold the end {:?} (MERCS_OBJECTIVE_REPAIRS=authored for the tables as both builds read them, the rule before RULE 52)",
        rules.objective_repairs,
        repaired.len(),
        repaired
            .iter()
            .map(|r| format!("group {} record {}", r.group, r.record))
            .collect::<Vec<_>>()
    );
    // **lut4's ravine group wakes on sight, wol1's defenders engage the
    // rescue helicopter** (R16, both presets, `RULE` 67 placeholder; an
    // older recording and the levers keep both builds').
    let woken = mercs_sim::held_wake::apply(runtime, scene, rules.held_wake);
    println!(
        "held wake: {:?}, {} hold(s) here wake on sight {:?} (MERCS_HELD_WAKE=authored for the holds as both builds read them, the rule before RULE 67)",
        rules.held_wake,
        woken.len(),
        woken
            .iter()
            .map(|r| format!("group {} record {}", r.group, r.record))
            .collect::<Vec<_>>()
    );
    let watch = runtime.install_craft_defence(scene, rules.craft_defence);
    println!(
        "craft defence: {:?}, {} (MERCS_CRAFT_DEFENCE=authored for the defenders as both builds send them, the rule before RULE 67)",
        rules.craft_defence,
        watch.map_or("no defended craft here".to_owned(), |w| format!(
            "the craft {:#06x} watched by groups {:?}",
            w.craft.0, w.defenders
        ))
    );
    // **A record waiting on others, rewired** (G15r, both presets, `RULE`
    // 68 placeholder: gra3's deserter on Nav Alpha takes the bribe; an older
    // recording and the lever keep the tables as authored).
    let rewired = mercs_sim::objective_repairs::apply_dependencies(
        &mut runtime.mission,
        scene,
        rules.dependency_repairs,
    );
    println!(
        "dependency repairs: {:?}, {} record(s) here rewired or appended {:?} (MERCS_DEPENDENCY_REPAIRS=authored for the tables as both builds read them, the rule before RULE 68)",
        rules.dependency_repairs,
        rewired.len(),
        rewired
            .iter()
            .map(|r| format!("group {} record {}", r.group, r.record))
            .collect::<Vec<_>>()
    );
    // **A hidden record shown when it fails** (G14, both presets; a lever
    // only, no `RULE` byte: visibility moves no checkpoint).
    let hidden_failures = crate::levers::hidden_failures_from(crate::levers::var);
    let revealed = mercs_sim::hidden_failures::apply(&mut runtime.mission, scene, hidden_failures);
    println!(
        "hidden failures: {hidden_failures:?}, {} record(s) here shown when they fail {:?} (MERCS_HIDDEN_FAILURES=authored keeps them hidden, as both builds)",
        revealed.len(),
        revealed
            .iter()
            .map(|r| format!("group {} record {}", r.group, r.record))
            .collect::<Vec<_>>()
    );
    // **What each section detaches, per chassis**, in the order the original
    // throws it, and from that **what each actor's sections throw**: the
    // bodies that fly, each from its own centre lifted onto the feet as the
    // chassis is drawn, with its own reach for the mover to land on and its
    // own tag for the hit resolver. See
    // `mercs_sim::mission_runtime::PartThrow`.
    // **The chassis that are not Mechs**, whose boxes and muzzles turn with
    // their first `THNG` node rather than with a torso: an emplacement's pan
    // node, a tank's turret. A chassis's class is its own, so every actor on
    // one is the same kind.
    let mounted: std::collections::HashSet<&str> = runtime
        .ai
        .iter()
        .filter(|actor| actor.mech.turns_about_mount())
        .filter_map(|actor| report.actor_chassis.get(actor.actor_index))
        .map(String::as_str)
        .collect();
    // **The emplacements among them**, whose tilt turns the tilt node's
    // subtree about the tilt node rather than the whole mount about the pan
    // node. See `mercs_sim::mission_runtime::TorsoTwist::tilt_pivot`.
    let emplaced: std::collections::HashSet<&str> = runtime
        .ai
        .iter()
        .filter(|actor| actor.mech.is_emplacement())
        .filter_map(|actor| report.actor_chassis.get(actor.actor_index))
        .map(String::as_str)
        .collect();
    // **And the vehicles, which are placed by their model's frame** and take
    // no lift onto their lowest vertex. See `ChassisSpec::rest_height`.
    let framed: std::collections::HashSet<&str> = runtime
        .ai
        .iter()
        .filter(|actor| actor.mech.is_shared_family_vehicle())
        .filter_map(|actor| report.actor_chassis.get(actor.actor_index))
        .map(String::as_str)
        .collect();
    let lift_of = |name: &str, model: &mercs_assets::chassis_model::ChassisModel| {
        if framed.contains(name) {
            0.0
        } else {
            model.feet_offset()
        }
    };
    let throw_lists: HashMap<
        String,
        [Vec<mercs_assets::chassis_model::PartThrow>; mercs_sim::mech::SECTION_COUNT],
    > = models
        .iter()
        .map(|(name, model)| {
            (
                name.clone(),
                std::array::from_fn(|section| model.section_part_throws(section as u8)),
            )
        })
        .collect();
    // One chassis's list as the runtime takes it: the nodes that fly, each
    // lifted onto the feet, tagged with its own section where it has one.
    let runtime_throws = |name: &str,
                          model: &ChassisModel,
                          list: &[mercs_assets::chassis_model::PartThrow],
                          section: u8|
     -> Vec<mercs_sim::mission_runtime::PartThrow> {
        let lift = lift_of(name, model);
        list.iter()
            .filter(|throw| throw.flies)
            .map(|throw| mercs_sim::mission_runtime::PartThrow {
                node: throw.node,
                part: throw.part,
                section: model
                    .node_sections
                    .get(&throw.node)
                    .copied()
                    .unwrap_or(section),
                offset: mercs_sim::movement::Vector3 {
                    x: throw.centre[0],
                    y: throw.centre[1] + lift,
                    z: throw.centre[2],
                },
                radius: throw.radius,
                turns_with_torso: if mounted.contains(name) {
                    model.turns_with_mount(throw.node)
                } else {
                    model.turns_with_torso(throw.node)
                },
                tilts_with_mount: emplaced.contains(name) && model.turns_with_tilt(throw.node),
                half_extents: mercs_sim::movement::Vector3 {
                    x: throw.half_extents[0],
                    y: throw.half_extents[1],
                    z: throw.half_extents[2],
                },
            })
            .collect()
    };
    let section_throws_of = |name: &str| -> mercs_sim::mission_runtime::SectionThrows {
        let mut throws = mercs_sim::mission_runtime::SectionThrows::default();
        if let (Some(model), Some(lists)) = (models.get(name), throw_lists.get(name)) {
            for (section, slot) in throws.iter_mut().enumerate() {
                *slot = runtime_throws(name, model, &lists[section], section as u8);
            }
        }
        throws
    };
    // **And the whole model, for a wreck that comes apart**; see
    // `mercs_sim::mission_runtime::MissionRuntime::scatter_wreck`. A node the
    // scatter throws has its own tag; the fallback is never read.
    let scatter_throws_of = |name: &str| -> Vec<mercs_sim::mission_runtime::PartThrow> {
        models.get(name).map_or_else(Vec::new, |model| {
            runtime_throws(name, model, &model.scatter_throws(), 0)
        })
    };
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let Some(slot) = runtime.section_throws.get_mut(index) {
            *slot = section_throws_of(name);
        }
        if let Some(slot) = runtime.scatter_throws.get_mut(index) {
            *slot = scatter_throws_of(name);
        }
        // **And which throws carry each muzzle** (`RULE` 95's second
        // column, ADR 0167): read only when such a weapon goes with the part.
        // The aim node's too, for a weapon that borrows it (`RULE` 97).
        if let (Some(slot), Some(model)) =
            (runtime.muzzle_carriers.get_mut(index), models.get(name))
        {
            *slot = carriers_of(model);
        }
    }
    // **Every pilot's Mech takes its own chassis's**, as every AI actor's
    // does: pilot 0's alone left a net game's other pilots with no part
    // box, so the hit resolver found no part on a shot's line and fell back
    // to its spread over all eight sections, the head as often as the leg
    // aimed at (ADR 0129, the owner's flight of `df30113c`). Single player
    // seats one pilot.
    let chassis_of_pilot: Vec<String> = (0..runtime.pilots.len())
        .map(|p| pilot_chassis(report, p).to_owned())
        .collect();
    for (pilot, name) in runtime.pilots.iter_mut().zip(&chassis_of_pilot) {
        pilot.section_throws = section_throws_of(name);
        pilot.scatter_throws = scatter_throws_of(name);
        pilot.muzzle_carriers = models.get(name).map(carriers_of).unwrap_or_default();
    }
    if runtime.pilots.len() > 1 {
        println!(
            "the pilots' part boxes: {:?} nodes, by pilot",
            runtime
                .pilots
                .iter()
                .map(|pilot| pilot.section_throws.iter().map(Vec::len).sum::<usize>())
                .collect::<Vec<_>>()
        );
    }
    // **The point the torso twist turns the upper body about**, per actor,
    // lifted onto the feet exactly as the part boxes above are. Without it the
    // boxes of the head, the torso and the arms stay in the rest pose while
    // the model is drawn twisted, and a shot meets a cockpit that is not
    // where the pilot can see it. See `mercs_sim::mission_runtime::TorsoTwist`.
    let torso_pivot_of = |name: &str| -> Option<mercs_sim::movement::Vector3> {
        let model = models.get(name)?;
        let lift = lift_of(name, model);
        // An emplacement or a tank turns about its mount, where a Mech turns
        // about its torso. See `ChassisModel::mount_nodes`.
        let pivot = if mounted.contains(name) {
            model.mount_pivot()?
        } else {
            model.torso_pivot()?
        };
        Some(mercs_sim::movement::Vector3 {
            x: pivot[0],
            y: pivot[1] + lift,
            z: pivot[2],
        })
    };
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let Some(slot) = runtime.torso_pivots.get_mut(index) {
            *slot = torso_pivot_of(name);
        }
    }
    for (pilot, name) in runtime.pilots.iter_mut().zip(&chassis_of_pilot) {
        pilot.torso_pivot = torso_pivot_of(name);
    }
    for (index, name) in report.actor_chassis.iter().enumerate() {
        let pivot = emplaced
            .contains(name.as_str())
            .then(|| models.get(name))
            .flatten()
            .and_then(|model| {
                let lift = lift_of(name, model);
                model
                    .tilt_pivot()
                    .map(|pivot| mercs_sim::movement::Vector3 {
                        x: pivot[0],
                        y: pivot[1] + lift,
                        z: pivot[2],
                    })
            });
        if let Some(slot) = runtime.tilt_pivots.get_mut(index) {
            *slot = pivot;
        }
    }
    // **The two body nodes a fall tests against the ground**, per actor, from
    // its chassis's `THNG` registrations, lifted onto the feet as the chassis
    // is drawn. See `mercs_sim::mech::LandingNode`.
    let landing_nodes_of = |name: &str| -> [Option<mercs_sim::mech::LandingNode>; 2] {
        let Some(model) = models.get(name) else {
            return [None; 2];
        };
        let lift = lift_of(name, model);
        model.landing_nodes().map(|node| {
            node.map(|node| mercs_sim::mech::LandingNode {
                offset: mercs_sim::movement::Vector3 {
                    x: node.position[0],
                    y: node.position[1] + lift,
                    z: node.position[2],
                },
                radius: node.radius,
            })
        })
    };
    for (index, name) in report.actor_chassis.iter().enumerate() {
        if let Some(slot) = runtime.landing_nodes.get_mut(index) {
            *slot = landing_nodes_of(name);
        }
    }
    for (pilot, name) in runtime.pilots.iter_mut().zip(&chassis_of_pilot) {
        pilot.landing_nodes = landing_nodes_of(name);
    }
    // **The hired aerotech's Stuka is struck as it was flown** (ADR 0337): a
    // recording made before `RULE` 150, and `MERCS_HIRED_FIGHTER_MODEL=stuka`,
    // spread his hits and throw no parts. In his own fighter he is struck
    // where he is hit and comes apart (ADR 0322).
    if let Some(fighter) = runtime.hired_fighter
        && fighter.model == mercs_sim::hired_fighter::HiredModel::Stuka
    {
        runtime.clear_actor_tables(runtime.ai[fighter.slot].actor_index);
    }
    Configured {
        controller,
        models,
        throw_lists,
    }
}

/// **`RULE` 109's load line**: the rule in force, how many path tasks fly,
/// and each one the rule lifts, by how much and where. [`install_world`]
/// prints it; a caller that then installs another terrain (the client's
/// remade sheets) prints it again, for the terrain flown.
pub fn path_clearance_report(runtime: &mut MissionRuntime, world: &MissionWorld) {
    use mercs_sim::path_clearance::{Flight, Tuning};
    // **A look lever, not a rule**: `MERCS_PATH_MARGIN=<metres>[,<slope>[,<ease
    // metres>]]` flies the rule with other numbers, to choose them by. A
    // recording does not carry them: fly no flight to keep under it.
    if let Some(words) = crate::levers::var("MERCS_PATH_MARGIN") {
        let numbers: Vec<f64> = words
            .split(',')
            .filter_map(|word| word.trim().parse().ok())
            .collect();
        let rule = Tuning::RULE;
        runtime.path_clearance_tuning = Tuning {
            margin: numbers.first().map_or(rule.margin, |metres| metres * 100.0),
            climb: numbers.get(1).copied().unwrap_or(rule.climb),
            ease: numbers.get(2).map_or(rule.ease, |metres| metres * 100.0),
        };
        println!(
            "path clearance: MERCS_PATH_MARGIN={words}: {:?} (a look lever: a recording does not carry it)",
            runtime.path_clearance_tuning
        );
    }
    if !runtime.path_clearance.held() {
        println!(
            "path clearance: {:?}: {} path tasks fly their authored paths (the rule before RULE 109: dou1scn1's dropship through its mountains)",
            runtime.path_clearance,
            runtime.path_tasks.len()
        );
        return;
    }
    let began = std::time::Instant::now();
    runtime.prepare_path_clearance();
    let took = began.elapsed().as_secs_f64() * 1e3;
    let mut flying = 0;
    let mut lifted = 0;
    for (task, placed) in runtime.path_tasks.iter().zip(&world.path_tasks) {
        let Some(profile) = task.clearance.as_ref() else {
            continue;
        };
        if !profile.flight.flies() {
            continue;
        }
        flying += 1;
        if profile.flight != Flight::Lifted {
            continue;
        }
        lifted += 1;
        println!(
            "path clearance: {}#{} is authored through the terrain ({:.1} m under it at worst) and lifted by up to {:.1} m, {:.0} m along its path, over {:.0} m of it (footprint {:.0} m)",
            placed.resource,
            placed.key,
            profile.deepest / 100.0,
            profile.greatest / 100.0,
            profile.greatest_at / 100.0,
            profile.lifted / 100.0,
            profile.radius / 100.0,
        );
    }
    println!(
        "path clearance: {:?}: of {} path tasks {flying} fly and {lifted} are authored through the terrain and lifted over it, by {:.0} m of margin, a slope of {} and {:.0} m of ease; worked out in {took:.1} ms (MERCS_PATH_CLEARANCE=authored for the authored paths, the rule before RULE 109)",
        runtime.path_clearance,
        runtime.path_tasks.len(),
        runtime.path_clearance_tuning.margin / 100.0,
        runtime.path_clearance_tuning.climb,
        runtime.path_clearance_tuning.ease / 100.0,
    );
}

/// **The ground relief [`install_world`] built**: the relief shared with
/// the drawing, the floor's row, and the recipe it was built by.
pub struct Relief {
    pub relief: Option<std::sync::Arc<mercs_app::relief_install::TerrainRelief>>,
    pub relief_row: Option<String>,
    pub relief_recipe: Option<u32>,
}

/// **The world installed**: every static contact measured from its own
/// geometry, what a shot stops on, and the ground relief under the rule.
pub fn install_world(
    world: &MissionWorld,
    runtime: &mut MissionRuntime,
    report: &assembly::AssemblyReport,
    closure: &[(String, Vec<u8>)],
    scene: &str,
    rules: &FlightRules,
) -> Relief {
    // **And every static contact's extent, from the body it stands in.** A static
    // is not a chassis and does not go through `measure_actors`: it is a placement
    // in the world that was just assembled, so its measurement waits for that
    // world and comes from the same instances the renderer draws.
    let measured_statics = measure_statics(world, runtime, report);
    println!(
        "statics: {} placed, {measured_statics} measured from their own geometry",
        report.statics.len()
    );
    // **What a Mech stands on.** Not the drawn geometry: the support query keeps
    // candidates from node kinds 0 and 5 only, and everything else is scenery you
    // walk through the base of while standing on the plane at `Y = 0`.
    println!(
        "support: {} boxes and {} polygons under {} drawn triangles",
        runtime.support.boxes().len(),
        runtime.support.polygons().len(),
        world.triangles.len()
    );
    // **And what a shot stops on**, which is a different set again: everything
    // drawn except the backdrop, because the original's broad phase never runs.
    // The install also joins each collider to the static object behind it,
    // which is what gives a building hit points.
    world.install(runtime, &report.statics);
    // **A flying path task holds a margin over the terrain under it**
    // (`RULE` 109, ADR 0220, `mercs_sim::path_clearance`): in both columns;
    // an older recording and `MERCS_PATH_CLEARANCE=authored` keep the
    // authored path. Each path's lift is worked out here, against the
    // terrain just installed, so the first tick need not.
    runtime.path_clearance = rules.path_clearance;
    path_clearance_report(runtime, world);
    // **A scripted ground vehicle rests on the relief** (`RULE` 114, ADR
    // 0235, `mercs_sim::path_ground`): Enhanced's column; Classic, an older
    // recording and `MERCS_PATH_GROUND=authored` keep the path. A net
    // game's server rests them as its ruleset says and sends the transform.
    runtime.path_ground = rules.path_ground;
    println!(
        "path ground: {:?}, {} of {} path tasks drive (MERCS_PATH_GROUND=authored for both builds' path, the rule before RULE 114: a vehicle on a scripted path drives on the plane under the relief)",
        rules.path_ground,
        runtime
            .path_tasks
            .iter()
            .filter(|task| mercs_sim::path_ground::drives(task))
            .count(),
        runtime.path_tasks.len()
    );
    // **A scripted craft that lands comes to rest on the ground** (`RULE`
    // 121, ADR 0243, `mercs_sim::path_ground`): Enhanced's column, and
    // Classic's from `RULE` 128; an older recording and `MERCS_LANDING=hover`
    // leave it where its task ended. A net game's server lands them as its
    // ruleset says and sends the transform.
    runtime.landing = rules.landing;
    println!(
        "landing: {:?} (OnGround lands it, both columns from RULE 128; MERCS_LANDING=hover for both builds' end, Classic's before RULE 128 and both columns' before RULE 121: a craft whose path ends coming down stops where its task ends, 4.4 to 4.9 m short of its last point, over or in the relief)",
        rules.landing
    );
    // **A guided missile leads a walker by the ground's rise** (`RULE` 115,
    // ADR 0236, `mercs_sim::lead_rise`): Enhanced's column; Classic (whose
    // seeker is the original's pursuit), an older recording and
    // `MERCS_LEAD_RISE=level` lead by the integration's velocity.
    runtime.lead_rise = rules.lead_rise;
    println!(
        "lead rise: {:?} (MERCS_LEAD_RISE=level for the integration's velocity, the rule before RULE 115: a guided missile leads a Mech walking up or down a slope at the height it stands at, and passes under or over it)",
        rules.lead_rise
    );
    // **An AI Mech keeps off the path of a ground vehicle it attacks**
    // (`RULE` 116, ADR 0237, `mercs_sim::path_keep_off`): both columns; an
    // older recording and `MERCS_PATH_KEEP_OFF=charge` run the unstick at
    // it. `MERCS_PATH_KEEP_OFF_DISTANCE=<metres>` moves the keep-off for a
    // flight (a recording does not carry it).
    runtime.path_keep_off = rules.path_keep_off;
    runtime.path_keep_off_distance = path_keep_off_distance();
    println!(
        "path keep-off: {:?}, {:.1} m (MERCS_PATH_KEEP_OFF=charge for the rule before RULE 116: an AI Mech inside 45 m of a ground vehicle it attacks charges it and walks onto it; MERCS_PATH_KEEP_OFF_DISTANCE=<metres>)",
        rules.path_keep_off,
        runtime.path_keep_off_distance / 100.0
    );
    // **A wreck with nothing left on it stops no shot** (`RULE` 117, ADR
    // 0238, `mercs_sim::stripped_wreck`): both columns; an older recording
    // and `MERCS_STRIPPED_WRECK=box` keep a stripped wreck's whole box.
    runtime.stripped_wreck = rules.stripped_wreck;
    println!(
        "stripped wreck: {:?} (MERCS_STRIPPED_WRECK=box for the rule before RULE 117: a destroyed Mech with every part thrown off and nothing drawn keeps its whole box as a target, and stops shots aimed past it)",
        rules.stripped_wreck
    );
    // **A leading pilot leads its target** (`RULE` 118, ADR 0240,
    // `mercs_sim::ai_lead`): both columns, the 8-bit build's led tilt in
    // both from `RULE` 127 (Classic's the 16-bit build's before); an older
    // recording and `MERCS_AI_LEAD=off` aim every pilot at its target.
    runtime.ai_lead = rules.ai_lead;
    println!(
        "ai lead: {:?} (BearingAndPitch tilts by the led pitch, the 8-bit build's, both columns from RULE 127; MERCS_AI_LEAD=bearing for the 16-bit build's tilt by the target's own pitch, Classic's before RULE 127; MERCS_AI_LEAD=off for the rule before RULE 118: every AI pilot aims at its target, ten degrees each way, and none leads it)",
        rules.ai_lead
    );
    // **A pilot with a mode fires its whole group** (`RULE` 119, ADR 0241,
    // `mercs_sim::ai_group_fire`): both columns; an older recording and
    // `MERCS_AI_GROUP_FIRE=cursor` fire the cursor's slot only.
    runtime.ai_group_fire = rules.ai_group_fire;
    println!(
        "ai group fire: {:?} (MERCS_AI_GROUP_FIRE=cursor for the rule before RULE 119: an AI pilot whose record has a mode fires only the weapon its cursor is on, not every ready weapon of the cursor's group)",
        rules.ai_group_fire
    );
    // **An AI Mech backs away in the charge and the unstick** (`RULE` 124,
    // ADR 0246, `mercs_sim::ai_backoff`) **once its walk cycle reaches the
    // reverse node** (`RULE` 130, ADR 0256): both columns; a recording of 124
    // to 129 and `MERCS_AI_BACKOFF=at-once` reverse at once, an older one and
    // `MERCS_AI_BACKOFF=forward` drive forward at the target.
    runtime.ai_backoff = rules.ai_backoff;
    println!(
        "ai backoff: {:?} (Cycle: an AI Mech in the charge or the unstick drives on at its target until its walk cycle reaches the reverse node, then walks backward from it at half speed, as the original's; MERCS_AI_BACKOFF=at-once for RULE 124 as built, reversing on the update the byte is set; MERCS_AI_BACKOFF=forward for the rule before RULE 124, no reverse at all)",
        rules.ai_backoff
    );
    // **Arm 0 stands off by the pilot's record** (`RULE` 125, ADR 0247,
    // `mercs_sim::ai_standoff`): both columns; an older recording and
    // `MERCS_AI_STANDOFF=flat` close every actor to 15,000.
    runtime.ai_standoff = rules.ai_standoff;
    println!(
        "ai standoff: {:?} (MERCS_AI_STANDOFF=flat for the rule before RULE 125: every AI actor's arm 0 closes to 150 m, whatever its pilot record says)",
        rules.ai_standoff
    );
    // **A craft the route table names flies its waypoints** (`RULE` 126, ADR
    // 0248, `mercs_sim::craft_routes`): Enhanced's column; Classic, an older
    // recording and `MERCS_CRAFT_ROUTES=straight` fly straight at the goal.
    runtime.craft_routes = rules.craft_routes;
    println!(
        "craft routes: {:?} (MERCS_CRAFT_ROUTES=straight for both builds' line: a craft flies straight at its goal, as before RULE 126)",
        rules.craft_routes
    );
    // **The player's group keys sweep the group** (`RULE` 129, ADR 0241,
    // `mercs_sim::group_keys`): Classic's column; Enhanced, an older recording
    // and `MERCS_GROUP_KEYS=walk` fire one weapon a press. **And the chain
    // trigger with one cursor** (`RULE` 133, ADR 0260): Classic's column
    // at 133; a net game and `MERCS_GROUP_KEYS=sweep` keep 129's sweep.
    // **And a group's fire button following the toggle** (`RULE` 134, ADR
    // 0266): Classic's column from 134; `MERCS_GROUP_KEYS=cursor` keeps 133's.
    // **And the walk with a fire mode a weapon group** (`RULE` 135, ADR
    // 0267): Enhanced's column from 135; `MERCS_GROUP_KEYS=walk` keeps the
    // one toggle for the whole Mech. **And every held group key firing its
    // own group** (`RULE` 137, ADR 0272): Enhanced's column from 137;
    // `MERCS_GROUP_KEYS=groups` keeps 135's. **And a weapon in several
    // groups or none, set from a grid cursor** (`RULE` 142, ADR 0282):
    // Enhanced's column from 142; `MERCS_GROUP_KEYS=together` keeps 137's.
    runtime.group_keys = rules.group_keys;
    // Under the one cursor every pilot starts on slot 0, as the original's
    // Mech init (ADR 0260, 2026-12-08).
    runtime.start_one_cursor();
    println!(
        "group keys: {:?} (Shared: Together with a weapon in several groups or none, set from a grid cursor (arrows and Right Ctrl), RULE 142, MERCS_GROUP_KEYS=together for 137's; Together: Groups with every held group key firing its own group in its own mode whatever other keys are held, RULE 137 (a net game under it flies Walk), MERCS_GROUP_KEYS=groups for 135's; Groups: the walk with each weapon group in chain fire or group fire by itself, the toggle on the selected weapon's group, RULE 135 (a net game under it flies Walk), MERCS_GROUP_KEYS=walk for one toggle for the whole Mech; Toggle:Cursor's trigger and one cursor, a group key under chain fire the trigger on its group (one weapon a press if ready, else the busy sound; the release steps the cursor), under group fire the sweep, RULE 134 (a net game under it flies Walk); Cursor: the sweep whatever the toggle, the original's chain trigger (a press fires the cursor's weapon only if it is ready, else the busy sound; the release steps the cursor) and one cursor, RULE 133, MERCS_GROUP_KEYS=cursor; Sweep: a group key, `;` and the trigger under group fire open every ready weapon of the group, the number keys' cursor beside it, RULE 129, MERCS_GROUP_KEYS=sweep; MERCS_GROUP_KEYS=walk for one weapon a press, as before RULE 129, where MERCS_GROUP_FIRE then picks the volley or the walk)",
        rules.group_keys
    );
    // **Classic's AI probes a piece drawn open as its old box** (`RULE` 132,
    // ADR 0258, `mercs_sim::open_probe`): Classic's column; Enhanced, an older
    // recording and `MERCS_OPEN_PROBE=drawn` probe the drawn piece.
    runtime.open_probe = rules.open_probe;
    println!(
        "open probe: {:?} (Boxed: the AI's avoidance probes a piece RULE 123 or 131 draws open as its old box, as the original's AI steered round the box, the player and a shot meeting it as drawn; MERCS_OPEN_PROBE=drawn for the drawn piece, as before RULE 132)",
        rules.open_probe
    );
    // **A net game's bot turns on the pilot who hits it** (`RULE` 136, ADR
    // 0268, `mercs_sim::bot_react`): both columns; an older recording and
    // `MERCS_BOT_REACT=off` keep the target. A single-player mission has no
    // relations and is not touched.
    runtime.bot_react = rules.bot_react;
    println!(
        "bot react: {:?} (Pilot: in a net game a bot struck by a human pilot turns on him, a pilot before a bot whatever the object table's order, for a hold after his last hit, RULE 136; MERCS_BOT_REACT=off for a bot that keeps its target, as before RULE 136; single player untouched)",
        rules.bot_react
    );
    // **An AI actor in `target` turns its torso onto its target** (`RULE`
    // 141, ADR 0281, `mercs_sim::target_aim`): both columns, the original's
    // aim routines; an older recording keeps a plain pilot's legs.
    runtime.target_aim = rules.target_aim;
    println!(
        "target aim: {:?} (Torso: an AI actor in target is asked for the pan its legs are short by and fires by its torso's bearing, as the original's aim routines 0x10005633 and 0x100053AF do, so an emplacement turns its guns; Legs for a plain pilot's window against its legs, its torso not asked, as before RULE 141)",
        rules.target_aim
    );
    // Apply the resolved preset or recording after seating all actors.
    runtime.set_machine_gun_rounds(rules.machine_gun_rounds);
    println!(
        "machine gun rounds: {:?} (One: Classic, Three: Enhanced, Cycle: RULE 139 Classic)",
        rules.machine_gun_rounds
    );
    // **A hovercraft seat's sideways drive** (`RULE` 143, ADR 0283,
    // `mercs_sim::hover_strafe`): each pilot seated in a hovercraft is armed
    // under Enhanced's column with the session's numbers (stand-ins, or the
    // levers'); every other actor, Classic and an older recording none.
    let tuning = crate::levers::strafe_tuning_from(crate::levers::var);
    let mut armed = Vec::new();
    for (p, pilot) in runtime.pilots.iter_mut().enumerate() {
        let hover = mercs_sim::hover_strafe::is_hover_chassis(pilot_chassis(report, p));
        pilot.mech.hover_strafe =
            (rules.hover_strafe == mercs_sim::hover_strafe::HoverStrafe::Strafe && hover)
                .then_some(tuning);
        pilot.mech.strafe_command = 0.0;
        if pilot.mech.hover_strafe.is_some() {
            armed.push(p);
        }
    }
    println!(
        "hover strafe: {:?}, pilots armed {armed:?} (Strafe: a pilot seated in a hovercraft has a sideways drive, RULE 143; Off: none, Classic's and before RULE 143); sideways top {} of full forward speed, built over {} ticks, the total held to {} of full (MERCS_STRAFE_SPEED, MERCS_STRAFE_BUILD in seconds, MERCS_STRAFE_TOTAL; stand-ins {}, {} ticks, {})",
        rules.hover_strafe,
        tuning.side_share,
        tuning.build_ticks,
        tuning.total_share,
        mercs_sim::hover_strafe::StrafeTuning::STAND_IN.side_share,
        mercs_sim::hover_strafe::StrafeTuning::STAND_IN.build_ticks,
        mercs_sim::hover_strafe::StrafeTuning::STAND_IN.total_share,
    );
    // The table's rows for this scene, each checked against its actor's slot
    // and chassis: a row that does not match is refused, never flown.
    let (legs, lines) = mercs_sim::craft_routes::legs(scene, |slot| {
        let actor = runtime.ai.get(slot)?;
        report.actor_chassis.get(actor.actor_index).cloned()
    });
    for line in lines {
        println!("craft routes: {line}");
    }
    runtime.craft_route_legs = legs;
    println!(
        "scenery: {} colliders a shot can stop on, {} of them static objects with hit points",
        runtime.scenery.len(),
        runtime
            .scenery_statics
            .iter()
            .flatten()
            .filter(|link| {
                runtime
                    .world
                    .statics
                    .get(i32::from(link.handle.slot()))
                    .is_some_and(|object| object.hit_points > 0)
            })
            .count()
    );
    // **The ground relief, under the rule only** (ADR 0048): from the
    // scene's floor class (a random contract's planet's, found in the
    // closure), the flight's strength and the mission's own masks.
    let mut relief = None;
    let mut relief_row = None;
    let mut relief_recipe = None;
    if let Some(strength) = rules.ground_relief {
        let names = closure.iter().map(|(name, _)| name.as_str());
        match mercs_app::relief_install::install_sharing_shaped(
            world,
            runtime,
            scene,
            names,
            strength,
            crate::relief_recipe::in_force(),
            crate::relief_recipe::features_in_force(),
        ) {
            Ok((installed, shared)) => {
                println!("{installed}");
                relief_row = Some(installed.floor.clone());
                relief_recipe = Some(installed.recipe.version());
                relief = Some(shared);
            }
            Err(why) => {
                println!("relief: none under {scene}: {why}");
                // T5: a scene the recipe holds flat names the recipe, so
                // its replay holds it flat too.
                relief_recipe = why.recipe().map(|recipe| recipe.version());
            }
        }
    }
    Relief {
        relief,
        relief_row,
        relief_recipe,
    }
}

/// **The city roofs' tiers made solid** under the rule: the layout in
/// force, and the layout laid, which the dressing draws.
pub fn install_roof_tiers(
    scene: &str,
    world: &MissionWorld,
    runtime: &mut MissionRuntime,
    rules: &FlightRules,
) -> (u64, Option<std::sync::Arc<mercs_app::roof_tiers::Layout>>) {
    // **The city roofs' tiers, solid** (ADR 0108, `RULE` 82; the owner's
    // departure in Enhanced's column): laid out from the world and made
    // solid as a building is, after the relief and the sheets, on the
    // layout's scenes (bet1, bet2 and bet4; bet3 and bet5 from layout 3,
    // ADR 0173); the dressing draws them from the same layout.
    let tier_layout = crate::roof_tier_layout::in_force();
    let roof_tiers = if rules.roof_tiers {
        mercs_app::roof_tiers::layout(scene, world, tier_layout).map(|layout| {
            let installed = mercs_app::roof_tiers::install_into(
                mercs_app::sheet_collision::Collision::of(runtime),
                &layout,
            );
            println!(
                "{installed} on {scene} at layout {tier_layout}; {} pads (MERCS_ROOF_TIERS=bare for none, the rule before RULE 82)",
                layout.pads.len()
            );
            std::sync::Arc::new(layout)
        })
    } else {
        None
    };
    (tier_layout, roof_tiers)
}

/// **The review levers**: the HUD's elements damaged, the player's
/// structure gone or armour stripped from the start. Levers, not rules.
pub fn review_levers(runtime: &mut MissionRuntime) {
    // **`MERCS_SENSOR_DAMAGE=<state>`**: every HUD element at that damage
    // state from the mission's start, as enough sensor hits leave them, to
    // fly sensor damage's displays without fishing for the criticals. A
    // review lever, not a rule: 1 flutters the panes and the target page,
    // 3 and above blank them.
    if let Some(state) =
        crate::levers::var("MERCS_SENSOR_DAMAGE").and_then(|v| v.trim().parse::<i16>().ok())
    {
        runtime.pilots[0].hud_element_states =
            [state; mercs_sim::mission_runtime::HUD_ELEMENT_COUNT];
        println!("mission: every HUD element at damage state {state} (MERCS_SENSOR_DAMAGE)");
    }
    // **`MERCS_STRUCTURE_DAMAGE=<share>`**: the player's every section
    // starts with that share of its structure gone (none destroyed, held
    // under 0.95), to fly the cockpit displays' lasting damage (E6, stage 4)
    // without a fight. A review lever, not a rule.
    if let Some(share) =
        crate::levers::var("MERCS_STRUCTURE_DAMAGE").and_then(|v| v.trim().parse::<f32>().ok())
    {
        let share = share.clamp(0.0, 0.95);
        let mech = &mut runtime.pilots[0].mech;
        for (section, full) in mech.sections.iter_mut().zip(mech.undamaged) {
            section.internal = full.internal * (1.0 - share);
        }
        println!(
            "mission: the player's structure {:.0}% gone (MERCS_STRUCTURE_DAMAGE)",
            mech.structure_lost_share() * 100.0
        );
    }
    // **`MERCS_ARMOUR_STRIPPED=1`**: the player's every section starts
    // with no armour, so the first blows show what a breached Mech hears
    // and sees (each section's first breach sounds `MECRDWA1`; a blow over
    // two on the head or centre torso dips the palette). A review lever,
    // not a rule.
    if crate::levers::var("MERCS_ARMOUR_STRIPPED").is_some_and(|v| v.trim() == "1") {
        for section in &mut runtime.pilots[0].mech.sections {
            section.front_armor = 0.0;
            section.rear_armor = 0.0;
        }
        println!("mission: the player's armour stripped (MERCS_ARMOUR_STRIPPED)");
    }
}

/// **A mission assembled with nothing drawn**: the session and what a
/// headless flight or a server goes on with.
pub struct Assembled {
    pub session: crate::Session,
    pub scene: String,
    pub closure: Vec<(String, Vec<u8>)>,
    pub report: assembly::AssemblyReport,
    pub world: MissionWorld,
    /// The recipe the ground relief was built by, `None` with none built.
    pub relief_recipe: Option<u32>,
    /// The roof tiers' layout in force, and whether tiers were raised.
    pub tier_layout: u64,
    pub roof_tiers: bool,
}

/// **Every phase in the client's order, with no presentation between**:
/// [`start`], [`bind_effects`], [`configure`], [`install_world`],
/// [`install_roof_tiers`] and [`review_levers`]. The remade terrain sheets
/// are the client's (their packages are found beside it, ADR 0049), so a
/// mission assembled here collides with the original's sheets, as a flight
/// recorded with none does.
#[must_use]
pub fn assemble(
    bytes: &[u8],
    arguments: &[String],
    requested_mech: Option<String>,
    launch: Option<&Launch>,
    rules: &FlightRules,
    repairs: AssembleOptions,
) -> Option<Assembled> {
    assemble_pilots(bytes, arguments, requested_mech, launch, rules, repairs, 1)
}

/// **[`assemble`] with `pilots` pilots** (phase 2, [`start_pilots`]): the
/// session's runtime seats them all and a controller for each.
#[must_use]
pub fn assemble_pilots(
    bytes: &[u8],
    arguments: &[String],
    requested_mech: Option<String>,
    launch: Option<&Launch>,
    rules: &FlightRules,
    repairs: AssembleOptions,
    pilots: usize,
) -> Option<Assembled> {
    let beneath = std::collections::BTreeMap::new();
    let seats = vec![assembly::Occupant::Pilot; pilots.max(1)];
    assemble_on(
        bytes,
        &beneath,
        arguments,
        requested_mech,
        launch,
        rules,
        repairs,
        &seats,
    )
}

/// **[`assemble_pilots`] with `beneath` laid under the archive**
/// ([`start_on`]): a MercNet map and its pilots' star files, each seat's
/// occupant a pilot or a bot (D11).
#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn assemble_on(
    bytes: &[u8],
    beneath: &std::collections::BTreeMap<String, Vec<u8>>,
    arguments: &[String],
    requested_mech: Option<String>,
    launch: Option<&Launch>,
    rules: &FlightRules,
    repairs: AssembleOptions,
    seats: &[assembly::Occupant],
) -> Option<Assembled> {
    let Started {
        mut runtime,
        mut report,
        world,
        scene,
        closure,
        ..
    } = start_on(
        bytes,
        beneath,
        arguments,
        launch,
        rules,
        repairs,
        seats,
        &mut (),
    )?;
    let effects = bind_effects(bytes, &closure, &world);
    let Configured { controller, .. } = configure(
        bytes,
        &mut runtime,
        &mut report,
        &closure,
        &scene,
        &requested_mech,
        rules,
        &effects,
    );
    let Relief { relief_recipe, .. } =
        install_world(&world, &mut runtime, &report, &closure, &scene, rules);
    let (tier_layout, roof_tiers) = install_roof_tiers(&scene, &world, &mut runtime, rules);
    review_levers(&mut runtime);
    Some(Assembled {
        session: crate::Session::new(runtime, controller),
        scene,
        closure,
        report,
        world,
        relief_recipe,
        tier_layout,
        roof_tiers: roof_tiers.is_some(),
    })
}

/// **`MERCS_PATH_KEEP_OFF_DISTANCE=<metres>`**: how far from a ground
/// vehicle's line an AI Mech's place beside it stands at the least (`RULE`
/// 116, ADR 0237), for a flight to try; 1 to 200 m, else
/// [`mercs_sim::path_keep_off::KEEP_OFF`]. A recording does not carry it:
/// replay a flight flown with it under the same lever.
fn path_keep_off_distance() -> f32 {
    std::env::var("MERCS_PATH_KEEP_OFF_DISTANCE")
        .ok()
        .and_then(|value| value.trim().parse::<f32>().ok())
        .filter(|metres| (1.0..=200.0).contains(metres))
        .map_or(mercs_sim::path_keep_off::KEEP_OFF, |metres| metres * 100.0)
}

/// **The ADDONS beam on one Mech's medium lasers** (the load's own pass over
/// every Mech, and a net game's design seated after it, protocol 30).
pub(crate) fn beam_mech(mech: &mut mercs_sim::mech::MechState, beam: &mercs_addons::Beam) {
    let index = mercs_sim::weapon_catalog::index_of("MLAS").expect("fixed catalogue");
    for mount in mech
        .spec
        .weapons
        .iter_mut()
        .chain(mech.slots.iter_mut().map(|s| &mut s.mount))
    {
        if mount.catalog_index == Some(index) {
            apply_beam(&mut mount.class, beam);
        }
    }
}

fn apply_beam(class: &mut WeaponClass, beam: &mercs_addons::Beam) {
    class.damage_per_projectile = f32::from(beam.points);
    class.heat_per_shot = f32::from(beam.heat);
    class.recycle_ticks = i32::from(beam.cooldown);
}

#[test]
fn custom_beam_preserves_fictional_game_behavior_and_is_idempotent() {
    let folder =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/addons/samples/prism");
    let profile =
        mercs_addons::Resolved::resolve(vec![mercs_addons::Package::open(&folder).unwrap()])
            .unwrap();
    let beam = profile.beam().unwrap();
    let index = mercs_sim::weapon_catalog::index_of("MLAS").unwrap();
    let base = catalog(index).unwrap();
    let mut first = base;
    apply_beam(&mut first, beam);
    assert_eq!(
        (
            first.damage_per_projectile,
            first.heat_per_shot,
            first.recycle_ticks
        ),
        (7., 4., 140)
    );
    let mut second = first;
    apply_beam(&mut second, beam);
    assert_eq!(first, second);
    assert_eq!(catalog(index).unwrap(), base);
}
