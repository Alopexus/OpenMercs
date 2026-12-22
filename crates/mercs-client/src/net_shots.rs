//! **Others' shots in a net game, drawn** (ADR 0114): each shot the server
//! says another pilot or an AI actor fired (a fire event: the shooter, the
//! weapon, the aim, the tick) flies as single player draws one, from the
//! shooter's posed muzzle toward the aim, with its muzzle flash, its tracer
//! and its missile trail, and ends where the server's impact for it lands.
//!
//! **Held until the others are drawn at their tick**: the others are drawn
//! behind the snapshots (`mercs_net::interp`), so a fire event and the
//! impacts of another's shot wait for the render tick to reach theirs; a
//! shot then leaves the Mech as it is drawn firing, and its impact lands on
//! the Mech as it is drawn struck. An impact on the player himself is drawn
//! at once (his Mech is predicted, ahead of the server), and ends the shot
//! when the render tick reaches it.
//!
//! **A guided shot steers** (the owner's flight of `4f10b6c6`): a fire
//! event carries the target its weapon latched from its pilot's lock, and
//! the drawn shot steers at that target as it is drawn, by the
//! simulation's seeker ([`projectiles::seek`]) toward its seek point
//! ([`MissionRuntime::seek_point`]), as the server's steers at it.
//!
//! **The player's own shots, stopped where they strike** ([`OwnShots`]):
//! the prediction fires them at once and holds no other Mech, so in its
//! pool a shot of his flies on through the Mech it struck; the drawn copy
//! of that pool loses a shot whose move entered another actor's volume as
//! drawn, or that has reached where the server's impact for it landed.
//!
//! Presentation only: the shots fly here, their clouds on the presentation's
//! stream (RULE 84), and no simulation sees them, nor another actor's state.

use mercs_net::delta::ActorId;
use mercs_net::msg::{FireEvent, ImpactEvent};
use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;
use mercs_sim::projectiles::{self, Projectile, ProjectilePool, SeekerLaw, SpawnOutcome, Target};
use mercs_sim::random::ClassicRandom;

use crate::net_puppet::{self, Puppet};

/// The simulation's ticks a second.
const TICKS_PER_SECOND: f64 = 1_000_000.0 / mercs_app::SIMULATION_STEP_MICROSECONDS as f64;

/// **The longest an event waits for the render tick**, ticks: one this far
/// ahead of it is shown at once (a picture that has stopped).
const HOLD_LIMIT_TICKS: f64 = 2.0 * TICKS_PER_SECOND;

/// The wire's kind for a weapon's impact effect (`ImpactEvent::kind`, as
/// the server's `world_view` writes it).
#[must_use]
pub fn kind_of(impact_effect: i32) -> u8 {
    u8::try_from(impact_effect).unwrap_or(u8::MAX)
}

/// One of the copy's actors' Mech-like state, read only.
pub fn mech_of(runtime: &MissionRuntime, at: Puppet) -> Option<&mercs_sim::mech::MechState> {
    match at {
        Puppet::Pilot(p) => runtime.pilots.get(p).map(|pilot| &pilot.mech),
        Puppet::Ai(i) => runtime.ai.get(i).map(|actor| &actor.mech),
    }
}

/// The placed actor's index of the copy's actor `at`.
pub fn actor_index(runtime: &MissionRuntime, at: Puppet) -> Option<usize> {
    match at {
        Puppet::Pilot(p) => runtime.pilots.get(p)?.actor_index,
        Puppet::Ai(i) => runtime.ai.get(i).map(|actor| actor.actor_index),
    }
}

/// **Where weapon `slot` of the copy's actor `at` fires from**, as posed:
/// the simulation's muzzle rule over the copy's own fire origins
/// ([`MissionRuntime::posed_muzzle`], which a copy's heard shot is placed
/// at too).
#[must_use]
pub fn muzzle(runtime: &MissionRuntime, at: Puppet, slot: usize) -> Option<Vector3> {
    let index = actor_index(runtime, at)?;
    let handle = runtime.actor_handles.get(index).copied().flatten()?;
    runtime.posed_muzzle(u32::from(handle.0), slot)
}

/// **One tick of a drawn shot's flight**, as the pool's update moves one
/// (constant acceleration, exact: `x += v + a/2`, `v += a`), and the missile
/// trail it sheds once a reference frame along the move since: `Some((from,
/// moved))` when it sheds one.
pub fn fly(p: &mut Projectile) -> Option<(Vector3, Vector3)> {
    p.elapsed_ticks += 1;
    p.remaining_ticks -= 1;
    let from = p.position;
    let a = p.acceleration;
    p.position = Vector3 {
        x: from.x + p.velocity.x + 0.5 * a.x,
        y: from.y + p.velocity.y + 0.5 * a.y,
        z: from.z + p.velocity.z + 0.5 * a.z,
    };
    p.velocity = Vector3 {
        x: p.velocity.x + a.x,
        y: p.velocity.y + a.y,
        z: p.velocity.z + a.z,
    };
    let to = p.position;
    p.moved = Vector3 {
        x: to.x - from.x,
        y: to.y - from.y,
        z: to.z - from.z,
    };
    if !projectiles::sheds_trail(p.weapon_type) {
        return None;
    }
    p.trail_ticks += 1;
    if p.trail_ticks < mercs_sim::effects::TRAIL_UPDATE_TICKS {
        return None;
    }
    p.trail_ticks = 0;
    let start = p.trail_start;
    p.trail_start = to;
    Some((
        start,
        Vector3 {
            x: to.x - start.x,
            y: to.y - start.y,
            z: to.z - start.z,
        },
    ))
}

/// **Where a drawn guided shot steers**: the simulation's seek point for
/// the target it carries ([`MissionRuntime::seek_point`]: an actor's body
/// origin as the copy poses it, a static's place); `None` for an actor
/// parked (not drawn) or gone, which its seeker lets go of.
///
/// **Under the match's lead** (`RULE` 100, Enhanced), with the velocity
/// the copy poses that actor moving at ([`MissionRuntime::seek_velocity`]),
/// so another's locked missile leads its target here as the server's does.
fn seek_of(runtime: &MissionRuntime, id: u32) -> Option<Seek> {
    let at = runtime
        .seek_point(id)
        .filter(|at| at.y > 0.5 * net_puppet::PARKED_Y)?;
    let lead = (runtime.missile_lead == mercs_sim::missile_lead::MissileLead::Lead)
        .then(|| runtime.seek_velocity(id))
        .flatten();
    Some(Seek { at, lead })
}

/// **What a drawn guided shot steers by**: the point, and the velocity it
/// leads it by under `RULE` 100 (`None` under the original's pursuit, or
/// for a target that is not an actor).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Seek {
    at: Vector3,
    lead: Option<Vector3>,
}

/// **A drawn guided shot's seeker, for one tick before its move**, as the
/// pool's update steers one: toward `seek`, or with none let go (its
/// acceleration zeroed and its target cleared), to fly on ballistically.
///
/// **A drawn shot that has passed its target lets go of it as the
/// server's does** (`RULE` 94, Enhanced: [`projectiles::guide`] under the
/// match's `let_go`), so another's missed missile flies on straight here
/// too, rather than turning round and hanging where the server's flew on.
/// **It leads a target `seek` gives a velocity for** (`RULE` 100,
/// [`mercs_sim::missile_lead::led`]), as the server's seeker does, and **a
/// drawn shot but a Streak turns less sharply** under the match's agility
/// (`RULE` 111, [`mercs_sim::missile_agility::damp`], the rule and the
/// pool's gain), as the server's does.
fn steer_drawn(
    p: &mut Projectile,
    seek: Option<Seek>,
    (law, let_go): (SeekerLaw, mercs_sim::missile_let_go::MissileLetGo),
    agility: (
        mercs_sim::missile_agility::MissileAgility,
        mercs_sim::missile_agility::Sluggish,
    ),
) {
    if p.target.is_none() {
        return;
    }
    match seek {
        Some(Seek { at, lead }) => {
            let at = lead.map_or(at, |v| mercs_sim::missile_lead::led(p, at, v));
            let _ = projectiles::guide(p, at, law, let_go);
            mercs_sim::missile_agility::damp(p, at, agility.0, agility.1);
        }
        None => {
            p.acceleration = Vector3::default();
            p.target = None;
        }
    }
}

/// **How many ticks along its flight a shot is nearest `point`**, and how
/// far off its line that is (world units): the ticks may be negative, a
/// point it has passed.
#[must_use]
pub fn along(p: &Projectile, point: Vector3) -> (f32, f32) {
    let v = p.velocity;
    let d = Vector3 {
        x: point.x - p.position.x,
        y: point.y - p.position.y,
        z: point.z - p.position.z,
    };
    let vv = v.x * v.x + v.y * v.y + v.z * v.z;
    if vv <= 0.0 {
        return (0.0, (d.x * d.x + d.y * d.y + d.z * d.z).sqrt());
    }
    let t = (d.x * v.x + d.y * v.y + d.z * v.z) / vv;
    let s = t.max(0.0);
    let off = Vector3 {
        x: d.x - v.x * s,
        y: d.y - v.y * s,
        z: d.z - v.z * s,
    };
    (t, (off.x * off.x + off.y * off.y + off.z * off.z).sqrt())
}

/// Another's shot in flight, as drawn.
#[derive(Debug, Clone, Copy)]
struct Flying {
    projectile: Projectile,
    /// The weapon slot it left from, for the barrel it is drawn from.
    slot: usize,
    shooter: ActorId,
    /// The kind of impact it ends with (its weapon's impact effect).
    kind: u8,
    /// Ticks until it reaches where the server says it struck, once known.
    ends_in: Option<i32>,
    /// A guided shot's: where the server says it struck, once known; it
    /// ends on reaching it, its course bending as it steers.
    ends_at: Option<Vector3>,
}

/// What the others' shots did, for the line a second.
#[derive(Debug, Default, Clone, Copy)]
pub struct ShotCounts {
    /// Shots launched from fire events.
    pub launched: u64,
    /// Ended where the server's impact for them landed.
    pub ended: u64,
    /// Impacts of another's shot that matched none in flight.
    pub unmatched: u64,
    /// Shots the drawn pool had no entry of their type for.
    pub refused: u64,
    /// **Impacts whose nearest shot was one already sent to an impact**,
    /// which the earlier rule gave it again (missile-hang): each left a
    /// missile of the salvo without an end, to fly on through the target
    /// as drawn and crawl there under the seeker until its life ran out.
    pub taken_again: u64,
    /// Shots whose life ran out with no impact to end them (the server's
    /// copy expired too, or an impact matched none).
    pub ran_out: u64,
    /// Of those, the ones slower than [`HOVER_SPEED`] at the end: a
    /// guided shot that turned round and hung.
    pub ran_out_hovering: u64,
}

/// **A drawn shot hovers** below this speed, units a tick: a tenth of an
/// LRM's launch speed, as the simulation's missile census counts one.
const HOVER_SPEED: f32 = 10.0;

/// **Others' shots**: the fire events and impacts waiting for the render
/// tick, and the shots in flight.
#[derive(Debug, Default)]
pub struct OthersShots {
    flying: Vec<Flying>,
    fires: Vec<FireEvent>,
    /// Impacts of another's shot, and whether its effect is already shown
    /// (one on the player himself, shown on arrival).
    impacts: Vec<(ImpactEvent, bool)>,
    pub counts: ShotCounts,
}

/// Whether an event at `tick` is due at the render tick `render`.
fn due(tick: u32, render: Option<f64>) -> bool {
    render.is_none_or(|r| f64::from(tick) <= r || f64::from(tick) > r + HOLD_LIMIT_TICKS)
}

impl OthersShots {
    /// Another's shot, to fly when the others are drawn at its tick.
    pub fn hold_fire(&mut self, fire: FireEvent) {
        self.fires.push(fire);
    }

    /// An impact of another's shot, to end it (and, unless `shown`, to be
    /// drawn) when the others are drawn at its tick.
    pub fn hold_impact(&mut self, impact: ImpactEvent, shown: bool) {
        self.impacts.push((impact, shown));
    }

    /// The fire events and impacts due at the render tick `render`, in
    /// the order the server made them.
    pub fn release(&mut self, render: Option<f64>) -> (Vec<FireEvent>, Vec<(ImpactEvent, bool)>) {
        let (fires, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.fires)
            .into_iter()
            .partition(|f| due(f.tick, render));
        self.fires = waiting;
        let (impacts, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.impacts)
            .into_iter()
            .partition(|(i, _)| due(i.tick, render));
        self.impacts = waiting;
        (fires, impacts)
    }

    /// **`fire` flown from the copy's actor `at`**, `age` ticks since it
    /// left (the render tick past the event's): from the posed muzzle
    /// toward the aim at the weapon's speed, with its fall, its muzzle
    /// flashes and its tracer as the simulation's creator places them;
    /// `first`, the first projectile of its weapon's cycle (the event's
    /// `first_of_cycle`), carries the light, as single player's creator
    /// lights it.
    pub fn launch(
        &mut self,
        runtime: &mut MissionRuntime,
        at: Puppet,
        fire: &FireEvent,
        age: u32,
        first: bool,
    ) -> bool {
        let slot = usize::from(fire.weapon);
        let Some(from) = muzzle(runtime, at, slot) else {
            return false;
        };
        let Some(mech) = mech_of(runtime, at) else {
            return false;
        };
        let Some(mount) = mech.spec.weapons.get(slot) else {
            return false;
        };
        let class = mount.class;
        let origin = mech.position;
        let aim = mercs_net::quant::dequantise_position(fire.aim);
        let velocity = class.launch_velocity(Vector3 {
            x: aim[0] - from.x,
            y: aim[1] - from.y,
            z: aim[2] - from.z,
        });
        if velocity.x == 0.0 && velocity.y == 0.0 && velocity.z == 0.0 {
            return false;
        }
        let spawn = projectiles::Spawn {
            position: from,
            velocity,
            acceleration: class.launch_acceleration(mech.gravity),
            // What the drawn bolt reads (a heavy round's shell), not dealt.
            damage: class.damage_per_projectile,
            heat_payload: 0.0,
            source: fire.shooter,
            impact_effect: class.impact_effect,
            lifetime_ticks: class.lifetime_ticks,
            cadence_remainder: 0,
            weapon_type: class.weapon_type,
            streak: mount
                .catalog_index
                .is_some_and(mercs_sim::weapon_catalog::is_streak),
            carries_light: first,
            target: fire.target,
        };
        // The creator's own: the tracer's puff, then the muzzle's two
        // flashes at the firer (`MissionRuntime::flash_muzzle`).
        runtime.effects.place_tracer(&spawn);
        for effect in class.muzzle_effects {
            let _ = runtime.effects.spawn(effect, origin, Some(fire.shooter));
        }
        let mut projectile = Projectile {
            position: spawn.position,
            velocity: spawn.velocity,
            acceleration: spawn.acceleration,
            elapsed_ticks: 0,
            remaining_ticks: spawn.initial_remaining(),
            damage: spawn.damage,
            heat_payload: 0.0,
            source: spawn.source,
            target: fire.target,
            impact_effect: spawn.impact_effect,
            weapon_type: spawn.weapon_type,
            streak: spawn.streak,
            carries_light: first,
            moved: Vector3::default(),
            trail_ticks: 0,
            trail_start: from,
            ordnance_camera: false,
            arrived: None,
        };
        // Caught up to the render tick, steering at the target where it is
        // drawn now.
        let law = runtime.projectiles.seeker_law;
        let let_go = runtime.missile_let_go;
        let agility = (runtime.missile_agility, runtime.projectiles.sluggish);
        let point = fire.target.and_then(|id| seek_of(runtime, id));
        for _ in 0..age.min(u32::try_from(projectile.remaining_ticks.max(0)).unwrap_or(0)) {
            steer_drawn(&mut projectile, point, (law, let_go), agility);
            let _ = fly(&mut projectile);
        }
        if projectile.remaining_ticks <= 0 {
            return false;
        }
        self.flying.push(Flying {
            projectile,
            slot,
            shooter: fire.shooter,
            kind: kind_of(class.impact_effect),
            ends_in: None,
            ends_at: None,
        });
        self.counts.launched += 1;
        true
    }

    /// **The shot `impact` struck with, ended there**: of the shooter's
    /// shots in flight of the impact's kind not yet sent to an impact, the
    /// one whose line passes nearest it, set to end on reaching it (at once
    /// if past it).
    ///
    /// **A shot already sent to one is not taken again** (round nine's
    /// missile-hang): a guided salvo's missiles fly side by side, so two of
    /// the server's impacts can lie nearest one line, and taking it twice
    /// left another of the salvo with no end; nothing else ends a drawn
    /// shot, so it flew on through the target, turned round under the
    /// seeker and hung there for the rest of its life (a Streak's 3 s).
    pub fn end_at(&mut self, impact: &ImpactEvent) -> bool {
        let p = mercs_net::quant::dequantise_position(impact.position);
        let point = Vector3 {
            x: p[0],
            y: p[1],
            z: p[2],
        };
        let nearest = |flying: &[Flying], again: bool| {
            flying
                .iter()
                .enumerate()
                .filter(|(_, f)| {
                    f.shooter == impact.shooter
                        && f.kind == impact.kind
                        && f.ends_in.is_none()
                        && (again || f.ends_at.is_none())
                })
                .map(|(i, f)| (i, along(&f.projectile, point).1))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(i, _)| i)
        };
        let pick = nearest(&self.flying, false);
        if let Some(earlier) = nearest(&self.flying, true)
            && self.flying[earlier].ends_at.is_some()
        {
            self.counts.taken_again += 1;
        }
        let best = pick.map(|i| {
            let f = &mut self.flying[i];
            let t = along(&f.projectile, point).0;
            (f, t)
        });
        match best {
            Some((f, _)) if f.projectile.target.is_some() => {
                f.ends_at = Some(point);
                self.counts.ended += 1;
                true
            }
            Some((f, t)) => {
                f.ends_in = Some(t.ceil().max(0.0) as i32);
                self.counts.ended += 1;
                true
            }
            None => {
                self.counts.unmatched += 1;
                false
            }
        }
    }

    /// **One tick of every shot in flight**: moved, its trail shed into the
    /// copy's effects on the presentation's stream, and gone at the end of
    /// its life or on reaching its impact.
    pub fn advance(&mut self, runtime: &mut MissionRuntime, random: &mut ClassicRandom) {
        let law = runtime.projectiles.seeker_law;
        let let_go = runtime.missile_let_go;
        let agility = (runtime.missile_agility, runtime.projectiles.sluggish);
        let mut points = self
            .flying
            .iter()
            .map(|f| f.projectile.target.and_then(|id| seek_of(runtime, id)))
            .collect::<Vec<_>>()
            .into_iter();
        let (mut ran_out, mut hovering) = (0, 0);
        self.flying.retain_mut(|f| {
            let point = points.next().flatten();
            if let Some(n) = f.ends_in.as_mut() {
                if *n <= 0 {
                    return false;
                }
                *n -= 1;
            }
            if f.ends_at
                .is_some_and(|at| along(&f.projectile, at).0 <= 0.0)
            {
                return false;
            }
            steer_drawn(&mut f.projectile, point, (law, let_go), agility);
            if let Some((from, moved)) = fly(&mut f.projectile) {
                let _ = runtime.effects.shed_missile_trail(from, moved, random);
            }
            let alive = f.projectile.remaining_ticks > 0;
            if !alive && f.ends_at.is_none() {
                ran_out += 1;
                let v = f.projectile.velocity;
                if (v.x * v.x + v.y * v.y + v.z * v.z).sqrt() < HOVER_SPEED {
                    hovering += 1;
                }
            }
            alive
        });
        self.counts.ran_out += ran_out;
        self.counts.ran_out_hovering += hovering;
    }

    /// **Every shot in flight put in the drawn pool** beside the player's
    /// own, each in a free entry of its type; what found none is counted.
    pub fn draw_into(&mut self, pool: &mut ProjectilePool) {
        for f in &self.flying {
            if pool.place_from(f.projectile, f.slot) == SpawnOutcome::PoolFull {
                self.counts.refused += 1;
            }
        }
    }

    /// Shots in flight.
    #[must_use]
    pub fn in_flight(&self) -> usize {
        self.flying.len()
    }
}

/// The shooters the console counts heard shots by. **A "Mech" is one the
/// copy holds as an AI actor**: an AI Mech, or on a scene another pilot
/// (a player or a bot), whom the copy seats in the scene's AI lancemate's
/// place and the wire does not tell apart; a "pilot" is one the copy seats
/// as a pilot (a MercNet map, or a client in a later slot).
pub const SHOOTER_KINDS: [&str; 5] = ["pilot", "Mech", "vehicle", "flyer", "turret"];

/// **Which of [`SHOOTER_KINDS`] the copy's actor `at` is**: one seated as
/// a pilot, or an AI actor by its chassis: a Mech, an emplacement, a
/// flyer, any other vehicle.
#[must_use]
pub fn shooter_kind(runtime: &MissionRuntime, at: Puppet) -> usize {
    match (at, mech_of(runtime, at)) {
        (Puppet::Pilot(_), _) | (_, None) => 0,
        (Puppet::Ai(_), Some(m)) if m.is_mech() => 1,
        (Puppet::Ai(_), Some(m)) if m.is_emplacement() => 4,
        (Puppet::Ai(_), Some(m)) if m.flies() => 3,
        (Puppet::Ai(_), Some(_)) => 2,
    }
}

/// **What the copy asked to hear of the shots** (the owner's report of
/// 2026-11-02: others' shots were silent), for the console: the others'
/// fire events presented and the firing sounds they asked for, by
/// [`SHOOTER_KINDS`]; every impact presented and the sounds asked for;
/// the pool's own (a death's blast, a part, a pop); and his own impacts'
/// sounds the prediction made, left to the server's impact.
#[derive(Debug, Default, Clone, Copy)]
pub struct HeardCounts {
    pub fired: [u64; 5],
    pub fired_heard: [u64; 5],
    pub impacts: u64,
    pub impacts_heard: u64,
    pub pool_heard: u64,
    pub his_impacts_left: u64,
}

impl HeardCounts {
    pub fn add(&mut self, other: &Self) {
        for k in 0..5 {
            self.fired[k] += other.fired[k];
            self.fired_heard[k] += other.fired_heard[k];
        }
        self.impacts += other.impacts;
        self.impacts_heard += other.impacts_heard;
        self.pool_heard += other.pool_heard;
        self.his_impacts_left += other.his_impacts_left;
    }

    /// `fire heard 3 of 9 (pilot 1/2, Mech 2/7), impacts heard 4 of 12,
    /// pool 1, their impacts left to the server 2`.
    #[must_use]
    pub fn line(&self) -> String {
        let by: Vec<String> = (0..5)
            .filter(|&k| self.fired[k] > 0)
            .map(|k| {
                format!(
                    "{} {}/{}",
                    SHOOTER_KINDS[k], self.fired_heard[k], self.fired[k]
                )
            })
            .collect();
        format!(
            "fire heard {} of {} ({}), impacts heard {} of {}, pool {}, their impacts left to the server {}",
            self.fired_heard.iter().sum::<u64>(),
            self.fired.iter().sum::<u64>(),
            by.join(", "),
            self.impacts_heard,
            self.impacts,
            self.pool_heard,
            self.his_impacts_left
        )
    }
}

/// **The prediction's sounds less its impacts'**: of `sounds`, those that
/// are not the sound one of `impacts` asked for where it struck (the
/// spawner's tail asks for its effect's sound at the impact's own place),
/// and how many were left out. The prediction holds no other actor, so a
/// shot of his that struck one flies on and strikes the ground behind it;
/// his impacts are heard from the server's impact events instead, each
/// once, where the server says it struck.
#[must_use]
pub fn without_impacts(
    sounds: &[mercs_sim::audio::SoundRequest],
    impacts: &[projectiles::Impact],
) -> (Vec<mercs_sim::audio::SoundRequest>, u64) {
    let made: Vec<(Vector3, i32)> = impacts
        .iter()
        .filter_map(|i| {
            let (sound, _) = mercs_sim::effects::sound_at(i.impact_effect)?;
            Some((i.position, sound))
        })
        .collect();
    let mut left = 0;
    let kept = sounds
        .iter()
        .filter(|r| {
            let impact = made
                .iter()
                .any(|&(at, sound)| r.position == Some(at) && r.resource == sound);
            left += u64::from(impact);
            !impact
        })
        .copied()
        .collect();
    (kept, left)
}

/// The wire id's puppet's Mech is drawn (not parked).
#[must_use]
pub fn drawn(runtime: &MissionRuntime, at: Puppet) -> bool {
    mech_of(runtime, at).is_some_and(|m| m.position.y > net_puppet::PARKED_Y)
}

/// **What a shot of the player's can strike that the prediction does not
/// hold**: every other actor drawn, by its own measured volume where it
/// stands posed (the simulation's `world_targets`, private to it, over the
/// copy's actors), pitched with its body; an actor parked or come apart, or
/// (`RULE` 117) a wreck with nothing left on it, is not there.
#[must_use]
pub fn others_volumes(
    runtime: &MissionRuntime,
    table: &std::collections::BTreeMap<ActorId, Puppet>,
    own: ActorId,
) -> Vec<Target> {
    let radius = runtime.stand_ins().target_radius;
    table
        .iter()
        .filter(|(id, _)| **id != own)
        .filter_map(|(&id, &at)| {
            let mech = mech_of(runtime, at)?;
            if mech.position.y <= net_puppet::PARKED_Y || mech.scattered {
                return None;
            }
            let index = actor_index(runtime, at)?;
            if runtime.actor_stripped(index) {
                return None;
            }
            Some(match runtime.actor_volumes.get(index).copied().flatten() {
                Some(volume) => {
                    volume.in_world(id, mech.position, mech.heading_degrees, mech.pitch_degrees)
                }
                None => Target::cube(id, mech.position, radius),
            })
        })
        .collect()
}

/// What stopped the player's own shots, for the line a second.
#[derive(Debug, Default, Clone, Copy)]
pub struct OwnCounts {
    /// Stopped on entering another actor's volume.
    pub at_actor: u64,
    /// Stopped where the server's impact for it landed.
    pub at_impact: u64,
}

/// A shot of the player's: the drawn pool's entry it holds and the
/// prediction's tick it left on (an entry is used again).
type OwnKey = (usize, i32);

/// **The player's own shots, stopped where they strike** (ADR 0114): the
/// prediction fires them at once and holds no other Mech, so in its pool a
/// shot flies on through the Mech it struck. Each presentation step, of the
/// drawn pool (a copy of the prediction's), a shot whose last move entered
/// another actor's volume as drawn, or that has reached where the server's
/// impact for it landed, is taken out, and stays out while it lives in the
/// prediction. The prediction's own simulation never sees another actor.
#[derive(Debug, Default)]
pub struct OwnShots {
    stopped: std::collections::BTreeSet<OwnKey>,
    /// The server's impacts of his shots, waiting for the shot of their
    /// kind that reaches them, with the steps left to wait.
    impacts: Vec<(Vector3, u8, u32)>,
    /// Shots matched to an impact, and the point they end at.
    ends: std::collections::BTreeMap<OwnKey, Vector3>,
    pub counts: OwnCounts,
}

/// How long the server's impact of a shot of his waits for one in flight to
/// match, presentation steps (a second).
const OWN_IMPACT_WAIT: u32 = 182;

/// How far off a shot's line the server's impact may lie and still be its,
/// world units (ten metres: a muzzle's offset, a seeker's turn).
const OWN_IMPACT_REACH: f32 = 1_000.0;

impl OwnShots {
    /// The server's impact of one of the player's shots.
    pub fn hold_impact(&mut self, impact: &ImpactEvent) {
        let p = mercs_net::quant::dequantise_position(impact.position);
        let point = Vector3 {
            x: p[0],
            y: p[1],
            z: p[2],
        };
        self.impacts.push((point, impact.kind, OWN_IMPACT_WAIT));
    }

    /// **Stop the player's shots in `pool` that have struck**: `tick` the
    /// prediction's own, `targets` [`others_volumes`].
    pub fn stop(&mut self, pool: &mut ProjectilePool, tick: i32, targets: &[Target]) {
        let live: Vec<(OwnKey, Projectile)> = pool
            .live_entries()
            .map(|(i, p)| ((i, tick - p.elapsed_ticks), *p))
            .collect();
        let alive = |k: &OwnKey| live.iter().any(|(key, _)| key == k);
        self.stopped.retain(|k| alive(k));
        self.ends.retain(|k, _| alive(k));
        // The server's impacts, each to the shot of its kind in flight whose
        // line passes nearest it.
        let mut waiting = Vec::new();
        for (point, kind, left) in std::mem::take(&mut self.impacts) {
            let best = live
                .iter()
                .filter(|(k, p)| {
                    kind_of(p.impact_effect) == kind
                        && !self.stopped.contains(k)
                        && !self.ends.contains_key(k)
                })
                .map(|(k, p)| (*k, along(p, point).1))
                .filter(|(_, off)| *off <= OWN_IMPACT_REACH)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            match best {
                Some((k, _)) => {
                    self.ends.insert(k, point);
                }
                None if left > 1 => waiting.push((point, kind, left - 1)),
                None => {}
            }
        }
        self.impacts = waiting;
        for (k, p) in &live {
            if self.stopped.contains(k) {
                let _ = pool.take(k.0);
                continue;
            }
            let reached = self
                .ends
                .get(k)
                .is_some_and(|&point| along(p, point).0 <= 0.0);
            let from = Vector3 {
                x: p.position.x - p.moved.x,
                y: p.position.y - p.moved.y,
                z: p.position.z - p.moved.z,
            };
            let struck = !reached
                && targets
                    .iter()
                    .any(|t| projectiles::segment_hit(from, p.position, t, &[]).is_some());
            if reached || struck {
                self.stopped.insert(*k);
                let _ = pool.take(k.0);
                if reached {
                    self.counts.at_impact += 1;
                } else {
                    self.counts.at_actor += 1;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both builds' seeker, the rule before `RULE` 111.
    const RECOVERED: (
        mercs_sim::missile_agility::MissileAgility,
        mercs_sim::missile_agility::Sluggish,
    ) = (
        mercs_sim::missile_agility::MissileAgility::Recovered,
        mercs_sim::missile_agility::SLUGGISH,
    );

    fn bolt(at: Vector3, velocity: Vector3) -> Projectile {
        Projectile {
            position: at,
            velocity,
            acceleration: Vector3::default(),
            elapsed_ticks: 0,
            remaining_ticks: 100,
            damage: 0.0,
            heat_payload: 0.0,
            source: 7,
            target: None,
            impact_effect: 3,
            weapon_type: 4,
            streak: false,
            carries_light: false,
            moved: Vector3::default(),
            trail_ticks: 0,
            trail_start: at,
            ordnance_camera: false,
            arrived: None,
        }
    }

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    #[test]
    fn incoming_warning_follows_overlapping_network_updates() {
        let mut runtime = crate::net_puppet::tests::copy();
        let teams = [Some(0), Some(1)];
        let mut shots = OthersShots::default();
        for count in [0, 1, 3, 2, 1, 0, 2, 0] {
            shots.flying.resize_with(count, || Flying {
                projectile: bolt(v(0.0, 0.0, 500.0), v(0.0, 0.0, -100.0)),
                slot: 0,
                shooter: 7,
                kind: 4,
                ends_in: None,
                ends_at: None,
            });
            runtime.projectiles = ProjectilePool::new();
            shots.draw_into(&mut runtime.projectiles);
            assert_eq!(mercs_app::hud::incoming_active(&runtime, &teams), count > 0);
        }
    }

    /// A drawn shot flies at its speed under its fall, and a missile sheds
    /// its trail once a reference frame along the whole move since.
    #[test]
    fn a_drawn_shot_flies_and_sheds_its_trail() {
        let mut p = bolt(v(0.0, 1_000.0, 0.0), v(0.0, 0.0, 100.0));
        p.acceleration = v(0.0, -2.0, 0.0);
        let mut trails = Vec::new();
        for _ in 0..mercs_sim::effects::TRAIL_UPDATE_TICKS * 2 {
            trails.extend(fly(&mut p));
        }
        let n = mercs_sim::effects::TRAIL_UPDATE_TICKS as f32 * 2.0;
        assert!((p.position.z - 100.0 * n).abs() < 1e-2, "{:?}", p.position);
        assert!(
            (p.position.y - (1_000.0 - n * n)).abs() < 1e-1,
            "{:?}",
            p.position
        );
        assert_eq!(trails.len(), 2, "missiles (type 4) shed");
        let (from, moved) = trails[1];
        assert!((from.z + moved.z - p.position.z).abs() < 1e-2);
        let mut laser = bolt(Vector3::default(), v(0.0, 0.0, 100.0));
        laser.weapon_type = 1;
        assert!(
            (0..20).all(|_| fly(&mut laser).is_none()),
            "a laser sheds none"
        );
    }

    /// **Another's drawn missile that passes its target lets go under `RULE`
    /// 94, as the server's does** (Enhanced), and crawls under the
    /// original's rule (Classic): a missile at 40 units a tick passing 600
    /// units abeam of the point it steers at. Let go, it flies on straight
    /// at the speed it had, its target cleared; crawling, it is still
    /// locked, turned round and slow.
    #[test]
    fn a_drawn_missile_that_passes_its_target_lets_go_as_the_servers_does() {
        use mercs_sim::missile_let_go::MissileLetGo;
        let at = v(600.0, 0.0, 3_000.0);
        for rule in [MissileLetGo::Crawl, MissileLetGo::LetGo] {
            let mut p = bolt(Vector3::default(), v(0.0, 0.0, 40.0));
            p.target = Some(9);
            p.remaining_ticks = 1_000;
            for _ in 0..400 {
                steer_drawn(
                    &mut p,
                    Some(Seek { at, lead: None }),
                    (SeekerLaw::SixteenBit, rule),
                    RECOVERED,
                );
                let _ = fly(&mut p);
            }
            let speed = (p.velocity.x.powi(2) + p.velocity.z.powi(2)).sqrt();
            match rule {
                MissileLetGo::Crawl => {
                    assert_eq!(p.target, Some(9), "still locked");
                    assert!(speed < 10.0, "turned round and slow: {p:?}");
                }
                MissileLetGo::LetGo => {
                    assert_eq!(p.target, None, "let go");
                    assert_eq!(p.acceleration, Vector3::default());
                    assert!(speed > 30.0, "flying on: {p:?}");
                    assert!(p.position.z > 6_000.0, "past the target: {p:?}");
                }
            }
        }
    }

    /// **Another's drawn missile leads its target under `RULE` 100, as the
    /// server's does** (Enhanced), and pursues it under the original's rule
    /// (Classic): an LRM at 100 units a tick launched at a target 400 m off
    /// crossing at 8 units a tick (14.5 m/s). Led, it meets the target's
    /// point; pursuing, it passes behind.
    #[test]
    fn a_drawn_missile_leads_a_crossing_target_as_the_servers_does() {
        use mercs_sim::missile_let_go::MissileLetGo;
        let walk = v(8.0, 0.0, 0.0);
        let closest = |lead: Option<Vector3>| {
            let mut p = bolt(Vector3::default(), v(0.0, 0.0, 100.0));
            p.target = Some(9);
            p.remaining_ticks = 724;
            let mut target = v(0.0, 0.0, 40_000.0);
            let mut best = f32::MAX;
            for _ in 0..700 {
                target.x += walk.x;
                let seek = Seek { at: target, lead };
                steer_drawn(
                    &mut p,
                    Some(seek),
                    (SeekerLaw::SixteenBit, MissileLetGo::LetGo),
                    RECOVERED,
                );
                let _ = fly(&mut p);
                let d = (target.x - p.position.x).hypot(target.z - p.position.z);
                best = best.min(d);
                if p.target.is_none() {
                    break;
                }
            }
            best
        };
        let (pursuit, led) = (closest(None), closest(Some(walk)));
        assert!(pursuit > 500.0, "pursuit passes behind: {pursuit}");
        assert!(led < 100.0, "the lead meets it: {led}");
    }

    /// **Another's drawn missile turns less sharply under `RULE` 111, as the
    /// server's does** (Enhanced), unless it is a Streak: one tick's
    /// steering toward a point abeam, under the sluggish rule at a gain of
    /// a half, is half the recovered seeker's for an LRM and the whole of
    /// it for a Streak.
    #[test]
    fn a_drawn_missile_but_a_streak_turns_less_sharply_as_the_servers_does() {
        use mercs_sim::missile_agility::MissileAgility;
        use mercs_sim::missile_let_go::MissileLetGo;
        let seek = Seek {
            at: v(5_000.0, 0.0, 5_000.0),
            lead: None,
        };
        let pull =
            |streak: bool, agility: (MissileAgility, mercs_sim::missile_agility::Sluggish)| {
                let mut p = bolt(Vector3::default(), v(0.0, 0.0, 100.0));
                p.target = Some(9);
                p.weapon_type = 4;
                p.streak = streak;
                steer_drawn(
                    &mut p,
                    Some(seek),
                    (SeekerLaw::SixteenBit, MissileLetGo::LetGo),
                    agility,
                );
                p.acceleration
            };
        let sluggish = (
            MissileAgility::Sluggish,
            mercs_sim::missile_agility::Sluggish {
                gain: 0.5,
                within_ticks: f32::INFINITY,
            },
        );
        let (lrm, lrm_damped) = (pull(false, RECOVERED), pull(false, sluggish));
        assert!(lrm.x > 0.1, "the recovered seeker steers: {lrm:?}");
        assert_eq!(
            lrm_damped,
            v(lrm.x * 0.5, lrm.y * 0.5, lrm.z * 0.5),
            "an LRM at half"
        );
        assert_eq!(
            pull(true, sluggish),
            pull(true, RECOVERED),
            "a Streak as ever"
        );
    }

    /// **A shot ends where the server says it struck**: of the shooter's
    /// shots of the impact's kind, the one whose line passes nearest the
    /// impact, on reaching it; another shooter's or another kind's is left.
    #[test]
    fn a_shot_ends_at_its_impact() {
        let mut shots = OthersShots::default();
        let start = |x: f32, shooter: ActorId, kind: u8| Flying {
            projectile: bolt(v(x, 0.0, 0.0), v(0.0, 0.0, 100.0)),
            slot: 0,
            shooter,
            kind,
            ends_in: None,
            ends_at: None,
        };
        // Two of shooter 7's lasers side by side, one of shooter 8's, and
        // one of 7's of another kind on the same line.
        shots.flying = vec![
            start(0.0, 7, 3),
            start(500.0, 7, 3),
            start(500.0, 8, 3),
            start(500.0, 7, 9),
        ];
        let impact = ImpactEvent {
            id: 1,
            tick: 10,
            position: mercs_net::quant::quantise_position([500.0, 0.0, 1_000.0]),
            kind: 3,
            target: Some(9),
            shooter: 7,
        };
        assert!(shots.end_at(&impact));
        let ends: Vec<_> = shots.flying.iter().map(|f| f.ends_in).collect();
        assert_eq!(ends, vec![None, Some(10), None, None]);
        let step = |shots: &mut OthersShots| {
            for f in &mut shots.flying {
                if let Some(n) = f.ends_in.as_mut() {
                    *n -= 1;
                }
                let _ = fly(&mut f.projectile);
            }
            shots.flying.retain(|f| f.ends_in.is_none_or(|n| n >= 0));
        };
        for _ in 0..10 {
            step(&mut shots);
        }
        assert_eq!(shots.flying.len(), 4, "still short of the impact");
        step(&mut shots);
        assert_eq!(shots.flying.len(), 3, "gone on reaching it");
        // One the shot has passed ends at once.
        let behind = ImpactEvent {
            position: mercs_net::quant::quantise_position([0.0, 0.0, 0.0]),
            ..impact
        };
        assert!(shots.end_at(&behind));
        assert_eq!(shots.flying[0].ends_in, Some(0));
        // None of that shooter's kind left: unmatched.
        assert!(!shots.end_at(&ImpactEvent {
            kind: 200,
            ..impact
        }));
        assert_eq!(shots.counts.unmatched, 1);
    }

    /// **Every impact of a guided salvo ends a shot of its own** (round
    /// nine's missile-hang: the owner's Streaks that "sit still in space
    /// after having just missed a target for multiple seconds"). A salvo's
    /// missiles fly side by side, so several of the server's impacts can lie
    /// nearest one missile's line; one already sent to its impact is not
    /// taken again, or the salvo's others are left with none, fly on through
    /// the target as drawn (nothing else ends them), turn round under the
    /// seeker and crawl there until their life runs out.
    #[test]
    fn every_impact_of_a_guided_salvo_ends_a_shot_of_its_own() {
        let flying = [0.0_f32, 100.0, 200.0, 300.0]
            .into_iter()
            .map(|x| {
                let mut projectile = bolt(v(x, 0.0, 0.0), v(0.0, 0.0, 70.0));
                projectile.target = Some(9);
                Flying {
                    projectile,
                    slot: 0,
                    shooter: 7,
                    kind: 3,
                    ends_in: None,
                    ends_at: None,
                }
            })
            .collect();
        let mut shots = OthersShots {
            flying,
            ..OthersShots::default()
        };
        // Four impacts on the target, every one nearest the first's line.
        for (id, x) in [(1, -100.0_f32), (2, -50.0), (3, 0.0), (4, 50.0)] {
            let impact = ImpactEvent {
                id,
                tick: 30,
                position: mercs_net::quant::quantise_position([x, 0.0, 2_000.0]),
                kind: 3,
                target: Some(9),
                shooter: 7,
            };
            assert!(shots.end_at(&impact), "impact {id} matched");
        }
        let ended: Vec<bool> = shots
            .flying
            .iter()
            .map(|f| f.ends_at.is_some() || f.ends_in.is_some())
            .collect();
        assert_eq!(ended, vec![true; 4], "each missile sent to an impact");
        assert_eq!(shots.counts.ended, 4);
        // A fifth impact has no missile left to end.
        assert!(!shots.end_at(&ImpactEvent {
            id: 5,
            tick: 30,
            position: mercs_net::quant::quantise_position([0.0, 0.0, 2_000.0]),
            kind: 3,
            target: Some(9),
            shooter: 7,
        }));
        assert_eq!(shots.counts.unmatched, 1);
    }

    /// **Held until the others are drawn at its tick**: an event waits for
    /// the render tick; one far ahead of it (a stopped picture), or with no
    /// picture at all, is shown at once.
    #[test]
    fn events_wait_for_the_render_tick() {
        let mut shots = OthersShots::default();
        let fire = |tick| FireEvent {
            id: tick,
            tick,
            shooter: 7,
            weapon: 0,
            aim: [0; 3],
            target: None,
            first_of_cycle: true,
        };
        shots.hold_fire(fire(100));
        shots.hold_fire(fire(120));
        let stalled = 100 + 3 * TICKS_PER_SECOND as u32;
        shots.hold_fire(fire(stalled));
        let (now, _) = shots.release(Some(99.5));
        assert_eq!(
            now.iter().map(|f| f.tick).collect::<Vec<_>>(),
            vec![stalled]
        );
        let (now, _) = shots.release(Some(110.0));
        assert_eq!(now.iter().map(|f| f.tick).collect::<Vec<_>>(), vec![100]);
        let (now, _) = shots.release(None);
        assert_eq!(now.iter().map(|f| f.tick).collect::<Vec<_>>(), vec![120]);
    }

    /// A shot of the player's from the origin north at 100 a tick, flown
    /// one tick in an unbound pool (its move set).
    /// **His impacts are the server's**: of the prediction's sounds, the
    /// one its impact asked for where it struck is left out (the server's
    /// impact event is heard instead); his weapon's sound at the muzzle and
    /// a sound of the same resource elsewhere stay.
    #[test]
    fn his_impact_sounds_are_left_to_the_server() {
        let code = (0..64)
            .find(|&c| mercs_sim::effects::sound_at(c).is_some_and(|(s, _)| s > 0))
            .expect("an effect with a sound");
        let (sound, _) = mercs_sim::effects::sound_at(code).unwrap();
        let request = |resource, at: Vector3| mercs_sim::audio::SoundRequest {
            resource,
            cue: mercs_sim::audio::SoundCue::Unnamed,
            options: 0,
            position: Some(at),
            placement: mercs_sim::audio::Placement {
                delay_ticks: 0,
                volume: 100,
                pan: 64,
            },
        };
        let struck = v(500.0, 0.0, 9_000.0);
        let impact = projectiles::Impact {
            target: projectiles::GROUND_TARGET,
            source: 1,
            impact_effect: code,
            damage: 1.0,
            heat_payload: 0.0,
            position: struck,
            direction: v(0.0, 0.0, 1.0),
            weapon_type: 0,
            arrival: false,
            shot_down: false,
            entry: 0,
        };
        let sounds = [
            request(618, v(0.0, 300.0, 0.0)),
            request(sound, struck),
            request(sound, v(0.0, 0.0, 100.0)),
        ];
        let (kept, left) = without_impacts(&sounds, &[impact]);
        assert_eq!(left, 1);
        assert_eq!(kept, vec![sounds[0], sounds[2]]);
        let (all, none) = without_impacts(&sounds, &[]);
        assert_eq!((all.len(), none), (3, 0), "no impact, nothing left out");
    }

    fn own_pool(x: f32) -> ProjectilePool {
        let mut pool = ProjectilePool::new();
        let spawned = pool.spawn(projectiles::Spawn {
            position: v(x, 0.0, 0.0),
            velocity: v(0.0, 0.0, 100.0),
            acceleration: Vector3::default(),
            damage: 1.0,
            heat_payload: 0.0,
            source: 1,
            impact_effect: 3,
            lifetime_ticks: 200,
            cadence_remainder: 0,
            weapon_type: 1,
            streak: false,
            carries_light: false,
            target: None,
        });
        assert!(matches!(spawned, SpawnOutcome::Created(_)));
        let _ = pool.update(1, &[]);
        pool
    }

    /// **His shot stops in the Mech it struck**: one whose move enters
    /// another actor's volume is taken out of the drawn pool, and stays out
    /// of the next copy of the prediction's while it lives there; one that
    /// passes wide of it flies on.
    #[test]
    fn his_shot_stops_in_the_actor_it_strikes() {
        let mut own = OwnShots::default();
        // A Mech 5.5 m on, 2 m round.
        let mech = Target::cube(9, v(0.0, 0.0, 550.0), 200.0);
        let prediction = |ticks: u32, x: f32| {
            let mut pool = own_pool(x);
            for _ in 1..ticks {
                let _ = pool.update(1, &[]);
            }
            pool
        };
        let mut drawn = prediction(3, 0.0);
        own.stop(&mut drawn, 3, &[mech]);
        assert_eq!(drawn.live(), 1, "short of it");
        let mut drawn = prediction(4, 0.0);
        own.stop(&mut drawn, 4, &[mech]);
        assert_eq!(drawn.live(), 0, "its move entered it");
        assert_eq!(own.counts.at_actor, 1);
        let mut drawn = prediction(6, 0.0);
        own.stop(&mut drawn, 6, &[mech]);
        assert_eq!(drawn.live(), 0, "and it stays out");
        // Ten metres to the side it misses and flies on.
        let mut own = OwnShots::default();
        let mut drawn = prediction(6, 1_000.0);
        own.stop(&mut drawn, 6, &[mech]);
        assert_eq!(drawn.live(), 1);
    }

    /// **His shot ends where the server's impact for it landed**, on
    /// reaching it, when the drawn picture has nothing there to strike (an
    /// actor the server saw elsewhere).
    #[test]
    fn his_shot_ends_at_the_servers_impact() {
        let mut own = OwnShots::default();
        own.hold_impact(&ImpactEvent {
            id: 1,
            tick: 1,
            position: mercs_net::quant::quantise_position([0.0, 0.0, 450.0]),
            kind: 3,
            target: Some(9),
            shooter: 1,
        });
        let mut pool = own_pool(0.0);
        let mut gone_at = None;
        for tick in 1..=10 {
            let mut drawn = pool.clone();
            own.stop(&mut drawn, tick, &[]);
            if drawn.live() == 0 && gone_at.is_none() {
                gone_at = Some(pool.iter().next().map(|p| p.position.z));
            }
            let _ = pool.update(1, &[]);
        }
        assert_eq!(gone_at, Some(Some(500.0)), "the first step past 450");
        assert_eq!(own.counts.at_impact, 1);
    }
}
