//! **The world's class 2 faces, drawn** (wave 5, V12; the owner's Q8 of
//! stage 7, "Yes": the world's class 2 faces drawn as the 8-bit build
//! animates them under Classic and with Enhanced's own treatment under
//! Enhanced, never flat; and his Q21, "the spinning helicopter blades
//! weren't present on the rescue helicopter").
//!
//! **What the world places** (both archives, every one of the 108 scenes;
//! `class2_census` in `mercs-app`'s archive tests): the tandem rotor craft
//! `S_1AHUEY` (two seven-sided discs, word `0x2447`, two faces each) as
//! `BET4ARE2` #1, bet4's rescue helicopter, and `WOL1ARE5` #1, each carried
//! by a one-shot path task the whole mission; and the lattice towers
//! `SAATFBSI`, `S_ATFBSI` and `SCFTFBSI` (word `0x24C6`, 105 faces a tower) on
//! `mcc1scn1` (one) and `mcc2scn1` (two). The other class 2 models the
//! archive holds (`V_BRADB`, `VA1RADB`, `V_BHELOB`, `VA1HELOB`, the force
//! fields `TL1HEXG*` and `TL1SHIEL`, the moon `S_1MOONA`) are placed by no
//! resource of either archive. Every one was drawn in class 2's flat colour
//! ([`mercs_app::class2_faces`]): bet4's helicopter's discs as two opaque
//! plates, the towers as solid slabs.
//!
//! **What this draws**, on every world class 2 face, by the flight's
//! [`Rotor`] for a rotor disc (channel `0x147`) and the same in both presets
//! for any other channel:
//! - **a rotor disc**: [`Rotor::Flipbook`] (Classic) the frame of `0x147`
//!   the registry clock is on, keyed, as the 8-bit build's class 2 arm
//!   (`0x1003D125`) shows it; [`Rotor::Spun`] (Enhanced) the spun blades of
//!   [`crate::rotor`], each disc turned about its own hub while a path task
//!   carries its craft and standing still where none does (a parked craft;
//!   none in the shipped scenes); [`Rotor::Blur`] the remade blur;
//! - **any other channel** (the towers' `0x1C6`): the frame of the channel
//!   the registry clock is on, keyed through the alpha path; a one-frame set
//!   (both towers' images are one) is that image, filtered and lit as the
//!   rest of the world is in Enhanced and as Classic's in Classic. **Under
//!   Enhanced the GPU world draws the towers as steel instead** (V13,
//!   [`crate::lattice_towers`]), whose substitutes take these faces' runs;
//!   Classic, the CPU stage and `MERCS_WORLD_LATTICE=keyed` keep them here.
//!
//! **A face whose channel binds no frame is left out**, in both presets, as
//! the 8-bit build's submitter rejects a failed lookup without drawing. The
//! images are this archive's, as for every world face: bet4's and wol1's
//! `0x147` are the nine `A9HELE` frames in both archives; the towers' `0x1C6`
//! is `M1TWLEGS` on mcc1 and `UTRWLD13` on mcc2 here, where the 8-bit
//! archive binds its own `STRWLD13` (the same lattice, a palette image).
//!
//! [`LEVER`]`=flat` leaves the world as assembled: the control, the picture
//! before this module.

use std::collections::{BTreeSet, HashMap};

use mercs_app::world::MissionWorld;
use mercs_campaign::ruleset::Rotor;
use mercs_formats::image_registry::RegistryClock;
use mercs_render::math::Vec3;
use mercs_render::raster::Face;

use crate::rotor::{self, Rotors};

/// The lever: `drawn` (the default) or `flat` (the world as assembled).
pub const LEVER: &str = "MERCS_WORLD_CLASS2";

/// The rotor blur's registry id, the channel of every rotor disc's word
/// `0x2447`.
pub const ROTOR_CHANNEL: u16 = 0x147;

/// Whether [`LEVER`] asks for the flat faces.
#[must_use]
pub fn flat_requested() -> bool {
    std::env::var(LEVER)
        .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "flat" | "off" | "0"))
}

/// How one face shows.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shown {
    /// The frame the clock is on of its channel's frames.
    Frames,
    /// A rotor disc under the spun look: `disc` into [`WorldClass2::discs`],
    /// its texel orientation `turn`.
    Spun { disc: usize, turn: f32 },
    /// A rotor disc under the remade blur.
    Blur,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Entry {
    index: usize,
    channel: u16,
    shown: Shown,
}

/// One rotor disc: its hub and axis in the world as baked, and whether its
/// craft flies (a path task carries it).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Disc {
    hub: Vec3,
    axis: Vec3,
    spins: bool,
}

/// **Every world class 2 face this mission draws**, bound once at load.
#[derive(Debug, Clone, Default)]
pub struct WorldClass2 {
    /// By world face index, ascending.
    entries: Vec<Entry>,
    discs: Vec<Disc>,
    /// Per biased channel, its frames' indices into the world's images.
    frames: HashMap<u16, Vec<usize>>,
    /// The spun look's images ([`Rotors::spun_levels`]).
    spun: Vec<usize>,
    /// The remade blur's frames, per channel.
    blur: HashMap<u16, Vec<usize>>,
}

/// What [`WorldClass2::bind`] found, for the load log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Census {
    /// Whether the lever left the faces flat.
    pub flat: bool,
    /// Class 2 faces the world drew.
    pub faces: usize,
    /// The placements carrying them, `RESOURCE#key`.
    pub placements: Vec<String>,
    /// The words with their counts.
    pub words: Vec<(u16, usize)>,
    /// Rotor discs, and how many of them spin.
    pub discs: usize,
    pub spinning: usize,
    /// Faces left out: no frame bound to their channel.
    pub left_out: usize,
    /// Backdrop class 2 faces (none placed; left as they are).
    pub backdrop: usize,
}

impl Census {
    /// The load log's line.
    #[must_use]
    pub fn report(&self, look: Rotor) -> String {
        if self.flat {
            return format!(
                "world class 2: {} faces left flat ({LEVER}=flat; drawn for the 8-bit build's keyed images)",
                self.faces
            );
        }
        format!(
            "world class 2: {} faces over {:?}, words {:?}; rotor look {look:?}, {} discs, {} spinning; {} left out (no frame bound); {} on the backdrop ({LEVER}=flat for the flat faces)",
            self.faces,
            self.placements,
            self.words
                .iter()
                .map(|(word, count)| format!("{word:#06x} x{count}"))
                .collect::<Vec<_>>(),
            self.discs,
            self.spinning,
            self.left_out,
            self.backdrop
        )
    }
}

impl WorldClass2 {
    /// **The images the world's rotor discs are drawn with** (ADR 0150):
    /// [`ROTOR_CHANNEL`]'s frames, the spun blades and its remade blur; not
    /// the towers', which stay solid lattices.
    #[must_use]
    pub fn rotor_images(&self) -> Vec<usize> {
        let mut images: Vec<usize> = self
            .frames
            .get(&ROTOR_CHANNEL)
            .into_iter()
            .flatten()
            .copied()
            .collect();
        images.extend(self.spun.iter().copied());
        images.extend(self.blur.get(&ROTOR_CHANNEL).into_iter().flatten().copied());
        images
    }

    /// **Bind every world class 2 face for `look`**, editing
    /// `world.faces` in place (the frame bound, a spun disc's texels scaled
    /// to its image, a face with no frame given no corners) and adding any
    /// image the look makes to `world.images` (the spun ones through
    /// `rotors`, shared with the actors'). Under `flat` nothing changes and
    /// the record is cleared, so the device draws them as before.
    pub fn bind(
        look: Rotor,
        world: &mut MissionWorld,
        rotors: &mut Rotors,
        flat: bool,
    ) -> (Self, Census) {
        let mut census = Census {
            faces: world.class2.world.len(),
            backdrop: world.class2.backdrop.len(),
            ..Census::default()
        };
        if flat {
            census.flat = true;
            world.class2 = mercs_app::class2_faces::Class2Faces::default();
            return (Self::default(), census);
        }
        let mut out = Self::default();
        let class2 = world.class2.world.clone();
        if class2.is_empty() {
            return (out, census);
        }
        // Who drew each face, and which faces a path task carries.
        let owner_of = |index: usize| -> Option<(String, i16)> {
            world
                .placement_faces
                .iter()
                .find(|(_, range)| range.contains(&index))
                .map(|(pair, _)| pair.clone())
        };
        let carried: BTreeSet<(String, i16)> = world
            .path_tasks
            .iter()
            .flat_map(|task| {
                task.subtree
                    .iter()
                    .map(|key| (task.resource.clone(), *key))
                    .collect::<Vec<_>>()
            })
            .collect();
        let mut words: HashMap<u16, usize> = HashMap::new();
        let mut placements: BTreeSet<String> = BTreeSet::new();
        let mut owners: Vec<Option<(String, i16)>> = Vec::with_capacity(class2.len());
        for face in &class2 {
            *words.entry(face.word).or_default() += 1;
            let owner = owner_of(face.index);
            if let Some((resource, key)) = &owner {
                placements.insert(format!("{resource}#{key}"));
            }
            owners.push(owner);
        }
        let mut words: Vec<(u16, usize)> = words.into_iter().collect();
        words.sort_unstable();
        census.words = words;
        census.placements = placements.into_iter().collect();
        // Each channel's frames, from this mission's registry.
        let channels: BTreeSet<u16> = class2.iter().map(|face| face.channel()).collect();
        for &channel in &channels {
            let frames: Vec<usize> = (0..world.bindings.frame_count(channel))
                .map_while(|frame| {
                    world
                        .bindings
                        .resolve_frame(channel, frame)
                        .ok()
                        .and_then(|slot| world.image_index.get(slot).copied().flatten())
                })
                .collect();
            if !frames.is_empty() {
                out.frames.insert(channel, frames);
            }
        }
        // The rotor discs, by placement, each a run of faces that share a
        // corner (a disc's two windings share all seven).
        let rotor_faces: Vec<usize> = (0..class2.len())
            .filter(|&k| {
                class2[k].channel() == ROTOR_CHANNEL && out.frames.contains_key(&ROTOR_CHANNEL)
            })
            .collect();
        let mut disc_of: HashMap<usize, usize> = HashMap::new();
        if look == Rotor::Spun && !rotor_faces.is_empty() {
            out.spun = rotors.spun_levels(&mut world.images);
        }
        if look == Rotor::Blur
            && !rotor_faces.is_empty()
            && let Some(frames) = out.frames.get(&ROTOR_CHANNEL)
        {
            let mut remade = Vec::with_capacity(frames.len());
            for &frame in frames {
                let Some(source) = world.images.get(frame) else {
                    continue;
                };
                let image = rotor::remade_frame(source, rotor::IMAGE_SIDE);
                remade.push(world.images.len());
                world.images.push(image);
            }
            out.blur.insert(ROTOR_CHANNEL, remade);
        }
        for group in discs(&rotor_faces, &owners, &class2, &world.faces) {
            let disc = out.discs.len();
            let faces: Vec<&Face> = group
                .iter()
                .map(|&k| &world.faces[class2[k].index])
                .collect();
            let (hub, axis) = hub_and_axis(&faces);
            let spins = group
                .first()
                .and_then(|&k| owners[k].as_ref())
                .is_some_and(|owner| carried.contains(owner));
            out.discs.push(Disc { hub, axis, spins });
            census.discs += 1;
            census.spinning += usize::from(spins);
            for &k in &group {
                disc_of.insert(k, disc);
            }
        }
        // **Each disc's hub on the centre of what it draws** (E8, both
        // presets): the blur's own centre for the flipbook and the remade
        // blur, the spun blades' middle for the spun look.
        let centring = rotor::centring_wanted();
        let centres: HashMap<u16, [f32; 2]> = out
            .frames
            .iter()
            .filter(|(channel, _)| **channel == ROTOR_CHANNEL)
            .filter_map(|(&channel, frames)| {
                Some((channel, rotor::blur_centre(&world.images, frames)?))
            })
            .collect();
        let mut centred = 0usize;
        // Each face as this look starts it.
        for (k, found) in class2.iter().enumerate() {
            let channel = found.channel();
            let face = &mut world.faces[found.index];
            let Some(frames) = out.frames.get(&channel) else {
                face.image = None;
                face.corners = 0;
                census.left_out += 1;
                continue;
            };
            let disc = disc_of.get(&k).copied();
            if let Some(disc) = disc
                && centring
            {
                let target = match look {
                    Rotor::Spun if !out.spun.is_empty() => Some(rotor::SPUN_CENTRE),
                    _ => centres.get(&channel).copied(),
                };
                if let Some(target) = target
                    && rotor::centre_texels(face, out.discs[disc].hub, target)
                {
                    centred += 1;
                }
            }
            let shown = match (look, disc) {
                (Rotor::Spun, Some(disc)) if !out.spun.is_empty() => {
                    let turn = rotor::texel_turn(face, out.discs[disc].axis);
                    face.image = out.spun.last().copied();
                    scale_texels(face);
                    Shown::Spun { disc, turn }
                }
                (Rotor::Blur, Some(_)) if out.blur.contains_key(&channel) => {
                    face.image = out.blur[&channel].first().copied();
                    scale_texels(face);
                    Shown::Blur
                }
                _ => {
                    face.image = frames.first().copied();
                    Shown::Frames
                }
            };
            out.entries.push(Entry {
                index: found.index,
                channel,
                shown,
            });
        }
        out.entries.sort_by_key(|entry| entry.index);
        if !disc_of.is_empty() {
            println!(
                "{}",
                rotor::centred_line("world class 2", centred, disc_of.len(), &centres)
            );
        }
        (out, census)
    }

    /// **World face `index` as it shows on `tick`**: a rotor disc on the
    /// clock's frame (flipbook), the blur's frame or turned about its hub
    /// (spun, while its craft flies); any other class 2 face on the frame
    /// its channel's clock is on; every other face as it is.
    #[must_use]
    pub fn shown(&self, mut face: Face, index: usize, clock: &RegistryClock, tick: i32) -> Face {
        if self.entries.is_empty() {
            return face;
        }
        let Ok(at) = self
            .entries
            .binary_search_by_key(&index, |entry| entry.index)
        else {
            return face;
        };
        let entry = self.entries[at];
        if face.corners < 3 {
            return face;
        }
        match entry.shown {
            Shown::Frames => {
                if let Some(frames) = self.frames.get(&entry.channel).filter(|f| f.len() > 1)
                    && let Some(image) =
                        rotor::frame_image(frames, clock.shown_frame(entry.channel))
                {
                    face.image = Some(image);
                }
            }
            Shown::Blur => {
                if let Some(frames) = self.blur.get(&entry.channel)
                    && !frames.is_empty()
                {
                    let frame = usize::try_from(tick.max(0) / rotor::BLUR_PERIOD_TICKS)
                        .unwrap_or(0)
                        % frames.len();
                    face.image = Some(frames[frame]);
                }
            }
            Shown::Spun { disc, turn } => {
                let disc = self.discs[disc];
                if disc.spins {
                    face.image = self.spun.first().copied().or(face.image);
                    let degrees = rotor::flying_degrees(tick);
                    rotor::turn_face(&mut face, disc.hub, disc.axis, turn * degrees);
                }
            }
        }
        face
    }
}

/// A spun or remade rotor image is [`rotor::IMAGE_SIDE`] across where the
/// archive's is 64: the face's texels scale with it.
fn scale_texels(face: &mut Face) {
    for texel in face.texels.iter_mut().take(face.corners) {
        texel[0] *= rotor::TEXEL_SCALE;
        texel[1] *= rotor::TEXEL_SCALE;
    }
}

/// The rotor faces (`rotor`, indices into `class2`) grouped into discs: the
/// faces of one placement that share a corner, joined until none is left.
fn discs(
    rotor: &[usize],
    owners: &[Option<(String, i16)>],
    class2: &[mercs_app::class2_faces::Class2Face],
    faces: &[Face],
) -> Vec<Vec<usize>> {
    let shares = |a: &Face, b: &Face| {
        a.positions[..a.corners].iter().any(|p| {
            b.positions[..b.corners]
                .iter()
                .any(|q| p.minus(*q).length() < 1.0)
        })
    };
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for &k in rotor {
        let face = &faces[class2[k].index];
        let joined: Vec<usize> = groups
            .iter()
            .enumerate()
            .filter(|(_, group)| {
                group.iter().any(|&other| {
                    owners[other] == owners[k] && shares(face, &faces[class2[other].index])
                })
            })
            .map(|(at, _)| at)
            .collect();
        let mut merged = vec![k];
        for &at in joined.iter().rev() {
            merged.extend(groups.remove(at));
        }
        merged.sort_unstable();
        groups.push(merged);
    }
    groups.sort();
    groups
}

/// A disc's hub, the mean of its corners, and its axis, the mean of its
/// faces' normals each turned up.
fn hub_and_axis(faces: &[&Face]) -> (Vec3, Vec3) {
    let mut sum = Vec3::new(0.0, 0.0, 0.0);
    let mut count = 0.0f32;
    let mut normal = Vec3::new(0.0, 0.0, 0.0);
    for face in faces {
        for corner in &face.positions[..face.corners] {
            sum = Vec3::new(sum.x + corner.x, sum.y + corner.y, sum.z + corner.z);
            count += 1.0;
        }
        let n = rotor::face_normal(face);
        let n = if n.y < 0.0 {
            Vec3::new(-n.x, -n.y, -n.z)
        } else {
            n
        };
        normal = Vec3::new(normal.x + n.x, normal.y + n.y, normal.z + n.z);
    }
    let count = count.max(1.0);
    let hub = Vec3::new(sum.x / count, sum.y / count, sum.z / count);
    let axis = normal.normalised();
    let axis = if axis.length() > 0.5 {
        axis
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    (hub, axis)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mercs_app::class2_faces::Class2Face;

    /// A seven-sided disc of radius 2,400 about `(x, y, z)`, in one winding
    /// or the other.
    fn disc_face(centre: [f32; 3], reversed: bool) -> Face {
        let mut corners: Vec<Vec3> = (0..7)
            .map(|k| {
                let a = (k as f32 * 360.0 / 7.0).to_radians();
                Vec3::new(
                    centre[0] + 2_400.0 * a.cos(),
                    centre[1],
                    centre[2] + 2_400.0 * a.sin(),
                )
            })
            .collect();
        if reversed {
            corners.reverse();
        }
        let mut face = Face::triangle([corners[0], corners[1], corners[2]], [0, 0, 0]);
        for (slot, corner) in corners.iter().enumerate() {
            face.positions[slot] = *corner;
            face.texels[slot] = [32.0 + 31.0 * (slot as f32).cos(), 32.0];
        }
        face.corners = 7;
        face.channel = ROTOR_CHANNEL;
        face
    }

    /// **The tandem craft's two discs are two**, each with both windings,
    /// and each turns about its own hub.
    #[test]
    fn two_discs_of_one_craft_are_found_apart() {
        let faces = vec![
            disc_face([0.0, 913.0, 1_974.0], false),
            disc_face([0.0, 913.0, 1_974.0], true),
            disc_face([0.0, 1_086.0, -1_009.0], false),
            disc_face([0.0, 1_086.0, -1_009.0], true),
        ];
        let class2: Vec<Class2Face> = (0..4)
            .map(|index| Class2Face {
                index,
                word: 0x2447,
            })
            .collect();
        let owner = Some(("BET4ARE2".to_owned(), 1));
        let owners = vec![owner; 4];
        let groups = discs(&[0, 1, 2, 3], &owners, &class2, &faces);
        assert_eq!(groups, vec![vec![0, 1], vec![2, 3]]);
        let (hub, axis) = hub_and_axis(&[&faces[2], &faces[3]]);
        assert!(
            (hub.y - 1_086.0).abs() < 0.5 && (hub.z + 1_009.0).abs() < 1.0,
            "{hub:?}"
        );
        assert!((axis.y - 1.0).abs() < 1e-4, "{axis:?}");
        // Two placements' discs never join, even where they touch.
        let owners = vec![
            Some(("A".to_owned(), 1)),
            Some(("B".to_owned(), 1)),
            Some(("A".to_owned(), 1)),
            Some(("A".to_owned(), 1)),
        ];
        let groups = discs(&[0, 1, 2, 3], &owners, &class2, &faces);
        assert_eq!(groups, vec![vec![0], vec![1], vec![2, 3]]);
    }

    /// **A spun disc turns while it flies and stands still parked**; an
    /// unbound face (no entry) and a face of no class 2 pass unchanged.
    #[test]
    fn a_flying_disc_turns_and_a_parked_one_does_not() {
        let face = disc_face([0.0, 913.0, 0.0], false);
        let hub = Vec3::new(0.0, 913.0, 0.0);
        let axis = Vec3::new(0.0, 1.0, 0.0);
        let world = WorldClass2 {
            entries: vec![
                Entry {
                    index: 3,
                    channel: ROTOR_CHANNEL,
                    shown: Shown::Spun { disc: 0, turn: 1.0 },
                },
                Entry {
                    index: 5,
                    channel: ROTOR_CHANNEL,
                    shown: Shown::Spun { disc: 1, turn: 1.0 },
                },
            ],
            discs: vec![
                Disc {
                    hub,
                    axis,
                    spins: true,
                },
                Disc {
                    hub,
                    axis,
                    spins: false,
                },
            ],
            spun: vec![40, 41, 42],
            ..WorldClass2::default()
        };
        let clock = RegistryClock::new(&Default::default());
        let flying = world.shown(face, 3, &clock, 20);
        assert_eq!(flying.image, Some(40), "the full blur");
        assert!(flying.positions[0].minus(face.positions[0]).length() > 100.0);
        assert!((flying.positions[0].minus(hub).length() - 2_400.0).abs() < 0.5);
        let parked = world.shown(face, 5, &clock, 20);
        assert_eq!(parked.positions, face.positions);
        assert_eq!(world.shown(face, 4, &clock, 20).positions, face.positions);
    }
}
