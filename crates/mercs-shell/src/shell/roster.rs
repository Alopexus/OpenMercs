//! Personnel presentation over the recovered, identity-based transactions.
use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PersonnelFamily {
    #[default]
    Crew,
    Support,
    Company,
}
/// A biography as the roster shows it: proofread by its archive resource
/// (item 18), then flattened. The record keeps its text as read.
fn shown_biography(resource: Option<&str>, biography: &str, player: &str) -> String {
    match resource {
        Some(resource) => authored_text(
            &proofread::correct(resource, Field::Biography, biography),
            player,
        ),
        None => authored_text(biography, player),
    }
}

#[derive(Debug, Default)]
pub(super) struct RosterState {
    pub family: PersonnelFamily,
    pub query: String,
    pub support: usize,
    pub offered: usize,
    /// The offered person picked has been hired: the one who took the row
    /// is not picked until the player picks them.
    pub hired: bool,
}
impl RosterState {
    /// Mark the offered person at `index`.
    pub(super) fn offer(&mut self, index: usize) {
        self.offered = index;
        self.hired = false;
    }
}
impl Shell {
    /// **Mend personnel text an earlier build saved with its marks lost**
    /// (item 18): a hired pilot's or an offered one's name, lines and
    /// biography, where the record still names its archive resource and the
    /// archive's field is the saved one with its Windows-1252 marks
    /// restored ([`authored::mend_lossy`]). A record with no resource, a
    /// field that does not match and a name the player typed are left
    /// alone. A career with nothing lost reads nothing, and mended text has
    /// nothing left to mend. Returns how many fields were mended.
    pub fn mend_archive_text(&mut self, source: &impl ResourceSource) -> usize {
        fn mend(field: &mut String, right: &str) -> usize {
            match authored::mend_lossy(field, right) {
                Some(mended) => {
                    *field = mended;
                    1
                }
                None => 0,
            }
        }
        const LOST: char = '\u{FFFD}';
        let mut mended = 0;
        let offered = self.contract.as_mut().map(|c| &mut c.offered);
        let (offered_crew, offered_support) = match offered {
            Some(offered) => (&mut offered.crew[..], &mut offered.support[..]),
            None => (&mut [][..], &mut [][..]),
        };
        let (crew, support) = match &mut self.career {
            Some(career) => (&mut career.crew[..], &mut career.support[..]),
            None => (&mut [][..], &mut [][..]),
        };
        for person in crew.iter_mut().chain(offered_crew) {
            let lost = [
                &person.name,
                &person.text_a,
                &person.text_b,
                &person.biography,
            ]
            .iter()
            .any(|field| field.contains(LOST));
            if !lost {
                continue;
            }
            let Some(right) = person.resource.as_deref().and_then(|r| source.person(r)) else {
                continue;
            };
            mended += mend(&mut person.name, &right.name)
                + mend(&mut person.text_a, &right.text_a)
                + mend(&mut person.text_b, &right.text_b)
                + mend(&mut person.biography, &right.biography);
        }
        for record in support.iter_mut().chain(offered_support) {
            let lost = [&record.name, &record.text, &record.biography]
                .iter()
                .any(|field| field.contains(LOST));
            if !lost {
                continue;
            }
            let Some(right) = record.resource.as_deref().and_then(|r| source.person(r)) else {
                continue;
            };
            mended += mend(&mut record.name, &right.name)
                + mend(&mut record.text, &right.text_a)
                + mend(&mut record.biography, &right.biography);
        }
        mended
    }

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

    /// **Give an owned Mech a name** (tester feedback item 41, ADR 0290):
    /// the Mech bay's RENAME. Like a livery it costs nothing and applies at
    /// once, and the name stays with the Mech through a repair, a refit, a
    /// lance, a mission and a save, because its identity does. An empty
    /// name gives the designation back. A refusal is the next view's
    /// notice and changes nothing.
    pub fn rename_mech(&mut self, identity: Identity, name: &str) -> Effect {
        use mercs_campaign::career::{MECH_NAME_LIMIT, RenameRefusal};
        let Some(career) = &mut self.career else {
            return self.refuse("No career is open.");
        };
        match career.rename_mech(identity, name) {
            Ok(()) => Effect::None,
            Err(RenameRefusal::NoSuchMech) => self.refuse("The company does not own that Mech."),
            Err(RenameRefusal::TooLong) => self.refuse(format!(
                "A Mech's name takes {MECH_NAME_LIMIT} characters at most."
            )),
            Err(RenameRefusal::Glyph(_)) => {
                self.refuse("A Mech's name takes letters, figures, spaces and the keys' marks.")
            }
        }
    }

    /// The name the player gave an owned Mech, if any: what the Mech bay's
    /// name field starts from.
    #[must_use]
    pub fn mech_given_name(&self, identity: Identity) -> Option<&str> {
        self.career.as_ref()?.given_name(Some(identity))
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
        self.roster.offer(0);
    }
    pub fn search_personnel(&mut self, query: String) {
        self.roster.query = query;
    }
    pub fn select_support(&mut self, index: usize) {
        self.roster.support = index;
    }
    pub fn select_offered_person(&mut self, index: usize) {
        self.roster.offer(index);
    }

    /// **What becomes of the company's aerotech pilot on the next mission**
    /// (`RULE` 149), said before the launch: the original left him behind
    /// without a word.
    pub(super) fn aerotech_line(&self, source: &impl ResourceSource) -> String {
        use mercs_campaign::ruleset::{HiredConduct, HiredFighter};
        let (Some(career), Some(contract)) = (&self.career, &self.contract) else {
            return String::new();
        };
        if self.ruleset.rules.hired_fighter != HiredFighter::Flown {
            return "Support pilots do not fly under these rules.".into();
        }
        if !self.deployed() {
            return format!(
                "An aerotech flies on missions that allow {} starmates or more, and on generated contracts.",
                hired_aerotech::STARMATES
            );
        }
        let allowed = hired_aerotech::starmates(contract, source);
        let pilot = career.support.first();
        let name = pilot.map_or("An aerotech", |p| p.name.as_str());
        if allowed < hired_aerotech::STARMATES {
            let limit = match allowed {
                i32::MIN..=0 => "no starmates".to_owned(),
                1 => "one starmate".to_owned(),
                n => format!("{n} starmates"),
            };
            return format!(
                "This mission allows {limit}: {name} stays behind, and no support salary is charged for it."
            );
        }
        match pilot {
            Some(p)
                if p.selected
                    && matches!(
                        self.ruleset.rules.hired_conduct,
                        HiredConduct::Defends | HiredConduct::Evades
                    ) =>
            {
                format!(
                    "{name} flies this mission: until you send him he answers only aircraft and DropShips."
                )
            }
            Some(p) if p.selected => {
                format!("{name} flies this mission and holds his fire until you send him.")
            }
            Some(_) => format!("{name} is not selected and stays behind."),
            None => "An aerotech may fly this mission.".into(),
        }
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
                    .map(|m| career.mech_name(m))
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
            support_line: self.aerotech_line(source),
            support_flies: self.deployed()
                && career.support.first().is_some_and(|p| p.selected)
                && contract.is_some_and(|contract| {
                    hired_aerotech::seat(&self.ruleset.rules, career, contract, source).is_some()
                }),
            family: self.roster.family,
            query: self.roster.query.clone(),
            selected_support: self
                .roster
                .support
                .min(career.support.len().saturating_sub(1)),
            selected_offered: (!self.roster.hired).then(|| {
                self.roster.offered.min(
                    contract
                        .map_or(0, |c| match self.roster.family {
                            PersonnelFamily::Crew => c.offered.crew.len(),
                            _ => c.offered.support.len(),
                        })
                        .saturating_sub(1),
                )
            }),
            salary_rate,
            settlement_expenses: contract.map_or(0, |c| {
                let barred =
                    self.deployed() && hired_aerotech::barred(&self.ruleset.rules, c, source);
                hired_aerotech::expenses(career, c, barred)
            }),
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
                    biography: shown_biography(
                        p.resource.as_deref(),
                        &p.biography,
                        &self.player_name(),
                    ),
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
                    biography: shown_biography(
                        s.resource.as_deref(),
                        &s.biography,
                        &self.player_name(),
                    ),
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
                            biography: shown_biography(
                                p.resource.as_deref(),
                                &p.biography,
                                &self.player_name(),
                            ),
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
                            biography: shown_biography(
                                s.resource.as_deref(),
                                &s.biography,
                                &self.player_name(),
                            ),
                        })
                        .collect()
                })
                .unwrap_or_default(),
            mechs: career
                .hangar
                .iter()
                .map(|m| (m.identity, career.mech_name(m), m.assigned_crew))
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
    use super::super::tests::{NoSource, bay, mech};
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

    /// The archive as it reads now, for one pilot.
    struct Fulton;
    const BIOGRAPHY: &[u8] =
        b"Career History:  Christian\x92s combat experience is limited to a single battle. Why?";
    impl ResourceSource for Fulton {
        fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
            None
        }
        fn mek(&self, _: &str) -> Option<MekConfig> {
            None
        }
        fn person(&self, name: &str) -> Option<progression::AuthoredPerson> {
            name.eq_ignore_ascii_case("PILOT32")
                .then(|| progression::AuthoredPerson {
                    family: progression::Family::Crew,
                    name: "Christian Fulton".into(),
                    attributes: [0; 8],
                    salary: 0,
                    text_a: "Tusk".into(),
                    text_b: String::new(),
                    biography: authored::decode(BIOGRAPHY),
                })
        }
    }

    /// A biography saved by the build that read it as UTF-8 is mended from
    /// the archive, on the roster and in the hiring hall, once; nothing
    /// else is touched.
    #[test]
    fn a_biography_saved_with_its_apostrophes_lost_is_mended_from_the_archive() {
        let lossy = String::from_utf8_lossy(BIOGRAPHY).into_owned();
        assert!(lossy.contains("Christian\u{FFFD}s"));
        let person = |resource: Option<&str>, name: &str, biography: &str| Person {
            resource: resource.map(str::to_owned),
            name: name.into(),
            identity: None,
            assigned_mech: None,
            attributes: [0; 8],
            salary: 0,
            text_a: String::new(),
            text_b: String::new(),
            biography: biography.into(),
            is_player: false,
        };
        let mut shell = bay(1_000_000, 0);
        let career = shell.career.as_mut().unwrap();
        career
            .crew
            .push(person(Some("pilot32"), "Christian Fulton", &lossy));
        // The same pilot from another edition, whose text differs.
        career.crew.push(person(
            Some("pilot32"),
            "Christian Fulton",
            "Christian\u{FFFD}s other life.",
        ));
        // A pilot with no archive record, and a typed name with a real
        // question mark and a lost character of its own.
        career.crew.push(person(None, "Who? Me\u{FFFD}", &lossy));
        shell.contract.as_mut().unwrap().offered.crew.push(person(
            Some("PILOT32"),
            "Christian Fulton",
            &lossy,
        ));
        let before = shell.career.clone().unwrap();
        assert_eq!(shell.mend_archive_text(&Fulton), 2);
        let career = shell.career.as_ref().unwrap();
        let hired = &career.crew[career.crew.len() - 3];
        assert_eq!(
            hired.biography,
            "Career History:  Christian’s combat experience is limited to a single battle. Why?"
        );
        assert_eq!(
            career.crew[career.crew.len() - 2],
            before.crew[before.crew.len() - 2]
        );
        assert_eq!(
            career.crew[career.crew.len() - 1],
            before.crew[before.crew.len() - 1]
        );
        assert_eq!(career.balance, before.balance);
        let offered = &shell.contract.as_ref().unwrap().offered.crew;
        assert!(offered.last().unwrap().biography.contains("Christian’s"));
        // The roster shows it, and a typed apostrophe finds it.
        let View::Personnel(view) = ({
            shell.screen = Screen::Personnel;
            shell.view(&Fulton)
        }) else {
            panic!("not the roster");
        };
        let line = view
            .crew
            .iter()
            .find(|line| {
                line.biography
                    .contains("Christian’s combat experience is limited to")
            })
            .expect("the mended biography on the roster");
        assert!(
            authored::search_key(&line.biography)
                .contains(&authored::search_key("christian's combat"))
        );
        // A second pass, and a pass with no archive, change nothing.
        let mended = (shell.career.clone(), shell.contract.clone());
        assert_eq!(shell.mend_archive_text(&Fulton), 0);
        assert_eq!(shell.mend_archive_text(&NoSource), 0);
        assert_eq!((shell.career.clone(), shell.contract.clone()), mended);
    }
}
