//! **`MERCS_SELFTEST_STAND_AT`: the player stood at a point, and where he
//! is after**, a self-test instrument (ADR 0203, `RULE` 102's evidence: a
//! Mech stood beside a turned box, where both builds' world box held it up
//! and its own frame's holds nothing).
//!
//! `MERCS_SELFTEST_STAND_AT=<x>,<z>,<y>` (metres, the world's) stands the
//! player's Mech there at frame `MERCS_SELFTEST_STAND_FRAME` (60 by
//! default), its feet at `y`, and prints where he is every half second
//! after (`stand at: ...`), with the highest surface under the point at or
//! below the height he was stood at. Hold the Mech still with the
//! self-test's input (`MERCS_SELFTEST_HELD=0,0,0,0`) and run long enough to
//! see him settle (`MERCS_SELFTEST_SECONDS`). Nothing here runs without the
//! variable.

use mercs_sim::mission_runtime::MissionRuntime;
use mercs_sim::movement::Vector3;

/// The instrument's state: where to stand him, and from which frame.
#[derive(Debug, Default)]
pub struct Probe {
    at: Option<Vector3>,
    frame: u32,
}

impl Probe {
    /// From `MERCS_SELFTEST_STAND_AT=<x>,<z>,<y>`; idle without.
    pub fn from_env() -> Self {
        let at = std::env::var("MERCS_SELFTEST_STAND_AT").ok().and_then(|v| {
            let n: Vec<f32> = v.split(',').filter_map(|p| p.trim().parse().ok()).collect();
            (n.len() == 3).then(|| Vector3 {
                x: n[0] * 100.0,
                y: n[2] * 100.0,
                z: n[1] * 100.0,
            })
        });
        let frame = std::env::var("MERCS_SELFTEST_STAND_FRAME")
            .ok()
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(60);
        Self { at, frame }
    }

    /// One self-test frame: stand him there at the probe's frame, and say
    /// where he is every half second from then.
    pub fn frame(&self, runtime: &mut MissionRuntime, frame: u32) {
        let Some(at) = self.at else {
            return;
        };
        if frame < self.frame {
            return;
        }
        if frame == self.frame {
            place(runtime, at);
        }
        if (frame - self.frame) % 30 != 0 {
            return;
        }
        let mech = &runtime.pilots[0].mech;
        let under = runtime.support.height_below(at.x, at.z, at.y + 1.0);
        #[allow(clippy::cast_precision_loss)]
        let seconds = (frame - self.frame) as f32 / 60.0;
        println!(
            "stand at: {seconds:.1} s after standing at ({:.1}, {:.1}, {:.1}) m: at ({:.1}, {:.2}, {:.1}) m; the highest surface under the point {:.2} m",
            at.x / 100.0,
            at.y / 100.0,
            at.z / 100.0,
            mech.position.x / 100.0,
            mech.position.y / 100.0,
            mech.position.z / 100.0,
            under / 100.0
        );
    }
}

/// The player stood at `at`, standing, as the archive tests place a pilot
/// (`mercs-server`'s `freb_bridges`): his Mech, its integrated and
/// previous places, his placement and his target.
pub fn place(runtime: &mut MissionRuntime, at: Vector3) {
    {
        let pilot = &mut runtime.pilots[0];
        pilot.mech.position = at;
        pilot.mech.integrated_position = at;
        pilot.previous_position = at;
    }
    let Some(index) = runtime.pilots[0].actor_index else {
        return;
    };
    if let Some(placement) = runtime.actors.get_mut(index) {
        placement.x = at.x;
        placement.y = at.y;
        placement.z = at.z;
    }
    if let Some(Some(handle)) = runtime.actor_handles.get(index).copied() {
        runtime.world.set_position(handle, at);
    }
}
