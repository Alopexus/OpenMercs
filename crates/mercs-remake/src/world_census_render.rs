//! The census's pictures: a contact render per block and an overview per
//! scene, both in **flat albedo** — every image at full intensity, no light —
//! so a render shows which image a face binds and nothing else
//! (`draw-the-map-flat-first`).
//!
//! **A block** is drawn in its own axes at its representative placement's
//! build scale, unrotated and untranslated, from one fixed camera for every
//! block: an orthographic three-quarter view on the left and a plan view on
//! the right (the model's `-z` toward the top). Each panel is framed to the
//! block, so the label carries the size. A face that binds no image is drawn
//! in [`FLAT_FACE`], and silhouettes and creases are outlined so a box
//! with one image on every side still reads as a box.
//!
//! **A scene** is drawn from above, three panels: the whole world as it
//! stands at load, textured; the play area, textured; and the play area with
//! each placement in its group's colour (`Role::colour`). The play area is
//! the box round the middle nine tenths of the placements smaller than a
//! kilometre, padded; a scene with none uses the whole world. Destroyed
//! forms, stubs, hidden placements and the backdrop are left out: they are
//! not standing at load.
//!
//! Every position is re-centred in `f64` before it becomes an `f32`, because a
//! sheet can reach half a million units from the origin
//! (`never-subtract-world-points`).

use mercs_assets::face_images::ImageBindings;
use mercs_assets::mesh::{MeshFace, MeshVertex};
use mercs_assets::scene::{DEFAULT_BIAS, scaled_vertex};
use mercs_render::math::{Mat4, Vec3};
use mercs_render::overlay::{GLYPH_HEIGHT, GLYPH_WIDTH, Overlay, Rect};
use mercs_render::raster::{self, Face, Framebuffer, Lighting, MAX_FACE_CORNERS};
use mercs_render::texture::Texture;

use crate::world_census::{BlockEntry, Extent, Role, SceneWorld, UNITS_PER_METRE};

/// Behind everything: light and neutral, as the turnaround's.
pub const BACKGROUND: [u8; 4] = [228, 228, 228, 255];
/// A face that binds no image.
pub const FLAT_FACE: [u8; 3] = [150, 150, 158];
/// Outlines and label text.
const INK: [u8; 4] = [20, 20, 24, 255];
const LABEL_BACKGROUND: [u8; 4] = [250, 250, 250, 255];
/// Label glyphs are drawn at this multiple of the 3×5 font.
const LABEL_SCALE: i32 = 2;
const LABEL_LINES: i32 = 4;
/// Drawn at this multiple and box-filtered down.
const SUPERSAMPLE: u32 = 2;

/// The block camera: from the model's centre toward the eye. The same for
/// every block, which is what makes two renders comparable.
pub const THREE_QUARTER: [f64; 3] = [0.62, 0.5, 0.6];

/// The decoded images of one scene, indexed by binding slot.
pub struct SceneImages {
    pub images: Vec<Texture>,
    pub index: Vec<Option<usize>>,
}

impl SceneImages {
    #[must_use]
    pub fn new(bindings: &ImageBindings) -> Self {
        let mut images = Vec::new();
        let mut index = vec![None; bindings.images().len()];
        for (slot, bound) in bindings.images().iter().enumerate() {
            if let Some(texture) = Texture::from_decoded(&bound.decoded) {
                index[slot] = Some(images.len());
                images.push(texture);
            }
        }
        Self { images, index }
    }
}

/// One mesh face as a submitted one, its corners moved by `place` and its
/// image resolved through `bindings`. `None` for a face with a corner out of
/// range or fewer than three corners, which the world assembler drops too.
pub fn submitted(
    face: &MeshFace,
    vertices: &[MeshVertex],
    bindings: &ImageBindings,
    images: &SceneImages,
    albedo: [u8; 3],
    place: impl Fn(&MeshVertex) -> [f64; 3],
    centre: [f64; 3],
) -> Option<Face> {
    let mut out = Face {
        positions: [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS],
        texels: [[0.0; 2]; MAX_FACE_CORNERS],
        corners: face.corners.min(MAX_FACE_CORNERS),
        albedo,
        image: bindings
            .resolve(face.surface_word)
            .ok()
            .and_then(|slot| images.index.get(slot).copied().flatten()),
        channel: face.biased_channel,
        texels_normalised: false,
        ground_light: false,
        depth_offset_steps: 0.0,
        damage_level: 0,
        outline: None,
        normal_corners: face.normal_corners,
        palette_word: None,
    };
    for (corner, index) in face.live_indices().iter().take(out.corners).enumerate() {
        let vertex = vertices.get(*index as usize)?;
        let [x, y, z] = place(vertex);
        out.positions[corner] = Vec3::new(
            (x - centre[0]) as f32,
            (y - centre[1]) as f32,
            (z - centre[2]) as f32,
        );
        out.texels[corner] = [f32::from(vertex.texel_u), f32::from(vertex.texel_v)];
    }
    (out.corners >= 3).then_some(out)
}

fn normalised(v: [f64; 3]) -> [f64; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2])
        .sqrt()
        .max(f64::MIN_POSITIVE);
    v.map(|c| c / length)
}

fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// An orthographic camera looking along `-toward`, framed so every point
/// (already relative to the frame's centre) lands inside a square panel
/// with a margin. Returns the view-projection and the units one panel side
/// spans.
#[must_use]
pub fn framing(points: &[[f64; 3]], toward: [f64; 3], up: [f64; 3]) -> (Mat4, f64) {
    let toward = normalised(toward);
    let forward = toward.map(|c| -c);
    let right = normalised(cross(forward, up));
    let true_up = cross(right, forward);
    let mut half = 1.0f64;
    let mut radius = 1.0f64;
    let mut low = [f64::MAX; 2];
    let mut high = [f64::MIN; 2];
    for point in points {
        let (r, u) = (dot(*point, right), dot(*point, true_up));
        low = [low[0].min(r), low[1].min(u)];
        high = [high[0].max(r), high[1].max(u)];
        radius = radius.max(dot(*point, *point).sqrt());
    }
    // The panel's centre in the view plane, so an off-centre silhouette
    // is centred on screen.
    let offset = if points.is_empty() {
        [0.0, 0.0]
    } else {
        half = half
            .max((high[0] - low[0]) * 0.5)
            .max((high[1] - low[1]) * 0.5);
        [(high[0] + low[0]) * 0.5, (high[1] + low[1]) * 0.5]
    };
    let half = half * 1.08;
    let centre = [
        right[0] * offset[0] + true_up[0] * offset[1],
        right[1] * offset[0] + true_up[1] * offset[1],
        right[2] * offset[0] + true_up[2] * offset[1],
    ];
    let distance = radius * 2.0;
    let eye = Vec3::new(
        (centre[0] + toward[0] * distance) as f32,
        (centre[1] + toward[1] * distance) as f32,
        (centre[2] + toward[2] * distance) as f32,
    );
    let view = Mat4::look_along(
        eye,
        Vec3::new(forward[0] as f32, forward[1] as f32, forward[2] as f32),
        Vec3::new(up[0] as f32, up[1] as f32, up[2] as f32),
    );
    let projection = Mat4::orthographic(
        half as f32,
        half as f32,
        (radius * 0.5) as f32,
        (radius * 3.5) as f32,
    );
    (projection.multiply(view), half * 2.0)
}

/// Draw `faces` into a square panel in flat albedo, outlined if asked, and
/// filter it down to `panel` pixels.
#[must_use]
pub fn draw_panel(
    faces: &[Face],
    images: &[Texture],
    mvp: Mat4,
    panel: u32,
    supersample: u32,
    outlined: bool,
) -> Vec<[u8; 4]> {
    let size = panel * supersample;
    let mut frame = Framebuffer::new(size, size);
    frame.clear(BACKGROUND);
    raster::draw_faces(
        &mut frame,
        mvp,
        faces,
        Lighting {
            ambient: 1.0,
            directional: 0.0,
            ..Lighting::default()
        },
        images,
    );
    if outlined {
        outline(&mut frame, supersample);
    }
    downsample(&frame.colour, size, supersample)
}

/// Darken the silhouette and the creases, `width` pixels wide.
///
/// **A crease is where the depth bends, not where it changes.** In an
/// orthographic view a plane's depth is linear across the screen, so its
/// second difference is zero however steep the plane is; it is large only
/// where two surfaces meet or one passes in front of another. Testing the
/// first difference instead darkened every steep wall seen from above.
fn outline(frame: &mut Framebuffer, width: u32) {
    let (w, h) = (frame.width as usize, frame.height as usize);
    let depth = &frame.depth;
    let covered = |x: usize, y: usize| depth[y * w + x].is_finite();
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for &d in depth.iter().filter(|d| d.is_finite()) {
        low = low.min(d);
        high = high.max(d);
    }
    let threshold = ((high - low) * 0.004).max(1e-6);
    let mut edge = vec![false; w * h];
    for y in 0..h {
        for x in 0..w {
            if !covered(x, y) {
                continue;
            }
            let silhouette = x == 0
                || y == 0
                || x + 1 == w
                || y + 1 == h
                || !covered(x - 1, y)
                || !covered(x + 1, y)
                || !covered(x, y - 1)
                || !covered(x, y + 1);
            let bend = |a: usize, b: usize| (depth[a] + depth[b] - 2.0 * depth[y * w + x]).abs();
            edge[y * w + x] = silhouette
                || bend(y * w + x - 1, y * w + x + 1) > threshold
                || bend((y - 1) * w + x, (y + 1) * w + x) > threshold;
        }
    }
    // Widened to `width` so it survives the filter down.
    let reach = width.saturating_sub(1) as usize;
    let mut wide = edge.clone();
    if reach > 0 {
        for y in 0..h {
            for x in 0..w {
                if !edge[y * w + x] {
                    continue;
                }
                for ny in y.saturating_sub(reach)..=(y + reach).min(h - 1) {
                    for nx in x.saturating_sub(reach)..=(x + reach).min(w - 1) {
                        if covered(nx, ny) {
                            wide[ny * w + nx] = true;
                        }
                    }
                }
            }
        }
    }
    for (pixel, is_edge) in frame.colour.iter_mut().zip(wide) {
        if is_edge {
            *pixel = [
                pixel[0] / 4 + INK[0],
                pixel[1] / 4 + INK[1],
                pixel[2] / 4 + INK[2],
                255,
            ];
        }
    }
}

#[must_use]
pub fn downsample(pixels: &[[u8; 4]], size: u32, factor: u32) -> Vec<[u8; 4]> {
    if factor <= 1 {
        return pixels.to_vec();
    }
    let out = size / factor;
    let mut result = Vec::with_capacity((out * out) as usize);
    for y in 0..out {
        for x in 0..out {
            let mut sum = [0u32; 4];
            for dy in 0..factor {
                for dx in 0..factor {
                    let pixel = pixels[((y * factor + dy) * size + x * factor + dx) as usize];
                    for channel in 0..4 {
                        sum[channel] += u32::from(pixel[channel]);
                    }
                }
            }
            let count = factor * factor;
            result.push(sum.map(|total| ((total + count / 2) / count) as u8));
        }
    }
    result
}

/// Write `text` with the overlay font, drawing `_` (which the font lacks) as
/// a low bar so archive names read as they are spelled.
fn label_text(overlay: &mut Overlay, x: i32, y: i32, text: &str) {
    let advance = (GLYPH_WIDTH as i32 + 1) * LABEL_SCALE;
    let mut pen = x;
    for character in text.chars() {
        if character == '_' {
            overlay.fill_rect(
                Rect::new(
                    pen,
                    y + (GLYPH_HEIGHT as i32 - 1) * LABEL_SCALE,
                    GLYPH_WIDTH as i32 * LABEL_SCALE,
                    LABEL_SCALE,
                ),
                INK,
            );
        } else {
            overlay.text(pen, y, LABEL_SCALE, &character.to_string(), INK);
        }
        pen += advance;
    }
}

/// Height of a label strip of `lines` lines.
#[must_use]
pub fn label_height(lines: i32) -> u32 {
    (lines * (GLYPH_HEIGHT as i32 + 3) * LABEL_SCALE + 2 * LABEL_SCALE) as u32
}

/// A sheet: a label strip of `lines` over `panels` laid side by side.
#[must_use]
pub fn sheet(panels: &[Vec<[u8; 4]>], panel: u32, lines: &[String]) -> (u32, u32, Vec<[u8; 4]>) {
    let strip = label_height(lines.len() as i32);
    let width = panel * panels.len() as u32;
    let height = strip + panel;
    let mut frame = Framebuffer::new(width, height);
    frame.clear(LABEL_BACKGROUND);
    for (index, pixels) in panels.iter().enumerate() {
        for y in 0..panel {
            let from = (y * panel) as usize;
            let to = ((strip + y) * width + index as u32 * panel) as usize;
            frame.colour[to..to + panel as usize]
                .copy_from_slice(&pixels[from..from + panel as usize]);
        }
    }
    let mut overlay = Overlay::new(&mut frame);
    for (line, text) in lines.iter().enumerate() {
        label_text(
            &mut overlay,
            2 * LABEL_SCALE,
            2 * LABEL_SCALE + line as i32 * (GLYPH_HEIGHT as i32 + 3) * LABEL_SCALE,
            text,
        );
    }
    for index in 1..panels.len() as i32 {
        overlay.fill_rect(
            Rect::new(index * panel as i32, strip as i32, 1, panel as i32),
            INK,
        );
    }
    (width, height, frame.colour)
}

fn metres(units: f64) -> String {
    let m = units / UNITS_PER_METRE;
    if m >= 10_000.0 {
        format!("{:.1} km", m / 1000.0)
    } else if m >= 100.0 {
        format!("{m:.0} m")
    } else {
        format!("{m:.1} m")
    }
}

fn size_text(extent: Option<Extent>) -> String {
    extent.map_or_else(
        || "-".to_owned(),
        |extent| {
            let [x, y, z] = std::array::from_fn(|axis| extent.max[axis] - extent.min[axis]);
            format!("{} x {} x {}", metres(x), metres(y), metres(z))
        },
    )
}

/// One block's contact sheet. `None` when its geometry draws nothing.
#[must_use]
pub fn block_sheet(
    block: &BlockEntry,
    rank: Option<usize>,
    mesh: &mercs_assets::mesh::Mesh,
    bindings: &ImageBindings,
    images: &SceneImages,
    panel: u32,
) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    let scale = block
        .representative
        .as_ref()
        .map_or([1, 1, 1], |r| r.1)
        .map(|axis| axis as f32);
    let place = |v: &MeshVertex| {
        let s = scaled_vertex(*v, scale, DEFAULT_BIAS);
        [f64::from(s.x), f64::from(s.y), f64::from(s.z)]
    };
    let mut points = Vec::new();
    for block in mesh.drawn_blocks(0.0) {
        points.extend(block.vertices.iter().map(place));
    }
    let extent = Extent::of(points.iter().copied())?;
    let centre: [f64; 3] = std::array::from_fn(|axis| (extent.min[axis] + extent.max[axis]) * 0.5);
    let relative: Vec<[f64; 3]> = points
        .iter()
        .map(|p| [p[0] - centre[0], p[1] - centre[1], p[2] - centre[2]])
        .collect();
    let mut faces = Vec::new();
    for drawn in mesh.drawn_blocks(0.0) {
        for face in &drawn.faces {
            if let Some(face) = submitted(
                face,
                &drawn.vertices,
                bindings,
                images,
                FLAT_FACE,
                place,
                centre,
            ) {
                faces.push(face);
            }
        }
    }
    if faces.is_empty() {
        return None;
    }
    let (three_quarter, across_a) = framing(&relative, THREE_QUARTER, [0.0, 1.0, 0.0]);
    let (top, across_b) = framing(&relative, [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]);
    let panels = [
        draw_panel(
            &faces,
            &images.images,
            three_quarter,
            panel,
            SUPERSAMPLE,
            true,
        ),
        draw_panel(&faces, &images.images, top, panel, SUPERSAMPLE, true),
    ];
    let (scene, scale) = block
        .representative
        .clone()
        .unwrap_or_else(|| ("-".to_owned(), [1, 1, 1]));
    let kinds = block
        .kinds
        .iter()
        .map(|(kind, count)| format!("{kind}:{count}"))
        .collect::<Vec<_>>()
        .join(" ");
    let lines = vec![
        format!(
            "{}  -  {}  -  id {}{}",
            block.name,
            block.role().as_str(),
            block.geometry_id,
            rank.map_or_else(String::new, |r| format!("  -  rank {r}"))
        ),
        format!(
            "tris {}  faces {}  -  size {}  -  largest placed {} across",
            block.triangles,
            block.faces,
            size_text(Some(extent)),
            block.largest.map_or_else(
                || "-".to_owned(),
                |e| metres(e.across_metres() * UNITS_PER_METRE)
            ),
        ),
        format!(
            "scenes {}  instances {}  -  collision {}  -  kinds {}",
            block.scenes.len(),
            block.instances,
            block.collision(),
            kinds
        ),
        format!(
            "images {}  flat faces {}  -  {} at scale {}/{}/{}  -  views {} / {}  across",
            block.images.len(),
            block.untextured_faces + block.unbound_faces,
            scene,
            scale[0],
            scale[1],
            scale[2],
            metres(across_a),
            metres(across_b),
        ),
    ];
    debug_assert_eq!(lines.len() as i32, LABEL_LINES);
    Some(sheet(&panels, panel, &lines))
}

/// Whether a role is standing at load, and so drawn on the overview.
fn standing(role: Role) -> bool {
    !matches!(
        role,
        Role::Destroyed | Role::Stub | Role::Hidden | Role::Backdrop
    )
}

/// The box an overview's play-area panels frame. See the module note.
#[must_use]
pub fn play_area(placed: &[(Role, Extent)]) -> Option<Extent> {
    let small: Vec<[f64; 3]> = placed
        .iter()
        .filter(|(_, e)| e.across_metres() < 1000.0)
        .map(|(_, e)| std::array::from_fn(|axis| (e.min[axis] + e.max[axis]) * 0.5))
        .collect();
    if small.is_empty() {
        return Extent::of(placed.iter().flat_map(|(_, e)| [e.min, e.max]));
    }
    let percentile = |axis: usize, fraction: f64| {
        let mut values: Vec<f64> = small.iter().map(|p| p[axis]).collect();
        values.sort_by(f64::total_cmp);
        values[((values.len() - 1) as f64 * fraction).round() as usize]
    };
    let mut extent = Extent {
        min: [percentile(0, 0.05), 0.0, percentile(2, 0.05)],
        max: [percentile(0, 0.95), 0.0, percentile(2, 0.95)],
    };
    // Padded by a quarter, and never less than a kilometre square.
    for axis in [0, 2] {
        let middle = (extent.min[axis] + extent.max[axis]) * 0.5;
        let half = ((extent.max[axis] - extent.min[axis]) * 0.625).max(500.0 * UNITS_PER_METRE);
        extent.min[axis] = middle - half;
        extent.max[axis] = middle + half;
    }
    Some(extent)
}

/// A scene's overview sheet.
#[must_use]
pub fn scene_sheet(
    world: &SceneWorld,
    images: &SceneImages,
    panel: u32,
) -> Option<(u32, u32, Vec<[u8; 4]>)> {
    let placed: Vec<(Role, Extent)> = world
        .instances
        .iter()
        .filter(|(_, role, _)| standing(*role))
        .filter_map(|(_, role, instance)| {
            Extent::of(
                instance
                    .vertices
                    .iter()
                    .map(|v| [f64::from(v.x), f64::from(v.y), f64::from(v.z)]),
            )
            .map(|e| (*role, e))
        })
        .collect();
    let whole = Extent::of(placed.iter().flat_map(|(_, e)| [e.min, e.max]))?;
    let play = play_area(&placed).unwrap_or(whole);
    let draw = |frame: Extent, by_role: bool| {
        let centre: [f64; 3] =
            std::array::from_fn(|axis| (frame.min[axis] + frame.max[axis]) * 0.5);
        let mut faces = Vec::new();
        for (_, role, instance) in &world.instances {
            if !standing(*role) {
                continue;
            }
            for face in &instance.faces {
                if let Some(mut face) = submitted(
                    face,
                    &instance.vertices,
                    &world.bindings,
                    images,
                    FLAT_FACE,
                    |v| [f64::from(v.x), f64::from(v.y), f64::from(v.z)],
                    centre,
                ) {
                    if by_role {
                        face.image = None;
                        face.albedo = role.colour();
                    }
                    faces.push(face);
                }
            }
        }
        // Framed by the frame's horizontal box, not by the faces: a sheet
        // reaching far outside the play area must not widen it.
        let half_x = (frame.max[0] - frame.min[0]) * 0.5;
        let half_z = (frame.max[2] - frame.min[2]) * 0.5;
        let (mvp, across) = overview_framing(half_x, half_z, &world.instances, centre);
        (
            draw_panel(&faces, &images.images, mvp, panel, 1, false),
            across,
        )
    };
    let (whole_panel, whole_across) = draw(whole, false);
    let (play_panel, play_across) = draw(play, false);
    let (role_panel, _) = draw(play, true);
    let mut counts = std::collections::BTreeMap::<Role, (usize, usize)>::new();
    for (_, role, instance) in &world.instances {
        let entry = counts.entry(*role).or_default();
        entry.0 += 1;
        entry.1 += instance.triangles.len();
    }
    let census = counts
        .iter()
        .map(|(role, (n, t))| format!("{} {n} ({t} tris)", role.as_str()))
        .collect::<Vec<_>>()
        .join("  ");
    let legend = [
        Role::TerrainSheet,
        Role::Structure,
        Role::FaceSet,
        Role::Decoration,
    ]
    .map(|role| role.as_str())
    .join(" / ");
    let lines = vec![
        format!(
            "{}  -  plan views, -z toward the top  -  whole {} across / play area {} across",
            world.scene,
            metres(whole_across),
            metres(play_across)
        ),
        census,
        format!("right panel colours: {legend}  as green / red / blue / yellow"),
        "standing at load only: destroyed forms, stubs, hidden and the backdrop left out"
            .to_owned(),
    ];
    Some(sheet(&[whole_panel, play_panel, role_panel], panel, &lines))
}

/// A plan-view camera over a `half_x` by `half_z` box about the frame's
/// centre, with the depth range wide enough for every instance in the scene.
fn overview_framing(
    half_x: f64,
    half_z: f64,
    instances: &[(i16, Role, mercs_assets::scene::SceneInstance)],
    centre: [f64; 3],
) -> (Mat4, f64) {
    let (mut low, mut high) = (0.0f64, 0.0f64);
    for (_, _, instance) in instances {
        for v in &instance.vertices {
            low = low.min(f64::from(v.y) - centre[1]);
            high = high.max(f64::from(v.y) - centre[1]);
        }
    }
    let half = half_x.max(half_z).max(1.0) * 1.02;
    let margin = (high - low).max(100.0);
    let eye = Vec3::new(0.0, (high + margin) as f32, 0.0);
    let view = Mat4::look_along(eye, Vec3::new(0.0, -1.0, 0.0), Vec3::new(0.0, 0.0, -1.0));
    let projection = Mat4::orthographic(
        half as f32,
        half as f32,
        (margin * 0.5) as f32,
        (high - low + margin * 1.5) as f32,
    );
    (projection.multiply(view), half * 2.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every point the framing is given lands inside the panel and inside
    /// the depth range, from both of the block camera's directions.
    #[test]
    fn the_framing_holds_every_point() {
        let points = [
            [-50.0, -2.0, -900.0],
            [70.0, 30.0, 400.0],
            [0.0, 0.0, 0.0],
            [10.0, -40.0, 5.0],
        ];
        for (toward, up) in [
            (THREE_QUARTER, [0.0, 1.0, 0.0]),
            ([0.0, 1.0, 0.0], [0.0, 0.0, -1.0]),
        ] {
            let (mvp, across) = framing(&points, toward, up);
            assert!(across > 0.0);
            for p in points {
                let [x, y, z, w] =
                    mvp.transform_point(Vec3::new(p[0] as f32, p[1] as f32, p[2] as f32));
                let (x, y, z) = (x / w, y / w, z / w);
                assert!(
                    x.abs() <= 1.0 && y.abs() <= 1.0 && (-1.0..=1.0).contains(&z),
                    "{p:?} fell outside: {x} {y} {z}"
                );
            }
        }
    }

    /// The plan camera holds the box it is given and every height in the
    /// scene.
    #[test]
    fn the_plan_camera_holds_its_box_and_every_height() {
        let (mvp, across) = overview_framing(500.0, 200.0, &[], [0.0, 0.0, 0.0]);
        assert!((across - 1020.0).abs() < 1e-6);
        for p in [[500.0, 0.0, 200.0], [-500.0, 0.0, -200.0]] {
            let [x, y, z, _] = mvp.transform_point(Vec3::new(p[0], p[1], p[2]));
            assert!(x.abs() <= 1.0 && y.abs() <= 1.0 && z.abs() <= 1.0);
        }
    }

    /// The play area is the middle of the small placements, padded, and a
    /// far-reaching sheet does not widen it.
    #[test]
    fn the_play_area_ignores_a_sheet_reaching_far_out() {
        let unit = UNITS_PER_METRE;
        let mut placed: Vec<(Role, Extent)> = (0..20)
            .map(|i| {
                let x = f64::from(i) * 50.0 * unit;
                (
                    Role::Structure,
                    Extent {
                        min: [x, 0.0, 0.0],
                        max: [x + 10.0 * unit, 10.0 * unit, 10.0 * unit],
                    },
                )
            })
            .collect();
        placed.push((
            Role::TerrainSheet,
            Extent {
                min: [-5.0e7, 0.0, -5.0e7],
                max: [5.0e7, 100.0, 5.0e7],
            },
        ));
        let area = play_area(&placed).expect("an area");
        assert!(area.across_metres() < 5_000.0, "{}", area.across_metres());
        assert!(area.min[0] <= 0.0 && area.max[0] >= 950.0 * unit);
    }

    /// With nothing small, the play area is everything.
    #[test]
    fn the_play_area_falls_back_to_the_whole() {
        let placed = vec![(
            Role::TerrainSheet,
            Extent {
                min: [0.0, 0.0, 0.0],
                max: [1.0e7, 0.0, 2.0e7],
            },
        )];
        let area = play_area(&placed).expect("an area");
        assert_eq!(area.max[2], 2.0e7);
    }

    /// A flat square seen square-on has only its silhouette outlined, and a
    /// steep one too: a slope is not a crease.
    #[test]
    fn a_slope_is_not_a_crease() {
        let face = |positions: [[f32; 3]; 4]| {
            let mut out = Face {
                positions: [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS],
                texels: [[0.0; 2]; MAX_FACE_CORNERS],
                corners: 4,
                albedo: [200, 200, 200],
                image: None,
                channel: 0,
                texels_normalised: false,
                ground_light: false,
                depth_offset_steps: 0.0,
                damage_level: 0,
                outline: None,
                normal_corners: [0, 1, 2],
                palette_word: None,
            };
            for (slot, [x, y, z]) in positions.into_iter().enumerate() {
                out.positions[slot] = Vec3::new(x, y, z);
            }
            out
        };
        // A steep slope, seen from above: depth runs across it.
        let slope = face([
            [-10.0, -40.0, -10.0],
            [10.0, -40.0, -10.0],
            [10.0, 40.0, 10.0],
            [-10.0, 40.0, 10.0],
        ]);
        let points: Vec<[f64; 3]> = slope.positions[..4]
            .iter()
            .map(|p| [f64::from(p.x), f64::from(p.y), f64::from(p.z)])
            .collect();
        let (mvp, _) = framing(&points, [0.0, 1.0, 0.0], [0.0, 0.0, -1.0]);
        let pixels = draw_panel(&[slope], &[], mvp, 64, 1, true);
        let middle = pixels[32 * 64 + 32];
        assert_eq!(
            middle,
            [200, 200, 200, 255],
            "the slope's middle is outlined"
        );
    }

    /// The label strip grows with its lines and the sheet holds every panel.
    #[test]
    fn a_sheet_lays_panels_side_by_side_under_its_label() {
        let panel = 8;
        let red = vec![[255, 0, 0, 255]; 64];
        let blue = vec![[0, 0, 255, 255]; 64];
        let (w, h, pixels) = sheet(&[red, blue], panel, &["a_b".to_owned()]);
        assert_eq!(w, 16);
        assert_eq!(h, label_height(1) + 8);
        let strip = label_height(1);
        assert_eq!(pixels[(strip * w + 2) as usize], [255, 0, 0, 255]);
        assert_eq!(pixels[(strip * w + 14) as usize], [0, 0, 255, 255]);
    }

    #[test]
    fn distances_read_in_sensible_units() {
        assert_eq!(metres(150.0), "1.5 m");
        assert_eq!(metres(25_000.0), "250 m");
        assert_eq!(metres(10_000_000.0), "100.0 km");
    }
}
