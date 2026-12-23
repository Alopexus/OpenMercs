//! **A shattered rock's chunks, and the sparks off it** (item 10; the
//! owner, 2026-10-25: rocks shatter "into a few smaller rocks from the
//! library that tumble out and settle"; "machine guns take a few hits
//! (three or four) to break rocks, sparks on all hits. lasers (all types)
//! break rocks, but also make them glow as they break up. chunks thrown a
//! short distance by small lasers, chunks thrown far by large lasers";
//! "mech's contact breaks small rocks").
//!
//! A shattered rock is gone; in its place [`Shatter::chunks`] smaller copies
//! of its own model, a third to a half of its size and turned every way, fly out (as far as [`throw_of`] says for
//! what broke it), tumble, fall to the rock's ground and stay where they
//! settle, under a puff of dust ([`Shatter::dust`]). A laser's chunks no
//! longer glow, a detail rock's or a street prop's (the owner, 2026-11-09;
//! [`shatter_glows`]); [`SHATTER_GLOW_LEVER`] brings back the old glow as
//! they fly and cool over a few seconds ([`Shatter::glow`]). Like the
//! trees' bursts, the chunks are culled once the player has not seen them
//! for [`super::splinters::UNSEEN_SECONDS`].
//!
//! **Sparks** ([`Spark`]): every machine gun round that hits a rock
//! throws a few bright sparks that die in a third of a second.
//!
//! **A rock's break is heard** ([`BREAK_SOUND`]): the archive's `SMLEXPL2`,
//! at twice its speed at its own pitch, give or take 5% a rock, at half
//! volume (the owner: "SMLEXPL2-307.wav played at double speed at it's
//! standard pitch (plus or minus 5%) and volume reduced should be ok"),
//! from the rock, by the fight's distance law, on the project's own voices.
//!
//! Stateless, as the bursts are: placed by their record, their number and
//! the clock alone. Presentation only.

use super::splinters::{Piece, Placed, about, matrix, times, unit};

/// The archive's sound for a rock breaking: `SMLEXPL2`.
pub const BREAK_SOUND: i32 = 307;
/// Its tempo over its own, at its own pitch; how far its pitch strays a
/// rock, either way; its volume.
pub const BREAK_TEMPO: f64 = 2.0;
pub const BREAK_PITCH_SPREAD: f64 = 0.05;
pub const BREAK_VOLUME: f32 = 0.5;

/// A rock's break's pitch over the sound's own: within
/// [`BREAK_PITCH_SPREAD`] either way, by the rock.
#[must_use]
pub fn break_pitch(rock: u32) -> f64 {
    1.0 + BREAK_PITCH_SPREAD * (2.0 * unit(rock, 0, 77) - 1.0)
}

/// The fall, world units a second squared (9.8 m/s²).
const GRAVITY: f64 = 980.0;
/// A laser's chunks' glow when they break, and the seconds it takes to
/// cool to a third of it.
pub const GLOW: f64 = 0.4;
pub const COOLING: f64 = 1.2;
/// The sparks a machine gun round throws off a rock, and how long they
/// live.
pub const SPARKS: u32 = 7;
pub const SPARK_SECONDS: f64 = 0.33;
/// How long the dust hangs.
pub const DUST_SECONDS: f64 = 1.5;
/// The rocks any body's contact breaks, whatever its size: under a metre
/// tall.
pub const CONTACT_HEIGHT: f64 = 100.0;

/// **Whether a body's contact breaks a rock** `top` units tall: one under
/// [`CONTACT_HEIGHT`], or one shorter than the body's own box
/// (`body_height`, units). The first rule alone left every boulder, ice
/// cluster, shard and ribcage of the libraries standing (1.1 to 5.2 m
/// tall) while a Mech walked through it; the owner, checklists 24 and 29:
/// "the mech just walks through them and the rocks remain there [...] They
/// should break when stood on as well", "Likely impacts other solid props
/// too (ice crystals, bones)". A Mech's box stands 9 to 18 m, so it breaks
/// them all; a tank does not break a boulder taller than itself.
#[must_use]
pub fn contact_breaks(top: f64, body_height: f64) -> bool {
    top < CONTACT_HEIGHT || top < body_height
}
/// The machine gun's rounds that shatter a rock.
pub const MACHINE_GUN_HITS: u8 = 4;

/// **How far a breaker throws the chunks**: their mean speed, metres a
/// second, by the projectile's weapon type, or `None` for a weapon that
/// does not break a rock (a flamer, a NARC). A Mech's contact is
/// [`CONTACT_THROW`].
#[must_use]
pub fn throw_of(weapon_type: i32, falls: bool) -> Option<f64> {
    match weapon_type {
        // The lasers: small, medium, large.
        2 => Some(3.0),
        1 => Some(6.0),
        0 => Some(10.0),
        // The machine gun's last round.
        5 if falls => Some(4.0),
        // An autocannon, a gauss slug, a PPC.
        5..=7 => Some(8.0),
        // The missiles: an SRM, an LRM; a torpedo, an Arrow IV.
        3 | 4 => Some(10.0),
        9 | 10 => Some(14.0),
        _ => None,
    }
}

/// A Mech's or a vehicle's push: the chunks tumble out.
pub const CONTACT_THROW: f64 = 2.0;

/// Whether a weapon type's shattering made the chunks glow: the lasers.
/// The old rule, now only under the lever ([`shatter_glows`]).
#[must_use]
pub fn glows(weapon_type: i32) -> bool {
    matches!(weapon_type, 0..=2)
}

/// `MERCS_LASER_SHATTER_GLOW=on`: a laser's chunks of a detail rock or a
/// street prop glow as they fly, as they did before 2026-11-09 (the stills'
/// control); off by default.
pub const SHATTER_GLOW_LEVER: &str = "MERCS_LASER_SHATTER_GLOW";

/// `MERCS_LASER_ROCK_GLOW=on`: [`SHATTER_GLOW_LEVER`]'s first name (round
/// fourteen, the rocks alone), kept for the owner's checklists; it now
/// brings back the street props' glow too.
pub const ROCK_GLOW_LEVER: &str = "MERCS_LASER_ROCK_GLOW";

/// Whether [`SHATTER_GLOW_LEVER`] or [`ROCK_GLOW_LEVER`] is `on`, read once.
#[must_use]
pub fn shatter_glow_lever() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        [SHATTER_GLOW_LEVER, ROCK_GLOW_LEVER]
            .iter()
            .any(|name| std::env::var(name).is_ok_and(|v| v.trim().eq_ignore_ascii_case("on")))
    })
}

/// **Whether a shattered dressing's chunks glow when `weapon_type`
/// shatters it**, a detail rock's (the dressing's shot) or a street
/// prop's ([`super::urban::strike`]): never (the owner, 2026-11-09:
/// "the 'red hot glow' tint that we apply to detail rocks when they're shot
/// and shattered with lasers reads a bit strangely, so we'll remove the
/// colour change on them when hit with lasers"; then, of the street props'
/// chunks, "Yes, take it off them too"). A laser shatters them as any
/// weapon does, their throw, dust and sound their own. With `lever`
/// ([`shatter_glow_lever`]), a laser's glow as before ([`glows`]).
#[must_use]
pub fn shatter_glows(weapon_type: i32, lever: bool) -> bool {
    lever && glows(weapon_type)
}

/// One shattered rock: the rock (its copy), the tick, its foot and height,
/// world units, its copy's scale, the way the push went along the ground,
/// how hard the chunks are thrown (metres a second), whether they glow, and
/// whether the player has seen it lately.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shatter {
    pub rock: u32,
    pub tick: i32,
    pub foot: [f64; 3],
    pub height: f64,
    pub scale: f64,
    pub along: [f64; 2],
    pub throw: f64,
    pub glows: bool,
    pub seen: i32,
    pub culled: bool,
}

impl Shatter {
    /// How many chunks: four to six, by the rock.
    #[must_use]
    pub fn chunks(&self) -> u32 {
        4 + (unit(self.rock, 0, 99) * 3.0) as u32
    }

    /// The player's view at `tick`, as [`super::splinters::Burst::look`].
    pub fn look(&mut self, in_view: bool, tick: i32) {
        if self.culled {
            return;
        }
        if in_view {
            self.seen = tick;
        } else if f64::from(tick - self.seen) / super::STEPS_PER_SECOND
            > super::splinters::UNSEEN_SECONDS
        {
            self.culled = true;
        }
    }

    /// A chunk's glow `seconds` after the break: cooling from [`GLOW`].
    #[must_use]
    pub fn glow(&self, seconds: f64) -> f64 {
        if self.glows {
            GLOW * (-seconds.max(0.0) / COOLING).exp()
        } else {
            0.0
        }
    }

    /// The dust's size, `0` to `1`, `seconds` after the break: up at once,
    /// then thinning away over [`DUST_SECONDS`].
    #[must_use]
    pub fn dust(&self, seconds: f64) -> f64 {
        if (0.0..DUST_SECONDS).contains(&seconds) {
            (seconds / 0.15).min(1.0) * (1.0 - seconds / DUST_SECONDS)
        } else {
            0.0
        }
    }

    /// **Chunk `n` placed `seconds` after the break**: the rock's own
    /// model at a third to a half of its size, turned every way. It lands
    /// on the rock's ground and stays.
    #[must_use]
    pub fn chunk(&self, n: u32, seconds: f64) -> Placed {
        let r = |channel: u32| unit(self.rock ^ 0x0F0F_0000, n, channel);
        let share = 0.3 + 0.2 * r(2);
        let tall = self.height * share;
        let scale = self.scale * share;
        let spin = r(3) * std::f64::consts::TAU;
        let start = [
            self.foot[0] + spin.cos() * self.height * 0.25,
            self.foot[1] + self.height * (0.3 + 0.4 * r(4)),
            self.foot[2] + spin.sin() * self.height * 0.25,
        ];
        let speed = self.throw * 100.0 * (0.6 + 0.8 * r(5));
        let rise = 0.3 + 0.5 * r(6);
        let flat = (1.0 - rise * rise).sqrt();
        let mut velocity = [spin.cos() * flat, rise, spin.sin() * flat].map(|v| v * speed);
        velocity[0] += self.along[0] * speed * 0.5;
        velocity[2] += self.along[1] * speed * 0.5;
        // Down a third into its ground, as the scatter's rocks sit.
        let ground = self.foot[1] + tall * 0.2;
        let drop = (start[1] - ground).max(0.0);
        let landed =
            (velocity[1] + (velocity[1] * velocity[1] + 2.0 * GRAVITY * drop).sqrt()) / GRAVITY;
        let flying = seconds.max(0.0).min(landed);
        let mut at: [f64; 3] = std::array::from_fn(|i| start[i] + velocity[i] * flying);
        at[1] -= 0.5 * GRAVITY * flying * flying;
        let axis = [r(7) - 0.5, r(8) - 0.5, r(9) - 0.5];
        let first = about([r(10) - 0.5, r(11) - 0.5, r(12) - 0.5], r(13) * 6.0);
        let m = matrix(times(about(axis, (3.0 + 5.0 * r(14)) * flying), first));
        let rows = std::array::from_fn(|i| {
            [
                m[i][0] * scale,
                m[i][1] * scale,
                m[i][2] * scale,
                at[i] - m[i][1] * tall * 0.5,
            ]
        });
        Placed {
            piece: Piece::Branch,
            rows,
        }
    }
}

/// **One machine gun round's sparks off a rock**: where it struck, when,
/// and the way it flew.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spark {
    pub at: [f64; 3],
    pub tick: i32,
    pub along: [f64; 2],
    pub seed: u32,
}

impl Spark {
    /// Whether the sparks are out, `seconds` after the hit.
    #[must_use]
    pub fn over(&self, seconds: f64) -> bool {
        seconds > SPARK_SECONDS
    }

    /// **Spark `n` `seconds` after the hit**, as the splinter mesh's rows (a
    /// streak along its flight), and its glow; `None` once out.
    #[must_use]
    pub fn spark(&self, n: u32, seconds: f64) -> Option<([[f64; 4]; 3], f64)> {
        if seconds < 0.0 || self.over(seconds) {
            return None;
        }
        let r = |channel: u32| unit(self.seed, n, channel);
        let spin = r(1) * std::f64::consts::TAU;
        let rise = 0.1 + 0.8 * r(2);
        let flat = (1.0 - rise * rise).sqrt();
        let speed = 600.0 + 900.0 * r(3);
        // Back off the face it struck, and every way about it.
        let v = [
            spin.cos() * flat * speed - self.along[0] * speed * 0.4,
            rise * speed,
            spin.sin() * flat * speed - self.along[1] * speed * 0.4,
        ];
        let mut at: [f64; 3] = std::array::from_fn(|i| self.at[i] + v[i] * seconds);
        at[1] -= 0.5 * GRAVITY * seconds * seconds;
        // A streak along its flight, 30 to 50 cm, two centimetres thick.
        let length = 30.0 + 20.0 * r(4);
        let d = {
            let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-9);
            v.map(|c| c / l)
        };
        let x = {
            let c = [d[1], -d[0], 0.0];
            let l = (c[0] * c[0] + c[1] * c[1]).sqrt().max(1e-9);
            [c[0] / l, c[1] / l, 0.0]
        };
        let z = [
            x[1] * d[2] - x[2] * d[1],
            x[2] * d[0] - x[0] * d[2],
            x[0] * d[1] - x[1] * d[0],
        ];
        let thick = 2.0 / 0.05;
        let rows = std::array::from_fn(|i| [x[i] * thick, d[i] * length, z[i] * thick, at[i]]);
        let fade = 1.0 - seconds / SPARK_SECONDS;
        Some((rows, 8.0 * fade))
    }
}

impl crate::Client {
    /// **The rocks' breaks this frame**: each rock shattered since the last
    /// pass heard from where it stood by `listener`, held while `held`.
    pub(crate) fn hear_rock_breaks(&mut self, listener: crate::sound_tasks::Listener, held: bool) {
        let Some(dressing) = self.dressing.as_ref() else {
            return;
        };
        let cracks = dressing.cracks_due();
        if cracks.is_empty() {
            return;
        }
        let sound = dressing.rock_sound.get_or_init(|| {
            let sound = self.sound.archive_sound(BREAK_SOUND)?;
            let samples = super::fall_sound::stretched(&sound.samples, BREAK_TEMPO);
            Some(mercs_audio::own::OwnSound {
                samples: samples.into(),
                rate: sound.rate,
            })
        });
        let Some(sound) = sound.clone() else {
            return;
        };
        for (at, rock) in cracks {
            #[allow(clippy::cast_possible_truncation)]
            let at = mercs_sim::movement::Vector3 {
                x: at[0] as f32,
                y: at[1] as f32,
                z: at[2] as f32,
            };
            let (dx, dy, dz) = (
                at.x - listener.position.x,
                at.y - listener.position.y,
                at.z - listener.position.z,
            );
            let Some(gain) = self.sound.falloff.map_or(Some(1.0), |law| {
                law.gain((dx * dx + dy * dy + dz * dz).sqrt())
            }) else {
                continue;
            };
            let pan = self
                .sound
                .pan_for(listener.position, listener.heading_degrees, at);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let pitched = mercs_audio::own::OwnSound {
                samples: sound.samples.clone(),
                rate: (f64::from(sound.rate) * break_pitch(rock)).round() as u32,
            };
            self.sound.own_play(
                &pitched,
                mercs_audio::Kind::Effects,
                gain * BREAK_VOLUME,
                pan,
                held,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rocks_break_strays_within_five_percent_of_its_pitch() {
        let pitches: Vec<f64> = (0..200).map(break_pitch).collect();
        assert!(pitches.iter().all(|p| (0.95..=1.05).contains(p)));
        assert!(pitches.iter().any(|p| *p < 0.98) && pitches.iter().any(|p| *p > 1.02));
    }

    fn shatter(throw: f64) -> Shatter {
        Shatter {
            rock: 11,
            tick: 0,
            foot: [0.0; 3],
            height: 120.0,
            scale: 1.5,
            along: [1.0, 0.0],
            throw,
            glows: false,
            seen: 0,
            culled: false,
        }
    }

    /// Where every chunk settles, metres from the rock.
    fn reach(s: &Shatter) -> f64 {
        (0..s.chunks())
            .map(|n| {
                let p = s.chunk(n, 30.0);
                // A third to a half of the rock.
                let size = (0..3).map(|i| p.rows[i][0].powi(2)).sum::<f64>().sqrt();
                assert!((0.45..=0.75).contains(&size), "{size}");
                // Down on its ground.
                assert!(p.rows[1][3] < 120.0, "{p:?}");
                p.rows[0][3].hypot(p.rows[2][3]) / 100.0
            })
            .sum::<f64>()
            / f64::from(s.chunks())
    }

    #[test]
    fn a_large_laser_throws_the_chunks_farther_than_a_small_one() {
        let small = shatter(throw_of(2, false).unwrap());
        let large = shatter(throw_of(0, false).unwrap());
        assert!((4..=6).contains(&small.chunks()));
        assert!(
            reach(&large) > 2.0 * reach(&small),
            "{} {}",
            reach(&large),
            reach(&small)
        );
        // Still once down.
        assert_eq!(small.chunk(1, 30.0), small.chunk(1, 60.0));
    }

    /// A Mech breaks every rock of the libraries (the tallest 5.2 m, at
    /// scale), a tank those under its own height, and anything a rock
    /// under a metre.
    #[test]
    fn a_body_breaks_the_rocks_shorter_than_itself() {
        let (mech, tank) = (1_100.0, 260.0);
        for top in [25.0, 115.0, 207.0, 407.0, 519.0, 780.0] {
            assert!(contact_breaks(top, mech), "a Mech and a rock {top} tall");
        }
        assert!(contact_breaks(207.0, tank) && !contact_breaks(407.0, tank));
        assert!(contact_breaks(99.0, 50.0) && !contact_breaks(100.0, 50.0));
        assert!(
            !contact_breaks(1_200.0, mech),
            "a rock taller than the Mech stands"
        );
    }

    #[test]
    fn what_breaks_a_rock_and_what_glows() {
        assert!(throw_of(8, false).is_none(), "a flamer");
        assert!(throw_of(12, false).is_none(), "a NARC");
        assert!(throw_of(5, true).is_some(), "a machine gun's last round");
        assert!(glows(0) && glows(1) && glows(2) && !glows(4));
        let hot = Shatter {
            glows: true,
            ..shatter(10.0)
        };
        assert!(hot.glow(0.0) > hot.glow(1.0) && hot.glow(1.0) > hot.glow(4.0));
        assert_eq!(shatter(10.0).glow(0.0), 0.0);
        assert!(hot.dust(0.5) > 0.0 && hot.dust(DUST_SECONDS) == 0.0);
    }

    #[test]
    fn sparks_fly_and_go_out() {
        let s = Spark {
            at: [0.0, 100.0, 0.0],
            tick: 0,
            along: [1.0, 0.0],
            seed: 3,
        };
        let (early, glow) = s.spark(0, 0.05).unwrap();
        let (later, _) = s.spark(0, 0.2).unwrap();
        assert!(glow > 1.0);
        assert_ne!(early[0][3], later[0][3]);
        assert!(s.spark(0, SPARK_SECONDS + 0.01).is_none());
    }
}
