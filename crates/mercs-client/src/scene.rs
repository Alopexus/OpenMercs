//! **Scripted scenes** (phases 2 and 3; `docs/PLAN_SCRIPTED_CAMERA.md`): a
//! recorded flight replayed exactly (`flight_record`) while the camera
//! follows a script of shots, played live in the window for the owner to
//! capture with his own tools.
//!
//! **Authoring happens in a replay** (`--replay <flight>`), where the
//! pilot's keys do nothing to the Mech: `R` starts and stops a **take**,
//! the camera as it was drawn each frame, by tick, written beside the flight
//! as `<flight>.take<N>.json`; `K` marks a **keyframe**, the camera's pose
//! and the second it was at, appended to `<flight>.keys.json`.
//!
//! **A scene** (`--scene <file.json>`) names the flight and its shots by
//! time: a take, eased keyframes, the cockpit, the outside camera, the
//! ordnance view. Paths in a scene are relative to the scene's own file.
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// The simulation's ticks a second.
pub const TICKS_PER_SECOND: f32 = 181.0;

/// **A camera's pose**: where it stands, which way it looks (heading, and
/// pitch positive up, degrees) and its zoom (1.0 the plain field).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Pose {
    pub eye: [f32; 3],
    pub heading: f32,
    pub pitch: f32,
    #[serde(default = "one")]
    pub zoom: f32,
}

fn one() -> f32 {
    1.0
}

/// **A take**: the drawn camera, one pose per frame, by tick.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Take {
    pub poses: Vec<(i32, Pose)>,
}

/// **A keyframe**: a pose at a second of the flight.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Key {
    pub t: f32,
    #[serde(flatten)]
    pub pose: Pose,
}

/// **What a shot's camera is.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Camera {
    /// A recorded take, by its file.
    Take { file: String },
    /// Keyframes, eased between (a smoothstep each span): given here, or in
    /// a file of them (a `<flight>.keys.json`), or both.
    Keyframes {
        #[serde(default)]
        file: Option<String>,
        #[serde(default)]
        keys: Vec<Key>,
    },
    /// The pilot's own view.
    Cockpit,
    /// The outside camera, its orbit (degrees, 180 behind), distance and
    /// height (world units) set where given.
    Outside {
        #[serde(default)]
        orbit: Option<f32>,
        #[serde(default)]
        distance: Option<f32>,
        #[serde(default)]
        height: Option<f32>,
    },
    /// The ordnance view, on the player's newest missile while one flies.
    Ordnance,
    /// **The outside camera on another actor** (the owner, 2026-10-02): its
    /// eased orbit, distance and height as `outside` takes them, round the
    /// actor named by its place in the mission's actor list or by a word of
    /// its label or chassis (the first that has it).
    Follow {
        actor: ActorRef,
        #[serde(default)]
        orbit: Option<f32>,
        #[serde(default)]
        distance: Option<f32>,
        #[serde(default)]
        height: Option<f32>,
    },
    /// **A turn round a fixed point** (the owner, 2026-10-02): the camera
    /// `distance` from `at` across and `height` above it (world units),
    /// looking at it, starting `from` degrees round (0 on the point's `+Z`)
    /// and turning `rate` degrees a second, positive to the left.
    Orbit {
        at: [f32; 3],
        distance: f32,
        #[serde(default)]
        height: f32,
        #[serde(default)]
        from: f32,
        #[serde(default = "orbit_rate")]
        rate: f32,
    },
}

fn orbit_rate() -> f32 {
    10.0
}

/// **Which actor a `follow` shot follows.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ActorRef {
    Index(usize),
    Name(String),
}

/// **An orbit's pose** `seconds` into its shot (`Camera::Orbit`): where the
/// turn has got to, looking at the point.
#[must_use]
pub fn orbit_pose(
    at: [f32; 3],
    distance: f32,
    height: f32,
    from: f32,
    rate: f32,
    seconds: f32,
) -> Pose {
    let angle = (from + rate * seconds).to_radians();
    let eye = [
        at[0] + angle.sin() * distance,
        at[1] + height,
        at[2] + angle.cos() * distance,
    ];
    let toward = [at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]];
    let across = toward[0].hypot(toward[2]);
    Pose {
        eye,
        heading: toward[0].atan2(toward[2]).to_degrees(),
        pitch: toward[1].atan2(across.max(1e-3)).to_degrees(),
        zoom: 1.0,
    }
}

impl Camera {
    /// Its kind, for the console.
    #[must_use]
    pub fn label(&self) -> &'static str {
        match self {
            Self::Take { .. } => "a take",
            Self::Keyframes { .. } => "keyframes",
            Self::Cockpit => "the cockpit",
            Self::Outside { .. } => "the outside camera",
            Self::Ordnance => "the ordnance view",
            Self::Follow { .. } => "the outside camera on an actor",
            Self::Orbit { .. } => "an orbit",
        }
    }
}

/// **A shot**: from second `at`, this camera, the HUD shown or not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shot {
    pub at: f32,
    pub camera: Camera,
    #[serde(default)]
    pub hud: Option<bool>,
}

/// **A scene file.**
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// The recorded flight.
    pub flight: String,
    /// Where it starts, seconds into the flight (the simulation runs ahead
    /// to it unseen).
    #[serde(default)]
    pub start: f32,
    /// Where it ends; the flight's end if not given.
    #[serde(default)]
    pub end: Option<f32>,
    /// The HUD, unless a shot says otherwise.
    #[serde(default)]
    pub hud: bool,
    /// **Close the window at the end** (the owner, 2026-10-02) rather than
    /// pause there.
    #[serde(default)]
    pub close: bool,
    pub shots: Vec<Shot>,
}

/// **A scene ready to play**: its file read, every take and keyframe file
/// it names loaded, its shots in time order.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub scene: Scene,
    /// The flight's path, resolved.
    pub flight: PathBuf,
    /// Each shot's poses where it has them: a take's, or its keyframes'.
    pub poses: Vec<Option<Track>>,
}

/// A shot's poses, to read at a tick.
#[derive(Debug, Clone, PartialEq)]
pub enum Track {
    Take(Take),
    Keys(Vec<Key>),
}

impl Loaded {
    /// **Read a scene and everything it names**, refused with the reason.
    pub fn load(path: &Path) -> Result<Self, String> {
        let read =
            |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
        let mut scene: Scene =
            serde_json::from_str(&read(path)?).map_err(|e| format!("{}: {e}", path.display()))?;
        let folder = path.parent().unwrap_or(Path::new("."));
        let resolve = |name: &str| folder.join(name);
        scene.shots.sort_by(|a, b| a.at.total_cmp(&b.at));
        let mut poses = Vec::new();
        for shot in &scene.shots {
            poses.push(match &shot.camera {
                Camera::Take { file } => {
                    let p = resolve(file);
                    let take: Take = serde_json::from_str(&read(&p)?)
                        .map_err(|e| format!("{}: {e}", p.display()))?;
                    Some(Track::Take(take))
                }
                Camera::Keyframes { file, keys } => {
                    let mut all = keys.clone();
                    if let Some(file) = file {
                        let p = resolve(file);
                        let more: Vec<Key> = serde_json::from_str(&read(&p)?)
                            .map_err(|e| format!("{}: {e}", p.display()))?;
                        all.extend(more);
                    }
                    all.sort_by(|a, b| a.t.total_cmp(&b.t));
                    if all.is_empty() {
                        return Err(format!("a keyframes shot at {} s has no keys", shot.at));
                    }
                    Some(Track::Keys(all))
                }
                _ => None,
            });
        }
        Ok(Self {
            flight: resolve(&scene.flight),
            scene,
            poses,
        })
    }

    /// **The shot in force at `seconds`**: its index, the last that has
    /// started.
    #[must_use]
    pub fn shot_at(&self, seconds: f32) -> Option<usize> {
        self.scene.shots.iter().rposition(|shot| shot.at <= seconds)
    }
}

impl Track {
    /// **The pose at `tick`** (fractional): a take's between its frames,
    /// keyframes eased between their neighbours; held at either end.
    #[must_use]
    pub fn pose_at(&self, tick: f32) -> Option<Pose> {
        match self {
            Self::Take(take) => {
                let poses = &take.poses;
                let after = poses.partition_point(|(t, _)| (*t as f32) <= tick);
                match (after.checked_sub(1).map(|i| poses[i]), poses.get(after)) {
                    (Some((t0, a)), Some((t1, b))) => {
                        let span = (*t1 - t0).max(1) as f32;
                        Some(blend(a, *b, ((tick - t0 as f32) / span).clamp(0.0, 1.0)))
                    }
                    (Some((_, a)), None) => Some(a),
                    (None, Some((_, b))) => Some(*b),
                    (None, None) => None,
                }
            }
            Self::Keys(keys) => {
                let seconds = tick / TICKS_PER_SECOND;
                let after = keys.partition_point(|k| k.t <= seconds);
                match (after.checked_sub(1).map(|i| keys[i]), keys.get(after)) {
                    (Some(a), Some(b)) => {
                        let span = (b.t - a.t).max(1e-3);
                        let s = ((seconds - a.t) / span).clamp(0.0, 1.0);
                        Some(blend(a.pose, b.pose, s * s * (3.0 - 2.0 * s)))
                    }
                    (Some(a), None) => Some(a.pose),
                    (None, Some(b)) => Some(b.pose),
                    (None, None) => None,
                }
            }
        }
    }
}

/// Two poses mixed, `s` of the way from `a` to `b`, the heading the short
/// way round.
fn blend(a: Pose, b: Pose, s: f32) -> Pose {
    let mix = |x: f32, y: f32| x + (y - x) * s;
    let turn = (b.heading - a.heading + 540.0).rem_euclid(360.0) - 180.0;
    Pose {
        eye: std::array::from_fn(|i| mix(a.eye[i], b.eye[i])),
        heading: (a.heading + turn * s).rem_euclid(360.0),
        pitch: mix(a.pitch, b.pitch),
        zoom: mix(a.zoom, b.zoom),
    }
}

/// **A take being recorded** in a replay: one pose a frame, written on
/// [`Self::finish`].
#[derive(Debug)]
pub struct Recording {
    pub path: PathBuf,
    pub take: Take,
}

impl Recording {
    /// The next free `<flight>.take<N>.json` beside the flight.
    #[must_use]
    pub fn next_beside(flight: &Path) -> Self {
        let stem = flight_stem(flight);
        let path = (1..)
            .map(|n| stem.with_file_name(format!("{}.take{n}.json", file_name(&stem))))
            .find(|p| !p.exists())
            .expect("a free name");
        Self {
            path,
            take: Take::default(),
        }
    }

    /// This frame's camera, at `tick`; one pose a tick at most.
    pub fn frame(&mut self, tick: i32, pose: Pose) {
        match self.take.poses.last_mut() {
            Some((t, last)) if *t == tick => *last = pose,
            _ => self.take.poses.push((tick, pose)),
        }
    }

    /// Write it, said.
    pub fn finish(self) {
        match serde_json::to_string(&self.take) {
            Ok(text) => match std::fs::write(&self.path, text) {
                Ok(()) => println!(
                    "scene: take of {} frames written to {}",
                    self.take.poses.len(),
                    self.path.display()
                ),
                Err(e) => eprintln!("scene: could not write {}: {e}", self.path.display()),
            },
            Err(e) => eprintln!("scene: could not encode the take: {e}"),
        }
    }
}

/// **A keyframe marked** in a replay: the pose at `seconds`, appended to
/// `<flight>.keys.json`, said.
pub fn mark_key(flight: &Path, seconds: f32, pose: Pose) {
    let stem = flight_stem(flight);
    let path = stem.with_file_name(format!("{}.keys.json", file_name(&stem)));
    let mut keys: Vec<Key> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    keys.push(Key { t: seconds, pose });
    match serde_json::to_string_pretty(&keys) {
        Ok(text) => match std::fs::write(&path, text) {
            Ok(()) => println!(
                "scene: keyframe {} at {seconds:.2} s marked in {}",
                keys.len(),
                path.display()
            ),
            Err(e) => eprintln!("scene: could not write {}: {e}", path.display()),
        },
        Err(e) => eprintln!("scene: could not encode the keyframes: {e}"),
    }
}

/// `x/y.flight.json` as `x/y`, the stem takes and keys are named after.
fn flight_stem(flight: &Path) -> PathBuf {
    let name = file_name(flight);
    let stem = name
        .strip_suffix(".flight.json")
        .or_else(|| name.strip_suffix(".json"))
        .unwrap_or(&name)
        .to_owned();
    flight.with_file_name(stem)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pose(x: f32, heading: f32) -> Pose {
        Pose {
            eye: [x, 0.0, 0.0],
            heading,
            pitch: 0.0,
            zoom: 1.0,
        }
    }

    /// **A take reads between its frames, keyframes ease between theirs**,
    /// the heading the short way round, held at the ends.
    #[test]
    fn tracks_read_their_poses_by_tick() {
        let take = Track::Take(Take {
            poses: vec![(0, pose(0.0, 350.0)), (10, pose(100.0, 10.0))],
        });
        let half = take.pose_at(5.0).unwrap();
        assert!((half.eye[0] - 50.0).abs() < 1e-3);
        assert!(half.heading.abs() < 1e-3 || (half.heading - 360.0).abs() < 1e-3);
        assert_eq!(take.pose_at(20.0).unwrap().eye[0], 100.0);
        let keys = Track::Keys(vec![
            Key {
                t: 1.0,
                pose: pose(0.0, 0.0),
            },
            Key {
                t: 3.0,
                pose: pose(200.0, 0.0),
            },
        ]);
        let middle = keys.pose_at(2.0 * TICKS_PER_SECOND).unwrap();
        assert!((middle.eye[0] - 100.0).abs() < 1e-2, "{middle:?}");
        let early = keys.pose_at(1.5 * TICKS_PER_SECOND).unwrap();
        assert!(early.eye[0] < 50.0, "eased, slow at the start: {early:?}");
        assert_eq!(keys.pose_at(0.0).unwrap().eye[0], 0.0);
    }

    /// **A scene file reads with its defaults**, and the shot in force is
    /// the last that has started.
    #[test]
    fn an_orbit_turns_round_its_point_looking_at_it() {
        let at = [100.0, 0.0, 200.0];
        let start = orbit_pose(at, 1000.0, 300.0, 0.0, 10.0, 0.0);
        assert!((start.eye[2] - 1200.0).abs() < 1e-3, "on the point's +Z");
        assert!(
            (start.heading.abs() - 180.0).abs() < 1e-3,
            "looking back at it"
        );
        assert!(start.pitch < 0.0, "down at it");
        let later = orbit_pose(at, 1000.0, 300.0, 0.0, 10.0, 9.0);
        assert!((later.eye[0] - (100.0 + 1000.0 * 90f32.to_radians().sin())).abs() < 1e-2);
        let d = ((later.eye[0] - at[0]).powi(2) + (later.eye[2] - at[2]).powi(2)).sqrt();
        assert!((d - 1000.0).abs() < 1e-2, "at its distance");
    }

    #[test]
    fn a_follow_shot_reads_an_actor_by_number_or_name() {
        let index: Camera = serde_json::from_str(r#"{"follow": {"actor": 3}}"#).unwrap();
        assert!(matches!(
            index,
            Camera::Follow {
                actor: ActorRef::Index(3),
                ..
            }
        ));
        let named: Camera =
            serde_json::from_str(r#"{"follow": {"actor": "Dasher", "orbit": 90}}"#).unwrap();
        assert!(
            matches!(named, Camera::Follow { actor: ActorRef::Name(ref n), orbit: Some(o), .. } if n == "Dasher" && o == 90.0)
        );
    }

    #[test]
    fn a_scene_reads_and_finds_its_shot() {
        let text = r#"{
            "flight": "a.flight.json",
            "start": 2.0,
            "shots": [
                {"at": 10.0, "camera": "cockpit"},
                {"at": 0.0, "camera": {"outside": {"orbit": 150.0}}},
                {"at": 20.0, "camera": {"keyframes": {"keys": [
                    {"t": 20.0, "eye": [0, 1, 2], "heading": 30.0, "pitch": -5.0}
                ]}}, "hud": true}
            ]
        }"#;
        let folder = std::env::temp_dir().join("mercs-scene-test");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("s.json");
        std::fs::write(&path, text).unwrap();
        let loaded = Loaded::load(&path).unwrap();
        assert_eq!(loaded.flight, folder.join("a.flight.json"));
        assert!(!loaded.scene.hud && loaded.scene.end.is_none());
        assert_eq!(loaded.shot_at(5.0), Some(0));
        assert_eq!(loaded.scene.shots[1].camera, Camera::Cockpit);
        assert_eq!(loaded.shot_at(25.0), Some(2));
        let Some(Track::Keys(keys)) = &loaded.poses[2] else {
            panic!("keyframes")
        };
        assert_eq!(keys[0].pose.zoom, 1.0, "zoom defaults to 1");
        assert_eq!(
            Recording::next_beside(&folder.join("x.flight.json"))
                .path
                .file_name()
                .unwrap(),
            "x.take1.json"
        );
    }
}
