//! **A flying craft named in the route table flies its leg through the
//! table's waypoints** (Enhanced's column, `RULE` version 126, ADR 0248; the
//! owner on checklist 4 after sig3scn1: "the pirate dropship on sig3scn1
//! scrapes along the canyon wall on it's way to Nav Alpha ... get it to fly a
//! bit higher and properly in the middle of the canyon"; shown the line down
//! the canyon's centre: "That's what we'll use."): a departure.
//!
//! **What both builds do.** An AI actor in go-direct (state 8) steers its
//! legs at the bearing of its working target, a navigation marker, through
//! the shared pursuit driver (`steering::classic_pursuit_update`, or
//! Enhanced's round it): a straight line, bent only where the avoidance pass
//! sees something at its own height. sig3scn1's pirate DropShip (AI actor
//! slot 1, chassis `DROPZ`, raw class 8, 79 m across the wings) flies that
//! line to Nav Alpha (marker 14) at 74 m/s and 26.35 m over the plane, and
//! the line runs along the canyon's right-hand wall: a wing is inside the
//! rock for 12.9 s of the 20.5 s cruise over the remade canyon, and for
//! 17.6 s over the original's own under Classic.
//!
//! **The departure** ([`CraftRoutes::Routed`], Enhanced's column): a craft
//! [`TABLE`] names, by scene, slot and chassis, flies the leg the row names
//! (its go-direct order to the row's marker) through the row's waypoints, in
//! order, before it takes up its own pursuit of the marker. Each waypoint
//! is fed to the same driver as the marker's own bearing would be (the
//! legs' bearing and the throttle's distance, the distance the rest of the
//! route still runs), so the craft turns, climbs and avoids as it always
//! does; a waypoint is behind it once the craft is within
//! [`ARRIVAL_RADIUS`] of it or past the line square to its leg at it.
//!
//! **A row may raise the craft's cruise** ([`Row::lift`]): while the leg
//! is flown its class 8 height rule works over a floor and in a frame raised
//! by the lift (`MechState::craft_lift`), so the recovered controller holds
//! its own cruise that much higher and climbs and comes down to it at its
//! own rate; off the leg the lift is 0.
//!
//! Nothing else of the AI is touched: its state, its records, its arrival at
//! the marker (measured on the marker, by the rule layer, as before), its
//! other legs. A row whose slot or chassis does not match the scene is
//! refused and logged at load, never flown.
//!
//! Classic, every recording made before 126 and `MERCS_CRAFT_ROUTES=straight`
//! keep the straight line ([`CraftRoutes::Straight`], the runtime's default).
//!
//! **The table sits above the recovery**: nothing in the recovered driver,
//! the pursuit, the avoidance pass or the class 8 controller
//! (`movement::classic_class8_vertical_step`) is edited; the craft's wrapper
//! hands the controller its heights less the lift, and the mission runtime swaps
//! the bearing it hands them, as `RULE` 116's place beside a vehicle's path
//! swaps the manoeuvre layer's.

use crate::ai::{TargetFamily, TargetHandle};
use mercs_maths::Maths;

/// Whether a flying craft named in the route table flies its leg through the
/// table's waypoints (`RULE` version 126).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CraftRoutes {
    /// Both builds': straight at the goal. Classic's column, every recording
    /// made before `RULE` version 126, and the runtime's default (harnesses,
    /// the soak).
    #[default]
    Straight,
    /// The departure: a craft the table names flies its row's waypoints
    /// first. Enhanced's column.
    Routed,
}

/// One row of the route table: a craft and the leg it flies through
/// waypoints.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    /// The scene, as the mission names it (`sig3scn1`).
    pub scene: &'static str,
    /// The craft's AI actor slot (its index among the scene's AI actors).
    pub slot: usize,
    /// Its chassis, checked against the slot's at load.
    pub chassis: &'static str,
    /// The leg: the navigation marker slot its go-direct order drives at.
    pub marker: u8,
    /// The waypoints, in order, metres in the scene's frame (`x`, `z`).
    pub waypoints: &'static [[f32; 2]],
    /// **How much higher than its own cruise it flies the leg**, metres
    /// (0: its class's own, `DROPZ`'s 26.35 m over the floor plane). Its
    /// class 8 rule climbs to it and comes back down at its own rate.
    pub lift: f32,
}

/// **The way down sig3scn1's canyon to Nav Alpha** (the scene's metres):
/// the line down the centre of the open canyon the owner accepted
/// (2026-12-07; the diagnosis `wr6-d-sig3-drop`), its first seven points
/// his. **The eighth is moved** from his (1663, -2500) to 120 m south-east,
/// over the low floor beside the canyon's mouth: flown, his point turned
/// the craft 33 degrees over the mouth's 4 to 6 m rise, and a class 8
/// craft's turn drops its throttle, so it climbs and pitches, which brought
/// its tail within 13.3 m of the ground (14.5 at the next sample); this one
/// lies past Nav Alpha's 400 m arrival circle on a 10 degree bend at the
/// seventh, so the craft reaches the marker on its way to it and makes no
/// turn there (its belly 17.8 m at the least, ADR 0248).
pub const CANYON_TO_NAV_ALPHA: &[[f32; 2]] = &[
    [2496.0, -1288.0],
    [2432.0, -1501.0],
    [2374.0, -1671.0],
    [2241.0, -1862.0],
    [2064.0, -2057.0],
    [1882.0, -2246.0],
    [1793.0, -2351.0],
    [1636.5, -2612.7],
];

/// **The route table.**
///
/// sig3scn1's pirate DropShip on its leg to Nav Alpha, level at its own
/// cruise (26.35 m over the floor plane; its belly 17.76 m over the ground at
/// the least). And sig4scn1's: the same craft in the same slot on the same
/// leg between the same canyon walls (its flight, the player standing,
/// equal to sig3scn1's to the centimetre), **7 m higher**. sig4scn1's floor
/// is its own: its relief stands hills of 6 to 17 m across the middle third
/// of the canyon, where sig3scn1's lies at -11 to +6, so at its own cruise
/// its belly came within 8.03 m of them (3.9 s under 15 m); 7 m is the
/// least whole lift that keeps it 15 m over them (15.03 m; 6 m would leave
/// 14.03). It reaches the 33.35 m on its descent from its start, 3.7 s
/// before the first hill, and keeps it to Nav Alpha (the last waypoint lies
/// past the arrival circle), where its own rule takes it up anyway. Its
/// second leg, to Nav Beta, is clear and stays straight and at its own
/// height.
pub const TABLE: &[Row] = &[
    Row {
        scene: "sig3scn1",
        slot: 1,
        chassis: "dropz",
        marker: 14,
        waypoints: CANYON_TO_NAV_ALPHA,
        lift: 0.0,
    },
    Row {
        scene: "sig4scn1",
        slot: 1,
        chassis: "dropz",
        marker: 14,
        waypoints: CANYON_TO_NAV_ALPHA,
        lift: 7.0,
    },
];

/// How near a waypoint counts as reaching it, world units (40 m).
pub const ARRIVAL_RADIUS: f32 = 4_000.0;

/// One craft's leg through its waypoints, and how far along it is:
/// simulation state.
#[derive(Debug, Clone, PartialEq)]
pub struct Leg {
    /// The craft's index in `MissionRuntime::ai`.
    pub actor: usize,
    /// The marker whose go-direct order the leg replaces the line of.
    pub goal: TargetHandle,
    /// The waypoints, world units (`x`, `z`).
    pub waypoints: Vec<[f32; 2]>,
    /// The next waypoint; `waypoints.len()` once the leg is flown.
    pub next: usize,
    /// Where the craft was the first time the leg steered it: the start of
    /// the first waypoint's leg.
    pub from: Option<[f32; 2]>,
    /// The row's lift, world units.
    pub lift: f32,
}

impl Leg {
    /// Where the craft at `here` steers next and how far the route still
    /// runs to `goal` through the waypoints left, world units; `None` once
    /// every waypoint is behind it (its own pursuit of the goal from there).
    pub fn steer(&mut self, here: [f32; 2], goal: [f32; 2]) -> Option<([f32; 2], f32)> {
        let from = *self.from.get_or_insert(here);
        while let Some(&point) = self.waypoints.get(self.next) {
            let start = if self.next == 0 {
                from
            } else {
                self.waypoints[self.next - 1]
            };
            if distance(here, point) <= ARRIVAL_RADIUS || passed(start, point, here) {
                self.next += 1;
            } else {
                break;
            }
        }
        let point = *self.waypoints.get(self.next)?;
        let rest: f32 = self.waypoints[self.next..]
            .windows(2)
            .map(|pair| distance(pair[0], pair[1]))
            .sum();
        let last = *self.waypoints.last()?;
        Some((point, distance(here, point) + rest + distance(last, goal)))
    }
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (b[0] - a[0]).hypotenuse(b[1] - a[1])
}

/// Whether `here` is past the line square to the leg `start` to `point` at
/// `point`.
fn passed(start: [f32; 2], point: [f32; 2], here: [f32; 2]) -> bool {
    let leg = [point[0] - start[0], point[1] - start[1]];
    let beyond = [here[0] - point[0], here[1] - point[1]];
    leg[0] * beyond[0] + leg[1] * beyond[1] > 0.0
}

/// **The legs a scene's rows give**, each row checked against the scene's
/// actors: `chassis_of(slot)` names the chassis of AI actor `slot`, `None`
/// past the last. A row whose slot is missing or whose chassis differs is
/// refused, and its line says so. Returns the legs and one line a row.
pub fn legs(scene: &str, chassis_of: impl Fn(usize) -> Option<String>) -> (Vec<Leg>, Vec<String>) {
    let mut legs = Vec::new();
    let mut lines = Vec::new();
    for row in TABLE
        .iter()
        .filter(|row| row.scene.eq_ignore_ascii_case(scene))
    {
        match chassis_of(row.slot) {
            Some(chassis) if chassis.eq_ignore_ascii_case(row.chassis) => {
                lines.push(format!(
                    "{}: AI actor {} ({}) flies its leg to marker {} through {} waypoints",
                    row.scene,
                    row.slot,
                    row.chassis,
                    row.marker,
                    row.waypoints.len()
                ));
                legs.push(Leg {
                    actor: row.slot,
                    goal: TargetHandle::new(TargetFamily::NavigationMarker, row.marker),
                    waypoints: row
                        .waypoints
                        .iter()
                        .map(|[x, z]| [x * 100.0, z * 100.0])
                        .collect(),
                    next: 0,
                    from: None,
                    lift: row.lift * 100.0,
                });
            }
            found => lines.push(format!(
                "{}: REFUSED, AI actor {} is {:?}, the row names {}: it flies straight",
                row.scene, row.slot, found, row.chassis
            )),
        }
    }
    (legs, lines)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **A row is checked against its scene's actor**: sig3scn1's slot 1 as
    /// `dropz` gives its leg to marker 14 in world units; any other chassis,
    /// or no actor in the slot, is refused and gives none; another scene has
    /// no row.
    #[test]
    fn a_row_flies_only_the_actor_it_names() {
        let (given, lines) =
            super::legs("SIG3SCN1", |slot| (slot == 1).then(|| "DROPZ".to_owned()));
        assert_eq!(given.len(), 1, "{lines:?}");
        assert_eq!(given[0].actor, 1);
        assert_eq!(given[0].goal, TargetHandle(0x010E));
        assert_eq!(given[0].waypoints[0], [249_600.0, -128_800.0]);
        assert_eq!(given[0].waypoints.len(), CANYON_TO_NAV_ALPHA.len());
        for wrong in [Some("dropa".to_owned()), None] {
            let (given, lines) = super::legs("sig3scn1", |_| wrong.clone());
            assert!(given.is_empty());
            assert!(lines[0].contains("REFUSED"), "{lines:?}");
        }
        assert!(
            super::legs("sig2scn1", |_| Some("dropz".to_owned()))
                .0
                .is_empty()
        );
    }

    /// **The leg steers at each waypoint in turn**: at the next until within
    /// [`ARRIVAL_RADIUS`] of it or past the line square to its leg there,
    /// by the distance the route still runs to the goal; `None` once every
    /// waypoint is behind it.
    #[test]
    fn the_leg_steers_at_each_waypoint_in_turn() {
        let mut leg = Leg {
            actor: 0,
            goal: TargetHandle(0x0101),
            waypoints: vec![[0.0, 10_000.0], [10_000.0, 10_000.0]],
            next: 0,
            from: None,
            lift: 0.0,
        };
        let goal = [10_000.0, 20_000.0];
        let (aim, rest) = leg.steer([0.0, 0.0], goal).expect("steers");
        assert_eq!(aim, [0.0, 10_000.0]);
        assert!((rest - 30_000.0).abs() < 1.0, "{rest}");
        // Within the radius of the first: the second.
        let (aim, _) = leg
            .steer([0.0, 10_000.0 - ARRIVAL_RADIUS + 1.0], goal)
            .expect("steers");
        assert_eq!(aim, [10_000.0, 10_000.0]);
        assert_eq!(leg.next, 1);
        // Past the square line at the second, wide of it: done.
        assert_eq!(leg.steer([10_500.0, 0.0], goal), None);
        assert_eq!(leg.next, 2);
    }
}
