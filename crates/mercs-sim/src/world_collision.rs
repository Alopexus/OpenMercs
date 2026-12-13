//! **What the world collides with: a destroyed static gone, a polygon stood
//! on from above** (wave 5's W15; the owner's notes to stage 9's Q19 and
//! Q18, both presets).
//!
//! **mcc1scn1's destroyed wall sections still blocked** ("destroyed wall
//! sections of the base on mcc1scn1 continue to block the player (and other
//! mechs) from traversing even once they are gone"). Both builds' removal
//! (16-bit `0x1005F301`, 8-bit `0x10046630`) deletes the standing object's
//! scene node: `0x100046E3` (8-bit `0x10002DC0`) unlinks it from its grid
//! cell's list (`0x100490B2`, 8-bit `0x10035500`) and frees it, and the
//! cell lists are exactly what the swept query (`0x10018CEC`, 8-bit inline
//! in `0x1000F400` from `0x10011AF9`) and the support query (`0x100186B1`)
//! walk. So a destroyed object neither stops nor holds up anything; its
//! destroyed form, revealed in its place, does what its own geometry does.
//! This project marked the piece removed ([`crate::mission_runtime::
//! MissionRuntime::scenery_removed`], which a shot, a splash, the target
//! list and a drawing client honour) and swept the actor against it anyway,
//! and kept its box top and polygons in the support: the owner's flight
//! (`wave5-stage9-e-mcc1scn1-20261021-211955`) pressed against `MCC1ARE1`
//! key 31, a Fortified Wall he had destroyed, 62 times from tick 46,729.
//!
//! **spa3scn1's cave walls were walked through, and an AI ended up above
//! the cave** ("it is currently possible to push through the walls of the
//! cave ... The AI can seemingly do this too, and some times shifts to the
//! platform above the cave"). The cave's walls overhang its floor: their
//! faces lean in and face down into the cave (`SPA3ARE1` key 6). Both
//! builds' support descent for a polygon node takes **only a face whose
//! plane normal points up** (16-bit `0x1001AED5`-`0x1001AEE6`, the normal's
//! `y` against `0.0` at `0x100871F8`, skipping it unless greater; 8-bit
//! `0x1001321D`-`0x10013222`, `test ecx, ecx; jle`, in 16.16), so an
//! overhang is never ground. This project's support took a polygon of
//! either facing, and the highest within its ten-metre band of the feet won:
//! an actor on the floor (137 units) under an overhang less than ten metres
//! up was set on the overhang's plane (1,100 units, the owner's Mech at tick
//! 12,576 of his Enhanced flight, an AI at 1,135), walked down it out
//! through the wall it is part of with no contact (the sweep meets the wall
//! only from the cave side), and was then held by the ice slab's underside,
//! also facing down, 9.6 m under the floor plane, outside the cave. The
//! same happened in his Classic flight (`...-c-spa3scn1-20261021-215521`,
//! tick 6,173) and to Classic's AI, which climbed an overhang to 46 m.
//!
//! **A recovery in both presets** (`RULE` version 55, a placeholder):
//! [`WorldCollision::Recovered`]. [`WorldCollision::Before`] is this
//! project before version 55, every recording made before it, and
//! `MERCS_WORLD_COLLISION=before`.

/// **What the world's collision takes**: whether a destroyed static still
/// stops and holds up an actor, and which polygons hold one up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorldCollision {
    /// This project before `RULE` version 55: a destroyed static's colliders
    /// still swept and stood on, and a polygon of either facing stood on.
    Before,
    /// Both builds': a destroyed static's colliders gone from the sweep and
    /// the support, and a polygon stood on only where its plane faces up.
    #[default]
    Recovered,
}

impl WorldCollision {
    /// Whether a destroyed static's colliders leave the swept query and the
    /// support.
    #[must_use]
    pub fn removes_destroyed(self) -> bool {
        self == Self::Recovered
    }

    /// Whether only a polygon whose plane faces up holds an actor up.
    #[must_use]
    pub fn supports_from_above(self) -> bool {
        self == Self::Recovered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recovery_is_the_default_and_before_is_neither() {
        assert_eq!(WorldCollision::default(), WorldCollision::Recovered);
        assert!(WorldCollision::Recovered.removes_destroyed());
        assert!(WorldCollision::Recovered.supports_from_above());
        assert!(!WorldCollision::Before.removes_destroyed());
        assert!(!WorldCollision::Before.supports_from_above());
    }
}
