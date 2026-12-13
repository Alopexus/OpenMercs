//! **The DropShip emplacement stands on its own origin** (both presets,
//! `RULE` version 106, ADR 0213; the owner's checklist 25 note on
//! `out3scn1` and `out4scn1`: "the geometry of the dc dropship is offset
//! substantially from where it's 'target lock' reticle resides and the
//! geometry of the dropship is partly embedded in the terrain relief", and
//! his word in the session that followed: "TURRETE can be moved to it's
//! origin, classic too. It's likely a bug").
//!
//! **What the archive holds.** `TURRETE`, the class 3 emplacement both
//! scenes spawn as "DC Dropship", authors its root (key 1, which all 13
//! parts and both `THNG` nodes hang under) at `(-8382, 1805, 4020)` off
//! key 0, the actor's own node. Drawn as authored, its hull, its volume and
//! its muzzles stand 92.9 m from the actor's origin in plan, while the
//! origin is what the scene is authored round: the group's own marker
//! stands on it in both scenes, the target box is centred on it and
//! Enhanced's relief holds the ground flat there. On
//! `out4scn1` the hull's authored place lies inside a terrain sheet's box.
//! Every other chassis the missions fly has its root within 4.2 m of its
//! origin.
//!
//! **The correction.** Under [`ChassisRoots::OnOrigin`] the chassis
//! `mercs_assets::chassis_model::ROOTS_ON_ORIGIN` names (`TURRETE` alone)
//! is resolved with its root over its origin in plan, its authored height
//! kept, so what is drawn, what a shot is tested against and where its
//! shots leave from all move the 93 m together
//! (`mercs_assets::chassis_model::geometry_placed`; this crate only carries
//! the choice to where the models are measured). Both columns take it;
//! every recording made before `RULE` version 106 and
//! `MERCS_CHASSIS_ROOTS=authored` keep the root as authored.
//!
//! **Not settled, and said so**: whether the original itself draws the
//! root on the object's position (`target_anchor` reads both builds as
//! centring an actor's box on the position "where the model's root is
//! drawn") or key 0 there with the root hanging 93 m off
//! (`chassis_model::root_height`'s note). The owner's decision does not
//! wait on that read.

/// Where a chassis's root stands over its own origin in plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChassisRoots {
    /// As the archive authors every root: every recording made before
    /// `RULE` version 106, and every harness.
    #[default]
    Authored,
    /// The owner's correction, both columns': the DropShip emplacement's
    /// root over its origin.
    OnOrigin,
}
