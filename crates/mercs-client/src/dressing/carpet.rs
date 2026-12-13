//! **The ground the foliage stands on** (ADR 0209): a grassland's
//! generator of low cover (`mercs_dressing::scatter::carpet`: the hash, the
//! kinds, the mask), the support its plants stand on (the relief and the
//! authored sheets) and each kind's props in the library.
//!
//! This was the carpet (ADR 0206), a preview that drew the same kinds by
//! rank round the eye and baked their far shadows on the ground. The owner
//! flew the foliage in its place and had the carpet removed (2026-11-16):
//! its selection, its levers (`MERCS_DRESSING_CARPET`,
//! `MERCS_DRESSING_CARPET_TUNE`, `MERCS_DRESSING_PLANT_SHADOWS`) and its
//! bake are gone. What the foliage read of it is what is left here, under
//! the generator's name.

use std::collections::HashMap;
use std::sync::Arc;

use mercs_dressing::scatter::carpet;

use super::{PropDraw, support};

/// The steepest ground a plant stands on: the scatter's 30 degrees.
const NORMAL_Y_MIN: f64 = 0.866_025_403_784_438_6;

/// **A map's low cover as the foliage makes it**: the generator, the
/// ground it stands on, and each kind's props by variant (a prop's index
/// and its library height, world units).
pub(super) struct Carpet {
    generator: carpet::Carpet,
    relief: Option<Arc<mercs_app::relief_install::TerrainRelief>>,
    support: Arc<support::Ground>,
    props: Vec<Vec<Option<(u16, f64)>>>,
    /// The Options' density: the share of the candidates that stand.
    density: f64,
}

impl Carpet {
    /// The cover of `generator` over `relief` and `support`, its kinds'
    /// props found in `props` by name.
    pub fn new(
        generator: carpet::Carpet,
        relief: Option<Arc<mercs_app::relief_install::TerrainRelief>>,
        support: Arc<support::Ground>,
        props: &[PropDraw],
        density: f64,
    ) -> Carpet {
        let by_name: HashMap<&str, usize> = props
            .iter()
            .enumerate()
            .map(|(i, p)| (p.name.as_str(), i))
            .collect();
        let kinds = carpet::KINDS
            .iter()
            .map(|k| {
                (0..generator.variants())
                    .map(|v| {
                        let index = *by_name.get(format!("{}_{v}", k.recipe).as_str())?;
                        let height = props[index].height;
                        #[allow(clippy::cast_possible_truncation)]
                        (height > 0.0 && !props[index].levels[0].is_empty())
                            .then_some((index as u16, height))
                    })
                    .collect()
            })
            .collect();
        Carpet {
            generator,
            relief,
            support,
            props: kinds,
            density: if density.is_finite() {
                density.clamp(0.0, 1.0)
            } else {
                1.0
            },
        }
    }

    /// Its generator (the cells' candidates and the mask).
    pub fn generator(&self) -> &carpet::Carpet {
        &self.generator
    }

    /// The Options' density: the share of the candidates that stand.
    pub fn density(&self) -> f64 {
        self.density
    }

    /// The kinds with no prop in the library (none, unless the library and
    /// the generator's table disagree).
    pub fn missing(&self) -> Vec<&'static str> {
        carpet::KINDS
            .iter()
            .zip(&self.props)
            .filter(|(_, v)| v.iter().all(Option::is_none))
            .map(|(k, _)| k.recipe)
            .collect()
    }

    /// A kind's variant's prop and its library height (the foliage's
    /// meshes are made from them).
    pub fn prop(&self, kind: usize, variant: usize) -> Option<(u16, f64)> {
        *self.props.get(kind)?.get(variant)?
    }

    /// The relief's height at vertex `(i, j)` of its tile grid, rounded to
    /// `f32` as the drawn ground's is; 0 without a relief.
    pub fn corner(&self, i: i64, j: i64) -> f64 {
        let step = mercs_sim::relief::TILE_STEP;
        #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
        self.relief.as_deref().map_or(0.0, |r| {
            f64::from(r.relief.height((i * step) as f64, (j * step) as f64) as f32)
        })
    }

    /// Whether the scatter's mask leaves out a plant at `(x, z)` whose
    /// mask draw is `gate` (roads, structures).
    pub fn masked(&self, x: f64, z: f64, gate: f32) -> bool {
        f64::from(gate) >= self.generator.mask(x, z)
    }

    /// **The ground under a plant at `(x, z)`** over the relief's surface
    /// `floor`: its contact with the support the props stand on (the
    /// relief and the authored sheets), or `None` where it is too steep.
    pub fn contact(
        &self,
        floor: &dyn Fn(f64, f64) -> f64,
        x: f64,
        z: f64,
    ) -> Option<support::Contact> {
        let contact = self.support.at(floor, x, z);
        // Nor on a sheet's road (`support::ROAD_PROPS_LEVER`).
        (contact.normal[1] >= NORMAL_Y_MIN && !self.support.refuses(&contact)).then_some(contact)
    }
}
