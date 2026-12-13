//! The `world-census` command: the census, then its pictures, into a new
//! folder. See [`crate::world_census`] for what it counts and
//! [`crate::world_census_render`] for how it draws.
//!
//! Written to `<output-directory>`, which must not exist yet (a file open in
//! a viewer will not be overwritten, and a half-failed run must not mix with
//! an old one):
//!
//! - `census.json`, everything, for an agent to read;
//! - `blocks.csv`, one row per block, worklist order first;
//! - `worklist.csv`, names and counts only, the committed list's source;
//! - `scenes.csv`, one row per mission scene, then per random area;
//! - `terrain-images.csv`, every image a terrain sheet binds, once;
//! - `blocks/<group>/<id>-<name>.png`, one contact render per block;
//! - `contact/<group>-<page>.png`, those renders as thumbnails, worklist order;
//! - `maps/<scene>.png`, one overview per scene.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Instant;

use mercs_assets::mission_runtime as assembly;
use sha2::{Digest, Sha256};

use crate::world_census::{
    self, BlockEntry, Census, GeometryCache, Role, SceneWorld, census_json, census_random_area,
    census_scene, render_path,
};
use crate::world_census_render::{self as render, SceneImages};

/// Options the command takes.
pub struct Options {
    pub renders: bool,
    /// One panel's side, in pixels.
    pub panel: u32,
    /// Only scenes whose name contains this, for a quick look.
    pub only: Option<String>,
}

/// Thumbnails per contact page, and across.
const PAGE: usize = 24;
const PAGE_COLUMNS: usize = 4;

pub fn run(archive: &Path, output: &Path, options: &Options) -> Result<(), String> {
    if output.exists() {
        return Err(format!(
            "{} exists; the census writes into a new folder",
            output.display()
        ));
    }
    let started = Instant::now();
    let bytes = std::fs::read(archive)
        .map_err(|error| format!("{} is unreadable: {error}", archive.display()))?;
    let resources = assembly::bwd_resources(&bytes);
    let (census, scenes, areas) = census_pass(&bytes, &resources, options.only.as_deref())?;
    println!(
        "world-census: {} scenes and {} random areas, {} blocks, census in {:.1} s",
        census.scenes.len(),
        census.random_areas.len(),
        census.blocks.len(),
        started.elapsed().as_secs_f64()
    );

    std::fs::create_dir_all(output)
        .map_err(|error| format!("{} cannot be created: {error}", output.display()))?;
    let json =
        serde_json::to_string_pretty(&census_json(&census)).map_err(|error| error.to_string())?;
    write(&output.join("census.json"), json.as_bytes())?;
    write(
        &output.join("blocks.csv"),
        world_census::blocks_csv(&census).as_bytes(),
    )?;
    write(
        &output.join("worklist.csv"),
        world_census::worklist_csv(&census).as_bytes(),
    )?;
    write(
        &output.join("scenes.csv"),
        world_census::scenes_csv(&census).as_bytes(),
    )?;
    write(
        &output.join("terrain-images.csv"),
        world_census::images_csv(&census, Role::TerrainSheet).as_bytes(),
    )?;
    report(&census);

    if options.renders {
        let mut labels: Vec<String> = scenes.clone();
        labels.extend(areas.iter().map(|area| world_census::random_label(area)));
        renders(&bytes, &resources, &labels, &census, output, options.panel)?;
    }
    println!(
        "world-census: wrote {} in {:.1} s",
        output.display(),
        started.elapsed().as_secs_f64()
    );
    Ok(())
}

/// The census itself, without its outputs: every mission scene whose name
/// contains `only` (all of them without it), then the random areas likewise.
/// Returns the census and the scenes and areas it visited.
pub fn census_pass(
    bytes: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
    only: Option<&str>,
) -> Result<(Census, Vec<String>, Vec<String>), String> {
    let scenes: Vec<String> = assembly::mission_scenes(resources)
        .into_iter()
        .filter(|scene| only.is_none_or(|only| scene.contains(only)))
        .collect();
    if scenes.is_empty() {
        return Err("no mission scene matched".to_owned());
    }
    let mut census = Census {
        archive_sha256: world_census::hex(&Sha256::digest(bytes)),
        authored: world_census::authored_counts(resources),
        ..Census::default()
    };
    let images = world_census::image_names(bytes);
    let mut geometry = GeometryCache::new(bytes);
    let mut reached = BTreeSet::new();
    for scene in &scenes {
        census_scene(
            bytes,
            resources,
            scene,
            &mut geometry,
            &images,
            &mut census,
            &mut reached,
        );
    }
    // The random contracts' areas, after every scene, so a block a scene
    // places is drawn from that scene.
    let areas = random_areas(resources, only);
    let mut random = BTreeSet::new();
    for area in &areas {
        census_random_area(
            bytes,
            resources,
            area,
            &mut geometry,
            &images,
            &mut census,
            &mut random,
        );
    }
    world_census::finish(&mut census, &reached, &random);
    let unplaced: Vec<i16> = census.unplaced_blocks.keys().copied().collect();
    for id in unplaced {
        census.unplaced_names.insert(id, geometry.name(id));
    }
    Ok((census, scenes, areas))
}

/// One scene's world, or a random area's (`random:<area>`), as the census
/// places it: its bindings and its instances.
pub fn scene_world(
    bytes: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
    label: &str,
    geometry: &mut GeometryCache,
    images: &BTreeMap<u16, String>,
) -> SceneWorld {
    // A scratch census: only the placed instances and bindings are wanted.
    let mut scratch = Census::default();
    let mut reached = BTreeSet::new();
    match label.strip_prefix("random:") {
        Some(area) => census_random_area(
            bytes,
            resources,
            area,
            geometry,
            images,
            &mut scratch,
            &mut reached,
        ),
        None => census_scene(
            bytes,
            resources,
            label,
            geometry,
            images,
            &mut scratch,
            &mut reached,
        ),
    }
}

/// The random contracts' areas the archive holds, filtered as the scenes are.
fn random_areas(resources: &BTreeMap<String, Vec<u8>>, only: Option<&str>) -> Vec<String> {
    mercs_campaign::random_contract::AREAS
        .iter()
        .filter(|area| resources.contains_key(**area))
        .filter(|area| only.is_none_or(|only| area.contains(only)))
        .map(|area| (*area).to_owned())
        .collect()
}

/// The figures a reader checks first, on the console.
fn report(census: &Census) {
    let authored = &census.authored;
    println!(
        "authored: {} OBJ placements in {} of {} BWD resources",
        authored.placements, authored.resources_with_placements, authored.resources
    );
    println!("  by authored kind: {:?}", authored.by_authored_kind);
    println!(
        "  naming geometry, by effective kind: {:?}",
        authored.drawing_by_kind
    );
    println!(
        "  reached by a mission scene, by effective kind: {:?}",
        census.reached_by_kind
    );
    println!(
        "  reached only by a random area, by effective kind: {:?}",
        census.random_by_kind
    );
    for (resource, (world, missing)) in &census.unreached {
        println!(
            "  unreached: {resource:<10} {} {missing:?}",
            if *world { "world  " } else { "no block" }
        );
    }
    println!(
        "  {} blocks are placed only by resources nothing includes: {:?}",
        census.unplaced_blocks.len(),
        census.unplaced_names.values().collect::<Vec<_>>()
    );
    for (role, (blocks, instances, authored)) in census.by_role() {
        println!(
            "  {:<14} {blocks:>5} blocks {instances:>7} instances {authored:>6} authored placements",
            role.as_str()
        );
    }
}

/// Every block's contact render, the contact pages and the scene overviews.
fn renders(
    bytes: &[u8],
    resources: &BTreeMap<String, Vec<u8>>,
    scenes: &[String],
    census: &Census,
    output: &Path,
    panel: u32,
) -> Result<(), String> {
    let ranks: BTreeMap<i16, usize> = census
        .worklist()
        .iter()
        .enumerate()
        .map(|(rank, block)| (block.geometry_id, rank + 1))
        .collect();
    let mut by_scene: BTreeMap<&str, Vec<&BlockEntry>> = BTreeMap::new();
    for block in census.blocks.values() {
        if let Some((scene, _)) = &block.representative {
            by_scene.entry(scene.as_str()).or_default().push(block);
        }
    }
    let images = world_census::image_names(bytes);
    let mut geometry = GeometryCache::new(bytes);
    // Thumbnails, by group, kept to build the contact pages after.
    let mut thumbnails: BTreeMap<i16, (u32, u32, Vec<[u8; 4]>)> = BTreeMap::new();
    let mut drawn = 0usize;
    for scene in scenes {
        let world: SceneWorld = scene_world(bytes, resources, scene, &mut geometry, &images);
        let scene_images = SceneImages::new(&world.bindings);
        if let Some((w, h, pixels)) = render::scene_sheet(&world, &scene_images, panel * 2) {
            let file = format!("{}.png", scene.replace(':', "-"));
            write_png(&output.join("maps").join(file), w, h, &pixels)?;
        }
        for block in by_scene.get(scene.as_str()).into_iter().flatten() {
            let Some(decoded) = geometry.get(block.geometry_id) else {
                continue;
            };
            let Some((w, h, pixels)) = render::block_sheet(
                block,
                ranks.get(&block.geometry_id).copied(),
                &decoded.mesh,
                &world.bindings,
                &scene_images,
                panel,
            ) else {
                continue;
            };
            write_png(&output.join(render_path(block)), w, h, &pixels)?;
            thumbnails.insert(block.geometry_id, shrink(w, h, &pixels, 2));
            drawn += 1;
        }
        println!("  {scene}: drawn ({drawn} blocks so far)");
    }
    // The contact pages, per group, in worklist order.
    let mut pages: BTreeMap<Role, Vec<i16>> = BTreeMap::new();
    for block in census.worklist() {
        pages
            .entry(block.role())
            .or_default()
            .push(block.geometry_id);
    }
    for (role, ids) in pages {
        let ids: Vec<i16> = ids
            .into_iter()
            .filter(|id| thumbnails.contains_key(id))
            .collect();
        for (page, chunk) in ids.chunks(PAGE).enumerate() {
            let tiles: Vec<&(u32, u32, Vec<[u8; 4]>)> =
                chunk.iter().filter_map(|id| thumbnails.get(id)).collect();
            let (w, h, pixels) = contact_page(&tiles);
            write_png(
                &output
                    .join("contact")
                    .join(format!("{}-{:02}.png", role.as_str(), page + 1)),
                w,
                h,
                &pixels,
            )?;
        }
    }
    println!("world-census: {drawn} block renders");
    Ok(())
}

/// Tiles laid out [`PAGE_COLUMNS`] across, each in a cell the size of the
/// largest, on a white ground.
fn contact_page(tiles: &[&(u32, u32, Vec<[u8; 4]>)]) -> (u32, u32, Vec<[u8; 4]>) {
    let cell_w = tiles.iter().map(|t| t.0).max().unwrap_or(1) + 4;
    let cell_h = tiles.iter().map(|t| t.1).max().unwrap_or(1) + 4;
    let columns = PAGE_COLUMNS.min(tiles.len().max(1)) as u32;
    let rows = tiles.len().div_ceil(PAGE_COLUMNS).max(1) as u32;
    let (width, height) = (cell_w * columns, cell_h * rows);
    let mut pixels = vec![[255, 255, 255, 255]; (width * height) as usize];
    for (index, (w, h, tile)) in tiles.iter().map(|t| (t.0, t.1, &t.2)).enumerate() {
        let (column, row) = (index as u32 % columns, index as u32 / columns);
        let (x0, y0) = (column * cell_w + 2, row * cell_h + 2);
        for y in 0..h {
            let from = (y * w) as usize;
            let to = ((y0 + y) * width + x0) as usize;
            pixels[to..to + w as usize].copy_from_slice(&tile[from..from + w as usize]);
        }
    }
    (width, height, pixels)
}

/// Box-filter an image down by `factor`.
fn shrink(width: u32, height: u32, pixels: &[[u8; 4]], factor: u32) -> (u32, u32, Vec<[u8; 4]>) {
    let (w, h) = (width / factor, height / factor);
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            for dy in 0..factor {
                for dx in 0..factor {
                    let p = pixels[((y * factor + dy) * width + x * factor + dx) as usize];
                    for c in 0..4 {
                        sum[c] += u32::from(p[c]);
                    }
                }
            }
            let n = factor * factor;
            out.push(sum.map(|s| ((s + n / 2) / n) as u8));
        }
    }
    (w, h, out)
}

fn write_png(path: &Path, width: u32, height: u32, pixels: &[[u8; 4]]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|error| format!("{} cannot be created: {error}", parent.display()))?;
    }
    let flat: Vec<u8> = pixels.iter().flatten().copied().collect();
    image::save_buffer(path, &flat, width, height, image::ExtendedColorType::Rgba8)
        .map_err(|error| format!("{} cannot be written: {error}", path.display()))
}

fn write(path: &Path, contents: &[u8]) -> Result<(), String> {
    std::fs::write(path, contents)
        .map_err(|error| format!("{} cannot be written: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contact_page_holds_its_tiles_in_rows() {
        let tile = (2u32, 2u32, vec![[9, 9, 9, 255]; 4]);
        let tiles: Vec<_> = std::iter::repeat_n(&tile, 5).collect();
        let (w, h, pixels) = contact_page(&tiles);
        assert_eq!((w, h), (6 * 4, 6 * 2));
        // The fifth tile opens the second row.
        assert_eq!(pixels[((6 + 2) * w + 2) as usize], [9, 9, 9, 255]);
        // The second row's second cell is empty.
        assert_eq!(pixels[((6 + 2) * w + 8) as usize], [255, 255, 255, 255]);
    }

    #[test]
    fn shrinking_averages_each_block() {
        let pixels = [
            [0, 0, 0, 255],
            [255, 255, 255, 255],
            [0, 0, 0, 255],
            [255, 255, 255, 255],
        ];
        let (w, h, out) = shrink(2, 2, &pixels, 2);
        assert_eq!((w, h), (1, 1));
        assert_eq!(out[0], [128, 128, 128, 255]);
    }
}
