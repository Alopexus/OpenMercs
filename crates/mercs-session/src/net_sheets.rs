//! **A net game's remade terrain sheets** (ADR 0251; the owner's answer to
//! checklist 4's D15, option (b): "the server loads the packages from a
//! folder named at its start, and the handshake carries their digest").
//!
//! A server started with a folder of packages (`mercs-server --packages`)
//! reads their collision ([`crate::sheet_package::read_sheets`]) and, after
//! the match's assembly, installs for each of the map's sheets that a
//! package pairs with the package's triangles ([`install_sheets`]): the
//! same `place` and `install_into` a single-player flight uses
//! (`mercs_app::sheet_collision`), chunked at
//! [`mercs_app::sheet_collision::CHUNK_TRIANGLES`], each package seated by
//! its own seat (no machine's lever moves a match's ground). The welcome
//! names what was installed, a sheet a line, so a client must hold and
//! install the same; a client's prediction calls this same function over
//! its own build of the match.
//!
//! **With no folder named, nothing here runs** and the match collides with
//! the archive's sheets exactly as before. Under rules with no ground
//! relief (Classic's) or a Classic look, nothing is installed either: the
//! single-player client refuses remade sheets there too
//! (`sheet_collision::for_flight`'s, the owner's Q28 of stage 4).

use std::collections::BTreeMap;

use mercs_app::sheet_collision::{
    self, CHUNK_TRIANGLES, Collision, Installed, SHEET_KIND, SheetRecord, SheetTriangles,
};
use mercs_assets::scene;
use mercs_formats::prj_directory;

use crate::assembly::Assembled;
use crate::net_game::MatchSettings;

/// **What a match's remade sheets did**: the sheets installed (in the
/// order the packages were given), the chunk size they were installed at,
/// what installing did, and the log's lines, sheet by sheet.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MatchSheets {
    pub records: Vec<SheetRecord>,
    pub chunk_triangles: usize,
    pub installed: Installed,
    pub report: Vec<String>,
}

/// **The map's terrain sheets**, by `POLY` name: how many placements of
/// kind 5 the match's world holds of each.
#[must_use]
pub fn sheets_placed(archive: &[u8], closure: &[(String, Vec<u8>)]) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    let Ok(group) = prj_directory::parse_group(archive, "POLY") else {
        return out;
    };
    let names: BTreeMap<u16, String> = group
        .symbols
        .iter()
        .map(|s| (s.resource_id, s.name.to_ascii_uppercase()))
        .collect();
    for resource in scene::resolve_closure(closure) {
        let Some(resolved) = resource.resolution.as_ref() else {
            continue;
        };
        for placement in &resolved.placements {
            if placement.node_kind != SHEET_KIND {
                continue;
            }
            let name = u16::try_from(placement.record.geometry_id)
                .ok()
                .and_then(|id| names.get(&id).cloned())
                .unwrap_or_else(|| format!("POLY {}", placement.record.geometry_id));
            *out.entry(name).or_insert(0) += 1;
        }
    }
    out
}

/// **Install `sheets` into the match `built`** (assembled from `bytes` and
/// `settings`, no tick run): for each of the map's sheets a package pairs
/// with by `POLY` and geometry key, the package's triangles in the
/// original's place in the support and the scenery. Nothing changes where
/// `sheets` is empty, the match's rules have no ground relief or its look
/// is Classic's, or the install refuses; the report says which.
pub fn install_sheets(
    bytes: &[u8],
    settings: &MatchSettings,
    built: &mut Assembled,
    sheets: &[SheetTriangles],
) -> MatchSheets {
    let mut out = MatchSheets {
        chunk_triangles: CHUNK_TRIANGLES,
        ..MatchSheets::default()
    };
    let on_map = sheets_placed(bytes, &built.closure);
    let archive_all = |out: &mut MatchSheets, why: &str| {
        out.report.push(format!(
            "{why}; the map's {} sheet(s) collide as the archive's: {}",
            on_map.len(),
            on_map.keys().cloned().collect::<Vec<_>>().join(", ")
        ));
    };
    if sheets.is_empty() {
        archive_all(&mut out, "no terrain sheet package was read");
        return out;
    }
    let rules = settings.rules();
    if rules.ground_relief.is_none() {
        archive_all(&mut out, "the match's rules have no ground relief");
        return out;
    }
    if crate::rules::classic_look(&rules.presentation) {
        archive_all(
            &mut out,
            "the match's look is Classic's, which refuses remade sheets",
        );
        return out;
    }
    let placement = sheet_collision::place(bytes, &built.closure, &built.world, sheets);
    out.report.extend(placement.report.iter().cloned());
    if !placement.placed.is_empty() {
        match sheet_collision::install_into(
            Collision::of(&mut built.session.runtime),
            &placement.placed,
            CHUNK_TRIANGLES,
        ) {
            Ok(installed) => {
                out.records = placement.records;
                out.installed = installed;
            }
            Err(why) => out.report.push(format!("nothing installed: {why}")),
        }
    }
    for (poly, placements) in &on_map {
        match out.records.iter().find(|r| &r.poly == poly) {
            Some(r) => out.report.push(format!(
                "{poly}: remade at {} of {placements} placement(s), {} triangles, collision {}",
                r.placements, r.triangles, r.digest
            )),
            None => out.report.push(format!(
                "{poly}: no package pairs; the archive's at {placements} placement(s)"
            )),
        }
    }
    for sheet in sheets {
        if !on_map.contains_key(&sheet.poly) {
            out.report.push(format!(
                "{}: read, and this map places no such sheet",
                sheet.poly
            ));
        }
    }
    if !out.records.is_empty() {
        out.report.push(out.installed.to_string());
    }
    out
}
