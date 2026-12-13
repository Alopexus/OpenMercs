//! **Every landing heard** (the owner on checklist 10, 7.3, 2026-12-11: "The
//! landing sounds are fine though didn't seem to trigger all that
//! consistently upon landings, even from very high drops."; an Enhanced
//! departure, the remade library's `landing_floor`).
//!
//! The archive asks for a landing's sound only on an impact faster than
//! `LANDING_SOUND_SPEED` (-5.38 world units a tick, about 9.7 m/s: the
//! physical update's landing arm, `0x1003969B`), so a Mech that comes down
//! from under about five metres, or brakes its fall with its jets, lands in
//! silence, in the original as here (lane sfxa's replays of his flights:
//! three of his eight landings). Where the library names a floor, a Mech
//! touching down faster than it and slower than the archive's threshold
//! takes the soft landing's sound (251) at its own place, as the
//! simulation's request is made, so the library plays it by whose it is and
//! the view. A landing the simulation asked for is left to it.
//!
//! **Presentation, not simulation**: the request joins the step's own (as
//! the player's gait sounds do) and nothing of the simulation reads it.
//! Classic has no library and so no floor; the flown manifests have none.

use mercs_sim::audio::{LANDING_HARD_SOUND, LANDING_SOFT_SOUND};
use mercs_sim::movement::Vector3;

impl super::Client {
    /// After each step: every Mech's touch-down (unsupported the step
    /// before, supported now, not a wreck), its impact the vertical speed
    /// the step before left it, and a soft landing asked for where the
    /// library's floor says and the simulation asked for none.
    pub(super) fn hear_every_landing(&mut self) {
        let runtime = &self.sim.runtime;
        let mechs: Vec<(Vector3, bool, f32, bool)> = std::iter::once(&runtime.pilots[0].mech)
            .chain(runtime.ai.iter().map(|actor| &actor.mech))
            .map(|m| (m.position, m.supported, m.motion_y.velocity, m.destroyed))
            .collect();
        self.landing_watch.resize(mechs.len(), None);
        let mut touchdowns = Vec::new();
        for (index, &(at, supported, velocity, destroyed)) in mechs.iter().enumerate() {
            let before = self.landing_watch[index].replace((supported, velocity));
            if let Some((false, impact)) = before
                && supported
                && !destroyed
            {
                touchdowns.push((index, at, impact));
            }
        }
        let Some((floor, trace)) = self.sound.landing_floor() else {
            return;
        };
        for (index, at, impact) in touchdowns {
            let asked = self.sim.runtime.sounds.iter().find(|request| {
                matches!(request.resource, LANDING_HARD_SOUND | LANDING_SOFT_SOUND)
                    && request.position.is_some_and(|p| {
                        let (dx, dy, dz) = (p.x - at.x, p.y - at.y, p.z - at.z);
                        (dx * dx + dy * dy + dz * dz).sqrt()
                            <= crate::sound_library::OWN_REACH_UNITS
                    })
            });
            let adds = asked.is_none() && impact < floor;
            if trace {
                let who = if index == 0 {
                    "the player".to_owned()
                } else {
                    format!("AI {}", index - 1)
                };
                println!(
                    "audio landing: {who} touched down at tick {} at y {:.0}, {impact:.2} units a tick: {}",
                    self.sim.runtime.tick,
                    at.y,
                    match asked {
                        Some(request) => format!("the simulation asked for {}", request.resource),
                        None if adds => format!(
                            "none asked; the library's floor {floor:.2} adds {LANDING_SOFT_SOUND}"
                        ),
                        None => format!("none asked; under the library's floor {floor:.2}"),
                    }
                );
            }
            if adds {
                self.sim
                    .runtime
                    .request_sound(LANDING_SOFT_SOUND, 0, Some(at));
            }
        }
    }
}
