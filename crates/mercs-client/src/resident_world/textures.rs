//! **The remade textures in flight** (task T4 of
//! `docs/PLAN_ENHANCED_WORLD_AND_VR.md`, [ADR 0047]): the mission's bound
//! images dressed with the maps `mercs-texgen` makes from the committed
//! recipes, through F4's material slots (`crate::hardware::world_materials`).
//!
//! [ADR 0047]: ../../../../docs/decisions/0047-remade-textures.md
//!
//! **Off by default.** `MERCS_TEXTURES=remade` turns it on; `original`, or
//! nothing, draws the originals, and then nothing here runs and every frame
//! is today's. It is a machine lever, read when a mission's world goes up,
//! as F4's mips and light levers are; whether it becomes a Presentation
//! entry (ADR 0019) or a Graphics row is the owner's question.
//!
//! **What it needs.** Only the GPU world renderer draws materials (ADR 0045
//! section 8), so **the lever switches the GPU world on** with the CPU stage
//! chosen (the owner's answer 3 of wave 2, F3b; `super::requested`, which
//! says so once on the log). The explicit `MERCS_WORLD_RENDERER=cpu`
//! diagnostic override keeps originals and warns about that limitation. And
//! the linear texture filter: under the nearest fetch the log says so and the
//! originals are drawn. **Classic's look draws the originals whatever the
//! filter** (K6, `hardware::image_look::classic_images`): since 2026-10-14
//! Classic samples them linearly, and the look, not the filter, keeps them.
//! Of the world's images, only those the GPU world draws (the world's faces,
//! the backdrop's and the floor) are dressed with a material.
//!
//! **Archive actors keep their original images by default** (owner D10).
//! They consume no mission texture budget, including keys shared with the world.
//! The following T4a path remains only for explicit diagnostic opt-in via
//! `MERCS_TEXTURES_ACTORS=remade`.
//! **The diagnostic takes the albedo alone, on the stage** (T4a, ADR 0047
//! section 11, the owner's answer 5 to wave 2), under either world renderer:
//! every image an archive Mech, vehicle, aircraft, emplacement or wreck binds
//! ([`super::actor_images`]) whose key has a recipe is drawn by the stage
//! from its remade albedo with its levels (`crate::hardware::stage_albedo`),
//! lit by the stage's own flat light per face; its normal and ORM have
//! nothing to act on there and are not used. The remade Mechs keep their
//! own. `MERCS_TEXTURES_ACTORS=off` keeps the actors' originals.
//!
//! **What is dressed.** Every drawn image whose pixel key has a committed
//! recipe: the ground, metal-panel, vehicle-prop, paved, facade and signage
//! families. `ROOF1`–`ROOF6` and the families without recipes (sprites and
//! effects, sky, cockpit) keep their originals. The albedo, normal and ORM
//! maps are bound; F4's emission map stays empty.
//!
//! **What glows** (T3e, ADR 0047 decision 12): a recipe's lights ride in the
//! ORM's alpha (the scene light's hold on the texel), so they cost no memory
//! and the budget below is unchanged. [`EMISSION_LEVER`]
//! (`MERCS_EMISSION=off`) draws them as paint; [`EMISSION_FOG_LEVER`]
//! (`MERCS_EMISSION_FOG=clear`) lets them show through the fog, as the 8-bit
//! build's fixed ramp entries do, where by default the fog covers them as the
//! 16-bit device fogs every face.
//!
//! **The size**: `MERCS_TEXTURES_SIZE`, 2048 by default (the owner), 1024
//! the lower tier a standalone headset will need.
//!
//! **The cache** (`mercs_texgen::cache`): a texture's maps are made once and
//! kept in the per-user cache, keyed by the image's pixel key, the size and
//! the recipe's digest, so a changed recipe or size is made again and
//! nothing stale is drawn.
//!
//! **A flight does not wait for them.** The mission starts on the originals;
//! a thread reads each texture from the cache, or makes it on half the
//! machine's threads, makes its levels and puts them on the device, and the
//! frame binds one a frame as they arrive, the most-drawn images first, at
//! the cost of a bind group. The world takes the
//! `enhanced` variant from the start, under which an image with no material
//! draws as today. `MERCS_TEXTURES_WAIT=1` makes them all before the world
//! goes up instead (the self-tests and the standard run, whose frames must
//! hold them); `mercs-tool texture-cache` fills the cache ahead of a flight
//! with its progress.
//!
//! **The budget**: `MERCS_TEXTURES_BUDGET` MiB of maps a mission, 3072 by
//! default (uncompressed 8-bit RGBA with levels: 64 MiB a texture at 2048,
//! 16 at 1024; an actor's albedo alone a third of that, and nothing more
//! where the world draws the same image, whose albedo it shares). The
//! world's textures and diagnostic actor replacements are counted together, the most-drawn
//! first. A mission over it at its size takes the lower tier; a mission
//! over it at that keeps its least-drawn images' originals.
pub mod bake;
pub mod ice_sheen;
pub mod prune;
pub mod traced;

use super::actor_images::ActorImages;
use super::{Claim, ResidentWorld, image_keys};
use crate::hardware::Hardware;
use crate::hardware::compression::{self, Made, Slot};
use crate::hardware::stage_albedo;
use crate::hardware::world_materials::{self, Map, Material, Registry};
use mercs_app::world::MissionWorld;
use mercs_render::raster::Face;
use mercs_texgen::TextureKey;
use mercs_texgen::cache::{self, Cache, Source};
use mercs_texgen::recipe::{Alpha, Recipe};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// `MERCS_TEXTURES=original|remade` (ADR 0047's name), original when unset.
pub const LEVER: &str = "MERCS_TEXTURES";
/// `MERCS_TEXTURES_SIZE`: the maps' side, 2048 by default.
pub const SIZE_LEVER: &str = "MERCS_TEXTURES_SIZE";
/// `MERCS_TEXTURES_BUDGET`: MiB of maps a mission may hold.
pub const BUDGET_LEVER: &str = "MERCS_TEXTURES_BUDGET";
/// `MERCS_TEXTURES_WAIT=1`: make them all before the world goes up.
pub const WAIT_LEVER: &str = "MERCS_TEXTURES_WAIT";
/// The default budget, MiB.
pub const BUDGET_MIB: u64 = 3072;
/// `MERCS_EMISSION=off`: the recipes' lights drawn as paint (on otherwise).
pub const EMISSION_LEVER: &str = "MERCS_EMISSION";
/// `MERCS_EMISSION_FOG=fogged|clear`: whether the fog covers what glows
/// (fogged, the default) or it shows through (clear).
pub const EMISSION_FOG_LEVER: &str = "MERCS_EMISSION_FOG";

/// Glass response on remade facade textures. Off restores the old recipe
/// before cache lookup, including every mip of the old normal/ORM maps.
pub const WINDOWS_LEVER: &str = "MERCS_WINDOWS";

pub fn windows_enabled(value: Option<&str>) -> bool {
    !matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("off" | "0" | "legacy" | "false")
    )
}

/// `MERCS_WINDOW_TINTS=mixed|warm`: the colours the lit night windows take
/// (N11, the owner's B5). `mixed`, the default, gives each lit tile one of
/// warm yellow, harsh white and light cyan by its rank in its 4x4 block
/// (two, two and one of a block's five); `warm` is T3f's one warm colour.
/// A runtime choice in the material's uniform: no recipe, map or cache
/// identity changes, so nothing is remade.
pub const WINDOW_TINTS_LEVER: &str = "MERCS_WINDOW_TINTS";

/// The window response `glow.z` carries: 0 none, 1 the one warm colour, 2
/// the mixed tints. Anything but `warm` (or `single`, `t3f`) is `mixed`.
#[must_use]
pub fn window_response_mode(windows: bool, tints: Option<&str>) -> f32 {
    if !windows {
        return 0.0;
    }
    match tints.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("warm" | "single" | "t3f") => 1.0,
        _ => 2.0,
    }
}

/// Enhanced policy: the largest authored RGB energy channel is below .5.
/// The shipped night records top out at .470589; daylight starts at 1.0.
/// Missing/legacy light never acquires invented night emission.
pub fn authored_night(scene: Option<mercs_render::scene_light::SceneLight>) -> bool {
    scene.is_some_and(|scene| {
        (0..3)
            .all(|c| scene.ambient[c] + scene.lights[0].colour[c] + scene.lights[1].colour[c] < 0.5)
    })
}

/// The lights' gain: 1, or 0 under `MERCS_EMISSION=off`.
#[must_use]
pub fn emission_gain(value: Option<&str>) -> f32 {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("off" | "0" | "no" | "false" | "paint") => 0.0,
        _ => 1.0,
    }
}

/// Whether the fog covers what glows: unless `MERCS_EMISSION_FOG=clear`.
#[must_use]
pub fn emission_fogged(value: Option<&str>) -> bool {
    !matches!(
        value.map(|v| v.trim().to_ascii_lowercase()).as_deref(),
        Some("clear" | "through" | "off")
    )
}

/// Whether the lever asks for the remade textures.
#[must_use]
pub fn chosen() -> bool {
    lever_word(crate::graphics_settings::word(LEVER).as_deref())
}

/// The lever's word: `remade` (or `enhanced`, `on`) asks for them; anything
/// else, or nothing, draws the originals.
#[must_use]
pub fn lever_word(value: Option<&str>) -> bool {
    stage_albedo::textures_word(value)
}

/// The maps' side: the lever's, or the Graphics page's texture size under
/// it (ADR 0191, `graphics_settings::word`), when it is a power of two the
/// generator takes; 2048 otherwise.
#[must_use]
pub fn size() -> u32 {
    size_of(crate::graphics_settings::word(SIZE_LEVER).as_deref())
}

fn size_of(word: Option<&str>) -> u32 {
    word.and_then(|v| v.trim().parse::<u32>().ok())
        .filter(|s| {
            s.is_power_of_two()
                && (mercs_texgen::generate::LEAST_SIZE..=mercs_texgen::generate::MOST_SIZE)
                    .contains(s)
        })
        .unwrap_or(mercs_texgen::DEFAULT_SIZE)
}

/// **The most remade textures a mission's world draws**: `mcc4scn1`'s
/// (`sig2scn1` draws 19 and `bet1scn1` 26; the census behind the budget's
/// test). What the Graphics page's estimate counts.
pub const MOST_WORLD_TEXTURES: u64 = 42;

/// **The video memory the remade world textures take at the most** with
/// their maps `size` a side (ADR 0191): [`MOST_WORLD_TEXTURES`] materials
/// of three maps each, as BC7 blocks where `compressed` (the flight's,
/// unless the compression's lever says off). A mission with fewer takes
/// less, and a slope's or a blend's second material a little more.
#[must_use]
pub fn most_device_bytes(size: u32, compressed: bool) -> u64 {
    MOST_WORLD_TEXTURES * 3 * compression::chain_bytes(size, compressed)
}

fn budget() -> u64 {
    std::env::var(BUDGET_LEVER)
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .unwrap_or(BUDGET_MIB)
        << 20
}

fn wait() -> bool {
    std::env::var(WAIT_LEVER).is_ok_and(|v| matches!(v.trim(), "1" | "on" | "yes" | "true"))
}

/// One texture's maps on the device at `size`: albedo, normal and ORM with
/// their levels, and the one-texel emission.
#[must_use]
pub fn material_bytes(size: u32) -> u64 {
    let mut level = 0u64;
    let mut side = u64::from(size.max(1));
    loop {
        level += side * side * 4;
        if side == 1 {
            break;
        }
        side /= 2;
    }
    3 * level + 4
}

/// One texture's albedo on the device at `size` with its levels: what an
/// actor's image takes on the stage (T4a).
#[must_use]
pub fn albedo_bytes(size: u32) -> u64 {
    (material_bytes(size) - 4) / 3
}

/// **What fits the budget** when the textures cost differently (the
/// world's three maps, an actor's albedo alone): `cost(size)` lists each
/// one's bytes at a size, the most-drawn first. The size they all take
/// (`size`, or the lower tier when their sum passes the budget at it), and
/// how many of them, from the first, fit at that size.
#[must_use]
pub fn fit_costs(cost: impl Fn(u32) -> Vec<u64>, size: u32, budget: u64) -> (u32, usize) {
    let fitting = |costs: &[u64]| {
        let mut total = 0u64;
        costs
            .iter()
            .take_while(|&&c| {
                total += c;
                total <= budget
            })
            .count()
    };
    let at = cost(size);
    if at.iter().sum::<u64>() <= budget || size <= mercs_texgen::LOWER_SIZE {
        return (size, fitting(&at));
    }
    (
        mercs_texgen::LOWER_SIZE,
        fitting(&cost(mercs_texgen::LOWER_SIZE)),
    )
}

/// One texture to dress: its recipe, the images' key, the original's
/// pixels where the recipe needs them, whether its alpha means something,
/// how many faces the GPU world draws with it, the images the archive actors
/// bind with its key and their faces (T4a), and the world's faces the
/// stage draws with those images.
struct Job {
    recipe: Recipe,
    slope: Option<(Recipe, crate::slope_materials::Choice)>,
    /// A second shallow material blended into the paired one (N12,
    /// [`super::material_blend`]).
    blend: Option<Recipe>,
    /// Whether the relief ground draws M8's variety in this material
    /// ([`super::terrain_variety`]); `blend` is then the family's variant.
    variety: bool,
    key: TextureKey,
    original: Option<(u16, u16, Vec<u8>)>,
    keyed: bool,
    faces: usize,
    actors: Vec<usize>,
    actor_faces: usize,
    /// The world's faces the stage draws with the actors' images, which
    /// take the albedo with them.
    world_on_stage: usize,
    /// **The stage's animated world faces that can show this image** (P11,
    /// [`super::stage_world`]): a restored identifier's frame, which the
    /// stage draws from its remade albedo as it draws an actor's; its
    /// images are in `actors`, the images the stage dresses.
    frames: usize,
    /// **A tinted copy's tint** ([`crate::world_assets::with_tints`]): its
    /// albedo is the recipe's multiplied by it, made from the texels (never
    /// the recipe's blocks, which hold the untinted albedo), and kept by
    /// its texels, never under the recipe. `None` for every other.
    tint: Option<[f32; 3]>,
}

/// Whether a traced texture is held to the lower tier ([`Job::made_at`]):
/// on Android only.
const TRACED_AT_THE_LOWER_TIER: bool = cfg!(target_os = "android");

impl Job {
    /// Its bytes on the device at `size`: the world's three maps where the
    /// world draws it, whose albedo an actor shares; an actor's albedo alone
    /// otherwise (a world frame's at its own size, [`Job::made_at`]).
    fn cost(&self, size: u32) -> u64 {
        if self.faces > 0 {
            material_bytes(self.made_at(size))
                * (1 + u64::from(self.slope.is_some()) + u64::from(self.blend.is_some()))
        } else if self.actors.is_empty() {
            0
        } else {
            albedo_bytes(self.made_at(size))
        }
    }

    /// **The side its maps are made at** when the mission's are `size`: a
    /// texture only the stage's animated world faces draw is held to
    /// [`super::stage_world::MOST_SIZE`] (P11: sol1's billboard is 32 frames
    /// of 128 texels, each made and held for itself); **on Android a texture
    /// whose recipe traces the original's pixels at most at the lower tier**
    /// (phase D, the owner's word of 2026-11-29: the traced maps are never
    /// shipped, and the phone encodes none, so they go up uncompressed;
    /// 1024 bounds their memory); every other at `size`.
    fn made_at(&self, size: u32) -> u32 {
        if self.frames > 0 && self.faces == 0 && self.actor_faces == 0 {
            size.min(super::stage_world::MOST_SIZE)
        } else if TRACED_AT_THE_LOWER_TIER && self.original.is_some() {
            size.min(mercs_texgen::LOWER_SIZE)
        } else {
            size
        }
    }
}

/// The CPU diagnostic stage keeps original world textures. Report that
/// requested replacements cannot be shown on this path.
pub fn stage_draws() {
    world_materials::expect_none();
    if chosen() {
        println!(
            "textures: {LEVER}=remade, but the CPU diagnostic stage is drawing the world ({}); world textures and assets remain original",
            super::LEVER
        );
    }
}

/// **No remade textures for the next world uploaded**, whatever the lever
/// says: what `--probe world` sets before it holds the GPU world to the
/// stage's look, which cannot draw them.
pub fn set_aside() {
    world_materials::expect_none();
    world_materials::set_registry(None);
}

/// Count each kept job in at most one cache. Both predicates can open files,
/// and a single block probe may check multiple maps, sizes and roots.
fn cache_counts<T>(
    jobs: &[T],
    mut blocks: impl FnMut(&T) -> bool,
    mut cached: impl FnMut(&T) -> bool,
) -> (usize, usize) {
    let (mut held, mut read) = (0, 0);
    for job in jobs {
        if blocks(job) {
            held += 1;
        } else if cached(job) {
            read += 1;
        }
    }
    (held, read)
}

/// **Make ready the mission's remade textures**: the world's, before
/// `resident` goes up on `device` (none when the stage draws the world),
/// including remade world geometry, and the diagnostic archive actors' albedo
/// on the stage (T4a, `actors`, under both world renderers). Nothing with
/// the lever off; otherwise, from the cache or made, all now under
/// [`WAIT_LEVER`] and as they arrive otherwise. Prints what it chose and why.
pub fn prepare(
    world: &MissionWorld,
    resident: Option<&ResidentWorld>,
    floor: Option<&Face>,
    actors: &ActorImages,
    device: &mut Hardware,
) {
    if resident.is_some() {
        world_materials::expect_none();
        world_materials::set_registry(None);
    }
    if !chosen() {
        return;
    }
    // The blocks' format the lines name: BC7, or ASTC on a phone (phase D).
    let blocks_name = compression::shipped_blocks().name();
    // **Classic draws the archive's images as they are** (K6): it samples
    // them with the linear filter since 2026-10-14, and its look keeps them
    // and the original's sky; the nearest filter kept them before.
    if crate::hardware::image_look::classic_images() {
        println!(
            "textures: {LEVER}=remade, but the Classic presentation draws the archive's images as they are (sampled by the device's filter); the originals are drawn"
        );
        return;
    }
    if !device.draws_materials() {
        println!(
            "textures: {LEVER}=remade, but the nearest fetch draws the images as they are; the remade textures need the linear filter, so the originals are drawn"
        );
        return;
    }
    let dress_actors = stage_albedo::chosen() && device.stage_takes_albedo() && !actors.is_empty();
    if !dress_actors {
        println!(
            "textures: the archive actors keep their originals ({}=off)",
            stage_albedo::ACTORS_LEVER
        );
    }
    if resident.is_none() && !dress_actors {
        return;
    }
    // **The stage's animated world faces take their remade frame** (P11):
    // under the GPU world, which leaves them to the stage, where the stage
    // samples by its levels.
    let mut frames = (resident.is_some() && device.stage_takes_world_albedo())
        .then(|| super::stage_world::frames(world));
    let mut recipes = match cache::recipes_by_key() {
        Ok(recipes) => recipes,
        Err(error) => {
            println!(
                "textures: the committed recipes do not parse ({error}); the originals are drawn"
            );
            return;
        }
    };
    // Enhanced's remade runway and decals (P10): the remade textures reach
    // only a look that is not Classic's.
    println!("{}", super::remade_images::extend(&mut recipes));
    // **sol1's billboard drawn from its strokes** (P12), whose frames then
    // make no image.
    if let Some(counts) = frames.as_mut()
        && let Some(line) = super::stage_world::draw_strokes(world, &recipes, counts, device)
    {
        println!("{line}");
    }
    let Plan {
        mut jobs,
        wanted,
        budget,
        size,
        kept,
    } = plan(
        world,
        resident,
        floor,
        dress_actors.then_some(actors),
        frames.as_deref(),
        &recipes,
    );
    println!(
        "{}",
        super::stage_world::described(
            world,
            frames.is_some(),
            jobs.iter()
                .filter(|j| j.frames > 0)
                .map(|j| (j.recipe.name(), j.made_at(size))),
        )
    );
    let windows = windows_enabled(crate::graphics_settings::word(WINDOWS_LEVER).as_deref());
    let window_jobs = jobs
        .iter()
        .filter(|j| j.faces > 0 && j.recipe.windows.is_some())
        .count();
    println!(
        "window materials: {window_jobs} glass recipes; {WINDOWS_LEVER} {}; night tints {} ({WINDOW_TINTS_LEVER}); authored night max RGB energy < 0.5; emission follows MERCS_EMISSION_FOG",
        if windows {
            "on"
        } else {
            "off (original recipe maps)"
        },
        if window_response_mode(windows, std::env::var(WINDOW_TINTS_LEVER).ok().as_deref()) > 1.5 {
            "mixed: warm yellow, harsh white, light cyan by tile rank 2:2:1"
        } else {
            "one warm colour"
        },
    );
    let cache = Cache::user();
    // **Found by their recipe, nothing to make** (P8): with a device that
    // takes BC7, a world's material whose maps' blocks are all held (its
    // slope's too) makes no texture; counted from the files' headers.
    let blocks = device.material_uploader().takes_blocks();
    let by_blocks = |j: &Job| {
        blocks
            && j.faces > 0
            && j.actors.is_empty()
            && j.tint.is_none()
            && holds(&j.recipe, size, &material_slots(j.keyed))
            && j.slope
                .as_ref()
                .is_none_or(|(r, _)| holds(r, size, &material_slots(false)))
    };
    let (held_now, cached) = cache_counts(&jobs[..kept], by_blocks, |j| {
        cache.as_ref().is_some_and(|c| {
            c.holds(&j.recipe, j.made_at(size))
                && j.slope.as_ref().is_none_or(|(r, _)| c.holds(r, size))
        })
    });
    let total: u64 = jobs[..kept].iter().map(|j| j.cost(size)).sum();
    let world_jobs = jobs.iter().filter(|j| j.faces > 0).count();
    let actor_jobs = jobs.iter().filter(|j| !j.actors.is_empty()).count();
    let lower = if size == wanted {
        String::new()
    } else {
        format!(
            " (the lower tier: {} at {wanted} would pass the budget)",
            jobs.len()
        )
    };
    let dropped = if kept < jobs.len() {
        format!(
            "; the {} least-drawn keep their originals",
            jobs.len() - kept
        )
    } else {
        String::new()
    };
    let root = cache
        .as_ref()
        .map_or("none: no per-user directory".to_owned(), |c| {
            c.root().display().to_string()
        });
    if resident.is_some() {
        println!(
            "textures: remade ({LEVER}): {world_jobs} of the world's {} images drawn on the GPU have a recipe ({}), at {size}{lower}; {} MiB of maps{} against a budget of {} MiB{dropped}; {held_now} found as {blocks_name} blocks by their recipe, {cached} in the cache ({root}), {} to make",
            world.images.len(),
            families(jobs.iter().filter(|j| j.faces > 0)),
            total >> 20,
            if dress_actors {
                " with the actors' albedo"
            } else {
                ""
            },
            budget >> 20,
            kept - cached - held_now,
        );
    }
    if dress_actors {
        let shared = jobs
            .iter()
            .filter(|j| j.faces > 0 && !j.actors.is_empty())
            .count();
        let albedo: u64 = jobs[..kept]
            .iter()
            .filter(|j| j.faces == 0)
            .map(|j| j.cost(size))
            .sum();
        let world_on_stage: usize = jobs[..kept].iter().map(|j| j.world_on_stage).sum();
        println!(
            "textures: actors (T4a): {actor_jobs} of the {} images the archive actors bind have a recipe ({}), their albedo alone drawn by the stage, {shared} of them sharing the world's{}; {} MiB of albedo{}; {}",
            actors.images().count(),
            families(jobs.iter().filter(|j| !j.actors.is_empty())),
            if world_on_stage > 0 {
                format!(
                    ", and {world_on_stage} of the world's faces the stage draws with their images take it too"
                )
            } else {
                String::new()
            },
            albedo >> 20,
            if resident.is_some() {
                String::new()
            } else {
                format!(
                    ", at {size}{lower}, against a budget of {} MiB{dropped}; {held_now} found as {blocks_name} blocks by their recipe, {cached} in the cache ({root}), {} to make",
                    budget >> 20,
                    kept - cached - held_now
                )
            },
            actors.described(),
        );
        unrecipied(world, actors, &recipes);
    }
    jobs.truncate(kept);
    if jobs.is_empty() {
        return;
    }
    let world_kept = jobs.iter().any(|j| j.faces > 0);
    let actors_kept = jobs.iter().any(|j| !j.actors.is_empty());
    let stage = device.stage_albedo_uploader();
    if wait() {
        let started = Instant::now();
        let threads = std::thread::available_parallelism().map_or(1, usize::from);
        let mut registry = Registry::new();
        let (mut made, mut read, mut found, mut ready, mut dressed) = (0, 0, 0, 0, 0);
        let _ = counted();
        for (n, job) in jobs.iter().enumerate() {
            if let Some((material, source)) =
                make(cache.as_ref(), job, size, threads, n, jobs.len(), blocks)
            {
                match source {
                    Got::Cached => read += 1,
                    Got::Made => made += 1,
                    Got::Blocks => found += 1,
                }
                ready += 1;
                // The world uploads its materials when it goes up, after
                // this; so a key both draw takes its albedo twice here.
                if !job.actors.is_empty()
                    && let Some(albedo) = &material.albedo
                {
                    device.dress_stage_now(&job.actors, stage.upload(albedo, job.keyed));
                    dressed += 1;
                }
                if job.faces > 0 {
                    registry.insert(job.key, Arc::new(material));
                }
            }
        }
        let (generated, written) = counted();
        println!(
            "textures: {} of {} ready before the world went up ({WAIT_LEVER}), {made} made and {read} read, {found} found as {blocks_name} blocks by their recipe, in {:.1} s; {generated} textures generated in all, {written} bytes written to the texture cache; {dressed} albedos on the stage's actor images, {} MiB",
            ready,
            jobs.len(),
            started.elapsed().as_secs_f64(),
            device.stage_albedo_held().1,
        );
        if resident.is_some() {
            world_materials::set_registry(Some(registry));
        }
        return;
    }
    let world_epoch = if world_kept {
        world_materials::expect_arrivals()
    } else {
        0
    };
    let stage_epoch = if actors_kept {
        device.expect_stage_albedo()
    } else {
        0
    };
    let uploader = device.material_uploader();
    let threads = (std::thread::available_parallelism().map_or(2, usize::from) / 2).max(1);
    let spawned = std::thread::Builder::new()
        .name("remade textures".to_owned())
        .spawn(move || {
            let started = Instant::now();
            let (mut made, mut read, mut found) = (0, 0, 0);
            let _ = counted();
            for (n, job) in jobs.iter().enumerate() {
                if !world_materials::wanted(world_epoch) && !stage_albedo::wanted(stage_epoch) {
                    println!(
                        "textures: the mission ended; stopped after {n} of {}",
                        jobs.len()
                    );
                    return;
                }
                let Some((material, source)) =
                    make(cache.as_ref(), job, size, threads, n, jobs.len(), blocks)
                else {
                    continue;
                };
                match source {
                    Got::Cached => read += 1,
                    Got::Made => made += 1,
                    Got::Blocks => found += 1,
                }
                let mut shared = None;
                if job.faces > 0 {
                    let uploaded = uploader.upload(&material, job.keyed);
                    if !job.actors.is_empty() {
                        shared = Some(uploaded.albedo());
                    }
                    world_materials::arrive(world_epoch, job.key, uploaded);
                }
                if !job.actors.is_empty()
                    && stage_albedo::wanted(stage_epoch)
                    && let Some(albedo) = &material.albedo
                {
                    let made = match &shared {
                        Some(view) => stage.share(view),
                        None => stage.upload(albedo, job.keyed),
                    };
                    stage_albedo::arrive(stage_epoch, job.key, job.actors.clone(), made);
                }
            }
            let (generated, written) = counted();
            println!(
                "textures: all {} handed to the device in {:.1} s, {made} made and {read} read from the cache, {found} found as {blocks_name} blocks by their recipe; {generated} textures generated in all, {written} bytes written to the texture cache",
                jobs.len(),
                started.elapsed().as_secs_f64()
            );
            // **The flight's one BC7 line** (P6), when they arrived.
            if let Some(compressed) = crate::hardware::compression::report() {
                println!("renderer: materials: {compressed}");
            }
        });
    if let Err(error) = spawned {
        println!("textures: no thread to make them on ({error}); the originals are drawn");
        world_materials::expect_none();
    }
}

/// **What a mission's remade textures come to**: the jobs, the most-drawn
/// first, with the window lever applied to their recipes; the size asked
/// for and the budget; the size they take and how many of them fit.
struct Plan {
    jobs: Vec<Job>,
    wanted: u32,
    budget: u64,
    size: u32,
    kept: usize,
}

/// [`Plan`] for a mission: what [`prepare`] makes ready and what
/// [`bake::bake`] bakes, one rule for both (P6).
fn plan(
    world: &MissionWorld,
    resident: Option<&ResidentWorld>,
    floor: Option<&Face>,
    actors: Option<&ActorImages>,
    frames: Option<&[usize]>,
    recipes: &HashMap<TextureKey, Recipe>,
) -> Plan {
    let mut jobs = jobs(world, resident, floor, actors, frames, recipes);
    if !windows_enabled(crate::graphics_settings::word(WINDOWS_LEVER).as_deref()) {
        for job in &mut jobs {
            job.recipe.windows = None;
        }
    }
    let wanted = size();
    let budget = budget();
    let (size, kept) = fit_costs(|s| jobs.iter().map(|j| j.cost(s)).collect(), wanted, budget);
    Plan {
        jobs,
        wanted,
        budget,
        size,
        kept,
    }
}

/// The jobs' families, `3 metal-panel, 1 signage`.
fn families<'a>(jobs: impl Iterator<Item = &'a Job>) -> String {
    let mut families: BTreeMap<&str, usize> = BTreeMap::new();
    for job in jobs {
        *families.entry(job.recipe.family.as_str()).or_default() += 1;
    }
    families
        .iter()
        .map(|(family, n)| format!("{n} {family}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// **The actors' images with no recipe**, said once: how many by family
/// (T2's table), and those the table does not hold (an image the client
/// derives, as the windscreens' flattened sky and the company's crest).
fn unrecipied(world: &MissionWorld, actors: &ActorImages, recipes: &HashMap<TextureKey, Recipe>) {
    let keys = image_keys(world);
    let table: HashMap<TextureKey, (String, String)> = mercs_texgen::families::table()
        .map(|rows| {
            rows.into_iter()
                .map(|row| {
                    (
                        row.key,
                        (row.family.slug().to_owned(), row.name().to_owned()),
                    )
                })
                .collect()
        })
        .unwrap_or_default();
    let mut by_family: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut derived = 0;
    let mut seen = HashSet::new();
    for image in actors.images() {
        match keys.get(image).copied().flatten() {
            Some(key) if recipes.contains_key(&key) => {}
            Some(key) => {
                if seen.insert(key) {
                    let (family, name) = table
                        .get(&key)
                        .cloned()
                        .unwrap_or_else(|| ("not in the table".to_owned(), key.short()));
                    by_family.entry(family).or_default().insert(name);
                }
            }
            None => derived += 1,
        }
    }
    if by_family.is_empty() && derived == 0 {
        return;
    }
    let mut parts: Vec<String> = by_family
        .iter()
        .map(|(family, names)| {
            format!(
                "{} {family} ({})",
                names.len(),
                names.iter().cloned().collect::<Vec<_>>().join(" ")
            )
        })
        .collect();
    if derived > 0 {
        parts.push(format!(
            "{derived} made by the client (the windscreens' flattened sky, the crest)"
        ));
    }
    println!(
        "textures: actors (T4a): without a recipe, kept as they are: {}",
        parts.join("; ")
    );
}

/// The drawn images with a recipe, one job a key, the most-drawn first:
/// the world's faces the GPU world draws (with `resident`), and the images
/// `actors` bind, which the stage draws with the albedo alone, and the
/// frames of the stage's animated world faces (`frames`, P11,
/// [`super::stage_world::frames`]), which it draws the same way.
fn jobs(
    world: &MissionWorld,
    resident: Option<&ResidentWorld>,
    floor: Option<&Face>,
    actors: Option<&ActorImages>,
    frames: Option<&[usize]>,
    recipes: &HashMap<TextureKey, Recipe>,
) -> Vec<Job> {
    // Drawn faces per image, in the order the device lists them.
    let mut faces = vec![0usize; world.images.len()];
    // And the world's faces the stage draws, which share an actor's image
    // on the stage: every one without the GPU world.
    let mut on_stage = vec![0usize; world.images.len()];
    let listed = world.faces.iter().chain(&world.backdrop_faces).chain(floor);
    match resident {
        Some(resident) => {
            for (index, (face, claim)) in listed.zip(&resident.claims).enumerate() {
                if resident.remade_at(index).is_some() {
                    continue;
                }
                let counts = if *claim == Claim::Stage {
                    &mut on_stage
                } else {
                    &mut faces
                };
                if let Some(count) = face.image.and_then(|i| counts.get_mut(i)) {
                    *count += 1;
                }
            }
        }
        None => {
            for face in listed {
                if let Some(count) = face.image.and_then(|i| on_stage.get_mut(i)) {
                    *count += 1;
                }
            }
        }
    }
    // Replacements can bind a different subset of keys from the original
    // blocks. Count their actual faces, without charging the hidden originals.
    if let Some(assets) = resident.and_then(|r| r.assets.as_ref()) {
        for substitute in &assets.substitutes {
            for face in substitute.faces() {
                if let Some(count) = face.image.and_then(|i| faces.get_mut(i)) {
                    *count += 1;
                }
            }
        }
    }
    let actor_faces = |index: usize| {
        actors
            .and_then(|a| a.faces.get(index).copied())
            .unwrap_or(0)
    };
    let keys = image_keys(world);
    let mut originals = vec![None; world.images.len()];
    for (slot, bound) in world.bindings.images().iter().enumerate() {
        if let Some(Some(index)) = world.image_index.get(slot)
            && let Some(original) = originals.get_mut(*index)
        {
            *original = Some(&bound.decoded.image);
        }
    }
    // **A marking's own image** (W13, [`super::markings`]): its copy's key
    // is the source's turned, made from the source's own recipe and pixels
    // and never given a slope pair.
    let mut own: HashMap<TextureKey, TextureKey> = HashMap::new();
    for &(alias, source) in &world.image_aliases {
        if let (Some(Some(copy)), Some(Some(of))) = (keys.get(alias), keys.get(source)) {
            own.insert(*copy, *of);
        }
        if let Some(&original) = originals.get(source) {
            originals[alias] = original;
        }
    }
    let mut by_key: HashMap<TextureKey, Job> = HashMap::new();
    let mut refused = BTreeSet::new();
    for (index, key) in keys.iter().enumerate() {
        let (Some(key), Some(&count)) = (key, faces.get(index)) else {
            continue;
        };
        let mut on_actors = actor_faces(index);
        let mut on_frames = frames.and_then(|f| f.get(index).copied()).unwrap_or(0);
        if count == 0 && on_actors == 0 && on_frames == 0 {
            continue;
        }
        let Some(recipe) = recipes
            .get(key)
            .or_else(|| own.get(key).and_then(|of| recipes.get(of)))
        else {
            continue;
        };
        let keyed = world.images[index].carries_alpha();
        // **An image whose alpha the stage keys, remade opaque**, would
        // draw where the original is clear: its actors keep the original.
        if (on_actors > 0 || on_frames > 0) && keyed && recipe.alpha == Alpha::Opaque {
            refused.insert(recipe.name().to_owned());
            on_actors = 0;
            on_frames = 0;
            if count == 0 {
                continue;
            }
        }
        let job = by_key.entry(*key).or_insert_with(|| {
            let needs = recipe.needs_original();
            Job {
                recipe: recipe.clone(),
                slope: None,
                blend: None,
                variety: false,
                key: *key,
                original: originals[index]
                    .filter(|_| needs)
                    .map(|image| (image.width, image.height, image.pixels.clone())),
                keyed,
                faces: 0,
                actors: Vec::new(),
                actor_faces: 0,
                world_on_stage: 0,
                frames: 0,
                tint: world
                    .image_tints
                    .iter()
                    .find(|(copy, _)| *copy == index)
                    .map(|(_, tint)| *tint),
            }
        });
        job.faces += count;
        if on_actors > 0 {
            job.actors.push(index);
            job.actor_faces += on_actors;
            job.world_on_stage += on_stage[index];
        }
        // A frame of an animated world face: the stage dresses its image
        // as it dresses an actor's.
        if on_frames > 0 {
            if !job.actors.contains(&index) {
                job.actors.push(index);
            }
            job.frames += on_frames;
        }
    }
    if !refused.is_empty() {
        println!(
            "textures: actors (T4a): {} keyed by the stage but remade opaque keep their originals on the actors: {}",
            refused.len(),
            refused.into_iter().collect::<Vec<_>>().join(" ")
        );
    }
    if crate::slope_materials::requested() {
        // Never replace a source material shared with the backdrop. The sky's
        // independent material and S1's missing-channel treatment stay intact.
        let sky_keys: std::collections::HashSet<_> = world
            .backdrop_faces
            .iter()
            .filter_map(|f| f.image.and_then(|i| keys.get(i).copied().flatten()))
            .collect();
        // A shared cliff key can belong to several planets (MED1GRO3 is
        // MCC1ROCK). Prefer this mission's explicit floor pair for that cliff.
        let floor_choice = floor
            .and_then(|f| f.image)
            .and_then(|i| keys.get(i).copied().flatten())
            .and_then(|k| recipes.get(&k))
            .and_then(crate::slope_materials::choice);
        for job in by_key
            .values_mut()
            .filter(|j| j.faces > 0 && !own.contains_key(&j.key))
        {
            if sky_keys.contains(&job.key) {
                if crate::slope_materials::choice(&job.recipe).is_some() {
                    println!(
                        "slope material: {} shares a backdrop key; its existing material is retained",
                        job.recipe.name()
                    );
                }
                continue;
            }
            let choice = floor_choice
                .filter(|c| {
                    recipes
                        .values()
                        .any(|r| r.names.iter().any(|n| n == c.steep) && r.texture_key() == job.key)
                })
                .or_else(|| crate::slope_materials::choice(&job.recipe));
            if let Some(choice) = choice {
                let find =
                    |name: &str| recipes.values().find(|r| r.names.iter().any(|n| n == name));
                match (find(choice.base), find(choice.steep)) {
                    (Some(base), Some(steep)) => {
                        println!(
                            "slope material: {} key {} -> shallow {} / steep {}; {}; repeat {} m, review band {:?} on the faces and sheets, {:?} on the relief ground",
                            job.recipe.name(),
                            job.key.hex(),
                            choice.base,
                            choice.steep,
                            choice.reference,
                            0.01 / crate::hardware::world_materials::slope_origin(
                                mercs_render::math::Vec3::new(0.0, 0.0, 0.0)
                            )[3],
                            crate::slope_materials::band_in_force(
                                &choice,
                                crate::slope_materials::Surface::Sheets
                            ),
                            crate::slope_materials::band_in_force(
                                &choice,
                                crate::slope_materials::Surface::Relief
                            )
                        );
                        job.recipe = base.clone();
                        job.slope = Some((steep.clone(), choice));
                        // **M8's variety**, where the flight draws it: the
                        // family's variant in the second slot, over N12's
                        // partner (the relief ground draws one or the other).
                        if super::terrain_variety::active() {
                            job.variety = true;
                            // In its map family's tone, or the lever's
                            // (P8, Q14).
                            job.blend = mercs_texgen::variants::ground_variant_in(
                                base,
                                super::terrain_variety::VARIANT,
                                super::terrain_variety::tone(),
                            );
                            println!(
                                "terrain variety: {} key {} -> shallow {} with {}",
                                job.recipe.name(),
                                job.key.hex(),
                                choice.base,
                                match &job.blend {
                                    Some(variant) => format!(
                                        "its family's variant ({}: {})",
                                        mercs_texgen::variants::ground_of(base)
                                            .map_or("no family", |g| g.name()),
                                        variant.material
                                    ),
                                    None =>
                                        "no variant (not a free, tiling material): its own maps stand in"
                                            .to_owned(),
                                }
                            );
                        } else if let Some((partner, note)) =
                            super::material_blend::partner(choice.base)
                                .filter(|_| super::material_blend::active())
                        {
                            match find(&partner) {
                                Some(recipe) if !recipe.tiles => println!(
                                    "material blend: {partner} is not seamless; {} keeps one shallow material",
                                    choice.base
                                ),
                                Some(recipe) => {
                                    println!(
                                        "material blend: {} key {} -> shallow {} blended with {partner}; {note}",
                                        job.recipe.name(),
                                        job.key.hex(),
                                        choice.base
                                    );
                                    job.blend = Some(recipe.clone());
                                }
                                None => println!(
                                    "material blend: {partner} has no recipe; {} keeps one shallow material",
                                    choice.base
                                ),
                            }
                        }
                    }
                    _ => println!(
                        "slope material: {} has an unresolved explicit pair; no blend",
                        job.recipe.name()
                    ),
                }
            }
        }
    }
    let mut jobs: Vec<Job> = by_key.into_values().collect();
    jobs.sort_by(|a, b| {
        (b.faces + b.actor_faces + b.frames)
            .cmp(&(a.faces + a.actor_faces + a.frames))
            .then_with(|| a.recipe.name().cmp(b.recipe.name()))
    });
    jobs
}

/// **Where a job's material came from**: its texture read from the texture
/// cache, made by the generator, or (P8) none of it made, every map found
/// as BC7 blocks by its recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Got {
    Cached,
    Made,
    Blocks,
}

impl From<Source> for Got {
    fn from(source: Source) -> Self {
        match source {
            Source::Cached => Got::Cached,
            Source::Made | Source::MadeUnstored => Got::Made,
        }
    }
}

/// **What a mission's textures cost to make** (P8), since [`counted`] last
/// read them: textures the generator made, and the bytes written into the
/// texture cache.
static GENERATED: AtomicU64 = AtomicU64::new(0);
static CACHE_WRITTEN: AtomicU64 = AtomicU64::new(0);

/// The textures generated and the texture cache's bytes written since the
/// last call, which starts the count again.
fn counted() -> (u64, u64) {
    (
        GENERATED.swap(0, Ordering::Relaxed),
        CACHE_WRITTEN.swap(0, Ordering::Relaxed),
    )
}

/// **An albedo map's texels multiplied by `tint`** in linear light (the
/// map's bytes are sRGB), its alpha kept: a tinted copy's
/// ([`crate::world_assets::TINT_FIELD`]).
#[must_use]
pub fn tinted(mut rgba: Vec<u8>, tint: [f32; 3]) -> Vec<u8> {
    let decode = |c: u8| {
        let c = f32::from(c) / 255.0;
        if c <= 0.040_45 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let encode = |l: f32| {
        let c = if l <= 0.003_130_8 {
            l * 12.92
        } else {
            1.055 * l.powf(1.0 / 2.4) - 0.055
        };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let byte = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
        byte
    };
    let tables: [[u8; 256]; 3] = std::array::from_fn(|channel| {
        std::array::from_fn(|c| {
            #[allow(clippy::cast_possible_truncation)]
            let c = c as u8;
            encode(decode(c) * tint[channel])
        })
    });
    for texel in rgba.chunks_exact_mut(4) {
        for (channel, value) in texel[..3].iter_mut().enumerate() {
            *value = tables[channel][usize::from(*value)];
        }
    }
    rgba
}

/// **What made a recipe's map at `size`** (P8): the recipe's digest, the
/// original's pixel key it names and the size, and which map.
fn made(recipe: &Recipe, size: u32, slot: Slot) -> Made {
    Made {
        recipe: compression::recipe_maps(&recipe.digest(), &recipe.texture_key().0, size),
        slot,
    }
}

/// The maps a world's material puts on the device, as `device_maps` takes
/// them: the albedo (keyed as its image is), the normal and the ORM.
fn material_slots(keyed: bool) -> [(Slot, bool, bool); 3] {
    [
        (Slot::Albedo, true, keyed),
        (Slot::Normal, false, false),
        (Slot::Orm, false, false),
    ]
}

/// The maps a second shallow material puts on the device: its albedo and
/// its surface (`material_blend::surface_of`).
const BLEND_SLOTS: [(Slot, bool, bool); 2] =
    [(Slot::Albedo, true, false), (Slot::Surface, false, false)];

/// **How many sizes above its own a flight looks for a map** (ADR 0191):
/// one and then two, so a flight at 512 reads the shipped 2048 maps'
/// third level where no 1024 map is held.
const LOWER_LEVELS: [u32; 2] = [1, 2];

/// **The size `down` sizes above `size`** the generator makes, whose maps
/// hold a map at `size` as a lower level (ADR 0191): twice it for one,
/// four times for two, where that is a size the generator takes.
fn larger(size: u32, down: u32) -> Option<u32> {
    size.checked_mul(1 << down)
        .filter(|big| *big <= mercs_texgen::generate::MOST_SIZE)
}

/// **`recipe`'s maps at `size` as BC7 blocks alone** (P8), each found by its
/// recipe in the shipped cache or the player's, at `size` or, where they
/// are held only at twice or four times it, from that map's lower level
/// (ADR 0191: the shipped cache is baked at one size, and the sizes below
/// it are read from it); or how many of them were not, and then none is
/// used.
fn held(recipe: &Recipe, size: u32, slots: &[(Slot, bool, bool)]) -> Result<Vec<Map>, usize> {
    let mut maps = Vec::with_capacity(slots.len());
    let mut missing = 0;
    for &(slot, colour, keyed) in slots {
        let made = made(recipe, size, slot);
        let found = compression::find_made(size, size, colour, keyed, made).or_else(|| {
            LOWER_LEVELS.into_iter().find_map(|down| {
                let big = self::made(recipe, larger(size, down)?, slot);
                compression::find_made_lower(size, size, colour, keyed, big, down)
            })
        });
        match found {
            Some(blocks) => maps.push(Map::held(size, made, blocks)),
            None => missing += 1,
        }
    }
    if missing == 0 { Ok(maps) } else { Err(missing) }
}

/// Whether `recipe`'s maps at `size` are all held as blocks, by their files'
/// headers alone (P8), at `size` or at twice or four times it ([`held`]):
/// the mission's first line's count.
fn holds(recipe: &Recipe, size: u32, slots: &[(Slot, bool, bool)]) -> bool {
    slots.iter().all(|&(slot, colour, keyed)| {
        compression::holds_made(size, size, colour, keyed, made(recipe, size, slot))
            || LOWER_LEVELS.into_iter().any(|down| {
                larger(size, down).is_some_and(|big| {
                    let big = made(recipe, big, slot);
                    compression::holds_made_lower(size, size, colour, keyed, big, down)
                })
            })
    })
}

/// The line a recipe whose blocks were not all found prints (P8): it is
/// made from the recipe as before.
fn not_held(recipe: &Recipe, missing: usize, of: usize) {
    println!(
        "textures: {}: {missing} of its {of} maps' {} blocks are in neither the shipped cache nor yours (looked for by its recipe); made from the recipe as before",
        recipe.name(),
        compression::shipped_blocks().name()
    );
}

/// **A job's texture from `cache`, or made on `threads`** (and kept in the
/// cache), as every flight before P8 had it; counted. `None`, and said, when
/// the generator refuses it.
fn generated(
    cache: Option<&Cache>,
    job: &Job,
    size: u32,
    threads: usize,
) -> Option<(mercs_texgen::Maps, Got)> {
    let original = job
        .original
        .as_ref()
        .map(|(width, height, rgba)| mercs_texgen::Original {
            width: *width,
            height: *height,
            rgba,
        });
    let made = match cache {
        Some(cache) => {
            cache
                .get(&job.recipe, size, original, threads)
                .map(|(maps, source, error)| {
                    if let Some(error) = error {
                        println!(
                            "textures: {} not kept in the cache: {error}",
                            job.recipe.name()
                        );
                    }
                    if source == Source::Made {
                        let path = cache.path(&job.recipe, size);
                        CACHE_WRITTEN.fetch_add(
                            std::fs::metadata(path).map_or(0, |m| m.len()),
                            Ordering::Relaxed,
                        );
                    }
                    (maps, source)
                })
        }
        None => mercs_texgen::generate_on(&job.recipe, size, original, threads)
            .map(|maps| (maps, Source::MadeUnstored))
            .map_err(cache::CacheError::Generate),
    };
    let (maps, source) = match made {
        Ok(made) => made,
        Err(error) => {
            println!(
                "textures: {} ({}) not made: {error}; its original is drawn",
                job.recipe.name(),
                job.recipe.family
            );
            return None;
        }
    };
    if source != Source::Cached {
        GENERATED.fetch_add(1, Ordering::Relaxed);
    }
    if job.recipe.windows.is_some() {
        let glass = maps.normal.chunks_exact(4).filter(|p| p[3] < 255).count();
        let selected = maps.normal.chunks_exact(4).filter(|n| n[3] == 0).count();
        println!(
            "window map: {} glass texels {glass}, selected night texels {selected}, size {}, recipe digest {:?}",
            job.recipe.name(),
            maps.size,
            job.recipe.digest()
        );
    }
    Some((maps, source.into()))
}

/// **A second shallow material's two maps** (its albedo and surface) from
/// `job`'s recipe (P8): with `blocks`, found as BC7 blocks by its recipe
/// where both are held; otherwise its texture made ([`make`], without the
/// blocks, since the surface is built from its normal and ORM's texels).
fn blend_pair(
    cache: Option<&Cache>,
    job: &Job,
    size: u32,
    threads: usize,
    n: usize,
    of: usize,
    blocks: bool,
) -> Option<(Map, Map, Got)> {
    if blocks {
        match held(&job.recipe, size, &BLEND_SLOTS) {
            Ok(maps) => {
                let mut maps = maps.into_iter();
                return Some((maps.next()?, maps.next()?, Got::Blocks));
            }
            Err(missing) => not_held(&job.recipe, missing, BLEND_SLOTS.len()),
        }
    }
    let (made, got) = make(cache, job, size, threads, n, of, false)?;
    let surface = super::material_blend::surface_of(made.normal.as_ref()?, made.orm.as_ref()?)?;
    Some((made.albedo?, surface, got))
}

/// One job's material: its maps from `cache` or made on `threads`, the
/// albedo with its levels, and the normal and ORM with theirs where the
/// world draws it (an actor's stage takes the albedo alone). Prints its
/// progress; `None` when it cannot be made.
///
/// **With `blocks`** (P8: the device takes BC7, so a map needs no texels), a
/// world's material whose maps' blocks are all found by its recipe makes
/// nothing: no texture is generated or read, and none is written. Where any
/// is missing, the texture is made as before, and the log says so; its maps
/// still carry their recipe, so their blocks are kept under it for the next
/// flight. An actor's albedo (the stage takes texels) is always made.
fn make(
    cache: Option<&Cache>,
    job: &Job,
    size: u32,
    threads: usize,
    n: usize,
    of: usize,
    blocks: bool,
) -> Option<(Material, Got)> {
    let started = Instant::now();
    let size = job.made_at(size);
    let world = job.faces > 0;
    let slots = material_slots(job.keyed);
    let found = (blocks && world && job.actors.is_empty() && job.tint.is_none())
        .then(|| held(&job.recipe, size, &slots));
    let (albedo, normal, orm, source) = match found {
        Some(Ok(maps)) => {
            let mut maps = maps.into_iter();
            (maps.next(), maps.next(), maps.next(), Got::Blocks)
        }
        found => {
            if let Some(Err(missing)) = found {
                not_held(&job.recipe, missing, slots.len());
            }
            let (maps, source) = generated(cache, job, size, threads)?;
            let square =
                |rgba, slot| Map::square(maps.size, rgba).made_by(made(&job.recipe, size, slot));
            // A tinted copy's albedo is not the recipe's: keyed by its
            // texels, so its blocks are never kept under the recipe.
            let albedo = match job.tint {
                Some(tint) => {
                    println!(
                        "textures: {} drawn by a tinted copy, its albedo x {tint:?} (linear; {})",
                        job.recipe.name(),
                        crate::world_assets::TINT_LEVER
                    );
                    Map::square(maps.size, tinted(maps.albedo, tint))
                }
                None => square(maps.albedo, Slot::Albedo),
            };
            (
                Some(albedo),
                world.then(|| square(maps.normal, Slot::Normal)),
                world.then(|| square(maps.orm, Slot::Orm)),
                source,
            )
        }
    };
    let fetched = started.elapsed().as_secs_f64();
    let windows = job.recipe.windows.is_some();
    let lights = !job.recipe.emission.is_empty() || windows;
    // **The first level alone** (P6, P5's finding 10): the upload makes the
    // levels, and only where the BC7 blocks are in neither cache; the
    // stage's albedo and the uncompressed path make them as before.
    let mut material = Material {
        albedo,
        normal,
        orm,
        orm_emission: if lights {
            emission_gain(std::env::var(EMISSION_LEVER).ok().as_deref())
        } else {
            0.0
        },
        emission_fogged: emission_fogged(std::env::var(EMISSION_FOG_LEVER).ok().as_deref()),
        window_response: window_response_mode(
            windows,
            std::env::var(WINDOW_TINTS_LEVER).ok().as_deref(),
        ),
        window_seed: job.recipe.seed,
        // T6: the relief ground's slope for its material, at the reference
        // strength's height past it.
        relief_scale: super::terrain_texturing::slope_scale(),
        grass: mercs_texgen::variants::ground_of(&job.recipe)
            == Some(mercs_texgen::variants::Ground::Grass),
        ..Material::default()
    };
    // **Ice's slight sheen** (P9, Q11): on an ice material alone, with the
    // flight's sky at the horizon; nothing on any other.
    if world {
        material.sheen = ice_sheen::strength_for(&job.recipe);
        if material.sheen > 0.0 {
            material.sheen_sky = ice_sheen::sky();
            println!(
                "ice sheen: {} at {} ({}), the sky at the horizon #{:06x}",
                job.recipe.name(),
                material.sheen,
                ice_sheen::LEVER,
                material.sheen_sky
            );
        }
    }
    if let Some((recipe, choice)) = &job.slope {
        let steep_job = Job {
            recipe: recipe.clone(),
            slope: None,
            blend: None,
            variety: false,
            key: recipe.texture_key(),
            original: None,
            keyed: false,
            faces: job.faces,
            actors: Vec::new(),
            actor_faces: 0,
            world_on_stage: 0,
            frames: 0,
            tint: None,
        };
        if let Some((steep, _)) = make(cache, &steep_job, size, threads, n, of, blocks) {
            material.slope = Some(Box::new(steep));
            // **Two bands** (T5): the faces' and sheets' and, where the
            // relief ground draws in this material, the ground's.
            let as_slopes = |d: [f64; 2]| d.map(|d| (1.0 - d.to_radians().cos()) as f32);
            material.slope_band = as_slopes(crate::slope_materials::band_in_force(
                choice,
                crate::slope_materials::Surface::Sheets,
            ));
            material.relief_band = as_slopes(crate::slope_materials::band_in_force(
                choice,
                crate::slope_materials::Surface::Relief,
            ));
            println!(
                "slope material ready: {} / {}; source {}",
                choice.base, choice.steep, choice.reference
            );
        } else {
            println!("slope material missing: {}; no blend", choice.steep);
        }
    }
    // **M8's variety** (the relief ground's material by height, shape and
    // patch): its terms, its field and the family's variant, on a paired
    // material; the debug view's alone with M8 off.
    if material.slope.is_some() {
        material.variety = super::terrain_variety::terms();
    }
    if job.variety && material.slope.is_some() {
        let variant = job.blend.as_ref().and_then(|recipe| {
            let variant_job = Job {
                recipe: recipe.clone(),
                slope: None,
                blend: None,
                variety: false,
                key: recipe.texture_key(),
                original: None,
                keyed: false,
                faces: job.faces,
                actors: Vec::new(),
                actor_faces: 0,
                world_on_stage: 0,
                frames: 0,
                tint: None,
            };
            blend_pair(cache, &variant_job, size, threads, n, of, blocks)
        });
        // A rippled ground keeps its wind: its cells are not turned.
        if mercs_texgen::variants::wind_aligned(&job.recipe) && material.variety[0] > 0.0 {
            material.variety[0] = super::terrain_variety::WIND_ALIGNED;
        }
        let from_variant = variant.is_some();
        // **Where the variant could not be made, the material's own maps**:
        // its surface from its texels, or found by its recipe where the
        // material came from its blocks (P8).
        let pair = variant
            .map(|(albedo, surface, _)| (albedo, surface))
            .or_else(
                || match (&material.albedo, &material.normal, &material.orm) {
                    (Some(albedo), Some(normal), Some(orm)) if albedo.blocks().is_none() => {
                        super::material_blend::surface_of(normal, orm).map(|s| (albedo.clone(), s))
                    }
                    _ if blocks => held(&job.recipe, size, &BLEND_SLOTS).ok().and_then(|maps| {
                        let mut maps = maps.into_iter();
                        Some((maps.next()?, maps.next()?))
                    }),
                    _ => None,
                },
            );
        match pair.and_then(|(albedo, surface)| super::terrain_variety::blend_with(albedo, surface))
        {
            Some(slot) => {
                println!(
                    "terrain variety ready: {} with {}, field {} bytes, terms {:?}",
                    job.recipe.name(),
                    if from_variant {
                        "its variant"
                    } else {
                        "its own maps (no variant)"
                    },
                    slot.mask.len(),
                    material.variety
                );
                material.blend = Some(Arc::new(slot));
            }
            None => {
                println!(
                    "terrain variety missing: {} keeps the paired layer as before",
                    job.recipe.name()
                );
                material.variety[..7].fill(0.0);
            }
        }
    } else if let Some(recipe) = job.blend.as_ref().filter(|_| material.slope.is_some()) {
        let partner_job = Job {
            recipe: recipe.clone(),
            slope: None,
            blend: None,
            variety: false,
            key: recipe.texture_key(),
            original: None,
            keyed: false,
            faces: job.faces,
            actors: Vec::new(),
            actor_faces: 0,
            world_on_stage: 0,
            frames: 0,
            tint: None,
        };
        let blend = make(cache, &partner_job, size, threads, n, of, false)
            .and_then(|(partner, _)| super::material_blend::blend_of(&partner));
        match blend {
            Some(blend) => {
                println!(
                    "material blend ready: {} with {}, mask {} bytes, terms {:?}",
                    job.recipe.name(),
                    recipe.name(),
                    blend.mask.len(),
                    blend.terms
                );
                material.blend = Some(Arc::new(blend));
            }
            None => println!(
                "material blend missing: {}; {} keeps one shallow material",
                recipe.name(),
                job.recipe.name()
            ),
        }
    }
    let mut notes = String::new();
    if job.actor_faces > 0 {
        notes.push_str(&format!(", {} on actors", job.actor_faces));
    }
    if job.frames > 0 {
        notes.push_str(&format!(
            ", a frame of {} animated world faces on the stage, at {size}",
            job.frames
        ));
    }
    if lights {
        notes.push_str(&format!(
            ", {} light{} at {}{}",
            job.recipe.emission.len(),
            if job.recipe.emission.len() == 1 {
                ""
            } else {
                "s"
            },
            material.orm_emission,
            if material.emission_fogged {
                ""
            } else {
                ", through the fog"
            }
        ));
    }
    println!(
        "textures: {} of {of}: {} ({}, {} faces{notes}) {} in {fetched:.2} s, levels in {:.2} s",
        n + 1,
        job.recipe.name(),
        job.recipe.family,
        job.faces,
        match source {
            Got::Cached => "read from the cache",
            Got::Made => "made",
            Got::Blocks => match compression::shipped_blocks() {
                compression::Blocks::Bc7 => "found as BC7 blocks by its recipe (nothing made)",
                compression::Blocks::Astc => "found as ASTC blocks by its recipe (nothing made)",
            },
        },
        started.elapsed().as_secs_f64() - fetched
    );
    Some((material, source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_counts_probe_each_kept_job_once_and_skip_block_hits() {
        let mut block_probes = Vec::new();
        let mut texture_probes = Vec::new();
        let counts = cache_counts(
            &[0, 1, 2, 3],
            |&i| {
                block_probes.push(i);
                i == 0 || i == 2
            },
            |&i| {
                texture_probes.push(i);
                i == 1
            },
        );
        assert_eq!(counts, (2, 1));
        assert_eq!(block_probes, [0, 1, 2, 3]);
        assert_eq!(texture_probes, [1, 3]);
    }

    fn window_tile_on(tile: [i32; 2], seed: u32) -> bool {
        window_rank(tile, seed) < 5
    }

    /// `window_rank` in `world.wgsl`: the tile's rank in its 4x4 block.
    fn window_rank(tile: [i32; 2], seed: u32) -> u32 {
        let block = tile.map(|v| v.div_euclid(4));
        let mut h = (block[0] as u32).wrapping_mul(0x9e3779b9)
            ^ (block[1] as u32).wrapping_mul(0x85ebca6b)
            ^ (seed & 0x00ff_ffff);
        h ^= h >> 16;
        h = h.wrapping_mul(0x7feb352d);
        h ^= h >> 15;
        h = h.wrapping_mul(0x846ca68b);
        h ^= h >> 16;
        let local = (tile[0] as u32 & 3) + 4 * (tile[1] as u32 & 3);
        (local.wrapping_mul((h >> 4) | 1) ^ h) & 15
    }

    /// **N11's night tints**: every block's five lit tiles are two warm, two
    /// white and one cyan, for any seed, so no facade is all one colour; the
    /// tint is a function of the tile alone (the same at any size, mip or
    /// cache state, which the shader never reads); and the lever's words.
    #[test]
    fn every_block_lights_two_warm_two_white_and_one_cyan() {
        for seed in [0, 17, 2132, 2313, 2558, 0x00ff_ffff] {
            for bx in -6..6 {
                for by in -6..6 {
                    let mut tints = [0usize; 3];
                    for y in 0..4 {
                        for x in 0..4 {
                            let rank = window_rank([4 * bx + x, 4 * by + y], seed);
                            if rank < 5 {
                                tints[match rank {
                                    0 | 1 => 0,
                                    2 | 3 => 1,
                                    _ => 2,
                                }] += 1;
                            }
                        }
                    }
                    assert_eq!(tints, [2, 2, 1], "seed={seed} block={bx},{by}");
                }
            }
        }
        // Neighbouring blocks do not repeat one layout: over a facade of
        // 8x8 blocks the cyan tile sits at more than one place in its block.
        let places: std::collections::BTreeSet<_> = (0..8)
            .flat_map(|bx| (0..8).map(move |by| (bx, by)))
            .filter_map(|(bx, by)| {
                (0..16).find(|&i| window_rank([4 * bx + i % 4, 4 * by + i / 4], 2313) == 4)
            })
            .collect();
        assert!(places.len() > 4, "{places:?}");
        assert_eq!(window_response_mode(false, None), 0.0);
        assert_eq!(window_response_mode(true, None), 2.0);
        assert_eq!(window_response_mode(true, Some("mixed")), 2.0);
        assert_eq!(window_response_mode(true, Some(" Warm ")), 1.0);
        assert_eq!(window_response_mode(false, Some("warm")), 0.0);
    }

    #[test]
    fn repeated_windows_select_five_of_sixteen_without_camera_phase() {
        for seed in [0, 17, 2138, 2313, 0x00ff_ffff] {
            for bx in -8..8 {
                for by in -8..8 {
                    let count = (0..4)
                        .flat_map(|y| (0..4).map(move |x| [4 * bx + x, 4 * by + y]))
                        .filter(|&tile| window_tile_on(tile, seed))
                        .count();
                    assert_eq!(count, 5, "seed={seed} block={bx},{by}");
                }
            }
        }
        let mut negative_control = false;
        for v in [-333.3_f32, -128.25, 21.5, 213.3, 650.75] {
            for clipped_min in [-512.0_f32, -75.0, 0.0, 150.0, 512.0] {
                let sampled = (v - clipped_min) / 128.0;
                let restored = sampled + clipped_min / 128.0;
                let expected = window_tile_on([3, (v / 128.0).floor() as i32], 2313);
                assert_eq!(window_tile_on([3, restored.floor() as i32], 2313), expected);
                negative_control |= window_tile_on([3, sampled.floor() as i32], 2313) != expected;
            }
        }
        assert!(
            negative_control,
            "the test must detect omitted REBASED phase restoration"
        );
    }

    #[test]
    fn windows_follow_source_energy_and_have_an_exact_off_control() {
        use mercs_render::scene_light::SceneLight;
        assert!(windows_enabled(None));
        assert!(!windows_enabled(Some(" off ")));
        assert!(!authored_night(None));
        assert!(!authored_night(Some(SceneLight::default())));
        let mut night = SceneLight {
            ambient: [10.0 / 255.0; 3],
            ..SceneLight::default()
        };
        night.lights[0].colour = [35.0 / 255.0, 35.0 / 255.0, 55.0 / 255.0];
        night.lights[1].colour = [0., 0., 30.0 / 255.0];
        assert!(authored_night(Some(night)));
        night.lights[0].colour = [1.; 3];
        assert!(!authored_night(Some(night)));
        let mut recipe = mercs_texgen::recipes::committed()
            .unwrap()
            .into_iter()
            .find(|r| r.name() == "WINDOW1")
            .unwrap();
        let current = recipe.digest();
        recipe.windows = None;
        assert_ne!(recipe.digest(), current);
    }

    #[test]
    fn the_lever_is_off_unless_it_says_remade() {
        assert!(!lever_word(None));
        assert!(!lever_word(Some("original")));
        assert!(!lever_word(Some("")));
        assert!(!lever_word(Some("classic")));
        assert!(lever_word(Some("remade")));
        assert!(lever_word(Some(" Remade ")));
        assert!(lever_word(Some("enhanced")));
        // The stage's albedo reads the same lever (T4a).
        assert_eq!(stage_albedo::TEXTURES_LEVER, LEVER);
    }

    /// Shared keys must not send the world's albedo to archive actors, and
    /// actor-only recipes must not consume the active mission's budget.
    #[test]
    #[ignore = "needs MERCS_PRJ; CPU-only archive acceptance"]
    fn original_actors_add_no_jobs_or_shared_image_bindings() {
        let mut env = crate::test_switches::Environment::hold();
        env.set("MERCS_MECHS", "archive");
        env.set("MERCS_WORLD_ASSETS", "original");
        env.set("MERCS_RELIEF", "off");
        env.set("MERCS_TEXTURES", "remade");
        env.set("MERCS_TEXTURES_ACTORS", "off");
        let path = std::env::var("MERCS_PRJ").expect("MERCS_PRJ");
        let bytes = std::fs::read(&path).expect("archive");
        let arguments = vec!["sig2scn1".to_owned()];
        let built = crate::build_mission(
            &bytes,
            &path,
            &arguments,
            Some("catapult".to_owned()),
            None,
            crate::audio::SoundHost::null(&bytes),
        )
        .expect("sig2scn1");
        let client = built.client;
        let actors = ActorImages::of(&client);
        assert!(!actors.is_empty());
        let recipes = cache::recipes_by_key().expect("recipes");
        let resident = ResidentWorld::of(&client.world, &client.reach, None);
        for resident in [None, Some(&resident)] {
            let ordinary = jobs(&client.world, resident, None, None, None, &recipes);
            assert!(
                ordinary
                    .iter()
                    .all(|j| j.actors.is_empty() && j.actor_faces == 0)
            );
            // One material a job, a second for its slope pair and a third for
            // its blend partner: since M8 the relief ground's variant rides in
            // the blend slot, so a paired floor job carries one by default.
            // No actor's albedo is in any of them.
            assert!(ordinary.iter().all(|j| j.faces > 0
                && j.cost(2048)
                    == material_bytes(2048)
                        * (1 + u64::from(j.slope.is_some()) + u64::from(j.blend.is_some()))));
            let diagnostic = jobs(&client.world, resident, None, Some(&actors), None, &recipes);
            assert!(
                diagnostic.iter().any(|j| !j.actors.is_empty()),
                "the actor control must differ"
            );
            if resident.is_some() {
                assert!(
                    diagnostic
                        .iter()
                        .any(|j| j.faces > 0 && !j.actors.is_empty()),
                    "a shared key control"
                );
                assert!(
                    diagnostic.len() > ordinary.len(),
                    "actor-only recipes are excluded"
                );
            } else {
                assert!(
                    ordinary.is_empty(),
                    "CPU world with original actors schedules no maps"
                );
            }
        }
    }
    /// **P8: a flight that finds its blocks by their recipe makes nothing.**
    /// A paired ground (SIG1GROU with SIG1CLIF's rock) at 64: with no blocks
    /// anywhere it is made as before, its maps carrying their recipe, and
    /// the log says why; once its maps are baked by those recipes into a
    /// shipped folder, the next make finds every map, the rock's too, reads
    /// and writes no texture cache, and puts the very blocks up. An actor's
    /// albedo, which the stage takes as texels, is still made; and without
    /// `blocks` (a device without BC7) the texture is read as before.
    #[test]
    fn a_flight_that_finds_its_blocks_by_recipe_makes_nothing() {
        let mut env = crate::test_switches::Environment::hold();
        let root = std::env::temp_dir().join(format!("mercs-p8-flight-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (shipped, player, texture_cache) = (
            root.join("shipped"),
            root.join("player"),
            root.join("texture-cache"),
        );
        env.set(compression::LEVER, "bc7");
        env.set(compression::SHIPPED_LEVER, &shipped);
        env.set(compression::CACHE_LEVER, &player);
        env.set(mercs_texgen::cache::ROOT_ENV, &texture_cache);
        env.remove(WINDOWS_LEVER);
        let recipes = mercs_texgen::recipes::committed().unwrap();
        let find = |name: &str| recipes.iter().find(|r| r.name() == name).unwrap().clone();
        let (ground, rock) = (find("SIG1GROU"), find("SIG1CLIF"));
        let choice = crate::slope_materials::choice(&ground).expect("SIG1GROU's pair");
        let job = |actors: Vec<usize>| Job {
            recipe: ground.clone(),
            slope: Some((rock.clone(), choice)),
            blend: None,
            variety: false,
            key: ground.texture_key(),
            original: None,
            keyed: false,
            faces: 10,
            actors,
            actor_faces: 0,
            world_on_stage: 0,
            frames: 0,
            tint: None,
        };
        let size = 64;
        let cache = Cache::user();
        let files = |dir: &std::path::Path| mercs_texgen::cache::Cache::at(dir).usage().0;
        // Nothing held: made as before, by recipe.
        let (first, got) = make(cache.as_ref(), &job(Vec::new()), size, 2, 0, 1, true).unwrap();
        assert_eq!(got, Got::Made);
        assert_eq!(
            files(&texture_cache),
            2,
            "the ground's and the rock's textures"
        );
        let maps = world_materials::device_maps(Some(&first), None, false);
        let mut baked = 0;
        for made in maps.all() {
            let map = &made.map;
            let Some(recipe) = map.made() else {
                assert_eq!(
                    (map.width, map.height),
                    (1, 1),
                    "only the flat emission has none"
                );
                continue;
            };
            assert!(map.blocks().is_none());
            let input = compression::MapIn {
                width: map.width,
                height: map.height,
                colour: made.colour,
                keyed: made.keyed,
                texels: compression::Texels::Level(&map.rgba),
                made: Some(recipe),
            };
            compression::bake(&shipped, &input, 2).unwrap().unwrap();
            baked += 1;
        }
        assert_eq!(baked, 6, "the ground's three maps and the rock's three");
        // Found by their recipe: nothing read or written in the texture cache.
        let _ = std::fs::remove_dir_all(&texture_cache);
        let (second, got) = make(cache.as_ref(), &job(Vec::new()), size, 2, 0, 1, true).unwrap();
        assert_eq!(got, Got::Blocks);
        assert!(!texture_cache.exists(), "a texture was made or kept");
        assert!(!player.exists(), "the player's cache was written");
        let held = world_materials::device_maps(Some(&second), None, false);
        for (a, b) in maps.all().zip(held.all()) {
            assert_eq!(a.map.made(), b.map.made());
            if let Some(blocks) = b.map.blocks() {
                assert!(b.map.rgba.is_empty());
                assert_eq!(blocks.levels(), 7, "64 down to one texel");
            }
        }
        assert_eq!(held.all().filter(|m| m.map.blocks().is_some()).count(), 6);
        // An actor's albedo is texels: made (from the texture cache's
        // rebuild) as before; so is a flight with no BC7 device.
        let (_, got) = make(cache.as_ref(), &job(vec![0]), size, 2, 0, 1, true).unwrap();
        assert_eq!(got, Got::Made);
        let (_, got) = make(cache.as_ref(), &job(Vec::new()), size, 2, 0, 1, false).unwrap();
        assert_eq!(got, Got::Cached);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The lights' levers: on and fogged unless they say otherwise.
    #[test]
    fn the_lights_are_on_and_fogged_unless_the_levers_say_otherwise() {
        assert_eq!(emission_gain(None), 1.0);
        assert_eq!(emission_gain(Some("on")), 1.0);
        assert_eq!(emission_gain(Some(" Off ")), 0.0);
        assert_eq!(emission_gain(Some("paint")), 0.0);
        assert!(emission_fogged(None));
        assert!(emission_fogged(Some("fogged")));
        assert!(!emission_fogged(Some("clear")));
    }

    #[test]
    fn a_texture_holds_a_third_more_than_its_maps() {
        // Three 2048 maps of 16 MiB, a third more for their levels, and the
        // emission's one texel.
        assert_eq!(material_bytes(2048), 3 * 22_369_620 + 4);
        assert_eq!(material_bytes(1024), 3 * 5_592_404 + 4);
    }

    /// The size the mission's `count` world textures take (`size`, or the
    /// lower tier when they do not fit at it), and how many of them, the
    /// most-drawn first, fit at that size: T4's rule, before the actors.
    fn fit(count: usize, size: u32, budget: u64) -> (u32, usize) {
        fit_costs(|s| vec![material_bytes(s); count], size, budget)
    }

    /// **The maps' side from its word** (ADR 0191): a power of two the
    /// generator takes, 2048 for anything else or nothing; and the size
    /// above a size, whose maps' lower levels it can be read from.
    #[test]
    fn the_maps_side_is_the_words_or_the_default() {
        assert_eq!(size_of(None), 2048);
        assert_eq!(size_of(Some("1024")), 1024);
        assert_eq!(size_of(Some(" 2048 ")), 2048);
        assert_eq!(size_of(Some("1000")), 2048);
        assert_eq!(size_of(Some("small")), 2048);
        assert_eq!(size_of(Some("8192")), 2048, "past the generator's most");
        assert_eq!(size_of(Some("512")), 512);
        assert_eq!(larger(1024, 1), Some(2048));
        assert_eq!(larger(2048, 1), Some(4096));
        assert_eq!(larger(4096, 1), None);
        assert_eq!(larger(512, 2), Some(2048));
        assert_eq!(larger(2048, 2), None);
    }

    /// **The budget**: a mission that fits stays at its size; one that does
    /// not takes the lower tier; one that does not fit even there keeps the
    /// least-drawn images' originals.
    #[test]
    fn a_mission_over_its_budget_takes_the_lower_tier_then_drops_the_least_drawn() {
        let budget = 3072 << 20;
        // sig2scn1's 19, bet1scn1's 26 and the largest, mcc4scn1's 42, fit
        // at 2048.
        assert_eq!(fit(19, 2048, budget), (2048, 19));
        assert_eq!(fit(42, 2048, budget), (2048, 42));
        // 48 fit to the byte; 49 would not, and the lower tier takes them.
        assert_eq!(fit(48, 2048, budget), (2048, 48));
        assert_eq!(fit(49, 2048, budget), (1024, 49));
        // At a budget of 256 MiB: 4 at 2048, else 1024's 16.
        assert_eq!(fit(3, 2048, 256 << 20), (2048, 3));
        assert_eq!(fit(40, 2048, 256 << 20), (1024, 16));
        // Already at the lower tier: the most-drawn that fit.
        assert_eq!(fit(40, 1024, 256 << 20), (1024, 16));
        assert_eq!(fit(0, 2048, 0), (2048, 0));
    }

    /// **The actors count against the same budget** (T4a): an actor's
    /// albedo alone is a third of a world texture's maps, and an image both
    /// draw shares the world's.
    #[test]
    fn the_actors_albedo_counts_a_third_of_a_world_texture() {
        assert_eq!(albedo_bytes(2048), 22_369_620);
        assert_eq!(albedo_bytes(1024), 5_592_404);
        let budget = 3072 << 20;
        let mission = |world: usize, actors: usize| {
            move |size: u32| {
                let mut costs = vec![material_bytes(size); world];
                costs.extend(std::iter::repeat_n(albedo_bytes(size), actors));
                costs
            }
        };
        // 19 world textures and 60 actors' fit at 2048: 1,216 + 1,280 MiB.
        assert_eq!(fit_costs(mission(19, 60), 2048, budget), (2048, 79));
        // 19 and 113 do not (3,627 MiB); at 1024 they take 906.
        assert_eq!(fit_costs(mission(19, 113), 2048, budget), (1024, 132));
        // Over the budget at the lower tier, the first that fit, in order.
        assert_eq!(fit_costs(mission(2, 10), 2048, 64 << 20), (1024, 8));
    }
}
