//! Resolving a `POLY` face to the image it draws.
//!
//! The seam between geometry and images is **arithmetic, not nominal**. No
//! `POLY` record contains a name, an identifier or a string that reaches any
//! image group; the only surface reference in the format is a per-face `u16`,
//! and the chain from that word to a decoded image runs through four separate
//! specifications:
//!
//! ```text
//! surface_word  --class nibble-->  is this face textured at all?
//!               --low byte + 0x100-->  registry identifier, 0x100..=0x1FF
//!               --bits 4..11, class 3-->  registry identifier, 0x00..=0xFF
//! registry id   --BWD authoring-->  frame set, and a frame index within it
//! frame entry   --image id-->  a CEL resource in the archive
//! CEL record    --decode-->  RGBA texels, dimensions, and a mode word
//! ```
//!
//! Each arrow has its own trap and each is documented where it is taken.
//!
//! See `docs/formats/poly-surface-word.md`,
//! `docs/formats/bwd-image-registry.md`,
//! `docs/reverse-engineering/texture-channel-table.md` and
//! `docs/formats/cel.md`.

use std::collections::HashMap;

use mercs_formats::cel::CelClass;
use mercs_formats::image_registry::{self, AuthoringRecord, RegistryAuthoring};
use mercs_formats::poly::SurfaceClass;
use mercs_formats::{bwd, prj_directory};

use crate::texture::{self, DecodedTexture};

/// The archive group holding image records.
pub const IMAGE_GROUP: &str = "CEL";

/// One resolved image, ready for a renderer.
///
/// Keyed by the archived image identifier rather than by the registry
/// identifier that reached it, because several identifiers routinely alias one
/// image — consecutive binds alias by design, and that is normal authored
/// practice rather than a defect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceImage {
    /// The archived `CEL` resource identifier the frame set named.
    pub image_id: u16,
    pub decoded: DecodedTexture,
}

/// Why a face resolved to no image.
///
/// Every arm is a *reported* outcome rather than an error, because every one of
/// them is reachable on shipped data. The caller must distinguish authored
/// untextured classes from failed textured bindings: the original textured
/// submitter rejects a failed lookup without drawing. S1 applies that recovered
/// rule to the backdrop; some other callers retain their earlier flat stand-in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Unbound {
    /// Classes `0x0000`, `0x1000`, `0x4000` and `0xA000` reach an untextured
    /// submission. They are not failures; they have no image by construction.
    UntexturedClass,
    /// Class `0x2000` has **no dispatcher arm in the 16-bit build**. Its faces
    /// are shaded and then reach a dispatcher with nowhere to send them
    /// (`0x10053040`, the exit `0x100536EE`), so that build draws nothing for
    /// them — 452 shipped faces across 4 distinct words. **The 8-bit build's
    /// dispatcher has the arm** (`0x1003D125`), which draws the biased
    /// channel's current frame keyed, as classes 5 to 7 are drawn; the client
    /// draws a chassis's class 2 faces, the rotor discs, by its own rule
    /// (`mercs-client`'s `rotor`, V11), and the world's (`class2_world`,
    /// V12), never by this resolver.
    NeverDrawn,
    /// Class `0x3000` keeps a selector in its low nibble, and the sprite
    /// builder its dispatcher arm reaches admits only `0` and `3`: any other
    /// value draws nothing, at `0x1004ECD4`. No shipped face is refused this
    /// way — all 279 class-3 faces in the effect library carry `0` — so reaching
    /// this means the geometry is not from the shipped archive.
    Class3SelectorRejected,
    /// Classes `0x8000` and above have no recovered arm and appear in **zero**
    /// shipped faces. Reaching this means the geometry is not from the shipped
    /// archive.
    ClassUnrecovered,
    /// The registry identifier is not bound, or is bound to nothing. Reachable
    /// because 70 shipped period records name an identifier no bind in the same
    /// resource creates.
    RegistryIdUnbound,
    /// The frame set's current frame holds no usable image reference. Includes
    /// the 143 shipped `BMPJ` chunks that request name resolution, all of which
    /// fail in a stock install.
    NoFrame,
    /// The archive holds no `CEL` resource with that identifier.
    ImageNotInArchive,
    /// The record is in the archive and would not decode.
    ImageNotDecodable,
    /// The record decoded and is class A. Class A has no signature, depends on
    /// an external `PAL` table, and **does not pass the builder's class gate**,
    /// so it never enters the runtime model texture table. It also carries no
    /// mode word, so there would be nothing to select a normalisation path with.
    NotClassB,
    /// The record decoded and fails the runtime accessor's power-of-two and
    /// 128-texel gate. Nine shipped records are in this state: well formed, and
    /// refused at draw time rather than at load time. Refusing them here rather
    /// than at parse keeps the two stages apart exactly as the original does.
    FailsDimensionGate,
}

/// Every image a world's faces can reach, resolved once.
///
/// Built from the same closure the geometry comes from, because the registry is
/// authored by the world's own `BWD` chunks and a face's channel means nothing
/// without them.
#[derive(Debug, Clone, Default)]
pub struct ImageBindings {
    images: Vec<FaceImage>,
    by_registry_id: HashMap<u16, Result<usize, Unbound>>,
    /// Per identifier, every frame of its set in order, up to the first slot
    /// that holds no image — which is where the runtime's advance wraps, so a
    /// later frame can never be shown.
    frames_by_registry_id: HashMap<u16, Vec<Result<usize, Unbound>>>,
}

impl ImageBindings {
    /// Resolve a face's surface word to an index into [`ImageBindings::images`].
    pub fn resolve(&self, surface_word: u16) -> Result<usize, Unbound> {
        let textured = textured_registry_id(surface_word)?;
        self.by_registry_id
            .get(&textured)
            .copied()
            .unwrap_or(Err(Unbound::RegistryIdUnbound))
    }

    /// Resolve a **registry identifier** directly, for a consumer that has one
    /// without having a face.
    ///
    /// The ground quad is the reason this exists: its identifier is not
    /// authored by any surface word, it is compiled into the frame driver as
    /// `0x4A` and biased to [`GROUND_REGISTRY_ID`] by the same `+0x100` a
    /// face's channel takes. Going through [`ImageBindings::resolve`] would mean
    /// inventing a surface word for a polygon the archive does not hold. An
    /// effect's sprite tag is the other caller, with an identifier that is
    /// authored in a face but takes no bias.
    pub fn resolve_registry_id(&self, registry_id: u16) -> Result<usize, Unbound> {
        self.by_registry_id
            .get(&registry_id)
            .copied()
            .unwrap_or(Err(Unbound::RegistryIdUnbound))
    }

    /// Resolve one **frame** of a registry identifier's set, for a consumer
    /// that animates.
    ///
    /// [`ImageBindings::resolve_registry_id`] answers with the frame the
    /// authoring left the identifier on, which is frame 0 for everything
    /// shipped; this answers for the frame a running
    /// `mercs_formats::image_registry::RegistryClock` says is showing now. A
    /// frame past the set's last image reports [`Unbound::NoFrame`], which the
    /// clock never asks for because its advance wraps there.
    pub fn resolve_frame(&self, registry_id: u16, frame: usize) -> Result<usize, Unbound> {
        match self.frames_by_registry_id.get(&registry_id) {
            None => Err(Unbound::RegistryIdUnbound),
            Some(frames) => frames.get(frame).copied().unwrap_or(Err(Unbound::NoFrame)),
        }
    }

    /// How many frames of the identifier's set were bound, in order from the
    /// first. Zero for an identifier that bound nothing.
    pub fn frame_count(&self, registry_id: u16) -> usize {
        self.frames_by_registry_id
            .get(&registry_id)
            .map_or(0, Vec::len)
    }

    pub fn images(&self) -> &[FaceImage] {
        &self.images
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    /// Counts of each reason a registry identifier produced no image, for
    /// reporting. A run where everything lands in one arm is a wiring fault
    /// rather than an authoring one, and this is how that is told apart.
    pub fn unbound_reasons(&self) -> HashMap<Unbound, usize> {
        let mut counts = HashMap::new();
        for reason in self.by_registry_id.values() {
            if let Err(reason) = reason {
                *counts.entry(*reason).or_insert(0) += 1;
            }
        }
        counts
    }
}

/// The registry identifier a textured face names, or why it names none.
///
/// **The channel is `word & 0xFF`, not `word & 0x1FF`.** The nine-bit reading is
/// the mistake this function exists to prevent: it looks right because the table
/// holds 512 entries, it produces an in-range index for every shipped value, and
/// it silently folds bit 8 — which belongs to the mid-nibble — into the index.
/// Mask eight bits and add the bias afterwards.
///
/// **Class `0x3000` names the other half of the registry, unbiased.** Its index
/// is `(word & 0xFF0) >> 4` and reaches the channel accessor raw, because the
/// sprite builder calls the texture submitter with the argument that skips the
/// `+0x100` at `0x1000140B`. So the two textured splits address the two halves
/// of the 512-slot registry disjointly, and a class-3 identifier can never
/// collide with a class-5 one. What a class-3 face *is* — a screen-aligned
/// sprite tag rather than a polygon — is the renderer's concern, not this
/// resolver's; see `docs/formats/poly-surface-word.md`.
pub fn textured_registry_id(surface_word: u16) -> Result<u16, Unbound> {
    let surface = mercs_formats::poly::SurfaceWord::new(surface_word);
    match surface.class() {
        // The three classes whose dispatcher arm calls the texture submitter.
        // Class 0x7000 additionally passes a sub-parameter taken from bits 8
        // through 11, which does not change the channel.
        SurfaceClass::Class5 | SurfaceClass::Class6 | SurfaceClass::Class7 => {
            Ok(surface.biased_channel())
        }
        SurfaceClass::Class3 if surface.class3_selector_accepted() => Ok(surface.class3_index()),
        SurfaceClass::Class3 => Err(Unbound::Class3SelectorRejected),
        SurfaceClass::Class0
        | SurfaceClass::Class1
        | SurfaceClass::Class4
        | SurfaceClass::ClassA => Err(Unbound::UntexturedClass),
        SurfaceClass::Class2 => Err(Unbound::NeverDrawn),
        _ => Err(Unbound::ClassUnrecovered),
    }
}

/// Build the registry from a world's resources, in load order.
///
/// The authoring language carries state **across chunks and across resources**:
/// a current set counter and a pending flag that means "the next append opens a
/// new set". Resolving each resource separately and merging the results would
/// give a different identifier space, so the records are concatenated in closure
/// order and resolved once — which is also what the original does, having one
/// runtime array that every resource in a load writes into.
pub fn registry_from_closure(resources: &[(String, Vec<u8>)]) -> RegistryAuthoring {
    let mut records: Vec<AuthoringRecord> = Vec::new();
    for (_, content) in resources {
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(mut found) = image_registry::authoring_records(content, &file) else {
            continue;
        };
        records.append(&mut found);
    }
    image_registry::resolve(&records)
}

/// The registry identifier the ground quad is drawn with.
///
/// **Compiled in, not authored.** The per-frame driver at `0x1005579B` passes
/// the fixed argument `0x4A` and the submitter at `0x100019E8` adds the same
/// `+0x100` bias a face's channel takes, so the floor is always identifier
/// `0x14A`. What a mission authors is the *content* of `0x14A`, which a `BMID`
/// chunk binds in 68 of the 73 resources carrying registry records.
pub const GROUND_REGISTRY_ID: u16 = 0x14A;

/// Resolve every registry identifier a draw can name.
///
/// Both halves are walked. The upper half is what a textured face's biased
/// channel and the ground quad's compiled `0x4A` reach; the lower half is what a
/// class-3 sprite tag reaches with its unbiased index, and the effect library's
/// 279 such faces name identifiers there. This used to walk the upper half only,
/// on the reading that nothing reaching the submitter could name the lower one —
/// which was true of every submitter that had been read and false of the one the
/// sprite builder calls.
pub fn bind(archive: &[u8], registry: &RegistryAuthoring) -> ImageBindings {
    let Ok(group) = prj_directory::parse_group(archive, IMAGE_GROUP) else {
        return ImageBindings::default();
    };
    let by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();

    let mut bindings = ImageBindings::default();
    // Consecutive binds alias one frame set by design, so a world's identifiers
    // routinely name far fewer images than there are identifiers. Decoding is
    // memoised on the archived image identifier rather than the registry one.
    let mut by_image_id: HashMap<u16, usize> = HashMap::new();

    let mut decode = |image_id: u16| -> Result<usize, Unbound> {
        if let Some(index) = by_image_id.get(&image_id) {
            return Ok(*index);
        }
        let decoded = decode_image(archive, &by_id, image_id)?;
        bindings.images.push(FaceImage { image_id, decoded });
        let index = bindings.images.len() - 1;
        by_image_id.insert(image_id, index);
        Ok(index)
    };

    let mut by_registry = HashMap::new();
    let mut frames_by_registry = HashMap::new();
    for registry_id in 0u16..=0x1FF {
        by_registry.insert(
            registry_id,
            frame_image_id(registry, registry_id).and_then(&mut decode),
        );
        // **Every frame the set can show**, which is every slot up to the first
        // that holds no image: the advance falls back to frame 0 when the slot
        // it reaches is empty, so nothing past that slot is ever drawn.
        if let Some(ids) = set_image_ids(registry, registry_id) {
            let frames: Vec<Result<usize, Unbound>> = ids.into_iter().map(&mut decode).collect();
            frames_by_registry.insert(registry_id, frames);
        }
    }
    bindings.by_registry_id = by_registry;
    bindings.frames_by_registry_id = frames_by_registry;
    bindings
}

/// The archived image identifiers of every frame an identifier's set can
/// show, in order, or `None` for an identifier that is disabled or bound to no
/// set. Stops at the first frame whose identifier is below one, which is the
/// set's terminator rather than an image; a name request in a stock install
/// resolves to nothing and ends the run the same way.
fn set_image_ids(registry: &RegistryAuthoring, registry_id: u16) -> Option<Vec<u16>> {
    let state = registry.id(registry_id)?;
    if state.state < 0 {
        return None;
    }
    let set = state
        .frame_set
        .and_then(|index| registry.frame_set(index))?;
    Some(
        set.frames
            .iter()
            .map(|entry| u16::try_from(entry.image_id).unwrap_or(0))
            .take_while(|image_id| *image_id != 0)
            .collect(),
    )
}

/// The archived image identifier one registry identifier currently names.
///
/// The frame index comes from the registry state rather than being forced to
/// zero, because the original's identifier array carries a live frame index and
/// an animated identifier is on some other frame most of the time. A world
/// loaded and not stepped sits on frame 0, which is what a bind writes, so this
/// is the same answer today and the right one when a caller starts advancing
/// frames.
fn frame_image_id(registry: &RegistryAuthoring, registry_id: u16) -> Result<u16, Unbound> {
    let state = registry.id(registry_id).ok_or(Unbound::RegistryIdUnbound)?;
    if state.state < 0 {
        // Any negative state disables the identifier, and the uninitialised
        // sentinel is one such value.
        return Err(Unbound::RegistryIdUnbound);
    }
    let set = state
        .frame_set
        .and_then(|index| registry.frame_set(index))
        .ok_or(Unbound::RegistryIdUnbound)?;
    let frame = usize::try_from(state.frame).map_err(|_| Unbound::NoFrame)?;
    let entry = set.frames.get(frame).ok_or(Unbound::NoFrame)?;
    // A name request resolves to nothing in a stock install — all 143 shipped
    // ones do — and a negative or zero identifier is the frame-set terminator
    // rather than an image.
    let image_id = u16::try_from(entry.image_id).map_err(|_| Unbound::NoFrame)?;
    if image_id == 0 {
        return Err(Unbound::NoFrame);
    }
    Ok(image_id)
}

/// Fetch and decode **one** archived image by its identifier, for a consumer
/// that has an identifier without having a face, a registry or a world.
///
/// The registry is how a *face* reaches an image: a surface word gives a
/// biased channel, a world's `BMPJ` and `BMID` records bind that channel to an
/// identifier, and the identifier names a `CEL`. A consumer that already knows
/// which `CEL` it wants — because it looked the name up in the group's own
/// symbol table — has no world to build a registry from and no surface word to
/// put in one. It still has to pass the same two gates, which is why this is
/// here rather than a second decode written somewhere else.
///
/// # Errors
///
/// The archive holds no such record, it will not decode, it is class A, or it
/// fails the runtime accessor's dimension gate. Each is a reported outcome and
/// none is a fault in the archive; see [`Unbound`].
pub fn decode_archived_image(archive: &[u8], image_id: u16) -> Result<DecodedTexture, Unbound> {
    let group =
        prj_directory::parse_group(archive, IMAGE_GROUP).map_err(|_| Unbound::ImageNotInArchive)?;
    let by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
        group.resources.iter().map(|e| (e.id, e)).collect();
    decode_image(archive, &by_id, image_id)
}

/// Fetch and decode one archived image, applying the two gates the runtime
/// applies and no others.
fn decode_image(
    archive: &[u8],
    by_id: &HashMap<u16, &prj_directory::PrjResourceEntry>,
    image_id: u16,
) -> Result<DecodedTexture, Unbound> {
    let record = by_id.get(&image_id).ok_or(Unbound::ImageNotInArchive)?;
    let content =
        prj_directory::resource_content(archive, record).map_err(|_| Unbound::ImageNotDecodable)?;
    // No palette: a class A record needs one, and a class A record is exactly
    // what must not be accepted here. Passing `None` makes the class gate the
    // decoder's own refusal rather than a test bolted on afterwards.
    let decoded = texture::decode(content, None).map_err(|_| Unbound::ImageNotDecodable)?;
    if decoded.class != CelClass::B {
        return Err(Unbound::NotClassB);
    }
    if !decoded.passes_dimension_gate {
        return Err(Unbound::FailsDimensionGate);
    }
    Ok(decoded)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    fn a_textured_class_biases_its_low_byte_into_the_upper_half() {
        // Class 0x5000 with a low byte of 0x2A.
        assert_eq!(textured_registry_id(0x502A), Ok(0x12A));
        // 0xFF biases to the last identifier, which is the top of the range.
        assert_eq!(textured_registry_id(0x6FFF), Ok(0x1FF));
        // And zero biases to the first.
        assert_eq!(textured_registry_id(0x7000), Ok(0x100));
    }

    /// The mask is eight bits. A nine-bit mask produces an in-range identifier
    /// for every shipped value and a *different* one, which is why this is
    /// asserted against a word whose bit 8 is set.
    fn the_channel_mask_is_eight_bits_and_never_nine() {
        // Bit 8 belongs to the mid-nibble, not to the channel.
        assert_eq!(textured_registry_id(0x5101), Ok(0x101));
        assert_ne!(textured_registry_id(0x5101), Ok(0x201));
    }

    /// Each class that carries no image says *why*, because the four reasons
    /// mean different things and one of them means the original drew nothing at
    /// all.
    fn every_class_reports_its_own_reason_for_having_no_image() {
        assert_eq!(textured_registry_id(0x0001), Err(Unbound::UntexturedClass));
        assert_eq!(textured_registry_id(0x1001), Err(Unbound::UntexturedClass));
        assert_eq!(textured_registry_id(0x4001), Err(Unbound::UntexturedClass));
        assert_eq!(textured_registry_id(0xA001), Err(Unbound::UntexturedClass));
        assert_eq!(textured_registry_id(0x2001), Err(Unbound::NeverDrawn));
        assert_eq!(
            textured_registry_id(0x35A1),
            Err(Unbound::Class3SelectorRejected)
        );
        assert_eq!(textured_registry_id(0x8001), Err(Unbound::ClassUnrecovered));
        assert_eq!(textured_registry_id(0x9001), Err(Unbound::ClassUnrecovered));
    }

    /// Class `0x3000` resolves through its own split and takes no bias. The two
    /// splits share no field boundary, so reading a class-3 word through the
    /// class-5 split succeeds silently with a different identifier — which is
    /// precisely the failure this test pins.
    fn class_3000_resolves_unbiased_through_its_own_split() {
        // Under the class 0x5000 split this word's channel would be 0xA3 and it
        // would resolve to identifier 0x1A3. Under its own split the index is
        // 0x5A, and the sprite builder hands it to the submitter unbiased.
        assert_eq!(textured_registry_id(0x35A3), Ok(0x5A));
        assert_eq!(textured_registry_id(0x35A0), Ok(0x5A));
        // The two halves are disjoint by construction: no class-3 word can name
        // the upper half and no class-5 word the lower.
        assert!(textured_registry_id(0x3FF0).unwrap() < 0x100);
        assert!(textured_registry_id(0x5000).unwrap() >= 0x100);
        // Only selectors 0 and 3 are admitted by the builder.
        for selector in [1u16, 2, 4, 7, 15] {
            assert_eq!(
                textured_registry_id(0x35A0 | selector),
                Err(Unbound::Class3SelectorRejected),
                "selector {selector}"
            );
        }
    }

    fn an_empty_archive_binds_nothing_and_does_not_panic() {
        let registry = registry_from_closure(&[]);
        let bindings = bind(&[0u8; 64], &registry);
        assert!(bindings.is_empty());
        assert_eq!(
            bindings.resolve(0x5001),
            Err(Unbound::RegistryIdUnbound),
            "an unbuilt registry must refuse rather than resolve"
        );
    }

    fn a_closure_of_unparsable_resources_yields_an_empty_registry() {
        let registry = registry_from_closure(&[("junk".into(), vec![0xFF; 32])]);
        assert!(registry.frame_sets.is_empty());
    }

    /// **The tests' audit, 2026-12-09: 6 tests folded into one table** of
    /// independent rows (the facts of `textured_registry_id` and the empty-closure bindings). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn a_face_image_binds_as_these_rows_say() {
        run_rows(&[
            (
                "a_textured_class_biases_its_low_byte_into_the_upper_half",
                a_textured_class_biases_its_low_byte_into_the_upper_half,
            ),
            (
                "the_channel_mask_is_eight_bits_and_never_nine",
                the_channel_mask_is_eight_bits_and_never_nine,
            ),
            (
                "every_class_reports_its_own_reason_for_having_no_image",
                every_class_reports_its_own_reason_for_having_no_image,
            ),
            (
                "class_3000_resolves_unbiased_through_its_own_split",
                class_3000_resolves_unbiased_through_its_own_split,
            ),
            (
                "an_empty_archive_binds_nothing_and_does_not_panic",
                an_empty_archive_binds_nothing_and_does_not_panic,
            ),
            (
                "a_closure_of_unparsable_resources_yields_an_empty_registry",
                a_closure_of_unparsable_resources_yields_an_empty_registry,
            ),
        ]);
    }
}
