//! What the census knows about one image, and the rules that classify it.
//!
//! Everything here is pure: the archive walk in [`super::walk`] feeds it, and
//! the tests feed it synthetic images.

use std::collections::{BTreeMap, BTreeSet};

use mercs_render::texture::{self, SkyAnimation, Texture};
use mercs_texgen::TextureKey;

/// Where an image is drawn: the placement kinds the census separates.
///
/// **The order is the precedence** an image's primary use is chosen by, when
/// one image is drawn in several ways; the contact sheets and the
/// classification batches group by the primary use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Use {
    /// A face of the backdrop: the resource whose geometry the client binds
    /// by name as the sky (`mercs_app::world`'s backdrop test).
    Sky,
    /// The floor quad, registry identifier `0x14A`, on a map whose `PLNT`
    /// draws it.
    Ground,
    /// A placement of node kind 5: an authored terrain sheet, the kind the
    /// support query walks.
    Terrain,
    /// Node kinds 0 and 1: the box-collided objects, buildings among them.
    Structure,
    /// Node kinds 2 and 7: objects collided by their own faces.
    FaceSet,
    /// Any other node kind.
    OtherWorld,
    /// A placement hidden at load, or hanging off one: a destroyed form,
    /// shown when the object it replaces dies.
    Destroyed,
    /// An actor's model, detail level 1, as an actor the scene spawns.
    Actor,
    /// The same actor's wreck, detail level 2.
    ActorWreck,
    /// Detail level 5 of a chassis the scene spawns: the 3D cockpit, for a
    /// Mech the player may fly.
    Cockpit,
    /// A model the effect pool binds (`XPLO`).
    Effect,
    /// A model the projectile pool binds (`BTHG`).
    Projectile,
}

impl Use {
    pub const ALL: [Use; 12] = [
        Use::Sky,
        Use::Ground,
        Use::Terrain,
        Use::Structure,
        Use::FaceSet,
        Use::OtherWorld,
        Use::Destroyed,
        Use::Actor,
        Use::ActorWreck,
        Use::Cockpit,
        Use::Effect,
        Use::Projectile,
    ];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Use::Sky => "sky",
            Use::Ground => "ground",
            Use::Terrain => "terrain",
            Use::Structure => "structure",
            Use::FaceSet => "face-set",
            Use::OtherWorld => "other-world",
            Use::Destroyed => "destroyed",
            Use::Actor => "actor",
            Use::ActorWreck => "actor-wreck",
            Use::Cockpit => "cockpit",
            Use::Effect => "effect",
            Use::Projectile => "projectile",
        }
    }

    /// The use a world placement of `node_kind` is, before the destroyed
    /// and pool tests override it.
    #[must_use]
    pub fn of_node_kind(node_kind: i16) -> Use {
        match node_kind {
            5 => Use::Terrain,
            0 | 1 => Use::Structure,
            2 | 7 => Use::FaceSet,
            _ => Use::OtherWorld,
        }
    }
}

/// How an image's alpha is drawn, **on the shipped device**.
///
/// The device keeps the alpha's high nibble (`device_alpha`,
/// `docs/formats/cel.md`), so this classifies the sixteen levels the game
/// shows, not the stored byte: a texel at transparency 5 is opaque on the
/// device and counts as opaque here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AlphaMode {
    /// A class A record: palette-indexed, no alpha of its own, never bound.
    NotApplicable,
    /// Drawn opaque: the `mode` word is zero, so the submitter selects the
    /// colour-table variant without alpha, or every texel is at full alpha.
    Opaque,
    /// Every texel fully drawn or fully clear: a cut-out.
    Keyed,
    /// Some texel between the two: blended.
    Graded,
}

impl AlphaMode {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            AlphaMode::NotApplicable => "n/a",
            AlphaMode::Opaque => "opaque",
            AlphaMode::Keyed => "keyed",
            AlphaMode::Graded => "graded",
        }
    }

    /// One letter, for a contact-sheet label.
    #[must_use]
    pub fn letter(self) -> char {
        match self {
            AlphaMode::NotApplicable => '-',
            AlphaMode::Opaque => 'O',
            AlphaMode::Keyed => 'K',
            AlphaMode::Graded => 'G',
        }
    }
}

/// The alpha a class B image is drawn with, and the fraction of its texels
/// the device draws as fully clear.
///
/// `rgba` is the decoded form: straight RGBA, alpha the whole byte. The
/// selector is `mode != 0`, not `mode & 1`; see
/// `mercs_render::texture::Texture::carries_alpha`.
#[must_use]
pub fn alpha_mode(mode_word: u16, rgba: &[u8]) -> (AlphaMode, f64) {
    let texels = rgba.len() / 4;
    if mode_word == 0 || texels == 0 {
        return (AlphaMode::Opaque, 0.0);
    }
    let mut clear = 0usize;
    let mut partial = false;
    let mut any_clear_or_partial = false;
    for texel in rgba.chunks_exact(4) {
        match texture::device_alpha(texel[3]) {
            0 => {
                clear += 1;
                any_clear_or_partial = true;
            }
            255 => {}
            _ => {
                partial = true;
                any_clear_or_partial = true;
            }
        }
    }
    let fraction = clear as f64 / texels as f64;
    let mode = if partial {
        AlphaMode::Graded
    } else if any_clear_or_partial {
        AlphaMode::Keyed
    } else {
        AlphaMode::Opaque
    };
    (mode, fraction)
}

/// How far past `0..=1` a normalised coordinate may land and still count as
/// inside the image: the archive's integer texel counts divided by the
/// image's dimension leave a little rounding at the edges.
pub const TILING_EPSILON: f32 = 1.0e-3;

/// Whether a face's texels, normalised as the submitter normalises them,
/// reach outside the image: whether the face **tiles** its image.
///
/// `texels` are the face's corners in the archive's absolute texel counts.
/// The normalisation is `mercs_render::texture::normalise_face` with the sky
/// still, so a mode-nonzero image's `v` is rebased to the face's own minimum
/// first, exactly as the engine does.
#[must_use]
pub fn face_tiles(
    width: u16,
    height: u16,
    mode_word: u16,
    biased_channel: u16,
    texels: &[[f32; 2]],
) -> bool {
    if width < 2 || height < 2 || texels.is_empty() {
        return false;
    }
    // Only the dimensions and the mode word take part in the normalisation.
    let image = Texture {
        width,
        height,
        mode_word,
        texels: Vec::new(),
    };
    let mut normalised = texels.to_vec();
    texture::normalise_face(&image, biased_channel, SkyAnimation::STILL, &mut normalised);
    normalised
        .iter()
        .flatten()
        .any(|coordinate| *coordinate < -TILING_EPSILON || *coordinate > 1.0 + TILING_EPSILON)
}

/// Everything the census counts about where one image is drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    /// Faces that can show the image, counted once per scene each is in. A
    /// face on an animated identifier counts for every frame of its set; an
    /// actor's face counts for every team's camouflage it can take.
    pub faces: u64,
    /// Of those, the faces whose texels reach outside the image.
    pub tiling_faces: u64,
    /// Faces per use.
    pub by_use: BTreeMap<Use, u64>,
    /// The scenes that draw it.
    pub scenes: BTreeSet<String>,
    /// The maps that draw it: the closure resource carrying the `PLNT`. A
    /// scene with none has no map and adds nothing here.
    pub maps: BTreeSet<String>,
    /// Reached as a frame of a set with more than one frame.
    pub animated: bool,
    /// Bound to the animated sky channel, `0x18C`: the cloud sheet.
    pub sky_channel: bool,
    /// The registry identifiers it was reached through, over all scenes.
    pub registry_ids: BTreeSet<u16>,
}

impl Usage {
    /// Count one face showing this image.
    pub fn add_face(&mut self, use_: Use, tiles: bool, scene: &str, map: &str) {
        self.faces += 1;
        if tiles {
            self.tiling_faces += 1;
        }
        *self.by_use.entry(use_).or_default() += 1;
        if !self.scenes.contains(scene) {
            self.scenes.insert(scene.to_owned());
        }
        if !map.is_empty() && !self.maps.contains(map) {
            self.maps.insert(map.to_owned());
        }
    }

    #[must_use]
    pub fn is_used(&self) -> bool {
        self.faces > 0
    }

    /// The use with the highest precedence, which groups the image on the
    /// sheets and in the batches.
    #[must_use]
    pub fn primary(&self) -> Option<Use> {
        self.by_use.keys().next().copied()
    }

    /// The sky's images: drawn on the backdrop, or on the sky channel.
    #[must_use]
    pub fn is_sky(&self) -> bool {
        self.sky_channel || self.by_use.contains_key(&Use::Sky)
    }

    /// `use:faces` pairs, `;`-separated, in precedence order.
    #[must_use]
    pub fn uses_text(&self) -> String {
        self.by_use
            .iter()
            .map(|(use_, faces)| format!("{}:{faces}", use_.label()))
            .collect::<Vec<_>>()
            .join(";")
    }
}

/// Why an image is not drawn anywhere. Counted, not sheeted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Unused {
    /// Class A: no signature, so the 16-bit residency builder skips it.
    ClassA,
    /// Class B, but the runtime accessor's power-of-two and 128 gate refuses
    /// it.
    FailsDimensionGate,
    /// Class B, and no frame set in the archive appends it.
    NeverAppended,
    /// Appended to some resource's frame set, but no scene's registry binds
    /// it: the resource is in no scene's closure, or its set is bound to no
    /// identifier.
    AppendedNeverBound,
    /// Bound in some scene's registry, but nothing that scene draws reaches
    /// the identifier.
    BoundNotReached,
}

impl Unused {
    pub const ALL: [Unused; 5] = [
        Unused::ClassA,
        Unused::FailsDimensionGate,
        Unused::NeverAppended,
        Unused::AppendedNeverBound,
        Unused::BoundNotReached,
    ];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Unused::ClassA => "class-a",
            Unused::FailsDimensionGate => "fails-dimension-gate",
            Unused::NeverAppended => "never-appended",
            Unused::AppendedNeverBound => "appended-never-bound",
            Unused::BoundNotReached => "bound-not-reached",
        }
    }
}

/// One `CEL` resource, as the census reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageRecord {
    pub id: u16,
    /// Every symbol naming the resource, in symbol-table order.
    pub names: Vec<String>,
    /// `'A'` or `'B'`, or `'?'` for a record that would not scan.
    pub class: char,
    pub width: u16,
    pub height: u16,
    pub passes_dimension_gate: bool,
    /// The class B `mode` word; `None` for class A.
    pub mode_word: Option<u16>,
    pub alpha: AlphaMode,
    /// The fraction of texels the device draws fully clear.
    pub clear_fraction: f64,
    /// Class A texels at the reserved index 255.
    pub reserved_index_texels: u64,
    /// The texture key; class B only. See `mercs_texgen::key`.
    pub key: Option<TextureKey>,
    pub scan_error: Option<String>,
    /// Frame sets, over every resource's own authoring, that append it.
    pub frame_sets: usize,
    /// Scenes whose resolved registry binds it, reached or not.
    pub bound_scenes: usize,
    pub usage: Usage,
}

impl ImageRecord {
    #[must_use]
    pub fn name(&self) -> &str {
        self.names.first().map_or("", String::as_str)
    }

    /// Why it is not drawn, or `None` when it is.
    #[must_use]
    pub fn unused(&self) -> Option<Unused> {
        if self.usage.is_used() {
            return None;
        }
        Some(if self.class != 'B' {
            Unused::ClassA
        } else if !self.passes_dimension_gate {
            Unused::FailsDimensionGate
        } else if self.frame_sets == 0 {
            Unused::NeverAppended
        } else if self.bound_scenes == 0 {
            Unused::AppendedNeverBound
        } else {
            Unused::BoundNotReached
        })
    }
}

/// Split `count` rows into `batches` runs whose sizes differ by at most one.
#[must_use]
pub fn partition(count: usize, batches: usize) -> Vec<std::ops::Range<usize>> {
    let batches = batches.max(1).min(count.max(1));
    let base = count / batches;
    let extra = count % batches;
    let mut out = Vec::with_capacity(batches);
    let mut start = 0;
    for index in 0..batches {
        let size = base + usize::from(index < extra);
        out.push(start..start + size);
        start += size;
    }
    out
}

/// How many classification batches `count` used images make: about a
/// hundred each, never fewer than six or more than eight.
#[must_use]
pub fn batch_count(count: usize) -> usize {
    count.div_ceil(100).clamp(6, 8)
}

/// One CSV field, quoted where it has to be.
#[must_use]
pub fn csv_field(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text.to_owned()
    }
}

/// One CSV row from its fields, ending in a newline.
#[must_use]
pub fn csv_row<S: AsRef<str>>(fields: &[S]) -> String {
    let mut row = fields
        .iter()
        .map(|field| csv_field(field.as_ref()))
        .collect::<Vec<_>>()
        .join(",");
    row.push('\n');
    row
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgba(alphas: &[u8]) -> Vec<u8> {
        alphas.iter().flat_map(|a| [10, 20, 30, *a]).collect()
    }

    /// A mode-zero record is drawn without alpha whatever its bytes say, and
    /// most of them say zero: 110 of a city mission's 154 images carry alpha
    /// zero on every texel. Classifying those as clear would call the
    /// majority of the world transparent.
    #[test]
    fn a_mode_zero_image_is_opaque_whatever_its_alpha_bytes() {
        assert_eq!(
            alpha_mode(0, &rgba(&[0, 0, 0, 0])),
            (AlphaMode::Opaque, 0.0)
        );
    }

    #[test]
    fn full_and_clear_texels_alone_are_keyed() {
        let (mode, clear) = alpha_mode(3, &rgba(&[255, 0, 255, 0]));
        assert_eq!(mode, AlphaMode::Keyed);
        assert!((clear - 0.5).abs() < 1e-9);
    }

    #[test]
    fn a_partial_texel_makes_it_graded() {
        assert_eq!(alpha_mode(3, &rgba(&[255, 128])).0, AlphaMode::Graded);
    }

    /// The device keeps the high nibble: alpha 250 is full and alpha 10 is
    /// clear on the shipped device, so a record whose only intermediate
    /// bytes sit in those bands is keyed on screen.
    #[test]
    fn alpha_is_classified_at_the_device_s_sixteen_levels() {
        assert_eq!(alpha_mode(3, &rgba(&[250, 10])).0, AlphaMode::Keyed);
        assert_eq!(alpha_mode(3, &rgba(&[250, 16])).0, AlphaMode::Graded);
        assert_eq!(alpha_mode(1, &rgba(&[255, 255])).0, AlphaMode::Opaque);
    }

    /// Mode 2 has bit 0 clear and still selects the alpha variant.
    #[test]
    fn mode_two_carries_alpha() {
        assert_eq!(alpha_mode(2, &rgba(&[255, 0])).0, AlphaMode::Keyed);
    }

    #[test]
    fn a_face_inside_its_image_does_not_tile() {
        // Mode zero divides by the dimension less one: 63 is the far edge.
        let texels = [[0.0, 0.0], [63.0, 0.0], [63.0, 63.0]];
        assert!(!face_tiles(64, 64, 0, 0x101, &texels));
    }

    #[test]
    fn a_face_past_its_image_tiles() {
        let texels = [[0.0, 0.0], [640.0, 0.0], [640.0, 63.0]];
        assert!(face_tiles(64, 64, 0, 0x101, &texels));
    }

    /// A mode-nonzero image rebases `v` to the face's own minimum, so a face
    /// sitting far down the image's `v` but spanning less than one image does
    /// not tile; its `u` is not rebased and does.
    #[test]
    fn a_mode_nonzero_face_rebases_v_and_not_u() {
        let far_down = [[0.0, 600.0], [32.0, 600.0], [32.0, 650.0]];
        assert!(!face_tiles(64, 64, 3, 0x101, &far_down));
        let far_across = [[600.0, 0.0], [632.0, 0.0], [632.0, 50.0]];
        assert!(face_tiles(64, 64, 3, 0x101, &far_across));
    }

    #[test]
    fn the_primary_use_follows_the_precedence_order() {
        let mut usage = Usage::default();
        usage.add_face(Use::Actor, false, "s1", "m1");
        usage.add_face(Use::Terrain, true, "s1", "m1");
        usage.add_face(Use::Terrain, false, "s2", "m1");
        assert_eq!(usage.primary(), Some(Use::Terrain));
        assert_eq!(usage.faces, 3);
        assert_eq!(usage.tiling_faces, 1);
        assert_eq!(usage.scenes.len(), 2);
        assert_eq!(usage.maps.len(), 1);
        assert_eq!(usage.uses_text(), "terrain:2;actor:1");
        // A scene with no `PLNT` has no map to count.
        usage.add_face(Use::Effect, false, "s3", "");
        assert_eq!(usage.maps.len(), 1);
        assert_eq!(usage.scenes.len(), 3);
        assert!(!usage.is_sky());
        usage.sky_channel = true;
        assert!(usage.is_sky());
    }

    #[test]
    fn node_kinds_map_to_uses() {
        assert_eq!(Use::of_node_kind(5), Use::Terrain);
        assert_eq!(Use::of_node_kind(0), Use::Structure);
        assert_eq!(Use::of_node_kind(1), Use::Structure);
        assert_eq!(Use::of_node_kind(2), Use::FaceSet);
        assert_eq!(Use::of_node_kind(7), Use::FaceSet);
        assert_eq!(Use::of_node_kind(3), Use::OtherWorld);
    }

    #[test]
    fn an_unused_image_says_why() {
        let mut record = ImageRecord {
            id: 1,
            names: vec!["ROCK".into()],
            class: 'A',
            width: 64,
            height: 64,
            passes_dimension_gate: true,
            mode_word: None,
            alpha: AlphaMode::NotApplicable,
            clear_fraction: 0.0,
            reserved_index_texels: 0,
            key: None,
            scan_error: None,
            frame_sets: 0,
            bound_scenes: 0,
            usage: Usage::default(),
        };
        assert_eq!(record.unused(), Some(Unused::ClassA));
        record.class = 'B';
        assert_eq!(record.unused(), Some(Unused::NeverAppended));
        record.frame_sets = 2;
        assert_eq!(record.unused(), Some(Unused::AppendedNeverBound));
        record.bound_scenes = 4;
        assert_eq!(record.unused(), Some(Unused::BoundNotReached));
        record.passes_dimension_gate = false;
        assert_eq!(record.unused(), Some(Unused::FailsDimensionGate));
        record.usage.add_face(Use::Ground, true, "s", "m");
        assert_eq!(record.unused(), None);
    }

    #[test]
    fn a_partition_covers_every_row_in_runs_of_comparable_size() {
        let runs = partition(705, 7);
        assert_eq!(runs.len(), 7);
        assert_eq!(runs.first().unwrap().start, 0);
        assert_eq!(runs.last().unwrap().end, 705);
        for pair in runs.windows(2) {
            assert_eq!(pair[0].end, pair[1].start);
        }
        let sizes: Vec<usize> = runs.iter().map(ExactSizeIterator::len).collect();
        assert!(sizes.iter().max().unwrap() - sizes.iter().min().unwrap() <= 1);
        assert_eq!(partition(3, 7).len(), 3);
    }

    #[test]
    fn the_batch_count_stays_between_six_and_eight() {
        assert_eq!(batch_count(10), 6);
        assert_eq!(batch_count(700), 7);
        assert_eq!(batch_count(5_000), 8);
    }

    #[test]
    fn csv_fields_are_quoted_only_where_they_must_be() {
        assert_eq!(csv_field("ROCK"), "ROCK");
        assert_eq!(csv_field("a,b"), "\"a,b\"");
        assert_eq!(csv_field("say \"x\""), "\"say \"\"x\"\"\"");
        assert_eq!(csv_row(&["1", "a,b"]), "1,\"a,b\"\n");
    }
}
