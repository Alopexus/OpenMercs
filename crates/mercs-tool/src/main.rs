use mercs_formats::{
    ai_rules, anim, bwd, database, font, mek, mtbl, pe, prj, prj_directory, save, snds, sprite,
    star,
};
use serde::Serialize;
mod briefings;
mod relief_preview;
mod relief_reach;
mod river_preview;
mod roof_plan;
mod scatter_preview;
mod snds_export;
mod sphere_census;
mod texture_cache;
mod texture_census;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::env;
use std::error::Error;
use std::ffi::OsStr;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

type DynError = Box<dyn Error>;

#[derive(Debug, Serialize)]
struct Inventory {
    schema: &'static str,
    source_root: String,
    file_count: usize,
    total_bytes: u64,
    extension_counts: BTreeMap<String, usize>,
    variants: Vec<Variant>,
    files: Vec<FileRecord>,
}

#[derive(Debug, Serialize)]
struct Variant {
    name: &'static str,
    relative_root: &'static str,
    present: bool,
    core_files_present: Vec<&'static str>,
}

#[derive(Debug, Serialize)]
struct FileRecord {
    relative_path: String,
    size: u64,
    sha256: String,
}

#[derive(Debug, Serialize)]
struct PrjReport {
    schema: &'static str,
    path: String,
    sha256: String,
    parsed: prj::PrjScan,
    chunk_counts: BTreeMap<String, usize>,
    chunk_bytes: BTreeMap<String, u64>,
}

#[derive(Debug, Serialize)]
struct PrjDirectoryReport {
    schema: &'static str,
    path: String,
    sha256: String,
    directory: prj_directory::PrjDirectory,
}

#[derive(Debug, Serialize)]
struct PrjGroupReport {
    schema: &'static str,
    path: String,
    sha256: String,
    group: prj_directory::PrjGroupIndex,
}

#[derive(Debug, Serialize)]
struct AitArchiveReport {
    schema: &'static str,
    path: String,
    sha256: String,
    records: Vec<AitRecordReport>,
}

#[derive(Debug, Serialize)]
struct AitRecordReport {
    symbol: String,
    resource_id: u16,
    content_size: u32,
    table: ai_rules::AiRuleTable,
}

#[derive(Debug, Serialize)]
struct BwdMissionTableReport {
    schema: &'static str,
    path: String,
    container_sha256: String,
    symbol: Option<String>,
    bwd_sha256: String,
    bwd: bwd::BwdFile,
    mission_tables: Vec<mtbl::MissionTable>,
}

#[derive(Debug, Serialize)]
struct MissionTableCorpusReport {
    schema: &'static str,
    path: String,
    sha256: String,
    resources_scanned: usize,
    non_bwd_resources: usize,
    resources_with_mtbl: usize,
    table_count: usize,
    record_count: usize,
    kind_counts: BTreeMap<String, usize>,
    result_kind_counts_by_kind: BTreeMap<String, BTreeMap<String, usize>>,
    assignment_mode_counts_by_kind: BTreeMap<String, BTreeMap<String, usize>>,
    target_registration_count: usize,
    target_family_counts: BTreeMap<String, usize>,
    authored_target_mask_counts: BTreeMap<String, usize>,
    normalized_target_mask_counts: BTreeMap<String, usize>,
    objectives_with_bindable_key: usize,
    objectives_matching_target_resource: usize,
    objectives_with_compatible_target_registration: usize,
    missing_target_resource_kind_counts: BTreeMap<String, usize>,
    incompatible_target_registration_kind_counts: BTreeMap<String, usize>,
    star_table_count: usize,
    star_record_count: usize,
    star_allegiance_counts: BTreeMap<String, usize>,
    star_team_identity_counts: BTreeMap<String, usize>,
    star_formation_counts: BTreeMap<String, usize>,
    scenarios: Vec<MissionTableScenarioSummary>,
}

#[derive(Debug, Serialize)]
struct BwdObjectCorpusReport {
    schema: &'static str,
    path: String,
    sha256: String,
    resources_scanned: usize,
    non_bwd_resources: usize,
    object_count: usize,
    objects_authoring_damageable_bit: usize,
    collision_category_counts: BTreeMap<String, usize>,
    category_b0_count: usize,
}

#[derive(Debug, Serialize)]
struct BwdContactFlagCorpusReport {
    schema: &'static str,
    path: String,
    sha256: String,
    resources_scanned: usize,
    non_bwd_resources: usize,
    families: Vec<ContactFlagFamilySummary>,
}

#[derive(Debug, Serialize)]
struct ContactFlagFamilySummary {
    family: &'static str,
    chunk_tag: &'static str,
    field: &'static str,
    runtime_destination: &'static str,
    /// Whether this word reaches a sensor-contact record. Only the `GT\0\0` and
    /// `GPS\0` words do; `OBJ\0` is reported beside them because the three were
    /// once confused for one another.
    reaches_contact_record: bool,
    resource_count: usize,
    record_count: usize,
    value_counts: BTreeMap<String, usize>,
    /// One entry per bit, including the bits authored nowhere.
    bit_counts: BTreeMap<String, usize>,
    records_without_authored_bits: usize,
    records_with_bits_above_15: usize,
}

/// Metadata census of the `SNDS` group.
///
/// Every field is a count, a length, or a format descriptor. No decoded or
/// stored sample byte is retained, reported, or written anywhere by this
/// command.
#[derive(Debug, Serialize)]
struct SndsCorpusReport {
    schema: &'static str,
    path: String,
    sha256: String,
    resource_count: usize,
    symbol_count: usize,
    lowest_resource_id: u16,
    highest_resource_id: u16,
    resource_ids_contiguous: bool,
    total_content_bytes: u64,
    class_counts: BTreeMap<&'static str, usize>,
    class_bytes: BTreeMap<&'static str, u64>,
    sflx: SflxCorpusSummary,
    riff: RiffCorpusSummary,
    /// Playing time of every resource in the group, both classes together.
    duration_buckets: Vec<SndsDurationBucket>,
    /// Resources matching neither container signature, or failing to frame.
    unclassified: Vec<UnclassifiedSndsResource>,
}

#[derive(Debug, Default, Serialize)]
struct SflxCorpusSummary {
    resource_count: usize,
    total_content_bytes: u64,
    /// Resources whose dead `+0x04` field equals the content length minus four.
    declared_size_matches_content: usize,
    block_unit_counts: BTreeMap<u16, usize>,
    /// Blocks the headers declare, summed over the group.
    declared_block_total: u64,
    /// Blocks actually present in the payloads, trailing blocks included.
    framed_block_total: u64,
    kind_counts: BTreeMap<&'static str, u64>,
    rate_mode_counts: BTreeMap<&'static str, u64>,
    blocks_with_reserved_bits: u64,
    resources_with_exact_block_count: usize,
    resources_with_one_trailing_block: usize,
    resources_with_longer_tail: usize,
    trailing_block_kind_counts: BTreeMap<&'static str, usize>,
    /// Resources whose payload frames to the byte with no partial block left.
    resources_with_zero_residual: usize,
    residual_bytes_total: u64,
    /// Output bytes the declared block counts produce.
    declared_output_bytes: u64,
}

#[derive(Debug, Serialize)]
struct SndsDurationBucket {
    label: &'static str,
    /// Exclusive upper bound in seconds at the default 11,025 Hz playback rate.
    upper_bound_seconds: Option<f64>,
    resource_count: usize,
}

#[derive(Debug, Default, Serialize)]
struct RiffCorpusSummary {
    resource_count: usize,
    total_content_bytes: u64,
    /// Resources whose `RIFF` size field plus eight equals the content length.
    declared_size_matches_content: usize,
    resources_with_single_data_chunk: usize,
    data_bytes_total: u64,
    largest_data_bytes: u64,
    format_census: Vec<RiffFormatCount>,
}

#[derive(Debug, Serialize)]
struct RiffFormatCount {
    format_tag: u16,
    channels: u16,
    sample_rate: u32,
    bits_per_sample: u16,
    resource_count: usize,
}

#[derive(Debug, Serialize)]
struct UnclassifiedSndsResource {
    resource_id: u16,
    content_size: u32,
    issue: String,
}

#[derive(Debug, Serialize)]
struct SaveCareerReport {
    schema: &'static str,
    path: String,
    sha256: String,
    file_size: usize,
    primary_stride: save::PrimaryStride,
    owned_counts: save::ListCounts,
    offered_counts: save::ListCounts,
    salvage_flag: i32,
    salvage_present: bool,
    salvage_offset: usize,
    salvage_declared_length: Option<u32>,
    salvage_bytes: usize,
    identifier_counter: i32,
    primary_pair_count: usize,
    identifier_counter_matches_pair_count: bool,
    career_record_offset: usize,
    career_record_length: usize,
    sections: Vec<SaveSectionSummary>,
    /// The arrays a count field sizes at zero. Reported explicitly so that a
    /// family never observed populated stays visible.
    empty_sections: Vec<save::Section>,
    trailer_offset: usize,
    derived_total: usize,
    matches_file_size: bool,
    residue: i64,
    trailer: u32,
    trailer_hex: String,
}

#[derive(Debug, Serialize)]
struct SaveSectionSummary {
    section: save::Section,
    count: i32,
    stride: usize,
    offset: usize,
    length: usize,
    populated: bool,
}

#[derive(Debug, Serialize)]
struct MissionTableScenarioSummary {
    symbol: String,
    table_count: usize,
    record_count: usize,
}

#[derive(Debug, Serialize)]
struct MekArchiveReport {
    schema: &'static str,
    path: String,
    sha256: String,
    capacity: u16,
    symbol_count: u16,
    parsed_count: usize,
    rejected_count: usize,
    records: Vec<MekRecordReport>,
}

#[derive(Debug, Serialize)]
struct MekRecordReport {
    symbol: String,
    resource_id: u16,
    content_size: u32,
    envelope_tag: String,
    config: Option<MekConfigSummary>,
    issue: Option<String>,
}

#[derive(Debug, Serialize)]
struct MekConfigSummary {
    display_name: String,
    tonnage: i32,
    movement: i32,
    jump: i32,
    base_cooling: i32,
    weapon_count: u32,
    ammunition_count: u32,
    weapon_classes: Vec<u32>,
    trailing_bytes: usize,
}

#[derive(Debug, Serialize)]
struct MekEquipmentReport {
    schema: &'static str,
    path: String,
    sha256: String,
    parsed_count: usize,
    weapon_count: usize,
    ammunition_count: usize,
    stored_critical_code_counts: BTreeMap<u16, usize>,
    active_critical_code_counts: BTreeMap<u16, usize>,
    stored_critical_category_counts: BTreeMap<&'static str, usize>,
    active_critical_category_counts: BTreeMap<&'static str, usize>,
    critical_slot_count_counts: BTreeMap<i16, usize>,
    location_metadata_counts: BTreeMap<u16, usize>,
    installed_equipment_family_counts: BTreeMap<u16, usize>,
    installed_equipment_kind_counts: BTreeMap<&'static str, usize>,
    mount_metadata_counts: BTreeMap<u32, usize>,
    encoded_mount_selector_counts: BTreeMap<u32, usize>,
    constructor_selector_counts: BTreeMap<u32, usize>,
    mount_other_bits_counts: BTreeMap<u32, usize>,
    mount_metadata_observations: Vec<MountMetadataObservation>,
    weapon_stored_critical_occurrence_counts: BTreeMap<usize, usize>,
    weapon_active_critical_occurrence_counts: BTreeMap<usize, usize>,
    ammunition_stored_critical_occurrence_counts: BTreeMap<usize, usize>,
    ammunition_active_critical_occurrence_counts: BTreeMap<usize, usize>,
    ammunition_linked_weapon_matches: usize,
    ammunition_linked_weapon_misses: usize,
    ammunition_anomalies: Vec<AmmunitionAnomaly>,
    nonempty_inactive_critical_slots: usize,
}

#[derive(Debug, Serialize)]
struct MountMetadataObservation {
    symbol: String,
    display_name: String,
    equipment_code: u32,
    mount_metadata: u32,
    runtime_selector: u32,
}

#[derive(Debug, Serialize)]
struct AmmunitionAnomaly {
    symbol: String,
    display_name: String,
    ammunition_code: u32,
    weapon_code: u32,
    linked_weapon_present: bool,
    active_critical_occurrences: usize,
}

#[derive(Debug, Serialize)]
struct PeReport {
    schema: &'static str,
    path: String,
    size: usize,
    sha256: String,
    parsed: pe::PeImage,
}

#[derive(Debug, Serialize)]
struct DatabaseReport {
    schema: &'static str,
    path: String,
    sha256: String,
    parsed: database::DatabaseIndex,
}

#[derive(Debug, Serialize)]
struct DatabaseItemReport {
    schema: &'static str,
    path: String,
    database_sha256: String,
    item: database::DatabaseItem,
    raw_sha256: String,
    decompressed_size: usize,
    decompressed_sha256: String,
}

#[derive(Debug, Serialize)]
struct DatabaseFontReport {
    schema: &'static str,
    path: String,
    database_sha256: String,
    item: database::DatabaseItem,
    raw_sha256: String,
    font: font::FontResource,
}

#[derive(Debug, Serialize)]
struct DatabaseSpriteReport {
    schema: &'static str,
    path: String,
    database_sha256: String,
    item: database::DatabaseItem,
    raw_sha256: String,
    sprite: sprite::SpriteResource,
}

#[derive(Debug, Serialize)]
struct AnimCorpusReport {
    schema: &'static str,
    path: String,
    sha256: String,
    resources: usize,
    content_bytes: u64,
    /// Resources whose declared shape did not account for their content exactly.
    unparsed: Vec<AnimUnparsed>,
    /// Sample count to the number of resources carrying it.
    sample_count_histogram: BTreeMap<usize, usize>,
    /// Channel kind to the number of tracks carrying it.
    channel_kind_histogram: BTreeMap<u32, usize>,
    keys: usize,
    /// The union of every key flag set anywhere in the group.
    key_flag_union: u32,
    /// Keys setting a bit outside the known mask, as `(resource id, key)`.
    keys_with_unknown_flags: Vec<(u16, usize)>,
    tracks: Vec<AnimTrackSummary>,
}

#[derive(Debug, Serialize)]
struct AnimUnparsed {
    id: u16,
    error: String,
}

#[derive(Debug, Serialize)]
struct AnimTrackSummary {
    id: u16,
    tracks: usize,
    samples: usize,
    content_bytes: usize,
    /// One digit per track, in stored order.
    kinds: String,
    /// The gait states this resource opens, in key order.
    states: Vec<i8>,
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Read a file, with the path in the error: "No such file or directory"
/// alone does not say which of a command's arguments was wrong.
fn read_file(path: &Path) -> Result<Vec<u8>, DynError> {
    fs::read(path).map_err(|error| format!("{}: {error}", path.display()).into())
}

fn run() -> Result<(), DynError> {
    let mut args = env::args_os();
    let _program = args.next();
    let Some(command) = args.next() else {
        return usage_error("missing command");
    };
    if matches!(command.to_string_lossy().as_ref(), "help" | "--help" | "-h") {
        print_usage();
        return Ok(());
    }
    if command == "relief-reach" {
        return relief_reach::run(args);
    }
    if command == "relief-preview" {
        return relief_preview::run(args);
    }
    if command == "river-preview" {
        return river_preview::run(args);
    }
    if command == "scatter-preview" {
        return scatter_preview::run(args);
    }
    if command == "sphere-census" {
        return sphere_census::run(args);
    }
    if command == "texture-cache" {
        return texture_cache::run(args);
    }
    if command == "snds-export" {
        return snds_export::run(args);
    }
    if command == "restored-image-table" {
        return restored_image_table(args);
    }
    let Some(path) = args.next() else {
        return usage_error("missing path");
    };
    let extra = args.next();
    if args.next().is_some() {
        return usage_error("too many arguments");
    }

    match command.to_string_lossy().as_ref() {
        "export-briefings" => {
            let Some(output) = extra else {
                return usage_error("missing local output directory");
            };
            print_json(&briefings::export(Path::new(&path), Path::new(&output))?)
        }
        "texture-census" => {
            let Some(output) = extra else {
                return usage_error("missing output directory");
            };
            print_json(&texture_census::run(Path::new(&path), Path::new(&output))?)
        }
        "texture-families" => {
            let Some(output) = extra else {
                return usage_error("missing output directory");
            };
            print_json(&texture_census::families::run(
                Path::new(&path),
                Path::new(&output),
            )?)
        }
        "ground-classes" => {
            let Some(output) = extra else {
                return usage_error("missing output directory");
            };
            print_json(&texture_census::ground_classes::run(
                Path::new(&path),
                Path::new(&output),
            )?)
        }
        "texture-remake" => {
            let Some(output) = extra else {
                return usage_error("missing output directory");
            };
            print_json(&texture_census::remake::run(
                Path::new(&path),
                Path::new(&output),
            )?)
        }
        "inventory" if extra.is_none() => print_json(&build_inventory(Path::new(&path))?),
        "prj-info" if extra.is_none() => print_json(&inspect_prj(Path::new(&path))?),
        "prj-directory-info" if extra.is_none() => {
            print_json(&inspect_prj_directory(Path::new(&path))?)
        }
        "prj-group-info" => {
            let Some(tag) = extra else {
                return usage_error("missing PRJ group tag");
            };
            print_json(&inspect_prj_group(
                Path::new(&path),
                &tag.to_string_lossy(),
            )?)
        }
        "prj-ait-info" if extra.is_none() => print_json(&inspect_ait_archive(Path::new(&path))?),
        "bwd-mtbl-info" if extra.is_none() => print_json(&inspect_bwd_mtbl(Path::new(&path))?),
        "prj-bwd-mtbl-info" => {
            let Some(symbol) = extra else {
                return usage_error("missing BWD symbol");
            };
            print_json(&inspect_prj_bwd_mtbl(
                Path::new(&path),
                &symbol.to_string_lossy(),
            )?)
        }
        "prj-mtbl-corpus-info" if extra.is_none() => {
            print_json(&inspect_prj_mtbl_corpus(Path::new(&path))?)
        }
        "prj-bwd-object-corpus-info" if extra.is_none() => {
            print_json(&inspect_prj_bwd_object_corpus(Path::new(&path))?)
        }
        "prj-bwd-contact-flag-corpus-info" if extra.is_none() => {
            print_json(&inspect_prj_bwd_contact_flag_corpus(Path::new(&path))?)
        }
        "snds-corpus-info" if extra.is_none() => {
            print_json(&inspect_snds_corpus(Path::new(&path))?)
        }
        "prj-anim-corpus-info" if extra.is_none() => {
            print_json(&inspect_anim_corpus(Path::new(&path))?)
        }
        "prj-mek-info" if extra.is_none() => print_json(&inspect_mek_archive(Path::new(&path))?),
        "prj-mek-equipment-info" if extra.is_none() => {
            print_json(&inspect_mek_equipment(Path::new(&path))?)
        }
        "save-career-info" if extra.is_none() => {
            print_json(&inspect_save_career(Path::new(&path))?)
        }
        "career-info" if extra.is_none() => print_json(&inspect_career(Path::new(&path))?),
        "pe-info" if extra.is_none() => print_json(&inspect_pe(Path::new(&path))?),
        "database-info" if extra.is_none() => print_json(&inspect_database(Path::new(&path))?),
        "database-item-info" => {
            let Some(id) = extra else {
                return usage_error("missing database item ID");
            };
            let id = id.to_string_lossy().parse::<u32>().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidInput, "invalid database item ID")
            })?;
            print_json(&inspect_database_item(Path::new(&path), id)?)
        }
        "database-font-info" => {
            let Some(id) = extra else {
                return usage_error("missing database item ID");
            };
            let id = id.to_string_lossy().parse::<u32>().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidInput, "invalid database item ID")
            })?;
            print_json(&inspect_database_font(Path::new(&path), id)?)
        }
        "database-sprite-info" => {
            let Some(id) = extra else {
                return usage_error("missing database item ID");
            };
            let id = id.to_string_lossy().parse::<u32>().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidInput, "invalid database item ID")
            })?;
            print_json(&inspect_database_sprite(Path::new(&path), id)?)
        }
        _ if extra.is_some() => usage_error("too many arguments"),
        other => usage_error(&format!("unknown command: {other}")),
    }
}

/// Census the `ANIM` group: shapes, channel kinds, key flags and gait states.
///
/// The reader rejects any resource whose declared shape does not account for its
/// content exactly, so an entry in `unparsed` is a finding rather than noise.
fn inspect_anim_corpus(path: &Path) -> Result<AnimCorpusReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, "ANIM")?;

    let mut report = AnimCorpusReport {
        schema: "mercs-anim-corpus-report/v1",
        path: path.display().to_string(),
        sha256: hex_digest(&bytes),
        resources: 0,
        content_bytes: 0,
        unparsed: Vec::new(),
        sample_count_histogram: BTreeMap::new(),
        channel_kind_histogram: BTreeMap::new(),
        keys: 0,
        key_flag_union: 0,
        keys_with_unknown_flags: Vec::new(),
        tracks: Vec::new(),
    };

    for entry in &group.resources {
        let content = match prj_directory::resource_content(&bytes, entry) {
            Ok(content) => content,
            Err(error) => {
                report.unparsed.push(AnimUnparsed {
                    id: entry.id,
                    error: error.to_string(),
                });
                continue;
            }
        };
        let parsed = match anim::parse(content) {
            Ok(parsed) => parsed,
            Err(error) => {
                report.unparsed.push(AnimUnparsed {
                    id: entry.id,
                    error: error.to_string(),
                });
                continue;
            }
        };

        report.resources += 1;
        report.content_bytes += content.len() as u64;
        *report
            .sample_count_histogram
            .entry(parsed.sample_count)
            .or_default() += 1;
        for track in &parsed.tracks {
            *report
                .channel_kind_histogram
                .entry(track.kind_raw)
                .or_default() += 1;
        }
        report.keys += parsed.keys.len();
        for key in &parsed.keys {
            report.key_flag_union |= key.flags;
        }
        for key in parsed.keys_with_unknown_flags() {
            report.keys_with_unknown_flags.push((entry.id, key));
        }

        report.tracks.push(AnimTrackSummary {
            id: entry.id,
            tracks: parsed.tracks.len(),
            samples: parsed.sample_count,
            content_bytes: content.len(),
            kinds: parsed
                .tracks
                .iter()
                .map(|track| char::from_digit(track.kind_raw.min(9), 10).unwrap_or('?'))
                .collect(),
            states: parsed
                .segments()
                .iter()
                .map(|segment| segment.state)
                .collect(),
        });
    }

    Ok(report)
}

fn print_usage() {
    eprintln!(
        "Usage:\n  mercs-tool export-briefings <file.prj> <local-output-directory>\n  mercs-tool texture-census <file.prj> <new-output-directory>\n  mercs-tool texture-families <file.prj> <new-output-directory>\n  mercs-tool ground-classes <file.prj> <new-output-directory>\n  mercs-tool texture-remake <file.prj> <new-output-directory>\n  mercs-tool inventory <media-directory>\n  mercs-tool prj-info <file.prj>\n  mercs-tool prj-directory-info <file.prj>\n  mercs-tool prj-group-info <file.prj> <group-tag>\n  mercs-tool prj-ait-info <file.prj>\n  mercs-tool bwd-mtbl-info <file.bwd>\n  mercs-tool prj-bwd-mtbl-info <file.prj> <bwd-symbol>\n  mercs-tool prj-mtbl-corpus-info <file.prj>\n  mercs-tool prj-bwd-object-corpus-info <file.prj>\n  mercs-tool prj-bwd-contact-flag-corpus-info <file.prj>\n  mercs-tool snds-corpus-info <file.prj>\n  mercs-tool snds-export <file.prj> <new-output-directory> <id>[,<id>...]\n  mercs-tool prj-anim-corpus-info <file.prj>\n  mercs-tool prj-mek-info <file.prj>\n  mercs-tool prj-mek-equipment-info <file.prj>\n  mercs-tool save-career-info <career-save>\n  mercs-tool career-info <mercs-career-save>\n  mercs-tool pe-info <file.exe-or-dll>\n  mercs-tool database-info <DATABASE.MW2>\n  mercs-tool database-item-info <DATABASE.MW2> <one-based-id>\n  mercs-tool database-font-info <DATABASE.MW2> <one-based-id>\n  mercs-tool database-sprite-info <DATABASE.MW2> <one-based-id>\n  mercs-tool relief-preview <file.prj> <scene> <new-output-directory> [--scale S] [--class NAME] [--size PX] [--half UNITS]\n  mercs-tool relief-reach <file.prj> <new-output-directory> [--scenes a,b] [--recipe N] [--scale S] [--features SIZE,SHARPNESS,DENSITY]
  mercs-tool scatter-preview <file.prj> <scene> <new-output-directory> [--density D] [--relief S] [--size PX]\n  mercs-tool restored-image-table <8-bit MW2.PRJ> <table.rs>\n  mercs-tool texture-cache <file.prj> <scene[,scene...]|all> [--size N] [--threads N] [--cache DIR] [--every-bound] [--actors]\n\nReports are emitted as JSON on standard output. Source files are opened read-only."
    );
}

fn usage_error<T>(message: &str) -> Result<T, DynError> {
    print_usage();
    Err(io::Error::new(io::ErrorKind::InvalidInput, message).into())
}

fn print_json(value: &impl Serialize) -> Result<(), DynError> {
    serde_json::to_writer_pretty(io::stdout().lock(), value)?;
    println!();
    Ok(())
}

fn build_inventory(root: &Path) -> Result<Inventory, DynError> {
    if !root.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("media directory does not exist: {}", root.display()),
        )
        .into());
    }

    let canonical_root = root.canonicalize()?;
    let mut paths = Vec::new();
    collect_files(&canonical_root, &mut paths)?;
    paths.sort_by_key(|path| normalized_relative(&canonical_root, path));

    let mut files = Vec::with_capacity(paths.len());
    let mut total_bytes = 0_u64;
    let mut extension_counts = BTreeMap::new();
    for path in paths {
        let metadata = fs::metadata(&path)?;
        let size = metadata.len();
        total_bytes = total_bytes
            .checked_add(size)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "inventory size overflow"))?;

        let extension = extension_label(&path);
        *extension_counts.entry(extension).or_default() += 1;
        files.push(FileRecord {
            relative_path: normalized_relative(&canonical_root, &path),
            size,
            sha256: sha256_file(&path)?,
        });
    }

    Ok(Inventory {
        schema: "mercs-media-inventory/v1",
        source_root: canonical_root.display().to_string(),
        file_count: files.len(),
        total_bytes,
        extension_counts,
        variants: detect_variants(&canonical_root),
        files,
    })
}

fn collect_files(directory: &Path, output: &mut Vec<PathBuf>) -> io::Result<()> {
    let mut entries = fs::read_dir(directory)?.collect::<Result<Vec<_>, _>>()?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            collect_files(&entry.path(), output)?;
        } else if file_type.is_file() {
            output.push(entry.path());
        }
    }
    Ok(())
}

fn detect_variants(root: &Path) -> Vec<Variant> {
    const CORE_FILES: &[&str] = &["DATABASE.MW2", "MW2.PRJ", "MW2SHELL.DLL"];
    [
        ("8-bit-color", "Install/8bit"),
        ("16-bit-color", "Install/16bit"),
    ]
    .into_iter()
    .map(|(name, relative_root)| {
        let variant_root = join_slash_path(root, relative_root);
        let core_files_present = CORE_FILES
            .iter()
            .copied()
            .filter(|name| variant_root.join(name).is_file())
            .collect();
        Variant {
            name,
            relative_root,
            present: variant_root.is_dir(),
            core_files_present,
        }
    })
    .collect()
}

fn inspect_prj(path: &Path) -> Result<PrjReport, DynError> {
    let bytes = read_file(path)?;
    let parsed = prj::scan(&bytes)?;
    Ok(PrjReport {
        schema: "mercs-prj-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        chunk_counts: parsed.chunk_counts(),
        chunk_bytes: parsed.chunk_bytes(),
        parsed,
    })
}

fn inspect_prj_directory(path: &Path) -> Result<PrjDirectoryReport, DynError> {
    let bytes = read_file(path)?;
    let directory = prj_directory::parse_directory(&bytes)?;
    Ok(PrjDirectoryReport {
        schema: "mercs-prj-directory-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        directory,
    })
}

fn inspect_prj_group(path: &Path, tag: &str) -> Result<PrjGroupReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, tag)?;
    Ok(PrjGroupReport {
        schema: "mercs-prj-group-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        group,
    })
}

fn inspect_ait_archive(path: &Path) -> Result<AitArchiveReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, "AIT")?;
    let resources = group
        .resources
        .iter()
        .map(|resource| (resource.id, resource))
        .collect::<BTreeMap<_, _>>();
    let mut records = Vec::with_capacity(group.symbols.len());
    for symbol in &group.symbols {
        let resource = resources.get(&symbol.resource_id).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("AIT symbol {} has no resource", symbol.name),
            )
        })?;
        let content = prj_directory::resource_content(&bytes, resource)?;
        records.push(AitRecordReport {
            symbol: symbol.name.clone(),
            resource_id: symbol.resource_id,
            content_size: resource.content_size,
            table: ai_rules::parse(content)?,
        });
    }
    Ok(AitArchiveReport {
        schema: "mercs-prj-ait-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        records,
    })
}

fn inspect_bwd_mtbl(path: &Path) -> Result<BwdMissionTableReport, DynError> {
    let bytes = read_file(path)?;
    let (parsed_bwd, mission_tables) = parse_bwd_mission_tables(&bytes)?;
    let hash = sha256_bytes(&bytes);
    Ok(BwdMissionTableReport {
        schema: "mercs-bwd-mtbl-report/v1",
        path: path.canonicalize()?.display().to_string(),
        container_sha256: hash.clone(),
        symbol: None,
        bwd_sha256: hash,
        bwd: parsed_bwd,
        mission_tables,
    })
}

fn inspect_prj_bwd_mtbl(path: &Path, symbol_name: &str) -> Result<BwdMissionTableReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, "BWD")?;
    let symbol = group
        .symbols
        .iter()
        .find(|symbol| symbol.name.eq_ignore_ascii_case(symbol_name))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("BWD symbol not found: {symbol_name}"),
            )
        })?;
    let resource = group
        .resources
        .iter()
        .find(|resource| resource.id == symbol.resource_id)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "BWD resource is missing"))?;
    let content = prj_directory::resource_content(&bytes, resource)?;
    let (parsed_bwd, mission_tables) = parse_bwd_mission_tables(content)?;
    Ok(BwdMissionTableReport {
        schema: "mercs-prj-bwd-mtbl-report/v1",
        path: path.canonicalize()?.display().to_string(),
        container_sha256: sha256_bytes(&bytes),
        symbol: Some(symbol.name.clone()),
        bwd_sha256: sha256_bytes(content),
        bwd: parsed_bwd,
        mission_tables,
    })
}

fn inspect_prj_mtbl_corpus(path: &Path) -> Result<MissionTableCorpusReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, "BWD")?;
    let resources = group
        .resources
        .iter()
        .map(|resource| (resource.id, resource))
        .collect::<BTreeMap<_, _>>();
    let mut scenarios = Vec::new();
    let mut non_bwd_resources = 0;
    let mut table_count = 0;
    let mut record_count = 0;
    let mut kind_counts = BTreeMap::new();
    let mut result_kind_counts_by_kind = BTreeMap::<String, BTreeMap<String, usize>>::new();
    let mut assignment_mode_counts_by_kind = BTreeMap::<String, BTreeMap<String, usize>>::new();
    let mut registrations_by_key = BTreeMap::<String, Vec<u32>>::new();
    let mut target_registration_count = 0;
    let mut target_family_counts = BTreeMap::new();
    let mut authored_target_mask_counts = BTreeMap::new();
    let mut normalized_target_mask_counts = BTreeMap::new();
    let mut star_table_count = 0;
    let mut star_record_count = 0;
    let mut star_allegiance_counts = BTreeMap::new();
    let mut star_team_identity_counts = BTreeMap::new();
    let mut star_formation_counts = BTreeMap::new();

    for symbol in &group.symbols {
        let resource = resources.get(&symbol.resource_id).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "BWD symbol has no resource")
        })?;
        let content = prj_directory::resource_content(&bytes, resource)?;
        if content.get(0..4) != Some(b"BWD\0") {
            continue;
        }
        let parsed_bwd = bwd::parse(content)?;
        for chunk in &parsed_bwd.chunks {
            if chunk.tag != "STAR" {
                continue;
            }
            star_table_count += 1;
            let table = star::parse(bwd::chunk_bytes(content, chunk)?)?;
            star_record_count += table.records.len();
            for record in table.records {
                let allegiance = match record.allegiance {
                    star::StarAllegiance::PlayerAligned => "player_aligned".to_owned(),
                    star::StarAllegiance::Opposing => "opposing".to_owned(),
                    star::StarAllegiance::Neutral => "neutral".to_owned(),
                    star::StarAllegiance::Unknown(value) => format!("unknown_{value}"),
                };
                *star_allegiance_counts.entry(allegiance).or_default() += 1;
                *star_team_identity_counts
                    .entry(record.team_identity.to_string())
                    .or_default() += 1;
                *star_formation_counts
                    .entry(record.formation_name.to_ascii_lowercase())
                    .or_default() += 1;
            }
        }
        for registration in bwd::target_registrations(content, &parsed_bwd)? {
            target_registration_count += 1;
            let family = match registration.family {
                bwd::TargetFamily::Navigation => "navigation",
                bwd::TargetFamily::Actor => "actor",
                bwd::TargetFamily::StaticObject => "static_object",
            };
            *target_family_counts.entry(family.to_owned()).or_default() += 1;
            *authored_target_mask_counts
                .entry(format!("0x{:X}", registration.authored_kind_mask))
                .or_default() += 1;
            *normalized_target_mask_counts
                .entry(format!("0x{:X}", registration.normalized_kind_mask))
                .or_default() += 1;
            let key = match registration.key_source {
                bwd::TargetKeySource::EnclosingResource => symbol.name.to_ascii_lowercase(),
                bwd::TargetKeySource::ReservedDollar => "$".to_owned(),
            };
            registrations_by_key
                .entry(key)
                .or_default()
                .push(registration.normalized_kind_mask);
        }
    }

    let mut objectives_with_bindable_key = 0;
    let mut objectives_matching_target_resource = 0;
    let mut objectives_with_compatible_target_registration = 0;
    let mut missing_target_resource_kind_counts = BTreeMap::new();
    let mut incompatible_target_registration_kind_counts = BTreeMap::new();
    for symbol in &group.symbols {
        let resource = resources.get(&symbol.resource_id).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "BWD symbol has no resource")
        })?;
        let content = prj_directory::resource_content(&bytes, resource)?;
        if content.get(0..4) != Some(b"BWD\0") {
            non_bwd_resources += 1;
            continue;
        }
        let (parsed_bwd, tables) = parse_bwd_mission_tables(content)?;
        let scenario_records = tables
            .iter()
            .map(|table| table.records.len())
            .sum::<usize>();
        for table in &tables {
            for record in &table.records {
                *kind_counts
                    .entry(format!("0x{:X}", record.kind_mask))
                    .or_default() += 1;
                *result_kind_counts_by_kind
                    .entry(format!("0x{:X}", record.kind_mask))
                    .or_default()
                    .entry(record.result_kind.to_string())
                    .or_default() += 1;
                *assignment_mode_counts_by_kind
                    .entry(format!("0x{:X}", record.kind_mask))
                    .or_default()
                    .entry(record.assignment_mode.to_string())
                    .or_default() += 1;
                if !record.key.is_empty() && !record.key.eq_ignore_ascii_case("null") {
                    objectives_with_bindable_key += 1;
                    if let Some(masks) = registrations_by_key.get(&record.key.to_ascii_lowercase())
                    {
                        objectives_matching_target_resource += 1;
                        if masks.iter().any(|mask| mask & record.kind_mask != 0) {
                            objectives_with_compatible_target_registration += 1;
                        } else {
                            *incompatible_target_registration_kind_counts
                                .entry(format!("0x{:X}", record.kind_mask))
                                .or_default() += 1;
                        }
                    } else {
                        *missing_target_resource_kind_counts
                            .entry(format!("0x{:X}", record.kind_mask))
                            .or_default() += 1;
                    }
                }
            }
        }
        if !tables.is_empty() {
            table_count += tables.len();
            record_count += scenario_records;
            scenarios.push(MissionTableScenarioSummary {
                symbol: symbol.name.clone(),
                table_count: tables.len(),
                record_count: scenario_records,
            });
        }
        // Keep the full BWD parse in scope so every resource is structurally
        // checked even when it has no MTBL chunks.
        let _ = parsed_bwd;
    }
    Ok(MissionTableCorpusReport {
        schema: "mercs-prj-mtbl-corpus-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        resources_scanned: group.symbols.len(),
        non_bwd_resources,
        resources_with_mtbl: scenarios.len(),
        table_count,
        record_count,
        kind_counts,
        result_kind_counts_by_kind,
        assignment_mode_counts_by_kind,
        target_registration_count,
        target_family_counts,
        authored_target_mask_counts,
        normalized_target_mask_counts,
        objectives_with_bindable_key,
        objectives_matching_target_resource,
        objectives_with_compatible_target_registration,
        missing_target_resource_kind_counts,
        incompatible_target_registration_kind_counts,
        star_table_count,
        star_record_count,
        star_allegiance_counts,
        star_team_identity_counts,
        star_formation_counts,
        scenarios,
    })
}

fn inspect_prj_bwd_object_corpus(path: &Path) -> Result<BwdObjectCorpusReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, "BWD")?;
    let mut non_bwd_resources = 0;
    let mut object_count = 0;
    let mut objects_authoring_damageable_bit = 0;
    let mut collision_category_counts = BTreeMap::new();

    for resource in &group.resources {
        let content = prj_directory::resource_content(&bytes, resource)?;
        if content.get(0..4) != Some(b"BWD\0") {
            non_bwd_resources += 1;
            continue;
        }
        let parsed = bwd::parse(content)?;
        for object in bwd::object_records(content, &parsed)? {
            object_count += 1;
            objects_authoring_damageable_bit += usize::from(object.damageable_bit_authored);
            *collision_category_counts
                .entry(format!("0x{:02X}", object.collision_category))
                .or_default() += 1;
        }
    }

    let category_b0_count = collision_category_counts
        .get("0xB0")
        .copied()
        .unwrap_or_default();
    Ok(BwdObjectCorpusReport {
        schema: "mercs-prj-bwd-object-corpus-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        resources_scanned: group.resources.len(),
        non_bwd_resources,
        object_count,
        objects_authoring_damageable_bit,
        collision_category_counts,
        category_b0_count,
    })
}

/// Fixed description of one authored 16-bit flag family.
///
/// The three families are distinct quantities in distinct chunks that reach
/// distinct runtime destinations; see `docs/formats/bwd-contact-records.md`.
struct ContactFlagFamilyDescriptor {
    family: &'static str,
    chunk_tag: &'static str,
    field: &'static str,
    runtime_destination: &'static str,
    reaches_contact_record: bool,
}

const OBJECT_DESCRIPTOR_FLAGS: ContactFlagFamilyDescriptor = ContactFlagFamilyDescriptor {
    family: "object_descriptor",
    chunk_tag: "OBJ\\0",
    field: "u32 +0x34, low 16 bits",
    runtime_destination: "3D-object descriptor +0x02",
    reaches_contact_record: false,
};

const STATIC_CONTACT_FLAGS: ContactFlagFamilyDescriptor = ContactFlagFamilyDescriptor {
    family: "static_contact",
    chunk_tag: "GT\\0\\0",
    field: "u16 +0x1C",
    runtime_destination: "static-contact record +0x00",
    reaches_contact_record: true,
};

const ACTOR_CONTACT_FLAGS: ContactFlagFamilyDescriptor = ContactFlagFamilyDescriptor {
    family: "actor",
    chunk_tag: "GPS\\0",
    field: "u16 +0x22",
    runtime_destination: "actor record +0x14",
    reaches_contact_record: true,
};

#[derive(Debug, Default)]
struct ContactFlagFamilyCounts {
    resource_count: usize,
    record_count: usize,
    value_counts: BTreeMap<String, usize>,
    bit_counts: [usize; 16],
    records_without_authored_bits: usize,
    records_with_bits_above_15: usize,
}

impl ContactFlagFamilyCounts {
    /// Records one authored word exactly as stored. Nothing is masked or
    /// normalized: the runtime copy is verbatim on both contact paths.
    fn observe(&mut self, word: u16, upper: u16) {
        self.record_count += 1;
        *self
            .value_counts
            .entry(format!("0x{word:04X}"))
            .or_default() += 1;
        if word == 0 {
            self.records_without_authored_bits += 1;
        }
        if upper != 0 {
            self.records_with_bits_above_15 += 1;
        }
        for (bit, count) in self.bit_counts.iter_mut().enumerate() {
            if word & (1 << bit) != 0 {
                *count += 1;
            }
        }
    }

    fn summarize(self, descriptor: &ContactFlagFamilyDescriptor) -> ContactFlagFamilySummary {
        let bit_counts = self
            .bit_counts
            .iter()
            .enumerate()
            .map(|(bit, count)| (format!("0x{:04X}", 1_u16 << bit), *count))
            .collect();
        ContactFlagFamilySummary {
            family: descriptor.family,
            chunk_tag: descriptor.chunk_tag,
            field: descriptor.field,
            runtime_destination: descriptor.runtime_destination,
            reaches_contact_record: descriptor.reaches_contact_record,
            resource_count: self.resource_count,
            record_count: self.record_count,
            value_counts: self.value_counts,
            bit_counts,
            records_without_authored_bits: self.records_without_authored_bits,
            records_with_bits_above_15: self.records_with_bits_above_15,
        }
    }
}

#[derive(Debug, Default)]
struct ContactFlagCorpusCounts {
    object: ContactFlagFamilyCounts,
    static_contact: ContactFlagFamilyCounts,
    actor: ContactFlagFamilyCounts,
}

impl ContactFlagCorpusCounts {
    /// Accumulates one compiled BWD resource.
    fn observe_resource(&mut self, content: &[u8]) -> Result<(), DynError> {
        let parsed = bwd::parse(content)?;
        let mut object_seen = false;
        let mut static_seen = false;
        let mut actor_seen = false;
        for object in bwd::object_records(content, &parsed)? {
            object_seen = true;
            self.object
                .observe(object.flags as u16, (object.flags >> 16) as u16);
        }
        for record in bwd::contact_flag_records(content, &parsed)? {
            match record.family {
                bwd::ContactFlagFamily::StaticObject => {
                    static_seen = true;
                    self.static_contact.observe(record.authored_flags, 0);
                }
                bwd::ContactFlagFamily::Actor => {
                    actor_seen = true;
                    self.actor.observe(record.authored_flags, 0);
                }
            }
        }
        self.object.resource_count += usize::from(object_seen);
        self.static_contact.resource_count += usize::from(static_seen);
        self.actor.resource_count += usize::from(actor_seen);
        Ok(())
    }

    fn summarize(self) -> Vec<ContactFlagFamilySummary> {
        vec![
            self.object.summarize(&OBJECT_DESCRIPTOR_FLAGS),
            self.static_contact.summarize(&STATIC_CONTACT_FLAGS),
            self.actor.summarize(&ACTOR_CONTACT_FLAGS),
        ]
    }
}

fn inspect_prj_bwd_contact_flag_corpus(
    path: &Path,
) -> Result<BwdContactFlagCorpusReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, "BWD")?;
    let mut counts = ContactFlagCorpusCounts::default();
    let mut non_bwd_resources = 0;

    for resource in &group.resources {
        let content = prj_directory::resource_content(&bytes, resource)?;
        if content.get(0..4) != Some(b"BWD\0") {
            non_bwd_resources += 1;
            continue;
        }
        counts.observe_resource(content)?;
    }

    Ok(BwdContactFlagCorpusReport {
        schema: "mercs-prj-bwd-contact-flag-corpus-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        resources_scanned: group.resources.len(),
        non_bwd_resources,
        families: counts.summarize(),
    })
}

/// Block kind labels, indexed by kind. The index prefix keeps the emitted map
/// in grammar order rather than alphabetical order.
const SNDS_KIND_LABELS: [&str; 6] = [
    "kind_0_silence",
    "kind_1_repeat",
    "kind_2_one_bit",
    "kind_3_two_bit",
    "kind_4_four_bit",
    "kind_5_literal",
];

/// Rate mode labels, indexed by mode. Mode 3 has no expansion arm and no
/// shipped occurrence; it is listed so that its absence is visible.
const SNDS_RATE_MODE_LABELS: [&str; 4] =
    ["mode_0_1x", "mode_1_2x", "mode_2_4x", "mode_3_unobserved"];

/// Duration buckets, each an exclusive upper bound in seconds at the default
/// 11,025 Hz playback rate. The final bucket is unbounded.
const SNDS_DURATION_BUCKETS: [(&str, Option<f64>); 5] = [
    ("under_0_25_s", Some(0.25)),
    ("0_25_to_1_s", Some(1.0)),
    ("1_to_5_s", Some(5.0)),
    ("5_to_15_s", Some(15.0)),
    ("15_s_and_over", None),
];

/// Playback rate the simulation opens the device at, and the rate the pitch
/// table's default index selects.
const SNDS_DEFAULT_RATE_HZ: f64 = 11_025.0;

/// Places one resource in a duration bucket. `SFLX` resources carry no rate of
/// their own and are bucketed at the device default; `RIFF` resources are
/// bucketed at the rate their own format descriptor declares.
fn snds_duration_bucket(frames: u64, rate_hz: f64) -> usize {
    let rate_hz = if rate_hz > 0.0 {
        rate_hz
    } else {
        SNDS_DEFAULT_RATE_HZ
    };
    let seconds = frames as f64 / rate_hz;
    SNDS_DURATION_BUCKETS
        .iter()
        .position(|(_, bound)| bound.is_none_or(|bound| seconds < bound))
        .unwrap_or(SNDS_DURATION_BUCKETS.len() - 1)
}

fn inspect_snds_corpus(path: &Path) -> Result<SndsCorpusReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, "SNDS")?;

    let mut sflx = SflxCorpusSummary::default();
    let mut riff = RiffCorpusSummary::default();
    let mut riff_formats: BTreeMap<(u16, u16, u32, u16), usize> = BTreeMap::new();
    let mut duration_counts = [0_usize; SNDS_DURATION_BUCKETS.len()];
    let mut unclassified = Vec::new();
    let mut total_content_bytes = 0_u64;

    for resource in &group.resources {
        let content = prj_directory::resource_content(&bytes, resource)?;
        total_content_bytes += u64::from(resource.content_size);
        let mut reject = |issue: String| {
            unclassified.push(UnclassifiedSndsResource {
                resource_id: resource.id,
                content_size: resource.content_size,
                issue,
            });
        };

        match snds::parse(content) {
            Ok(snds::SndsResource::Sflx(stream)) => {
                let walk = match stream.walk() {
                    Ok(walk) => walk,
                    Err(error) => {
                        reject(error.to_string());
                        continue;
                    }
                };
                let header = stream.header();
                sflx.resource_count += 1;
                sflx.total_content_bytes += u64::from(resource.content_size);
                if header.matches_content_len(content.len()) {
                    sflx.declared_size_matches_content += 1;
                }
                *sflx.block_unit_counts.entry(header.block_unit).or_default() += 1;
                sflx.declared_block_total += u64::from(header.block_count);
                sflx.framed_block_total += walk.blocks_framed as u64;
                sflx.blocks_with_reserved_bits += walk.blocks_with_reserved_bits as u64;
                sflx.residual_bytes_total += walk.residual_bytes as u64;
                sflx.declared_output_bytes += walk.declared_output_len as u64;
                if walk.residual_bytes == 0 {
                    sflx.resources_with_zero_residual += 1;
                }
                match walk.blocks_beyond_declared {
                    0 => sflx.resources_with_exact_block_count += 1,
                    1 => sflx.resources_with_one_trailing_block += 1,
                    _ => sflx.resources_with_longer_tail += 1,
                }
                for (kind, count) in walk.kind_counts.iter().enumerate() {
                    if let Some(label) = SNDS_KIND_LABELS.get(kind) {
                        *sflx.kind_counts.entry(label).or_default() += *count as u64;
                    }
                }
                for (mode, count) in walk.rate_mode_counts.iter().enumerate() {
                    if let Some(label) = SNDS_RATE_MODE_LABELS.get(mode) {
                        *sflx.rate_mode_counts.entry(label).or_default() += *count as u64;
                    }
                }
                if let Some(kind) = walk.trailing_block_kind
                    && let Some(label) = SNDS_KIND_LABELS.get(usize::from(kind))
                {
                    *sflx.trailing_block_kind_counts.entry(label).or_default() += 1;
                }
                duration_counts[snds_duration_bucket(
                    walk.declared_output_len as u64,
                    SNDS_DEFAULT_RATE_HZ,
                )] += 1;
            }
            Ok(snds::SndsResource::Riff(sample)) => {
                riff.resource_count += 1;
                riff.total_content_bytes += u64::from(resource.content_size);
                if u64::from(sample.declared_size) + 8 == sample.content_len as u64 {
                    riff.declared_size_matches_content += 1;
                }
                if sample.data_chunk_count == 1 {
                    riff.resources_with_single_data_chunk += 1;
                }
                riff.data_bytes_total += sample.data_len as u64;
                riff.largest_data_bytes = riff.largest_data_bytes.max(sample.data_len as u64);
                *riff_formats
                    .entry((
                        sample.format_tag,
                        sample.channels,
                        sample.sample_rate,
                        sample.bits_per_sample,
                    ))
                    .or_default() += 1;
                duration_counts[snds_duration_bucket(
                    riff_frame_count(&sample),
                    f64::from(sample.sample_rate),
                )] += 1;
            }
            Err(error) => reject(error.to_string()),
        }
    }

    riff.format_census = riff_formats
        .into_iter()
        .map(
            |((format_tag, channels, sample_rate, bits_per_sample), resource_count)| {
                RiffFormatCount {
                    format_tag,
                    channels,
                    sample_rate,
                    bits_per_sample,
                    resource_count,
                }
            },
        )
        .collect();

    let lowest_resource_id = group.resources.first().map(|entry| entry.id).unwrap_or(0);
    let highest_resource_id = group.resources.last().map(|entry| entry.id).unwrap_or(0);
    let span = u64::from(highest_resource_id) - u64::from(lowest_resource_id) + 1;

    Ok(SndsCorpusReport {
        schema: "mercs-snds-corpus-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        resource_count: group.resources.len(),
        symbol_count: group.symbols.len(),
        lowest_resource_id,
        highest_resource_id,
        resource_ids_contiguous: !group.resources.is_empty()
            && span == group.resources.len() as u64,
        total_content_bytes,
        class_counts: BTreeMap::from([
            ("sflx", sflx.resource_count),
            ("riff", riff.resource_count),
            ("unclassified", unclassified.len()),
        ]),
        class_bytes: BTreeMap::from([
            ("sflx", sflx.total_content_bytes),
            ("riff", riff.total_content_bytes),
        ]),
        sflx,
        riff,
        duration_buckets: duration_buckets(&duration_counts),
        unclassified,
    })
}

/// Sample frames a `RIFF` payload holds, used only to bucket its duration.
fn riff_frame_count(sample: &snds::RiffSample) -> u64 {
    let frame_bytes = u64::from(sample.block_align).max(1);
    sample.data_len as u64 / frame_bytes
}

fn duration_buckets(counts: &[usize; SNDS_DURATION_BUCKETS.len()]) -> Vec<SndsDurationBucket> {
    SNDS_DURATION_BUCKETS
        .iter()
        .zip(counts)
        .map(
            |((label, upper_bound_seconds), resource_count)| SndsDurationBucket {
                label,
                upper_bound_seconds: *upper_bound_seconds,
                resource_count: *resource_count,
            },
        )
        .collect()
}

/// Width of the `u32` that precedes the salvage body when the flag reads `1`.
const SALVAGE_LENGTH_FIELD_LEN: usize = 4;

/// Bytes the salvage section occupies, zero when the flag is clear.
fn salvage_section_bytes(parsed: &save::CareerSave) -> usize {
    parsed
        .salvage
        .as_ref()
        .map(|salvage| SALVAGE_LENGTH_FIELD_LEN + salvage.body.len())
        .unwrap_or_default()
}

/// This project's own career save, decoded and summarised: the header, the
/// ruleset with the preset each group reads as, the durable career's scalars
/// and collections, the current contract, and every unknown chunk kept. The
/// readable view of a format that is binary on disk by decision (ADR 0020).
fn inspect_career(path: &Path) -> Result<serde_json::Value, DynError> {
    use mercs_campaign::save;
    let bytes = read_file(path)?;
    let file = save::decode(&bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    let preset = |preset: mercs_campaign::ruleset::Preset| format!("{preset:?}");
    let career = &file.career;
    let mechs = |mechs: &[mercs_campaign::career::Mech]| -> Vec<serde_json::Value> {
        mechs
            .iter()
            .map(|mech| {
                serde_json::json!({
                    "identity": mech.identity,
                    "chassis_key": mech.chassis_key,
                    "designation": mech.designation,
                    "era_year": mech.era_year,
                    "technology_base": mech.technology_base,
                    "assigned_crew": mech.assigned_crew,
                    "pending_change": mech.pending_change,
                    "tonnage": mech.config.tonnage,
                    "display_name": mech.config.display_name,
                    "weapons": mech.config.weapons.len(),
                    "ammunition_bins": mech.config.ammunition.len(),
                })
            })
            .collect()
    };
    let crew = |crew: &[mercs_campaign::career::Person]| -> Vec<serde_json::Value> {
        crew.iter()
            .map(|person| {
                serde_json::json!({
                    "name": person.name,
                    "resource": person.resource,
                    "identity": person.identity,
                    "assigned_mech": person.assigned_mech,
                    "attributes": person.attributes,
                    "salary": person.salary,
                    "is_player": person.is_player,
                })
            })
            .collect()
    };
    let support = |support: &[mercs_campaign::career::Support]| -> Vec<serde_json::Value> {
        support
            .iter()
            .map(|record| {
                serde_json::json!({
                    "name": record.name,
                    "resource": record.resource,
                    "identity": record.identity,
                    "salary": record.salary,
                    "selected": record.selected,
                    "chassis_key": record.chassis_key,
                    "removal": record.removal,
                })
            })
            .collect()
    };
    let items = |items: &[mercs_campaign::career::Item]| -> Vec<serde_json::Value> {
        items
            .iter()
            .map(|item| {
                serde_json::json!({
                    "class": format!("{:?}", item.class),
                    "catalog_index": item.catalog_index,
                    "value": item.value,
                    "installed": item.installed,
                    "damaged": item.damaged,
                })
            })
            .collect()
    };
    let generated = |g: &mercs_campaign::random_contract::Generated| {
        serde_json::json!({
            "seed": g.seed, "year": g.year, "faction": g.faction,
            "resources": g.resources.keys().collect::<Vec<_>>(),
            "resource_bytes": g.resources.values().map(Vec::len).sum::<usize>(),
        })
    };
    let contract = file.contract.as_ref().map(|contract| {
        serde_json::json!({
            "definition": contract.definition,
            "campaign_year": contract.campaign_year,
            "award_a": contract.award_a,
            "award_b": contract.award_b,
            "objective_rates": contract.objective_rates,
            "expense_period_multiplier": contract.expense_period_multiplier,
            "campaign_type_selector": contract.campaign_type_selector,
            "scenario": contract.scenario,
            "success_successors": contract.success_successors,
            "failure_successors": contract.failure_successors,
            "news_text_bytes": contract.news_text.len(),
            "body_text_bytes": contract.body_text.len(),
            "offers": contract.offers.iter().map(|o| o.definition.clone()).collect::<Vec<_>>(),
            "generated_mission": contract.generated.as_ref().map(&generated),
            "offer_details": contract.offers.iter().map(|o| serde_json::json!({
                "definition": o.definition, "launchable": o.launchable,
                "generation_error": o.generation_error,
                "generated_mission": o.generated.as_ref().map(&generated),
            })).collect::<Vec<_>>(),
            "chosen_offer": contract.chosen_offer,
            "mission_pending": contract.mission_pending,
            "last_mission_success": contract.last_mission_success,
            "offered": {
                "mechs": mechs(&contract.offered.mechs),
                "crew": crew(&contract.offered.crew),
                "support": support(&contract.offered.support),
                "items": items(&contract.offered.items),
            },
        })
    });
    Ok(serde_json::json!({
        "schema": "mercs-career-info/1",
        "path": path.display().to_string(),
        "bytes": bytes.len(),
        "fingerprint": format!("{:#018x}", save::fingerprint(&bytes)),
        "header": {
            "format_version": file.header.format_version,
            "engine_version": file.header.engine_version,
        },
        "ruleset": {
            "rules_preset": preset(file.ruleset.rules.preset()),
            "presentation_preset": preset(file.ruleset.presentation.preset()),
            "rules": format!("{:?}", file.ruleset.rules),
            "presentation": format!("{:?}", file.ruleset.presentation),
        },
        "career": {
            "mode": format!("{:?}", career.mode),
            "slot_name": career.slot_name,
            "unit_name": career.unit_name,
            "balance": career.balance,
            "identifier_counter": career.identifier_counter,
            "expense_rates": format!("{:?}", career.expense_rates),
            "roster_size_limit": career.roster_size_limit,
            "named_scenarios_completed": career.named_scenario_completion.iter().filter(|d| **d).count(),
            "free_play_unlocked": career.free_play_unlocked,
            "terminated": career.terminated,
            "hangar": mechs(&career.hangar),
            "crew": crew(&career.crew),
            "support": support(&career.support),
            "inventory": items(&career.inventory),
            "records": {
                "from_founding": career.records.from_founding,
                "founding": career.records.founding.as_ref().map(|f| serde_json::json!({ "definition": f.definition, "year": f.year, "place": f.place, "date": f.date })),
                "missions_flown": career.records.missions_flown,
                "contracts_completed": career.records.contracts_completed,
                "repairs_charged": career.records.repairs_charged,
                "pilots": career.records.pilots.iter().map(|p| serde_json::json!({
                    "identity": p.identity, "name": p.name, "missions_flown": p.stats.missions_flown,
                    "kills": p.stats.kills, "ejections": p.stats.ejections,
                    "kill_reports": p.stats.kill_reports, "ejection_reports": p.stats.ejection_reports,
                    "repairs_charged": p.stats.repairs_charged,
                })).collect::<Vec<_>>(),
                "dispatches": career.records.dispatches.iter().map(|d| serde_json::json!({
                    "definition": d.definition, "campaign_year": d.campaign_year,
                    "faction": d.faction, "news": d.news, "body": d.body, "read": d.read,
                })).collect::<Vec<_>>(),
            },
        },
        "contract": contract,
        "unknown_chunks": file.unknown.iter().map(|chunk| {
            serde_json::json!({
                "tag": String::from_utf8_lossy(&chunk.tag),
                "bytes": chunk.body.len(),
            })
        }).collect::<Vec<_>>(),
    }))
}

fn inspect_save_career(path: &Path) -> Result<SaveCareerReport, DynError> {
    let bytes = read_file(path)?;
    let parsed = save::parse(&bytes)?;
    let sections = career_sections(&parsed)?;
    let salvage_bytes = salvage_section_bytes(&parsed);
    let array_bytes = sections
        .iter()
        .try_fold(0_usize, |total, section| total.checked_add(section.length))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "career array size overflow"))?;
    let derived_total = save::CAREER_RECORD_LEN + salvage_bytes + array_bytes + save::TRAILER_LEN;
    let primary_pair_count = parsed.offered.primary.len() + parsed.owned.primary.len();
    let empty_sections = sections
        .iter()
        .filter(|section| !section.populated)
        .map(|section| section.section)
        .collect();
    let trailer = parsed.trailer;
    Ok(SaveCareerReport {
        schema: "mercs-save-career-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        file_size: bytes.len(),
        primary_stride: parsed.stride,
        owned_counts: parsed.header.owned_counts,
        offered_counts: parsed.header.offered_counts,
        salvage_flag: parsed.header.salvage_flag,
        salvage_present: parsed.salvage.is_some(),
        salvage_offset: save::CAREER_RECORD_LEN,
        salvage_declared_length: parsed
            .salvage
            .as_ref()
            .map(|salvage| salvage.declared_length),
        salvage_bytes,
        identifier_counter: parsed.header.identifier_counter,
        primary_pair_count,
        identifier_counter_matches_pair_count: i64::from(parsed.header.identifier_counter)
            == i64::try_from(primary_pair_count)?,
        career_record_offset: 0,
        career_record_length: save::CAREER_RECORD_LEN,
        sections,
        empty_sections,
        trailer_offset: derived_total - save::TRAILER_LEN,
        derived_total,
        matches_file_size: derived_total == bytes.len(),
        residue: i64::try_from(bytes.len())? - i64::try_from(derived_total)?,
        trailer,
        trailer_hex: format!("0x{trailer:08X}"),
    })
}

/// Derives the twelve record arrays in serialized order.
///
/// Both primary arrays of a half are sized by that half's single primary count;
/// the doubling in the size formula is two arrays, not a doubled stride. See
/// `docs/formats/save-shell-career.md`.
fn career_sections(parsed: &save::CareerSave) -> Result<Vec<SaveSectionSummary>, DynError> {
    let offered = parsed.header.offered_counts;
    let owned = parsed.header.owned_counts;
    let primary = parsed.stride.record_len();
    let layout = [
        (save::Section::OfferedPrimaryA, offered.primary, primary),
        (save::Section::OfferedPrimaryB, offered.primary, primary),
        (
            save::Section::OfferedPersonnelA,
            offered.personnel_a,
            save::PERSONNEL_A_RECORD_LEN,
        ),
        (
            save::Section::OfferedPersonnelB,
            offered.personnel_b,
            save::PERSONNEL_B_RECORD_LEN,
        ),
        (
            save::Section::OfferedInventoryX,
            offered.inventory_x,
            save::INVENTORY_RECORD_LEN,
        ),
        (
            save::Section::OfferedInventoryY,
            offered.inventory_y,
            save::INVENTORY_RECORD_LEN,
        ),
        (save::Section::OwnedPrimaryA, owned.primary, primary),
        (save::Section::OwnedPrimaryB, owned.primary, primary),
        (
            save::Section::OwnedPersonnelA,
            owned.personnel_a,
            save::PERSONNEL_A_RECORD_LEN,
        ),
        (
            save::Section::OwnedPersonnelB,
            owned.personnel_b,
            save::PERSONNEL_B_RECORD_LEN,
        ),
        (
            save::Section::OwnedInventoryX,
            owned.inventory_x,
            save::INVENTORY_RECORD_LEN,
        ),
        (
            save::Section::OwnedInventoryY,
            owned.inventory_y,
            save::INVENTORY_RECORD_LEN,
        ),
    ];

    let mut offset = save::CAREER_RECORD_LEN + salvage_section_bytes(parsed);
    let mut sections = Vec::with_capacity(layout.len());
    for (section, count, stride) in layout {
        let length = usize::try_from(count)?
            .checked_mul(stride)
            .and_then(|length| offset.checked_add(length).map(|_| length))
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::InvalidData, "career section size overflow")
            })?;
        sections.push(SaveSectionSummary {
            section,
            count,
            stride,
            offset,
            length,
            populated: count > 0,
        });
        offset += length;
    }
    Ok(sections)
}

fn parse_bwd_mission_tables(
    bytes: &[u8],
) -> Result<(bwd::BwdFile, Vec<mtbl::MissionTable>), DynError> {
    let parsed_bwd = bwd::parse(bytes)?;
    let mut mission_tables = Vec::new();
    for chunk in &parsed_bwd.chunks {
        if chunk.tag == "MTBL" {
            mission_tables.push(mtbl::parse(bwd::chunk_bytes(bytes, chunk)?)?);
        }
    }
    Ok((parsed_bwd, mission_tables))
}

fn inspect_mek_archive(path: &Path) -> Result<MekArchiveReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, "MEK")?;
    let resources = group
        .resources
        .iter()
        .map(|resource| (resource.id, resource))
        .collect::<BTreeMap<_, _>>();
    let mut records = Vec::with_capacity(group.symbols.len());
    let mut parsed_count = 0;
    for symbol in &group.symbols {
        let Some(resource) = resources.get(&symbol.resource_id) else {
            records.push(MekRecordReport {
                symbol: symbol.name.clone(),
                resource_id: symbol.resource_id,
                content_size: 0,
                envelope_tag: String::new(),
                config: None,
                issue: Some("symbol has no resource entry".to_owned()),
            });
            continue;
        };
        let stored_offset = usize::try_from(resource.stored_offset)?;
        let envelope_tag = bytes
            .get(stored_offset..stored_offset + 4)
            .map(|tag| String::from_utf8_lossy(tag).into_owned())
            .unwrap_or_default();
        let content = prj_directory::resource_content(&bytes, resource)?;
        let parsed = if envelope_tag == "DATA" {
            mek::parse(content).map_err(|error| error.to_string())
        } else {
            Err("resource envelope is not DATA".to_owned())
        };
        let (config, issue) = match parsed {
            Ok(config) => {
                parsed_count += 1;
                let summary = MekConfigSummary {
                    display_name: config.display_name,
                    tonnage: config.tonnage,
                    movement: config.movement,
                    jump: config.jump,
                    base_cooling: config.base_cooling,
                    weapon_count: config.weapon_count,
                    ammunition_count: config.ammunition_count,
                    weapon_classes: config
                        .weapons
                        .iter()
                        .map(|weapon| weapon.weapon_class)
                        .collect(),
                    trailing_bytes: config.trailing_bytes,
                };
                (Some(summary), None)
            }
            Err(error) => (None, Some(error)),
        };
        records.push(MekRecordReport {
            symbol: symbol.name.clone(),
            resource_id: symbol.resource_id,
            content_size: resource.content_size,
            envelope_tag,
            config,
            issue,
        });
    }
    Ok(MekArchiveReport {
        schema: "mercs-prj-mek-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        capacity: group.capacity,
        symbol_count: group.symbol_count,
        parsed_count,
        rejected_count: records.len() - parsed_count,
        records,
    })
}

fn inspect_mek_equipment(path: &Path) -> Result<MekEquipmentReport, DynError> {
    let bytes = read_file(path)?;
    let group = prj_directory::parse_group(&bytes, "MEK")?;
    let resources = group
        .resources
        .iter()
        .map(|resource| (resource.id, resource))
        .collect::<BTreeMap<_, _>>();
    let mut report = MekEquipmentReport {
        schema: "mercs-prj-mek-equipment-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        parsed_count: 0,
        weapon_count: 0,
        ammunition_count: 0,
        stored_critical_code_counts: BTreeMap::new(),
        active_critical_code_counts: BTreeMap::new(),
        stored_critical_category_counts: BTreeMap::new(),
        active_critical_category_counts: BTreeMap::new(),
        critical_slot_count_counts: BTreeMap::new(),
        location_metadata_counts: BTreeMap::new(),
        installed_equipment_family_counts: BTreeMap::new(),
        installed_equipment_kind_counts: BTreeMap::new(),
        mount_metadata_counts: BTreeMap::new(),
        encoded_mount_selector_counts: BTreeMap::new(),
        constructor_selector_counts: BTreeMap::new(),
        mount_other_bits_counts: BTreeMap::new(),
        mount_metadata_observations: Vec::new(),
        weapon_stored_critical_occurrence_counts: BTreeMap::new(),
        weapon_active_critical_occurrence_counts: BTreeMap::new(),
        ammunition_stored_critical_occurrence_counts: BTreeMap::new(),
        ammunition_active_critical_occurrence_counts: BTreeMap::new(),
        ammunition_linked_weapon_matches: 0,
        ammunition_linked_weapon_misses: 0,
        ammunition_anomalies: Vec::new(),
        nonempty_inactive_critical_slots: 0,
    };

    for symbol in &group.symbols {
        let Some(resource) = resources.get(&symbol.resource_id) else {
            continue;
        };
        let stored_offset = usize::try_from(resource.stored_offset)?;
        if bytes.get(stored_offset..stored_offset + 4) != Some(b"DATA") {
            continue;
        }
        let content = prj_directory::resource_content(&bytes, resource)?;
        let Ok(config) = mek::parse(content) else {
            continue;
        };
        report.parsed_count += 1;
        report.weapon_count += config.weapons.len();
        report.ammunition_count += config.ammunition.len();

        for piece in &config.pieces {
            *report
                .critical_slot_count_counts
                .entry(piece.critical_slot_count)
                .or_default() += 1;
            *report
                .location_metadata_counts
                .entry(piece.location_metadata)
                .or_default() += 1;
            let active_count = piece.active_critical_slots().len();
            for (index, code) in piece.critical_slots.iter().copied().enumerate() {
                *report.stored_critical_code_counts.entry(code).or_default() += 1;
                let category = match code {
                    0 | u16::MAX => "empty",
                    1..=6999 => "weapon",
                    7000..=9999 => "installed_equipment",
                    _ => "ammunition",
                };
                *report
                    .stored_critical_category_counts
                    .entry(category)
                    .or_default() += 1;
                if index < active_count {
                    if (7000..=9999).contains(&code) {
                        let family_code = (code / 50) * 50;
                        *report
                            .installed_equipment_family_counts
                            .entry(family_code)
                            .or_default() += 1;
                        let label = mek::InstalledEquipmentFamily::from_family_code(family_code)
                            .map(|family| family.label())
                            .unwrap_or("unknown");
                        *report
                            .installed_equipment_kind_counts
                            .entry(label)
                            .or_default() += 1;
                    }
                    *report.active_critical_code_counts.entry(code).or_default() += 1;
                    *report
                        .active_critical_category_counts
                        .entry(category)
                        .or_default() += 1;
                }
                if index >= active_count && code != 0 && code != u16::MAX {
                    report.nonempty_inactive_critical_slots += 1;
                }
            }
        }

        for weapon in &config.weapons {
            *report
                .mount_metadata_counts
                .entry(weapon.mount_metadata)
                .or_default() += 1;
            *report
                .encoded_mount_selector_counts
                .entry((weapon.mount_metadata & 0x0f00) >> 8)
                .or_default() += 1;
            *report
                .constructor_selector_counts
                .entry(weapon.constructor_selector())
                .or_default() += 1;
            *report
                .mount_other_bits_counts
                .entry(weapon.mount_metadata & !0x0f00)
                .or_default() += 1;
            if weapon.mount_metadata != u32::MAX {
                report
                    .mount_metadata_observations
                    .push(MountMetadataObservation {
                        symbol: symbol.name.clone(),
                        display_name: config.display_name.clone(),
                        equipment_code: weapon.equipment_code,
                        mount_metadata: weapon.mount_metadata,
                        runtime_selector: weapon.constructor_selector(),
                    });
            }
            let stored_occurrences = config
                .pieces
                .iter()
                .flat_map(|piece| piece.critical_slots.iter())
                .filter(|code| u32::from(**code) == weapon.equipment_code)
                .count();
            *report
                .weapon_stored_critical_occurrence_counts
                .entry(stored_occurrences)
                .or_default() += 1;
            let active_occurrences = config
                .pieces
                .iter()
                .flat_map(|piece| piece.active_critical_slots().iter())
                .filter(|code| u32::from(**code) == weapon.equipment_code)
                .count();
            *report
                .weapon_active_critical_occurrence_counts
                .entry(active_occurrences)
                .or_default() += 1;
        }

        for ammunition in &config.ammunition {
            let linked_weapon_present = config
                .weapons
                .iter()
                .any(|weapon| weapon.equipment_code == ammunition.weapon_code);
            if linked_weapon_present {
                report.ammunition_linked_weapon_matches += 1;
            } else {
                report.ammunition_linked_weapon_misses += 1;
            }
            let stored_occurrences = config
                .pieces
                .iter()
                .flat_map(|piece| piece.critical_slots.iter())
                .filter(|code| u32::from(**code) == ammunition.ammunition_code)
                .count();
            *report
                .ammunition_stored_critical_occurrence_counts
                .entry(stored_occurrences)
                .or_default() += 1;
            let active_occurrences = config
                .pieces
                .iter()
                .flat_map(|piece| piece.active_critical_slots().iter())
                .filter(|code| u32::from(**code) == ammunition.ammunition_code)
                .count();
            *report
                .ammunition_active_critical_occurrence_counts
                .entry(active_occurrences)
                .or_default() += 1;
            if !linked_weapon_present || active_occurrences != 1 {
                report.ammunition_anomalies.push(AmmunitionAnomaly {
                    symbol: symbol.name.clone(),
                    display_name: config.display_name.clone(),
                    ammunition_code: ammunition.ammunition_code,
                    weapon_code: ammunition.weapon_code,
                    linked_weapon_present,
                    active_critical_occurrences: active_occurrences,
                });
            }
        }
    }

    Ok(report)
}

fn inspect_pe(path: &Path) -> Result<PeReport, DynError> {
    let bytes = read_file(path)?;
    let parsed = pe::inspect(&bytes)?;
    Ok(PeReport {
        schema: "mercs-pe-report/v1",
        path: path.canonicalize()?.display().to_string(),
        size: bytes.len(),
        sha256: sha256_bytes(&bytes),
        parsed,
    })
}

fn inspect_database(path: &Path) -> Result<DatabaseReport, DynError> {
    let bytes = read_file(path)?;
    let parsed = database::scan(&bytes)?;
    Ok(DatabaseReport {
        schema: "mercs-database-report/v1",
        path: path.canonicalize()?.display().to_string(),
        sha256: sha256_bytes(&bytes),
        parsed,
    })
}

fn inspect_database_item(path: &Path, id: u32) -> Result<DatabaseItemReport, DynError> {
    const OUTPUT_LIMIT: usize = 256 * 1024 * 1024;

    let bytes = read_file(path)?;
    let parsed = database::scan(&bytes)?;
    let raw = database::item(&bytes, &parsed, id)?;
    let decompressed = database::decompress(raw, OUTPUT_LIMIT)?;
    let item = parsed.items[usize::try_from(id - 1)?].clone();
    Ok(DatabaseItemReport {
        schema: "mercs-database-item-report/v1",
        path: path.canonicalize()?.display().to_string(),
        database_sha256: sha256_bytes(&bytes),
        item,
        raw_sha256: sha256_bytes(raw),
        decompressed_size: decompressed.len(),
        decompressed_sha256: sha256_bytes(&decompressed),
    })
}

fn inspect_database_font(path: &Path, id: u32) -> Result<DatabaseFontReport, DynError> {
    let bytes = read_file(path)?;
    let parsed = database::scan(&bytes)?;
    let raw = database::item(&bytes, &parsed, id)?;
    let font = font::scan(raw)?;
    let item = parsed.items[usize::try_from(id - 1)?].clone();
    Ok(DatabaseFontReport {
        schema: "mercs-database-font-report/v1",
        path: path.canonicalize()?.display().to_string(),
        database_sha256: sha256_bytes(&bytes),
        item,
        raw_sha256: sha256_bytes(raw),
        font,
    })
}

fn inspect_database_sprite(path: &Path, id: u32) -> Result<DatabaseSpriteReport, DynError> {
    let bytes = read_file(path)?;
    let parsed = database::scan(&bytes)?;
    let raw = database::item(&bytes, &parsed, id)?;
    let sprite = sprite::scan(raw)?;
    let item = parsed.items[usize::try_from(id - 1)?].clone();
    Ok(DatabaseSpriteReport {
        schema: "mercs-database-sprite-report/v1",
        path: path.canonicalize()?.display().to_string(),
        database_sha256: sha256_bytes(&bytes),
        item,
        raw_sha256: sha256_bytes(raw),
        sprite,
    })
}

/// `restored-image-table <8-bit MW2.PRJ> <table.rs>`: write the table of what
/// the 8-bit build's libraries bind in the effect-card and scenery blocks
/// (`mercs_app::restored_images::generate`).
fn restored_image_table(
    mut args: impl Iterator<Item = std::ffi::OsString>,
) -> Result<(), DynError> {
    let (Some(archive), Some(output), None) = (args.next(), args.next(), args.next()) else {
        return usage_error("restored-image-table takes the 8-bit MW2.PRJ and the table to write");
    };
    let bytes = std::fs::read(&archive)?;
    let table = mercs_app::restored_images::generate::generate(&bytes);
    let source = format!(
        "the 8-bit build's archive, `Install/8bit/MW2.PRJ`, {} bytes, SHA-256 `{}`",
        bytes.len(),
        sha256_bytes(&bytes)
    );
    std::fs::write(
        &output,
        mercs_app::restored_images::generate::render(&table, &source),
    )?;
    println!(
        "{} libraries, {} profiles, {} frame sets",
        table.libraries.len(),
        table.profiles.len(),
        table.sets.len()
    );
    Ok(())
}

fn sha256_file(path: &Path) -> io::Result<String> {
    let mut reader = BufReader::new(File::open(path)?);
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hasher.update(&buffer[..count]);
    }
    Ok(hex_digest(hasher.finalize().as_slice()))
}

fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_digest(hasher.finalize().as_slice())
}

fn hex_digest(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        use std::fmt::Write;
        write!(output, "{byte:02X}").expect("writing to String cannot fail");
    }
    output
}

fn extension_label(path: &Path) -> String {
    path.extension()
        .and_then(OsStr::to_str)
        .map(|extension| format!(".{}", extension.to_ascii_lowercase()))
        .unwrap_or_else(|| "[none]".to_owned())
}

fn normalized_relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn join_slash_path(root: &Path, relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(root.to_path_buf(), |path, component| path.join(component))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_matches_standard_vector() {
        assert_eq!(
            sha256_bytes(b"abc"),
            "BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD"
        );
    }

    #[test]
    fn duration_buckets_split_on_their_upper_bounds() {
        // At 11,025 Hz a quarter second is 2,756.25 samples, so the boundary
        // sample count belongs to the next bucket up.
        assert_eq!(snds_duration_bucket(2_756, SNDS_DEFAULT_RATE_HZ), 0);
        assert_eq!(snds_duration_bucket(2_757, SNDS_DEFAULT_RATE_HZ), 1);
        assert_eq!(snds_duration_bucket(11_024, SNDS_DEFAULT_RATE_HZ), 1);
        assert_eq!(snds_duration_bucket(11_025, SNDS_DEFAULT_RATE_HZ), 2);
        assert_eq!(snds_duration_bucket(55_125, SNDS_DEFAULT_RATE_HZ), 3);
        assert_eq!(snds_duration_bucket(165_375, SNDS_DEFAULT_RATE_HZ), 4);

        // A resource carrying its own rate is bucketed at that rate.
        assert_eq!(snds_duration_bucket(22_050, 22_050.0), 2);
        // A zero rate falls back to the device default instead of dividing by
        // zero.
        assert_eq!(snds_duration_bucket(11_025, 0.0), 2);

        let buckets = duration_buckets(&[1, 2, 3, 4, 5]);
        assert_eq!(buckets.len(), SNDS_DURATION_BUCKETS.len());
        assert_eq!(buckets[0].label, "under_0_25_s");
        assert_eq!(buckets[0].upper_bound_seconds, Some(0.25));
        assert_eq!(buckets[4].upper_bound_seconds, None);
        assert_eq!(buckets[4].resource_count, 5);
    }

    #[test]
    fn slash_paths_are_joined_portably() {
        assert_eq!(
            join_slash_path(Path::new("root"), "Install/8bit"),
            Path::new("root").join("Install").join("8bit")
        );
    }

    /// Builds a synthetic compiled BWD resource holding the given chunks.
    fn synthetic_bwd(chunks: &[(&[u8; 4], usize, usize, u32)]) -> Vec<u8> {
        let mut bytes = vec![b'B', b'W', b'D', 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut max_chunk_size = 0;
        for (tag, size, field_offset, value) in chunks.iter().copied() {
            let start = bytes.len();
            bytes.resize(start + size, 0);
            bytes[start..start + 4].copy_from_slice(tag);
            bytes[start + 4..start + 8].copy_from_slice(&(size as u32).to_le_bytes());
            let at = start + field_offset;
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            max_chunk_size = max_chunk_size.max(size as u32);
        }
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        bytes[8..12].copy_from_slice(&max_chunk_size.to_le_bytes());
        bytes
    }

    fn family<'a>(
        families: &'a [ContactFlagFamilySummary],
        name: &str,
    ) -> &'a ContactFlagFamilySummary {
        families
            .iter()
            .find(|family| family.family == name)
            .expect("family is always reported")
    }

    #[test]
    fn contact_flag_families_are_counted_separately() {
        // Three chunks whose authored words differ, so a report that read any
        // one of them from another family's offset would be visible.
        let resource = synthetic_bwd(&[
            (b"OBJ\0", 60, 0x34, 0x0000_0060),
            (b"GT\0\0", 76, 0x1c, 0x8000),
            (b"GT\0\0", 76, 0x1c, 0x0400),
            (b"GPS\0", 100, 0x22, 0x0c00),
        ]);
        let mut counts = ContactFlagCorpusCounts::default();
        counts.observe_resource(&resource).unwrap();
        counts.observe_resource(&resource).unwrap();
        let families = counts.summarize();

        let object = family(&families, "object_descriptor");
        assert_eq!(object.record_count, 2);
        assert_eq!(object.resource_count, 2);
        assert_eq!(object.value_counts["0x0060"], 2);
        assert!(!object.reaches_contact_record);

        let static_contact = family(&families, "static_contact");
        assert_eq!(static_contact.record_count, 4);
        assert_eq!(static_contact.resource_count, 2);
        assert_eq!(static_contact.value_counts["0x8000"], 2);
        assert_eq!(static_contact.value_counts["0x0400"], 2);
        assert_eq!(static_contact.bit_counts["0x8000"], 2);

        let actor = family(&families, "actor");
        assert_eq!(actor.record_count, 2);
        assert_eq!(actor.value_counts["0x0C00"], 2);
        // 0x0C00 is two authored bits, and both are counted.
        assert_eq!(actor.bit_counts["0x0400"], 2);
        assert_eq!(actor.bit_counts["0x0800"], 2);
    }

    #[test]
    fn unauthored_bits_are_reported_as_zero() {
        let resource = synthetic_bwd(&[(b"GPS\0", 100, 0x22, 0x0400)]);
        let mut counts = ContactFlagCorpusCounts::default();
        counts.observe_resource(&resource).unwrap();
        let families = counts.summarize();
        let actor = family(&families, "actor");
        assert_eq!(actor.bit_counts.len(), 16);
        assert_eq!(actor.bit_counts["0x0040"], 0);
        assert_eq!(actor.bit_counts["0x1000"], 0);
        assert_eq!(actor.records_without_authored_bits, 0);
    }

    #[test]
    fn authored_words_are_reported_verbatim() {
        // 0x0100 would become 0x0730 if the objective-kind normalization were
        // applied to a contact word; it must not be.
        let resource = synthetic_bwd(&[(b"GT\0\0", 76, 0x1c, 0x0100)]);
        let mut counts = ContactFlagCorpusCounts::default();
        counts.observe_resource(&resource).unwrap();
        let families = counts.summarize();
        let static_contact = family(&families, "static_contact");
        assert_eq!(static_contact.value_counts["0x0100"], 1);
        assert_eq!(static_contact.value_counts.len(), 1);
    }

    #[test]
    fn object_flags_above_the_low_word_are_flagged() {
        let resource = synthetic_bwd(&[(b"OBJ\0", 60, 0x34, 0x0001_0010)]);
        let mut counts = ContactFlagCorpusCounts::default();
        counts.observe_resource(&resource).unwrap();
        let families = counts.summarize();
        let object = family(&families, "object_descriptor");
        assert_eq!(object.value_counts["0x0010"], 1);
        assert_eq!(object.records_with_bits_above_15, 1);
    }

    /// Builds a synthetic career save with the given counts and record bodies.
    fn synthetic_save(offered: [i32; 5], owned: [i32; 5], region: &[u8]) -> Vec<u8> {
        let mut bytes = vec![0_u8; save::CAREER_RECORD_LEN];
        for (index, value) in owned.iter().enumerate() {
            let at = save::OWNED_COUNTS_OFFSET + index * 4;
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        for (index, value) in offered.iter().enumerate() {
            let at = save::OFFERED_COUNTS_OFFSET + index * 4;
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        let counter = (offered[0] + owned[0]).to_le_bytes();
        bytes[save::IDENTIFIER_COUNTER_OFFSET..save::IDENTIFIER_COUNTER_OFFSET + 4]
            .copy_from_slice(&counter);
        bytes.extend_from_slice(region);
        bytes.extend_from_slice(&0xff_u32.to_le_bytes());
        bytes
    }

    fn synthetic_primary(identity: i32) -> Vec<u8> {
        let mut bytes = vec![0_u8; save::PRIMARY_RECORD_LEN];
        bytes[save::PRIMARY_IDENTITY_OFFSET..save::PRIMARY_IDENTITY_OFFSET + 4]
            .copy_from_slice(&identity.to_le_bytes());
        bytes
    }

    #[test]
    fn career_sections_tile_the_container_without_residue() {
        let mut region = Vec::new();
        region.extend_from_slice(&synthetic_primary(0));
        region.extend_from_slice(&synthetic_primary(0));
        region.extend_from_slice(&[0_u8; 2 * save::INVENTORY_RECORD_LEN]);
        let bytes = synthetic_save([1, 0, 0, 2, 0], [0; 5], &region);
        let parsed = save::parse(&bytes).unwrap();
        let sections = career_sections(&parsed).unwrap();

        assert_eq!(sections.len(), 12);
        assert_eq!(sections[0].offset, save::CAREER_RECORD_LEN);
        assert_eq!(sections[0].stride, save::PRIMARY_RECORD_LEN);
        assert_eq!(sections[0].length, save::PRIMARY_RECORD_LEN);
        assert_eq!(
            sections[1].offset,
            save::CAREER_RECORD_LEN + save::PRIMARY_RECORD_LEN
        );
        assert_eq!(sections[4].count, 2);
        assert_eq!(sections[4].length, 2 * save::INVENTORY_RECORD_LEN);

        let total: usize = sections.iter().map(|section| section.length).sum();
        assert_eq!(
            save::CAREER_RECORD_LEN + total + save::TRAILER_LEN,
            bytes.len()
        );
    }

    #[test]
    fn empty_sections_stay_visible() {
        let bytes = synthetic_save([0; 5], [0; 5], &[]);
        let parsed = save::parse(&bytes).unwrap();
        let sections = career_sections(&parsed).unwrap();
        assert!(sections.iter().all(|section| !section.populated));
        assert!(sections.iter().all(|section| section.length == 0));
        // Every empty array still reports the stride it would use.
        assert!(sections.iter().all(|section| section.stride > 0));
        assert_eq!(sections[11].offset, save::CAREER_RECORD_LEN);
    }

    #[test]
    fn a_salvage_section_shifts_every_array() {
        let mut bytes = vec![0_u8; save::CAREER_RECORD_LEN];
        bytes[save::SALVAGE_FLAG_OFFSET..save::SALVAGE_FLAG_OFFSET + 4]
            .copy_from_slice(&1_i32.to_le_bytes());
        let body = 0_i32.to_le_bytes();
        bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
        bytes.extend_from_slice(&body);
        bytes.extend_from_slice(&0xff_u32.to_le_bytes());
        let parsed = save::parse(&bytes).unwrap();
        let sections = career_sections(&parsed).unwrap();
        assert_eq!(salvage_section_bytes(&parsed), SALVAGE_LENGTH_FIELD_LEN + 4);
        assert_eq!(
            sections[0].offset,
            save::CAREER_RECORD_LEN + SALVAGE_LENGTH_FIELD_LEN + 4
        );
    }
}
