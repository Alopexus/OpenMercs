//! **Soft glows round a line or a point, facing the eye** (wave 5, E6): what
//! Enhanced draws round sol1's and sol4's laser beams and corner beacons, so
//! they read as light rather than as thin red faces (the owner: "a more
//! modern lighting technique to achieve a similar effect that looks
//! substantially better").
//!
//! A departure with no counterpart in either build: the original draws the
//! beams and the beacons as flat faces at full colour and nothing round them
//! (`crate::palette_shade`). A halo is submitted as the ground glows are
//! ([`crate::submit::Stage::glows`]): untextured, its alpha carried per
//! corner from full along its axis (or at its centre) to nothing at its rim,
//! blended over the frame, tested against the world's depth and writing
//! none ([`DepthPolicy::GLOW`]), unfogged. So a beam's halo stops where a
//! wall or the floor stands in front of it, and nothing it covers is hidden.
//!
//! The software device draws a blended submission under the glow's policy
//! into its reduced glow layer, as it draws the ground glows, so a halo there
//! is softer and a few pixels wide at its axis; the hardware device draws it
//! at the frame's own size.
//!
//! **A minimum width on the screen**: a halo is at least
//! [`Halo::least_pixels`] wide either side of its axis however far it is, so
//! a beam across the arena still reads as a line of light in the headset.

use crate::device::{DepthPolicy, DeviceVertex, Mode, Submission, VertexShading};
use crate::math::{Mat4, Vec3};
use crate::raster::{ClipCorner, DrawStats, MAX_CORNERS, NEAR_PLANE, SIDE_PLANES, clip_against};
use crate::submit::Stage;

/// What a halo is drawn round.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// A line from `from` to `to`.
    Line { from: Vec3, to: Vec3 },
    /// A point.
    Point { at: Vec3 },
}

/// One halo: its shape, how far it reaches either side of it in world
/// units, its colour, its alpha on its axis, and the least it reaches on the
/// screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Halo {
    pub shape: Shape,
    pub reach: f32,
    pub colour: [u8; 3],
    /// `0..=1`, at the axis or the centre; nothing at the rim.
    pub alpha: f32,
    /// Pixels either side of the axis it reaches at least.
    pub least_pixels: f32,
}

/// Corners a point's halo is fanned with, as a ground glow's eight.
const POINT_SIDES: usize = 12;

/// A point's pixel size at `p` through `mvp`, per world unit along `side`
/// (a unit vector), in a viewport of `height` pixels: how many world units a
/// pixel spans there, or `None` behind the eye.
fn units_per_pixel(mvp: Mat4, p: Vec3, side: Vec3, height: f32) -> Option<f32> {
    let a = mvp.transform_point(p);
    let b = mvp.transform_point(Vec3::new(p.x + side.x, p.y + side.y, p.z + side.z));
    if a[3] <= 0.0 || b[3] <= 0.0 {
        return None;
    }
    let dx = b[0] / b[3] - a[0] / a[3];
    let dy = b[1] / b[3] - a[1] / a[3];
    let pixels = (dx * dx + dy * dy).sqrt() * 0.5 * height;
    (pixels > f32::EPSILON).then(|| 1.0 / pixels)
}

fn add(a: Vec3, b: Vec3, k: f32) -> Vec3 {
    Vec3::new(a.x + b.x * k, a.y + b.y * k, a.z + b.z * k)
}

fn cross(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

fn unit(v: Vec3) -> Option<Vec3> {
    let length = v.dot(v).sqrt();
    (length > f32::EPSILON && length.is_finite())
        .then(|| Vec3::new(v.x / length, v.y / length, v.z / length))
}

impl Stage<'_> {
    /// **Submit halos** facing `eye`, through `mvp`: a line's as two strips
    /// either side of it, a point's as a fan, each corner's alpha from the
    /// halo's on its axis to nothing at its rim. See the module note.
    pub fn halos(&mut self, stats: &mut DrawStats, mvp: Mat4, eye: Vec3, halos: &[Halo]) {
        self.halos_sided(stats, mvp, eye, halos, POINT_SIDES);
    }

    /// [`Stage::halos`], a point's fan of `sides` corners: fewer for halos
    /// only a few pixels wide (a street lamp's lens), each a submission
    /// of its own.
    pub fn halos_sided(
        &mut self,
        stats: &mut DrawStats,
        mvp: Mat4,
        eye: Vec3,
        halos: &[Halo],
        sides: usize,
    ) {
        let sides = sides.max(3);
        stats.submitted += halos.len();
        let height = self.size.1 as f32;
        for halo in halos {
            let centre_alpha = (halo.alpha.clamp(0.0, 1.0) * 255.0).round();
            let reach_at = |p: Vec3, side: Vec3| {
                let least = units_per_pixel(mvp, p, side, height)
                    .map_or(0.0, |units| units * halo.least_pixels);
                halo.reach.max(least)
            };
            match halo.shape {
                Shape::Line { from, to } => {
                    let along = to.minus(from);
                    let side_at = |p: Vec3| unit(cross(along, eye.minus(p)));
                    let (Some(side_from), Some(side_to)) = (side_at(from), side_at(to)) else {
                        continue;
                    };
                    let reach_from = reach_at(from, side_from);
                    let reach_to = reach_at(to, side_to);
                    for sign in [1.0f32, -1.0] {
                        let strip = [
                            (from, centre_alpha),
                            (add(from, side_from, sign * reach_from), 0.0),
                            (add(to, side_to, sign * reach_to), 0.0),
                            (to, centre_alpha),
                        ];
                        self.submit_halo_polygon(stats, mvp, &strip, halo.colour);
                    }
                }
                Shape::Point { at } => {
                    let Some(toward) = unit(eye.minus(at)) else {
                        continue;
                    };
                    let up_hint = if toward.y.abs() > 0.9 {
                        Vec3::new(1.0, 0.0, 0.0)
                    } else {
                        Vec3::new(0.0, 1.0, 0.0)
                    };
                    let (Some(right), Some(up)) = (
                        unit(cross(up_hint, toward)),
                        unit(cross(toward, cross(up_hint, toward))),
                    ) else {
                        continue;
                    };
                    let reach = reach_at(at, right);
                    let rim = |i: usize| {
                        let angle = i as f32 * std::f32::consts::TAU / sides as f32;
                        add(add(at, right, reach * angle.cos()), up, reach * angle.sin())
                    };
                    for i in 0..sides {
                        let triangle = [(at, centre_alpha), (rim(i), 0.0), (rim(i + 1), 0.0)];
                        self.submit_halo_polygon(stats, mvp, &triangle, halo.colour);
                    }
                }
            }
        }
    }

    /// One convex polygon of a halo: its corners with their alphas, clipped
    /// to the near plane and the frame's sides, the alpha carried through the
    /// clip in the corner's fifth slot as a glow's is.
    fn submit_halo_polygon(
        &mut self,
        stats: &mut DrawStats,
        mvp: Mat4,
        corners: &[(Vec3, f32)],
        colour: [u8; 3],
    ) {
        let mut clip: Vec<ClipCorner> = Vec::with_capacity(corners.len());
        for (p, alpha) in corners {
            let c = mvp.transform_point(*p);
            clip.push([c[0], c[1], c[2], c[3], *alpha, 0.0]);
        }
        let (near, kept) = clip_against(&clip, &NEAR_PLANE);
        if kept < 3 {
            return;
        }
        let (polygon, kept) = clip_against(&near[..kept], &SIDE_PLANES);
        if kept < 3 {
            return;
        }
        let mut vertices = [DeviceVertex {
            x: 0.0,
            y: 0.0,
            depth: 0.0,
            reciprocal_w: 1.0,
            intensity: [DeviceVertex::FULL; 3],
            colour: [colour[0], colour[1], colour[2], 0],
            fog: 255,
            u: 0.0,
            v: 0.0,
        }; MAX_CORNERS];
        let (width, height) = (self.size.0 as f32, self.size.1 as f32);
        for (out, c) in vertices.iter_mut().zip(polygon.iter()).take(kept) {
            let w = c[3];
            out.reciprocal_w = 1.0 / w;
            out.x = (c[0] * out.reciprocal_w * 0.5 + 0.5) * width;
            out.y = (1.0 - (c[1] * out.reciprocal_w * 0.5 + 0.5)) * height;
            out.depth = c[2] * out.reciprocal_w * 0.5 + 0.5;
            out.colour[3] = c[4].round().clamp(0.0, 255.0) as u8;
        }
        self.device.submit(
            Submission {
                mode: Mode::FlatBlended,
                texture: None,
                depth: DepthPolicy::GLOW,
                shading: VertexShading::Flat,
                vertices: &vertices[..kept],
            },
            stats,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::Device;
    use crate::raster::Framebuffer;
    use crate::software::SoftwareDevice;

    fn look() -> Mat4 {
        let projection = Mat4::perspective(1.0, 1.0, 10.0, 1.0e6);
        let view =
            crate::camera::Placement::at(Vec3::new(0.0, 0.0, -1000.0), Vec3::new(0.0, 0.0, 0.0))
                .view();
        projection.multiply(view)
    }

    /// A line's halo lights pixels either side of it, fully at its axis
    /// and fading out; behind the eye it draws nothing.
    #[test]
    fn a_line_s_halo_fades_from_its_axis() {
        let mut target = Framebuffer::new(64, 64);
        let size = (target.width, target.height);
        let eye = Vec3::new(0.0, 0.0, -1000.0);
        let halo = Halo {
            shape: Shape::Line {
                from: Vec3::new(0.0, -200.0, 0.0),
                to: Vec3::new(0.0, 200.0, 0.0),
            },
            reach: 50.0,
            colour: [250, 10, 10],
            alpha: 1.0,
            least_pixels: 1.0,
        };
        let behind = Halo {
            shape: Shape::Point {
                at: Vec3::new(0.0, 0.0, -2000.0),
            },
            ..halo
        };
        {
            let mut device = SoftwareDevice::new(&mut target, &[]);
            let mut stage = Stage::new(&mut device, size);
            let mut stats = DrawStats::default();
            stage.halos(&mut stats, look(), eye, &[behind]);
            assert_eq!(stats.rasterised, 0, "behind the eye, nothing");
            stage.halos(&mut stats, look(), eye, &[halo]);
            assert!(stats.rasterised > 0);
            device.frame_boundary();
        }
        let at = |x: u32| target.colour[(32 * target.width + x) as usize];
        // The software device draws a glow's policy into its reduced glow
        // layer, so the axis is a few pixels' plateau rather than a line.
        let axis = at(32);
        assert!(
            axis[0] > 40 && axis[1] < axis[0] / 4,
            "the axis is red: {axis:?}"
        );
        let off = at(28);
        assert!(off[0] < axis[0], "fading: {off:?} against {axis:?}");
        assert_eq!(at(60)[0], 0, "nothing far off the axis");
    }
}
