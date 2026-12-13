//! **The device's shaders as SPIR-V, for a vendor's offline compiler** (the
//! android lane's Mali work, 2026-11-28): Arm's Mali Offline Compiler
//! (`malioc`, Arm Performance Studio) reports a shader's cycles per pipe on
//! a given Mali (arithmetic, load/store, varying, texture), the per-stage
//! cost a tiler's timers cannot give a frame. A test only, ignored, and
//! only with `MERCS_SHADER_DUMP=<folder>`: each listed shader's WGSL as the
//! client assembles it, and one SPIR-V file per entry point, written as
//! wgpu 26's Vulkan backend writes them (`wgpu-hal`'s `vulkan/adapter.rs`:
//! SPIR-V 1.6 on a Vulkan 1.3 device, the index bounds check `Restrict`,
//! the buffers' unchecked under robust buffer access 2, the point size
//! forced, the varyings labelled).
//!
//! `cargo test -p mercs-client --bin mercs-client -- --ignored shader_dump`,
//! then `malioc -c "Mali G1" <file>.spv` (the stage from the file's name).
//!
//! **The plumes' pixel a branch at a time** (`path-<branch><form>`):
//! `malioc`'s total sums every branch of `fs_main`, and its longest path
//! runs through the noise's hashing fallback, so each branch is also written
//! alone ([`branch_path`]), in the forms the levers give (`-f16`,
//! `-filtered`) and with the lattice read from its table ([`in_table`],
//! `-table`: a puff's usual pixel).

use super::plumes::{SHADER, filtered, sixteen, wrapped};

/// One shader: its name, its assembled source, its entry points and stages.
type Listed = (String, String, Vec<(&'static str, wgpu::naga::ShaderStage)>);

fn listed() -> Vec<Listed> {
    use wgpu::naga::ShaderStage::{Fragment, Vertex};
    // The phone's look: the sRGB light space, exposure 0 (its console's
    // "dressing light space: srgb ... exposure 0").
    let (linear, exposure) = (false, 0.0);
    let foliage = vec![
        ("vs_foliage", Vertex),
        ("fs_foliage", Fragment),
        ("vs_foliage_shadow", Vertex),
        ("fs_foliage_shadow", Fragment),
    ];
    let frag = || vec![("fs_main", Fragment)];
    let mut list: Vec<Listed> = vec![
        (
            "foliage".into(),
            super::foliage::shader_source(linear, exposure),
            foliage,
        ),
        (
            "plumes".into(),
            SHADER.to_owned(),
            vec![("vs_main", Vertex), ("fs_main", Fragment)],
        ),
        ("plumes-filtered".into(), filtered(SHADER), frag()),
        ("plumes-f16".into(), sixteen(SHADER), frag()),
        (
            "plumes-f16-filtered".into(),
            sixteen(&filtered(SHADER)),
            frag(),
        ),
        ("plumes-wrap".into(), wrapped(SHADER), frag()),
        (
            "plumes-wrap-filtered".into(),
            wrapped(&filtered(SHADER)),
            frag(),
        ),
    ];
    let forms = [
        ("", SHADER.to_owned()),
        ("-f16", sixteen(SHADER)),
        ("-table", in_table(SHADER)),
        ("-table-f16", in_table(&sixteen(SHADER))),
        ("-filtered", in_table(&filtered(SHADER))),
        ("-filtered-f16", in_table(&sixteen(&filtered(SHADER)))),
        ("-wrap", wrapped(SHADER)),
        ("-wrap-filtered", wrapped(&filtered(SHADER))),
    ];
    // The relief ground's forms (ADR 0225, *The phone loses by it*): the
    // rock read whole, read lean, and from two projections. The grid's
    // fragment is this body.
    {
        use super::terrain::{FoliageRock, ground_source_with};
        use super::world::{SLOPE_LEAN_FORCED, slope_surface_biplanar};
        let make = |least: Option<f32>| {
            SLOPE_LEAN_FORCED.with(|forced| forced.set(Some(least)));
            let s = ground_source_with("enhanced", true, true, linear, FoliageRock::of(None));
            SLOPE_LEAN_FORCED.with(|forced| forced.set(None));
            s
        };
        let whole = make(None);
        let two = slope_surface_biplanar(&whole).expect("the rock's function");
        list.push(("ground-biplanar".into(), two, frag()));
        // `MERCS_ROCK_PROBE` on the whole text (Android's): the rock's block
        // cut, and kept but never taken.
        for (name, cut) in [("ground-cut", true), ("ground-zero", false)] {
            let probed = super::world::rock_probe_text(&whole, cut).expect("the rock's block");
            list.push((name.into(), probed, frag()));
        }
        list.push(("ground-whole".into(), whole, frag()));
        list.push(("ground-lean".into(), make(Some(0.01)), frag()));
    }
    let branches = BRANCHES
        .iter()
        .map(|&(name, cut)| (name, Some(cut)))
        .chain(std::iter::once(("smoke", None)));
    for (name, cut) in branches {
        for (form, source) in &forms {
            list.push((
                format!("path-{name}{form}"),
                branch_path(source, cut),
                frag(),
            ));
        }
    }
    list
}

/// `fs_main`'s branches before the smoke ball, by the look's cut.
const BRANCHES: [(&str, &str); 8] = [
    ("glow", "8.5"),
    ("streak", "7.5"),
    ("beam", "6.5"),
    ("spark", "5.5"),
    ("sear", "4.5"),
    ("fireball", "2.5"),
    ("mark", "1.5"),
    ("flame", "0.5"),
];

/// **One branch's path alone**: every branch before `keep` made dead
/// (`false &&`), `keep`'s made the one taken (`true ||`), so the driver's
/// compiler leaves that path; `None` keeps the smoke ball's, after them all.
fn branch_path(source: &str, keep: Option<&str>) -> String {
    let mut out = source.to_owned();
    for (_, cut) in BRANCHES {
        let branch = format!("    if in.look.z > {cut} {{");
        assert_eq!(out.matches(&branch).count(), 1, "{branch}");
        let made = if Some(cut) == keep {
            "true ||"
        } else {
            "false &&"
        };
        out = out.replacen(&branch, &format!("    if {made} in.look.z > {cut} {{"), 1);
        if Some(cut) == keep {
            break;
        }
    }
    out
}

/// A shader with every lattice cell read from the table (its gather, or its
/// filtered read), the hashing fallback dead: a puff's usual pixel (only an
/// explosion's churn, which runs on with the clock, leaves the table).
fn in_table(source: &str) -> String {
    let test = "    if all(at >= vec2<i32>(0)) && all(at < vec2<i32>(HASH_SIDE - 1)) {";
    assert_eq!(source.matches(test).count(), 1);
    source.replacen(
        test,
        "    if true || (all(at >= vec2<i32>(0)) && all(at < vec2<i32>(HASH_SIDE - 1))) {",
        1,
    )
}

#[cfg(feature = "instruments")]
#[test]
#[ignore = "writes files: MERCS_SHADER_DUMP=<folder>"]
fn shader_dump() {
    use wgpu::naga::back::spv;
    use wgpu::naga::proc::{BoundsCheckPolicies, BoundsCheckPolicy};
    let Ok(folder) = std::env::var("MERCS_SHADER_DUMP") else {
        println!("shader dump: MERCS_SHADER_DUMP=<folder> to write them");
        return;
    };
    let folder = std::path::PathBuf::from(folder);
    std::fs::create_dir_all(&folder).expect("the dump's folder");
    let mut flags = spv::WriterFlags::ADJUST_COORDINATE_SPACE;
    flags.set(spv::WriterFlags::LABEL_VARYINGS, true);
    flags.set(spv::WriterFlags::FORCE_POINT_SIZE, true);
    let options = spv::Options {
        lang_version: (1, 6),
        flags,
        bounds_check_policies: BoundsCheckPolicies {
            index: BoundsCheckPolicy::Restrict,
            buffer: BoundsCheckPolicy::Unchecked,
            image_load: BoundsCheckPolicy::Unchecked,
            binding_array: BoundsCheckPolicy::Unchecked,
        },
        force_loop_bounding: true,
        ..spv::Options::default()
    };
    // `MERCS_SHADER_EXTRA=<a.wgsl>[;<b.wgsl>...]`: files of WGSL from disk
    // too (an experiment's edited copy of a dumped shader), every entry point
    // of each written.
    let mut listed = listed();
    for path in std::env::var("MERCS_SHADER_EXTRA")
        .unwrap_or_default()
        .split(';')
        .filter(|p| !p.is_empty())
    {
        let path = std::path::Path::new(path);
        let source = std::fs::read_to_string(path).expect("the extra WGSL");
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{} parses: {e:?}", path.display()));
        let entries = module
            .entry_points
            .iter()
            .map(|e| (&*Box::leak(e.name.clone().into_boxed_str()), e.stage))
            .collect();
        let name = path
            .file_stem()
            .map_or("extra".into(), |s| s.to_string_lossy().into_owned());
        listed.push((format!("extra-{name}"), source, entries));
    }
    for (name, source, entries) in listed {
        std::fs::write(folder.join(format!("{name}.wgsl")), &source).expect("the WGSL");
        let module = wgpu::naga::front::wgsl::parse_str(&source)
            .unwrap_or_else(|e| panic!("{name} parses: {e:?}"));
        let info = wgpu::naga::valid::Validator::new(
            wgpu::naga::valid::ValidationFlags::all(),
            wgpu::naga::valid::Capabilities::all(),
        )
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name} validates: {e:?}"));
        for (entry, stage) in entries {
            let pipeline = spv::PipelineOptions {
                shader_stage: stage,
                entry_point: entry.to_owned(),
            };
            let words = spv::write_vec(&module, &info, &options, Some(&pipeline))
                .unwrap_or_else(|e| panic!("{name} {entry} to SPIR-V: {e:?}"));
            let suffix = match stage {
                wgpu::naga::ShaderStage::Vertex => "vert",
                wgpu::naga::ShaderStage::Fragment => "frag",
                _ => "comp",
            };
            let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
            let path = folder.join(format!("{name}.{entry}.{suffix}.spv"));
            std::fs::write(&path, bytes).expect("the SPIR-V");
            println!("shader dump: {}", path.display());
        }
    }
}
