//! Authored door routes and presentation timing, independent of campaign actions.
use crate::shell_camera::Pose;
use mercs_render::math::Vec3;

pub const AIM_SECONDS: f64 = 0.55;
pub const FADE_SECONDS: f64 = 0.24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Door {
    PortOffice,
    PortShip,
    OfficePort,
    OfficeBay,
}
impl Door {
    pub fn open(self) -> &'static str {
        match self {
            Self::PortOffice => "SDOORA.SMK",
            Self::PortShip => "SDOORB.SMK",
            Self::OfficePort => "OFFDOORA.SMK",
            Self::OfficeBay => "OFFDOORB.SMK",
        }
    }
    pub fn close(self) -> Option<&'static str> {
        match self {
            Self::PortOffice => Some("SDOORAB.SMK"),
            Self::PortShip => None,
            Self::OfficePort => Some("OFFDOORC.SMK"),
            Self::OfficeBay => Some("OFFDOORD.SMK"),
        }
    }
    /// Centres measured from the exported leaf bounds in its closed pose.
    pub fn target(self) -> [f32; 3] {
        match self {
            Self::PortOffice => [-14.22, 4.5, 2.8],
            Self::PortShip => [6.8, 14.77, 2.8],
            Self::OfficePort => [-3.76, 3.30, 1.60],
            Self::OfficeBay => [4.66, 4.69, 1.78],
        }
    }
    /// **Whether the camera turns to watch this door open.**
    ///
    /// Every door but one. The Starport's Dropship door stands well to the
    /// right of the room's reference aim, and turning to it swings the view
    /// across a part of the Starport that **was never built** — the owner
    /// reported it on 2026-09-20. Seeing the door open is not worth seeing
    /// past the end of the room, so that one plays where it is, in the
    /// reference view, and the camera does not follow it.
    ///
    /// Retired by building that section: this becomes `true` and the door
    /// takes the camera like the rest.
    #[must_use]
    pub fn takes_the_camera(self) -> bool {
        !matches!(self, Self::PortShip)
    }
    pub fn camera(self, mut reference: Pose, distance: f32) -> Pose {
        let target = self.target();
        let direction = Vec3::new(
            target[0] - reference.eye[0],
            target[1] - reference.eye[1],
            0.,
        )
        .normalised();
        reference.eye[0] += direction.x * distance;
        reference.eye[1] += direction.y * distance;
        reference.target = target;
        reference.shift = [0., 0.];
        reference
    }
}
/// Same-room desk focuses: the camera moves up to the screen the menu belongs
/// to. Centres and facings are the named screen objects' world bounds and
/// largest-face normals, measured in copies of the Blender masters; the
/// facing is the side the room's reference camera sees.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    /// Starport `Left blue terminal`, the ComStar screen on the central column.
    ComStarTerminal,
    /// Office `Desk emblem CRT screen`, the left desk monitor.
    OfficeEmblemMonitor,
    /// Office `Desk auxiliary screen`, the small sloped monitor on the right.
    OfficeAuxiliaryMonitor,
    /// The Dropship's own Mech bay, forward past the consoles. Not a screen:
    /// the deployed company standing in the far section, which the Hangar,
    /// MechLab and Repair screens look at without leaving the room.
    DropshipMechBay,
}
impl Focus {
    pub fn target(self) -> [f32; 3] {
        match self {
            Self::ComStarTerminal => [-1.78, -0.05, 4.13],
            Self::OfficeEmblemMonitor => [-0.74, -3.27, 1.44],
            Self::OfficeAuxiliaryMonitor => [0.22, -3.19, 1.19],
            // Level with the middle of a Mech at the row's own scale. The x
            // follows whichever Mech the list has chosen; `Environment` sets
            // it, because only it knows the roster.
            Self::DropshipMechBay => [0., 2.4, 3.7],
        }
    }
    /// Unit direction from the screen to the eye. The CRT faces are their
    /// measured normals; the auxiliary screen faces mostly upwards, so its
    /// approach is lowered halfway towards the reference camera's side rather
    /// than looking straight down onto the console.
    fn approach(self) -> [f32; 3] {
        match self {
            Self::ComStarTerminal => [-0.12, -0.99, 0.12],
            Self::OfficeEmblemMonitor => [0.13, -0.94, 0.30],
            Self::OfficeAuxiliaryMonitor => [0., -0.86, 0.51],
            // Not a normal: the bay has no face to stand off. Straight down
            // the room and level, which is where the owner put it on
            // 2026-09-20 -- eye (0, -3.1, 3.7), just above the console bank
            // whose top is at z 3.34 and in front of the rail post at z 3.1.
            Self::DropshipMechBay => [0., -1., 0.],
        }
    }
    /// Eye distance in metres. Each screen fills roughly two fifths of the
    /// view height through its room's reference lens (Starport 2.37, office
    /// 2.173): 1.57 m of terminal, 0.42 m of CRT, 0.31 m of sloped screen.
    fn distance(self) -> f32 {
        match self {
            Self::ComStarTerminal => 4.1,
            Self::OfficeEmblemMonitor => 1.15,
            Self::OfficeAuxiliaryMonitor => 1.0,
            // Not a fill fraction: where the approach above puts the eye.
            Self::DropshipMechBay => 5.5,
        }
    }
    /// The reference pose moved up to the screen; the lens is kept.
    pub fn camera(self, mut reference: Pose) -> Pose {
        let target = self.target();
        let [x, y, z] = self.approach();
        let approach = Vec3::new(x, y, z).normalised();
        let distance = self.distance();
        reference.eye = [
            target[0] + approach.x * distance,
            target[1] + approach.y * distance,
            target[2] + approach.z * distance,
        ];
        reference.target = target;
        reference.shift = [0., 0.];
        reference
    }
}

/// Pan duration for same-room desk moves: slower than the bay's law, which
/// is tuned for tens of metres and would cross an office in under half a second.
pub fn desk_pan_seconds(distance: f32) -> f32 {
    (distance / 10.).clamp(0.9, 1.6)
}

/// **The half-space a sliding leaf is drawn within**, `[nx, ny, nz, d]`,
/// discarding where `dot(n, position) > d`.
///
/// The Starport's office door does not slide into a pocket. Measured against
/// the room's own triangles, at the open pose 196 of 224 sample points on the
/// leaf's face have a clear line to the reference eye: the wall it travels
/// along stands **behind** it, at x about -15.6 against the leaf's -14.4, and
/// there is no cover in front at all. So neither setting the leaf back nor
/// keeping the wall in front of it can work — there is nothing to hide behind,
/// and the leaf has to hide itself.
///
/// The plane is derived rather than measured. A door's closed pose fills its
/// doorway exactly, so the half-space the closed leaf occupies **is** the
/// opening: keep what is inside it, discard what has slid past. That holds for
/// a leaf that rises as well as one that slides, and it cannot drift from the
/// authored geometry, because it is read from it.
///
/// `closed` and `open` are the leaf's world transforms at the two ends of its
/// travel, and `bounds` its local box.
#[must_use]
pub fn clip_plane(
    closed: [[f32; 4]; 4],
    open: [[f32; 4]; 4],
    bounds: [[f32; 3]; 2],
) -> Option<[f32; 4]> {
    // The way the leaf travels, which is the way it leaves the doorway.
    let mut axis = [0.0f32; 3];
    let mut length = 0.0f32;
    for r in 0..3 {
        axis[r] = open[r][3] - closed[r][3];
        length += axis[r] * axis[r];
    }
    length = length.sqrt();
    if length < 0.01 {
        return None;
    }
    for a in &mut axis {
        *a /= length;
    }
    // How far along that axis the closed leaf reaches: the furthest of its
    // eight corners, in the world.
    let mut furthest = f32::NEG_INFINITY;
    for corner in 0..8usize {
        let local = [
            bounds[corner & 1][0],
            bounds[corner >> 1 & 1][1],
            bounds[corner >> 2 & 1][2],
        ];
        let mut along = 0.0;
        for (r, a) in axis.iter().enumerate() {
            let world = closed[r][0] * local[0]
                + closed[r][1] * local[1]
                + closed[r][2] * local[2]
                + closed[r][3];
            along += world * a;
        }
        furthest = furthest.max(along);
    }
    Some([axis[0], axis[1], axis[2], furthest])
}

/// The door an authored action drives, by the clip it is named for.
///
/// Both halves of a door — its opening clip and its closing one — answer with
/// the same door, so a correction applied to one applies to both.
#[must_use]
pub fn door_of(source: &str) -> Option<Door> {
    [
        Door::PortOffice,
        Door::PortShip,
        Door::OfficePort,
        Door::OfficeBay,
    ]
    .into_iter()
    .find(|d| {
        d.open().eq_ignore_ascii_case(source)
            || d.close().is_some_and(|c| c.eq_ignore_ascii_case(source))
    })
}

pub fn exit_door(from: &str, to: &str) -> Option<Door> {
    match (from, to) {
        ("spaceport", "office" | "mechbay") => Some(Door::PortOffice),
        ("spaceport", "dropship") => Some(Door::PortShip),
        ("office", "spaceport") => Some(Door::OfficePort),
        ("office", "mechbay") => Some(Door::OfficeBay),
        _ => None,
    }
}
pub fn entry_door(from: &str, to: &str) -> Option<Door> {
    match (from, to) {
        ("spaceport", "office") => Some(Door::OfficePort),
        ("mechbay", "office") => Some(Door::OfficeBay),
        ("office" | "mechbay", "spaceport") => Some(Door::PortOffice),
        _ => None,
    }
}
pub fn is_door(source: &str) -> bool {
    [
        Door::PortOffice,
        Door::PortShip,
        Door::OfficePort,
        Door::OfficeBay,
    ]
    .iter()
    .any(|d| d.open() == source || d.close() == Some(source))
}

#[derive(Clone, Copy)]
pub struct Exit {
    pub door: Door,
    pub started: f64,
    pub duration: f64,
    pub fired: bool,
}
impl Exit {
    pub fn new(door: Door, now: f64, duration: f64) -> Self {
        Self {
            door,
            started: now,
            duration,
            fired: false,
        }
    }
    pub fn open_at(self) -> f64 {
        self.started + AIM_SECONDS
    }
    pub fn fade_at(self) -> f64 {
        self.open_at() + self.duration
    }
    pub fn finished(self, now: f64) -> bool {
        now >= self.fade_at() + FADE_SECONDS
    }
    pub fn fire(&mut self, now: f64) -> bool {
        if !self.fired && now >= self.open_at() {
            self.fired = true;
            true
        } else {
            false
        }
    }
    pub fn opacity(self, now: f64) -> f32 {
        ((now - self.fade_at()) / FADE_SECONDS).clamp(0., 1.) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Both halves of a door answer with the same door, so a correction put
    /// on one applies to the other. A door that opened inset and closed flush
    /// would jump.
    #[test]
    fn both_halves_of_a_door_resolve_to_it() {
        for d in [
            Door::PortOffice,
            Door::PortShip,
            Door::OfficePort,
            Door::OfficeBay,
        ] {
            assert_eq!(door_of(d.open()), Some(d), "{d:?} opening");
            if let Some(close) = d.close() {
                assert_eq!(door_of(close), Some(d), "{d:?} closing");
            }
        }
        assert_eq!(door_of("SMON.SMK"), None, "a monitor is not a door");
        assert_eq!(
            door_of("sdoora.smk"),
            Some(Door::PortOffice),
            "case is ignored"
        );
    }

    /// **A door is drawn only within its own doorway.**
    ///
    /// The plane comes from the closed pose, which fills the opening, so the
    /// closed leaf must survive it whole and the open one must be gone. These
    /// are the Starport's own numbers: the office leaf 2.6 m wide sliding
    /// -2.756 m in y from a doorway at y 3.2, and the shutter rising 5.8 m.
    #[test]
    fn a_leaf_is_clipped_to_the_doorway_its_closed_pose_fills() {
        // A leaf 2.6 wide and 0.38 thick, closed across y 3.2..5.8.
        let closed = [
            [0., -1., 0., -14.35],
            [1., 0., 0., 4.5],
            [0., 0., 1., 0.],
            [0., 0., 0., 1.],
        ];
        let mut open = closed;
        open[1][3] = 1.744;
        let bounds = [[-1.3, -0.32, 0.], [1.3, 0.06, 5.6]];
        let plane = clip_plane(closed, open, bounds).expect("a door that moves");
        assert!((plane[0]).abs() < 1e-5 && (plane[1] + 1.).abs() < 1e-5);
        assert!(
            (plane[3] + 3.2).abs() < 1e-4,
            "the doorway's own edge: {}",
            plane[3]
        );
        // Every corner of the closed leaf is kept; every corner of the open
        // one is gone.
        let along = |m: [[f32; 4]; 4], ly: f32| {
            let world_y = m[1][0] * ly + m[1][3];
            plane[1] * world_y
        };
        assert!(along(closed, -1.3) <= plane[3] + 1e-4, "closed leaf kept");
        assert!(along(open, 1.3) > plane[3], "open leaf clipped");
    }

    /// **One door does not take the camera.** The Starport's Dropship door
    /// stands well right of the room's reference aim and turning to watch it
    /// crosses a part of the Starport that was never built. The other three
    /// still do; a blanket rule here would quietly stop the office and
    /// Starport doors being watched at all.
    #[test]
    fn only_the_dropship_door_keeps_the_rooms_view() {
        assert!(!Door::PortShip.takes_the_camera(), "the unbuilt section");
        for d in [Door::PortOffice, Door::OfficePort, Door::OfficeBay] {
            assert!(d.takes_the_camera(), "{d:?} is still watched");
        }
    }

    /// A door that does not move has no doorway to derive, and is left alone
    /// rather than clipped to nothing.
    #[test]
    fn a_leaf_that_does_not_move_is_not_clipped() {
        let m = [
            [1., 0., 0., 0.],
            [0., 1., 0., 0.],
            [0., 0., 1., 0.],
            [0., 0., 0., 1.],
        ];
        assert!(clip_plane(m, m, [[0.; 3], [1.; 3]]).is_none());
    }
    #[test]
    fn matching_doors_only_and_no_arrival_animation_for_cold_load_or_hidden_bay_door() {
        assert_eq!(exit_door("spaceport", "office"), Some(Door::PortOffice));
        assert_eq!(entry_door("spaceport", "office"), Some(Door::OfficePort));
        assert_eq!(exit_door("office", "mechbay"), Some(Door::OfficeBay));
        assert_eq!(entry_door("office", "mechbay"), None);
        assert_eq!(entry_door("mechbay", "office"), Some(Door::OfficeBay));
        assert_eq!(exit_door("office", "spaceport"), Some(Door::OfficePort));
        assert_eq!(entry_door("office", "spaceport"), Some(Door::PortOffice));
        for room in ["spaceport", "office", "mechbay", "dropship"] {
            assert_eq!(exit_door(room, room), None);
            assert_eq!(entry_door(room, room), None);
            assert_eq!(entry_door("", room), None);
        }
    }
    #[test]
    fn aim_then_open_once_then_fade_before_media() {
        let mut exit = Exit::new(Door::PortShip, 10., 0.71);
        assert!(!exit.fire(10.3));
        assert_eq!(exit.opacity(10.3), 0.);
        assert!(exit.fire(10.6));
        assert!(!exit.fire(10.7));
        assert_eq!(exit.opacity(11.2), 0.);
        assert!(exit.opacity(11.4) > 0.);
        assert!(!exit.finished(11.4));
        assert!(exit.finished(11.51));
    }
}
