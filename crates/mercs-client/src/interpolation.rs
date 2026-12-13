//! **Presentation interpolation** (V2 of
//! [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md)):
//! a frame drawn between the last two simulation steps instead of at the
//! last one.
//!
//! The simulation steps at about 182 Hz. A frame drawn at the last completed
//! step shows motion in whole steps, and when the frame rate does not divide
//! the step rate the steps per frame beat: at 90 Hz in a headset most frames
//! hold two steps and some one or three, which judders. Drawn at
//! `previous + alpha × (current − previous)`, where `alpha` is how far real
//! time has run into the next step ([`mercs_app::session::Session::interpolation_alpha`]),
//! motion advances by the time that passed, whatever the steps per frame.
//! The picture lags the simulation by up to one step (5.5 ms), the usual
//! price.
//!
//! **What it moves.** What the frame draws from the simulation's poses: every
//! Mech's place, heading, body pitch and torso twist and tilt (the player's
//! and each AI actor's), the world's actor records the viewpoint camera
//! follows, and the client's own eased chase heading and glance. The camera
//! follows, since it is placed from them. **What it does not move yet:**
//! projectiles, effects, thrown parts and the moving placements, whose
//! state is private to `mercs-sim` (the plan gives that crate to stream G)
//! and drawn through the pools; and the walk cycle's key, which is a whole
//! tick. Their motion stays in whole steps.
//!
//! **The simulation never sees it.** The previous step's poses are copied
//! before each step ([`Stepping`]); just before the world is composed the
//! blended poses are written over the live ones ([`Interpolation::present`])
//! and the live ones written back, bit for bit, right after
//! ([`Interpolation::restore`]). Nothing steps in between, the effects'
//! viewer is handed to the simulation before the swap, and the replay's
//! checkpoints hash the restored state, so a flight with it on and one with
//! it off step identically.
//!
//! **Off on the desktop by default**, so a desktop frame and a replay are
//! drawn as before to the pixel; `MERCS_INTERPOLATE=1` turns it on. Under VR
//! (`MERCS_VR`) it is on unless `MERCS_INTERPOLATE=0`. It is a departure from
//! the original, which draws the state a whole tick left: see
//! `docs/divergences-from-the-original.md`, *Presentation interpolation*.

use mercs_app::input::ActionState;
use mercs_app::runner::Simulation;
use mercs_render::camera::ViewMode;
use mercs_sim::mech::MechState;
use mercs_sim::movement::Vector3;

use crate::{Client, shortest_arc};

/// The lever: `1`/`on` turns interpolation on, `0`/`off` off; unset, it
/// follows VR (on in a headset, off on the desktop).
pub const INTERPOLATE_ENV: &str = "MERCS_INTERPOLATE";

/// `MERCS_INTERPOLATE_TRACE=<file>`: one CSV row a drawn frame (the eye as
/// stepped and as drawn), for measuring the motion's evenness.
pub const TRACE_ENV: &str = "MERCS_INTERPOLATE_TRACE";

/// A step that moves a Mech further than this, world units (100 to the
/// metre), is a teleport (a respawn, a restart, a placement), not motion:
/// drawn where it landed, not slid across. A Mech at a run covers about 20
/// units a step.
pub const TELEPORT_UNITS: f32 = 2_000.0;

/// A step that turns a heading further than this, degrees, is a jump, drawn
/// as it landed. A Mech turns a fraction of a degree a step.
pub const SNAP_DEGREES: f32 = 45.0;

/// Whether the lever asks for interpolation, given whether VR is on.
#[must_use]
pub fn wanted(lever: Option<&str>, vr: bool) -> bool {
    match lever.map(|v| v.trim().to_ascii_lowercase()) {
        Some(v) if matches!(v.as_str(), "1" | "on" | "true" | "yes") => true,
        Some(v) if matches!(v.as_str(), "0" | "off" | "false" | "no") => false,
        _ => vr,
    }
}

/// One Mech's drawn pose: the fields the frame reads to place and pose it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MechPose {
    pub position: [f32; 3],
    pub heading: f32,
    pub pitch: f32,
    pub pan: f32,
    pub tilt: f32,
}

impl MechPose {
    fn of(mech: &MechState) -> Self {
        Self {
            position: [mech.position.x, mech.position.y, mech.position.z],
            heading: mech.heading_degrees,
            pitch: mech.pitch_degrees,
            pan: mech.torso_pan_ramp.current,
            tilt: mech.torso_tilt_ramp.current,
        }
    }

    fn write(self, mech: &mut MechState) {
        let [x, y, z] = self.position;
        mech.position = Vector3 { x, y, z };
        mech.heading_degrees = self.heading;
        mech.pitch_degrees = self.pitch;
        mech.torso_pan_ramp.current = self.pan;
        mech.torso_tilt_ramp.current = self.tilt;
    }

    /// The pose `alpha` of the way from `from` to `self`, or `self` where the
    /// step was a jump.
    #[must_use]
    pub fn blended_from(self, from: Self, alpha: f32) -> Self {
        let moved = distance_squared(from.position, self.position);
        let turned = shortest_arc(self.heading - from.heading);
        if moved > TELEPORT_UNITS * TELEPORT_UNITS || turned.abs() > SNAP_DEGREES {
            return self;
        }
        Self {
            position: lerp3(from.position, self.position, alpha),
            heading: blend_heading(from.heading, self.heading, alpha),
            pitch: lerp(from.pitch, self.pitch, alpha),
            pan: lerp(from.pan, self.pan, alpha),
            tilt: lerp(from.tilt, self.tilt, alpha),
        }
    }
}

/// A world actor record's place and heading (`runtime.world.actors`), which
/// the viewpoint camera follows for another actor.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RecordPose {
    position: [f32; 3],
    heading: f32,
}

/// Everything [`Interpolation`] moves, as one step left it.
#[derive(Clone, Debug, PartialEq)]
struct Poses {
    tick: i32,
    player: MechPose,
    /// Each AI actor's, with its actor index, in `runtime.ai`'s order.
    ai: Vec<(usize, MechPose)>,
    records: Vec<RecordPose>,
    chase_heading: f32,
    glance: f32,
    glance_pitch: f32,
}

impl Poses {
    fn capture(client: &Client) -> Self {
        let runtime = &client.runtime;
        Self {
            tick: runtime.tick,
            player: MechPose::of(&runtime.pilots[0].mech),
            ai: runtime
                .ai
                .iter()
                .map(|actor| (actor.actor_index, MechPose::of(&actor.mech)))
                .collect(),
            records: runtime
                .world
                .actors
                .iter()
                .map(|actor| RecordPose {
                    position: [actor.position.x, actor.position.y, actor.position.z],
                    heading: actor.heading_degrees,
                })
                .collect(),
            chase_heading: client.chase_heading_degrees,
            glance: client.glance,
            glance_pitch: client.glance_pitch,
        }
    }

    /// Write every pose into the client. Writes back exactly what
    /// [`Self::capture`] read when given its result.
    fn write(&self, client: &mut Client) {
        let runtime = &mut client.runtime;
        self.player.write(&mut runtime.pilots[0].mech);
        for (slot, actor) in runtime.ai.iter_mut().enumerate() {
            let pose = match self.ai.get(slot) {
                Some(&(index, pose)) if index == actor.actor_index => Some(pose),
                _ => self
                    .ai
                    .iter()
                    .find(|(index, _)| *index == actor.actor_index)
                    .map(|&(_, pose)| pose),
            };
            if let Some(pose) = pose {
                pose.write(&mut actor.mech);
            }
        }
        for (slot, record) in self.records.iter().enumerate() {
            let Ok(slot) = i32::try_from(slot) else { break };
            if let Some(actor) = runtime.world.actors.get_mut(slot) {
                let [x, y, z] = record.position;
                actor.position = Vector3 { x, y, z };
                actor.heading_degrees = record.heading;
            }
        }
        client.chase_heading_degrees = self.chase_heading;
        client.glance = self.glance;
        client.glance_pitch = self.glance_pitch;
    }

    /// `alpha` of the way from `previous` to `self`: each Mech matched by its
    /// actor index (one that has no previous pose is drawn where it is), the
    /// records by slot while their count holds.
    fn blended_from(&self, previous: &Self, alpha: f32) -> Self {
        let ai = self
            .ai
            .iter()
            .map(|&(index, pose)| {
                let before = previous
                    .ai
                    .iter()
                    .find(|(other, _)| *other == index)
                    .map(|&(_, before)| before);
                (index, before.map_or(pose, |b| pose.blended_from(b, alpha)))
            })
            .collect();
        let records = if previous.records.len() == self.records.len() {
            self.records
                .iter()
                .zip(&previous.records)
                .map(|(now, before)| {
                    let blended = MechPose {
                        position: now.position,
                        heading: now.heading,
                        pitch: 0.0,
                        pan: 0.0,
                        tilt: 0.0,
                    }
                    .blended_from(
                        MechPose {
                            position: before.position,
                            heading: before.heading,
                            pitch: 0.0,
                            pan: 0.0,
                            tilt: 0.0,
                        },
                        alpha,
                    );
                    RecordPose {
                        position: blended.position,
                        heading: blended.heading,
                    }
                })
                .collect()
        } else {
            self.records.clone()
        };
        Self {
            tick: self.tick,
            player: self.player.blended_from(previous.player, alpha),
            ai,
            records,
            chase_heading: blend_heading(previous.chase_heading, self.chase_heading, alpha),
            glance: lerp(previous.glance, self.glance, alpha),
            glance_pitch: lerp(previous.glance_pitch, self.glance_pitch, alpha),
        }
    }
}

/// The interpolation's state between frames: the poses before the last
/// step, and the live poses while the blended ones are drawn.
pub struct Interpolation {
    enabled: bool,
    previous: Option<Poses>,
    held: Option<Poses>,
    trace: Option<Trace>,
    /// Frames drawn blended, and frames that could not be (no previous step
    /// one tick behind: the first frame, a restart).
    pub blended: u64,
    pub unblended: u64,
}

impl Interpolation {
    /// From the lever, with VR's default.
    #[must_use]
    pub fn from_env(vr: bool) -> Self {
        let enabled = wanted(std::env::var(INTERPOLATE_ENV).ok().as_deref(), vr);
        let trace = enabled
            .then(|| std::env::var_os(TRACE_ENV))
            .flatten()
            .and_then(|path| Trace::open(std::path::Path::new(&path)));
        if enabled {
            println!(
                "interpolation: frames are drawn between the last two simulation steps ({INTERPOLATE_ENV}{})",
                if vr { ", on under VR" } else { "=1" }
            );
        }
        Self::with(enabled, trace)
    }

    fn with(enabled: bool, trace: Option<Trace>) -> Self {
        Self {
            enabled,
            previous: None,
            held: None,
            trace,
            blended: 0,
            unblended: 0,
        }
    }

    /// The simulation to hand the session: `client`, with the poses copied
    /// before each step while interpolation is on.
    pub fn stepping<'a>(&'a mut self, client: &'a mut Client) -> Stepping<'a> {
        Stepping {
            client,
            interpolation: self,
        }
    }

    /// **Before the world is composed**: write the poses `alpha` of the way
    /// from the previous step to the last over the live ones, keeping the
    /// live ones for [`Self::restore`]. Nothing while off, and nothing when
    /// the previous step is not the one before the last.
    /// Whether the frames are drawn between the last two steps.
    #[must_use]
    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn present(&mut self, client: &mut Client, alpha: f32, view: ViewMode, steps: u32) {
        if !self.enabled {
            return;
        }
        let current = Poses::capture(client);
        let stepped_eye = self.trace.as_ref().map(|_| client.placement(view).eye);
        let previous = self
            .previous
            .as_ref()
            .filter(|previous| previous.tick.checked_add(1) == Some(current.tick));
        let Some(previous) = previous else {
            self.unblended += 1;
            if let (Some(trace), Some(eye)) = (self.trace.as_mut(), stepped_eye) {
                trace.row(current.tick, alpha, steps, false, eye, eye);
            }
            return;
        };
        let alpha = alpha.clamp(0.0, 1.0);
        current.blended_from(previous, alpha).write(client);
        // **The dressing's wind** (D3) blows by the same moment: the tick
        // the frame is drawn at, between the last two.
        if let Some(dressing) = &client.dressing {
            dressing.present_at(Some(f64::from(previous.tick) + f64::from(alpha)));
        }
        self.blended += 1;
        if let (Some(trace), Some(stepped)) = (self.trace.as_mut(), stepped_eye) {
            let drawn = client.placement(view).eye;
            trace.row(current.tick, alpha, steps, true, stepped, drawn);
        }
        self.held = Some(current);
    }

    /// **After the world is composed**: the live poses back, bit for bit.
    pub fn restore(&mut self, client: &mut Client) {
        if let Some(live) = self.held.take() {
            live.write(client);
        }
        if let Some(dressing) = &client.dressing {
            dressing.present_at(None);
        }
    }
}

/// The client as the session's simulation, copying the poses before each
/// step while interpolation is on. The steps themselves are the client's.
pub struct Stepping<'a> {
    client: &'a mut Client,
    interpolation: &'a mut Interpolation,
}

impl Simulation for Stepping<'_> {
    fn step(&mut self, actions: &ActionState) {
        if self.interpolation.enabled {
            crate::lit_split::skip();
            self.interpolation.previous = Some(Poses::capture(self.client));
            crate::lit_split::mark("step: poses kept");
        }
        self.client.step(actions);
    }

    fn fingerprint(&self) -> u64 {
        self.client.fingerprint()
    }
}

/// The trace's file: a header, then a row a drawn frame.
struct Trace {
    out: std::io::BufWriter<std::fs::File>,
}

impl Trace {
    fn open(path: &std::path::Path) -> Option<Self> {
        use std::io::Write;
        let file = match std::fs::File::create(path) {
            Ok(file) => file,
            Err(error) => {
                println!(
                    "interpolation: no trace, could not create {}: {error}",
                    path.display()
                );
                return None;
            }
        };
        let mut out = std::io::BufWriter::new(file);
        let _ = writeln!(
            out,
            "tick,alpha,steps,blended,stepped_x,stepped_y,stepped_z,drawn_x,drawn_y,drawn_z"
        );
        println!("interpolation: tracing every frame to {}", path.display());
        Some(Self { out })
    }

    fn row(
        &mut self,
        tick: i32,
        alpha: f32,
        steps: u32,
        blended: bool,
        stepped: mercs_render::math::Vec3,
        drawn: mercs_render::math::Vec3,
    ) {
        use std::io::Write;
        let _ = writeln!(
            self.out,
            "{tick},{alpha:.5},{steps},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3}",
            u8::from(blended),
            stepped.x,
            stepped.y,
            stepped.z,
            drawn.x,
            drawn.y,
            drawn.z
        );
    }
}

/// A heading `alpha` of the way from `from` to `to` the short way round,
/// kept in `0..360` when `to` is, as anything drawn from it may index by it.
#[must_use]
pub fn blend_heading(from: f32, to: f32, alpha: f32) -> f32 {
    let heading = to - shortest_arc(to - from) * (1.0 - alpha);
    if (0.0..360.0).contains(&to) {
        let wrapped = heading.rem_euclid(360.0);
        if wrapped >= 360.0 { 0.0 } else { wrapped }
    } else {
        heading
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        lerp(a[0], b[0], t),
        lerp(a[1], b[1], t),
        lerp(a[2], b[2], t),
    ]
}

fn distance_squared(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (b[i] - a[i]) * (b[i] - a[i])).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f32, heading: f32) -> MechPose {
        MechPose {
            position: [x, 10.0, -x],
            heading,
            pitch: 1.0,
            pan: 2.0,
            tilt: -3.0,
        }
    }

    #[test]
    fn the_lever_is_off_on_the_desktop_and_on_under_vr_unless_told() {
        assert!(!wanted(None, false));
        assert!(wanted(None, true));
        assert!(wanted(Some("1"), false));
        assert!(wanted(Some(" ON "), false));
        assert!(!wanted(Some("0"), true));
        assert!(!wanted(Some("off"), true));
        // Anything else is not an answer: the default stands.
        assert!(!wanted(Some("maybe"), false));
        assert!(wanted(Some(""), true));
    }

    #[test]
    fn a_pose_blends_between_its_two_steps() {
        let before = pose(0.0, 10.0);
        let after = MechPose {
            position: [20.0, 12.0, -20.0],
            heading: 12.0,
            pitch: 3.0,
            pan: 4.0,
            tilt: -1.0,
        };
        assert_eq!(after.blended_from(before, 0.0), before);
        assert_eq!(after.blended_from(before, 1.0), after);
        let half = after.blended_from(before, 0.5);
        assert_eq!(half.position, [10.0, 11.0, -10.0]);
        assert_eq!(half.heading, 11.0);
        assert_eq!((half.pitch, half.pan, half.tilt), (2.0, 3.0, -2.0));
    }

    #[test]
    fn a_heading_across_north_blends_the_short_way() {
        let before = pose(0.0, 359.0);
        let after = pose(0.0, 1.0);
        let half = after.blended_from(before, 0.5);
        // North, not south, and kept in 0..360 as the step left it.
        assert_eq!(half.heading, 0.0);
        let quarter = after.blended_from(before, 0.25);
        assert!(
            (quarter.heading - 359.5).abs() < 1e-4,
            "{}",
            quarter.heading
        );
        // A heading the step left outside 0..360 is not folded into it.
        assert!((blend_heading(-10.0, -12.0, 0.5) + 11.0).abs() < 1e-5);
    }

    #[test]
    fn a_teleport_or_a_snap_is_drawn_where_it_landed() {
        let before = pose(0.0, 0.0);
        let far = pose(TELEPORT_UNITS, 0.0);
        assert_eq!(far.blended_from(before, 0.25), far);
        let spun = pose(0.0, 90.0);
        assert_eq!(spun.blended_from(before, 0.25), spun);
        // Ordinary motion just inside both limits still blends.
        let near = pose(100.0, 5.0);
        assert_ne!(near.blended_from(before, 0.25), near);
    }

    /// **The swap is presentation alone**, on a real mission: stepped
    /// through [`Stepping`] with interpolation on, the simulation hashes as
    /// one stepped plainly; the blended poses draw a different frame (the
    /// control); and after [`Interpolation::restore`] the state hashes and
    /// draws exactly as before the swap. Off, `present` changes nothing.
    #[test]
    #[ignore = "needs original MW2.PRJ"]
    fn the_blended_poses_draw_and_go_back_bit_for_bit() {
        let path = std::env::var("MERCS_PRJ").unwrap();
        let archive = mercs_shell::Archive::open(std::fs::read(&path).unwrap()).unwrap();
        let build = || {
            let sound = crate::audio::SoundHost::null(archive.bytes());
            crate::build_mission(archive.bytes(), &path, &[], None, None, sound)
                .expect("the mission should build")
                .client
        };
        let (mut plain, mut stepped) = (build(), build());
        let walk = ActionState {
            throttle: 1.0,
            turn: 0.4,
            ..ActionState::default()
        };
        let mut interpolation = Interpolation::with(true, None);
        // The reactor's start-up, then the walk under way.
        for _ in 0..12 * 181 {
            plain.step(&walk);
            interpolation.stepping(&mut stepped).step(&walk);
        }
        let hash = |client: &Client| crate::flight_record::state_hash(&client.runtime);
        assert_eq!(hash(&plain), hash(&stepped), "the steps are the client's");
        assert_eq!(plain.fingerprint(), stepped.fingerprint());

        let view = ViewMode::Cockpit;
        let draw = |client: &Client| {
            let mut frame = crate::Framebuffer::new(320, 200);
            crate::compose(&mut frame, client, view);
            frame.colour
        };
        let live = Poses::capture(&stepped);
        let live_hash = hash(&stepped);
        let at_step = draw(&stepped);

        interpolation.present(&mut stepped, 0.4, view, 2);
        let blended = Poses::capture(&stepped);
        assert_ne!(blended.player, live.player, "a walking Mech's pose moves");
        assert_eq!(interpolation.blended, 1);
        assert_ne!(draw(&stepped), at_step, "the control: the blend draws");

        interpolation.restore(&mut stepped);
        assert_eq!(Poses::capture(&stepped), live);
        assert_eq!(hash(&stepped), live_hash, "restored bit for bit");
        assert_eq!(draw(&stepped), at_step, "and draws as the step left it");

        let mut off = Interpolation::with(false, None);
        off.present(&mut stepped, 0.4, view, 2);
        assert_eq!(Poses::capture(&stepped), live, "off moves nothing");
        off.restore(&mut stepped);
        assert_eq!(hash(&stepped), live_hash);
    }

    #[test]
    fn poses_match_actors_by_index_not_by_order() {
        let previous = Poses {
            tick: 9,
            player: pose(0.0, 0.0),
            ai: vec![(3, pose(0.0, 0.0)), (5, pose(100.0, 0.0))],
            records: vec![],
            chase_heading: 350.0,
            glance: 0.0,
            glance_pitch: 0.0,
        };
        // Actor 5 is listed first now, and actor 7 is new.
        let current = Poses {
            tick: 10,
            player: pose(10.0, 0.0),
            ai: vec![
                (5, pose(200.0, 0.0)),
                (3, pose(10.0, 0.0)),
                (7, pose(50.0, 0.0)),
            ],
            records: vec![],
            chase_heading: 10.0,
            glance: 1.0,
            glance_pitch: -1.0,
        };
        let half = current.blended_from(&previous, 0.5);
        assert_eq!(half.ai[0].1.position[0], 150.0);
        assert_eq!(half.ai[1].1.position[0], 5.0);
        assert_eq!(half.ai[2].1, pose(50.0, 0.0));
        assert_eq!(half.player.position[0], 5.0);
        assert_eq!(half.chase_heading, 0.0);
        assert_eq!(half.glance, 0.5);
        assert_eq!(half.glance_pitch, -0.5);
    }
}
