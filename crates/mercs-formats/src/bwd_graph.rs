//! Resolver-free BWD dependency-graph construction.
//!
//! The legacy loader ingests a world resource depth-first and pre-order, in
//! chunk order, without de-duplication: a resource that was already ingested is
//! opened again and processed again. Two conventions therefore describe one
//! scene, and they differ. This module reports both:
//!
//! - the ordered list of open operations, including repeats; and
//! - the set of distinct resources, folded case-insensitively.
//!
//! Resource bytes are supplied by an injected provider, so nothing here touches
//! the filesystem or an archive. The provider receives a case-folded name.

use crate::bwd::{self, ReferenceKind, ReferenceResolution};
use serde::Serialize;
use std::collections::HashSet;

/// Default ceiling on open operations. Non-de-duplicated ingest can expand
/// exponentially on authored data, so the walk is bounded even when no cycle
/// exists.
pub const DEFAULT_MAX_OPEN_OPERATIONS: usize = 4096;

/// Default ceiling on ingest depth.
pub const DEFAULT_MAX_DEPTH: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GraphLimits {
    pub max_open_operations: usize,
    pub max_depth: usize,
}

impl Default for GraphLimits {
    fn default() -> Self {
        Self {
            max_open_operations: DEFAULT_MAX_OPEN_OPERATIONS,
            max_depth: DEFAULT_MAX_DEPTH,
        }
    }
}

/// Aggregated size of one counting convention.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct GraphTotals {
    /// Open operations, or distinct resources, depending on which total this is.
    pub resources: usize,
    /// Sum of the declared BWD sizes counted by this convention.
    pub declared_bytes: u64,
    /// Sum of the chunk counts counted by this convention.
    pub chunks: u64,
}

impl GraphTotals {
    fn accumulate(&mut self, declared_size: u32, chunks: usize) {
        self.resources += 1;
        self.declared_bytes += u64::from(declared_size);
        self.chunks += chunks as u64;
    }
}

/// One open operation in ingest order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResourceVisit {
    /// Position of this open operation in the ordered walk.
    pub index: usize,
    /// Case-folded identity used to decide whether a resource is distinct.
    pub folded_name: String,
    /// Name exactly as it was requested by the referencing chunk.
    pub authored_name: String,
    pub depth: usize,
    /// Index of the open operation that referenced this one.
    pub parent: Option<usize>,
    /// Offset of the chunk in the parent that opened this one, or `None` at the
    /// root. With `parent`, this names the reference edge exactly, which is what
    /// a walk that has to interleave the parent's chunks with its children needs:
    /// an `INCL` hands the transform accumulator to the resource it opens, and
    /// two `INCL` chunks naming the same resource are different placements.
    pub reference_chunk_offset: Option<u64>,
    pub declared_size: u32,
    pub chunk_count: usize,
    /// True when this identity was already opened earlier in the walk.
    pub repeat_open: bool,
}

/// A reference whose name selects a dynamic substitution entry. It is reported
/// rather than followed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DynamicReference {
    pub referencing_visit: usize,
    pub chunk_offset: u64,
    pub kind: ReferenceKind,
    pub resource_id: i16,
    pub name: String,
}

/// A reference back to a resource that is already open on the current ingest
/// path. The walk stops there instead of recursing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CycleEdge {
    pub referencing_visit: usize,
    pub chunk_offset: u64,
    pub kind: ReferenceKind,
    pub folded_name: String,
    /// The open operation on the current path that the reference points back to.
    pub ancestor_visit: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum UnresolvedReason {
    /// The provider returned no bytes for this name.
    NotProvided,
    /// The provider returned bytes that are not a well-formed BWD resource.
    ParseFailed { message: String },
    /// The reference carries no name, so a name-keyed provider cannot be asked.
    EmptyName,
    /// A configured limit stopped the walk before this reference was opened.
    LimitReached,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnresolvedReference {
    /// The open operation that made the reference, or `None` for the root.
    pub referencing_visit: Option<usize>,
    pub chunk_offset: Option<u64>,
    pub kind: Option<ReferenceKind>,
    pub resource_id: Option<i16>,
    pub authored_name: String,
    pub folded_name: String,
    pub reason: UnresolvedReason,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ResourceGraph {
    /// Case-folded root name.
    pub root: String,
    /// Open operations in depth-first pre-order, with repeats retained.
    pub visits: Vec<ResourceVisit>,
    /// Distinct case-folded names, in first-open order.
    pub distinct_resources: Vec<String>,
    /// Totals over every open operation, repeats included.
    pub open_totals: GraphTotals,
    /// Totals over distinct resources only.
    pub distinct_totals: GraphTotals,
    pub dynamic_references: Vec<DynamicReference>,
    pub cycles: Vec<CycleEdge>,
    pub unresolved: Vec<UnresolvedReference>,
    pub limits: GraphLimits,
    /// True when a limit stopped the walk early, so the totals are partial.
    pub limit_reached: bool,
}

/// Case-folding rule for resource identity. Names in the archive are ASCII and
/// the legacy lookup ignores case.
pub fn fold_name(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// Builds the dependency graph of `root` using the default limits.
pub fn build<P>(root: &str, provider: P) -> ResourceGraph
where
    P: FnMut(&str) -> Option<Vec<u8>>,
{
    build_with_limits(root, GraphLimits::default(), provider)
}

/// Builds the dependency graph of `root`.
///
/// `provider` receives a case-folded resource name and returns the complete
/// resource bytes, or `None` when the name cannot be supplied. Unresolved and
/// malformed references are reported in the result instead of failing the walk.
pub fn build_with_limits<P>(root: &str, limits: GraphLimits, mut provider: P) -> ResourceGraph
where
    P: FnMut(&str) -> Option<Vec<u8>>,
{
    let mut graph = ResourceGraph {
        root: fold_name(root),
        visits: Vec::new(),
        distinct_resources: Vec::new(),
        open_totals: GraphTotals::default(),
        distinct_totals: GraphTotals::default(),
        dynamic_references: Vec::new(),
        cycles: Vec::new(),
        unresolved: Vec::new(),
        limits,
        limit_reached: false,
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut pending = vec![Pending {
        parent: None,
        chunk_offset: None,
        kind: None,
        resource_id: None,
        authored_name: root.to_owned(),
        depth: 0,
    }];

    while let Some(item) = pending.pop() {
        let folded = fold_name(&item.authored_name);
        if folded.is_empty() {
            graph
                .unresolved
                .push(item.unresolved(folded, UnresolvedReason::EmptyName));
            continue;
        }
        if graph.visits.len() >= limits.max_open_operations {
            graph.limit_reached = true;
            graph
                .unresolved
                .push(item.unresolved(folded, UnresolvedReason::LimitReached));
            continue;
        }
        if let Some(ancestor) = ancestor_with_name(&graph.visits, item.parent, &folded) {
            // The parent is always present when an ancestor matched.
            if let (Some(parent), Some(chunk_offset), Some(kind)) =
                (item.parent, item.chunk_offset, item.kind)
            {
                graph.cycles.push(CycleEdge {
                    referencing_visit: parent,
                    chunk_offset,
                    kind,
                    folded_name: folded,
                    ancestor_visit: ancestor,
                });
            }
            continue;
        }
        let Some(bytes) = provider(&folded) else {
            graph
                .unresolved
                .push(item.unresolved(folded, UnresolvedReason::NotProvided));
            continue;
        };
        let file = match bwd::parse(&bytes) {
            Ok(file) => file,
            Err(error) => {
                graph.unresolved.push(item.unresolved(
                    folded,
                    UnresolvedReason::ParseFailed {
                        message: error.to_string(),
                    },
                ));
                continue;
            }
        };

        let index = graph.visits.len();
        let repeat_open = !seen.insert(folded.clone());
        graph
            .open_totals
            .accumulate(file.declared_size, file.chunks.len());
        if !repeat_open {
            graph
                .distinct_totals
                .accumulate(file.declared_size, file.chunks.len());
            graph.distinct_resources.push(folded.clone());
        }
        graph.visits.push(ResourceVisit {
            index,
            folded_name: folded,
            authored_name: item.authored_name.clone(),
            depth: item.depth,
            parent: item.parent,
            reference_chunk_offset: item.chunk_offset,
            declared_size: file.declared_size,
            chunk_count: file.chunks.len(),
            repeat_open,
        });

        if item.depth >= limits.max_depth {
            graph.limit_reached = true;
            continue;
        }
        let references = match bwd::resource_references(&bytes, &file) {
            Ok(references) => references,
            Err(error) => {
                graph.unresolved.push(UnresolvedReference {
                    referencing_visit: Some(index),
                    chunk_offset: None,
                    kind: None,
                    resource_id: None,
                    authored_name: item.authored_name.clone(),
                    folded_name: graph.visits[index].folded_name.clone(),
                    reason: UnresolvedReason::ParseFailed {
                        message: error.to_string(),
                    },
                });
                continue;
            }
        };

        let mut children = Vec::new();
        for reference in references {
            if reference.resolution == ReferenceResolution::DynamicSubstitution {
                graph.dynamic_references.push(DynamicReference {
                    referencing_visit: index,
                    chunk_offset: reference.chunk_offset,
                    kind: reference.kind,
                    resource_id: reference.resource_id,
                    name: reference.name,
                });
                continue;
            }
            children.push(Pending {
                parent: Some(index),
                chunk_offset: Some(reference.chunk_offset),
                kind: Some(reference.kind),
                resource_id: Some(reference.resource_id),
                authored_name: reference.name,
                depth: item.depth + 1,
            });
        }
        // The stack pops from the back, so reversing keeps chunk order.
        children.reverse();
        pending.extend(children);
    }

    graph
}

struct Pending {
    parent: Option<usize>,
    chunk_offset: Option<u64>,
    kind: Option<ReferenceKind>,
    resource_id: Option<i16>,
    authored_name: String,
    depth: usize,
}

impl Pending {
    fn unresolved(&self, folded_name: String, reason: UnresolvedReason) -> UnresolvedReference {
        UnresolvedReference {
            referencing_visit: self.parent,
            chunk_offset: self.chunk_offset,
            kind: self.kind,
            resource_id: self.resource_id,
            authored_name: self.authored_name.clone(),
            folded_name,
            reason,
        }
    }
}

fn ancestor_with_name(
    visits: &[ResourceVisit],
    parent: Option<usize>,
    folded: &str,
) -> Option<usize> {
    let mut current = parent;
    while let Some(index) = current {
        let visit = visits.get(index)?;
        if visit.folded_name == folded {
            return Some(index);
        }
        current = visit.parent;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs every row of a table whatever the rows before it did, and fails
    /// once, naming every row that failed (each failing row's own assertion
    /// message is printed above that line).
    fn run_rows(rows: &[(&str, fn())]) {
        let mut failed = Vec::new();
        for &(name, row) in rows {
            if std::panic::catch_unwind(row).is_err() {
                failed.push(name);
            }
        }
        assert!(failed.is_empty(), "rows failed: {failed:?}");
    }

    use std::collections::HashMap;

    /// Builds a synthetic BWD resource containing one `INCL` chunk per name.
    fn resource(includes: &[&str]) -> Vec<u8> {
        let mut bytes = vec![b'B', b'W', b'D', 0, 0, 0, 0, 0, 0, 0, 0, 0];
        for name in includes {
            let start = bytes.len();
            bytes.resize(start + bwd::INCLUDE_CHUNK_LEN, 0);
            bytes[start..start + 4].copy_from_slice(b"INCL");
            bytes[start + 4..start + 8]
                .copy_from_slice(&(bwd::INCLUDE_CHUNK_LEN as u32).to_le_bytes());
            bytes[start + 8..start + 10].copy_from_slice(&(-1_i16).to_le_bytes());
            let field = name.as_bytes();
            assert!(field.len() < bwd::INCLUDE_NAME_LEN);
            bytes[start + 0x0a..start + 0x0a + field.len()].copy_from_slice(field);
        }
        let declared = bytes.len() as u32;
        bytes[4..8].copy_from_slice(&declared.to_le_bytes());
        let bound = if includes.is_empty() {
            0
        } else {
            bwd::INCLUDE_CHUNK_LEN as u32
        };
        bytes[8..12].copy_from_slice(&bound.to_le_bytes());
        bytes
    }

    fn provider(entries: Vec<(&str, Vec<u8>)>) -> impl FnMut(&str) -> Option<Vec<u8>> {
        let map: HashMap<String, Vec<u8>> = entries
            .into_iter()
            .map(|(name, bytes)| (fold_name(name), bytes))
            .collect();
        move |name: &str| map.get(name).cloned()
    }

    fn reopens_a_repeated_child_without_making_it_distinct() {
        let graph = build(
            "root",
            provider(vec![
                ("root", resource(&["child", "child"])),
                ("child", resource(&[])),
            ]),
        );
        assert_eq!(graph.visits.len(), 3);
        assert_eq!(graph.distinct_resources, vec!["root", "child"]);
        assert_eq!(graph.open_totals.resources, 3);
        assert_eq!(graph.distinct_totals.resources, 2);
        assert!(!graph.visits[1].repeat_open);
        assert!(graph.visits[2].repeat_open);
        assert!(graph.cycles.is_empty());
        assert!(graph.unresolved.is_empty());
        assert!(!graph.limit_reached);
    }

    /// The two conventions differ whenever a resource is opened more than once,
    /// so the builder reports them separately rather than merging them.
    #[test]
    fn separates_open_totals_from_distinct_totals() {
        let root = resource(&["child", "child"]);
        let child = resource(&["leaf"]);
        let leaf = resource(&[]);
        let root_size = root.len() as u64;
        let child_size = child.len() as u64;
        let leaf_size = leaf.len() as u64;
        let graph = build(
            "root",
            provider(vec![("root", root), ("child", child), ("leaf", leaf)]),
        );
        assert_eq!(graph.visits.len(), 5);
        assert_eq!(graph.distinct_resources, vec!["root", "child", "leaf"]);
        assert_eq!(graph.distinct_totals.resources, 3);
        assert_eq!(graph.open_totals.resources, 5);
        assert_eq!(
            graph.distinct_totals.declared_bytes,
            root_size + child_size + leaf_size
        );
        assert_eq!(
            graph.open_totals.declared_bytes,
            root_size + 2 * child_size + 2 * leaf_size
        );
        assert_eq!(graph.distinct_totals.chunks, 3);
        assert_eq!(graph.open_totals.chunks, 4);
    }

    fn terminates_on_a_direct_self_include() {
        let graph = build("root", provider(vec![("root", resource(&["root"]))]));
        assert_eq!(graph.visits.len(), 1);
        assert_eq!(graph.cycles.len(), 1);
        assert_eq!(graph.cycles[0].referencing_visit, 0);
        assert_eq!(graph.cycles[0].ancestor_visit, 0);
        assert_eq!(graph.cycles[0].folded_name, "root");
        assert_eq!(graph.cycles[0].kind, ReferenceKind::Include);
    }

    fn terminates_on_a_two_node_cycle() {
        let graph = build(
            "a",
            provider(vec![("a", resource(&["b"])), ("b", resource(&["a"]))]),
        );
        assert_eq!(graph.visits.len(), 2);
        assert_eq!(graph.distinct_resources, vec!["a", "b"]);
        assert_eq!(graph.cycles.len(), 1);
        assert_eq!(graph.cycles[0].referencing_visit, 1);
        assert_eq!(graph.cycles[0].ancestor_visit, 0);
    }

    fn folds_case_when_deciding_resource_identity() {
        let graph = build(
            "ROOT",
            provider(vec![
                ("root", resource(&["MW2_XPL1", "mw2_xpl1"])),
                ("mw2_xpl1", resource(&[])),
            ]),
        );
        assert_eq!(graph.root, "root");
        assert_eq!(graph.visits.len(), 3);
        assert_eq!(graph.distinct_resources, vec!["root", "mw2_xpl1"]);
        assert_eq!(graph.visits[1].authored_name, "MW2_XPL1");
        assert_eq!(graph.visits[2].authored_name, "mw2_xpl1");
        assert_eq!(graph.visits[1].folded_name, graph.visits[2].folded_name);
    }

    #[test]
    fn keeps_ingest_in_chunk_order() {
        let graph = build(
            "root",
            provider(vec![
                ("root", resource(&["first", "second"])),
                ("first", resource(&["nested"])),
                ("nested", resource(&[])),
                ("second", resource(&[])),
            ]),
        );
        let order: Vec<&str> = graph
            .visits
            .iter()
            .map(|visit| visit.folded_name.as_str())
            .collect();
        assert_eq!(order, vec!["root", "first", "nested", "second"]);
        assert_eq!(graph.visits[2].depth, 2);
        assert_eq!(graph.visits[2].parent, Some(1));
    }

    fn reports_a_dynamic_name_instead_of_resolving_it() {
        let graph = build("root", provider(vec![("root", resource(&["^sub"]))]));
        assert_eq!(graph.visits.len(), 1);
        assert_eq!(graph.dynamic_references.len(), 1);
        assert_eq!(graph.dynamic_references[0].name, "^sub");
        assert_eq!(graph.dynamic_references[0].referencing_visit, 0);
        assert!(graph.unresolved.is_empty());
    }

    fn reports_an_unavailable_reference_without_failing() {
        let graph = build("root", provider(vec![("root", resource(&["missing"]))]));
        assert_eq!(graph.visits.len(), 1);
        assert_eq!(graph.unresolved.len(), 1);
        assert_eq!(graph.unresolved[0].folded_name, "missing");
        assert_eq!(graph.unresolved[0].referencing_visit, Some(0));
        assert_eq!(graph.unresolved[0].reason, UnresolvedReason::NotProvided);
    }

    fn reports_an_unavailable_root_without_failing() {
        let graph = build("root", provider(vec![]));
        assert!(graph.visits.is_empty());
        assert_eq!(graph.unresolved.len(), 1);
        assert_eq!(graph.unresolved[0].referencing_visit, None);
        assert_eq!(graph.open_totals, GraphTotals::default());
    }

    fn reports_a_malformed_resource_without_failing() {
        let graph = build(
            "root",
            provider(vec![
                ("root", resource(&["broken"])),
                ("broken", vec![0, 1, 2, 3]),
            ]),
        );
        assert_eq!(graph.visits.len(), 1);
        assert!(matches!(
            graph.unresolved[0].reason,
            UnresolvedReason::ParseFailed { .. }
        ));
    }

    #[test]
    fn stops_at_the_configured_open_limit() {
        let limits = GraphLimits {
            max_open_operations: 2,
            max_depth: DEFAULT_MAX_DEPTH,
        };
        let graph = build_with_limits(
            "root",
            limits,
            provider(vec![
                ("root", resource(&["child", "child", "child"])),
                ("child", resource(&[])),
            ]),
        );
        assert_eq!(graph.visits.len(), 2);
        assert!(graph.limit_reached);
        assert_eq!(graph.unresolved.len(), 2);
        assert!(
            graph
                .unresolved
                .iter()
                .all(|entry| entry.reason == UnresolvedReason::LimitReached)
        );
    }

    fn stops_at_the_configured_depth_limit() {
        let limits = GraphLimits {
            max_open_operations: DEFAULT_MAX_OPEN_OPERATIONS,
            max_depth: 1,
        };
        let graph = build_with_limits(
            "root",
            limits,
            provider(vec![
                ("root", resource(&["child"])),
                ("child", resource(&["gchild"])),
                ("gchild", resource(&[])),
            ]),
        );
        assert_eq!(graph.visits.len(), 2);
        assert!(graph.limit_reached);
    }

    /// **The tests' audit, 2026-12-09: 9 tests folded into one table** of
    /// independent rows (the small facts of `build` over a synthetic resource). Every row runs whatever an earlier row did, and a
    /// failure names each failing row (its own assertion's message is printed
    /// above).
    #[test]
    fn small_graphs_build_as_their_rows_say() {
        run_rows(&[
            (
                "reopens_a_repeated_child_without_making_it_distinct",
                reopens_a_repeated_child_without_making_it_distinct,
            ),
            (
                "terminates_on_a_direct_self_include",
                terminates_on_a_direct_self_include,
            ),
            (
                "terminates_on_a_two_node_cycle",
                terminates_on_a_two_node_cycle,
            ),
            (
                "folds_case_when_deciding_resource_identity",
                folds_case_when_deciding_resource_identity,
            ),
            (
                "reports_a_dynamic_name_instead_of_resolving_it",
                reports_a_dynamic_name_instead_of_resolving_it,
            ),
            (
                "reports_an_unavailable_reference_without_failing",
                reports_an_unavailable_reference_without_failing,
            ),
            (
                "reports_an_unavailable_root_without_failing",
                reports_an_unavailable_root_without_failing,
            ),
            (
                "reports_a_malformed_resource_without_failing",
                reports_a_malformed_resource_without_failing,
            ),
            (
                "stops_at_the_configured_depth_limit",
                stops_at_the_configured_depth_limit,
            ),
        ]);
    }

    #[test]
    fn follows_actor_spawn_references_as_well_as_includes() {
        let mut root = vec![b'B', b'W', b'D', 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let start = root.len();
        root.resize(start + bwd::ACTOR_SPAWN_CHUNK_LEN, 0);
        root[start..start + 4].copy_from_slice(b"GPS\0");
        root[start + 4..start + 8]
            .copy_from_slice(&(bwd::ACTOR_SPAWN_CHUNK_LEN as u32).to_le_bytes());
        root[start + 0x0a..start + 0x0c].copy_from_slice(&(-1_i16).to_le_bytes());
        root[start + 0x24..start + 0x24 + 5].copy_from_slice(b"MECH1");
        let declared = root.len() as u32;
        root[4..8].copy_from_slice(&declared.to_le_bytes());
        root[8..12].copy_from_slice(&(bwd::ACTOR_SPAWN_CHUNK_LEN as u32).to_le_bytes());

        let graph = build(
            "root",
            provider(vec![("root", root), ("mech1", resource(&[]))]),
        );
        assert_eq!(graph.visits.len(), 2);
        assert_eq!(graph.visits[1].folded_name, "mech1");
        assert_eq!(graph.distinct_totals.resources, 2);
    }
}
