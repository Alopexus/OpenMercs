//! Triangle meshes and the few vector operations the generators need.
//!
//! Positions are in **metres** while a prop is built; the package writer
//! scales them to the archive's units (one unit is a centimetre) as the
//! remade Mechs' packages store theirs. `y` is up.

pub type V3 = [f32; 3];

#[must_use]
pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

#[must_use]
pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

#[must_use]
pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

#[must_use]
pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

#[must_use]
pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

#[must_use]
pub fn length(a: V3) -> f32 {
    dot(a, a).sqrt()
}

/// `a` at unit length, or `fallback` where `a` has none.
#[must_use]
pub fn normalize_or(a: V3, fallback: V3) -> V3 {
    let l = length(a);
    if l > 1e-12 {
        scale(a, 1.0 / l)
    } else {
        fallback
    }
}

#[must_use]
pub fn normalize(a: V3) -> V3 {
    normalize_or(a, [0.0, 1.0, 0.0])
}

#[must_use]
pub fn lerp3(a: V3, b: V3, t: f32) -> V3 {
    add(a, scale(sub(b, a), t))
}

/// Any unit vector at right angles to the unit vector `n`.
#[must_use]
pub fn perpendicular(n: V3) -> V3 {
    let other = if n[1].abs() < 0.9 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    normalize(cross(n, other))
}

/// `v` turned about the unit `axis` by `angle` radians (Rodrigues).
#[must_use]
pub fn rotate(v: V3, axis: V3, angle: f32) -> V3 {
    let (s, c) = angle.sin_cos();
    add(
        add(scale(v, c), scale(cross(axis, v), s)),
        scale(axis, dot(axis, v) * (1.0 - c)),
    )
}

/// **The most a vertex's sway weight may be** (ADR 0201 section 10): a
/// tuft's tip is `1`; a tall meadow plant's up to this, its tip travelling
/// so many times a tuft's in the same wind.
pub const SWAY_MOST: f32 = 4.0;

/// One drawable piece: indexed triangles with a normal, a texture coordinate
/// and a **sway weight** per vertex.
///
/// The sway weight is `0` where the prop is rigid (a trunk's foot, a rock)
/// and rises to `1` at the tips; D3's wind reads it. A tall meadow plant's
/// tips go past `1`, to at most [`SWAY_MOST`] (ADR 0201 section 10), so they
/// travel further in the same wind. It goes into the package as the custom
/// attribute `_SWAY`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Mesh {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub uvs: Vec<[f32; 2]>,
    pub sway: Vec<f32>,
    pub indices: Vec<u32>,
    /// **Where each vertex goes as this level morphs into the next coarser
    /// one** (N10), or `None` for a level that does not morph (the legacy
    /// library's levels, the coarsest level, a card). Fully morphed, the
    /// level draws the coarser level's surface: a vertex the coarser level
    /// keeps lies on its own place there, and geometry the coarser level
    /// leaves out collapses to the point it hangs from.
    pub morph: Option<Morph>,
}

/// A level's morph targets, one per vertex (N10): position, normal (not
/// normalised: the linear interpolant of the coarser level's normals, so a
/// fully morphed face shades as the coarser face does), texture coordinate
/// and sway weight.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Morph {
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub uvs: Vec<[f32; 2]>,
    pub sway: Vec<f32>,
}

impl Morph {
    /// Targets that leave every vertex of `mesh` where it is.
    #[must_use]
    pub fn identity(mesh: &Mesh) -> Morph {
        Morph {
            positions: mesh.positions.clone(),
            normals: mesh.normals.clone(),
            uvs: mesh.uvs.clone(),
            sway: mesh.sway.clone(),
        }
    }

    /// Add one vertex's targets.
    pub fn push(&mut self, position: V3, normal: V3, uv: [f32; 2], sway: f32) {
        self.positions.push(position);
        self.normals.push(normal);
        self.uvs.push(uv);
        self.sway.push(sway);
    }
}

impl Mesh {
    #[must_use]
    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// Add a vertex and return its index.
    pub fn vertex(&mut self, position: V3, normal: V3, uv: [f32; 2], sway: f32) -> u32 {
        self.positions.push(position);
        self.normals.push(normal);
        self.uvs.push(uv);
        self.sway.push(sway);
        (self.positions.len() - 1) as u32
    }

    pub fn triangle(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend_from_slice(&[a, b, c]);
    }

    /// Two triangles over a quad given counter-clockwise from outside.
    pub fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.triangle(a, b, c);
        self.triangle(a, c, d);
    }

    pub fn append(&mut self, other: &Mesh) {
        if self.morph.is_some() || other.morph.is_some() {
            let mut morph = self.morph.take().unwrap_or_else(|| Morph::identity(self));
            let theirs = other
                .morph
                .clone()
                .unwrap_or_else(|| Morph::identity(other));
            morph.positions.extend_from_slice(&theirs.positions);
            morph.normals.extend_from_slice(&theirs.normals);
            morph.uvs.extend_from_slice(&theirs.uvs);
            morph.sway.extend_from_slice(&theirs.sway);
            self.morph = Some(morph);
        }
        let base = self.positions.len() as u32;
        self.positions.extend_from_slice(&other.positions);
        self.normals.extend_from_slice(&other.normals);
        self.uvs.extend_from_slice(&other.uvs);
        self.sway.extend_from_slice(&other.sway);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// The box round every position, or `None` for an empty mesh.
    #[must_use]
    pub fn bounds(&self) -> Option<(V3, V3)> {
        let first = *self.positions.first()?;
        Some(self.positions.iter().fold((first, first), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1]), lo[2].min(p[2])],
                [hi[0].max(p[0]), hi[1].max(p[1]), hi[2].max(p[2])],
            )
        }))
    }

    /// Every index in range, every value finite, every normal unit length,
    /// and no triangle without area. What a test asks of every prop.
    pub fn check(&self) -> Result<(), String> {
        let n = self.positions.len();
        if self.normals.len() != n || self.uvs.len() != n || self.sway.len() != n {
            return Err("attribute counts differ".into());
        }
        if let Some(m) = &self.morph {
            if m.positions.len() != n
                || m.normals.len() != n
                || m.uvs.len() != n
                || m.sway.len() != n
            {
                return Err("morph target counts differ from the vertices".into());
            }
            if m.positions
                .iter()
                .chain(&m.normals)
                .flatten()
                .chain(m.uvs.iter().flatten())
                .any(|v| !v.is_finite())
                || m.sway.iter().any(|s| !(0.0..=SWAY_MOST).contains(s))
            {
                return Err("a morph target is not finite or its sway is out of range".into());
            }
        }
        if self.indices.len() % 3 != 0 {
            return Err("indices are not whole triangles".into());
        }
        if let Some(i) = self.indices.iter().find(|&&i| i as usize >= n) {
            return Err(format!("index {i} past {n} vertices"));
        }
        for (i, p) in self.positions.iter().enumerate() {
            if p.iter()
                .chain(&self.normals[i])
                .chain(&self.uvs[i])
                .any(|v| !v.is_finite())
            {
                return Err(format!("vertex {i} is not finite"));
            }
            if (length(self.normals[i]) - 1.0).abs() > 1e-3 {
                return Err(format!("vertex {i}'s normal is not unit length"));
            }
            if !(0.0..=SWAY_MOST).contains(&self.sway[i]) {
                return Err(format!("vertex {i}'s sway is out of range"));
            }
        }
        for t in self.indices.chunks_exact(3) {
            let [a, b, c] = [0, 1, 2].map(|k| self.positions[t[k] as usize]);
            if length(cross(sub(b, a), sub(c, a))) <= 1e-12 {
                return Err(format!("triangle {t:?} has no area"));
            }
        }
        Ok(())
    }
}
