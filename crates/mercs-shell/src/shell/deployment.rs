use super::*;
pub use mercs_campaign::deployment::Service;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DepartureView {
    pub definition: String,
    pub lance: Vec<LanceLine>,
    pub can_depart: bool,
    /// The current date and what this departure means for it and for the
    /// other offers, as the board showed them.
    pub calendar: CalendarView,
    /// The contract's terms as the board showed them (item 25).
    pub terms: Terms,
}

impl Shell {
    pub fn can_cancel_contract(&self) -> bool {
        self.deployed()
            && !self.progression_pending()
            && !self.has_salvage()
            && self.can_save()
            && self.contract.as_ref().is_some_and(|c| {
                !c.presentation_names[5].trim().is_empty()
                    && !c.presentation_names[5].eq_ignore_ascii_case(progression::DEATH)
                    && !c
                        .failure_successors
                        .first()
                        .is_some_and(|s| s.eq_ignore_ascii_case(progression::DEATH))
            })
    }

    pub fn review_cancellation(&mut self) -> Effect {
        if !self.can_cancel_contract() {
            return self.refuse("This contract cannot be cancelled now.");
        }
        self.screen = Screen::CancelContract;
        Effect::None
    }

    /// Recovered abort route 0x10023F12. Commit before showing MLAND.
    pub fn cancel_contract(&mut self, source: &impl ResourceSource) -> Effect {
        if self.screen != Screen::CancelContract || !self.can_cancel_contract() {
            return self.refuse("Review cancellation before confirming it.");
        }
        let name = &self.contract.as_ref().unwrap().presentation_names[5];
        let mut contract = match progression::load_definition(name, source) {
            Ok(contract) => contract,
            Err(e) => return self.refuse(format!("The return contract could not load: {e}")),
        };
        let mut career = self.career.clone().unwrap();
        career.deployment.dock();
        contract.board_open = true;
        contract.last_mission_success = false;
        contract.chosen_offer = None;
        contract.offers = progression::offers(&career, &contract, source);
        push_dispatch(
            &mut career.records.dispatches,
            &contract,
            &self.player_name(),
        );
        let mut file = SaveFile::new(career, self.ruleset, Some(contract));
        file.unknown = self.unknown_save_chunks.clone();
        match self.store.save(AUTOSAVE, &file) {
            Ok(path) => {
                self.install(file);
                self.play_cinematic(Cinematic::Landing, AfterCinematic::Screen(Screen::Bridge));
                Effect::Saved(path)
            }
            Err(e) => self.refuse(format!("The cancellation was not saved: {e}")),
        }
    }

    pub fn deployed(&self) -> bool {
        self.career
            .as_ref()
            .is_some_and(|c| c.deployment.is_deployed())
    }
    pub fn progression_pending(&self) -> bool {
        self.career
            .as_ref()
            .is_some_and(|c| c.deployment.result.is_some())
    }
    pub fn service_refusal(&self, service: Service) -> Option<&'static str> {
        let c = self.career.as_ref()?;
        mercs_campaign::deployment::refusal(c.mode, &c.deployment, service)
    }
    pub(super) fn require_service(&mut self, service: Service) -> bool {
        if let Some(reason) = self.service_refusal(service) {
            self.notice = Some(reason.into());
            false
        } else {
            true
        }
    }
    pub fn tab_label(&self, tab: Tab) -> &'static str {
        match (tab, self.deployed()) {
            (Tab::Bridge, false) => "STARPORT",
            (Tab::Store, true) => "INVENTORY",
            _ => tab.label(),
        }
    }
    pub(super) fn prepare_departure(&mut self) -> Effect {
        if self.career.as_ref().is_some_and(|c| c.terminated) {
            return self.refuse("This career has ended.");
        }
        if self.lab_blocks_navigation() || self.repair_blocks_navigation() {
            return Effect::None;
        }
        let Some(contract) = &self.contract else {
            return self.refuse("No contract is open.");
        };
        if contract.mission_pending {
            return self.refuse("A mission is already under way.");
        }
        let definition = if contract.board_open {
            let Some(offer) = contract.offers.get(self.selection.offer) else {
                return self.refuse("Choose an offer.");
            };
            if !offer.launchable {
                return self.refuse(
                    offer
                        .generation_error
                        .clone()
                        .unwrap_or_else(|| "The selected contract is unavailable.".into()),
                );
            }
            offer.definition.clone()
        } else if let Some(name) = self.novice_departure() {
            name
        } else if self
            .career
            .as_ref()
            .is_some_and(|c| c.mode == Mode::Mercenary)
        {
            return self.refuse("The campaign has no next contract.");
        } else {
            contract.definition.clone()
        };
        self.departure_offer = if contract.board_open {
            contract.offers.get(self.selection.offer).cloned()
        } else {
            None
        };
        self.departure = Some(definition);
        self.screen = Screen::Departure;
        Effect::None
    }
    pub(super) fn departure_view(&self, source: &impl ResourceSource) -> DepartureView {
        let terms = match (&self.departure_offer, &self.departure) {
            (Some(offer), _) => super::terms_of_offer(offer, source),
            (None, Some(name)) => progression::load_definition(name, source)
                .map(|contract| super::terms_of(&contract, source))
                .unwrap_or_default(),
            (None, None) => Terms::default(),
        };
        DepartureView {
            terms,
            calendar: self.departure_calendar(source),
            definition: self.departure.clone().unwrap_or_default(),
            lance: self
                .career
                .as_ref()
                .map(|career| {
                    career
                        .crew
                        .iter()
                        .filter(|p| p.is_player || p.assigned_mech.is_some())
                        .enumerate()
                        .map(|(slot, person)| lance_line(career, person, slot))
                        .collect()
                })
                .unwrap_or_default(),
            can_depart: !self.deployed()
                && self.departure.is_some()
                && self.can_save()
                && !self.has_salvage(),
        }
    }
    /// What the dropship's `C016` loads in the linear mode with no board
    /// open: every entry from Starport reloads the selected successor list's
    /// first definition, so a new career's first flight is `Novice1`, never
    /// `NOVICE` itself.
    fn novice_departure(&self) -> Option<String> {
        let career = self.career.as_ref()?;
        let contract = self.contract.as_ref()?;
        if career.mode != Mode::Mercenary || contract.board_open {
            return None;
        }
        progression::novice_dropship_definition(contract).map(str::to_owned)
    }

    /// The only commitment boundary. Write the candidate before installing it;
    /// failed saving leaves the port market, phase and selected offer intact.
    /// In the linear mode it is also `C016`'s load and issue.
    pub fn depart(&mut self, source: &impl ResourceSource) -> Effect {
        if self.deployed() || self.screen != Screen::Departure {
            return self.refuse("Departure is not pending.");
        }
        if self.has_salvage() {
            return self.open_salvage(source);
        }
        if self.lab_blocks_navigation()
            || self.repair_selection.iter().any(|v| *v)
            || !self.can_save()
        {
            return self.refuse("Accept or discard pending work before departure.");
        }
        let novice = self.novice_departure();
        let (Some(career), Some(contract), Some(name)) =
            (&self.career, &self.contract, &self.departure)
        else {
            return self.refuse("Choose a contract before departure.");
        };
        let valid = if contract.board_open {
            contract.offers.get(self.selection.offer).is_some_and(|o| {
                o.launchable && o.definition == *name && self.departure_offer.as_ref() == Some(o)
            })
        } else {
            novice.as_ref().unwrap_or(&contract.definition) == name
        };
        if !valid {
            return self.refuse("The selected contract changed. Review departure again.");
        }
        let mut next = if contract.board_open {
            match progression::load_offer(&contract.offers[self.selection.offer], source) {
                Ok(c) => c,
                Err(e) => return self.refuse(format!("The contract could not load: {e}")),
            }
        } else if let Some(novice) = &novice {
            match progression::load_definition(novice, source) {
                Ok(mut c) => {
                    // The loader leaves `+0x239C` alone.
                    c.last_mission_success = contract.last_mission_success;
                    c
                }
                Err(e) => return self.refuse(format!("The contract could not load: {e}")),
            }
        } else {
            contract.clone()
        };
        next.board_open = false;
        let mut career = career.clone();
        if career.mode == Mode::Mercenary {
            progression::issue_novice(&mut career, &mut next.offered);
        }
        if career.deployment.depart(name.clone()).is_none() {
            return self.refuse("Cannot allocate another deployment.");
        }
        // Sign the deployment's time as the contract just loaded states it:
        // a generated mission's month, or the dates in its own text. A
        // career that reached here with no calendar has only its year.
        let job = if next.generated.is_some() {
            mercs_campaign::calendar::Job::Generated
        } else {
            mercs_campaign::calendar::window(&next.body_text).map_or(
                mercs_campaign::calendar::Job::Undated,
                mercs_campaign::calendar::Job::Authored,
            )
        };
        career.calendar.get_or_insert_with(|| {
            mercs_campaign::calendar::opening(next.campaign_year, &[], None)
        });
        calendar::sign(&mut career, job);
        calendar::linear_estimate(&mut career, &next.scenario);
        if self
            .contract
            .as_ref()
            .is_none_or(|c| c.definition != next.definition)
        {
            push_dispatch(&mut career.records.dispatches, &next, &self.player_name());
        }
        let mut file = SaveFile::new(career, self.ruleset, Some(next));
        file.unknown = self.unknown_save_chunks.clone();
        match self.store.save(AUTOSAVE, &file) {
            Ok(path) => {
                self.career = Some(file.career);
                self.contract = file.contract;
                self.departure = None;
                self.departure_offer = None;
                self.debrief = None;
                self.selection.bay = BayList::Owned;
                self.stock = stock::StockState::default();
                self.screen = Screen::Takeoff;
                self.notice = None;
                Effect::Saved(path)
            }
            Err(e) => self.refuse(format!("Departure was not committed: save failed: {e}")),
        }
    }
    /// Completion, skip and media failure have the same side-effect-free exit.
    pub fn finish_takeoff(&mut self) -> Effect {
        if self.screen == Screen::Takeoff && self.deployed() {
            self.screen = Screen::Bridge;
        }
        Effect::None
    }
}
