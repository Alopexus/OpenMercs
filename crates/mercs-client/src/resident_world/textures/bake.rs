//! **The shipped BC7 cache, baked** (P6, the owner's Q27 of 2026-10-14:
//! the one-time encode on a player's machine is unacceptable; the
//! compressed maps ship). `mercs-client --probe bc7-bake <scene>` builds the
//! mission as a flight does, takes the remade textures a flight under the
//! same levers would make ready ([`super::plan`], the GPU world's jobs, the
//! budget's size), makes each material as a flight makes it
//! ([`super::make`], from the texture cache), lists its maps as the device
//! takes them (`world_materials::device_maps`) and bakes each into a
//! folder with the client's own key and encoder
//! (`hardware::compression::bake`). A flight reads that folder as its
//! shipped cache. No device is opened.
//!
//! **Every way the mission's world can go up**: the archive's world and,
//! where the remade world assets are found, the world they replace, whose
//! drawn images differ; their maps are baked once, by key.
//!
//! **Only the untraced maps are baked** (P7, the owner's Q20, option (b)):
//! a map whose recipe traced the player's original image (ADR 0047
//! decision 7) is keyed and listed, never encoded or written; the player's
//! client builds it from his own archive (`super::traced`), and
//! `traced::seal` lists every scene's in the folder's `traced.json`. The
//! shipped maps are packed (`compression::bake`).

use super::{make, plan};
use crate::hardware::compression::{self, Baker, MapIn, Texels};
use crate::hardware::world_materials::device_maps;
use crate::resident_world::ResidentWorld;
use mercs_app::world::MissionWorld;
use mercs_render::raster::Face;
use mercs_texgen::TextureKey;
use mercs_texgen::cache::{self, Cache};
use std::collections::HashSet;
use std::path::Path;

/// One map baked: the recipe it is from, its slot, its side, its key, its
/// file's bytes (packed where it is shipped, plain where the player's
/// build will keep it), whether it was encoded now, whether its recipe
/// traced the player's original image to make it (a keyed mask or a
/// structure, ADR 0047 decisions 5 and 9), and so whether it is shipped;
/// how the device takes it (colour, keyed) and the pixel key of the
/// original it traced, which the player's first-run build needs.
#[derive(Debug, Clone)]
pub struct Entry {
    pub recipe: String,
    pub slot: &'static str,
    pub size: u32,
    pub key: String,
    pub file_bytes: u64,
    pub plain_bytes: u64,
    pub encoded: bool,
    pub traced: bool,
    pub colour: bool,
    pub keyed: bool,
    pub original: Option<String>,
}

/// What a scene's bake came to: each world it can go up as (its label,
/// its textures' size, the jobs kept of those drawn); the maps, one entry a
/// key; the maps the client would not compress; and what failed.
#[derive(Debug, Default)]
pub struct Baked {
    pub variants: Vec<(String, u32, usize, usize)>,
    pub entries: Vec<Entry>,
    pub uncompressed: usize,
    pub failed: Vec<String>,
}

/// The slots' names, in `DeviceMaps::all`'s order.
fn slot_names(slope: bool, blend: bool) -> Vec<&'static str> {
    let mut names = vec!["albedo", "normal", "orm", "emission"];
    if slope {
        names.extend(["slope albedo", "slope normal", "slope orm"]);
    }
    if blend {
        names.extend(["blend albedo", "blend surface"]);
    }
    names
}

/// **Bake the mission's maps into `dir`** for each of `variants` (a label
/// and the resident world it goes up as), on `threads`, as `baker` encodes
/// (the client's BC7, or `astcenc`'s ASTC for a device without BC).
///
/// # Errors
/// The committed recipes do not parse.
pub fn bake(
    world: &MissionWorld,
    variants: &[(&str, &ResidentWorld)],
    floor: Option<&Face>,
    dir: &Path,
    threads: usize,
    baker: Baker<'_>,
) -> Result<Baked, String> {
    let mut recipes = cache::recipes_by_key().map_err(|e| e.to_string())?;
    // Enhanced's remade runway and decals (P10), as a flight's levers take
    // them.
    println!("{}", super::super::remade_images::extend(&mut recipes));
    let texture_cache = Cache::user();
    let mut baked = Baked::default();
    let mut jobs_seen: HashSet<(TextureKey, u32, Option<String>, Option<String>)> = HashSet::new();
    let mut keys_seen: HashSet<String> = HashSet::new();
    for (label, resident) in variants {
        let plan = plan(world, Some(resident), floor, None, None, &recipes);
        let drawn: Vec<_> = plan.jobs[..plan.kept]
            .iter()
            .filter(|j| j.faces > 0)
            .collect();
        baked.variants.push((
            (*label).to_owned(),
            plan.size,
            drawn.len(),
            plan.jobs.iter().filter(|j| j.faces > 0).count(),
        ));
        for (n, job) in drawn.iter().enumerate() {
            let seen = (
                job.key,
                plan.size,
                job.slope.as_ref().map(|(r, _)| r.name().to_owned()),
                job.blend.as_ref().map(|r| r.name().to_owned()),
            );
            if !jobs_seen.insert(seen) {
                continue;
            }
            let Some((material, _)) = make(
                texture_cache.as_ref(),
                job,
                plan.size,
                threads,
                n,
                drawn.len(),
                // The bake encodes from texels: it never takes blocks alone.
                false,
            ) else {
                baked
                    .failed
                    .push(format!("{}: its maps were not made", job.recipe.name()));
                continue;
            };
            let maps = device_maps(Some(&material), None, job.keyed);
            let names = slot_names(maps.slope.is_some(), maps.blend.is_some());
            for (made, slot) in maps.all().zip(names) {
                let map = &made.map;
                let texels = if map.levels > 1 {
                    Texels::Chain {
                        levels: map.levels,
                        bytes: &map.rgba,
                    }
                } else {
                    Texels::Level(&map.rgba)
                };
                let input = MapIn {
                    width: map.width,
                    height: map.height,
                    colour: made.colour,
                    keyed: made.keyed,
                    texels,
                    // Keyed by its recipe, as a flight looks it up (P8).
                    made: map.made(),
                };
                // The slope's and the blend's maps are their own recipes',
                // made with no original.
                let (recipe, traced) = if slot.starts_with("slope") {
                    (job.slope.as_ref().map(|(r, _)| r.name()), false)
                } else if slot.starts_with("blend") {
                    (job.blend.as_ref().map(|r| r.name()), false)
                } else {
                    (Some(job.recipe.name()), job.original.is_some())
                };
                let entry = |key: String, file_bytes, plain_bytes, encoded| Entry {
                    recipe: recipe.unwrap_or_default().to_owned(),
                    slot,
                    size: map.width,
                    key,
                    file_bytes,
                    plain_bytes,
                    encoded,
                    traced,
                    colour: made.colour,
                    keyed: made.keyed,
                    original: traced.then(|| job.key.hex()),
                };
                // **A traced map is keyed and listed, never baked.**
                if traced {
                    match compression::key_of_with(baker, &input, threads) {
                        None => baked.uncompressed += 1,
                        Some((key, plain)) => {
                            if keys_seen.insert(key.clone()) {
                                baked.entries.push(entry(key, plain, plain, false));
                            }
                        }
                    }
                    continue;
                }
                match compression::bake_with(baker, dir, &input, threads) {
                    None => baked.uncompressed += 1,
                    Some(Err(error)) => baked
                        .failed
                        .push(format!("{} {slot}: {error}", job.recipe.name())),
                    Some(Ok(done)) => {
                        // **It reads back by its key**, as a flight's would.
                        if done.encoded
                            && compression::bake_with(baker, dir, &input, threads)
                                .is_none_or(|again| again.map_or(true, |a| a.encoded))
                        {
                            baked.failed.push(format!(
                                "{} {slot}: key {} does not read back",
                                job.recipe.name(),
                                done.key
                            ));
                        }
                        if keys_seen.insert(done.key.clone()) {
                            baked.entries.push(entry(
                                done.key,
                                done.file_bytes,
                                done.plain_bytes,
                                done.encoded,
                            ));
                        }
                    }
                }
            }
        }
    }
    Ok(baked)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names follow `DeviceMaps::all`: four, the slope's three, the
    /// blend's two, each only where the material has it.
    #[test]
    fn the_slots_are_named_in_the_devices_order() {
        assert_eq!(slot_names(false, false).len(), 4);
        assert_eq!(slot_names(true, false)[4], "slope albedo");
        assert_eq!(slot_names(true, true).len(), 9);
        assert_eq!(slot_names(true, true)[8], "blend surface");
    }
}
