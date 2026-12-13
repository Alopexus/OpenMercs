//! **A boxed piece with an opening in the air collides as it is drawn, its
//! open shells from both sides** (`RULE` 123, ADR 0245; the owner, of
//! `RULE` 120's next step on checklist 4: "Go on.").
//!
//! [`crate::sealed_boxes`] draws a piece whose every shell is sealed: nothing
//! can reach an opening, so its triangles, wound out, stop a shot and a Mech
//! from every side. A piece with a boundary loop neither at its floor nor
//! buried in another shell (a hangar open at one end, a tank on legs open
//! underneath, a gantry, a roof on posts) does not keep that guarantee.
//!
//! **An open shell collides from both sides** ([`crate::sealed_boxes::open_form`]):
//! each of its triangles is in the collider twice, once each way, so the
//! cull every polygon test makes (`mercs_sim::projectiles`) meets it from
//! either side, for a shot, a Mech's sweep and an AI's probe alike. A sealed
//! shell of the same piece keeps `RULE` 120's one-sided form. The support
//! takes the upward faces of every shell wound out by its capped volume (an
//! open shell's underside is not stood on). Nothing is capped or added.
//!
//! **Which pieces** ([`select`]): a standing kind-0 or kind-1 piece with a
//! shell that is not sealed, whose box is taller than [`ROOF`] and holds at
//! least [`OPEN_FLOOR`] of free floor (`RULE` 120's measure), and over whose
//! free floor no face that holds a Mech up lies where a Mech under it would
//! be stood on it ([`crate::sealed_boxes::Overhead`]: walking under a roof
//! within the support's 10 m band, or jumping under one thinner than
//! [`crate::sealed_boxes::THIN`]).
//!
//! **`RULE` 131** (ADR 0257; the owner on checklist 5, D5: "Go on.") lowers
//! the free floor to [`LOWERED_OPEN_FLOOR`] ([`OpenFloor::Lowered`], both
//! columns), which takes `gra1scn1`'s piers (`S_1PIERA`, `S_1PIERB`) and
//! nothing else in the 108 scenes and the 13 MercNet maps.

use mercs_sim::movement::Vector3;

use crate::sealed_boxes::{OpenForm, ROOF};

/// **How a standing boxed piece with an opening in the air is measured.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpenBoxes {
    /// Both original builds': the world box of its vertices. Every recording
    /// made before `RULE` 123, and the soak and the harnesses.
    #[default]
    Boxed,
    /// The departure, both columns': a piece [`select`] selects collides as
    /// its drawn triangles, each of an open shell from either side.
    Drawn,
}

/// **How wide a floor a piece with an opening must hold to collide as it is
/// drawn** (`RULE` 131, ADR 0257; the owner on checklist 5, D5, of `RULE`
/// 123's next families: "Go on."): `RULE` 123's [`OPEN_FLOOR`] or the
/// lowered one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OpenFloor {
    /// `RULE` 123's: [`OPEN_FLOOR`]. Every recording made before `RULE` 131,
    /// and the soak and the harnesses.
    #[default]
    Wide,
    /// The departure, both columns': the lowered threshold.
    Lowered,
}

impl OpenFloor {
    /// The least free floor, in square metres, a piece must hold.
    #[must_use]
    pub fn least(self) -> f64 {
        match self {
            Self::Wide => OPEN_FLOOR,
            Self::Lowered => LOWERED_OPEN_FLOOR,
        }
    }
}

/// **The free floor, in square metres, a piece with an opening must hold to
/// collide as it is drawn**: the largest whole thousand that still selects
/// both families of tank on legs the census puts first (`S_BLPGTA`, 4,570
/// m2; `S_BLPGTB`, 2,427 m2; ADR 0245). The next below are `gra1scn1`'s
/// piers (`S_1PIERA`, `S_1PIERB`, about 1,490 m2).
pub const OPEN_FLOOR: f64 = 2_000.0;

/// **`RULE` 131's free floor** (ADR 0257): the largest whole thousand that
/// takes `gra1scn1`'s piers (`S_1PIERA` 1,490 m2, `S_1PIERB` 1,483 m2). Nothing
/// else with an opening holds between it and [`OPEN_FLOOR`]; the next below
/// is `S_BNUCBA` (717 m2).
pub const LOWERED_OPEN_FLOOR: f64 = 1_000.0;

/// **The open form of a piece `RULE` 123 selects**, or `None`: a shell not
/// sealed and every exposed loop in the air (one with a corner at the box's
/// floor is a doorway, whose inside the capped measure counts solid, or a
/// foot on a slope, whose underside is the hill's), the box taller than
/// [`ROOF`] (a lower piece is passed over by every Mech's sweep, so a face of
/// it with no top over it would be walked through), at least [`OPEN_FLOOR`]
/// of free floor, and nothing over that floor a Mech under it is stood on.
/// `RULE` 123's floor; [`select_at`] takes `RULE` 131's.
#[must_use]
pub fn select(triangles: &[[Vector3; 3]]) -> Option<OpenForm> {
    select_at(triangles, OpenFloor::Wide)
}

/// [`select`] at `floor`'s least free floor (`RULE` 131).
#[must_use]
pub fn select_at(triangles: &[[Vector3; 3]], floor: OpenFloor) -> Option<OpenForm> {
    let seal = crate::sealed_boxes::seal_measured(triangles)?;
    if seal.sealed
        || seal.shells.iter().any(|shell| shell.exposed_at_floor > 0)
        || seal.free_floor < floor.least()
        || f64::from(seal.max.y) - f64::from(seal.min.y) <= ROOF
    {
        return None;
    }
    let form = crate::sealed_boxes::open_form(triangles, &seal);
    let mut over = crate::sealed_boxes::overhead(triangles, &form.faces, &form.support)?;
    if floor == OpenFloor::Lowered {
        // **Measured from the highest foot** (`RULE` 131): the lift and the
        // jump over the highest of the lowest points of the shells that come
        // down under the roof, where `RULE` 123 measured over the box's
        // floor. A piece standing on a slope (`gra1scn1`'s `S_1PIERA`, its
        // piles' feet from 3.12 m up the shore to 25.76 m) has ground under
        // its roof far over its box's floor; measured from its floor it
        // lifted nothing, and a Mech walking under its land end is stood on
        // its deck. On level ground the foot is the floor, as before.
        let foot = highest_foot(triangles, &seal, over.least_clear);
        over =
            crate::sealed_boxes::overhead_from(triangles, &form.faces, &form.support, Some(foot))?;
    }
    (over.lift_floor == 0.0 && over.jump_floor == 0.0).then_some(form)
}

/// **The highest foot of a piece** (`RULE` 131), in world units: the highest
/// of the lowest points of its shells that come down under its roof (lower
/// than `least_clear` metres over its box's floor, [`crate::sealed_boxes::Overhead::least_clear`]),
/// and never under its box's floor.
#[must_use]
pub fn highest_foot(
    triangles: &[[Vector3; 3]],
    seal: &crate::sealed_boxes::Seal,
    least_clear: f64,
) -> f64 {
    let roof = f64::from(seal.min.y) + least_clear * 100.0;
    seal.shells
        .iter()
        .filter_map(|shell| {
            shell
                .triangles
                .iter()
                .flat_map(|&t| triangles[t])
                .map(|c| f64::from(c.y))
                .min_by(f64::total_cmp)
        })
        .filter(|&y| y < roof)
        .fold(f64::from(seal.min.y), f64::max)
}
