//! `texture-census`: every image the archive holds, where the game draws
//! each one, and the contact sheets and batches the remade textures are
//! classified from.
//!
//! Task T1 of [the Enhanced world and VR plan](../../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md),
//! summarised in `docs/design/texture-census.md`. It reads one `MW2.PRJ` and
//! writes, into a directory that must not exist yet:
//!
//! - `census.json`: the totals, their reconciliation with the format
//!   documents, the key definition, the scenes and the batches;
//! - `images.csv`: every `CEL` record, one row each;
//! - `frame_sets.csv`: every frame set every resource authors;
//! - `scenes.csv`: every mission scene;
//! - `batches/batchN.csv` and `sheets/batchN_<use>_<page>.png`: the used
//!   images, partitioned for classification and drawn.
//!
//! Every output is derived from the original's images, so none of it goes
//! into the repository; the directory gets an ignore-everything file.
//!
//! **The key.** Each class B image's `pixel_hash` is
//! `mercs_texgen::pixel_key` over its decoded pixels — SHA-256 of the domain
//! `OpenMercs texture key v1\0`, the width and height as little-endian
//! `u16`s, and the RGBA bytes with the colour table applied and alpha the
//! whole `255 - transparency` byte, before any Enhanced change at load. The
//! full definition is the doc comment of `mercs_texgen::key`, and the loader
//! computes it from `FaceImage::decoded.image`.

pub mod families;
pub mod ground_classes;
mod model;
pub mod remake;
mod sheet;
mod walk;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::Path;

use mercs_assets::mission_runtime as assembly;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use model::{ImageRecord, Unused, Use, csv_row};

/// The figures `docs/formats/cel.md` and `docs/formats/bwd-image-registry.md`
/// give, which the census must reproduce.
const DOC_CELS: usize = 2_627;
const DOC_CLASS_A: usize = 1_469;
const DOC_CLASS_B: usize = 1_158;
const DOC_FRAME_SETS: usize = 11_605;
const DOC_FRAMES: usize = 15_515;
const DOC_NAME_FRAMES: usize = 143;
const DOC_REGISTRY_RESOURCES: usize = 73;
const DOC_MULTI_FRAME_IDS: usize = 1_706;

/// Run the census of `archive` into the new directory `output`.
///
/// # Errors
///
/// The archive is unreadable, `output` already holds something, or a file
/// cannot be written.
pub fn run(archive: &Path, output: &Path) -> Result<Value, super::DynError> {
    require_empty(output, "the census")?;
    let (census, archive_sha256) = walk_archive(archive, "texture-census")?;

    fs::create_dir_all(output.join("batches"))?;
    fs::create_dir_all(output.join("sheets"))?;
    fs::write(output.join(".gitignore"), "*\n")?;

    let duplicates = duplicate_groups(&census.images);
    write_images(output, &census.images, &duplicates)?;
    write_frame_sets(output, &census.frame_sets)?;
    write_scenes(output, &census.scenes)?;
    let batches = write_batches(output, &census, &duplicates)?;

    let summary = summary(&census, &duplicates, &archive_sha256, &batches);
    fs::write(
        output.join("census.json"),
        serde_json::to_string_pretty(&summary)?,
    )?;
    Ok(summary)
}

/// Read `archive` and walk it: every image, every frame set, every scene.
/// Returns the census and the archive's SHA-256 in upper-case hex.
fn walk_archive(archive: &Path, command: &str) -> Result<(walk::Census, String), super::DynError> {
    let bytes = fs::read(archive).map_err(|error| format!("{}: {error}", archive.display()))?;
    let archive_sha256: String = Sha256::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect();

    let (images, pixels) = walk::images(&bytes)?;
    let mut census = walk::Census {
        images,
        pixels,
        ..walk::Census::default()
    };
    let resources = assembly::bwd_resources(&bytes);
    walk::frame_sets(&resources, &mut census);
    let mut caches = walk::Caches::default();
    walk::scenes(&bytes, &resources, &mut census, &mut caches, &mut |scene| {
        eprintln!("{command}: {scene}");
    });
    Ok((census, archive_sha256))
}

/// Refuse an output directory that already holds something.
fn require_empty(output: &Path, what: &str) -> io::Result<()> {
    if output.exists() && fs::read_dir(output)?.next().is_some() {
        return Err(io::Error::other(format!(
            "{} is not empty; {what} writes into a fresh directory",
            output.display()
        )));
    }
    Ok(())
}

/// Class B images grouped by key, for every key two or more share.
fn duplicate_groups(images: &BTreeMap<u16, ImageRecord>) -> BTreeMap<String, Vec<u16>> {
    let mut by_key: BTreeMap<String, Vec<u16>> = BTreeMap::new();
    for record in images.values() {
        if let Some(key) = record.key {
            by_key.entry(key.hex()).or_default().push(record.id);
        }
    }
    by_key.retain(|_, ids| ids.len() > 1);
    by_key
}

fn duplicate_of(record: &ImageRecord, duplicates: &BTreeMap<String, Vec<u16>>) -> String {
    record
        .key
        .and_then(|key| duplicates.get(&key.hex()))
        .and_then(|ids| ids.first())
        .filter(|first| **first != record.id)
        .map(u16::to_string)
        .unwrap_or_default()
}

fn hex_ids<'a>(ids: impl IntoIterator<Item = &'a u16>) -> String {
    ids.into_iter()
        .map(|id| format!("{id:#05x}"))
        .collect::<Vec<_>>()
        .join("|")
}

fn yes(flag: bool) -> &'static str {
    if flag { "yes" } else { "no" }
}

fn write_images(
    output: &Path,
    images: &BTreeMap<u16, ImageRecord>,
    duplicates: &BTreeMap<String, Vec<u16>>,
) -> io::Result<()> {
    let mut text = csv_row(&[
        "id",
        "names",
        "class",
        "width",
        "height",
        "dimension_gate",
        "mode_word",
        "alpha_mode",
        "clear_fraction",
        "reserved_index_texels",
        "pixel_hash",
        "duplicate_of",
        "scan_error",
        "frame_sets",
        "bound_scenes",
        "used",
        "unused_reason",
        "primary_use",
        "uses",
        "faces",
        "tiling_faces",
        "tiles",
        "scenes",
        "maps",
        "animated",
        "sky",
        "sky_channel",
        "registry_ids",
    ]);
    for record in images.values() {
        let usage = &record.usage;
        text.push_str(&csv_row(&[
            record.id.to_string(),
            record.names.join("|"),
            record.class.to_string(),
            record.width.to_string(),
            record.height.to_string(),
            if record.passes_dimension_gate {
                "pass"
            } else {
                "fail"
            }
            .to_owned(),
            record
                .mode_word
                .map(|mode| mode.to_string())
                .unwrap_or_default(),
            record.alpha.label().to_owned(),
            format!("{:.4}", record.clear_fraction),
            record.reserved_index_texels.to_string(),
            record.key.map(|key| key.hex()).unwrap_or_default(),
            duplicate_of(record, duplicates),
            record.scan_error.clone().unwrap_or_default(),
            record.frame_sets.to_string(),
            record.bound_scenes.to_string(),
            yes(usage.is_used()).to_owned(),
            record
                .unused()
                .map(|reason| reason.label().to_owned())
                .unwrap_or_default(),
            usage
                .primary()
                .map(|use_| use_.label().to_owned())
                .unwrap_or_default(),
            usage.uses_text(),
            usage.faces.to_string(),
            usage.tiling_faces.to_string(),
            yes(usage.tiling_faces > 0).to_owned(),
            usage.scenes.len().to_string(),
            usage.maps.len().to_string(),
            yes(usage.animated).to_owned(),
            yes(usage.is_sky()).to_owned(),
            yes(usage.sky_channel).to_owned(),
            hex_ids(&usage.registry_ids),
        ]));
    }
    fs::write(output.join("images.csv"), text)
}

fn write_frame_sets(output: &Path, sets: &[walk::FrameSetRecord]) -> io::Result<()> {
    let mut text = csv_row(&[
        "resource",
        "index",
        "frames",
        "animated",
        "image_ids",
        "name_requests",
        "registry_ids",
        "period_ticks",
        "scenes",
        "faces",
    ]);
    for set in sets {
        text.push_str(&csv_row(&[
            set.resource.clone(),
            set.index.to_string(),
            set.image_ids.len().to_string(),
            yes(set.animated()).to_owned(),
            set.image_ids
                .iter()
                .map(i16::to_string)
                .collect::<Vec<_>>()
                .join("|"),
            set.names.join("|"),
            hex_ids(&set.registry_ids),
            set.period.to_string(),
            set.scenes.to_string(),
            set.faces.to_string(),
        ]));
    }
    fs::write(output.join("frame_sets.csv"), text)
}

fn write_scenes(output: &Path, scenes: &[walk::SceneRecord]) -> io::Result<()> {
    let mut text = csv_row(&[
        "scene",
        "map",
        "ground",
        "backdrop",
        "chassis",
        "teams",
        "bound_images",
        "used_images",
        "faces",
        "unbound_faces",
    ]);
    for scene in scenes {
        text.push_str(&csv_row(&[
            scene.name.clone(),
            scene.map.clone(),
            scene.ground.to_owned(),
            scene.backdrop_resources.join("|"),
            scene.chassis.join("|"),
            scene
                .teams
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join("|"),
            scene.bound_images.to_string(),
            scene.used_images.to_string(),
            scene.faces.to_string(),
            scene
                .unbound_faces
                .iter()
                .map(|(reason, count)| format!("{reason}:{count}"))
                .collect::<Vec<_>>()
                .join("|"),
        ]));
    }
    fs::write(output.join("scenes.csv"), text)
}

/// One classification batch, as it is reported.
struct Batch {
    label: String,
    manifest: String,
    sheets: Vec<String>,
    count: usize,
    uses: Vec<&'static str>,
}

/// Partition the used images into batches, write each one's manifest, and
/// draw its sheets, a page at a time within each primary use.
fn write_batches(
    output: &Path,
    census: &walk::Census,
    duplicates: &BTreeMap<String, Vec<u16>>,
) -> Result<Vec<Batch>, super::DynError> {
    let mut used: Vec<&ImageRecord> = census
        .images
        .values()
        .filter(|record| record.usage.is_used())
        .collect();
    used.sort_by(|a, b| {
        (a.usage.primary(), a.name(), a.id).cmp(&(b.usage.primary(), b.name(), b.id))
    });
    let runs = model::partition(used.len(), model::batch_count(used.len()));
    let mut batches = Vec::new();
    for (number, run) in runs.into_iter().enumerate() {
        let number = number + 1;
        let members = &used[run];
        let label = format!("batch{number}");
        // The sheets: per primary use, in pages.
        let mut sheets = Vec::new();
        let mut sheet_of: BTreeMap<u16, String> = BTreeMap::new();
        let mut uses = Vec::new();
        for use_ in Use::ALL {
            let group: Vec<&&ImageRecord> = members
                .iter()
                .filter(|record| record.usage.primary() == Some(use_))
                .collect();
            if group.is_empty() {
                continue;
            }
            uses.push(use_.label());
            let pages = group.len().div_ceil(sheet::PAGE_SIZE);
            for (page, chunk) in group.chunks(sheet::PAGE_SIZE).enumerate() {
                let file = format!("{label}_{}_{:02}.png", use_.label(), page + 1);
                let tiles: Vec<sheet::Tile> = chunk
                    .iter()
                    .filter_map(|record| {
                        let rgba = census.pixels.get(&record.id)?;
                        Some(sheet::Tile {
                            lines: tile_lines(record).to_vec(),
                            width: record.width,
                            height: record.height,
                            rgba,
                            alpha_drawn: record.mode_word.is_some_and(|mode| mode != 0),
                            colour_panel: false,
                            swatch: None,
                        })
                    })
                    .collect();
                let title = format!(
                    "T1 {label} - {} - page {} of {pages}",
                    use_.label(),
                    page + 1
                );
                let drawn = sheet::render(&title, &tiles);
                fs::write(
                    output.join("sheets").join(&file),
                    mercs_render::png::encode_rgba(drawn.width, drawn.height, &drawn.pixels),
                )?;
                for record in chunk {
                    sheet_of.insert(record.id, format!("sheets/{file}"));
                }
                sheets.push(format!("sheets/{file}"));
            }
        }
        // The manifest.
        let mut text = csv_row(&[
            "id",
            "pixel_hash",
            "name",
            "width",
            "height",
            "alpha_mode",
            "uses",
            "primary_use",
            "faces",
            "scenes",
            "maps",
            "tiles",
            "animated",
            "sky",
            "mode_word",
            "duplicate_of",
            "sheet",
        ]);
        for record in members {
            let usage = &record.usage;
            text.push_str(&csv_row(&[
                record.id.to_string(),
                record.key.map(|key| key.hex()).unwrap_or_default(),
                record.name().to_owned(),
                record.width.to_string(),
                record.height.to_string(),
                record.alpha.label().to_owned(),
                usage.uses_text(),
                usage
                    .primary()
                    .map(|use_| use_.label().to_owned())
                    .unwrap_or_default(),
                usage.faces.to_string(),
                usage.scenes.len().to_string(),
                usage.maps.len().to_string(),
                yes(usage.tiling_faces > 0).to_owned(),
                yes(usage.animated).to_owned(),
                yes(usage.is_sky()).to_owned(),
                record
                    .mode_word
                    .map(|mode| mode.to_string())
                    .unwrap_or_default(),
                duplicate_of(record, duplicates),
                sheet_of.get(&record.id).cloned().unwrap_or_default(),
            ]));
        }
        let manifest = format!("batches/{label}.csv");
        fs::write(output.join(&manifest), text)?;
        batches.push(Batch {
            label,
            manifest,
            sheets,
            count: members.len(),
            uses,
        });
    }
    Ok(batches)
}

/// A tile's three label lines: identifier and short key; name; size, alpha
/// letter and flags (`A` animated, `T` tiles, `S` sky).
fn tile_lines(record: &ImageRecord) -> [String; 3] {
    let key = record.key.map(|key| key.hex()[..8].to_owned());
    let mut facts = format!(
        "{}X{} {}",
        record.width,
        record.height,
        record.alpha.letter()
    );
    for (flag, letter) in [
        (record.usage.animated, " A"),
        (record.usage.tiling_faces > 0, " T"),
        (record.usage.is_sky(), " S"),
    ] {
        if flag {
            facts.push_str(letter);
        }
    }
    [
        format!("#{} {}", record.id, key.unwrap_or_default()),
        record.name().to_owned(),
        facts,
    ]
}

fn summary(
    census: &walk::Census,
    duplicates: &BTreeMap<String, Vec<u16>>,
    archive_sha256: &str,
    batches: &[Batch],
) -> Value {
    let images = &census.images;
    let count =
        |filter: &dyn Fn(&ImageRecord) -> bool| images.values().filter(|r| filter(r)).count();
    let class_a = count(&|r| r.class == 'A');
    let class_b = count(&|r| r.class == 'B');
    let used = count(&|r| r.usage.is_used());
    let mut unused = serde_json::Map::new();
    for reason in Unused::ALL {
        unused.insert(
            reason.label().to_owned(),
            json!(count(&|r| r.unused() == Some(reason))),
        );
    }
    let mut by_primary = serde_json::Map::new();
    let mut by_any = serde_json::Map::new();
    for use_ in Use::ALL {
        by_primary.insert(
            use_.label().to_owned(),
            json!(count(&|r| r.usage.primary() == Some(use_))),
        );
        by_any.insert(
            use_.label().to_owned(),
            json!(count(&|r| r.usage.by_use.contains_key(&use_))),
        );
    }
    let mut alpha: BTreeMap<&str, usize> = BTreeMap::new();
    for record in images.values().filter(|r| r.usage.is_used()) {
        *alpha.entry(record.alpha.label()).or_default() += 1;
    }
    let mut sizes: BTreeMap<String, usize> = BTreeMap::new();
    for record in images.values().filter(|r| r.usage.is_used()) {
        *sizes
            .entry(format!("{}x{}", record.width, record.height))
            .or_default() += 1;
    }
    let used_keys: BTreeSet<String> = images
        .values()
        .filter(|r| r.usage.is_used())
        .filter_map(|r| r.key.map(|key| key.hex()))
        .collect();
    // A key shared by records whose mode words differ: one recipe would
    // serve two images the game draws differently.
    let mode_conflicts: Vec<Value> = duplicates
        .iter()
        .filter(|(_, ids)| {
            ids.iter()
                .filter_map(|id| images.get(id).and_then(|r| r.mode_word))
                .collect::<BTreeSet<_>>()
                .len()
                > 1
        })
        .map(|(key, ids)| json!({ "pixel_hash": key, "ids": ids }))
        .collect();
    let sets = &census.frame_sets;
    let animated_sets = sets.iter().filter(|set| set.animated()).count();
    json!({
        "schema": "mercs-texture-census/v1",
        "archive_sha256": archive_sha256,
        "key": {
            "function": "mercs_texgen::pixel_key",
            "definition": "SHA-256 over: the 25 bytes 'OpenMercs texture key v1' + NUL; width u16 LE; height u16 LE; width*height*4 bytes RGBA, row-major from the top, colour table applied (R,G,B = table bytes 2,1,0), alpha the whole byte 255 - transparency (not the device nibble), before any Enhanced change at load (ADR 0042 corner clearing, sky flattening, resampling). Class B records only; class A records are never bound and carry no key.",
            "loader_input": "mercs_assets::face_images::FaceImage::decoded.image.pixels",
            "hex": "64 lowercase hexadecimal digits",
        },
        "totals": {
            "cel_records": images.len(),
            "class_a": class_a,
            "class_b": class_b,
            "unscanned": count(&|r| r.class == '?'),
            "class_b_dimension_gate_failures": count(&|r| r.class == 'B' && !r.passes_dimension_gate),
            "class_b_distinct_keys": images.values().filter_map(|r| r.key).collect::<BTreeSet<_>>().len(),
            "used_images": used,
            "used_distinct_keys": used_keys.len(),
            "unused_images": images.len() - used,
            "unused_by_reason": unused,
            "used_by_primary_use": by_primary,
            "used_with_any_use": by_any,
            "used_by_alpha_mode": alpha,
            "used_by_size": sizes,
            "used_animated": count(&|r| r.usage.animated),
            "used_tiling": count(&|r| r.usage.tiling_faces > 0),
            "used_sky": count(&|r| r.usage.is_sky()),
            "duplicate_key_groups": duplicates.len(),
            "duplicate_key_mode_conflicts": mode_conflicts,
            "registry_resources": census.registry_resources,
            "frame_sets": sets.len(),
            "frame_sets_animated": animated_sets,
            "frames": census.frames,
            "frames_by_name": census.name_frames,
            "multi_frame_ids": census.multi_frame_ids,
            "frame_sets_reached": sets.iter().filter(|set| set.faces > 0).count(),
            "scenes": census.scenes.len(),
            "scenes_with_ground": census.scenes.iter().filter(|s| s.ground == "drawn").count(),
            "maps": census.scenes.iter().filter(|s| !s.map.is_empty()).map(|s| s.map.clone()).collect::<BTreeSet<_>>().len(),
        },
        "reconciliation": {
            "cel_records": [images.len(), DOC_CELS],
            "class_a": [class_a, DOC_CLASS_A],
            "class_b": [class_b, DOC_CLASS_B],
            "frame_sets": [sets.len(), DOC_FRAME_SETS],
            "frames": [census.frames, DOC_FRAMES],
            "frames_by_name": [census.name_frames, DOC_NAME_FRAMES],
            "registry_resources": [census.registry_resources, DOC_REGISTRY_RESOURCES],
            "multi_frame_ids": [census.multi_frame_ids, DOC_MULTI_FRAME_IDS],
            "all_match": images.len() == DOC_CELS
                && class_a == DOC_CLASS_A
                && class_b == DOC_CLASS_B
                && sets.len() == DOC_FRAME_SETS
                && census.frames == DOC_FRAMES
                && census.name_frames == DOC_NAME_FRAMES
                && census.registry_resources == DOC_REGISTRY_RESOURCES
                && census.multi_frame_ids == DOC_MULTI_FRAME_IDS,
        },
        "batches": batches.iter().map(|batch| json!({
            "label": batch.label,
            "manifest_csv": batch.manifest,
            "sheets": batch.sheets,
            "count": batch.count,
            "uses": batch.uses,
        })).collect::<Vec<_>>(),
        "scenes": census.scenes.iter().map(|scene| json!({
            "scene": scene.name,
            "map": scene.map,
            "ground": scene.ground,
            "bound_images": scene.bound_images,
            "used_images": scene.used_images,
            "faces": scene.faces,
            "unbound_faces": scene.unbound_faces,
        })).collect::<Vec<_>>(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn archive() -> Option<Vec<u8>> {
        let path = std::env::var("MERCS_PRJ").ok()?;
        match fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) => panic!("MERCS_PRJ is set to {path:?} but it could not be read: {error}"),
        }
    }

    /// The census reproduces every count the format documents give, and the
    /// key it reports is the key the loader computes from what the binder
    /// decoded: the same function over `FaceImage::decoded.image`, for every
    /// image one mission binds.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_census_reconciles_and_its_key_is_the_loader_s() {
        let Some(bytes) = archive() else {
            return;
        };
        let (images, pixels) = walk::images(&bytes).expect("CEL group");
        let mut census = walk::Census {
            images,
            pixels,
            ..walk::Census::default()
        };
        let resources = assembly::bwd_resources(&bytes);
        walk::frame_sets(&resources, &mut census);
        let count = |class: char| census.images.values().filter(|r| r.class == class).count();
        assert_eq!(census.images.len(), DOC_CELS);
        assert_eq!(count('A'), DOC_CLASS_A);
        assert_eq!(count('B'), DOC_CLASS_B);
        assert_eq!(census.frame_sets.len(), DOC_FRAME_SETS);
        assert_eq!(census.frames, DOC_FRAMES);
        assert_eq!(census.name_frames, DOC_NAME_FRAMES);
        assert_eq!(census.registry_resources, DOC_REGISTRY_RESOURCES);
        assert_eq!(census.multi_frame_ids, DOC_MULTI_FRAME_IDS);

        let closure = assembly::closure_of(&resources, "sig2scn1");
        let world = mercs_app::world::assemble(&bytes, &closure);
        assert!(!world.bindings.is_empty(), "sig2scn1 binds images");
        for image in world.bindings.images() {
            let decoded = &image.decoded.image;
            let loader = mercs_texgen::pixel_key(decoded.width, decoded.height, &decoded.pixels)
                .expect("a bound image has a key");
            assert_eq!(
                census.images[&image.image_id].key,
                Some(loader),
                "image {}",
                image.image_id
            );
        }
    }
}
