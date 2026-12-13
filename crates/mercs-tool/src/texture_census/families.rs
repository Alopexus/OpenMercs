//! `texture-families`: the families table checked against the archive, and
//! one review sheet per family.
//!
//! Task T2 of [the Enhanced world and VR plan](../../../../docs/PLAN_ENHANCED_WORLD_AND_VR.md),
//! summarised in `docs/design/texture-families.md`. It walks the archive as
//! `texture-census` does, takes every image some mission scene's registry
//! binds, drawn or not, and checks the committed table
//! (`crates/mercs-texgen/data/families.csv`) against it:
//!
//! - every bound key has exactly one row, and every row's key is bound;
//! - each row's identifiers, names, size, alpha and `reached` are the
//!   census's.
//!
//! It writes, into a directory that must not exist yet, `families.json` (the
//! counts per family and the reconciliation), `bound.csv` (the census's facts
//! per bound key, with the measured broad colour and the table's family) and
//! `sheets/<family>_<page>.png`, plus `sheets/unclassified_<page>.png` for any
//! bound key the table lacks. It writes everything first and then fails if
//! the table does not cover the archive exactly, so the sheets still show
//! what is missing.
//!
//! `MERCS_FAMILIES_TABLE`, when set, names a table file to check in place of
//! the committed one: a draft can be checked and drawn before it is
//! committed.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use mercs_render::texture::device_alpha;
use mercs_texgen::TextureKey;
use mercs_texgen::families::{self, Family, FamilyRow};
use serde_json::{Value, json};

use super::model::{ImageRecord, Unused, csv_row};
use super::{sheet, walk};

/// The bound images and used images the census counts (T1,
/// `docs/design/texture-census.md`), which the table must account for.
pub const CENSUS_BOUND_IMAGES: usize = 746;
pub const CENSUS_USED_IMAGES: usize = 707;
pub const CENSUS_USED_KEYS: usize = 676;

/// One key some scene binds, with every image carrying it.
#[derive(Debug, Clone)]
pub struct BoundKey<'a> {
    pub key: TextureKey,
    pub records: Vec<&'a ImageRecord>,
}

impl BoundKey<'_> {
    fn first(&self) -> &ImageRecord {
        self.records[0]
    }

    /// Whether anything a scene draws reaches any of its images.
    #[must_use]
    pub fn reached(&self) -> bool {
        self.records.iter().any(|record| record.usage.is_used())
    }

    #[must_use]
    pub fn ids(&self) -> Vec<u16> {
        self.records.iter().map(|record| record.id).collect()
    }

    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.records
            .iter()
            .map(|record| record.name().to_owned())
            .collect()
    }
}

/// Whether the binder binds `record`: drawn, or bound and not reached.
#[must_use]
pub fn is_bound(record: &ImageRecord) -> bool {
    record.usage.is_used() || record.unused() == Some(Unused::BoundNotReached)
}

/// Every bound image grouped by its key, in key order; images within a key
/// in identifier order.
#[must_use]
pub fn bound_keys(images: &BTreeMap<u16, ImageRecord>) -> Vec<BoundKey<'_>> {
    let mut by_key: BTreeMap<TextureKey, Vec<&ImageRecord>> = BTreeMap::new();
    for record in images.values().filter(|record| is_bound(record)) {
        if let Some(key) = record.key {
            by_key.entry(key).or_default().push(record);
        }
    }
    by_key
        .into_iter()
        .map(|(key, records)| BoundKey { key, records })
        .collect()
}

/// The broad colour of an image: the mean of its colour over the texels the
/// device draws, weighted by the drawn alpha. An image whose alpha is not
/// drawn counts every texel; one that is drawn wholly clear counts every
/// texel's stored colour, unweighted.
#[must_use]
pub fn broad_colour(rgba: &[u8], alpha_drawn: bool) -> [u8; 3] {
    let mut sums = [0u64; 3];
    let mut weight = 0u64;
    for texel in rgba.chunks_exact(4) {
        let w = if alpha_drawn {
            u64::from(device_alpha(texel[3]))
        } else {
            255
        };
        for (sum, channel) in sums.iter_mut().zip(texel) {
            *sum += u64::from(*channel) * w;
        }
        weight += w;
    }
    if weight == 0 {
        return broad_colour(rgba, false);
    }
    sums.map(|sum| ((sum + weight / 2) / weight) as u8)
}

/// What the table gets wrong against the archive.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Check {
    /// Bound keys the table has no row for.
    pub missing: Vec<TextureKey>,
    /// Rows whose key nothing binds.
    pub extra: Vec<TextureKey>,
    /// Rows whose census facts differ: the key and what differs.
    pub mismatched: Vec<(TextureKey, String)>,
}

impl Check {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.missing.is_empty() && self.extra.is_empty() && self.mismatched.is_empty()
    }
}

/// Check `rows` against the bound keys.
#[must_use]
pub fn check(bound: &[BoundKey], rows: &[FamilyRow]) -> Check {
    let by_key: BTreeMap<TextureKey, &FamilyRow> = rows.iter().map(|row| (row.key, row)).collect();
    let mut result = Check::default();
    for entry in bound {
        let Some(row) = by_key.get(&entry.key) else {
            result.missing.push(entry.key);
            continue;
        };
        let first = entry.first();
        let mut differs = Vec::new();
        if row.ids != entry.ids() {
            differs.push(format!("ids {:?} against {:?}", row.ids, entry.ids()));
        }
        if row.names != entry.names() {
            differs.push(format!("names {:?} against {:?}", row.names, entry.names()));
        }
        if (row.width, row.height) != (first.width, first.height) {
            differs.push(format!(
                "size {}x{} against {}x{}",
                row.width, row.height, first.width, first.height
            ));
        }
        if row.alpha != first.alpha.label() {
            differs.push(format!(
                "alpha {} against {}",
                row.alpha,
                first.alpha.label()
            ));
        }
        if row.reached != entry.reached() {
            differs.push(format!(
                "reached {} against {}",
                row.reached,
                entry.reached()
            ));
        }
        if !differs.is_empty() {
            result.mismatched.push((entry.key, differs.join("; ")));
        }
    }
    let bound: std::collections::BTreeSet<TextureKey> =
        bound.iter().map(|entry| entry.key).collect();
    result.extra = rows
        .iter()
        .map(|row| row.key)
        .filter(|key| !bound.contains(key))
        .collect();
    result
}

/// Run the check of the table against `archive` and draw the sheets into the
/// new directory `output`.
///
/// # Errors
///
/// The archive or the table is unreadable, `output` already holds
/// something, a file cannot be written, or, after everything is written, the
/// table does not cover the bound images exactly.
pub fn run(archive: &Path, output: &Path) -> Result<Value, crate::DynError> {
    super::require_empty(output, "texture-families")?;
    let (table_name, table_text) = match std::env::var_os("MERCS_FAMILIES_TABLE") {
        Some(path) => {
            let text = fs::read_to_string(&path)
                .map_err(|error| format!("{}: {error}", Path::new(&path).display()))?;
            (Path::new(&path).display().to_string(), text)
        }
        None => (
            "crates/mercs-texgen/data/families.csv".to_owned(),
            families::TABLE.to_owned(),
        ),
    };
    let rows = families::parse(&table_text)?;
    let (census, archive_sha256) = super::walk_archive(archive, "texture-families")?;
    let bound = bound_keys(&census.images);
    let result = check(&bound, &rows);

    fs::create_dir_all(output.join("sheets"))?;
    fs::write(output.join(".gitignore"), "*\n")?;
    write_bound(output, &census, &bound, &rows)?;
    let sheets = write_sheets(output, &census, &bound, &rows)?;
    let summary = summary(
        &census,
        &bound,
        &rows,
        &result,
        &archive_sha256,
        &table_name,
        &sheets,
    );
    fs::write(
        output.join("families.json"),
        serde_json::to_string_pretty(&summary)?,
    )?;
    if !result.is_clean() {
        return Err(format!(
            "the families table does not cover the archive: {} bound keys missing, {} rows not bound, {} rows differ (see {})",
            result.missing.len(),
            result.extra.len(),
            result.mismatched.len(),
            output.join("families.json").display()
        )
        .into());
    }
    Ok(summary)
}

fn alpha_drawn(record: &ImageRecord) -> bool {
    record.mode_word.is_some_and(|mode| mode != 0)
}

fn hex(colour: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", colour[0], colour[1], colour[2])
}

fn write_bound(
    output: &Path,
    census: &walk::Census,
    bound: &[BoundKey],
    rows: &[FamilyRow],
) -> std::io::Result<()> {
    let family_of: BTreeMap<TextureKey, Family> =
        rows.iter().map(|row| (row.key, row.family)).collect();
    let mut text = csv_row(&[
        "key",
        "ids",
        "names",
        "width",
        "height",
        "alpha",
        "mode_word",
        "reached",
        "used_ids",
        "primary_use",
        "uses",
        "faces",
        "scenes",
        "maps",
        "animated",
        "measured_colour",
        "family",
    ]);
    for entry in bound {
        let first = entry.first();
        let colour = census
            .pixels
            .get(&first.id)
            .map(|rgba| hex(broad_colour(rgba, alpha_drawn(first))))
            .unwrap_or_default();
        // The uses of every image under the key, merged.
        let mut uses: BTreeMap<&'static str, u64> = BTreeMap::new();
        let mut scenes = std::collections::BTreeSet::new();
        let mut maps = std::collections::BTreeSet::new();
        let mut faces = 0;
        for record in &entry.records {
            for (use_, count) in &record.usage.by_use {
                *uses.entry(use_.label()).or_default() += count;
            }
            scenes.extend(record.usage.scenes.iter());
            maps.extend(record.usage.maps.iter());
            faces += record.usage.faces;
        }
        let primary = entry
            .records
            .iter()
            .filter_map(|record| record.usage.primary())
            .min()
            .map(|use_| use_.label())
            .unwrap_or_default();
        text.push_str(&csv_row(&[
            entry.key.hex(),
            join_ids(&entry.ids()),
            entry.names().join("|"),
            first.width.to_string(),
            first.height.to_string(),
            first.alpha.label().to_owned(),
            first
                .mode_word
                .map(|mode| mode.to_string())
                .unwrap_or_default(),
            if entry.reached() { "yes" } else { "no" }.to_owned(),
            join_ids(
                &entry
                    .records
                    .iter()
                    .filter(|record| record.usage.is_used())
                    .map(|record| record.id)
                    .collect::<Vec<_>>(),
            ),
            primary.to_owned(),
            uses.iter()
                .map(|(use_, count)| format!("{use_}:{count}"))
                .collect::<Vec<_>>()
                .join(";"),
            faces.to_string(),
            scenes.len().to_string(),
            maps.len().to_string(),
            if entry.records.iter().any(|record| record.usage.animated) {
                "yes"
            } else {
                "no"
            }
            .to_owned(),
            colour,
            family_of
                .get(&entry.key)
                .map(|family| family.slug().to_owned())
                .unwrap_or_default(),
        ]));
    }
    fs::write(output.join("bound.csv"), text)
}

fn join_ids(ids: &[u16]) -> String {
    ids.iter().map(u16::to_string).collect::<Vec<_>>().join("|")
}

/// One review sheet's tile label for a classified key.
fn row_lines(entry: &BoundKey, row: &FamilyRow) -> Vec<String> {
    let first = entry.first();
    let more = entry.records.len() - 1;
    let mut id_line = format!("#{} {}", first.id, &entry.key.hex()[..8]);
    if more > 0 {
        id_line.push_str(&format!(" +{more} SAME"));
    }
    let mut name_line = first.name().to_owned();
    if !row.kind.is_empty() {
        name_line.push_str(&format!(" - {}", row.kind));
    }
    let mut facts = format!(
        "{}X{} {} {}",
        first.width,
        first.height,
        first.alpha.letter(),
        row.confidence.slug()
    );
    if row.layout_meaningful {
        facts.push_str(" LAYOUT");
    }
    if !entry.reached() {
        facts.push_str(" UNREACHED");
    }
    vec![id_line, name_line, facts, row.material.clone()]
}

/// One tile label for a bound key the table lacks.
fn unclassified_lines(entry: &BoundKey) -> Vec<String> {
    let first = entry.first();
    vec![
        format!("#{} {}", first.id, &entry.key.hex()[..8]),
        entry.names().join(" "),
        format!(
            "{}X{} {}{}",
            first.width,
            first.height,
            first.alpha.letter(),
            if entry.reached() { "" } else { " UNREACHED" }
        ),
        first.usage.uses_text(),
    ]
}

/// Draw the pages of one group of tiles; returns the files written.
fn draw_pages(
    output: &Path,
    stem: &str,
    title: &str,
    tiles: &[sheet::Tile],
) -> std::io::Result<Vec<String>> {
    let pages = tiles.len().div_ceil(sheet::PAGE_SIZE);
    let mut files = Vec::new();
    for (page, chunk) in tiles.chunks(sheet::PAGE_SIZE).enumerate() {
        let file = format!("sheets/{stem}_{:02}.png", page + 1);
        let drawn = sheet::render(&format!("T2 {title} - page {} of {pages}", page + 1), chunk);
        fs::write(
            output.join(&file),
            mercs_render::png::encode_rgba(drawn.width, drawn.height, &drawn.pixels),
        )?;
        files.push(file);
    }
    Ok(files)
}

fn tile<'a>(census: &'a walk::Census, entry: &BoundKey, lines: Vec<String>) -> sheet::Tile<'a> {
    let first = entry.first();
    let rgba = census.pixels.get(&first.id).map_or(&[][..], Vec::as_slice);
    sheet::Tile {
        lines,
        width: first.width,
        height: first.height,
        rgba,
        alpha_drawn: alpha_drawn(first),
        colour_panel: true,
        swatch: None,
    }
}

fn write_sheets(
    output: &Path,
    census: &walk::Census,
    bound: &[BoundKey],
    rows: &[FamilyRow],
) -> std::io::Result<BTreeMap<String, Vec<String>>> {
    let by_key: BTreeMap<TextureKey, &BoundKey> =
        bound.iter().map(|entry| (entry.key, entry)).collect();
    let mut sheets = BTreeMap::new();
    for family in Family::ALL {
        let mut members: Vec<(&FamilyRow, &BoundKey)> = rows
            .iter()
            .filter(|row| row.family == family)
            .filter_map(|row| Some((row, *by_key.get(&row.key)?)))
            .collect();
        members.sort_by(|(a, _), (b, _)| {
            (&a.kind, a.material.to_lowercase(), a.name()).cmp(&(
                &b.kind,
                b.material.to_lowercase(),
                b.name(),
            ))
        });
        let tiles: Vec<sheet::Tile> = members
            .iter()
            .map(|(row, entry)| {
                let mut tile = tile(census, entry, row_lines(entry, row));
                tile.swatch = Some(row.broad_colour);
                tile
            })
            .collect();
        let files = draw_pages(
            output,
            family.slug(),
            &format!("family {} ({} keys)", family.label(), tiles.len()),
            &tiles,
        )?;
        sheets.insert(family.slug().to_owned(), files);
    }
    let classified: std::collections::BTreeSet<TextureKey> =
        rows.iter().map(|row| row.key).collect();
    let missing: Vec<sheet::Tile> = bound
        .iter()
        .filter(|entry| !classified.contains(&entry.key))
        .map(|entry| tile(census, entry, unclassified_lines(entry)))
        .collect();
    if !missing.is_empty() {
        let files = draw_pages(
            output,
            "unclassified",
            &format!("unclassified ({} keys)", missing.len()),
            &missing,
        )?;
        sheets.insert("unclassified".to_owned(), files);
    }
    Ok(sheets)
}

fn summary(
    census: &walk::Census,
    bound: &[BoundKey],
    rows: &[FamilyRow],
    result: &Check,
    archive_sha256: &str,
    table_name: &str,
    sheets: &BTreeMap<String, Vec<String>>,
) -> Value {
    let by_key: BTreeMap<TextureKey, &BoundKey> =
        bound.iter().map(|entry| (entry.key, entry)).collect();
    let mut per_family = serde_json::Map::new();
    let (mut images_total, mut used_total, mut used_keys_total) = (0, 0, 0);
    for family in Family::ALL {
        let members: Vec<&BoundKey> = rows
            .iter()
            .filter(|row| row.family == family)
            .filter_map(|row| by_key.get(&row.key).copied())
            .collect();
        let images: usize = members.iter().map(|entry| entry.records.len()).sum();
        let used: usize = members
            .iter()
            .map(|entry| {
                entry
                    .records
                    .iter()
                    .filter(|record| record.usage.is_used())
                    .count()
            })
            .sum();
        let used_keys = members.iter().filter(|entry| entry.reached()).count();
        let family_rows = || rows.iter().filter(move |row| row.family == family);
        let mut kinds: BTreeMap<&str, usize> = BTreeMap::new();
        for row in family_rows().filter(|row| !row.kind.is_empty()) {
            *kinds.entry(row.kind.as_str()).or_default() += 1;
        }
        let mut confidence: BTreeMap<&str, usize> = BTreeMap::new();
        for row in family_rows() {
            *confidence.entry(row.confidence.slug()).or_default() += 1;
        }
        images_total += images;
        used_total += used;
        used_keys_total += used_keys;
        per_family.insert(
            family.slug().to_owned(),
            json!({
                "label": family.label(),
                "keys": members.len(),
                "images": images,
                "used_keys": used_keys,
                "used_images": used,
                "layout_meaningful_keys": family_rows().filter(|row| row.layout_meaningful).count(),
                "kinds": kinds,
                "confidence": confidence,
                "sheets": sheets.get(family.slug()).cloned().unwrap_or_default(),
            }),
        );
    }
    let bound_images: usize = bound.iter().map(|entry| entry.records.len()).sum();
    let used_images = census
        .images
        .values()
        .filter(|record| record.usage.is_used())
        .count();
    let used_keys = bound.iter().filter(|entry| entry.reached()).count();
    let short = |keys: &[TextureKey]| -> Vec<Value> {
        keys.iter()
            .map(|key| {
                let names = by_key
                    .get(key)
                    .map(|entry| entry.names().join("|"))
                    .unwrap_or_default();
                json!({ "key": key.hex(), "names": names })
            })
            .collect()
    };
    json!({
        "schema": "mercs-texture-families/v1",
        "archive_sha256": archive_sha256,
        "table": table_name,
        "families": per_family,
        "totals": {
            "bound_keys": bound.len(),
            "bound_images": bound_images,
            "used_keys": used_keys,
            "used_images": used_images,
            "rows": rows.len(),
        },
        "reconciliation": {
            "bound_images": [bound_images, images_total, CENSUS_BOUND_IMAGES],
            "used_images": [used_images, used_total, CENSUS_USED_IMAGES],
            "used_keys": [used_keys, used_keys_total, CENSUS_USED_KEYS],
            "rows_equal_bound_keys": rows.len() == bound.len(),
            "all_match": result.is_clean()
                && bound_images == images_total
                && bound_images == CENSUS_BOUND_IMAGES
                && used_images == used_total
                && used_images == CENSUS_USED_IMAGES
                && used_keys == used_keys_total
                && used_keys == CENSUS_USED_KEYS,
        },
        "missing": short(&result.missing),
        "extra": result.extra.iter().map(TextureKey::hex).collect::<Vec<_>>(),
        "mismatched": result.mismatched.iter().map(|(key, what)| json!({ "key": key.hex(), "differs": what })).collect::<Vec<_>>(),
        "unclassified_sheets": sheets.get("unclassified").cloned().unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::texture_census::model::{AlphaMode, Usage};

    fn record(id: u16, key: u8, used: bool, bound_scenes: usize) -> ImageRecord {
        let mut usage = Usage::default();
        if used {
            usage.add_face(super::super::model::Use::Structure, false, "s", "m");
        }
        ImageRecord {
            id,
            names: vec![format!("IMG{id}")],
            class: 'B',
            width: 64,
            height: 64,
            passes_dimension_gate: true,
            mode_word: Some(0),
            alpha: AlphaMode::Opaque,
            clear_fraction: 0.0,
            reserved_index_texels: 0,
            key: Some(TextureKey([key; 32])),
            scan_error: None,
            frame_sets: 1,
            bound_scenes,
            usage,
        }
    }

    fn row_for(entry: &BoundKey, family: &str, kind: &str) -> FamilyRow {
        let text = format!(
            "{}\n{},{},{},64,64,opaque,{family},{kind},plate,#808080,no,high,{},\n",
            families::COLUMNS.join(","),
            entry.key.hex(),
            join_ids(&entry.ids()),
            entry.names().join("|"),
            if entry.reached() { "yes" } else { "no" },
        );
        families::parse(&text).expect("row parses").remove(0)
    }

    /// Bound is drawn, or bound and not reached; an image no scene binds is
    /// not. Images sharing a key are one entry, reached if any is drawn.
    #[test]
    fn bound_keys_group_by_key_and_skip_the_unbound() {
        let images: BTreeMap<u16, ImageRecord> = [
            record(1, 1, true, 3),
            record(2, 1, false, 3),
            record(3, 2, false, 1),
            record(4, 3, false, 0),
        ]
        .into_iter()
        .map(|record| (record.id, record))
        .collect();
        let bound = bound_keys(&images);
        assert_eq!(bound.len(), 2);
        assert_eq!(bound[0].ids(), [1, 2]);
        assert!(bound[0].reached());
        assert_eq!(bound[1].ids(), [3]);
        assert!(!bound[1].reached());
    }

    /// The check reports a missing key, a row nothing binds, and a row whose
    /// facts are not the census's; an exact table is clean.
    #[test]
    fn the_check_finds_missing_extra_and_mismatched_rows() {
        let images: BTreeMap<u16, ImageRecord> = [record(1, 1, true, 1), record(2, 2, false, 1)]
            .into_iter()
            .map(|record| (record.id, record))
            .collect();
        let bound = bound_keys(&images);
        let exact = vec![
            row_for(&bound[0], "metal-panel", ""),
            row_for(&bound[1], "ground", "rock"),
        ];
        assert!(check(&bound, &exact).is_clean());

        let result = check(&bound, &exact[..1]);
        assert_eq!(result.missing, [bound[1].key]);

        let mut stray = exact.clone();
        stray[1].key = TextureKey([9; 32]);
        let result = check(&bound, &stray);
        assert_eq!(result.missing, [bound[1].key]);
        assert_eq!(result.extra, [TextureKey([9; 32])]);

        let mut wrong = exact.clone();
        wrong[0].reached = false;
        wrong[1].width = 32;
        let result = check(&bound, &wrong);
        assert_eq!(result.mismatched.len(), 2);
        assert!(result.mismatched[0].1.contains("reached"));
        assert!(result.mismatched[1].1.contains("size"));
    }

    /// The broad colour weights by the drawn alpha, ignores alpha the device
    /// does not draw, and falls back to the stored colour of a wholly clear
    /// image.
    #[test]
    fn the_broad_colour_is_the_drawn_mean() {
        let rgba = [255, 0, 0, 255, 0, 0, 255, 0];
        assert_eq!(broad_colour(&rgba, true), [255, 0, 0]);
        assert_eq!(broad_colour(&rgba, false), [128, 0, 128]);
        let clear = [10, 20, 30, 0, 30, 40, 50, 15];
        assert_eq!(broad_colour(&clear, true), [20, 30, 40]);
    }

    /// The committed table covers every image the archive binds, exactly:
    /// one row per bound key, the census's facts on each, and the counts
    /// T1's census gives.
    #[test]
    #[ignore = "needs an original MW2.PRJ; set MERCS_PRJ"]
    fn the_committed_table_covers_every_bound_image() {
        let Ok(path) = std::env::var("MERCS_PRJ") else {
            return;
        };
        let rows = families::table().expect("the committed table parses");
        let (census, _) = super::super::walk_archive(Path::new(&path), "test")
            .unwrap_or_else(|error| panic!("MERCS_PRJ {path:?}: {error}"));
        let bound = bound_keys(&census.images);
        let images: usize = bound.iter().map(|entry| entry.records.len()).sum();
        assert_eq!(images, CENSUS_BOUND_IMAGES);
        assert_eq!(
            bound.iter().filter(|entry| entry.reached()).count(),
            CENSUS_USED_KEYS
        );
        let result = check(&bound, &rows);
        assert!(result.is_clean(), "{result:?}");
        assert_eq!(rows.len(), bound.len());
    }
}
