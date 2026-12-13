//! `mercs-dressing build`: write the prop library's packages.
//!
//! ```text
//! mercs-dressing build --out <folder> [--biome <name>]... [--seed <n>]
//!                      [--sizes <bark>,<rock>,<foliage>]
//! ```
//!
//! Writes `<folder>/<biome>/` for each biome asked for (all five by
//! default) and `<folder>/library.json` listing them with their
//! fingerprints. The same arguments give the same bytes.

use std::path::PathBuf;

use mercs_dressing::biome::Biome;
use mercs_dressing::continuity;
use mercs_dressing::package::{self, Sizes};
use mercs_dressing::props::{Form, GENERATOR_VERSION, LEVELS, Prop};

fn main() {
    if let Err(e) = run(std::env::args().skip(1).collect()) {
        eprintln!("mercs-dressing: {e}");
        std::process::exit(1);
    }
}

/// A `--form` word: `legacy`, `nested` (N10), `kept` (N21: a snag's
/// coarser levels keep every branch) or `full` (a snag's level 0 at every
/// level).
fn form_of(word: &str) -> Result<Form, String> {
    Ok(match word {
        "legacy" => Form::Legacy,
        "nested" => Form::Nested,
        "kept" => Form::NestedKept,
        "full" => Form::NestedFull,
        other => {
            return Err(format!(
                "--form: legacy, nested, kept or full, not `{other}`"
            ));
        }
    })
}

fn run(args: Vec<String>) -> Result<(), String> {
    let mut it = args.into_iter();
    match it.next().as_deref() {
        Some("build") => {}
        Some("lod-census") => return census(it),
        _ => {
            return Err(
                "usage: mercs-dressing build --out <folder> [--biome <name>]... [--seed <n>] [--sizes <bark>,<rock>,<foliage>] [--form legacy|nested|kept|full]\n       mercs-dressing lod-census --out <file.json> [--biome <name>]... [--form nested|kept|full]"
                    .into(),
            );
        }
    }
    let mut form = Form::Legacy;
    let mut out: Option<PathBuf> = None;
    let mut biomes = Vec::new();
    let mut seed = 0u64;
    let mut sizes = Sizes::DEFAULT;
    while let Some(flag) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--out" => out = Some(PathBuf::from(value()?)),
            "--biome" => {
                let name = value()?;
                biomes.push(Biome::from_name(&name).ok_or_else(|| format!("no biome `{name}`"))?);
            }
            "--seed" => seed = value()?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--form" => form = form_of(&value()?)?,
            "--sizes" => {
                let v: Vec<u32> = value()?
                    .split(',')
                    .map(|s| s.parse::<u32>())
                    .collect::<Result<_, _>>()
                    .map_err(|e| format!("--sizes: {e}"))?;
                let [bark, rock, foliage] = v[..] else {
                    return Err("--sizes takes three sizes".into());
                };
                if [bark, rock, foliage]
                    .iter()
                    .any(|s| !s.is_power_of_two() || *s < 16 || *s > 4096)
                {
                    return Err("--sizes: powers of two from 16 to 4096".into());
                }
                sizes = Sizes {
                    bark,
                    rock,
                    foliage,
                };
            }
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    let out = out.ok_or("--out is required")?;
    if biomes.is_empty() {
        biomes = Biome::ALL.to_vec();
    }
    let mut listed = Vec::new();
    for biome in biomes {
        let started = std::time::Instant::now();
        let library = package::build_form(seed, biome, sizes, form);
        let dir = out.join(biome.name());
        library.write(&dir)?;
        let fingerprint = format!("{:016x}", library.fingerprint());
        println!(
            "{}: {} props, fingerprint {fingerprint}, {:.1} s, wrote {}",
            biome.name(),
            library.props.len(),
            started.elapsed().as_secs_f32(),
            dir.display()
        );
        print!("{}", library.summary());
        listed.push(serde_json::json!({
            "biome": biome.name(),
            "folder": biome.name(),
            "fingerprint": fingerprint,
            "props": library.props.len(),
        }));
    }
    let index = serde_json::json!({
        "format": package::FORMAT,
        "generator_version": GENERATOR_VERSION,
        "library_seed": seed,
        "sizes": {"bark": sizes.bark, "rock": sizes.rock, "foliage": sizes.foliage},
        "biomes": listed,
    });
    let text = serde_json::to_string_pretty(&index).map_err(|e| e.to_string())?;
    std::fs::write(out.join("library.json"), format!("{text}\n")).map_err(|e| e.to_string())?;
    Ok(())
}

/// `lod-census`: every prop's levels in the legacy form and a nested one
/// (`--form`, N10's `nested` unless it says otherwise), their silhouettes'
/// continuity at each boundary, each coarser level's distance from level 0
/// (N21) and the cards the levels share (`mercs_dressing::continuity`), as
/// JSON, with a line per prop.
fn census(mut it: impl Iterator<Item = String>) -> Result<(), String> {
    let mut out: Option<PathBuf> = None;
    let mut biomes = Vec::new();
    let mut form = Form::Nested;
    while let Some(flag) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--out" => out = Some(PathBuf::from(value()?)),
            "--biome" => {
                let name = value()?;
                biomes.push(Biome::from_name(&name).ok_or_else(|| format!("no biome `{name}`"))?);
            }
            "--form" => form = form_of(&value()?)?,
            other => return Err(format!("unknown argument `{other}`")),
        }
    }
    if !form.nested() {
        return Err("--form: the census compares the legacy form with a nested one".into());
    }
    let out = out.ok_or("--out is required")?;
    if biomes.is_empty() {
        biomes = Biome::ALL.to_vec();
    }
    let share = |s: Option<continuity::Share>| {
        s.map(|s| serde_json::json!({"pixel": s.pixel, "block": s.block}))
    };
    let boundary = |b: &continuity::Boundary| {
        serde_json::json!({
            "from_level": b.level,
            "switch_mean": share(Some(b.switch_mean)),
            "switch_worst": share(Some(b.switch_worst)),
            "residual_mean": share(b.residual_mean),
            "residual_worst": share(b.residual_worst),
            "step_worst": share(b.step_worst),
            "pixels": b.pixels,
        })
    };
    let triangles = |p: &Prop| (0..LEVELS).map(|l| p.triangles(l)).collect::<Vec<_>>();
    let shared = |p: &Prop| -> Vec<Option<f64>> {
        (0..LEVELS - 1)
            .map(|l| continuity::shared_cards(&p.levels[l], &p.levels[l + 1]))
            .collect()
    };
    let mut rows = Vec::new();
    for biome in biomes {
        // The census reads the meshes and the foliage's cut-out at the
        // package's own sizes.
        let legacy = package::build_form(0, biome, Sizes::DEFAULT, Form::Legacy);
        let nested = package::build_form(0, biome, Sizes::DEFAULT, form);
        for (old, new) in legacy.props.iter().zip(&nested.props) {
            let before = continuity::boundaries(old, &legacy.maps);
            let after = continuity::boundaries(new, &nested.maps);
            let block = |v: Option<continuity::Share>| v.map_or(f64::NAN, |v| v.block * 100.0);
            let pixel = |v: Option<continuity::Share>| v.map_or(f64::NAN, |v| v.pixel * 100.0);
            println!(
                "{:<12} {:<22} block: switch {:>5.1} {:>5.1} residual {:>5.2} {:>5.2} step {:>5.2} {:>5.2} | pixel: switch {:>5.1} {:>5.1} residual {:>5.2} {:>5.2} | tris {:?} -> {:?}",
                biome.name(),
                old.name,
                block(Some(before[0].switch_mean)),
                block(Some(before[1].switch_mean)),
                block(after[0].residual_mean),
                block(after[1].residual_mean),
                block(after[0].step_worst),
                block(after[1].step_worst),
                pixel(Some(before[0].switch_mean)),
                pixel(Some(before[1].switch_mean)),
                pixel(after[0].residual_mean),
                pixel(after[1].residual_mean),
                triangles(old),
                triangles(new),
            );
            let (far_old, far_new) = (
                continuity::from_finest(old, &legacy.maps),
                continuity::from_finest(new, &nested.maps),
            );
            let lost = |v: &[(continuity::Share, f64)]| -> Vec<String> {
                v.iter()
                    .map(|(s, lost)| format!("{:.1}/{:.1}", s.block * 100.0, lost * 100.0))
                    .collect()
            };
            println!(
                "{:<12} {:<22} from level 0, block/lost %: legacy {:?} -> {:?}",
                "",
                "",
                lost(&far_old),
                lost(&far_new),
            );
            let finest = |v: &[(continuity::Share, f64)]| -> Vec<serde_json::Value> {
                v.iter()
                    .map(|(s, lost)| serde_json::json!({"pixel": s.pixel, "block": s.block, "lost": lost}))
                    .collect()
            };
            let level0 = new.levels[0].iter().zip(&old.levels[0]).all(|(a, b)| {
                a.mesh.positions == b.mesh.positions && a.mesh.indices == b.mesh.indices
            });
            rows.push(serde_json::json!({
                "biome": biome.name(),
                "prop": old.name,
                "kind": old.kind.name(),
                "legacy": {
                    "triangles": triangles(old),
                    "boundaries": before.iter().map(boundary).collect::<Vec<_>>(),
                    "shared_cards": shared(old),
                    "from_level_0": finest(&far_old),
                },
                "nested": {
                    "form": form.tag(),
                    "from_level_0": finest(&far_new),
                    "triangles": triangles(new),
                    "boundaries": after.iter().map(boundary).collect::<Vec<_>>(),
                    "shared_cards": shared(new),
                    "level0_positions_equal_legacy": level0,
                },
            }));
        }
    }
    let doc = serde_json::json!({
        "census": "N10 LoD continuity (N21: --form and from_level_0)",
        "nested_form": form.tag(),
        "from_level_0": "levels 1 and 2 against level 0: block as above, lost the share of level 0's covered pixels the level leaves uncovered",
        "azimuths": continuity::AZIMUTHS,
        "side_pixels": continuity::SIDE,
        "morph_steps": continuity::STEPS,
        "shares": "pixel: of the union of the two silhouettes' covered pixels; block: covered share moved over 8-pixel squares, of the larger's",
        "props": rows,
    });
    let text = serde_json::to_string_pretty(&doc).map_err(|e| e.to_string())?;
    std::fs::write(&out, format!("{text}\n")).map_err(|e| e.to_string())?;
    Ok(())
}
