//! **A shockwave when a Mech's reactor goes up** (ADR 0289; the owner: "a
//! mech explosion shockwave effect ... Screenspace displacement effect that
//! expands out from the explosion origin before fading out"). Enhanced, the
//! desktop's flight, presentation only.
//!
//! **The event** is the simulation's own: a death lays its wreck at the
//! body (`EffectPool::ignite`, with the death effect, which a full pool may
//! refuse; the wreck is laid whatever the pool says). [`Shockwaves::observe`]
//! takes each wreck new since the last step where a destroyed Mech stands:
//! a vehicle's, a DropShip's and an emplacement's wrecks throw none, nor does
//! a building's blast (the death effect with no wreck). A replay steps the
//! same simulation and a net game's copy ignites the same death
//! (`presented.rs`), so both see every ring a flight does.
//!
//! **The ring** grows from the blast's middle at [`SPEED_LEVER`]'s speed,
//! its band [`WIDTH_LEVER`] across either side of its edge, the scene under
//! the band pushed outwards by [`STRENGTH_LEVER`]'s share of that width, the
//! push falling to nothing over [`LIFE_LEVER`]'s seconds. The device draws
//! it (`hardware::shockwave`): occluded by nearer geometry, never over the
//! cockpit, the nearest four at once.
//!
//! **Nothing of it is the simulation's**: the rings are the client's, kept
//! by tick, and nothing is recorded; Classic's look, a headset's eyes and
//! less flashing draw none (`compose_hardware`).

use mercs_sim::effects::EffectPool;
use mercs_sim::movement::Vector3;

/// **`MERCS_SHOCKWAVE=off|on|<scale>`**: the shockwave, off (`0` or `off`)
/// or on at a scale of its push (`on` is 1). Unset, the Options row's
/// (*Explosion shockwave*): on by default in a game played; a run under
/// no settings (a self-test, a review) draws none. From the next flight.
pub const LEVER: &str = "MERCS_SHOCKWAVE";
/// **`MERCS_SHOCKWAVE_SPEED=<metres a second>`**: how fast the ring grows,
/// [`DEFAULT_SPEED`] by default.
pub const SPEED_LEVER: &str = "MERCS_SHOCKWAVE_SPEED";
/// **`MERCS_SHOCKWAVE_WIDTH=<metres>`**: the band's half width either side
/// of the ring's edge, [`DEFAULT_WIDTH`] by default.
pub const WIDTH_LEVER: &str = "MERCS_SHOCKWAVE_WIDTH";
/// **`MERCS_SHOCKWAVE_STRENGTH=<share>`**: the push at its strongest as a
/// share of the band's half width on the screen, [`DEFAULT_STRENGTH`] by
/// default (held at 3% of the view's height, `hardware::shockwave`).
pub const STRENGTH_LEVER: &str = "MERCS_SHOCKWAVE_STRENGTH";
/// **`MERCS_SHOCKWAVE_LIFE=<seconds>`**: how long a ring lasts, its push
/// falling to nothing, [`DEFAULT_LIFE`] by default.
pub const LIFE_LEVER: &str = "MERCS_SHOCKWAVE_LIFE";

pub const DEFAULT_SPEED: f32 = 60.0;
pub const DEFAULT_WIDTH: f32 = 4.0;
pub const DEFAULT_STRENGTH: f32 = 1.0;
pub const DEFAULT_LIFE: f32 = 1.0;

/// The push eases in over this many seconds, so a ring is not born at
/// full strength at a point.
const EASE_IN: f32 = 0.06;

/// The most rings kept; the device draws the nearest four of them.
pub const MAX_KEPT: usize = 8;

/// The simulation's ticks a second.
const TICKS_PER_SECOND: f32 = 181.0;

/// World units a metre.
const UNITS_PER_METRE: f32 = 100.0;

/// **A Mech's size of blast**: the one number a ring is sized by, so a
/// building's or a DropShip's can follow with its own.
pub const MECH_SIZE: f32 = 1.0;

/// **The shockwave's look**: its push's scale and the four levers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    pub scale: f32,
    /// Metres a second.
    pub speed: f32,
    /// Metres, either side of the edge.
    pub width: f32,
    /// A share of the band's half width.
    pub strength: f32,
    /// Seconds.
    pub life: f32,
}

/// A lever's positive number, or `default`.
fn positive(word: Option<&str>, default: f32) -> f32 {
    word.and_then(|w| w.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .unwrap_or(default)
}

/// **The look the levers ask** (`get` the environment) over the Options
/// row (`page`: on, off, or `None` for a run under no settings): `None`,
/// off.
#[must_use]
pub fn look_of(get: impl Fn(&str) -> Option<String>, page: Option<bool>) -> Option<Look> {
    let scale = match get(LEVER).map(|w| w.trim().to_ascii_lowercase()) {
        Some(word) if word == "off" => return None,
        Some(word) if word == "on" || word == "auto" => 1.0,
        Some(word) => match word.parse::<f32>() {
            Ok(v) if v.is_finite() && v > 0.0 => v,
            Ok(_) => return None,
            Err(_) => page.unwrap_or(false).then_some(1.0)?,
        },
        None => page.unwrap_or(false).then_some(1.0)?,
    };
    Some(Look {
        scale,
        speed: positive(get(SPEED_LEVER).as_deref(), DEFAULT_SPEED),
        width: positive(get(WIDTH_LEVER).as_deref(), DEFAULT_WIDTH),
        strength: positive(get(STRENGTH_LEVER).as_deref(), DEFAULT_STRENGTH),
        life: positive(get(LIFE_LEVER).as_deref(), DEFAULT_LIFE),
    })
}

/// A flight's look, settled as it is built ([`settle`]).
static SETTLED: std::sync::Mutex<Option<Option<Look>>> = std::sync::Mutex::new(None);

/// The look in force: the flight's ([`settle`]), or before any flight the
/// environment's alone.
#[must_use]
pub fn look() -> Option<Look> {
    SETTLED
        .lock()
        .ok()
        .and_then(|settled| *settled)
        .unwrap_or_else(|| look_of(|name| std::env::var(name).ok(), None))
}

/// **A flight's shockwave, settled as it is built** (`build_mission`, with
/// the Options row the run plays under) and said.
pub fn settle(page: Option<bool>) -> Option<Look> {
    let look = look_of(|name| std::env::var(name).ok(), page);
    if let Ok(mut settled) = SETTLED.lock() {
        *settled = Some(look);
    }
    match look {
        Some(l) => println!(
            "shockwave: scale {}, {} m/s, band {} m either side, push {} of it, {} s \
             ({LEVER}, Enhanced flights)",
            l.scale, l.speed, l.width, l.strength, l.life
        ),
        None => println!("shockwave: off ({LEVER})"),
    }
    look
}

/// **A ring**: where the blast stood (world units), its tick, its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub at: [f64; 3],
    pub tick: i32,
    pub size: f32,
}

/// A wreck as it is known again a step later: its own handle and its place.
type WreckKey = (Option<u32>, [u32; 3]);

/// **The rings of a flight**: the wrecks already answered, and the rings
/// still growing.
#[derive(Debug, Default)]
pub struct Shockwaves {
    seen: Option<Vec<WreckKey>>,
    rings: Vec<Ring>,
}

/// How near a destroyed Mech must stand to a wreck to be its, in world
/// units (10 m: a death lays its wreck at the Mech's own place).
pub const WRECK_REACH: f32 = 1_000.0;

/// **Whether a destroyed Mech stands at `at`** in `runtime`, within
/// [`WRECK_REACH`] of its place or its body's origin: the pilots' and the
/// AI's, a Mech's class alone.
#[must_use]
pub fn mech_wreck_at(runtime: &mercs_sim::mission_runtime::MissionRuntime, at: Vector3) -> bool {
    let near = |p: Vector3| {
        let d = [p.x - at.x, p.y - at.y, p.z - at.z];
        d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < WRECK_REACH * WRECK_REACH
    };
    runtime
        .pilots
        .iter()
        .map(|pilot| &pilot.mech)
        .chain(runtime.ai.iter().map(|actor| &actor.mech))
        .any(|mech| {
            mech.destroyed && mech.is_mech() && (near(mech.position) || near(mech.classic_origin()))
        })
}

impl Shockwaves {
    /// **The step's Mech deaths, each a ring** at `tick`: every wreck laid
    /// since the last step where `mech_at` says a destroyed Mech stands
    /// ([`mech_wreck_at`]); the first look only learns the wrecks already
    /// lying. Rings past the longest life the levers allow are let go.
    pub fn observe(&mut self, effects: &EffectPool, tick: i32, mech_at: impl Fn(Vector3) -> bool) {
        let wrecks = effects.wrecks();
        let keys: Vec<WreckKey> = wrecks
            .iter()
            .map(|w| {
                (
                    w.of,
                    [w.position.x, w.position.y, w.position.z].map(f32::to_bits),
                )
            })
            .collect();
        if let Some(seen) = &self.seen {
            let fresh: Vec<Vector3> = wrecks
                .iter()
                .zip(&keys)
                .filter(|(_, key)| !seen.contains(key))
                .map(|(w, _)| w.position)
                .collect();
            for p in fresh {
                if mech_at(p) {
                    self.ring(
                        [f64::from(p.x), f64::from(p.y), f64::from(p.z)],
                        tick,
                        MECH_SIZE,
                    );
                }
            }
        }
        self.seen = Some(keys);
        let life = look().map_or(DEFAULT_LIFE, |l| l.life);
        self.rings
            .retain(|r| seconds(tick - r.tick) <= life.max(DEFAULT_LIFE) * 4.0);
    }

    /// A ring set off at `at` on `tick`, the oldest let go past
    /// [`MAX_KEPT`].
    pub fn ring(&mut self, at: [f64; 3], tick: i32, size: f32) {
        self.rings.push(Ring { at, tick, size });
        let excess = self.rings.len().saturating_sub(MAX_KEPT);
        self.rings.drain(..excess);
    }

    /// The rings kept.
    #[must_use]
    pub fn rings(&self) -> &[Ring] {
        &self.rings
    }

    /// **The rings live at `tick` about `eye`** (world units), as the device
    /// takes them: each one's radius by its age, its push faded by it.
    #[must_use]
    pub fn about(
        &self,
        eye: [f64; 3],
        tick: i32,
        look: &Look,
    ) -> Vec<mercs_render::device::Shockwave> {
        self.rings
            .iter()
            .filter_map(|ring| state(ring, eye, seconds(tick - ring.tick), look))
            .collect()
    }
}

/// Ticks as seconds.
#[allow(clippy::cast_precision_loss)]
fn seconds(ticks: i32) -> f32 {
    ticks as f32 / TICKS_PER_SECOND
}

/// **A ring `age` seconds on** about `eye`: `None` before it is set off and
/// once its life is over.
#[must_use]
pub fn state(
    ring: &Ring,
    eye: [f64; 3],
    age: f32,
    look: &Look,
) -> Option<mercs_render::device::Shockwave> {
    if age < 0.0 || age >= look.life {
        return None;
    }
    let fade = (1.0 - age / look.life) * (age / EASE_IN).min(1.0);
    #[allow(clippy::cast_possible_truncation)]
    let at = [0, 1, 2].map(|r| (ring.at[r] - eye[r]) as f32);
    Some(mercs_render::device::Shockwave {
        at,
        radius: look.speed * UNITS_PER_METRE * age * ring.size,
        width: look.width * UNITS_PER_METRE * ring.size,
        strength: look.scale * look.strength * fade,
    })
}

/// **`MERCS_SELFTEST_SHOCKWAVE=<forward m>,<age s>[,<bearing deg>]`**, or
/// several separated by `;` (a self-test's stills; ADR 0289): a Mech's
/// death set off `forward` metres from the player at that bearing from the
/// torso's heading (positive to the left), on the ground, through the
/// simulation's own death ([`EffectPool::ignite`]) and [`Shockwaves::observe`],
/// its ring then held `age` seconds on for the frames. Drawing only: it
/// stages after the run, before the frames are composed; with
/// `MERCS_SELFTEST_SHOCKWAVE_START` set, before the run instead, so a
/// profile's frames draw it (with a long [`LIFE_LEVER`] to hold it).
pub fn selftest_stage(client: &mut crate::Client, at_start: bool) {
    let Ok(value) = std::env::var("MERCS_SELFTEST_SHOCKWAVE") else {
        return;
    };
    if std::env::var_os("MERCS_SELFTEST_SHOCKWAVE_START").is_some() != at_start {
        return;
    }
    for one in value.split(';') {
        let n: Vec<f32> = one
            .split(',')
            .filter_map(|part| part.trim().parse().ok())
            .collect();
        let [forward, age, ..] = n[..] else {
            println!("selftest: MERCS_SELFTEST_SHOCKWAVE wants <forward m>,<age s>[,<bearing>]");
            continue;
        };
        let bearing = n.get(2).copied().unwrap_or(0.0);
        let heading = client.view_subject().torso_heading_degrees + bearing;
        let toward = crate::camera::direction(heading, 0.0);
        let mech = client.sim.runtime.pilots[0].mech.position;
        let (x, z) = (
            mech.x + toward.x * forward * UNITS_PER_METRE,
            mech.z + toward.z * forward * UNITS_PER_METRE,
        );
        let y = client.sim.runtime.support.height_at(x, z, mech.y) + 300.0;
        let at = mercs_sim::movement::Vector3 { x, y, z };
        let tick = client.sim.runtime.tick;
        // Before the run no step has looked yet, and a first look only
        // learns the wrecks already lying: look once before setting it off.
        client
            .shockwaves
            .observe(&client.sim.runtime.effects, tick, |_| false);
        let outcome = client.sim.runtime.effects.ignite(at, None, None);
        let before = client.shockwaves.rings().len();
        // A Mech's death staged where no Mech stands: every new wreck is one.
        client
            .shockwaves
            .observe(&client.sim.runtime.effects, tick, |_| true);
        // Held `age` seconds on: set off that long before the frames.
        #[allow(clippy::cast_possible_truncation)]
        let back = (age * TICKS_PER_SECOND).round() as i32;
        let thrown = client.shockwaves.rings.len() - before;
        for ring in client.shockwaves.rings.iter_mut().skip(before) {
            ring.tick -= back;
        }
        println!(
            "selftest: shockwave: a death set off at {at:?} ({outcome:?}), {thrown} ring(s) held {age} s on"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_sim::effects::DEATH_INDEX;

    const LOOK: Look = Look {
        scale: 1.0,
        speed: DEFAULT_SPEED,
        width: DEFAULT_WIDTH,
        strength: DEFAULT_STRENGTH,
        life: DEFAULT_LIFE,
    };

    fn pool() -> EffectPool {
        #[allow(clippy::cast_sign_loss)]
        let death = DEATH_INDEX as usize;
        // One slot for the death's effect: a second death at once is
        // refused it, and lays its wreck all the same.
        EffectPool::bind([death, 3, 3])
    }

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    /// **A Mech's death reaches the effect** (the simulation's own call, as
    /// a flight, a replay and a net game's copy make it): one ring where it
    /// stood, at its tick, once, a second Mech's too though the pool refused
    /// its blast; a vehicle's death, an emplacement's, a missile's blast and
    /// a building's (the death effect with no wreck) throw none.
    #[test]
    fn a_mechs_death_throws_one_ring_and_nothing_else_does() {
        let mut effects = pool();
        let mut waves = Shockwaves::default();
        let (hips, other, car, gun) = (
            v(2_000.0, 700.0, -3_000.0),
            v(-4_000.0, 650.0, 1_000.0),
            v(500.0, 100.0, 500.0),
            v(-900.0, 0.0, 300.0),
        );
        let mechs = [hips, other];
        let mech_at = |at: Vector3| mechs.contains(&at);
        waves.observe(&effects, 10, mech_at);
        assert!(waves.rings().is_empty());
        effects.ignite(hips, Some(7), None);
        effects.ignite(car, Some(8), None);
        effects.smoulder(gun, Some(9), None);
        effects.spawn(3, v(0.0, 0.0, 0.0), None);
        effects.spawn(DEATH_INDEX, v(9_000.0, 0.0, 0.0), None);
        waves.observe(&effects, 20, mech_at);
        assert_eq!(
            waves.rings(),
            &[Ring {
                at: [2_000.0, 700.0, -3_000.0],
                tick: 20,
                size: MECH_SIZE
            }]
        );
        // The same wreck seen again is not a second ring.
        waves.observe(&effects, 21, mech_at);
        assert_eq!(waves.rings().len(), 1);
        // A second Mech whose blast the full pool refused.
        let refused = effects.ignite(other, Some(11), None);
        assert!(!matches!(
            refused,
            mercs_sim::effects::SpawnOutcome::Created(_)
        ));
        waves.observe(&effects, 30, mech_at);
        assert_eq!(waves.rings().len(), 2);
        assert_eq!(waves.rings()[1].tick, 30);
        // Wrecks already lying when the flight is first seen ring none.
        let mut late = Shockwaves::default();
        late.observe(&effects, 40, mech_at);
        assert!(late.rings().is_empty());
    }

    /// **The ring grows at its speed and its push falls to nothing over
    /// its life**, eased in from its birth.
    #[test]
    fn the_ring_grows_and_fades_over_its_life() {
        let ring = Ring {
            at: [1_000.0, 0.0, 0.0],
            tick: 0,
            size: 1.0,
        };
        let eye = [0.0, 0.0, 0.0];
        let half = state(&ring, eye, 0.5, &LOOK).expect("half way");
        assert_eq!(half.at, [1_000.0, 0.0, 0.0]);
        assert!((half.radius - 3_000.0).abs() < 0.01);
        assert!((half.width - 400.0).abs() < 0.01);
        assert!((half.strength - 0.5).abs() < 1e-5);
        let born = state(&ring, eye, 0.0, &LOOK).expect("born");
        assert_eq!(born.strength, 0.0);
        let late = state(&ring, eye, 0.9, &LOOK).expect("late");
        assert!(late.strength < half.strength && late.strength > 0.0);
        assert_eq!(state(&ring, eye, 1.0, &LOOK), None);
        assert_eq!(state(&ring, eye, -0.1, &LOOK), None);
        let mut waves = Shockwaves::default();
        waves.ring(ring.at, 0, 1.0);
        assert_eq!(waves.about(eye, 90, &LOOK).len(), 1);
        assert!(waves.about(eye, 181, &LOOK).is_empty());
        for k in 0..20 {
            waves.ring(ring.at, k, 1.0);
        }
        assert_eq!(waves.rings().len(), MAX_KEPT);
    }

    /// **The option and the lever**: on by the row in a game played, off
    /// by it or under no settings; `off` and `0` turn it off whatever the
    /// row says, a number scales it, and the four levers set the look.
    #[test]
    fn the_option_turns_it_off_and_the_levers_set_it() {
        let none = |_: &str| None;
        assert_eq!(look_of(none, Some(true)), Some(LOOK));
        assert_eq!(look_of(none, Some(false)), None);
        assert_eq!(look_of(none, None), None);
        let off = |name: &str| (name == LEVER).then(|| "off".to_string());
        assert_eq!(look_of(off, Some(true)), None);
        let zero = |name: &str| (name == LEVER).then(|| "0".to_string());
        assert_eq!(look_of(zero, Some(true)), None);
        let on = |name: &str| (name == LEVER).then(|| "on".to_string());
        assert_eq!(look_of(on, None), Some(LOOK));
        let tuned = |name: &str| match name {
            LEVER => Some("2".to_string()),
            SPEED_LEVER => Some("80".to_string()),
            WIDTH_LEVER => Some("5".to_string()),
            STRENGTH_LEVER => Some("0.4".to_string()),
            LIFE_LEVER => Some("1.5".to_string()),
            _ => None,
        };
        assert_eq!(
            look_of(tuned, Some(false)),
            Some(Look {
                scale: 2.0,
                speed: 80.0,
                width: 5.0,
                strength: 0.4,
                life: 1.5
            })
        );
    }
}
