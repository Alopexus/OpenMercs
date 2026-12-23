//! The campaign engine: a career between missions, as rules and a save.
//!
//! Authorised by
//! [ADR 0020](../../../docs/decisions/0020-the-campaign-crate-and-its-save.md)
//! and planned in [PLAN_CAMPAIGN.md](../../../docs/PLAN_CAMPAIGN.md). This
//! crate depends on `mercs-formats` and `mercs-sim` and on nothing else, and
//! nothing in it draws a pixel: every rule of the five campaign
//! specifications is a function over values, proved by a test before any
//! screen shows it.
//!
//! **What the original keeps in one record, this crate keeps in four
//! types** ([`career`]): the durable career, the current contract that a
//! definition replaces wholesale, the launch that crosses to the
//! simulation, and nothing at all for the screen flags the original's save
//! carried. The save ([`save`]) persists the first two in a tagged chunk
//! container that keeps what it does not understand, versioned from this
//! first commit, and records the ruleset a career was played under
//! ([`ruleset`], [ADR 0019](../../../docs/decisions/0019-the-ruleset-switch.md)).
//!
//! **Milestone 2 is here in full** (corrected 2026-09-12; this paragraph used
//! to say none of it was): settlement ([`settlement`]), personnel
//! ([`personnel`]), the lab ([`lab`]), the definition reader and contract
//! progression ([`progression`]), and beside them the catalogs
//! ([`catalog`]), salvage ([`salvage`]) and the ending ([`ending`]).
//!
//! **What is here and has no screen over it.** [`lab`] is ahead of the
//! client: store sale/repair and the three repair sourcing families are
//! written and tested with no screen caller. The MechLab's four kit-purchase
//! rows now call store buy; the full store is still milestone 5. The MechLab's
//! view and working-copy actions now reach `accept`, `customisation_cost`,
//! `tonnage` and `commit`. **The bay is also live** (2026-09-13):
//! `bay_price`, `bay_buy` and `bay_sell` are
//! reached from `Shell::hangar_view`, `Shell::buy_mech` and
//! `Shell::sell_mech`, which milestone 4's hangar screen draws. The rest
//! are milestone 5's screens, and the
//! per-function list is in [PLAN_CAMPAIGN.md](../../../docs/PLAN_CAMPAIGN.md)
//! section 10 under each milestone's *What is already built and has no
//! caller*. **Read it before writing a transaction function.**
//!
//! **What is not here yet**: the legacy importer, which is at the end of
//! the project.

pub mod authored;
pub mod awards;
pub mod calendar;
pub mod career;
pub mod catalog;
pub mod combat;
pub mod coop;
pub mod crest;
pub mod debrief;
pub mod deployment;
pub mod ending;
pub mod hired_aerotech;
pub mod instant_action;
pub mod lab;
pub mod lance_limit;
pub mod livery;
pub mod named_scenarios;
pub mod personnel;
pub mod progression;
pub mod records;
pub mod ruleset;
pub mod salvage;
pub mod save;
pub mod settlement;
pub mod terms;

pub mod random_contract;
