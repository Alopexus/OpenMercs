use super::*;
use mercs_campaign::records::{CareerRecords, Founding};

pub(super) fn register_crew(career: &mut Career) {
    for p in &career.crew {
        if let Some(id) = p.identity {
            career.records.pilot_mut(id, &p.name);
        }
    }
}

pub(super) fn founding(contract: &Contract) -> Founding {
    // Preserve authored dates as text. Do not invent a day from the year.
    let text = contract.body_text.replace("\\n", "\n").replace("\\t", "\t");
    let value = |labels: &[&str]| {
        text.lines().find_map(|line| {
            let (label, value) = line.trim().split_once(':')?;
            (labels
                .iter()
                .any(|known| label.trim().eq_ignore_ascii_case(known))
                && !value.trim().is_empty())
            .then(|| value.trim().to_owned())
        })
    };
    Founding {
        definition: contract.definition.clone(),
        year: contract.campaign_year,
        place: value(&["World", "Location", "Planet"]),
        date: value(&["Begin Date", "Date"]),
    }
}

impl Shell {
    pub fn records(&self) -> Option<&CareerRecords> {
        self.career.as_ref().map(|c| &c.records)
    }
    pub fn dispatches(&self) -> &[Dispatch] {
        self.records().map_or(&[], |r| &r.dispatches)
    }
    pub fn missions_flown(&self) -> u32 {
        self.records().map_or(0, |r| r.missions_flown)
    }
    pub fn contracts_completed(&self) -> u32 {
        self.records().map_or(0, |r| r.contracts_completed)
    }

    /// Called before ejection and cleanup can remove a Mech or its pilot.
    pub(super) fn record_flight(&mut self, returned: &MissionReturn) {
        let Some(career) = &mut self.career else {
            return;
        };
        let launched = if career.deployment.launched.is_empty() {
            &self.launched
        } else {
            &career.deployment.launched
        };
        career.records.missions_flown = career.records.missions_flown.saturating_add(1);
        for p in &career.crew {
            let Some(id) = p.identity else { continue };
            if !p.is_player && !p.assigned_mech.is_some_and(|m| launched.contains(&m)) {
                continue;
            }
            let report = returned.pilots.iter().find(|r| r.identity == id);
            let kills = report
                .and_then(|r| r.kills)
                .or_else(|| p.is_player.then(|| returned.handoff.confirmed_kills()));
            let ejected = report.and_then(|r| r.ejected).or_else(|| {
                p.is_player
                    .then_some(returned.handoff.status == PILOT_EJECTED)
            });
            let stats = career.records.pilot_mut(id, &p.name);
            stats.missions_flown = stats.missions_flown.saturating_add(1);
            if let Some(kills) = kills {
                stats.kills = stats.kills.saturating_add(kills);
                stats.kill_reports = stats.kill_reports.saturating_add(1);
            }
            if let Some(ejected) = ejected {
                stats.ejections = stats.ejections.saturating_add(u32::from(ejected));
                stats.ejection_reports = stats.ejection_reports.saturating_add(1);
            }
        }
        // Linear story success has no continuation choice or progression save.
        if career.mode == Mode::Mercenary
            && self
                .contract
                .as_ref()
                .is_some_and(|c| c.campaign_type_selector == 4)
            && returned.result.class() == OutcomeClass::Success
        {
            career.records.contracts_completed =
                career.records.contracts_completed.saturating_add(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::{deployment_tests::fixture, tests::NoSource};
    use mercs_campaign::records::PilotReport;
    use mercs_formats::campaign::{Definition, Header};

    struct Source;
    impl ResourceSource for Source {
        fn definition(&self, _: &str) -> Option<Definition> {
            Some(Definition {
                header: Some(Header {
                    campaign_year: 3044,
                    scalar_126: 0,
                    campaign_type_selector: 2,
                    scenario: "TEST".into(),
                    presentation_names: Default::default(),
                    award_a: 100,
                    award_b: 0,
                    objective_rates: [0; 3],
                    expense_period_multiplier: 1,
                }),
                ..Default::default()
            })
        }
        fn mek(&self, _: &str) -> Option<MekConfig> {
            None
        }
        fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
            None
        }
    }
    fn prepared() -> Shell {
        let mut s = fixture();
        let c = s.career.as_mut().unwrap();
        c.records.from_founding = true;
        c.records.founding = Some(founding(s.contract.as_ref().unwrap()));
        register_crew(c);
        push_dispatch(&mut c.records.dispatches, s.contract.as_ref().unwrap(), "p");
        s
    }
    fn fly(s: &mut Shell) {
        if !s.deployed() {
            s.accept_offer(&NoSource);
            assert!(matches!(s.depart(&NoSource), Effect::Saved(_)));
            s.finish_takeoff();
        }
        assert!(matches!(s.launch(), Effect::Launch(_)));
    }
    fn returned(status: u8, success: bool) -> MissionReturn {
        MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: vec![],
            damage: vec![],
            recovery: vec![],
            handoff: CareerHandoff {
                status,
                kills_first: 3,
                kills_second: 2,
            },
            result: MissionResult {
                tag: *b"MRES",
                outcome_code: if success { 2 } else { 0 },
                unknown_08: -1,
                unknown_0c: -1,
                objectives: vec![],
            },
        }
    }

    #[test]
    fn flown_pilots_record_once_before_ejection_cleanup_and_round_trip() {
        let mut s = prepared();
        s.buy_mech(0);
        let c = s.career.as_mut().unwrap();
        let mut wing = c.player().unwrap().clone();
        let id = c.allocate_identity();
        wing.identity = Some(id);
        wing.name = "Wing".into();
        wing.is_player = false;
        wing.assigned_mech = None;
        c.crew.push(wing.clone());
        let idle = c.allocate_identity();
        wing.identity = Some(idle);
        wing.name = "Not flown".into();
        c.crew.push(wing);
        let mech = c.hangar[1].identity.unwrap();
        s.assign(id, mech);
        fly(&mut s);
        let mut r = returned(PILOT_EJECTED, false);
        r.pilots.push(PilotReport {
            identity: id,
            kills: Some(2),
            ejected: Some(false),
        });
        // A duplicate report and a pilot who stayed home cannot add credit.
        r.pilots.push(PilotReport {
            identity: id,
            kills: Some(20),
            ejected: Some(true),
        });
        r.pilots.push(PilotReport {
            identity: idle,
            kills: Some(90),
            ejected: Some(true),
        });
        s.mission_returned(r.clone());
        assert_eq!(s.missions_flown(), 0);
        s.finish_cinematic();
        let history = s.records().unwrap().clone();
        assert_eq!(history.missions_flown, 1);
        let player = history.pilot(0).unwrap();
        assert_eq!(
            (player.missions_flown, player.kills, player.ejections),
            (1, 5, 1)
        );
        assert_eq!(history.pilot(id).unwrap().kills, 2);
        assert!(history.pilot(idle).is_none());
        assert!(
            s.career
                .as_ref()
                .unwrap()
                .player()
                .unwrap()
                .assigned_mech
                .is_none()
        );
        s.finish_cinematic();
        s.mission_returned(r);
        assert_eq!(s.records(), Some(&history));
        let saved = s.store.load(AUTOSAVE).unwrap();
        assert_eq!(saved.career.records, history);
        let mut loaded = Shell::new(s.store.clone());
        loaded.install(saved);
        assert_eq!(loaded.records(), Some(&history));
        loaded
            .career
            .as_mut()
            .unwrap()
            .crew
            .retain(|p| p.identity != Some(id));
        loaded.set_slot_name("after-loss");
        loaded.save_here();
        assert_eq!(
            loaded
                .store
                .load("after-loss")
                .unwrap()
                .career
                .records
                .pilot(id)
                .unwrap()
                .kills,
            2
        );
    }

    #[test]
    fn multi_mission_contract_counts_only_on_successful_completion_and_persists_dispatches() {
        let mut s = prepared();
        fly(&mut s);
        s.contract.as_mut().unwrap().campaign_type_selector = 1;
        s.contract.as_mut().unwrap().success_successors = vec!["NEXT".into()];
        s.mission_returned(returned(PILOT_ALIVE, true));
        assert_eq!((s.missions_flown(), s.contracts_completed()), (1, 0));
        s.mark_all_read();
        assert!(matches!(s.continue_from_debrief(&Source), Effect::Saved(_)));
        let saved = s.store.load(AUTOSAVE).unwrap();
        assert_eq!(saved.career.records.dispatches.len(), 2);
        assert!(saved.career.records.dispatches[0].read);
        assert!(!saved.career.records.dispatches[1].read);
        let mut s = Shell::new(s.store.clone());
        s.install(saved);
        s.screen = Screen::Bridge;
        assert_eq!(s.unread_dispatches(), 1);
        assert_eq!(s.contracts_completed(), 0);
        fly(&mut s);
        s.mission_returned(returned(PILOT_ALIVE, true));
        assert_eq!((s.missions_flown(), s.contracts_completed()), (2, 0));
        s.continue_from_debrief(&Source);
        assert_eq!((s.missions_flown(), s.contracts_completed()), (2, 1));
        let record = s.records().unwrap().clone();
        s.finish_cinematic();
        s.finish_cinematic();
        s.continue_from_debrief(&Source);
        assert_eq!(s.records(), Some(&record));
        s.select_dispatch(1);
        s.set_slot_name("all-read");
        s.save_here();
        let file = s.store.load("all-read").unwrap();
        s.install(file);
        assert_eq!(s.unread_dispatches(), 0);
        assert_eq!(s.dispatches().len(), 2);
        assert_eq!((s.missions_flown(), s.contracts_completed()), (2, 1));
    }

    #[test]
    fn failed_progression_save_does_not_append_dispatch_or_complete_contract() {
        for selector in [1, 2] {
            let mut s = prepared();
            fly(&mut s);
            s.contract.as_mut().unwrap().campaign_type_selector = selector;
            s.contract.as_mut().unwrap().success_successors = vec!["NEXT".into()];
            s.mission_returned(returned(PILOT_ALIVE, true));
            let before = s.records().unwrap().clone();
            let good = s.store.clone();
            s.store = SaveStore::new(good.path_of(AUTOSAVE));
            s.continue_from_debrief(&Source);
            assert_eq!(s.records(), Some(&before));
            assert_eq!(good.load(AUTOSAVE).unwrap().career.records, before);
            s.store = good;
            assert!(matches!(s.continue_from_debrief(&Source), Effect::Saved(_)));
            assert_eq!(s.contracts_completed(), u32::from(selector == 2));
        }
    }

    #[test]
    fn repairs_record_only_accepted_charge_and_keep_unassigned_cost_at_company_level() {
        for assigned in [false, true] {
            let mut s = prepared();
            let c = s.career.as_mut().unwrap();
            let m = &mut c.hangar[0];
            m.config.pieces.push(mercs_formats::mek::MekPiece {
                armor: 7,
                rear_armor: 0,
                internal: 3,
                critical_slots: [0; 12],
                critical_slot_count: 6,
                location_metadata: 0,
            });
            m.repair_levels = Some(lab::repair_levels(&m.config));
            m.config.pieces[0].armor = 1;
            if !assigned {
                m.assigned_crew = None;
            }
            s.screen = Screen::Repair;
            s.queue_all_repairs();
            let _ = s.repair_view(&NoSource);
            s.abandon_repairs();
            assert_eq!(s.records().unwrap().repairs_charged, 0);
            s.career.as_mut().unwrap().balance = 0;
            s.queue_all_repairs();
            s.commit_repairs(&NoSource);
            assert_eq!(s.records().unwrap().repairs_charged, 0);
            s.career.as_mut().unwrap().balance = 10_000;
            s.commit_repairs(&NoSource);
            assert_eq!(s.records().unwrap().repairs_charged, 3750);
            assert_eq!(
                s.records().unwrap().pilot(0).unwrap().repairs_charged,
                if assigned { 3750 } else { 0 }
            );
            s.repair_selected(&NoSource);
            assert_eq!(s.records().unwrap().repairs_charged, 3750);
            s.set_slot_name("repaired");
            s.save_here();
            assert_eq!(
                s.store.load("repaired").unwrap().career.records,
                *s.records().unwrap()
            );
        }
    }

    #[test]
    fn founding_uses_authored_fields_and_does_not_guess_missing_dates() {
        let mut c = super::super::tests::blank_contract();
        c.body_text = "Welcome\\n\\tWorld:\\tTest world\\nBegin Date: 3 April 3044\\n".into();
        let f = founding(&c);
        assert_eq!(f.place.as_deref(), Some("Test world"));
        assert_eq!(f.date.as_deref(), Some("3 April 3044"));
        c.body_text = "Fly on any date to any world.".into();
        assert!(founding(&c).place.is_none() && founding(&c).date.is_none());
    }

    /// **A Mech's given name stays with it** (tester feedback item 41): set
    /// in the Mech bay, it is what the bay, the bridge, the personnel screen
    /// and the lance call the Mech, with the model's own beside it; it stays
    /// through a refit's new configuration, a mission and the autosave's
    /// reload; a refusal changes nothing, and an empty name gives the
    /// designation back.
    #[test]
    fn a_renamed_mech_keeps_its_name_through_a_mission_and_a_reload() {
        let mut s = prepared();
        let mech = s.career.as_ref().unwrap().hangar[0].clone();
        let id = mech.identity.unwrap();
        let model = mech.model_name().to_owned();
        let bay = |s: &mut Shell| {
            s.screen = Screen::Hangar;
            match s.view(&NoSource) {
                View::Hangar(view) => view.owned[0].mech.clone(),
                other => panic!("the hangar built {other:?}"),
            }
        };
        let before = bay(&mut s);
        assert_eq!(
            (before.display_name.as_str(), before.model_beside()),
            (model.as_str(), None)
        );
        assert_eq!(s.rename_mech(id, "  Lucky Strike "), Effect::None);
        assert_eq!(s.mech_given_name(id), Some("Lucky Strike"));
        let line = bay(&mut s);
        assert_eq!(line.display_name, "Lucky Strike");
        assert_eq!(line.model, model);
        assert_eq!(line.model_beside(), Some(model.as_str()));
        // The bridge, the personnel screen and the lance.
        s.screen = Screen::Bridge;
        let View::Bridge(bridge) = s.view(&NoSource) else {
            panic!("the bridge")
        };
        assert_eq!(bridge.mechs[0].display_name, "Lucky Strike");
        s.screen = Screen::Personnel;
        let View::Personnel(personnel) = s.view(&NoSource) else {
            panic!("personnel")
        };
        assert!(
            personnel
                .mechs
                .iter()
                .any(|(m, name, _)| *m == Some(id) && name == "Lucky Strike")
        );
        let career = s.career.as_ref().unwrap();
        let lance = lance_line(career, career.player().unwrap(), 0);
        assert_eq!(lance.mech.as_deref(), Some("Lucky Strike"));
        assert_eq!(lance.model.as_deref(), Some(model.as_str()));
        // A refusal is a notice and changes nothing.
        assert!(s.take_notice().is_none());
        for name in ["X".repeat(25), "Caf\u{e9}".to_owned()] {
            s.rename_mech(id, &name);
            assert!(s.take_notice().is_some(), "{name:?}");
        }
        s.rename_mech(-5, "Nobody's");
        assert!(s.take_notice().is_some());
        assert_eq!(s.mech_given_name(id), Some("Lucky Strike"));
        // A refit's accept writes a new configuration; the name stays.
        s.career.as_mut().unwrap().hangar[0].config.display_name = "Refit".into();
        let refit = bay(&mut s);
        assert_eq!(
            (refit.display_name.as_str(), refit.model.as_str()),
            ("Lucky Strike", "Refit")
        );
        s.career.as_mut().unwrap().hangar[0].config.display_name = model.clone();
        // A mission, the autosave its return writes, and a reload.
        fly(&mut s);
        assert!(matches!(
            s.mission_returned(returned(PILOT_ALIVE, true)),
            Effect::Saved(_)
        ));
        assert_eq!(s.mech_given_name(id), Some("Lucky Strike"));
        let saved = s.store.load(AUTOSAVE).unwrap();
        let mut loaded = Shell::new(s.store.clone());
        loaded.install(saved);
        assert_eq!(loaded.mech_given_name(id), Some("Lucky Strike"));
        assert_eq!(bay(&mut loaded).display_name, "Lucky Strike");
        // Empty: the designation again, and nothing beside it.
        assert_eq!(loaded.rename_mech(id, "   "), Effect::None);
        assert_eq!(loaded.mech_given_name(id), None);
        let back = bay(&mut loaded);
        assert_eq!(
            (back.display_name.as_str(), back.model_beside()),
            (model.as_str(), None)
        );
    }
}
