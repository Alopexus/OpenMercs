//! The shell: the state machine of a session outside a mission, and the
//! view-model of every screen a career is run through.
//!
//! [The campaign plan](../../../docs/PLAN_CAMPAIGN.md), section 3.2: this
//! crate depends on the campaign engine, the formats and the simulation's
//! result types, and on nothing external. It is headless. A screen is a
//! type with the data it shows and a set of actions; an action returns what
//! the campaign should do next and never touches a toolkit. A [`Launch`]
//! leaves the shell for the client, and a [`MissionReturn`] comes back.
//! The client draws each screen from its view-model and nothing else, which
//! is what lets a screen be redesigned without touching a rule.
//!
//! What is here in milestone 3: the title, the new career, the Bridge, the
//! news page, the contracts, the briefing, the roster, a plain repair, the
//! debrief, the ending, the options and the save slots. Milestone 4 adds the
//! hangar and the MechLab working copy; store and salvage remain later work.
//!
//! [`Launch`]: mercs_campaign::career::Launch
//! [`MissionReturn`]: shell::MissionReturn

pub mod about;
pub mod archive;
pub mod credits;
pub mod instant_action;
pub mod ruleset;
pub mod saves;
pub mod shell;
pub mod theme;

pub use archive::Archive;
pub use shell::{Effect, Screen, Shell, Tab, View};
