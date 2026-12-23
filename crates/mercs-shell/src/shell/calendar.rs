//! The career's date on the shell's screens, and what taking a job would
//! cost in time and in offers (tester feedback item 17). The arithmetic and
//! the rules are `mercs_campaign::calendar`'s; this module moves the date
//! at the three commitments (departure, a flown settlement, the end of a
//! deployment) and writes the lines a screen shows.
//!
//! **What a line may claim.** A listed start is a planning date: the archive
//! carries no application deadline, so a return after a start is a warning
//! and never a refusal. Whether an offer is still on the board afterwards is
//! the story's branch and is answered from the successor lists alone; a
//! line never says an offer stays because the dates fit.
use super::*;
use mercs_campaign::calendar::{self, Job, Precision, Timing};

/// One line under a contract: something to know, or something to weigh.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CalendarLine {
    pub warning: bool,
    pub text: String,
}

/// The date and the selected job's consequences, ready to draw.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CalendarView {
    /// `15 July 3044`, `June 3044`; empty with no career.
    pub date: String,
    pub lines: Vec<CalendarLine>,
}

fn info(text: impl Into<String>) -> CalendarLine {
    CalendarLine {
        warning: false,
        text: text.into(),
    }
}

fn warning(text: impl Into<String>) -> CalendarLine {
    CalendarLine {
        warning: true,
        text: text.into(),
    }
}

/// Sign the deployment the career has just departed on.
pub(super) fn sign(career: &mut Career, job: Job) {
    let serial = career.deployment.serial;
    if let Some(calendar) = &mut career.calendar {
        calendar.sign(serial, job);
    }
}

/// A flown mission of the career's deployment has settled.
pub(super) fn settle(career: &mut Career) {
    let serial = career.deployment.serial;
    if let Some(calendar) = &mut career.calendar {
        calendar.settle_flown(serial);
    }
}

/// The career's deployment is over. Call before it docks.
pub(super) fn complete(career: &mut Career) {
    let serial = career.deployment.serial;
    if let Some(calendar) = &mut career.calendar {
        calendar.complete(serial);
    }
}

/// The linear campaign's contracts carry no dates: follow the dated
/// contract that flies the same scene, as an estimate and only forwards.
pub(super) fn linear_estimate(career: &mut Career, scene: &str) {
    if career.mode == Mode::Mercenary
        && let Some(calendar) = &mut career.calendar
        && let Some((year, month)) = calendar::scene_start(scene)
    {
        calendar.estimate_forward(year, month);
    }
}

/// An offer's name as a player reads it: the title its text opens with, the
/// generated mission's first line, or failing both its definition.
fn offer_title(offer: &Offer, source: &impl ResourceSource) -> String {
    if let Some(generated) = &offer.generated
        && let Some(line) = generated.briefing.lines().next()
        && !line.trim().is_empty()
    {
        return line.trim().to_owned();
    }
    let title = source
        .definition(&offer.definition)
        .filter(|_| !offer.random)
        .and_then(|definition| {
            authored::layout(
                &authored::decode(&definition.body),
                authored::Names {
                    player: "",
                    company: "",
                },
            )
            .into_iter()
            .find_map(|block| match block {
                Block::Title(title) => Some(title),
                _ => None,
            })
        });
    title.unwrap_or_else(|| offer.definition.to_ascii_uppercase())
}

/// The period an offer's own line shows.
pub(super) fn offer_dates(offer: &Offer, source: &impl ResourceSource) -> String {
    match progression::offer_job(offer, source) {
        Job::Generated => "One calendar month".into(),
        Job::Authored(window) => format!("{} to {}", window.begin.label(), window.end.label()),
        Job::Undated => "Dates not on record".into(),
    }
}

/// Whether a board's list still carries `offer`: by its own name, or as the
/// same contract under another name (the same scene on the same dates, as
/// `BET1CAM1` and `BETVCAM1` are).
fn board_keeps(board: &[String], offer: &Offer, source: &impl ResourceSource) -> bool {
    let window = progression::window_of(&offer.definition, source);
    let scene = source
        .definition(&offer.definition)
        .and_then(|d| d.header.map(|h| h.scenario));
    board.iter().any(|name| {
        name.eq_ignore_ascii_case(&offer.definition)
            || (window.is_some()
                && progression::window_of(name, source) == window
                && source
                    .definition(name)
                    .and_then(|d| d.header.map(|h| h.scenario))
                    .zip(scene.as_ref())
                    .is_some_and(|(a, b)| a.eq_ignore_ascii_case(b)))
    })
}

/// Which of an offer's lines a screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Notes {
    /// What is about that contract alone: its dates, the wait, the return,
    /// and whether it ends the career or the story.
    OwnTerms,
    /// Those, and what taking it does to the other offers and the board.
    WithTheBoard,
}

/// What the contracts board says beside the picked offer.
const BOARD_NOTES: Notes = Notes::WithTheBoard;
/// What the departure says of the contract about to be signed: nothing of
/// any other.
const DEPARTURE_NOTES: Notes = Notes::OwnTerms;

impl Shell {
    /// **Give a career its calendar, or bring an older one up to what it can
    /// now show.** A career saved before the calendar gets an estimate from
    /// its board or its contract ([`calendar::opening`]); one that had only
    /// a year takes a month once a dated offer is in sight; a deployment
    /// already under way is signed so its end is charged; and the linear
    /// campaign follows its scenes. Everything here is read off the career's
    /// present state, so calling it again, or on every frame, or after a
    /// reload, changes nothing further.
    pub fn prepare_calendar(&mut self, source: &impl ResourceSource) {
        let deployed = self.deployed();
        let (Some(career), Some(contract)) = (&mut self.career, &self.contract) else {
            return;
        };
        let starts: Vec<calendar::Date> = if contract.board_open && !deployed {
            contract
                .offers
                .iter()
                .filter(|offer| !offer.random)
                .filter_map(|offer| progression::window_of(&offer.definition, source))
                .map(|window| window.begin)
                .collect()
        } else {
            Vec::new()
        };
        let job = deployed.then(|| progression::deployment_job(career, contract, source));
        let current = match job {
            Some(Job::Authored(window)) => Some(window),
            _ => None,
        };
        let serial = career.deployment.serial;
        let settled = career.deployment.result.is_some();
        let calendar = career
            .calendar
            .get_or_insert_with(|| calendar::opening(contract.campaign_year, &starts, current));
        if calendar.stamp().precision == Precision::Year
            && let Some(first) = starts.iter().min()
        {
            calendar.estimate_forward(first.year, first.month);
        }
        if let Some(job) = job
            && calendar
                .signed()
                .is_none_or(|signed| signed.serial != serial)
        {
            calendar.sign(serial, job);
            // A contract flown before the calendar existed has reached its
            // start; a generated mission settled then is not charged now.
            if settled && matches!(job, Job::Authored(_)) {
                calendar.settle_flown(serial);
            }
        }
        if career.mode == Mode::Mercenary {
            let scene = if deployed {
                Some(contract.scenario.clone())
            } else {
                progression::novice_dropship_definition(contract)
                    .and_then(|name| source.definition(name))
                    .and_then(|definition| definition.header.map(|header| header.scenario))
            };
            if let Some(scene) = scene {
                linear_estimate(career, &scene);
            }
        }
    }

    /// The career's date as a screen writes it, empty with no career or
    /// before [`Shell::prepare_calendar`] has run on an older save.
    #[must_use]
    pub fn date_label(&self) -> String {
        self.career
            .as_ref()
            .and_then(|career| career.calendar)
            .map_or_else(String::new, |calendar| calendar.stamp().label())
    }

    /// The date, and for a deployed company what its contract's dates mean.
    pub(super) fn contract_calendar(&self) -> CalendarView {
        let mut view = CalendarView {
            date: self.date_label(),
            lines: Vec::new(),
        };
        let Some(career) = &self.career else {
            return view;
        };
        if !career.deployment.is_deployed() {
            return view;
        }
        let signed = career
            .calendar
            .and_then(|calendar| calendar.signed())
            .filter(|signed| signed.serial == career.deployment.serial);
        match signed.map(|signed| (signed.job, signed.charged)) {
            Some((Job::Generated, false)) => view.lines.push(info(
                "This generated mission takes one calendar month, counted when its flown result is settled.",
            )),
            Some((Job::Generated, true)) => view
                .lines
                .push(info("This generated mission's month has been counted.")),
            Some((Job::Authored(window), false)) => view.lines.push(info(format!(
                "Contract dates: {} to {}. The date moves to its end when the contract is resolved, never backwards.",
                window.begin.label(),
                window.end.label()
            ))),
            Some((Job::Authored(window), true)) => view.lines.push(info(format!(
                "Contract dates: {} to {}, counted.",
                window.begin.label(),
                window.end.label()
            ))),
            Some((Job::Undated, _)) | None => view.lines.push(info(
                "No dates are on record for this contract. The date does not move.",
            )),
        }
        view
    }

    /// **What taking the offer at `index` would mean**: when it starts and
    /// when the company would be back, how that return sits against the
    /// other offers' listed starts, and what the story's branch does to the
    /// board. Nothing is changed and nothing is generated.
    pub(super) fn offer_calendar(
        &self,
        index: usize,
        source: &impl ResourceSource,
    ) -> CalendarView {
        self.offer_lines(index, source, BOARD_NOTES)
    }

    fn offer_lines(
        &self,
        index: usize,
        source: &impl ResourceSource,
        notes: Notes,
    ) -> CalendarView {
        let mut view = CalendarView {
            date: self.date_label(),
            lines: Vec::new(),
        };
        let (Some(career), Some(contract)) = (&self.career, &self.contract) else {
            return view;
        };
        let (Some(calendar), Some(offer)) = (career.calendar, contract.offers.get(index)) else {
            return view;
        };
        let job = progression::offer_job(offer, source);
        let projection = calendar.project(job);
        match job {
            Job::Generated => view
                .lines
                .push(info("A generated mission takes one calendar month.")),
            Job::Authored(window) => {
                view.lines.push(info(format!(
                    "Runs {} to {}.",
                    window.begin.label(),
                    window.end.label()
                )));
                if let Some(wait) = projection.wait {
                    view.lines.push(info(format!(
                        "The company waits {} for the start.",
                        wait.label()
                    )));
                } else if projection.started {
                    view.lines.push(info(format!(
                        "Its listed start, {}, has passed.",
                        window.begin.label()
                    )));
                }
            }
            Job::Undated => view.lines.push(info(
                "No dates are on record for this contract. The date would not move.",
            )),
        }
        if let Some(returns) = projection.returns {
            if returns == projection.now {
                view.lines.push(info(
                    "Its listed period is behind the current date. The date would not move.",
                ));
            } else {
                view.lines
                    .push(info(format!("Projected return: {}.", returns.label())));
            }
        }
        let after =
            (!career.free_play_unlocked).then(|| progression::aftermath(&offer.definition, source));
        let with_the_board = notes == Notes::WithTheBoard;
        let mut planning_note = false;
        let mut redrawn = false;
        let others: &[Offer] = if with_the_board {
            &contract.offers
        } else {
            &[]
        };
        for (other_index, other) in others.iter().enumerate() {
            if other_index == index {
                continue;
            }
            if other.random {
                redrawn = true;
                continue;
            }
            let title = offer_title(other, source);
            let kept = after.as_ref().map(|after| {
                let on = after
                    .boards
                    .iter()
                    .filter(|board| board_keeps(board, other, source))
                    .count();
                (on, after.boards.len())
            });
            // Whether the dates fit, for an offer with a listed start that
            // is still ahead.
            let fit = progression::window_of(&other.definition, source)
                .zip(projection.returns)
                .filter(|(window, _)| calendar.project(Job::Authored(*window)).wait.is_some())
                .map(|(window, returns)| {
                    (calendar::timing(returns, window.begin), window, returns)
                });
            let dates = match fit {
                Some((Timing::After, window, returns)) => Some((
                    true,
                    format!(
                        "the company would be back {}, after its listed start of {}",
                        returns.label(),
                        window.begin.label()
                    ),
                )),
                Some((Timing::Uncertain, window, _)) => Some((
                    true,
                    format!(
                        "the company may be back after its listed start of {}",
                        window.begin.label()
                    ),
                )),
                Some((Timing::InTime, window, _)) => Some((
                    false,
                    format!(
                        "the company would be back by its listed start of {}",
                        window.begin.label()
                    ),
                )),
                None => None,
            };
            match kept {
                Some((0, boards)) if boards > 0 => view.lines.push(warning(format!(
                    "{title} leaves the board when this job is taken."
                ))),
                Some((on, boards)) if on < boards => view.lines.push(warning(format!(
                    "{title} is offered again only on some outcomes of this job."
                ))),
                Some((_, 0)) => {}
                _ => {
                    let stays = if kept.is_some() {
                        "is offered again afterwards"
                    } else {
                        "stays on the free-play board"
                    };
                    // The note belongs to a date warning actually shown.
                    planning_note |= matches!(dates, Some((true, _)));
                    view.lines.push(match dates {
                        Some((true, text)) => warning(format!("{title} {stays}, but {text}.")),
                        Some((false, text)) => info(format!("{title} {stays}; {text}.")),
                        None => info(format!("{title} {stays}.")),
                    });
                }
            }
        }
        if planning_note {
            view.lines.push(info(
                "A listed start is a planning date. The contract data names no application deadline.",
            ));
        }
        if let Some(after) = &after {
            if after.completes_story {
                view.lines
                    .push(info("This contract leads on to the story's last mission."));
            }
            if after.may_end_career {
                view.lines
                    .push(warning("One outcome of this contract ends the career."));
            }
            let unknown = after.unresolved && after.boards.is_empty() && !after.completes_story;
            if with_the_board && unknown {
                view.lines
                    .push(info("What follows this contract is not on record."));
            } else if with_the_board && !after.boards.is_empty() {
                view.lines.push(info(
                    "Taking a job replaces this board with the one its story branch opens.",
                ));
            }
        } else if with_the_board {
            view.lines
                .push(info("Free play: the board is drawn again after every job."));
        }
        if redrawn && after.is_some() {
            view.lines
                .push(info("Generated jobs are drawn afresh for the next board."));
        }
        view
    }

    /// The departure review's lines: the offer being signed and no other,
    /// or the linear campaign's next contract.
    pub(super) fn departure_calendar(&self, source: &impl ResourceSource) -> CalendarView {
        let board = self
            .contract
            .as_ref()
            .is_some_and(|contract| contract.board_open);
        if board
            && self.departure_offer.is_some()
            && let Some(at) = self.picked_offer()
        {
            return self.offer_lines(at, source, DEPARTURE_NOTES);
        }
        let mut view = CalendarView {
            date: self.date_label(),
            lines: Vec::new(),
        };
        // With no board the held contract is what departs (or, in the
        // linear campaign, its successor, which carries no dates): its own
        // text answers, and the archive is not read for a review.
        if let (Some(career), Some(contract)) = (&self.career, &self.contract) {
            let window = calendar::window(&contract.body_text)
                .filter(|_| career.mode == Mode::MercenaryCommander);
            match (contract.generated.is_some(), window) {
                (true, _) => view
                    .lines
                    .push(info("A generated mission takes one calendar month.")),
                (false, Some(window)) => view.lines.push(info(format!(
                    "Runs {} to {}.",
                    window.begin.label(),
                    window.end.label()
                ))),
                (false, None) if career.mode == Mode::Mercenary => view
                    .lines
                    .push(info("This campaign's contracts carry no dates.")),
                (false, None) => view.lines.push(info(
                    "No dates are on record for this contract. The date would not move.",
                )),
            }
        }
        view
    }
}

#[cfg(test)]
mod tests;
