//! **The Enhanced plumes of smoke and fire** (item 9; the owner, wave 5's
//! Q2: "particle plume* is actually the correct way to go ... for
//! enhanced"). Classic draws the recovered smoke and fire cards (ADR 0054);
//! Enhanced leaves them out ([`MissionWorld::omitted_images`]) and stands a
//! plume where each card stood: its base the card's lower edge, its size
//! the card's, smoke for the `A9SMO*` identifiers and fire for the
//! `A9FIR*`. A card a path task carries (lut2's and lut5's smoke beside the
//! crashed aircraft) is carried with it. Each fire also lights the ground
//! round it, flickering, through the frame's point lights.
//!
//! Presentation only: nothing here reaches the simulation. The device
//! draws them ([`mercs_render::device::Device::draw_plumes`],
//! `hardware/plumes.wgsl`); the software rasteriser draws none.
//! `MERCS_PLUMES=off` leaves them out, the control.

use mercs_app::restored_images::EFFECT_CARD_IDS;
use mercs_app::world::MissionWorld;
use mercs_render::device::{Plume, PlumeKind};
use mercs_render::math::Vec3;
use mercs_render::raster::PointLight;

/// The lever: `off` leaves the plumes out.
pub const LEVER: &str = "MERCS_PLUMES";

/// The first smoke identifier of the card block (`A9SMO2*`); those before
/// it are fire (`A9FIR4*`, `A9FIR2*`, `A9FIR8*`). See
/// `docs/world-assets/effect-cards.md`, the table.
const FIRST_SMOKE: u16 = 0x1A5;

/// **A fire's light** (item 9): its reach, archive units, as an effect's
/// (`mercs_sim::effects::EFFECT_LIGHT_RADIUS`); its colour, warm; and how
/// far up the fire's card it stands.
const FIRE_LIGHT_RADIUS: f32 = 20_000.0;
const FIRE_LIGHT_COLOUR: [f32; 3] = [0.8, 0.45, 0.16];
const FIRE_LIGHT_UP: f32 = 0.35;

/// One card's plume, as the world placed the card.
#[derive(Debug, Clone, PartialEq)]
pub struct Emitter {
    pub resource: String,
    pub key: i16,
    /// The card's lower edge's middle, world axes, as baked.
    pub edge: [f32; 3],
    /// Where the plume rises from: a smoke card's stack top
    /// ([`stack_top`]), a fire card's lower edge.
    pub base: [f32; 3],
    pub width: f32,
    pub height: f32,
    pub kind: PlumeKind,
    pub seed: u32,
    /// The path task that carries it, by its place in
    /// [`MissionWorld::path_tasks`].
    pub carried_by: Option<usize>,
}

/// A mission's plumes.
#[derive(Debug, Clone, Default)]
pub struct Plumes {
    pub emitters: Vec<Emitter>,
    /// Which way the smoke drifts: the props' wind.
    pub wind: [f32; 2],
}

/// Whether the lever leaves the plumes in.
#[must_use]
pub fn on() -> bool {
    !std::env::var(LEVER).is_ok_and(|v| v.eq_ignore_ascii_case("off"))
}

/// What a card's identifier gives off, or `None` for one that is no card.
#[must_use]
pub fn kind_of(channel: u16) -> Option<PlumeKind> {
    if !EFFECT_CARD_IDS.contains(&channel) {
        return None;
    }
    Some(if channel >= FIRST_SMOKE {
        PlumeKind::Smoke
    } else {
        PlumeKind::Fire
    })
}

/// **Where a card stood and how big it was**: its lower edge's middle, its
/// width across and its height, from its corners.
#[must_use]
pub fn stance(corners: &[[f32; 3]]) -> Option<([f32; 3], f32, f32)> {
    if corners.len() < 3 {
        return None;
    }
    let n = corners.len() as f32;
    let low = corners.iter().map(|c| c[1]).fold(f32::INFINITY, f32::min);
    let high = corners
        .iter()
        .map(|c| c[1])
        .fold(f32::NEG_INFINITY, f32::max);
    let x = corners.iter().map(|c| c[0]).sum::<f32>() / n;
    let z = corners.iter().map(|c| c[2]).sum::<f32>() / n;
    let mut width = 0.0f32;
    for a in corners {
        for b in corners {
            width = width.max((a[0] - b[0]).hypot(a[2] - b[2]));
        }
    }
    (high > low && width > 0.0).then_some(([x, low, z], width, high - low))
}

/// **The light the smoke is shaded by**, linear: the way the sun's light
/// travels and its colour, the fill's (a zero direction for none), the
/// ambient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SmokeLight {
    pub sun: Vec3,
    pub sun_colour: [f32; 3],
    pub fill: Vec3,
    pub fill_colour: [f32; 3],
    pub ambient: [f32; 3],
}

/// **The scene's light on the smoke**: its two authored lights, the key and
/// the fill, each where it is a direction (a point light reaches no plume
/// here), and its ambient; or the stand-in law's direction, with its
/// ambient and the rest as the sun.
#[must_use]
pub fn light_of(scene: Option<mercs_render::scene_light::SceneLight>) -> SmokeLight {
    let none = Vec3::new(0.0, 0.0, 0.0);
    match scene {
        Some(scene) => {
            let [key, fill] = scene.lights.map(|l| {
                if l.point {
                    (none, [0.0; 3])
                } else {
                    (l.vector, l.colour)
                }
            });
            SmokeLight {
                sun: key.0,
                sun_colour: key.1,
                fill: fill.0,
                fill_colour: fill.1,
                ambient: scene.ambient,
            }
        }
        None => {
            let law = mercs_render::raster::Lighting::default();
            SmokeLight {
                sun: law.direction,
                sun_colour: [1.0 - law.ambient; 3],
                fill: none,
                fill_colour: [0.0; 3],
                ambient: [law.ambient; 3],
            }
        }
    }
}

/// **The top of the stack a smoke card stands over** (the owner,
/// 2026-10-25: "a bit more central at the top of the geometry of each
/// tower"): the card's lower edge is off the cooling tower's middle (the
/// card is wider than the stack and hung to one side), so the plume rises
/// from the middle of the top of the object under it.
///
/// The top is the highest corner within half the card's width of its edge
/// (and within half its height above or below), and the object's top is
/// every face with two corners or more at that height (to a tenth of the
/// card's width below it: sig2's second tower leans, and half its rim
/// stands 0.8 m and more under the other half) joined to the face
/// holding the nearest such corner through corners they share: sig2's two
/// towers stand level and share none, so neither takes the other's rim. Its
/// middle is the mean of those faces' corners at that height, each counted
/// once. (A placement's run of faces will not do: the world keeps only the
/// first copy of a model placed twice.) `faces` are the corners of the
/// world's faces drawn at the start, a face hidden then left empty: sig2's
/// towers' destroyed forms, hidden until a tower dies, stand 10 cm above
/// their rims and up to 10 m off their middles. `None` with nothing there:
/// the card's edge stands.
#[must_use]
pub fn stack_top(
    faces: &[Vec<[f32; 3]>],
    edge: [f32; 3],
    width: f32,
    height: f32,
) -> Option<[f32; 3]> {
    use std::collections::HashMap;
    let reach = width * 0.5;
    let (low, high) = (edge[1] - height * 0.5, edge[1] + height * 0.5);
    let level = (width * 0.1).max(20.0);
    let across = |p: &[f32; 3]| (p[0] - edge[0]).hypot(p[2] - edge[2]);
    let peak = faces
        .iter()
        .flatten()
        .filter(|p| p[1] >= low && p[1] <= high && across(p) <= reach)
        .map(|p| p[1])
        .fold(f32::NEG_INFINITY, f32::max);
    if !peak.is_finite() {
        return None;
    }
    let on_top = |p: &&[f32; 3]| p[1] >= peak - level && p[1] <= high;
    let key = |p: &[f32; 3]| p.map(f32::to_bits);
    // The faces with an edge along the top, and which share each corner.
    let tops: Vec<usize> = (0..faces.len())
        .filter(|&f| faces[f].iter().filter(on_top).count() >= 2)
        .collect();
    let mut sharing: HashMap<[u32; 3], Vec<usize>> = HashMap::new();
    for &f in &tops {
        for p in faces[f].iter().filter(on_top) {
            sharing.entry(key(p)).or_default().push(f);
        }
    }
    let (_, first) = tops
        .iter()
        .flat_map(|&f| faces[f].iter().filter(on_top).map(move |p| (across(p), f)))
        .filter(|(d, _)| *d <= reach)
        .min_by(|a, b| a.0.total_cmp(&b.0))?;
    let mut seen = std::collections::HashSet::from([first]);
    let mut queue = vec![first];
    let mut corners = std::collections::BTreeMap::new();
    while let Some(f) = queue.pop() {
        for p in faces[f].iter().filter(on_top) {
            corners.insert(key(p), *p);
            for &next in &sharing[&key(p)] {
                if seen.insert(next) {
                    queue.push(next);
                }
            }
        }
    }
    let n = corners.len() as f32;
    Some([
        corners.values().map(|p| p[0]).sum::<f32>() / n,
        peak,
        corners.values().map(|p| p[2]).sum::<f32>() / n,
    ])
}

/// A plume's seed, from its card's place: the same every run.
fn seed_of(resource: &str, key: i16) -> u32 {
    resource
        .bytes()
        .chain(key.to_le_bytes())
        .fold(0x811c_9dc5u32, |h, b| {
            (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
        })
}

impl Plumes {
    /// **The plumes of a mission's omitted cards**, drifting in `wind`;
    /// `hidden`, by face, what the world does not draw at the start (the
    /// destroyed forms), which no smoke stands on.
    #[must_use]
    pub fn of(world: &MissionWorld, wind: [f32; 2], hidden: &[bool]) -> Self {
        // The world's corners, gathered only where a smoke card is to stand
        // on its stack.
        let smoke = world
            .omitted_images
            .iter()
            .any(|card| kind_of(card.channel) == Some(PlumeKind::Smoke));
        let faces: Vec<Vec<[f32; 3]>> = if smoke {
            world
                .faces
                .iter()
                .enumerate()
                .map(|(index, face)| {
                    if hidden.get(index).copied().unwrap_or(false) {
                        return Vec::new();
                    }
                    face.positions[..face.corners]
                        .iter()
                        .map(|p| [p.x, p.y, p.z])
                        .collect()
                })
                .collect()
        } else {
            Vec::new()
        };
        let emitters = world
            .omitted_images
            .iter()
            .filter_map(|card| {
                let kind = kind_of(card.channel)?;
                let (edge, width, height) = stance(&card.corners)?;
                let carried_by = world.path_tasks.iter().position(|task| {
                    task.resource == card.resource && task.subtree.contains(&card.key)
                });
                // A carried card leaves its baked place at once (lut2's is
                // baked 500 m from its path), so stands on nothing there.
                let base = match (kind, carried_by) {
                    (PlumeKind::Smoke, None) => {
                        stack_top(&faces, edge, width, height).unwrap_or(edge)
                    }
                    _ => edge,
                };
                Some(Emitter {
                    resource: card.resource.clone(),
                    key: card.key,
                    edge,
                    base,
                    width,
                    height,
                    kind,
                    seed: seed_of(&card.resource, card.key),
                    carried_by,
                })
            })
            .collect();
        Self { emitters, wind }
    }

    /// The load log's line.
    #[must_use]
    pub fn describe(&self) -> String {
        let each: Vec<String> = self
            .emitters
            .iter()
            .map(|e| {
                let moved = if e.base == e.edge {
                    String::new()
                } else {
                    format!(
                        " (on its stack; the card's edge ({:.0}, {:.0}, {:.0}))",
                        e.edge[0], e.edge[1], e.edge[2]
                    )
                };
                format!(
                    "{}#{} {:?} at ({:.0}, {:.0}, {:.0}){moved} {:.0} x {:.0}{}",
                    e.resource,
                    e.key,
                    e.kind,
                    e.base[0],
                    e.base[1],
                    e.base[2],
                    e.width,
                    e.height,
                    e.carried_by
                        .map_or(String::new(), |t| format!(", carried by path task {t}"))
                )
            })
            .collect();
        format!(
            "plumes: {} ({}; drifting along ({:.2}, {:.2}); {LEVER}=off leaves them out)",
            self.emitters.len(),
            if each.is_empty() {
                "no card left out here".to_owned()
            } else {
                each.join("; ")
            },
            self.wind[0],
            self.wind[1],
        )
    }

    /// **Where each plume stands now**, world axes, in `f64`: carried by
    /// its path task's transform, or `None` while that task holds it unposed.
    pub fn placed<'a>(
        &'a self,
        carries: &'a mercs_sim::mission_runtime::MissionRuntime,
    ) -> impl Iterator<Item = (&'a Emitter, [f64; 3])> + 'a {
        self.emitters.iter().filter_map(move |e| {
            let base = e.base.map(f64::from);
            match e.carried_by {
                None => Some((e, base)),
                Some(task) => {
                    let task = carries.path_tasks.get(task)?;
                    (!task.unposed)
                        .then(|| (e, crate::incline::path(task, &carries.support).apply(base)))
                }
            }
        })
    }

    /// **One view's plumes about its eye.**
    #[must_use]
    pub fn about(
        &self,
        carries: &mercs_sim::mission_runtime::MissionRuntime,
        eye: [f64; 3],
    ) -> Vec<Plume> {
        #[allow(clippy::cast_possible_truncation)]
        self.placed(carries)
            .map(|(e, at)| Plume {
                base: std::array::from_fn(|i| (at[i] - eye[i]) as f32),
                width: e.width,
                height: e.height,
                kind: e.kind,
                seed: e.seed,
            })
            .collect()
    }

    /// **Each fire's light**, flickering by the clock `seconds`.
    #[must_use]
    pub fn lights(
        &self,
        carries: &mercs_sim::mission_runtime::MissionRuntime,
        seconds: f32,
        falloff: bool,
    ) -> Vec<PointLight> {
        #[allow(clippy::cast_possible_truncation)]
        self.placed(carries)
            .filter(|(e, _)| e.kind == PlumeKind::Fire)
            .map(|(e, at)| {
                fire_light(
                    Vec3::new(
                        at[0] as f32,
                        at[1] as f32 + e.height * FIRE_LIGHT_UP,
                        at[2] as f32,
                    ),
                    e.seed,
                    seconds,
                    falloff,
                    1.0,
                )
            })
            .collect()
    }
}

/// **A fire's light at `at`**, flickering by the clock `seconds` and its
/// `seed`, at `strength` of a card's fire (the dressing's burning trees,
/// item 10, share it).
#[must_use]
pub fn fire_light(at: Vec3, seed: u32, seconds: f32, falloff: bool, strength: f32) -> PointLight {
    #[allow(clippy::cast_precision_loss)]
    let phase = (seed % 1000) as f32;
    let flicker =
        0.8 + 0.12 * (seconds * 11.0 + phase).sin() + 0.08 * (seconds * 17.3 + phase * 1.7).sin();
    PointLight {
        position: at,
        radius: FIRE_LIGHT_RADIUS,
        colour: FIRE_LIGHT_COLOUR.map(|c| c * flicker * strength),
        falloff,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The card block's smoke and fire**: `A9FIR*` before `0x1A5`,
    /// `A9SMO*` from it, nothing outside the block.
    #[test]
    fn a_card_is_smoke_or_fire_by_its_identifier() {
        assert_eq!(kind_of(0x1A2), Some(PlumeKind::Fire));
        assert_eq!(kind_of(0x196), Some(PlumeKind::Fire));
        assert_eq!(kind_of(0x1AD), Some(PlumeKind::Smoke));
        assert_eq!(kind_of(0x1B8), Some(PlumeKind::Smoke));
        assert_eq!(kind_of(0x1E5), None);
        assert_eq!(kind_of(0x195), None);
    }

    /// **A standing card's base is its lower edge's middle**, its size its
    /// width across and its height.
    #[test]
    fn a_card_stands_on_its_lower_edge() {
        let corners = [
            [-100.0, 500.0, 40.0],
            [100.0, 500.0, 40.0],
            [100.0, 800.0, 40.0],
            [-100.0, 800.0, 40.0],
        ];
        let (base, width, height) = stance(&corners).unwrap();
        assert_eq!(base, [0.0, 500.0, 40.0]);
        assert_eq!(width, 200.0);
        assert_eq!(height, 300.0);
        // A flat card stands for nothing.
        assert!(stance(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]]).is_none());
        assert!(stance(&[]).is_none());
    }

    /// **A smoke card stands on the middle of its stack's top**: two
    /// octagonal towers of radius 1,000, level at 3,000 and 3,000 apart (as
    /// sig2's), each a cap and eight walls sharing their rim corners; the
    /// card's edge 600 off the first towards the second, its reach 2,000
    /// taking the second's near rim too; the ground below. The first
    /// tower's top is taken whole, the second's not at all. Nothing in
    /// reach: `None`.
    #[test]
    fn a_smoke_card_stands_on_its_stack() {
        let tower = |x: f32| -> Vec<Vec<[f32; 3]>> {
            let rim: Vec<[f32; 3]> = (0..8)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::FRAC_PI_4;
                    [x + 1_000.0 * a.cos(), 3_000.0, 1_000.0 * a.sin()]
                })
                .collect();
            let mut faces = vec![rim.clone()];
            for i in 0..8 {
                let (a, b) = (rim[i], rim[(i + 1) % 8]);
                faces.push(vec![a, b, [b[0], 0.0, b[2]], [a[0], 0.0, a[2]]]);
            }
            faces
        };
        // The first leans: its rim falls 300 across.
        let mut faces: Vec<Vec<[f32; 3]>> = tower(5_000.0)
            .into_iter()
            .map(|f| {
                f.into_iter()
                    .map(|p| [p[0], p[1] - (p[0] - 4_000.0) * 0.15 * p[1] / 3_000.0, p[2]])
                    .collect()
            })
            .collect();
        faces.extend(tower(8_000.0));
        faces.push(vec![
            [0.0, 0.0, -9_000.0],
            [9_000.0, 0.0, 9_000.0],
            [0.0, 0.0, 9_000.0],
        ]);
        let top = stack_top(&faces, [5_600.0, 3_100.0, 0.0], 4_000.0, 3_000.0).unwrap();
        assert!(
            (top[0] - 5_000.0).abs() < 0.5 && top[2].abs() < 0.5,
            "{top:?}"
        );
        assert_eq!(top[1], 3_000.0);
        // An open stack, its walls alone, the same.
        let open: Vec<Vec<[f32; 3]>> = faces.iter().filter(|f| f.len() != 8).cloned().collect();
        let top = stack_top(&open, [5_600.0, 3_100.0, 0.0], 4_000.0, 3_000.0).unwrap();
        assert!(
            (top[0] - 5_000.0).abs() < 0.5 && top[2].abs() < 0.5,
            "{top:?}"
        );
        assert!(stack_top(&faces, [20_000.0, 3_000.0, 0.0], 4_000.0, 3_000.0).is_none());
    }
}
