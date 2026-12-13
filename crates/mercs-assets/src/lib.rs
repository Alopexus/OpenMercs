//! Runtime asset resolution and, later, conversion of decoded formats into
//! forms a renderer can consume.
//!
//! This crate exists so that **every asset lookup in the engine goes through
//! one place**. Nothing else in the workspace should open an archive directly.
//! That single point is what makes override packages possible later without
//! reworking every call site, and it is cheap to establish now and expensive to
//! retrofit — see the Phase 3 execution plan.
//!
//! Geometry conversion lives in [`mesh`], image conversion in [`texture`],
//! level-of-detail selection in [`lod`], and world assembly in [`scene`].
//!
//! It depends on `mercs-formats` and on `mercs-sim`, the latter only so that
//! [`chassis`] can build the plain data the simulation consumes. The dependency
//! runs one way and never back: no rendering, window or input dependency
//! belongs here, and nothing here is reachable from `mercs-sim`.

pub mod ai;
pub mod camouflage;
pub mod chassis;
pub mod chassis_animation;
pub mod chassis_model;
pub mod dropships;
pub mod effects;
pub mod face_images;
pub mod gait;
pub mod geometry_key;
pub mod groups;
pub mod hud_art;
pub mod instantiate;
pub mod lod;
pub mod loose_sounds;
pub mod mesh;
pub mod mission;
pub mod mission_music;
pub mod mission_runtime;
pub mod mwm;
pub mod pose;
pub mod scene;
pub mod texture;

use std::collections::HashMap;

use mercs_formats::prj_directory;

/// Identifies one resource: a four-character archive group tag and the symbol
/// name within it.
///
/// Names are compared case-insensitively because the archive, the shipped name
/// tables and the authoring language do not agree on case.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct AssetKey {
    pub group: String,
    pub name: String,
}

impl AssetKey {
    pub fn new(group: &str, name: &str) -> Self {
        Self {
            group: group.to_ascii_uppercase(),
            name: name.to_ascii_uppercase(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetError {
    /// No source in the resolver holds the key.
    NotFound { group: String, name: String },
    /// A source holds the key but could not produce its bytes.
    Unreadable { group: String, name: String },
}

impl std::fmt::Display for AssetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AssetError::NotFound { group, name } => {
                write!(f, "no source holds {group}/{name}")
            }
            AssetError::Unreadable { group, name } => {
                write!(f, "{group}/{name} could not be read from its source")
            }
        }
    }
}

impl std::error::Error for AssetError {}

/// One place assets can come from: the original archive, a loose directory, or
/// later an override package.
pub trait AssetSource {
    /// A short name for diagnostics, so a resolution can be explained.
    fn describe(&self) -> &str;

    /// Return the resource's bytes, or `None` if this source does not hold it.
    ///
    /// `None` means "not mine" and lets the resolver continue to the next
    /// source. A source that holds the key but cannot read it returns
    /// `Some(Err(..))`, which stops resolution — a corrupt override must not
    /// silently fall through to the original.
    fn load(&self, key: &AssetKey) -> Option<Result<Vec<u8>, AssetError>>;
}

/// An ordered list of sources. The first source holding a key wins, so later
/// entries are the base and earlier entries override them.
#[derive(Default)]
pub struct AssetResolver {
    sources: Vec<Box<dyn AssetSource>>,
}

impl AssetResolver {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a source at the lowest precedence, beneath everything already added.
    pub fn push_base(&mut self, source: Box<dyn AssetSource>) -> &mut Self {
        self.sources.push(source);
        self
    }

    /// Add a source at the highest precedence, above everything already added.
    pub fn push_override(&mut self, source: Box<dyn AssetSource>) -> &mut Self {
        self.sources.insert(0, source);
        self
    }

    pub fn source_count(&self) -> usize {
        self.sources.len()
    }

    /// Resolve a key, returning the bytes and the name of the source that
    /// supplied them.
    pub fn load(&self, key: &AssetKey) -> Result<(Vec<u8>, &str), AssetError> {
        for source in &self.sources {
            if let Some(result) = source.load(key) {
                return result.map(|bytes| (bytes, source.describe()));
            }
        }
        Err(AssetError::NotFound {
            group: key.group.clone(),
            name: key.name.clone(),
        })
    }
}

/// A source backed by one original `PRJ` archive held in memory.
///
/// The archive's group indices are parsed once at construction; resolution
/// afterwards is a hash lookup and a bounds-checked slice.
pub struct ArchiveSource {
    label: String,
    bytes: Vec<u8>,
    entries: HashMap<AssetKey, prj_directory::PrjResourceEntry>,
    unreadable_groups: Vec<(String, prj_directory::PrjDirectoryError)>,
}

impl ArchiveSource {
    /// Index the named groups from an archive.
    ///
    /// Groups are named explicitly rather than discovered because the archive
    /// holds far more than a runtime needs, and because `FREE` — the archive's
    /// deleted space — must never be indexed as though it held live resources.
    pub fn new(label: &str, bytes: Vec<u8>, groups: &[&str]) -> Self {
        let mut entries = HashMap::new();
        let mut unreadable_groups = Vec::new();
        for tag in groups {
            let index = match prj_directory::parse_group(&bytes, tag) {
                Ok(index) => index,
                // A group is read whole or not at all, so one bad slot leaves
                // every resource in it unfound; the reason is kept so that a
                // caller can tell a damaged archive from one without the group.
                Err(error) => {
                    unreadable_groups.push(((*tag).to_string(), error));
                    continue;
                }
            };
            let by_id: HashMap<u16, &prj_directory::PrjResourceEntry> =
                index.resources.iter().map(|r| (r.id, r)).collect();
            for symbol in &index.symbols {
                if let Some(entry) = by_id.get(&symbol.resource_id) {
                    entries.insert(AssetKey::new(tag, &symbol.name), (*entry).clone());
                }
            }
        }
        Self {
            label: label.to_string(),
            bytes,
            entries,
            unreadable_groups,
        }
    }

    /// The requested groups that could not be indexed, each with the reason.
    /// None of their resources resolve.
    pub fn unreadable_groups(&self) -> &[(String, prj_directory::PrjDirectoryError)] {
        &self.unreadable_groups
    }

    pub fn indexed_count(&self) -> usize {
        self.entries.len()
    }
}

impl AssetSource for ArchiveSource {
    fn describe(&self) -> &str {
        &self.label
    }

    fn load(&self, key: &AssetKey) -> Option<Result<Vec<u8>, AssetError>> {
        let entry = self.entries.get(key)?;
        Some(
            prj_directory::resource_content(&self.bytes, entry)
                .map(<[u8]>::to_vec)
                .map_err(|_| AssetError::Unreadable {
                    group: key.group.clone(),
                    name: key.name.clone(),
                }),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        label: String,
        holds: Vec<(AssetKey, Option<Vec<u8>>)>,
    }

    impl AssetSource for Fake {
        fn describe(&self) -> &str {
            &self.label
        }
        fn load(&self, key: &AssetKey) -> Option<Result<Vec<u8>, AssetError>> {
            self.holds.iter().find(|(k, _)| k == key).map(|(k, v)| {
                v.clone().ok_or(AssetError::Unreadable {
                    group: k.group.clone(),
                    name: k.name.clone(),
                })
            })
        }
    }

    fn fake(label: &str, entries: &[(&str, &str, Option<&[u8]>)]) -> Box<dyn AssetSource> {
        Box::new(Fake {
            label: label.to_string(),
            holds: entries
                .iter()
                .map(|(g, n, v)| (AssetKey::new(g, n), v.map(<[u8]>::to_vec)))
                .collect(),
        })
    }

    #[test]
    fn keys_ignore_case_because_the_archive_and_name_tables_disagree() {
        assert_eq!(
            AssetKey::new("mek", "smn04std"),
            AssetKey::new("MEK", "SMN04STD")
        );
    }

    #[test]
    fn an_empty_resolver_reports_not_found_rather_than_panicking() {
        let resolver = AssetResolver::new();
        assert_eq!(
            resolver.load(&AssetKey::new("MEK", "SMN04STD")),
            Err(AssetError::NotFound {
                group: "MEK".into(),
                name: "SMN04STD".into()
            })
        );
    }

    /// Audit step: 4 tests folded into one; each block is one of them, named in its
    /// assertion messages.
    #[test]
    fn the_resolver_precedence_holds() {
        // the_first_source_holding_a_key_wins
        {
            let mut resolver = AssetResolver::new();
            resolver.push_base(fake("base", &[("MEK", "A", Some(b"base"))]));
            resolver.push_override(fake("over", &[("MEK", "A", Some(b"over"))]));
            let (bytes, from) = resolver.load(&AssetKey::new("MEK", "A")).unwrap();
            assert_eq!(bytes, b"over", "the_first_source_holding_a_key_wins");
            assert_eq!(from, "over", "the_first_source_holding_a_key_wins");
        }
        // a_source_that_lacks_a_key_falls_through_to_the_next
        {
            let mut resolver = AssetResolver::new();
            resolver.push_base(fake("base", &[("MEK", "A", Some(b"base"))]));
            resolver.push_override(fake("over", &[("MEK", "B", Some(b"other"))]));
            let (bytes, from) = resolver.load(&AssetKey::new("MEK", "A")).unwrap();
            assert_eq!(
                bytes, b"base",
                "a_source_that_lacks_a_key_falls_through_to_the_next"
            );
            assert_eq!(
                from, "base",
                "a_source_that_lacks_a_key_falls_through_to_the_next"
            );
        }
        // a_source_that_holds_a_key_but_cannot_read_it_stops_resolution
        // A corrupt override must not silently fall through to the original, or a
        // broken package would look like it was simply ignored.
        {
            let mut resolver = AssetResolver::new();
            resolver.push_base(fake("base", &[("MEK", "A", Some(b"base"))]));
            resolver.push_override(fake("over", &[("MEK", "A", None)]));
            assert_eq!(
                resolver.load(&AssetKey::new("MEK", "A")),
                Err(AssetError::Unreadable {
                    group: "MEK".into(),
                    name: "A".into()
                }),
                "a_source_that_holds_a_key_but_cannot_read_it_stops_resolution"
            );
        }
        // precedence_is_ordered_across_more_than_two_sources
        {
            let mut resolver = AssetResolver::new();
            resolver.push_base(fake("base", &[("MEK", "A", Some(b"1"))]));
            resolver.push_override(fake("mid", &[("MEK", "A", Some(b"2"))]));
            resolver.push_override(fake("top", &[("MEK", "A", Some(b"3"))]));
            assert_eq!(
                resolver.source_count(),
                3,
                "precedence_is_ordered_across_more_than_two_sources"
            );
            assert_eq!(
                resolver.load(&AssetKey::new("MEK", "A")).unwrap().1,
                "top",
                "precedence_is_ordered_across_more_than_two_sources"
            );
        }
    }

    #[test]
    fn an_archive_source_over_malformed_bytes_indexes_nothing_and_does_not_panic() {
        let source = ArchiveSource::new("empty", vec![0u8; 64], &["MEK"]);
        assert_eq!(source.indexed_count(), 0);
        assert!(source.load(&AssetKey::new("MEK", "SMN04STD")).is_none());
        // And it says why, so the miss above is not mistaken for an absence.
        let [(tag, _)] = source.unreadable_groups() else {
            panic!("the one requested group should be reported");
        };
        assert_eq!(tag, "MEK");
    }
}
