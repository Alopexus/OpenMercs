//! Identity-based placement, independent of the deployed lance and renderer.
use super::*;

pub const BAY_CREW_PER_PAGE: usize = 2;

#[derive(Debug, Clone)]
pub struct BayOccupant {
    pub stand: usize,
    pub crew: Option<Identity>,
    pub mech: MechLine,
}

#[cfg(test)]
mod tests {
    use super::super::tests::{NoSource, bay, mech};
    use super::*;

    fn populated() -> Shell {
        let mut s = bay(100_000_000, 0);
        let c = s.career.as_mut().unwrap();
        let player = c.crew[0].clone();
        for i in 0..10 {
            let mut m = mech("same-chassis");
            m.identity = Some(100 + i);
            if i < 8 {
                if i > 0 {
                    let mut p = player.clone();
                    p.identity = Some(i);
                    p.is_player = false;
                    c.crew.push(p);
                }
                c.crew[i as usize].assigned_mech = m.identity;
                m.assigned_crew = c.crew[i as usize].identity;
            }
            c.hangar.push(m);
        }
        s
    }

    #[test]
    fn pages_cover_every_assigned_identity_and_separate_unassigned() {
        let mut s = populated();
        let before = s.career.clone();
        let mut displayed = std::collections::BTreeSet::new();
        let pages = s.bay_roster(&NoSource).page_focus;
        assert_eq!(pages.len(), 4);
        for (_, id) in pages {
            s.focus_owned_mech(id);
            let bay = s.bay_roster(&NoSource);
            assert_eq!(bay.assigned, 8);
            assert!(bay.occupants.len() <= 4);
            assert_eq!(bay.occupants[0].mech.identity, Some(100));
            for actor in bay.occupants.iter().filter(|a| a.crew.is_some()) {
                displayed.insert(actor.mech.identity.unwrap());
            }
        }
        assert_eq!(displayed, (100..108).collect());
        for id in [108, 109] {
            s.focus_owned_mech(id);
            let bay = s.bay_roster(&NoSource);
            assert_eq!(
                bay.occupants
                    .iter()
                    .find(|a| a.stand == 3)
                    .unwrap()
                    .mech
                    .identity,
                Some(id)
            );
        }
        assert_eq!(s.career, before, "browsing never transacts");
    }

    #[test]
    fn collection_reorder_reload_and_person_selection_keep_identity_placement() {
        let mut s = populated();
        s.focus_owned_mech(104);
        let placement = |s: &Shell| {
            s.bay_roster(&NoSource)
                .occupants
                .iter()
                .map(|a| (a.stand, a.crew, a.mech.identity))
                .collect::<Vec<_>>()
        };
        let expected = placement(&s);
        let c = s.career.as_mut().unwrap();
        c.hangar.reverse();
        c.crew.reverse();
        s.focus_owned_mech(104);
        assert_eq!(placement(&s), expected);
        let person = s
            .career
            .as_ref()
            .unwrap()
            .crew
            .iter()
            .position(|p| p.assigned_mech == Some(104))
            .unwrap();
        s.select_person(person);
        assert_eq!(s.bay_roster(&NoSource).selected, Some(104));
        let file = SaveFile::new(s.career.clone().unwrap(), s.ruleset, s.contract.clone());
        s.install(file);
        s.focus_owned_mech(104);
        assert_eq!(placement(&s), expected);
    }

    #[test]
    fn unseat_reassign_sale_and_empty_bay_refresh_without_duplicate_actors() {
        let mut s = populated();
        s.unassign(4);
        assert_eq!(s.bay_roster(&NoSource).unassigned, vec![104, 108, 109]);
        s.assign(4, 109);
        s.focus_owned_mech(109);
        let b = s.bay_roster(&NoSource);
        assert_eq!(
            b.occupants
                .iter()
                .filter(|a| a.mech.identity == Some(109))
                .count(),
            1
        );
        s.career
            .as_mut()
            .unwrap()
            .hangar
            .retain(|m| m.identity != Some(109));
        assert!(
            s.bay_roster(&NoSource)
                .occupants
                .iter()
                .all(|a| a.mech.identity != Some(109))
        );
        s.career.as_mut().unwrap().hangar.clear();
        assert!(s.bay_roster(&NoSource).occupants.is_empty());
    }
}

#[derive(Debug, Clone, Default)]
pub struct BayRoster {
    pub occupants: Vec<BayOccupant>,
    pub page: usize,
    pub pages: usize,
    pub assigned: usize,
    pub unassigned: Vec<Identity>,
    pub selected: Option<Identity>,
    /// One owned Mech to select for each crew page.
    pub page_focus: Vec<(usize, Identity)>,
}

impl Shell {
    pub fn bay_roster(&self, source: &impl ResourceSource) -> BayRoster {
        let Some(c) = &self.career else {
            return BayRoster::default();
        };
        let selected = c.hangar.get(self.selection.mech).and_then(|m| m.identity);
        let paired = |p: &Person| {
            p.identity.zip(p.assigned_mech).and_then(|(pid, mid)| {
                c.hangar
                    .iter()
                    .find(|m| m.identity == Some(mid) && m.assigned_crew == Some(pid))
            })
        };
        let commander = c
            .crew
            .iter()
            .filter(|p| p.is_player)
            .find_map(|p| paired(p).map(|m| (p, m)));
        let mut crew: Vec<_> = c
            .crew
            .iter()
            .filter(|p| !p.is_player)
            .map(|p| (p, paired(p)))
            .collect();
        crew.sort_by_key(|(p, _)| p.identity);
        let page = crew
            .iter()
            .position(|(_, m)| m.is_some_and(|m| m.identity == selected))
            .map_or(0, |i| i / BAY_CREW_PER_PAGE);
        let mut out = BayRoster {
            page,
            pages: crew.len().div_ceil(BAY_CREW_PER_PAGE).max(1),
            selected,
            assigned: crew.iter().filter(|(_, m)| m.is_some()).count()
                + usize::from(commander.is_some()),
            page_focus: crew
                .chunks(BAY_CREW_PER_PAGE)
                .enumerate()
                .filter_map(|(i, p)| {
                    p.iter()
                        .find_map(|(_, m)| m.and_then(|m| m.identity))
                        .map(|id| (i, id))
                })
                .collect(),
            ..Default::default()
        };
        let mut add = |stand, p: &Person, m: &Mech| {
            out.occupants.push(BayOccupant {
                stand,
                crew: p.identity,
                mech: self.mech_line(m, source),
            })
        };
        if let Some((p, m)) = commander {
            add(0, p, m);
        }
        for (i, (p, m)) in crew
            .iter()
            .skip(page * BAY_CREW_PER_PAGE)
            .take(BAY_CREW_PER_PAGE)
            .enumerate()
        {
            if let Some(m) = m {
                add(i + 1, p, m);
            }
        }
        let mut unassigned: Vec<_> = c
            .hangar
            .iter()
            .filter(|m| {
                m.identity.is_some()
                    && !c.crew.iter().any(|p| {
                        p.identity.is_some()
                            && p.identity == m.assigned_crew
                            && p.assigned_mech == m.identity
                    })
            })
            .collect();
        unassigned.sort_by_key(|m| m.identity);
        out.unassigned = unassigned.iter().filter_map(|m| m.identity).collect();
        if let Some(m) = unassigned
            .iter()
            .find(|m| m.identity == selected)
            .or(unassigned.first())
        {
            out.occupants.push(BayOccupant {
                stand: 3,
                crew: None,
                mech: self.mech_line(m, source),
            });
        }
        out
    }

    pub fn focus_owned_mech(&mut self, identity: Identity) -> Effect {
        if let Some(index) = self
            .career
            .as_ref()
            .and_then(|c| c.hangar.iter().position(|m| m.identity == Some(identity)))
        {
            self.select_mech(index)
        } else {
            Effect::None
        }
    }
}
