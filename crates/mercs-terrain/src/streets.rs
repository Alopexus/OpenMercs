//! **A city's streets as shapes on the ground plane** (the city maps'
//! uplift, `docs/PLAN_CITY_UPLIFT.md`).
//!
//! The city maps (bet1-bet5, mcc4, mcc7) stand on one paved slab of world
//! triangles in the floor's plane, each in one of three images: `STREET00`,
//! the road's edge (asphalt, a yellow edge line, the kerb and gutter, and a
//! slabbed sidewalk, the kerb toward the image's bottom), `STREET01`, the
//! road, and `SIDEWAL0`, the sidewalk. The mask's `roads`
//! ([`crate::mask::MaskInputs::roads`]) keep only their corners; a street
//! prop's placement wants which image each one is and how it lies on it,
//! so the kerb can be found. Neutral, as the mask's inputs are: `mercs_app`
//! fills these from a mission's world, and this crate never learns what an
//! image is.

/// Which of the slab's three images a face is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreetKind {
    /// `STREET00`: the road's edge, its kerb toward the image's bottom.
    Edge,
    /// `STREET01`: the road.
    Road,
    /// `SIDEWAL0`: the sidewalk.
    Sidewalk,
}

impl StreetKind {
    /// The kind of the image `name` (the recipe's, the archive's `CEL`
    /// symbol), if it is one of the slab's.
    #[must_use]
    pub fn of_name(name: &str) -> Option<StreetKind> {
        match name {
            "STREET00" => Some(StreetKind::Edge),
            "STREET01" => Some(StreetKind::Road),
            "SIDEWAL0" => Some(StreetKind::Sidewalk),
            _ => None,
        }
    }
}

/// One face of the slab: its corners' world `[x, z]` and their image
/// coordinates `[u, v]` normalised as the renderer draws them (one repeat
/// of the image is `0..1`).
#[derive(Debug, Clone, PartialEq)]
pub struct StreetFace {
    pub kind: StreetKind,
    pub corners: Vec<[f64; 2]>,
    pub uv: Vec<[f64; 2]>,
}
