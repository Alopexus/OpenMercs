//! The flat quad the engine draws under everything, at world `Y = 0`.
//!
//! **There is no heightfield in this game and there never was.** The ground is
//! one quad, rebuilt every frame, recentred on the camera, textured with a
//! single repeating image and drawn through three fixed depth bands. No
//! elevation grid, no terrain mesh, no tile array and no cell record exists
//! anywhere in the module or in the archive; elevation comes only from placed
//! world objects. `docs/formats/environment-parameters.md` states that first for
//! the same reason this module does — a contributor must not add a heightfield
//! on the assumption that one was merely not found yet.
//!
//! # Why this appeared only now
//!
//! It was always missing, and it did not show while the frame was cleared to a
//! dark colour of this project's own choosing: a black floor reads as unlit
//! ground. The sky work replaced that clear with the mission's **authored**
//! background — the colour the original fills the viewport with at the top of
//! every frame — and a map whose own geometry does not cover the floor then
//! shows sky underneath it. `gra3scn1` is the clearest case: its `sky=251,113,45`
//! fills the lower half of the frame with orange.
//!
//! # What is drawn, instruction by instruction
//!
//! `0x1005521B` builds four corners about the camera, in this order and with
//! these coordinates, where `h` is [`GroundExtent::half_extent`]:
//!
//! ```text
//! (cx - h, 0, cz + h)   (cx + h, 0, cz + h)   (cx + h, 0, cz - h)   (cx - h, 0, cz - h)
//! ```
//!
//! and gives each corner `u = world_x / repeat_span`, `v = world_z / repeat_span`
//! against two origin terms the builder sets to zero. **The world coordinate,
//! not the offset from the camera** — which is what anchors the image to the
//! world, so the floor slides under a moving viewer instead of travelling with
//! it.
//!
//! # The two things a reimplementation gets wrong here
//!
//! - **the texel pair is already normalised.** It is in image repeats, not in
//!   absolute texel counts, and the submitter at `0x100019C1` copies it into the
//!   vertex verbatim: the ground never reaches `0x10001081`, the normaliser
//!   every `POLY` face goes through. See
//!   [`mercs_render::raster::Face::texels_normalised`];
//! - **the authored gate is a negation.** `PLNT +0x48` draws the quad when it is
//!   **zero**, and 4 of the 68 maps suppress it. See
//!   [`mercs_formats::bwd::PlanetRecord::draws_ground_quad`].
//!
//! # What is deliberately not reproduced
//!
//! **The three depth bands.** `0x1005521B` submits the same four corners three
//! times, clipped to `[near, 2500]`, `[2500, 8000]` and `[8000, 10000000]` — the
//! near coming from the view record's `+0x3C`. The three are contiguous, cover
//! the whole quad between them, and the recovered listing shows no per-band
//! state at all: what differs between the submissions is only which slab of
//! depth each occupies. That is a precision measure for a device's depth buffer,
//! and this rasteriser resolves the whole span in one submission, so splitting
//! it here would be three times the work for the same picture. The values are
//! kept in [`DEPTH_BANDS`] so the next reader does not have to find them again.
//!
//! # One correction: `spa1scn1`'s floor (wave 5, S10)
//!
//! **Titanium's 16-bit `spa1plt1` authors `+0x48 = 0`**, so both builds draw
//! the `SPAICE1` floor 2 km under the space station, white, where the void
//! should be. Its `PLNT` is the outlier of the three space stations: a
//! planet's day length (1,000 against 1,000,000), radar floor and gate, as if
//! copied from a planet's template. The 8-bit build's own `spa1plt1`
//! authors `+0x48 = 1`, as `spa2plt1` and `spa3plt1` do in both archives
//! (`stage7-spa2-rotor-lrm-space.md`, section 4). The owner: "It's a bug in
//! the original so we'll fix it there too." So [`FLOOR_REPAIRS`] suppresses
//! that floor in both presets, guarded by the record's fingerprint (its
//! resource's name and an FNV-1a 64 of its whole `PLNT` chunk), and
//! `MERCS_SPA1_FLOOR=authored` ([`FLOOR_LEVER`]) draws it as authored, the
//! control. **Drawing only**: the support's fallback plane at `Y = 0`, which
//! a fallen actor lands on in every scene, is not the quad and does not
//! move.

use mercs_assets::face_images::{self, ImageBindings, Unbound};
use mercs_assets::mission_runtime::Closure;
use mercs_formats::bwd;
use mercs_formats::skygnd::{GroundExtent, MissionParameters};
use mercs_render::math::Vec3;
use mercs_render::raster::{Face, MAX_FACE_CORNERS};

/// The depth slabs the original submits the quad in, near to far.
///
/// Recorded rather than reproduced; see the module note. **The last is exactly
/// ten million.** `0x10055245` writes the immediate `0x4B189680`, which is
/// `2^23 + 0x189680` and lands on the integer with nothing left over. The
/// specification previously recorded `9,999,872.0` here, with a warning against
/// tidying it — that is `0x4B189600`, one mantissa byte adrift, and the warning
/// was guarding a misreading.
pub const DEPTH_BANDS: [f32; 3] = [2_500.0, 8_000.0, 10_000_000.0];

/// `MERCS_SPA1_FLOOR=authored` (or `original`) draws a floor
/// [`FLOOR_REPAIRS`] suppresses as its record authors it, the control; unset,
/// or any other word, suppresses it.
pub const FLOOR_LEVER: &str = "MERCS_SPA1_FLOOR";

/// **A map whose authored floor gate is corrected**, named by its record's
/// fingerprint: the `BWD` resource holding the `PLNT` and an FNV-1a 64 of
/// that whole chunk ([`planet_key`]). A record that differs in any byte is
/// drawn as authored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FloorRepair {
    /// The resource holding the `PLNT`, ignoring ASCII case.
    pub resource: &'static str,
    /// [`planet_key`] of its `PLNT` chunk as shipped.
    pub key: u64,
    /// Why, for the load log.
    pub why: &'static str,
}

/// **The floors corrected** (wave 5, S10): Titanium's 16-bit `spa1plt1`,
/// whose gate draws the station ice 2 km under the deck. Its 8-bit twin
/// (key `0xdc34_0287_2cc1_1cdc`) already suppresses it and needs no entry.
pub const FLOOR_REPAIRS: [FloorRepair; 1] = [FloorRepair {
    resource: "spa1plt1",
    key: 0x689c_4d73_9af7_daf3,
    why: "Titanium's 16-bit spa1plt1 authors PLNT +0x48 = 0 where the 8-bit build's, spa2's and \
          spa3's author 1: the void under the station, not white ice (the owner: \"a bug in the \
          original\")",
}];

/// **An FNV-1a 64 of a resource's whole `PLNT` chunk**, or `None` where it
/// carries none: the fingerprint [`FLOOR_REPAIRS`] matches.
#[must_use]
pub fn planet_key(resource: &[u8]) -> Option<u64> {
    let chunk = bwd::planet_chunk(resource)?;
    Some(chunk.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    }))
}

/// Whether [`FLOOR_LEVER`] leaves the corrections on: yes unless it says
/// `authored` or `original`.
#[must_use]
pub fn floor_repairs_wanted() -> bool {
    !std::env::var(FLOOR_LEVER).is_ok_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "authored" | "original"
        )
    })
}

/// The correction [`FLOOR_REPAIRS`] holds for the `PLNT` in resource
/// `name`, `None` where none names it or its bytes differ.
#[must_use]
pub fn floor_repair(name: &str, resource: &[u8]) -> Option<&'static FloorRepair> {
    let repair = FLOOR_REPAIRS
        .iter()
        .find(|repair| repair.resource.eq_ignore_ascii_case(name))?;
    (planet_key(resource) == Some(repair.key)).then_some(repair)
}

/// Why a mission draws a floor, or does not.
///
/// **Two different absences, kept apart.** A map that suppresses the quad and a
/// scene that has no map at all both draw nothing, and conflating them would
/// report the 40 campaign mission-slot scenes as maps with an opinion about
/// their floor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// `PLNT +0x48` authors zero, which draws the quad. 64 of the 68 maps.
    Drawn,
    /// `PLNT +0x48` authors non-zero, which suppresses it. 4 of the 68 maps.
    ///
    /// **The polarity is the trap**; see
    /// [`mercs_formats::bwd::PlanetRecord::ground_quad_gate`].
    Suppressed,
    /// The closure carries no `PLNT`. Measured across the archive: 40 of its 108
    /// mission scenes are in this state, and every one of them assembles no
    /// world geometry either — they are the campaign's mission slots rather than
    /// maps. A scene with no map has no floor to draw.
    NoRecord,
}

/// The mission's floor: whether it is drawn, how far it reaches, how often its
/// image repeats, and which image that is.
///
/// Built once per mission, because none of the four changes while one is being
/// flown. Only the camera moves, and that is [`Ground::face`]'s argument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    /// Whether this map draws a floor at all, and why. Ask [`Ground::drawn`]
    /// for the answer and this for the reason.
    pub gate: Gate,
    /// The tile-extent chain, from `SKYGND.PAR` or from the compiled fallback.
    pub extent: GroundExtent,
    /// The floor's image, as an index into `MissionWorld::images`, or `None`
    /// where identifier [`face_images::GROUND_REGISTRY_ID`] bound to nothing.
    pub image: Option<usize>,
    /// Why it bound to nothing, for reporting. `None` when it bound.
    pub unbound: Option<Unbound>,
    /// **The correction that suppressed an authored floor** ([`FLOOR_REPAIRS`]),
    /// with [`Gate::Suppressed`]; `None` where the gate is the record's own.
    pub repaired: Option<&'static FloorRepair>,
}

impl Default for Ground {
    /// **Not drawn**, which is what a caller with no mission has.
    ///
    /// The fallback extent rather than zeroes, so a `Ground` is never a source
    /// of a nonsense number even when it is not a source of a floor.
    fn default() -> Self {
        Self {
            gate: Gate::NoRecord,
            extent: GroundExtent::FALLBACK,
            image: None,
            unbound: None,
            repaired: None,
        }
    }
}

/// **A closure's floor gate**: its `PLNT`'s, unless `repairs` is on and
/// [`FLOOR_REPAIRS`] corrects that record, which suppresses it.
#[must_use]
pub fn gate_of(closure: &Closure, repairs: bool) -> (Gate, Option<&'static FloorRepair>) {
    let planet = closure.iter().find_map(|(name, resource)| {
        bwd::parse_planet(resource).map(|planet| (name, resource, planet))
    });
    match planet {
        Some((name, resource, planet)) if planet.draws_ground_quad() => {
            match floor_repair(name, resource).filter(|_| repairs) {
                Some(repair) => (Gate::Suppressed, Some(repair)),
                None => (Gate::Drawn, None),
            }
        }
        Some(_) => (Gate::Suppressed, None),
        None => (Gate::NoRecord, None),
    }
}

impl Ground {
    /// Read the floor out of a mission: its gate from the closure's `PLNT`, its
    /// arithmetic from the scene's `SKYGND.PAR` record, its image from the
    /// registry the same closure authored.
    ///
    /// `record` is `None` for a scene the parameter file does not key, which is
    /// a real case — the original installs its compiled fallbacks there, and so
    /// does [`MissionParameters::ground_extent`]'s absent arm.
    ///
    /// **A closure with no `PLNT` draws no floor**, and that is a shipped case
    /// rather than a guard: 40 of the archive's 108 mission scenes carry none,
    /// and every one of them assembles no world geometry either. A scene with no
    /// map has no floor. The alternative — assuming the permissive side of a
    /// gate whose polarity is the trap this module warns about twice — would put
    /// a kilometre of textured floor under an empty campaign slot.
    #[must_use]
    pub fn from_mission(
        closure: &Closure,
        record: Option<&MissionParameters>,
        bindings: &ImageBindings,
        image_index: &[Option<usize>],
    ) -> Self {
        // The gate as authored, or as [`FLOOR_REPAIRS`] corrects it unless
        // [`FLOOR_LEVER`] asks for the record's own.
        let (gate, repaired) = gate_of(closure, floor_repairs_wanted());
        let extent = record.map_or(GroundExtent::FALLBACK, MissionParameters::ground_extent);
        let (image, unbound) = match bindings.resolve_registry_id(face_images::GROUND_REGISTRY_ID) {
            Ok(slot) => (image_index.get(slot).copied().flatten(), None),
            Err(reason) => (None, Some(reason)),
        };
        Self {
            gate,
            extent,
            image,
            unbound,
            repaired,
        }
    }

    /// Whether this mission draws a floor at all.
    #[must_use]
    pub fn drawn(&self) -> bool {
        self.gate == Gate::Drawn
    }

    /// The quad, about a camera at `(camera_x, camera_z)`, or `None` where this
    /// map draws no floor.
    ///
    /// **Rebuilt per frame rather than cached, exactly as the original rebuilds
    /// it**, because it is four corners of arithmetic and a cached one would
    /// have to be invalidated on every camera move.
    ///
    /// `albedo` is drawn where the image did not bind. It is a stand-in in the
    /// same sense `mercs_app::world::albedo_for` is — nothing in the archive
    /// assigns the floor a flat colour — but it is a better answer than the sky
    /// showing through, which is what this module exists to stop.
    #[must_use]
    pub fn face(&self, camera_x: f32, camera_z: f32, albedo: [u8; 3]) -> Option<Face> {
        if !self.drawn() {
            return None;
        }
        let half = self.extent.half_extent;
        let span = self.extent.repeat_span;
        let corners = [
            (camera_x - half, camera_z + half),
            (camera_x + half, camera_z + half),
            (camera_x + half, camera_z - half),
            (camera_x - half, camera_z - half),
        ];
        let mut face = Face {
            positions: [Vec3::new(0.0, 0.0, 0.0); MAX_FACE_CORNERS],
            texels: [[0.0; 2]; MAX_FACE_CORNERS],
            corners: corners.len(),
            albedo,
            image: self.image,
            // **Not a face's channel.** The ground's identifier is compiled into
            // the frame driver rather than carried in a surface word, and it
            // must not fall into the animated sky channel's arm; zero is what
            // `Face::triangle` uses for the same reason.
            channel: 0,
            texels_normalised: true,
            ground_light: true,
            // **The floor loses a tie, by one step of the original's own depth
            // buffer.** `bet1scn1` authors 574 road and pavement triangles at
            // exactly `y = 0`, in this quad's own plane; the original resolves
            // them with a 16-bit buffer and a less-or-equal compare, and this
            // one is fine enough to see a difference that is not there. See
            // [`mercs_render::raster::Face::depth_offset_steps`].
            depth_offset_steps: 1.0,
            // The floor is not part of a Mech.
            damage_level: 0,
            outline: None,
            normal_corners: [0, 1, 2],
            palette_word: None,
        };
        for (slot, (x, z)) in corners.into_iter().enumerate() {
            face.positions[slot] = Vec3::new(x, 0.0, z);
            // The **world** coordinate over the repeat span, so the image is
            // anchored to the world and the quad slides under it.
            face.texels[slot] = [x / span, z / span];
        }
        Some(face)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn() -> Ground {
        Ground {
            gate: Gate::Drawn,
            extent: GroundExtent::FALLBACK,
            image: Some(0),
            unbound: None,
            repaired: None,
        }
    }

    /// A one-resource closure whose `PLNT` authors `gate` at `+0x48`.
    fn closure_with(name: &str, gate: u8) -> Vec<(String, Vec<u8>)> {
        let len = bwd::PLANET_CHUNK_LEN;
        let mut bytes = b"BWD\0".to_vec();
        bytes.extend_from_slice(&((bwd::HEADER_LEN + len) as u32).to_le_bytes());
        bytes.extend_from_slice(&(len as u32).to_le_bytes());
        let start = bytes.len();
        bytes.resize(start + len, 0);
        bytes[start..start + 4].copy_from_slice(bwd::PLANET_TAG.as_bytes());
        bytes[start + 4..start + 8].copy_from_slice(&(len as u32).to_le_bytes());
        bytes[start + 0x48] = gate;
        vec![(name.to_owned(), bytes)]
    }

    /// **The correction needs the record's exact bytes**: a `PLNT` named
    /// `spa1plt1` whose chunk is not the shipped one keeps its own gate, a
    /// suppressing record is suppressed by itself (no repair named), and the
    /// lever's word turns the correction off.
    #[test]
    fn the_floor_repair_is_guarded_by_its_fingerprint() {
        let other = closure_with("spa1plt1", 0);
        assert_eq!(gate_of(&other, true), (Gate::Drawn, None));
        let suppressing = closure_with("spa2plt1", 1);
        assert_eq!(gate_of(&suppressing, true), (Gate::Suppressed, None));
        assert_eq!(gate_of(&[], true), (Gate::NoRecord, None));
        assert!(planet_key(&other[0].1).is_some_and(|key| key != FLOOR_REPAIRS[0].key));
        assert_eq!(planet_key(b"not a BWD"), None);
    }

    /// The quad is centred on the camera and reaches the chain's half-extent on
    /// every side of it.
    #[test]
    fn the_quad_is_centred_on_the_camera() {
        let face = drawn().face(1_000.0, -2_000.0, [0, 0, 0]).expect("drawn");
        assert_eq!(face.corners, 4);
        let xs: Vec<f32> = face.positions[..4].iter().map(|p| p.x).collect();
        let zs: Vec<f32> = face.positions[..4].iter().map(|p| p.z).collect();
        assert_eq!(xs.iter().copied().fold(f32::MAX, f32::min), -639_000.0);
        assert_eq!(xs.iter().copied().fold(f32::MIN, f32::max), 641_000.0);
        assert_eq!(zs.iter().copied().fold(f32::MAX, f32::min), -642_000.0);
        assert_eq!(zs.iter().copied().fold(f32::MIN, f32::max), 638_000.0);
        assert!(
            face.positions[..4].iter().all(|p| p.y == 0.0),
            "the floor is at Y = 0 and nowhere else"
        );
    }

    /// **The image is anchored to the world, not to the viewer.** This is the
    /// assertion that separates a floor from a floor-coloured windscreen: move
    /// the camera by a whole number of repeat spans and every corner's
    /// coordinate must move by that same whole number of tiles.
    #[test]
    fn the_image_is_anchored_to_the_world_and_not_to_the_camera() {
        let ground = drawn();
        let span = ground.extent.repeat_span;
        let here = ground.face(0.0, 0.0, [0, 0, 0]).expect("drawn");
        let moved = ground
            .face(span * 3.0, span * 5.0, [0, 0, 0])
            .expect("drawn");
        for corner in 0..4 {
            let du = moved.texels[corner][0] - here.texels[corner][0];
            let dv = moved.texels[corner][1] - here.texels[corner][1];
            assert!(
                (du - 3.0).abs() < 1e-3,
                "u moved by {du}, not 3 whole tiles"
            );
            assert!(
                (dv - 5.0).abs() < 1e-3,
                "v moved by {dv}, not 5 whole tiles"
            );
        }
    }

    /// The pair reaches the rasteriser already in repeats, so the normaliser
    /// must be told to leave it alone. A regression here is invisible in the
    /// geometry and stretches one tile of floor across a hundred and twenty-eight.
    #[test]
    fn the_texels_are_submitted_already_normalised() {
        let face = drawn().face(0.0, 0.0, [0, 0, 0]).expect("drawn");
        assert!(face.texels_normalised);
        // 640,000 over a 16,384 span is 39.0625 repeats, which is the fallback's
        // own `tile_scaled` back again and a useful check on the chain.
        assert_eq!(face.texels[0], [-39.0625, 39.0625]);
    }

    /// A map whose gate suppresses the floor draws nothing, and neither does a
    /// scene that carries no `PLNT` — but the two are different answers and are
    /// kept apart.
    #[test]
    fn a_suppressed_map_draws_no_quad() {
        let suppressed = Ground {
            gate: Gate::Suppressed,
            ..drawn()
        };
        assert!(!suppressed.drawn());
        assert!(suppressed.face(0.0, 0.0, [0, 0, 0]).is_none());
        assert_eq!(Ground::default().gate, Gate::NoRecord);
        assert!(Ground::default().face(0.0, 0.0, [0, 0, 0]).is_none());
    }

    /// A floor whose image did not bind is still a floor. Falling back to the
    /// flat colour is the whole point: the fault this module closes is the sky
    /// showing through, and an unbound image would reopen it.
    #[test]
    fn an_unbound_image_still_draws_the_quad() {
        let ground = Ground {
            image: None,
            unbound: Some(Unbound::RegistryIdUnbound),
            ..drawn()
        };
        let face = ground.face(0.0, 0.0, [90, 88, 80]).expect("still drawn");
        assert_eq!(face.image, None);
        assert_eq!(face.albedo, [90, 88, 80]);
    }
}
