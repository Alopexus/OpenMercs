//! **What the 8-bit build's map libraries bind and Titanium's leave out**
//! (wave 5, E5; the owner's Q2 of 2026-10-12): the smoke and fire cards, the
//! road line, the road and the billboard.
//!
//! Titanium ships two builds of the simulation, and each reads its own
//! archive. The 8-bit build's `<map>MAP1` libraries bind two blocks of
//! registry identifiers that the 16-bit archive's libraries leave out:
//!
//! - **the effect cards, `0x196..=0x1B8`**: six looping frame sets of fire
//!   and smoke (`A9FIR4*`, `A9FIR2*`, `A9FIR8*`, `A9SMO2*`, `A9SMO3*`,
//!   `A9SMO6*`), five aliases each with its own period, one-to-one with the
//!   archive's 30 cards `FIR0_0..FIR2_4` and `SMO0_0..SMO2_4`. Four of the
//!   cards are placed: `SMO1_3` and `SMO1_4` over `sig2scn1`'s cooling
//!   towers (and `SMO1_3` on a crashing aircraft's path in `lut2scn1` and
//!   `lut5scn1`), `FIR2_2` and `FIR2_3` in `mcc1scn1` and `lut4scn1`;
//! - **the scenery block, `0x1E5..=0x1EE` and `0x1F2`**: the road line
//!   `TL1LINEB` (`NUM07`), the road `TL1ROADI` (`STRWLD11`, `GRASS` or a
//!   `TERNER` tile by map) and the billboard `S_1BILLB` (the 32-frame
//!   `LRANIM`).
//!
//! In Titanium's build nothing draws on those faces: the identifiers are
//! never bound, and the textured submitter returns without drawing
//! ([`crate::world_repairs::missing_world_image`]). The binding code is the
//! same in both builds (the `BMID` binder, run once at load by the world
//! loader); only the data differs. See `docs/world-assets/effect-cards.md`.
//!
//! **This binds them as the 8-bit libraries bind them**, from
//! [`table`], which a tool generated from the 8-bit archive
//! (`mercs-tool restored-image-table`, [`generate`]), only where the
//! mission's own closure leaves an identifier unbound, and **draws the
//! frames from the 16-bit archive the client loads**, by name: the cards'
//! frames are hi-colour 64×64 there, the scenery's palette images (class A)
//! as in the 8-bit archive. The 8-bit archive is never read at run time.
//!
//! - **Effect cards: Classic's** (`Presentation::effect_cards`,
//!   `MERCS_WORLD_EFFECT_CARDS`). Under Enhanced the faces stay omitted until
//!   the Enhanced effects stream recreates them as lit particle plumes (the
//!   owner, 2026-10-12).
//! - **Scenery: a correction in both presets** ("Yes, we should restore the
//!   road line and the billboard"). `MERCS_WORLD_UNBOUND=omit` is the
//!   control, Titanium's picture.
//!
//! **Animated by the registry's frame clock.** The restored identifiers are
//! added to the mission's registry ([`Restorer::finish`]), so the per-update
//! pass that already advances every identifier
//! (`mercs_formats::image_registry::RegistryClock`, `0x10001C74`) advances
//! them at their authored periods, and a draw shows the frame the clock is
//! on ([`Restored::shown`]), as the class-7 arm asks `0x1000219E` for the
//! current frame on every draw.

pub mod generate;
#[rustfmt::skip]
pub mod table;

use std::collections::{HashMap, HashSet};
use std::ops::RangeInclusive;

use mercs_assets::texture::{self, DecodedTexture};
use mercs_formats::cel::CelClass;
use mercs_formats::image_registry::{
    FrameSet, ImageAppendRecord, ImageReferenceForm, RegistryAuthoring, RegistryClock,
    RegistryIdState,
};
use mercs_formats::palette::Palette;
use mercs_formats::prj_directory;
use mercs_render::math::Vec3;
use mercs_render::raster::Face;
use mercs_render::texture::{Texture, device_alpha};

/// The effect cards' identifiers: the 30-card block every 8-bit map library
/// but `SPA2MAP1` binds.
pub const EFFECT_CARD_IDS: RangeInclusive<u16> = 0x196..=0x1B8;

/// The road, road-line and planet identifiers of the scenery block; the
/// billboard's is [`BILLBOARD_ID`].
pub const SCENERY_IDS: RangeInclusive<u16> = 0x1E5..=0x1EE;

/// The billboard's animation, `LRANIM01..32`.
pub const BILLBOARD_ID: u16 = 0x1F2;

/// **The fire cards' identifiers**, `FIR0_0..FIR2_4`: the three fire frame
/// sets `A9FIR4*`, `A9FIR2*` and `A9FIR8*`, five aliases each (the table's
/// first fifteen; `the_fire_cards_are_the_fire_frame_sets` holds it to the
/// table). The 8-bit build paints their frames in its fire ramp, palette
/// entries its light tables hold at full colour at every level.
pub const FIRE_CARD_IDS: RangeInclusive<u16> = 0x196..=0x1A4;

/// **Whether a restored identifier is drawn at its full colour under
/// Classic** (wave 5, stage 2, K6; Q12, the coordinator's recommendation,
/// not objected to): the fire cards and the billboard, which glowed in the
/// 8-bit original's dark scenes because every palette entry their 8-bit
/// frames use is one its light tables hold at every level (`LUMA`, see
/// `docs/formats/palette.md`). The 16-bit frames are hi-colour and the
/// 16-bit build lights them like the ground, so they lose that glow unless
/// the draw holds them at full. **The smoke stays lit** (the owner, Q11:
/// "This smoke looks ok").
#[must_use]
pub fn glows(registry_id: u16) -> bool {
    FIRE_CARD_IDS.contains(&registry_id) || registry_id == BILLBOARD_ID
}

/// **A card turned to face `eye`** (wave 5, stage 2, K6; the owner's Q11
/// and Q12 of 2026-10-14): about the vertical through the centre of its
/// corners, so its base stays where it is and level, and its drawn side
/// turns to the eye's bearing. **Cylindrical, not a full billboard**: these
/// are columns of smoke and fire standing on a source (a tower's top, the
/// ground, a wreck's path), and a vertical axis keeps each upright on its
/// source from every side; turned about its base towards an eye above, a
/// column would lean its top off its source towards the eye. Seen level it
/// is what the death explosion's full billboard does (ADR 0039: "seen
/// level, the card turns about the vertical only").
///
/// The turn is a rotation (determinant one), so the winding, the texels and
/// the frame are the card's and it is never drawn mirrored; its normal
/// points at the eye's bearing, so the back-face cull keeps it from every
/// side and from above, until the eye stands exactly over its axis, where
/// it is edge-on and covers nothing. A face with no horizontal normal (one
/// lying flat), or an eye on its axis, is returned as it is.
#[must_use]
pub fn facing(face: &Face, eye: Vec3) -> Face {
    let live = face.live_positions();
    let Some(normal) = face.normal() else {
        return *face;
    };
    let count = live.len() as f32;
    let (sx, sz) = live
        .iter()
        .fold((0.0f32, 0.0f32), |(x, z), p| (x + p.x, z + p.z));
    let (cx, cz) = (sx / count, sz / count);
    let horizontal = (normal.x * normal.x + normal.z * normal.z).sqrt();
    let length = (horizontal * horizontal + normal.y * normal.y).sqrt();
    let (tx, tz) = (eye.x - cx, eye.z - cz);
    let towards = (tx * tx + tz * tz).sqrt();
    // Lying flat, an eye on the axis, or a corner not a number: as it is.
    let turnable = horizontal > length * 1e-3 && towards > 0.0;
    if !turnable {
        return *face;
    }
    let (ax, az) = (normal.x / horizontal, normal.z / horizontal);
    let (bx, bz) = (tx / towards, tz / towards);
    // The turn that takes the card's bearing `a` onto the eye's `b`, as a
    // rotation of `(x, z)`.
    let (cos, sin) = (ax * bx + az * bz, ax * bz - az * bx);
    let mut turned = *face;
    for corner in &mut turned.positions[..live.len()] {
        let (dx, dz) = (corner.x - cx, corner.z - cz);
        corner.x = cx + dx * cos - dz * sin;
        corner.z = cz + dx * sin + dz * cos;
    }
    turned
}

/// **The palette slot the scenery's palette images are decoded through**:
/// the day stage's base. The stage table at `0x10090120` names slot 0 for
/// the day (see [`crate::palette_flash`]), and the 8-bit build writes a
/// class A image's indices to its eight-bit display, which shows them
/// through the base. The original's clock starts at the planet's own start
/// phase and not always at noon, so on a planet that starts at dawn, dusk
/// or night the 8-bit build would show these images through slot 4 or 8.
/// This project decodes through slot 0 on every planet, as the 16-bit
/// build's own palette-coloured faces read a palette filled once a mission
/// from slot 0 whatever the stage (`0x10004D5D`;
/// `docs/formats/palette.md`, the corrections of 2026-12-20).
pub const SCENERY_PALETTE_SLOT: usize = 0;

/// Which of the two blocks an identifier is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    /// [`EFFECT_CARD_IDS`]: Classic's, under its own setting.
    EffectCard,
    /// [`SCENERY_IDS`] and [`BILLBOARD_ID`]: a correction in both presets.
    Scenery,
}

/// The block an identifier is in, or `None` for one this restores nothing of.
#[must_use]
pub fn category(registry_id: u16) -> Option<Category> {
    if EFFECT_CARD_IDS.contains(&registry_id) {
        Some(Category::EffectCard)
    } else if SCENERY_IDS.contains(&registry_id) || registry_id == BILLBOARD_ID {
        Some(Category::Scenery)
    } else {
        None
    }
}

/// One frame set of the generated table: its images by name, in frame
/// order, and the size of its first frame in the 8-bit archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableFrameSet {
    pub frames: &'static [&'static str],
    pub size_8bit: [u16; 2],
}

/// One identifier as an 8-bit library binds it: its frame set (an index
/// into [`table::FRAME_SETS`]), its period in ticks and its playback mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableBinding {
    pub id: u16,
    pub set: usize,
    pub period: u16,
    pub mode: i16,
}

/// One 8-bit library that binds anything in the two blocks, and which of
/// [`table::PROFILES`] it binds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableLibrary {
    pub name: &'static str,
    pub profile: usize,
}

/// Which blocks a mission's world restores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Restore {
    /// The effect cards, [`Category::EffectCard`].
    pub effect_cards: bool,
    /// The road line, the road and the billboard, [`Category::Scenery`].
    pub scenery: bool,
}

impl Restore {
    /// Whether this restores `category`.
    #[must_use]
    pub fn takes(self, category: Category) -> bool {
        match category {
            Category::EffectCard => self.effect_cards,
            Category::Scenery => self.scenery,
        }
    }
}

/// One identifier a mission's world restored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestoredId {
    pub registry_id: u16,
    pub category: Category,
    /// The 8-bit library the binding is the one of, upper-cased.
    pub library: String,
    /// Per frame, the index into the world's images, in frame order, up to
    /// the first image the 16-bit archive cannot serve.
    pub frames: Vec<usize>,
    /// The 16-bit archive's `CEL` identifiers of those frames.
    pub image_ids: Vec<u16>,
    pub period: u16,
    pub mode: i16,
    /// The first frame's size in the 8-bit archive and in the 16-bit one.
    pub size_8bit: [u16; 2],
    pub size_16bit: [u16; 2],
}

impl RestoredId {
    /// **Its frames' `CEL` names**, in frame order, as [`table`] binds it in
    /// its library (wave 5, P10: Enhanced's remade images find a restored
    /// palette image by its name); as many as [`RestoredId::frames`].
    #[must_use]
    pub fn frame_names(&self) -> Vec<&'static str> {
        let set = table::LIBRARIES
            .iter()
            .find(|library| library.name.eq_ignore_ascii_case(&self.library))
            .and_then(|library| {
                table::PROFILES[library.profile]
                    .iter()
                    .find(|binding| binding.id == self.registry_id)
            })
            .map(|binding| table::FRAME_SETS[binding.set].frames);
        set.map(|frames| frames.iter().take(self.frames.len()).copied().collect())
            .unwrap_or_default()
    }
}

/// What a mission's world restored, kept for the draw and the load log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Restored {
    pub ids: Vec<RestoredId>,
    /// Faces whose texels [`Restorer::adjust`] rescaled to the 16-bit frame.
    pub rescaled_faces: usize,
}

impl Restored {
    /// The restored identifier `channel` names, if any.
    #[must_use]
    pub fn get(&self, channel: u16) -> Option<&RestoredId> {
        self.ids.iter().find(|id| id.registry_id == channel)
    }

    /// Whether a world face on `channel` changes its image as the clock runs.
    #[must_use]
    pub fn animates(&self, channel: u16) -> bool {
        self.get(channel).is_some_and(|id| id.frames.len() > 1)
    }

    /// **A world face as it is drawn now**: on a restored animated
    /// identifier, the frame `clock` is on; any other face as it is.
    #[must_use]
    pub fn shown(&self, mut face: Face, clock: &RegistryClock) -> Face {
        if self.ids.is_empty() || category(face.channel).is_none() {
            return face;
        }
        if let Some(id) = self.get(face.channel).filter(|id| id.frames.len() > 1)
            && let Some(frame) = clock.shown_frame(id.registry_id)
            && let Some(image) = id.frames.get(frame)
        {
            face.image = Some(*image);
        }
        face
    }

    /// **Whether `channel` is one of the restored smoke and fire cards.**
    #[must_use]
    pub fn is_card(&self, channel: u16) -> bool {
        category(channel) == Some(Category::EffectCard) && self.get(channel).is_some()
    }

    /// **The restored cards among `faces` turned to face `eye`** ([`facing`];
    /// wave 5, stage 2, K6); every other face as it is.
    pub fn face_cards(&self, faces: &mut [Face], eye: Vec3) {
        if !self
            .ids
            .iter()
            .any(|id| id.category == Category::EffectCard)
        {
            return;
        }
        for face in faces.iter_mut().filter(|face| self.is_card(face.channel)) {
            *face = facing(face, eye);
        }
    }

    /// **The restored identifiers that [`glows`]**: the channels a Classic
    /// flight draws at full colour.
    #[must_use]
    pub fn glowing(&self) -> Vec<u16> {
        self.ids
            .iter()
            .map(|id| id.registry_id)
            .filter(|id| glows(*id))
            .collect()
    }

    /// The load log's line.
    #[must_use]
    pub fn report(&self) -> String {
        if self.ids.is_empty() {
            return "restored images: none bound (no face here names an identifier the 8-bit build's libraries bind and this archive's leave out)".to_owned();
        }
        let what: Vec<String> = self
            .ids
            .iter()
            .map(|id| {
                format!(
                    "{:#05x} {} {} frame{} every {} ticks from {}",
                    id.registry_id,
                    match id.category {
                        Category::EffectCard => "card",
                        Category::Scenery => "scenery",
                    },
                    id.frames.len(),
                    if id.frames.len() == 1 { "" } else { "s" },
                    id.period,
                    id.library
                )
            })
            .collect();
        format!(
            "restored images: {} identifiers bound as the 8-bit build's libraries bind them ({}); {} card faces' texels rescaled to the 16-bit frame",
            self.ids.len(),
            what.join(", "),
            self.rescaled_faces
        )
    }
}

/// The table's bindings for a closure's libraries, for the identifiers its
/// registry leaves unbound, in closure order (the first library to bind an
/// identifier wins).
fn candidates(
    closure: &[(String, Vec<u8>)],
    registry: &RegistryAuthoring,
    restore: Restore,
) -> HashMap<u16, (TableBinding, &'static str)> {
    let mut out = HashMap::new();
    for (name, _) in closure {
        let Some(library) = table::LIBRARIES
            .iter()
            .find(|library| library.name.eq_ignore_ascii_case(name))
        else {
            continue;
        };
        for binding in table::PROFILES[library.profile] {
            let Some(category) = category(binding.id) else {
                continue;
            };
            let unbound = registry.id(binding.id).is_none_or(|state| state.state < 0);
            if restore.takes(category)
                && unbound
                && !table::FRAME_SETS[binding.set].frames.is_empty()
            {
                out.entry(binding.id).or_insert((*binding, library.name));
            }
        }
    }
    out
}

/// Binds the restored identifiers as a world's faces ask for them, decoding
/// each frame set once, the first time a face names it.
pub struct Restorer<'a> {
    archive: &'a [u8],
    closure: &'a [(String, Vec<u8>)],
    candidates: HashMap<u16, (TableBinding, &'static str)>,
    /// The 16-bit archive's `CEL` symbols, upper-cased, and its entries.
    cels: Option<(
        HashMap<String, u16>,
        HashMap<u16, prj_directory::PrjResourceEntry>,
    )>,
    palette: Option<Option<Palette>>,
    decoded: HashMap<u16, Option<usize>>,
    restored: Vec<RestoredId>,
    failed: HashSet<u16>,
    rescaled_faces: usize,
}

impl<'a> Restorer<'a> {
    /// Prepare to restore what `restore` asks for over a closure whose own
    /// libraries resolved to `registry`.
    #[must_use]
    pub fn new(
        archive: &'a [u8],
        closure: &'a [(String, Vec<u8>)],
        registry: &RegistryAuthoring,
        restore: Restore,
    ) -> Self {
        Self {
            archive,
            closure,
            candidates: candidates(closure, registry, restore),
            cels: None,
            palette: None,
            decoded: HashMap::new(),
            restored: Vec::new(),
            failed: HashSet::new(),
            rescaled_faces: 0,
        }
    }

    /// Whether there is anything to restore at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.candidates.is_empty()
    }

    /// **The image a textured face draws through its restored binding**, its
    /// first frame, or `None` where the face's identifier is not one this
    /// restores (or none of its frames can be served). New images are
    /// appended to `images`, so no image already in it moves.
    pub fn image(&mut self, surface_word: u16, images: &mut Vec<Texture>) -> Option<usize> {
        if self.candidates.is_empty() || !matches!(surface_word >> 12, 5..=7) {
            return None;
        }
        let registry_id = mercs_assets::face_images::textured_registry_id(surface_word).ok()?;
        if let Some(id) = self
            .restored
            .iter()
            .find(|id| id.registry_id == registry_id)
        {
            return id.frames.first().copied();
        }
        if self.failed.contains(&registry_id) {
            return None;
        }
        let (binding, library) = *self.candidates.get(&registry_id)?;
        let set = table::FRAME_SETS[binding.set];
        let mut frames = Vec::new();
        let mut image_ids = Vec::new();
        let mut size_16bit = [0, 0];
        for name in set.frames {
            let Some((cel, index)) = self.frame(name, images) else {
                break;
            };
            if frames.is_empty() {
                size_16bit = [images[index].width, images[index].height];
            }
            frames.push(index);
            image_ids.push(cel);
        }
        if frames.is_empty() {
            self.failed.insert(registry_id);
            return None;
        }
        let first = frames[0];
        self.restored.push(RestoredId {
            registry_id,
            category: category(registry_id)?,
            library: library.to_ascii_uppercase(),
            frames,
            image_ids,
            period: binding.period,
            mode: binding.mode,
            size_8bit: set.size_8bit,
            size_16bit,
        });
        Some(first)
    }

    /// One frame by name: its `CEL` identifier in the 16-bit archive and its
    /// index in `images`, decoded once.
    fn frame(&mut self, name: &str, images: &mut Vec<Texture>) -> Option<(u16, usize)> {
        let archive = self.archive;
        let (symbols, entries) = self.cels.get_or_insert_with(|| {
            let group =
                prj_directory::parse_group(archive, mercs_assets::face_images::IMAGE_GROUP).ok();
            let symbols = group
                .iter()
                .flat_map(|group| &group.symbols)
                .map(|symbol| (symbol.name.to_ascii_uppercase(), symbol.resource_id))
                .collect();
            let entries = group
                .iter()
                .flat_map(|group| &group.resources)
                .map(|entry| (entry.id, entry.clone()))
                .collect();
            (symbols, entries)
        });
        let cel = *symbols.get(&name.to_ascii_uppercase())?;
        if let Some(done) = self.decoded.get(&cel) {
            return done.map(|index| (cel, index));
        }
        let content = entries
            .get(&cel)
            .and_then(|entry| prj_directory::resource_content(archive, entry).ok());
        let closure = self.closure;
        let palette = self
            .palette
            .get_or_insert_with(|| {
                crate::palette_flash::slots_for(archive, closure)
                    .and_then(|slots| slots.palette(SCENERY_PALETTE_SLOT).cloned())
            })
            .as_ref();
        let texture = content.and_then(|content| drawable(content, palette));
        let index = texture.map(|texture| {
            images.push(texture);
            images.len() - 1
        });
        self.decoded.insert(cel, index);
        index.map(|index| (cel, index))
    }

    /// **A restored card's texels, mapped onto the 16-bit frame.** The two
    /// smoke cards `SMO1_3` and `SMO1_4` are texelled `0..82 × 0..102`, the
    /// whole of the 8-bit archive's 83×103 smoke frame, and the 16-bit
    /// archive's frames are the same pictures resampled to 64×64 (the
    /// contact sheets of both). On the 64×64 frame those texels would tile
    /// it 1.3 by 1.6 times. Titanium's artists re-authored the two fire
    /// cards for the 64×64 frame (`FIR2_2` is `0..59 × 0..89` in the 8-bit
    /// archive and `0..63 × 0..63` in the 16-bit one), and the smoke cards
    /// are mapped the same way: a face whose texels span exactly its 8-bit
    /// frame, `0..w8-1 × 0..h8-1`, is rescaled to span `0..w16-1 × 0..h16-1`.
    /// Any other face keeps the texels it was authored with.
    pub fn adjust(&mut self, face: &mut Face) {
        let Some(id) = self
            .restored
            .iter()
            .find(|id| id.registry_id == face.channel)
        else {
            return;
        };
        let ([w8, h8], [w16, h16]) = (id.size_8bit, id.size_16bit);
        if [w8, h8] == [w16, h16] || w8 < 2 || h8 < 2 || w16 < 2 || h16 < 2 {
            return;
        }
        let corners = &face.texels[..face.corners];
        let fold = |axis: usize, pick: fn(f32, f32) -> f32, from: f32| {
            corners.iter().map(|t| t[axis]).fold(from, pick)
        };
        let spans = fold(0, f32::min, f32::MAX) == 0.0
            && fold(1, f32::min, f32::MAX) == 0.0
            && fold(0, f32::max, f32::MIN) == f32::from(w8 - 1)
            && fold(1, f32::max, f32::MIN) == f32::from(h8 - 1);
        if !spans {
            return;
        }
        let scale = [
            f32::from(w16 - 1) / f32::from(w8 - 1),
            f32::from(h16 - 1) / f32::from(h8 - 1),
        ];
        for texel in &mut face.texels[..face.corners] {
            texel[0] *= scale[0];
            texel[1] *= scale[1];
        }
        self.rescaled_faces += 1;
    }

    /// **Add the restored identifiers to the mission's registry**, each on a
    /// frame set of its own appended after the authored ones, bound (its
    /// state 1) on frame 0 with its table period and mode, so the clock started
    /// over the registry advances them; and hand back what was restored.
    pub fn finish(mut self, registry: &mut RegistryAuthoring) -> Restored {
        self.restored.sort_by_key(|id| id.registry_id);
        for id in &self.restored {
            let index = registry.frame_sets.len();
            registry.frame_sets.push(FrameSet {
                index,
                frames: id
                    .image_ids
                    .iter()
                    .map(|cel| ImageAppendRecord {
                        chunk_offset: 0,
                        image_id: i16::try_from(*cel).unwrap_or(i16::MAX),
                        form: ImageReferenceForm::Direct,
                        name: String::new(),
                        name_unterminated: false,
                    })
                    .collect(),
            });
            let state = RegistryIdState {
                registry_id: id.registry_id,
                frame_set: Some(index),
                frame: 0,
                period: id.period,
                mode: id.mode,
                state: 1,
            };
            match registry
                .ids
                .binary_search_by_key(&id.registry_id, |s| s.registry_id)
            {
                Ok(at) => registry.ids[at] = state,
                Err(at) => registry.ids.insert(at, state),
            }
        }
        Restored {
            ids: self.restored,
            rescaled_faces: self.rescaled_faces,
        }
    }
}

/// One frame as the client draws it: a hi-colour (class B) frame as every
/// archive image is drawn, through the runtime accessor's size gate; a
/// palette (class A) frame through `palette` with its reserved index clear
/// ([`texture::decode_keyed`]).
///
/// **A palette frame has no mode word**, and the mode word chooses how the
/// device normalises a face's texels and whether it blends. Such a frame is
/// given the word a hi-colour frame of the same content carries: `1` where
/// a texel is keyed clear, so it blends and takes the rebased path every
/// alpha-carrying image takes; `0` where none is, so it draws opaque on the
/// other path, as an opaque hi-colour image does.
fn drawable(content: &[u8], palette: Option<&Palette>) -> Option<Texture> {
    let decoded: DecodedTexture = match mercs_formats::cel::scan(content).ok()?.class {
        CelClass::B => texture::decode(content, None).ok()?,
        CelClass::A => texture::decode_keyed(content, palette?).ok()?,
    };
    if !decoded.passes_dimension_gate {
        return None;
    }
    match decoded.mode_word {
        Some(_) => Texture::from_decoded(&decoded),
        None => {
            let texels: Vec<[u8; 4]> = decoded
                .image
                .pixels
                .chunks_exact(4)
                .map(|p| [p[0], p[1], p[2], device_alpha(p[3])])
                .collect();
            let keyed = texels.iter().any(|t| t[3] == 0);
            Some(Texture {
                width: decoded.image.width,
                height: decoded.image.height,
                mode_word: u16::from(keyed),
                texels,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blocks_are_the_cards_and_the_scenery() {
        assert_eq!(category(0x195), None);
        assert_eq!(category(0x196), Some(Category::EffectCard));
        assert_eq!(category(0x1AD), Some(Category::EffectCard));
        assert_eq!(category(0x1B8), Some(Category::EffectCard));
        assert_eq!(category(0x1B9), None);
        assert_eq!(category(0x1E5), Some(Category::Scenery));
        assert_eq!(category(0x1EE), Some(Category::Scenery));
        assert_eq!(category(0x1EF), None);
        assert_eq!(category(0x1F2), Some(Category::Scenery));
        assert_eq!(category(0xAD), None, "the unbiased half is the sprites'");
    }

    /// The committed table holds the four placed cards' bindings as the
    /// research read them in `SIG2MAP1`.
    #[test]
    fn the_table_binds_sig2s_cards_as_the_8_bit_library_does() {
        let library = table::LIBRARIES
            .iter()
            .find(|l| l.name == "SIG2MAP1")
            .expect("SIG2MAP1 is in the table");
        let profile = table::PROFILES[library.profile];
        let binding = |id: u16| *profile.iter().find(|b| b.id == id).expect("bound");
        for (id, period, first, size) in [
            (0x1A2, 16, "A9FIR801", [60, 90]),
            (0x1A3, 18, "A9FIR801", [60, 90]),
            (0x1AD, 20, "A9SMO301", [83, 103]),
            (0x1AE, 21, "A9SMO301", [83, 103]),
        ] {
            let b = binding(id);
            assert_eq!((b.period, b.mode), (period, 1), "{id:#x}");
            let set = table::FRAME_SETS[b.set];
            assert_eq!(set.frames.len(), 19, "{id:#x}");
            assert_eq!(set.frames[0], first);
            assert_eq!(set.size_8bit, size);
        }
        assert!(
            !table::LIBRARIES.iter().any(|l| l.name == "SPA2MAP1"),
            "the one library that binds neither block"
        );
    }

    fn card(texels: [[f32; 2]; 4]) -> Face {
        let mut face = Face::triangle([mercs_render::math::Vec3::new(0.0, 0.0, 0.0); 3], [0, 0, 0]);
        face.corners = 4;
        face.channel = 0x1AD;
        face.texels[..4].copy_from_slice(&texels);
        face
    }

    fn restorer_with(size_8bit: [u16; 2], size_16bit: [u16; 2]) -> Restorer<'static> {
        let mut restorer = Restorer::new(
            &[],
            &[],
            &RegistryAuthoring::default(),
            Restore {
                effect_cards: true,
                scenery: true,
            },
        );
        restorer.restored.push(RestoredId {
            registry_id: 0x1AD,
            category: Category::EffectCard,
            library: "SIG2MAP1".to_owned(),
            frames: vec![0, 1],
            image_ids: vec![644, 645],
            period: 20,
            mode: 1,
            size_8bit,
            size_16bit,
        });
        restorer
    }

    /// A card texelled over its whole 8-bit frame spans the whole 16-bit
    /// frame; one authored otherwise is left alone.
    #[test]
    fn a_card_spanning_its_8_bit_frame_spans_the_16_bit_one() {
        let mut restorer = restorer_with([83, 103], [64, 64]);
        let mut face = card([[0.0, 102.0], [0.0, 0.0], [82.0, 0.0], [82.0, 102.0]]);
        restorer.adjust(&mut face);
        assert_eq!(
            &face.texels[..4],
            &[[0.0, 63.0], [0.0, 0.0], [63.0, 0.0], [63.0, 63.0]]
        );
        let mut fire = card([[0.0, 63.0], [0.0, 0.0], [63.0, 0.0], [63.0, 63.0]]);
        let before = fire.texels;
        restorer.adjust(&mut fire);
        assert_eq!(fire.texels, before, "re-authored for 64x64 already");
        assert_eq!(restorer.rescaled_faces, 1);
        let mut same = restorer_with([64, 64], [64, 64]);
        let mut road = card([[0.0, 63.0], [0.0, 0.0], [63.0, 0.0], [63.0, 63.0]]);
        same.adjust(&mut road);
        assert_eq!(road.texels, before);
    }

    /// The finished registry carries each restored identifier bound, on a
    /// frame set of its own, and the clock steps it at its period.
    #[test]
    fn a_restored_identifier_runs_on_the_clock() {
        let restorer = restorer_with([83, 103], [64, 64]);
        let mut registry = RegistryAuthoring::default();
        let restored = restorer.finish(&mut registry);
        let state = registry.id(0x1AD).expect("bound");
        assert_eq!((state.state, state.mode, state.period), (1, 1, 20));
        let mut clock = RegistryClock::new(&registry);
        let face = card([[0.0; 2]; 4]);
        assert_eq!(restored.shown(face, &clock).image, Some(0));
        clock.advance(100);
        clock.advance(120);
        assert_eq!(restored.shown(face, &clock).image, Some(1));
        clock.advance(140);
        assert_eq!(
            restored.shown(face, &clock).image,
            Some(0),
            "two frames loop"
        );
        let mut other = face;
        other.channel = 0x150;
        other.image = Some(7);
        assert_eq!(restored.shown(other, &clock).image, Some(7));
    }

    /// **The fire cards are the table's fire frame sets**, in every library:
    /// each identifier in [`FIRE_CARD_IDS`] binds an `A9FIR` set, no other
    /// card does, and the billboard binds `LRANIM`; so [`glows`] takes the
    /// fire and the billboard and leaves the smoke lit.
    #[test]
    fn the_fire_cards_are_the_fire_frame_sets() {
        let mut fire = 0;
        for profile in table::PROFILES {
            for binding in *profile {
                let first = table::FRAME_SETS[binding.set].frames.first().copied();
                let is_fire = first.is_some_and(|name| name.starts_with("A9FIR"));
                if category(binding.id) == Some(Category::EffectCard) {
                    assert_eq!(
                        FIRE_CARD_IDS.contains(&binding.id),
                        is_fire,
                        "{:#x}: {first:?}",
                        binding.id
                    );
                    fire += usize::from(is_fire);
                }
                if binding.id == BILLBOARD_ID {
                    assert!(first.is_some_and(|name| name.starts_with("LRANIM")));
                }
            }
        }
        assert!(fire > 0);
        assert!(glows(0x1A2) && glows(0x1A3) && glows(BILLBOARD_ID));
        assert!(!glows(0x1AD) && !glows(0x1AE), "the smoke stays lit");
        assert!(!glows(0x1E5), "the road line is lit");
    }

    /// A vertical card facing `-z` (seen from the south), its base at
    /// `y = 0` and centred on `(cx, cz)`, as `SIG2ARE2#9` stands.
    fn standing_card(cx: f32, cz: f32) -> Face {
        let at = |x: f32, y: f32| Vec3::new(cx + x, y, cz);
        let mut face = Face::triangle(
            [at(800.0, 0.0), at(-800.0, 0.0), at(-800.0, 2000.0)],
            [0; 3],
        );
        face.positions[3] = at(800.0, 2000.0);
        face.corners = 4;
        face.channel = 0x1AD;
        face.texels[..4].copy_from_slice(&[[63.0, 63.0], [0.0, 63.0], [0.0, 0.0], [63.0, 0.0]]);
        face
    }

    /// **A card turns to face the eye, from every side and from above**
    /// (K6): about the vertical through its centre, its base fixed and level,
    /// its corners at their heights and distances from the axis, its texels
    /// its own; its normal on the eye's bearing, so the cull keeps it; seen
    /// from its own front it does not move; and an eye exactly over it, or a
    /// card lying flat, leaves it as it is.
    #[test]
    fn a_card_turns_about_its_base_to_face_the_eye() {
        let (cx, cz) = (16_069.0f32, 103_600.0f32);
        let card = standing_card(cx, cz);
        let normal = card.normal().unwrap();
        assert!(normal.z < 0.0 && normal.x.abs() < 1e-3, "{normal:?}");
        let base_mid = |face: &Face| {
            let p = face.live_positions();
            Vec3::new((p[0].x + p[1].x) / 2.0, p[0].y, (p[0].z + p[1].z) / 2.0)
        };
        for step in 0..16 {
            let bearing = step as f32 * std::f32::consts::TAU / 16.0;
            for height in [0.0f32, 5_000.0, 40_000.0] {
                let eye = Vec3::new(
                    cx + 30_000.0 * bearing.sin(),
                    height,
                    cz - 30_000.0 * bearing.cos(),
                );
                let turned = facing(&card, eye);
                let n = turned.normal().unwrap();
                let h = (n.x * n.x + n.z * n.z).sqrt();
                let (tx, tz) = (eye.x - cx, eye.z - cz);
                let t = (tx * tx + tz * tz).sqrt();
                let along = (n.x * tx + n.z * tz) / (h * t);
                assert!(along > 0.9999, "bearing {step} height {height}: {along}");
                // The cull: the drawn side faces the eye.
                let p0 = turned.positions[0];
                let back = n.x * (p0.x - eye.x) + n.y * (p0.y - eye.y) + n.z * (p0.z - eye.z);
                assert!(back < 0.0, "bearing {step} height {height}: culled");
                let (b0, b1) = (base_mid(&card), base_mid(&turned));
                assert!((b0.x - b1.x).abs() < 0.05 && (b0.z - b1.z).abs() < 0.05);
                for (before, after) in card.positions[..4].iter().zip(&turned.positions[..4]) {
                    assert_eq!(before.y, after.y);
                    let r = |p: &Vec3| ((p.x - cx).powi(2) + (p.z - cz).powi(2)).sqrt();
                    assert!((r(before) - r(after)).abs() < 0.05);
                }
                assert_eq!(turned.texels, card.texels);
                assert_eq!(turned.channel, card.channel);
            }
        }
        // From its own front, nothing moves.
        let south = facing(&card, Vec3::new(cx, 1_000.0, cz - 50_000.0));
        for (before, after) in card.positions[..4].iter().zip(&south.positions[..4]) {
            assert!((before.x - after.x).abs() < 0.05 && (before.z - after.z).abs() < 0.05);
        }
        // Straight overhead, and a card lying flat, as they are.
        assert_eq!(facing(&card, Vec3::new(cx, 90_000.0, cz)), card);
        let mut flat = card;
        for corner in &mut flat.positions[..4] {
            corner.z = cz + (corner.y - 1_000.0);
            corner.y = 0.0;
        }
        assert_eq!(facing(&flat, Vec3::new(cx + 9_000.0, 500.0, cz)), flat);
    }

    /// **Only the restored cards turn**: a restored scenery face and an
    /// unrestored face on a card's identifier stay as they are, and the
    /// glowing identifiers are the fire's and the billboard's.
    #[test]
    fn only_the_restored_cards_turn_and_only_fire_glows() {
        let id = |registry_id: u16, category: Category| RestoredId {
            registry_id,
            category,
            library: "LUT4MAP1".to_owned(),
            frames: vec![0, 1],
            image_ids: vec![1, 2],
            period: 16,
            mode: 1,
            size_8bit: [60, 90],
            size_16bit: [64, 64],
        };
        let restored = Restored {
            ids: vec![
                id(0x1A2, Category::EffectCard),
                id(0x1AD, Category::EffectCard),
                id(0x1E5, Category::Scenery),
                id(BILLBOARD_ID, Category::Scenery),
            ],
            rescaled_faces: 0,
        };
        let eye = Vec3::new(40_000.0, 1_000.0, 0.0);
        let card = standing_card(0.0, 0.0);
        let mut road = card;
        road.channel = 0x1E5;
        let mut unrestored = card;
        unrestored.channel = 0x1A9;
        let mut faces = [card, road, unrestored];
        restored.face_cards(&mut faces, eye);
        assert_eq!(faces[0], facing(&card, eye));
        assert_ne!(faces[0], card);
        assert_eq!(faces[1], road);
        assert_eq!(faces[2], unrestored);
        assert_eq!(restored.glowing(), vec![0x1A2, BILLBOARD_ID]);
        let mut none = [card];
        Restored::default().face_cards(&mut none, eye);
        assert_eq!(none[0], card);
    }

    /// A restored identifier's frames by name, as its library binds them:
    /// buz1's road line is `NUM07`, sol1's billboard the 32 `LRANIM` frames.
    #[test]
    fn a_restored_identifier_names_its_frames() {
        let id = |library: &str, registry_id: u16, frames: usize| RestoredId {
            registry_id,
            category: Category::Scenery,
            library: library.to_owned(),
            frames: (0..frames).collect(),
            image_ids: Vec::new(),
            period: 0,
            mode: 0,
            size_8bit: [64, 64],
            size_16bit: [64, 64],
        };
        assert_eq!(id("BUZ1MAP1", 0x1E5, 1).frame_names(), ["NUM07"]);
        let billboard = id("SOL1MAP1", BILLBOARD_ID, 32).frame_names();
        assert_eq!(billboard.len(), 32);
        assert_eq!((billboard[0], billboard[31]), ("LRANIM01", "LRANIM32"));
        assert!(id("NO1MAP1", 0x1E5, 1).frame_names().is_empty());
    }
}
