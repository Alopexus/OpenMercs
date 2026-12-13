//! Personnel presentation over the recovered, identity-based transactions.
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PersonnelFamily {
    #[default]
    Crew,
    Support,
    Company,
}
#[derive(Debug, Default)]
pub(super) struct RosterState {
    pub family: PersonnelFamily,
    pub query: String,
    pub support: usize,
    pub offered: usize,
}
impl Shell {
    pub fn toggle_support(&mut self, identity: Identity) -> Effect {
        if !self.require_service(Service::Support) {
            return Effect::None;
        }
        let Some(career) = &mut self.career else {
            return self.refuse("No career is open.");
        };
        match personnel::toggle_support(career, identity) {
            Ok(_) => Effect::None,
            Err(e) => self.refuse(e),
        }
    }

    pub fn set_crest(&mut self, crest: Option<mercs_campaign::crest::CompanyCrest>) -> Effect {
        if crest.as_ref().is_some_and(|c| !c.valid()) {
            return self.refuse("The crest has invalid pixels.");
        }
        let Some(career) = &mut self.career else {
            return self.refuse("No career is open.");
        };
        career.crest = crest;
        Effect::None
    }

    /// **A Mech's livery** (ADR 0043): its scheme and number where the player
    /// chose them. Cosmetic and free, so it applies at once rather than
    /// through the MechLab's refit; choosing the default forgets the choice.
    pub fn set_livery(
        &mut self,
        identity: Identity,
        livery: mercs_campaign::livery::Livery,
    ) -> Effect {
        if !livery.valid() {
            return self.refuse("That livery is not valid.");
        }
        let Some(career) = &mut self.career else {
            return self.refuse("No career is open.");
        };
        if mercs_campaign::livery::roster_number(career, identity).is_none() {
            return self.refuse("The company does not own that Mech.");
        }
        if livery.is_default() {
            career.liveries.remove(&identity);
        } else {
            career.liveries.insert(identity, livery);
        }
        Effect::None
    }

    /// A Mech's livery as chosen (the defaults `None`), and as worn: its
    /// scheme's name and its number. `None` for a Mech the company does not own.
    pub fn livery(
        &self,
        identity: Identity,
    ) -> Option<(mercs_campaign::livery::Livery, (String, u8))> {
        let career = self.career.as_ref()?;
        let worn = mercs_campaign::livery::worn(career, identity)?;
        Some((
            career.liveries.get(&identity).cloned().unwrap_or_default(),
            worn,
        ))
    }

    pub fn personnel_family(&mut self, family: PersonnelFamily) {
        self.roster.family = family;
        self.roster.offered = 0;
    }
    pub fn search_personnel(&mut self, query: String) {
        self.roster.query = query;
    }
    pub fn select_support(&mut self, index: usize) {
        self.roster.support = index;
    }
    pub fn select_offered_person(&mut self, index: usize) {
        self.roster.offered = index;
    }
    pub(super) fn personnel_view(&self, source: &impl ResourceSource) -> PersonnelView {
        let Some(career) = &self.career else {
            return PersonnelView::default();
        };
        let contract = self.contract.as_ref();
        let mech_name = |id: Option<Identity>| {
            id.and_then(|id| {
                career
                    .hangar
                    .iter()
                    .find(|m| m.identity == Some(id))
                    .map(|m| m.config.display_name.clone())
            })
        };
        let salary_rate = career
            .crew
            .iter()
            .filter(|p| !p.is_player)
            .map(|p| p.salary)
            .chain(career.support.iter().map(|p| p.salary))
            .fold(0i32, i32::wrapping_add);
        PersonnelView {
            history_from_founding: career.records.from_founding,
            can_hire: self.service_refusal(Service::Hire).is_none(),
            can_release: self.service_refusal(Service::Release).is_none(),
            support_toggle_available: career.roster_size_limit >= 3,
            family: self.roster.family,
            query: self.roster.query.clone(),
            selected_support: self
                .roster
                .support
                .min(career.support.len().saturating_sub(1)),
            selected_offered: self.roster.offered.min(
                contract
                    .map_or(0, |c| match self.roster.family {
                        PersonnelFamily::Crew => c.offered.crew.len(),
                        _ => c.offered.support.len(),
                    })
                    .saturating_sub(1),
            ),
            salary_rate,
            settlement_expenses: contract.map_or(0, |c| settlement::expenses(career, c)),
            deployment: self.briefing_view(source).lance,
            crew: career
                .crew
                .iter()
                .map(|p| PersonLine {
                    records: p.identity.and_then(|id| career.records.pilot(id)).cloned(),
                    support_selected: false,
                    identity: p.identity,
                    name: p.name.clone(),
                    is_player: p.is_player,
                    salary: p.salary,
                    attributes: p.attributes,
                    assigned: mech_name(p.assigned_mech),
                    biography: authored_text(&p.biography, &self.player_name()),
                })
                .collect(),
            support: career
                .support
                .iter()
                .map(|s| PersonLine {
                    records: None,
                    support_selected: s.selected,
                    identity: s.identity,
                    name: s.name.clone(),
                    is_player: false,
                    salary: s.salary,
                    attributes: s.attributes,
                    assigned: None,
                    biography: authored_text(&s.biography, &self.player_name()),
                })
                .collect(),
            offered_crew: contract
                .filter(|_| self.service_refusal(Service::Hire).is_none())
                .map(|c| {
                    c.offered
                        .crew
                        .iter()
                        .map(|p| PersonLine {
                            records: None,
                            support_selected: false,
                            identity: None,
                            name: p.name.clone(),
                            is_player: false,
                            salary: p.salary,
                            attributes: p.attributes,
                            assigned: None,
                            biography: authored_text(&p.biography, &self.player_name()),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            offered_support: contract
                .filter(|_| self.service_refusal(Service::Hire).is_none())
                .map(|c| {
                    c.offered
                        .support
                        .iter()
                        .map(|s| PersonLine {
                            records: None,
                            support_selected: s.selected,
                            identity: None,
                            name: s.name.clone(),
                            is_player: false,
                            salary: s.salary,
                            attributes: s.attributes,
                            assigned: None,
                            biography: authored_text(&s.biography, &self.player_name()),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            mechs: career
                .hangar
                .iter()
                .map(|m| (m.identity, m.config.display_name.clone(), m.assigned_crew))
                .collect(),
            selected_person: self
                .selection
                .person
                .min(career.crew.len().saturating_sub(1)),
            selected_mech: self.selection.mech,
            crew_capacity: mercs_campaign::career::CREW_CAPACITY,
            support_capacity: mercs_campaign::career::SUPPORT_CAPACITY,
        }
    }
}

#[cfg(test)]
mod livery_tests {
    use super::super::tests::{bay, mech};
    use super::*;
    use mercs_campaign::livery::Livery;

    /// **A livery is set, worn and forgotten**, and refused for a Mech the
    /// company does not own or a name no scheme could have.
    #[test]
    fn a_livery_is_set_worn_and_forgotten() {
        let mut shell = bay(100_000_000, 0);
        let career = shell.career.as_mut().unwrap();
        let mut owned = mech("cmd00std");
        let identity = career.allocate_identity();
        owned.identity = Some(identity);
        career.hangar.push(owned);
        let (chosen, worn) = shell.livery(identity).unwrap();
        assert_eq!(chosen, Livery::default());
        assert_eq!(worn, ("roughriders".to_owned(), 1));
        let choice = Livery {
            scheme: Some("winter".into()),
            number: Some(12),
            visor: Some("gold".into()),
        };
        assert_eq!(shell.set_livery(identity, choice.clone()), Effect::None);
        assert_eq!(
            shell.livery(identity).unwrap(),
            (choice, ("winter".to_owned(), 12))
        );
        shell.set_livery(identity, Livery::default());
        assert!(shell.career.as_ref().unwrap().liveries.is_empty());
        // A refusal is the next view's notice, and changes nothing.
        assert!(shell.take_notice().is_none());
        shell.set_livery(-5, Livery::default());
        assert!(shell.take_notice().is_some());
        let bad = Livery {
            scheme: Some("Winter!".into()),
            ..Livery::default()
        };
        shell.set_livery(identity, bad);
        assert!(shell.take_notice().is_some());
        assert!(shell.career.as_ref().unwrap().liveries.is_empty());
    }
}
