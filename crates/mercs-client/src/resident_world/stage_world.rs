//! **The stage's animated world faces take their remade frame** (wave 5,
//! P11; the owner's Q22 of stage 8, sol1's billboard: "yes, with the next
//! texture lane"; Enhanced only, as stage 7's Q9 "Agreed, enhanced only").
//!
//! The GPU world holds one image a face, so a world face whose image changes
//! as the clock runs is left to the stage ([`super::ResidentWorld::of`]): a
//! restored identifier that animates (E5: the smoke and fire cards, sol1's
//! billboard), a face a face task rewrites (G8) and a class 2 face (V12).
//! The stage draws the frame the clock is on (`Client::world_face`) by its
//! index into the mission's images, and looks that index up among the remade
//! albedos it holds first (`hardware::stage_albedo`, T4a's path for the
//! actors). So an animated face takes a remade frame exactly as an actor's
//! image does: each frame's image, keyed as the archive's frame is (a
//! restored frame by its name, `remade::restored_key`), is given its remade
//! albedo where a recipe stands under that key ([`frames`]; the remade
//! textures' `jobs`).
//!
//! **Which faces**: the restored identifiers that animate, and no other.
//! Under Enhanced the cards are left out (`Presentation::effect_cards`), so
//! today that is sol1's billboard alone, whose 32 frames P11 remade. The face
//! tasks draw palette entries, never an image. The class 2 faces are left
//! as they are: the rotor discs' frames have no recipe, and the lattice
//! towers' images (`M1TWLEGS`, `UTRWLD13`) have committed recipes but their
//! Enhanced look is the owner's Q16 of stage 8 (lattice geometry), not a
//! remade picture of the lattice. The census ([`animated`], the archive test
//! below) names every one.
//!
//! **What it reaches**: what the remade textures reach (not Classic, the
//! linear filter, the GPU world) where the stage samples by its levels
//! (`Hardware::stage_takes_world_albedo`). The stage takes the albedo alone
//! and lights it by its flat light per face, as it lights the original's
//! frame; Classic's full colour for the billboard (K6) is Classic's look,
//! which draws the archive's frames. `MERCS_REMADE_DECALS=off` draws the
//! archive's frames (the control).
//!
//! **Their size**: a texture only these faces draw is made at most at
//! [`MOST_SIZE`], since the billboard is 32 textures of 128 texels and each
//! is made, cached and held on the device for itself.

use std::collections::BTreeMap;

use mercs_app::world::MissionWorld;

/// The largest side a texture only the stage's animated world faces draw is
/// made at: 1024, eight times the billboard's 128 texels. Its 32 frames
/// then hold about 170 MiB of albedo with their levels (2048 would be four
/// times that).
pub const MOST_SIZE: u32 = 1024;

/// **Per image of the mission, the stage's animated world faces that can
/// show it**: every frame of each restored identifier that animates, once
/// for each world face on it.
#[must_use]
pub fn frames(world: &MissionWorld) -> Vec<usize> {
    let mut counts = vec![0usize; world.images.len()];
    for face in &world.faces {
        if !world.restored.animates(face.channel) {
            continue;
        }
        if let Some(id) = world.restored.get(face.channel) {
            for &image in &id.frames {
                if let Some(count) = counts.get_mut(image) {
                    *count += 1;
                }
            }
        }
    }
    counts
}

/// What an animated world face is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// A restored identifier with more than one frame (E5): taken.
    Restored,
    /// A class 2 face's channel (V12): left as it is.
    Class2,
    /// A face a face task rewrites (G8): palette entries, no image.
    FaceTask,
}

/// One group of the stage's animated world faces: what it is, how many
/// faces, and the images its frames can show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Animated {
    pub kind: Kind,
    /// The identifier or channel, `0x1f2`.
    pub channel: u16,
    pub faces: usize,
    pub images: Vec<usize>,
}

impl Animated {
    /// Whether [`frames`] gives its images their remade frame.
    #[must_use]
    pub fn taken(&self) -> bool {
        self.kind == Kind::Restored
    }
}

/// **Every animated world face of `world`**, by group: the restored
/// identifiers that animate, each class 2 channel with the frames this
/// mission's registry binds it, and the face tasks.
#[must_use]
pub fn animated(world: &MissionWorld) -> Vec<Animated> {
    let mut groups: BTreeMap<(Kind, u16), Animated> = BTreeMap::new();
    for face in &world.faces {
        if world.restored.animates(face.channel)
            && let Some(id) = world.restored.get(face.channel)
        {
            groups
                .entry((Kind::Restored, face.channel))
                .or_insert_with(|| Animated {
                    kind: Kind::Restored,
                    channel: face.channel,
                    faces: 0,
                    images: id.frames.clone(),
                })
                .faces += 1;
        }
    }
    for found in &world.class2.world {
        let channel = found.channel();
        groups
            .entry((Kind::Class2, channel))
            .or_insert_with(|| Animated {
                kind: Kind::Class2,
                channel,
                faces: 0,
                images: (0..world.bindings.frame_count(channel))
                    .map_while(|frame| {
                        world
                            .bindings
                            .resolve_frame(channel, frame)
                            .ok()
                            .and_then(|slot| world.image_index.get(slot).copied().flatten())
                    })
                    .collect(),
            })
            .faces += 1;
    }
    let tasks = world.face_tasks.face_count();
    if tasks > 0 {
        groups.insert(
            (Kind::FaceTask, 0),
            Animated {
                kind: Kind::FaceTask,
                channel: 0,
                faces: tasks,
                images: Vec::new(),
            },
        );
    }
    groups.into_values().collect()
}

/// **sol1's billboard drawn from its strokes** (P12; the owner's Q4 of
/// stage 9, "I don't want to be spending more than 50 MB of video memory on
/// it"; `hardware::stage_strokes`): the first taken group whose every frame
/// has a stroke recipe (a cutout of round-ended lines, its colour by column)
/// is bound on `device` as strokes, and its frames' counts in `counts` go
/// to zero, so no 1,024-texel frame is made for it. `MERCS_BILLBOARD=frames`
/// leaves P11's frames. The load log's line, or `None` with nothing to draw.
pub fn draw_strokes(
    world: &MissionWorld,
    recipes: &std::collections::HashMap<mercs_texgen::TextureKey, mercs_texgen::Recipe>,
    counts: &mut [usize],
    device: &mut crate::hardware::Hardware,
) -> Option<String> {
    use crate::hardware::stage_strokes::{self, Billboard, Drawing, LEVER};
    let keys = super::image_keys(world);
    for group in animated(world).into_iter().filter(Animated::taken) {
        // Its frames' images in frame order, each once.
        let mut images: Vec<usize> = Vec::new();
        for &image in &group.images {
            if !images.contains(&image) {
                images.push(image);
            }
        }
        let frames: Option<Vec<&mercs_texgen::Recipe>> = images
            .iter()
            .map(|&i| keys.get(i).copied().flatten().and_then(|k| recipes.get(&k)))
            .collect();
        let Some(frames) = frames else {
            continue;
        };
        let channel = group.channel;
        if stage_strokes::billboard() == Billboard::Frames {
            return Some(format!(
                "stage strokes (P12): {channel:#05x}'s {} frames are P11's remade images ({LEVER}=frames)",
                frames.len()
            ));
        }
        let drawing = match Drawing::from_recipes(&frames) {
            Ok(drawing) => drawing,
            Err(why) => {
                return Some(format!(
                    "stage strokes (P12): {channel:#05x}'s frames are not strokes ({why}); P11's remade images are drawn"
                ));
            }
        };
        let halo = stage_strokes::halo();
        let bound: Vec<(usize, usize)> = images.iter().enumerate().map(|(f, &i)| (i, f)).collect();
        return Some(match device.draw_stage_strokes(&drawing, &bound, halo) {
            Ok(bytes) => {
                for &image in &images {
                    if let Some(count) = counts.get_mut(image) {
                        *count = 0;
                    }
                }
                format!(
                    "stage strokes (P12): {channel:#05x}'s {} frames ({} .. {}) drawn from their {} strokes, {bytes} bytes on the device (P11's frames at {MOST_SIZE}: about {} MiB); halo {} ({}); {LEVER}=frames draws P11's",
                    drawing.frames(),
                    frames.first().map_or("", |r| r.name()),
                    frames.last().map_or("", |r| r.name()),
                    drawing.strokes.len(),
                    (drawing.frames() as u64 * u64::from(MOST_SIZE) * u64::from(MOST_SIZE) * 4 * 4
                        / 3)
                        >> 20,
                    if halo.strength > 0.0 {
                        format!("on at {:.2}", halo.strength)
                    } else {
                        "off".to_owned()
                    },
                    stage_strokes::HALO_LEVER,
                )
            }
            Err(why) => format!(
                "stage strokes (P12): the device could not draw {channel:#05x}'s strokes ({why}); P11's remade images are drawn"
            ),
        });
    }
    None
}

/// The load log's line: whether the stage takes them (`on`), and the remade
/// frames it was given, by recipe and the side made at.
pub fn described<'a>(
    world: &MissionWorld,
    on: bool,
    taken: impl Iterator<Item = (&'a str, u32)>,
) -> String {
    let groups = animated(world);
    let faces: usize = groups.iter().filter(|g| g.taken()).map(|g| g.faces).sum();
    let left: Vec<String> = groups
        .iter()
        .filter(|g| !g.taken())
        .map(|g| match g.kind {
            Kind::Class2 => format!("class 2 {:#05x} x{}", g.channel, g.faces),
            Kind::FaceTask => format!("{} face-task faces", g.faces),
            Kind::Restored => String::new(),
        })
        .collect();
    let left = if left.is_empty() {
        String::new()
    } else {
        format!("; left as they are: {}", left.join(", "))
    };
    if !on {
        return format!(
            "stage world (P11): {faces} animated world faces' frames keep the archive's (the stage does not draw remade frames here: the CPU world, or no gradient fetch){left}"
        );
    }
    let taken: Vec<(&str, u32)> = taken.collect();
    let names: Vec<&str> = taken.iter().map(|(name, _)| *name).collect();
    let sizes: std::collections::BTreeSet<u32> = taken.iter().map(|(_, size)| *size).collect();
    format!(
        "stage world (P11): {} remade frames for {faces} animated world faces ({}){}{left}",
        taken.len(),
        match names.as_slice() {
            [] => "none has a recipe".to_owned(),
            [first, .., last] if names.len() > 4 => format!("{first} .. {last}"),
            _ => names.join(" "),
        },
        if sizes.is_empty() {
            String::new()
        } else {
            format!(
                ", made at {}",
                sizes
                    .iter()
                    .map(u32::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// **The census of the stage's animated world faces** (archive-backed),
    /// over every mission scene as Enhanced assembles it: each group, its
    /// faces and frames, and how many of its frames' keys have a recipe a
    /// flight draws with (the committed and the remade, under the default
    /// levers). Only the restored identifiers are taken; of them only sol1's
    /// billboard has recipes, all 32; every other group's frames are named.
    ///
    /// ```text
    /// MERCS_PRJ=<MW2.PRJ> cargo test --release --locked -p mercs-client stage_world -- --ignored --nocapture
    /// ```
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_census_of_the_stages_animated_world_faces() {
        use mercs_assets::mission_runtime as assembly;
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(path).expect("read the archive");
        let resources = assembly::bwd_resources(&bytes);
        let mut recipes = mercs_texgen::cache::recipes_by_key().unwrap();
        for recipe in super::super::remade_images::chosen(
            mercs_texgen::remade::remade().unwrap(),
            true,
            super::super::remade_images::Runway::Asphalt,
        ) {
            recipes.insert(recipe.texture_key(), recipe);
        }
        let mut taken_with_recipes = Vec::new();
        let mut scenes = 0;
        // As Enhanced assembles it, and with the cards restored as a Custom
        // Enhanced flight may ask (`MERCS_WORLD_EFFECT_CARDS=recovered`).
        let options = [
            (
                "enhanced",
                mercs_app::world_repairs::AssembleOptions::default(),
            ),
            (
                "cards",
                mercs_app::world_repairs::AssembleOptions {
                    effect_cards: true,
                    ..mercs_app::world_repairs::AssembleOptions::default()
                },
            ),
        ];
        let scene_names = assembly::mission_scenes(&resources);
        for ((look, options), scene) in options
            .iter()
            .flat_map(|o| scene_names.iter().map(move |s| (o, s.clone())))
        {
            let closure = assembly::closure_of(&resources, &scene);
            let world = mercs_app::world::assemble_with(&bytes, &closure, *options);
            let scene = format!("{scene} ({look})");
            scenes += 1;
            let keys = super::super::image_keys(&world);
            let counts = frames(&world);
            for group in animated(&world) {
                let names = |image: usize| {
                    world
                        .restored
                        .ids
                        .iter()
                        .find_map(|id| {
                            id.frames
                                .iter()
                                .position(|&f| f == image)
                                .and_then(|at| id.frame_names().get(at).copied())
                        })
                        .map_or_else(
                            || {
                                keys[image]
                                    .and_then(|k| recipes.get(&k))
                                    .map_or_else(|| format!("#{image}"), |r| r.name().to_owned())
                            },
                            str::to_owned,
                        )
                };
                let with_recipe: Vec<String> = group
                    .images
                    .iter()
                    .filter(|&&i| keys[i].is_some_and(|k| recipes.contains_key(&k)))
                    .map(|&i| names(i))
                    .collect();
                println!(
                    "census: {scene}: {:?} {:#05x}: {} faces, {} frames ({} .. {}), {} with a recipe {:?}; {}",
                    group.kind,
                    group.channel,
                    group.faces,
                    group.images.len(),
                    group.images.first().map_or(String::new(), |&i| names(i)),
                    group.images.last().map_or(String::new(), |&i| names(i)),
                    with_recipe.len(),
                    with_recipe,
                    if group.taken() { "taken" } else { "left" },
                );
                // `frames` counts exactly the taken groups' frames.
                for &image in &group.images {
                    assert_eq!(counts[image] > 0, group.taken(), "{scene} {group:?}");
                }
                if group.taken() && !with_recipe.is_empty() {
                    taken_with_recipes.push((
                        scene.to_ascii_lowercase(),
                        group.channel,
                        with_recipe.len(),
                    ));
                }
            }
        }
        println!("census: {scenes} scenes; taken with recipes: {taken_with_recipes:?}");
        assert!(scenes >= 200, "{scenes}");
        assert_eq!(
            taken_with_recipes,
            vec![
                ("sol1scn1 (enhanced)".to_owned(), 0x1F2, 32),
                ("sol1scn1 (cards)".to_owned(), 0x1F2, 32)
            ],
            "only sol1's billboard takes remade frames, all 32"
        );
    }
}
