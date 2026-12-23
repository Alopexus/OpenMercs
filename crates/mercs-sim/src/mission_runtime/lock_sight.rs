//! **A missile lock needs a sight line**: the owner's rule of 2026-10-13, a
//! correction in both presets since his Q14 of 2026-10-14 ("Yes, classic
//! too."; [ADR 0051](../../../../docs/decisions/0051-a-lock-for-any-launcher.md),
//! its sight-line section).
//!
//! **The original asks the world nothing.** Read in both builds: the lock
//! update (16-bit `0x1006D794`, 8-bit `0x10061740`) calls only the range
//! test and the C library's `fmod`/`fabs` in the 16-bit build and nothing at
//! all in the 8-bit one; the contact refresh that hands it the target's
//! position and angles calls no world query either; and the world ray
//! (16-bit `0x10018AD5`, 8-bit `0x10011930`) has seven callers in each build,
//! none on the lock's path. So a target behind a hill or a building is
//! locked, held and fired at as one in the open is.
//!
//! **Under the rule the lock is neither earned nor held while the line is
//! blocked.** The recovered update ([`crate::target_lock`]) is handed the
//! conditions with the target out of band, which is the path it already
//! takes when the aim leaves the cone: the lock bit goes on that update, the
//! cone bit with it, and the dwell climbs back at the rate it counted down,
//! so a target that steps out from behind the ridge before the dwell has
//! climbed all the way back is locked again for the rest of it. Nothing else
//! changes: the band, the cone and the dwell are the original's, and a
//! missile already in flight keeps the seeker its cycle latched.
//!
//! **A NARC beacon's lock holds through cover** (his Q15): the recovered
//! update locks a beaconed target before it reads the band or the aim, and
//! the line is not asked for it either, so missiles fired with the torso
//! pitched up can climb over a crest and come down on a target behind it.
//! The rule's first form (`RULE` 18 and 19) refused it, but nothing planted
//! a beacon then ([`super::StandIns::narc_plants_beacon`]), so no flight
//! recorded under it could tell the two apart.
//!
//! **The line** runs from the player's eye, the chassis's aim node carried by
//! its torso (`EYEO`, the point the crosshair looks from; the muzzle-height
//! stand-in where a chassis authors none), to the point the AI's line of
//! fire aims at: an actor's centre mass, or the middle of a static's own
//! collider. It is the AI's line-of-fire search
//! ([`MissionRuntime::line_of_fire_blocker`], ADR 0035), so what blocks one
//! blocks the other: every live scenery collider (structures, the remade and
//! the archive's sheets, the ground relief's tiles, built along the line
//! before it is cast), a collider with polygons by its surface and only
//! short of the target by more than [`super::LINE_OF_FIRE_TARGET_GROUND`],
//! the target's own colliders never. To that it adds **the floor plane**,
//! as the reticle ray has it ([`MissionRuntime::aim_reach`]): blocked where
//! the line goes down through `y = 0` that far short of the target, except
//! where the relief is raised, which stands in for the floor there. Actors
//! are not obstacles, as they are not to the line of fire.
//!
//! **It is asked only when it can change the answer**: while the update
//! would otherwise count the dwell or hold the lock, that is with a guided
//! weapon, a lockable target in band and the aim in the cone, and no beacon
//! it spares. Elsewhere the update gives up the lock by itself.

use super::{LINE_OF_FIRE_TARGET_GROUND, MissionRuntime, TargetHandle};
use crate::movement::Vector3;
use crate::target_lock::{LOCK_CONE_DEGREES, LockConditions};
use mercs_maths::Maths;

/// What blocked a lock's sight line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SightBlock {
    /// The flat floor at `y = 0`, where nothing raised stands in for it.
    Floor,
    /// A scenery collider, by its index in [`MissionRuntime::scenery`]: a
    /// structure, a sheet or a relief tile.
    Scenery(usize),
}

/// What the lock's sight line found on the last update that asked it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LockSight {
    /// The tick of that update; `None` before the rule has asked anything.
    pub tick: Option<i32>,
    /// What blocked the line then, or `None` where it was clear.
    pub blocked: Option<SightBlock>,
    /// How many updates have asked it, and how many of them found it
    /// blocked, since the mission began: the rule's cost and its effect.
    pub asked: u64,
    pub refused: u64,
}

impl MissionRuntime {
    /// **The conditions the recovered lock update is handed**: `gathered` as
    /// it is, or, under the rule and with the sight line blocked, the target
    /// out of band and without its beacon. Records what the line found in
    /// [`MissionRuntime::player_lock_sight`].
    pub(super) fn lock_sight_gate(
        &mut self,
        p: usize,
        gathered: &LockConditions,
        handle: Option<TargetHandle>,
    ) -> LockConditions {
        let mut handed = *gathered;
        if !self.stand_ins.lock_needs_sight || !gathered.guided || !gathered.target {
            return handed;
        }
        // **A beacon's lock holds through cover** (the owner's Q15): the
        // recovered update locks a beaconed target before it reads the band
        // or the aim (16-bit `0x1006D8A6`, 8-bit `0x100617C8`), and the line
        // is not asked for it either.
        if gathered.beacon {
            return handed;
        }
        let in_cone = gathered.in_band
            && gathered.yaw_error_degrees.abs() < LOCK_CONE_DEGREES
            && gathered.pitch_error_degrees.abs() < LOCK_CONE_DEGREES;
        if !(in_cone || gathered.beacon) {
            return handed;
        }
        let Some(handle) = handle else {
            return handed;
        };
        let blocked = self.lock_sight_blocked(p, handle);
        self.pilots[p].lock_sight.tick = Some(self.tick);
        self.pilots[p].lock_sight.blocked = blocked;
        self.pilots[p].lock_sight.asked += 1;
        if blocked.is_some() {
            self.pilots[p].lock_sight.refused += 1;
            handed.in_band = false;
            handed.beacon = false;
        }
        handed
    }

    /// Where the lock's sight line runs: the player's eye, and the point the
    /// line of fire aims at on `target`. `None` where the target has no
    /// such point.
    #[must_use]
    pub fn lock_sight_ends(&self, p: usize, target: TargetHandle) -> Option<(Vector3, Vector3)> {
        Some((
            self.player_aim_origin(p),
            self.line_of_fire_aim_point(target)?,
        ))
    }

    /// **What stands between the player's eye and `target`**, the relief
    /// along the line built first; `None` where the line is clear or has no
    /// ends.
    pub fn lock_sight_blocked(&mut self, p: usize, target: TargetHandle) -> Option<SightBlock> {
        let (from, to) = self.lock_sight_ends(p, target)?;
        if self.relief_active() {
            self.ensure_relief_along(from, to);
        }
        self.lock_sight_blocked_in_world(from, to, target)
    }

    /// [`Self::lock_sight_blocked`]'s cast, once the relief along it is
    /// built.
    fn lock_sight_blocked_in_world(
        &self,
        from: Vector3,
        to: Vector3,
        target: TargetHandle,
    ) -> Option<SightBlock> {
        if let Some(index) = self.line_of_fire_blocker(from, to, target, false) {
            return Some(SightBlock::Scenery(index));
        }
        self.floor_crossing(from, to).map(|_| SightBlock::Floor)
    }

    /// Where the line from `from` to `to` goes down through the floor plane
    /// more than [`LINE_OF_FIRE_TARGET_GROUND`] short of `to`, where the
    /// relief is not raised under that point. A line that starts under the
    /// plane is already inside something the plane cannot answer for, as
    /// the reticle ray has it.
    pub(super) fn floor_crossing(&self, from: Vector3, to: Vector3) -> Option<Vector3> {
        let floor = crate::support::GROUND_PLANE;
        if !(from.y > floor && to.y < floor) {
            return None;
        }
        let t = (from.y - floor) / (from.y - to.y);
        let reach =
            ((to.x - from.x).squared() + (to.y - from.y).squared() + (to.z - from.z).squared())
                .sqrt();
        if t * reach >= reach - LINE_OF_FIRE_TARGET_GROUND {
            return None;
        }
        let at = Vector3 {
            x: from.x + (to.x - from.x) * t,
            y: floor,
            z: from.z + (to.z - from.z) * t,
        };
        (!self.relief_under(at)).then_some(at)
    }

    /// **The sight line's cost, counted**: for the line to `target` as it
    /// stands, the scenery candidates the index hands the search, how many
    /// of them the segment's sphere and box gates admit, and the triangles
    /// those hold (every one of which the surface test may visit). Asked by
    /// the tests and the self-test's trace, never by the step.
    #[must_use]
    pub fn lock_sight_cost(&self, target: TargetHandle) -> Option<(usize, usize, usize)> {
        let (from, to) = self.lock_sight_ends(0, target)?;
        let mut candidates = 0;
        let mut admitted = 0;
        let mut triangles = 0;
        for index in self
            .scenery_index
            .candidates(from, to, self.scenery.len())
            .filter(|i| !self.scenery_removed.contains(i))
        {
            candidates += 1;
            let collider = &self.scenery[index];
            let box_only = crate::projectiles::Target {
                polygons: None,
                ..*collider
            };
            if crate::projectiles::segment_hit(from, to, &box_only, &[]).is_some() {
                admitted += 1;
                triangles += collider.polygons.map_or(0, |range| range.count as usize);
            }
        }
        Some((candidates, admitted, triangles))
    }
}
