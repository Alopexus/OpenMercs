//! **A Mech's silhouettes, front and rear, section by section**, for the
//! Enhanced HUD's own Mech and target panels (`docs/PLAN_ENHANCED_HUD.md`,
//! E4): the owner's reference draws each Mech as two flat outlines, a
//! section a shape, a gap between them. The board drew one humanoid for
//! every chassis, which misreads the Catapult, whose arms are its missile
//! pods; so each chassis's are **generated from its own model** at mission
//! load.
//!
//! **How**: every part the chassis tags with a section (`ChassisModel::
//! part_sections`) is projected straight on from the front and from
//! behind, depth tested, so a section in front hides what it covers, at
//! four times the drawn resolution. A narrow gap is cut where two sections
//! meet, and slivers the cut leaves are dropped. Each section then gives two
//! coverage masks, averaged down: its whole shape (the fill) and a band
//! inside its edge (the line); and each view one more, a dark rim round
//! every line. **The masks are built at the density they are drawn at**
//! ([`Silhouette::at`], cached a density), so the HUD draws them texel for
//! pixel from the glyph atlas (`instrument::Canvas::image_scaled`), and a
//! line is as wide in pixels at any resolution.
//!
//! **Each part is drawn as the section its `OBJL` tag names**, where it
//! stands: a hit is shown where it landed. The tags are the simulation's
//! authority (a hit box is the box round a section's tagged parts, and a
//! destroyed section throws them), and on most chassis they are mirrored
//! against the parts' names, the tag called the left arm on the Mech's
//! right. **The MechLab draws the other way** (ADR 0024: each pair on the
//! side its name says), and these did too until the owner's flight of
//! 2026-10-01: shooting a target's right arm lit its left. The model's world
//! axes face `+Z` with `+X` on the pilot's left
//! (`chassis_model::MODEL_TO_WORLD_YAW_DEGREES`), so from the front the
//! Mech's right is on the viewer's left (the reference's `R FRONT L`) and
//! from behind its left (`L REAR R`).
//!
//! **Side torsos are drawn, not measured.** No chassis has side-torso
//! geometry or a side-torso hit box: its torso is two parts, the hips and
//! the upper body, both tagged the centre torso, and a hit on them rolls
//! left, centre or right (`damage::resolve_classic_hit`). So where a
//! chassis has arms, the torso's outer thirds are drawn as its side torsos,
//! each beside its own arm's tag, as BattleTech's paper doll divides it
//! (a side torso's loss takes its arm).
use mercs_assets::chassis_model::ChassisModel;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// A face whose normal's `z` is below this is a torso's back, coloured by
/// its rear armour (the doll's shader took it as `-0.25`).
const BACK_FACING: f32 = -0.25;

/// The eight sections, in the simulation's order.
pub const SECTIONS: usize = 8;
/// The views: from the front, from behind.
pub const FRONT: usize = 0;
pub const REAR: usize = 1;
/// **A view's units**: the Mech this tall, or this wide where it is wider,
/// which the HUD fits into its boxes.
pub const HEIGHT: f32 = 150.0;
/// How many cells a texel is built from, across and down.
const SUPER: usize = 4;
/// Half the gap cut between two sections, the line's width inside a
/// section's edge, and the rim's beyond the line, texels: the frame's
/// pixels, as the masks are drawn.
const GAP_HALF: f32 = 0.9;
const LINE: f32 = 1.6;
const RIM: f32 = 1.0;
/// A piece of a section smaller than this, texels square, is dropped: the
/// slivers the gap leaves, and faces seen nearly edge on.
const LEAST_PIECE: f32 = 6.0;
/// The empty margin round a view's grid, texels, so a section's edge is
/// inside it and the rim round it has room.
const MARGIN: usize = 3;
/// No section in a cell.
const EMPTY: u8 = u8::MAX;
/// The sections by the simulation's index: the side torsos, the centre's,
/// and the paired sections.
const LEFT_TORSO: u8 = 1;
const CENTRE_TORSO: u8 = 2;
const RIGHT_TORSO: u8 = 3;
const LEFT_ARM: u8 = 4;
const RIGHT_ARM: u8 = 5;
/// **Each side torso's share of the torso's width**: a third, as
/// BattleTech's paper doll divides a torso.
const SIDE_TORSO: f32 = 1.0 / 3.0;
/// The legs' tags: every other section stands on the torso.
pub const LEGS: [usize; 2] = [6, 7];
/// **The view from above's units** ([`Silhouette::plan_at`]): the Mech's
/// furthest point from the upright it turns about stands this far from it.
pub const PLAN_REACH: f32 = 100.0;
/// The densities a view is built at, to a 64th of a texel a unit.
const DENSITY_STEP: f32 = 64.0;

/// **A coverage mask**: `size` texels, rows first, 0 to 255, its top left
/// `at` texels from its view's top left (a little outside it for a rim).
#[derive(Debug, Clone, PartialEq)]
pub struct Mask {
    pub at: [i32; 2],
    pub size: [u32; 2],
    pub texels: Vec<u8>,
}

/// **One view's masks**: each section's fill and line (none for a section
/// it does not show), and the rim.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub fill: [Option<Mask>; SECTIONS],
    pub line: [Option<Mask>; SECTIONS],
    pub rim: Option<Mask>,
}

/// **Both views built at one density**: how many view units a texel spans,
/// the density's key (for the atlas's), and the views.
#[derive(Debug, Clone, PartialEq)]
pub struct Views {
    pub texel: f32,
    pub density: u32,
    pub views: [View; 2],
}

/// **The Mech from above, built at one density**: how many of its units
/// ([`PLAN_REACH`]) a texel spans and the density's key, the upright the
/// torso turns about in texels from the view's top left, and two views, the
/// torso with all it carries and the legs, so each can be turned on the
/// other. The way it faces is up, its left on the left.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub texel: f32,
    pub density: u32,
    pub origin: [f32; 2],
    pub torso: View,
    pub legs: View,
}

/// **A chassis's silhouettes**: the key its masks are cached under in the
/// glyph atlas, both views' extent in view units, each view's triangles
/// projected into them with the section each is drawn as, whether the
/// torso is split, and the views built so far, by density.
#[derive(Debug)]
pub struct Silhouette {
    pub key: u64,
    pub size: [f32; 2],
    projected: [Vec<([[f32; 3]; 3], u8)>; 2],
    split: bool,
    built: Mutex<HashMap<u32, Arc<Views>>>,
    /// The views from above built so far, by density ([`Self::plan_at`]).
    plans: Mutex<HashMap<u32, Arc<Plan>>>,
    /// **What the view from above is cut from where the Mech is drawn
    /// remade** ([`Self::seen_from_above_as`]), else the doll.
    above: Vec<([[f32; 3]; 3], u8)>,
    /// **The same model for the dash's 3D doll** (E5): its triangles in
    /// world axes, three corners each with its face's normal and its tag's
    /// section; its bounds; and, where the torso is split, the model `x` of
    /// its outer thirds, the `+X` one's edge first.
    pub doll: Vec<mercs_render::device::DollVertex>,
    pub low: [f32; 3],
    pub high: [f32; 3],
    pub thirds: Option<[f32; 2]>,
    /// **The arms' tags are mirrored**: the one called the left arm stands
    /// on the Mech's right, `-X`, so its side torso does too.
    pub mirrored: bool,
    /// **Each doll triangle's part of the model** it came from, for
    /// [`Silhouette::posed`]; empty for a silhouette not built from a model.
    parts: Vec<usize>,
}

/// **The section a side's name labels**, for a section index in the HUD's
/// order (head, left, centre and right torso, arms, legs): itself, or on a
/// chassis whose tags are [`Silhouette::mirrored`] its pair's, so a name
/// says the side its part stands on. The tags put the section the game
/// calls the left arm on the Mech's right on most chassis, and the doll
/// and the hits go by the tags; the owner read the names against the doll
/// as a mirror (2026-10-01), so the Enhanced HUD's names follow the body.
/// Its own inverse.
#[must_use]
pub fn named_by_side(index: usize, mirrored: bool) -> usize {
    if !mirrored {
        return index;
    }
    match index {
        1 => 3,
        3 => 1,
        4 => 5,
        5 => 4,
        6 => 7,
        7 => 6,
        other => other,
    }
}

/// A key for a chassis's masks, from its name.
#[must_use]
pub fn key_of(chassis: &str) -> u64 {
    // FNV-1a: stable across runs, which a cache key need not be but a
    // review's picture is easier to compare with.
    chassis.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// **A chassis's silhouettes from its model**, `None` for a model with no
/// tagged part.
#[must_use]
pub fn of(model: &ChassisModel, key: u64) -> Option<Silhouette> {
    let mut triangles = Vec::new();
    let mut parts = Vec::new();
    for (index, (part, section)) in model
        .part_nodes
        .iter()
        .zip(&model.part_sections)
        .enumerate()
    {
        let Some(section) = section.filter(|s| usize::from(*s) < SECTIONS) else {
            continue;
        };
        for t in model.triangles.get(part.triangles.clone()).unwrap_or(&[]) {
            triangles.push((t.map(|v| [v.x, v.y, v.z]), section));
            parts.push(index);
        }
    }
    let mut silhouette = build(&triangles, key)?;
    silhouette.parts = parts;
    Some(silhouette)
}

/// **The silhouettes of `triangles`**, each in world axes (`+Y` up, facing
/// `+Z`, `+X` the Mech's left) with its section's tag.
#[must_use]
pub fn build(triangles: &[([[f32; 3]; 3], u8)], key: u64) -> Option<Silhouette> {
    let mean_x = |section: u8| {
        let xs: Vec<f32> = triangles
            .iter()
            .filter(|(_, s)| *s == section)
            .flat_map(|(t, _)| t.map(|v| v[0]))
            .collect();
        (!xs.is_empty()).then(|| xs.iter().sum::<f32>() / xs.len() as f32)
    };
    // Each tag where it stands. The arms say which way round the side
    // torsos go: the left one beside the left arm's tag.
    let mirrored = matches!(
        (mean_x(LEFT_ARM), mean_x(RIGHT_ARM)),
        (Some(l), Some(r)) if l < r
    );
    let tagged = |section: u8| triangles.iter().any(|(_, s)| *s == section);
    let split =
        tagged(LEFT_ARM) && tagged(RIGHT_ARM) && !tagged(LEFT_TORSO) && !tagged(RIGHT_TORSO);
    let mut low = [f32::MAX; 3];
    let mut high = [f32::MIN; 3];
    for (t, _) in triangles {
        for v in t {
            for k in 0..3 {
                low[k] = low[k].min(v[k]);
                high[k] = high[k].max(v[k]);
            }
        }
    }
    let (width, height) = (high[0] - low[0], high[1] - low[1]);
    if triangles.is_empty() || width <= 0.0 || height <= 0.0 {
        return None;
    }
    // View units a model unit: the Mech as tall as HEIGHT, and no wider
    // than it either, so a squat, wide chassis still fits its box.
    let scale = HEIGHT / height.max(width);
    let projected = [FRONT, REAR].map(|view| {
        triangles
            .iter()
            .map(|(t, section)| {
                // Across from the viewer's left: the Mech's right from the
                // front, its left from behind; nearer is further along +Z
                // from the front.
                let p = t.map(|v| {
                    let across = if view == FRONT {
                        v[0] - low[0]
                    } else {
                        high[0] - v[0]
                    };
                    let depth = if view == FRONT { v[2] } else { -v[2] };
                    [across * scale, (high[1] - v[1]) * scale, depth]
                });
                (p, *section)
            })
            .collect()
    });
    // Each tag's middle, which its faces' normals are turned away from: the
    // archive's winding is not to be relied on, and a face's side (a
    // torso's back takes its rear armour) goes by its normal.
    let middle = |section: u8| {
        let (sum, n) = triangles
            .iter()
            .filter(|(_, s)| *s == section)
            .flat_map(|(t, _)| t.iter())
            .fold(([0.0f32; 3], 0usize), |(sum, n), v| {
                ([sum[0] + v[0], sum[1] + v[1], sum[2] + v[2]], n + 1)
            });
        sum.map(|k| k / n.max(1) as f32)
    };
    let middles: [[f32; 3]; SECTIONS] = std::array::from_fn(|s| middle(s as u8));
    let doll: Vec<_> = triangles
        .iter()
        .flat_map(|(t, section)| {
            let [a, b, c] = *t;
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let n = [
                u[1] * v[2] - u[2] * v[1],
                u[2] * v[0] - u[0] * v[2],
                u[0] * v[1] - u[1] * v[0],
            ];
            let length = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-9);
            let from = middles[usize::from(*section)];
            let out: f32 = (0..3)
                .map(|k| n[k] * ((a[k] + b[k] + c[k]) / 3.0 - from[k]))
                .sum();
            let normal = n.map(|k| k / length * if out < 0.0 { -1.0 } else { 1.0 });
            let section = u32::from(*section);
            // A torso's back by its rear armour, the Mech facing +Z, decided
            // here at rest (see `DollVertex::back`).
            let back = normal[2] < BACK_FACING;
            t.map(|position| mercs_render::device::DollVertex {
                position,
                normal,
                section,
                across: position[0],
                back,
            })
        })
        .collect();
    // The torso's outer thirds by model `x`, as `split_torso` divides the
    // views' grid.
    let thirds = split.then(|| {
        let xs = triangles
            .iter()
            .filter(|(_, s)| *s == CENTRE_TORSO)
            .flat_map(|(t, _)| t.map(|v| v[0]));
        let (lo, hi) = xs.fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(x), h.max(x)));
        let side = (hi - lo) * SIDE_TORSO;
        [hi - side, lo + side]
    });
    Some(Silhouette {
        key,
        size: [width * scale, height * scale],
        projected,
        split,
        built: Mutex::new(HashMap::new()),
        plans: Mutex::new(HashMap::new()),
        above: Vec::new(),
        doll,
        low,
        high,
        thirds,
        parts: Vec::new(),
        mirrored,
    })
}

impl Silhouette {
    /// **The doll in `pose`** (the owner, 2026-10-02: the dash's models
    /// move as the Mechs they show do): each triangle's corners and normal
    /// carried by its part's transform, as the world carries the model's
    /// faces (`push_model`); `None` for a silhouette not built from a model,
    /// or a pose not of its model, or one that moves nothing.
    #[must_use]
    pub fn posed(
        &self,
        pose: &mercs_assets::pose::Pose,
    ) -> Option<Vec<mercs_render::device::DollVertex>> {
        if self.parts.len() * 3 != self.doll.len() || pose.is_rest() {
            return None;
        }
        let mut out = Vec::with_capacity(self.doll.len());
        for (triangle, &part) in self.doll.chunks_exact(3).zip(&self.parts) {
            let matrix = pose.transforms.get(part)?;
            let origin = matrix.transform_point([0.0, 0.0, 0.0]);
            for v in triangle {
                let p = matrix.transform_point(v.position.map(f64::from));
                let n = matrix.transform_point(v.normal.map(f64::from));
                #[allow(clippy::cast_possible_truncation)]
                // The colour's classification stays the rest pose's.
                out.push(mercs_render::device::DollVertex {
                    position: p.map(|c| c as f32),
                    normal: std::array::from_fn(|k| (n[k] - origin[k]) as f32),
                    ..*v
                });
            }
        }
        Some(out)
    }

    /// **Both views' masks at `density` texels a view unit** (to a 64th),
    /// built the first time they are asked for.
    pub fn at(&self, density: f32) -> Arc<Views> {
        let key = (density * DENSITY_STEP).round().max(1.0) as u32;
        let mut built = self.built.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(views) = built.get(&key) {
            return Arc::clone(views);
        }
        let density = key as f32 / DENSITY_STEP;
        let views = Arc::new(Views {
            texel: 1.0 / density,
            density: key,
            views: [FRONT, REAR].map(|view| {
                let mut grid = rasterise(&self.projected[view], self.size, density);
                if self.split {
                    // The left torso beside the left arm's tag: toward +X,
                    // on the grid's right from the front and its left from
                    // behind, unless the arms are mirrored.
                    split_torso(&mut grid, (view == FRONT) != self.mirrored);
                }
                masks(grid)
            }),
        });
        built.insert(key, Arc::clone(&views));
        views
    }

    /// **Cut the view from above from `triangles`**, the remade Mech's own
    /// (`remake_mission::Mission::faces_of`) in the model's axes, each with
    /// its section's tag: the pilot of a remade Warhawk sees its rounded
    /// nose there, not the original's square one.
    pub fn seen_from_above_as(&mut self, triangles: Vec<([[f32; 3]; 3], u8)>) {
        self.above = triangles;
        self.plans = Mutex::new(HashMap::new());
    }

    /// **The Mech from above at `density` texels a unit** ([`PLAN_REACH`];
    /// to a 64th), built the first time it is asked for: the display over
    /// the Warhawk's window (`clan_pages::overhead`; the owner, 2026-12-23:
    /// a figure that looks "like a warhawk from above"). At rest, and the
    /// side torsos not drawn apart: it says which way the Mech stands, not
    /// where it is hurt.
    pub fn plan_at(&self, density: f32) -> Arc<Plan> {
        let key = (density * DENSITY_STEP).round().max(1.0) as u32;
        let mut plans = self.plans.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(plan) = plans.get(&key) {
            return Arc::clone(plan);
        }
        let density = key as f32 / DENSITY_STEP;
        let doll: Vec<([[f32; 3]; 3], u8)>;
        let faces = if self.above.is_empty() {
            doll = self
                .doll
                .chunks_exact(3)
                .map(|t| {
                    let corners = [t[0].position, t[1].position, t[2].position];
                    (corners, t[0].section as u8)
                })
                .collect();
            &doll
        } else {
            &self.above
        };
        let mut furthest = 1.0f32;
        let (mut low, mut high) = ([f32::MAX; 2], [f32::MIN; 2]);
        for [x, _, z] in faces.iter().flat_map(|(t, _)| *t) {
            furthest = furthest.max(x.hypot(z));
            low = [low[0].min(x), low[1].min(z)];
            high = [high[0].max(x), high[1].max(z)];
        }
        let scale = PLAN_REACH / furthest;
        let size = [(high[0] - low[0]) * scale, (high[1] - low[1]) * scale];
        let view = |legs: bool| {
            let seen: Vec<([[f32; 3]; 3], u8)> = faces
                .iter()
                .filter(|(_, section)| LEGS.contains(&usize::from(*section)) == legs)
                .map(|(t, section)| {
                    let seen = t.map(|[x, y, z]| [(high[0] - x) * scale, (high[1] - z) * scale, y]);
                    (seen, *section)
                })
                .collect();
            masks(rasterise(&seen, size, density))
        };
        let plan = Arc::new(Plan {
            texel: 1.0 / density,
            density: key,
            origin: high.map(|v| v * scale * density),
            torso: view(false),
            legs: view(true),
        });
        plans.insert(key, Arc::clone(&plan));
        plan
    }
}

/// The cells' grid: its size and each cell's section.
struct Grid {
    w: usize,
    h: usize,
    cells: Vec<u8>,
}

/// **Each cell's nearest section**: `triangles` in view units (across,
/// down, and a depth that grows toward the viewer) at `density` texels a
/// unit, [`SUPER`] cells a texel, a margin of [`MARGIN`] texels round them.
fn rasterise(triangles: &[([[f32; 3]; 3], u8)], size: [f32; 2], density: f32) -> Grid {
    let s = density * SUPER as f32;
    let margin = (MARGIN * SUPER) as f32;
    let (w, h) = (
        (size[0] * s + 2.0 * margin).ceil() as usize + 1,
        (size[1] * s + 2.0 * margin).ceil() as usize + 1,
    );
    let mut cells = vec![EMPTY; w * h];
    let mut depth = vec![f32::MIN; w * h];
    for (t, section) in triangles {
        let [a, b, c] = t.map(|p| [p[0] * s + margin, p[1] * s + margin, p[2]]);
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-6 {
            continue;
        }
        let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.0) as usize;
        let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.0) as usize;
        let x1 = (a[0].max(b[0]).max(c[0]).ceil() as usize).min(w - 1);
        let y1 = (a[1].max(b[1]).max(c[1]).ceil() as usize).min(h - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                let edge = |p: [f32; 3], q: [f32; 3]| {
                    ((q[0] - p[0]) * (py - p[1]) - (q[1] - p[1]) * (px - p[0])) / area
                };
                let (wa, wb, wc) = (edge(b, c), edge(c, a), edge(a, b));
                if wa < 0.0 || wb < 0.0 || wc < 0.0 {
                    continue;
                }
                let z = wa * a[2] + wb * b[2] + wc * c[2];
                let at = y * w + x;
                if z > depth[at] {
                    depth[at] = z;
                    cells[at] = *section;
                }
            }
        }
    }
    Grid { w, h, cells }
}

/// **The torso's outer thirds as its side torsos** ([`SIDE_TORSO`]), the
/// left on the grid's right when `left_on_right`.
fn split_torso(grid: &mut Grid, left_on_right: bool) {
    let columns = (0..grid.cells.len())
        .filter(|&i| grid.cells[i] == CENTRE_TORSO)
        .map(|i| i % grid.w);
    let (low, high) = columns.fold((usize::MAX, 0), |(l, h), x| (l.min(x), h.max(x)));
    if low > high {
        return;
    }
    let side = (high + 1 - low) as f32 * SIDE_TORSO;
    let (on_left, on_right) = if left_on_right {
        (RIGHT_TORSO, LEFT_TORSO)
    } else {
        (LEFT_TORSO, RIGHT_TORSO)
    };
    for (i, cell) in grid.cells.iter_mut().enumerate() {
        if *cell != CENTRE_TORSO {
            continue;
        }
        let x = (i % grid.w) as f32 + 0.5;
        if x < low as f32 + side {
            *cell = on_left;
        } else if x > (high + 1) as f32 - side {
            *cell = on_right;
        }
    }
}

/// **Each cell's distance to the nearest seed**, cells, by a two-pass
/// chamfer (1 along, √2 across a corner).
fn distance(w: usize, h: usize, seed: impl Fn(usize) -> bool) -> Vec<f32> {
    const DIAGONAL: f32 = std::f32::consts::SQRT_2;
    let mut d: Vec<f32> = (0..w * h)
        .map(|i| if seed(i) { 0.0 } else { f32::MAX / 4.0 })
        .collect();
    for y in 0..h {
        for x in 0..w {
            let i = y * w + x;
            let mut v = d[i];
            if x > 0 {
                v = v.min(d[i - 1] + 1.0);
            }
            if y > 0 {
                v = v.min(d[i - w] + 1.0);
                if x > 0 {
                    v = v.min(d[i - w - 1] + DIAGONAL);
                }
                if x + 1 < w {
                    v = v.min(d[i - w + 1] + DIAGONAL);
                }
            }
            d[i] = v;
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            let i = y * w + x;
            let mut v = d[i];
            if x + 1 < w {
                v = v.min(d[i + 1] + 1.0);
            }
            if y + 1 < h {
                v = v.min(d[i + w] + 1.0);
                if x + 1 < w {
                    v = v.min(d[i + w + 1] + DIAGONAL);
                }
                if x > 0 {
                    v = v.min(d[i + w - 1] + DIAGONAL);
                }
            }
            d[i] = v;
        }
    }
    d
}

/// Whether cell `i` has a 4-neighbour for which `differs` holds.
fn bordered(grid: &Grid, i: usize, differs: impl Fn(u8, u8) -> bool) -> bool {
    let (x, y) = (i % grid.w, i / grid.w);
    let here = grid.cells[i];
    let mut around = [None; 4];
    if x > 0 {
        around[0] = Some(i - 1);
    }
    if x + 1 < grid.w {
        around[1] = Some(i + 1);
    }
    if y > 0 {
        around[2] = Some(i - grid.w);
    }
    if y + 1 < grid.h {
        around[3] = Some(i + grid.w);
    }
    around
        .into_iter()
        .flatten()
        .any(|j| differs(here, grid.cells[j]))
}

/// **The gap between sections**: every cell nearer than [`GAP_HALF`] to
/// another section's cell is emptied, then every piece of a section smaller
/// than [`LEAST_PIECE`] is.
fn cut(grid: &mut Grid) {
    let s = SUPER as f32;
    let seeds: Vec<bool> = (0..grid.cells.len())
        .map(|i| grid.cells[i] != EMPTY && bordered(grid, i, |a, b| b != EMPTY && b != a))
        .collect();
    let d = distance(grid.w, grid.h, |i| seeds[i]);
    for (cell, d) in grid.cells.iter_mut().zip(&d) {
        if *d + 0.5 < GAP_HALF * s {
            *cell = EMPTY;
        }
    }
    // The pieces, by flood fill, four-connected.
    let least = (LEAST_PIECE * s * s) as usize;
    let mut seen = vec![false; grid.cells.len()];
    let mut stack = Vec::new();
    let mut piece = Vec::new();
    for start in 0..grid.cells.len() {
        let section = grid.cells[start];
        if section == EMPTY || seen[start] {
            continue;
        }
        piece.clear();
        stack.push(start);
        seen[start] = true;
        while let Some(i) = stack.pop() {
            piece.push(i);
            let (x, y) = (i % grid.w, i / grid.w);
            let mut next = |j: usize| {
                if !seen[j] && grid.cells[j] == section {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                next(i - 1);
            }
            if x + 1 < grid.w {
                next(i + 1);
            }
            if y > 0 {
                next(i - grid.w);
            }
            if y + 1 < grid.h {
                next(i + grid.w);
            }
        }
        if piece.len() < least {
            for &i in &piece {
                grid.cells[i] = EMPTY;
            }
        }
    }
}

/// **The view's masks** from its cells: each section's fill and line, and
/// the rim, averaged down to texels.
fn masks(mut grid: Grid) -> View {
    cut(&mut grid);
    let s = SUPER as f32;
    // How far each cell is from an edge, inside a section or out of one.
    let edges: Vec<bool> = (0..grid.cells.len())
        .map(|i| bordered(&grid, i, |a, b| a != b))
        .collect();
    let d = distance(grid.w, grid.h, |i| edges[i]);
    let (tw, th) = (grid.w.div_ceil(SUPER), grid.h.div_ceil(SUPER));
    // Coverage of one kind of cell, over the texels, cropped to its extent.
    let mask = |counts: &dyn Fn(usize) -> bool| -> Option<Mask> {
        let mut texels = vec![0u8; tw * th];
        let mut extent = [usize::MAX, usize::MAX, 0, 0];
        for ty in 0..th {
            for tx in 0..tw {
                let mut n = 0;
                for cy in ty * SUPER..((ty + 1) * SUPER).min(grid.h) {
                    for cx in tx * SUPER..((tx + 1) * SUPER).min(grid.w) {
                        n += usize::from(counts(cy * grid.w + cx));
                    }
                }
                if n > 0 {
                    texels[ty * tw + tx] = (n * 255 / (SUPER * SUPER)) as u8;
                    extent = [
                        extent[0].min(tx),
                        extent[1].min(ty),
                        extent[2].max(tx + 1),
                        extent[3].max(ty + 1),
                    ];
                }
            }
        }
        if extent[0] == usize::MAX {
            return None;
        }
        let (w, h) = (extent[2] - extent[0], extent[3] - extent[1]);
        let mut cropped = Vec::with_capacity(w * h);
        for y in extent[1]..extent[3] {
            cropped.extend_from_slice(&texels[y * tw + extent[0]..y * tw + extent[2]]);
        }
        Some(Mask {
            at: [
                extent[0] as i32 - MARGIN as i32,
                extent[1] as i32 - MARGIN as i32,
            ],
            size: [w as u32, h as u32],
            texels: cropped,
        })
    };
    let cells = &grid.cells;
    let fill = std::array::from_fn(|k| mask(&|i| usize::from(cells[i]) == k));
    let line =
        std::array::from_fn(|k| mask(&|i| usize::from(cells[i]) == k && d[i] + 0.5 <= LINE * s));
    // The rim: the line and a texel inside it, and a texel outside every
    // section.
    let rim = mask(&|i| {
        if cells[i] == EMPTY {
            d[i] + 0.5 <= RIM * s
        } else {
            d[i] + 0.5 <= (LINE + RIM) * s
        }
    });
    View { fill, line, rim }
}

#[cfg(test)]
pub(crate) mod tests {
    /// **The names follow the body on a mirrored chassis**: each side's
    /// pair swaps (torsos, arms, legs), the head and the centre torso stay,
    /// and an unmirrored chassis keeps every name.
    #[test]
    fn a_mirrored_chassis_names_each_side_where_it_stands() {
        use super::named_by_side;
        assert_eq!(
            (0..8).map(|i| named_by_side(i, true)).collect::<Vec<_>>(),
            [0, 3, 2, 1, 5, 4, 7, 6]
        );
        assert!((0..8).all(|i| named_by_side(i, false) == i));
        assert!((0..8).all(|i| named_by_side(named_by_side(i, true), true) == i));
    }

    use super::*;

    /// A box as twelve triangles, `low` to `high`, all of one section.
    fn cuboid(low: [f32; 3], high: [f32; 3], section: u8) -> Vec<([[f32; 3]; 3], u8)> {
        let corner = |k: usize| {
            [
                if k & 1 == 0 { low[0] } else { high[0] },
                if k & 2 == 0 { low[1] } else { high[1] },
                if k & 4 == 0 { low[2] } else { high[2] },
            ]
        };
        let quads = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        quads
            .iter()
            .flat_map(|q| {
                [
                    ([corner(q[0]), corner(q[1]), corner(q[2])], section),
                    ([corner(q[0]), corner(q[2]), corner(q[3])], section),
                ]
            })
            .collect()
    }

    /// The coverage of `mask` at a texel of its view, 0 outside it.
    fn at(mask: &Option<Mask>, x: i32, y: i32) -> u8 {
        let Some(m) = mask else {
            return 0;
        };
        let (lx, ly) = (x - m.at[0], y - m.at[1]);
        if lx < 0 || ly < 0 || lx >= m.size[0] as i32 || ly >= m.size[1] as i32 {
            return 0;
        }
        m.texels[(ly as u32 * m.size[0] + lx as u32) as usize]
    }

    /// **A torso with an arm on its left (+X), in front of it**: from the
    /// front the arm is on the viewer's right and hides the torso behind it,
    /// from behind on the viewer's left; a gap parts them, and each has its
    /// line inside its edge and a rim round it.
    #[test]
    fn the_views_place_and_part_the_sections() {
        let mut triangles = cuboid([-1.0, 0.0, -1.0], [1.0, 4.0, 1.0], 2);
        triangles.extend(cuboid([1.0, 1.0, 0.0], [2.0, 3.0, 2.0], 4));
        let s = build(&triangles, 7).expect("a silhouette");
        let built = s.at(1.0);
        let [front, rear] = &built.views;
        // Four units tall at 150: 37.5 view units a model unit, three
        // across; a texel a unit.
        let m = 0;
        assert!((s.size[1] - HEIGHT).abs() < 1e-3);
        assert!((s.size[0] - 112.5).abs() < 1e-3);
        let (arm, torso) = (4usize, 2usize);
        let middle = 75 + m;
        // Front: the arm at 2 to 3 units across from the viewer's left.
        assert_eq!(at(&front.fill[arm], 94 + m, middle), 255);
        assert_eq!(at(&front.fill[torso], 94 + m, middle), 0);
        assert_eq!(at(&front.fill[torso], 37 + m, middle), 255);
        // Rear: the arm at 0 to 1 unit.
        assert_eq!(at(&rear.fill[arm], 18 + m, middle), 255);
        assert_eq!(at(&rear.fill[torso], 56 + m, middle), 255);
        // The gap where they meet, 75 texels across from the front.
        assert_eq!(at(&front.fill[torso], 75 + m, middle), 0);
        assert_eq!(at(&front.fill[arm], 75 + m, middle), 0);
        // The line inside an edge, not in the middle; the rim in the gap
        // and outside the Mech.
        assert_eq!(at(&front.line[torso], m, middle), 255);
        assert_eq!(at(&front.line[torso], 37 + m, middle), 0);
        assert_eq!(at(&front.rim, 75 + m, middle), 255);
        assert!(at(&front.rim, m - 1, middle) > 200);
        assert_eq!(at(&front.rim, 37 + m, middle), 0);
        // No section the model has not.
        assert!(front.fill[0].is_none() && front.line[7].is_none());
    }

    /// **A sliver the gap leaves is dropped**: a thin plate one section
    /// standing in front of another is cut away to nothing.
    #[test]
    fn slivers_are_dropped() {
        let mut triangles = cuboid([-1.0, 0.0, -1.0], [1.0, 4.0, 1.0], 2);
        triangles.extend(cuboid([-1.0, 2.0, 1.0], [1.0, 2.02, 1.1], 0));
        let s = build(&triangles, 1).expect("a silhouette");
        assert!(s.at(1.0).views[FRONT].fill[0].is_none());
    }

    /// **Each tag is drawn where it stands, and the torso split in thirds
    /// into side torsos beside their arms' tags**: a hit shows where it
    /// landed (the owner's flight of 2026-10-01). The left arm's tag toward
    /// +X puts the left torso on the right from the front and on the left
    /// from behind; tagged the other way round (mirrored, as most chassis
    /// are), both follow the tag; a chassis with no arms keeps its torso
    /// whole.
    #[test]
    fn the_torso_splits_by_its_arms() {
        let torso = cuboid([-1.0, 0.0, -1.0], [1.0, 4.0, 1.0], 2);
        for (plus_x, minus_x) in [(4u8, 5u8), (5, 4)] {
            let mut triangles = torso.clone();
            triangles.extend(cuboid([1.2, 1.0, -0.5], [2.0, 3.0, 0.5], plus_x));
            triangles.extend(cuboid([-2.0, 1.0, -0.5], [-1.2, 3.0, 0.5], minus_x));
            let s = build(&triangles, 3).expect("a silhouette");
            assert_eq!(s.mirrored, plus_x == 5);
            let built = s.at(1.0);
            let [front, rear] = &built.views;
            // Four units across, 37.5 texels a unit: the torso 37.5 to
            // 112.5, its thirds 25 wide; +X on the viewer's right from the
            // front.
            let middle = 75;
            let (left, right) = (usize::from(1u8), usize::from(3u8));
            let (by_plus, by_minus) = if plus_x == 4 {
                (left, right)
            } else {
                (right, left)
            };
            assert_eq!(at(&front.fill[by_plus], 105, middle), 255);
            assert_eq!(at(&front.fill[by_minus], 45, middle), 255);
            assert_eq!(at(&front.fill[2], 75, middle), 255);
            assert_eq!(at(&rear.fill[by_plus], 45, middle), 255);
            assert_eq!(at(&rear.fill[by_minus], 105, middle), 255);
            // Each arm's tag where it stands.
            assert_eq!(at(&front.fill[usize::from(plus_x)], 135, middle), 255);
            assert_eq!(at(&front.fill[usize::from(minus_x)], 15, middle), 255);
        }
        let bare = build(&torso, 4).expect("one");
        let built = bare.at(1.0);
        assert!(built.views[FRONT].fill[1].is_none() && built.views[FRONT].fill[3].is_none());
    }

    /// **The masks are built at the density asked for**, their texels that
    /// many a unit, and kept.
    #[test]
    fn the_masks_follow_the_density() {
        let s = build(&cuboid([-1.0, 0.0, -1.0], [1.0, 4.0, 1.0], 2), 5).expect("one");
        let half = s.at(0.5);
        let torso = half.views[FRONT].fill[2].as_ref().expect("the torso");
        assert!((half.texel - 2.0).abs() < 1e-6);
        assert!((i64::from(torso.size[1]) - 75).abs() <= 1);
        assert!(Arc::ptr_eq(&half, &s.at(0.5)));
    }

    /// **A posed doll keeps its colours where they belong** (the owner,
    /// 2026-10-02: the damage colours spanned sections as the torso
    /// turned): the torso turned a quarter, its corners move, and every
    /// corner keeps the `x` its centre torso is divided by and the back
    /// its rear armour colours, both from the rest pose.
    #[test]
    fn a_turned_torso_keeps_its_colours() {
        use mercs_formats::bwd_scene::Matrix4;
        let mut triangles = cuboid([-1.0, 0.0, -1.0], [1.0, 4.0, 1.0], 2);
        triangles.extend(cuboid([1.2, 1.0, -0.5], [2.0, 3.0, 0.5], 4));
        triangles.extend(cuboid([-2.0, 1.0, -0.5], [-1.2, 3.0, 0.5], 5));
        let torso = triangles.len();
        triangles.extend(cuboid([-0.8, -4.0, -0.5], [0.8, 0.0, 0.5], 6));
        let mut s = build(&triangles, 6).expect("a silhouette");
        assert!(s.thirds.is_some(), "a torso divided into its sides");
        s.parts = (0..triangles.len())
            .map(|t| usize::from(t >= torso))
            .collect();
        let pose = mercs_assets::pose::Pose {
            transforms: vec![Matrix4::rotation_y(90.0), Matrix4::IDENTITY],
        };
        let posed = s.posed(&pose).expect("a posed doll");
        let moved = posed
            .iter()
            .zip(&s.doll)
            .filter(|(p, r)| p.position != r.position)
            .count();
        assert!(moved > 0, "the torso turned");
        for (p, r) in posed.iter().zip(&s.doll) {
            assert_eq!((p.section, p.across, p.back), (r.section, r.across, r.back));
        }
        assert!(s.doll.iter().any(|v| v.back), "the torso has a back");
    }

    /// A torso, a gun on its left (+X) reaching ahead (+Z), and two legs.
    pub(crate) fn walker() -> Silhouette {
        let mut triangles = cuboid([-1.0, 2.0, -1.0], [1.0, 4.0, 1.0], 2);
        triangles.extend(cuboid([1.4, 2.0, -1.0], [2.0, 3.0, 4.0], 4));
        triangles.extend(cuboid([0.2, 0.0, -0.5], [1.0, 2.0, 0.5], 6));
        triangles.extend(cuboid([-1.0, 0.0, -0.5], [-0.2, 2.0, 0.5], 7));
        build(&triangles, 9).expect("a silhouette")
    }

    /// **The view from above faces up the page, its left on the left**, the
    /// legs on their own so the torso can turn on them, its furthest point
    /// [`PLAN_REACH`] from the upright it turns about.
    #[test]
    fn the_view_from_above_faces_up_the_page() {
        let s = walker();
        let plan = s.plan_at(1.0);
        // The gun's front corner, 2 across and 4 ahead, is the furthest.
        let unit = PLAN_REACH / 2.0f32.hypot(4.0);
        let at_model = |mask: &Option<Mask>, x: f32, z: f32| {
            at(
                mask,
                (plan.origin[0] - x * unit) as i32,
                (plan.origin[1] - z * unit) as i32,
            )
        };
        assert_eq!(at_model(&plan.torso.fill[4], 1.7, 3.0), 255);
        assert_eq!(at_model(&plan.torso.fill[4], -1.7, 3.0), 0);
        assert_eq!(at_model(&plan.torso.fill[2], 0.0, 0.0), 255);
        assert!(LEGS.iter().all(|&leg| plan.torso.fill[leg].is_none()));
        assert_eq!(at_model(&plan.legs.fill[6], 0.6, 0.0), 255);
        assert_eq!(at_model(&plan.legs.fill[7], -0.6, 0.0), 255);
        assert!(plan.legs.fill[2].is_none() && plan.legs.fill[4].is_none());
        assert!(Arc::ptr_eq(&plan, &s.plan_at(1.0)));
        // Drawn remade, it is cut from the remade Mech's faces: a longer gun.
        let mut remade = walker();
        remade.seen_from_above_as(cuboid([1.4, 2.0, -1.0], [2.0, 3.0, 8.0], 4));
        let plan = remade.plan_at(1.0);
        assert!(plan.torso.fill[4].is_some() && plan.torso.fill[2].is_none());
        assert!((plan.origin[1] - PLAN_REACH * 8.0 / 2.0f32.hypot(8.0)).abs() < 1e-3);
    }

    #[test]
    fn keys_differ_by_chassis() {
        assert_ne!(key_of("catapult"), key_of("commando"));
        assert_eq!(key_of("catapult"), key_of("catapult"));
    }
}
