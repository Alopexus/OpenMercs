//! What a won contract hands over, as the debrief lists it and the shell
//! pays it: [`mercs_campaign::awards`], ADR 0326.
use super::*;
use mercs_campaign::awards::{self, Awards};
use mercs_campaign::career::{HANGAR_CAPACITY, Item, ItemClass};

impl Shell {
    /// What the settled contract hands over as its debrief is left; nothing
    /// with no settled win.
    pub(super) fn awards(&self, source: &impl ResourceSource) -> Awards {
        let (Some(career), Some(contract)) = (&self.career, &self.contract) else {
            return Awards::default();
        };
        awards::of(
            career,
            contract,
            career.deployment.result == Some(true),
            source,
        )
    }
}

/// An item as the list names it: the store's name, and whose make it is
/// where both sides build one.
fn named(item: &Item) -> String {
    let label = stock::item_label(item);
    let clan = item.class != ItemClass::Equipment && item.catalog_index < 35;
    if clan { format!("Clan {label}") } else { label }
}

/// The original's two headings (`0x3C3A4`, `0x3C668` in the DOS shell), a
/// line each with every kind once and its count, and a third for the Mechs
/// the bay has no berth for as it stands.
pub(super) fn lines(career: &Career, awards: &Awards) -> Vec<String> {
    let mut kinds: Vec<(&Item, usize)> = Vec::new();
    for item in &awards.items {
        match kinds
            .iter_mut()
            .find(|(k, _)| (k.class, k.catalog_index) == (item.class, item.catalog_index))
        {
            Some((_, count)) => *count += 1,
            None => kinds.push((item, 1)),
        }
    }
    let items: Vec<String> = kinds
        .iter()
        .map(|(item, count)| match item.class {
            ItemClass::Ammunition => format!("{count} t {}", named(item)),
            _ => format!("{count} x {}", named(item)),
        })
        .collect();
    let berths = HANGAR_CAPACITY.saturating_sub(career.hangar.len());
    let names: Vec<String> = awards.mechs.iter().map(|m| career.mech_name(m)).collect();
    let (stored, left) = names.split_at(berths.min(names.len()));
    let mut lines = Vec::new();
    for (heading, list) in [
        ("Salvaged weapons", &items[..]),
        ("Salvaged Mechs", stored),
        ("Left behind, the Mech bay is full", left),
    ] {
        if !list.is_empty() {
            lines.push(format!("{heading}: {}.", list.join(", ")));
        }
    }
    lines
}
