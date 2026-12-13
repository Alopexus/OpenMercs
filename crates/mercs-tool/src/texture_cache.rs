//! `texture-cache`: a mission's remade textures made into the player's cache
//! ahead of a flight, with its progress, its timings and its sizes (task T4,
//! ADR 0047).
//!
//! ```text
//! mercs-tool texture-cache <file.prj> <scene[,scene...]|all> [--size N] [--threads N] [--cache DIR] [--every-bound] [--actors]
//! ```
//!
//! For each scene it assembles the world the way the client does, keys every
//! bound image over its decoded pixels (`resident_world::image_keys`'s
//! definition), finds the committed recipe for each key, and fetches its maps
//! from the cache (`mercs_texgen::cache`), making the ones it does not hold.
//! It prints one line of progress per texture on standard error and a JSON
//! report on standard output: per scene the images, the recipes found and
//! their families, the textures made and found, the seconds each took, the
//! cache's bytes, and what the scene's maps would hold on the GPU with their
//! levels, uncompressed and block-compressed, and where each texture stands:
//! the centre and normal of the largest world face that binds it, in world
//! units, for a camera (`MERCS_INSPECT=@<eye>,<target>`) to look at it
//! (T3e). `--size` is 2048 by default
//! (1024 is the lower tier); `--cache` names a cache other than the player's.
//!
//! **`--actors`** (T4a, ADR 0047 section 11) adds the images the scene's
//! archive actors bind (every chassis its groups spawn, detail levels 1 and
//! 2, through every team's camouflage), whose albedo the client's stage
//! draws, makes theirs too, and reports per scene the world's and the
//! actors' textures and their device bytes at 2048 and at 1024 against the
//! client's default budget. The player's own Mech is not among them unless
//! the scene spawns its chassis; the client counts it.
//!
//! Nothing it writes goes into the repository: the cache is derived from the
//! player's own archive (ADR 0047 decision 7).

use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::time::Instant;

use mercs_assets::mission_runtime as assembly;
use mercs_texgen::cache::{self, Cache, Source};
use mercs_texgen::{DEFAULT_SIZE, Original, TextureKey};
use serde_json::{Value, json};

type DynError = Box<dyn std::error::Error>;

struct Options {
    prj: PathBuf,
    scenes: String,
    size: u32,
    threads: usize,
    cache: Option<PathBuf>,
    every_bound: bool,
    actors: bool,
}

fn parse(args: impl Iterator<Item = OsString>) -> Result<Options, DynError> {
    let mut positional = Vec::new();
    let mut size = DEFAULT_SIZE;
    let mut threads = std::thread::available_parallelism().map_or(1, usize::from);
    let mut cache = None;
    let mut every_bound = false;
    let mut actors = false;
    let mut args = args.map(|a| a.to_string_lossy().into_owned());
    while let Some(arg) = args.next() {
        let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
        match arg.as_str() {
            "--size" => size = value("--size")?.parse()?,
            "--threads" => threads = value("--threads")?.parse::<usize>()?.max(1),
            "--cache" => cache = Some(PathBuf::from(value("--cache")?)),
            "--every-bound" => every_bound = true,
            "--actors" => actors = true,
            _ => positional.push(arg),
        }
    }
    let [prj, scenes]: [String; 2] = positional
        .try_into()
        .map_err(|_| "texture-cache needs <file.prj> <scene[,scene...]|all>")?;
    Ok(Options {
        prj: PathBuf::from(prj),
        scenes,
        size,
        threads,
        cache,
        every_bound,
        actors,
    })
}

/// The side of the map [`lit_spot`] reads a recipe's lights from.
const SPOT_MAP: u32 = 64;

/// A face's area, centre and unit normal: where a texture stands.
type Stands = (f32, [f32; 3], [f32; 3]);

/// **Where a texture's light can be seen** (T3e): on the largest world face
/// binding `key` that shows any of it, the lit point nearest the face's
/// centre, and the face's normal, so a camera
/// (`MERCS_INSPECT=@<eye>,<target>`) can be stood off it. The face is
/// sampled on a grid over its triangles; each sample's texel coordinates,
/// over the image's size, find the texel of the `orm` map (side
/// [`SPOT_MAP`]) whose alpha says it holds light.
fn lit_spot(
    world: &mercs_app::world::MissionWorld,
    key_of: &[Option<TextureKey>],
    key: TextureKey,
    orm: &[u8],
    (width, height): (u16, u16),
) -> Option<([f32; 3], [f32; 3])> {
    const STEPS: usize = 24;
    let side = SPOT_MAP as usize;
    let lit = |u: f32, v: f32| -> bool {
        let x = ((u / f32::from(width)).rem_euclid(1.0) * side as f32) as usize;
        let y = ((v / f32::from(height)).rem_euclid(1.0) * side as f32) as usize;
        orm.get((y.min(side - 1) * side + x.min(side - 1)) * 4 + 3)
            .is_some_and(|&hold| hold < 128)
    };
    let mut best: Option<(f32, [f32; 3], [f32; 3])> = None;
    for face in &world.faces {
        let Some(image) = face.image else { continue };
        if key_of.get(image).copied().flatten() != Some(key) {
            continue;
        }
        let Some(normal) = face.normal() else {
            continue;
        };
        let corners = face.corners.min(face.positions.len());
        if corners < 3 {
            continue;
        }
        let p = &face.positions[..corners];
        let t = &face.texels[..corners];
        let area = (1..corners - 1)
            .map(|i| p[i].minus(p[0]).cross(p[i + 1].minus(p[0])).length() / 2.0)
            .sum::<f32>();
        if best.as_ref().is_some_and(|(a, _, _)| *a >= area) {
            continue;
        }
        let n = corners as f32;
        let centre = p.iter().fold([0.0f32; 3], |c, q| {
            [c[0] + q.x / n, c[1] + q.y / n, c[2] + q.z / n]
        });
        let mut nearest: Option<(f32, [f32; 3])> = None;
        for i in 1..corners - 1 {
            for a in 0..=STEPS {
                for b in 0..=STEPS - a {
                    let (wa, wb) = (a as f32 / STEPS as f32, b as f32 / STEPS as f32);
                    let w0 = 1.0 - wa - wb;
                    let u = w0 * t[0][0] + wa * t[i][0] + wb * t[i + 1][0];
                    let v = w0 * t[0][1] + wa * t[i][1] + wb * t[i + 1][1];
                    if !lit(u, v) {
                        continue;
                    }
                    let at = [
                        w0 * p[0].x + wa * p[i].x + wb * p[i + 1].x,
                        w0 * p[0].y + wa * p[i].y + wb * p[i + 1].y,
                        w0 * p[0].z + wa * p[i].z + wb * p[i + 1].z,
                    ];
                    let d = (0..3).map(|k| (at[k] - centre[k]).abs()).sum::<f32>();
                    if nearest.is_none_or(|(e, _)| d < e) {
                        nearest = Some((d, at));
                    }
                }
            }
        }
        if let Some((_, at)) = nearest {
            let length = normal.length().max(f32::EPSILON);
            best = Some((
                area,
                at,
                [normal.x / length, normal.y / length, normal.z / length],
            ));
        }
    }
    best.map(|(_, at, normal)| (at, normal))
}

/// One map's bytes on the GPU with its levels: `bytes_per_texel` at the
/// top, a quarter more at each level below (a 4 x 4 block at least, for a
/// block-compressed one).
#[must_use]
pub fn map_gpu_bytes(size: u32, bytes_per_texel: f64, block: bool) -> u64 {
    let mut total = 0.0;
    let mut side = size.max(1);
    loop {
        let s = if block { side.max(4) } else { side };
        total += f64::from(s) * f64::from(s) * bytes_per_texel;
        if side == 1 {
            break;
        }
        side /= 2;
    }
    total as u64
}

/// Run `texture-cache` with the arguments after the command's name.
///
/// # Errors
///
/// The archive cannot be read, a scene is not in it, or the committed
/// recipes do not parse.
pub fn run(args: impl Iterator<Item = OsString>) -> Result<(), DynError> {
    let options = parse(args)?;
    let bytes =
        fs::read(&options.prj).map_err(|error| format!("{}: {error}", options.prj.display()))?;
    let resources = assembly::bwd_resources(&bytes);
    let scenes: Vec<String> = if options.scenes == "all" {
        assembly::mission_scenes(&resources)
    } else {
        options.scenes.split(',').map(str::to_owned).collect()
    };
    let cache = match &options.cache {
        Some(root) => Cache::at(root),
        None => Cache::user().ok_or("no per-user cache directory: set MERCS_TEXTURE_CACHE")?,
    };
    let recipes = cache::recipes_by_key()?;
    let size = options.size;
    let raw_map = map_gpu_bytes(size, 4.0, false);
    // BC7 or BC3 albedo, BC5 normal and BC7 ORM: a byte a texel each.
    let block_map = map_gpu_bytes(size, 1.0, true);
    let mut reports = Vec::new();
    // Each texture is made once a run, however many scenes bind it.
    let mut done: HashMap<TextureKey, (Source, f64)> = HashMap::new();
    let started = Instant::now();
    for scene in &scenes {
        let closure = assembly::closure_of(&resources, scene);
        if closure.is_empty() {
            return Err(format!("{scene}: no such scene in the archive").into());
        }
        let world = mercs_app::world::assemble(&bytes, &closure);
        // Faces per image, the world's and the backdrop's, and the floor's
        // image as one more: what the GPU world draws, and so what a
        // material can dress. An image only an actor binds is drawn by the
        // stage, which takes no material.
        let mut faces = vec![0usize; world.images.len()];
        for face in world.faces.iter().chain(&world.backdrop_faces) {
            if let Some(image) = face.image
                && let Some(n) = faces.get_mut(image)
            {
                *n += 1;
            }
        }
        // The largest world face binding each image: where it stands.
        let mut largest: Vec<Option<Stands>> = vec![None; world.images.len()];
        for face in &world.faces {
            let (Some(image), Some(normal)) = (face.image, face.normal()) else {
                continue;
            };
            let corners = &face.positions[..face.corners.min(face.positions.len())];
            let Some(first) = corners.first() else {
                continue;
            };
            let area = corners
                .windows(2)
                .skip(1)
                .map(|pair| pair[0].minus(*first).cross(pair[1].minus(*first)).length() / 2.0)
                .sum::<f32>();
            let n = corners.len() as f32;
            let centre = corners.iter().fold([0.0f32; 3], |c, p| {
                [c[0] + p.x / n, c[1] + p.y / n, c[2] + p.z / n]
            });
            let length = normal.length().max(f32::EPSILON);
            if let Some(slot) = largest.get_mut(image)
                && slot.is_none_or(|(a, _, _)| area > a)
            {
                *slot = Some((
                    area,
                    centre,
                    [normal.x / length, normal.y / length, normal.z / length],
                ));
            }
        }
        let floor = world
            .bindings
            .resolve_registry_id(mercs_assets::face_images::GROUND_REGISTRY_ID)
            .ok()
            .and_then(|slot| world.image_index.get(slot).copied().flatten());
        if let Some(n) = floor.and_then(|image| faces.get_mut(image)) {
            *n += 1;
        }
        let on_actors = if options.actors {
            actor_faces(&bytes, &closure, &world)
        } else {
            Vec::new()
        };
        // Each image's key and original, as the client takes them, and the
        // faces the actors bind it with where the stage may draw its albedo:
        // not an image the stage keys that its recipe makes opaque.
        let mut keyed: BTreeMap<TextureKey, (usize, u16, u16, Vec<u8>)> = BTreeMap::new();
        let mut actor_keyed: BTreeMap<TextureKey, usize> = BTreeMap::new();
        let mut stands: BTreeMap<TextureKey, Stands> = BTreeMap::new();
        let mut key_of: Vec<Option<TextureKey>> = vec![None; world.images.len()];
        for (slot, bound) in world.bindings.images().iter().enumerate() {
            let Some(Some(index)) = world.image_index.get(slot) else {
                continue;
            };
            let image = &bound.decoded.image;
            if let Ok(key) = mercs_texgen::pixel_key(image.width, image.height, &image.pixels) {
                if let Some(k) = key_of.get_mut(*index) {
                    *k = Some(key);
                }
                let entry = keyed
                    .entry(key)
                    .or_insert_with(|| (0, image.width, image.height, image.pixels.clone()));
                entry.0 += faces.get(*index).copied().unwrap_or(0);
                let actor = on_actors.get(*index).copied().unwrap_or(0);
                let refused = world.images[*index].carries_alpha()
                    && recipes
                        .get(&key)
                        .is_some_and(|r| r.alpha == mercs_texgen::recipe::Alpha::Opaque);
                if actor > 0 && !refused {
                    *actor_keyed.entry(key).or_default() += actor;
                }
                if let Some(Some(face)) = largest.get(*index)
                    && stands.get(&key).is_none_or(|(a, _, _)| face.0 > *a)
                {
                    stands.insert(key, *face);
                }
            }
        }
        let mut families: BTreeMap<String, usize> = BTreeMap::new();
        let mut rows = Vec::new();
        let (mut made, mut cached, mut failed) = (0usize, 0usize, 0usize);
        let mut seconds_made = 0.0;
        let mut seconds_read = 0.0;
        let bound_with_recipe = keyed.keys().filter(|key| recipes.contains_key(key)).count();
        let actor_of = |key: &TextureKey| actor_keyed.get(key).copied().unwrap_or(0);
        let mut found: Vec<_> = keyed
            .iter()
            .filter(|(key, entry)| options.every_bound || entry.0 > 0 || actor_of(key) > 0)
            .filter_map(|(key, entry)| recipes.get(key).map(|r| (r, entry)))
            .collect();
        // The most faces first, as the client takes them, the actors' with
        // the world's.
        found.sort_by(|a, b| {
            (b.1.0 + actor_of(&b.0.texture_key()))
                .cmp(&(a.1.0 + actor_of(&a.0.texture_key())))
                .then(a.0.name().cmp(b.0.name()))
        });
        for (n, (recipe, (face_count, width, height, rgba))) in found.iter().enumerate() {
            *families.entry(recipe.family.clone()).or_default() += 1;
            let key = recipe.texture_key();
            let (source, seconds) = if let Some(&(source, seconds)) = done.get(&key) {
                (source, seconds)
            } else {
                let t = Instant::now();
                let original = Original {
                    width: *width,
                    height: *height,
                    rgba,
                };
                match cache.get(recipe, size, Some(original), options.threads) {
                    Ok((_, source, error)) => {
                        if let Some(error) = error {
                            eprintln!("texture-cache: {}: not kept: {error}", recipe.name());
                        }
                        let seconds = t.elapsed().as_secs_f64();
                        done.insert(key, (source, seconds));
                        (source, seconds)
                    }
                    Err(error) => {
                        eprintln!("texture-cache: {}: not made: {error}", recipe.name());
                        failed += 1;
                        continue;
                    }
                }
            };
            match source {
                Source::Cached => {
                    cached += 1;
                    seconds_read += seconds;
                }
                Source::Made | Source::MadeUnstored => {
                    made += 1;
                    seconds_made += seconds;
                }
            }
            eprintln!(
                "texture-cache: {scene}: {} of {}: {} ({}) {} in {seconds:.2} s",
                n + 1,
                found.len(),
                recipe.name(),
                recipe.family,
                match source {
                    Source::Cached => "read",
                    Source::Made => "made",
                    Source::MadeUnstored => "made, not kept",
                },
            );
            rows.push(json!({
                "name": recipe.name(),
                "family": recipe.family,
                "faces": face_count,
                "lights": recipe.emission.len(),
                "lit_spot": (!recipe.emission.is_empty())
                    .then(|| {
                        let original = Original {
                            width: *width,
                            height: *height,
                            rgba,
                        };
                        let maps = mercs_texgen::generate(recipe, SPOT_MAP, Some(original)).ok()?;
                        lit_spot(&world, &key_of, key, &maps.orm, (*width, *height))
                    })
                    .flatten()
                    .map(|(at, normal)| json!({
                        "at": at.map(f32::round),
                        "normal": normal.map(|v| (v * 1000.0).round() / 1000.0),
                    })),
                "largest_face": stands.get(&key).map(|(area, centre, normal)| json!({
                    "area": area.round(),
                    "centre": centre.map(f32::round),
                    "normal": normal.map(|v| (v * 1000.0).round() / 1000.0),
                })),
                "source": match source {
                    Source::Cached => "cached",
                    Source::Made => "made",
                    Source::MadeUnstored => "made-unstored",
                },
                "seconds": seconds,
            }));
        }
        let textures = found.len() as u64;
        let disk = textures * (3 * cache::map_bytes(size) as u64);
        let actors = options.actors.then(|| {
            let with_recipe = |key: &&TextureKey| recipes.contains_key(*key);
            let world_drawn: Vec<&TextureKey> = keyed
                .iter()
                .filter(|(_, entry)| entry.0 > 0)
                .map(|(key, _)| key)
                .filter(with_recipe)
                .collect();
            let actor_only: Vec<&TextureKey> = actor_keyed
                .keys()
                .filter(with_recipe)
                .filter(|key| keyed.get(*key).is_none_or(|entry| entry.0 == 0))
                .collect();
            let shared = actor_keyed.keys().filter(with_recipe).count() - actor_only.len();
            let mut actor_families: BTreeMap<String, usize> = BTreeMap::new();
            for key in &actor_only {
                if let Some(recipe) = recipes.get(*key) {
                    *actor_families.entry(recipe.family.clone()).or_default() += 1;
                }
            }
            let bytes_at = |size: u32| {
                let map = map_gpu_bytes(size, 4.0, false);
                world_drawn.len() as u64 * 3 * map + actor_only.len() as u64 * map
            };
            json!({
                "actor_images": on_actors.iter().filter(|&&n| n > 0).count(),
                "actor_keys": actor_keyed.len(),
                "actor_keys_with_recipe": actor_keyed.keys().filter(with_recipe).count(),
                "actor_only_with_recipe": actor_only.len(),
                "shared_with_the_world": shared,
                "actor_families": actor_families,
                "world_with_recipe": world_drawn.len(),
                "gpu_bytes_2048": bytes_at(2048),
                "gpu_bytes_1024": bytes_at(1024),
                "fits_default_budget_at_2048": bytes_at(2048) <= DEFAULT_BUDGET,
            })
        });
        reports.push(json!({
            "scene": scene,
            "images": world.images.len(),
            "distinct_keys": keyed.len(),
            "bound_with_recipe": bound_with_recipe,
            "drawn_with_recipe": found.len(),
            "families": families,
            "made": made,
            "cached": cached,
            "failed": failed,
            "seconds_made": seconds_made,
            "seconds_read": seconds_read,
            "cache_bytes": disk,
            "gpu_bytes_rgba8_mipped": textures * 3 * raw_map,
            "gpu_bytes_block_mipped": textures * 3 * block_map,
            "textures": rows,
            "actors": actors,
        }));
    }
    let (files, bytes_on_disk) = cache.usage();
    let report: Value = json!({
        "cache": cache.root().display().to_string(),
        "size": size,
        "threads": options.threads,
        "seconds": started.elapsed().as_secs_f64(),
        "distinct_textures": done.len(),
        "cache_files": files,
        "cache_bytes": bytes_on_disk,
        "per_texture_gpu_bytes_rgba8_mipped": 3 * raw_map,
        "per_texture_gpu_bytes_block_mipped": 3 * block_map,
        "scenes": reports,
    });
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

/// The client's budget, `MERCS_TEXTURES_BUDGET`'s default: 3072 MiB.
const DEFAULT_BUDGET: u64 = 3072 << 20;

/// **Faces per image the scene's archive actors bind** (T4a): every chassis
/// its groups spawn, at detail levels 1 (the actor) and 2 (its wreck),
/// each face once as authored and once more for each team whose camouflage
/// rebinds it, as the client binds `chassis_faces` and `team_faces`.
fn actor_faces(
    archive: &[u8],
    closure: &assembly::Closure,
    world: &mercs_app::world::MissionWorld,
) -> Vec<usize> {
    use mercs_assets::{camouflage, chassis_model, groups};
    let mut counts = vec![0usize; world.images.len()];
    let groups = groups::assemble(closure, |_| None);
    let teams: std::collections::BTreeSet<u32> = groups
        .groups
        .iter()
        .filter_map(|group| group.team_identity)
        .collect();
    let camo = camouflage::table(closure);
    let chassis: std::collections::BTreeSet<String> = groups
        .members
        .iter()
        .map(|member| member.chassis_resource.to_ascii_lowercase())
        .filter(|name| !name.is_empty())
        .collect();
    let image_of = |word| {
        world
            .bindings
            .resolve(word)
            .ok()
            .and_then(|slot| world.image_index.get(slot).copied().flatten())
    };
    for name in &chassis {
        for level in [chassis_model::NEAREST_DETAIL_LEVEL, 2] {
            for face in &chassis_model::geometry(archive, name, level).faces {
                let own = image_of(face.surface_word);
                let mut images = vec![own];
                for &team in &teams {
                    let image = image_of(camouflage::actor_word(face.surface_word, &camo, team));
                    if image != own {
                        images.push(image);
                    }
                }
                for image in images.into_iter().flatten() {
                    if let Some(n) = counts.get_mut(image) {
                        *n += 1;
                    }
                }
            }
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_maps_levels_add_a_third() {
        // 2048 RGBA with its levels: 4/3 of 16 MiB, plus the last levels'
        // rounding.
        let raw = map_gpu_bytes(2048, 4.0, false);
        assert_eq!(raw, 22_369_620);
        // Block-compressed at a byte a texel, the smallest levels a block.
        let block = map_gpu_bytes(2048, 1.0, true);
        assert_eq!(block, 5_592_432);
    }
}
