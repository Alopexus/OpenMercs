//! **A debris card bounces off the underside of scenery above it** (wave 5,
//! R17c; the owner's answer to R17b's third debris question, told both
//! builds let a card rise through spa3's cave roof, the mean card 100 m and
//! a few over a kilometre, since R17b's map gravity throws a station's cards
//! three times as fast: "Agreed, stop cards at the roof, but do so for both
//! enhanced and classic, as it reads as a bug otherwise."; and then, asked
//! whether to stop a card dead or bounce it: "Bounce actually. Gravity still
//! applies on spa3 and other low gravity maps, so a piece of debris hitting
//! the ceiling should subsequently come back down at the correct reflected
//! angle.").
//!
//! **What both builds do.** Neither stops a card at a ceiling. The mover's
//! tick (16-bit `0x100150C7`-`0x100153AB`, 8-bit `0x1000EF50`) asks the
//! support for the ground under the card's underside, and only while the
//! card is falling (R17b's read, ADR 0101): the 16-bit tick's one world
//! query is the support's `0x100186B1`, at `0x100151AB` behind the
//! falling test at `0x1001518E`; it calls neither the swept query
//! (`0x10018CEC`) nor the projectile's walk (`0x10018AD5`), and its other
//! calls are the node's, the integrator (`0x100060A0`), the coin
//! (`0x1005169C`), the reset (`0x1001553D`) and the trail
//! (`0x1004E460`). Nothing in it asks what lies above. So a card
//! thrown under an overhang rises through it, and on a station, where the
//! map's gravity throws it 3.3 times as fast, out of spa3's cave through the
//! rock above it and back down.
//!
//! **The owner's departure, in both presets** ([`DebrisRoof::Bounces`],
//! `RULE` version 78, a placeholder): while a mover rises, its move this
//! tick is cast from the card's top, half its slot's radius above its
//! origin (the underside the ground is asked under is the same half
//! radius below it), against the scenery a shot stops on, every collider
//! and polygon a world installs (the remade sheets among them). The nearest
//! face it enters by from below, a face whose normal points down, is the
//! roof ([`underside`]): the card is carried to where its top meets it,
//! then set [`ROOF_CLEARANCE`] clear of it along the face's normal, and its
//! velocity is **reflected about that normal** ([`reflect`]): the part
//! along the normal reversed and halved, as the 16-bit build's landing
//! halves the vertical velocity it reverses (`[0x100871B8] = 2`), the part
//! along the face kept. A flat roof flips the vertical speed and halves
//! it; a sloped one sends the card off at the mirrored angle. **No draw
//! from the simulation's stream**: the landing's coin toss (`random_mod(2)`
//! for the second halving and the horizontal reversal) is not taken at a
//! roof. The spin is kept. It then falls at the map's gravity as before.
//! The clearance is what keeps a card from meeting the same face again on
//! the next tick: it leaves the face moving away from it, starting off it.
//! A wall, a face whose normal does not point down, turns nothing, as
//! before; a volume the card starts inside has no face to meet from below.
//!
//! **Thrown parts and wreck pieces by the same mover** take the same cast
//! (the mover's tick is theirs), from their own radius. The cast runs only
//! while a mover rises, only under this rule, and only against the scenery
//! the move's segment may meet (the runtime's spatial index); the pool
//! counts every cast and every bounce ([`RoofTally`]).
//!
//! **[`DebrisRoof::Through`]** is both builds' rule and this project's
//! before version 78: every recording made before it replays so, and
//! `MERCS_DEBRIS_ROOF=through` keeps it in a flight. A stop at the roof,
//! built first and replaced at the owner's word before any recording
//! carried it, is not kept.

use crate::movement::Vector3;
use crate::projectiles::{Target, segment_hit};

/// **Whether a rising debris mover bounces off the underside of scenery.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DebrisRoof {
    /// Both builds', and this project's before `RULE` version 78: a card
    /// rises through anything above it.
    #[default]
    Through,
    /// The owner's departure in both presets: a rising card is reflected off
    /// the first face above it that faces down, and falls from there.
    Bounces,
}

impl DebrisRoof {
    /// The lever's word: `through` (`original`, `before`, `off`) or
    /// `bounce` (`bounces`, `roof`, `on`).
    #[must_use]
    pub fn from_lever(word: &str) -> Option<Self> {
        match word.trim().to_ascii_lowercase().as_str() {
            "through" | "original" | "before" | "off" => Some(Self::Through),
            "bounce" | "bounces" | "roof" | "on" => Some(Self::Bounces),
            _ => None,
        }
    }

    /// Whether a rising mover casts its move against the scenery.
    #[must_use]
    pub fn bounces(self) -> bool {
        self == Self::Bounces
    }
}

/// **How often the roof was asked and met**, the pool's count since it was
/// made: every cast a rising mover made, and every one that met a roof and
/// bounced off it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RoofTally {
    pub casts: u64,
    pub bounces: u64,
}

/// **Where a rising move met a roof**: the fraction of the segment at
/// which it entered, and the unit normal of the face it entered by
/// (pointing down, into the space the card came from).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoofHit {
    pub fraction: f32,
    pub normal: Vector3,
}

/// How far clear of a roof a reflected mover is set, along the face's
/// normal, in world units (a centimetre): enough that its next move starts
/// off the face, so it cannot meet it again at once.
pub const ROOF_CLEARANCE: f32 = 1.0;

/// What a reflection keeps of the speed along the roof's normal: the
/// 16-bit landing's divisor, `[0x100871B8] = 2`, which halves the vertical
/// velocity it reverses.
pub const ROOF_RESTITUTION_DIVISOR: f32 = 2.0;

/// **`velocity` reflected off a face whose unit normal is `normal`**: the
/// part along the normal reversed and divided by
/// [`ROOF_RESTITUTION_DIVISOR`], the part along the face kept. A velocity
/// already leaving the face is returned as it is.
#[must_use]
pub fn reflect(velocity: Vector3, normal: Vector3) -> Vector3 {
    let along = velocity.x * normal.x + velocity.y * normal.y + velocity.z * normal.z;
    if along >= 0.0 {
        return velocity;
    }
    // v - (1 + 1/d)(v.n)n: the normal part -(v.n)/d, the tangential kept.
    let scale = along * (1.0 + 1.0 / ROOF_RESTITUTION_DIVISOR);
    Vector3 {
        x: velocity.x - scale * normal.x,
        y: velocity.y - scale * normal.y,
        z: velocity.z - scale * normal.z,
    }
}

/// **Where the segment `from`..`to` first meets the underside of one of
/// `candidates`**, as a fraction of the segment and the face's normal, or
/// `None`.
///
/// Each candidate is an index into `scenery` (the runtime's targets, whose
/// polygons are in `polygons`); one `removed` says is gone turns nothing,
/// as a destroyed static stops no shot. A hit counts only where the face
/// entered by points down (`normal.y < 0`) and the entry lies past the
/// segment's start: a box's bottom, a polygon facing down, never a wall,
/// and never a volume the segment begins inside, which the slab test strikes
/// at distance nought by the face it would have come in through. The
/// nearest such hit wins.
#[must_use]
pub fn underside(
    from: Vector3,
    to: Vector3,
    candidates: impl IntoIterator<Item = usize>,
    scenery: &[Target],
    polygons: &[[Vector3; 3]],
    removed: impl Fn(usize) -> bool,
) -> Option<RoofHit> {
    let (dx, dy, dz) = (to.x - from.x, to.y - from.y, to.z - from.z);
    let length = (dx * dx + dy * dy + dz * dz).sqrt();
    if length <= f32::EPSILON {
        return None;
    }
    let mut nearest: Option<(f32, Vector3)> = None;
    for index in candidates {
        if removed(index) {
            continue;
        }
        let Some(target) = scenery.get(index) else {
            continue;
        };
        let Some(hit) = segment_hit(from, to, target, polygons) else {
            continue;
        };
        if hit.normal.y >= 0.0 || hit.distance <= 0.0 {
            continue;
        }
        if nearest.is_none_or(|(best, _)| hit.distance < best) {
            nearest = Some((hit.distance, hit.normal));
        }
    }
    nearest.map(|(distance, normal)| RoofHit {
        fraction: (distance / length).clamp(0.0, 1.0),
        normal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projectiles::PolygonRange;

    fn v(x: f32, y: f32, z: f32) -> Vector3 {
        Vector3 { x, y, z }
    }

    fn fraction(hit: Option<RoofHit>) -> Option<f32> {
        hit.map(|hit| hit.fraction)
    }

    #[test]
    fn the_lever_reads_its_words() {
        for word in ["through", "original", "before", "OFF"] {
            assert_eq!(DebrisRoof::from_lever(word), Some(DebrisRoof::Through));
        }
        for word in ["bounce", "bounces", "roof", " On "] {
            assert_eq!(DebrisRoof::from_lever(word), Some(DebrisRoof::Bounces));
        }
        assert_eq!(DebrisRoof::from_lever("stop"), None);
        assert_eq!(DebrisRoof::from_lever("nonsense"), None);
        assert_eq!(DebrisRoof::default(), DebrisRoof::Through);
        assert!(DebrisRoof::Bounces.bounces());
        assert!(!DebrisRoof::Through.bounces());
    }

    /// A flat roof flips the vertical speed and halves it, the horizontal
    /// kept; a roof sloped at 45 degrees sends a card rising straight up off
    /// sideways, at the mirrored angle; a card already leaving is untouched.
    #[test]
    fn a_reflection_mirrors_about_the_normal_and_halves_along_it() {
        let flat = v(0.0, -1.0, 0.0);
        assert_eq!(reflect(v(3.0, 8.0, -2.0), flat), v(3.0, -4.0, -2.0));
        let s = std::f32::consts::FRAC_1_SQRT_2;
        let slope = v(s, -s, 0.0);
        let out = reflect(v(0.0, 10.0, 0.0), slope);
        // Along the normal -10 s, reversed and halved to +5 s; along the
        // face (s, s, 0) 10 s, kept: out = 5 s n + 10 s t = (7.5, 2.5, 0).
        assert!((out.x - 7.5).abs() < 1e-5, "{out:?}");
        assert!((out.y - 2.5).abs() < 1e-5, "{out:?}");
        assert_eq!(out.z, 0.0);
        let leaving = v(1.0, -3.0, 0.0);
        assert_eq!(reflect(leaving, flat), leaving);
    }

    /// A slab overhead meets a segment rising into its bottom at the bottom,
    /// facing down; one starting inside it, one passing beside it and one
    /// falling onto it meet no underside.
    #[test]
    fn a_box_s_bottom_is_a_roof_and_its_inside_is_not() {
        let slab = Target::boxed(7, v(0.0, 1_100.0, 0.0), v(100.0, 100.0, 100.0));
        let scenery = [slab];
        let none = |_: usize| false;
        let hit = underside(
            v(0.0, 900.0, 0.0),
            v(0.0, 1_100.0, 0.0),
            [0],
            &scenery,
            &[],
            none,
        )
        .expect("the bottom");
        assert!((hit.fraction - 0.5).abs() < 1e-6);
        assert_eq!(hit.normal, v(0.0, -1.0, 0.0));
        // Inside it: no face to meet from below.
        let inside = underside(
            v(0.0, 1_050.0, 0.0),
            v(0.0, 1_150.0, 0.0),
            [0],
            &scenery,
            &[],
            none,
        );
        assert_eq!(inside, None);
        // Beside it.
        let beside = underside(
            v(300.0, 900.0, 0.0),
            v(300.0, 1_100.0, 0.0),
            [0],
            &scenery,
            &[],
            none,
        );
        assert_eq!(beside, None);
        // Onto its top from above: that face points up.
        let onto = underside(
            v(0.0, 1_300.0, 0.0),
            v(0.0, 1_100.0, 0.0),
            [0],
            &scenery,
            &[],
            none,
        );
        assert_eq!(onto, None);
        // A removed static turns nothing.
        let gone = underside(
            v(0.0, 900.0, 0.0),
            v(0.0, 1_100.0, 0.0),
            [0],
            &scenery,
            &[],
            |_| true,
        );
        assert_eq!(gone, None);
    }

    /// A wall's face, met rising at a slant, is not a roof.
    #[test]
    fn a_wall_is_not_a_roof() {
        let wall = Target::boxed(7, v(110.0, 2_500.0, 0.0), v(10.0, 2_500.0, 100.0));
        let hit = underside(
            v(0.0, 900.0, 0.0),
            v(200.0, 1_000.0, 0.0),
            [0],
            &[wall],
            &[],
            |_| false,
        );
        assert_eq!(hit, None);
    }

    /// A polygon facing down into a cave is a roof from below, by its own
    /// normal; its back, met from above, is not there.
    #[test]
    fn a_polygon_facing_down_is_a_roof_from_below_only() {
        // Wound so that its normal points down (-y).
        let ceiling = [
            v(-500.0, 2_000.0, -500.0),
            v(500.0, 2_000.0, -500.0),
            v(0.0, 2_000.0, 500.0),
        ];
        let normal_y = {
            let [a, b, c] = ceiling;
            (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z)
        };
        assert!(normal_y < 0.0, "wound to face down");
        let polygons = [ceiling];
        let mut sheet = Target::boxed(7, v(0.0, 2_000.0, 0.0), v(500.0, 10.0, 500.0));
        sheet.polygons = Some(PolygonRange { start: 0, count: 1 });
        let scenery = [sheet];
        let up = underside(
            v(0.0, 1_900.0, 0.0),
            v(0.0, 2_100.0, 0.0),
            [0],
            &scenery,
            &polygons,
            |_| false,
        )
        .expect("the ceiling");
        assert!((up.fraction - 0.5).abs() < 1e-4);
        assert!((up.normal.y + 1.0).abs() < 1e-6, "{:?}", up.normal);
        let down = underside(
            v(0.0, 2_100.0, 0.0),
            v(0.0, 1_900.0, 0.0),
            [0],
            &scenery,
            &polygons,
            |_| false,
        );
        assert_eq!(down, None);
        // The nearer of two roofs wins.
        let low = Target::boxed(8, v(0.0, 1_955.0, 0.0), v(50.0, 5.0, 50.0));
        let both = [sheet, low];
        let nearest = underside(
            v(0.0, 1_900.0, 0.0),
            v(0.0, 2_100.0, 0.0),
            [0, 1],
            &both,
            &polygons,
            |_| false,
        );
        assert!((fraction(nearest).expect("the lower") - 0.25).abs() < 1e-4);
    }
}
