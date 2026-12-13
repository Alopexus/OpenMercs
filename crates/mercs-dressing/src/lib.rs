//! World dressing: procedural trees, rocks, shrubs and grass.
//!
//! Stream D of [the Enhanced world and VR plan](../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md).
//! Drawn only: no colliders, nothing the AI sees, and shots pass through, so
//! the simulation is identical with it on or off. A per-machine graphics
//! option, not a rule ([ADR 0050](../../../docs/decisions/0050-world-dressing.md)).
//!
//! D1, this crate's first task, is **the prop library**: deterministic
//! generators ([`tree`], [`rock`], [`cards`]) and their maps ([`maps`]),
//! gathered per biome ([`biome`], [`props`]) and written as resident
//! packages ([`package`]) to the share or a local cache, never to git.
//!
//! ```text
//! cargo run -p mercs-dressing --release -- build --out <folder> [--biome <name>]...
//!     [--seed <n>] [--sizes <bark>,<rock>,<foliage>]
//! ```
//!
//! D2 is **the scatter** ([`scatter`]): where each map's props stand, from
//! G2's per-scene seed, its masks and G1's ground class, in clusters, with a
//! density setting and a per-map budget. `mercs-tool scatter-preview` draws
//! it over a mission's masks.
//!
//! For D3, the drawing in the client (`mercs-client`'s `dressing`), the
//! library gives each tree a **card** ([`impostor`]) drawn from its level 1,
//! and keeps each biome's package in a **per-user cache** ([`cache`]), built
//! the first time the biome is flown.
//!
//! The crate depends on nothing of the simulation's and nothing reads it
//! there: the scatter reads `mercs-terrain`, which is as free of it, and
//! takes the ground's height as a function argument.

pub mod biome;
pub mod cache;
pub mod cards;
pub mod continuity;
pub mod foliage;
pub mod impostor;
pub mod maps;
pub mod mesh;
pub mod noise;
pub mod package;
pub mod pieces;
pub mod props;
pub mod rng;
pub mod rock;
pub mod roofs;
pub mod scatter;
pub mod succulent;
pub mod training;
pub mod tree;
pub mod urban;
pub mod wear;
