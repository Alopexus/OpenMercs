//! **The staged heavy fight** (ADR 0145's cost run, [`super::debris_review::cost`]):
//! up to three of the scene's AI Mechs stood side by side ahead of the
//! player and killed half a second apart, a missile salvo of six impacts
//! among them every third of a second for two seconds, and with the
//! projectiles' volleys a volley of real rounds every quarter second for
//! three. [`Fight`] holds where everything stands and stages a tick of it.
//!
//! **In the window** (`MERCS_STAGE_FIGHT=<second>[,<rounds>]`, the Mali
//! lane, 2026-11-30): the same fight staged over a played scene (`--scene`)
//! from that second of its flight, the player held where it then stands, so
//! a heavy fight is drawn in frames the window presents. A phone's governor
//! sets its clocks from presented frames, and the off-screen cost run
//! presents none. Each round is six seconds (the volleys and the salvos
//! again; the Mechs die in the first); the player is held to the scene's
//! end. Staged once a frame, so an event lands up to a frame late. An
//! instrument: nothing reads the lever outside a scene.

use std::cell::RefCell;

use mercs_sim::movement::Vector3;

use super::debris_review::fire;
use super::helicopter_review::{aim, stand};
use crate::Client;

/// The window's lever: the flight's second the fight starts at, and how
/// many six-second rounds of it (1 if not given).
pub const LEVER: &str = "MERCS_STAGE_FIGHT";

/// A round's ticks in the window: six seconds.
const ROUND: u32 = 1_086;

/// **Where the staged fight stands**: the player, the Mechs' slots and
/// posts, the middle of them and the point the player looks at.
#[derive(Debug, Clone)]
pub(super) struct Fight {
    pub me: Vector3,
    pub slots: Vec<usize>,
    pub posts: Vec<Vector3>,
    pub centre: Vector3,
    pub target: Vector3,
    /// The projectiles' volleys with it (`MERCS_DEBRIS_REVIEW_COST_FIRE=1`).
    pub firing: bool,
}

/// **How many Mechs the fight stands** (`MERCS_DEBRIS_REVIEW_COST_MECHS`,
/// 1 to 12; 3 unset): the lights' cost with six lit Mechs in view (ADR 0261
/// amended). An instrument.
fn staged() -> usize {
    std::env::var("MERCS_DEBRIS_REVIEW_COST_MECHS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|n| (1..=12).contains(n))
        .unwrap_or(3)
}

impl Fight {
    /// The fight `range` ahead of a player standing at `me` and facing
    /// `heading` (radians): the first three live ground Mechs (or
    /// [`staged`]'s), 15 m apart.
    #[allow(clippy::cast_precision_loss)]
    pub(super) fn ahead(
        client: &Client,
        me: Vector3,
        heading: f32,
        range: f32,
        firing: bool,
    ) -> Self {
        let (ahead, across) = (
            (heading.sin(), heading.cos()),
            (heading.cos(), -heading.sin()),
        );
        let mut slots: Vec<usize> = (0..client.runtime.ai.len())
            .filter(|slot| {
                let m = &client.runtime.ai[*slot].mech;
                m.is_mech() && !m.flies() && !m.destroyed
            })
            .collect();
        // Asked for a number: the Mechs drawn remade first (the lights'
        // cost wants lit Mechs in view), each named.
        let asked = std::env::var("MERCS_DEBRIS_REVIEW_COST_MECHS").is_ok();
        let remade = |slot: usize| {
            client
                .drawn_chassis(client.runtime.ai[slot].actor_index)
                .zip(client.remade.as_ref())
                .is_some_and(|(chassis, mission)| mission.draws(chassis))
        };
        // `MERCS_DEBRIS_REVIEW_COST_ARCHIVE=1`: only the Mechs with no remade
        // package of their own (drawn as the archive draws them, or in the
        // remade paint, ADR 0265): the archive paint's cost with one, three
        // and six in view. An instrument.
        let archive_only =
            std::env::var("MERCS_DEBRIS_REVIEW_COST_ARCHIVE").is_ok_and(|v| v.trim() == "1");
        let packaged = |slot: usize| {
            client
                .drawn_chassis(client.runtime.ai[slot].actor_index)
                .zip(client.remade.as_ref())
                .is_some_and(|(chassis, mission)| {
                    mission.draws(chassis) && !mission.draws_archive_paint(chassis)
                })
        };
        if archive_only {
            slots.retain(|&slot| !packaged(slot));
        } else if asked {
            slots.sort_by_key(|&slot| !remade(slot));
        }
        slots.truncate(staged());
        if asked || archive_only {
            for &slot in &slots {
                println!(
                    "staged fight: slot {slot} {} ({})",
                    client
                        .drawn_chassis(client.runtime.ai[slot].actor_index)
                        .unwrap_or("?"),
                    if packaged(slot) {
                        "remade"
                    } else if remade(slot) {
                        "the archive's, in the remade paint"
                    } else {
                        "the archive's"
                    }
                );
            }
        }
        // Rows of three, 15 m apart, each row 15 m further and half a
        // place across (the first row the fight as it always stood).
        let posts: Vec<Vector3> = (0..slots.len())
            .map(|k| {
                let (row, col) = ((k / 3) as f32, (k % 3) as f32);
                let side = (col - 1.0) * 1_500.0 + (row % 2.0) * 750.0;
                let out = range + row * 1_500.0;
                let (x, z) = (
                    me.x + ahead.0 * out + across.0 * side,
                    me.z + ahead.1 * out + across.1 * side,
                );
                Vector3 {
                    x,
                    y: client.runtime.support.height_below(x, z, 1.0e6),
                    z,
                }
            })
            .collect();
        let centre = Vector3 {
            x: me.x + ahead.0 * range,
            y: client.runtime.support.height_below(
                me.x + ahead.0 * range,
                me.z + ahead.1 * range,
                1.0e6,
            ),
            z: me.z + ahead.1 * range,
        };
        let target = Vector3 {
            y: centre.y + 400.0,
            ..centre
        };
        Self {
            me,
            slots,
            posts,
            centre,
            target,
            firing,
        }
    }

    /// **Everything held in place**: the live Mechs on their posts at rest,
    /// the player where it stands, whole, looking at the fight.
    pub(super) fn hold(&self, client: &mut Client) {
        for (k, &slot) in self.slots.iter().enumerate() {
            let m = &mut client.runtime.ai[slot].mech;
            if !m.destroyed {
                m.position = self.posts[k];
                m.integrated_position = self.posts[k];
                m.motion_x.velocity = 0.0;
                m.motion_z.velocity = 0.0;
            }
        }
        stand(client, self.me.x, self.me.z, self.target);
        aim(client, self.target);
    }

    /// **The tick `since` the fight's start**: each Mech killed half a
    /// second after the last (where `kills`), the volleys, the salvos.
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    pub(super) fn events(&self, client: &mut Client, since: u32, kills: bool) {
        if kills {
            for (k, &slot) in self.slots.iter().enumerate() {
                if since == k as u32 * 90 {
                    let torso = mercs_sim::damage::BodyLocation::CenterTorso as usize;
                    client.runtime.ai[slot].mech.sections[torso].internal = 0.0;
                }
            }
        }
        // `_COST_FIRE`: the projectiles' volleys.
        if self.firing && since < 543 && since % 45 == 0 {
            let volley = since / 45;
            let mut volley_shots: Vec<(&str, u32)> = vec![
                ("LLAS", 2),
                ("PPC", 1),
                ("GAUSS", 1),
                ("AC20", 1),
                ("AC5", 1),
                ("MGun", 4),
                ("FLAMER", 5),
            ];
            if volley == 1 || volley == 7 {
                volley_shots.push(("LRM20", 20));
            }
            for (name, count) in volley_shots {
                for n in 0..count {
                    let a = (n as f32 * 1.3 + volley as f32 * 0.7).sin();
                    let b = (n as f32 * 2.1 + volley as f32 * 0.4).cos();
                    let to = Vector3 {
                        x: self.centre.x + a * 1_800.0,
                        y: self.centre.y + 300.0,
                        z: self.centre.z + b * 1_000.0,
                    };
                    fire(client, name, to);
                }
            }
        }
        // A salvo every third of a second for two seconds.
        if since < 362 && since % 60 == 0 {
            let tick = since + super::debris_review::COST_START;
            for n in 0..6u32 {
                let a = (n as f32 * 1.7 + tick as f32 * 0.37).sin();
                let b = (n as f32 * 2.3 + tick as f32 * 0.21).cos();
                let x = self.centre.x + a * 1_800.0;
                let z = self.centre.z + b * 1_200.0;
                let y = client.runtime.support.height_below(x, z, 1.0e6);
                client.runtime.effects.spawn(3, Vector3 { x, y, z }, None);
            }
        }
    }
}

/// [`LEVER`]'s words: the starting tick and the rounds.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn asked_of(word: Option<&str>) -> Option<(u32, u32)> {
    let word = word?;
    let mut parts = word.split(',').map(str::trim);
    let second = parts.next()?.parse::<f32>().ok().filter(|s| *s >= 0.0)?;
    let rounds = match parts.next() {
        Some(n) => n.parse::<u32>().ok().filter(|n| *n > 0)?,
        None => 1,
    };
    Some((
        (second * crate::scene::TICKS_PER_SECOND).round() as u32,
        rounds,
    ))
}

fn asked() -> Option<(u32, u32)> {
    static READ: std::sync::OnceLock<Option<(u32, u32)>> = std::sync::OnceLock::new();
    *READ.get_or_init(|| asked_of(std::env::var(LEVER).ok().as_deref()))
}

/// The window's fight once it has begun, and the last tick staged.
struct Staged {
    fight: Fight,
    last: u32,
}

thread_local! {
    static STAGED: RefCell<Option<Staged>> = const { RefCell::new(None) };
}

/// **A frame of a played scene** ([`LEVER`]): from the asked second the
/// fight is set ahead of the player where it then stands, held there, and
/// every tick since the last frame's staged.
#[allow(clippy::cast_sign_loss)]
pub fn window_frame(client: &mut Client) {
    let Some((start, rounds)) = asked() else {
        return;
    };
    let tick = client.runtime.tick.max(0) as u32;
    if client.scene.is_none() || tick < start {
        return;
    }
    STAGED.with(|held| {
        let mut held = held.borrow_mut();
        let staged = held.get_or_insert_with(|| {
            let mech = &client.runtime.pilots[0].mech;
            let (me, heading) = (mech.position, mech.heading_degrees.to_radians());
            let range = super::debris_review::range();
            let fight = Fight::ahead(client, me, heading, range, true);
            println!(
                "staged fight: {} Mechs killed {:.0} m ahead from {:.1} s of the flight, {rounds} rounds of volleys and salvos ({LEVER}); the player stands at {:.2},{:.2},{:.2} (MERCS_DEBRIS_REVIEW_STAND's x, z in metres and heading in degrees, for the cost run's stills of the same place)",
                fight.slots.len(),
                range / 100.0,
                f64::from(tick) / f64::from(crate::scene::TICKS_PER_SECOND),
                me.x / 100.0,
                me.z / 100.0,
                mech.heading_degrees,
            );
            Staged {
                fight,
                last: tick.saturating_sub(1),
            }
        });
        staged.fight.hold(client);
        for t in staged.last + 1..=tick {
            let since = t - start;
            if since < rounds * ROUND {
                staged.fight.events(client, since % ROUND, since < ROUND);
            }
        }
        staged.last = tick;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lever_gives_a_tick_and_rounds() {
        assert_eq!(asked_of(None), None);
        assert_eq!(asked_of(Some("8")), Some((1_448, 1)));
        assert_eq!(asked_of(Some("8, 3")), Some((1_448, 3)));
        assert_eq!(asked_of(Some("0.5,2")), Some((91, 2)));
        // A word that is no second, or no round, stages nothing.
        assert_eq!(asked_of(Some("on")), None);
        assert_eq!(asked_of(Some("8,0")), None);
        assert_eq!(asked_of(Some("-1")), None);
    }
}
