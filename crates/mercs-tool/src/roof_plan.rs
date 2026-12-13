//! **The roofs' plan** (`roofs.png`, `roofs-detail.png`; layer 3 of the city
//! maps' uplift): the city's roofs as [`mercs_dressing::roofs`] finds them
//! from the drawn triangles, shaded by height (lighter is higher; a roof too
//! small to dress brown; a high surface that is not flat dark), each roof
//! outlined, the slab's faces under them, and the clutter placed on them as
//! its footprint in its kind's colour with its front edge dark. A landmark
//! is ringed red. `roofs.png` is the whole slab at one roof cell a pixel;
//! `roofs-detail.png` a 200 m square round the biggest dressed roof with a
//! landmark, at 10 cm a pixel.

use mercs_dressing::roofs::{self, NO_ROOF, RoofKind, RoofMap, RoofPlacement};
use mercs_terrain::streets::{StreetFace, StreetKind};

/// A picture of the world: its lower-left corner `[x, z]`, its pixel's side
/// and its size in pixels; north (`+z`) up.
pub struct View {
    pub origin: [f64; 2],
    pub pixel: f64,
    pub width: u32,
    pub height: u32,
}

impl View {
    fn world(&self, column: u32, row: u32) -> [f64; 2] {
        [
            self.origin[0] + (f64::from(column) + 0.5) * self.pixel,
            self.origin[1] + (f64::from(self.height - 1 - row) + 0.5) * self.pixel,
        ]
    }

    /// The pixel over world `[x, z]`, if inside.
    fn pixel_of(&self, p: [f64; 2]) -> Option<(u32, u32)> {
        let c = ((p[0] - self.origin[0]) / self.pixel).floor();
        let r = f64::from(self.height) - 1.0 - ((p[1] - self.origin[1]) / self.pixel).floor();
        (c >= 0.0 && r >= 0.0 && c < f64::from(self.width) && r < f64::from(self.height))
            .then_some((c as u32, r as u32))
    }
}

pub fn colour(kind: RoofKind) -> [u8; 4] {
    match kind {
        RoofKind::AcSmall => [70, 170, 230, 255],
        RoofKind::AcLarge => [20, 100, 200, 255],
        RoofKind::Vent => [240, 240, 240, 255],
        RoofKind::Cowl => [200, 200, 120, 255],
        RoofKind::WaterTank => [40, 190, 190, 255],
        RoofKind::Hut => [150, 90, 50, 255],
        RoofKind::Skylight => [170, 230, 255, 255],
        RoofKind::Antenna => [255, 140, 0, 255],
        RoofKind::Dish => [255, 230, 60, 255],
        RoofKind::Duct => [160, 160, 170, 255],
        RoofKind::Solar => [40, 40, 120, 255],
        RoofKind::Billboard => [230, 40, 200, 255],
        RoofKind::BigDish => [255, 255, 0, 255],
        RoofKind::Mast => [230, 20, 20, 255],
        RoofKind::PlinthSmall | RoofKind::PlinthLarge | RoofKind::PlinthWide => {
            [225, 215, 160, 255]
        }
        RoofKind::RoomSmall | RoofKind::RoomMedium | RoofKind::RoomLarge => [205, 160, 125, 255],
        RoofKind::SetbackSmall | RoofKind::SetbackLarge => [160, 185, 215, 255],
    }
}

/// The view of the whole map: one roof cell a pixel.
pub fn whole(map: &RoofMap) -> View {
    View {
        origin: map.origin,
        pixel: roofs::CELL,
        width: map.columns as u32,
        height: map.rows as u32,
    }
}

/// A `side` square round the biggest roof with a landmark (or the biggest
/// roof), at `pixel`.
pub fn detail(map: &RoofMap, props: &[RoofPlacement], side: f64, pixel: f64) -> View {
    let landmarked = |i: usize| props.iter().any(|p| p.roof == i && p.kind.landmark());
    let best = (0..map.roofs.len())
        .max_by(|&a, &b| {
            (landmarked(a), map.roofs[a].cells.len())
                .cmp(&(landmarked(b), map.roofs[b].cells.len()))
        })
        .unwrap_or(0);
    let centre = map.roofs.get(best).map_or(map.origin, |r| {
        [(r.min[0] + r.max[0]) * 0.5, (r.min[1] + r.max[1]) * 0.5]
    });
    let size = (side / pixel).round() as u32;
    View {
        origin: [centre[0] - side * 0.5, centre[1] - side * 0.5],
        pixel,
        width: size,
        height: size,
    }
}

pub fn draw(
    view: &View,
    map: &RoofMap,
    props: &[RoofPlacement],
    streets: &[StreetFace],
) -> Vec<[u8; 4]> {
    const GROUND: [u8; 4] = [38, 52, 36, 255];
    const ROAD: [u8; 4] = [62, 62, 68, 255];
    const EDGE: [u8; 4] = [90, 86, 80, 255];
    const SIDEWALK: [u8; 4] = [110, 108, 102, 255];
    const SLOPED: [u8; 4] = [70, 64, 70, 255];
    const SMALL: [u8; 4] = [120, 95, 70, 255];
    const OUTLINE: [u8; 4] = [20, 18, 16, 255];
    let (width, height) = (view.width, view.height);
    let mut out = vec![GROUND; (width * height) as usize];
    let at = |c: u32, r: u32| (r * width + c) as usize;

    // The slab's faces.
    for face in streets {
        let colour = match face.kind {
            StreetKind::Road => ROAD,
            StreetKind::Edge => EDGE,
            StreetKind::Sidewalk => SIDEWALK,
        };
        for k in 1..face.corners.len() - 1 {
            let t = [face.corners[0], face.corners[k], face.corners[k + 1]];
            let low = [
                t.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min),
                t.iter().map(|p| p[1]).fold(f64::INFINITY, f64::min),
            ];
            let high = [
                t.iter().map(|p| p[0]).fold(f64::NEG_INFINITY, f64::max),
                t.iter().map(|p| p[1]).fold(f64::NEG_INFINITY, f64::max),
            ];
            let side = |a: [f64; 2], b: [f64; 2], p: [f64; 2]| {
                (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])
            };
            let (Some((c0, r1)), Some((c1, r0))) = (
                view.pixel_of(clamp(view, low)),
                view.pixel_of(clamp(view, high)),
            ) else {
                continue;
            };
            for r in r0..=r1 {
                for c in c0..=c1 {
                    let p = view.world(c, r);
                    let s = [
                        side(t[0], t[1], p),
                        side(t[1], t[2], p),
                        side(t[2], t[0], p),
                    ];
                    if s.iter().all(|&v| v >= 0.0) || s.iter().all(|&v| v <= 0.0) {
                        out[at(c, r)] = colour;
                    }
                }
            }
        }
    }

    // The roofs, shaded by height between the lowest and highest.
    let (lowest, highest) = map
        .roofs
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), r| {
            (l.min(r.height), h.max(r.height))
        });
    let cell_of = |p: [f64; 2]| {
        let c = ((p[0] - map.origin[0]) / roofs::CELL).floor();
        let r = ((p[1] - map.origin[1]) / roofs::CELL).floor();
        (c >= 0.0 && r >= 0.0 && (c as usize) < map.columns && (r as usize) < map.rows)
            .then(|| r as usize * map.columns + c as usize)
    };
    for r in 0..height {
        for c in 0..width {
            let p = view.world(c, r);
            let Some(i) = cell_of(p) else { continue };
            let id = map.roof[i];
            if id == NO_ROOF {
                if map.top[i] >= roofs::LEAST_HEIGHT {
                    out[at(c, r)] = SLOPED;
                }
                continue;
            }
            let roof = &map.roofs[id as usize];
            // Outlined where a neighbour a pixel away is another roof.
            let edge = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]]
                .iter()
                .any(|d: &[f64; 2]| {
                    let step = view.pixel.max(roofs::CELL * 0.5);
                    cell_of([p[0] + d[0] * step, p[1] + d[1] * step])
                        .is_none_or(|j| map.roof[j] != id)
                });
            out[at(c, r)] = if edge {
                OUTLINE
            } else if roof.area() < roofs::LEAST_AREA {
                SMALL
            } else {
                let f = if highest > lowest {
                    (roof.height - lowest) / (highest - lowest)
                } else {
                    0.5
                };
                let v = (150.0 + 95.0 * f) as u8;
                [v, v, v.saturating_sub(8), 255]
            };
        }
    }

    // A landmark's ring 12 m out, under the clutter.
    for p in props.iter().filter(|p| p.kind.landmark()) {
        let (radius, width) = (1_200.0, (2.0 * view.pixel).max(60.0));
        let reach = radius + width;
        fill(
            view,
            &mut out,
            [p.at[0] - reach, p.at[1] - reach],
            [p.at[0] + reach, p.at[1] + reach],
            |q| {
                let d = (q[0] - p.at[0]).hypot(q[1] - p.at[1]);
                (d >= radius && d <= reach).then_some([230, 20, 20, 255])
            },
        );
    }
    // The clutter: its footprint, its front edge dark.
    for p in props {
        let h = p.half();
        let colour = colour(p.kind);
        let front = [colour[0] / 3, colour[1] / 3, colour[2] / 3, 255];
        let low = [p.at[0] - h[0], p.at[1] - h[1]];
        let high = [p.at[0] + h[0], p.at[1] + h[1]];
        let edge = view.pixel.max(15.0);
        let reach = h[0] * p.facing[0].abs() + h[1] * p.facing[1].abs();
        fill(view, &mut out, low, high, |q| {
            let ahead = (q[0] - p.at[0]) * p.facing[0] + (q[1] - p.at[1]) * p.facing[1];
            Some(if ahead >= reach - edge { front } else { colour })
        });
    }
    out
}

/// Fill the pixels whose centres fall in `[low, high]` with `colour(p)` where
/// it names one; at least the centre's pixel.
fn fill(
    view: &View,
    out: &mut [[u8; 4]],
    low: [f64; 2],
    high: [f64; 2],
    colour: impl Fn([f64; 2]) -> Option<[u8; 4]>,
) {
    let centre = [(low[0] + high[0]) * 0.5, (low[1] + high[1]) * 0.5];
    let (Some((c0, r1)), Some((c1, r0))) = (
        view.pixel_of(clamp(view, low)),
        view.pixel_of(clamp(view, high)),
    ) else {
        return;
    };
    let mut any = false;
    for r in r0..=r1 {
        for c in c0..=c1 {
            let p = view.world(c, r);
            if p[0] >= low[0] && p[0] <= high[0] && p[1] >= low[1] && p[1] <= high[1] {
                any = true;
                if let Some(colour) = colour(p) {
                    out[(r * view.width + c) as usize] = colour;
                }
            }
        }
    }
    if !any {
        if let (Some((c, r)), Some(colour)) = (view.pixel_of(centre), colour(centre)) {
            out[(r * view.width + c) as usize] = colour;
        }
    }
}

fn clamp(view: &View, p: [f64; 2]) -> [f64; 2] {
    let high = [
        view.origin[0] + f64::from(view.width) * view.pixel - 1e-6,
        view.origin[1] + f64::from(view.height) * view.pixel - 1e-6,
    ];
    [
        p[0].clamp(view.origin[0], high[0]),
        p[1].clamp(view.origin[1], high[1]),
    ]
}
