//! The state machine, and the view-model of every screen.
//!
//! One [`Shell`] holds the career between missions. Every action is a
//! method that mutates it and returns an [`Effect`] for the client to
//! carry out; a refusal is a notice the next view shows rather than an
//! error, since the player is the one who reads it. The view for the
//! current screen is built on demand by [`Shell::view`], from the career
//! and the archive, and holds display-ready data and nothing the client
//! would have to compute.
//!
//! The flow, from [the campaign plan](../../../docs/PLAN_CAMPAIGN.md)'s
//! section 7: the title, a new career, the Bridge with its tab bar, the
//! contracts and one accepted, the briefing and a launch, the mission, the
//! debrief and its settlement, the next definition by the success flag,
//! saves between contracts, the ruleset on an options page, and an ending.

use crate::ruleset as presets;
use crate::saves::{AUTOSAVE, SaveStore, SlotSummary};
use mercs_campaign::authored;
pub use mercs_campaign::authored::{Block, ObjectiveKind};
use mercs_campaign::career::{
    Career, Contract, HANGAR_CAPACITY, Identity, LanceSlot, Launch, Mech, Mode, Offer, Person,
};
use mercs_campaign::ending;
use mercs_campaign::hired_aerotech;
use mercs_campaign::lab;
use mercs_campaign::lance_limit;
use mercs_campaign::personnel::{self, AssignRefusal, HireRefusal};
use mercs_campaign::progression::{self, Next, ResourceSource};
use mercs_campaign::ruleset::{
    AiAim, AiLineOfFire, ArmourFacing, CornerMarks, DamageShade, DeathCard, EffectCards,
    EffectDepth, Fades, FlyerContact, GroundRelief, HudStyle, LegLoss, LightLaw, MechModels,
    MissileLock, MissileSight, MusicLoop, Preset, ReticleLock, Ruleset, SkyStyle, SoundPan,
    Soundtrack, TextureFilter, ViewPitch, WeaponFire, WorldFan, WreckClearance,
};
use mercs_campaign::salvage;
use mercs_campaign::save::SaveFile;
use mercs_campaign::settlement::{self, Settlement};
use mercs_formats::mek::MekConfig;
use mercs_formats::proofread::{self, Field};
use mercs_sim::result::{CareerHandoff, MissionResult, OutcomeClass};
use std::path::PathBuf;

mod awards;
mod bay_roster;
mod briefing_clip;
pub use briefing_clip::{BRIEFING_CLIP_CORRECTIONS, ClipCorrection, briefing_clip};
mod calendar;
pub use calendar::{CalendarLine, CalendarView};
mod career_records;
mod cinematics;
mod coop;
pub use coop::{CoopFlown, CoopLaunch, CoopRefitRefusal, CoopSeat, HOLD_FULL};
mod design_lab;
pub use design_lab::{DesignAsk, DesignLab};
mod debrief_text;
mod deployment;
pub use bay_roster::{BAY_CREW_PER_PAGE, BayOccupant, BayRoster};
use cinematics::{AfterCinematic, PendingCinematic};
pub use cinematics::{Cinematic, PILOT_ALIVE, PILOT_DEAD, PILOT_EJECTED};
pub use debrief_text::DebriefText;
#[cfg(test)]
mod aerotech_tests;
#[cfg(test)]
mod damaged_parts_tests;
#[cfg(test)]
mod deployment_tests;
#[cfg(test)]
mod lance_limit_tests;
pub use deployment::{CHOOSE_A_CONTRACT, DepartureView, Service};
mod hangar_loadout;
mod mechlab;
mod mechlab_equipment;
#[cfg(test)]
mod named_scenario_tests;
#[cfg(test)]
mod picks_tests;
#[cfg(test)]
mod proofread_tests;
mod recovery;
#[cfg(test)]
mod recovery_tests;
#[cfg(test)]
mod terms_tests;
pub use recovery::SalvageLeaveView;
mod repair;
mod roster;
mod stock;
pub use hangar_loadout::{HangarLoadout, LoadoutLine, SectionCondition, section_wear};
pub use mechlab::{
    CriticalLine, LabFireModes, LabInventoryLine, LabSection, LabWeaponLine, MechLabView,
    ONE_GROUP_NOTE,
};
pub use mechlab_equipment::LabCategory;

/// A weapon's name as the Mechlab lists it ("ER large laser"), by its
/// weapon class: for a screen outside the career that lists a loadout.
#[must_use]
pub fn weapon_name(weapon_class: u32) -> String {
    mechlab_equipment::weapon_label(weapon_class as usize)
}

/// What fills a critical slot, as the Mechlab names it: a weapon, its
/// ammunition, or a piece of equipment by its family.
#[must_use]
pub fn critical_name(code: u16, config: &mercs_formats::mek::MekConfig) -> String {
    mechlab::critical_label(code, config)
}
pub use recovery::{
    SALVAGE_PART_CATEGORIES, SalvageCategoryLine, SalvagePartLine, SalvageStoreLine, SalvageView,
    SalvageWreckLine,
};
pub use repair::{BulkRepair, RepairPart, RepairScope, RepairSection, RepairView};
pub use roster::PersonnelFamily;
pub use stock::{
    STOCK_MANY, StockAction, StockDisplay, StockFilter, StockKey, StockLine, StockQuote, StockRun,
    StockStop, StoreView,
};

/// The inventory's capacity, the store's slots.
pub const STORAGE_CAPACITY: i32 = mercs_campaign::career::DROPSHIP_CAPACITY_SLOTS;

/// What the hangar says over its FOR SALE list.
///
/// `Offered` belongs to the contract and is replaced whole every time a
/// definition loads, so a Mech sold back to the bay stands on that list
/// only until the next contract opens and is then gone for good. The
/// original says nothing; a player who cannot see that the market turns
/// over cannot make the decision the rule asks of them.
pub const MARKET_NOTE: &str = concat!(
    "This market is the current contract's. What is not bought, ",
    "and what is sold back, goes when the next contract opens."
);

/// The eight sections in the configuration's order: the head, the three
/// torsos with their rear armour, the arms, the legs.
pub const SECTION_NAMES: [&str; 8] = [
    "Head",
    "Left torso",
    "Centre torso",
    "Right torso",
    "Left arm",
    "Right arm",
    "Left leg",
    "Right leg",
];

/// The tab bar, in the sheet's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Bridge,
    MercNet,
    Contracts,
    Personnel,
    MechLab,
    Hangar,
    Store,
    Repair,
    /// The co-operative campaign's page (ADR 0222 §11): HOST CO-OP, and
    /// while hosting the players, the lance and the chat. Its view is the
    /// client's own (the lobby lives there), so [`View::Coop`] carries
    /// nothing.
    Coop,
}

/// Whether a tab can be opened now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    Open,
    /// Built in a later milestone; the tab says which.
    Later(&'static str),
    /// Locked in this career's mode.
    Locked(&'static str),
}

impl Tab {
    pub const ALL: [Tab; 9] = [
        Tab::Bridge,
        Tab::MercNet,
        Tab::Contracts,
        Tab::Personnel,
        Tab::MechLab,
        Tab::Hangar,
        Tab::Store,
        Tab::Repair,
        Tab::Coop,
    ];

    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Tab::Bridge => "BRIDGE",
            Tab::MercNet => "MERCNET",
            Tab::Contracts => "CONTRACTS",
            Tab::Personnel => "PERSONNEL",
            Tab::MechLab => "MECHLAB",
            Tab::Hangar => "HANGAR",
            Tab::Store => "STORE",
            Tab::Repair => "REPAIR",
            Tab::Coop => "CO-OP",
        }
    }

    /// The lab, hangar and Store are built.
    /// The linear Mercenary mode has no money, so its hangar and
    /// store stay locked now that they exist, as the sheet says, and that
    /// arm stays **above** the open one.
    #[must_use]
    pub fn availability(self, mode: Mode) -> Availability {
        match (self, mode) {
            (Tab::MechLab, _) => Availability::Open,
            (Tab::Hangar | Tab::Store, Mode::Mercenary) => Availability::Locked("Mercenary mode"),
            (Tab::Hangar, _) => Availability::Open,
            (Tab::Store, _) => Availability::Open,
            _ => Availability::Open,
        }
    }
}

/// Where the shell is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Cinematic,
    StoryComplete,
    CancelContract,
    Title,
    NewCareer,
    Bridge,
    MercNet,
    Contracts,
    Briefing,
    Departure,
    Takeoff,
    Personnel,
    /// The Mech bay: the contract's Mechs for sale and the career's own.
    Hangar,
    MechLab,
    Store,
    Repair,
    /// The co-op page (ADR 0222 §11).
    Coop,
    Debrief,
    Salvage,
    Ending,
    Options,
    SaveLoad,
    /// A mission is flying; the shell waits for its return.
    Mission,
}

impl Screen {
    /// The tab bar is hidden on the title, the new career, the briefing,
    /// the debrief and the ending, as the sheet says; and while flying.
    #[must_use]
    pub fn shows_tabs(self) -> bool {
        matches!(
            self,
            Screen::Bridge
                | Screen::MercNet
                | Screen::Contracts
                | Screen::Personnel
                | Screen::Hangar
                | Screen::MechLab
                | Screen::Store
                | Screen::Repair
                | Screen::Coop
                | Screen::Options
                | Screen::SaveLoad
        )
    }

    #[must_use]
    pub fn tab(self) -> Option<Tab> {
        match self {
            Screen::Bridge => Some(Tab::Bridge),
            Screen::MercNet => Some(Tab::MercNet),
            Screen::Contracts => Some(Tab::Contracts),
            Screen::Personnel => Some(Tab::Personnel),
            Screen::Hangar => Some(Tab::Hangar),
            Screen::MechLab => Some(Tab::MechLab),
            Screen::Store => Some(Tab::Store),
            Screen::Repair => Some(Tab::Repair),
            Screen::Coop => Some(Tab::Coop),
            _ => None,
        }
    }
}

/// What the client should do after an action.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    None,
    /// Assemble and fly this mission; call [`Shell::mission_returned`]
    /// when it is over.
    Launch(Box<Launch>),
    /// Fly the environment's instant-action mission, as the client does
    /// without a career.
    InstantAction,
    /// Fly the mission Instant Action's setup page built (ADR 0274), outside
    /// any career: nothing settles or saves, and the page is shown again
    /// when it is over.
    InstantActionMission(Box<Launch>),
    Quit,
    Saved(PathBuf),
    Loaded(String),
}

/// The new-career form.
#[derive(Debug, Clone, PartialEq)]
pub struct NewCareerForm {
    pub unit_name: String,
    pub player_name: String,
    pub mode: Mode,
    pub preset: Preset,
}

impl Default for NewCareerForm {
    fn default() -> Self {
        Self {
            unit_name: String::new(),
            player_name: String::new(),
            mode: Mode::MercenaryCommander,
            preset: Preset::Enhanced,
        }
    }
}

/// One entry of the news page: a definition's news and body text as it
/// was loaded, with its contract's faction and year.
pub use mercs_campaign::records::{Dispatch, PilotReport};

/// One objective on the debrief.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectiveLine {
    pub description: String,
    pub succeeded: bool,
    pub mandatory: bool,
    /// `-1` when it never completed.
    pub elapsed_seconds: i32,
}

/// The debrief: the result's objectives and the settlement, kept until
/// the player continues.
#[derive(Debug, Clone, PartialEq)]
pub struct DebriefRecord {
    pub definition: String,
    pub scenario: String,
    pub success: bool,
    pub class: OutcomeClass,
    pub objectives: Vec<ObjectiveLine>,
    pub settlement: Settlement,
    pub expense_breakdown: settlement::ExpenseBreakdown,
    pub mechs_lost: Vec<String>,
    pub crew_lost: Vec<String>,
    /// The hired aerotech pilot, shot down on this mission (`RULE` 149).
    pub aerotech_lost: Option<String>,
    /// The salvage gate's verdict for this contract and outcome; the screen
    /// behind it is milestone 4's.
    pub salvage_allowed: bool,
    /// Why a won mission of a contract that declares salvage rights offers
    /// none, from the audited table (`salvage::contract_withheld`); `None`
    /// wherever salvage is offered, for a lost mission and in the other
    /// mode. The debrief shows its line in place of the plain one.
    pub salvage_withheld: Option<salvage::Withheld>,
    /// The objectives table the debrief's text carries where it says `\q`
    /// (`0x1001BB15`).
    pub table: mercs_campaign::debrief::Table,
    /// The text the outcome shows, `gra3dbff`
    /// ([`mercs_campaign::debrief::text_name`]).
    pub text_name: String,
    /// A random contract's success award, which its generated text prints;
    /// `None` for an authored contract, whose text is in the archive.
    pub random_award: Option<i32>,
}

/// A section's state as a mission left it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SectionReport {
    pub front_armor: i32,
    pub rear_armor: i32,
    pub internal: i32,
}

/// One launched Mech's state after the mission, by the identity the
/// launch carried.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MechDamage {
    pub configuration: Option<MekConfig>,
    pub identity: Identity,
    pub sections: [SectionReport; 8],
    /// **The weapon groups and fire modes its pilot left it with**, kept
    /// with the career's Mech (`combat::flown_grouping`). `None` for a Mech
    /// an AI flew.
    pub grouping: Option<mercs_campaign::career::WeaponGrouping>,
}

/// What comes back from a mission: the result block the simulation owns,
/// the handoff, and the state of every Mech that flew.
#[derive(Debug, Clone, PartialEq)]
pub struct MissionReturn {
    pub pilots: Vec<PilotReport>,
    pub result: MissionResult,
    pub handoff: CareerHandoff,
    pub damage: Vec<MechDamage>,
    pub recovery: Vec<salvage::Recovery>,
    /// The hired aerotech pilot, where his fighter was destroyed (`RULE`
    /// 149).
    pub aerotech_lost: Option<Identity>,
    /// **The ruleset the mission launched under**, carried through any
    /// restart as the other preset (the client's X1, ADR 0031): the owner's
    /// rule that the preset a mission launched with drives its pay and
    /// score. No formula reads a preset today, so this moves nothing
    /// (`deployment_tests`' `the_launch_ruleset_moves_no_pay_or_score`).
    pub launched_under: Ruleset,
}

/// Which tab of the Mech bay a row belongs to, and therefore which
/// action its button takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BayList {
    /// The contract's offered Mechs: BUY, at the price shown.
    #[default]
    ForSale,
    /// The career's own hangar: SELL, for the credit shown.
    Owned,
}

/// What each list has selected.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Selection {
    /// The contract picked on the board, if one is
    /// ([`Shell::picked_offer`] answers it).
    offer: Option<deployment::OfferPick>,
    pub dispatch: usize,
    pub person: usize,
    /// An index into the career's hangar, shared by the personnel screen,
    /// the repair screen and the hangar's OWNED list.
    pub mech: usize,
    /// An index into the contract's `offered.mechs`, the hangar's FOR
    /// SALE list. Separate from `mech`, which the other two screens own.
    pub for_sale: usize,
    /// Which of the hangar's two lists the detail pane and the readout
    /// follow. Set by [`Shell::select_for_sale`] and [`Shell::select_mech`];
    /// no other screen reads it.
    pub bay: BayList,
    /// The hangar's picked row has been bought, or sold: the row that took
    /// its place is not picked until the player picks it.
    bought: bool,
    sold: bool,
    /// An index into the saves listed; none once the picked one is deleted.
    pub slot: Option<usize>,
    /// The player picked that save, where the list opens with its newest
    /// marked.
    slot_picked: bool,
    /// The briefing shows its journal page rather than its orders.
    pub journal: bool,
    /// The debrief shows its news page rather than its report.
    pub debrief_news: bool,
}

/// The session outside a mission.
#[derive(Debug)]
pub struct Shell {
    pub screen: Screen,
    /// The ruleset a new career will take, and the loaded career's.
    pub ruleset: Ruleset,
    pub form: NewCareerForm,
    pub career: Option<Career>,
    pub contract: Option<Contract>,
    /// The slot the career was created in or loaded from.
    pub slot: Option<String>,
    pub debrief: Option<DebriefRecord>,
    /// The last refusal or report, for the screen to show once.
    pub notice: Option<String>,
    pub selection: Selection,
    /// The Mechs the last launch committed, for the novice reset.
    launched: Vec<Identity>,
    /// The mission under way bars a hired aerotech pilot, so his salary is
    /// not charged for it (`RULE` 149). Set at the launch and spent by the
    /// settlement; no save is taken between them.
    aerotech_barred: bool,
    departure: Option<String>,
    departure_offer: Option<Offer>,
    cinematic: Option<PendingCinematic>,
    /// The ending on screen has had its credits (ADR 0339); never saved.
    credits_rolled: bool,
    store: SaveStore,
    slots: Vec<SlotSummary>,
    slot_name_entry: String,
    /// The new career, the saves or the options were opened from the title,
    /// so they are its pages and BACK returns there (see [`Shell::in_main_menu`]).
    from_title: bool,
    lab_working: Option<lab::WorkingCopy>,
    /// **The edits made on the working copy since it was made**, in order
    /// (ADR 0222 §11, C12f): what a player's co-op Mechlab sends the host,
    /// which replays them. Cleared with every new working copy.
    lab_edits: Vec<mercs_campaign::coop::LabEdit>,
    /// A player's co-op Mechlab (C12f): this shell is a scratch career
    /// holding their Mech alone, and ACCEPT keeps the edits to be sent.
    coop_lab: Option<coop::CoopLab>,
    /// A design's working copy (item 31): this shell is a scratch career
    /// holding that Mech alone, and the lab's frame asks its caller to
    /// apply, save, import or leave.
    design_lab: Option<design_lab::DesignLab>,
    /// The lab's first stage, the owned-Mech list. Presentation only: the
    /// working copy is kept or dropped exactly as without it.
    lab_choosing: bool,
    lab_section: usize,
    lab_trim_cursor: usize,
    stock: stock::StockState,
    repair_selection: [bool; 8],
    roster: roster::RosterState,
    recovery: recovery::RecoveryState,
    unknown_save_chunks: Vec<mercs_campaign::save::Chunk>,
    /// A career just loaded, its Mechs' fixed components not yet checked
    /// against the archive ([`Shell::mend_fixed_components`]).
    fixed_components_due: bool,
    /// Whether the two debrief texts the authors left without a table get
    /// one (`MERCS_DEBRIEF_TABLE=authored` keeps them as authored; read
    /// once, at [`Shell::new`]). Presentation only: no save carries it.
    pub debrief_table: mercs_campaign::debrief::DebriefTable,
    /// **Instant Action's setup page** (ADR 0274, `MERCS_INSTANT_ACTION=setup`):
    /// its record, kept while the shell lives; shown beside the title while
    /// its `open` is set.
    pub instant_action: Option<crate::instant_action::SetupPage>,
}

impl Shell {
    #[must_use]
    pub fn new(store: SaveStore) -> Self {
        Self {
            screen: Screen::Title,
            ruleset: Ruleset::ENHANCED,
            form: NewCareerForm::default(),
            career: None,
            contract: None,
            slot: None,
            debrief: None,
            notice: None,
            selection: Selection::default(),
            launched: Vec::new(),
            aerotech_barred: false,
            departure: None,
            departure_offer: None,
            cinematic: None,
            credits_rolled: false,
            store,
            slots: Vec::new(),
            slot_name_entry: String::new(),
            from_title: false,
            lab_working: None,
            lab_edits: Vec::new(),
            coop_lab: None,
            design_lab: None,
            lab_choosing: false,
            lab_section: 0,
            lab_trim_cursor: 0,
            stock: stock::StockState::default(),
            repair_selection: [false; 8],
            roster: roster::RosterState::default(),
            recovery: recovery::RecoveryState::default(),
            unknown_save_chunks: Vec::new(),
            fixed_components_due: false,
            debrief_table: mercs_campaign::debrief::DebriefTable::from_lever(
                std::env::var("MERCS_DEBRIEF_TABLE").ok().as_deref(),
            ),
            instant_action: None,
        }
    }

    #[must_use]
    pub fn store(&self) -> &SaveStore {
        &self.store
    }

    /// The commander's name, for the text's `\p`.
    fn player_name(&self) -> String {
        self.career
            .as_ref()
            .and_then(Career::player)
            .map_or_else(String::new, |p| p.name.clone())
    }

    /// The career's mode, which the salvage gate reads (`+0x23BB`); the
    /// career mode where no career is open.
    fn mode(&self) -> Mode {
        self.career
            .as_ref()
            .map_or(Mode::MercenaryCommander, |c| c.mode)
    }

    /// The company's name, which authored text writes as `\m`.
    fn company_name(&self) -> String {
        self.career
            .as_ref()
            .map_or_else(String::new, |c| c.unit_name.clone())
    }

    /// Lay out authored text with this career's names filled in.
    fn lay_out(&self, raw: &str) -> Vec<Block> {
        let (player, company) = (self.player_name(), self.company_name());
        authored::layout(
            raw,
            authored::Names {
                player: &player,
                company: &company,
            },
        )
    }

    /// Take the notice, so the screen shows it once.
    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    fn refuse(&mut self, notice: impl Into<String>) -> Effect {
        self.notice = Some(notice.into());
        Effect::None
    }

    // ------------------------------------------------------------ the title

    /// **The main menu and the pages that open beside it**: the title, the
    /// new career, and the saves or the options when the title opened them.
    /// Those are drawn over the title without the tab bar, and BACK from them
    /// returns to the title even with a career open. Opened from the Bridge,
    /// the saves and the options are the career's own screens.
    #[must_use]
    pub fn in_main_menu(&self) -> bool {
        match self.screen {
            Screen::Title | Screen::NewCareer => true,
            Screen::Options | Screen::SaveLoad => self.from_title,
            _ => false,
        }
    }

    /// Remember whether the page about to open belongs to the main menu:
    /// opened from the title, or from another of its pages.
    fn note_origin(&mut self) {
        self.from_title = self.in_main_menu();
    }

    /// The title's view, which its pages draw beside them too.
    #[must_use]
    pub fn title_view(&self) -> TitleView {
        TitleView {
            has_saves: self.store.has_any(),
            career_open: self.career.is_some(),
        }
    }

    pub fn new_career(&mut self) -> Effect {
        self.form = NewCareerForm {
            preset: self.ruleset.rules.preset(),
            ..NewCareerForm::default()
        };
        self.from_title = true;
        self.screen = Screen::NewCareer;
        Effect::None
    }

    pub fn open_saves(&mut self) -> Effect {
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        self.note_origin();
        let (slots, unreadable) = self.store.listing();
        self.slots = slots;
        self.selection.slot = Some(0);
        self.selection.slot_picked = false;
        self.screen = Screen::SaveLoad;
        // A save that will not read is left out of the list, and said to be:
        // a career from a newer build must not look like one that was lost.
        if let Some((slot, reason)) = unreadable.first() {
            self.notice = Some(match unreadable.len() {
                1 => format!("{slot} could not be read: {reason}"),
                count => format!("{count} saves could not be read; {slot}: {reason}"),
            });
        }
        Effect::None
    }

    pub fn open_options(&mut self) -> Effect {
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        self.note_origin();
        self.screen = Screen::Options;
        Effect::None
    }

    pub fn instant_action(&mut self) -> Effect {
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        Effect::InstantAction
    }

    /// **Instant Action's setup page opened** beside the title (the lever's
    /// INSTANT ACTION): the choices as they were left, or the defaults, on
    /// `seed`. A page already showing, as it is on the way back from a
    /// mission, keeps the seed it has.
    pub fn open_instant_action_setup(&mut self, archive: &crate::Archive, seed: u32) -> Effect {
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        self.screen = Screen::Title;
        match &mut self.instant_action {
            Some(page) => page.show(seed),
            None => {
                self.instant_action = Some(crate::instant_action::SetupPage::new(
                    archive,
                    archive.configurations(),
                    seed,
                ));
            }
        }
        Effect::None
    }

    /// Whether the setup page is showing.
    #[must_use]
    pub fn instant_action_open(&self) -> bool {
        self.screen == Screen::Title && self.instant_action.as_ref().is_some_and(|p| p.open)
    }

    /// The page hidden; its record kept.
    pub fn close_instant_action(&mut self) {
        if let Some(page) = &mut self.instant_action {
            page.open = false;
        }
    }

    /// **LAUNCH on the setup page**: the record built under this shell's
    /// ruleset, the enemy's pilots on the page's difficulty (the game's
    /// under `MERCS_INSTANT_ACTION_DIFFICULTY=original`), its launch handed
    /// to the client; a refusal stays on the page.
    pub fn launch_instant_action(&mut self, archive: &crate::Archive) -> Effect {
        if !self.instant_action_open() {
            return Effect::None;
        }
        let (difficulty, ruleset) = (self.ruleset.rules.difficulty, self.ruleset);
        let Some(page) = &mut self.instant_action else {
            return Effect::None;
        };
        match page.launch(archive, difficulty, ruleset) {
            Some(launch) => Effect::InstantActionMission(Box::new(launch)),
            None => Effect::None,
        }
    }

    pub fn quit(&mut self) -> Effect {
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        Effect::Quit
    }

    /// Back from a screen that hangs off the title or the Bridge.
    pub fn back(&mut self) -> Effect {
        if self.cinematic.is_some() {
            self.screen = Screen::Cinematic;
            return Effect::None;
        }
        // The ending's one way on is the main menu: a career that is over has
        // no Bridge to go back to.
        if self.screen == Screen::Ending {
            return self.ending_to_title();
        }
        // A design's working copy: BACK (Escape, a pad's B, Android's Back)
        // is its frame's CANCEL, which leaves or asks about the edits. Its
        // scratch career has no Starport for the player to be left on.
        if self.design_lab.is_some() {
            self.ask_design_lab(design_lab::DesignAsk::Cancel);
            return Effect::None;
        }
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        // The salvage confirmation is answered by BACK: to the review, with
        // the draft as it was (Escape, a pad's B, Android's Back).
        if self.screen == Screen::Salvage && self.salvage_confirming() {
            return self.review_salvage();
        }
        // Instant Action's setup page goes back to the title, its record kept.
        if self.instant_action_open() {
            self.close_instant_action();
            return Effect::None;
        }
        // A page of the main menu goes back to the menu it hangs from.
        if self.screen != Screen::Title && self.in_main_menu() {
            self.screen = Screen::Title;
            return Effect::None;
        }
        if self.story_completion_pending() {
            self.screen = Screen::StoryComplete;
            return Effect::None;
        }
        self.screen = if self.career.is_some() {
            Screen::Bridge
        } else {
            Screen::Title
        };
        self.check_replacement_mech();
        Effect::None
    }

    /// To the title, leaving the career in memory until a new one or a load
    /// replaces it; a save is the player's to take first.
    pub fn main_menu(&mut self) -> Effect {
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        self.screen = Screen::Title;
        Effect::None
    }

    // ------------------------------------------------------- the new career

    /// Found the company: the career from the mode's start definition,
    /// the board's offers, and the first save. Registration (`0x1005B744`)
    /// seats the Commander in the first starting Mech; the linear mode is
    /// issued its definition's lists instead and seats nobody, so the pilot
    /// takes a Mech on the duty roster ("Assign yourself a mech on the duty
    /// roster!").
    pub fn found_company(&mut self, source: &impl ResourceSource) -> Effect {
        let unit_name = self.form.unit_name.trim().to_owned();
        let player_name = self.form.player_name.trim().to_owned();
        if unit_name.is_empty() {
            return self.refuse("The company needs a name.");
        }
        if player_name.is_empty() {
            return self.refuse("The commander needs a name.");
        }
        let slot = unit_name.clone();
        let (mut career, mut contract) = match progression::start_career(
            self.form.mode,
            &slot,
            &unit_name,
            &player_name,
            source,
        ) {
            Ok(started) => started,
            Err(error) => return self.refuse(format!("The career could not start: {error}")),
        };
        self.ruleset = new_company_rules(self.form.preset, self.ruleset);
        // The first contract's offers draw from its success list, as the
        // campaign walk found a new career is offered.
        contract.last_mission_success = true;
        match self.form.mode {
            Mode::Mercenary => progression::issue_novice(&mut career, &mut contract.offered),
            Mode::MercenaryCommander => seat_player_if_unseated(&mut career),
        }
        if contract.board_open {
            contract.offers = progression::offers(&career, &contract, source);
        }
        career.records.from_founding = true;
        career.records.founding = Some(career_records::founding(&contract));
        career_records::register_crew(&mut career);
        push_dispatch(&mut career.records.dispatches, &contract, &player_name);
        self.career = Some(career);
        self.contract = Some(contract);
        self.cinematic = None;
        self.slot = Some(slot.clone());
        self.debrief = None;
        self.unknown_save_chunks.clear();
        self.recovery = Default::default();
        self.roster = Default::default();
        self.selection = Selection::default();
        self.screen = Screen::Bridge;
        // The career opens on a date: its earliest listed start, estimated.
        self.prepare_calendar(source);
        match self.write_slot(&slot) {
            Ok(path) => {
                if self.form.mode == Mode::MercenaryCommander {
                    self.play_cinematic(Cinematic::Arrival, AfterCinematic::Screen(Screen::Bridge));
                }
                Effect::Saved(path)
            }
            Err(notice) => self.refuse(notice),
        }
    }

    // ------------------------------------------------------------- the tabs

    pub fn select_tab(&mut self, tab: Tab) -> Effect {
        if self.cinematic.is_some() || self.screen == Screen::StoryComplete {
            return self.refuse("Finish the current campaign event before navigating.");
        }
        if tab != Tab::Repair && self.repair_blocks_navigation() {
            return Effect::None;
        }
        if tab != Tab::MechLab && self.lab_blocks_navigation() {
            return Effect::None;
        }
        let Some(career) = &self.career else {
            return self.refuse("No career is open.");
        };
        match tab.availability(career.mode) {
            Availability::Open => {}
            Availability::Later(milestone) => {
                return self.refuse(format!("{} is built in {milestone}.", tab.label()));
            }
            Availability::Locked(reason) => {
                return self.refuse(format!("{} is locked in {reason}.", tab.label()));
            }
        }
        self.screen = match tab {
            Tab::Bridge => Screen::Bridge,
            Tab::MercNet => {
                if let Some(d) = self
                    .career
                    .as_mut()
                    .and_then(|c| c.records.dispatches.get_mut(self.selection.dispatch))
                {
                    d.read = true;
                }
                Screen::MercNet
            }
            Tab::Contracts => Screen::Contracts,
            Tab::Personnel => Screen::Personnel,
            Tab::Hangar => Screen::Hangar,
            Tab::Repair => {
                if self.screen != Screen::Repair {
                    self.select_a_damaged_mech();
                }
                Screen::Repair
            }
            Tab::MechLab => {
                // The tab opens on the owned-Mech list; pressed again from
                // inside the lab, it returns there unless work is pending.
                if self.screen == Screen::MechLab {
                    return self.return_to_lab_list();
                }
                self.lab_choosing = true;
                self.begin_mechlab();
                Screen::MechLab
            }
            Tab::Store => Screen::Store,
            Tab::Coop => Screen::Coop,
        };
        if tab == Tab::Bridge {
            self.check_replacement_mech();
        }
        Effect::None
    }

    // ---------------------------------------------------------- the news page

    pub fn select_dispatch(&mut self, index: usize) -> Effect {
        if let Some(d) = self
            .career
            .as_mut()
            .and_then(|c| c.records.dispatches.get_mut(index))
        {
            self.selection.dispatch = index;
            d.read = true;
        }
        Effect::None
    }

    pub fn mark_all_read(&mut self) -> Effect {
        if let Some(career) = &mut self.career {
            for d in &mut career.records.dispatches {
                d.read = true;
            }
        }
        Effect::None
    }

    #[must_use]
    pub fn unread_dispatches(&self) -> usize {
        self.dispatches().iter().filter(|d| !d.read).count()
    }

    // ---------------------------------------------------------- the contracts

    pub fn select_offer(&mut self, index: usize) -> Effect {
        if self.deployed() {
            return self.refuse("The company is committed to its current contract.");
        }
        self.pick_offer(Some(index));
        Effect::None
    }

    /// Upgrade old disabled offers without rerolling on a reload of that old
    /// save. New boards already carry generated snapshots from progression.
    pub fn prepare_random_offers(&mut self, source: &impl ResourceSource) {
        let Some(contract) = &self.contract else {
            return;
        };
        if !contract.board_open
            || !contract
                .offers
                .iter()
                .any(|o| o.random && o.generated.is_none() && o.generation_error.is_none())
        {
            return;
        }
        let Some(career) = &self.career else {
            return;
        };
        let migration = SaveFile::new(career.clone(), self.ruleset, Some(contract.clone()));
        let seed =
            mercs_campaign::save::fingerprint(&mercs_campaign::save::encode(&migration)) as u32;
        let mut rng = mercs_campaign::random_contract::RngSeed::new(seed);
        // The same offer once it is generated: a pick stays on it.
        let picked = self.picked_offer();
        let contract = self.contract.as_mut().unwrap();
        for offer in &mut contract.offers {
            if offer.random && offer.generated.is_none() && offer.generation_error.is_none() {
                match mercs_campaign::random_contract::generate(
                    &offer.definition,
                    contract.campaign_year,
                    rng.next_seed(),
                    source,
                ) {
                    Ok(g) => {
                        offer.faction.clone_from(&g.faction);
                        offer.generated = Some(g);
                        offer.launchable = true;
                    }
                    Err(e) => {
                        offer.generation_error = Some(e);
                        offer.launchable = false;
                    }
                }
            }
        }
        self.pick_offer(picked);
    }

    /// Review the selected offer, committing its terms only at departure.
    pub fn accept_offer(&mut self, source: &impl ResourceSource) -> Effect {
        self.prepare_random_offers(source);
        if self.lab_blocks_navigation() || self.repair_blocks_navigation() {
            return Effect::None;
        }
        if self.has_salvage() {
            return self.open_salvage(source);
        }
        if self.progression_pending() {
            return self.continue_from_debrief(source);
        }
        if !self.deployed() {
            return self.prepare_departure();
        }
        if self.contract.as_ref().is_some_and(|c| c.mission_pending) {
            return self.refuse("A mission is already under way.");
        }
        self.screen = Screen::Briefing;
        self.selection.journal = false;
        Effect::None
    }

    /// Show the briefing's journal page, or its orders. The original's one
    /// toggle between the two panels (`0x1005A59A` case 1).
    pub fn briefing_page(&mut self, journal: bool) -> Effect {
        self.selection.journal = journal;
        Effect::None
    }

    // ----------------------------------------------------------- the briefing

    /// The launch: the player in the Mech assigned to them, the crew with
    /// Mechs as lance mates, each attribute block through the deploy chain.
    ///
    /// The archive says whether a hired aerotech pilot may come, and holds
    /// his fighter (`RULE` 149), so the game launches from it.
    pub fn launch_from(&mut self, source: &impl ResourceSource) -> Effect {
        let aerotech = match (&self.career, &self.contract) {
            (Some(career), Some(contract)) => {
                let rules = &self.ruleset.rules;
                self.aerotech_barred = hired_aerotech::barred(rules, contract, source);
                hired_aerotech::seat(rules, career, contract, source)
            }
            _ => None,
        };
        // The lance the mission takes (ADR 0330).
        let lancemates = self
            .contract
            .as_ref()
            .map_or(lance_limit::LANCE, |c| lance_limit::of(c, source));
        let mut effect = self.launch_within(lancemates);
        if let Effect::Launch(launch) = &mut effect {
            launch.aerotech = aerotech;
        }
        effect
    }

    /// [`Self::launch_from`] without the archive: the player and the Mech
    /// crew alone, no mission's limit known.
    pub fn launch(&mut self) -> Effect {
        self.launch_within(lance_limit::LANCE)
    }

    /// The launch with the first `lancemates` of the assigned crew.
    fn launch_within(&mut self, lancemates: usize) -> Effect {
        if !self.deployed() {
            return self.refuse("Depart Starport before launching a mission.");
        }
        if self.progression_pending() || self.has_salvage() {
            return self.refuse("Resolve the previous mission before launching again.");
        }
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        let (Some(career), Some(contract)) = (&self.career, &self.contract) else {
            return self.refuse("No contract is open.");
        };
        if contract.mission_pending {
            return self.refuse("A mission is already under way.");
        }
        if progression::is_random(&contract.definition) && contract.generated.is_none() {
            return self.refuse("This random contract has no generated mission.");
        }
        let launch = match build_launch(career, contract, self.ruleset, lancemates) {
            Ok(launch) => launch,
            Err(notice) => return self.refuse(notice),
        };
        self.launched = std::iter::once(&launch.player)
            .chain(&launch.lance)
            .filter_map(|slot| slot.mech.identity)
            .collect();
        if let Some(career) = &mut self.career {
            career.deployment.launched.clone_from(&self.launched);
        }
        if let Some(contract) = &mut self.contract {
            contract.mission_pending = true;
        }
        self.screen = Screen::Mission;
        Effect::Launch(Box::new(launch))
    }

    /// Leave the briefing without flying.
    pub fn stand_down(&mut self) -> Effect {
        self.screen = Screen::Bridge;
        Effect::None
    }

    // ------------------------------------------------------------ the mission

    /// The mission is over: write the damage back, settle, and open the
    /// debrief. The settlement autosaves, as ADR 0020 has it.
    pub fn mission_returned(&mut self, returned: MissionReturn) -> Effect {
        if self.cinematic.is_some()
            || self.progression_pending()
            || !self.contract.as_ref().is_some_and(|c| c.mission_pending)
        {
            return self.refuse("No unsettled mission is awaiting this result.");
        }
        // Aborted: the client's result has no outcome (code 0) and the pilot
        // is alive, where a mission lost says 3 and one out of time 4.
        if self.abort_flies_again()
            && returned.result.outcome_code == 0
            && returned.handoff.status == PILOT_ALIVE
        {
            return self.back_before_the_mission();
        }
        let Some(career) = &self.career else {
            return self.refuse("No career is open.");
        };
        let movie = match returned.handoff.status {
            PILOT_EJECTED => Some(Cinematic::Ejection),
            PILOT_DEAD => Some(Cinematic::Death),
            _ => None,
        };
        if let Some(movie) = movie {
            let after = if movie == Cinematic::Death && career.mode == Mode::MercenaryCommander {
                AfterCinematic::EndSession
            } else {
                AfterCinematic::Debrief(Box::new(returned))
            };
            self.play_cinematic(movie, after);
            return Effect::None;
        }
        self.settle_mission_return(returned)
    }

    fn settle_mission_return(&mut self, mut returned: MissionReturn) -> Effect {
        // Each wreck the flight tied to a company Mech takes the name the
        // player gave it (ADR 0290), before anything here lets the Mech go.
        if let Some(career) = &self.career {
            salvage::name_company_wrecks(career, &mut returned.recovery);
        }
        self.record_flight(&returned);
        let ejected_loss = if returned.handoff.status == PILOT_EJECTED {
            self.remove_ejected_mech()
        } else {
            None
        };
        let (Some(career), Some(contract)) = (&mut self.career, &mut self.contract) else {
            return self.refuse("No contract is open.");
        };
        for damage in &returned.damage {
            if let Some(mech) = career
                .hangar
                .iter_mut()
                .find(|m| m.identity == Some(damage.identity))
            {
                mech.repair_levels
                    .get_or_insert_with(|| lab::repair_levels(&mech.config));
                if let Some(configuration) = &damage.configuration {
                    mech.repair_config
                        .get_or_insert_with(|| mech.config.clone());
                    mech.config = configuration.clone();
                } else {
                    apply_damage(&mut mech.config, &damage.sections);
                }
                // A damaged part lost in the mission is lost.
                mech.forget_lost_damage();
                if let Some(grouping) = &damage.grouping {
                    mech.regroup(grouping);
                }
            }
        }
        let class = returned.result.class();
        let success = class == OutcomeClass::Success;
        let names_before: Vec<(Identity, String)> = career
            .hangar
            .iter()
            .filter_map(|m| m.identity.map(|id| (id, career.mech_name(m))))
            .collect();
        let crew_before: Vec<(Identity, String)> = career
            .crew
            .iter()
            .filter_map(|p| p.identity.map(|id| (id, p.name.clone())))
            .collect();
        career.deployment.result = Some(success);
        // The debrief marks a named scenario done before it tests the
        // outcome (ADR 0297).
        mercs_campaign::named_scenarios::mark(career, contract);
        // The flown result settles: a generated mission's month is charged
        // here, once, and an authored contract reaches its listed start.
        calendar::settle(career);
        contract.last_mission_success = success;
        contract.mission_pending = false;
        // **A hired aerotech pilot** (`RULE` 149): shot down, he is marked
        // and the cleanup lets him go, as the original's debrief does
        // (`0x1001DB52`). Kept from the mission, he is out of its settlement.
        let barred = std::mem::take(&mut self.aerotech_barred);
        for pilot in &mut career.support {
            pilot.removal |= pilot.selected
                && pilot.identity.is_some()
                && pilot.identity == returned.aerotech_lost;
        }
        let aerotech_lost = career
            .support
            .iter()
            .find(|pilot| pilot.removal && pilot.selected)
            .map(|pilot| pilot.name.clone());
        let benched = if barred {
            std::mem::take(&mut career.support)
        } else {
            Vec::new()
        };
        let expense_breakdown = settlement::expense_breakdown(career, contract);
        let mut settlement =
            settlement::settle(career, contract, &returned.result, returned.handoff);
        career.support.extend(benched);
        let name_of = |list: &[(Identity, String)], id: Identity| {
            list.iter()
                .find(|(i, _)| *i == id)
                .map_or_else(|| format!("#{id}"), |(_, n)| n.clone())
        };
        let mut mechs_lost: Vec<String> = settlement
            .cleanup
            .mechs_lost
            .iter()
            .map(|id| name_of(&names_before, *id))
            .collect();
        if let Some((id, name)) = ejected_loss {
            settlement.cleanup.mechs_lost.push(id);
            mechs_lost.push(name);
        }
        let crew_lost = settlement
            .cleanup
            .crew_lost
            .iter()
            .map(|id| name_of(&crew_before, *id))
            .collect();
        // The gate reads the scene the contract launches, in the career
        // mode only (`salvage::contract_allowed`).
        let salvage_allowed = success && salvage::contract_allowed(contract, career.mode);
        // Why there is none, where the contract declares salvage rights and
        // the mission was won (both presets).
        let salvage_withheld = if success {
            salvage::contract_withheld(contract, career.mode)
        } else {
            None
        };
        career.pending_salvage = if salvage_allowed {
            returned.recovery
        } else {
            Vec::new()
        };
        if success && salvage::contract_awards_kodiak(contract, career.mode) {
            career.pending_salvage.push(salvage::Recovery {
                chassis: "KDK00".into(),
                label: String::new(),
                sections: [[0; 3]; 8],
                rolls: [99; 96],
                gift: true,
                company: None,
                name: None,
            });
        }
        let record = DebriefRecord {
            definition: contract.definition.clone(),
            scenario: contract.scenario.clone(),
            success,
            class,
            objectives: returned
                .result
                .objectives
                .iter()
                .map(|o| ObjectiveLine {
                    description: proofread::objective(&o.description).into_owned(),
                    succeeded: o.succeeded,
                    mandatory: o.mandatory,
                    elapsed_seconds: o.elapsed_seconds,
                })
                .collect(),
            salvage_allowed,
            salvage_withheld,
            table: mercs_campaign::debrief::table(
                &returned.result,
                returned.handoff,
                contract.objective_rates,
                career.mode,
            ),
            text_name: mercs_campaign::debrief::text_name(&contract.scenario, success),
            random_award: contract.generated.as_ref().map(|_| contract.award_a),
            settlement,
            expense_breakdown,
            mechs_lost,
            crew_lost,
            aerotech_lost,
        };
        self.debrief = Some(record);
        self.selection.debrief_news = false;
        self.screen = Screen::Debrief;
        match self.write_slot(AUTOSAVE) {
            Ok(path) => Effect::Saved(path),
            Err(notice) => self.refuse(notice),
        }
    }

    /// From the debrief to what the selector says: the next definition, the
    /// board, the ending, or the linear mode's reset.
    pub fn continue_from_debrief(&mut self, source: &impl ResourceSource) -> Effect {
        if self.cinematic.is_some() {
            return self.refuse("Finish the current movie before continuing.");
        }
        if self.lab_blocks_navigation() || self.repair_selection.iter().any(|v| *v) {
            return self.refuse("Accept or discard pending work before continuing the contract.");
        }
        if self.has_salvage() {
            return self.open_salvage(source);
        }
        let (Some(career), Some(contract)) = (&self.career, &self.contract) else {
            return self.refuse("No career is open.");
        };
        let Some(success) = career
            .deployment
            .result
            .or_else(|| self.debrief.as_ref().map(|d| d.success))
        else {
            return self.refuse("There is no settled mission to continue from.");
        };
        // A defeat with an ending of its own is that ending, in debt or not,
        // and on the story's last battle too (ADR 0327).
        let defeated = self.ends_in_defeat(career, contract, success);
        if career.mode == Mode::MercenaryCommander && career.balance < 0 && !defeated {
            // In debt at the story's end: its poor film is this one.
            let after = if cinematics::ends_the_story(career, contract) {
                AfterCinematic::CreditsThenEndSession
            } else {
                AfterCinematic::EndSession
            };
            self.play_cinematic(Cinematic::Insolvency, after);
            return Effect::None;
        }
        // The story's end, once: a free-play `LUT4CAM1` settles below like
        // any contract that ends on the board (ADR 0297, 2026-12-20).
        if cinematics::ends_the_story(career, contract)
            && !defeated
            && (career.mode == Mode::MercenaryCommander || success)
        {
            let after = if career.mode == Mode::MercenaryCommander {
                AfterCinematic::Screen(Screen::StoryComplete)
            } else {
                AfterCinematic::CreditsThenEndSession
            };
            self.play_cinematic(Cinematic::StoryComplete, after);
            return Effect::None;
        }
        let awards = self.awards(source);
        let unseen = self.debrief.is_none();
        let free_play_story_end = cinematics::free_play_story_end(career, contract);
        let next = if free_play_story_end {
            Next::Board
        } else if defeated {
            Next::Ending
        } else {
            match progression::after_debrief(career, contract, success) {
                Ok(next) => next,
                Err(e) => return self.refuse(format!("The campaign cannot continue: {e}")),
            }
        };
        let mut career = career.clone();
        let mut contract = contract.clone();
        // What the contract hands over joins the company in the save that
        // clears the settled result, so it comes once, however often the
        // debrief is loaded again. A debrief loaded from a save has no
        // screen to list it on, and says so here.
        let lines = awards::lines(&career, &awards);
        mercs_campaign::awards::hand_over(&mut career, awards);
        let handed_over = (unseen && !lines.is_empty()).then(|| lines.join(" "));
        let landing = (matches!(contract.campaign_type_selector, 2 | 3) || free_play_story_end)
            && (career.mode == Mode::MercenaryCommander || success)
            && next != Next::Ending;
        let mut screen = Screen::Bridge;
        // The reset leads through Starport to the dropship, whose `C016`
        // load issues the next definition's lists; case 1's load goes
        // straight to the next briefing and issues nothing.
        let reissue = next == Next::NoviceReset;
        let load = match next {
            Next::Load(name) => Some(name),
            Next::Board => {
                if success {
                    career.records.contracts_completed =
                        career.records.contracts_completed.saturating_add(1);
                }
                calendar::complete(&mut career);
                career.deployment.dock();
                contract.board_open = true;
                contract.offers = progression::offers(&career, &contract, source);
                None
            }
            Next::Ending => {
                calendar::complete(&mut career);
                career.terminated = true;
                screen = Screen::Ending;
                None
            }
            Next::NoviceReset => {
                if success {
                    career.records.contracts_completed =
                        career.records.contracts_completed.saturating_add(1);
                }
                progression::novice_reset(&mut career);
                match contract.success_successors.first() {
                    Some(name) if !name.eq_ignore_ascii_case(progression::DEATH) => {
                        Some(name.clone())
                    }
                    _ => {
                        career.terminated = true;
                        screen = Screen::Ending;
                        None
                    }
                }
            }
            Next::Unchanged => None,
        };
        if let Some(name) = load {
            contract = match progression::load_definition(&name, source) {
                Ok(c) => c,
                Err(e) => return self.refuse(format!("The next contract could not load: {e}")),
            };
            contract.last_mission_success = success;
            if reissue {
                progression::issue_novice(&mut career, &mut contract.offered);
            }
            calendar::linear_estimate(&mut career, &contract.scenario);
        }
        career.deployment.result = None;
        career.deployment.launched.clear();
        if self.contract.as_ref().map(|c| &c.definition) != Some(&contract.definition) {
            push_dispatch(
                &mut career.records.dispatches,
                &contract,
                &self.player_name(),
            );
        }
        let mut file = SaveFile::new(career, self.ruleset, Some(contract));
        file.unknown = self.unknown_save_chunks.clone();
        match self.store.save(AUTOSAVE, &file) {
            Ok(path) => {
                self.career = Some(file.career);
                self.contract = file.contract;
                self.debrief = None;
                // Another contract: nothing on its board is picked, and its
                // market's lists start at their heads.
                self.pick_offer(None);
                self.selection.for_sale = 0;
                self.selection.bought = false;
                self.roster.offer(0);
                self.screen = screen;
                if landing && screen != Screen::Ending {
                    self.play_cinematic(Cinematic::Landing, AfterCinematic::Screen(screen));
                } else if screen == Screen::Bridge {
                    self.check_replacement_mech();
                }
                self.notice = handed_over;
                Effect::Saved(path)
            }
            Err(e) => self.refuse(format!("The campaign transition was not saved: {e}")),
        }
    }

    // ---------------------------------------------------------- the personnel

    pub fn select_person(&mut self, index: usize) -> Effect {
        self.selection.person = index;
        if let Some(id) = self
            .career
            .as_ref()
            .and_then(|c| c.crew.get(index))
            .and_then(|p| p.assigned_mech)
        {
            return self.focus_owned_mech(id);
        }
        Effect::None
    }

    /// Select a Mech in the career's hangar: the personnel screen's Mech
    /// column, the repair screen's list, and the hangar's OWNED list,
    /// which is the only one of the three that reads the bay focus.
    pub fn select_mech(&mut self, index: usize) -> Effect {
        if index != self.selection.mech && self.repair_blocks_navigation() {
            return Effect::None;
        }
        if self.screen == Screen::MechLab && index != self.selection.mech {
            if self.lab_blocks_navigation() {
                return Effect::None;
            }
            self.lab_working = None;
        }
        if self.selection.mech != index {
            self.repair_selection = [false; 8];
        }
        self.selection.mech = index;
        self.selection.bay = BayList::Owned;
        self.selection.sold = false;
        if self.screen == Screen::MechLab {
            self.begin_mechlab();
        }
        Effect::None
    }

    /// Hire the offered crew member at this index of the contract's list.
    pub fn hire_crew(&mut self, index: usize) -> Effect {
        if !self.require_service(Service::Hire) {
            return Effect::None;
        }
        let (Some(career), Some(contract)) = (&mut self.career, &mut self.contract) else {
            return self.refuse("No career is open.");
        };
        match personnel::hire_crew(career, &mut contract.offered, index) {
            Ok(_) => {
                career_records::register_crew(career);
                self.roster.hired = true;
                Effect::None
            }
            Err(refusal) => self.refuse(hire_refusal(refusal)),
        }
    }

    pub fn hire_support(&mut self, index: usize) -> Effect {
        if !self.require_service(Service::Hire) {
            return Effect::None;
        }
        let (Some(career), Some(contract)) = (&mut self.career, &mut self.contract) else {
            return self.refuse("No career is open.");
        };
        match personnel::hire_support(career, &mut contract.offered, index) {
            Ok(_) => {
                self.roster.hired = true;
                Effect::None
            }
            Err(refusal) => self.refuse(hire_refusal(refusal)),
        }
    }

    /// Release a crew member by identity; the player's own record stays.
    pub fn release_crew(&mut self, identity: Identity) -> Effect {
        if !self.require_service(Service::Release) {
            return Effect::None;
        }
        let (Some(career), Some(contract)) = (&mut self.career, &mut self.contract) else {
            return self.refuse("No career is open.");
        };
        if career.player().and_then(|p| p.identity) == Some(identity) {
            return self.refuse("The commander cannot be released.");
        }
        if personnel::release_crew(career, &mut contract.offered, identity) {
            // Back to the commander, who cannot be released: not to the
            // person who took the released one's row.
            self.selection.person = career.crew.iter().position(|p| p.is_player).unwrap_or(0);
            Effect::None
        } else {
            self.refuse("No such crew member.")
        }
    }

    pub fn release_support(&mut self, identity: Identity) -> Effect {
        if !self.require_service(Service::Release) {
            return Effect::None;
        }
        let (Some(career), Some(contract)) = (&mut self.career, &mut self.contract) else {
            return self.refuse("No career is open.");
        };
        if personnel::release_support(career, &mut contract.offered, identity) {
            Effect::None
        } else {
            self.refuse("No such support member.")
        }
    }

    /// Seat a person in a Mech; a person already seated moves, and a Mech
    /// already crewed is freed of its previous occupant.
    pub fn assign(&mut self, person: Identity, mech: Identity) -> Effect {
        if !self.require_service(Service::Assignment) {
            return Effect::None;
        }
        let Some(career) = &mut self.career else {
            return self.refuse("No career is open.");
        };
        match personnel::assign(career, person, mech) {
            Ok(()) => Effect::None,
            Err(AssignRefusal::NoSuchPerson) => self.refuse("No such person."),
            Err(AssignRefusal::NoSuchMech) => self.refuse("No such Mech."),
        }
    }

    pub fn unassign(&mut self, person: Identity) -> Effect {
        if !self.require_service(Service::Assignment) {
            return Effect::None;
        }
        let Some(career) = &mut self.career else {
            return self.refuse("No career is open.");
        };
        personnel::unassign(career, person);
        Effect::None
    }

    // ------------------------------------------------------------- the bay

    /// Select a Mech on the hangar's FOR SALE list; the detail pane and
    /// the readout follow it.
    pub fn select_for_sale(&mut self, index: usize) -> Effect {
        if !self.require_service(Service::MechMarket) {
            return Effect::None;
        }
        self.selection.for_sale = index;
        self.selection.bay = BayList::ForSale;
        self.selection.bought = false;
        Effect::None
    }

    /// Switch the Mech Bay tab without changing either list's selection.
    pub fn select_bay(&mut self, list: BayList) -> Effect {
        if list == BayList::ForSale && !self.require_service(Service::MechMarket) {
            return Effect::None;
        }
        self.selection.bay = list;
        Effect::None
    }

    /// Buy the offered Mech at this index of the contract's list.
    ///
    /// The engine owns the order — no such record, then the bay's
    /// twelve, then the price — so this asks and reports what comes
    /// back rather than pre-testing any of it. The year is read before
    /// the career and the contract are taken together, because the
    /// valuation's era modifier needs it and nothing may borrow either
    /// once the transaction holds both.
    pub fn buy_mech(&mut self, index: usize) -> Effect {
        if !self.require_service(Service::MechMarket) {
            return Effect::None;
        }
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        let (career_year, mode) = match self.bay_context() {
            Ok(context) => context,
            Err(notice) => return self.refuse(notice),
        };
        if mode == Mode::Mercenary {
            return self.refuse("The bay is locked in Mercenary mode.");
        }
        // `bay_context` already proved both halves are there.
        let (Some(career), Some(contract)) = (&mut self.career, &mut self.contract) else {
            return Effect::None;
        };
        match lab::bay_buy(career, &mut contract.offered, index, career_year) {
            Ok(_) => {
                // The list is one shorter; the selection follows it back,
                // and is no pick of the player's.
                let offered = self.offered_mech_count();
                self.selection.for_sale = self.selection.for_sale.min(offered.saturating_sub(1));
                self.selection.bought = true;
                Effect::None
            }
            Err(refusal) => self.refuse(bay_refusal(refusal)),
        }
    }

    /// Sell an owned Mech by identity, for the bay's 60% of its live
    /// valuation. Its pilot loses the seat; the Mech itself keeps the
    /// crew handle the engine does not clear until the next purchase,
    /// which is why [`Shell::offered_mech_line`] and not
    /// [`Shell::mech_line`] builds a for-sale row.
    pub fn sell_mech(&mut self, identity: Identity) -> Effect {
        if !self.require_service(Service::MechMarket) {
            return Effect::None;
        }
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        let (career_year, mode) = match self.bay_context() {
            Ok(context) => context,
            Err(notice) => return self.refuse(notice),
        };
        if mode == Mode::Mercenary {
            return self.refuse("The bay is locked in Mercenary mode.");
        }
        // `bay_context` already proved both halves are there.
        let (Some(career), Some(contract)) = (&mut self.career, &mut self.contract) else {
            return Effect::None;
        };
        match lab::bay_sell(career, &mut contract.offered, identity, career_year) {
            Ok(_) => {
                // A sold Mech's name goes with it (ADR 0290).
                career.mech_names.remove(&identity);
                let owned = self.career.as_ref().map_or(0, |c| c.hangar.len());
                self.selection.mech = self.selection.mech.min(owned.saturating_sub(1));
                self.selection.sold = true;
                self.check_replacement_mech();
                Effect::None
            }
            Err(refusal) => self.refuse(bay_refusal(refusal)),
        }
    }

    /// The year a bay valuation is priced in and the career's mode, or
    /// the notice that says which half is missing.
    fn bay_context(&self) -> Result<(i32, Mode), &'static str> {
        let career = self.career.as_ref().ok_or("No career is open.")?;
        let contract = self.contract.as_ref().ok_or("No contract is open.")?;
        Ok((contract.campaign_year, career.mode))
    }

    fn offered_mech_count(&self) -> usize {
        self.contract.as_ref().map_or(0, |c| c.offered.mechs.len())
    }

    // -------------------------------------------------------------- the repair

    // ------------------------------------------------------------- the options

    pub fn set_rules_preset(&mut self, preset: Preset) -> Effect {
        self.ruleset.rules = presets::rules_for(preset, self.ruleset.rules);
        Effect::None
    }

    pub fn set_presentation_preset(&mut self, preset: Preset) -> Effect {
        self.ruleset.presentation = presets::presentation_for(preset, self.ruleset.presentation);
        Effect::None
    }

    pub fn set_durability_scale(&mut self, scale: f32) -> Effect {
        self.ruleset.rules.durability_scale = scale;
        Effect::None
    }

    /// The original's difficulty (D6): the open career's level, or with no
    /// career open the level a new career starts with.
    pub fn set_difficulty(&mut self, level: mercs_campaign::ruleset::Difficulty) -> Effect {
        self.ruleset.rules.difficulty = level;
        Effect::None
    }

    pub fn set_leg_loss(&mut self, value: LegLoss) -> Effect {
        self.ruleset.rules.leg_loss = value;
        Effect::None
    }

    pub fn set_armour_facing(&mut self, value: ArmourFacing) -> Effect {
        self.ruleset.rules.armour_facing = value;
        Effect::None
    }

    pub fn set_weapon_fire(&mut self, value: WeaponFire) -> Effect {
        self.ruleset.rules.weapon_fire = value;
        Effect::None
    }

    pub fn set_ai_aim(&mut self, value: AiAim) -> Effect {
        self.ruleset.rules.ai_aim = value;
        Effect::None
    }

    pub fn set_ai_line_of_fire(&mut self, value: AiLineOfFire) -> Effect {
        self.ruleset.rules.ai_line_of_fire = value;
        Effect::None
    }

    pub fn set_wreck_clearance(&mut self, value: WreckClearance) -> Effect {
        self.ruleset.rules.wreck_clearance = value;
        Effect::None
    }

    pub fn set_flyer_contact(&mut self, value: FlyerContact) -> Effect {
        self.ruleset.rules.flyer_contact = value;
        Effect::None
    }

    pub fn set_ground_relief(&mut self, value: GroundRelief) -> Effect {
        self.ruleset.rules.ground_relief = value;
        Effect::None
    }

    pub fn set_ground_relief_strength(&mut self, strength: f32) -> Effect {
        self.ruleset.rules.ground_relief_strength = strength;
        Effect::None
    }

    pub fn set_reticle_lock(&mut self, value: ReticleLock) -> Effect {
        self.ruleset.rules.reticle_lock = value;
        Effect::None
    }

    pub fn set_missile_lock(&mut self, value: MissileLock) -> Effect {
        self.ruleset.rules.missile_lock = value;
        Effect::None
    }

    pub fn set_missile_sight(&mut self, value: MissileSight) -> Effect {
        self.ruleset.rules.missile_sight = value;
        Effect::None
    }

    /// Whether a guided missile leads its target (`RULE` 100, ADR 0199).
    pub fn set_missile_lead(&mut self, value: mercs_campaign::ruleset::MissileLead) -> Effect {
        self.ruleset.rules.missile_lead = value;
        Effect::None
    }

    /// Whose bursts the spawner's crowd counts for the splash (`RULE` 101,
    /// ADR 0204).
    pub fn set_splash_crowd(&mut self, value: mercs_campaign::ruleset::SplashCrowd) -> Effect {
        self.ruleset.rules.splash_crowd = value;
        Effect::None
    }

    pub fn set_sound_pan(&mut self, value: SoundPan) -> Effect {
        self.ruleset.rules.sound_pan = value;
        Effect::None
    }

    pub fn set_texture_filter(&mut self, value: TextureFilter) -> Effect {
        self.ruleset.presentation.texture_filter = value;
        Effect::None
    }

    pub fn set_fades(&mut self, value: Fades) -> Effect {
        self.ruleset.presentation.fades = value;
        Effect::None
    }

    pub fn set_eight_bit_look(&mut self, value: bool) -> Effect {
        self.ruleset.presentation.eight_bit_look = value;
        Effect::None
    }

    pub fn set_damage_shade(&mut self, value: DamageShade) -> Effect {
        self.ruleset.presentation.damage_shade = value;
        Effect::None
    }

    pub fn set_effect_depth(&mut self, value: EffectDepth) -> Effect {
        self.ruleset.presentation.effect_depth = value;
        Effect::None
    }

    pub fn set_death_card(&mut self, value: DeathCard) -> Effect {
        self.ruleset.presentation.death_card = value;
        Effect::None
    }

    pub fn set_corner_marks(&mut self, value: CornerMarks) -> Effect {
        self.ruleset.presentation.corner_marks = value;
        Effect::None
    }

    pub fn set_mech_models(&mut self, value: MechModels) -> Effect {
        self.ruleset.presentation.mech_models = value;
        Effect::None
    }

    pub fn set_view_pitch(&mut self, value: ViewPitch) -> Effect {
        self.ruleset.presentation.view_pitch = value;
        Effect::None
    }

    pub fn set_hud(&mut self, value: HudStyle) -> Effect {
        self.ruleset.presentation.hud = value;
        Effect::None
    }

    pub fn set_world_fan(&mut self, value: WorldFan) -> Effect {
        self.ruleset.presentation.world_fan = value;
        Effect::None
    }

    pub fn set_light_law(&mut self, value: LightLaw) -> Effect {
        self.ruleset.presentation.light_law = value;
        Effect::None
    }

    pub fn set_effect_cards(&mut self, value: EffectCards) -> Effect {
        self.ruleset.presentation.effect_cards = value;
        Effect::None
    }

    pub fn set_sky(&mut self, value: SkyStyle) -> Effect {
        self.ruleset.presentation.sky = value;
        Effect::None
    }

    /// What falls round the eye, and the rain maps' lightning (W7).
    pub fn set_falls(&mut self, value: mercs_campaign::ruleset::Falls) -> Effect {
        self.ruleset.presentation.falls = value;
        Effect::None
    }

    pub fn set_soundtrack(&mut self, value: Soundtrack) -> Effect {
        self.ruleset.presentation.soundtrack = value;
        Effect::None
    }

    pub fn set_music_loop(&mut self, value: MusicLoop) -> Effect {
        self.ruleset.presentation.music_loop = value;
        Effect::None
    }

    // --------------------------------------------------------------- the saves

    pub fn select_slot(&mut self, index: usize) -> Effect {
        self.selection.slot = Some(index);
        self.selection.slot_picked = true;
        Effect::None
    }

    /// The name typed for a new slot.
    pub fn set_slot_name(&mut self, name: &str) -> Effect {
        self.slot_name_entry = name.to_owned();
        Effect::None
    }

    #[must_use]
    pub fn slot_name_entry(&self) -> &str {
        &self.slot_name_entry
    }

    /// Save the career to the slot typed, or to its own slot.
    pub fn save_here(&mut self) -> Effect {
        let name = if self.slot_name_entry.trim().is_empty() {
            self.slot.clone()
        } else {
            Some(self.slot_name_entry.trim().to_owned())
        };
        let Some(name) = name else {
            return self.refuse("Name the slot.");
        };
        // The autosave's file is the settlement's: a slot typed to the same
        // file name — in any case, since most file systems fold it — would be
        // written over at the next one.
        if !self.slot_name_entry.trim().is_empty()
            && SaveStore::file_name(&name).eq_ignore_ascii_case(&SaveStore::file_name(AUTOSAVE))
        {
            return self.refuse("That name is the autosave's. Choose another.");
        }
        match self.write_slot(&name) {
            Ok(path) => {
                self.slot = Some(name);
                // The save just written goes to the list's head and moves
                // the rest: a pick stays on the save it was on, and the
                // newest's mark goes to the new one.
                let picked = self
                    .picked_slot()
                    .filter(|_| self.selection.slot_picked)
                    .map(|summary| summary.slot);
                self.slots = self.store.slots();
                self.selection.slot = match picked {
                    Some(picked) => self.slots.iter().position(|s| s.slot == picked),
                    None => self.selection.slot,
                };
                Effect::Saved(path)
            }
            Err(notice) => self.refuse(notice),
        }
    }

    fn picked_slot(&self) -> Option<SlotSummary> {
        self.slots.get(self.selection.slot?).cloned()
    }

    /// Load the selected slot.
    pub fn load_selected(&mut self) -> Effect {
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        let Some(summary) = self.picked_slot() else {
            return self.refuse("Choose a slot.");
        };
        let file = match self.store.load(&summary.slot) {
            Ok(file) => file,
            Err(error) => return self.refuse(format!("{} could not load: {error}", summary.slot)),
        };
        self.install(file);
        self.slot = Some(summary.slot.clone());
        self.screen = if self.career.as_ref().is_some_and(|c| c.terminated) {
            Screen::Ending
        } else {
            Screen::Bridge
        };
        if self.screen == Screen::Bridge && !self.progression_pending() {
            self.check_replacement_mech();
        }
        Effect::Loaded(summary.slot)
    }

    /// Delete the selected slot. Nothing is selected after it, so a second
    /// press deletes no save the player did not pick.
    pub fn delete_selected(&mut self) -> Effect {
        let Some(summary) = self.picked_slot() else {
            return self.refuse("Choose a slot.");
        };
        if let Err(error) = self.store.delete(&summary.slot) {
            return self.refuse(format!("{} could not be deleted: {error}", summary.slot));
        }
        self.slots = self.store.slots();
        self.selection.slot = None;
        self.selection.slot_picked = false;
        Effect::None
    }

    /// Whether a save may be taken now: a career, and no result pending.
    #[must_use]
    pub fn can_save(&self) -> bool {
        self.recovery.session.is_none() && self.can_save_but_for_salvage()
    }

    /// [`Self::can_save`] without its salvage condition, for the recovery's
    /// own settlement, which saves with its session still open.
    fn can_save_but_for_salvage(&self) -> bool {
        self.career.is_some()
            && self.cinematic.is_none()
            && !self.repair_selection.iter().any(|s| *s)
            && !self.contract.as_ref().is_some_and(|c| c.mission_pending)
            && !self
                .lab_working
                .as_ref()
                .is_some_and(|d| d.mech.pending_change)
    }

    fn write_slot(&self, slot: &str) -> Result<PathBuf, String> {
        if !self.can_save() {
            return Err(
                "A save cannot be taken with a mission, MechLab changes or repairs pending.".into(),
            );
        }
        let career = self.career.clone().ok_or("No career is open.")?;
        let mut file = SaveFile::new(career, self.ruleset, self.contract.clone());
        file.unknown = self.unknown_save_chunks.clone();
        self.store
            .save(slot, &file)
            .map_err(|error| format!("The save to {slot} failed: {error}"))
    }

    /// A save file becomes the shell's career.
    pub fn install(&mut self, file: SaveFile) {
        self.departure = None;
        self.departure_offer = None;
        self.cinematic = None;
        self.credits_rolled = false;
        self.launched.clone_from(&file.career.deployment.launched);
        self.lab_working = None;
        self.repair_selection = [false; 8];
        self.stock = stock::StockState::default();
        self.roster = roster::RosterState::default();
        self.recovery = recovery::RecoveryState::default();
        self.unknown_save_chunks = file.unknown;
        self.ruleset = file.ruleset;
        let mut career = file.career;
        // A ferro-fibrous or endo steel kit caught mid-assignment (ADR
        // 0295): the reservation finished, or the kit handed back.
        let mode = career.mode;
        for mech in &mut career.hangar {
            if lab::finish_partial_refits(mech, &mut career.inventory, mode) {
                eprintln!(
                    "career: {}'s ferro-fibrous or endo steel kit was mid-assignment; mended",
                    mech.config.display_name
                );
            }
        }
        self.career = Some(career);
        self.fixed_components_due = true;
        self.contract = file.contract;
        if let Some(contract) = &mut self.contract {
            for offer in &mut contract.offers {
                if offer.generated.is_none() {
                    offer.generation_error = None;
                }
            }
        }
        self.debrief = None;
        self.selection = Selection::default();
    }

    // ------------------------------------------------------------- the ending

    /// To the main menu; past the ending's film if it still plays, so by way
    /// of the credits where they are due.
    pub fn ending_to_title(&mut self) -> Effect {
        if !self.roll_the_endings_credits(Screen::Title) {
            self.screen = Screen::Title;
        }
        Effect::None
    }

    // -------------------------------------------------------------- the views

    /// The current screen's view-model.
    #[must_use]
    pub fn view(&self, source: &impl ResourceSource) -> View {
        match self.screen {
            Screen::StoryComplete => View::StoryComplete,
            Screen::CancelContract => View::CancelContract,
            Screen::Cinematic => View::Cinematic(self.cinematic()),
            Screen::Title => View::Title(self.title_view()),
            Screen::NewCareer => View::NewCareer(self.form.clone()),
            Screen::Bridge => View::Bridge(self.bridge_view(source)),
            Screen::MercNet => View::MercNet(self.mercnet_view(source)),
            Screen::Contracts => View::Contracts(self.contracts_view(source)),
            Screen::Departure => View::Departure(self.departure_view(source)),
            Screen::Takeoff => View::Takeoff,
            Screen::Briefing => View::Briefing(self.briefing_view(source)),
            Screen::Personnel => View::Personnel(self.personnel_view(source)),
            Screen::Salvage => View::Salvage(self.salvage_view()),
            Screen::Hangar => View::Hangar(self.hangar_view(source)),
            Screen::MechLab => View::MechLab(Box::new(self.mechlab_view(source))),
            Screen::Repair => View::Repair(self.repair_view(source)),
            Screen::Store => View::Store(self.store_view()),
            Screen::Coop => View::Coop,
            Screen::Debrief => View::Debrief(self.debrief_view(source)),
            Screen::Ending => View::Ending(self.ending_view()),
            Screen::Options => View::Options(OptionsView {
                ruleset: self.ruleset,
                rules_preset: self.ruleset.rules.preset(),
                presentation_preset: self.ruleset.presentation.preset(),
            }),
            Screen::SaveLoad => View::SaveLoad(SaveLoadView {
                slots: self.slots.clone(),
                selected: self.selection.slot,
                current_slot: self.slot.clone(),
                can_save: self.can_save(),
                slot_name_entry: self.slot_name_entry.clone(),
            }),
            Screen::Mission => View::Mission,
        }
    }

    /// The bar every tabbed screen carries: the company, the balance, the
    /// tabs and their availability, the unread count.
    #[must_use]
    pub fn top_bar(&self) -> TopBar {
        let career = self.career.as_ref();
        TopBar {
            unit_name: career.map_or_else(String::new, |c| c.unit_name.clone()),
            balance: career.map_or(0, |c| c.balance),
            shows_balance: career.is_some_and(|c| c.mode == Mode::MercenaryCommander),
            // The company's date where it has one; a career not yet given
            // its calendar shows the contract's declared year as before.
            place: self
                .contract
                .as_ref()
                .map(|c| {
                    let date = self.date_label();
                    if date.is_empty() {
                        format!("{} · {}", c.faction_name(), c.campaign_year)
                    } else {
                        format!("{} · {date}", c.faction_name())
                    }
                })
                .unwrap_or_default(),
            date: self.date_label(),
            tabs: Tab::ALL
                .iter()
                .map(|tab| TabView {
                    tab: *tab,
                    availability: career.map_or(Availability::Locked("no career"), |c| {
                        tab.availability(c.mode)
                    }),
                    selected: self.screen.tab() == Some(*tab),
                    unread: *tab == Tab::MercNet && self.unread_dispatches() > 0,
                })
                .collect(),
            shows_tabs: self.screen.shows_tabs()
                && !self.in_main_menu()
                && self.coop_lab.is_none()
                && self.design_lab.is_none(),
        }
    }

    fn mech_line(&self, mech: &Mech, source: &impl ResourceSource) -> MechLine {
        let career_year = self.contract.as_ref().map_or(3050, |c| c.campaign_year);
        let reference = repair::reference(mech, source);
        let deficiency = reference
            .as_ref()
            .map_or(0, |r| lab::deficiency(&mech.config, r).max(0));
        MechLine {
            identity: mech.identity,
            designation: mech.designation.clone(),
            display_name: self
                .career
                .as_ref()
                .map_or_else(|| mech.model_name().to_owned(), |c| c.mech_name(mech)),
            model: mech.model_name().to_owned(),
            chassis_key: mech.chassis_key.clone(),
            tonnage: mech.config.tonnage,
            era_year: mech.era_year,
            value: lab::valuation(mech, career_year),
            repair_cost: reference
                .as_ref()
                .and_then(|r| {
                    self.career
                        .as_ref()
                        .map(|c| lab::repair_plan(c, mech, r, [true; 8]).charge)
                })
                .unwrap_or(deficiency),
            damaged: deficiency > 0
                || reference.as_ref().is_some_and(|r| {
                    (0..8).any(|i| mercs_campaign::combat::section_missing(&mech.config, r, i))
                })
                || mech.fitted_damaged().next().is_some(),
            pilot: mech.assigned_crew.and_then(|id| {
                self.career
                    .as_ref()?
                    .crew
                    .iter()
                    .find(|p| p.identity == Some(id))
                    .map(|p| p.name.clone())
            }),
            sections: sections_of(&mech.config, reference.as_ref()),
        }
    }

    /// A Mech on the offered half, which has no pilot whatever its record
    /// says.
    ///
    /// `bay_sell` clears the **crew** record's assignment and leaves the
    /// sold Mech's own `assigned_crew` alone; only the next `bay_buy`
    /// resets it. A Mech sitting in `offered.mechs` after a sale therefore
    /// still names a pilot who is back on the roster, and
    /// [`Shell::mech_line`] would resolve that identity and print a live
    /// name on a Mech the company does not own. The pilot is cleared here
    /// rather than in the engine, whose writes are the recovered ones.
    fn offered_mech_line(&self, mech: &Mech, source: &impl ResourceSource) -> MechLine {
        MechLine {
            pilot: None,
            // A Mech on the market goes by its model, whatever a company
            // that sold it called it.
            display_name: mech.model_name().to_owned(),
            ..self.mech_line(mech, source)
        }
    }

    fn bridge_view(&self, source: &impl ResourceSource) -> BridgeView {
        let Some(career) = &self.career else {
            return BridgeView::default();
        };
        let contract = self.contract.as_ref();
        let mechs: Vec<MechLine> = career
            .hangar
            .iter()
            .map(|m| self.mech_line(m, source))
            .collect();
        let mut attention = Vec::new();
        if contract.is_some_and(|c| c.board_open) {
            attention.push(Attention {
                line: "The contract board is open".into(),
                detail: contract.map_or(0, |c| c.offers.len()).to_string() + " offers",
                tab: Tab::Contracts,
            });
        } else if contract.is_some_and(|c| !c.mission_pending) {
            attention.push(Attention {
                line: format!(
                    "Contract {}",
                    contract.map_or("", |c| c.definition.as_str())
                ),
                detail: if self.deployed() {
                    "Read the briefing and launch"
                } else {
                    "Prepare and depart Starport"
                }
                .into(),
                tab: Tab::Contracts,
            });
        }
        for mech in mechs.iter().filter(|m| m.damaged) {
            attention.push(Attention {
                line: format!("{} is damaged", mech.display_name),
                detail: format!("Repair {}", mech.repair_cost),
                tab: Tab::Repair,
            });
        }
        for mech in mechs.iter().filter(|m| m.pilot.is_none()) {
            attention.push(Attention {
                line: format!("{} has no pilot", mech.display_name),
                detail: "Assign one".into(),
                tab: Tab::Personnel,
            });
        }
        let unread = self.unread_dispatches();
        if unread > 0 {
            attention.push(Attention {
                line: format!("{unread} unread dispatches"),
                detail: "MercNet".into(),
                tab: Tab::MercNet,
            });
        }
        BridgeView {
            history_from_founding: career.records.from_founding,
            unit_name: career.unit_name.clone(),
            commander: career.player().map_or_else(String::new, |p| p.name.clone()),
            balance: career.balance,
            mode: career.mode,
            rules_preset: self.ruleset.rules.preset(),
            definition: contract.map_or_else(String::new, |c| c.definition.clone()),
            campaign_year: contract.map_or(0, |c| c.campaign_year),
            faction: contract.map_or_else(String::new, |c| c.faction_name().to_owned()),
            contracts_completed: self.contracts_completed(),
            missions_flown: self.missions_flown(),
            pilots: career.crew.len(),
            pilots_unseated: career
                .crew
                .iter()
                .filter(|p| p.assigned_mech.is_none())
                .count(),
            support: career.support.len(),
            mechs_damaged: mechs.iter().filter(|m| m.damaged).count(),
            storage_used: lab::used_capacity(career),
            storage_capacity: STORAGE_CAPACITY,
            mechs,
            attention,
            latest: self.dispatches().last().map(dispatch_line),
            board_open: contract.is_some_and(|c| c.board_open),
            calendar: self.contract_calendar(),
        }
    }

    fn mercnet_view(&self, source: &impl ResourceSource) -> MercNetView {
        let selected_dispatch = self
            .dispatches()
            .get(self.selection.dispatch)
            .or_else(|| self.dispatches().last())
            .cloned();
        // A dispatch keeps its text flattened. Where the archive still has
        // the definition, its own markup gives the layout; a random
        // contract's body is its generated briefing, which it does not.
        // Either way the text is proofread for display by its definition
        // and field (item 18); the dispatch keeps what was delivered.
        let field = |name: &str, kind: Field, bytes: &[u8], saved: &str| {
            let raw = authored::decode(bytes);
            if mercs_campaign::records::dispatch_placeholder(&authored_text(&raw, "")) {
                self.lay_out(&proofread::correct(name, kind, saved))
            } else {
                self.lay_out(&proofread::correct(name, kind, &raw))
            }
        };
        let (news, body) =
            selected_dispatch
                .as_ref()
                .map_or_else(Default::default, |d| {
                    match source
                        .definition(&d.definition)
                        .filter(|_| !progression::is_random(&d.definition))
                    {
                        Some(definition) => (
                            field(&d.definition, Field::News, &definition.news, &d.news),
                            field(&d.definition, Field::Body, &definition.body, &d.body),
                        ),
                        None => (
                            self.lay_out(&proofread::correct(&d.definition, Field::News, &d.news)),
                            self.lay_out(&proofread::correct(&d.definition, Field::Body, &d.body)),
                        ),
                    }
                });
        MercNetView {
            dispatches: self.dispatches().iter().map(dispatch_line).collect(),
            selected: self
                .selection
                .dispatch
                .min(self.dispatches().len().saturating_sub(1)),
            selected_dispatch,
            news,
            body,
            unread: self.unread_dispatches(),
        }
    }

    fn contracts_view(&self, source: &impl ResourceSource) -> ContractsView {
        let Some(contract) = &self.contract else {
            return ContractsView::default();
        };
        if contract.board_open && !self.deployed() {
            let offers: Vec<OfferLine> = contract
                .offers
                .iter()
                .enumerate()
                .map(|(index, offer)| offer_line(index, offer, source))
                .collect();
            let selected = self.picked_offer();
            let detail = selected.map(|at| {
                let line = &offers[at];
                progression::load_offer(&contract.offers[at], source)
                    .map(|c| {
                        contract_detail(
                            &c,
                            &self.player_name(),
                            &self.company_name(),
                            self.mode(),
                            source,
                        )
                    })
                    .unwrap_or_else(|_| ContractDetail {
                        definition: line.definition.clone(),
                        ..ContractDetail::default()
                    })
            });
            ContractsView {
                board_open: true,
                offers,
                selected,
                detail,
                mission_pending: contract.mission_pending,
                calendar: selected.map_or_else(
                    || CalendarView {
                        date: self.date_label(),
                        lines: Vec::new(),
                    },
                    |at| self.offer_calendar(at, source),
                ),
            }
        } else {
            ContractsView {
                board_open: false,
                offers: Vec::new(),
                selected: None,
                detail: Some(contract_detail(
                    contract,
                    &self.player_name(),
                    &self.company_name(),
                    self.mode(),
                    source,
                )),
                mission_pending: contract.mission_pending,
                calendar: self.contract_calendar(),
            }
        }
    }

    fn briefing_view(&self, source: &impl ResourceSource) -> BriefingView {
        let Some(contract) = &self.contract else {
            return BriefingView::default();
        };
        let career = self.career.as_ref();
        // At a Starport the contract is not the next mission's yet.
        let lancemates = if self.deployed() {
            lance_limit::of(contract, source)
        } else {
            lance_limit::LANCE
        };
        let crew: Vec<&Person> = career
            .iter()
            .flat_map(|career| &career.crew)
            .filter(|p| !p.is_player && p.assigned_mech.is_some())
            .collect();
        let (flying, staying) = crew.split_at(crew.len().min(lancemates));
        let staying: Vec<&str> = staying.iter().map(|p| p.name.as_str()).collect();
        let lance: Vec<LanceLine> = career
            .map(|career| {
                career
                    .player()
                    .into_iter()
                    .chain(flying.iter().copied())
                    .enumerate()
                    .map(|(slot, person)| lance_line(career, person, slot))
                    .collect()
            })
            .unwrap_or_default();
        let refusal = if !self.deployed() {
            Some("Depart Starport before launching a mission.".into())
        } else if self.progression_pending() || self.has_salvage() {
            Some("Resolve the previous mission before launching again.".into())
        } else {
            career.and_then(|c| build_launch(c, contract, self.ruleset, lance_limit::LANCE).err())
        };
        let raw = contract
            .generated
            .as_ref()
            .map(|g| g.briefing.clone())
            .or_else(|| briefing_orders(contract, |name| source.briefing_orders(name)));
        let (player, company) = (self.player_name(), self.company_name());
        let (orders_page, journal) = raw.as_deref().map_or_else(
            || {
                (
                    authored::layout(
                        &proofread::correct(&contract.definition, Field::Body, &contract.body_text),
                        authored::Names {
                            player: &player,
                            company: &company,
                        },
                    ),
                    None,
                )
            },
            |raw| {
                authored::briefing(
                    raw,
                    authored::Names {
                        player: &player,
                        company: &company,
                    },
                )
            },
        );
        BriefingView {
            orders: raw.map(|s| authored_text(&s, &self.player_name())),
            journal_open: self.selection.journal && journal.is_some(),
            orders_page,
            journal,
            video: briefing_clip(contract).to_owned(),
            detail: contract_detail(
                contract,
                &self.player_name(),
                &self.company_name(),
                self.mode(),
                source,
            ),
            lance,
            damaged: career.map(damaged_weapons_told).unwrap_or_default(),
            lance_limit: lance_limit::line(lancemates, &staying),
            aerotech: self
                .career
                .as_ref()
                .is_some_and(|c| !c.support.is_empty())
                .then(|| self.aerotech_line(source)),
            can_launch: refusal.is_none() && !contract.mission_pending,
            refusal,
        }
    }

    /// The Mech bay. Both lists are priced by the same `lab` valuation
    /// the transaction uses, so the preview and the commit cannot
    /// disagree: a for-sale row's price is `lab::bay_price`, and an owned
    /// row's is the 60% the sale actually credits, which is **not** the
    /// valuation the line carries as its value.
    fn hangar_view(&self, source: &impl ResourceSource) -> HangarView {
        let Some(career) = &self.career else {
            return HangarView::default();
        };
        let career_year = self.contract.as_ref().map_or(3050, |c| c.campaign_year);
        let balance = career.balance;
        let for_sale: Vec<HangarRow> = self
            .contract
            .as_ref()
            .filter(|_| self.service_refusal(Service::MechMarket).is_none())
            .map(|contract| {
                contract
                    .offered
                    .mechs
                    .iter()
                    .enumerate()
                    .map(|(index, mech)| {
                        let price = lab::bay_price(mech, career_year);
                        HangarRow {
                            list: BayList::ForSale,
                            index,
                            mech: self.offered_mech_line(mech, source),
                            loadout: HangarLoadout::from_mech(mech),
                            price,
                            // `bay_buy` open-codes its own FPU compare
                            // rather than calling `lab::affordable`; the
                            // preview mirrors that compare and not the
                            // shared predicate, so the two cannot drift.
                            affordable: f64::from(price) <= f64::from(balance),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        let owned: Vec<HangarRow> = career
            .hangar
            .iter()
            .enumerate()
            .map(|(index, mech)| HangarRow {
                list: BayList::Owned,
                index,
                mech: self.mech_line(mech, source),
                loadout: HangarLoadout::from_mech(mech),
                price: sale_credit(lab::bay_price(mech, career_year)),
                affordable: true,
            })
            .collect();
        // An explicitly selected empty tab stays visible, with no selection
        // or transaction action. Each list retains its own selected index.
        let focus = if self.deployed() {
            BayList::Owned
        } else {
            self.selection.bay
        };
        // A row bought or sold leaves its list with nothing picked.
        let Selection { bought, sold, .. } = self.selection;
        let selected_for_sale = (!bought).then(|| {
            self.selection
                .for_sale
                .min(for_sale.len().saturating_sub(1))
        });
        let selected_owned =
            (!sold).then(|| self.selection.mech.min(owned.len().saturating_sub(1)));
        let selected = match focus {
            BayList::ForSale => selected_for_sale.and_then(|at| for_sale.get(at)),
            BayList::Owned => selected_owned.and_then(|at| owned.get(at)),
        }
        .cloned();
        let price = selected.as_ref().map_or(0, |row| row.price);
        // The bay's gate is an equality against twelve, as the engine
        // reads it, and is not widened to a bound here.
        let hangar_full = career.hangar.len() == HANGAR_CAPACITY;
        // **Why BUY is dark, decided here and nowhere else.** The screen
        // used to mirror this conjunction to print a reason, which meant a
        // term added on one side and not the other greyed the button with
        // nothing said and broke no test. The order follows the commit:
        // `Shell::buy_mech` refuses the linear mode first, then `lab::bay_buy`
        // takes the equality against twelve, then its own FPU compare.
        let buy_refusal = selected.as_ref().and_then(|row| {
            if row.list != BayList::ForSale {
                return None;
            }
            if career.mode == Mode::Mercenary {
                Some("The bay is locked in Mercenary mode.")
            } else if hangar_full {
                Some("The bay holds twelve Mechs. Sell one before buying another.")
            } else if !row.affordable {
                Some("The balance will not cover the price.")
            } else {
                None
            }
        });
        let can_buy = buy_refusal.is_none()
            && selected
                .as_ref()
                .is_some_and(|row| row.list == BayList::ForSale);
        HangarView {
            market_available: self.service_refusal(Service::MechMarket).is_none(),
            // The same wrapping arithmetic `bay_buy` and `bay_sell` do,
            // so the readout cannot promise a balance the commit would
            // not produce.
            balance_after: match selected.as_ref().map(|row| row.list) {
                Some(BayList::ForSale) => balance.wrapping_sub(price),
                Some(BayList::Owned) => balance.wrapping_add(price),
                None => balance,
            },
            can_sell: self.service_refusal(Service::MechMarket).is_none()
                && selected
                    .as_ref()
                    .is_some_and(|row| row.list == BayList::Owned),
            hangar_used: career.hangar.len(),
            hangar_capacity: HANGAR_CAPACITY,
            hangar_full,
            can_buy,
            buy_refusal,
            for_sale,
            owned,
            selected_for_sale,
            selected_owned,
            focus,
            selected,
            balance,
            price,
            market_note: MARKET_NOTE,
        }
    }

    fn ending_view(&self) -> EndingView {
        let Some(career) = &self.career else {
            return EndingView::default();
        };
        let year = self.contract.as_ref().map_or(3050, |c| c.campaign_year);
        EndingView {
            history_from_founding: career.records.from_founding,
            unit_name: career.unit_name.clone(),
            mode: career.mode,
            balance: career.balance,
            net_worth: ending::net_worth(career, year),
            threshold: ending::RICH_THRESHOLD,
            resource: self.ending_film().unwrap_or(ending::POOR_ENDING),
            defeat: self.defeat().map(|(defeat, loss)| defeat.line(loss)),
            contracts_completed: self.contracts_completed(),
            missions_flown: self.missions_flown(),
        }
    }
}

// ----------------------------------------------------------------- helpers

/// Founding on the preset shown at the title must not silently undo
/// the independently chosen music. An explicit change on the form still
/// takes the new preset as a whole. Loading a save bypasses this path.
fn new_company_rules(preset: Preset, title: Ruleset) -> Ruleset {
    let mut presentation = presets::presentation_for(preset, title.presentation);
    if title.rules.preset() == preset {
        presentation.soundtrack = title.presentation.soundtrack;
        presentation.music_loop = title.presentation.music_loop;
    }
    Ruleset {
        rules: presets::rules_for(preset, title.rules),
        presentation,
    }
}

/// The player takes the first Mech nobody sits in, when they have none.
fn seat_player_if_unseated(career: &mut Career) {
    let Some(player) = career.player() else {
        return;
    };
    if player.assigned_mech.is_some() {
        return;
    }
    let Some(player_id) = player.identity else {
        return;
    };
    let free = career
        .hangar
        .iter()
        .find(|m| m.assigned_crew.is_none())
        .and_then(|m| m.identity);
    if let Some(mech) = free {
        let _ = personnel::assign(career, player_id, mech);
    }
}

pub use mercs_campaign::records::authored_text;
use mercs_campaign::records::push_dispatch;

fn hire_refusal(refusal: HireRefusal) -> &'static str {
    match refusal {
        HireRefusal::CrewFull => "The crew is at its capacity.",
        HireRefusal::SupportFull => "The support staff is at its capacity.",
        HireRefusal::NotOffered => "Nobody is offered at that position.",
    }
}

/// What a sale credits: 60% of the valuation, truncated, the figure
/// `lab::bay_sell` adds to the balance. The valuation itself is the
/// **asking** price and is what a purchase costs; the two are different
/// numbers for the same Mech, and a screen that shows the valuation
/// beside a SELL button overstates the sale by two-thirds.
#[must_use]
fn sale_credit(valuation: i32) -> i32 {
    (valuation as f32 * lab::SALE_FACTOR).trunc() as i32
}

/// The bay's refusals as the screen says them.
///
/// The three store-only variants cannot come back from `bay_buy` or
/// `bay_sell`, and are spelled out rather than swept into a catch-all so
/// that a variant added later fails to compile here instead of quietly
/// reading as "the bay refused".
fn bay_refusal(refusal: lab::Refusal) -> String {
    match refusal {
        lab::Refusal::NoSuchRecord => "No such Mech.".to_owned(),
        lab::Refusal::HangarFull => {
            format!("The bay already holds its {HANGAR_CAPACITY} Mechs.")
        }
        lab::Refusal::Unaffordable { price, balance } => {
            format!("{price} C-bills is more than the balance of {balance}.")
        }
        lab::Refusal::OverCapacity { .. }
        | lab::Refusal::NotRepairable
        | lab::Refusal::NothingToRepair
        | lab::Refusal::AlreadyIntact => "The bay refused the transaction.".to_owned(),
    }
}

/// The launch from the career and the contract, or why not.
fn build_launch(
    career: &Career,
    contract: &Contract,
    ruleset: Ruleset,
    lancemates: usize,
) -> Result<Launch, String> {
    if career.terminated {
        return Err("This career has ended.".into());
    }
    if !career.pending_salvage.is_empty() {
        return Err("Resolve the previous mission's salvage before launching.".into());
    }
    let player = career.player().ok_or("The career has no commander.")?;
    let player_mech_id = player
        .assigned_mech
        .ok_or("The commander has no Mech; assign one on the personnel screen.")?;
    let mech_of = |id: Identity| {
        career
            .hangar
            .iter()
            .find(|m| m.identity == Some(id))
            .cloned()
    };
    let player_mech = mech_of(player_mech_id).ok_or("The commander's Mech is gone.")?;
    let star_index = 0;
    let slot_of = |person: &Person, mech: Mech, lance_slot: i32| LanceSlot {
        livery: mech.identity.and_then(|id| {
            let (scheme, number) = mercs_campaign::livery::worn(career, id)?;
            Some((scheme, number, mercs_campaign::livery::visor(career, id)))
        }),
        mech,
        person: person.identity,
        person_name: person.name.clone(),
        attributes: personnel::deploy_attributes(&person.attributes, star_index, lance_slot),
    };
    let player_slot = slot_of(player, player_mech, 0);
    let lance: Vec<LanceSlot> = career
        .crew
        .iter()
        .filter(|p| !p.is_player)
        .filter_map(|p| p.assigned_mech.and_then(mech_of).map(|m| (p, m)))
        .take(lancemates)
        .enumerate()
        .map(|(slot, (person, mech))| slot_of(person, mech, slot as i32 + 1))
        .collect();
    Ok(Launch {
        generated: contract.generated.clone(),
        crest: career.crest.clone(),
        scene: contract.scenario.clone(),
        player: player_slot,
        lance,
        // His seat needs the archive ([`Shell::launch_from`]).
        aerotech: None,
        star_index,
        ruleset,
    })
}

/// What the launch page says of the damaged weapons of the lance's Mechs, the
/// player's own first.
fn damaged_weapons_told(career: &Career) -> Vec<String> {
    let lance = career
        .crew
        .iter()
        .filter(|p| !p.is_player && p.assigned_mech.is_some())
        .take(3);
    career
        .player()
        .into_iter()
        .chain(lance)
        .filter_map(|person| {
            let mech = career
                .hangar
                .iter()
                .find(|m| m.identity.is_some() && m.identity == person.assigned_mech)?;
            let said = match mech.damaged_weapons() {
                0 => return None,
                1 => "1 weapon is damaged and will not fire.".to_owned(),
                n => format!("{n} weapons are damaged and will not fire."),
            };
            Some(if person.is_player {
                said
            } else {
                format!("{}: {said}", career.mech_name(mech))
            })
        })
        .collect()
}

fn apply_damage(config: &mut MekConfig, sections: &[SectionReport; 8]) {
    for (piece, report) in config.pieces.iter_mut().zip(sections) {
        piece.armor = report.front_armor.max(0);
        piece.rear_armor = report.rear_armor.max(0);
        piece.internal = report.internal.max(0);
    }
}

#[cfg(test)]
fn restore(config: &mut MekConfig, reference: &MekConfig) {
    for (piece, authored) in config.pieces.iter_mut().zip(&reference.pieces) {
        piece.armor = authored.armor;
        piece.rear_armor = authored.rear_armor;
        piece.internal = authored.internal;
    }
}

fn sections_of(config: &MekConfig, reference: Option<&MekConfig>) -> Vec<SectionLine> {
    config
        .pieces
        .iter()
        .enumerate()
        .map(|(index, piece)| {
            let authored = reference.and_then(|r| r.pieces.get(index));
            SectionLine {
                name: SECTION_NAMES.get(index).copied().unwrap_or("Section"),
                front_armor: piece.armor,
                rear_armor: piece.rear_armor,
                internal: piece.internal,
                front_armor_max: authored.map_or(piece.armor, |p| p.armor),
                rear_armor_max: authored.map_or(piece.rear_armor, |p| p.rear_armor),
                internal_max: authored.map_or(piece.internal, |p| p.internal),
                destroyed: piece.internal <= 0 && piece.armor <= 0 && piece.rear_armor <= 0,
            }
        })
        .collect()
}

fn dispatch_line(d: &Dispatch) -> DispatchLine {
    DispatchLine {
        definition: d.definition.clone(),
        campaign_year: d.campaign_year,
        faction: d.faction.clone(),
        headline: proofread::correct(&d.definition, Field::News, &d.news)
            .lines()
            .chain(proofread::correct(&d.definition, Field::Body, &d.body).lines())
            .map(str::trim)
            .find(|l| !l.is_empty())
            .map_or_else(|| "Dispatch".to_owned(), |l| l.chars().take(96).collect()),
        unread: !d.read,
    }
}

fn offer_line(index: usize, offer: &Offer, source: &impl ResourceSource) -> OfferLine {
    let loaded = progression::load_offer(offer, source).ok();
    OfferLine {
        summary: offer
            .generated
            .as_ref()
            .and_then(|g| g.briefing.lines().next().map(str::to_owned)),
        refusal: offer.generation_error.clone(),
        index,
        definition: offer.definition.clone(),
        faction: offer.faction.clone(),
        random: offer.random,
        launchable: offer.launchable,
        award_a: loaded.as_ref().map_or(0, |c| c.award_a),
        campaign_year: loaded.as_ref().map_or(0, |c| c.campaign_year),
        terms: loaded
            .as_ref()
            .map(|c| terms_of(c, source))
            .unwrap_or_default(),
        scenario: loaded.map_or_else(String::new, |c| c.scenario),
        dates: calendar::offer_dates(offer, source),
    }
}

/// **What a contract's screens say of its terms before the mission is
/// flown** (item 25). A generated contract's terms are generated, and are
/// what it settles: its award and the salvage gate's answer. An authored
/// contract's are what it declares, its evaluation's fields and its
/// briefing's `Mission Pay:`, each the field's own text
/// ([`mercs_campaign::terms`]). What the debrief settles (the award fields,
/// the salvage gate) is not read here and is unchanged; the Jandex contract
/// declares 5,000,000 C-Bills and settles 0, as its story has it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Terms {
    /// A generated contract's pay (`award_a`) and whether its debrief may
    /// offer salvage. `None` for an authored contract.
    pub generated: Option<(i32, bool)>,
    /// What an authored contract's evaluation declares.
    pub declared: mercs_campaign::terms::Declared,
    /// What its mission's briefing declares as `Mission Pay:`.
    pub mission_pay: Option<String>,
    /// The declared maximum pay is the whole contract's, paid over its
    /// missions, from the audited table
    /// ([`mercs_campaign::terms::AUDITED_WHOLE_CONTRACT`]); never read out
    /// of the text.
    pub maximum_is_whole_contract: bool,
    /// How many of the lance its mission takes, where that is none or one
    /// (ADR 0330): the original's screens say so only when they refuse.
    pub lancemates: Option<&'static str>,
}

impl Terms {
    /// An authored contract's lines, label and the field's own text, in the
    /// evaluation's order with the mission's pay before the salvage rights.
    /// A field the contract does not declare is left out: never a computed 0
    /// or "none".
    #[must_use]
    pub fn declared_lines(&self) -> Vec<(&'static str, &str)> {
        let maximum = if self.maximum_is_whole_contract {
            "Maximum pay (whole contract)"
        } else {
            "Maximum pay"
        };
        [
            (maximum, self.declared.maximum_pay.as_deref()),
            ("Minimum pay", self.declared.minimum_pay.as_deref()),
            ("Mission pay", self.mission_pay.as_deref()),
            ("Salvage rights", self.declared.salvage_rights.as_deref()),
            ("Lancemates", self.lancemates),
        ]
        .into_iter()
        .filter_map(|(label, value)| value.map(|value| (label, value)))
        .collect()
    }

    /// The pay an offer's line names, with its verb: a generated contract's
    /// award, in the screen's own figures; an authored one's declared
    /// maximum pay, else its mission pay; `None` where it declares neither.
    /// A whole contract's maximum says so after the figure, which a narrow
    /// row keeps in sight: "pays 3,000,000 C-Bills plus bounty and bonus
    /// over the whole contract".
    #[must_use]
    pub fn offer_pays(&self, figure: impl Fn(i32) -> String) -> Option<String> {
        match self.generated {
            Some((pay, _)) => Some(format!("pays {}", figure(pay))),
            None => match (&self.declared.maximum_pay, &self.mission_pay) {
                (Some(maximum), _) if self.maximum_is_whole_contract => Some(format!(
                    "pays {} over the whole contract",
                    maximum.trim_end_matches('.')
                )),
                (Some(pay), _) | (None, Some(pay)) => Some(format!("pays {pay}")),
                (None, None) => None,
            },
        }
    }
}

/// [`Terms`] of a loaded contract.
pub(crate) fn terms_of(contract: &Contract, source: &impl ResourceSource) -> Terms {
    if contract.generated.is_some() {
        return Terms {
            generated: Some((contract.award_a, salvage::allowed(&contract.scenario))),
            ..Terms::default()
        };
    }
    let declared = mercs_campaign::terms::declared(&contract.body_text);
    let maximum_is_whole_contract = declared.maximum_pay.as_deref().is_some_and(|maximum| {
        mercs_campaign::terms::maximum_is_whole_contract(&contract.definition, maximum)
    });
    Terms {
        generated: None,
        declared,
        mission_pay: briefing_orders(contract, |name| source.briefing_orders(name))
            .and_then(|orders| mercs_campaign::terms::mission_pay(&orders)),
        maximum_is_whole_contract,
        lancemates: match lance_limit::of(contract, source) {
            0 => Some("none"),
            1 => Some("one"),
            _ => None,
        },
    }
}

/// [`Terms`] of a board's offer, as its line and its departure show them;
/// the default where the offer cannot load.
pub fn terms_of_offer(offer: &Offer, source: &impl ResourceSource) -> Terms {
    progression::load_offer(offer, source)
        .map(|contract| terms_of(&contract, source))
        .unwrap_or_default()
}

/// **An authored contract's briefing text**, proofread: the resource the
/// original's `0x100076EB` loads, the scene's first four characters and
/// `BRF1` (`sig1brf1`), and only where the archive has none, presentation
/// name 0, which is the briefing *movie*'s name. The two differ on 23 of
/// the 126 Titanium definitions whose scene has a briefing: on Sigurd's
/// missions and on
/// `MAS2`, `MASB`, `MASC`, `MASD` and `MASG` the movie is `NODATA`, which
/// names no text, and `IVA4CAM1` plays `IVA2BRF1`'s movie (item 28,
/// `docs/behavior/sigurd-contract-fields.md`).
pub(crate) fn briefing_orders(
    contract: &Contract,
    read: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let scene = contract
        .scenario
        .get(..4)
        .map(|prefix| format!("{prefix}brf1").to_ascii_lowercase());
    scene
        .into_iter()
        .chain(std::iter::once(contract.presentation_names[0].clone()))
        .find_map(|name| {
            read(&name).map(|raw| proofread::correct(&name, Field::Orders, &raw).into_owned())
        })
}

fn contract_detail(
    contract: &Contract,
    player: &str,
    company: &str,
    mode: Mode,
    source: &impl ResourceSource,
) -> ContractDetail {
    // Proofread for display (item 18): the contract keeps its text as read.
    // A generated mission's briefing matches no row and passes through.
    let body_text = proofread::correct(&contract.definition, Field::Body, &contract.body_text);
    let news_text = proofread::correct(&contract.definition, Field::News, &contract.news_text);
    ContractDetail {
        body_blocks: authored::layout(&body_text, authored::Names { player, company }),
        definition: contract.definition.clone(),
        faction: contract.faction_name().to_owned(),
        campaign_year: contract.campaign_year,
        scenario: contract.scenario.clone(),
        award_a: contract.award_a,
        award_b: contract.award_b,
        expense_period_multiplier: contract.expense_period_multiplier,
        news: authored_text(&news_text, player),
        body: authored_text(&body_text, player),
        salvage_allowed: salvage::contract_allowed(contract, mode),
        terms: terms_of(contract, source),
        mechs_for_sale: contract.offered.mechs.len(),
        people_offered: contract.offered.crew.len() + contract.offered.support.len(),
        items_for_sale: contract.offered.items.len(),
    }
}

fn lance_line(career: &Career, person: &Person, slot: usize) -> LanceLine {
    let mech = person
        .assigned_mech
        .and_then(|id| career.hangar.iter().find(|m| m.identity == Some(id)));
    LanceLine {
        slot,
        pilot: person.name.clone(),
        is_player: person.is_player,
        mech: mech.map(|m| career.mech_name(m)),
        model: mech
            .filter(|m| career.given_name(m.identity).is_some())
            .map(|m| m.model_name().to_owned()),
        tonnage: mech.map_or(0, |m| m.config.tonnage),
    }
}

/// The contract's faction, presentation name 4.
trait FactionName {
    fn faction_name(&self) -> &str;
}

impl FactionName for Contract {
    fn faction_name(&self) -> &str {
        self.presentation_names.get(4).map_or("", String::as_str)
    }
}

// ------------------------------------------------------------------- views

/// The current screen's view-model.
#[derive(Debug, Clone, PartialEq)]
pub enum View {
    StoryComplete,
    CancelContract,
    Cinematic(Option<Cinematic>),
    Departure(DepartureView),
    Takeoff,
    Title(TitleView),
    NewCareer(NewCareerForm),
    Bridge(BridgeView),
    MercNet(MercNetView),
    Contracts(ContractsView),
    Briefing(BriefingView),
    Personnel(PersonnelView),
    Salvage(SalvageView),
    Hangar(HangarView),
    MechLab(Box<MechLabView>),
    Repair(RepairView),
    Store(StoreView),
    /// The co-op page: drawn by the client from its lobby.
    Coop,
    Debrief(DebriefView),
    Ending(EndingView),
    Options(OptionsView),
    SaveLoad(SaveLoadView),
    Mission,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TitleView {
    pub has_saves: bool,
    pub career_open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TabView {
    pub tab: Tab,
    pub availability: Availability,
    pub selected: bool,
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopBar {
    /// The career's date as written (item 17): `15 July 3044`, an
    /// estimated month plainly (`August 3044`), or `3039 (month not on
    /// record)`. Empty with no career.
    pub date: String,
    pub unit_name: String,
    pub balance: i32,
    /// The linear mode hides the readout, as the sheet says.
    pub shows_balance: bool,
    pub place: String,
    pub tabs: Vec<TabView>,
    pub shows_tabs: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionLine {
    pub name: &'static str,
    pub front_armor: i32,
    pub rear_armor: i32,
    pub internal: i32,
    pub front_armor_max: i32,
    pub rear_armor_max: i32,
    pub internal_max: i32,
    pub destroyed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MechLine {
    pub identity: Option<Identity>,
    pub designation: String,
    /// What the shell calls the Mech: the name the player gave it (ADR
    /// 0290), else its model's own, [`Self::model`].
    pub display_name: String,
    /// **The model's own name**, its configuration's (`DC Awesome`), else
    /// its designation: shown beside [`Self::display_name`] where the two
    /// differ ([`Self::model_beside`]).
    pub model: String,
    pub chassis_key: String,
    pub tonnage: i32,
    pub era_year: i32,
    pub value: i32,
    pub repair_cost: i32,
    pub damaged: bool,
    pub pilot: Option<String>,
    pub sections: Vec<SectionLine>,
}

impl MechLine {
    /// **The model's name, where the Mech goes by another** (ADR 0290):
    /// what a screen shows beside or beneath a name the player gave it.
    /// `None` where the two are one.
    #[must_use]
    pub fn model_beside(&self) -> Option<&str> {
        (self.display_name != self.model).then_some(self.model.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attention {
    pub line: String,
    pub detail: String,
    pub tab: Tab,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchLine {
    pub definition: String,
    pub campaign_year: i32,
    pub faction: String,
    pub headline: String,
    pub unread: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BridgeView {
    pub history_from_founding: bool,
    pub unit_name: String,
    pub commander: String,
    pub balance: i32,
    pub mode: Mode,
    pub rules_preset: Preset,
    pub definition: String,
    pub campaign_year: i32,
    pub faction: String,
    pub contracts_completed: u32,
    pub missions_flown: u32,
    pub pilots: usize,
    pub pilots_unseated: usize,
    pub support: usize,
    pub mechs: Vec<MechLine>,
    pub mechs_damaged: usize,
    pub storage_used: i32,
    pub storage_capacity: i32,
    pub attention: Vec<Attention>,
    pub latest: Option<DispatchLine>,
    pub board_open: bool,
    /// The current date, and a deployed company's contract dates.
    pub calendar: CalendarView,
}

impl Default for BridgeView {
    fn default() -> Self {
        Self {
            history_from_founding: false,
            unit_name: String::new(),
            commander: String::new(),
            balance: 0,
            mode: Mode::MercenaryCommander,
            rules_preset: Preset::Enhanced,
            definition: String::new(),
            campaign_year: 0,
            faction: String::new(),
            contracts_completed: 0,
            missions_flown: 0,
            pilots: 0,
            pilots_unseated: 0,
            support: 0,
            mechs: Vec::new(),
            mechs_damaged: 0,
            storage_used: 0,
            storage_capacity: STORAGE_CAPACITY,
            attention: Vec::new(),
            latest: None,
            board_open: false,
            calendar: CalendarView::default(),
        }
    }
}

/// What MercNet's reading pane says above a dispatch that carries no news:
/// the placeholder sentence the developers left in 55 Titanium definitions
/// (`SIG1CAM1` among them) is dropped (item 15), and the pane says so rather
/// than showing nothing (item 28).
pub const NO_NEWS: &str = "No news with this contract.";

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MercNetView {
    pub dispatches: Vec<DispatchLine>,
    pub selected: usize,
    pub selected_dispatch: Option<Dispatch>,
    /// The selected dispatch's news and contract text, laid out.
    pub news: Vec<Block>,
    pub body: Vec<Block>,
    pub unread: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfferLine {
    pub summary: Option<String>,
    pub refusal: Option<String>,
    pub index: usize,
    pub definition: String,
    pub faction: String,
    pub random: bool,
    pub launchable: bool,
    pub award_a: i32,
    /// What the offer's line says of its pay (item 25).
    pub terms: Terms,
    pub campaign_year: i32,
    pub scenario: String,
    /// The offer's own period: its listed dates, a generated mission's one
    /// month, or that no dates are on record.
    pub dates: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContractDetail {
    pub definition: String,
    pub faction: String,
    pub campaign_year: i32,
    pub scenario: String,
    pub award_a: i32,
    pub award_b: i32,
    pub expense_period_multiplier: i32,
    pub news: String,
    pub body: String,
    /// The body, laid out.
    pub body_blocks: Vec<Block>,
    /// The salvage gate's answer, which the debrief settles by. The screens
    /// before a mission show [`Self::terms`] instead (item 25).
    pub salvage_allowed: bool,
    /// The terms the screens before the mission show.
    pub terms: Terms,
    pub mechs_for_sale: usize,
    pub people_offered: usize,
    pub items_for_sale: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ContractsView {
    pub board_open: bool,
    pub offers: Vec<OfferLine>,
    /// The offer picked; none until the player picks one, unless the board
    /// has only the one ([`Shell::picked_offer`]).
    pub selected: Option<usize>,
    /// The picked offer's contract, or the held one on a closed board.
    pub detail: Option<ContractDetail>,
    pub mission_pending: bool,
    /// The current date and, on an open board, what taking the picked
    /// offer would mean for the date and for the other offers.
    pub calendar: CalendarView,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanceLine {
    pub slot: usize,
    pub pilot: String,
    pub is_player: bool,
    /// The Mech as the shell calls it: its given name, else its model's.
    pub mech: Option<String>,
    /// The model's own name where the Mech has a given one (ADR 0290), to
    /// show beside it; `None` otherwise.
    pub model: Option<String>,
    pub tonnage: i32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BriefingView {
    /// The orders as plain text, both pages run together.
    pub orders: Option<String>,
    /// The briefing's first page, laid out; the contract's own text when
    /// the briefing resource is missing.
    pub orders_page: Vec<Block>,
    /// The second page, the *MechWarrior's Campaign Journal*, which the
    /// original's briefing shows by its page toggle (`0x1005A59A` case 1).
    pub journal: Option<Vec<Block>>,
    /// The journal page is the one shown.
    pub journal_open: bool,
    pub video: String,
    pub detail: ContractDetail,
    pub lance: Vec<LanceLine>,
    /// What the mission allows of the lance and who stays behind, where it
    /// allows less than the whole (ADR 0330).
    pub lance_limit: Option<String>,
    /// What becomes of the company's aerotech pilot on this mission, where
    /// it has one.
    pub aerotech: Option<String>,
    /// The weapons of the lance that are damaged and will not fire (ADR
    /// 0336), a line a Mech. It launches all the same.
    pub damaged: Vec<String>,
    pub can_launch: bool,
    pub refusal: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonLine {
    pub records: Option<mercs_campaign::records::PilotStats>,
    pub support_selected: bool,
    pub identity: Option<Identity>,
    pub name: String,
    pub is_player: bool,
    pub salary: i32,
    pub attributes: [i16; 8],
    pub assigned: Option<String>,
    pub biography: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PersonnelView {
    pub history_from_founding: bool,
    pub can_hire: bool,
    pub can_release: bool,
    pub support_toggle_available: bool,
    /// Whether a hired aerotech pilot flies the next mission, in words.
    pub support_line: String,
    /// Whether he does, so that a page can say how he is ordered there.
    pub support_flies: bool,
    pub family: PersonnelFamily,
    pub query: String,
    pub selected_support: usize,
    /// None once the picked one is hired, until another is picked.
    pub selected_offered: Option<usize>,
    pub salary_rate: i32,
    pub settlement_expenses: i32,
    pub deployment: Vec<LanceLine>,
    /// The next mission's limit on the lance: [`BriefingView::lance_limit`].
    pub lance_limit: Option<String>,
    pub crew: Vec<PersonLine>,
    pub support: Vec<PersonLine>,
    pub offered_crew: Vec<PersonLine>,
    pub offered_support: Vec<PersonLine>,
    /// Identity, display name, assigned crew.
    pub mechs: Vec<(Option<Identity>, String, Option<Identity>)>,
    pub selected_person: usize,
    pub selected_mech: usize,
    pub crew_capacity: usize,
    pub support_capacity: usize,
}

/// One row of either hangar list: a Mech, the figure its button moves,
/// and the index the matching [`Shell`] action takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HangarRow {
    pub list: BayList,
    /// The position the row's action names: an index into the contract's
    /// `offered.mechs` for [`Shell::buy_mech`], and into the career's
    /// hangar for an owned row, whose [`Shell::sell_mech`] takes
    /// `mech.identity` instead.
    pub index: usize,
    pub mech: MechLine,
    pub loadout: HangarLoadout,
    /// The money the row's button moves. On a FOR SALE row this is the
    /// asking price, `lab::bay_price`, which is the same figure as
    /// `mech.value`. On an OWNED row it is the **sale credit**, 60% of
    /// the valuation truncated, which is what the sale pays and is
    /// therefore smaller than `mech.value`. Draw this one, never the
    /// valuation, beside a SELL button.
    pub price: i32,
    /// Whether the balance covers a FOR SALE row's price, by the same
    /// comparison the bay's own gate makes. Always true on an OWNED row,
    /// which pays rather than charges. It disables a button; it does not
    /// decide the transaction, which the engine does.
    pub affordable: bool,
}

/// The hangar: the contract's Mechs for sale, the career's own, and the
/// one row the detail pane draws and the stacked readout prices.
///
/// The screen never pre-tests a refusal. `can_buy` and `affordable` say
/// what to grey out; the answer that matters comes back from
/// [`Shell::buy_mech`] as a notice, in the engine's own order — no such
/// record before the bay's twelve before the price.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HangarView {
    pub market_available: bool,
    /// The contract's offered Mechs, in `offered.mechs` order. No row
    /// here carries a pilot name, whatever its record holds.
    pub for_sale: Vec<HangarRow>,
    /// The career's hangar, in its own order.
    pub owned: Vec<HangarRow>,
    /// The row marked on each list; none on the list a Mech has just been
    /// bought or sold from, until the player picks another.
    pub selected_for_sale: Option<usize>,
    pub selected_owned: Option<usize>,
    /// Which list the detail pane and the readout follow.
    pub focus: BayList,
    /// That row, already resolved; `None` when both lists are empty.
    pub selected: Option<HangarRow>,
    /// The stacked readout's FUNDS row.
    pub balance: i32,
    /// Its PRICE row: what `selected` costs or returns, and zero with
    /// nothing selected.
    pub price: i32,
    /// Its BAL row: the balance the selected row's action would leave.
    pub balance_after: i32,
    pub hangar_used: usize,
    pub hangar_capacity: usize,
    /// The bay's gate as the engine reads it: the hangar count **equals**
    /// twelve. An equality, not a bound.
    pub hangar_full: bool,
    pub can_buy: bool,
    /// Why BUY is dark on a for-sale row, or `None` when it is live or
    /// when BUY is not offered at all. Decided beside [`Self::can_buy`]
    /// from one conjunction, so a screen never has to restate the gate to
    /// say what stopped it.
    pub buy_refusal: Option<&'static str>,
    pub can_sell: bool,
    /// [`MARKET_NOTE`], for the screen to print over the FOR SALE list.
    pub market_note: &'static str,
}

impl Default for HangarView {
    fn default() -> Self {
        Self {
            market_available: false,
            for_sale: Vec::new(),
            owned: Vec::new(),
            selected_for_sale: Some(0),
            selected_owned: Some(0),
            focus: BayList::default(),
            selected: None,
            balance: 0,
            price: 0,
            balance_after: 0,
            hangar_used: 0,
            hangar_capacity: HANGAR_CAPACITY,
            hangar_full: false,
            can_buy: false,
            buy_refusal: None,
            can_sell: false,
            market_note: MARKET_NOTE,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DebriefView {
    pub record: Option<DebriefRecord>,
    pub balance: i32,
    /// The outcome's own text, read for the record; `None` without one.
    pub text: Option<DebriefText>,
    /// The news page is the one shown.
    pub news_open: bool,
    /// What the won contract hands over as the debrief is left
    /// ([`mercs_campaign::awards`]), a line each; empty where nothing.
    pub awards: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndingView {
    pub history_from_founding: bool,
    pub unit_name: String,
    pub mode: Mode,
    pub balance: i32,
    pub net_worth: i32,
    pub threshold: i32,
    pub resource: &'static str,
    /// What became of the pilot, where the career ended on a mission it
    /// lost: said in place of the company's worth (never under Classic).
    pub defeat: Option<&'static str>,
    pub contracts_completed: u32,
    pub missions_flown: u32,
}

impl Default for EndingView {
    fn default() -> Self {
        Self {
            history_from_founding: false,
            unit_name: String::new(),
            mode: Mode::MercenaryCommander,
            balance: 0,
            net_worth: 0,
            threshold: ending::RICH_THRESHOLD,
            resource: ending::POOR_ENDING,
            defeat: None,
            contracts_completed: 0,
            missions_flown: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OptionsView {
    pub ruleset: Ruleset,
    pub rules_preset: Preset,
    pub presentation_preset: Preset,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SaveLoadView {
    pub slots: Vec<SlotSummary>,
    /// None once the selected save is deleted, until another is picked.
    pub selected: Option<usize>,
    pub current_slot: Option<String>,
    pub can_save: bool,
    pub slot_name_entry: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell() -> Shell {
        Shell::new(SaveStore::new(PathBuf::from(
            "no-such-directory-for-mercs-saves",
        )))
    }

    #[test]
    fn authored_text_joins_lines_keeps_paragraphs_and_drops_the_marks() {
        let raw = "\\\\cTITLE\\n\\nDear \\p, the unit is searching for a few\\nexperienced pilots.\\n\\n\\tWorld:\\t\\tVenaria\\n";
        assert_eq!(
            authored_text(raw, "Kell"),
            "TITLE\nDear Kell, the unit is searching for a few experienced pilots.\n    World:        Venaria"
        );
    }

    #[test]
    fn the_tab_bar_names_what_is_built_later_and_what_the_linear_mode_locks() {
        assert_eq!(
            Tab::MechLab.availability(Mode::MercenaryCommander),
            Availability::Open
        );
        assert_eq!(
            Tab::Store.availability(Mode::MercenaryCommander),
            Availability::Open
        );
        // The bay is built; the linear mode still has no money for it,
        // and that arm stays above the open one.
        assert_eq!(
            Tab::Hangar.availability(Mode::MercenaryCommander),
            Availability::Open
        );
        assert_eq!(
            Tab::Hangar.availability(Mode::Mercenary),
            Availability::Locked("Mercenary mode")
        );
        assert_eq!(
            Tab::Repair.availability(Mode::Mercenary),
            Availability::Open
        );
        assert!(!Screen::Title.shows_tabs() && !Screen::Briefing.shows_tabs());
        assert!(Screen::Bridge.shows_tabs() && Screen::Options.shows_tabs());
        assert!(Screen::Hangar.shows_tabs());
        assert_eq!(Screen::Hangar.tab(), Some(Tab::Hangar));
    }

    /// **The title's pages go back to the title; the Bridge's to the Bridge.**
    /// The same options and saves open from both. From the title they are
    /// the main menu's, without tabs, even with a career open behind it, and
    /// moving between them keeps that; from the Bridge they are the career's.
    #[test]
    fn a_page_goes_back_to_where_it_was_opened_from() {
        let mut shell = shell();
        shell.career = Some(Career::new(Mode::MercenaryCommander, "s", "u", "p", 0));
        shell.screen = Screen::Title;
        shell.open_options();
        assert!(shell.in_main_menu() && !shell.top_bar().shows_tabs);
        shell.open_saves();
        assert!(
            shell.in_main_menu(),
            "a page opened from a page stays the menu's"
        );
        shell.back();
        assert_eq!(shell.screen, Screen::Title);
        shell.new_career();
        shell.back();
        assert_eq!(shell.screen, Screen::Title, "not the Bridge behind it");
        // The title's own BACK TO THE BRIDGE is still the way on.
        shell.back();
        assert_eq!(shell.screen, Screen::Bridge);

        for open in [Shell::open_options, Shell::open_saves] {
            shell.screen = Screen::Bridge;
            open(&mut shell);
            assert!(!shell.in_main_menu() && shell.top_bar().shows_tabs);
            shell.back();
            assert_eq!(shell.screen, Screen::Bridge);
        }
    }

    #[test]
    fn new_company_keeps_the_selected_music_unless_the_preset_changes() {
        let mut title = Ruleset::CLASSIC;
        title.presentation.soundtrack = Soundtrack::Remade;
        title.presentation.music_loop = MusicLoop::Seamless;
        assert_eq!(new_company_rules(Preset::Classic, title), title);
        assert_eq!(
            new_company_rules(Preset::Enhanced, Ruleset::CLASSIC),
            Ruleset::ENHANCED
        );
    }

    #[test]
    fn a_tab_needs_a_career_and_a_later_tab_leaves_a_notice() {
        let mut shell = shell();
        assert_eq!(shell.select_tab(Tab::Repair), Effect::None);
        assert_eq!(shell.take_notice().as_deref(), Some("No career is open."));
        shell.career = Some(Career::new(Mode::MercenaryCommander, "s", "u", "p", 0));
        shell.screen = Screen::Bridge;
        shell.select_tab(Tab::Store);
        assert_eq!(shell.take_notice(), None);
        assert_eq!(shell.screen, Screen::Store);
        shell.select_tab(Tab::Repair);
        assert_eq!(shell.screen, Screen::Repair);
        shell.select_tab(Tab::Hangar);
        assert_eq!(shell.screen, Screen::Hangar);
        assert_eq!(shell.take_notice(), None);
    }

    // ------------------------------------------------------------- the bay

    /// No archive behind it: every lookup misses, so a Mech line carries
    /// the career's own configuration and no reference deficiency, which
    /// is all the bay's view-model needs.
    pub(super) struct NoSource;

    impl ResourceSource for NoSource {
        fn definition(&self, _: &str) -> Option<mercs_formats::campaign::Definition> {
            None
        }
        fn mek(&self, _: &str) -> Option<MekConfig> {
            None
        }
        fn person(&self, _: &str) -> Option<mercs_campaign::progression::AuthoredPerson> {
            None
        }
    }

    /// A career standing in the bay, with `balance` C-bills and `offered`
    /// Mechs on the market.
    ///
    /// The designation's first three characters are the chassis key the
    /// valuation looks up, and `hch` is deliberate: 14 of the 71 rows
    /// carry `base_value: 0`, `urb` among them, and a Mech that prices at
    /// nothing would let a broken money gate pass.
    pub(super) fn bay(balance: i32, offered: usize) -> Shell {
        let mut shell = shell();
        let mut contract = blank_contract();
        for n in 0..offered {
            contract.offered.mechs.push(mech(&format!("hch{n:02}std")));
        }
        shell.career = Some(Career::new(
            Mode::MercenaryCommander,
            "s",
            "u",
            "p",
            balance,
        ));
        shell.contract = Some(contract);
        shell.screen = Screen::Hangar;
        shell
    }

    fn hangar_view_of(shell: &Shell) -> HangarView {
        match shell.view(&NoSource) {
            View::Hangar(view) => view,
            other => panic!("the hangar screen built {other:?}"),
        }
    }

    #[test]
    fn bay_tabs_keep_separate_selections_and_allow_empty_lists() {
        let mut shell = bay(400_000_000, 4);
        shell.buy_mech(0);
        shell.buy_mech(0);
        shell.select_mech(1);
        shell.select_for_sale(1);
        let original = shell.career.clone();
        for list in [BayList::Owned, BayList::ForSale, BayList::Owned] {
            shell.select_bay(list);
            let view = hangar_view_of(&shell);
            assert_eq!(view.focus, list);
            assert_eq!(
                view.selected.as_ref().map(|r| (r.list, r.index)),
                Some((list, 1))
            );
            assert_eq!(
                (view.selected_owned, view.selected_for_sale),
                (Some(1), Some(1))
            );
        }
        assert_eq!(shell.career, original, "switching tabs is selection only");
        shell.career.as_mut().unwrap().hangar.clear();
        let view = hangar_view_of(&shell);
        assert_eq!(view.focus, BayList::Owned);
        assert!(view.selected.is_none() && !view.can_buy && !view.can_sell);
        shell.select_bay(BayList::ForSale);
        assert!(hangar_view_of(&shell).selected.is_some());
        shell.contract.as_mut().unwrap().offered.mechs.clear();
        let view = hangar_view_of(&shell);
        assert_eq!(view.focus, BayList::ForSale);
        assert!(view.selected.is_none() && !view.can_buy && !view.can_sell);
    }

    fn seat_the_commander(shell: &mut Shell, mech: Identity) {
        let career = shell.career.as_mut().expect("a career");
        let player = career.player().and_then(|p| p.identity).expect("a player");
        personnel::assign(career, player, mech).expect("the seat");
    }

    #[test]
    fn a_purchase_debits_the_price_and_moves_the_mech_into_the_bay() {
        let mut shell = bay(3_000_000, 2);
        let price = lab::bay_price(&shell.contract.as_ref().unwrap().offered.mechs[0], 3050);
        assert!(price > 0, "the test Mech must cost something");
        let view = hangar_view_of(&shell);
        assert_eq!(view.for_sale.len(), 2);
        assert_eq!((view.price, view.balance_after), (price, 3_000_000 - price));
        assert!(view.can_buy && !view.can_sell);

        assert_eq!(shell.buy_mech(0), Effect::None);
        assert_eq!(shell.take_notice(), None);
        let career = shell.career.as_ref().unwrap();
        assert_eq!(career.balance, 3_000_000 - price);
        assert_eq!(career.hangar.len(), 1);
        // The bay stamps a fresh identity and clears the crew handle.
        assert!(career.hangar[0].identity.is_some());
        assert_eq!(career.hangar[0].assigned_crew, None);
        assert_eq!(shell.contract.as_ref().unwrap().offered.mechs.len(), 1);
    }

    #[test]
    fn a_sale_credits_sixty_per_cent_of_the_valuation_and_empties_the_seat() {
        let mut shell = bay(3_000_000, 1);
        shell.buy_mech(0);
        let identity = shell.career.as_ref().unwrap().hangar[0].identity.unwrap();
        seat_the_commander(&mut shell, identity);
        let balance = shell.career.as_ref().unwrap().balance;
        let value = lab::valuation(&shell.career.as_ref().unwrap().hangar[0], 3050);

        // The OWNED row prices the sale, not the book value: the two are
        // different numbers for the same Mech.
        shell.select_mech(0);
        let view = hangar_view_of(&shell);
        assert_eq!(view.owned[0].mech.value, value);
        assert_eq!(
            view.owned[0].price,
            (value as f32 * lab::SALE_FACTOR).trunc() as i32
        );
        assert!(view.owned[0].price < value);
        assert_eq!(
            (view.focus, view.price),
            (BayList::Owned, view.owned[0].price)
        );
        assert_eq!(view.balance_after, balance + view.owned[0].price);
        assert!(view.can_sell && !view.can_buy);

        let credit = view.owned[0].price;
        assert_eq!(shell.sell_mech(identity), Effect::None);
        assert_eq!(shell.take_notice(), None);
        let career = shell.career.as_ref().unwrap();
        assert_eq!(career.balance, balance + credit);
        assert!(career.hangar.is_empty());
        // The pilot is out of the seat.
        assert!(career.crew.iter().all(|p| p.assigned_mech.is_none()));
        assert_eq!(shell.contract.as_ref().unwrap().offered.mechs.len(), 1);
    }

    #[test]
    fn the_bay_refuses_the_thirteenth_mech_at_the_equality_against_twelve() {
        let mut shell = bay(100_000_000, HANGAR_CAPACITY + 1);
        for _ in 0..HANGAR_CAPACITY {
            assert_eq!(shell.buy_mech(0), Effect::None);
            assert_eq!(shell.take_notice(), None);
        }
        let career = shell.career.as_ref().unwrap();
        assert_eq!(career.hangar.len(), HANGAR_CAPACITY);
        let balance = career.balance;

        shell.buy_mech(0);
        assert_eq!(
            shell.take_notice().as_deref(),
            Some("The bay already holds its 12 Mechs.")
        );
        assert_eq!(shell.career.as_ref().unwrap().balance, balance);
        assert_eq!(shell.contract.as_ref().unwrap().offered.mechs.len(), 1);

        // The engine tests the record before the bay's twelve: a full bay
        // and an index off the end answers "no such Mech", and the screen
        // says what came back rather than pre-testing the gate itself.
        shell.buy_mech(99);
        assert_eq!(shell.take_notice().as_deref(), Some("No such Mech."));

        let view = hangar_view_of(&shell);
        assert!(view.hangar_full && !view.can_buy);
        assert_eq!(
            (view.hangar_used, view.hangar_capacity),
            (HANGAR_CAPACITY, HANGAR_CAPACITY)
        );
    }

    #[test]
    fn a_mech_the_balance_does_not_cover_is_refused_and_nothing_moves() {
        let mut shell = bay(10, 1);
        let price = lab::bay_price(&shell.contract.as_ref().unwrap().offered.mechs[0], 3050);
        let view = hangar_view_of(&shell);
        assert!(!view.for_sale[0].affordable && !view.can_buy);

        shell.buy_mech(0);
        assert_eq!(
            shell.take_notice(),
            Some(format!("{price} C-bills is more than the balance of 10."))
        );
        let career = shell.career.as_ref().unwrap();
        assert!(career.hangar.is_empty());
        assert_eq!(career.balance, 10);
        assert_eq!(shell.contract.as_ref().unwrap().offered.mechs.len(), 1);
    }

    /// **A dark BUY always says why.** The screen used to mirror
    /// `can_buy`'s conjunction to print a reason, so a term added to one
    /// and not the other greyed the button silently — and the linear
    /// mode's gate, which `Shell::buy_mech` applies and `can_buy` did
    /// not, was already such a term. The two now come from one decision,
    /// and this walks every way the bay can refuse.
    #[test]
    fn a_dark_buy_button_always_carries_its_reason() {
        // Unaffordable.
        let shell = bay(10, 1);
        let view = hangar_view_of(&shell);
        assert!(!view.can_buy);
        assert_eq!(
            view.buy_refusal,
            Some("The balance will not cover the price.")
        );

        // Full at the equality against twelve, and affordable.
        let mut shell = bay(400_000_000, 13);
        for _ in 0..HANGAR_CAPACITY {
            shell.buy_mech(0);
        }
        shell.select_for_sale(0);
        let view = hangar_view_of(&shell);
        assert!(view.hangar_full && !view.can_buy);
        assert_eq!(
            view.buy_refusal,
            Some("The bay holds twelve Mechs. Sell one before buying another.")
        );

        // Live: a reason would be a lie.
        let shell = bay(400_000_000, 1);
        let view = hangar_view_of(&shell);
        assert!(view.can_buy);
        assert_eq!(view.buy_refusal, None);

        // An owned row offers no BUY at all, so it carries no refusal.
        let mut shell = bay(400_000_000, 1);
        shell.buy_mech(0);
        shell.select_mech(0);
        let view = hangar_view_of(&shell);
        assert_eq!(view.focus, BayList::Owned);
        assert!(!view.can_buy && view.can_sell);
        assert_eq!(view.buy_refusal, None);

        // The linear mode refuses in `buy_mech`; the view must say so
        // rather than leaving the button dark and silent.
        let mut shell = bay(400_000_000, 1);
        shell.career.as_mut().unwrap().mode = Mode::Mercenary;
        let view = hangar_view_of(&shell);
        assert!(!view.can_buy);
        assert_eq!(
            view.buy_refusal,
            Some("The bay is locked in Mercenary mode.")
        );
        shell.buy_mech(0);
        assert_eq!(
            shell.take_notice(),
            Some("The bay is locked in Mercenary mode.".to_owned())
        );
    }

    #[test]
    fn a_for_sale_row_never_names_a_pilot_who_is_still_on_the_roster() {
        let mut shell = bay(3_000_000, 1);
        shell.buy_mech(0);
        let identity = shell.career.as_ref().unwrap().hangar[0].identity.unwrap();
        seat_the_commander(&mut shell, identity);
        assert_eq!(
            hangar_view_of(&shell).owned[0].mech.pilot.as_deref(),
            Some("p")
        );

        shell.sell_mech(identity);
        // The sale clears the crew record's seat and leaves the sold
        // Mech's own crew handle set, which only the next purchase
        // resets. The commander is back on the roster, so resolving that
        // identity would print a live name on a Mech the company no
        // longer owns.
        let sold = &shell.contract.as_ref().unwrap().offered.mechs[0];
        assert_eq!(sold.assigned_crew, Some(0));
        let view = hangar_view_of(&shell);
        assert_eq!(view.for_sale.len(), 1);
        assert_eq!(view.for_sale[0].mech.pilot, None);
        // And the market says it is the contract's, not the company's.
        assert_eq!(view.market_note, MARKET_NOTE);
    }

    #[test]
    fn the_bay_needs_a_career_and_a_contract_and_is_shut_in_the_linear_mode() {
        let mut shell = shell();
        shell.buy_mech(0);
        assert_eq!(shell.take_notice().as_deref(), Some("No career is open."));
        shell.career = Some(Career::new(Mode::MercenaryCommander, "s", "u", "p", 0));
        shell.sell_mech(0);
        assert_eq!(shell.take_notice().as_deref(), Some("No contract is open."));
        shell.career = Some(Career::new(Mode::Mercenary, "s", "u", "p", 0));
        shell.contract = Some(blank_contract());
        shell.buy_mech(0);
        assert_eq!(
            shell.take_notice().as_deref(),
            Some("The bay is locked in Mercenary mode.")
        );
    }

    #[test]
    fn a_preset_on_the_options_page_sets_the_rules_and_a_switch_makes_it_custom() {
        let mut shell = shell();
        use mercs_campaign::ruleset::MachineGunRounds;
        shell.set_rules_preset(Preset::Enhanced);
        assert_eq!(
            shell.ruleset.rules.machine_gun_rounds,
            MachineGunRounds::Three
        );
        shell.set_rules_preset(Preset::Classic);
        assert_eq!(shell.ruleset.rules.preset(), Preset::Classic);
        assert_eq!(
            shell.ruleset.rules.machine_gun_rounds,
            MachineGunRounds::One
        );
        shell.set_weapon_fire(Ruleset::ENHANCED.rules.weapon_fire);
        assert_eq!(shell.ruleset.rules.preset(), Preset::Custom);
        shell.set_presentation_preset(Preset::Classic);
        assert_eq!(shell.ruleset.presentation.preset(), Preset::Classic);
    }

    #[test]
    fn damage_written_back_is_clamped_and_restore_takes_the_authored_values() {
        let mut config = blank_config();
        let mut reference = blank_config();
        for _ in 0..8 {
            config.pieces.push(piece(0, 0, 0));
            reference.pieces.push(piece(20, 8, 15));
        }
        let mut sections = [SectionReport::default(); 8];
        sections[1] = SectionReport {
            front_armor: -3,
            rear_armor: 2,
            internal: 7,
        };
        apply_damage(&mut config, &sections);
        assert_eq!(
            (
                config.pieces[1].armor,
                config.pieces[1].rear_armor,
                config.pieces[1].internal
            ),
            (0, 2, 7)
        );
        restore(&mut config, &reference);
        assert_eq!(config.pieces[1].armor, 20);
        assert_eq!(config.pieces[7].internal, 15);
    }

    #[test]
    fn a_save_cannot_be_taken_with_a_mission_pending() {
        let mut shell = shell();
        assert!(!shell.can_save());
        shell.career = Some(Career::new(Mode::MercenaryCommander, "s", "u", "p", 0));
        assert!(shell.can_save());
        let mut contract = blank_contract();
        contract.mission_pending = true;
        shell.contract = Some(contract);
        assert!(!shell.can_save());
    }

    #[test]
    fn the_launch_needs_the_commander_seated_and_takes_the_seated_crew() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        let contract = blank_contract();
        assert!(build_launch(&career, &contract, Ruleset::ENHANCED, lance_limit::LANCE).is_err());
        let mut mech = mech("Urb00std");
        mech.identity = Some(career.allocate_identity());
        career.hangar.push(mech);
        seat_player_if_unseated(&mut career);
        let launch =
            build_launch(&career, &contract, Ruleset::ENHANCED, lance_limit::LANCE).unwrap();
        assert_eq!(launch.scene, "urb1scn1");
        assert_eq!(launch.player.person, Some(0));
        assert!(launch.lance.is_empty());
        // The deploy chain fills the player's `-1` slots with the defaults.
        assert!(launch.player.attributes.iter().all(|a| *a >= 0));
    }

    /// **Each lance mate's own block crosses the seam**, in lance order: a
    /// negative slot takes the default table's value, a zero survives for the
    /// spawn conversion to substitute, and the lance slot seed never shows.
    #[test]
    fn the_launch_carries_each_lance_mates_deployed_attributes() {
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 0);
        let contract = blank_contract();
        let mut player_mech = mech("Urb00std");
        player_mech.identity = Some(career.allocate_identity());
        career.hangar.push(player_mech);
        seat_player_if_unseated(&mut career);
        let stored: [[i16; 8]; 2] = [
            [3, 500, 400, 300, 4, 1, 6, 2],
            [-1, 0, 250, -1, 2, 2, 3, 17],
        ];
        for (wing, attributes) in stored.into_iter().enumerate() {
            let mut crewed = mech("Urb00std");
            let mech_identity = career.allocate_identity();
            crewed.identity = Some(mech_identity);
            career.hangar.push(crewed);
            let person_identity = career.allocate_identity();
            career.crew.push(Person {
                resource: None,
                name: format!("Wing {wing}"),
                identity: Some(person_identity),
                assigned_mech: None,
                attributes,
                salary: 0,
                text_a: String::new(),
                text_b: String::new(),
                biography: String::new(),
                is_player: false,
            });
            personnel::assign(&mut career, person_identity, mech_identity).unwrap();
        }
        let launch =
            build_launch(&career, &contract, Ruleset::ENHANCED, lance_limit::LANCE).unwrap();
        let seats: Vec<[i16; 8]> = launch.lance.iter().map(|seat| seat.attributes).collect();
        assert_eq!(
            seats,
            [
                [3, 500, 400, 300, 4, 1, 6, 2],
                [1, 0, 250, 400, 2, 2, 3, 17]
            ]
        );
    }

    pub(super) fn blank_contract() -> Contract {
        Contract {
            generated: None,
            definition: "urb1cam1".into(),
            campaign_year: 3050,
            header_scalar: 0,
            award_a: 0,
            award_b: 0,
            objective_rates: [0; 3],
            expense_period_multiplier: 1,
            campaign_type_selector: 1,
            scenario: "urb1scn1".into(),
            presentation_names: Default::default(),
            success_successors: Vec::new(),
            failure_successors: Vec::new(),
            news_text: String::new(),
            body_text: String::new(),
            offered: Default::default(),
            offers: Vec::new(),
            chosen_offer: None,
            board_open: false,
            mission_pending: false,
            last_mission_success: false,
        }
    }

    pub(super) fn mech(name: &str) -> Mech {
        Mech {
            repair_levels: None,
            repair_config: None,
            group_fire: Default::default(),
            weapon_sets: Default::default(),
            damaged_parts: Default::default(),
            identity: None,
            chassis_key: name.chars().take(3).collect(),
            designation: name.into(),
            era_year: 3025,
            technology_base: 1,
            assigned_crew: None,
            pending_change: false,
            lab_committed: false,
            config: blank_config(),
        }
    }

    fn blank_config() -> MekConfig {
        MekConfig {
            tonnage: 30,
            movement: 0,
            jump: 0,
            base_cooling: 0,
            weapon_count: 0,
            ammunition_count: 0,
            pieces: Vec::new(),
            weapons: Vec::new(),
            ammunition: Vec::new(),
            display_name: "Test".into(),
            trailer_unknown: [0; 5],
            trailing_bytes: 0,
        }
    }

    fn piece(armor: i32, rear_armor: i32, internal: i32) -> mercs_formats::mek::MekPiece {
        mercs_formats::mek::MekPiece {
            armor,
            rear_armor,
            internal,
            critical_slots: [0; 12],
            critical_slot_count: 0,
            location_metadata: 0,
        }
    }
}
