//! Shell-only authored world lifecycle. CPU UI and period renderer remain fallback.
use crate::hardware::shell_world::textures::Pixels;
use crate::shell_navigation::{self as navigation, Door, Exit};
use crate::{
    hangar::MechPreview,
    hardware::{
        Hardware,
        shell_world::{
            Pick,
            scene::{Package, Scene},
        },
    },
    shell_model::Model,
};
use mercs_render::math::Mat4;
use mercs_shell::Screen;

/// **Whether the shell draws its authored rooms**: on unless
/// `MERCS_SHELL_SCENES` is `off`, `0` or `none` (the owner, 2026-09-24).
///
/// It was an opt-in, `=1`, while the rooms were a rendering review. A room
/// that cannot load still falls back to the classic presentation on its own,
/// so an install without the scene packages loses nothing by the default.
#[must_use]
pub fn scenes_enabled() -> bool {
    scenes_from(std::env::var("MERCS_SHELL_SCENES").ok().as_deref())
}

fn scenes_from(value: Option<&str>) -> bool {
    !matches!(value, Some("off" | "0" | "none"))
}
use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver},
    },
    time::Instant,
};
#[derive(Clone)]
pub struct Request {
    pub model: Arc<MechPreview>,
    pub turn: f32,
    pub selected: Option<u8>,
    pub wear: [u8; 8],
    pub rect: egui::Rect,
    pub click: Option<egui::Pos2>,
    pub scale: f32,
}
pub fn active(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(egui::Id::new("shell-world-active")))
        .unwrap_or(false)
}
pub fn submit(ctx: &egui::Context, request: Request) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("shell-world-request"), request));
}
pub fn route(screen: Screen, deployed: bool) -> Option<&'static str> {
    if deployed
        && matches!(
            screen,
            Screen::Bridge
                | Screen::MercNet
                | Screen::Contracts
                | Screen::Personnel
                // The co-op page (ADR 0222 §11), a crew page as Personnel.
                | Screen::Coop
                | Screen::Store
                | Screen::Debrief
                | Screen::Salvage
                // The bay screens stay aboard too: a deployed company's Mechs
                // are in the Dropship's own bay, not in a hangar it has left.
                | Screen::Hangar
                | Screen::MechLab
                | Screen::Repair
        )
    {
        return Some("dropship");
    }
    match screen {
        Screen::Departure => Some("spaceport"),
        Screen::Bridge | Screen::MercNet => Some("spaceport"),
        Screen::Contracts | Screen::Personnel | Screen::Coop | Screen::Store => Some("office"),
        Screen::Hangar | Screen::MechLab | Screen::Repair => Some("mechbay"),
        Screen::Briefing => Some("dropship"),
        _ => None,
    }
}
/// The populated bay's overview eye, above the aisle in front of the stands.
pub const BAY_OVERVIEW_EYE: [f32; 3] = [0., -12., 17.];

/// The MechLab's list view, from the gantry railing beside its terminal: the
/// authored `CAM_REFERENCE` (eye 12, -25, 16.2 looking at 4, 16, 9.2) carried
/// into the populated bay. That bay is the master stretched by
/// `author_roster_variant.py` (x' = 2 + 3(x - 2), z' = 1.5z) while the
/// manifest keeps the master's cameras, so the camera cannot be copied. Its
/// offset from the terminal is kept, its height takes the 1.5x headroom, and
/// its heading keeps the authored yaw with the pitch stretched to match.
pub const LAB_GANTRY_EYE: [f32; 3] = [13.3, -25., 24.3];
pub const LAB_GANTRY_TARGET: [f32; 3] = [5.3, 16., 13.8];

/// **Which rooms stand the roster in themselves, and how.**
///
/// This is the one place that decides it, because it answers two questions
/// that must not drift apart: where the Mechs are drawn, and whether a screen
/// hands its Mech preview to the world at all. A screen submits its preview to
/// the world only where `shell-world-active` is set, and
/// [`crate::shell_roster::publish`] only publishes a roster there too -- so a
/// room missing from here draws no Mechs and gets the UI's own flat preview
/// instead, which is what the Dropship did before it had stands.
///
/// The derived four-stand MechBay variant carries its stands in its manifest
/// and is handled where it is drawn; these are the authored rooms.
pub fn roster_layout(scene: &str) -> Option<(&'static [Stand], f32)> {
    match scene {
        "mechbay" => Some((&AUTHORED_BAY_STANDS, AUTHORED_BAY_MECH_SCALE)),
        "dropship" => Some((&[], DROPSHIP_BAY_MECH_SCALE)),
        _ => None,
    }
}

/// A sound the MechBay's ambience asks for (`crate::shell_ambience`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AmbientSound {
    /// The distant Dropship takeoff.
    Takeoff,
    /// One of the bay's clanks and hisses, a `DATABASE.MW2` item.
    Accent(u32),
    Ballast,
    Motor,
}

/// **How strongly a batch takes the takeoff's amber glow**
/// (`crate::shell_ambience`), or `None` for a batch that does not.
///
/// The clerestory's glass draws at a tenth of its colour, so it takes ten
/// times the sky beyond it for a like glow.
fn takeoff_glow(scene: &str, batch: &str) -> Option<f32> {
    match (scene, batch) {
        ("mechbay", "glass-no-shadow") => Some(TAKEOFF_GLOW * 10.),
        ("mechbay", "room-near-no-shadow") => Some(TAKEOFF_GLOW),
        _ => None,
    }
}

/// The takeoff's glow on the sky at its height, in the room's linear light.
const TAKEOFF_GLOW: f32 = 2.;

/// A Mech stand: its floor position and the way the Mech faces. Yaw 0 faces
/// +Y, the model's own front after `Model::upload`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub position: [f32; 3],
    pub yaw: f32,
}
impl Stand {
    /// The floor direction the Mech faces.
    pub fn facing(self) -> [f32; 2] {
        [-self.yaw.sin(), self.yaw.cos()]
    }
    /// Model to world at `scale`, turned `turn` radians past the stand's facing.
    pub fn pose(self, scale: f32, turn: f32) -> Mat4 {
        let (s, c) = (self.yaw + turn).sin_cos();
        let p = self.position;
        Mat4([
            scale * c,
            -scale * s,
            0.,
            p[0],
            scale * s,
            scale * c,
            0.,
            p[1],
            0.,
            0.,
            scale,
            p[2],
            0.,
            0.,
            0.,
            1.,
        ])
    }
}

/// **Trial, 2026-09-16, pending the owner's review.** Mech placement in the
/// exact authored MechBay, which is not modified: the three garages along the
/// left wall face out into the hall, and the authored hall stand faces the
/// balcony. Positions come from the census turning profiles tested against
/// the authored triangles, sampled every 0.2 m with a 0.25 m margin: at
/// [`AUTHORED_BAY_MECH_SCALE`] all 63 chassis turn freely at each stand, the
/// tightest (Highlander's head under the garage soffit) by about 0.9 m.
/// Garage C stands forward of its authored rack at y 38.
pub const AUTHORED_BAY_STANDS: [Stand; 4] = [
    Stand {
        position: [-16., -1., 0.],
        yaw: -std::f32::consts::FRAC_PI_2,
    },
    Stand {
        position: [-16., 17., 0.],
        yaw: -std::f32::consts::FRAC_PI_2,
    },
    Stand {
        position: [-14.5, 31., 0.],
        yaw: -std::f32::consts::FRAC_PI_2,
    },
    Stand {
        position: [2., 18., 0.],
        yaw: std::f32::consts::PI,
    },
];
/// Presentation scale for Mechs in the authored MechBay. The owner proposed
/// 0.7; 0.69 is the largest at which every chassis clears every garage with
/// the margin, and 0.68 keeps a little more room.
pub const AUTHORED_BAY_MECH_SCALE: f32 = 0.68;

/// **The Dropship's row, chosen by the owner on 2026-09-20** by eye, flying a
/// temporary slider panel rather than by the measurement that preceded it,
/// and **flown and confirmed by him the same day**: settled, not a trial.
/// The measurement had sized the spacing for the widest chassis in the game at
/// every stand and demanded all four sit wholly inside the frame, which put
/// the scale at 0.09; he flew that and called it far too small. These are his
/// numbers, and they accept that the outer two crop at the frame edge.
///
/// Room facts that still hold and that anything here has to respect:
/// the two sections are one space, nothing stands above the far floor between
/// `y 2.02` and `y 3.25`, where a beam crosses the full width at `z 2.25`, and
/// the near section's ceiling is at `z 5.375`. The beam is **behind** the row
/// and the camera is in front of it, so a Mech's back passing through it is
/// not visible and is not trimmed for; what is visible is a neighbour and the
/// ceiling, which is what [`dropship_bay_mech_scale`] trims for.
pub const DROPSHIP_BAY_MECH_SCALE: f32 = 0.40;
/// Between one stand and the next, metres.
pub const DROPSHIP_BAY_SPACING: f32 = 3.1;
/// How far into the far section the row stands.
pub const DROPSHIP_BAY_ROW_Y: f32 = 2.4;
/// The tallest a Mech may stand here, just under the near section's ceiling
/// (`z 5.375`): above it a Mech reads as growing through the ship.
pub const DROPSHIP_BAY_MAX_HEIGHT: f32 = 5.4;
/// The widest a Mech may stand here: half again the gap between stands.
///
/// Not the gap itself, which would be the geometric answer and is the wrong
/// one. A Mech's full width is the tip of one weapon pod to the tip of the
/// other, and the widest chassis are the heaviest, so trimming everything to
/// the gap turns an Atlas into something shorter than a Commando -- the size
/// order inverts, which is worse than two sets of arms overlapping at the
/// extremities. At half again the gap the order holds and only the dozen
/// genuinely outsized chassis are touched, which is the "few exceptions" the
/// owner reported: the Salamander, Kodiak, Atlas, Cyclops, Nova, Linebacker,
/// Dire Wolf, Annihilator, Awesome, Stormcrow, Warhawk and Crab.
///
/// **He flew this and ruled that the remaining overlap is fine** -- "a little
/// bit of overlap between the particularly large chassis is not a problem",
/// 2026-09-20. So the arms of two heavies meeting is a decision, not a defect,
/// and tightening this back towards the gap would undo it.
pub const DROPSHIP_BAY_MAX_WIDTH: f32 = DROPSHIP_BAY_SPACING * 1.35;

/// **What one Mech may be scaled to here.** The owner's scale, trimmed for the
/// exceptions he found -- "the warhawk, salamander and a few other examples
/// that are just exceptionally huge".
///
/// Two visible limits, both taken from the model's own bounds rather than a
/// table, so a chassis this client has never seen is handled too:
/// [`DROPSHIP_BAY_MAX_WIDTH`], past which a Mech merges with its neighbour,
/// and [`DROPSHIP_BAY_MAX_HEIGHT`], past which it rises through the ceiling.
/// Most chassis are inside both and keep the owner's full scale.
pub fn dropship_bay_mech_scale(width: f32, height: f32) -> f32 {
    DROPSHIP_BAY_MECH_SCALE
        .min(DROPSHIP_BAY_MAX_WIDTH / width.max(0.01))
        .min(DROPSHIP_BAY_MAX_HEIGHT / height.max(0.01))
}

/// **Where the Dropship's foreground begins**, in front of the pan camera's
/// own eye at `y -3.1`.
///
/// Everything in the near section past this is between the camera and the
/// bay: the rail at `y -0.9` that crosses the Mechs' legs, the bulkhead across
/// their chests, the overhead pipes that cross the outer two's heads. The far
/// section, the floors and the walls behind the camera are separate batches
/// and are never touched.
pub const DROPSHIP_FOREGROUND_Y: f32 = -3.0;

/// How long the foreground takes to go, in seconds. The camera's own move
/// takes [`navigation::desk_pan_seconds`], which is 0.9 at this distance; the
/// foreground leads it slightly so the bay is clear as the camera arrives.
pub const DROPSHIP_FOREGROUND_SECONDS: f32 = 0.7;

/// **The authored MechBay's hall stand**, the one out on the floor rather
/// than in a garage: an index into [`AUTHORED_BAY_STANDS`].
pub const AUTHORED_BAY_HALL_STAND: usize = 3;

/// **The garages the hall stand's Mech stands in front of.** Focused on B or
/// C, the camera looks down the hall past it and the Mech on the hall stand
/// blocks the view, sometimes wholly (the owner, 2026-09-24). So it dissolves
/// while either is in view, the Dropship's foreground again. Garage A is
/// clear of it.
pub const AUTHORED_BAY_BEHIND_HALL: [usize; 2] = [1, 2];

/// How long the hall stand's Mech takes to go, and to come back. Like the
/// Dropship's foreground, it leads the camera's own move, which takes
/// [`navigation::desk_pan_seconds`], so the garage is clear as it arrives.
pub const HALL_STAND_FADE_SECONDS: f32 = 0.6;

/// A clip plane every point is past: set on every roster Mech, it lets
/// `keep_clipped` dissolve the whole Mech. At a keep of 1 it draws whole.
const CLIP_EVERYTHING: [f32; 4] = [0., 0., 1., -1e4];

/// **The row, centred on however many Mechs are aboard.**
///
/// A stand is a bay index, and a company of one holds bay 0 -- which on a
/// fixed four-wide row stands it at the left-hand end and out of frame. So the
/// occupied bays are spread about the centre line in their own order, left to
/// right, and the empty ones keep a place that is never drawn.
pub fn dropship_bay_stands(occupied: &[usize]) -> Vec<Stand> {
    let at = |rank: f32, count: f32| Stand {
        position: [
            DROPSHIP_BAY_SPACING * (rank - (count - 1.) * 0.5),
            DROPSHIP_BAY_ROW_Y,
            0.,
        ],
        yaw: std::f32::consts::PI,
    };
    let count = occupied.len().max(1) as f32;
    let mut stands: Vec<Stand> = (0..4).map(|i| at(i as f32, 4.)).collect();
    for (rank, &bay) in occupied.iter().enumerate() {
        if let Some(stand) = stands.get_mut(bay) {
            *stand = at(rank as f32, count);
        }
    }
    stands
}

/// Where a move between the authored balcony view and a stand routes its eye:
/// out over the balcony handrail (z 9.65 at y -9.8) and in front of its deck
/// edge before descending. Measured against the authored triangles, straight
/// moves from the balcony to every trial stand cross the deck or the rail.
pub const AUTHORED_BAY_DETOUR_EYE: [f32; 3] = [10., -6., 13.];

/// A move with exactly one end at the balcony eye takes [`AUTHORED_BAY_DETOUR_EYE`].
pub fn authored_bay_detour(from: [f32; 3], to: [f32; 3], balcony: [f32; 3]) -> Option<[f32; 3]> {
    let near = |a: [f32; 3]| (0..3).map(|i| (a[i] - balcony[i]).powi(2)).sum::<f32>() < 1.;
    (near(from) != near(to)).then_some(AUTHORED_BAY_DETOUR_EYE)
}

/// A chosen Mech's eye: out along the stand's facing, wholly outside its
/// rotation volume, at least 9.5 m away.
pub fn stand_eye(stand: Stand, distance: f32, target_height: f32) -> [f32; 3] {
    let d = distance.max(9.5);
    let [fx, fy] = stand.facing();
    let p = stand.position;
    [
        p[0] + fx * d,
        p[1] + fy * d,
        (target_height + d * 0.108).clamp(1., 17.),
    ]
}

/// Where a move leaving or reaching the gantry routes its eye: straight out
/// from the railing into the populated bay's cleared camera aisle, at the
/// overview's height. Measured against the drawn geometry, direct moves from
/// the railing to the stands or the overview pass through the MechLab
/// terminal, and so does a detour through the overview eye itself.
pub const LAB_DETOUR_EYE: [f32; 3] = [13.3, -12., 17.];

/// A move with exactly one end at the gantry takes [`LAB_DETOUR_EYE`].
pub fn bay_detour(from: [f32; 3], to: [f32; 3], gantry: [f32; 3]) -> Option<[f32; 3]> {
    let near = |a: [f32; 3]| (0..3).map(|i| (a[i] - gantry[i]).powi(2)).sum::<f32>() < 1.;
    (near(from) != near(to)).then_some(LAB_DETOUR_EYE)
}

/// The desk screen a menu belongs to. Contracts, the Starport bridge and every
/// deployed Dropship menu keep their room's reference view.
pub fn desk_focus(scene: &str, screen: Screen) -> Option<navigation::Focus> {
    match (scene, screen) {
        ("spaceport", Screen::MercNet) => Some(navigation::Focus::ComStarTerminal),
        ("office", Screen::Store) => Some(navigation::Focus::OfficeEmblemMonitor),
        ("office", Screen::Personnel) => Some(navigation::Focus::OfficeAuxiliaryMonitor),
        // Aboard the Dropship these three do not change room: the camera pans
        // forward to the bay and back again, at the same same-room desk pace.
        ("dropship", Screen::Hangar | Screen::MechLab | Screen::Repair) => {
            Some(navigation::Focus::DropshipMechBay)
        }
        _ => None,
    }
}
/// **Tell each sliding leaf where its doorway ends.**
///
/// A door in these rooms travels along the front of its wall rather than into
/// a pocket, so nothing hides the part that has slid past the opening and the
/// leaf has to hide itself. The plane comes from the door's own closed pose,
/// which fills the doorway exactly, so it cannot drift from the authored
/// geometry. Everything else keeps a zero plane and is never clipped.
///
/// Run once when a room is uploaded; the plane is world-space and the leaf's
/// travel is within it, so it does not change as the door moves.
/// **How deep a door's pocket is**, in metres along its travel.
///
/// Enough to read as a slot the leaf enters and not so much that it becomes a
/// hole in the wall. The leaf is only 0.38–0.40 m thick, so this is about a
/// third of its own depth.
const POCKET_DEPTH: f32 = 0.14;

/// The colour the pocket is painted, sRGB. Near black but not black: a pure
/// black panel reads as a hole punched in the room rather than as shadow.
const POCKET_COLOUR: [u8; 4] = [12, 12, 14, 255];

/// **Give each sliding leaf its doorway and the pocket it slides into.**
///
/// Two corrections to the same fault, and both are this client's rather than
/// the packages'.
///
/// The leaves are clipped to their own doorway, because they travel along the
/// front of a wall rather than into a recess and nothing in the room hides the
/// part that has slid past. Measured at the Starport, 196 of 224 points on the
/// open leaf's face have a clear line to the eye.
///
/// Clipping alone leaves the cut edge abutting lit wall, which the owner
/// reported on 2026-09-20 as the doors pushing into a solid object: measured,
/// the drawn leading edge runs 0.1–0.3 m off static geometry the whole way and
/// there is no slot anywhere for it to enter. So a dark prism is fitted at the
/// far side of each doorway, the leaf's own cross-section and [`POCKET_DEPTH`]
/// deep, and the leaf now disappears into shadow instead of into a lit face.
///
/// The prism is fitted rather than authored. Building it into the packages
/// would be the honest fix and is the owner's call under
/// [ADR 0022](../../docs/decisions/0022-authored-geometry-for-the-shell.md);
/// this adds nothing to a package and can be removed in one function.
/// **Tell the Dropship's near section which of it is foreground.**
///
/// Run once when the room is uploaded, beside [`fit_sliding_doors`]. The plane
/// alone changes nothing: a clipped region is kept whole until something asks
/// for less of it, and `Environment::render` is what asks, as the camera goes
/// forward to the bay and back.
fn fit_dropship_foreground(h: &Hardware, scene: &mut Scene) {
    if scene.manifest.scene != "dropship" {
        return;
    }
    for (batch, mesh) in scene.manifest.batches.iter().zip(&scene.meshes) {
        if matches!(batch.id.as_str(), "room-near" | "room-near-duct") {
            mesh.clip(h, [0., 1., 0., DROPSHIP_FOREGROUND_Y]);
            mesh.keep_clipped(h, 1.);
        }
    }
}

fn fit_sliding_doors(h: &Hardware, scene: &mut Scene) {
    let mut fitted = Vec::new();
    for (batch, mesh) in scene.manifest.batches.iter().zip(&scene.meshes) {
        let Some(target) = batch.motion_target.as_ref() else {
            continue;
        };
        let Some(bounds) = batch.bounds else {
            continue;
        };
        // The furthest this leaf is ever moved by a door's clip, from the pose
        // it rests in. **A base pose is closed** — the same fact the arrival
        // path relies on when it discards held door poses — so the batch's own
        // matrix is the doorway and needs no guessing at which end of which
        // clip is which.
        let mut open = None;
        let mut furthest = 0.0f32;
        for action in &scene.manifest.actions {
            if &action.target != target || navigation::door_of(&action.source).is_none() {
                continue;
            }
            for sample in &action.samples {
                let Some(m) = sample.matrix else {
                    continue;
                };
                let travel: f32 = (0..3).map(|r| (m[r][3] - batch.matrix[r][3]).powi(2)).sum();
                if travel > furthest {
                    furthest = travel;
                    open = Some(m);
                }
            }
        }
        let Some(open) = open else {
            continue;
        };
        let Some(plane) = navigation::clip_plane(batch.matrix, open, bounds) else {
            continue;
        };
        mesh.clip(h, plane);
        match pocket(h, scene, batch.matrix, open, bounds) {
            Ok(prism) => fitted.push(prism),
            Err(error) => scene.last_error = Some(error),
        }
    }
    scene.fitted = fitted;
}

/// The dark prism a leaf slides into, in the leaf's own local frame so it
/// inherits the door's orientation exactly.
fn pocket(
    h: &Hardware,
    scene: &Scene,
    closed: [[f32; 4]; 4],
    open: [[f32; 4]; 4],
    bounds: [[f32; 3]; 2],
) -> Result<crate::hardware::shell_world::ResidentMesh, String> {
    // Which local axis the leaf travels along, and which way. The rotation is
    // orthonormal, so its transpose takes the world direction back to local.
    let mut world = [0.0f32; 3];
    let mut length = 0.0f32;
    for (r, w) in world.iter_mut().enumerate() {
        *w = open[r][3] - closed[r][3];
        length += *w * *w;
    }
    length = length.sqrt();
    if length < 0.01 {
        return Err("a door that does not move has no pocket".into());
    }
    let mut local = [0.0f32; 3];
    for (c, l) in local.iter_mut().enumerate() {
        *l = (0..3).map(|r| closed[r][c] * world[r] / length).sum();
    }
    let axis = (0..3)
        .max_by(|a, b| local[*a].abs().total_cmp(&local[*b].abs()))
        .unwrap_or(0);
    let forward = local[axis] >= 0.;

    // The slot starts at the doorway edge and runs the way the leaf goes.
    let (lo, hi) = (bounds[0], bounds[1]);
    let mut min = lo;
    let mut max = hi;
    if forward {
        min[axis] = hi[axis];
        max[axis] = hi[axis] + POCKET_DEPTH;
    } else {
        max[axis] = lo[axis];
        min[axis] = lo[axis] - POCKET_DEPTH;
    }

    let mesh = box_mesh(min, max);
    let material = crate::hardware::shell_world::textures::Material {
        base: crate::hardware::shell_world::textures::Pixels::constant(POCKET_COLOUR, true),
        ..crate::hardware::shell_world::textures::Material::simple(None)
    };
    let prism = scene.world.upload_material(h, &mesh, &material)?;
    prism.pose(h, mercs_render::math::Mat4(row_major(closed)), None)?;
    Ok(prism)
}

/// A closed box with outward faces, as the renderer wants it: one vertex per
/// face corner, so each face keeps its own normal.
fn box_mesh(min: [f32; 3], max: [f32; 3]) -> crate::hardware::shell_world::Mesh {
    use crate::hardware::shell_world::{Mesh, Vertex};
    let mut vertices = Vec::with_capacity(24);
    let mut indices = Vec::with_capacity(36);
    for axis in 0..3 {
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        for (side, sign) in [(min[axis], -1.0f32), (max[axis], 1.0f32)] {
            let base = u32::try_from(vertices.len()).unwrap_or(0);
            let mut normal = [0.0; 3];
            normal[axis] = sign;
            for (du, dv) in [(0, 0), (1, 0), (1, 1), (0, 1)] {
                let mut position = [0.0; 3];
                position[axis] = side;
                position[u] = if du == 0 { min[u] } else { max[u] };
                position[v] = if dv == 0 { min[v] } else { max[v] };
                vertices.push(Vertex {
                    position,
                    normal,
                    colour: [1., 1., 1., 0.],
                    uv: [du as f32, dv as f32],
                    section: 255,
                });
            }
            // Wound so the face looks outward, which the pose check requires.
            let order: [u32; 6] = if sign > 0. {
                [0, 1, 2, 0, 2, 3]
            } else {
                [0, 2, 1, 0, 3, 2]
            };
            indices.extend(order.iter().map(|i| base + i));
        }
    }
    Mesh { vertices, indices }
}

/// A row-major 4x4 as the renderer's flat matrix.
fn row_major(m: [[f32; 4]; 4]) -> [f32; 16] {
    let mut out = [0.0; 16];
    for r in 0..4 {
        for c in 0..4 {
            out[r * 4 + c] = m[r][c];
        }
    }
    out
}

pub struct Environment {
    pub scene: Option<Scene>,
    wanted: Option<&'static str>,
    loading: Option<(&'static str, Receiver<Result<Package, String>>)>,
    pub waiting: bool,
    awaiting_present: bool,
    failed: Option<&'static str>,
    pending: Option<(&'static str, Result<Package, String>)>,
    cached: Option<(&'static str, Package)>,
    speculative: bool,
    prefetched_from: Option<&'static str>,
    fade: crate::shell_transition::Fade,
    updated: Instant,
    pub ui_dirty: bool,
    preserve_view: bool,
    clocks: std::collections::BTreeMap<String, Vec<crate::hardware::shell_world::scene::Clock>>,
    start: Instant,
    pub request: Option<Request>,
    model: Option<(Arc<MechPreview>, Model)>,
    roster: crate::shell_roster::Roster,
    others: Vec<(i32, Arc<MechPreview>, Model)>,
    pan: crate::shell_camera::Pan,
    /// How much of the Dropship's foreground is drawn: 1 in the room's own
    /// view, 0 at the Mech bay. See [`DROPSHIP_FOREGROUND_Y`].
    foreground: f32,
    /// How much of the MechBay's hall stand Mech is drawn: 1 unless garage B
    /// or C is in view. See [`AUTHORED_BAY_BEHIND_HALL`].
    hall_stand: f32,
    /// The MechBay's ambience while it is the room (`crate::shell_ambience`).
    ambience: Option<crate::shell_ambience::Ambience>,
    /// Its sounds owed to the player, drained by [`Self::ambient_sounds`].
    ambient_heard: Vec<AmbientSound>,
    rendered: Instant,
    screen: Screen,
    takeoff_seen: bool,
    departure_door: Option<Exit>,
    /// A door that began moving since the audio last looked, for it to
    /// follow. Drained rather than read, so one movement is one sound.
    door_heard: Option<navigation::Door>,
    exit: Option<Exit>,
    arrival: Option<(Door, f64)>,
    last_view: Option<crate::shell_camera::Pose>,
    sway: crate::shell_camera::Sway,
    pointer_held: bool,
    pick: Option<(Arc<MechPreview>, Pick)>,
    pub picked: Option<u8>,
    pub error: Option<String>,
    pub movies: Vec<Movie>,
    /// What the last frame's monitor films took of the main thread, ms (the
    /// room's timing test splits its frame by it).
    pub film_ms: f64,
    /// Review-only: a pose drawn instead of the navigated one.
    review_pose: Option<crate::shell_camera::Pose>,
    /// **Review-only: the Mech the page shows posed and not drawn**
    /// (`--selftest-shell-profile` under `MERCS_SELFTEST_SHELL_MECH=hidden`),
    /// so what drawing it costs the device is the difference between two
    /// runs of the same view.
    pub hide_mech: bool,
    /// **The close-up as last drawn**, a record for an instrument
    /// (`--selftest-preview-studio-bay`, which draws the same Mech in the
    /// preview studio from this camera to measure one against the other).
    /// Read by nothing that draws.
    pub drawn_close: Option<DrawnClose>,
}

/// **A chosen Mech's close-up as the room drew it**: the camera, the point
/// it looked at, the Mech's pose and the stand it stood on.
#[derive(Clone, Copy, Debug)]
pub struct DrawnClose {
    pub view_projection: Mat4,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub mech_pose: Mat4,
    pub stand: usize,
}
impl Default for Environment {
    fn default() -> Self {
        Self {
            scene: None,
            wanted: None,
            loading: None,
            waiting: false,
            awaiting_present: false,
            failed: None,
            pending: None,
            cached: None,
            speculative: false,
            prefetched_from: None,
            fade: Default::default(),
            updated: Instant::now(),
            ui_dirty: false,
            preserve_view: false,
            clocks: Default::default(),
            start: Instant::now(),
            request: None,
            model: None,
            roster: Default::default(),
            others: vec![],
            pan: Default::default(),
            foreground: 1.,
            hall_stand: 1.,
            ambience: None,
            ambient_heard: Vec::new(),
            rendered: Instant::now(),
            screen: Screen::Title,
            takeoff_seen: false,
            departure_door: None,
            door_heard: None,
            exit: None,
            arrival: None,
            last_view: None,
            sway: Default::default(),
            pointer_held: false,
            pick: None,
            picked: None,
            error: None,
            movies: vec![],
            film_ms: 0.,
            review_pose: None,
            hide_mech: false,
            drawn_close: None,
        }
    }
}
impl Environment {
    /// Draw this pose instead of the navigated one (camera comparisons only).
    pub fn review_pose(&mut self, pose: Option<crate::shell_camera::Pose>) {
        self.review_pose = pose;
    }
    pub fn review_cursor(&mut self, cursor: [f32; 2]) {
        self.sway.cursor = cursor;
    }
    pub fn review_navigation(&self) -> serde_json::Value {
        let now = self.start.elapsed().as_secs_f64();
        serde_json::json!({"scene":self.scene.as_ref().map(|s|&s.manifest.scene),"opacity":self.fade.opacity,
            "exit":self.exit.map(|e|serde_json::json!({"door":e.door.open(),"fired":e.fired,"elapsed":now-e.started,"open_progress":((now-e.open_at())/e.duration).clamp(0.,1.)})),
            "arrival":self.arrival.and_then(|(d,_)|d.close()),
            "door_tracks":self.scene.as_ref().map(|s|s.manifest.actions.iter().zip(&s.clocks).filter(|(a,c)|navigation::is_door(&a.source)&&c.running).map(|(a,_)|a.source.clone()).collect::<Vec<_>>()).unwrap_or_default(),
            "eye":self.last_view.map(|p|p.eye),"target":self.last_view.map(|p|p.target)})
    }
    pub fn departure_door_active(&self) -> bool {
        self.departure_door
            .as_ref()
            .is_some_and(|exit| !exit.finished(self.start.elapsed().as_secs_f64()))
    }
    /// The original Starport SDOORB caller completes into C033 (MTO).
    /// This is a transient presentation gate after the authoritative save.
    pub fn media_request(&mut self, shell: &mercs_shell::Shell) -> Option<String> {
        if shell.screen != Screen::Takeoff {
            self.takeoff_seen = false;
            self.departure_door = None;
        } else if !self.takeoff_seen {
            self.takeoff_seen = true;
            if std::env::var("MERCS_SHELL_REDUCED_MOTION").as_deref() != Ok("1") {
                if let Some(scene) = self
                    .scene
                    .as_mut()
                    .filter(|s| s.manifest.scene == "spaceport")
                {
                    if let Some(duration) = scene
                        .manifest
                        .actions
                        .iter()
                        .find(|a| a.source == "SDOORB.SMK")
                        .map(|a| a.duration_seconds)
                    {
                        self.departure_door = Some(Exit::new(
                            Door::PortShip,
                            self.start.elapsed().as_secs_f64(),
                            duration,
                        ));
                        if let Some(pose) = self.last_view {
                            self.pan.snap(pose);
                        }
                        self.sway.reset();
                        self.fade.opacity = 0.;
                        self.ui_dirty = true;
                    }
                }
            }
        }
        if self.departure_door_active() {
            None
        } else {
            crate::media::requested(shell)
        }
    }
    pub fn review_actor_count(&self) -> usize {
        self.others
            .iter()
            .filter(|(id, _, _)| self.request.is_none() || Some(*id) != self.roster.focus)
            .count()
            + usize::from(self.request.is_some() && self.model.is_some())
    }
    pub fn cover_transition(&mut self) {
        self.fade.opacity = 1.;
    }
    /// **A door that started moving since this was last called**, for the
    /// audio to follow, and cleared by the asking.
    ///
    /// One call per movement, so a door that opens and later closes is heard
    /// twice and a door held open is heard once. The original plays its door
    /// sound from the screen that owns the door rather than from the
    /// animation, but it has one sound per door either way.
    pub fn door_heard(&mut self) -> Option<navigation::Door> {
        self.door_heard.take()
    }
    /// The MechBay's ambient sounds since the last call, each heard once.
    pub fn ambient_sounds(&mut self) -> Vec<AmbientSound> {
        std::mem::take(&mut self.ambient_heard)
    }
    /// **Whether the room this screen belongs to is the one on screen.**
    ///
    /// False from the moment a screen asks for a different room until the
    /// transition has actually swapped to it — which is *not* the same as
    /// "the curtain is up". The curtain does not begin to rise until the
    /// outgoing room's exit is ready and its camera has stopped moving, so a
    /// screen change is followed by a stretch where a transition is due, the
    /// picture has not started to fade, and the curtain still reads `0.0`.
    /// Audio keyed on the curtain alone changes during that stretch, ahead of
    /// the picture, which is what the owner reported on 2026-09-20.
    ///
    /// A screen with no room of its own is settled by definition, and so is a
    /// build with no room up and none on the way — there is nothing to wait
    /// for in either case.
    #[must_use]
    pub fn room_settled(&self, screen: Screen, deployed: bool) -> bool {
        let Some(wanted) = route(screen, deployed) else {
            return true;
        };
        if let Some(scene) = &self.scene {
            return scene.manifest.scene == wanted;
        }
        self.loading.is_none() && self.pending.is_none()
    }
    /// **How far the room transition's curtain is drawn**: `0.0` in a settled
    /// room, `1.0` at black between two of them.
    ///
    /// The audio follows this rather than the screen, so that a bed and a
    /// music track leave and arrive in step with the picture instead of ahead
    /// of it. The owner asked for exactly that on 2026-09-20, after flying the
    /// beds: hold the new audio until the scene has switched, and hold the
    /// fade of the old until the exiting screen's own fade begins. Both fall
    /// out of scaling by this and waiting for it to reach black.
    #[must_use]
    pub fn curtain(&self) -> f32 {
        self.fade.opacity
    }
    pub fn review_stable(&self) -> bool {
        self.fade.opacity == 0.
            && (self.loading.is_none() || self.speculative)
            && self.pending.is_none()
            && !self.pan.moving()
            && self.exit.is_none()
            && self.arrival.is_none()
            && (self.hall_stand == 0. || self.hall_stand == 1.)
    }
    pub fn review_route(&mut self, id: &'static str) {
        self.wanted = Some(id);
        self.start = Instant::now();
        if std::env::var_os("MERCS_SHELL_REVIEW_MOTION").is_some() {
            let lead = match id {
                "dropship" => 5,
                "spaceport" => 3,
                _ => 0,
            };
            self.start -= std::time::Duration::from_secs(lead);
        }
        self.request = None;
        self.movies = self.scene.as_ref().map_or(vec![], |s| {
            s.manifest.screens.iter().filter_map(Movie::open).collect()
        });
    }
    pub fn busy(&self) -> bool {
        self.loading.is_some() || self.scene.is_some()
    }
    pub fn fail(&mut self, error: String) {
        self.waiting = false;
        self.awaiting_present = false;
        self.fade.opacity = 0.;
        self.failed = self.wanted;
        self.error = Some(error);
        self.scene = None;
        self.model = None;
        self.others.clear();
        self.pan = Default::default();
        self.exit = None;
        self.arrival = None;
        self.last_view = None;
        self.pick = None;
        self.movies.clear();
    }
    /// Only a submitted room frame starts the reveal clock. Surface loss
    /// and skipped frames must not uncover a room during upload.
    pub fn presented(&mut self) {
        if self.awaiting_present {
            self.updated = Instant::now();
            self.awaiting_present = false;
        }
    }
    pub fn reset_device(&mut self) {
        self.waiting = false;
        self.awaiting_present = false;
        self.movies.clear();
        self.scene = None;
        self.model = None;
        self.others.clear();
        self.pan = Default::default();
        self.exit = None;
        self.arrival = None;
        self.last_view = None;
        self.pick = None;
        self.failed = None;
    }
    pub fn prepare(&mut self, h: &Hardware, screen: Screen, deployed: bool) -> bool {
        let now = self.start.elapsed().as_secs_f64();
        let immediate = std::env::var("MERCS_SHELL_REDUCED_MOTION").as_deref() == Ok("1");
        self.waiting = false;
        self.preserve_view = matches!(screen, Screen::SaveLoad | Screen::Options);
        if !self.preserve_view {
            self.screen = screen;
        }
        if screen == Screen::Takeoff {
            if self.departure_door_active() {
                if let Some(exit) = &mut self.departure_door {
                    if exit.fire(now) {
                        if let Some(scene) = &mut self.scene {
                            scene.trigger(exit.door.open(), exit.open_at());
                            self.door_heard = Some(exit.door);
                        }
                    }
                    self.fade.opacity = exit.opacity(now);
                }
                return self.scene.is_some();
            }
            self.cover_transition();
        }
        if !scenes_enabled() {
            return false;
        }
        if let Some(wanted) = route(screen, deployed) {
            if self.wanted != Some(wanted) {
                self.failed = None;
                self.ui_dirty = true;
                let door = self.scene.as_ref().and_then(|scene| {
                    if immediate || self.fade.opacity >= 1. {
                        None
                    } else {
                        navigation::exit_door(&scene.manifest.scene, wanted)
                    }
                });
                if self.exit.as_ref().map(|e| e.door) != door {
                    // Rapid navigation closes an abandoned opening at its current
                    // progress. It cannot replay either campaign or media actions.
                    if let Some(old) = self.exit.take().filter(|e| e.fired) {
                        if let Some(close) = old.door.close() {
                            if let Some(scene) = &mut self.scene {
                                let progress = ((now - old.open_at()) / old.duration).clamp(0., 1.);
                                scene.trigger(close, now - (1. - progress) * old.duration);
                            }
                        }
                    }
                    self.exit = door.and_then(|door| {
                        self.scene.as_ref().and_then(|scene| {
                            scene
                                .manifest
                                .actions
                                .iter()
                                .find(|a| a.source == door.open())
                                .map(|a| Exit::new(door, now, a.duration_seconds))
                        })
                    });
                    if self.exit.is_some() {
                        if let Some(pose) = self.last_view {
                            self.pan.snap(pose);
                        }
                        self.sway.reset();
                    }
                }
                self.arrival = None;
                self.pick = None;
                self.picked = None;
            }
            self.wanted = Some(wanted);
        }
        if let Some(exit) = &mut self.exit {
            if exit.fire(now) {
                if let Some(scene) = &mut self.scene {
                    scene.trigger(exit.door.open(), exit.open_at());
                    self.door_heard = Some(exit.door);
                }
            }
        }
        if matches!(
            screen,
            Screen::Title
                | Screen::NewCareer
                | Screen::Mission
                | Screen::Ending
                | Screen::Takeoff
                | Screen::Cinematic
                | Screen::StoryComplete
                | Screen::CancelContract
        ) {
            return false;
        }
        let Some(wanted) = self.wanted else {
            return false;
        };
        if let Some((id, rx)) = &self.loading {
            let received = match rx.try_recv() {
                Ok(r) => Some(r),
                Err(mpsc::TryRecvError::Disconnected) => Some(Err("scene loader stopped".into())),
                Err(mpsc::TryRecvError::Empty) => None,
            };
            if let Some(result) = received {
                let id = *id;
                self.loading = None;
                if id == wanted {
                    self.pending = Some((id, result));
                } else if self.speculative
                    && self
                        .scene
                        .as_ref()
                        .is_some_and(|s| s.manifest.scene == wanted)
                {
                    if let Ok(package) = result {
                        self.cached = Some((id, package));
                    }
                }
                self.speculative = false;
            }
        }
        if self.pending.as_ref().is_some_and(|(id, _)| *id != wanted) {
            self.pending = None;
        }
        if self.cached.as_ref().is_some_and(|(id, _)| *id == wanted) {
            let (id, package) = self.cached.take().unwrap();
            self.pending = Some((id, Ok(package)));
        }
        let different = self
            .scene
            .as_ref()
            .is_none_or(|s| s.manifest.scene != wanted);
        let dt = self.updated.elapsed().as_secs_f32();
        self.updated = Instant::now();
        let immediate = std::env::var("MERCS_SHELL_REDUCED_MOTION").as_deref() == Ok("1");
        let exit_ready = self
            .exit
            .as_ref()
            .is_none_or(|exit| now >= exit.fade_at() && !self.pan.moving());
        if self.scene.is_none() && self.failed != Some(wanted) {
            self.fade.opacity = 1.;
        }
        let switch = self.fade.step(
            if self.awaiting_present { 0. } else { dt },
            different && exit_ready,
            self.pending.is_some(),
            immediate,
        );
        if switch {
            let (_, result) = self.pending.take().unwrap();
            let origin = self.scene.as_ref().map(|s| s.manifest.scene.clone());
            self.exit = None;
            self.arrival = None;
            self.sway.reset();
            // Drop the outgoing GPU package before upload: residency stays bounded
            // to one room. Its final frame was black; menus remain independently live.
            if let Some(scene) = &self.scene {
                self.clocks
                    .insert(scene.manifest.scene.clone(), scene.clocks.clone());
            }
            self.scene = None;
            self.model = None;
            self.others.clear();
            self.pan = Default::default();
            self.pick = None;
            self.movies.clear();
            self.ui_dirty = true;
            match result
                .and_then(|p| Scene::upload(h, p, 0.))
                .map(|mut scene| {
                    fit_sliding_doors(h, &mut scene);
                    fit_dropship_foreground(h, &mut scene);
                    scene
                }) {
                Ok(mut scene) => {
                    if let Some(clocks) = self
                        .clocks
                        .get(wanted)
                        .filter(|c| c.len() == scene.clocks.len())
                    {
                        scene.clocks.clone_from(clocks);
                    }
                    let now = self.start.elapsed().as_secs_f64();
                    // Base poses are closed. Discard old door holds while
                    // retaining every independent ambient animation clock.
                    for (action, clock) in scene.manifest.actions.iter().zip(&mut scene.clocks) {
                        if navigation::is_door(&action.source) {
                            clock.running = false;
                        }
                    }
                    if !immediate {
                        if let Some(door) = origin
                            .as_deref()
                            .and_then(|from| navigation::entry_door(from, wanted))
                        {
                            if let Some(close) = door.close() {
                                if let Some(duration) = scene
                                    .manifest
                                    .actions
                                    .iter()
                                    .find(|a| a.source == close)
                                    .map(|a| a.duration_seconds)
                                {
                                    scene.trigger(close, now);
                                    self.door_heard = Some(door);
                                    self.arrival = Some((door, now + duration));
                                }
                            }
                        }
                    }
                    self.movies = scene
                        .manifest
                        .screens
                        .iter()
                        .filter_map(Movie::open)
                        .collect();
                    self.awaiting_present = !immediate;
                    self.fade.opacity = if immediate { 0. } else { 1. };
                    self.scene = Some(scene);
                    self.error = None;
                }
                Err(e) => {
                    eprintln!("Shell scene {wanted}: {e}");
                    self.fail(e);
                    return false;
                }
            }
        }
        let ready = self
            .scene
            .as_ref()
            .is_some_and(|s| s.manifest.scene == wanted);
        if self.failed == Some(wanted) {
            self.fade.opacity = 0.;
            return false;
        }
        self.waiting = self.scene.is_none();
        if !ready && self.loading.is_none() && self.pending.is_none() && self.failed != Some(wanted)
        {
            self.cached = None;
            self.speculative = false;
            self.loading = Some((wanted, load_room(wanted)));
        }
        // One bounded CPU candidate, never a second resident GPU room. Only
        // speculate once per room visit and never start alongside a demand load.
        if ready
            && self.fade.opacity == 0.
            && self.loading.is_none()
            && self.cached.is_none()
            && self.prefetched_from != Some(wanted)
        {
            let adjacent = match wanted {
                "spaceport" => "office",
                "office" | "dropship" => "mechbay",
                _ if deployed => "dropship",
                _ => "office",
            };
            self.loading = Some((adjacent, load_room(adjacent)));
            self.speculative = true;
            self.prefetched_from = Some(wanted);
        }
        if let Some((model, pick)) = &self.pick {
            if let Some(result) = pick.poll(h) {
                if self
                    .model
                    .as_ref()
                    .is_some_and(|(m, _)| Arc::ptr_eq(m, model))
                {
                    self.picked = result;
                }
                self.pick = None;
            }
        }
        self.scene.is_some()
    }
    pub fn begin_ui(&mut self, ctx: &egui::Context, ready: bool) {
        ctx.data_mut(|d| {
            d.insert_temp(
                egui::Id::new("shell-navigation-camera"),
                ready && (self.exit.is_some() || self.arrival.is_some()),
            );
            d.insert_temp(
                egui::Id::new("shell-departure-door"),
                self.departure_door_active(),
            );
            d.insert_temp(
                egui::Id::new("shell-world-active"),
                self.waiting
                    || ready
                        && self.wanted.is_some_and(|w| roster_layout(w).is_some())
                        && self
                            .scene
                            .as_ref()
                            .is_some_and(|s| Some(s.manifest.scene.as_str()) == self.wanted),
            );
            d.remove::<Request>(egui::Id::new("shell-world-request"));
            d.remove::<crate::shell_roster::Roster>(egui::Id::new("shell-world-roster"));
        });
        ctx.style_mut(|s| {
            s.visuals.panel_fill = if ready || self.waiting {
                egui::Color32::TRANSPARENT
            } else {
                {
                    let c = mercs_shell::theme::palette::PANEL_GLASS;
                    egui::Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a)
                }
            }
        });
    }
    pub fn end_ui(&mut self, ctx: &egui::Context) {
        if !self.preserve_view {
            ctx.input(|input| {
                self.pointer_held = input.pointer.any_down();
                if !input.pointer.any_down() {
                    let rect = input.screen_rect();
                    self.sway.cursor = input.pointer.hover_pos().map_or([0., 0.], |p| {
                        [
                            ((p.x - rect.center().x) / (rect.width() * 0.5)).clamp(-1., 1.),
                            ((rect.center().y - p.y) / (rect.height() * 0.5)).clamp(-1., 1.),
                        ]
                    });
                }
            });
        }
        if self.preserve_view
            || self
                .scene
                .as_ref()
                .is_some_and(|s| Some(s.manifest.scene.as_str()) != self.wanted)
        {
            return;
        }
        let roster = ctx
            .data(|d| {
                d.get_temp::<crate::shell_roster::Roster>(egui::Id::new("shell-world-roster"))
            })
            .unwrap_or_default();
        if roster.focus != self.roster.focus || roster.overview != self.roster.overview {
            self.pick = None;
            self.picked = None;
        }
        self.roster = roster;
        self.request = ctx.data(|d| d.get_temp::<Request>(egui::Id::new("shell-world-request")));
        if self.roster.overview {
            self.request = None;
        }
    }
    pub fn render(&mut self, h: &mut Hardware) -> Result<(), String> {
        use crate::shell_camera::Pose;
        use mercs_render::math::Vec3;
        let now = self.start.elapsed().as_secs_f64();
        let dt = self.rendered.elapsed().as_secs_f32();
        self.rendered = Instant::now();
        let scene = self.scene.as_mut().ok_or("scene unavailable")?;
        scene.world.post.effects[3] = self.fade.opacity;
        // **The MechBay's ambience**, stepped here so its light changes are
        // packed by this frame's tick.
        if scene.manifest.scene == "mechbay" {
            if self.ambience.is_none() {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(1, |d| d.as_nanos() as u64);
                self.ambience = Some(crate::shell_ambience::Ambience::new(&scene.manifest, seed));
            }
        } else {
            self.ambience = None;
        }
        let mut ambient = self.ambience.as_mut().map(|a| a.step(f64::from(dt)));
        if ambient.is_none()
            && scene.manifest.batches.iter().any(|b| b.id == "galleries")
            && !matches!(
                std::env::var("MERCS_SHELL_AMBIENCE").as_deref(),
                Ok("off" | "0" | "none")
            )
            && std::env::var("MERCS_SHELL_REDUCED_MOTION").as_deref() != Ok("1")
        {
            use crate::hardware::shell_world::scene::point_light;
            let t = (now % 600.) as f32;
            let mut a = crate::shell_ambience::Frame::default();
            let power = if std::env::var("MERCS_SHELL_REDUCED_FLICKER").as_deref() == Ok("1") {
                0.
            } else {
                1.
            };
            a.shader = [t, 0., 0., power];
            match scene.manifest.scene.as_str() {
                "office" => {
                    a.shader[1] = -1.;
                    let level = 0.22 + power * 0.08 * (t * std::f32::consts::TAU / 6.).sin();
                    a.lights.push(point_light(
                        [-3.64, -2.42, 1.56],
                        [1., 0.35, 0.06],
                        level,
                        0.45,
                    ));
                }
                "spaceport" => {
                    let phase = t % 30.;
                    let x = -20. + 30. * (phase / 12.).min(1.);
                    a.shader[2] = x;
                    if (0.5..11.5).contains(&phase) {
                        let gain = ((phase - 0.5).min(11.5 - phase)).min(1.);
                        a.lights.push(point_light(
                            [x + 1.52, 15.7, 2.4],
                            [0.48, 0.78, 1.],
                            95. * gain,
                            6.,
                        ));
                    }
                    if phase >= 4. && phase - dt.clamp(0., 0.25) < 4. {
                        self.ambient_heard.push(AmbientSound::Motor);
                    }
                }
                "dropship" => {
                    let phase = t % 24.;
                    if (6.0..7.8).contains(&phase) {
                        for i in 0..32 {
                            let age = (phase - 6. - i as f32 * 0.019) / 1.15;
                            if !(0. ..1.).contains(&age) {
                                continue;
                            }
                            let angle = i as f32 * 2.4;
                            let strength = 0.018 * (std::f32::consts::PI * age).sin();
                            a.particles.push(crate::hardware::shell_world::Particle {
                                position: [
                                    1.60 + age * (0.32 + 0.10 * angle.sin()),
                                    1.05 + age * 0.13 * angle.cos(),
                                    4.12 - 0.36 * age,
                                ],
                                velocity: [0.; 3],
                                colour: [strength, strength * 0.85, strength * 0.61],
                                width: 0.026 + age * 0.09,
                            });
                        }
                    }
                }
                _ => {}
            }
            ambient = Some(a);
        }
        if let Some(a) = &ambient {
            if a.ballast {
                self.ambient_heard.push(AmbientSound::Ballast);
            }
            if a.takeoff_began {
                self.ambient_heard.push(AmbientSound::Takeoff);
            }
            if let Some(item) = a.accent {
                self.ambient_heard.push(AmbientSound::Accent(item));
            }
        }
        scene.tweaks = ambient.as_ref().map_or(Vec::new(), |a| a.tweaks.clone());
        scene.extra_lights = ambient.as_ref().map_or(Vec::new(), |a| a.lights.clone());
        scene
            .world
            .set_particles(h, ambient.as_ref().map_or(&[][..], |a| &a.particles));
        scene.world.post.effects[0] =
            scene.lighting.exposure + ambient.as_ref().map_or(0., |a| a.exposure);
        for (batch, mesh) in scene.manifest.batches.iter().zip(&scene.meshes) {
            if let Some(strength) = takeoff_glow(&scene.manifest.scene, &batch.id) {
                mesh.glow(h, strength);
            }
        }
        scene.tick(h, now);
        let films = std::time::Instant::now();
        for movie in &mut self.movies {
            movie.tick(h, scene, now);
        }
        self.film_ms = films.elapsed().as_secs_f64() * 1000.;
        let mut camera = scene.camera(self.request.is_some());
        if let Some(a) = &ambient {
            camera.ambience = a.shader;
        }
        let size = h.size();
        let aspect = (16. / 9.) * size.1 as f32 / size.0 as f32;
        let reference = &scene.manifest.cameras.reference;
        let mut projection = crate::hardware::shell_world::gpu_projection(
            crate::hardware::shell_world::scene::row_matrix(reference.projection_matrix_rows),
        );
        // The derived four-stand variant carries its stands in its manifest;
        // the authored MechBay takes the trial layout. Other rooms have none.
        let variant = scene.manifest.roster_stands.len() == 4;
        let layout: Option<(Vec<Stand>, f32)> = if variant {
            Some((
                scene
                    .manifest
                    .roster_stands
                    .iter()
                    .map(|&position| Stand {
                        position,
                        yaw: std::f32::consts::PI,
                    })
                    .collect(),
                1.,
            ))
        } else {
            roster_layout(&scene.manifest.scene).map(|(s, scale)| (s.to_vec(), scale))
        };
        let roster_bay = layout.is_some();
        // The Dropship's bay is read-only: it shows the deployed company where
        // it stands and does not take the camera to a chosen Mech.
        let dropship_bay = scene.manifest.scene == "dropship";
        // **TEMPORARY**: the live panel overrides the measured constants.
        let layout = layout.map(|l| {
            if dropship_bay {
                let mut occupied: Vec<usize> = self.roster.actors.iter().map(|a| a.stand).collect();
                occupied.sort_unstable();
                occupied.dedup();
                (dropship_bay_stands(&occupied), DROPSHIP_BAY_MECH_SCALE)
            } else {
                l
            }
        });
        let focused_stand = self
            .roster
            .actors
            .iter()
            .find(|a| Some(a.identity) == self.roster.focus)
            .map_or(3, |a| a.stand);
        let (stands, mech_scale) = layout.unwrap_or_else(|| {
            (
                vec![Stand {
                    position: [2., 18., 0.],
                    yaw: std::f32::consts::PI,
                }],
                1.,
            )
        });
        let stand = stands[if roster_bay { focused_stand } else { 0 }];
        let mut goal = Pose {
            eye: reference.position_m,
            target: reference.target_m,
            lens: [projection.0[0] * aspect, projection.0[5]],
            shift: [0., 0.],
        };
        let desk = desk_focus(&scene.manifest.scene, self.screen);
        // The lab's list is seen from the gantry railing beside its terminal;
        // every other bay view without a chosen Mech keeps the overview.
        if variant && self.screen == Screen::MechLab {
            goal.eye = LAB_GANTRY_EYE;
            goal.target = LAB_GANTRY_TARGET;
        } else if variant {
            goal = Pose {
                eye: BAY_OVERVIEW_EYE,
                target: [0., 18., 6.],
                lens: [0.50 * aspect, 0.8889],
                shift: [0.15, 0.],
            };
        } else if let Some(focus) = desk {
            goal = focus.camera(goal);
            // The row is wider than the view, so the camera looks along it to
            // whichever Mech the list has chosen, and down the middle when it
            // has chosen none. The eye does not move: this is a turn of the
            // head, which is what the rest of the row being in the same room
            // makes possible.
            if dropship_bay {
                goal.target[0] = self
                    .roster
                    .focus
                    .and_then(|id| self.roster.actors.iter().find(|a| a.identity == id))
                    .and_then(|a| stands.get(a.stand))
                    .map_or(0., |s| s.position[0]);
            }
        } else {
            // Same-room desk navigation changes the sightline, not the room clock.
            let offset = match self.screen {
                Screen::MercNet | Screen::Personnel => 0.4,
                Screen::Store => -0.4,
                _ => 0.,
            };
            goal.target[0] += offset;
        }
        let mut mech_pose = None;
        if let Some(request) = &self.request {
            if !self
                .model
                .as_ref()
                .is_some_and(|(m, _)| Arc::ptr_eq(m, &request.model))
            {
                self.model = Some((
                    request.model.clone(),
                    Model::upload(&scene.world, h, &request.model, true)?,
                ));
                self.pick = None;
            }
            let (_, model) = self.model.as_ref().unwrap();
            if roster_bay {
                model.check_clearance()?;
            }
            // The turn's zero faces the camera, which looks back along the facing.
            // Aboard, a chosen Mech stands in the row like the rest of them:
            // it keeps the stand's own facing and does not turn, and it takes
            // the row's trim rather than the row's nominal scale.
            let pose = if dropship_bay {
                stand.pose(dropship_bay_mech_scale(model.width, model.height), 0.)
            } else {
                stand.pose(mech_scale, std::f32::consts::PI - request.turn)
            };
            mech_pose = (!dropship_bay).then_some(pose);
            for mesh in &model.meshes {
                mesh.pose(h, pose, request.selected)?;
                mesh.wear(h, request.wear);
            }
            let preview = scene.manifest.cameras.preview.as_ref().unwrap_or(reference);
            if !dropship_bay {
                projection = crate::hardware::shell_world::gpu_projection(
                    crate::hardware::shell_world::scene::row_matrix(preview.projection_matrix_rows),
                );
                let fraction =
                    (request.rect.height() * request.scale / size.1 as f32).clamp(0.1, 1.);
                let width_fraction =
                    (request.rect.width() * request.scale / size.0 as f32).clamp(0.05, 1.);
                let (height, radius) = (model.height * mech_scale, model.radius * mech_scale);
                let needed = (height * projection.0[5] / (2. * fraction * 0.76))
                    .max(radius * projection.0[0] * aspect / (width_fraction * 0.90));
                // In the authored bay the hall stand's camera stays in front of the
                // balcony edge (y -9.5); a Mech that needs more room widens the lens.
                let distance = needed.clamp(9., if variant { 30. } else { 26. });
                let lens_scale = (distance / needed).min(1.);
                projection.0[0] *= lens_scale;
                projection.0[5] *= lens_scale;
                let target = [stand.position[0], stand.position[1], height * 0.5];
                let eye = stand_eye(stand, distance, target[2]);
                let centre = request.rect.center() * request.scale;
                goal = Pose {
                    eye,
                    target,
                    lens: [projection.0[0] * aspect, projection.0[5]],
                    shift: [
                        centre.x / size.0 as f32 * 2. - 1.,
                        1. - centre.y / size.1 as f32 * 2.,
                    ],
                };
            }
        }
        self.others.retain(|(id, model, _)| {
            roster_bay
                && self
                    .roster
                    .actors
                    .iter()
                    .any(|a| a.identity == *id && Arc::ptr_eq(&a.model, model))
        });
        // **Where each garage's welder works** (`crate::shell_ambience`), for
        // the next frame: the Mech's own weld site (`shell_model::weld_site`),
        // carried through the pose the Mech is drawn with, so a Mech the
        // Hangar turns on its stand takes its sparks round with it. The
        // welder stops while the lab has the Mech in focus, as the owner
        // asked.
        if let Some(ambience) = &mut self.ambience {
            let mut garages = [None; 3];
            if roster_bay && !variant && !dropship_bay {
                for actor in self.roster.actors.iter().filter(|a| a.stand < 3) {
                    let focused =
                        self.request.is_some() && Some(actor.identity) == self.roster.focus;
                    let model = if focused {
                        self.model.as_ref().map(|(_, m)| m)
                    } else {
                        self.others
                            .iter()
                            .find(|(id, _, _)| *id == actor.identity)
                            .map(|(_, _, m)| m)
                    };
                    let Some(model) = model else {
                        continue;
                    };
                    let stand = stands[actor.stand];
                    let pose = match (&self.request, focused) {
                        (Some(request), true) => {
                            stand.pose(mech_scale, std::f32::consts::PI - request.turn)
                        }
                        _ => stand.pose(mech_scale, 0.),
                    };
                    let m = pose.0;
                    let (p, o) = model.weld;
                    let point = [0, 1, 2].map(|r| {
                        m[r * 4] * p[0] + m[r * 4 + 1] * p[1] + m[r * 4 + 2] * p[2] + m[r * 4 + 3]
                    });
                    let outward = [0, 1, 2]
                        .map(|r| m[r * 4] * o[0] + m[r * 4 + 1] * o[1] + m[r * 4 + 2] * o[2]);
                    let length = outward.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                    garages[actor.stand] = Some(crate::shell_ambience::Garage {
                        point,
                        outward: outward.map(|x| x / length),
                        working: !(focused && self.screen == Screen::MechLab),
                    });
                }
            }
            ambience.set_garages(garages);
        }
        let immediate = std::env::var("MERCS_SHELL_REDUCED_MOTION").as_deref() == Ok("1");
        // **The hall stand's Mech steps aside for garages B and C** (see
        // [`AUTHORED_BAY_BEHIND_HALL`]); only in the authored MechBay, whose
        // stand 3 is the one out on the floor.
        let hall_clear = roster_bay
            && !variant
            && !dropship_bay
            && self.request.is_some()
            && AUTHORED_BAY_BEHIND_HALL.contains(&focused_stand);
        let step = if immediate {
            1.
        } else {
            dt / HALL_STAND_FADE_SECONDS
        };
        let wanted = if hall_clear { 0. } else { 1. };
        self.hall_stand += (wanted - self.hall_stand).clamp(-step, step);
        let hall_keep = self.hall_stand * self.hall_stand * (3. - 2. * self.hall_stand);
        if roster_bay {
            for actor in &self.roster.actors {
                if self.request.is_some() && Some(actor.identity) == self.roster.focus {
                    continue;
                }
                if !self.others.iter().any(|(id, _, _)| *id == actor.identity) {
                    let model = Model::upload(&scene.world, h, &actor.model, true)?;
                    model.check_clearance()?;
                    // Every Mech can dissolve, and is kept whole below unless
                    // it is on the hall stand: a Mech keeps its model when it
                    // moves stands, so the plane cannot belong to one stand.
                    for mesh in &model.meshes {
                        mesh.clip(h, CLIP_EVERYTHING);
                    }
                    self.others
                        .push((actor.identity, actor.model.clone(), model));
                }
                let model = &self
                    .others
                    .iter()
                    .find(|(id, _, _)| *id == actor.identity)
                    .unwrap()
                    .2;
                let scale = if dropship_bay {
                    dropship_bay_mech_scale(model.width, model.height)
                } else {
                    mech_scale
                };
                let pose = stands[actor.stand].pose(scale, 0.);
                // After the pose, which leaves the keep at zero.
                let keep = if !dropship_bay && !variant && actor.stand == AUTHORED_BAY_HALL_STAND {
                    hall_keep
                } else {
                    1.
                };
                for mesh in &model.meshes {
                    mesh.pose(h, pose, None)?;
                    mesh.wear(h, actor.wear);
                    mesh.pickable(h, false);
                    mesh.keep_clipped(h, keep);
                }
            }
        }
        let reference_goal = crate::shell_camera::Pose {
            eye: reference.position_m,
            target: reference.target_m,
            lens: [
                reference.projection_matrix_rows[0][0] * aspect,
                reference.projection_matrix_rows[1][1],
            ],
            shift: [0., 0.],
        };
        if self.arrival.is_some_and(|(_, until)| now >= until) {
            self.arrival = None;
        }
        let doorway = self
            .departure_door
            .as_ref()
            .filter(|e| !e.finished(now))
            .map(|e| (e.door, 0.8))
            .or_else(|| self.exit.as_ref().map(|e| (e.door, 0.8)))
            .or_else(|| self.arrival.map(|(door, _)| (door, 0.4)))
            // One door does not take the camera with it, because turning to
            // watch it would show a part of the room that was never built.
            .filter(|(door, _)| door.takes_the_camera());
        if let Some((door, advance)) = doorway {
            goal = door.camera(reference_goal, advance);
        }
        // Doorways keep the bay's quick law: their timing is tied to the leaf
        // opening. Only a settled same-room move takes the slower desk pace.
        let balcony = reference.position_m;
        let pose = if doorway.is_none() && !variant && scene.manifest.scene == "mechbay" {
            self.pan.step_via(
                goal,
                dt,
                immediate,
                navigation::desk_pan_seconds,
                |from, to| authored_bay_detour(from.eye, to.eye, balcony),
            )
        } else if doorway.is_none() && !variant {
            self.pan
                .step_paced(goal, dt, immediate, navigation::desk_pan_seconds)
        } else if variant {
            self.pan.step_via(
                goal,
                dt,
                immediate,
                |distance| (distance / 32.).max(0.45),
                |from, to| bay_detour(from.eye, to.eye, LAB_GANTRY_EYE),
            )
        } else {
            self.pan.step(goal, dt, immediate)
        };
        let pose = if doorway.is_none() {
            self.sway
                .apply(pose, dt, immediate, self.preserve_view || self.pointer_held)
        } else {
            pose
        };
        let pose = self.review_pose.unwrap_or(pose);
        self.last_view = Some(pose);
        // A takeoff's rumble, kept out of `last_view`, which seeds the next
        // pan; not in reduced motion, nor in a review's fixed pose.
        let pose = match &ambient {
            Some(a) if !immediate && self.review_pose.is_none() => {
                let shaken = |p: [f32; 3], k: f32| std::array::from_fn(|i| p[i] + a.shake[i] * k);
                Pose {
                    eye: shaken(pose.eye, 1.),
                    target: shaken(pose.target, 0.4),
                    ..pose
                }
            }
            _ => pose,
        };
        projection.0[0] = pose.lens[0];
        projection.0[5] = pose.lens[1];
        let vec = |p: [f32; 3]| Vec3::new(p[0], p[1], p[2]);
        camera.eye = pose.eye;
        camera.view_projection = projection.multiply(Mat4::look_at(
            vec(pose.eye),
            vec(pose.target),
            Vec3::new(0., 0., 1.),
        ));
        for j in 0..4 {
            camera.view_projection.0[j] += pose.shift[0] * camera.view_projection.0[12 + j];
            camera.view_projection.0[4 + j] += pose.shift[1] * camera.view_projection.0[12 + j];
        }
        if variant {
            camera.shadow_projection = crate::hardware::shell_world::gpu_projection(
                Mat4::orthographic(100., 75., 0.1, 180.),
            )
            .multiply(Mat4::look_at(
                Vec3::new(-25., -10., 65.),
                Vec3::new(0., 18., 0.),
                Vec3::new(0., 0., 1.),
            ));
        }
        // **Take the Dropship's own foreground out of the way.** The bay is
        // the next section of the same room, so the rail, the bulkhead and the
        // overhead pipes stand between the camera and it however the camera is
        // placed -- measured, they hide the Mechs' legs entirely and cross the
        // outer two's heads. Rather than find a camera that dodges them, which
        // the room does not have, the near section dissolves away as the
        // camera goes forward and comes back as it returns.
        if dropship_bay {
            let wanted = if desk.is_some() { 0. } else { 1. };
            let step = if immediate {
                1.
            } else {
                dt / DROPSHIP_FOREGROUND_SECONDS
            };
            self.foreground += (wanted - self.foreground).clamp(-step, step);
            for (batch, mesh) in scene.manifest.batches.iter().zip(&scene.meshes) {
                if matches!(batch.id.as_str(), "room-near" | "room-near-duct") {
                    mesh.keep_clipped(h, self.foreground);
                }
            }
        }
        let mut meshes: Vec<_> = scene.meshes.iter().chain(&scene.fitted).collect();
        let room = meshes.len();
        if self.request.is_some() && !self.hide_mech {
            if let Some((_, m)) = &self.model {
                meshes.extend(m.meshes.iter());
            }
        }
        // Where the room's meshes end and the Mech's, for the GPU's timers.
        scene.world.timed_split = [room, meshes.len()];
        for (id, _, m) in &self.others {
            if self.request.is_none() || Some(*id) != self.roster.focus {
                meshes.extend(m.meshes.iter());
            }
        }
        self.drawn_close = mech_pose.map(|mech_pose| DrawnClose {
            view_projection: camera.view_projection,
            eye: camera.eye,
            target: pose.target,
            mech_pose,
            stand: if roster_bay { focused_stand } else { 0 },
        });
        scene.world.render(h, &meshes, &camera)?;
        if self.pick.is_none() && !self.pan.moving() && self.fade.opacity == 0. {
            if let Some(request) = &mut self.request {
                if let Some(pos) = request.click.take() {
                    if let Some(pick) = scene.world.pick(
                        h,
                        (pos.x * request.scale).max(0.) as u32,
                        (pos.y * request.scale).max(0.) as u32,
                    ) {
                        self.pick = Some((request.model.clone(), pick));
                    }
                }
            }
        }
        Ok(())
    }
}
fn load_room(wanted: &'static str) -> Receiver<Result<Package, String>> {
    // `MERCS_SHELL_ASSETS`, else `shell-environments` beside the exe, else
    // the build tree's (the owner's Q18 of stage 10, B15).
    let root = crate::bundled::SHELL_ROOMS.root();
    let (tx, rx) = mpsc::sync_channel(1);
    let _ = std::thread::Builder::new().name("shell-room".into()).spawn(move || {
        if let Ok(mode) = std::env::var("MERCS_REVIEW_ARRIVAL") {
            if mode == "slow" || mode == "fail" {
                std::thread::sleep(std::time::Duration::from_millis(800));
            }
            if mode == "fail" {
                let _ = tx.send(Err("simulated unavailable room".to_owned()));
                return;
            }
        }
        let path = root.join(wanted).join("runtime");
        // Every room, the MechBay included, is its exact authored package:
        // `scene.json` and the files `runtime-manifest.json` records. The
        // four-stand `scene-roster.json` is a derived layout that stretches the
        // authored room (`author_roster_variant.py`); it was never an approved
        // asset and loads only on request while stand placement is decided.
        let variant = std::env::var("MERCS_SHELL_ROSTER_VARIANT").as_deref() == Ok("1");
        let result = if wanted == "mechbay" && variant {
            Package::load_roster(&path)
        } else {
            Package::load(&path)
        };
        // The MechBay's cables sway (`crate::shell_ambience`): mark them now,
        // off the render thread. The derived variant's geometry is not the
        // one the table was measured on.
        let result = result.map(|mut package| {
            if wanted == "mechbay" && !variant {
                let mut found = 0;
                for ((mesh, _), batch) in package.meshes.iter_mut().zip(&package.manifest.batches) {
                    found += crate::shell_ambience::tag_cables(&batch.id, mesh);
                }
                if found != crate::shell_ambience::CABLES.len() {
                    eprintln!(
                        "Shell scene mechbay: {found} of {} hanging cables found; the rest stay still",
                        crate::shell_ambience::CABLES.len()
                    );
                }
            }
            package
        });
        let _ = tx.send(result);
    });
    rx
}
// Small indexed original clips are decoded locally and kept out of asset packages.
//
// **A picture is finished once** (2026-12-23): scaled to its monitor and given
// its mip levels on the film's own thread, and kept while the room is open.
// Finishing one took an i7-6700T about 26 ms of the main thread, fourteen
// times a second, for as long as the room stood, though a room's film is
// sixty pictures long and loops. Now the main thread only hands them over.
pub struct Movie {
    clip: String,
    pictures: Option<std::sync::mpsc::Receiver<Finished>>,
    info: Option<crate::media::native::Info>,
    frames: Vec<Pixels>,
    fit: String,
    last: usize,
    started: Option<f64>,
    ended: bool,
}

/// What a film's thread hands the room.
enum Finished {
    Info(crate::media::native::Info),
    Picture(Pixels),
    End,
    Error(String),
}

/// Finished pictures waiting for the room; the film's thread stops there.
const FILM_AHEAD: usize = 4;

/// The side of a monitor's picture, pixels.
const MONITOR: u32 = 512;

/// One decoded picture as its monitor shows it: in its palette's colours,
/// stretched or fitted to the monitor's shape over black, with its mips.
fn finish_picture(
    info: &crate::media::native::Info,
    picture: &crate::media::native::Frame,
    fit: &str,
    aspect: f32,
) -> Pixels {
    use image::imageops;
    let mut src = image::RgbaImage::new(info.width, info.height);
    for (p, &index) in src.pixels_mut().zip(&picture.indices) {
        let n = usize::from(index) * 3;
        *p = image::Rgba([
            picture.palette[n],
            picture.palette[n + 1],
            picture.palette[n + 2],
            255,
        ]);
    }
    let filter = imageops::FilterType::Triangle;
    let image = if fit == "stretch" {
        imageops::resize(&src, MONITOR, MONITOR, filter)
    } else {
        let side = MONITOR as f32;
        let ratio = (src.width() as f32 / src.height() as f32) / aspect;
        let (w, h) = if ratio >= 1. {
            (MONITOR, (side / ratio).max(1.) as u32)
        } else {
            ((side * ratio).max(1.) as u32, MONITOR)
        };
        let mut image = image::RgbaImage::from_pixel(MONITOR, MONITOR, image::Rgba([0, 0, 0, 255]));
        imageops::overlay(
            &mut image,
            &imageops::resize(&src, w, h, filter),
            i64::from((MONITOR - w) / 2),
            i64::from((MONITOR - h) / 2),
        );
        image
    };
    Pixels::rgba(&image, true)
}

impl Movie {
    pub fn review_stats(&self) -> serde_json::Value {
        serde_json::json!({"clip":self.clip,"decoded_frames":self.frames.len(),"declared_frames":self.info.as_ref().map(|i|i.frames),"frame_microseconds":self.info.as_ref().map(|i|i.micros),"fit":self.fit,"ended_decode":self.ended,"last_frame":self.last})
    }

    fn open(screen: &crate::hardware::shell_world::scene::Screen) -> Option<Self> {
        let path = std::fs::read_dir(crate::media::root())
            .ok()?
            .filter_map(Result::ok)
            .find(|p| {
                p.file_name()
                    .to_string_lossy()
                    .eq_ignore_ascii_case(&format!("{}.smk", screen.clip))
            })?
            .path();
        let fit = screen.fit.clone();
        let aspect = screen.aspect.unwrap_or(1.);
        let pictures = crate::media::native::Worker::open(&path)
            .ok()
            .and_then(|worker| Self::finish_ahead(worker, fit.clone(), aspect));
        Some(Self {
            clip: screen.clip.clone(),
            pictures,
            info: None,
            frames: vec![],
            fit,
            last: usize::MAX,
            started: None,
            ended: false,
        })
    }

    /// The film's thread: each decoded picture finished and handed over in
    /// order. It ends with the film, or once the room has let the film go.
    fn finish_ahead(
        mut worker: crate::media::native::Worker,
        fit: String,
        aspect: f32,
    ) -> Option<std::sync::mpsc::Receiver<Finished>> {
        use crate::media::native::Event;
        let (tx, rx) = std::sync::mpsc::sync_channel(FILM_AHEAD);
        std::thread::Builder::new()
            .name("room film".to_owned())
            .spawn(move || {
                let Some(events) = worker.events.take() else {
                    return;
                };
                let mut info = None;
                for event in &events {
                    let finished = match event {
                        Event::Info(i) => {
                            if i.frames > 240
                                || u64::from(i.width) * u64::from(i.height) * u64::from(i.frames)
                                    > 32 * 1024 * 1024
                            {
                                return;
                            }
                            info = Some(i.clone());
                            Finished::Info(i)
                        }
                        Event::Frame(picture) => {
                            let Some(info) = &info else { continue };
                            Finished::Picture(finish_picture(info, &picture, &fit, aspect))
                        }
                        Event::End => Finished::End,
                        Event::Error(e) => Finished::Error(e),
                    };
                    if tx.send(finished).is_err() {
                        return;
                    }
                }
            })
            .ok()?;
        Some(rx)
    }

    /// The pictures finished since the last frame, taken in.
    fn take_in(&mut self) {
        while let Some(finished) = self.pictures.as_ref().and_then(|p| p.try_recv().ok()) {
            match finished {
                Finished::Info(i) => self.info = Some(i),
                Finished::Picture(p) => self.frames.push(p),
                Finished::End => {
                    self.ended = true;
                    self.pictures = None;
                }
                Finished::Error(e) => {
                    eprintln!("Shell monitor {}: {e}", self.clip);
                    self.pictures = None;
                }
            }
        }
    }

    /// The picture due at `now`, where it is not the one already shown.
    fn due(&mut self, now: f64) -> Option<usize> {
        if self.frames.is_empty() {
            return None;
        }
        let start = *self.started.get_or_insert(0.);
        let interval = self
            .info
            .as_ref()
            .map_or(0.071, |i| f64::from(i.micros) / 1_000_000.);
        let frame = ((now - start) / interval) as usize;
        let frame = if self.ended {
            frame % self.frames.len()
        } else {
            frame.min(self.frames.len() - 1)
        };
        if self.last == frame {
            return None;
        }
        self.last = frame;
        Some(frame)
    }

    fn tick(&mut self, h: &Hardware, scene: &Scene, now: f64) {
        self.take_in();
        let Some(frame) = self.due(now) else { return };
        if let Some(index) = scene
            .manifest
            .batches
            .iter()
            .position(|b| b.id == format!("video-{}", self.clip))
        {
            let _ = scene.meshes[index].update_pixels(h, &self.frames[frame]);
        }
    }
}

#[cfg(test)]
mod film_tests {
    use super::*;
    use crate::media::native::{Frame, Info};

    fn film(width: u32, height: u32) -> (Info, Frame) {
        let info = Info {
            width,
            height,
            frames: 3,
            micros: 71_000,
            scale: 0,
            audio: [[0; 3]; 7],
        };
        let picture = Frame {
            palette: (0..768).map(|i| (i * 7 % 256) as u8).collect(),
            indices: (0..width * height).map(|i| (i * 13 % 251) as u8).collect(),
            audio: std::array::from_fn(|_| Vec::new()),
        };
        (info, picture)
    }

    /// **The finished picture is the one the room drew before** it was
    /// finished ahead: the same steps, written out here as they stood.
    #[test]
    fn a_finished_picture_is_the_one_drawn_before() {
        let (info, picture) = film(232, 252);
        for (fit, aspect) in [
            ("stretch", 1.724_137_9),
            ("contain", 1.631_578_9),
            ("contain", 0.8125),
        ] {
            let mut src = image::RgbaImage::new(info.width, info.height);
            for (p, &index) in src.pixels_mut().zip(&picture.indices) {
                let n = usize::from(index) * 3;
                *p = image::Rgba([
                    picture.palette[n],
                    picture.palette[n + 1],
                    picture.palette[n + 2],
                    255,
                ]);
            }
            let mut image = image::RgbaImage::from_pixel(512, 512, image::Rgba([0, 0, 0, 255]));
            if fit == "stretch" {
                image =
                    image::imageops::resize(&src, 512, 512, image::imageops::FilterType::Triangle);
            } else {
                let ratio = (src.width() as f32 / src.height() as f32) / aspect;
                let (w, hh) = if ratio >= 1. {
                    (512, (512. / ratio).max(1.) as u32)
                } else {
                    ((512. * ratio).max(1.) as u32, 512)
                };
                let resized =
                    image::imageops::resize(&src, w, hh, image::imageops::FilterType::Triangle);
                image::imageops::overlay(
                    &mut image,
                    &resized,
                    i64::from((512 - w) / 2),
                    i64::from((512 - hh) / 2),
                );
            }
            let before = Pixels::rgba(&image, true);
            let now = finish_picture(&info, &picture, fit, aspect);
            assert_eq!(
                (now.width, now.height, now.levels, now.format),
                (before.width, before.height, before.levels, before.format)
            );
            assert!(now.bytes == before.bytes, "{fit} {aspect}");
        }
    }

    /// The film plays in order, waits on its last picture until all have
    /// come, then loops; a picture already shown is not handed over again.
    #[test]
    fn a_film_waits_for_its_pictures_and_then_loops() {
        let (info, picture) = film(8, 8);
        let (tx, rx) = std::sync::mpsc::sync_channel(8);
        let mut movie = Movie {
            clip: "test".into(),
            pictures: Some(rx),
            info: None,
            frames: vec![],
            fit: "stretch".into(),
            last: usize::MAX,
            started: None,
            ended: false,
        };
        movie.take_in();
        assert_eq!(movie.due(0.), None);
        let finished = || Finished::Picture(finish_picture(&info, &picture, "stretch", 1.));
        tx.send(Finished::Info(info.clone())).unwrap();
        tx.send(finished()).unwrap();
        tx.send(finished()).unwrap();
        movie.take_in();
        assert_eq!(movie.due(0.), Some(0));
        assert_eq!(movie.due(0.05), None);
        assert_eq!(movie.due(10.), Some(1));
        tx.send(finished()).unwrap();
        tx.send(Finished::End).unwrap();
        movie.take_in();
        assert_eq!(movie.due(0.071 * 2.5), Some(2));
        assert_eq!(movie.due(0.071 * 3.5), Some(0));
        assert_eq!(movie.due(0.071 * 4.5), Some(1));
    }
}

#[cfg(test)]
mod route_tests {
    use super::*;

    /// The rooms are on unless turned off, and the old opt-in still reads on.
    #[test]
    fn the_shell_scenes_default_to_on() {
        for on in [None, Some("1"), Some("on"), Some("")] {
            assert!(scenes_from(on), "{on:?}");
        }
        for off in ["off", "0", "none"] {
            assert!(!scenes_from(Some(off)), "{off}");
        }
    }
    #[test]
    fn desk_menus_focus_their_screens_and_contracts_keep_the_reference() {
        use navigation::Focus;
        assert_eq!(
            desk_focus("spaceport", Screen::MercNet),
            Some(Focus::ComStarTerminal)
        );
        assert_eq!(
            desk_focus("office", Screen::Store),
            Some(Focus::OfficeEmblemMonitor)
        );
        assert_eq!(
            desk_focus("office", Screen::Personnel),
            Some(Focus::OfficeAuxiliaryMonitor)
        );
        for (scene, screen) in [
            ("office", Screen::Contracts),
            ("spaceport", Screen::Bridge),
            ("dropship", Screen::MercNet),
            ("dropship", Screen::Store),
            ("dropship", Screen::Personnel),
            ("mechbay", Screen::MechLab),
        ] {
            assert_eq!(desk_focus(scene, screen), None, "{scene} {screen:?}");
        }
        let reference = crate::shell_camera::Pose {
            eye: [0., -6.4, 2.5],
            target: [0.15, 2.8, 2.48],
            lens: [1.2, 2.17],
            shift: [0.1, 0.],
        };
        for focus in [
            Focus::ComStarTerminal,
            Focus::OfficeEmblemMonitor,
            Focus::OfficeAuxiliaryMonitor,
        ] {
            let pose = focus.camera(reference);
            assert_eq!(
                (pose.target, pose.lens, pose.shift),
                (focus.target(), reference.lens, [0., 0.])
            );
            let ray: Vec<f32> = (0..3).map(|i| pose.target[i] - pose.eye[i]).collect();
            let length = ray.iter().map(|v| v * v).sum::<f32>().sqrt();
            assert!((0.9..4.5).contains(&length), "{focus:?} at {length}");
            // Every screen is approached from the room side, looking into it.
            assert!(ray[1] > 0., "{focus:?}");
        }
    }
    #[test]
    fn phase_routes_keep_owned_bay_and_overlays_independent_of_market_access() {
        for screen in [Screen::Bridge, Screen::MercNet] {
            assert_eq!(route(screen, false), Some("spaceport"));
            assert_eq!(route(screen, true), Some("dropship"));
        }
        for screen in [Screen::Store, Screen::Contracts, Screen::Personnel] {
            assert_eq!(route(screen, false), Some("office"));
            assert_eq!(route(screen, true), Some("dropship"));
        }
        // Deployed, the bay screens stay aboard rather than loading a hangar
        // the company has left; at home they are the MechBay as before.
        for screen in [Screen::Hangar, Screen::Repair, Screen::MechLab] {
            assert_eq!(route(screen, false), Some("mechbay"));
            assert_eq!(route(screen, true), Some("dropship"));
        }
        for screen in [
            Screen::Options,
            Screen::SaveLoad,
            Screen::Takeoff,
            Screen::Mission,
        ] {
            for deployed in [false, true] {
                assert_eq!(route(screen, deployed), None);
            }
        }
    }
}

#[cfg(test)]
mod bay_path_tests {
    use super::*;
    use crate::shell_camera::{Pan, Pose};
    use std::collections::{BTreeMap, BTreeSet, HashMap};
    use std::path::PathBuf;

    struct Geometry {
        triangles: Vec<([[f32; 3]; 3], usize)>,
        names: Vec<String>,
        grid: HashMap<(i32, i32, i32), Vec<u32>>,
    }
    const CELL: f32 = 2.;
    fn cell(v: f32) -> i32 {
        (v / CELL).floor() as i32
    }
    impl Geometry {
        fn load() -> Self {
            Self::load_package(true)
        }
        /// The drawn MechBay triangles: the derived roster variant or the
        /// exact authored package.
        fn load_package(roster: bool) -> Self {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/shell-environments/mechbay/runtime");
            let package = if roster {
                Package::load_roster(&root).unwrap()
            } else {
                Package::load(&root).unwrap()
            };
            Self::of(package)
        }
        /// Another room's exact authored package.
        fn load_room(scene: &str) -> Self {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/shell-environments")
                .join(scene)
                .join("runtime");
            Self::of(Package::load(&root).unwrap())
        }
        fn of(package: Package) -> Self {
            assert_eq!(package.meshes.len(), package.manifest.batches.len());
            let mut triangles = vec![];
            for (batch, (mesh, _)) in package.manifest.batches.iter().zip(&package.meshes) {
                assert_eq!(batch.matrix[0], [1., 0., 0., 0.], "{} is posed", batch.id);
                assert!(batch.motion_target.is_none());
                for t in mesh.indices.chunks_exact(3) {
                    let p = |i: u32| mesh.vertices[i as usize].position;
                    triangles.push((
                        [p(t[0]), p(t[1]), p(t[2])],
                        triangles_batch(&package, batch),
                    ));
                }
            }
            let names = package
                .manifest
                .batches
                .iter()
                .map(|b| b.id.clone())
                .collect();
            let mut grid: HashMap<_, Vec<u32>> = HashMap::new();
            for (index, (t, _)) in triangles.iter().enumerate() {
                let lo: [i32; 3] =
                    std::array::from_fn(|a| cell(t.iter().map(|p| p[a]).fold(f32::MAX, f32::min)));
                let hi: [i32; 3] =
                    std::array::from_fn(|a| cell(t.iter().map(|p| p[a]).fold(f32::MIN, f32::max)));
                for x in lo[0]..=hi[0] {
                    for y in lo[1]..=hi[1] {
                        for z in lo[2]..=hi[2] {
                            grid.entry((x, y, z)).or_default().push(index as u32);
                        }
                    }
                }
            }
            Self {
                triangles,
                names,
                grid,
            }
        }
        /// Batches a segment crosses (Möller–Trumbore, both faces).
        fn crossed(&self, a: [f32; 3], b: [f32; 3], out: &mut BTreeSet<String>) {
            let d: [f32; 3] = std::array::from_fn(|i| b[i] - a[i]);
            let mut seen = BTreeSet::new();
            let lo: [i32; 3] = std::array::from_fn(|i| cell(a[i].min(b[i])));
            let hi: [i32; 3] = std::array::from_fn(|i| cell(a[i].max(b[i])));
            let sub =
                |p: [f32; 3], q: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| p[i] - q[i]) };
            let cross = |p: [f32; 3], q: [f32; 3]| {
                [
                    p[1] * q[2] - p[2] * q[1],
                    p[2] * q[0] - p[0] * q[2],
                    p[0] * q[1] - p[1] * q[0],
                ]
            };
            let dot = |p: [f32; 3], q: [f32; 3]| p[0] * q[0] + p[1] * q[1] + p[2] * q[2];
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        for &index in self.grid.get(&(x, y, z)).into_iter().flatten() {
                            if !seen.insert(index) {
                                continue;
                            }
                            let ([v0, v1, v2], batch) = self.triangles[index as usize];
                            let (e1, e2) = (sub(v1, v0), sub(v2, v0));
                            let p = cross(d, e2);
                            let det = dot(e1, p);
                            if det.abs() < 1e-9 {
                                continue;
                            }
                            let s = sub(a, v0);
                            let u = dot(s, p) / det;
                            let q = cross(s, e1);
                            let v = dot(d, q) / det;
                            let t = dot(e2, q) / det;
                            if (0. ..=1.).contains(&u)
                                && v >= 0.
                                && u + v <= 1.
                                && (0. ..=1.).contains(&t)
                            {
                                out.insert(self.names[batch].clone());
                            }
                        }
                    }
                }
            }
        }
        fn walk(&self, from: Pose, goal: Pose, gantry: Option<[f32; 3]>) -> BTreeSet<String> {
            let mut pan = Pan::default();
            pan.snap(from);
            let mut last = from.eye;
            let mut out = BTreeSet::new();
            for _ in 0..2000 {
                let pose = pan.step_via(
                    goal,
                    1. / 60.,
                    false,
                    |d| (d / 32.).max(0.45),
                    |f, t| gantry.and_then(|g| bay_detour(f.eye, t.eye, g)),
                );
                self.crossed(last, pose.eye, &mut out);
                last = pose.eye;
                if !pan.moving() {
                    return out;
                }
            }
            panic!("the pan never settled");
        }
    }
    fn triangles_batch(
        package: &Package,
        batch: &crate::hardware::shell_world::scene::Batch,
    ) -> usize {
        package
            .manifest
            .batches
            .iter()
            .position(|b| b.id == batch.id)
            .unwrap()
    }
    fn pose(eye: [f32; 3], target: [f32; 3]) -> Pose {
        Pose {
            eye,
            target,
            lens: [1., 1.],
            shift: [0., 0.],
        }
    }

    /// Measured against the triangles the client draws, not the Blender master:
    /// the roster variant's outer garages differ from it.
    #[test]
    #[ignore = "loads the committed populated-bay package; run with --ignored"]
    fn lab_list_eases_from_the_railing_clear_where_the_straight_descent_is_not() {
        let geometry = Geometry::load();
        let gantry = LAB_GANTRY_EYE;
        let railing = pose(gantry, LAB_GANTRY_TARGET);
        let overview = pose(BAY_OVERVIEW_EYE, [0., 18., 6.]);
        let to_overview = geometry.walk(railing, overview, Some(gantry));
        assert!(
            to_overview.is_empty(),
            "railing to overview crossed {to_overview:?}"
        );
        let straight: BTreeSet<String> = [-10., 10.]
            .into_iter()
            .flat_map(|x| {
                let target = [x, 18., 5.];
                geometry.walk(
                    railing,
                    pose(
                        stand_eye(
                            Stand {
                                position: [x, 18., 0.],
                                yaw: std::f32::consts::PI,
                            },
                            16.,
                            5.,
                        ),
                        target,
                    ),
                    None,
                )
            })
            .collect();
        let mut table = BTreeMap::new();
        for x in [-30., -10., 10., 30.] {
            for (distance, height) in [(9., 6.), (16., 10.), (23., 14.), (30., 18.)] {
                let target = [x, 18., height * 0.5];
                let stand = pose(
                    stand_eye(
                        Stand {
                            position: [x, 18., 0.],
                            yaw: std::f32::consts::PI,
                        },
                        distance,
                        target[2],
                    ),
                    target,
                );
                let flown = geometry.walk(overview, stand, Some(gantry));
                let there = geometry.walk(railing, stand, Some(gantry));
                let back = geometry.walk(stand, railing, Some(gantry));
                table.insert(
                    format!("{x} {distance}"),
                    (flown.clone(), there.clone(), back.clone()),
                );
                assert!(
                    flown.is_empty() && there.is_empty() && back.is_empty(),
                    "stand {x} at {distance}: flown {flown:?}, there {there:?}, back {back:?}"
                );
            }
        }
        println!("straight railing descents crossed {straight:?}");
        // The control: the straight descent this detour replaces does cross the terminal.
        assert!(straight.contains("room-near"), "{straight:?}");
        for (case, (flown, there, back)) in &table {
            println!("{case}: flown {flown:?} there {there:?} back {back:?}");
        }
    }

    /// Where a segment first meets the room, if it does.
    fn first_hit(geometry: &Geometry, a: [f32; 3], b: [f32; 3]) -> Option<[f32; 3]> {
        let mut out = BTreeSet::new();
        geometry.crossed(a, b, &mut out);
        if out.is_empty() {
            return None;
        }
        // Bisect to the first crossing for a readable location.
        let (mut lo, mut hi) = (0_f32, 1_f32);
        for _ in 0..24 {
            let mid = (lo + hi) * 0.5;
            let m: [f32; 3] = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * mid);
            let mut probe = BTreeSet::new();
            geometry.crossed(a, m, &mut probe);
            if probe.is_empty() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Some(std::array::from_fn(|i| {
            ((a[i] + (b[i] - a[i]) * hi) * 10.).round() / 10.
        }))
    }

    /// The trial placement in the exact authored MechBay: every chosen-Mech
    /// camera sees its Mech, and every straight move the bay makes between
    /// the balcony view and the stands, or between stands, stays clear of
    /// the drawn triangles. A measurement: it prints each failure.
    #[test]
    #[ignore = "loads the committed authored MechBay package; run with --ignored"]
    fn authored_bay_trial_cameras_clear_the_room() {
        let geometry = Geometry::load_package(false);
        let reference = pose([12., -25., 16.2], [4., 16., 9.2]);
        let mut stands = vec![];
        for (index, stand) in AUTHORED_BAY_STANDS.iter().enumerate() {
            for distance in [9., 12., 16., 20., 26.] {
                for height in [1.5, 4., 7., 9.5, 11.5] {
                    let target = [stand.position[0], stand.position[1], height * 0.5];
                    stands.push((
                        format!("stand {index} d{distance} h{height}"),
                        index,
                        pose(stand_eye(*stand, distance, target[2]), target),
                    ));
                }
            }
        }
        let mut failures = vec![];
        for (name, _, stand) in &stands {
            if let Some(hit) = first_hit(&geometry, stand.eye, stand.target) {
                failures.push(format!("sight {name}: blocked at {hit:?}"));
            }
        }
        let walk = |from: Pose, to: Pose| -> Option<[f32; 3]> {
            let mut pan = Pan::default();
            pan.snap(from);
            let mut last = from.eye;
            for _ in 0..4000 {
                let p = pan.step_via(to, 1. / 60., false, navigation::desk_pan_seconds, |f, t| {
                    authored_bay_detour(f.eye, t.eye, reference.eye)
                });
                if let Some(hit) = first_hit(&geometry, last, p.eye) {
                    return Some(hit);
                }
                last = p.eye;
                if !pan.moving() {
                    return None;
                }
            }
            panic!("never settled");
        };
        let mut moves = 0;
        for (name, index, stand) in &stands {
            for (label, from, to) in [
                ("balcony ->", reference, *stand),
                ("-> balcony", *stand, reference),
            ] {
                moves += 1;
                if let Some(hit) = walk(from, to) {
                    failures.push(format!("move {label} {name}: crosses at {hit:?}"));
                }
            }
            for (other, other_index, to) in &stands {
                if index != other_index && name.ends_with("d16 h7") && other.ends_with("d16 h7") {
                    moves += 1;
                    if let Some(hit) = walk(*stand, *to) {
                        failures.push(format!("move {name} -> {other}: crosses at {hit:?}"));
                    }
                }
            }
        }
        println!(
            "{moves} moves, {} sights, {} failures",
            stands.len(),
            failures.len()
        );
        for f in &failures {
            println!("  {f}");
        }
        assert!(failures.is_empty());
    }

    /// **The Dropship's own bay.** The forward pan has to earn its position
    /// against the room rather than the other way round: the near section's
    /// console bank and rail stand between the reference eye and the far
    /// section, and an eye a hand's breadth lower sees none of the line. So
    /// this measures what the constants claim -- every stand stands on the far
    /// floor, the pan sees all four whole, and the move there and back crosses
    /// nothing. `tools/validate_dropship_bay.py` carries the rest of the
    /// audit, the part that needs the chassis census.
    #[test]
    #[ignore = "loads the committed Dropship package; run with --ignored"]
    fn dropship_bay_pan_sees_every_stand_and_crosses_nothing() {
        let geometry = Geometry::load_room("dropship");
        let package = {
            let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../assets/shell-environments/dropship/runtime");
            Package::load(&root).unwrap()
        };
        let camera = &package.manifest.cameras.reference;
        let reference = pose(camera.position_m, camera.target_m);
        let row = dropship_bay_stands(&[0, 1, 2, 3]);
        let focus = navigation::Focus::DropshipMechBay.camera(reference);
        let mut failures = vec![];

        // The stands are on the far floor, inside its own bounds.
        let floor = package
            .manifest
            .batches
            .iter()
            .find(|b| b.id == "floor-far")
            .and_then(|b| b.bounds)
            .expect("the far floor carries bounds");
        for (index, stand) in row.iter().enumerate() {
            let [x, y, z] = stand.position;
            if x < floor[0][0] || x > floor[1][0] || y < floor[0][1] || y > floor[1][1] || z != 0. {
                failures.push(format!(
                    "stand {index} at {:?} is off the far floor",
                    [x, y, z]
                ));
            }
        }

        // How much of each stand shows **through the foreground**, which is
        // the glimpse from the room's own screens rather than the bay view:
        // at the bay the near section dissolves away entirely, so the Mechs
        // are whole there. Not an assertion either way -- the rail crossing
        // their legs on the Bridge is the view the owner asked for, "visible
        // in the hangar behind the screens and pipes". It is measured so that
        // a later change to the room or the camera can be compared against it
        // rather than guessed at.
        let half = DROPSHIP_BAY_MAX_WIDTH / 2.;
        let top = DROPSHIP_BAY_MAX_HEIGHT;
        for (index, stand) in row.iter().enumerate() {
            let mut seen: Option<(f32, f32)> = None;
            let mut shown = 0;
            let mut total = 0;
            for step in 0..=20_u8 {
                let height = 0.2 + (top - 0.2) * f32::from(step) / 20.;
                for across in [-half, 0., half] {
                    total += 1;
                    let at = [stand.position[0] + across, stand.position[1], height];
                    if first_hit(&geometry, focus.eye, at).is_none() {
                        shown += 1;
                        seen = Some(
                            seen.map_or((height, height), |(a, b)| (a.min(height), b.max(height))),
                        );
                    }
                }
            }
            match seen {
                Some((low, high)) => println!(
                    "stand {index} at x {:+.2}: seen from z {low:.2} to {high:.2},                      {shown} of {total} samples",
                    stand.position[0]
                ),
                None => failures.push(format!(
                    "stand {index} at x {:+.2} cannot be seen from the pan at all",
                    stand.position[0]
                )),
            }
        }

        // The pan is a settled same-room move, so it takes the desk pace and
        // no detour; nothing it passes through may be room.
        let walk = |from: Pose, to: Pose| -> Option<[f32; 3]> {
            let mut pan = Pan::default();
            pan.snap(from);
            let mut last = from.eye;
            for _ in 0..4000 {
                let p = pan.step_paced(to, 1. / 60., false, navigation::desk_pan_seconds);
                if let Some(hit) = first_hit(&geometry, last, p.eye) {
                    return Some(hit);
                }
                last = p.eye;
                if !pan.moving() {
                    return None;
                }
            }
            panic!("never settled");
        };
        for (label, from, to) in [
            ("forward to the bay", reference, focus),
            ("back to the room", focus, reference),
        ] {
            if let Some(hit) = walk(from, to) {
                failures.push(format!("the pan {label} crosses the room at {hit:?}"));
            }
        }

        println!(
            "pan eye {:?} -> {:?}, {} failures",
            focus.eye,
            focus.target,
            failures.len()
        );
        for f in &failures {
            println!("  {f}");
        }
        assert!(failures.is_empty());
    }
}

/// The pocket's geometry must be something the renderer will accept and
/// something a room can contain: closed, outward-facing, and the size it
/// was asked for.
#[test]
fn a_pocket_is_a_closed_outward_box() {
    let mesh = box_mesh([-1., -0.2, 0.], [1., 0.2, 3.5]);
    mesh.validate().expect("the renderer accepts it");
    assert_eq!(mesh.vertices.len(), 24, "a corner per face");
    assert_eq!(mesh.indices.len(), 36, "two triangles a face");
    // Every face points away from the centre.
    let centre = [0., 0., 1.75];
    for v in &mesh.vertices {
        let out: f32 = (0..3)
            .map(|k| v.normal[k] * (v.position[k] - centre[k]))
            .sum();
        assert!(out > 0., "a face points inward: {:?}", v.normal);
    }
    // And every triangle winds the same way as its face's normal.
    for t in mesh.indices.chunks(3) {
        let p: Vec<_> = t
            .iter()
            .map(|i| mesh.vertices[*i as usize].position)
            .collect();
        let e1 = [p[1][0] - p[0][0], p[1][1] - p[0][1], p[1][2] - p[0][2]];
        let e2 = [p[2][0] - p[0][0], p[2][1] - p[0][1], p[2][2] - p[0][2]];
        let cross = [
            e1[1] * e2[2] - e1[2] * e2[1],
            e1[2] * e2[0] - e1[0] * e2[2],
            e1[0] * e2[1] - e1[1] * e2[0],
        ];
        let n = mesh.vertices[t[0] as usize].normal;
        let dot: f32 = (0..3).map(|k| cross[k] * n[k]).sum();
        assert!(dot > 0., "a triangle winds against its face");
    }
}

/// The pocket sits past the doorway on the side the leaf travels, and is
/// the depth it was asked for. Degenerate boxes would be a hole in a wall.
#[test]
fn a_pocket_is_the_depth_it_was_asked_for() {
    let mesh = box_mesh([-1., -0.2, 0.], [-1. + POCKET_DEPTH, 0.2, 3.5]);
    let xs: Vec<f32> = mesh.vertices.iter().map(|v| v.position[0]).collect();
    let span =
        xs.iter().copied().fold(f32::MIN, f32::max) - xs.iter().copied().fold(f32::MAX, f32::min);
    assert!((span - POCKET_DEPTH).abs() < 1e-6, "{span}");
    // A compile-time bound: a pocket moved out of range cannot reach a build.
    const {
        assert!(POCKET_DEPTH > 0.05 && POCKET_DEPTH < 0.4);
    }
}
