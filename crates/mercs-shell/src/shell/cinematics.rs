//! Recovered event movies: docs/behavior/campaign-cinematics.md.
use super::*;

pub const PILOT_ALIVE: u8 = 1;
pub const PILOT_EJECTED: u8 = 2;
pub const PILOT_DEAD: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cinematic {
    Ejection,
    Death,
    Landing,
    Arrival,
    StoryComplete,
    ReplacementPoverty,
    Insolvency,
    /// The credits roll: no film of the archive's, the client draws it.
    Credits,
}

impl Cinematic {
    /// The archive's film, or `None` for the credits, which are drawn.
    pub fn resource(self) -> Option<&'static str> {
        Some(match self {
            Self::Ejection => "MEJECT",
            Self::Death => "MDEATH",
            Self::Landing => "MLAND",
            Self::Arrival => "MLAND2",
            Self::StoryComplete => "MEND",
            Self::Insolvency | Self::ReplacementPoverty => "MPOORW",
            Self::Credits => return None,
        })
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Ejection => "PILOT RECOVERED",
            Self::Death => "PILOT LOST",
            Self::Landing => "RETURN TO STARPORT",
            Self::Arrival => "ARRIVAL AT STARPORT",
            Self::StoryComplete => "STORY COMPLETE",
            Self::Insolvency | Self::ReplacementPoverty => "UNIT DISBANDED",
            Self::Credits => "CREDITS",
        }
    }
}

/// **Whether the story's last contract (selector 4) ends the story here**:
/// `MEND` and the C03A choice of continued play or retirement. Only before
/// free play. A free-play board offers `lut1cam1` as named scenario 9 (ADR
/// 0297), whose chain ends in `LUT4CAM1`; there it settles like any contract
/// that ends on the board, won or lost (the owner, 20 December 2026: "No
/// ending in free play"). The Commander's death and insolvency end a career
/// in free play as anywhere: they are tested before this.
pub(super) fn ends_the_story(career: &Career, contract: &Contract) -> bool {
    contract.campaign_type_selector == 4 && !career.free_play_unlocked
}

/// **Whether the credits follow the film a finished career ends on** (ADR
/// 0339): its story is over. That is the story's last contract, won or lost;
/// the linear mode's end; or a retirement from free play, which only a story
/// that is over opens. A defeat on any other contract is no story's end.
fn credits_follow(career: &Career, contract: &Contract) -> bool {
    career.mode == Mode::Mercenary
        || contract.campaign_type_selector == 4
        || (career.free_play_unlocked && ending::loss(career, contract).is_none())
}

/// A free-play `LUT4CAM1`: the debrief's continuation opens the board.
pub(super) fn free_play_story_end(career: &Career, contract: &Contract) -> bool {
    contract.campaign_type_selector == 4 && career.free_play_unlocked
}

#[derive(Debug)]
pub(super) enum AfterCinematic {
    Debrief(Box<MissionReturn>),
    Screen(Screen),
    EndSession,
    /// The story is over: the credits, then the session's end.
    CreditsThenEndSession,
}

#[derive(Debug)]
pub(super) struct PendingCinematic {
    pub movie: Cinematic,
    pub after: AfterCinematic,
}

impl Shell {
    pub fn cinematic(&self) -> Option<Cinematic> {
        (self.screen == Screen::Cinematic)
            .then(|| self.cinematic.as_ref().map(|c| c.movie))
            .flatten()
    }

    pub(super) fn play_cinematic(&mut self, movie: Cinematic, after: AfterCinematic) {
        self.cinematic = Some(PendingCinematic { movie, after });
        self.screen = Screen::Cinematic;
    }

    /// Natural completion, skip and unavailable media share this one-shot exit.
    pub fn finish_cinematic(&mut self) -> Effect {
        if self.screen != Screen::Cinematic {
            return Effect::None;
        }
        let Some(pending) = self.cinematic.take() else {
            return Effect::None;
        };
        match pending.after {
            AfterCinematic::Debrief(returned) => self.settle_mission_return(*returned),
            AfterCinematic::Screen(screen) => {
                self.screen = screen;
                if screen == Screen::Bridge {
                    self.check_replacement_mech();
                }
                Effect::None
            }
            AfterCinematic::CreditsThenEndSession => {
                self.play_cinematic(Cinematic::Credits, AfterCinematic::EndSession);
                Effect::None
            }
            AfterCinematic::EndSession => {
                // No fatal-result autosave. The player can reload their last save.
                let ruleset = self.ruleset;
                *self = Self::new(self.store.clone());
                self.ruleset = ruleset;
                Effect::None
            }
        }
    }

    /// Starport entry and completed sales, not a balance-only bankruptcy test.
    pub(super) fn check_replacement_mech(&mut self) {
        if self.cinematic.is_some() || self.deployed() {
            return;
        }
        if let (Some(career), Some(contract)) = (&self.career, &self.contract)
            && career.mode == Mode::MercenaryCommander
            && !career.terminated
            && !mercs_campaign::ending::can_afford_replacement(career, contract)
        {
            self.play_cinematic(Cinematic::ReplacementPoverty, AfterCinematic::EndSession);
        }
    }

    /// **Whether aborting the mission under way goes back to before it**
    /// (ADR 0327): a Commander's, whose failure would end the career, outside
    /// Classic. Free play's last contract ends on the board either way, so
    /// its abort is a failure as any other's.
    #[must_use]
    pub fn abort_flies_again(&self) -> bool {
        let (Some(career), Some(contract)) = (&self.career, &self.contract) else {
            return false;
        };
        career.mode == Mode::MercenaryCommander
            && ending::abort_flies_again(self.ruleset.rules.preset())
            && ending::failure_is_the_end(contract)
            && !free_play_story_end(career, contract)
    }

    /// The aborted attempt is not recorded: the contract waits aboard the
    /// DropShip as it did before the launch, and the autosave holds that.
    pub(super) fn back_before_the_mission(&mut self) -> Effect {
        self.aerotech_barred = false;
        self.launched.clear();
        if let Some(career) = &mut self.career {
            career.deployment.launched.clear();
        }
        if let Some(contract) = &mut self.contract {
            contract.mission_pending = false;
        }
        self.screen = Screen::Bridge;
        match self.write_slot(AUTOSAVE) {
            Ok(path) => {
                self.notice = Some("Mission aborted: it can be flown again.".into());
                Effect::Saved(path)
            }
            Err(notice) => self.refuse(notice),
        }
    }

    /// Whether a debrief with `success` ends the career in a defeat that has
    /// its own ending (ADR 0327): a Commander's last chance lost, outside
    /// Classic and not in free play's last battle, which ends on the board.
    pub(super) fn ends_in_defeat(
        &self,
        career: &Career,
        contract: &Contract,
        success: bool,
    ) -> bool {
        !success
            && career.mode == Mode::MercenaryCommander
            && ending::defeat_has_its_own_ending(self.ruleset.rules.preset())
            && ending::defeat_is_the_end(contract)
            && !free_play_story_end(career, contract)
    }

    /// The defeat this career ended in, and how it was lost; `None` for a
    /// retirement, and under Classic.
    #[must_use]
    pub(super) fn defeat(&self) -> Option<(ending::Defeat, ending::Loss)> {
        let (career, contract) = (self.career.as_ref()?, self.contract.as_ref()?);
        if !ending::defeat_has_its_own_ending(self.ruleset.rules.preset()) {
            return None;
        }
        let loss = ending::loss(career, contract)?;
        Some((ending::defeat_of(&contract.definition), loss))
    }

    /// The film the ending plays: a defeat's outside Classic, else the one
    /// the company's worth picks.
    #[must_use]
    pub fn ending_film(&self) -> Option<&'static str> {
        let career = self.career.as_ref()?;
        if let Some((defeat, _)) = self.defeat() {
            return Some(defeat.film);
        }
        let year = self.contract.as_ref().map_or(3050, |c| c.campaign_year);
        Some(ending::resource(career, year))
    }

    /// Whether the credits come next on the ending's page, its film gone.
    #[must_use]
    pub fn credits_due(&self) -> bool {
        self.screen == Screen::Ending
            && !self.credits_rolled
            && match (&self.career, &self.contract) {
                (Some(career), Some(contract)) => credits_follow(career, contract),
                _ => false,
            }
    }

    /// Whether the credits now rolling give way to the ending's page, whose
    /// film has played.
    #[must_use]
    pub fn credits_lead_to_the_ending(&self) -> bool {
        self.cinematic.as_ref().is_some_and(|pending| {
            pending.movie == Cinematic::Credits
                && matches!(pending.after, AfterCinematic::Screen(Screen::Ending))
        })
    }

    /// The ending's film has played, was skipped or could not open: the
    /// credits, once, where they are due, then the ending's page.
    pub fn ending_film_over(&mut self) {
        self.roll_the_endings_credits(Screen::Ending);
    }

    /// The credits due on the ending, on the way to `then`; whether they were.
    pub(super) fn roll_the_endings_credits(&mut self, then: Screen) -> bool {
        let due = self.credits_due();
        if due {
            self.credits_rolled = true;
            self.play_cinematic(Cinematic::Credits, AfterCinematic::Screen(then));
        }
        due
    }

    pub(super) fn story_completion_pending(&self) -> bool {
        self.progression_pending()
            && match (&self.career, &self.contract) {
                (Some(career), Some(contract)) => {
                    career.mode == Mode::MercenaryCommander && ends_the_story(career, contract)
                }
                _ => false,
            }
    }

    /// Commit the C03A choice before leaving the completed story.
    pub fn finish_story(&mut self, continue_playing: bool, source: &impl ResourceSource) -> Effect {
        if self.screen != Screen::StoryComplete || !self.story_completion_pending() {
            return self.refuse("There is no completed story awaiting a choice.");
        }
        let mut career = self.career.clone().unwrap();
        let mut contract = self.contract.clone().unwrap();
        if career.deployment.result == Some(true) {
            career.records.contracts_completed =
                career.records.contracts_completed.saturating_add(1);
        }
        calendar::complete(&mut career);
        career.deployment.dock();
        career.terminated = !continue_playing;
        if continue_playing {
            career.free_play_unlocked = true;
            contract.board_open = true;
            contract.chosen_offer = None;
            contract.offers = progression::offers(&career, &contract, source);
        }
        let mut file = SaveFile::new(career, self.ruleset, Some(contract));
        file.unknown = self.unknown_save_chunks.clone();
        match self.store.save(AUTOSAVE, &file) {
            Ok(path) => {
                self.install(file);
                if continue_playing {
                    // The credits before he is back in the game (ADR 0339);
                    // the Bridge then asks whether he can afford a Mech.
                    self.play_cinematic(Cinematic::Credits, AfterCinematic::Screen(Screen::Bridge));
                } else {
                    self.screen = Screen::Ending;
                }
                Effect::Saved(path)
            }
            Err(e) => self.refuse(format!("The story choice was not saved: {e}")),
        }
    }

    pub(super) fn remove_ejected_mech(&mut self) -> Option<(Identity, String)> {
        let career = self.career.as_mut()?;
        let contract = self.contract.as_ref()?;
        if career.mode != Mode::MercenaryCommander
            || ["SIG2SCN1", "SIG4SCN1", "OUT3SCN1", "MCC4SCN1"]
                .iter()
                .any(|name| contract.scenario.eq_ignore_ascii_case(name))
        {
            return None;
        }
        let player = career.crew.iter_mut().find(|p| p.is_player)?;
        let id = player.assigned_mech.take()?;
        let index = career.hangar.iter().position(|m| m.identity == Some(id))?;
        let name = career.mech_name(&career.hangar[index]);
        career.hangar.remove(index);
        Some((id, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shell::{deployment_tests::fixture, tests::NoSource};

    struct Source;
    impl ResourceSource for Source {
        fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
            Some(mercs_formats::campaign::Definition {
                header: Some(mercs_formats::campaign::Header {
                    campaign_year: 3050,
                    scalar_126: 0,
                    campaign_type_selector: 2,
                    scenario: "TEST".into(),
                    presentation_names: Default::default(),
                    award_a: 100_000_000,
                    award_b: 0,
                    objective_rates: [0; 3],
                    expense_period_multiplier: 1,
                }),
                ..Default::default()
            })
        }
        fn mek(&self, _: &str) -> Option<mercs_formats::mek::MekConfig> {
            None
        }
        fn person(&self, _: &str) -> Option<progression::AuthoredPerson> {
            None
        }
    }

    #[test]
    fn arrival_is_commander_only_and_a_loaded_save_never_replays_it() {
        for mode in [Mode::MercenaryCommander, Mode::Mercenary] {
            let mut s = fixture();
            s.form.unit_name = "Arrival".into();
            s.form.player_name = "Pilot".into();
            s.form.mode = mode;
            assert!(matches!(s.found_company(&Source), Effect::Saved(_)));
            assert_eq!(
                s.cinematic(),
                (mode == Mode::MercenaryCommander).then_some(Cinematic::Arrival)
            );
            let saved = s.store.load("Arrival").unwrap();
            s.finish_cinematic();
            assert_eq!(s.screen, Screen::Bridge);
            let before = s.career.clone();
            s.finish_cinematic();
            assert_eq!(s.career, before);
            s.install(saved);
            assert!(s.cinematic().is_none());
        }
    }

    #[test]
    fn story_completion_offers_real_continued_play_and_retirement_without_settling_twice() {
        for success in [false, true] {
            for continue_playing in [false, true] {
                let mut s = flying(Mode::MercenaryCommander);
                s.contract.as_mut().unwrap().campaign_type_selector = 4;
                s.mission_returned(returned(PILOT_ALIVE, if success { 2 } else { 0 }));
                let settled = s.career.clone().unwrap();
                let saved = std::fs::read(s.store.path_of(AUTOSAVE)).unwrap();
                s.continue_from_debrief(&Source);
                assert_eq!(s.cinematic(), Some(Cinematic::StoryComplete));
                s.finish_cinematic();
                assert_eq!(s.screen, Screen::StoryComplete);
                assert_eq!(std::fs::read(s.store.path_of(AUTOSAVE)).unwrap(), saved);
                assert!(matches!(
                    s.finish_story(continue_playing, &Source),
                    Effect::Saved(_)
                ));
                // The credits, once, before he is back in the game; after
                // the ending's film where he retires.
                if continue_playing {
                    assert_eq!(s.cinematic(), Some(Cinematic::Credits));
                    s.finish_cinematic();
                }
                let committed = s.career.clone().unwrap();
                assert_eq!(committed.balance, settled.balance);
                assert_eq!(committed.hangar, settled.hangar);
                assert_eq!(
                    committed.named_scenario_completion,
                    settled.named_scenario_completion
                );
                assert_eq!(committed.terminated, !continue_playing);
                assert_eq!(committed.free_play_unlocked, continue_playing);
                assert!(!s.deployed() && !s.progression_pending());
                assert_eq!(s.missions_flown(), 1);
                let saved = s.store.load(AUTOSAVE).unwrap();
                assert_eq!(saved.career, committed);
                s.finish_cinematic();
                s.finish_story(!continue_playing, &Source);
                assert_eq!(s.career.as_ref().unwrap(), &committed);
                if continue_playing {
                    assert_eq!(s.screen, Screen::Bridge);
                    assert!(s.contract.as_ref().unwrap().board_open);
                    assert!(s.contract.as_ref().unwrap().offers[0].launchable);
                    s.select_offer(0);
                    s.accept_offer(&Source);
                    assert!(matches!(s.depart(&Source), Effect::Saved(_)));
                    s.finish_takeoff();
                    assert!(matches!(s.launch(), Effect::Launch(_)));
                } else {
                    assert_eq!(s.screen, Screen::Ending);
                }
            }
        }
    }

    /// A free-play `LUT4CAM1` (selector 4) settles like any contract that
    /// ends on the board, won or lost: no `MEND`, no C03A choice, the
    /// Landing and the board, the career not ended. The Commander's death
    /// still ends the session.
    #[test]
    fn a_free_play_story_end_settles_on_the_board_and_death_still_ends_it() {
        for outcome in [0, 2] {
            let mut s = flying(Mode::MercenaryCommander);
            s.career.as_mut().unwrap().free_play_unlocked = true;
            s.contract.as_mut().unwrap().campaign_type_selector = 4;
            s.contract.as_mut().unwrap().failure_successors = vec!["DEATH".into()];
            s.mission_returned(returned(PILOT_ALIVE, outcome));
            let settled = s.career.clone().unwrap();
            assert!(!s.story_completion_pending());
            s.screen = Screen::Bridge;
            s.back();
            assert_ne!(s.screen, Screen::StoryComplete);
            assert!(matches!(s.continue_from_debrief(&Source), Effect::Saved(_)));
            assert_eq!(s.cinematic(), Some(Cinematic::Landing), "outcome {outcome}");
            s.finish_cinematic();
            assert_eq!(s.screen, Screen::Bridge);
            let career = s.career.clone().unwrap();
            assert!(!career.terminated && career.free_play_unlocked);
            assert_eq!(career.balance, settled.balance);
            assert_eq!(
                career.records.contracts_completed,
                settled.records.contracts_completed + u32::from(outcome == 2)
            );
            assert!(s.contract.as_ref().unwrap().board_open && !s.deployed());
            assert!(!matches!(s.finish_story(false, &Source), Effect::Saved(_)));
            assert!(!s.career.as_ref().unwrap().terminated);
            assert_eq!(s.store.load(AUTOSAVE).unwrap().career, career);
        }
        let mut s = flying(Mode::MercenaryCommander);
        s.career.as_mut().unwrap().free_play_unlocked = true;
        s.contract.as_mut().unwrap().campaign_type_selector = 4;
        s.mission_returned(returned(PILOT_DEAD, 2));
        assert_eq!(s.cinematic(), Some(Cinematic::Death));
        s.finish_cinematic();
        assert_eq!(s.screen, Screen::Title);
        assert!(s.career.is_none());
    }

    #[test]
    fn linear_story_requires_success_and_ends_the_session() {
        for success in [false, true] {
            let mut s = flying(Mode::Mercenary);
            s.contract.as_mut().unwrap().campaign_type_selector = 4;
            s.mission_returned(returned(PILOT_ALIVE, if success { 2 } else { 0 }));
            s.continue_from_debrief(&Source);
            assert_eq!(s.cinematic(), success.then_some(Cinematic::StoryComplete));
            if success {
                s.finish_cinematic();
                assert_eq!(s.cinematic(), Some(Cinematic::Credits));
                s.finish_cinematic();
                assert_eq!(s.screen, Screen::Title);
                assert!(s.career.is_none());
            } else {
                assert!(!s.career.as_ref().unwrap().terminated);
            }
        }
    }

    /// The story's last mission flown to its debrief, under `ruleset`, with
    /// `balance` left.
    fn story_flown(ruleset: Ruleset, balance: i32, outcome: i32) -> Shell {
        let mut s = last_chance(ruleset);
        let contract = s.contract.as_mut().unwrap();
        contract.definition = "lut4cam1".into();
        contract.campaign_type_selector = 4;
        s.mission_returned(returned(PILOT_ALIVE, outcome));
        assert_eq!(s.screen, Screen::Debrief);
        // After the settlement, whose costs would come off it.
        s.career.as_mut().unwrap().balance = balance;
        s
    }

    /// Shows the ending's film to its end, and whether the credits follow;
    /// then that they come once and give way to the ending's page.
    fn credits_after_the_film(s: &mut Shell) -> bool {
        assert_eq!(s.screen, Screen::Ending);
        s.ending_film_over();
        let rolled = s.cinematic() == Some(Cinematic::Credits);
        if rolled {
            assert!(!s.can_save());
            s.back();
            assert_eq!(s.cinematic(), Some(Cinematic::Credits), "BACK stays");
            s.finish_cinematic();
        }
        assert_eq!(s.screen, Screen::Ending);
        // Replayed from the page, the film brings no second roll.
        s.ending_film_over();
        assert_eq!(s.screen, Screen::Ending);
        s.ending_to_title();
        assert_eq!(s.screen, Screen::Title);
        rolled
    }

    /// **The credits follow the story's last mission, whichever film ends
    /// it**, under both presets: retired rich or poor, lost, and in debt.
    #[test]
    fn the_credits_roll_after_the_storys_last_mission() {
        for ruleset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
            for (balance, film) in [(90_000_000, "mrich"), (1_000, "mpoorw")] {
                let mut s = story_flown(ruleset, balance, 2);
                s.career.as_mut().unwrap().hangar.truncate(1);
                s.continue_from_debrief(&Source);
                s.finish_cinematic();
                s.finish_story(false, &Source);
                assert_eq!(s.ending_film(), Some(film));
                assert!(credits_after_the_film(&mut s), "{film}");
            }
            // In debt the poor film disbands the company there and then.
            let mut s = story_flown(ruleset, -1, 2);
            s.continue_from_debrief(&Source);
            assert_eq!(s.cinematic(), Some(Cinematic::Insolvency));
            s.finish_cinematic();
            assert_eq!(s.cinematic(), Some(Cinematic::Credits));
            s.finish_cinematic();
            assert_eq!(s.screen, Screen::Title);
            assert!(s.career.is_none());
        }
        // Lost: the poor film, and the credits after it.
        let mut s = story_flown(Ruleset::ENHANCED, 90_000_000, 3);
        s.continue_from_debrief(&Source);
        assert_eq!(s.ending_film(), Some("mpoorw"));
        assert!(credits_after_the_film(&mut s));
        // Left by MAIN MENU while the film plays: the credits, then the menu.
        let mut s = story_flown(Ruleset::ENHANCED, 90_000_000, 3);
        s.continue_from_debrief(&Source);
        s.ending_to_title();
        assert_eq!(s.cinematic(), Some(Cinematic::Credits));
        s.finish_cinematic();
        assert_eq!(s.screen, Screen::Title);
        // BACK there leaves for the menu the same way, not for the Bridge.
        let mut s = story_flown(Ruleset::ENHANCED, 90_000_000, 3);
        s.continue_from_debrief(&Source);
        s.back();
        assert_eq!(s.cinematic(), Some(Cinematic::Credits));
        s.finish_cinematic();
        assert_eq!(s.screen, Screen::Title);
        // A company in free play that retires later has the story behind it.
        let mut s = last_chance(Ruleset::ENHANCED);
        let career = s.career.as_mut().unwrap();
        career.free_play_unlocked = true;
        career.terminated = true;
        s.contract.as_mut().unwrap().last_mission_success = true;
        s.contract.as_mut().unwrap().mission_pending = false;
        s.screen = Screen::Ending;
        assert!(credits_after_the_film(&mut s));
    }

    /// **No other ending rolls them**: a defeat on an earlier contract, in
    /// free play too, a retirement before the story is over, a death, and a
    /// company that goes under.
    #[test]
    fn no_other_ending_rolls_the_credits() {
        for ruleset in [Ruleset::ENHANCED, Ruleset::CLASSIC] {
            for free_play in [false, true] {
                for (name, _) in LAST_CHANCES.iter().filter(|(n, _)| *n != "lut4cam1") {
                    let mut s = last_chance(ruleset);
                    s.career.as_mut().unwrap().free_play_unlocked = free_play;
                    s.contract.as_mut().unwrap().definition = (*name).into();
                    s.mission_returned(returned(PILOT_ALIVE, 3));
                    s.continue_from_debrief(&Source);
                    assert!(!credits_after_the_film(&mut s), "{name} {free_play}");
                }
            }
            // Retired with the story unfinished.
            let mut s = last_chance(ruleset);
            s.career.as_mut().unwrap().terminated = true;
            s.contract.as_mut().unwrap().last_mission_success = true;
            s.contract.as_mut().unwrap().mission_pending = false;
            s.screen = Screen::Ending;
            assert!(!credits_after_the_film(&mut s));
            // Killed on the story's last mission: the death film alone.
            let mut s = last_chance(ruleset);
            s.contract.as_mut().unwrap().campaign_type_selector = 4;
            s.mission_returned(returned(PILOT_DEAD, 3));
            s.finish_cinematic();
            assert_eq!(s.screen, Screen::Title);
            // Bankrupt on an earlier contract.
            let mut s = flying(Mode::MercenaryCommander);
            s.ruleset = ruleset;
            s.contract.as_mut().unwrap().campaign_type_selector = 2;
            s.contract.as_mut().unwrap().failure_successors.clear();
            s.mission_returned(returned(PILOT_ALIVE, 0));
            s.career.as_mut().unwrap().balance = -1;
            s.continue_from_debrief(&Source);
            assert_eq!(s.cinematic(), Some(Cinematic::Insolvency));
            s.finish_cinematic();
            assert_eq!(s.screen, Screen::Title);
        }
    }

    /// A finished career loaded again shows its film again, and the credits
    /// after it: nothing in the save says they have been seen.
    #[test]
    fn a_finished_career_loaded_again_rolls_them_after_its_film() {
        let mut s = story_flown(Ruleset::ENHANCED, 90_000_000, 3);
        s.continue_from_debrief(&Source);
        assert!(credits_after_the_film(&mut s));
        let file = s.store.load(AUTOSAVE).unwrap();
        s.install(file);
        s.screen = Screen::Ending;
        assert!(credits_after_the_film(&mut s));
    }

    #[test]
    fn cancellation_requires_confirmation_and_valid_return_and_commits_before_landing() {
        let mut s = flying(Mode::MercenaryCommander);
        s.contract.as_mut().unwrap().mission_pending = false;
        s.screen = Screen::Bridge;
        s.contract.as_mut().unwrap().presentation_names[5] = "RETURN".into();
        s.contract.as_mut().unwrap().failure_successors = vec!["NEXT".into()];
        let before = s.career.clone();
        s.cancel_contract(&Source);
        assert_eq!(s.career, before);
        s.review_cancellation();
        s.cancel_contract(&NoSource);
        assert_eq!(s.career, before);
        assert_eq!(s.screen, Screen::CancelContract);
        assert!(matches!(s.cancel_contract(&Source), Effect::Saved(_)));
        assert_eq!(s.cinematic(), Some(Cinematic::Landing));
        let committed = s.career.clone().unwrap();
        assert!(!committed.deployment.is_deployed());
        assert_eq!(committed.balance, before.as_ref().unwrap().balance);
        assert_eq!(committed.hangar, before.unwrap().hangar);
        assert_eq!(s.contract.as_ref().unwrap().definition, "RETURN");
        assert!(s.contract.as_ref().unwrap().board_open);
        assert!(!s.contract.as_ref().unwrap().last_mission_success);
        assert_eq!(s.store.load(AUTOSAVE).unwrap().career, committed);
        s.finish_cinematic();
        s.cancel_contract(&Source);
        assert_eq!(s.career.as_ref().unwrap(), &committed);
        assert_eq!(s.screen, Screen::Bridge);
    }

    #[test]
    fn cancellation_rejects_death_sentinels_and_unsettled_work() {
        let mut s = flying(Mode::MercenaryCommander);
        s.contract.as_mut().unwrap().presentation_names[5] = "RETURN".into();
        assert!(!s.can_cancel_contract(), "flight in progress");
        s.contract.as_mut().unwrap().mission_pending = false;
        s.contract.as_mut().unwrap().failure_successors = vec!["death".into()];
        assert!(!s.can_cancel_contract());
        s.contract.as_mut().unwrap().failure_successors.clear();
        s.contract.as_mut().unwrap().presentation_names[5] = "death".into();
        assert!(!s.can_cancel_contract());
        s.contract.as_mut().unwrap().presentation_names[5] = "RETURN".into();
        assert!(s.can_cancel_contract());
        s.career.as_mut().unwrap().deployment.result = Some(false);
        assert!(
            !s.can_cancel_contract(),
            "must finish debrief/salvage first"
        );
    }

    #[test]
    fn replacement_uses_net_worth_owned_mechs_and_exact_market_boundary() {
        let mut s = fixture();
        let c = s.career.as_mut().unwrap();
        c.hangar.clear();
        let contract = s.contract.as_ref().unwrap();
        let price = lab::valuation(&contract.offered.mechs[0], contract.campaign_year);
        c.balance = price - 1;
        assert!(!mercs_campaign::ending::can_afford_replacement(c, contract));
        c.inventory.push(mercs_campaign::career::Item {
            class: mercs_campaign::career::ItemClass::Weapon,
            catalog_index: 0,
            value: 1,
            installed: None,
            damaged: false,
        });
        assert!(mercs_campaign::ending::can_afford_replacement(c, contract));
        c.inventory.clear();
        c.hangar.push(contract.offered.mechs[0].clone());
        c.balance = i32::MIN;
        assert!(mercs_campaign::ending::can_afford_replacement(c, contract));
        c.hangar.clear();
        s.check_replacement_mech();
        assert_eq!(s.cinematic(), Some(Cinematic::ReplacementPoverty));
        s.finish_cinematic();
        assert_eq!(s.screen, Screen::Title);
        assert!(s.career.is_none());
    }

    #[test]
    fn failed_story_or_cancellation_save_keeps_the_pending_state() {
        for story in [false, true] {
            let mut s = flying(Mode::MercenaryCommander);
            if story {
                s.contract.as_mut().unwrap().campaign_type_selector = 4;
                s.mission_returned(returned(PILOT_ALIVE, 2));
                s.continue_from_debrief(&Source);
                s.finish_cinematic();
            } else {
                s.contract.as_mut().unwrap().mission_pending = false;
                s.contract.as_mut().unwrap().presentation_names[5] = "RETURN".into();
                s.contract.as_mut().unwrap().failure_successors.clear();
                s.review_cancellation();
            }
            // Use an existing save file as a directory: writes must fail.
            s.store = SaveStore::new(s.store.path_of(AUTOSAVE));
            let before = (s.career.clone(), s.contract.clone(), s.screen);
            if story {
                s.finish_story(true, &Source);
            } else {
                s.cancel_contract(&Source);
            }
            assert_eq!((s.career.clone(), s.contract.clone(), s.screen), before);
            assert!(s.cinematic().is_none());
            assert!(s.notice.as_ref().unwrap().contains("not saved"));
        }
    }

    /// A career in the air in `mode`. It departs before taking the mode,
    /// because a linear departure is the dropship's load and issue, which
    /// these tests do not exercise.
    fn flying(mode: Mode) -> Shell {
        let mut s = fixture();
        s.accept_offer(&NoSource);
        assert!(matches!(s.depart(&NoSource), Effect::Saved(_)));
        s.career.as_mut().unwrap().mode = mode;
        s.finish_takeoff();
        assert!(matches!(s.launch(), Effect::Launch(_)));
        s
    }

    fn returned(status: u8, outcome_code: i32) -> MissionReturn {
        MissionReturn {
            aerotech_lost: None,
            launched_under: mercs_campaign::ruleset::Ruleset::ENHANCED,
            pilots: Vec::new(),
            result: MissionResult {
                tag: *b"MRES",
                outcome_code,
                unknown_08: -1,
                unknown_0c: -1,
                objectives: vec![],
            },
            handoff: CareerHandoff {
                status,
                kills_first: 0,
                kills_second: 0,
            },
            damage: vec![],
            recovery: vec![],
        }
    }

    #[test]
    fn commander_death_precedes_settlement_and_preserves_last_save_even_after_success() {
        for outcome in [0, 2, 3, 4] {
            let mut s = flying(Mode::MercenaryCommander);
            let saved = std::fs::read(s.store.path_of(AUTOSAVE)).unwrap();
            let before = (s.career.clone(), s.contract.clone());
            s.mission_returned(returned(PILOT_DEAD, outcome));
            assert_eq!(s.cinematic(), Some(Cinematic::Death));
            assert!(!s.can_save());
            assert!(s.debrief.is_none());
            assert_eq!((s.career.clone(), s.contract.clone()), before);
            s.mission_returned(returned(PILOT_ALIVE, 2));
            assert_eq!(s.cinematic(), Some(Cinematic::Death));
            s.finish_cinematic();
            s.finish_cinematic();
            assert_eq!(s.screen, Screen::Title);
            assert!(s.career.is_none() && s.contract.is_none());
            assert_eq!(std::fs::read(s.store.path_of(AUTOSAVE)).unwrap(), saved);
            s.back();
            assert_eq!(s.screen, Screen::Title, "no resume into a dead career");
            s.open_saves();
            s.load_selected();
            assert!(s.career.is_some());
            assert!(!s.contract.as_ref().unwrap().mission_pending);
        }
    }

    #[test]
    fn linear_death_and_ejection_debrief_once_and_keep_authored_mech_exceptions() {
        for (mode, status, scenario, lost) in [
            (Mode::Mercenary, PILOT_DEAD, "test", false),
            (Mode::Mercenary, PILOT_EJECTED, "test", false),
            (Mode::MercenaryCommander, PILOT_EJECTED, "test", true),
            (Mode::MercenaryCommander, PILOT_EJECTED, "sig2scn1", false),
            (Mode::MercenaryCommander, PILOT_EJECTED, "SIG4SCN1", false),
            (Mode::MercenaryCommander, PILOT_EJECTED, "OUT3SCN1", false),
            (Mode::MercenaryCommander, PILOT_EJECTED, "MCC4SCN1", false),
        ] {
            let mut s = flying(mode);
            s.contract.as_mut().unwrap().scenario = scenario.into();
            let count = s.career.as_ref().unwrap().hangar.len();
            s.mission_returned(returned(status, 0));
            assert_eq!(s.screen, Screen::Cinematic);
            assert_eq!(s.missions_flown(), 0);
            assert!(matches!(s.finish_cinematic(), Effect::Saved(_)));
            assert_eq!(s.screen, Screen::Debrief);
            let career = s.career.clone().unwrap();
            assert_eq!(career.hangar.len(), count - usize::from(lost));
            assert_eq!(career.player().unwrap().assigned_mech.is_none(), lost);
            assert_eq!(
                s.debrief.as_ref().unwrap().mechs_lost.len(),
                usize::from(lost)
            );
            assert_eq!(s.missions_flown(), 1);
            s.finish_cinematic();
            s.mission_returned(returned(status, 0));
            assert_eq!(s.career.as_ref().unwrap(), &career);
            assert_eq!(s.missions_flown(), 1);
            assert_eq!(s.store.load(AUTOSAVE).unwrap().career, career);
        }
    }

    #[test]
    fn surviving_pilot_never_plays_death_or_ejection_for_any_objective_result() {
        for outcome in [0, 2, 3, 4] {
            let mut s = flying(Mode::MercenaryCommander);
            assert!(matches!(
                s.mission_returned(returned(PILOT_ALIVE, outcome)),
                Effect::Saved(_)
            ));
            assert_eq!(s.screen, Screen::Debrief);
        }
    }

    #[test]
    fn landing_is_after_committed_contract_end_and_never_repeats_settlement() {
        let mut s = flying(Mode::MercenaryCommander);
        s.contract.as_mut().unwrap().campaign_type_selector = 2;
        s.mission_returned(returned(PILOT_ALIVE, 2));
        assert!(matches!(
            s.continue_from_debrief(&NoSource),
            Effect::Saved(_)
        ));
        assert_eq!(s.cinematic(), Some(Cinematic::Landing));
        let saved = std::fs::read(s.store.path_of(AUTOSAVE)).unwrap();
        let career = s.career.clone();
        s.finish_cinematic();
        s.finish_cinematic();
        assert_eq!(s.screen, Screen::Bridge);
        assert!(!s.deployed());
        assert_eq!(s.career, career);
        assert_eq!(std::fs::read(s.store.path_of(AUTOSAVE)).unwrap(), saved);
    }

    #[test]
    fn unpaid_costs_end_commander_session_but_zero_balance_and_linear_mode_do_not() {
        for (mode, balance, movie) in [
            (Mode::MercenaryCommander, -1, Some(Cinematic::Insolvency)),
            (Mode::MercenaryCommander, 0, Some(Cinematic::Landing)),
            (Mode::Mercenary, -1, None),
        ] {
            let mut s = flying(mode);
            s.contract.as_mut().unwrap().campaign_type_selector = 2;
            s.contract.as_mut().unwrap().failure_successors.clear();
            s.mission_returned(returned(PILOT_ALIVE, 0));
            s.career.as_mut().unwrap().balance = balance;
            s.continue_from_debrief(&NoSource);
            assert_eq!(s.cinematic(), movie);
            if movie == Some(Cinematic::Insolvency) {
                s.finish_cinematic();
                assert_eq!(s.screen, Screen::Title);
                assert!(s.career.is_none());
            }
        }
    }

    #[test]
    fn loading_cancels_an_unsettled_movie() {
        let mut s = flying(Mode::MercenaryCommander);
        let file = s.store.load(AUTOSAVE).unwrap();
        s.mission_returned(returned(PILOT_EJECTED, 0));
        s.install(file);
        s.screen = Screen::Bridge;
        let before = s.career.clone();
        s.finish_cinematic();
        assert_eq!(s.career, before);
        assert!(s.cinematic().is_none());
    }

    /// A Commander flying a contract whose failure ends the career, as
    /// `SIG2CAM1` and `SIG3CAM1` do (`DEATH` after a failure), under
    /// `ruleset`.
    fn last_chance(ruleset: Ruleset) -> Shell {
        let mut s = flying(Mode::MercenaryCommander);
        s.ruleset = ruleset;
        // Rich: what the original's ending would show at any loss.
        s.career.as_mut().unwrap().balance = 90_000_000;
        let contract = s.contract.as_mut().unwrap();
        contract.campaign_type_selector = 1;
        contract.failure_successors = vec![progression::DEATH.into()];
        s
    }

    /// **Aborted under Enhanced, such a mission is there to be flown
    /// again**: nothing settled, nothing paid or lost, the career as it was
    /// before the launch in its autosave, and the launch open. Under Classic
    /// the abort is the failure the original makes it.
    #[test]
    fn an_abort_that_would_end_the_career_goes_back_before_the_mission() {
        let mut s = last_chance(Ruleset::ENHANCED);
        let before = s.career.clone().unwrap();
        assert!(matches!(
            s.mission_returned(returned(PILOT_ALIVE, 0)),
            Effect::Saved(_)
        ));
        assert_eq!(s.screen, Screen::Bridge);
        assert!(s.debrief.is_none() && s.cinematic().is_none());
        assert!(!s.progression_pending() && s.deployed());
        let after = s.career.clone().unwrap();
        assert_eq!(
            (after.balance, &after.hangar, &after.crew, &after.records),
            (
                before.balance,
                &before.hangar,
                &before.crew,
                &before.records
            )
        );
        assert!(!after.terminated);
        assert_eq!(s.store.load(AUTOSAVE).unwrap().career, after);
        assert!(s.notice.is_some(), "and it says so");
        assert!(matches!(s.launch(), Effect::Launch(_)), "{:?}", s.notice);

        let mut s = last_chance(Ruleset::CLASSIC);
        s.mission_returned(returned(PILOT_ALIVE, 0));
        assert_eq!(s.screen, Screen::Debrief);
        s.continue_from_debrief(&Source);
        assert!(s.career.as_ref().unwrap().terminated);
    }

    /// The eleven contracts a defeat ends a career on, and the film that
    /// fits what the original's own report says became of the pilot.
    const LAST_CHANCES: [(&str, &str); 11] = [
        ("sig2cam1", "mdeath"),
        ("sig3cam1", "mdeath"),
        ("sig4cam1", "mdeath"),
        ("sig5cam1", "mdeath"),
        ("gra4cam1", "mpoorw"),
        ("iva3cam1", "mpoorw"),
        ("iva5cam1", "mpoorw"),
        ("masbcam1", "mdeath"),
        ("spa1cam1", "mdeath"),
        ("spa2cam1", "mdeath"),
        ("lut4cam1", "mpoorw"),
    ];

    /// **A defeat there ends the career on the film that fits it** (ADR
    /// 0327), however the mission was lost and whatever the company is
    /// worth, in debt too; under Classic on the film its worth picks. One
    /// ended so and loaded again shows the same, and a contract nobody
    /// listed takes the poor film.
    #[test]
    fn a_defeat_that_ends_the_career_plays_the_film_that_fits() {
        let mut cases: Vec<_> = LAST_CHANCES
            .iter()
            .flat_map(|&(name, film)| {
                [(PILOT_ALIVE, 3), (PILOT_ALIVE, 4), (PILOT_EJECTED, 3)]
                    .map(|end| (Ruleset::ENHANCED, name, end, film))
            })
            .collect();
        cases.push((Ruleset::ENHANCED, "mymod", (PILOT_ALIVE, 3), "mpoorw"));
        cases.push((Ruleset::CLASSIC, "sig2cam1", (PILOT_ALIVE, 3), "mrich"));
        for (ruleset, name, (status, outcome), film) in cases {
            for balance in [90_000_000, -90_000_000] {
                if ruleset == Ruleset::CLASSIC && balance < 0 {
                    continue;
                }
                let mut s = last_chance(ruleset);
                s.career.as_mut().unwrap().balance = balance;
                let contract = s.contract.as_mut().unwrap();
                contract.definition = name.into();
                if name == "lut4cam1" {
                    contract.campaign_type_selector = 4;
                }
                s.mission_returned(returned(status, outcome));
                if status == PILOT_EJECTED {
                    assert_eq!(s.cinematic(), Some(Cinematic::Ejection));
                    s.finish_cinematic();
                }
                assert_eq!(s.screen, Screen::Debrief);
                s.continue_from_debrief(&Source);
                assert_eq!(s.screen, Screen::Ending, "{name} {balance}");
                assert_eq!(s.ending_view().resource, film, "{name}");
                let line = s.ending_view().defeat;
                assert_eq!(line.is_some(), ruleset != Ruleset::CLASSIC, "{name}");
                let file = s.store.load(AUTOSAVE).unwrap();
                let mut again = Shell::new(s.store.clone());
                again.install(file);
                assert_eq!(again.ending_view().resource, film, "loaded");
                assert_eq!(again.ending_view().defeat, line, "loaded");
            }
        }
    }

    /// **A pilot killed there sees the death film once**, and is back at the
    /// main menu: no debrief, and no ending with a film of its own.
    #[test]
    fn a_pilot_killed_on_a_last_chance_sees_the_death_film_once() {
        for (name, _) in LAST_CHANCES {
            let mut s = last_chance(Ruleset::ENHANCED);
            s.contract.as_mut().unwrap().definition = name.into();
            s.mission_returned(returned(PILOT_DEAD, 3));
            assert_eq!(s.cinematic(), Some(Cinematic::Death));
            s.finish_cinematic();
            assert_eq!(s.screen, Screen::Title);
            assert!(s.career.is_none() && s.ending_film().is_none());
        }
    }

    /// The story's last battle lost in free play ends on the board, as it
    /// did: no career ends there.
    #[test]
    fn the_last_battle_lost_in_free_play_opens_the_board() {
        let mut s = last_chance(Ruleset::ENHANCED);
        s.career.as_mut().unwrap().free_play_unlocked = true;
        s.contract.as_mut().unwrap().campaign_type_selector = 4;
        s.mission_returned(returned(PILOT_ALIVE, 3));
        s.continue_from_debrief(&Source);
        assert_eq!(s.cinematic(), Some(Cinematic::Landing));
        assert!(!s.career.as_ref().unwrap().terminated);
    }

    /// An aborted mission whose failure leads on is a failure, as ever, and
    /// a company that retires after the story is judged by its worth.
    #[test]
    fn other_aborts_and_retirement_are_as_they_were() {
        let mut s = flying(Mode::MercenaryCommander);
        s.ruleset = Ruleset::ENHANCED;
        s.contract.as_mut().unwrap().failure_successors = vec!["NEXT".into()];
        s.mission_returned(returned(PILOT_ALIVE, 0));
        assert_eq!(s.screen, Screen::Debrief);

        let mut s = flying(Mode::MercenaryCommander);
        s.ruleset = Ruleset::ENHANCED;
        s.career.as_mut().unwrap().balance = 90_000_000;
        s.contract.as_mut().unwrap().campaign_type_selector = 4;
        s.contract.as_mut().unwrap().failure_successors = vec![progression::DEATH.into()];
        s.mission_returned(returned(PILOT_ALIVE, 2));
        s.continue_from_debrief(&Source);
        assert_eq!(s.cinematic(), Some(Cinematic::StoryComplete));
        s.finish_cinematic();
        s.finish_story(false, &Source);
        assert_eq!(s.screen, Screen::Ending);
        assert_eq!(s.ending_view().resource, "mrich");
    }
}
