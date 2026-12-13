//! Ground detail ("relief"): one deterministic height function and its masks.
//!
//! Stream G of [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md).
//! The simulation and the renderer read the same function, so a Mech stands
//! where it is drawn. The seed comes from the scene's name and the rule's
//! version, never from client state. This crate sits below `mercs-app` and
//! does not depend on the simulation.
//!
//! **A departure from the original, which has no heightfield**
//! (`docs/formats/environment-parameters.md`): see ADR 0048.
//!
//! ```text
//! height(x, z) = amplitude × mask(x, z) × noise(x, z)
//! ```
//!
//! - [`noise`]: six octaves of seeded value noise in `[-1, 1]`, from the
//!   integer hash in [`hash`].
//! - [`mask`]: zero on and near structures, roads, path-task routes, markers,
//!   spawns and authored kind-5 sheets, rising to one over a falloff.
//! - the amplitude: the floor's ground class's ([`classes`]) times the
//!   strength lever (`MERCS_RELIEF`), its proven slope held to the cap
//!   ([`relief::SLOPE_CAP_DEGREES`], 30°, under the AI's 40° walkable limit):
//!   past the cap's amplitude the [`relief::Recipe`] decides, recipe 1
//!   holding the amplitude and recipe 2 (N09) broadening the forms with it.
//! - [`region`] (recipe 3, N16): plains, rolling ground and hills across a
//!   map, with soft borders; the hills held to a measured slope, the octaves
//!   turned and the masks' creases rounded.
//! - recipe 4 (T5): recipe 3 with the masks' rise held at one width at
//!   every strength ([`relief::FIXED_RISE`]), and no relief on the scenes
//!   the owner's terrain census holds flat ([`relief::held_flat`]: the
//!   Solaris arenas and the space stations).
//! - [`features`] (recipe 5, R8): recipe 4's ground with ridges, troughs
//!   and hills added everywhere, the play area included, held flat only in
//!   small clearings round what a mission placed.
//! - [`cliffs`] (recipe 6, R9): recipe 5's ground with
//!   terraces whose risers, along winding lines of their own, stand past the
//!   AI's walkable 40°, in occasional broken bands, none within a
//!   clearing's reach.
//! - [`rivers`] (recipe 7, item 11, the current one): recipe 6's ground
//!   with a river's channel and valley cut along a course committed per
//!   scene; recipe 6 to the bit on a scene with none.
//!
//! **Bit-identical on every machine.** Integer hashing, `f64` with only the
//! operations IEEE 754 defines exactly (`+ - * /`, `sqrt`, `floor`), a fixed
//! order of operations, and no `sin`, `exp`, `pow` or `powi`. World
//! coordinates reach ±640,000 units and are carried in `f64` throughout.
//! The golden values in `relief::tests` pin it.
//!
//! Units are the world's: centimetres, `y` up, the floor plane at `y = 0`.

pub mod classes;
pub mod cliffs;
pub mod features;
pub mod hash;
pub mod mask;
pub mod noise;
pub mod preview;
pub mod region;
pub mod relief;
pub mod rivers;
pub mod roofs;
pub mod streets;

pub use classes::{ClassTable, GroundClass, floor_class, scene_strength, world_floor};
pub use cliffs::{CliffField, Cliffs};
pub use features::{Features, PlayFeatures};
pub use mask::{Circle, Footprint, Mask, MaskInputs, MaskRules};
pub use region::Landform;
pub use relief::{BREADTH_CEILING, Hills, RULE_VERSION, Recipe, Relief, ReliefParams, parse_scale};
pub use rivers::RiverField;
