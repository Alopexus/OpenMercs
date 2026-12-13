//! Local extraction of briefing resources using the existing bounded readers.
use mercs_formats::{bwd, campaign, prj_directory};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, io, path::Path};

fn safe_name(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn readable(bytes: &[u8]) -> String {
    bytes
        .iter()
        .copied()
        .take_while(|b| *b != 0)
        .map(char::from)
        .collect::<String>()
        .replace("\\\\c", "")
        .replace("\\c", "")
        .replace("\\n", "\n")
        .replace("\\t", "    ")
        .replace('\r', "")
}

fn html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn export(source: &Path, output: &Path) -> Result<Value, super::DynError> {
    let bytes = fs::read(source)?;
    let group = prj_directory::parse_group(&bytes, "BWD")?;
    let resources: BTreeMap<_, _> = group.resources.iter().map(|r| (r.id, r)).collect();
    fs::create_dir_all(output)?;
    // The export is original content and keeps itself out of any repository
    // with an ignore-everything file — which must not replace one that is
    // already there: pointed at a checkout's root, this wrote `*` over the
    // project's own `.gitignore`.
    if output.join(".git").exists() {
        return Err(io::Error::other(format!(
            "{} is a repository's root; export into a directory of its own",
            output.display()
        ))
        .into());
    }
    let ignore = output.join(".gitignore");
    if !ignore.exists() {
        fs::write(ignore, "*\n")?;
    }
    fs::create_dir_all(output.join("bwd"))?;
    fs::create_dir_all(output.join("orders"))?;
    let mut briefings = Vec::new();
    let mut definitions = Vec::new();
    for symbol in &group.symbols {
        let Some(resource) = resources.get(&symbol.resource_id) else {
            continue;
        };
        let content = prj_directory::resource_content(&bytes, resource)?;
        let name = symbol.name.to_ascii_lowercase();
        if name.contains("brf") {
            if !safe_name(&name) {
                return Err(
                    io::Error::new(io::ErrorKind::InvalidData, "unsafe archive symbol").into(),
                );
            }
            let parsed = bwd::parse(content)?;
            let raw_path = format!("bwd/{name}.bwd");
            fs::write(output.join(&raw_path), content)?;
            let mut orders = Vec::new();
            for (index, chunk) in parsed.chunks.iter().enumerate() {
                if chunk.tag == "ORDR" {
                    let payload = bwd::chunk_bytes(content, chunk)?
                        .get(8..)
                        .ok_or_else(|| io::Error::other(format!("{name}: a short ORDR chunk")))?;
                    let exact = format!("orders/{name}-{index}.bin");
                    let text = format!("orders/{name}-{index}.txt");
                    fs::write(output.join(&exact), payload)?;
                    fs::write(output.join(&text), readable(payload))?;
                    orders.push(json!({"raw_bytes": exact, "readable_text": text}));
                }
            }
            let candidate = name
                .ends_with("brf1")
                .then(|| format!("{}.SMK", name.to_ascii_uppercase()));
            let installed = candidate.as_ref().map(|n| {
                source
                    .parent()
                    .unwrap_or(Path::new("."))
                    .join("SMK")
                    .join(n)
                    .is_file()
            });
            briefings.push(json!({"resource": name, "raw_bwd": raw_path,
                "sha256": format!("{:x}", Sha256::digest(content)), "chunks": parsed.chunks,
                "orders": orders, "same_stem_video_candidate": candidate,
                "video_present_in_adjacent_install": installed}));
        }
        if let Ok(definition) = campaign::parse(content)
            && let Some(header) = definition.header
        {
            definitions.push(json!({"definition": name, "scenario": header.scenario,
                "presentation_names": header.presentation_names}));
        }
    }
    let manifest = json!({"schema": "openmercs-briefing-extract/v1",
        "archive_sha256": format!("{:x}", Sha256::digest(&bytes)),
        "text_policy": "Raw BWD and ORDR bytes are authoritative. Readable text maps bytes as Latin-1 and expands layout escapes; player placeholders remain unresolved.",
        "mapping_policy": "Same-stem video associations are filename candidates; presentation_names are preserved without assigning unverified field meanings.",
        "briefings": briefings, "campaign_definitions": definitions});
    fs::write(
        output.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest)?,
    )?;
    let mut index = String::from(
        "<!doctype html><meta charset=\"utf-8\"><title>Local mission briefings</title><style>body{max-width:1000px;margin:30px auto;background:#15191e;color:#eee;font:16px system-ui}details{padding:12px;border-top:1px solid #777}pre{white-space:pre-wrap}a{color:#8dc9ff}</style><h1>Local mission briefings</h1><p>User-extracted game text. Do not redistribute. Player placeholders are retained.</p>",
    );
    for row in manifest["briefings"].as_array().unwrap() {
        for order in row["orders"].as_array().unwrap() {
            let path = order["readable_text"].as_str().unwrap();
            let text = fs::read_to_string(output.join(path))?;
            index.push_str(&format!("<details><summary>{}</summary><p>Same-stem video present: {}</p><a href=\"{}\">Text file</a><pre>{}</pre></details>",
                html(row["resource"].as_str().unwrap()), row["video_present_in_adjacent_install"], html(path), html(&text)));
        }
    }
    fs::write(output.join("index.html"), index)?;
    Ok(
        json!({"output": output, "briefing_resources": manifest["briefings"].as_array().unwrap().len(),
        "orders": manifest["briefings"].as_array().unwrap().iter().map(|r| r["orders"].as_array().unwrap().len()).sum::<usize>(),
        "campaign_definitions": manifest["campaign_definitions"].as_array().unwrap().len()}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readable_orders_keep_player_placeholders_and_ignore_nul_padding() {
        assert_eq!(
            readable(b"\\cBriefing\\n\\tPilot \\p\0junk"),
            "Briefing\n    Pilot \\p"
        );
        assert!(safe_name("bet1brf1"));
        assert!(!safe_name("../orders"));
        assert!(!safe_name("C:\\game"));
    }
}
