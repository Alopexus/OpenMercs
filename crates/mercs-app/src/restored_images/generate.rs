//! **The generator of [`super::table`]**: what every 8-bit library binds in
//! the two blocks, read from the 8-bit build's own archive
//! (`Install/8bit/MW2.PRJ` on the install media) by the same registry
//! resolution the client runs on its own archive
//! (`mercs_formats::image_registry::resolve`).
//!
//! ```text
//! cargo run -p mercs-tool --release -- restored-image-table <8-bit MW2.PRJ> crates/mercs-app/src/restored_images/table.rs
//! ```
//!
//! Each library is resolved on its own records. A frame set is what the
//! appends after a bind's predecessor hold, so a library whose block opens
//! its own sets (every one in the archive does: the test
//! `the_committed_table_is_the_8_bit_archive_s` regenerates it) resolves the
//! same alone as inside a closure. A frame is named by the 8-bit archive's
//! own `CEL` symbol for its identifier; the client finds the frame in its
//! archive by that name. A set ends at its first frame that names no image
//! (`image_id < 1`, a name request that fails in a stock install), where the
//! runtime's advance wraps.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use mercs_formats::{bwd, cel, image_registry, prj_directory};

use super::category;

/// The table, owned, as the generator builds it and as
/// [`Generated::committed`] reads the committed one back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Generated {
    /// Frame sets: their frames' names and the first frame's 8-bit size.
    pub sets: Vec<(Vec<String>, [u16; 2])>,
    /// Distinct binding lists, each `(id, set, period, mode)` in id order.
    pub profiles: Vec<Vec<(u16, usize, u16, i16)>>,
    /// Each library that binds anything in the blocks, by name, and its
    /// profile.
    pub libraries: Vec<(String, usize)>,
}

impl Generated {
    /// The committed table, owned, to compare a regeneration with.
    #[must_use]
    pub fn committed() -> Self {
        Self {
            sets: super::table::FRAME_SETS
                .iter()
                .map(|set| {
                    (
                        set.frames.iter().map(|f| (*f).to_owned()).collect(),
                        set.size_8bit,
                    )
                })
                .collect(),
            profiles: super::table::PROFILES
                .iter()
                .map(|profile| {
                    profile
                        .iter()
                        .map(|b| (b.id, b.set, b.period, b.mode))
                        .collect()
                })
                .collect(),
            libraries: super::table::LIBRARIES
                .iter()
                .map(|l| (l.name.to_owned(), l.profile))
                .collect(),
        }
    }
}

/// Read the 8-bit archive's libraries and build the table.
#[must_use]
pub fn generate(archive: &[u8]) -> Generated {
    let mut out = Generated::default();
    let Ok(bwd_group) = prj_directory::parse_group(archive, "BWD") else {
        return out;
    };
    let cel_group =
        prj_directory::parse_group(archive, mercs_assets::face_images::IMAGE_GROUP).ok();
    let cel_names: HashMap<u16, String> = cel_group
        .iter()
        .flat_map(|g| &g.symbols)
        .map(|s| (s.resource_id, s.name.to_ascii_uppercase()))
        .collect();
    let cel_entries: HashMap<u16, &prj_directory::PrjResourceEntry> = cel_group
        .iter()
        .flat_map(|g| &g.resources)
        .map(|e| (e.id, e))
        .collect();
    let size_of = |id: u16| -> [u16; 2] {
        cel_entries
            .get(&id)
            .and_then(|entry| prj_directory::resource_content(archive, entry).ok())
            .and_then(|content| cel::scan(content).ok())
            .map_or([0, 0], |image| [image.width, image.height])
    };
    let entries: HashMap<u16, &prj_directory::PrjResourceEntry> =
        bwd_group.resources.iter().map(|e| (e.id, e)).collect();
    // By name, so the table reads in one order whatever the directory's.
    let mut libraries: BTreeMap<String, u16> = BTreeMap::new();
    for symbol in &bwd_group.symbols {
        libraries.insert(symbol.name.to_ascii_uppercase(), symbol.resource_id);
    }
    let mut set_index: HashMap<(Vec<String>, [u16; 2]), usize> = HashMap::new();
    let mut profile_index: HashMap<Vec<(u16, usize, u16, i16)>, usize> = HashMap::new();
    for (name, id) in libraries {
        let Some(content) = entries
            .get(&id)
            .and_then(|entry| prj_directory::resource_content(archive, entry).ok())
        else {
            continue;
        };
        let Ok(file) = bwd::parse(content) else {
            continue;
        };
        let Ok(records) = image_registry::authoring_records(content, &file) else {
            continue;
        };
        let registry = image_registry::resolve(&records);
        let mut profile = Vec::new();
        for state in &registry.ids {
            if category(state.registry_id).is_none() || state.state < 0 {
                continue;
            }
            let ids: Vec<u16> = state
                .frame_set
                .and_then(|index| registry.frame_set(index))
                .map(|set| {
                    set.frames
                        .iter()
                        .map(|frame| u16::try_from(frame.image_id).unwrap_or(0))
                        .take_while(|image| *image != 0)
                        .collect()
                })
                .unwrap_or_default();
            let frames: Vec<String> = ids
                .iter()
                .map(|image| {
                    cel_names
                        .get(image)
                        .cloned()
                        .unwrap_or_else(|| format!("#{image}"))
                })
                .collect();
            let size = ids.first().map_or([0, 0], |first| size_of(*first));
            let key = (frames, size);
            let next = out.sets.len();
            let set = *set_index.entry(key.clone()).or_insert_with(|| {
                out.sets.push(key);
                next
            });
            profile.push((state.registry_id, set, state.period, state.mode));
        }
        if profile.is_empty() {
            continue;
        }
        profile.sort_unstable();
        let next = out.profiles.len();
        let index = *profile_index.entry(profile.clone()).or_insert_with(|| {
            out.profiles.push(profile);
            next
        });
        out.libraries.push((name, index));
    }
    out
}

/// The table as the Rust source committed in `table.rs`. `source` names the
/// archive it was generated from (its size and digest).
#[must_use]
pub fn render(table: &Generated, source: &str) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "//! **Generated; do not edit.** What the 8-bit build's libraries bind in the\n\
         //! effect-card and scenery blocks (`super::EFFECT_CARD_IDS`,\n\
         //! `super::SCENERY_IDS`, `super::BILLBOARD_ID`), by\n\
         //! `mercs-tool restored-image-table` (`super::generate`) from\n\
         //! {source}.\n\
         //!\n\
         //! `FRAME_SETS`: each set's frames by `CEL` name and its first frame's\n\
         //! size in the 8-bit archive. `PROFILES`: distinct binding lists, each\n\
         //! `(identifier, set, period in ticks, mode)`. `LIBRARIES`: every library\n\
         //! that binds anything in the blocks, and its profile.\n\
         \n\
         use super::{{TableBinding, TableFrameSet, TableLibrary}};\n"
    );
    let _ = writeln!(s, "pub const FRAME_SETS: &[TableFrameSet] = &[");
    for (index, (frames, size)) in table.sets.iter().enumerate() {
        let names: Vec<String> = frames.iter().map(|f| format!("{f:?}")).collect();
        let shown = match frames.len() {
            0 => String::from("no frame the archive serves"),
            1 => frames[0].clone(),
            n => format!("{}..{}, {n} frames", frames[0], frames[n - 1]),
        };
        let _ = writeln!(s, "    // {index}: {shown}");
        let _ = writeln!(
            s,
            "    TableFrameSet {{ frames: &[{}], size_8bit: [{}, {}] }},",
            names.join(", "),
            size[0],
            size[1]
        );
    }
    let _ = writeln!(s, "];\n");
    let _ = writeln!(s, "pub const PROFILES: &[&[TableBinding]] = &[");
    for (index, profile) in table.profiles.iter().enumerate() {
        let users: Vec<&str> = table
            .libraries
            .iter()
            .filter(|(_, p)| *p == index)
            .map(|(name, _)| name.as_str())
            .collect();
        let _ = writeln!(s, "    // {index}: {}", users.join(", "));
        let _ = writeln!(s, "    &[");
        for (id, set, period, mode) in profile {
            let _ = writeln!(
                s,
                "        TableBinding {{ id: {id:#05x}, set: {set}, period: {period}, mode: {mode} }},"
            );
        }
        let _ = writeln!(s, "    ],");
    }
    let _ = writeln!(s, "];\n");
    let _ = writeln!(s, "pub const LIBRARIES: &[TableLibrary] = &[");
    for (name, profile) in &table.libraries {
        let _ = writeln!(
            s,
            "    TableLibrary {{ name: {name:?}, profile: {profile} }},"
        );
    }
    let _ = writeln!(s, "];");
    s
}
