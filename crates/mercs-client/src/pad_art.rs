//! **The pad drawings on the Controls page**: the owner's two controller
//! drawings from the Phaethon project, read from their SVG paths and drawn as
//! egui strokes, with a callout for each control.
//!
//! Both files are stroke-only line art in a 750 × 750 box with no per-button
//! ids, so the callouts are anchor points measured on the drawings — the same
//! points Phaethon's controller map uses (`src/ui/controllerMap.ts`), taken
//! over rather than measured again. The drawings are front views, so the
//! triggers get their callouts from the top of the drawing, as Phaethon's do.
//!
//! **The path reader is small and complete for what it reads**: `M L H V C S
//! Q T A Z`, absolute and relative, with numbers run together as SVG allows
//! (`311.8.5` is `311.8` then `.5`) and packed arc flags. Curves and arcs are
//! flattened into polylines. See ADR 0034 for why this is not an SVG library.

use std::sync::OnceLock;

use crate::pad::PadKind;

/// One stroked polyline of a drawing, in the drawing's 750-unit space.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    pub points: Vec<[f32; 2]>,
    pub closed: bool,
    pub width: f32,
}

/// A parsed drawing.
#[derive(Debug, Clone, Default)]
pub struct Art {
    pub strokes: Vec<Stroke>,
}

const XBOX_SVG: &str = include_str!("../../../assets/controllers/xbox.svg");
const DUALSENSE_SVG: &str = include_str!("../../../assets/controllers/dualsense.svg");

/// The drawing for a kind of pad, parsed once.
pub fn art(kind: PadKind) -> &'static Art {
    static XBOX: OnceLock<Art> = OnceLock::new();
    static DUALSENSE: OnceLock<Art> = OnceLock::new();
    match kind {
        PadKind::Xbox => XBOX.get_or_init(|| parse_svg(XBOX_SVG)),
        PadKind::PlayStation => DUALSENSE.get_or_init(|| parse_svg(DUALSENSE_SVG)),
    }
}

/// Read every `<path>` of a document, with the stroke width it inherits from
/// the root and any group, into strokes.
#[must_use]
pub fn parse_svg(text: &str) -> Art {
    let mut widths: Vec<f32> = Vec::new();
    let mut strokes = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let Some(end) = rest[start..].find('>') else {
            break;
        };
        let tag = &rest[start + 1..start + end];
        rest = &rest[start + end + 1..];
        let inherited = widths.last().copied().unwrap_or(1.0);
        let own = attribute(tag, "stroke-width").and_then(|value| value.parse::<f32>().ok());
        if tag.starts_with("svg") || (tag.starts_with('g') && !tag.ends_with('/')) {
            widths.push(own.unwrap_or(inherited));
        } else if tag.starts_with("/g") || tag.starts_with("/svg") {
            widths.pop();
        } else if tag.starts_with("path")
            && let Some(data) = attribute(tag, "d")
        {
            let width = own.unwrap_or(inherited);
            for (points, closed) in parse_path(data) {
                if points.len() > 1 {
                    strokes.push(Stroke {
                        points,
                        closed,
                        width,
                    });
                }
            }
        }
    }
    Art { strokes }
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    let end = tag[at..].find('"')?;
    Some(&tag[at..at + end])
}

/// A cursor over path data, reading numbers and flags as SVG writes them.
struct Tokens<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Tokens<'_> {
    fn skip_separators(&mut self) {
        while self.at < self.bytes.len()
            && matches!(self.bytes[self.at], b' ' | b',' | b'\n' | b'\r' | b'\t')
        {
            self.at += 1;
        }
    }

    /// The next command letter, if one is next.
    fn command(&mut self) -> Option<u8> {
        self.skip_separators();
        let byte = *self.bytes.get(self.at)?;
        if byte.is_ascii_alphabetic() && byte != b'e' && byte != b'E' {
            self.at += 1;
            Some(byte)
        } else {
            None
        }
    }

    /// Whether a number is next.
    fn has_number(&mut self) -> bool {
        self.skip_separators();
        self.bytes
            .get(self.at)
            .is_some_and(|byte| byte.is_ascii_digit() || matches!(byte, b'-' | b'+' | b'.'))
    }

    fn number(&mut self) -> Option<f32> {
        self.skip_separators();
        let start = self.at;
        let bytes = self.bytes;
        let mut at = self.at;
        if at < bytes.len() && matches!(bytes[at], b'-' | b'+') {
            at += 1;
        }
        let mut dot = false;
        while at < bytes.len() {
            match bytes[at] {
                b'0'..=b'9' => at += 1,
                b'.' if !dot => {
                    dot = true;
                    at += 1;
                }
                b'e' | b'E' => {
                    at += 1;
                    if at < bytes.len() && matches!(bytes[at], b'-' | b'+') {
                        at += 1;
                    }
                    while at < bytes.len() && bytes[at].is_ascii_digit() {
                        at += 1;
                    }
                    break;
                }
                _ => break,
            }
        }
        if at == start {
            return None;
        }
        self.at = at;
        std::str::from_utf8(&bytes[start..at]).ok()?.parse().ok()
    }

    /// An arc flag: a single `0` or `1`, which SVG lets run into what follows.
    fn flag(&mut self) -> Option<bool> {
        self.skip_separators();
        let byte = *self.bytes.get(self.at)?;
        self.at += 1;
        match byte {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
}

/// Segments a curve is flattened into.
const CURVE_STEPS: usize = 12;

/// Parse path data into polylines, each with whether it was closed.
#[must_use]
pub fn parse_path(data: &str) -> Vec<(Vec<[f32; 2]>, bool)> {
    let mut tokens = Tokens {
        bytes: data.as_bytes(),
        at: 0,
    };
    let mut shapes: Vec<(Vec<[f32; 2]>, bool)> = Vec::new();
    let mut current: Vec<[f32; 2]> = Vec::new();
    let mut pen = [0.0f32; 2];
    let mut start = [0.0f32; 2];
    // The last control point, for `S` and `T`, and which kind it was.
    let mut last_cubic: Option<[f32; 2]> = None;
    let mut last_quad: Option<[f32; 2]> = None;
    let mut command = b'M';

    let finish = |current: &mut Vec<[f32; 2]>, shapes: &mut Vec<(Vec<[f32; 2]>, bool)>, closed| {
        if current.len() > 1 {
            shapes.push((std::mem::take(current), closed));
        } else {
            current.clear();
        }
    };

    loop {
        if let Some(next) = tokens.command() {
            command = next;
        } else if !tokens.has_number() {
            break;
        }
        let relative = command.is_ascii_lowercase();
        let origin = if relative { pen } else { [0.0, 0.0] };
        let point = |tokens: &mut Tokens<'_>| -> Option<[f32; 2]> {
            Some([tokens.number()? + origin[0], tokens.number()? + origin[1]])
        };
        match command.to_ascii_uppercase() {
            b'M' => {
                let Some(to) = point(&mut tokens) else { break };
                finish(&mut current, &mut shapes, false);
                pen = to;
                start = to;
                current.push(to);
                // Pairs after a move are lines.
                command = if relative { b'l' } else { b'L' };
                last_cubic = None;
                last_quad = None;
                continue;
            }
            b'Z' => {
                if let Some(first) = current.first().copied()
                    && current.last() != Some(&first)
                {
                    current.push(first);
                }
                finish(&mut current, &mut shapes, true);
                pen = start;
                current.push(pen);
                last_cubic = None;
                last_quad = None;
                // A number straight after `Z` has no command to repeat.
                if tokens.command().map(|next| command = next).is_none() && tokens.has_number() {
                    break;
                }
                continue;
            }
            b'L' => {
                let Some(to) = point(&mut tokens) else { break };
                current.push(to);
                pen = to;
                last_cubic = None;
                last_quad = None;
            }
            b'H' => {
                let Some(x) = tokens.number() else { break };
                pen = [x + origin[0], pen[1]];
                current.push(pen);
                last_cubic = None;
                last_quad = None;
            }
            b'V' => {
                let Some(y) = tokens.number() else { break };
                pen = [pen[0], y + origin[1]];
                current.push(pen);
                last_cubic = None;
                last_quad = None;
            }
            b'C' | b'S' => {
                let first = if command.eq_ignore_ascii_case(&b'C') {
                    let Some(first) = point(&mut tokens) else {
                        break;
                    };
                    first
                } else {
                    last_cubic.map_or(pen, |control| {
                        [2.0 * pen[0] - control[0], 2.0 * pen[1] - control[1]]
                    })
                };
                let (Some(second), Some(to)) = (point(&mut tokens), point(&mut tokens)) else {
                    break;
                };
                for step in 1..=CURVE_STEPS {
                    let t = step as f32 / CURVE_STEPS as f32;
                    let u = 1.0 - t;
                    let at = |axis: usize| {
                        u * u * u * pen[axis]
                            + 3.0 * u * u * t * first[axis]
                            + 3.0 * u * t * t * second[axis]
                            + t * t * t * to[axis]
                    };
                    current.push([at(0), at(1)]);
                }
                pen = to;
                last_cubic = Some(second);
                last_quad = None;
            }
            b'Q' | b'T' => {
                let control = if command.eq_ignore_ascii_case(&b'Q') {
                    let Some(control) = point(&mut tokens) else {
                        break;
                    };
                    control
                } else {
                    last_quad.map_or(pen, |control| {
                        [2.0 * pen[0] - control[0], 2.0 * pen[1] - control[1]]
                    })
                };
                let Some(to) = point(&mut tokens) else { break };
                for step in 1..=CURVE_STEPS {
                    let t = step as f32 / CURVE_STEPS as f32;
                    let u = 1.0 - t;
                    let at = |axis: usize| {
                        u * u * pen[axis] + 2.0 * u * t * control[axis] + t * t * to[axis]
                    };
                    current.push([at(0), at(1)]);
                }
                pen = to;
                last_quad = Some(control);
                last_cubic = None;
            }
            b'A' => {
                let (Some(rx), Some(ry), Some(rotation)) =
                    (tokens.number(), tokens.number(), tokens.number())
                else {
                    break;
                };
                let (Some(large), Some(sweep)) = (tokens.flag(), tokens.flag()) else {
                    break;
                };
                let Some(to) = point(&mut tokens) else { break };
                arc(&mut current, pen, [rx, ry], rotation, large, sweep, to);
                pen = to;
                last_cubic = None;
                last_quad = None;
            }
            _ => break,
        }
    }
    finish(&mut current, &mut shapes, false);
    shapes
}

/// An elliptical arc from `from` to `to`, flattened onto `out` — the SVG
/// specification's endpoint-to-centre conversion (appendix F.6.5).
fn arc(
    out: &mut Vec<[f32; 2]>,
    from: [f32; 2],
    radii: [f32; 2],
    rotation_degrees: f32,
    large: bool,
    sweep: bool,
    to: [f32; 2],
) {
    let (mut rx, mut ry) = (radii[0].abs(), radii[1].abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        out.push(to);
        return;
    }
    let (sin, cos) = rotation_degrees.to_radians().sin_cos();
    let dx = (from[0] - to[0]) / 2.0;
    let dy = (from[1] - to[1]) / 2.0;
    let x1 = cos * dx + sin * dy;
    let y1 = -sin * dx + cos * dy;
    // Radii too small to reach are scaled up until they do.
    let scale = (x1 * x1) / (rx * rx) + (y1 * y1) / (ry * ry);
    if scale > 1.0 {
        rx *= scale.sqrt();
        ry *= scale.sqrt();
    }
    let numerator = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let denominator = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut factor = if denominator > 0.0 {
        (numerator / denominator).sqrt()
    } else {
        0.0
    };
    if large == sweep {
        factor = -factor;
    }
    let cx1 = factor * rx * y1 / ry;
    let cy1 = -factor * ry * x1 / rx;
    let cx = cos * cx1 - sin * cy1 + (from[0] + to[0]) / 2.0;
    let cy = sin * cx1 + cos * cy1 + (from[1] + to[1]) / 2.0;
    let angle = |ux: f32, uy: f32| uy.atan2(ux);
    let theta = angle((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut delta = angle((-x1 - cx1) / rx, (-y1 - cy1) / ry) - theta;
    let tau = std::f32::consts::TAU;
    if sweep && delta < 0.0 {
        delta += tau;
    } else if !sweep && delta > 0.0 {
        delta -= tau;
    }
    let steps = ((delta.abs() / tau) * 48.0).ceil().max(4.0) as usize;
    for step in 1..steps {
        let t = theta + delta * step as f32 / steps as f32;
        let (s, c) = t.sin_cos();
        out.push([
            cos * rx * c - sin * ry * s + cx,
            sin * rx * c + cos * ry * s + cy,
        ]);
    }
    // The end is the endpoint itself, not the circle's rounding of it.
    out.push(to);
}

/// Where a callout's label sits.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Side {
    /// In the column left of the drawing, at this height.
    Left(f32),
    /// In the column right of the drawing, at this height.
    Right(f32),
    /// Below the drawing, at this point.
    Below(f32, f32),
}

/// The controls a callout names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spot {
    LeftTrigger,
    LeftBumper,
    LeftStick,
    DPad,
    View,
    RightTrigger,
    RightBumper,
    Face,
    RightStick,
    Menu,
}

/// A callout: the point on the drawing it leads from, and where its label
/// goes. Taken from Phaethon's `CALLOUTS` table, per pad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Callout {
    pub spot: Spot,
    pub anchor: [f32; 2],
    pub side: Side,
}

const fn callout(spot: Spot, x: f32, y: f32, side: Side) -> Callout {
    Callout {
        spot,
        anchor: [x, y],
        side,
    }
}

/// The callouts for a kind of pad.
#[must_use]
pub const fn callouts(kind: PadKind) -> [Callout; 10] {
    match kind {
        PadKind::Xbox => [
            callout(Spot::LeftTrigger, 268.0, 205.0, Side::Left(96.0)),
            callout(Spot::LeftBumper, 300.0, 215.0, Side::Left(158.0)),
            callout(Spot::LeftStick, 245.0, 310.0, Side::Left(318.0)),
            callout(Spot::DPad, 307.0, 396.0, Side::Left(492.0)),
            callout(Spot::View, 335.0, 313.0, Side::Below(150.0, 648.0)),
            callout(Spot::RightTrigger, 478.0, 205.0, Side::Right(96.0)),
            callout(Spot::RightBumper, 445.0, 215.0, Side::Right(158.0)),
            callout(Spot::Face, 512.0, 312.0, Side::Right(300.0)),
            callout(Spot::RightStick, 447.0, 393.0, Side::Right(492.0)),
            callout(Spot::Menu, 408.0, 310.0, Side::Below(560.0, 648.0)),
        ],
        PadKind::PlayStation => [
            callout(Spot::LeftTrigger, 190.0, 196.0, Side::Left(96.0)),
            callout(Spot::LeftBumper, 218.0, 203.0, Side::Left(158.0)),
            callout(Spot::DPad, 200.0, 288.0, Side::Left(300.0)),
            callout(Spot::LeftStick, 287.0, 375.0, Side::Left(492.0)),
            callout(Spot::View, 268.0, 240.0, Side::Below(150.0, 648.0)),
            callout(Spot::RightTrigger, 560.0, 196.0, Side::Right(96.0)),
            callout(Spot::RightBumper, 535.0, 203.0, Side::Right(158.0)),
            callout(Spot::Face, 545.0, 300.0, Side::Right(300.0)),
            callout(Spot::RightStick, 462.0, 375.0, Side::Right(492.0)),
            callout(Spot::Menu, 505.0, 238.0, Side::Below(560.0, 648.0)),
        ],
    }
}

/// The diagram's whole box, drawing and labels, in the drawing's units:
/// Phaethon's widened view box, `-250 12 1250 688`, widened again by 60
/// each side for this page's longer labels.
pub const DIAGRAM_MIN: [f32; 2] = [-310.0, 12.0];
pub const DIAGRAM_SIZE: [f32; 2] = [1370.0, 688.0];
/// The label columns' inner edges.
pub const LEFT_COLUMN: f32 = -34.0;
pub const RIGHT_COLUMN: f32 = 784.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The drawings' own box.
    const ART_SIZE: f32 = 750.0;

    fn bounds(art: &Art) -> ([f32; 2], [f32; 2]) {
        let mut low = [f32::MAX; 2];
        let mut high = [f32::MIN; 2];
        for point in art.strokes.iter().flat_map(|stroke| &stroke.points) {
            for axis in 0..2 {
                low[axis] = low[axis].min(point[axis]);
                high[axis] = high[axis].max(point[axis]);
            }
        }
        (low, high)
    }

    #[test]
    fn numbers_run_together_as_svg_writes_them() {
        let shapes = parse_path("m205.6 311.8.5 7.1-1 2");
        assert_eq!(shapes.len(), 1);
        let points = &shapes[0].0;
        assert_eq!(points[0], [205.6, 311.8]);
        assert!((points[1][0] - 206.1).abs() < 1e-3 && (points[1][1] - 318.9).abs() < 1e-3);
        assert!((points[2][0] - 205.1).abs() < 1e-3 && (points[2][1] - 320.9).abs() < 1e-3);
    }

    #[test]
    fn a_closed_square_closes_on_its_start() {
        let shapes = parse_path("M10 10h20v20h-20z");
        assert_eq!(shapes.len(), 1);
        let (points, closed) = &shapes[0];
        assert!(*closed);
        assert_eq!(points.first(), points.last());
        assert_eq!(points.len(), 5);
    }

    #[test]
    fn a_full_circle_of_two_arcs_stays_on_its_circle() {
        // The DualSense's own left stick: two half arcs of radius 36.5.
        let shapes = parse_path("M322.3 375.6a36.5 36.5 0 1 0-73 0 36.5 36.5 0 0 0 73 0");
        let centre = [285.8, 375.6];
        for point in &shapes[0].0 {
            let r = (point[0] - centre[0]).hypot(point[1] - centre[1]);
            assert!((r - 36.5).abs() < 0.05, "{point:?} is {r} from the centre");
        }
    }

    #[test]
    fn packed_arc_flags_read() {
        let packed = parse_path("M0 0a5 5 0 0110 0");
        let spaced = parse_path("M0 0a5 5 0 0 1 10 0");
        assert_eq!(packed, spaced);
        assert_eq!(packed[0].0.last(), Some(&[10.0, 0.0]));
    }

    #[test]
    fn both_drawings_read_whole_and_inside_their_box() {
        for kind in [PadKind::Xbox, PadKind::PlayStation] {
            let art = art(kind);
            assert!(
                art.strokes.len() >= 8,
                "{kind:?}: {} strokes",
                art.strokes.len()
            );
            let (low, high) = bounds(art);
            for axis in 0..2 {
                assert!(
                    low[axis] >= 0.0 && high[axis] <= ART_SIZE,
                    "{kind:?}: {low:?}..{high:?}"
                );
            }
            // A controller is wider than it is tall, and fills most of the box.
            assert!(high[0] - low[0] > 500.0, "{kind:?}: {low:?}..{high:?}");
            assert!(art.strokes.iter().all(|stroke| stroke.width > 0.0));
        }
    }

    #[test]
    fn each_pad_has_one_callout_per_spot() {
        for kind in [PadKind::Xbox, PadKind::PlayStation] {
            let spots: std::collections::HashSet<_> =
                callouts(kind).iter().map(|callout| callout.spot).collect();
            assert_eq!(spots.len(), 10);
        }
    }
}
