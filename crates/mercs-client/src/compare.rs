//! The two-backend comparison harness: `--compare`.
//!
//! **Milestone 4 of [the GPU plan](../../../docs/PLAN_GPU_PORT.md)**,
//! section 9. Gated on `MERCS_PRJ` like every archive test and needing no
//! window, it composes a fixed set of scenes through both devices — the
//! software rasteriser at its exact settings, glow layer at 1 and the radar
//! at step 1, and the hardware device headless — reads the hardware frame
//! back, and reports per scene the mean absolute channel difference, the
//! share of pixels differing by more than four and by more than sixteen in
//! any channel, and the largest 4-connected region of the latter with its
//! box. A difference image goes to `MERCS_RENDER_OUT` beside the two frames
//! when it is set. It exits non-zero when a scene exceeds its recorded
//! tolerance.
//!
//! Two groups of scenes. **The law scenes** are synthetic and need no
//! archive: one submission stream per device-side law of
//! [`mercs_render::device_laws::LAWS`], sent to the devices directly rather
//! than through the stage, so a difference names one law. **The frame
//! scenes** are the self-test's frames on the mission given — the cockpit,
//! the chase, the pitched cockpit, the map, every pane open with a lock, a
//! chain-fire frame at thirty seconds, and a frame under the nuke's flash —
//! composed through `compose_profiled` and `compose_hardware` as the client
//! composes them.
//!
//! **The tolerances are derived, not chosen.** [`TOLERANCES`] holds each
//! scene's measured value from the first run plus a margin, both stated in
//! the client handover; a scene not in the table takes the plan's initial
//! expectation. A scene past its tolerance fails the run; a known
//! difference is recorded as such with its reason rather than the
//! tolerance being widened (section 9.4).

use mercs_app::input::ActionState;
use mercs_app::replay::Recorder;
use mercs_app::session::Session;
use mercs_render::device::{
    DepthPolicy, Device, DeviceVertex, Mode, Submission, TextureHandle, VertexShading, Viewport,
};
use mercs_render::device_laws::LAWS;
use mercs_render::overlay::Rect;
use mercs_render::palette::Transition;
use mercs_render::raster::{DrawStats, Framebuffer, sprite_texels};
use mercs_render::software::SoftwareDevice;
use mercs_render::texture::Texture;

use crate::hardware::{Hardware, TextureFilter};
use crate::{Client, ViewMode, compose_hardware, compose_profiled};

/// The law scenes' frame.
const LAW_SIZE: (u32, u32) = (320, 200);
/// The threshold the share and the region are counted over.
const OVER: i32 = 16;

/// What a scene may differ by: the mean absolute channel difference in
/// levels, and the share of pixels over [`OVER`] levels in any channel, as
/// a percentage.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tolerance {
    pub mean: f64,
    pub over16: f64,
}

/// The plan's initial expectations, for a scene not yet in the table.
const LAW_DEFAULT: Tolerance = Tolerance {
    mean: 1.0,
    over16: 0.5,
};
const FRAME_DEFAULT: Tolerance = Tolerance {
    mean: 2.0,
    over16: 3.0,
};

/// Per scene: the first run's measurement, doubled, plus a floor of 0.05
/// levels and 0.05 per cent — the margin the client handover records.
/// The flash scenes' amplification of the world's dust is what their
/// wider figures hold.
const TOLERANCES: &[(&str, f64, f64)] = &[
    ("fog", 0.282, 0.050),
    // Both smooth scenes measured **exactly zero** on the first run: the
    // shader's interpolated light and the span walk's agree to the level.
    // They take the same floor every other exact scene takes, which is the
    // point of writing them in rather than leaving them on the law default
    // — the default is a mean of one whole level, and a smooth path that
    // regressed to shading from the provoking vertex would pass under it.
    ("gouraud", 0.050, 0.050),
    ("gouraud-flat-agrees", 0.050, 0.050),
    ("keyed", 0.050, 0.050),
    ("wrap", 0.050, 0.050),
    ("modulation", 0.050, 0.050),
    ("perspective", 0.076, 0.068),
    ("offset", 0.050, 0.050),
    ("shadow", 0.676, 0.050),
    ("glow", 0.142, 0.050),
    ("glow-depth", 0.050, 0.050),
    ("sprite", 0.050, 0.050),
    ("particle", 0.050, 0.050),
    ("cockpit", 0.050, 0.050),
    ("fan", 0.050, 0.050),
    ("clip", 0.086, 0.076),
    ("transition", 0.250, 0.050),
    ("lut4scn1-cockpit", 0.114, 0.078),
    ("lut4scn1-chase", 0.130, 0.056),
    ("lut4scn1-pitched", 0.118, 0.052),
    ("lut4scn1-map", 0.068, 0.088),
    ("lut4scn1-panes", 0.106, 0.086),
    ("lut4scn1-chain-cockpit", 0.104, 0.064),
    ("lut4scn1-chain-chase", 0.134, 0.052),
    ("lut4scn1-flash-cockpit", 0.064, 0.060),
    ("bet1scn1-cockpit", 0.188, 0.090),
    ("bet1scn1-chase", 0.276, 0.054),
    ("bet1scn1-pitched", 0.222, 0.086),
    ("bet1scn1-map", 0.094, 0.100),
    ("bet1scn1-panes", 0.194, 0.104),
    ("bet1scn1-chain-cockpit", 0.328, 0.076),
    ("bet1scn1-chain-chase", 0.234, 0.064),
    ("bet1scn1-flash-cockpit", 1.300, 0.898),
];

fn tolerance_for(name: &str, law: bool) -> Tolerance {
    TOLERANCES
        .iter()
        .find(|(scene, _, _)| *scene == name)
        .map_or(
            if law { LAW_DEFAULT } else { FRAME_DEFAULT },
            |(_, mean, over16)| Tolerance {
                mean: *mean,
                over16: *over16,
            },
        )
}

/// One scene's measurement.
#[derive(Debug, Clone)]
pub struct Report {
    pub name: String,
    pub mean: f64,
    pub over4: f64,
    pub over16: f64,
    pub largest: usize,
    pub bounds: Option<(u32, u32, u32, u32)>,
    pub tolerance: Tolerance,
}

impl Report {
    pub fn passed(&self) -> bool {
        self.mean <= self.tolerance.mean && self.over16 <= self.tolerance.over16
    }

    fn line(&self) -> String {
        format!(
            "compare: {:<24} mean {:.3}  >4 {:.3}%  >16 {:.3}%  largest {} px{}  tolerance {:.3} / {:.3}%  {}",
            self.name,
            self.mean,
            self.over4,
            self.over16,
            self.largest,
            self.bounds
                .map_or(String::new(), |(x0, y0, x1, y1)| format!(
                    " at ({x0}, {y0})-({x1}, {y1})"
                )),
            self.tolerance.mean,
            self.tolerance.over16,
            if self.passed() {
                "ok"
            } else {
                "PAST TOLERANCE"
            }
        )
    }
}

/// Measure two frames of one size, and build the difference image: the
/// peak channel difference times four in red, the pixels over the
/// threshold in green.
/// What two frames differ by, and the picture of it.
pub struct Measure {
    pub mean: f64,
    pub over4: f64,
    pub over16: f64,
    pub largest: usize,
    pub bounds: Option<(u32, u32, u32, u32)>,
    pub diff: Framebuffer,
}

pub fn measure(a: &Framebuffer, b: &Framebuffer) -> Measure {
    assert_eq!(
        (a.width, a.height),
        (b.width, b.height),
        "frames of one size"
    );
    let (width, height) = (a.width as usize, a.height as usize);
    let mut diff = Framebuffer::new(a.width, a.height);
    let mut over = vec![false; width * height];
    let mut sum = 0u64;
    let mut over4 = 0usize;
    let mut over16 = 0usize;
    for (i, (p, q)) in a.colour.iter().zip(&b.colour).enumerate() {
        let d: [i32; 3] = std::array::from_fn(|c| (i32::from(p[c]) - i32::from(q[c])).abs());
        sum += d.iter().map(|v| *v as u64).sum::<u64>();
        let peak = d.into_iter().max().unwrap_or(0);
        if peak > 4 {
            over4 += 1;
        }
        if peak > OVER {
            over16 += 1;
            over[i] = true;
        }
        diff.colour[i] = [
            (peak * 4).min(255) as u8,
            if peak > OVER { 255 } else { 0 },
            0,
            255,
        ];
    }
    // The largest 4-connected region of the pixels over the threshold.
    let mut seen = vec![false; width * height];
    let mut largest = 0usize;
    let mut bounds = None;
    let mut stack = Vec::new();
    for start in 0..width * height {
        if !over[start] || seen[start] {
            continue;
        }
        let mut size = 0usize;
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0usize, 0usize);
        seen[start] = true;
        stack.push(start);
        while let Some(i) = stack.pop() {
            size += 1;
            let (x, y) = (i % width, i / width);
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x + 1);
            y1 = y1.max(y + 1);
            let mut visit = |j: usize| {
                if over[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < width {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - width);
            }
            if y + 1 < height {
                visit(i + width);
            }
        }
        if size > largest {
            largest = size;
            bounds = Some((x0 as u32, y0 as u32, x1 as u32, y1 as u32));
        }
    }
    let pixels = (width * height).max(1) as f64;
    Measure {
        mean: sum as f64 / (pixels * 3.0),
        over4: over4 as f64 / pixels * 100.0,
        over16: over16 as f64 / pixels * 100.0,
        largest,
        bounds,
        diff,
    }
}

fn report(name: String, law: bool, software: &Framebuffer, hardware: &Framebuffer) -> Report {
    let Measure {
        mean,
        over4,
        over16,
        largest,
        bounds,
        diff,
    } = measure(software, hardware);
    if let Ok(directory) = std::env::var("MERCS_RENDER_OUT") {
        let _ = std::fs::create_dir_all(&directory);
        for (suffix, frame) in [
            ("software", software),
            ("hardware", hardware),
            ("diff", &diff),
        ] {
            let path =
                std::path::Path::new(&directory).join(format!("compare-{name}-{suffix}.png"));
            let png = mercs_render::png::encode_rgba(frame.width, frame.height, &frame.colour);
            if let Err(error) = std::fs::write(&path, png) {
                println!("compare: could not write {}: {error}", path.display());
            }
        }
    }
    let tolerance = tolerance_for(&name, law);
    Report {
        name,
        mean,
        over4,
        over16,
        largest,
        bounds,
        tolerance,
    }
}

// --- the law scenes -------------------------------------------------------

/// A checkerboard of four-texel squares, opaque: mode word zero.
fn checker(size: u16) -> Texture {
    let texels = (0..u32::from(size) * u32::from(size))
        .map(|i| {
            let (x, y) = (i % u32::from(size), i / u32::from(size));
            if ((x / 4) + (y / 4)) % 2 == 0 {
                [220, 200, 60, 255]
            } else {
                [40, 90, 200, 255]
            }
        })
        .collect();
    Texture {
        width: size,
        height: size,
        mode_word: 0,
        texels,
    }
}

/// Columns of alpha 0, 128 and 255 over a colour, keyed: mode word one.
fn keyed(size: u16) -> Texture {
    let texels = (0..u32::from(size) * u32::from(size))
        .map(|i| {
            let x = i % u32::from(size);
            let alpha = match x * 3 / u32::from(size) {
                0 => 0,
                1 => 128,
                _ => 255,
            };
            [250, 120, 30, alpha]
        })
        .collect();
    Texture {
        width: size,
        height: size,
        mode_word: 1,
        texels,
    }
}

/// A device vertex with the fields a law scene sets, everything else at
/// its neutral value.
#[allow(clippy::too_many_arguments)]
fn vertex(
    x: f32,
    y: f32,
    depth: f32,
    reciprocal_w: f32,
    u: f32,
    v: f32,
    colour: [u8; 4],
    fog: u8,
) -> DeviceVertex {
    DeviceVertex {
        x,
        y,
        depth,
        reciprocal_w,
        intensity: [DeviceVertex::FULL; 3],
        colour,
        fog,
        u,
        v,
    }
}

/// An axis-aligned quad's four corners in the fan's order.
fn quad(x0: f32, y0: f32, x1: f32, y1: f32, depth: f32, colour: [u8; 4]) -> [DeviceVertex; 4] {
    [
        vertex(x0, y0, depth, 1.0, 0.0, 0.0, colour, 255),
        vertex(x0, y1, depth, 1.0, 0.0, 1.0, colour, 255),
        vertex(x1, y1, depth, 1.0, 1.0, 1.0, colour, 255),
        vertex(x1, y0, depth, 1.0, 1.0, 0.0, colour, 255),
    ]
}

/// Submit with the light interpolated across the fan rather than taken from
/// its first vertex: [`VertexShading::Gouraud`], which the shell's authored
/// Mech bay is the only caller of.
fn submit_gouraud(
    device: &mut dyn Device,
    mode: Mode,
    texture: Option<u32>,
    depth: DepthPolicy,
    vertices: &[DeviceVertex],
) {
    let mut stats = DrawStats::default();
    device.submit(
        Submission {
            mode,
            texture: texture.map(TextureHandle),
            depth,
            shading: VertexShading::Gouraud,
            vertices,
        },
        &mut stats,
    );
}

fn submit(
    device: &mut dyn Device,
    mode: Mode,
    texture: Option<u32>,
    depth: DepthPolicy,
    vertices: &[DeviceVertex],
) {
    let mut stats = DrawStats::default();
    device.submit(
        Submission {
            mode,
            texture: texture.map(TextureHandle),
            depth,
            shading: VertexShading::Flat,
            vertices,
        },
        &mut stats,
    );
}

const FACE: DepthPolicy = DepthPolicy::FACE;
const WHITE: [u8; 4] = [255; 4];

/// One law scene: its name, the images its handles index, and its draw.
struct LawScene {
    name: &'static str,
    images: Vec<Texture>,
    draw: fn(&mut dyn Device, (u32, u32)),
}

fn law_scenes() -> Vec<LawScene> {
    let (w, h) = (LAW_SIZE.0 as f32, LAW_SIZE.1 as f32);
    let _ = (w, h);
    vec![
        LawScene {
            name: "fog",
            images: vec![checker(32)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                d.set_fog_colour([210, 220, 255]);
                // A flat quad fogged from clear at the left to full at the
                // right, and a textured one under it.
                let c = [40, 90, 140, 255];
                let flat = [
                    vertex(0.0, 0.0, 0.5, 1.0, 0.0, 0.0, c, 255),
                    vertex(0.0, h / 2.0, 0.5, 1.0, 0.0, 1.0, c, 255),
                    vertex(w, h / 2.0, 0.5, 1.0, 1.0, 1.0, c, 0),
                    vertex(w, 0.0, 0.5, 1.0, 1.0, 0.0, c, 0),
                ];
                submit(d, Mode::Flat, None, FACE, &flat);
                // Texel counts off the integer, so no pixel row or column
                // sits on a texel edge: a tie there is a coin the two
                // devices call differently, and not the fog's business.
                let textured = [
                    vertex(0.0, h / 2.0, 0.5, 1.0, 0.0, 0.0, WHITE, 255),
                    vertex(0.0, h, 0.5, 1.0, 0.0, 2.3, WHITE, 255),
                    vertex(w, h, 0.5, 1.0, 4.7, 2.3, WHITE, 0),
                    vertex(w, h / 2.0, 0.5, 1.0, 4.7, 0.0, WHITE, 0),
                ];
                submit(d, Mode::TexturedOpaque, Some(0), FACE, &textured);
            },
        },
        LawScene {
            // **The smooth path, which is the only place the two devices
            // shade differently from each other's default.**
            //
            // Every other scene here submits one light for a fan, and the two
            // devices agree by both ignoring two thirds of what they were
            // given: the software rasteriser reads `vertices[0].intensity`
            // and the hardware one declares the varying `flat`. Under
            // `VertexShading::Gouraud` they have to agree on an
            // *interpolation* instead, and there is nothing else in this
            // harness that would notice if they did not.
            //
            // The corners carry light that differs per channel and per
            // corner, so a channel swapped or a corner taken from the wrong
            // vertex shows as a gradient running the wrong way rather than as
            // a uniform shift.
            name: "gouraud",
            images: vec![checker(32)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                let full = f32::from(DeviceVertex::FULL);
                let lit = |x: f32, y: f32, u: f32, v: f32, light: [f32; 3]| DeviceVertex {
                    intensity: light.map(|channel| (channel * full) as u16),
                    ..vertex(x, y, 0.5, 1.0, u, v, WHITE, 255)
                };
                // A textured quad with a different light at each corner:
                // dark at the top left, warm at the bottom left, cool at the
                // top right, full at the bottom right.
                let textured = [
                    lit(0.0, 0.0, 0.0, 0.0, [0.10, 0.10, 0.10]),
                    lit(0.0, h / 2.0, 0.0, 1.7, [1.00, 0.62, 0.28]),
                    lit(w, h / 2.0, 3.1, 1.7, [1.00, 1.00, 1.00]),
                    lit(w, 0.0, 3.1, 0.0, [0.22, 0.34, 0.90]),
                ];
                submit_gouraud(d, Mode::TexturedOpaque, Some(0), FACE, &textured);
                // And the same under a keyed mode, which is the other half of
                // the pair: a smooth kind exists for each of the two textured
                // modes and both are reached by the bay.
                let keyed = [
                    lit(0.0, h / 2.0, 0.0, 0.0, [1.00, 1.00, 1.00]),
                    lit(0.0, h, 0.0, 1.7, [0.16, 0.20, 0.26]),
                    lit(w, h, 3.1, 1.7, [1.00, 0.62, 0.28]),
                    lit(w, h / 2.0, 3.1, 0.0, [0.10, 0.10, 0.10]),
                ];
                submit_gouraud(d, Mode::TexturedBlended, Some(0), FACE, &keyed);
            },
        },
        LawScene {
            // **The claim that the smooth path costs a flat face nothing.**
            // Three corners carrying one light must draw exactly what the
            // flat path draws, because interpolating between equal values is
            // those values. Both devices round the interpolated 8.8 word back
            // before they modulate, which is what makes that exact rather than
            // nearly so. The two halves of this frame are the same quad under
            // the two shadings and the picture is one quad.
            name: "gouraud-flat-agrees",
            images: vec![checker(32)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                let full = f32::from(DeviceVertex::FULL);
                let light = [0.61f32, 0.44, 0.29].map(|c: f32| (c * full) as u16);
                let half = |top: f32, bottom: f32| {
                    [
                        (0.0, top, 0.0, 0.0),
                        (0.0, bottom, 0.0, 1.7),
                        (w, bottom, 3.1, 1.7),
                        (w, top, 3.1, 0.0),
                    ]
                    .map(|(x, y, u, v)| DeviceVertex {
                        intensity: light,
                        ..vertex(x, y, 0.5, 1.0, u, v, WHITE, 255)
                    })
                };
                submit(d, Mode::TexturedOpaque, Some(0), FACE, &half(0.0, h / 2.0));
                submit_gouraud(d, Mode::TexturedOpaque, Some(0), FACE, &half(h / 2.0, h));
            },
        },
        LawScene {
            name: "keyed",
            images: vec![keyed(48)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                // The keyed quad first, nearer; then an opaque quad behind
                // it. Where the texel was clear no depth was written, so
                // the quad behind shows; where it was half, it blends.
                let mut front = quad(20.0, 20.0, w - 20.0, h - 20.0, 0.3, WHITE);
                for v in &mut front {
                    v.u *= 2.0;
                }
                submit(d, Mode::TexturedBlended, Some(0), FACE, &front);
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(0.0, 0.0, w, h, 0.5, [30, 160, 90, 255]),
                );
            },
        },
        LawScene {
            name: "wrap",
            images: vec![checker(16)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                // Three hundred repeats across the frame, eight down, the
                // counts off the integer for the reason `fog` gives.
                let corners = [
                    vertex(0.0, 0.0, 0.5, 1.0, 0.0, 0.0, WHITE, 255),
                    vertex(0.0, h, 0.5, 1.0, 0.0, 7.7, WHITE, 255),
                    vertex(w, h, 0.5, 1.0, 297.3, 7.7, WHITE, 255),
                    vertex(w, 0.0, 0.5, 1.0, 297.3, 0.0, WHITE, 255),
                ];
                submit(d, Mode::TexturedOpaque, Some(0), FACE, &corners);
            },
        },
        LawScene {
            name: "modulation",
            images: vec![checker(32)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                // Four bands at four intensities, each channel its own.
                for (i, level) in [64u16, 128, 192, 256].into_iter().enumerate() {
                    let y0 = h * i as f32 / 4.0;
                    let mut band = quad(0.0, y0, w, y0 + h / 4.0, 0.5, WHITE);
                    for v in &mut band {
                        v.intensity = [level, 256 - level / 2, level / 2 + 64];
                        v.u *= 4.3;
                        v.v *= 1.7;
                    }
                    submit(d, Mode::TexturedOpaque, Some(0), FACE, &band);
                }
            },
        },
        LawScene {
            name: "perspective",
            images: vec![checker(32)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                // A floor receding: the reciprocal W large at the bottom
                // and small at the top, the texel pair four repeats each way.
                let corners = [
                    vertex(w * 0.3, 0.0, 0.9, 1.0 / 4000.0, 0.0, 0.0, WHITE, 255),
                    vertex(0.0, h, 0.1, 1.0 / 200.0, 0.0, 4.0, WHITE, 255),
                    vertex(w, h, 0.1, 1.0 / 200.0, 4.0, 4.0, WHITE, 255),
                    vertex(w * 0.7, 0.0, 0.9, 1.0 / 4000.0, 4.0, 0.0, WHITE, 255),
                ];
                submit(d, Mode::TexturedOpaque, Some(0), FACE, &corners);
            },
        },
        LawScene {
            name: "offset",
            images: Vec::new(),
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                // The road first, then a coplanar floor: on the left the
                // floor carries the ground quad's step and loses, on the
                // right it carries none and wins the tie under less-or-equal.
                let road = [60, 60, 60, 255];
                let floor = [170, 120, 60, 255];
                submit(d, Mode::Flat, None, FACE, &quad(0.0, 0.0, w, h, 0.5, road));
                let stepped = DepthPolicy {
                    offset_steps: 1.0,
                    ..FACE
                };
                submit(
                    d,
                    Mode::Flat,
                    None,
                    stepped,
                    &quad(0.0, 0.0, w / 2.0, h, 0.5, floor),
                );
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(w / 2.0, 0.0, w, h, 0.5, floor),
                );
            },
        },
        LawScene {
            name: "shadow",
            images: Vec::new(),
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                // A slanting floor, then a shadow coplanar with it: tested a
                // step towards the eye, written nowhere, black at half.
                let floor = [
                    vertex(0.0, 0.0, 0.8, 1.0, 0.0, 0.0, [150, 130, 110, 255], 255),
                    vertex(0.0, h, 0.2, 1.0, 0.0, 0.0, [150, 130, 110, 255], 255),
                    vertex(w, h, 0.2, 1.0, 0.0, 0.0, [150, 130, 110, 255], 255),
                    vertex(w, 0.0, 0.8, 1.0, 0.0, 0.0, [150, 130, 110, 255], 255),
                ];
                submit(d, Mode::Flat, None, FACE, &floor);
                let shadow_at = |x: f32, y: f32| {
                    let depth = 0.8 - 0.6 * y / h;
                    vertex(x, y, depth, 1.0, 0.0, 0.0, [0, 0, 0, 128], 255)
                };
                let shadow = [
                    shadow_at(80.0, 40.0),
                    shadow_at(60.0, 150.0),
                    shadow_at(200.0, 170.0),
                    shadow_at(260.0, 90.0),
                    shadow_at(180.0, 30.0),
                ];
                let policy = DepthPolicy {
                    test: true,
                    write: false,
                    offset_steps: -1.0,
                    write_floor: 0,
                };
                submit(d, Mode::FlatBlended, None, policy, &shadow);
            },
        },
        LawScene {
            name: "glow",
            images: Vec::new(),
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(0.0, 0.0, w, h, 0.5, [70, 60, 50, 255]),
                );
                // Eight triangles about the centre, the alpha from half to
                // nothing at the rim, over everything and writing no depth.
                let (cx, cy, s) = (w / 2.0, h / 2.0, 70.0);
                let tip = s * 1.5;
                let rim = [
                    (cx + s, cy - s),
                    (cx + tip, cy),
                    (cx + s, cy + s),
                    (cx, cy + tip),
                    (cx - s, cy + s),
                    (cx - tip, cy),
                    (cx - s, cy - s),
                    (cx, cy - tip),
                ];
                let colour = [255, 160, 40, 0];
                for i in 0..8 {
                    let (ax, ay) = rim[i];
                    let (bx, by) = rim[(i + 1) % 8];
                    let mut centre = vertex(cx, cy, 0.0, 1.0, 0.0, 0.0, colour, 255);
                    centre.colour[3] = 128;
                    let tri = [
                        centre,
                        vertex(ax, ay, 0.0, 1.0, 0.0, 0.0, colour, 255),
                        vertex(bx, by, 0.0, 1.0, 0.0, 0.0, colour, 255),
                    ];
                    submit(d, Mode::FlatBlended, None, DepthPolicy::OVERLAY, &tri);
                }
            },
        },
        LawScene {
            name: "glow-depth",
            images: Vec::new(),
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                // A floor at half depth with a nearer wall standing across
                // its right-hand third, then two glows: one lying in the
                // floor at the floor's own depth, one behind the wall.
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(0.0, 0.0, w, h, 0.5, [70, 60, 50, 255]),
                );
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(w * 0.62, 0.0, w, h, 0.2, [110, 110, 120, 255]),
                );
                let colour = [255, 160, 40, 0];
                let mut glow = |cx: f32, cy: f32, s: f32, depth: f32| {
                    let tip = s * 1.5;
                    let rim = [
                        (cx + s, cy - s),
                        (cx + tip, cy),
                        (cx + s, cy + s),
                        (cx, cy + tip),
                        (cx - s, cy + s),
                        (cx - tip, cy),
                        (cx - s, cy - s),
                        (cx, cy - tip),
                    ];
                    for i in 0..8 {
                        let (ax, ay) = rim[i];
                        let (bx, by) = rim[(i + 1) % 8];
                        let mut centre = vertex(cx, cy, depth, 1.0, 0.0, 0.0, colour, 255);
                        centre.colour[3] = 128;
                        let tri = [
                            centre,
                            vertex(ax, ay, depth, 1.0, 0.0, 0.0, colour, 255),
                            vertex(bx, by, depth, 1.0, 0.0, 0.0, colour, 255),
                        ];
                        submit(d, Mode::FlatBlended, None, DepthPolicy::GLOW, &tri);
                    }
                };
                // **The tie the pull exists for**: this one is exactly the
                // floor's depth and must survive on both devices.
                glow(w * 0.28, h * 0.5, 46.0, 0.5);
                // **And the occlusion**: this one lies behind the wall and
                // must be cut off by its edge on both.
                glow(w * 0.68, h * 0.5, 46.0, 0.5);
            },
        },
        LawScene {
            name: "sprite",
            images: vec![keyed(32)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(0.0, 0.0, w, h, 0.5, [40, 70, 40, 255]),
                );
                // A sprite square at the near plane, the builder's texel
                // table, no test.
                let texels = sprite_texels();
                let corners = [(100.0, 50.0), (100.0, 153.0), (223.0, 153.0), (223.0, 50.0)];
                let square: [DeviceVertex; 4] = std::array::from_fn(|i| {
                    vertex(
                        corners[i].0,
                        corners[i].1,
                        0.0,
                        1.0,
                        texels[i][0],
                        texels[i][1],
                        WHITE,
                        255,
                    )
                });
                submit(
                    d,
                    Mode::TexturedBlended,
                    Some(0),
                    DepthPolicy::IN_FRONT,
                    &square,
                );
            },
        },
        LawScene {
            name: "particle",
            images: Vec::new(),
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(0.0, 0.0, w, h, 0.5, [90, 90, 120, 255]),
                );
                for i in 0..12 {
                    let x = 20.0 + i as f32 * 24.0;
                    let y = 60.0 + (i % 3) as f32 * 30.0;
                    let size = 2.0 + i as f32 * 0.5;
                    let colour = [230, 230, 200, 50];
                    let square = [
                        vertex(x, y, 0.0, 1.0, 0.0, 0.0, colour, 255),
                        vertex(x, y + size, 0.0, 1.0, 0.0, 0.0, colour, 255),
                        vertex(x + size, y + size, 0.0, 1.0, 0.0, 0.0, colour, 255),
                        vertex(x + size, y, 0.0, 1.0, 0.0, 0.0, colour, 255),
                    ];
                    submit(d, Mode::FlatBlended, None, DepthPolicy::IN_FRONT, &square);
                }
            },
        },
        LawScene {
            name: "cockpit",
            images: Vec::new(),
            draw: |d, (w, h)| {
                let (wf, hf) = (w as f32, h as f32);
                // A world face at the middle of the range, then a cockpit
                // face at the far end of a sliver: the sliver wins.
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(0.0, 0.0, wf, hf, 0.5, [30, 120, 200, 255]),
                );
                d.begin_viewport(Viewport {
                    rect: Rect::new(0, 0, w as i32, h as i32),
                    depth_range: (0.0, 0.01),
                    clear_depth: false,
                    coarse_step: 1,
                });
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(40.0, 40.0, wf - 40.0, hf - 40.0, 1.0, [200, 200, 60, 255]),
                );
            },
        },
        LawScene {
            name: "fan",
            images: Vec::new(),
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(0.0, 0.0, w, h, 0.5, [120, 120, 120, 255]),
                );
                // A translucent flat fan of four: its diagonal is where the
                // software span walk may blend twice and the hardware once.
                let colour = [255, 40, 40, 128];
                let fan = [
                    vertex(40.0, 30.0, 0.4, 1.0, 0.0, 0.0, colour, 255),
                    vertex(60.0, 170.0, 0.4, 1.0, 0.0, 0.0, colour, 255),
                    vertex(280.0, 160.0, 0.4, 1.0, 0.0, 0.0, colour, 255),
                    vertex(250.0, 20.0, 0.4, 1.0, 0.0, 0.0, colour, 255),
                ];
                submit(d, Mode::Flat, None, FACE, &fan);
            },
        },
        LawScene {
            name: "clip",
            images: vec![checker(32)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                // A parallelogram far larger than the frame, textured, so
                // the clip cuts every edge and the texel pair with it. A
                // parallelogram, because with a reciprocal W of one the
                // texel pair is affine over one only: over a general quad
                // the software's clip-then-fan and the hardware's clip per
                // triangle triangulate differently and draw different
                // pictures, which a planar face in perspective never does.
                let (ax, ay) = (w + 230.0, 40.0);
                let (bx, by) = (-30.0, h + 150.0);
                let (ox, oy) = (-120.0, -80.0);
                let corners = [
                    vertex(ox, oy, 0.5, 1.0, -1.1, -0.7, WHITE, 255),
                    vertex(ox + bx, oy + by, 0.5, 1.0, -1.1, 2.6, WHITE, 255),
                    vertex(ox + ax + bx, oy + ay + by, 0.5, 1.0, 4.9, 2.6, WHITE, 255),
                    vertex(ox + ax, oy + ay, 0.5, 1.0, 4.9, -0.7, WHITE, 255),
                ];
                submit(d, Mode::TexturedOpaque, Some(0), FACE, &corners);
            },
        },
        LawScene {
            name: "transition",
            images: vec![checker(32)],
            draw: |d, (w, h)| {
                let (w, h) = (w as f32, h as f32);
                // A textured field with a flat band over it, drawn and
                // ended, then the analytic fade towards a near-white at a
                // weight off any byte boundary: every pixel blends by the
                // same arithmetic, rounded the same way on both devices.
                let textured = [
                    vertex(0.0, 0.0, 0.5, 1.0, 0.0, 0.0, WHITE, 255),
                    vertex(0.0, h, 0.5, 1.0, 0.0, 3.3, WHITE, 255),
                    vertex(w, h, 0.5, 1.0, 5.7, 3.3, WHITE, 255),
                    vertex(w, 0.0, 0.5, 1.0, 5.7, 0.0, WHITE, 255),
                ];
                submit(d, Mode::TexturedOpaque, Some(0), FACE, &textured);
                submit(
                    d,
                    Mode::Flat,
                    None,
                    FACE,
                    &quad(40.0, 60.0, w - 40.0, h - 60.0, 0.4, [30, 160, 90, 255]),
                );
                d.frame_boundary();
                d.transition(&Transition {
                    constant: [250, 240, 200],
                    weight: 94,
                });
            },
        },
    ]
}

/// A law scene through the software device.
fn law_software(scene: &LawScene) -> Framebuffer {
    let mut frame = Framebuffer::new(LAW_SIZE.0, LAW_SIZE.1);
    frame.clear([10, 10, 10, 255]);
    {
        let mut device = SoftwareDevice::new(&mut frame, &scene.images);
        device.glow_downscale = 1;
        (scene.draw)(&mut device, LAW_SIZE);
        device.frame_boundary();
    }
    frame
}

/// A law scene through the hardware device.
fn law_hardware(scene: &LawScene) -> Result<Framebuffer, String> {
    let mut hardware = Hardware::headless_filtered(LAW_SIZE.0, LAW_SIZE.1, PINNED_FILTER)?;
    hardware.upload_images(&scene.images);
    if !hardware.begin_frame([10, 10, 10, 255])? {
        return Err("the headless device skipped the frame".into());
    }
    (scene.draw)(&mut hardware, LAW_SIZE);
    hardware.frame_boundary();
    hardware.read_back()
}

// --- the frame scenes -----------------------------------------------------

/// Drive the session `frames` frames as the self-test does, chain-firing
/// when asked, with the palette, the sky and the effect animation kept in
/// step as the window keeps them.
fn advance(
    client: &mut Client,
    session: &mut Session,
    recorder: &mut Recorder,
    held: ActionState,
    frames: u32,
    chain: bool,
) {
    for frame in 0..frames {
        if chain && frame % 6 == 0 {
            let slot = (frame as usize / 6) % client.weapon_count().max(1);
            client.sim.controller.select_weapon(Some(slot));
        }
        let stepped = session.frame(client, recorder, 16_667, held);
        if let mercs_app::session::Frame::Stepped(due) = stepped {
            client.sky.advance(due);
            client.effect_animation.update(
                &client.sim.runtime.effects,
                &client.effects,
                client.sim.runtime.tick,
            );
            let at = client.sim.runtime.pilots[0].mech.position;
            let _ = client.frame_palette([at.x, at.z], due);
            let eye = client.viewer_eye(ViewMode::Cockpit);
            client.sim.runtime.effects.set_viewer(
                mercs_sim::movement::Vector3 {
                    x: eye.x,
                    y: eye.y,
                    z: eye.z,
                },
                crate::VIEW_DISTANCE,
            );
        }
    }
}

/// One frame scene through both devices.
fn frame_scene(
    name: String,
    client: &Client,
    view: ViewMode,
    hardware: &mut Hardware,
    layer: &mut Framebuffer,
    size: (u32, u32),
) -> Result<Report, String> {
    let mut software = Framebuffer::new(size.0, size.1);
    compose_profiled(&mut software, client, view, None);
    match compose_hardware(hardware, client, view, None, layer)? {
        Some(_) => {}
        None => return Err("the headless device skipped the frame".into()),
    }
    let frame = hardware.read_back()?;
    Ok(report(name, false, &software, &frame))
}

/// The whole run for one mission: the law scenes, then the frame scenes.
/// Returns whether every scene passed its tolerance.
/// **The filter this harness always uses**, whatever `MERCS_TEXTURE_FILTER`
/// says and whatever the client's default is.
///
/// The harness measures the hardware device against the software rasteriser's
/// **recovered laws**, and the software rasteriser has no filtered path at
/// all: a filtered hardware frame against an unfiltered software one measures
/// the filter, and every textured scene moves. Linear became the client's
/// default on 2026-09-09 and this is what keeps the comparison about the laws.
///
/// A run that wants the filter's own picture compared has to derive its own
/// tolerances first; the numbers for that are in
/// `docs/reverse-engineering/hardware-rendering.md`.
const PINNED_FILTER: TextureFilter = TextureFilter::Nearest;

pub fn run(
    client: &mut Client,
    session: &mut Session,
    recorder: &mut Recorder,
    mission: &str,
    held: ActionState,
    size: (u32, u32),
) -> bool {
    let mut reports = Vec::new();
    // The software device at its exact settings.
    client.exact_fill = true;
    client.radar.step = 1;

    println!("compare: the law scenes at {}x{}", LAW_SIZE.0, LAW_SIZE.1);
    let scenes = law_scenes();
    for law in LAWS {
        assert!(
            scenes.iter().any(|s| s.name == law.scene),
            "the law {:?} names a scene the harness does not run: {}",
            law.name,
            law.scene
        );
    }
    for scene in &scenes {
        let software = law_software(scene);
        match law_hardware(scene) {
            Ok(hardware) => {
                reports.push(report(scene.name.to_string(), true, &software, &hardware))
            }
            Err(reason) => {
                println!(
                    "compare: {} failed on the hardware device: {reason}",
                    scene.name
                );
                return false;
            }
        }
    }

    println!(
        "compare: the frame scenes on {mission} at {}x{}",
        size.0, size.1
    );
    let mut hardware = match Hardware::headless_filtered(size.0, size.1, PINNED_FILTER) {
        Ok(hardware) => hardware,
        Err(reason) => {
            println!("compare: no hardware device: {reason}");
            return false;
        }
    };
    hardware.upload_images(&client.world.images);
    let mut layer = Framebuffer::new(size.0, size.1);
    let scene = |name: &str,
                 client: &Client,
                 view: ViewMode,
                 hardware: &mut Hardware,
                 layer: &mut Framebuffer|
     -> Result<Report, String> {
        frame_scene(
            format!("{mission}-{name}"),
            client,
            view,
            hardware,
            layer,
            size,
        )
    };
    let mut push = |result: Result<Report, String>| -> bool {
        match result {
            Ok(report) => {
                reports.push(report);
                true
            }
            Err(reason) => {
                println!("compare: {reason}");
                false
            }
        }
    };

    // One second in, as the self-test's frames are.
    advance(client, session, recorder, held, 60, false);
    if !push(scene(
        "cockpit",
        client,
        ViewMode::Cockpit,
        &mut hardware,
        &mut layer,
    )) || !push(scene(
        "chase",
        client,
        ViewMode::Chase,
        &mut hardware,
        &mut layer,
    )) {
        return false;
    }
    let standing = client.sim.runtime.pilots[0].mech.pitch_degrees;
    client.sim.runtime.pilots[0].mech.pitch_degrees = 30.0;
    let pitched = scene(
        "pitched",
        client,
        ViewMode::Cockpit,
        &mut hardware,
        &mut layer,
    );
    client.sim.runtime.pilots[0].mech.pitch_degrees = standing;
    if !push(pitched) {
        return false;
    }
    // The map, which replaces the frame.
    let mode = client.radar_mode;
    client.radar_mode = 4;
    let map = scene("map", client, ViewMode::Cockpit, &mut hardware, &mut layer);
    client.radar_mode = mode;
    if !push(map) {
        return false;
    }
    // Every pane open, with a lock for the target pane.
    let panes = client.pane_modes;
    client.pane_modes = [3, 4, 5, 6, 7, 8, 8];
    if client.sim.runtime.pilots[0].lock.is_none() {
        client.sim.runtime.target_nearest_enemy(0);
    }
    // **A second into the mission every hostile may still be parked**, and a
    // parked actor carries the dormant bit the nearest-enemy key rejects.
    // Hold the first hostile as `TARGET_AT_RETICLE` holds a target, with the
    // latch set, so the pane has a target to draw.
    if client.sim.runtime.pilots[0].lock.is_none() {
        let player_group = client.sim.runtime.pilots[0].group;
        let hostile = client
            .runtime
            .ai
            .iter()
            .filter(|actor| actor.group != player_group && !actor.mech.destroyed)
            .find_map(|actor| {
                client
                    .runtime
                    .actor_handles
                    .get(actor.actor_index)
                    .copied()
                    .flatten()
            });
        if hostile.is_some() {
            client.sim.runtime.pilots[0].lock = hostile;
            client.sim.runtime.pilots[0].restriction_bypass = true;
        }
    }
    let open = scene(
        "panes",
        client,
        ViewMode::Cockpit,
        &mut hardware,
        &mut layer,
    );
    client.pane_modes = panes;
    if !push(open) {
        return false;
    }
    // Thirty seconds of chain fire: sprites, particles, glows and shadows.
    advance(client, session, recorder, held, 29 * 60, true);
    if !push(scene(
        "chain-cockpit",
        client,
        ViewMode::Cockpit,
        &mut hardware,
        &mut layer,
    )) || !push(scene(
        "chain-chase",
        client,
        ViewMode::Chase,
        &mut hardware,
        &mut layer,
    )) {
        return false;
    }
    // Under the nuke's flash: the palette jumped to the scripted nuke's
    // slot, the running fade stepped out first.
    if let Some(palette) = &mut client.palette {
        let mut steps = 0;
        while palette.fading() && steps < 100_000 {
            palette.frame(client.sim.runtime.tick, 1);
            steps += 1;
        }
        palette.fade_to(
            mercs_sim::mission_runtime::SCRIPTED_NUKE_PALETTE_SLOT,
            mercs_sim::mission_runtime::SCRIPTED_NUKE_TICKS,
            mercs_app::palette_flash::FadeMode::Instant,
            1,
        );
        palette.frame(client.sim.runtime.tick, 1);
    }
    client.refresh_palette_remap();
    if !push(scene(
        "flash-cockpit",
        client,
        ViewMode::Cockpit,
        &mut hardware,
        &mut layer,
    )) {
        return false;
    }

    let mut passed = true;
    for report in &reports {
        println!("{}", report.line());
        passed &= report.passed();
    }
    println!(
        "compare: {} scenes, {} past tolerance: {}",
        reports.len(),
        reports.iter().filter(|r| !r.passed()).count(),
        if passed { "ok" } else { "FAILED" }
    );
    passed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two identical frames measure nothing; one pixel sixteen levels off
    /// is one pixel over four and none over sixteen; a block far off is a
    /// region with its box.
    #[test]
    fn the_measure_counts_means_shares_and_the_largest_region() {
        let mut a = Framebuffer::new(10, 10);
        a.colour.fill([100, 100, 100, 255]);
        let mut b = a.clone();
        let m = measure(&a, &b);
        assert_eq!(
            (m.mean, m.over4, m.over16, m.largest, m.bounds),
            (0.0, 0.0, 0.0, 0, None)
        );
        b.colour[0] = [116, 100, 100, 255];
        let m = measure(&a, &b);
        assert!((m.over4 - 1.0).abs() < 1e-9);
        assert_eq!(m.over16, 0.0);
        for y in 2..5 {
            for x in 3..7 {
                b.colour[y * 10 + x] = [0, 0, 0, 255];
            }
        }
        let m = measure(&a, &b);
        assert_eq!(m.largest, 12);
        assert_eq!(m.bounds, Some((3, 2, 7, 5)));
        assert!((m.over16 - 12.0).abs() < 1e-9);
        assert!((m.mean - (12.0 * 300.0 + 16.0) / 300.0).abs() < 1e-9);
        assert_eq!(m.diff.colour[2 * 10 + 3], [255, 255, 0, 255]);
    }

    /// Every law names a scene the harness runs, and the default
    /// tolerances are the plan's initial expectations.
    #[test]
    fn every_law_has_its_scene_and_the_defaults_are_the_plans() {
        let scenes = law_scenes();
        for law in LAWS {
            assert!(scenes.iter().any(|s| s.name == law.scene), "{}", law.scene);
        }
        assert_eq!(tolerance_for("never", true), LAW_DEFAULT);
        assert_eq!(tolerance_for("never", false), FRAME_DEFAULT);
    }
}
