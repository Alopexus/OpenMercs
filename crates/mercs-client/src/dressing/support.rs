//! Presentation-only support from the exact surfaces selected for drawing.
//! Kind-5 terrain only: building roofs never become scatter surfaces.
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use mercs_app::world::MissionWorld;
use mercs_dressing::scatter::{Footprint, Layer, MaskInputs, Placement};

use crate::world_assets::Matched;

type Triangle = [[f64; 3]; 3];
const CELL: f64 = 10_000.0;
// A presentation choice, not the simulation's walkable threshold.
const NORMAL_Y_MIN: f64 = 0.8660254037844386;

#[derive(Default)]
pub(super) struct Ground {
    triangles: Vec<Triangle>,
    /// Each triangle's sheet bare of props (`world_assets::Package::bare`).
    bare: Vec<bool>,
    /// Each triangle a sheet's **road** (the primitive whose material is
    /// `world_assets::Package::road_key`, ADR 0252): a prop stands nothing
    /// on it unless [`ROAD_PROPS_LEVER`] says `kept`.
    road: Vec<bool>,
    /// [`ROAD_PROPS_LEVER`] is `kept`: the road takes props as it did.
    pub roads_kept: bool,
    cells: BTreeMap<(i32, i32), Vec<usize>>,
    broad: Vec<usize>,
    pub original: usize,
    pub remade: usize,
    /// **The placement's instrument** (P5, `MERCS_DRESSING_PROFILE`): when
    /// set, every [`Ground::at`] counts itself and the triangles it tests.
    pub counting: bool,
    queries: AtomicU64,
    tested: AtomicU64,
}

/// What [`Ground::at`] did while counting: its queries and the triangles
/// they tested.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Tally {
    pub queries: u64,
    pub tested: u64,
}

impl std::ops::Sub for Tally {
    type Output = Tally;
    fn sub(self, before: Tally) -> Tally {
        Tally {
            queries: self.queries - before.queries,
            tested: self.tested - before.tested,
        }
    }
}

/// `MERCS_DRESSING_ROAD_PROPS=kept` puts back the old placement, where a
/// sheet's road took trees, shrubs and rocks like the ground beside it (the
/// iva mesas' asphalt, the owner's checklist 6: "make sure that trees
/// aren't placed on the road"); read once, as the dressing's ground is made.
/// Unset, no prop stands on a road triangle, and no shrub, rock or tuft has
/// its footprint on one (a tree's crown may hang over it).
pub const ROAD_PROPS_LEVER: &str = "MERCS_DRESSING_ROAD_PROPS";

fn road_props_kept() -> bool {
    std::env::var(ROAD_PROPS_LEVER).is_ok_and(|v| v.trim().eq_ignore_ascii_case("kept"))
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Contact {
    pub height: f64,
    pub normal: [f64; 3],
    pub sheet: bool,
    /// The surface is a sheet the dressing stands nothing on
    /// (`world_assets::Package::bare`).
    pub bare: bool,
    /// The surface is a sheet's road ([`ROAD_PROPS_LEVER`]).
    pub road: bool,
}

impl Ground {
    pub fn from_world(
        world: &MissionWorld,
        remade: Option<&Matched>,
        masks: &mut MaskInputs,
    ) -> Self {
        let mut ground = Self {
            roads_kept: road_props_kept(),
            ..Self::default()
        };
        let moving: BTreeSet<_> = world
            .path_tasks
            .iter()
            .flat_map(|t| t.colliders.iter().map(|c| c.scenery))
            .collect();
        let replacements: BTreeSet<_> = remade
            .into_iter()
            .flat_map(|m| &m.substitutes)
            .filter(|s| s.package.sheet)
            .map(|s| &s.placement)
            .collect();
        // Remove only the blanket sheet mask. Roads, structures, routes,
        // markers and spawns retain their original clearances and falloff.
        masks.sheets.clear();
        for (index, target) in world.scenery.iter().enumerate() {
            if moving.contains(&index) || !target.contributes_support {
                continue;
            }
            // **A slender box drawn as it is** (`RULE` 113) is a structure's
            // collider, not ground: the dish's arms stand nothing, as their
            // boxes stood nothing before the rule.
            // Nor does a sealed box drawn as it is (`RULE` 120): a
            // DropShip's dome stands nothing, as its box stood nothing.
            // Nor a box with an opening drawn as it is (`RULE` 123).
            if world.slender_boxes.contains(&index)
                || world.sealed_boxes.contains(&index)
                || world.open_boxes.contains(&index)
            {
                continue;
            }
            let Some(range) = target.polygons else {
                continue;
            };
            if world
                .scenery_keys
                .get(index)
                .is_some_and(|k| replacements.contains(k))
            {
                continue;
            }
            for polygon in world
                .scenery_polygons
                .get(range.start as usize..(range.start + range.count) as usize)
                .unwrap_or(&[])
            {
                ground.push(polygon.map(|p| [f64::from(p.x), f64::from(p.y), f64::from(p.z)]));
                ground.original += 1;
            }
        }
        for replacement in remade.into_iter().flat_map(|m| &m.substitutes) {
            if !replacement.package.sheet {
                // Remade structure detail can extend past the archive box.
                let bounds = replacement.bounds();
                masks.boxes.push(Footprint {
                    min: [f64::from(bounds[0][0]), f64::from(bounds[0][2])],
                    max: [f64::from(bounds[1][0]), f64::from(bounds[1][2])],
                });
                continue;
            }
            // Full model.glb blocks, never visual LoD or its morph endpoints.
            let road_key = replacement.package.road_key.as_ref();
            for primitive in replacement
                .package
                .blocks
                .get(&replacement.block)
                .into_iter()
                .flatten()
            {
                // The road: the primitive of the package's road material.
                let road = road_key.is_some_and(|key| {
                    primitive.material == crate::world_assets::MaterialName::Keyed(key.clone())
                });
                let placed: Vec<_> = primitive
                    .positions
                    .iter()
                    .map(|p| {
                        let p =
                            crate::world_assets::place(&replacement.world, replacement.scale, *p);
                        [f64::from(p.x), f64::from(p.y), f64::from(p.z)]
                    })
                    .collect();
                for indices in &primitive.triangles {
                    ground.push_with(
                        indices.map(|i| placed[i as usize]),
                        replacement.package.bare,
                        road,
                    );
                    ground.remade += 1;
                }
            }
        }
        ground
    }

    fn push(&mut self, triangle: Triangle) {
        self.push_with(triangle, false, false);
    }

    /// [`Ground::push`] for a triangle of a sheet that may be `bare` of
    /// props, or may be its `road`.
    fn push_with(&mut self, triangle: Triangle, bare: bool, road: bool) {
        if triangle.iter().flatten().any(|v| !v.is_finite()) {
            return;
        }
        let id = self.triangles.len();
        self.triangles.push(triangle);
        self.bare.push(bare);
        self.road.push(road);
        let low = [0, 2].map(|a| {
            (triangle.iter().map(|p| p[a]).fold(f64::INFINITY, f64::min) / CELL).floor() as i32
        });
        let high = [0, 2].map(|a| {
            (triangle
                .iter()
                .map(|p| p[a])
                .fold(f64::NEG_INFINITY, f64::max)
                / CELL)
                .floor() as i32
        });
        if i64::from(high[0] - low[0] + 1) * i64::from(high[1] - low[1] + 1) > 4096 {
            self.broad.push(id);
        } else {
            for z in low[1]..=high[1] {
                for x in low[0]..=high[0] {
                    self.cells.entry((x, z)).or_default().push(id);
                }
            }
        }
    }

    /// The queries and tested triangles counted so far ([`Ground::counting`]).
    pub fn tally(&self) -> Tally {
        Tally {
            queries: self.queries.load(Ordering::Relaxed),
            tested: self.tested.load(Ordering::Relaxed),
        }
    }

    /// The triangles indexed, and the most one cell holds.
    pub fn census(&self) -> (usize, usize, usize) {
        (
            self.triangles.len(),
            self.cells.values().map(Vec::len).max().unwrap_or(0),
            self.broad.len(),
        )
    }

    pub fn at(&self, floor: &dyn Fn(f64, f64) -> f64, x: f64, z: f64) -> Contact {
        let height = floor(x, z);
        let dx = (floor(x + 1.0, z) - floor(x - 1.0, z)) * 0.5;
        let dz = (floor(x, z + 1.0) - floor(x, z - 1.0)) * 0.5;
        let length = (1.0 + dx * dx + dz * dz).sqrt();
        let mut contact = Contact {
            height,
            normal: [-dx / length, 1.0 / length, -dz / length],
            sheet: false,
            bare: false,
            road: false,
        };
        let cell = ((x / CELL).floor() as i32, (z / CELL).floor() as i32);
        let near = self.cells.get(&cell).map_or(&[][..], Vec::as_slice);
        if self.counting {
            self.queries.fetch_add(1, Ordering::Relaxed);
            self.tested
                .fetch_add((near.len() + self.broad.len()) as u64, Ordering::Relaxed);
        }
        for &id in near.iter().chain(&self.broad) {
            if let Some(mut hit) = intersect(self.triangles[id], x, z) {
                // Topmost actual terrain, including steep faces: rejecting the
                // slope later must not reveal a buried floor underneath it.
                if hit.height >= contact.height {
                    hit.bare = self.bare[id];
                    hit.road = self.road[id];
                    contact = hit;
                }
            }
        }
        contact
    }

    /// Whether any triangle is a sheet's road (the instrument asks).
    pub fn has_road(&self) -> bool {
        self.road.iter().any(|&r| r)
    }

    /// Whether `contact` is a road a prop is kept off ([`ROAD_PROPS_LEVER`]).
    pub fn refuses(&self, contact: &Contact) -> bool {
        contact.road && !self.roads_kept
    }

    pub fn support(&self, floor: &dyn Fn(f64, f64) -> f64, p: &Placement) -> Option<Contact> {
        self.support_with(floor, p, !self.roads_kept)
    }

    /// **A prop that would stand but for a road** (the road's instrument):
    /// `Some(true)` where its centre is on the road, `Some(false)` where
    /// only its footprint touches it, `None` where it stands or falls for
    /// another reason, or touches no road.
    pub fn road_only(&self, floor: &dyn Fn(f64, f64) -> f64, p: &Placement) -> Option<bool> {
        self.support_with(floor, p, false)?;
        let [x, _, z] = p.position;
        if self.at(floor, x, z).road {
            return Some(true);
        }
        let touches = p.layer != Layer::Tree
            && [-p.reach, 0.0, p.reach].into_iter().any(|dz| {
                [-p.reach, 0.0, p.reach]
                    .into_iter()
                    .any(|dx| self.at(floor, x + dx, z + dz).road)
            });
        touches.then_some(false)
    }

    /// [`Ground::support`] with the road refused (`roads`) or not.
    fn support_with(
        &self,
        floor: &dyn Fn(f64, f64) -> f64,
        p: &Placement,
        roads: bool,
    ) -> Option<Contact> {
        let [x, _, z] = p.position;
        let centre = self.at(floor, x, z);
        // A tree's reach is its crown's, which may hang over the road: only
        // its trunk, at the centre, is kept off it; a shrub, a rock or a
        // tuft is kept off by its whole footprint.
        let edge = roads && p.layer != Layer::Tree;
        if centre.normal[1] < NORMAL_Y_MIN || centre.bare || (roads && centre.road) {
            return None;
        }
        // The whole footprint must remain on the same continuous surface.
        // Check a 3x3 footprint, not merely its centre (cliff-edge scatter).
        for dz in [-p.reach, 0.0, p.reach] {
            for dx in [-p.reach, 0.0, p.reach] {
                let hit = self.at(floor, x + dx, z + dz);
                let expected = centre.height
                    - (centre.normal[0] * dx + centre.normal[2] * dz) / centre.normal[1];
                if hit.sheet != centre.sheet
                    || hit.bare
                    || (edge && hit.road)
                    || hit.normal[1] < NORMAL_Y_MIN
                    || (hit.height - expected).abs() > 30.0 + p.reach * 0.15
                {
                    return None;
                }
            }
        }
        Some(centre)
    }
}

fn intersect(t: Triangle, x: f64, z: f64) -> Option<Contact> {
    let [a, b, c] = t;
    let u: [f64; 3] = std::array::from_fn(|i| b[i] - a[i]);
    let v: [f64; 3] = std::array::from_fn(|i| c[i] - a[i]);
    let determinant = u[0] * v[2] - u[2] * v[0];
    if determinant.abs() < 1e-9 {
        return None;
    }
    let s = ((x - a[0]) * v[2] - (z - a[2]) * v[0]) / determinant;
    let r = (u[0] * (z - a[2]) - u[2] * (x - a[0])) / determinant;
    if s < -1e-8 || r < -1e-8 || s + r > 1.0 + 1e-8 {
        return None;
    }
    let mut normal = [
        u[1] * v[2] - u[2] * v[1],
        -determinant,
        u[0] * v[1] - u[1] * v[0],
    ];
    let length = normal.iter().map(|x| x * x).sum::<f64>().sqrt();
    // Archive sheets may have either winding; upward support normal is
    // derived from their plane, not a material's smoothed shading normal.
    let sign = if normal[1] < 0.0 { -1.0 } else { 1.0 };
    for n in &mut normal {
        *n *= sign / length;
    }
    Some(Contact {
        height: a[1] + s * u[1] + r * v[1],
        normal,
        sheet: true,
        bare: false,
        road: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_dressing::props::Kind;
    fn placement(x: f64, z: f64) -> Placement {
        Placement {
            position: [x, 0.0, z],
            yaw: 0.0,
            scale: 1.0,
            layer: Layer::Grass,
            kind: Kind::Grass,
            recipe: "test",
            variant: 0,
            rank: 0.0,
            reach: 40.0,
        }
    }
    #[test]
    fn raised_ground_uses_its_plane_and_rejects_cliffs_and_steep_faces() {
        let mut g = Ground::default();
        g.push([
            [0.0, 5000.0, 0.0],
            [10000.0, 6000.0, 0.0],
            [0.0, 5000.0, 10000.0],
        ]);
        let p = placement(2000.0, 2000.0);
        for floor in [0.0, 100.0] {
            let hit = g.support(&|_, _| floor, &p).unwrap();
            assert!((hit.height - 5200.0).abs() < 1e-9);
            assert!(hit.normal[0] < 0.0 && hit.normal[1] > 0.99);
        }
        assert!(g.support(&|_, _| 0.0, &placement(5.0, 2000.0)).is_none());
        g.push([
            [0.0, 10000.0, 0.0],
            [10000.0, 30000.0, 0.0],
            [0.0, 10000.0, 10000.0],
        ]);
        assert!(g.support(&|_, _| 0.0, &p).is_none());
    }
    #[test]
    fn a_bare_sheet_takes_no_prop_and_the_floor_beside_it_still_does() {
        let mut g = Ground::default();
        // A bare tableland's top 50 m up over x 0 to 100 m.
        g.push_with(
            [
                [0.0, 5000.0, 0.0],
                [10000.0, 5000.0, 0.0],
                [0.0, 5000.0, 10000.0],
            ],
            true,
            false,
        );
        assert!(g.at(&|_, _| 0.0, 2000.0, 2000.0).bare);
        assert!(g.support(&|_, _| 0.0, &placement(2000.0, 2000.0)).is_none());
        // The floor beside it: a prop stands there as before.
        let beside = g.support(&|_, _| 0.0, &placement(20000.0, 2000.0)).unwrap();
        assert!(!beside.bare && !beside.sheet && beside.height == 0.0);
        // The same top not bare takes one.
        let mut g = Ground::default();
        g.push([
            [0.0, 5000.0, 0.0],
            [10000.0, 5000.0, 0.0],
            [0.0, 5000.0, 10000.0],
        ]);
        assert!(g.support(&|_, _| 0.0, &placement(2000.0, 2000.0)).is_some());
    }
    #[test]
    fn a_road_takes_no_prop_and_the_ground_beside_it_still_does() {
        // A square sheet 100 m across at 50 m up; its right half is the road.
        let mut g = Ground::default();
        let flat = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| [a, b, c].map(|[x, z]| [x, 5000.0, z]);
        for (road, t) in [
            (false, flat([0.0, 0.0], [10000.0, 0.0], [0.0, 10000.0])),
            (
                false,
                flat([10000.0, 0.0], [10000.0, 10000.0], [0.0, 10000.0]),
            ),
            (
                true,
                flat([10000.0, 0.0], [20000.0, 0.0], [10000.0, 10000.0]),
            ),
            (
                true,
                flat([20000.0, 0.0], [20000.0, 10000.0], [10000.0, 10000.0]),
            ),
        ] {
            g.push_with(t, false, road);
        }
        let floor = |_: f64, _: f64| 0.0;
        let (on, edge, away) = (
            placement(15000.0, 5000.0),
            placement(9980.0, 5000.0),
            placement(5000.0, 5000.0),
        );
        assert!(g.at(&floor, 15000.0, 5000.0).road && !g.at(&floor, 5000.0, 5000.0).road);
        // Refused on the road and where its footprint reaches it; the same
        // props elsewhere stand as before.
        assert!(g.support(&floor, &on).is_none() && g.support(&floor, &edge).is_none());
        assert!(g.support(&floor, &away).is_some());
        assert_eq!(g.road_only(&floor, &on), Some(true));
        assert_eq!(g.road_only(&floor, &edge), Some(false));
        assert_eq!(g.road_only(&floor, &away), None);
        // A tree's reach is its crown's: its trunk is kept off the road, its
        // crown may hang over it.
        let tree = |x| Placement {
            layer: Layer::Tree,
            kind: Kind::Conifer,
            ..placement(x, 5000.0)
        };
        assert!(g.support(&floor, &tree(15000.0)).is_none());
        assert!(g.support(&floor, &tree(9980.0)).is_some());
        assert_eq!(g.road_only(&floor, &tree(9980.0)), None);
        // The lever's `kept` puts the old placement back.
        g.roads_kept = true;
        assert!(g.support(&floor, &on).is_some() && g.support(&floor, &edge).is_some());
        // A ground with no road places as it did.
        let mut plain = Ground::default();
        plain.push(flat([0.0, 0.0], [20000.0, 0.0], [0.0, 10000.0]));
        assert!(!plain.has_road() && plain.support(&floor, &away).is_some());
    }
    #[test]
    fn structure_roofs_are_not_ground_and_exclusions_survive() {
        let mut world = MissionWorld::default();
        let v = |x, y, z| mercs_sim::movement::Vector3 { x, y, z };
        world.scenery.push(mercs_sim::projectiles::Target {
            contributes_support: true,
            ..mercs_sim::projectiles::Target::boxed(
                1,
                v(2000.0, 2500.0, 2000.0),
                v(1000.0, 2500.0, 1000.0),
            )
        });
        world.scenery_keys.push(("BUILDING".into(), 1));
        // A polygon roof on non-terrain scenery must not become ground either.
        world.scenery_polygons.push([
            v(1000.0, 5000.0, 1000.0),
            v(3000.0, 5000.0, 1000.0),
            v(1000.0, 5000.0, 3000.0),
        ]);
        world.scenery.push(mercs_sim::projectiles::Target {
            contributes_support: false,
            polygons: Some(mercs_sim::projectiles::PolygonRange { start: 0, count: 1 }),
            ..mercs_sim::projectiles::Target::boxed(
                2,
                v(2000.0, 5000.0, 2000.0),
                v(1000.0, 1.0, 1000.0),
            )
        });
        world.scenery_keys.push(("ROOF".into(), 2));
        let mut masks = mercs_app::relief_masks::from_world(&world).inputs;
        assert_eq!(masks.boxes.len(), 2);
        masks.spawns.push([2000.0, 2000.0]);
        masks.roads.push([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
        let g = Ground::from_world(&world, None, &mut masks);
        assert_eq!(g.at(&|_, _| 0.0, 2000.0, 2000.0).height, 0.0);
        assert_eq!(masks.boxes.len(), 2);
        let mask =
            mercs_dressing::scatter::Mask::new(&masks, &mercs_dressing::scatter::MaskRules::V1);
        assert_eq!(mask.value(2000.0, 2000.0), 0.0);
        assert_eq!(masks.spawns.len(), 1);
        assert_eq!(masks.roads.len(), 1);
    }
}
