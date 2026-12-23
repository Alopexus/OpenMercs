// **The touch shell's pages of board 2** (lane wr9-touch2; the board is
// `docs/design/touch-shell/touch-board-2.md`, its artboards beside it in
// `touch-kit-a-canvas/`): MercNet, Contracts, Briefing, Depart Starport,
// the movies, Debrief and the pages that ask once, laid out on the kit's
// 960 x 440 frame (`ui::touch::kit`) when the host fits it.
//
// **No second copy of a page's logic.** A page here draws and answers what
// was pressed, an [`Act`]; `screens::draw` applies it with the same `Shell`
// calls the desktop page makes. The views are the shell's own.

use super::*;
use crate::ui::touch::kit::{self, Face, Frame, Kind};

/// **What a touch page's press asks for**, applied by `screens::draw` with
/// the desktop page's own `Shell` call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
    /// MercNet: a dispatch row (`select_dispatch`).
    SelectDispatch(usize),
    /// MercNet: MARK ALL READ.
    MarkAllRead,
    /// Contracts: an offer row (`select_offer`).
    SelectOffer(usize),
    /// Contracts: ACCEPT · TO BRIEFING, TO BRIEFING or CONTINUE CONTRACT
    /// (`accept_offer`).
    Accept,
    /// Briefing: ORDERS (false) or JOURNAL (true) (`briefing_page`).
    BriefingPage(bool),
    /// Briefing: STAND DOWN; Depart: BACK TO PREPARATION (`stand_down`).
    StandDown,
    /// Briefing: LAUNCH (the co-op host's launch, else single player's).
    Launch,
    /// Depart: DEPART (`depart`).
    Depart,
    /// Debrief: REPORT (false) or NEWS (true) (`debrief_page`).
    DebriefPage(bool),
    /// Debrief: CONTINUE (`continue_from_debrief`).
    ContinueDebrief,
    /// Cancel contract: KEEP CONTRACT (`back`).
    KeepContract,
    /// Cancel contract: CANCEL AND RETURN (`cancel_contract`).
    CancelContract,
    /// Story complete: CONTINUE PLAYING (true) or RETIRE (false)
    /// (`finish_story`).
    FinishStory(bool),
    /// Takeoff: SKIP TO BRIDGE (`finish_takeoff`).
    FinishTakeoff,
    /// Ending: MAIN MENU (`ending_to_title`).
    EndingToTitle,
    /// Salvage: a filter chip (`salvage_filter`).
    SalvageFilter(Option<SalvageCategory>),
    /// Salvage: a part row, its wreck and code (`select_salvage_part`).
    SalvagePick(usize, i32),
    /// Salvage: a part's TAKE (`take_salvage`).
    SalvageTake(usize, i32),
    /// Salvage: TAKE ALL SHOWN (`take_all_salvage`).
    SalvageTakeAll,
    /// Salvage: a wreck's STORE MECH (`select_salvage`, `store_salvage`).
    SalvageStore(usize),
    /// Salvage: LEAVE MECH (`leave_salvage_mech`), once its page that asks
    /// once has been answered.
    SalvageLeaveMech(usize),
    /// Salvage: KEEP MECH on LEAVE MECH's page that asks once; the page's
    /// own answer, never applied (`salvage` closes the ask itself).
    SalvageKeepMech,
    /// Salvage: LEAVE ITEM (`leave_salvage_item`).
    SalvageLeaveItem(usize),
    /// Salvage: TAKE BACK (`return_salvage_item`).
    SalvageTakeBack(usize),
    /// Salvage: BACK, the picks discarded (`cancel_salvage`).
    SalvageBack,
    /// Salvage: RESET PICKS (`open_salvage`).
    SalvageReset,
    /// Salvage: ACCEPT SALVAGE (`accept_salvage`).
    SalvageAccept,
    /// Salvage: REVIEW SALVAGE on the confirmation (`review_salvage`).
    SalvageReview,
    /// Salvage: LEAVE REMAINING SALVAGE on the confirmation
    /// (`confirm_leaving_salvage`).
    SalvageLeaveRemaining,
    /// Options: BACK, from any of its tabs (the desktop's BACK: the
    /// controls page closed, the tabs reset, `back`).
    OptionsBack,
    /// Hangar: OWNED or FOR SALE (`select_bay`).
    HangarList(BayList),
    /// Hangar: a bay row (`select_mech` or `select_for_sale`).
    HangarPick(BayList, usize),
    /// Hangar: VIEW IN MECHLAB (`view_in_mechlab`).
    ViewInMechLab(usize),
    /// Hangar: BUY (`buy_mech`).
    BuyMech(usize),
    /// Hangar: SELL, the Mech named by identity (`sell_mech`).
    SellMech(mercs_campaign::career::Identity),
    /// Hangar: RENAME's commit, the Mech by identity, its words under
    /// [`MECH_NAME_WORDS`] (`rename_mech`, ADR 0290).
    RenameMech(mercs_campaign::career::Identity),
    /// Store: the CATEGORY chip's next filter (`filter_stock`, the query
    /// kept).
    StockFilter(mercs_shell::shell::StockFilter),
    /// Store: a key in SEARCH, its words under [`STORE_QUERY`]
    /// (`filter_stock`, the filter kept).
    StockSearch,
    /// Store: a row, CONTRACT STOCK's (true) or OWNED's, by its place in
    /// the view's list (`select_stock` with its key).
    StockPick(bool, usize),
    /// Store: BUY ONE, SELL ONE or REPAIR ONE on the quote of that action
    /// (`transact_stock`).
    StockTransact(mercs_shell::shell::StockAction),
    /// Store: BUY FIVE or SELL FIVE on the quote of that action
    /// (`transact_stock_up_to` with `STOCK_MANY`).
    StockTransactMany(mercs_shell::shell::StockAction),
    /// Store: OPEN MECHLAB (`select_tab`).
    OpenMechLab,
    /// MechLab: an owned Mech's row (`choose_lab_mech`).
    LabChoose(usize),
    /// MechLab: a section, by the grid or the Mech (`select_lab_section`).
    LabSection(usize),
    /// MechLab: FIT, the stock line into the section (`lab_place`).
    LabPlace(usize, usize),
    /// MechLab: a slot's remove button, its section and slot
    /// (`lab_remove`).
    LabRemove(usize, usize),
    /// Two taps on a fitted part: as [`Self::LabRemove`], and one that
    /// stays says why.
    LabTakeOff(usize, usize),
    /// MechLab: an armour stepper, its section, REAR (true) or FRONT, and
    /// the step (`lab_armour`).
    LabArmour(usize, bool, i32),
    /// MechLab: WALK's stepper, the movement wanted (`lab_movement`).
    LabMovement(i32),
    /// MechLab: FIT XL (true) or FIT STANDARD (`lab_engine_type`).
    LabEngine(bool),
    /// A design's MechLab: TO DOUBLES (true) or TO SINGLES
    /// (`lab_heat_sinks`).
    LabHeatSinks(bool),
    /// A design's MechLab: TO FERRO (true) or TO STANDARD
    /// (`lab_ferro_fibrous`).
    LabFerroFibrous(bool),
    /// A design's MechLab: TO ENDO STEEL (true) or TO STANDARD
    /// (`lab_endo_steel`).
    LabEndoSteel(bool),
    /// MechLab: ARMOUR SPACE's step (`lab_armour_allowance`).
    LabAllowance(i32),
    /// MechLab: ALLOCATE REMAINING beside it (`lab_fill_armour`).
    LabFillArmour,
    /// A design's MechLab, PAINT: a row's step (ADR 0287,
    /// `mechlab_screen::step_paint`).
    LabPaint(mechlab_screen::PaintRow, i8),
    /// MechLab: ASSIGN ONE HERE in a refit (`lab_assign_refit`).
    LabAssignRefit(usize),
    /// MechLab, GROUPS: a weapon's group cell, the weapon and the group
    /// from zero (`lab_weapon_group`).
    LabWeaponGroup(usize, usize),
    /// A weapon's groups, several or none (item 29): its index and set.
    LabWeaponGroups(usize, u8),
    /// MechLab, GROUPS: a group's fire mode, group fire (true) or chain
    /// fire (`lab_group_fire`).
    LabGroupFire(usize, bool),
    /// MechLab: a refit kit's BUY (`buy_lab_refit`).
    LabBuyKit(usize),
    /// MechLab: OWNED MECHS (`return_to_lab_list`).
    LabOwnedMechs,
    /// MechLab: DISCARD & RETURN (`discard_mechlab`), asked first with
    /// work pending (the page's own question).
    LabDiscard,
    /// MechLab: KEEP EDITING, the question's safe answer (the page's own).
    LabKeepEditing,
    /// MechLab: ACCEPT, or SEND in a co-op lab (`accept_mechlab`).
    LabAccept,
    /// MechLab: BACK TO LOBBY in a co-op lab (`leave_coop_lab`).
    LabLeaveCoop,
    /// MechLab: a working copy's frame (`ask_design_lab`): CANCEL, or the
    /// design's file.
    LabDesign(mercs_shell::shell::DesignAsk),
    /// MechLab: a step at the head or ADD EQUIPMENT / TO THE SLOTS (the
    /// page's own, [`LAB_STEP`]).
    LabStep(usize),
    /// MechLab: COST DETAILS open (true) or closed (the page's own).
    LabCosts(bool),
    /// Repair: a Mech's row (`select_mech`).
    RepairPick(usize),
    /// Repair: REPAIR THIS MECH, REPAIR PILOTED or REPAIR ALL
    /// (`repair_scope`).
    RepairPress(mercs_shell::shell::RepairScope),
    /// Repair: a section's toggle, the section and whether it is queued
    /// after (`queue_repair_section`).
    RepairQueue(usize, bool),
    /// Repair: CLEAR QUEUE (`abandon_repairs`).
    RepairClear,
    /// Repair: REPAIR QUEUED SECTIONS (`commit_repairs`).
    RepairCommit,
    /// Personnel: CREW, SUPPORT or COMPANY (`personnel_family`).
    PersonnelFamily(mercs_shell::shell::PersonnelFamily),
    /// Personnel: a key in SEARCH, its words under [`PERSONNEL_QUERY`]
    /// (`search_personnel`).
    PersonnelSearch,
    /// Personnel: a person's row, FOR HIRE's (true) or YOURS's, by index
    /// (`select_offered_person`, `select_person` or `select_support`).
    PersonPick(bool, usize),
    /// Personnel: a Mech of SEAT's list, by index (`select_mech`, then
    /// `assign` of the profile's person to it).
    PersonSeat(usize),
    /// Personnel: UNSEAT (`unassign`).
    PersonUnseat,
    /// Personnel: SELECT SUPPORT or CLEAR SELECTION (`toggle_support`).
    PersonToggleSupport,
    /// Personnel: RELEASE, once its page that asks once has been answered
    /// (`release_crew` or `release_support`).
    PersonRelease,
    /// Personnel: KEEP on RELEASE's page that asks once; the page's own
    /// answer, never applied.
    PersonKeep,
    /// Personnel: HIRE (`hire_crew` or `hire_support`).
    PersonHire,
    /// Personnel: VIEW ON OWNED MECH (`select_tab`, `select_mech`).
    ViewOnOwnedMech,
    /// Personnel: the insignia's REMOVE (`set_crest`).
    CrestRemove,
    /// Co-op: HOST CO-OP (`Host::start`).
    CoopHost,
    /// Co-op: a key in the lobby password, its words under
    /// [`COOP_PASSWORD`].
    CoopPassword,
    /// Co-op: LIST ON THE INTERNET.
    CoopListOnline,
    /// Co-op: HIDE A LOCKED LOBBY.
    CoopHideLocked,
    /// Co-op: LISTEN ON, the next address (`Host::pick_next`).
    CoopListen,
    /// Co-op: ADMIT (`CoopLobby::admit`).
    CoopAdmit(mercs_campaign::coop::PlayerKey),
    /// Co-op: TURN AWAY (`CoopLobby::turn_away`).
    CoopTurnAway(mercs_campaign::coop::PlayerKey),
    /// Co-op: the ALLOWANCE stepper, up (true) or down
    /// (`step_allowance`, `CoopLobby::set_allowance`).
    CoopAllowance(mercs_campaign::coop::PlayerKey, bool),
    /// Co-op: ASSIGN MECH (the player) or CLOSE (`Host::assigning`).
    CoopAssigning(Option<mercs_campaign::coop::PlayerKey>),
    /// Co-op: a bay Mech of ASSIGN MECH's list, or GRANT
    /// (`CoopLobby::assign`).
    CoopAssign(
        mercs_campaign::coop::PlayerKey,
        mercs_campaign::career::Identity,
    ),
    /// Co-op: IGNORE (`CoopLobby::ignore`).
    CoopIgnore(mercs_campaign::coop::PlayerKey),
    /// Co-op: a key in SAY, its words under [`COOP_DRAFT`] (`Host::draft`).
    CoopDraft,
    /// Co-op: SEND, or Enter in SAY (`CoopLobby::say`).
    CoopSay,
    /// Co-op: STOP, once its page that asks once has been answered
    /// (`Host::stop`).
    CoopStop,
    /// Co-op: KEEP HOSTING on STOP's page that asks once; never applied.
    CoopKeep,
}

use mercs_campaign::salvage::SalvageCategory;

/// The page band's height on this display: 248 on the phone, the taller
/// display's slack added (`touch.page`).
fn page_height(frame: &Frame, top: f32) -> f32 {
    kit::BOTTOM_BAR_TOP - 8.0 - top + frame.extra()
}

/// **The foot of a pane that runs down beside the bottom bar's buttons**
/// (the owner, checklist 8: "the MercNet message window can probably extend
/// downwards bit further seeing as the "MARK ALL READ" button is off to the
/// left most side of the screen"): the bar's buttons' foot, y 420 on the 440
/// frame, inside the 16 no-press edge, moved down with the bar on a taller
/// display.
fn beside_bar_foot(frame: &Frame) -> f32 {
    frame
        .bottom_rect(0.0, kit::BAR_BUTTON_TOP + kit::GLASS_HEIGHT, 0.0, 0.0)
        .top()
}

/// **The bottom bar round a pane that runs down into it**: the kit's bar
/// (`kit::bottom_bar`, no BACK) left of the pane, and the bar's glass and
/// top line right of it and under its foot, so the pane's own glass is not
/// laid over the bar's. The page places its buttons in the bar as before.
fn bottom_bar_round(ui: &mut Ui, frame: &Frame, pane: egui::Rect) -> kit::BottomBar {
    let full = ui.clip_rect();
    let left = egui::Rect::from_min_max(full.min, egui::pos2(pane.left(), full.bottom()));
    let bar = ui
        .scope(|ui| {
            ui.set_clip_rect(left.intersect(full));
            kit::bottom_bar(ui, *frame, None)
        })
        .inner;
    let painter = ui.painter();
    let right = egui::Rect::from_min_max(egui::pos2(pane.right(), bar.rect.top()), bar.rect.max);
    let below = egui::Rect::from_min_max(
        egui::pos2(pane.left(), pane.bottom()),
        egui::pos2(pane.right(), bar.rect.bottom()),
    );
    for piece in [right, below] {
        painter.rect_filled(piece, 0.0, kit::colour(palette::BAR_GLASS));
    }
    painter.rect_filled(
        egui::Rect::from_min_size(right.min, egui::vec2(right.width(), 1.0)),
        0.0,
        kit::colour(palette::STROKE_GLASS),
    );
    bar
}

/// **A panel of the board**: its glass, the 1-unit stroke, and the 2-unit
/// accent along its top (`accent`, amber or the danger red) where drawn.
fn panel_box(
    painter: &egui::Painter,
    rect: egui::Rect,
    fill: theme::Colour,
    accent: Option<theme::Colour>,
) {
    painter.rect_filled(rect, 0.0, kit::colour(fill));
    painter.rect_stroke(
        rect,
        0.0,
        egui::Stroke::new(1.0, kit::colour(palette::STROKE_GLASS)),
        egui::StrokeKind::Inside,
    );
    if let Some(accent) = accent {
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 2.0)),
            0.0,
            kit::colour(accent),
        );
    }
}

/// A line of the kit's type with its top left at `at`; answers its rect.
#[allow(clippy::too_many_arguments)]
fn line(
    painter: &egui::Painter,
    at: egui::Pos2,
    words: &str,
    size: f32,
    face: Face,
    tracking: f32,
    ink: theme::Colour,
    wrap: Option<f32>,
) -> egui::Rect {
    let galley = kit::text(painter, words, size, face, tracking, wrap);
    let rect = egui::Rect::from_min_size(at, galley.size());
    painter.galley(at, galley, kit::colour(ink));
    rect
}

/// A line centred on `cy`, from `x` (or ending at `x` when `right`).
#[allow(clippy::too_many_arguments)]
fn line_mid(
    painter: &egui::Painter,
    x: f32,
    cy: f32,
    words: &str,
    size: f32,
    face: Face,
    tracking: f32,
    ink: theme::Colour,
    right: bool,
) -> egui::Rect {
    let galley = kit::text(painter, words, size, face, tracking, None);
    let left = if right { x - galley.size().x } else { x };
    let at = egui::pos2(left, cy - galley.size().y * 0.5);
    let rect = egui::Rect::from_min_size(at, galley.size());
    painter.galley(at, galley, kit::colour(ink));
    rect
}

/// A panel's title (18 condensed 700, +.06em, white) in a 42 band.
fn panel_title(painter: &egui::Painter, rect: egui::Rect, words: &str) {
    line_mid(
        painter,
        rect.left() + 12.0,
        rect.top() + 21.0,
        &words.to_uppercase(),
        kit::size::PANEL_TITLE,
        Face::Condensed,
        0.06,
        palette::TEXT_TITLE,
        false,
    );
}

/// The money figure as the shell writes it.
fn figure(amount: i32) -> String {
    money(amount)
}

/// **The reading pane's type on the phone** (board 2, decision 1): body
/// 16/24 Barlow, titles 22, labels and figures 14, about 60 characters a
/// line in the pane's measure.
const TOUCH_RAMP: ReadingRamp = ReadingRamp {
    title: theme::TypeStyle {
        face: theme::Face::Condensed,
        weight: 700,
        size: 22.0,
        line: 26.0,
        tracking: 0.03,
    },
    heading: theme::TypeStyle {
        face: theme::Face::Condensed,
        weight: 600,
        size: 14.0,
        line: 20.0,
        tracking: 0.12,
    },
    label: theme::TypeStyle {
        face: theme::Face::Condensed,
        weight: 600,
        size: 14.0,
        line: 20.0,
        tracking: 0.12,
    },
    label_width: 120.0,
    data: theme::TypeStyle {
        face: theme::Face::Mono,
        weight: 500,
        size: 14.0,
        line: 20.0,
        tracking: 0.0,
    },
    body: theme::TypeStyle {
        face: theme::Face::Body,
        weight: 400,
        size: 16.0,
        line: 24.0,
        tracking: 0.0,
    },
    section: theme::TypeStyle {
        face: theme::Face::Condensed,
        weight: 600,
        size: 12.0,
        line: 16.0,
        tracking: 0.12,
    },
    badge: theme::TypeStyle {
        face: theme::Face::Condensed,
        weight: 600,
        size: 12.0,
        line: 12.0,
        tracking: 0.12,
    },
    gap: 12.0,
};

/// **The reading pane's type as this run draws it**: [`TOUCH_RAMP`], or
/// with the owner's size candidates (`kit::sizes`): `reading` puts the body
/// at 18/26, the title at 24/28 and the data, labels and headings at 16/22;
/// `small` the sections and badges at 14/18.
fn touch_ramp() -> ReadingRamp {
    let sizes = kit::sizes();
    let mut ramp = TOUCH_RAMP;
    if sizes.reading {
        ramp.title.size = 24.0;
        ramp.title.line = 28.0;
        for style in [&mut ramp.heading, &mut ramp.label, &mut ramp.data] {
            style.size = 16.0;
            style.line = 22.0;
        }
        ramp.body.size = 18.0;
        ramp.body.line = 26.0;
    }
    if sizes.small {
        for style in [&mut ramp.section, &mut ramp.badge] {
            style.size = 14.0;
            style.line = style.line.max(18.0);
        }
    }
    ramp
}

/// **A scroll region at `rect`** that a finger drags and the pad's right
/// stick scrolls (`ui::pad_scroll`), never a pad stop (board 2, decision
/// 1), with the kit's scroll cue over it (`kit::scroll_cue`: the fade at an
/// edge with more beyond it, the 3-unit bar while it moves).
fn scroll_region(
    ui: &mut Ui,
    rect: egui::Rect,
    id: impl std::hash::Hash,
    add: impl FnOnce(&mut Ui),
) {
    let next = egui::Id::new("touch-scroll-next").with(&id);
    let cue_name = egui::Id::new(SCROLL_CUE).with(&id);
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.set_clip_rect(rect.intersect(ui.clip_rect()));
            let mut area = egui::ScrollArea::vertical();
            if let Some(offset) = ui
                .ctx()
                .data_mut(|d| d.remove_temp::<Option<f32>>(next))
                .flatten()
            {
                area = area.vertical_scroll_offset(offset);
            }
            let shown = area
                .id_salt(id)
                .auto_shrink([false, false])
                .max_height(rect.height())
                // egui's own bar is a target under the kit's smallest and
                // caught the pad's step once (ADR 0034); a finger drags the
                // text, and the kit's cue below shows the place.
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .show(ui, |ui| {
                    ui::pad_scroll(ui);
                    // Text a finger drags, never a target: a selectable
                    // label takes the press and is no stop of the kit's.
                    ui.style_mut().interaction.selectable_labels = false;
                    ui.set_width(rect.width() - 8.0);
                    add(ui);
                });
            let cue = kit::scroll_cue(
                ui,
                shown.id,
                shown.inner_rect,
                shown.content_size.y,
                shown.state.offset.y,
            );
            // The cue by the region's own name, for a page's test.
            ui.ctx().data_mut(|d| {
                d.insert_temp(cue_name, cue);
                d.insert_temp(cue_name.with("view"), shown.inner_rect);
            });
            // A part inside that asked to be shown (`show_in_scroll`): the
            // least scroll that brings it into the view, from the next pass.
            let wanted = ui
                .ctx()
                .data_mut(|d| d.remove_temp::<Option<egui::Rangef>>(egui::Id::new(SHOW_IN_SCROLL)))
                .flatten();
            if let Some(wanted) = wanted {
                let view = shown.inner_rect.y_range();
                let delta = if wanted.max > view.max {
                    (wanted.max - view.max).min(wanted.min - view.min)
                } else if wanted.min < view.min {
                    wanted.min - view.min
                } else {
                    0.0
                };
                if delta != 0.0 {
                    let most = (shown.content_size.y - view.span()).max(0.0);
                    let offset = (shown.state.offset.y + delta).clamp(0.0, most);
                    ui.ctx().data_mut(|d| d.insert_temp(next, Some(offset)));
                    ui.ctx().request_repaint();
                }
            }
        },
    );
}

/// The context key of the cue a scroll region drew, by its name.
const SCROLL_CUE: &str = "touch-scroll-cue";

/// The context key of a range a scroll's part asked to be shown.
const SHOW_IN_SCROLL: &str = "touch-scroll-show";

/// **Ask the scroll region round a part to bring `range` (screen y) into
/// view**, from the next pass. egui's own `scroll_to_rect` never moved a
/// touch scroll for a pad step here (the pad's focus is set between
/// passes; seen in the Options page's test).
fn show_in_scroll(context: &egui::Context, range: egui::Rangef) {
    context.data_mut(|d| d.insert_temp(egui::Id::new(SHOW_IN_SCROLL), Some(range)));
}

/// **A reading pane** (`rect`): the darker glass with its amber line, and
/// a scroll region inside it, `pad` in from its sides and top.
fn reading_pane(
    ui: &mut Ui,
    rect: egui::Rect,
    pad: egui::Vec2,
    id: impl std::hash::Hash,
    add: impl FnOnce(&mut Ui),
) {
    panel_box(
        ui.painter(),
        rect,
        palette::PANEL_READ,
        Some(palette::AMBER),
    );
    let inner = egui::Rect::from_min_max(
        rect.min + egui::vec2(pad.x, pad.y),
        egui::pos2(rect.right() - pad.x * 0.5, rect.bottom() - 1.0),
    );
    scroll_region(ui, inner, id, add);
}

/// A label in the reading pane's type, wrapped to the pane.
fn read_line(ui: &mut Ui, style: &theme::TypeStyle, ink: theme::Colour, words: &str) {
    ui.add(egui::Label::new(styled(words, style, ink)).wrap());
}

/// The career's date and what the contract in view means for it (item 17),
/// as the desktop's block: the date, then each line, a warning brighter.
fn calendar_lines(ui: &mut Ui, calendar: &mercs_shell::shell::CalendarView) {
    if calendar.date.is_empty() {
        return;
    }
    read_line(
        ui,
        &touch_ramp().data,
        palette::TEXT,
        &format!("Current date  {}", calendar.date),
    );
    for line in &calendar.lines {
        let ink = if line.warning {
            palette::AMBER_BRIGHT
        } else {
            palette::TEXT_MUTED
        };
        read_line(ui, &touch_ramp().data, ink, &line.text);
    }
}

/// One line of a two-line row: its words, size, face and ink.
#[derive(Clone, Copy)]
struct Words<'a> {
    text: &'a str,
    /// Words of damage after them, in red.
    damage: &'a str,
    size: f32,
    face: Face,
    ink: theme::Colour,
}

fn mono_sub(text: &str, ink: theme::Colour) -> Words<'_> {
    Words {
        text,
        damage: "",
        size: kit::size::LABEL,
        face: Face::Mono,
        ink,
    }
}

fn row_title(text: &str, ink: theme::Colour) -> Words<'_> {
    Words {
        text,
        damage: "",
        size: kit::size::BUTTON,
        face: Face::Condensed,
        ink,
    }
}

/// A salvage part's condition as its line's word of damage, or its plain one.
fn condition_words(condition: &str) -> [&str; 2] {
    if condition == "DAMAGED" {
        [condition, ""]
    } else {
        ["", condition]
    }
}

/// **A two-line list row** (`touch.row.two`, 56): pressed on touch-down,
/// the chosen one with the amber tint and the 3-unit bar at its left, the
/// hairline over each; the pad's ring inside it (rows abut). Its two lines
/// clip at the row's right.
fn row_two(
    ui: &mut Ui,
    id: egui::Id,
    rect: egui::Rect,
    first: Words<'_>,
    second: Words<'_>,
    selected: bool,
) -> egui::Response {
    let response = ui::follow_focus(ui.interact(rect, id, egui::Sense::click()));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, first.text)
    });
    kit::ring_inside(ui.ctx(), id);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let fill = if response.is_pointer_button_down_on() {
        egui::Color32::from_white_alpha(36)
    } else if selected {
        let amber = palette::AMBER;
        egui::Color32::from_rgba_unmultiplied(amber.r, amber.g, amber.b, 26)
    } else {
        egui::Color32::from_white_alpha(10)
    };
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
        0.0,
        egui::Color32::from_white_alpha(31),
    );
    if selected {
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
            0.0,
            kit::colour(palette::AMBER),
        );
    }
    let [one, two] = [first, second].map(|words| {
        painter.layout_job(super::damage_line(
            [words.text, words.damage, ""],
            &kit::format(words.size, words.face, 0.0),
        ))
    });
    let top = rect.center().y - (one.size().y + 4.0 + two.size().y) * 0.5;
    let text = painter.with_clip_rect(
        rect.shrink2(egui::vec2(12.0, 0.0))
            .intersect(ui.clip_rect()),
    );
    let height = one.size().y;
    text.galley(
        egui::pos2(rect.left() + 12.0, top),
        one,
        kit::colour(first.ink),
    );
    text.galley(
        egui::pos2(rect.left() + 12.0, top + height + 4.0),
        two,
        kit::colour(second.ink),
    );
    response
}

/// **The pad's start on this page** (touch-kit-a.md, *Start*): asked each
/// pass, so the host's first step lands here rather than on the first tab.
fn start_here(ui: &Ui, id: egui::Id) {
    kit::page_start(ui.ctx(), id);
}

/// **The notice** in the name row's centre (touch-kit-a.md, the notice
/// moves up from the bottom bar), or in the bottom bar's when the page has
/// no name row: on the foreground, over the row it sits in.
fn notice_at(context: &egui::Context, frame: &Frame, notice: &Option<String>, in_bar: bool) {
    let Some(words) = notice else {
        return;
    };
    let painter = context.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("touch-notice"),
    ));
    let cy = if in_bar {
        frame.bottom_rect(0.0, 400.0, 0.0, 0.0).top()
    } else {
        frame.at(0.0, kit::NAME_ROW * 0.5).y
    };
    let galley = kit::text(
        &painter,
        words,
        kit::size::BODY,
        Face::Body,
        0.0,
        Some(420.0),
    );
    let at = egui::pos2(
        frame.at(480.0, 0.0).x - galley.size().x * 0.5,
        cy - galley.size().y * 0.5,
    );
    painter.galley(at, galley, kit::colour(palette::AMBER_BRIGHT));
}

/// The page under the strip: a panel with no frame over the whole screen,
/// its parts placed in the board's units.
fn page(context: &egui::Context, add: impl FnOnce(&mut Ui, &Frame)) {
    egui::CentralPanel::default()
        .frame(egui::Frame::new())
        .show(context, |ui| {
            let frame = Frame::of(ui.ctx());
            add(ui, &frame);
        });
}

/// **The header of a page with no tabs** (Briefing, Debrief: y 0-44): the
/// glass band with its base line, the title in 22, what follows it, and
/// the balance at the right end.
fn header(
    ui: &mut Ui,
    frame: &Frame,
    title: &str,
    balance: Option<i32>,
    after: impl FnOnce(&egui::Painter, f32, f32),
) {
    header_counted(ui, frame, title, balance.map(|b| (b, b)), after);
}

/// [`header`] with its balance counting (the Debrief, `crate::count_up`):
/// the figure shown and the figure it counts to, whose width it keeps.
fn header_counted(
    ui: &mut Ui,
    frame: &Frame,
    title: &str,
    balance: Option<(i32, i32)>,
    after: impl FnOnce(&egui::Painter, f32, f32),
) {
    let painter = ui.painter().clone();
    let band = egui::Rect::from_min_max(
        frame.screen.min,
        egui::pos2(frame.screen.right(), frame.at(0.0, 44.0).y),
    );
    painter.rect_filled(band, 0.0, kit::colour(palette::BAR_GLASS));
    painter.rect_filled(
        egui::Rect::from_min_max(egui::pos2(band.left(), band.bottom() - 1.0), band.max),
        0.0,
        kit::colour(palette::STROKE_GLASS),
    );
    let cy = band.center().y;
    let mut right = frame.at(960.0 - kit::MARGIN, 0.0).x;
    if let Some((balance, last)) = balance {
        let ink = if balance < 0 {
            palette::MONEY_NEG
        } else {
            palette::AMBER
        };
        let shown = line_mid(
            &painter,
            right,
            cy,
            &crate::count_up::figure(balance, last, figure),
            kit::size::BALANCE,
            Face::Mono,
            0.0,
            ink,
            true,
        );
        let unit = line_mid(
            &painter,
            shown.left() - 8.0,
            cy,
            "C-BILLS",
            kit::size::LABEL,
            Face::CondensedLight,
            0.14,
            palette::AMBER_DIM,
            true,
        );
        right = unit.left() - 16.0;
    }
    let left = frame.at(kit::MARGIN, 0.0).x;
    let clip = painter.with_clip_rect(egui::Rect::from_min_max(
        egui::pos2(left, band.top()),
        egui::pos2(right, band.bottom()),
    ));
    let shown = line_mid(
        &clip,
        left,
        cy,
        title,
        kit::size::PAGE_TITLE,
        Face::Condensed,
        0.04,
        palette::TEXT_TITLE,
        false,
    );
    after(&clip, shown.right() + 12.0, cy);
}

/// **A segment** of a two-to-five choice (`touch.segment`), the kit's
/// part: answers a press.
fn segment(ui: &mut Ui, id: impl std::hash::Hash, rect: egui::Rect, label: &str, on: bool) -> bool {
    kit::segment(ui, egui::Id::new(id), rect, label, on).clicked()
}

// ---------------------------------------------------------------- MercNet

/// **MercNet** (board 2): the dispatches (320, two-line rows of 56, "year ·
/// faction · UNREAD" over the headline, newest first as the desktop lists
/// them) and the reading pane (584); MARK ALL READ glass at the bottom
/// bar's left. The pad starts on the selected dispatch; the pane is no stop.
pub(super) fn mercnet(
    context: &egui::Context,
    news: &mercs_shell::shell::MercNetView,
    notice: &Option<String>,
) -> Option<Act> {
    let mut act = None;
    page(context, |ui, frame| {
        let height = page_height(frame, kit::PAGE_TOP);
        let list = frame.rect(kit::MARGIN, kit::PAGE_TOP, 320.0, height);
        let painter = ui.painter().clone();
        panel_box(&painter, list, palette::PANEL_GLASS, Some(palette::AMBER));
        panel_title(&painter, list, "Dispatches");
        line_mid(
            &painter,
            list.right() - 12.0,
            list.top() + 21.0,
            &format!("{} unread · {} total", news.unread, news.dispatches.len()),
            kit::size::LABEL,
            Face::Mono,
            0.0,
            palette::TEXT_MUTED,
            true,
        );
        let rows = egui::Rect::from_min_max(
            list.min + egui::vec2(1.0, 42.0),
            list.max - egui::vec2(1.0, 1.0),
        );
        scroll_region(ui, rows, "touch-dispatches", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (index, dispatch) in news.dispatches.iter().enumerate().rev() {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(rows.width(), kit::ROW_TWO),
                    egui::Sense::hover(),
                );
                let top = format!(
                    "{} · {}{}",
                    dispatch.campaign_year,
                    dispatch.faction,
                    if dispatch.unread { " · UNREAD" } else { "" }
                );
                let selected = index == news.selected;
                let id = egui::Id::new(("touch-dispatch", index));
                let pressed = row_two(
                    ui,
                    id,
                    rect,
                    mono_sub(
                        &top,
                        if dispatch.unread {
                            palette::AMBER_BRIGHT
                        } else {
                            palette::TEXT_MUTED
                        },
                    ),
                    row_title(
                        &dispatch.headline,
                        if selected {
                            palette::TEXT_TITLE
                        } else {
                            palette::TEXT
                        },
                    ),
                    selected,
                );
                if selected {
                    start_here(ui, id);
                }
                if pressed.clicked() {
                    crate::letter::open(ui.ctx(),index);
                    act = Some(Act::SelectDispatch(index));
                }
            }
        });
        // The reading pane runs down beside MARK ALL READ, into the bar's
        // empty right (the owner, checklist 8); the bar is drawn round it.
        let top = frame.at(352.0, kit::PAGE_TOP);
        let pane = egui::Rect::from_min_max(top, egui::pos2(top.x + 584.0, beside_bar_foot(frame)));
        let bar = bottom_bar_round(ui, frame, pane);
        reading_pane(
            ui,
            pane,
            egui::vec2(28.0, 16.0),
            "touch-dispatch",
            |ui| match &news.selected_dispatch {
                Some(dispatch) => {
                    read_line(
                        ui,
                        &touch_ramp().section,
                        palette::TEXT_MUTED,
                        &format!(
                            "MERCNET DISPATCH · {} · {}",
                            dispatch.campaign_year,
                            dispatch.definition.to_uppercase()
                        ),
                    );
                    ui.add_space(10.0);
                    crate::letter::controls(ui);
                    article_writes_in(ui, news, |ui| {
                        if news.news.is_empty() {
                            read_line(
                                ui,
                                &touch_ramp().data,
                                palette::TEXT_MUTED,
                                mercs_shell::shell::NO_NEWS,
                            );
                        } else {
                            authored_in(ui, &news.news, Register::Orders, &touch_ramp());
                        }
                        if !news.body.is_empty() {
                            ui.add_space(16.0);
                            read_line(
                                ui,
                                &touch_ramp().section,
                                palette::AMBER_DIM,
                                "THE CONTRACT",
                            );
                            ui.add_space(6.0);
                            authored_in(ui, &news.body, Register::Orders, &touch_ramp());
                        }
                    });
                }
                None => read_line(
                    ui,
                    &touch_ramp().data,
                    palette::TEXT_MUTED,
                    "Nothing on the wire.",
                ),
            },
        );
        if kit::button(
            ui,
            egui::Id::new("touch-mark-all-read"),
            bar.button(kit::MARGIN, 152.0),
            "MARK ALL READ",
            Kind::Glass,
            true,
        )
        .clicked()
        {
            act = Some(Act::MarkAllRead);
        }
        notice_at(ui.ctx(), frame, notice, false);
    });
    act
}

// -------------------------------------------------------------- Contracts

/// The Contracts page's primary, as the desktop words it.
pub(super) fn accept_label(board_open: bool, progression_pending: bool) -> &'static str {
    if board_open {
        "ACCEPT · TO BRIEFING"
    } else if progression_pending {
        "CONTINUE CONTRACT"
    } else {
        "TO BRIEFING"
    }
}

/// **Contracts** (board 2): the offers (400, two-line rows: "DEFINITION ·
/// employer" over "year · pays · scene", or the offer's refusal in red) and
/// the reading pane (504, the data line on top); the primary at the bottom
/// bar's right, as the desktop words it. With the board closed, the left
/// panel is the story's next contract's figures. The pad starts on the
/// picked offer, or on the first one with none picked, which it does not
/// pick; the primary is greyed until one is.
pub(super) fn contracts(
    context: &egui::Context,
    board: &mercs_shell::shell::ContractsView,
    progression_pending: bool,
    deployed: bool,
    notice: &Option<String>,
) -> Option<Act> {
    let mut act = None;
    page(context, |ui, frame| {
        let height = page_height(frame, kit::PAGE_TOP);
        // The offers run down into the bar's empty left, beside the
        // primary at its right (as MercNet's pane: checklist 8).
        let top = frame.at(kit::MARGIN, kit::PAGE_TOP);
        let list = egui::Rect::from_min_max(top, egui::pos2(top.x + 400.0, beside_bar_foot(frame)));
        let bar = bottom_bar_round(ui, frame, list);
        let painter = ui.painter().clone();
        panel_box(&painter, list, palette::PANEL_GLASS, Some(palette::AMBER));
        panel_title(
            &painter,
            list,
            if board.board_open {
                "Offers"
            } else {
                "The contract"
            },
        );
        let rows = egui::Rect::from_min_max(
            list.min + egui::vec2(1.0, 42.0),
            list.max - egui::vec2(1.0, 1.0),
        );
        if board.board_open {
            scroll_region(ui, rows, "touch-offers", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for offer in &board.offers {
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(rows.width(), kit::ROW_TWO),
                        egui::Sense::hover(),
                    );
                    let title = format!("{} · {}", offer.definition.to_uppercase(), offer.faction);
                    let sub = offer
                        .refusal
                        .clone()
                        .unwrap_or_else(|| super::offer_summary(offer));
                    let selected = Some(offer.index) == board.selected;
                    let id = egui::Id::new(("touch-offer", offer.index));
                    let refused = offer.refusal.is_some();
                    let pressed = row_two(
                        ui,
                        id,
                        rect,
                        row_title(
                            &title,
                            if refused {
                                palette::TEXT_MUTED
                            } else if selected {
                                palette::TEXT_TITLE
                            } else {
                                palette::TEXT
                            },
                        ),
                        mono_sub(
                            &sub,
                            if refused {
                                palette::MONEY_NEG
                            } else {
                                palette::TEXT_MUTED
                            },
                        ),
                        selected,
                    );
                    if offer.index == board.selected.unwrap_or(0) {
                        start_here(ui, id);
                    }
                    if pressed.clicked() {
                        act = Some(Act::SelectOffer(offer.index));
                    }
                }
            });
        } else if let Some(detail) = &board.detail {
            scroll_region(
                ui,
                rows.shrink2(egui::vec2(12.0, 0.0)),
                "touch-next-contract",
                |ui| {
                    read_line(
                        ui,
                        &touch_ramp().title,
                        palette::TEXT_TITLE,
                        &format!("{} · {}", detail.definition.to_uppercase(), detail.faction),
                    );
                    read_line(
                        ui,
                        &touch_ramp().data,
                        palette::TEXT_MUTED,
                        "The story's next contract; the board is closed.",
                    );
                    ui.add_space(8.0);
                    let mut lines = vec![
                        format!("Year        {}", detail.campaign_year),
                        format!("Scene       {}", detail.scenario),
                    ];
                    lines.extend(super::term_lines(&detail.terms, 12, "allowed"));
                    if !deployed {
                        lines.push(format!(
                            "For sale    {} Mechs, {} items",
                            detail.mechs_for_sale, detail.items_for_sale
                        ));
                        lines.push(format!("For hire    {}", detail.people_offered));
                    }
                    for text in lines {
                        read_line(ui, &touch_ramp().data, palette::TEXT, &text);
                    }
                    ui.add_space(8.0);
                    calendar_lines(ui, &board.calendar);
                },
            );
        }
        let pane = frame.rect(432.0, kit::PAGE_TOP, 504.0, height);
        reading_pane(
            ui,
            pane,
            egui::vec2(24.0, 16.0),
            "touch-offer",
            |ui| match &board.detail {
                Some(detail) => {
                    // A refusal clips in its row: whole here.
                    if let Some(refusal) = board
                        .offers
                        .iter()
                        .find(|o| Some(o.index) == board.selected)
                        .and_then(|o| o.refusal.as_ref())
                    {
                        read_line(ui, &touch_ramp().data, palette::MONEY_NEG, refusal);
                        ui.add_space(8.0);
                    }
                    if board.board_open {
                        let mut lines = vec![match detail.terms.generated {
                            Some((pay, salvage)) => format!(
                                "{} · {} · pays {} · salvage {}",
                                detail.definition.to_uppercase(),
                                detail.campaign_year,
                                figure(pay),
                                if salvage { "allowed" } else { "none" }
                            ),
                            None => format!(
                                "{} · {}",
                                detail.definition.to_uppercase(),
                                detail.campaign_year
                            ),
                        }];
                        if detail.terms.generated.is_none() {
                            lines.extend(super::term_lines(&detail.terms, 16, "allowed"));
                        }
                        for text in lines {
                            read_line(ui, &touch_ramp().data, palette::TEXT, &text);
                        }
                        ui.add_space(10.0);
                        calendar_lines(ui, &board.calendar);
                        ui.add_space(10.0);
                    }
                    authored_in(ui, &detail.body_blocks, Register::Orders, &touch_ramp());
                }
                None => read_line(
                    ui,
                    &touch_ramp().data,
                    palette::TEXT_MUTED,
                    mercs_shell::shell::CHOOSE_A_CONTRACT,
                ),
            },
        );
        if !board.mission_pending {
            let label = accept_label(board.board_open, progression_pending);
            let width = kit::button_width(ui.painter(), label, Kind::Primary).max(240.0);
            let id = egui::Id::new("touch-accept");
            let waiting = board.board_open && board.selected.is_none();
            if kit::button_waiting(ui, id, bar.primary(width), label, Kind::Primary, waiting)
                .clicked()
            {
                act = Some(Act::Accept);
            }
            if board.offers.is_empty() || !board.board_open {
                start_here(ui, id);
            }
        }
        notice_at(ui.ctx(), frame, notice, false);
    });
    act
}

// --------------------------------------------------------------- Briefing

/// The briefing's right column shown: the transmission (false) or the
/// lance (true). The page's own choice, not the shell's (board 2, decision
/// 2: the desktop stacks the two).
pub(super) const LANCE_SHOWN: &str = "touch-briefing-lance";

/// **The Briefing** (board 2, no tabs, y 44-352): the header (the contract
/// and its employer, the scene and year, the balance); left, ORDERS /
/// JOURNAL over the reading pane (528); right, TRANSMISSION / LANCE (376):
/// the video at 320 x 180 with PAUSE or RESUME, REPLAY and SKIP VIDEO under
/// it, or the deploying lance with the pay and the salvage. STAND DOWN at
/// the bottom bar's left, LAUNCH at its right. The pad starts on ORDERS.
pub(super) fn briefing(
    context: &egui::Context,
    briefing: &mercs_shell::shell::BriefingView,
    balance: Option<i32>,
    notice: &Option<String>,
) -> Option<Act> {
    let mut act = None;
    page(context, |ui, frame| {
        let detail = &briefing.detail;
        header(
            ui,
            frame,
            &format!("{} · {}", detail.definition.to_uppercase(), detail.faction),
            balance,
            |painter, x, cy| {
                line_mid(
                    painter,
                    x,
                    cy,
                    &format!("Scene {} · {}", detail.scenario, detail.campaign_year),
                    kit::size::LABEL,
                    Face::Mono,
                    0.0,
                    palette::TEXT_MUTED,
                    false,
                );
            },
        );
        let height = page_height(frame, 52.0);
        let left = frame.rect(kit::MARGIN, 52.0, 528.0, height);
        let journal_open = briefing.journal_open;
        panel_box(
            ui.painter(),
            left,
            palette::PANEL_READ,
            Some(palette::AMBER),
        );
        let orders_id = ("touch-briefing-page", "ORDERS");
        if segment(
            ui,
            orders_id,
            egui::Rect::from_min_size(left.min + egui::vec2(13.0, 10.0), egui::vec2(120.0, 48.0)),
            "ORDERS",
            !journal_open,
        ) {
            act = Some(Act::BriefingPage(false));
        }
        start_here(ui, egui::Id::new(orders_id));
        if briefing.journal.is_some()
            && segment(
                ui,
                ("touch-briefing-page", "JOURNAL"),
                egui::Rect::from_min_size(
                    left.min + egui::vec2(141.0, 10.0),
                    egui::vec2(120.0, 48.0),
                ),
                "JOURNAL",
                journal_open,
            )
        {
            act = Some(Act::BriefingPage(true));
        }
        let reading = egui::Rect::from_min_max(
            left.min + egui::vec2(24.0, 70.0),
            left.max - egui::vec2(12.0, 1.0),
        );
        scroll_region(ui, reading, ("touch-briefing", journal_open), |ui| {
            briefing_writes_in(ui, briefing, |ui| match (&briefing.journal, journal_open) {
                (Some(journal), true) => authored_in(ui, journal, Register::Journal, &touch_ramp()),
                _ => authored_in(ui, &briefing.orders_page, Register::Orders, &touch_ramp()),
            })
        });
        let lance_shown = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(egui::Id::new(LANCE_SHOWN)))
            .unwrap_or(false);
        for (label, x, lance) in [("TRANSMISSION", 560.0, false), ("LANCE", 752.0, true)] {
            if segment(
                ui,
                ("touch-briefing-right", label),
                frame.rect(x, 52.0, 184.0, 48.0),
                label,
                lance_shown == lance,
            ) {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new(LANCE_SHOWN), lance));
            }
        }
        if lance_shown {
            let column = frame.rect(560.0, 108.0, 376.0, height - 56.0);
            let painter = ui.painter().clone();
            panel_box(&painter, column, palette::PANEL_GLASS, None);
            scroll_region(
                ui,
                column.shrink2(egui::vec2(12.0, 8.0)),
                "touch-briefing-lance",
                |ui| {
                    read_line(
                        ui,
                        &touch_ramp().section,
                        palette::AMBER_DIM,
                        "DEPLOYING LANCE",
                    );
                    for lance in &briefing.lance {
                        ui.add_space(6.0);
                        read_line(
                            ui,
                            &theme::TypeStyle {
                                face: theme::Face::Condensed,
                                weight: 700,
                                size: 16.0,
                                line: 20.0,
                                tracking: 0.0,
                            },
                            palette::TEXT_TITLE,
                            &format!(
                                "{} · {}{}",
                                lance.slot + 1,
                                lance.pilot,
                                if lance.is_player { " (you)" } else { "" }
                            ),
                        );
                        read_line(
                            ui,
                            &touch_ramp().section,
                            palette::TEXT_MUTED,
                            &format!(
                                "{}{} · {} t",
                                lance.mech.as_deref().unwrap_or("no Mech"),
                                lance
                                    .model
                                    .as_deref()
                                    .map_or_else(String::new, |model| format!(" · {model}")),
                                lance.tonnage
                            ),
                        );
                    }
                    for words in briefing.lance_limit.iter().chain(&briefing.aerotech) {
                        ui.add_space(6.0);
                        read_line(ui, &touch_ramp().section, palette::TEXT_MUTED, words);
                    }
                    for words in &briefing.damaged {
                        ui.add_space(6.0);
                        read_line(ui, &touch_ramp().section, palette::MONEY_NEG, words);
                    }
                    ui.add_space(12.0);
                    for text in super::term_lines(&detail.terms, 9, "allowed on success") {
                        read_line(ui, &touch_ramp().data, palette::TEXT, &text);
                    }
                },
            );
        } else {
            let video = frame.rect(588.0, 108.0, 320.0, 180.0);
            crate::media::touch_picture(ui, video);
            let painter = ui.painter();
            painter.rect_stroke(
                video,
                0.0,
                egui::Stroke::new(1.0, kit::colour(palette::STROKE_GLASS)),
                egui::StrokeKind::Outside,
            );
            crate::media::touch_controls(
                ui,
                [
                    Some(frame.rect(560.0, 296.0, 112.0, 48.0)),
                    Some(frame.rect(680.0, 296.0, 112.0, 48.0)),
                    Some(frame.rect(800.0, 296.0, 136.0, 48.0)),
                ],
            );
        }
        let bar = kit::bottom_bar(ui, *frame, None);
        if kit::button(
            ui,
            egui::Id::new("touch-stand-down"),
            bar.button(kit::MARGIN, 152.0),
            "STAND DOWN",
            Kind::Glass,
            true,
        )
        .clicked()
        {
            act = Some(Act::StandDown);
        }
        let launch = bar.primary(176.0);
        if kit::button(
            ui,
            egui::Id::new("touch-launch"),
            launch,
            "LAUNCH",
            Kind::Primary,
            briefing.can_launch,
        )
        .clicked()
        {
            act = Some(Act::Launch);
        }
        // Beside LAUNCH: why it is dark, else the weapons that will not fire
        // (ADR 0336; the LANCE page lists them all).
        if let Some(words) = briefing.refusal.as_ref().or(briefing.damaged.first()) {
            let painter = ui.painter();
            let galley = kit::text(
                painter,
                words,
                kit::size::BODY,
                Face::Body,
                0.0,
                Some(480.0),
            );
            painter.galley(
                egui::pos2(
                    launch.left() - 16.0 - galley.size().x,
                    launch.center().y - galley.size().y * 0.5,
                ),
                galley,
                kit::colour(palette::MONEY_NEG),
            );
        }
        notice_at(ui.ctx(), frame, notice, true);
    });
    act
}

// ---------------------------------------------------------- Depart Starport

/// **Depart Starport** (board 2): one panel, the contract, the three notes
/// (the second for a Mercenary Commander's career alone, as the desktop
/// has it), the lance lines; BACK TO PREPARATION at the bottom bar's left,
/// DEPART at its right (greyed, and no pad stop, where the shell says no
/// departure). The pad starts on DEPART.
pub(super) fn departure(
    context: &egui::Context,
    departure: &mercs_shell::shell::DepartureView,
    commander: bool,
    balance: Option<i32>,
    notice: &Option<String>,
) -> Option<Act> {
    let mut act = None;
    page(context, |ui, frame| {
        // The shell shows no tabs on this screen (`Screen::shows_tabs`),
        // where the board draws the strip: the page's title is the header's,
        // as on the other pages without tabs.
        header(ui, frame, "DEPART STARPORT", balance, |_, _, _| {});
        let height = page_height(frame, 52.0);
        let panel = frame.rect(kit::MARGIN, 52.0, 912.0, height);
        let painter = ui.painter().clone();
        panel_box(&painter, panel, palette::PANEL_READ, Some(palette::AMBER));
        let left = panel.left() + 24.0;
        let mut y = panel.top() + 16.0;
        y = line(
            &painter,
            egui::pos2(left, y),
            &departure.definition.to_uppercase(),
            kit::size::BUTTON,
            Face::Condensed,
            0.0,
            palette::AMBER,
            None,
        )
        .bottom()
            + 8.0;
        // The date and what this departure means for it (item 17).
        let dated = format!("Current date  {}", departure.calendar.date);
        let mut notes: Vec<(&str, theme::Colour)> = Vec::new();
        if !departure.calendar.date.is_empty() {
            notes.push((&dated, palette::TEXT));
            notes.extend(departure.calendar.lines.iter().map(|l| {
                let ink = if l.warning {
                    palette::AMBER_BRIGHT
                } else {
                    palette::TEXT_MUTED
                };
                (l.text.as_str(), ink)
            }));
        }
        notes.push((
            "Commit to this contract and its intervening missions. Purchases, hiring and sales resume when the contract is resolved.",
            palette::TEXT,
        ));
        if commander {
            notes.push((
                "Complete customisation at Starport. Repairs and duty assignments remain available aboard ship.",
                palette::TEXT,
            ));
        }
        notes.push((
            "Departure saves your commitment before takeoff. Mission LAUNCH remains a separate action from briefing.",
            palette::TEXT_MUTED,
        ));
        for (words, ink) in notes {
            y = line(
                &painter,
                egui::pos2(left, y),
                words,
                kit::size::BODY,
                Face::Body,
                0.0,
                ink,
                Some(520.0),
            )
            .bottom()
                + 8.0;
        }
        let right = left + 520.0 + 32.0;
        let width = panel.right() - 24.0 - right;
        let mut y = panel.top() + 36.0;
        line(
            &painter,
            egui::pos2(right, y - 18.0),
            "THE LANCE",
            kit::size::LABEL,
            Face::CondensedLight,
            0.12,
            palette::AMBER_DIM,
            None,
        );
        for slot in &departure.lance {
            painter.rect_filled(
                egui::Rect::from_min_size(egui::pos2(right, y), egui::vec2(width, 1.0)),
                0.0,
                egui::Color32::from_white_alpha(31),
            );
            let ink = if slot.mech.is_some() {
                palette::TEXT
            } else {
                palette::TEXT_DISABLED
            };
            line_mid(
                &painter.with_clip_rect(egui::Rect::from_min_size(
                    egui::pos2(right, y),
                    egui::vec2(width, 40.0),
                )),
                right,
                y + 20.0,
                &format!(
                    "{} / {}",
                    slot.pilot,
                    slot.mech.as_deref().unwrap_or("UNASSIGNED")
                ),
                kit::size::DATA,
                Face::Mono,
                0.0,
                ink,
                false,
            );
            y += 40.0;
        }
        // The terms as the board showed them (item 25), under the lance:
        // the left column is the page's notes, and full.
        let terms = super::term_lines(&departure.terms, 12, "allowed");
        if !terms.is_empty() {
            y += 12.0;
            line(
                &painter,
                egui::pos2(right, y),
                "THE TERMS",
                kit::size::LABEL,
                Face::CondensedLight,
                0.12,
                palette::AMBER_DIM,
                None,
            );
            y += 18.0;
            for words in &terms {
                y = line(
                    &painter,
                    egui::pos2(right, y),
                    words,
                    kit::size::BODY,
                    Face::Body,
                    0.0,
                    palette::TEXT,
                    Some(width),
                )
                .bottom()
                    + 6.0;
            }
        }
        let bar = kit::bottom_bar(ui, *frame, None);
        let depart = egui::Id::new("touch-depart");
        if kit::button(
            ui,
            depart,
            bar.primary(176.0),
            "DEPART",
            Kind::Primary,
            departure.can_depart,
        )
        .clicked()
        {
            act = Some(Act::Depart);
        }
        let back = egui::Id::new("touch-back-to-preparation");
        if kit::button(
            ui,
            back,
            bar.button(kit::MARGIN, 224.0),
            "BACK TO PREPARATION",
            Kind::Glass,
            true,
        )
        .clicked()
        {
            act = Some(Act::StandDown);
        }
        start_here(ui, if departure.can_depart { depart } else { back });
        notice_at(ui.ctx(), frame, notice, false);
    });
    act
}

// ------------------------------------------------------------------ Movies

/// What the movie page's right-bar button is: the page's way on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MovieSkip {
    /// Takeoff: SKIP TO BRIDGE.
    Bridge,
    /// A cinematic: SKIP (the movie's own skip).
    Movie,
    /// The ending: MAIN MENU.
    MainMenu,
}

/// **Takeoff, a cinematic, the ending** (board 2, decision 3): full black,
/// the movie at the largest 1.6:1 the height allows (640 x 400), **no
/// tap-to-skip**: the page's button sits in the right letterbox bar, and the
/// pad starts on it. The movie's other controls (PAUSE or RESUME, REPLAY,
/// and SKIP VIDEO where the right button is not already the movie's skip)
/// stand in the left bar, where the desktop shows them over the picture.
/// With no movie playing, `words` (the page's own lines) take the picture's
/// place.
pub(super) fn movie(
    context: &egui::Context,
    skip: MovieSkip,
    words: &[(String, theme::Colour, f32)],
) -> Option<Act> {
    let mut act = None;
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(egui::Color32::BLACK))
        .show(context, |ui| {
            let frame = Frame::of(ui.ctx());
            let half = frame.extra() * 0.5;
            let picture = frame.rect(160.0, 20.0 + half, 640.0, 400.0);
            let presenting = crate::media::touch_picture(ui, picture);
            if !presenting {
                let painter = ui.painter();
                let mut y = picture.top() + 80.0;
                for (text, ink, size) in words {
                    // Titles condensed, figures mono, sentences the body face.
                    let face = if *size > 18.0 {
                        Face::Condensed
                    } else if *size > kit::size::BODY {
                        Face::Body
                    } else {
                        Face::Mono
                    };
                    let galley = kit::text(painter, text, *size, face, 0.02, Some(560.0));
                    let at = egui::pos2(picture.center().x - galley.size().x * 0.5, y);
                    y += galley.size().y + 12.0;
                    painter.galley(at, galley, kit::colour(*ink));
                }
            }
            let (label, own_skip) = match skip {
                MovieSkip::Bridge => ("SKIP TO BRIDGE", true),
                MovieSkip::Movie => ("SKIP", false),
                MovieSkip::MainMenu => ("MAIN MENU", true),
            };
            let skip_id = egui::Id::new("touch-movie-skip");
            let width = kit::button_width(ui.painter(), label, Kind::Glass).max(136.0);
            let place = frame.bottom_rect(936.0 - width, 376.0, width, 48.0);
            let enabled = skip != MovieSkip::Movie || presenting;
            if kit::button(ui, skip_id, place, label, Kind::Glass, enabled).clicked() {
                match skip {
                    MovieSkip::Bridge => act = Some(Act::FinishTakeoff),
                    MovieSkip::MainMenu => act = Some(Act::EndingToTitle),
                    MovieSkip::Movie => crate::media::touch_skip(ui.ctx()),
                }
            }
            start_here(ui, skip_id);
            let column = |i: f32| Some(frame.bottom_rect(16.0, 264.0 + 56.0 * i, 128.0, 48.0));
            crate::media::touch_controls(
                ui,
                [
                    column(1.0),
                    column(2.0),
                    own_skip.then(|| column(0.0)).flatten(),
                ],
            );
        });
    act
}

// ---------------------------------------------------------------- Debrief

/// **The Debrief** (board 2, no tabs): the header (DEBRIEF and the
/// contract, the outcome's badge, the balance); the after-action pane
/// (528) with REPORT / NEWS where the outcome has news (the board's labels
/// for the code's DEBRIEF / NEWS pages); OBJECTIVES (376 x 144) and
/// SETTLEMENT (376 x 148: PAY, EXPENSES, BALANCE) at the right; CONTINUE at
/// the bottom bar's right, where the pad starts.
pub(super) fn debrief(
    context: &egui::Context,
    debrief: &mercs_shell::shell::DebriefView,
    balance: Option<i32>,
    notice: &Option<String>,
) -> Option<Act> {
    use mercs_shell::shell::Block;
    let mut act = None;
    page(context, |ui, frame| {
        let bar = kit::bottom_bar(ui, *frame, None);
        let next = egui::Id::new("touch-continue");
        if kit::button(
            ui,
            next,
            bar.primary(176.0),
            "CONTINUE",
            Kind::Primary,
            true,
        )
        .clicked()
        {
            act = Some(Act::ContinueDebrief);
        }
        start_here(ui, next);
        notice_at(ui.ctx(), frame, notice, true);
        let Some(record) = &debrief.record else {
            header(ui, frame, "DEBRIEF", balance, |_, _, _| {});
            return;
        };
        // The pay and the balance count (`crate::count_up`); the header's
        // C-BILLS is the balance after and counts with it.
        let moment = debrief_count(ui, record);
        let s = &record.settlement;
        let counted = balance
            .filter(|b| s.applied && *b == s.balance_after)
            .map(|b| (moment.total(s.balance_before, b), b));
        header_counted(
            ui,
            frame,
            &format!("DEBRIEF · {}", record.definition.to_uppercase()),
            counted.or(balance.map(|b| (b, b))),
            |painter, x, cy| {
                let (words, ink) = if record.success {
                    ("MISSION SUCCESS", palette::MONEY_POS)
                } else {
                    ("MISSION FAILURE", palette::MONEY_NEG)
                };
                let galley = kit::text(
                    painter,
                    words,
                    kit::size::CHIP,
                    Face::CondensedLight,
                    0.12,
                    None,
                );
                let badge = egui::Rect::from_min_size(
                    egui::pos2(x, cy - galley.size().y * 0.5 - 2.0),
                    galley.size() + egui::vec2(16.0, 4.0),
                );
                painter.rect_stroke(
                    badge,
                    0.0,
                    egui::Stroke::new(1.0, kit::colour(ink)),
                    egui::StrokeKind::Inside,
                );
                painter.galley(badge.min + egui::vec2(8.0, 2.0), galley, kit::colour(ink));
            },
        );
        let height = page_height(frame, 52.0);
        let left = frame.rect(kit::MARGIN, 52.0, 528.0, height);
        panel_box(
            ui.painter(),
            left,
            palette::PANEL_READ,
            Some(palette::AMBER),
        );
        let news = debrief.text.as_ref().and_then(|t| t.news.as_ref());
        let news_open = debrief.news_open;
        if news.is_some() {
            for (label, x, open) in [("REPORT", 13.0, false), ("NEWS", 141.0, true)] {
                if segment(
                    ui,
                    ("touch-debrief-page", label),
                    egui::Rect::from_min_size(
                        left.min + egui::vec2(x, 10.0),
                        egui::vec2(120.0, 48.0),
                    ),
                    label,
                    news_open == open,
                ) {
                    act = Some(Act::DebriefPage(open));
                }
            }
        }
        let reading = egui::Rect::from_min_max(
            left.min + egui::vec2(24.0, if news.is_some() { 70.0 } else { 16.0 }),
            left.max - egui::vec2(12.0, 1.0),
        );
        scroll_region(ui, reading, ("touch-debrief", news_open), |ui| {
            if let (Some(news), true) = (news, news_open) {
                authored_in(ui, news, Register::Orders, &touch_ramp());
                return;
            }
            // Why a won mission offers no salvage, with the results: the
            // right column is full, so the report's first line, beside
            // OBJECTIVES and in its cash bounty's weight, above the fold.
            let withheld = record.salvage_withheld.filter(|_| !record.salvage_allowed);
            if let Some(withheld) = withheld {
                read_line(ui, &touch_ramp().data, palette::TEXT_MUTED, withheld.line());
            }
            match &debrief.text {
                // The objectives have their own panel: the report's `\q`
                // is left out here.
                Some(text) if text.on_file => {
                    let report: Vec<Block> = text
                        .report
                        .iter()
                        .filter(|b| !matches!(b, Block::Table))
                        .cloned()
                        .collect();
                    authored_in(ui, &report, Register::Orders, &touch_ramp());
                }
                Some(text) => read_line(
                    ui,
                    &touch_ramp().data,
                    palette::TEXT_MUTED,
                    &format!("No briefing/debriefing on file for: {}", text.name),
                ),
                None => {}
            }
            ui.add_space(12.0);
            // What the contract hands over, after the outcome it is for.
            for line in &debrief.awards {
                read_line(ui, &touch_ramp().data, palette::TEXT_MUTED, line);
            }
            let aerotech: Vec<String> = record.aerotech_lost.iter().cloned().collect();
            for (lost, what) in [
                (&record.mechs_lost, "Mechs lost"),
                (&record.crew_lost, "Crew lost"),
                (&aerotech, "Aerotech lost"),
            ] {
                if !lost.is_empty() {
                    read_line(
                        ui,
                        &touch_ramp().data,
                        palette::MONEY_NEG,
                        &format!("{what}: {}", lost.join(", ")),
                    );
                }
            }
            ui.add_space(8.0);
            if withheld.is_none() {
                read_line(
                    ui,
                    &touch_ramp().data,
                    palette::TEXT_MUTED,
                    if record.salvage_allowed {
                        "Salvage: this contract allows recovery. Continue to review any candidate wrecks."
                    } else {
                        "Salvage: none on this contract."
                    },
                );
            }
        });
        // OBJECTIVES: the code's rows, their time and their status.
        let objectives = frame.rect(560.0, 52.0, 376.0, 144.0);
        let painter = ui.painter().clone();
        panel_box(
            &painter,
            objectives,
            palette::PANEL_GLASS,
            Some(palette::AMBER),
        );
        line_mid(
            &painter,
            objectives.left() + 12.0,
            objectives.top() + 19.0,
            "OBJECTIVES",
            kit::size::PANEL_TITLE,
            Face::Condensed,
            0.06,
            palette::TEXT_TITLE,
            false,
        );
        let table = &record.table;
        let rows = egui::Rect::from_min_max(
            objectives.min + egui::vec2(12.0, 38.0),
            objectives.max - egui::vec2(12.0, 1.0),
        );
        scroll_region(ui, rows, "touch-debrief-objectives", |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            if table.rows.is_empty() {
                read_line(
                    ui,
                    &touch_ramp().data,
                    palette::TEXT_MUTED,
                    "The result names no objectives.",
                );
            }
            let width = rows.width() - 8.0;
            for row in &table.rows {
                // A long objective wraps in its column, the row as tall as
                // its lines, never clipped (it ran under the time before);
                // the time and the status stay on its first line.
                let painter = ui.painter().clone();
                let succeeded = row.status == "Successful";
                let status = row.status.to_uppercase();
                let status_galley = kit::text(
                    &painter,
                    &status,
                    kit::size::BODY,
                    Face::CondensedLight,
                    0.1,
                    None,
                );
                let time = row
                    .time
                    .map_or_else(|| "DNF".to_owned(), |(m, s)| format!("{m:02}:{s:02}"));
                let time_galley =
                    kit::text(&painter, &time, kit::size::BODY, Face::Mono, 0.0, None);
                let column =
                    (width - status_galley.size().x - time_galley.size().x - 20.0).max(48.0);
                let objective = kit::text(
                    &painter,
                    &row.objective,
                    kit::size::BODY,
                    Face::Body,
                    0.0,
                    Some(column),
                );
                let first = 16.0;
                let tall = (objective.size().y + 12.0).max(32.0);
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(width, tall), egui::Sense::hover());
                painter.rect_filled(
                    egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
                    0.0,
                    egui::Color32::from_white_alpha(31),
                );
                let status = line_mid(
                    &painter,
                    rect.right(),
                    rect.top() + first,
                    &status,
                    kit::size::BODY,
                    Face::CondensedLight,
                    0.1,
                    if succeeded {
                        palette::MONEY_POS
                    } else {
                        palette::MONEY_NEG
                    },
                    true,
                );
                line_mid(
                    &painter,
                    status.left() - 10.0,
                    rect.top() + first,
                    &time,
                    kit::size::BODY,
                    Face::Mono,
                    0.0,
                    palette::TEXT_MUTED,
                    true,
                );
                let line_height = objective.size().y / objective.rows.len().max(1) as f32;
                painter.galley(
                    egui::pos2(rect.left(), rect.top() + first - line_height * 0.5),
                    objective,
                    kit::colour(palette::TEXT),
                );
            }
            if let Some(bounty) = table.bounty {
                ui.add_space(4.0);
                // A figure to read: the kit's floor is 14 (it was the
                // 12 section label).
                read_line(
                    ui,
                    &touch_ramp().data,
                    palette::TEXT_MUTED,
                    &format!(
                        "Cash bounty for {} confirmed kill{}  {}",
                        table.kills,
                        if table.kills == 1 { "" } else { "s" },
                        figure(bounty)
                    ),
                );
            }
        });
        // SETTLEMENT: what came in, what went out, and the balance after.
        let settlement = frame.rect(560.0, 204.0, 376.0, 148.0 + frame.extra());
        painter.rect_filled(settlement, 0.0, kit::colour(palette::BAR_GLASS));
        painter.rect_stroke(
            settlement,
            0.0,
            egui::Stroke::new(1.0, egui::Color32::from_white_alpha(51)),
            egui::StrokeKind::Inside,
        );
        painter.rect_filled(
            egui::Rect::from_min_max(
                egui::pos2(settlement.left(), settlement.bottom() - 2.0),
                settlement.max,
            ),
            0.0,
            kit::colour(palette::AMBER),
        );
        line_mid(
            &painter,
            settlement.left() + 12.0,
            settlement.top() + 19.0,
            "SETTLEMENT",
            kit::size::PANEL_TITLE,
            Face::Condensed,
            0.06,
            palette::TEXT_TITLE,
            false,
        );
        let income = s.gross_payment.wrapping_add(s.compensation);
        let balance_shown = moment.total(s.balance_before, s.balance_after);
        let after_ink = if balance_shown < 0 {
            palette::MONEY_NEG
        } else {
            palette::AMBER
        };
        let mut y = settlement.top() + 38.0;
        for (label, (amount, last), ink, size, tall) in [
            (
                "PAY",
                (moment.reward(income), income),
                palette::MONEY_POS,
                16.0,
                30.0,
            ),
            (
                "EXPENSES",
                (-s.expenses, -s.expenses),
                palette::MONEY_NEG,
                16.0,
                30.0,
            ),
            (
                "BALANCE",
                (balance_shown, s.balance_after),
                after_ink,
                20.0,
                36.0,
            ),
        ] {
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(settlement.left() + 12.0, y),
                    egui::vec2(settlement.width() - 24.0, 1.0),
                ),
                0.0,
                egui::Color32::from_white_alpha(31),
            );
            let cy = y + tall * 0.5;
            line_mid(
                &painter,
                settlement.left() + 12.0,
                cy,
                label,
                kit::size::BODY,
                Face::CondensedLight,
                0.12,
                palette::AMBER_DIM,
                false,
            );
            line_mid(
                &painter,
                settlement.right() - 12.0,
                cy,
                &crate::count_up::figure(amount, last, figure),
                size,
                Face::Mono,
                0.0,
                ink,
                true,
            );
            y += tall;
        }
        if !s.applied {
            line(
                &painter,
                egui::pos2(settlement.left() + 12.0, y + 4.0),
                "Computed and not applied: the linear mode keeps no books.",
                kit::size::LABEL,
                Face::Mono,
                0.0,
                palette::TEXT_MUTED,
                Some(settlement.width() - 24.0),
            );
        }
    });
    act
}

// ------------------------------------------------------ The page that asks once

/// **The page that asks once** (board 2, decision 6): a panel on the
/// dimmed scene, the question, its consequence in 16/24, two 56 buttons
/// apart, the safe one left; the destructive one danger red (`#E0392B`,
/// white text: the board's change to confirm, the owner's to say). The pad
/// starts on the safe one.
fn ask_once(
    context: &egui::Context,
    title: &str,
    lines: &[&str],
    safe: (&str, Act),
    danger: (&str, Act),
    notice: &Option<String>,
) -> Option<Act> {
    let mut act = None;
    egui::CentralPanel::default()
        .frame(egui::Frame::new())
        .show(context, |ui| {
            let frame = Frame::of(ui.ctx());
            let painter = ui.painter().clone();
            painter.rect_filled(frame.screen, 0.0, egui::Color32::from_black_alpha(166));
            let half = frame.extra() * 0.5;
            let panel = frame.rect(200.0, 88.0 + half, 560.0, 264.0);
            painter.rect_filled(
                panel,
                0.0,
                egui::Color32::from_rgba_unmultiplied(6, 6, 8, 235),
            );
            painter.rect_stroke(
                panel,
                0.0,
                egui::Stroke::new(1.0, kit::colour(palette::STROKE_GLASS)),
                egui::StrokeKind::Inside,
            );
            painter.rect_filled(
                egui::Rect::from_min_size(panel.min, egui::vec2(panel.width(), 2.0)),
                0.0,
                kit::colour(palette::DANGER),
            );
            let mut y = panel.top() + 20.0;
            y = line(
                &painter,
                egui::pos2(panel.left() + 28.0, y),
                &title.to_uppercase(),
                kit::size::PAGE_TITLE,
                Face::Condensed,
                0.04,
                palette::TEXT_TITLE,
                None,
            )
            .bottom()
                + 12.0;
            for (index, words) in lines.iter().enumerate() {
                y = line(
                    &painter,
                    egui::pos2(panel.left() + 28.0, y),
                    words,
                    if index == 0 { 16.0 } else { kit::size::BODY },
                    Face::Body,
                    0.0,
                    if index == 0 {
                        palette::TEXT
                    } else {
                        palette::TEXT_MUTED
                    },
                    Some(panel.width() - 56.0),
                )
                .bottom()
                    + 8.0;
            }
            let top = panel.bottom() - 24.0 - kit::PRIMARY_HEIGHT;
            let safe_id = egui::Id::new("touch-ask-safe");
            let safe_width = kit::button_width(&painter, safe.0, Kind::Glass).max(216.0);
            if kit::button(
                ui,
                safe_id,
                egui::Rect::from_min_size(
                    egui::pos2(panel.left() + 28.0, top),
                    egui::vec2(safe_width, kit::PRIMARY_HEIGHT),
                ),
                safe.0,
                Kind::Glass,
                true,
            )
            .clicked()
            {
                act = Some(safe.1);
            }
            start_here(ui, safe_id);
            let danger_width = kit::button_width(&painter, danger.0, Kind::DangerSolid).max(240.0);
            if kit::button(
                ui,
                egui::Id::new("touch-ask-danger"),
                egui::Rect::from_min_size(
                    egui::pos2(panel.right() - 28.0 - danger_width, top),
                    egui::vec2(danger_width, kit::PRIMARY_HEIGHT),
                ),
                danger.0,
                Kind::DangerSolid,
                true,
            )
            .clicked()
            {
                act = Some(danger.1);
            }
            notice_at(ui.ctx(), &frame, notice, true);
        });
    act
}

/// Cancel contract, asked once: KEEP CONTRACT (safe) and CANCEL AND
/// RETURN (danger), the desktop's words.
pub(super) fn cancel_contract(context: &egui::Context, notice: &Option<String>) -> Option<Act> {
    ask_once(
        context,
        "Cancel contract",
        &[
            "Abandon this contract and return your company to Starport? This saves the return without a mission payment.",
        ],
        ("KEEP CONTRACT", Act::KeepContract),
        ("CANCEL AND RETURN", Act::CancelContract),
        notice,
    )
}

/// Story complete, asked once: CONTINUE PLAYING (safe) and RETIRE (the
/// career's end, danger), the desktop's words.
pub(super) fn story_complete(context: &egui::Context, notice: &Option<String>) -> Option<Act> {
    ask_once(
        context,
        "Story complete",
        &[
            "Continue leading your company, or retire with its current net worth.",
            "Continue opens unfinished named contracts and new random contracts.",
        ],
        ("CONTINUE PLAYING", Act::FinishStory(true)),
        ("RETIRE", Act::FinishStory(false)),
        notice,
    )
}

// ---------------------------------------------------------------- Salvage

/// Salvage's part rows with their TAKE, units: the row 440 and TAKE 88.
const SALVAGE_ROWS: f32 = 536.0;

/// The salvage page's mode: the parts (false) or the wrecks and the hold
/// (true). The page's own choice (board 2, decision 4).
const SALVAGE_WRECKS: &str = "touch-salvage-wrecks";

/// The Mech whose LEAVE MECH is being asked (the hold's index). The page's
/// own state, as its mode is.
const SALVAGE_LEAVE: &str = "touch-salvage-leave";

/// A category's bar colour on its chip and its rows (the board's).
fn category_bar(category: SalvageCategory) -> Option<egui::Color32> {
    match category {
        SalvageCategory::Energy => Some(egui::Color32::from_rgb(0xF0, 0x78, 0x70)),
        SalvageCategory::Ballistic => Some(egui::Color32::from_rgb(0xE8, 0xC5, 0x52)),
        SalvageCategory::Missile => Some(egui::Color32::from_rgb(0x8F, 0xC8, 0x79)),
        SalvageCategory::Equipment => Some(egui::Color32::from_rgb(0x9A, 0xA5, 0xB4)),
        SalvageCategory::Ammunition | SalvageCategory::Mechs => None,
    }
}

fn count_of(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// **Salvage** (board 2, **no tabs**, the owner's word): the header (the
/// hangar and the hold, the balance), the two modes, and the bottom bar's
/// BACK, RESET PICKS and ACCEPT SALVAGE. PARTS: the filter chips; the part
/// rows (440) each with **its own TAKE** (88 x 56) beside it; the selected
/// part's panel with what the desktop's hover told as text, TAKE and TAKE
/// ALL SHOWN. WRECKS AND HOLD: the wrecks with STORE MECH where one can be
/// stored whole; the hold's Mechs (LEAVE MECH), its items (LEAVE ITEM) and
/// what is left behind (TAKE BACK). The pad starts on the first part row.
pub(super) fn salvage(
    context: &egui::Context,
    view: &mercs_shell::shell::SalvageView,
    balance: Option<i32>,
    notice: &Option<String>,
) -> Option<Act> {
    // **Leaving salvage is asked once** (item 20): the shell holds the
    // question, so the page behind it keeps its draft, filter and scroll.
    if let Some(confirm) = &view.confirm {
        return leave_salvage(context, confirm, notice);
    }
    // LEAVE MECH asks once first (board 2, decision 6; the desktop's acts
    // at once): its page while a Mech's leaving is asked.
    let asking = context.data(|d| d.get_temp::<usize>(egui::Id::new(SALVAGE_LEAVE)));
    if let Some(index) = asking {
        match view.mechs.iter().find(|(i, _)| *i == index) {
            Some((_, name)) => {
                let answer = leave_mech(context, index, name, notice);
                if answer.is_some() {
                    context.data_mut(|d| d.remove::<usize>(egui::Id::new(SALVAGE_LEAVE)));
                }
                return answer.filter(|a| *a != Act::SalvageKeepMech);
            }
            None => context.data_mut(|d| d.remove::<usize>(egui::Id::new(SALVAGE_LEAVE))),
        }
    }
    let act = salvage_page(context, view, balance, notice);
    if let Some(Act::SalvageLeaveMech(index)) = act {
        context.data_mut(|d| d.insert_temp(egui::Id::new(SALVAGE_LEAVE), index));
        context.request_repaint();
        return None;
    }
    act
}

/// Up to four of `lines` as one sentence, the rest counted.
fn listed(lines: &[String]) -> String {
    let mut shown: Vec<&str> = lines.iter().take(4).map(String::as_str).collect();
    let more = lines.len().saturating_sub(shown.len());
    let rest = format!("and {more} more");
    if more > 0 {
        shown.push(&rest);
    }
    format!("{}.", shown.join("; "))
}

/// **Leaving salvage, asked once** (item 20): REVIEW SALVAGE (safe, the
/// pad's start) and LEAVE REMAINING SALVAGE (danger), with what the company
/// keeps and what stays on the field in the shell's own words.
fn leave_salvage(
    context: &egui::Context,
    confirm: &mercs_shell::shell::SalvageLeaveView,
    notice: &Option<String>,
) -> Option<Act> {
    ask_once(
        context,
        if confirm.everything {
            "Leave all salvage"
        } else {
            "Leave remaining salvage"
        },
        &[
            &format!("Left on the field: {}", listed(&confirm.lost)),
            &format!("The company keeps: {}", listed(&confirm.kept)),
            "What is left cannot be recovered after this.",
        ],
        ("REVIEW SALVAGE", Act::SalvageReview),
        ("LEAVE REMAINING SALVAGE", Act::SalvageLeaveRemaining),
        notice,
    )
}

/// **LEAVE MECH, asked once** (board 2's page that asks once): KEEP MECH
/// (safe, the pad's start) and LEAVE MECH (danger), what leaving does in
/// the shell's own terms (`SalvageSession::leave_mech`).
fn leave_mech(
    context: &egui::Context,
    index: usize,
    name: &str,
    notice: &Option<String>,
) -> Option<Act> {
    ask_once(
        context,
        "Leave Mech",
        &[
            &format!(
                "Leave the {name} behind? It goes onto the salvage pile with the wrecks, and its pilot is unassigned."
            ),
            "RESET PICKS brings it back; ACCEPT SALVAGE leaves it for good.",
        ],
        ("KEEP MECH", Act::SalvageKeepMech),
        ("LEAVE MECH", Act::SalvageLeaveMech(index)),
        notice,
    )
}

/// **The pad's B on LEAVE MECH's ask** is KEEP MECH, not the salvage page's
/// back (which would discard the picks): answers whether it was taken.
pub(super) fn salvage_ask_back(context: &egui::Context) -> bool {
    let asking = context.data(|d| d.get_temp::<usize>(egui::Id::new(SALVAGE_LEAVE)));
    if asking.is_some() {
        context.data_mut(|d| d.remove::<usize>(egui::Id::new(SALVAGE_LEAVE)));
        context.request_repaint();
    }
    asking.is_some()
}

/// Salvage's own page, under LEAVE MECH's ask.
fn salvage_page(
    context: &egui::Context,
    view: &mercs_shell::shell::SalvageView,
    balance: Option<i32>,
    notice: &Option<String>,
) -> Option<Act> {
    use mercs_campaign::salvage::{HOLD_CAPACITY, TAKE_LIMIT};
    let mut act = None;
    page(context, |ui, frame| {
        header(ui, frame, "SALVAGE", balance, |painter, x, cy| {
            line_mid(
                painter,
                x,
                cy,
                &format!(
                    "Hangar {} / 12 · storage {} slots · no charge or credit",
                    view.hangar_count, view.capacity
                ),
                kit::size::LABEL,
                Face::Mono,
                0.0,
                palette::TEXT_MUTED,
                false,
            );
        });
        let wrecks_shown = ui
            .ctx()
            .data(|d| d.get_temp::<bool>(egui::Id::new(SALVAGE_WRECKS)))
            .unwrap_or(false);
        for (label, x, width, wrecks) in [
            ("PARTS", 640.0, 120.0, false),
            ("WRECKS AND HOLD", 768.0, 168.0, true),
        ] {
            if segment(
                ui,
                ("touch-salvage-mode", label),
                frame.rect(x, 52.0, width, 48.0),
                label,
                wrecks_shown == wrecks,
            ) {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new(SALVAGE_WRECKS), wrecks));
            }
        }
        let height = page_height(frame, 108.0);
        let mut start = None;
        if wrecks_shown {
            salvage_wrecks(ui, frame, view, height, &mut act, &mut start);
        } else {
            // The chips: ALL and each category, with what is left in it.
            let mut chips: Vec<(String, Option<SalvageCategory>)> =
                vec![(format!("ALL {}", view.available), None)];
            for line in &view.categories {
                chips.push((
                    format!("{} {}", line.category.label(), line.available),
                    Some(line.category),
                ));
            }
            let painter = ui.painter().clone();
            let natural: Vec<f32> = chips
                .iter()
                .map(|(label, _)| {
                    (kit::text(
                        &painter,
                        label,
                        kit::size::CHIP,
                        Face::CondensedLight,
                        0.08,
                        None,
                    )
                    .size()
                    .x + 24.0)
                        .max(64.0)
                })
                .collect();
            let room = 608.0 - kit::GAP * (chips.len() as f32 - 1.0);
            let wanted: f32 = natural.iter().sum();
            let squeeze = if wanted > room { room / wanted } else { 1.0 };
            let mut x = kit::MARGIN;
            for ((label, category), width) in chips.iter().zip(natural) {
                let width = (width * squeeze).max(48.0);
                if kit::chip(
                    ui,
                    egui::Id::new(("touch-salvage-chip", label.split(' ').next())),
                    frame.rect(x, 52.0, width, 48.0),
                    label,
                    view.filter == *category,
                    category.and_then(category_bar),
                )
                .clicked()
                {
                    act = Some(Act::SalvageFilter(*category));
                }
                x += width + kit::GAP;
            }
            // The part rows, each with its own TAKE beside it.
            // The part rows 440 (480 before) and the part's panel 368 (328): the
            // panel's facts then fit whole on the phone, none wrapping and
            // no drag for the last two (the fault board 2's part left).
            let rows = frame.rect(kit::MARGIN, 108.0, SALVAGE_ROWS, height);
            // The rows' own fills are faint: the panel's glass under them,
            // so the hall does not show through the list.
            painter.rect_filled(rows, 0.0, kit::colour(palette::PANEL_GLASS));
            scroll_region(ui, rows, "touch-salvage-parts", |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                if view.parts.is_empty() {
                    read_line(
                        ui,
                        &touch_ramp().data,
                        palette::TEXT_MUTED,
                        "Nothing left to take here.",
                    );
                }
                for (index, part) in view.parts.iter().enumerate() {
                    let (rect, _) = ui.allocate_exact_size(
                        egui::vec2(SALVAGE_ROWS, kit::ROW_TWO),
                        egui::Sense::hover(),
                    );
                    let row = egui::Rect::from_min_size(
                        rect.min,
                        egui::vec2(SALVAGE_ROWS - 96.0, kit::ROW_TWO),
                    );
                    let id = egui::Id::new(("touch-salvage-part", part.candidate, part.code));
                    let [damage, condition] = condition_words(part.condition);
                    let sub = format!("{} · {} · {condition}", part.wreck, part.sections);
                    let picked = row_two(
                        ui,
                        id,
                        row,
                        row_title(&part.label, palette::TEXT_TITLE),
                        Words {
                            damage,
                            ..mono_sub(&sub, palette::TEXT_MUTED)
                        },
                        view.selected == Some(index),
                    );
                    if let Some(bar) = category_bar(part.category) {
                        ui.painter().with_clip_rect(ui.clip_rect()).rect_filled(
                            egui::Rect::from_min_size(row.min, egui::vec2(3.0, row.height())),
                            0.0,
                            bar,
                        );
                    }
                    if index == 0 {
                        start = Some(id);
                    }
                    if picked.clicked() {
                        act = Some(Act::SalvagePick(part.candidate, part.code));
                    }
                    let take = egui::Rect::from_min_size(
                        egui::pos2(row.right() + 8.0, rect.top()),
                        egui::vec2(88.0, kit::ROW_TWO),
                    );
                    if kit::button(
                        ui,
                        egui::Id::new(("touch-salvage-take", part.candidate, part.code)),
                        take,
                        "TAKE",
                        Kind::Glass,
                        true,
                    )
                    .clicked()
                    {
                        act = Some(Act::SalvageTake(part.candidate, part.code));
                    }
                }
            });
            // The selected part, and what the desktop's hover said.
            let panel = frame.rect(
                kit::MARGIN + SALVAGE_ROWS + 8.0,
                108.0,
                912.0 - SALVAGE_ROWS - 8.0,
                height,
            );
            panel_box(&painter, panel, palette::PANEL_GLASS, Some(palette::AMBER));
            let part = view.selected.and_then(|i| view.parts.get(i));
            let buttons_top = panel.bottom() - 8.0 - 48.0;
            let facts = egui::Rect::from_min_max(
                panel.min + egui::vec2(12.0, 10.0),
                egui::pos2(panel.right() - 4.0, buttons_top - 4.0),
            );
            scroll_region(ui, facts, "touch-salvage-detail", |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let Some(part) = part else {
                    read_line(
                        ui,
                        &touch_ramp().title,
                        palette::TEXT_TITLE,
                        "SELECTED PART",
                    );
                    read_line(
                        ui,
                        &touch_ramp().data,
                        palette::TEXT_MUTED,
                        "Pick a part to see where it comes from.",
                    );
                    return;
                };
                read_line(ui, &touch_ramp().title, palette::TEXT_TITLE, &part.label);
                let [damage, condition] = condition_words(part.condition);
                let style = touch_ramp().data;
                let line = super::damage_line(
                    [
                        "",
                        damage,
                        &format!(
                            "{condition} · {} · store value {}",
                            part.category.label(),
                            figure(part.value)
                        ),
                    ],
                    &egui::TextFormat {
                        extra_letter_spacing: style.tracking * style.size,
                        ..egui::TextFormat::simple(
                            crate::ui::font_id(&style),
                            kit::colour(palette::TEXT_MUTED),
                        )
                    },
                );
                ui.add(egui::Label::new(line).wrap());
                ui.add_space(4.0);
                let wreck = view.wrecks.get(part.candidate);
                let taken = view
                    .categories
                    .iter()
                    .find(|c| c.category == part.category)
                    .map_or(0, |c| c.taken);
                for (name, value, ink) in [
                    (
                        "From",
                        wreck.map_or_else(
                            || part.wreck.clone(),
                            |w| format!("{} · {} t", w.name, w.tonnage),
                        ),
                        palette::TEXT,
                    ),
                    (
                        "Mounted in",
                        format!(
                            "{} · {}",
                            part.sections,
                            count_of(part.slots, "slot", "slots")
                        ),
                        palette::TEXT,
                    ),
                    (
                        "Hold space",
                        format!(
                            "{} · {} free",
                            count_of(part.hold.max(0) as usize, "slot", "slots"),
                            HOLD_CAPACITY - view.capacity
                        ),
                        palette::TEXT,
                    ),
                    (
                        "Taken this visit",
                        format!(
                            "{taken} / {TAKE_LIMIT} {}",
                            part.category.label().to_lowercase()
                        ),
                        palette::AMBER,
                    ),
                    (
                        "In company stores",
                        format!("{} intact · {} damaged", view.held[0], view.held[1]),
                        palette::TEXT,
                    ),
                ] {
                    read_line(ui, &touch_ramp().data, ink, &format!("{name}: {value}"));
                }
                if wreck.is_some_and(|w| w.storable) {
                    read_line(
                        ui,
                        &touch_ramp().data,
                        palette::TEXT_MUTED,
                        "Its wreck can also be stored whole.",
                    );
                }
            });
            if kit::button(
                ui,
                egui::Id::new("touch-salvage-take-selected"),
                egui::Rect::from_min_size(
                    egui::pos2(panel.left() + 13.0, buttons_top),
                    egui::vec2(120.0, 48.0),
                ),
                "TAKE",
                Kind::Glass,
                part.is_some(),
            )
            .clicked()
                && let Some(part) = part
            {
                act = Some(Act::SalvageTake(part.candidate, part.code));
            }
            if kit::button(
                ui,
                egui::Id::new("touch-salvage-take-all"),
                egui::Rect::from_min_size(
                    egui::pos2(panel.left() + 141.0, buttons_top),
                    egui::vec2(panel.width() - 154.0, 48.0),
                ),
                "TAKE ALL SHOWN",
                Kind::Glass,
                !view.parts.is_empty(),
            )
            .clicked()
            {
                act = Some(Act::SalvageTakeAll);
            }
        }
        let bar = kit::bottom_bar(ui, *frame, Some("BACK"));
        if bar.back.as_ref().is_some_and(egui::Response::clicked) {
            act = Some(Act::SalvageBack);
        }
        if kit::button(
            ui,
            egui::Id::new("touch-salvage-reset"),
            bar.button(152.0, 144.0),
            "RESET PICKS",
            Kind::Glass,
            true,
        )
        .clicked()
        {
            act = Some(Act::SalvageReset);
        }
        let accept = egui::Id::new("touch-salvage-accept");
        if kit::button(
            ui,
            accept,
            bar.primary(216.0),
            "ACCEPT SALVAGE",
            Kind::Primary,
            true,
        )
        .clicked()
        {
            act = Some(Act::SalvageAccept);
        }
        start_here(ui, start.unwrap_or(accept));
        notice_at(ui.ctx(), frame, notice, true);
    });
    act
}

/// Salvage's WRECKS AND HOLD: the wrecks (448) and the company's hold
/// (456), each a scroll the finger drags.
fn salvage_wrecks(
    ui: &mut Ui,
    frame: &Frame,
    view: &mercs_shell::shell::SalvageView,
    height: f32,
    act: &mut Option<Act>,
    start: &mut Option<egui::Id>,
) {
    let painter = ui.painter().clone();
    let wrecks = frame.rect(kit::MARGIN, 108.0, 448.0, height);
    panel_box(&painter, wrecks, palette::PANEL_GLASS, Some(palette::AMBER));
    panel_title(&painter, wrecks, "Wrecks");
    let inside = egui::Rect::from_min_max(
        wrecks.min + egui::vec2(12.0, 42.0),
        wrecks.max - egui::vec2(4.0, 1.0),
    );
    scroll_region(ui, inside, "touch-salvage-wreck-list", |ui| {
        if view.wrecks.is_empty() {
            read_line(
                ui,
                &touch_ramp().data,
                palette::TEXT_MUTED,
                "No wrecks remain.",
            );
        }
        for (index, wreck) in view.wrecks.iter().enumerate() {
            let tall = if wreck.storable { 112.0 } else { 60.0 };
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(inside.width() - 12.0, tall),
                egui::Sense::hover(),
            );
            let painter = ui.painter();
            painter.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
                0.0,
                egui::Color32::from_white_alpha(31),
            );
            line(
                painter,
                rect.min + egui::vec2(0.0, 8.0),
                &wreck.name,
                kit::size::BUTTON,
                Face::Condensed,
                0.0,
                palette::TEXT_TITLE,
                None,
            );
            let words = super::salvage_screen::wreck_words(wreck);
            let sub = painter.layout_job(super::damage_line(
                words.each_ref().map(String::as_str),
                &kit::format(kit::size::LABEL, Face::Mono, 0.0),
            ));
            painter.with_clip_rect(rect).galley(
                rect.min + egui::vec2(0.0, 32.0),
                sub,
                kit::colour(palette::TEXT_MUTED),
            );
            if wreck.storable {
                let id = egui::Id::new(("touch-salvage-store", index));
                if kit::button(
                    ui,
                    id,
                    egui::Rect::from_min_size(
                        rect.min + egui::vec2(0.0, 56.0),
                        egui::vec2(136.0, 48.0),
                    ),
                    "STORE MECH",
                    Kind::Glass,
                    true,
                )
                .clicked()
                {
                    *act = Some(Act::SalvageStore(index));
                }
                start.get_or_insert(id);
            } else {
                line_mid(
                    ui.painter(),
                    rect.right(),
                    rect.top() + 20.0,
                    "PARTS ONLY",
                    kit::size::LABEL,
                    Face::CondensedLight,
                    0.12,
                    palette::TEXT_MUTED,
                    true,
                );
            }
        }
    });
    let hold = frame.rect(480.0, 108.0, 456.0, height);
    panel_box(&painter, hold, palette::PANEL_GLASS, Some(palette::AMBER));
    panel_title(&painter, hold, "The company's hold");
    let inside = egui::Rect::from_min_max(
        hold.min + egui::vec2(12.0, 42.0),
        hold.max - egui::vec2(4.0, 1.0),
    );
    scroll_region(ui, inside, "touch-salvage-hold", |ui| {
        let width = inside.width() - 12.0;
        // Its name (its word of damage apart), its line, and its button.
        type HoldRow = ([String; 3], String, &'static str, Kind, Act, egui::Id);
        let mut rows: Vec<HoldRow> = Vec::new();
        for (index, name) in &view.mechs {
            rows.push((
                [name.clone(), String::new(), String::new()],
                format!("Mech · hangar {} / 12", view.hangar_count),
                "LEAVE MECH",
                Kind::Danger,
                Act::SalvageLeaveMech(*index),
                egui::Id::new(("touch-salvage-leave-mech", *index)),
            ));
        }
        // An item's row by its place, which it keeps while a copy is left.
        for (place, line) in view.inventory.iter().enumerate() {
            rows.push((
                line.title_words(),
                "item".to_owned(),
                "LEAVE ITEM",
                Kind::Glass,
                Act::SalvageLeaveItem(line.index),
                egui::Id::new(("touch-salvage-leave-item", place)),
            ));
        }
        for (place, line) in view.discarded.iter().enumerate() {
            rows.push((
                line.title_words(),
                "left behind".to_owned(),
                "TAKE BACK",
                Kind::Glass,
                Act::SalvageTakeBack(line.index),
                egui::Id::new(("touch-salvage-take-back", place)),
            ));
        }
        for (name, sub, label, kind, pressed, id) in rows {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 64.0), egui::Sense::hover());
            let painter = ui.painter();
            painter.rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
                0.0,
                egui::Color32::from_white_alpha(31),
            );
            let text = painter.with_clip_rect(egui::Rect::from_min_max(
                rect.min,
                egui::pos2(rect.right() - 136.0, rect.bottom()),
            ));
            let name = text.layout_job(super::damage_line(
                name.each_ref().map(String::as_str),
                &kit::format(kit::size::BUTTON, Face::Condensed, 0.0),
            ));
            text.galley(
                rect.min + egui::vec2(0.0, 10.0),
                name,
                kit::colour(palette::TEXT_TITLE),
            );
            line(
                &text,
                rect.min + egui::vec2(0.0, 34.0),
                &sub,
                kit::size::LABEL,
                Face::Mono,
                0.0,
                palette::TEXT_MUTED,
                None,
            );
            let button = egui::Rect::from_min_size(
                egui::pos2(rect.right() - 128.0, rect.top() + 8.0),
                egui::vec2(128.0, 48.0),
            );
            if kit::button(ui, id, button, label, kind, true).clicked() {
                *act = Some(pressed);
            }
            start.get_or_insert(id);
        }
        ui.add_space(8.0);
        read_line(
            ui,
            &touch_ramp().section,
            palette::TEXT_MUTED,
            "Leaving prefers a damaged duplicate; taking back prefers an intact one. Accept keeps the picks and leaves the rest behind.",
        );
    });
}

/// **A salvage visit to look at** (the self-test's `touch-salvage*`
/// stills and the page's test): three parts in two categories, a wreck
/// that can be stored whole and one that cannot, a Mech, an item and a
/// discard in the hold. Stand-ins, as the board's are.
pub(super) fn salvage_fixture() -> mercs_shell::shell::SalvageView {
    use mercs_shell::shell::{SalvageCategoryLine, SalvagePartLine, SalvageView, SalvageWreckLine};
    let part = |code: i32, label: &str, category, condition| SalvagePartLine {
        candidate: 0,
        wreck: "LCT-1V Locust".into(),
        code,
        category,
        label: label.into(),
        condition,
        sections: "LA".into(),
        slots: 2,
        hold: 2,
        value: 10_000,
    };
    SalvageView {
        filter: None,
        categories: vec![
            SalvageCategoryLine {
                category: SalvageCategory::Energy,
                available: 2,
                taken: 1,
            },
            SalvageCategoryLine {
                category: SalvageCategory::Missile,
                available: 1,
                taken: 0,
            },
        ],
        parts: vec![
            part(1, "Large Laser", SalvageCategory::Energy, "INTACT"),
            part(2, "Medium Laser", SalvageCategory::Energy, "INTACT"),
            part(3, "SRM 2", SalvageCategory::Missile, "DAMAGED"),
        ],
        available: 3,
        selected: Some(0),
        held: [1, 0],
        wrecks: vec![
            SalvageWreckLine {
                name: "LCT-1V Locust".into(),
                tonnage: 20,
                storable: true,
                parts: 3,
                damaged: 1,
                lost: vec!["LA"],
            },
            SalvageWreckLine {
                name: "STG-3R Stinger".into(),
                tonnage: 20,
                storable: false,
                parts: 0,
                damaged: 0,
                lost: Vec::new(),
            },
        ],
        mechs: vec![(0, "Commando".into())],
        inventory: vec![mercs_shell::shell::SalvageStoreLine {
            index: 4,
            name: "Large Laser".into(),
            quantity: 3,
        }],
        discarded: vec![mercs_shell::shell::SalvageStoreLine {
            index: 0,
            name: "SRM 2 Ammo".into(),
            quantity: 1,
        }],
        hangar_count: 1,
        capacity: 7,
        confirm: None,
    }
}

/// The salvage page on the fixture, in a mode, for a still.
pub(super) fn salvage_review(context: &egui::Context, wrecks: bool, leave: bool) {
    context.data_mut(|d| d.insert_temp(egui::Id::new(SALVAGE_WRECKS), wrecks));
    if leave {
        context.data_mut(|d| d.insert_temp(egui::Id::new(SALVAGE_LEAVE), 0usize));
    }
    let _ = salvage(context, &salvage_fixture(), Some(1_257_500), &None);
}

// ----------------------------------------------------------------- Hangar

// **Board 3's Hangar** (`docs/design/touch-shell/touch-board-3.md`, lane
// wr10-touch6): the dense page splits by modes, not by shrinking. OWNED /
// FOR SALE at the head, the bay list (280, rows of 56), the Mech you turn
// (240 x 192, its own drag lane, PAUSE ROTATION under it) and the detail
// as STATS / CONDITION / CREW (376); in the bar VIEW IN MECHLAB, the
// stacked readout and the one commit, SELL or BUY. **No second copy of the
// page's logic**: the presses are the desktop's own `Shell` calls
// (`screens::touch_page`), the preview the desktop's
// (`bay_detail::turn_lane`), the words and the figures the desktop's.

/// The touch Hangar's detail tab (a context key): 0 STATS, 1 CONDITION,
/// 2 CREW.
pub(super) const HANGAR_DETAIL: &str = "touch-hangar-detail";

/// **A paragraph** in the kit's type (`kit::text`, so the size lever acts
/// on it), wrapped to `ui`'s width, in its flow.
fn para(ui: &mut Ui, words: &str, size: f32, face: Face, ink: theme::Colour) {
    para_damage(ui, [words, "", ""], size, face, ink);
}

/// [`para`], the middle of its words the damage's, in red.
fn para_damage(ui: &mut Ui, words: [&str; 3], size: f32, face: Face, ink: theme::Colour) {
    let mut job = super::damage_line(words, &kit::format(size, face, 0.0));
    job.wrap.max_width = ui.available_width();
    let galley = ui.painter().layout_job(job);
    let (rect, _) = ui.allocate_exact_size(galley.size(), egui::Sense::hover());
    ui.painter().galley(rect.min, galley, kit::colour(ink));
}

/// **A fact of the detail panel**: its name (14 condensed 600, +.12em,
/// amber.dim) at the left of a 22 line, its value (14 mono) at the right.
fn fact(ui: &mut Ui, name: &str, value: &str, ink: theme::Colour) {
    let (rect, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::hover());
    let painter = ui.painter().clone();
    line_mid(
        &painter,
        rect.left(),
        rect.center().y,
        name,
        kit::size::CHIP,
        Face::CondensedLight,
        0.12,
        palette::AMBER_DIM,
        false,
    );
    line_mid(
        &painter,
        rect.right(),
        rect.center().y,
        value,
        kit::size::DATA,
        Face::Mono,
        0.0,
        ink,
        true,
    );
}

/// A heading of the detail panel's lists (12 condensed 600, +.12em).
fn list_head(ui: &mut Ui, words: &str) {
    ui.add_space(6.0);
    let galley = kit::text(
        ui.painter(),
        &words.to_uppercase(),
        kit::size::LABEL,
        Face::CondensedLight,
        0.12,
        None,
    );
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), galley.size().y + 2.0),
        egui::Sense::hover(),
    );
    ui.painter()
        .galley(rect.min, galley, kit::colour(palette::AMBER_DIM));
}

/// The loadout's lines (`bay_detail::equipment_words`), each wrapping to a
/// second line rather than cut (board 3, decision 3).
fn loadout_lines(
    ui: &mut Ui,
    items: &[mercs_shell::shell::LoadoutLine],
    counts: bool,
    missing: &str,
) {
    if items.is_empty() {
        para(ui, "None", kit::size::DATA, Face::Mono, palette::TEXT_MUTED);
    }
    for item in items {
        let (words, ink) = bay_detail::equipment_words(item, counts, missing);
        para(ui, &words, kit::size::DATA, Face::Mono, ink);
    }
}

/// The Hangar's STATS: the desktop's figures, and its hover text (the
/// speed's note) as page text.
fn hangar_stats(ui: &mut Ui, entry: &HangarRow) {
    let mech = &entry.mech;
    let loadout = &entry.loadout;
    // A Mech the player named: its model's own name first (ADR 0290); the
    // row above has no room beside the name.
    if let Some(model) = mech.model_beside() {
        fact(ui, "MODEL", model, palette::TEXT);
    }
    fact(ui, "TONNAGE", &format!("{} t", mech.tonnage), palette::TEXT);
    let (state, ink) = if mech.damaged {
        ("REPAIR NEEDED", palette::MONEY_NEG)
    } else {
        ("INTACT", palette::MONEY_POS)
    };
    fact(ui, "STATE", state, ink);
    let walking = bay_detail::walking_kmh(loadout);
    fact(
        ui,
        "WALKING · RUNNING",
        &format!("{walking:.1} · {:.1} km/h", walking * 1.5),
        palette::TEXT,
    );
    para(
        ui,
        bay_detail::SPEED_NOTE,
        kit::size::LABEL,
        Face::Body,
        palette::TEXT_MUTED,
    );
    ui.add_space(4.0);
    fact(
        ui,
        "ENGINE",
        &format!(
            "{} {}",
            loadout.engine_rating,
            if loadout.alternate_engine {
                "XL"
            } else {
                "standard"
            }
        ),
        palette::TEXT,
    );
    fact(
        ui,
        "HEAT SINKS",
        &format!(
            "{} {}",
            loadout.heat_sinks,
            if loadout.double_heat_sinks {
                "double"
            } else {
                "single"
            }
        ),
        palette::TEXT,
    );
    fact(
        ui,
        "JUMP JETS",
        &loadout.jump_jets.to_string(),
        palette::TEXT,
    );
    fact(ui, "TECH YEAR", &mech.era_year.to_string(), palette::TEXT);
    fact(ui, "VALUATION", &figure(mech.value), palette::TEXT);
    list_head(
        ui,
        &format!(
            "Weapons / {}",
            loadout.weapons.iter().map(|w| w.count).sum::<usize>()
        ),
    );
    loadout_lines(ui, &loadout.weapons, true, " (destroyed)");
    list_head(
        ui,
        &format!(
            "Ammo / {} bins",
            loadout.ammunition.iter().map(|w| w.count).sum::<usize>()
        ),
    );
    loadout_lines(ui, &loadout.ammunition, true, " (empty/lost)");
    list_head(ui, "Equipment");
    loadout_lines(ui, &loadout.equipment, false, "");
}

/// The Hangar's CONDITION: the totals, the desktop's diagram with its
/// legend, and every section's figures as text (the diagram's hover, board
/// 3, decision 3).
fn hangar_condition(ui: &mut Ui, entry: &HangarRow) {
    let sections = &entry.mech.sections;
    let armour: i32 = sections
        .iter()
        .map(|s| s.front_armor + s.rear_armor.max(0))
        .sum();
    let armour_max: i32 = sections
        .iter()
        .map(|s| s.front_armor_max + s.rear_armor_max.max(0))
        .sum();
    let structure: i32 = sections.iter().map(|s| s.internal).sum();
    let structure_max: i32 = sections.iter().map(|s| s.internal_max).sum();
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(
            egui::vec2(120.0, 136.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.set_width(120.0);
                bay_detail::condition_diagram(ui, sections);
            },
        );
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            egui::vec2(ui.available_width(), 136.0),
            Layout::top_down(Align::Min),
            |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                fact(
                    ui,
                    "ARMOUR",
                    &format!("{armour} / {armour_max}"),
                    palette::TEXT,
                );
                fact(
                    ui,
                    "STRUCTURE",
                    &format!("{structure} / {structure_max}"),
                    palette::TEXT,
                );
                if entry.list == BayList::Owned && entry.mech.damaged {
                    fact(
                        ui,
                        "REPAIRS",
                        &figure(entry.mech.repair_cost),
                        palette::MONEY_NEG,
                    );
                }
                ui.add_space(6.0);
                for (word, ink) in bay_detail::condition_legend() {
                    para(ui, word, kit::size::LABEL, Face::Mono, ink);
                }
            },
        );
    });
    ui.add_space(6.0);
    for section in sections {
        let (word, ink) = bay_detail::section_condition(section);
        para(
            ui,
            &format!("{} · {word}", section.name.to_uppercase()),
            kit::size::DATA,
            Face::Condensed,
            ink,
        );
        let mut figures = format!(
            "front {} / {}",
            section.front_armor, section.front_armor_max
        );
        if section.rear_armor_max > 0 {
            figures += &format!(
                " · rear {} / {}",
                section.rear_armor, section.rear_armor_max
            );
        }
        figures += &format!(
            " · structure {} / {}",
            section.internal, section.internal_max
        );
        para(
            ui,
            &figures,
            kit::size::DATA,
            Face::Mono,
            palette::TEXT_MUTED,
        );
        ui.add_space(4.0);
    }
}

/// The Hangar's CREW: the seated pilot, as the desktop's PILOT line, and
/// where a pilot is changed.
fn hangar_crew(ui: &mut Ui, entry: &HangarRow) {
    match entry.list {
        BayList::Owned => {
            fact(
                ui,
                "PILOT",
                entry.mech.pilot.as_deref().unwrap_or("Unassigned"),
                if entry.mech.pilot.is_some() {
                    palette::TEXT
                } else {
                    palette::TEXT_MUTED
                },
            );
            ui.add_space(6.0);
            para(
                ui,
                "A pilot is seated, moved or unseated on the PERSONNEL tab.",
                kit::size::BODY,
                Face::Body,
                palette::TEXT_MUTED,
            );
        }
        BayList::ForSale => para(
            ui,
            "A Mech on the market comes with no pilot.",
            kit::size::BODY,
            Face::Body,
            palette::TEXT_MUTED,
        ),
    }
}

/// **The Hangar** (board 3): see the section's head. The pad starts on the
/// selected bay (OWNED with none); the drag lane and the detail's text are
/// no stops.
pub(super) fn hangar(
    context: &egui::Context,
    view: &mercs_shell::shell::HangarView,
    archive: Option<&Archive>,
    closed: Option<&str>,
    notice: &Option<String>,
) -> Option<Act> {
    let mut act = None;
    page(context, |ui, frame| {
        let extra = frame.extra();
        let painter = ui.painter().clone();
        let owned = view.focus == BayList::Owned;
        let mut start = None;
        // The head: OWNED / FOR SALE (FOR SALE only with a market, as the
        // desktop's).
        for (list, label, x, width) in [
            (BayList::Owned, "OWNED", kit::MARGIN, 112.0),
            (BayList::ForSale, "FOR SALE", 144.0, 120.0),
        ] {
            if list == BayList::ForSale && !view.market_available {
                continue;
            }
            let id = egui::Id::new(("touch-bay-list", label));
            if kit::segment(
                ui,
                id,
                frame.rect(x, kit::PAGE_TOP, width, 48.0),
                label,
                view.focus == list,
            )
            .clicked()
            {
                act = Some(Act::HangarList(list));
            }
            if list == BayList::Owned {
                start = Some(id);
            }
        }
        // The bay list: rows of 56, then the count or the market's note.
        let list = frame.rect(kit::MARGIN, 160.0, 280.0, 192.0 + extra);
        panel_box(&painter, list, palette::PANEL_GLASS, None);
        let (entries, selected, empty) = if owned {
            (
                &view.owned,
                view.selected_owned,
                "The company owns no Mechs.",
            )
        } else {
            (
                &view.for_sale,
                view.selected_for_sale,
                "This contract offers no Mechs.",
            )
        };
        let rows = list.shrink(1.0);
        scroll_region(ui, rows, ("touch-bay-rows", owned), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for entry in entries {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(rows.width(), kit::ROW_TWO),
                    egui::Sense::hover(),
                );
                let chosen = Some(entry.index) == selected;
                let (title, sub, ink) = match entry.list {
                    BayList::Owned => (
                        format!("BAY {} · {}", entry.index + 1, entry.mech.display_name),
                        format!(
                            "{} t · {} · {}",
                            entry.mech.tonnage,
                            if entry.mech.damaged {
                                "REPAIR NEEDED"
                            } else {
                                "INTACT"
                            },
                            entry.mech.pilot.as_deref().unwrap_or("no pilot")
                        ),
                        if entry.mech.damaged {
                            palette::MONEY_NEG
                        } else {
                            palette::TEXT_MUTED
                        },
                    ),
                    // No for-sale row names a pilot; its price is red
                    // beyond the balance, as the desktop's.
                    BayList::ForSale => (
                        entry.mech.display_name.clone(),
                        format!(
                            "{} t · tech {} · {}",
                            entry.mech.tonnage,
                            entry.mech.era_year,
                            figure(entry.price)
                        ),
                        if entry.affordable {
                            palette::TEXT_MUTED
                        } else {
                            palette::MONEY_NEG
                        },
                    ),
                };
                let id = egui::Id::new(("touch-bay-row", !owned, entry.index));
                let pressed = row_two(
                    ui,
                    id,
                    rect,
                    row_title(
                        &title,
                        if chosen {
                            palette::TEXT_TITLE
                        } else {
                            palette::TEXT
                        },
                    ),
                    mono_sub(&sub, ink),
                    chosen,
                );
                if chosen {
                    start = Some(id);
                }
                if pressed.clicked() {
                    act = Some(Act::HangarPick(entry.list, entry.index));
                }
            }
            egui::Frame::new()
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    if entries.is_empty() {
                        para(ui, empty, kit::size::BODY, Face::Body, palette::TEXT_MUTED);
                        ui.add_space(6.0);
                    }
                    if owned {
                        para(
                            ui,
                            &format!(
                                "{} of {} bays occupied",
                                view.hangar_used, view.hangar_capacity
                            ),
                            kit::size::LABEL,
                            Face::Mono,
                            palette::TEXT_MUTED,
                        );
                    } else {
                        para(
                            ui,
                            view.market_note,
                            kit::size::LABEL,
                            Face::Body,
                            palette::TEXT_MUTED,
                        );
                    }
                });
        });
        // The Mech you turn: its own drag lane, no stop (the pad's right
        // stick turns it), the page's whole height: a touch stops its turn
        // and it resumes 5 seconds after (the owner, 2026-12-09: no PAUSE
        // ROTATION on the phone, the Mech drawn taller in its place).
        let entry = view.selected.as_ref();
        let lane = frame.rect(312.0, kit::PAGE_TOP, 240.0, 248.0 + extra);
        let drawn = bay_detail::turn_lane(ui, archive, entry, lane);
        if !drawn {
            line_mid(
                &painter,
                lane.center().x - 60.0,
                lane.center().y,
                if entry.is_some() {
                    "Preview unavailable"
                } else {
                    "Nothing is selected."
                },
                kit::size::LABEL,
                Face::Mono,
                0.0,
                palette::TEXT_MUTED,
                false,
            );
        }
        kit::viewport_ticks(&painter, lane, 18.0, 10.0);
        // The detail, by its three tabs.
        let detail = ui
            .ctx()
            .data(|d| d.get_temp::<usize>(egui::Id::new(HANGAR_DETAIL)))
            .unwrap_or(0);
        for (i, label) in ["STATS", "CONDITION", "CREW"].into_iter().enumerate() {
            if kit::segment(
                ui,
                egui::Id::new(("touch-bay-detail", label)),
                frame.rect(560.0 + 128.0 * i as f32, kit::PAGE_TOP, 120.0, 48.0),
                label,
                detail == i,
            )
            .clicked()
            {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new(HANGAR_DETAIL), i));
            }
        }
        let panel = frame.rect(560.0, 160.0, 376.0, 192.0 + extra);
        panel_box(&painter, panel, palette::PANEL_GLASS, Some(palette::AMBER));
        let inside = egui::Rect::from_min_max(
            panel.min + egui::vec2(12.0, 8.0),
            panel.max - egui::vec2(4.0, 1.0),
        );
        // RENAME's editor, while it is open on the selected owned Mech, in
        // the detail's place (ADR 0290).
        let renaming = entry
            .filter(|e| e.list == BayList::Owned)
            .and_then(|e| e.mech.identity)
            .filter(|&identity| {
                ui.ctx().data(|d| {
                    d.get_temp::<mercs_campaign::career::Identity>(egui::Id::new(RENAMING))
                }) == Some(identity)
            });
        if let (Some(identity), Some(entry)) = (renaming, entry) {
            if let Some(commit) = hangar_rename(ui, inside, identity, &entry.mech) {
                act = Some(commit);
            }
        } else {
            scroll_region(ui, inside, ("touch-bay-detail", detail), |ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                match entry {
                    None => para(
                        ui,
                        "Nothing is selected.",
                        kit::size::BODY,
                        Face::Body,
                        palette::TEXT_MUTED,
                    ),
                    Some(entry) => match detail {
                        1 => hangar_condition(ui, entry),
                        2 => hangar_crew(ui, entry),
                        _ => hangar_stats(ui, entry),
                    },
                }
            });
        }
        // The bar: VIEW IN MECHLAB (an owned Mech) or BUY's refusal at its
        // left, the readout, the one commit at its right.
        let bar = kit::bottom_bar(ui, *frame, None);
        match entry {
            Some(entry) if entry.list == BayList::Owned => {
                if kit::button(
                    ui,
                    egui::Id::new("touch-bay-mechlab"),
                    bar.button(kit::MARGIN, 184.0),
                    "VIEW IN MECHLAB",
                    Kind::Glass,
                    true,
                )
                .clicked()
                {
                    act = Some(Act::ViewInMechLab(entry.index));
                }
                // RENAME (ADR 0290): opens its editor in the detail's place.
                if let Some(identity) = entry.mech.identity
                    && kit::button(
                        ui,
                        egui::Id::new("touch-bay-rename"),
                        bar.button(RENAME_X, RENAME_WIDTH),
                        "RENAME",
                        Kind::Glass,
                        true,
                    )
                    .clicked()
                {
                    open_rename(ui.ctx(), identity, &entry.mech);
                }
            }
            _ => {
                // Why BUY is dark, as visible text (board 3, decision 2).
                if let Some(why) = view.buy_refusal.filter(|_| view.market_available) {
                    let place = bar.button(kit::MARGIN, 376.0);
                    let galley = kit::text(
                        &painter,
                        why,
                        kit::size::BODY,
                        Face::Body,
                        0.0,
                        Some(place.width()),
                    );
                    let at = egui::pos2(place.left(), place.center().y - galley.size().y * 0.5);
                    painter.galley(at, galley, kit::colour(palette::MONEY_NEG));
                }
            }
        }
        // No market here: why, in the bar's place of the readout and the
        // commit (board 3, decision 2; the desktop shows neither).
        if !view.market_available
            && let Some(why) = closed
        {
            // Beside RENAME where it is drawn.
            let from = if entry.is_some_and(|e| e.list == BayList::Owned) {
                RENAME_X + RENAME_WIDTH + kit::GAP
            } else {
                216.0
            };
            let place = bar.button(from, 936.0 - from);
            let galley = kit::text(
                &painter,
                why,
                kit::size::BODY,
                Face::Body,
                0.0,
                Some(place.width()),
            );
            let at = egui::pos2(
                place.right() - galley.size().x,
                place.center().y - galley.size().y * 0.5,
            );
            painter.galley(at, galley, kit::colour(palette::MONEY_NEG));
        }
        if view.market_available {
            let middle = match entry.map(|e| e.list) {
                Some(BayList::Owned) => ("CREDIT", palette::MONEY_POS),
                _ => ("PRICE", palette::TEXT),
            };
            kit::readout(
                &painter,
                frame.bottom_rect(416.0, kit::BAR_BUTTON_TOP, 328.0, 48.0),
                &[
                    ("FUNDS", figure(view.balance), kit::colour(palette::TEXT)),
                    (middle.0, figure(view.price), kit::colour(middle.1)),
                    (
                        "AFTER",
                        figure(view.balance_after),
                        kit::colour(if view.balance_after < 0 {
                            palette::MONEY_NEG
                        } else {
                            palette::TEXT
                        }),
                    ),
                ],
            );
            if let Some(entry) = entry {
                let (label, enabled, commit) = match (entry.list, entry.mech.identity) {
                    (BayList::ForSale, _) => ("BUY", view.can_buy, Act::BuyMech(entry.index)),
                    (BayList::Owned, Some(identity)) => {
                        ("SELL", view.can_sell, Act::SellMech(identity))
                    }
                    (BayList::Owned, None) => ("SELL", false, Act::SellMech(0)),
                };
                if kit::button(
                    ui,
                    egui::Id::new("touch-bay-commit"),
                    bar.primary(176.0),
                    label,
                    Kind::Primary,
                    enabled,
                )
                .clicked()
                {
                    act = Some(commit);
                }
            }
        }
        if let Some(start) = start {
            start_here(ui, start);
        }
        notice_at(ui.ctx(), frame, notice, false);
    });
    act
}

/// The touch Hangar's RENAME in the bar: its left and width, beside VIEW IN
/// MECHLAB (24 to 208).
const RENAME_X: f32 = 216.0;
const RENAME_WIDTH: f32 = 136.0;

/// The Mech RENAME's editor is open on (a context key), by identity.
pub(super) const RENAMING: &str = "touch-bay-renaming";

/// The words in RENAME's field (a context key), for [`Act::RenameMech`].
pub(super) const MECH_NAME_WORDS: &str = "touch-bay-mech-name";

/// **Open RENAME's editor** on the Mech of `identity`, its field holding the
/// name the player gave it (none where it goes by its model).
fn open_rename(
    context: &egui::Context,
    identity: mercs_campaign::career::Identity,
    mech: &mercs_shell::shell::MechLine,
) {
    let given = mech
        .model_beside()
        .map_or("", |_| mech.display_name.as_str());
    context.data_mut(|d| {
        d.insert_temp(egui::Id::new(RENAMING), identity);
        d.insert_temp(egui::Id::new(MECH_NAME_WORDS), given.to_owned());
    });
}

/// **RENAME's editor** (ADR 0290) in the detail panel's `inside`: the name
/// field (the kit's, a tap opens the game's keys on it, as a career's own
/// name), the rule under it, CANCEL and RENAME. Answers RENAME's commit, or
/// Enter in the field's; the page that applies it closes the editor when
/// the shell took the name.
fn hangar_rename(
    ui: &mut Ui,
    inside: egui::Rect,
    identity: mercs_campaign::career::Identity,
    mech: &mercs_shell::shell::MechLine,
) -> Option<Act> {
    use mercs_campaign::career::MECH_NAME_LIMIT;
    let words_id = egui::Id::new(MECH_NAME_WORDS);
    let words = ui
        .ctx()
        .data(|d| d.get_temp::<String>(words_id))
        .unwrap_or_else(|| {
            mech.model_beside()
                .map_or_else(String::new, |_| mech.display_name.clone())
        });
    let left = inside.left();
    let width = inside.width() - 8.0;
    let field = egui::Rect::from_min_size(
        egui::pos2(left, inside.top() + 4.0),
        egui::vec2(width, 48.0),
    );
    let (typed, entered) = coop_field(
        ui,
        field,
        "touch-bay-mech-name-field",
        crate::osk::MECH_NAME,
        &words,
        &mech.model,
        false,
        Vec::new(),
    );
    if let Some(typed) = typed {
        let typed: String = typed.chars().take(MECH_NAME_LIMIT).collect();
        ui.ctx().data_mut(|d| d.insert_temp(words_id, typed));
    }
    let painter = ui.painter().clone();
    let note = kit::text(
        &painter,
        &format!("Up to {MECH_NAME_LIMIT} characters. Empty gives the designation back."),
        kit::size::LABEL,
        Face::Body,
        0.0,
        Some(width),
    );
    painter.galley(
        egui::pos2(left, field.bottom() + 8.0),
        note,
        kit::colour(palette::TEXT_MUTED),
    );
    let top = field.bottom() + 40.0;
    let cancel = egui::Rect::from_min_size(egui::pos2(left, top), egui::vec2(120.0, 48.0));
    let commit = egui::Rect::from_min_size(
        egui::pos2(left + width - 136.0, top),
        egui::vec2(136.0, 48.0),
    );
    if kit::button(
        ui,
        egui::Id::new("touch-bay-rename-cancel"),
        cancel,
        "CANCEL",
        Kind::Glass,
        true,
    )
    .clicked()
    {
        ui.ctx().data_mut(|d| {
            d.remove::<mercs_campaign::career::Identity>(egui::Id::new(RENAMING));
            d.remove::<String>(words_id);
        });
    }
    let pressed = kit::button(
        ui,
        egui::Id::new("touch-bay-rename-commit"),
        commit,
        "RENAME",
        Kind::Primary,
        true,
    )
    .clicked();
    (pressed || entered).then_some(Act::RenameMech(identity))
}

// ------------------------------------------------------------------ Store

// **Board 3's Store** (lane wr10-touch6): CONTRACT STOCK / OWNED at the
// head with the CATEGORY chip (one chip that cycles the desktop's filters,
// decision 4), the SEARCH field and the storage count; the prop you turn
// (232 x 136, its own drag lane, PAUSE and RESET VIEW under it), the list
// (376, rows of 48 with the category bar) and the quote (288); in the bar
// OPEN MECHLAB, BUY FIVE, the readout and the one commit (BUY ONE, or SELL
// ONE with SELL FIVE, and REPAIR ONE beside OPEN MECHLAB). The presses are
// the desktop's `Shell` calls (`screens::touch_page`), the prop the
// desktop's (`store_screen::prop::turn_lane`), the quotes the shell's.

/// The touch Store's mode (a context key): 0 CONTRACT STOCK, 1 OWNED.
pub(super) const STORE_OWNED: &str = "touch-store-owned";

/// The search's words after a key (a context key), for
/// [`Act::StockSearch`]'s `filter_stock`.
pub(super) const STORE_QUERY: &str = "touch-store-query";

/// The category bar's ink of a stock line (the desktop's tints).
fn stock_tint(category: mercs_shell::shell::LabCategory) -> theme::Colour {
    use mercs_shell::shell::LabCategory;
    match category {
        LabCategory::Energy => palette::ENERGY,
        LabCategory::Ballistic => palette::BALLISTIC,
        LabCategory::Missile => palette::MISSILE,
        LabCategory::Equipment => palette::EQUIPMENT,
    }
}

/// **A stock row** (`touch.row.one`, 48): the 4-unit category bar, the
/// name and count (16 condensed) and the row's figure (14 mono) at the
/// right; the chosen one amber-tinted with its inside outline, the pad's
/// ring inside (rows abut).
fn stock_row(
    ui: &mut Ui,
    id: egui::Id,
    rect: egui::Rect,
    line: &mercs_shell::shell::StockLine,
    figure: &str,
    figure_ink: theme::Colour,
    selected: bool,
) -> egui::Response {
    let title = format!("{}  × {}", line.label, line.quantity);
    let response = ui::follow_focus(ui.interact(rect, id, egui::Sense::click()));
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Button, true, selected, &title)
    });
    kit::ring_inside(ui.ctx(), id);
    let painter = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let amber = palette::AMBER;
    let fill = if response.is_pointer_button_down_on() {
        egui::Color32::from_white_alpha(36)
    } else if selected {
        egui::Color32::from_rgba_unmultiplied(amber.r, amber.g, amber.b, 31)
    } else {
        egui::Color32::from_white_alpha(10)
    };
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
        0.0,
        egui::Color32::from_white_alpha(31),
    );
    if selected {
        painter.rect_stroke(
            rect.shrink(1.0),
            0.0,
            egui::Stroke::new(
                1.0,
                egui::Color32::from_rgba_unmultiplied(amber.r, amber.g, amber.b, 102),
            ),
            egui::StrokeKind::Inside,
        );
    }
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(4.0, rect.height())),
        0.0,
        kit::colour(stock_tint(line.category)),
    );
    let right = line_mid(
        &painter,
        rect.right() - 12.0,
        rect.center().y,
        figure,
        kit::size::DATA,
        Face::Mono,
        0.0,
        figure_ink,
        true,
    );
    let text = painter.with_clip_rect(
        egui::Rect::from_min_max(
            egui::pos2(rect.left() + 16.0, rect.top()),
            egui::pos2(right.left() - 8.0, rect.bottom()),
        )
        .intersect(ui.clip_rect()),
    );
    line_mid(
        &text,
        rect.left() + 16.0,
        rect.center().y,
        &title,
        kit::size::BUTTON,
        Face::Condensed,
        0.0,
        if selected {
            palette::TEXT_TITLE
        } else {
            palette::TEXT
        },
        false,
    );
    response
}

/// **A stock line's details** (`StockLine::facts`): each name (12 body)
/// with its figure (12 mono) at one left edge, a line each.
fn stock_facts(ui: &mut Ui, facts: &[(&'static str, String)]) {
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        for (name, words) in facts {
            let text = |words: &str, face| {
                kit::text(ui.painter(), words, kit::size::LABEL, face, 0.0, None)
            };
            let (name, words) = (text(name, Face::Body), text(words, Face::Mono));
            let height = name.size().y.max(words.size().y);
            let (rect, _) = ui.allocate_exact_size(
                egui::vec2(ui.available_width(), height),
                egui::Sense::hover(),
            );
            for (x, galley, ink) in [
                (0.0, name, palette::TEXT_MUTED),
                (88.0, words, palette::TEXT),
            ] {
                let at = egui::pos2(rect.left() + x, rect.center().y - galley.size().y * 0.5);
                ui.painter().galley(at, galley, kit::colour(ink));
            }
        }
    });
}

/// The words of a quote's action, as the desktop's.
fn quote_title(action: mercs_shell::shell::StockAction) -> &'static str {
    use mercs_shell::shell::StockAction;
    match action {
        StockAction::Buy => "BUY ONE",
        StockAction::Sell => "SELL ONE",
        StockAction::Repair => "REPAIR ONE",
    }
}

/// The FIVE beside a commit's ONE.
fn five_title(action: mercs_shell::shell::StockAction) -> &'static str {
    if action == mercs_shell::shell::StockAction::Buy {
        "BUY FIVE"
    } else {
        "SELL FIVE"
    }
}

/// **The Store** (board 3): see the section's head. The pad starts on the
/// selected item (the first row with none chosen; the mode's segment with
/// an empty list); the prop's lane and the quote's text are no stops.
pub(super) fn store(
    context: &egui::Context,
    view: &mercs_shell::shell::StoreView,
    closed: Option<&str>,
    notice: &Option<String>,
) -> Option<Act> {
    use mercs_shell::shell::{StockAction, StockFilter};
    let mut act = None;
    page(context, |ui, frame| {
        let extra = frame.extra();
        let painter = ui.painter().clone();
        // With no contract's stock (read only) the page is OWNED alone.
        let owned = view.read_only
            || ui
                .ctx()
                .data(|d| d.get_temp::<usize>(egui::Id::new(STORE_OWNED)))
                .is_some_and(|mode| mode == 1);
        let mut start = None;
        // The head: the modes, the CATEGORY chip, SEARCH, the storage.
        let mut x = kit::MARGIN;
        for (is_owned, label, width) in [(false, "CONTRACT STOCK", 176.0), (true, "OWNED", 104.0)] {
            if !is_owned && view.read_only {
                continue;
            }
            let id = egui::Id::new(("touch-store-mode", label));
            if kit::segment(
                ui,
                id,
                frame.rect(x, kit::PAGE_TOP, width, 48.0),
                label,
                owned == is_owned,
            )
            .clicked()
            {
                ui.ctx()
                    .data_mut(|d| d.insert_temp(egui::Id::new(STORE_OWNED), usize::from(is_owned)));
            }
            if owned == is_owned {
                start = Some(id);
            }
            x += width + kit::GAP;
        }
        let chip = format!("CATEGORY: {}", view.filter.label());
        if kit::chip(
            ui,
            egui::Id::new("touch-store-category"),
            frame.rect(x, kit::PAGE_TOP, 160.0, 48.0),
            &chip,
            view.filter != StockFilter::All,
            None,
        )
        .clicked()
        {
            let at = StockFilter::ALL
                .iter()
                .position(|f| *f == view.filter)
                .unwrap_or(0);
            act = Some(Act::StockFilter(
                StockFilter::ALL[(at + 1) % StockFilter::ALL.len()],
            ));
        }
        x += 160.0 + kit::GAP;
        // SEARCH: the box, its label inside at the top, the words 16 body;
        // a tap opens the game's keyboard on it, as the desktop's field.
        let field = frame.rect(x, kit::PAGE_TOP, 264.0, 48.0);
        let under = ui.painter().add(egui::Shape::Noop);
        let mut query = view.query.clone();
        let response = ui.put(
            field,
            egui::TextEdit::singleline(&mut query)
                .id(egui::Id::new("touch-store-search"))
                .frame(false)
                .margin(egui::Margin {
                    left: 12,
                    right: 12,
                    top: 16,
                    bottom: 2,
                })
                .min_size(field.size())
                .font(egui::FontId::new(
                    kit::sizes().size(16.0, Face::Body),
                    egui::FontFamily::Name("body-400".into()),
                ))
                .text_color(kit::colour(palette::TEXT))
                .hint_text(RichText::new("Search stock…").color(kit::colour(palette::TEXT_MUTED)))
                .desired_width(field.width())
                .vertical_align(Align::Center),
        );
        let response = ui::follow_focus(response);
        crate::osk::offer(ui.ctx(), &response, "Search stock", &query, false);
        if response.changed() {
            ui.ctx()
                .data_mut(|d| d.insert_temp(egui::Id::new(STORE_QUERY), query.clone()));
            act = Some(Act::StockSearch);
        }
        let open = response.has_focus() || response.is_pointer_button_down_on();
        ui.painter().set(
            under,
            egui::Shape::rect_filled(field, 0.0, kit::colour(palette::FIELD_BLACK)),
        );
        painter.rect_stroke(
            field,
            0.0,
            egui::Stroke::new(
                1.0,
                kit::colour(if open {
                    palette::AMBER
                } else {
                    palette::STROKE_CONTROL
                }),
            ),
            egui::StrokeKind::Inside,
        );
        line(
            &painter,
            field.min + egui::vec2(12.0, 4.0),
            "SEARCH",
            kit::size::LABEL,
            Face::CondensedLight,
            0.12,
            palette::AMBER_DIM,
            None,
        );
        x += 264.0 + kit::GAP;
        line(
            &painter,
            frame.at(x, kit::PAGE_TOP + 8.0),
            &format!("{} storage\nslots used", view.used),
            kit::size::LABEL,
            Face::Mono,
            0.0,
            palette::TEXT,
            None,
        );
        // The prop you turn: its own drag lane; a touch stops its turn and
        // it resumes 5 seconds after (the owner, 2026-12-09: no PAUSE on
        // the phone). RESET VIEW under it puts back the opening turn and
        // the tilt a drag gives, which the turn never undoes.
        let lane = frame.rect(kit::MARGIN, 160.0, 232.0, 136.0 + extra);
        store_screen::prop::turn_lane(ui, view.display, lane);
        kit::viewport_ticks(&painter, lane, 16.0, 8.0);
        if kit::button(
            ui,
            egui::Id::new("touch-store-reset"),
            frame.rect(kit::MARGIN, 304.0 + extra, 232.0, 48.0),
            "RESET VIEW",
            Kind::Glass,
            view.display.is_some(),
        )
        .clicked()
            && let Some(family) = view.display
        {
            store_screen::prop::reset_view(ui.ctx(), family);
        }
        // The list: the mode's lines, rows of 48.
        let (lines, chosen) = if owned {
            (&view.owned, &view.owned_selection)
        } else {
            (&view.offered, &view.offered_selection)
        };
        let list = frame.rect(264.0, 160.0, 376.0, 192.0 + extra);
        panel_box(&painter, list, palette::PANEL_GLASS, None);
        let rows = list.shrink(1.0);
        let mut first = None;
        scroll_region(ui, rows, ("touch-store-rows", owned), |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (position, line) in lines.iter().enumerate() {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(rows.width(), kit::ROW_ONE),
                    egui::Sense::hover(),
                );
                let selected = chosen.as_ref() == Some(&line.key);
                let id = egui::Id::new(("touch-store-row", owned, line.key.index));
                let (words, ink) = if owned {
                    (
                        store_screen::condition_words(line, false),
                        if line.condition == "DAMAGED" {
                            palette::MONEY_NEG
                        } else {
                            palette::TEXT_MUTED
                        },
                    )
                } else {
                    (figure(line.value), palette::TEXT)
                };
                let pick = stock_row(ui, id, rect, line, &words, ink, selected);
                // The pad's A on it opens the quantity window.
                store_screen::note_row(&pick, !owned, &line.key, selected);
                if pick.clicked() {
                    act = Some(Act::StockPick(!owned, position));
                }
                if selected {
                    start = Some(id);
                    let list = ["touch offered", "touch owned"][usize::from(owned)];
                    if store_screen::selection_moved(ui.ctx(), list, position) {
                        show_in_scroll(ui.ctx(), rect.y_range());
                    }
                }
                if position == 0 {
                    first = Some(id);
                }
            }
            if lines.is_empty() {
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(12, 10))
                    .show(ui, |ui| {
                        para(
                            ui,
                            if owned {
                                "No owned stock matches these filters."
                            } else {
                                "No offered stock matches these filters."
                            },
                            kit::size::BODY,
                            Face::Body,
                            palette::TEXT_MUTED,
                        );
                    });
            }
        });
        // **The pad's panels** (LT and RT): the list, back to its last row,
        // and the bar, from its commit (BUY ONE or SELL ONE).
        ui::pad_panel(ui, ("touch-store-rows", owned), rows);
        if chosen.is_none()
            && let Some(first) = first
        {
            start = Some(first);
        }
        // The quote: the item, its line, and every quote's consequence and
        // refusal as text (the desktop's), the storage after.
        let panel = frame.rect(648.0, 160.0, 288.0, 192.0 + extra);
        panel_box(&painter, panel, palette::PANEL_GLASS, Some(palette::AMBER));
        let item = chosen
            .as_ref()
            .and_then(|key| lines.iter().find(|line| line.key == *key));
        let quotes: Vec<_> = view
            .quotes
            .iter()
            .filter(|q| (q.action == StockAction::Buy) != owned)
            .collect();
        let inside = egui::Rect::from_min_max(
            panel.min + egui::vec2(12.0, 10.0),
            panel.max - egui::vec2(4.0, 1.0),
        );
        scroll_region(ui, inside, ("touch-store-quote", owned), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            // No market here: why BUY, SELL and REPAIR are not offered
            // (board 3, decision 2; the desktop shows nothing).
            if view.read_only
                && let Some(why) = closed
            {
                para(ui, why, kit::size::BODY, Face::Body, palette::MONEY_NEG);
                ui.add_space(4.0);
            }
            let Some(item) = item else {
                para(
                    ui,
                    if owned {
                        "Choose an owned item to sell or repair it."
                    } else {
                        "Buy one copy at a time, or five. Prices are stored C-bills."
                    },
                    kit::size::BODY,
                    Face::Body,
                    palette::TEXT_MUTED,
                );
                if !owned {
                    ui.add_space(4.0);
                    para(
                        ui,
                        mercs_shell::shell::MARKET_NOTE,
                        kit::size::LABEL,
                        Face::Body,
                        palette::TEXT_MUTED,
                    );
                }
                return;
            };
            para(
                ui,
                &item.label,
                kit::size::PANEL_TITLE,
                Face::Condensed,
                palette::TEXT_TITLE,
            );
            // Its details first, all in view without a scroll.
            stock_facts(ui, &item.facts);
            para(
                ui,
                &format!(
                    "{} · {}",
                    item.detail,
                    store_screen::condition_words(item, !owned)
                ),
                kit::size::DATA,
                Face::Mono,
                if item.condition == "DAMAGED" {
                    palette::MONEY_NEG
                } else {
                    palette::TEXT
                },
            );
            para(
                ui,
                &format!(
                    "{}: {}",
                    if owned { "owned" } else { "in stock" },
                    item.quantity
                ),
                kit::size::DATA,
                Face::Mono,
                palette::TEXT,
            );
            for quote in &quotes {
                ui.add_space(4.0);
                // The commit's figures are the readout's; REPAIR's here.
                if quote.action == StockAction::Repair {
                    para(
                        ui,
                        &format!(
                            "{} · {} {} · after {}",
                            quote_title(quote.action),
                            if quote.delta > 0 { "CREDIT" } else { "CHARGE" },
                            figure(quote.delta),
                            figure(quote.after)
                        ),
                        kit::size::LABEL,
                        Face::Mono,
                        palette::AMBER,
                    );
                }
                para(
                    ui,
                    &quote.consequence,
                    kit::size::BODY,
                    Face::Body,
                    palette::TEXT_BODY,
                );
                para(
                    ui,
                    &format!("Storage after: {} slots", quote.capacity_after),
                    kit::size::LABEL,
                    Face::Mono,
                    palette::TEXT_MUTED,
                );
                if quote.many > 0 {
                    para(
                        ui,
                        &format!(
                            "{}: {} for {}",
                            five_title(quote.action),
                            quote.many,
                            figure(quote.many_delta)
                        ),
                        kit::size::LABEL,
                        Face::Mono,
                        palette::AMBER,
                    );
                }
                if let Some(why) = &quote.refusal {
                    para(ui, why, kit::size::BODY, Face::Body, palette::MONEY_NEG);
                }
            }
        });
        // The bar: OPEN MECHLAB, REPAIR ONE (OWNED), the readout and the
        // one commit, BUY ONE or SELL ONE.
        let bar = kit::bottom_bar(ui, *frame, None);
        if kit::button(
            ui,
            egui::Id::new("touch-store-mechlab"),
            bar.button(kit::MARGIN, 136.0),
            "OPEN MECHLAB",
            Kind::Glass,
            true,
        )
        .clicked()
        {
            act = Some(Act::OpenMechLab);
        }
        let commit_action = if owned {
            StockAction::Sell
        } else {
            StockAction::Buy
        };
        if owned
            && let Some(repair) = quotes.iter().find(|q| q.action == StockAction::Repair)
            && kit::button(
                ui,
                egui::Id::new("touch-store-repair"),
                bar.button(kit::MARGIN + 136.0 + kit::GAP, 120.0),
                "REPAIR ONE",
                Kind::Glass,
                repair.refusal.is_none(),
            )
            .clicked()
        {
            act = Some(Act::StockTransact(StockAction::Repair));
        }
        let commit = quotes.iter().find(|q| q.action == commit_action);
        // BUY FIVE or SELL FIVE, in one place in both modes, left of the
        // readout: up to five of the row, as many as can be had.
        if let Some(quote) = commit
            && kit::button(
                ui,
                egui::Id::new("touch-store-five"),
                bar.button(kit::MARGIN + 136.0 + 120.0 + 2.0 * kit::GAP, 112.0),
                five_title(commit_action),
                Kind::Glass,
                quote.refusal.is_none(),
            )
            .clicked()
        {
            act = Some(Act::StockTransactMany(commit_action));
        }
        let (middle, delta, after) = match commit {
            Some(q) => (
                if q.delta > 0 { "CREDIT" } else { "CHARGE" },
                q.delta,
                q.after,
            ),
            None => (if owned { "CREDIT" } else { "CHARGE" }, 0, view.balance),
        };
        kit::readout(
            &painter,
            frame.bottom_rect(416.0, kit::BAR_BUTTON_TOP, 328.0, 48.0),
            &[
                ("FUNDS", figure(view.balance), kit::colour(palette::TEXT)),
                (
                    middle,
                    figure(delta),
                    kit::colour(if delta < 0 {
                        palette::MONEY_NEG
                    } else if delta > 0 {
                        palette::MONEY_POS
                    } else {
                        palette::TEXT
                    }),
                ),
                (
                    "AFTER",
                    figure(after),
                    kit::colour(if after < 0 {
                        palette::MONEY_NEG
                    } else {
                        palette::TEXT
                    }),
                ),
            ],
        );
        if kit::button(
            ui,
            egui::Id::new("touch-store-commit"),
            bar.primary(176.0),
            quote_title(commit_action),
            Kind::Primary,
            commit.is_some_and(|q| q.refusal.is_none()),
        )
        .clicked()
        {
            act = Some(Act::StockTransact(commit_action));
        }
        // A pad's step down from the list enters the bar on its commit too:
        // BUY FIVE stands under the list, the commit at the bar's right.
        ui::pad_panel_entered_at(
            ui,
            "touch-store-bar",
            bar.rect,
            egui::Id::new("touch-store-commit"),
        );
        if let Some(start) = start {
            start_here(ui, start);
        }
        notice_at(ui.ctx(), frame, notice, false);
    });
    act
}

include!("shell_touch_lab.rs");

include!("shell_touch_bay.rs");

include!("shell_touch_controls.rs");

// ---------------------------------------------------------------- Options

// **Board 4's Options** (`docs/design/touch-shell/touch-board-4.md`), on
// the whole frame wherever it opens. **No second copy of its logic**: the
// page draws the desktop's own tab bodies (`menu_pages::gameplay`,
// `presentation`, `graphics` and `sound_page::sound`), whose controls
// (`toggle`, `choice_row`, `stepper`, ...) draw the board's rows instead of
// the desktop's while this page has asked for them ([`touch_rows`]); every
// other page, touch or not, keeps its controls as they were.

/// The context keys: the pass the page asked for rows in, the row a press
/// or the pad last explained, the explanation, a row's second line waiting
/// for it, the pass a first row was named in, the full-width pages' flag.
const OPTION_ROWS: &str = "touch-options-rows";
const OPTION_EXPLAINED: &str = "touch-options-explained";
const OPTION_EXPLAIN: &str = "touch-options-explain";
const OPTION_SUB: &str = "touch-options-sub";
const OPTION_FIRST: &str = "touch-options-first";
const OPTION_FULL: &str = "touch-options-full";
/// The focus at the end of the last pass.
const OPTION_FOCUS_SEEN: &str = "touch-options-focus-seen";

/// Board 4's measures: the tabs at y 16 (GAMEPLAY 136, PRESENTATION 160,
/// GRAPHICS 128, CONTROLS 128; and SOUND and ABOUT, 88 each, so that the
/// six end short of the page's name), Graphics' pages at y 72; the rows
/// from 72 (128 under Graphics' pages) to 352, 568 wide beside the 336
/// panel at 600, or 912 on the pages whose rows carry no note (decision 6).
const OPTION_TAB_TOP: f32 = 16.0;
const OPTION_SUBTAB_TOP: f32 = 72.0;
const OPTION_ROWS_BOTTOM: f32 = 352.0;
const OPTION_HEADING: f32 = 24.0;
const OPTION_CELL_GAP: f32 = 8.0;
const OPTION_SWITCH: [f32; 2] = [44.0, 24.0];
/// A row's label size (16 condensed 700) and the page's title (22).
const OPTION_LABEL: f32 = 16.0;
const OPTION_TITLE: f32 = 22.0;

fn option_tab_width(name: &str) -> f32 {
    match name {
        "GAMEPLAY" => 136.0,
        "PRESENTATION" => 160.0,
        "SOUND" | "ABOUT" => 88.0,
        _ => 128.0,
    }
}

fn option_subtab_width(tab: crate::settings_rows::PageTab) -> f32 {
    use crate::settings_rows::PageTab;
    match tab {
        PageTab::Hud => 88.0,
        PageTab::Vr => 72.0,
        PageTab::Advanced => 128.0,
        _ => 112.0,
    }
}

/// **Whether the controls draw the board's rows** in this pass: only while
/// the touch Options page draws its tab's body.
pub(super) fn touch_rows(context: &egui::Context) -> bool {
    context.data(|d| d.get_temp::<u64>(egui::Id::new(OPTION_ROWS)))
        == Some(context.cumulative_pass_nr())
}

/// **The next row's second line** (board 4, decision 4): a greyed row's
/// reason (`red`), a lever's name, or a track's words. The first asked for
/// stands; the row takes it.
pub(super) fn next_row_sub(context: &egui::Context, sub: Option<(String, bool)>) {
    let key = egui::Id::new(OPTION_SUB);
    if let Some(sub) = sub
        && context
            .data(|d| d.get_temp::<(String, bool)>(key))
            .is_none()
    {
        context.data_mut(|d| d.insert_temp(key, sub));
    }
}

/// Whether the row last explained stands in `rect` (the Graphics body's
/// test for the row its panel tells of).
pub(super) fn explained_in(context: &egui::Context, rect: egui::Rect) -> bool {
    context
        .data(|d| d.get_temp::<(egui::Id, egui::Rect)>(egui::Id::new(OPTION_EXPLAINED)))
        .is_some_and(|(_, at)| rect.contains(at.center()))
}

/// The panel's words for this pass: its title and its explanation.
pub(super) fn explain(context: &egui::Context, title: &str, words: String) {
    context.data_mut(|d| d.insert_temp(egui::Id::new(OPTION_EXPLAIN), (title.to_owned(), words)));
}

/// A row's value, as the board draws it at the row's right.
enum OptionValue<'a> {
    /// Two to four cells, the chosen one amber; more than four, a stepper
    /// over the choices' words.
    Cells {
        labels: &'a [&'a str],
        at: Option<usize>,
    },
    /// The kit's stepper: its words, and whether it goes lower or higher.
    Stepper {
        words: &'a str,
        lower: bool,
        higher: bool,
    },
    /// A switch, on a row that toggles as a whole.
    Switch { on: bool },
}

/// What a row's press or the pad asked: a choice, a step, the switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OptionChange {
    Choose(usize),
    Step(i8),
    Flip,
}

/// A choice's cell width: 96 for up to three, 82 for four (112 on the
/// full-width pages).
fn option_cell_width(n: usize, full: bool) -> f32 {
    match (full, n) {
        (true, _) => 112.0,
        (false, 0..=3) => 96.0,
        _ => 82.0,
    }
}

/// **One row of board 4** (decision 2): 56 high, or as its wrapped label
/// needs; the label left, its second line under it (a greyed row's reason
/// in red), the value right as cells, the kit's stepper or a switch. **One
/// pad stop, the row's** (decision 5): Left and Right change its value
/// there, as a slider keeps them (the host leaves a dragging control its
/// arrows), and A presses it. A press on the row (its label) explains it
/// only; a switch's row toggles. A greyed row (the caller's disabled ui) is
/// no stop and takes nothing. The row last pressed or focused is marked
/// (the amber tint and its 3-unit bar) and its words fill the panel.
#[allow(clippy::too_many_lines)]
fn option_row(ui: &mut Ui, label: &str, value: OptionValue<'_>) -> Option<OptionChange> {
    let context = ui.ctx().clone();
    let sub = context.data_mut(|d| d.remove_temp::<(String, bool)>(egui::Id::new(OPTION_SUB)));
    let full = context
        .data(|d| d.get_temp::<bool>(egui::Id::new(OPTION_FULL)))
        .unwrap_or(false);
    let greyed = !ui.is_enabled();
    let id = egui::Id::new(("touch-option-row", label));
    let width = ui.available_width();
    let value_width = match &value {
        OptionValue::Cells { labels, .. } if labels.len() <= 4 => {
            let w = option_cell_width(labels.len(), full);
            labels.len() as f32 * (w + OPTION_CELL_GAP) - OPTION_CELL_GAP
        }
        OptionValue::Cells { .. } | OptionValue::Stepper { .. } => kit::STEPPER_WIDTH,
        OptionValue::Switch { .. } => OPTION_SWITCH[0],
    };
    let room = (width - value_width - 12.0 - 12.0 - 20.0).max(80.0);
    let painter = ui.painter().clone();
    // The label 16 condensed 700, as the board's rows.
    let words = kit::text(
        &painter,
        label,
        OPTION_LABEL,
        Face::Condensed,
        0.0,
        Some(room),
    );
    let sub_words = sub.as_ref().map(|(text, _)| {
        kit::text(
            &painter,
            text,
            kit::size::LABEL,
            Face::Body,
            0.0,
            Some(room),
        )
    });
    let block = words.size().y + sub_words.as_ref().map_or(0.0, |s| 2.0 + s.size().y);
    let height = (block + 16.0).max(kit::ROW_TWO);
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let focused = context.memory(|m| m.has_focus(id));
    let sense = if greyed {
        egui::Sense::hover()
    } else if focused {
        egui::Sense::click_and_drag()
    } else {
        egui::Sense::click()
    };
    // **The pad follows its focus down the page** (`ui::follow_pad_focus`):
    // a row past a note taller than the look-ahead below is reached too.
    let row = ui::follow_pad_focus(ui.interact(rect, id, sense));
    row.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, !greyed, label));
    if !greyed {
        // The page's pad start: its first row that takes one.
        let pass = context.cumulative_pass_nr();
        let key = egui::Id::new(OPTION_FIRST);
        if context.data(|d| d.get_temp::<u64>(key)) != Some(pass) {
            context.data_mut(|d| d.insert_temp(key, pass));
            kit::page_start(&context, id);
        }
        kit::ring_inside(&context, id);
    }
    // A row the focus has come to since the last pass (the pad's step sets
    // the focus between passes, so egui's `gained_focus` never shows it).
    let seen = context
        .data(|d| d.get_temp::<Option<egui::Id>>(egui::Id::new(OPTION_FOCUS_SEEN)))
        .flatten();
    if focused && seen != Some(id) {
        // The next row along comes into sight with this one, so the pad's
        // walk finds it (a row wholly past the pane's edge is no stop).
        show_in_scroll(&context, rect.expand2(egui::vec2(0.0, 64.0)).y_range());
    }
    let mut change = None;
    if focused && !greyed {
        context.memory_mut(|m| {
            m.set_focus_lock_filter(
                id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            );
        });
        let (left, right) = ui.input(|i| {
            (
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
            )
        });
        let by = if left {
            Some(-1i8)
        } else if right {
            Some(1)
        } else {
            None
        };
        if let Some(by) = by {
            change = match &value {
                OptionValue::Cells { labels, at } => {
                    let next = match at {
                        Some(at) => at.checked_add_signed(isize::from(by)),
                        None if by > 0 => Some(0),
                        None => labels.len().checked_sub(1),
                    };
                    next.filter(|next| *next < labels.len() && Some(*next) != *at)
                        .map(OptionChange::Choose)
                }
                OptionValue::Stepper { lower, higher, .. } => {
                    ((by < 0 && *lower) || (by > 0 && *higher)).then_some(OptionChange::Step(by))
                }
                OptionValue::Switch { on } => ((by > 0) != *on).then_some(OptionChange::Flip),
            };
        }
    }
    if row.clicked() && matches!(value, OptionValue::Switch { .. }) {
        change = Some(OptionChange::Flip);
    }
    let pressed = row.is_pointer_button_down_on();
    let cy = rect.center().y;
    let edge = rect.right() - 12.0;
    let value_ink = if greyed {
        palette::TEXT_DISABLED
    } else {
        palette::AMBER
    };
    // The row's ground first, so the value's parts lie over it.
    let explained = context
        .data(|d| d.get_temp::<(egui::Id, egui::Rect)>(egui::Id::new(OPTION_EXPLAINED)))
        .is_some_and(|(at, _)| at == id);
    let white = |alpha: f32| egui::Color32::from_white_alpha((alpha * 255.0).round() as u8);
    let fill = if pressed {
        white(0.14)
    } else if explained {
        let a = palette::AMBER;
        egui::Color32::from_rgba_unmultiplied(a.r, a.g, a.b, 26)
    } else {
        white(0.03)
    };
    painter.rect_filled(rect, 0.0, fill);
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 1.0)),
        0.0,
        white(0.10),
    );
    if explained {
        painter.rect_filled(
            egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
            0.0,
            kit::colour(palette::AMBER),
        );
    }
    let mut value_pressed = false;
    match value {
        OptionValue::Cells { labels, at } if labels.len() <= 4 => {
            let w = option_cell_width(labels.len(), full);
            let left = edge - value_width;
            for (index, name) in labels.iter().enumerate() {
                let cell = egui::Rect::from_min_size(
                    egui::pos2(left + index as f32 * (w + OPTION_CELL_GAP), cy - 24.0),
                    egui::vec2(w, kit::GLASS_HEIGHT),
                );
                let sense = if greyed {
                    egui::Sense::hover()
                } else {
                    egui::Sense::CLICK
                };
                let response = ui.interact(cell, id.with(("cell", index)), sense);
                if response.clicked() {
                    value_pressed = true;
                    if Some(index) != at {
                        change = Some(OptionChange::Choose(index));
                    }
                }
                let on = Some(index) == at;
                let down = response.is_pointer_button_down_on();
                let (fill, stroke, ink) = match (on, greyed) {
                    (true, false) => (
                        kit::colour(if down {
                            palette::AMBER_DIM
                        } else {
                            palette::AMBER
                        }),
                        egui::Color32::TRANSPARENT,
                        palette::ON_AMBER,
                    ),
                    (true, true) => (white(0.02), white(0.10), palette::TEXT_MUTED),
                    (false, true) => (white(0.02), white(0.10), palette::TEXT_DISABLED),
                    (false, false) => (
                        white(if down { 0.18 } else { 0.06 }),
                        kit::colour(palette::STROKE_CONTROL),
                        palette::TEXT,
                    ),
                };
                painter.rect_filled(cell, 0.0, fill);
                if stroke != egui::Color32::TRANSPARENT {
                    painter.rect_stroke(
                        cell,
                        0.0,
                        egui::Stroke::new(1.0, stroke),
                        egui::StrokeKind::Inside,
                    );
                }
                let face = if on {
                    Face::Condensed
                } else {
                    Face::CondensedLight
                };
                let shown = kit::text(&painter, name, kit::size::CHIP, face, 0.04, None);
                painter.with_clip_rect(cell).galley(
                    cell.center() - shown.size() * 0.5,
                    shown,
                    kit::colour(ink),
                );
            }
        }
        OptionValue::Cells { labels, at } => {
            let words = at.map_or("CUSTOM", |at| labels[at]);
            let lower = at != Some(0);
            let higher = at != Some(labels.len() - 1);
            if let Some(by) = kit::stepper(
                ui,
                id.with("stepper"),
                edge,
                cy,
                words,
                kit::colour(value_ink),
                lower,
                higher,
                !greyed,
            ) {
                value_pressed = true;
                let next = match at {
                    Some(at) => at.checked_add_signed(isize::from(by)),
                    None if by > 0 => Some(0),
                    None => labels.len().checked_sub(1),
                };
                change = next.filter(|n| *n < labels.len()).map(OptionChange::Choose);
            }
        }
        OptionValue::Stepper {
            words,
            lower,
            higher,
        } => {
            if let Some(by) = kit::stepper(
                ui,
                id.with("stepper"),
                edge,
                cy,
                words,
                kit::colour(value_ink),
                lower,
                higher,
                !greyed,
            ) {
                value_pressed = true;
                change = Some(OptionChange::Step(by));
            }
        }
        OptionValue::Switch { on } => {
            let [w, h] = OPTION_SWITCH;
            let track =
                egui::Rect::from_min_size(egui::pos2(edge - w, cy - h * 0.5), egui::vec2(w, h));
            let (fill, knob) = match (on, greyed) {
                (true, false) => (
                    kit::colour(palette::AMBER),
                    egui::Color32::from_rgb(0x1A, 0x14, 0x10),
                ),
                (true, true) => (white(0.10), egui::Color32::from_rgb(0x3A, 0x36, 0x30)),
                (false, false) => (white(0.04), egui::Color32::from_rgb(0x7D, 0x85, 0x92)),
                (false, true) => (white(0.02), egui::Color32::from_rgb(0x3A, 0x36, 0x30)),
            };
            painter.rect_filled(track, 0.0, fill);
            if !on {
                painter.rect_stroke(
                    track,
                    0.0,
                    egui::Stroke::new(1.0, white(0.20)),
                    egui::StrokeKind::Inside,
                );
            }
            let x = if on {
                track.left() + 23.0
            } else {
                track.left() + 2.0
            };
            painter.rect_filled(
                egui::Rect::from_min_size(
                    egui::pos2(x, track.top() + 2.0),
                    egui::vec2(19.0, h - 4.0),
                ),
                0.0,
                knob,
            );
        }
    }
    if !greyed && (row.clicked() || value_pressed || focused) {
        context.data_mut(|d| d.insert_temp(egui::Id::new(OPTION_EXPLAINED), (id, rect)));
    } else if explained {
        // Keep its place current as the rows scroll.
        context.data_mut(|d| d.insert_temp(egui::Id::new(OPTION_EXPLAINED), (id, rect)));
    }
    // The label, and its second line: a greyed row's reason in red.
    let ink = if greyed {
        palette::TEXT_MUTED
    } else {
        palette::TEXT
    };
    let top = cy - block * 0.5;
    let label_height = words.size().y;
    let clip = egui::Rect::from_min_max(rect.min, egui::pos2(edge - value_width - 8.0, rect.max.y));
    painter.with_clip_rect(clip).galley(
        egui::pos2(rect.left() + 12.0, top),
        words,
        kit::colour(ink),
    );
    if let (Some(sub_words), Some((_, red))) = (sub_words, sub) {
        let sub_ink = if red {
            palette::MONEY_NEG
        } else {
            palette::TEXT_MUTED
        };
        painter.with_clip_rect(clip).galley(
            egui::pos2(rect.left() + 12.0, top + label_height + 2.0),
            sub_words,
            kit::colour(sub_ink),
        );
    }
    change
}

/// A row of choices (`choice_row`, `compact_choices`, the presets): the
/// index chosen.
pub(super) fn choice_cells(
    ui: &mut Ui,
    label: &str,
    labels: &[&str],
    at: Option<usize>,
) -> Option<usize> {
    match option_row(ui, label, OptionValue::Cells { labels, at })? {
        OptionChange::Choose(index) => Some(index),
        _ => None,
    }
}

/// A number's row (`stepper`, a track, the resolution): the step asked.
pub(super) fn step_row(
    ui: &mut Ui,
    label: &str,
    words: &str,
    lower: bool,
    higher: bool,
) -> Option<i8> {
    match option_row(
        ui,
        label,
        OptionValue::Stepper {
            words,
            lower,
            higher,
        },
    )? {
        OptionChange::Step(by) => Some(by),
        _ => None,
    }
}

/// **A on the number's row `label`, away from its default** ([`step_row`],
/// just drawn): whether it was pressed with the ring there. While the pad's
/// pictures show, A's and DEFAULT stand under the figure, which has the room.
pub(super) fn returned_to_default(ui: &Ui, label: &str) -> bool {
    use crate::pad::PadButton;
    use crate::pad_badges;
    let context = ui.ctx();
    let id = egui::Id::new(("touch-option-row", label));
    if !ui.is_enabled() || !context.memory(|m| m.has_focus(id)) {
        return false;
    }
    let row = context.read_response(id).map(|row| row.rect);
    if let (Some(row), Some(set)) = (row, pad_badges::shown(context))
        && pad_badges::has(set, PadButton::South)
    {
        const HINT: f32 = 14.0;
        let painter = ui.painter();
        let cy = row.center().y;
        let [_, figure, _] = kit::stepper_rects(row.right() - 12.0, cy);
        let words = kit::text(painter, "DEFAULT", 11.0, Face::CondensedLight, 0.06, None);
        let size = pad_badges::size(context, set, PadButton::South, HINT);
        let left = figure.center().x - (size.x + 4.0 + words.size().x) * 0.5;
        let middle = cy + 18.0;
        let badge = egui::Rect::from_min_size(egui::pos2(left, middle - size.y * 0.5), size);
        pad_badges::paint(painter, set, PadButton::South, badge);
        painter.galley(
            egui::pos2(badge.right() + 4.0, middle - words.size().y * 0.5),
            words,
            kit::colour(palette::TEXT_MUTED),
        );
    }
    ui.input(|i| i.key_pressed(egui::Key::Enter))
}

/// A switch's row (`toggle`): whether it was flipped.
pub(super) fn switch_row(ui: &mut Ui, label: &str, on: bool) -> bool {
    option_row(ui, label, OptionValue::Switch { on }) == Some(OptionChange::Flip)
}

/// A heading over the rows that follow it (`section`): 24 high, 12
/// condensed capitals in the dim amber.
pub(super) fn heading_row(ui: &mut Ui, text: &str) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, OPTION_HEADING), egui::Sense::hover());
    let painter = ui.painter();
    let heading = kit::text(
        painter,
        &text.to_uppercase(),
        kit::size::LABEL,
        Face::CondensedLight,
        0.14,
        None,
    );
    painter.galley(
        egui::pos2(rect.left() + 12.0, rect.bottom() - heading.size().y - 4.0),
        heading,
        kit::colour(palette::AMBER_DIM),
    );
}

/// A note under the rows (`note`): 14/20 Barlow, muted, wrapped.
pub(super) fn note_row(ui: &mut Ui, text: &str) {
    let width = ui.available_width();
    let painter = ui.painter().clone();
    let galley = kit::text(
        &painter,
        text,
        kit::size::BODY,
        Face::Body,
        0.0,
        Some(width - 24.0),
    );
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, galley.size().y + 12.0),
        egui::Sense::hover(),
    );
    painter.galley(
        rect.min + egui::vec2(12.0, 6.0),
        galley,
        kit::colour(palette::TEXT_MUTED),
    );
}

/// **Options on the whole frame** (board 4, decision 1): the page's tabs
/// at y 16, Graphics' own pages at y 72, the tab's rows in a scroll a
/// finger drags (with the kit's scroll cue), on Graphics the explanation's
/// panel beside them, BACK in the bottom bar. The rows are the desktop's
/// tab bodies drawn as the board's rows. Answers BACK pressed.
#[allow(clippy::too_many_lines)]
pub(super) fn options(
    context: &egui::Context,
    shell: &mut Shell,
    view: &mercs_shell::shell::OptionsView,
) -> bool {
    use super::menu_pages::{self as pages, Tab};
    use crate::settings_rows::PageTab;
    let mut back = false;
    page(context, |ui, frame| {
        let painter = ui.painter().clone();
        // The page's ground (the board's dark wash), over whatever is behind.
        let mut mesh = egui::Mesh::default();
        let top = egui::Color32::from_rgb(0x17, 0x13, 0x0F);
        let bottom = egui::Color32::from_rgb(0x07, 0x08, 0x0A);
        let screen = frame.screen;
        mesh.colored_vertex(screen.left_top(), top);
        mesh.colored_vertex(screen.right_top(), top);
        mesh.colored_vertex(screen.right_bottom(), bottom);
        mesh.colored_vertex(screen.left_bottom(), bottom);
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        painter.add(egui::Shape::mesh(mesh));

        // The tabs, the open one amber with its bottom corners cut.
        let open = pages::open_tab();
        let mut x = kit::MARGIN;
        for (tab, name) in pages::TAB_NAMES {
            let w = option_tab_width(name);
            let rect = frame.rect(x, OPTION_TAB_TOP, w, kit::GLASS_HEIGHT);
            x += w + kit::GAP;
            let response = ui::follow_focus(ui.interact(
                rect,
                egui::Id::new(("touch-options-tab", name)),
                egui::Sense::click(),
            ));
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::Button, true, tab == open, name)
            });
            kit::paint_tab(
                &painter,
                rect,
                &kit::Tab {
                    label: name,
                    selected: tab == open,
                    unread: false,
                    open: true,
                },
                response.is_pointer_button_down_on(),
            );
            if response.clicked() && tab != open {
                pages::choose_tab(tab);
            }
        }
        let graphics = open == Tab::Graphics;
        let full = !graphics;
        let rows_top = if graphics {
            // Graphics' own pages, a row of segments.
            let chosen = pages::open_graphics_tab();
            let mut x = kit::MARGIN;
            for tab in PageTab::ALL {
                let w = option_subtab_width(tab);
                let rect = frame.rect(x, OPTION_SUBTAB_TOP, w, kit::GLASS_HEIGHT);
                x += w + kit::GAP;
                let response = kit::segment(
                    ui,
                    egui::Id::new(("touch-options-page", tab.name())),
                    rect,
                    tab.name(),
                    tab == chosen,
                );
                if response.clicked() && tab != chosen {
                    pages::show_graphics_tab(tab);
                }
            }
            OPTION_SUBTAB_TOP + kit::GLASS_HEIGHT + kit::GAP
        } else {
            OPTION_SUBTAB_TOP
        };
        if open == Tab::Controls {
            // Board 4's Controls (decision 8), its own layout under the tabs.
            controls_tab(ui, frame);
        } else {
            let rows_width = if full {
                960.0 - 2.0 * kit::MARGIN
            } else {
                568.0
            };
            let area = frame.rect(
                kit::MARGIN,
                rows_top,
                rows_width,
                OPTION_ROWS_BOTTOM - rows_top + frame.extra(),
            );
            // The rows: the desktop's tab body, its controls drawn as rows.
            let pass = ui.ctx().cumulative_pass_nr();
            ui.ctx().data_mut(|d| {
                d.insert_temp(egui::Id::new(OPTION_ROWS), pass);
                d.insert_temp(egui::Id::new(OPTION_FULL), full);
                d.remove_temp::<(String, bool)>(egui::Id::new(OPTION_SUB));
                d.remove_temp::<(String, String)>(egui::Id::new(OPTION_EXPLAIN));
            });
            let sub = pages::open_graphics_tab();
            // Another tab or page: no row of it is explained yet.
            let shown = format!("{open:?}-{sub:?}");
            let key = egui::Id::new("touch-options-shown");
            if ui.ctx().data(|d| d.get_temp::<String>(key)).as_ref() != Some(&shown) {
                ui.ctx().data_mut(|d| {
                    d.insert_temp(key, shown);
                    d.remove::<(egui::Id, egui::Rect)>(egui::Id::new(OPTION_EXPLAINED));
                });
            }
            scroll_region(
                ui,
                area,
                format!("touch-options-rows-{open:?}-{sub:?}"),
                |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    match open {
                        Tab::About => pages::about(ui),
                        Tab::Gameplay => pages::gameplay(ui, shell, view),
                        Tab::Presentation => pages::presentation(ui, shell, view),
                        Tab::Graphics => pages::graphics(
                            ui,
                            view.ruleset.presentation.hud == HudStyle::Enhanced,
                            view.ruleset.presentation.mech_models == MechModels::Remade,
                        ),
                        Tab::Sound => super::sound_page::sound(ui, shell, view),
                        // Drawn by `controls_tab` instead.
                        Tab::Controls => {}
                    }
                    if open!=Tab::About {options_report_row(ui);}
                },
            );
            // Rows asked for after this pass are the desktop's again.
            ui.ctx()
                .data_mut(|d| d.remove_temp::<u64>(egui::Id::new(OPTION_ROWS)));
        }

        // The explanation beside the rows, on Graphics (decision 3).
        if graphics {
            let panel = frame.rect(
                600.0,
                rows_top,
                336.0,
                OPTION_ROWS_BOTTOM - rows_top + frame.extra(),
            );
            painter.rect_filled(
                panel,
                0.0,
                egui::Color32::from_rgba_unmultiplied(6, 6, 8, 224),
            );
            painter.rect_filled(
                egui::Rect::from_min_size(panel.min, egui::vec2(panel.width(), 2.0)),
                0.0,
                kit::colour(palette::AMBER),
            );
            let (title, words) = ui
                .ctx()
                .data(|d| d.get_temp::<(String, String)>(egui::Id::new(OPTION_EXPLAIN)))
                .unwrap_or_default();
            // The row's note, and when it applies in the dim amber's caps
            // (the explanation's closing sentence, set apart as drawn).
            let (note, when) = [
                crate::settings_rows::When::AtOnce,
                crate::settings_rows::When::NextFlight,
                crate::settings_rows::When::NextStart,
            ]
            .into_iter()
            .find_map(|when| {
                words.strip_suffix(when.words()).map(|note| {
                    (
                        note.trim_end().to_owned(),
                        Some(when.words().trim_end_matches('.').to_uppercase()),
                    )
                })
            })
            .unwrap_or((words, None));
            let wrap = panel.width() - 32.0;
            let title = kit::text(
                &painter,
                &title,
                kit::size::PANEL_TITLE,
                Face::Condensed,
                0.0,
                Some(wrap),
            );
            let title_height = title.size().y;
            painter.galley(
                panel.min + egui::vec2(16.0, 14.0),
                title,
                kit::colour(palette::TEXT_TITLE),
            );
            let body = kit::text(
                &painter,
                &note,
                kit::size::BODY,
                Face::Body,
                0.0,
                Some(wrap),
            );
            let body_top = 14.0 + title_height + 6.0;
            let body_height = body.size().y;
            let clip = painter.with_clip_rect(panel.shrink(8.0));
            clip.galley(
                panel.min + egui::vec2(16.0, body_top),
                body,
                kit::colour(palette::TEXT),
            );
            if let Some(when) = when {
                let when = kit::text(&painter, &when, 13.0, Face::CondensedLight, 0.12, None);
                clip.galley(
                    panel.min + egui::vec2(16.0, body_top + body_height + 8.0),
                    when,
                    kit::colour(palette::AMBER_DIM),
                );
            }
        }
        // The page's name at the tabs' right end.
        line_mid(
            &painter,
            frame.at(960.0 - kit::MARGIN, 0.0).x,
            frame.at(0.0, OPTION_TAB_TOP + kit::GLASS_HEIGHT * 0.5).y,
            "OPTIONS",
            OPTION_TITLE,
            Face::Condensed,
            0.06,
            palette::TEXT_TITLE,
            true,
        );

        // BACK in the bottom bar (the pad's B is the shell's own back).
        let bar = kit::bottom_bar(ui, *frame, Some("BACK"));
        if bar.back.as_ref().is_some_and(egui::Response::clicked) {
            back = true;
        }
        if open == Tab::Controls {
            controls_bar(ui, frame, &bar);
        }
        let now = ui.ctx().memory(egui::Memory::focused);
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::new(OPTION_FOCUS_SEEN), now));
    });
    back
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pad_bindings::MenuNav;
    use mercs_shell::shell::Block;
    use mercs_shell::shell::LabCategory;
    use std::collections::HashSet;

    /// One pass of a page on a touch host: what it answered, the
    /// pressables of the pass before, the no-press rect.
    fn pass(
        host: &mut crate::ui::UiHost,
        size: (u32, u32),
        events: Vec<egui::Event>,
        page: &mut dyn FnMut(&egui::Context) -> Option<Act>,
    ) -> (Option<Act>, Vec<(egui::Id, egui::Rect)>, egui::Rect) {
        host.push_events(events);
        let mut out = (None, Vec::new(), egui::Rect::NOTHING);
        host.run(size, |context| {
            out.1 = kit::pressables(context);
            out.2 = Frame::of(context).nopress();
            out.0 = page(context);
        });
        out
    }

    fn tap(at: egui::Pos2) -> [Vec<egui::Event>; 4] {
        let button = |pressed| egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        [
            vec![egui::Event::PointerMoved(at)],
            vec![button(true)],
            vec![button(false)],
            vec![egui::Event::PointerGone],
        ]
    }

    /// **The page's checks, the same for every page**: on every display
    /// each pressable lies inside the no-press edge and is at least the
    /// kit's smallest target (48); on the phone the pad's first step lands
    /// on `start` (the page's own, not a tab), and the pad's walk from it
    /// (Up, Down, Left, Right, again from each stop reached) reaches every
    /// pressable; and a tap on each of `taps` (a point in the board's
    /// units) answers its act. Answers the phone's pressables.
    fn check(
        name: &str,
        page: &mut dyn FnMut(&egui::Context) -> Option<Act>,
        start: egui::Id,
        taps: &[((f32, f32), Act)],
    ) -> Vec<(egui::Id, egui::Rect)> {
        for (size, density) in kit::DISPLAYS {
            let mut host = kit::test_host(720.0, density);
            pass(&mut host, size, Vec::new(), page);
            let (_, pressables, nopress) = pass(&mut host, size, Vec::new(), page);
            assert!(!pressables.is_empty(), "{name}");
            for (id, rect) in &pressables {
                assert!(
                    nopress.contains_rect(*rect),
                    "{name} {size:?}: {id:?} {rect:?} outside {nopress:?}"
                );
                assert!(
                    rect.width().min(rect.height()) >= 47.9,
                    "{name} {size:?}: {id:?} {rect:?} under the smallest target"
                );
            }
        }
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, phone, Vec::new(), page);
        let (_, pressables, _) = pass(&mut host, phone, Vec::new(), page);
        host.push_pad_step(MenuNav::Down);
        pass(&mut host, phone, Vec::new(), page);
        let first = host.context().memory(egui::Memory::focused);
        assert_eq!(first, Some(start), "{name}: the pad's start");
        let mut reached: HashSet<egui::Id> = HashSet::from([start]);
        let mut queue = vec![start];
        while let Some(from) = queue.pop() {
            for step in [MenuNav::Up, MenuNav::Down, MenuNav::Left, MenuNav::Right] {
                host.context().memory_mut(|m| m.request_focus(from));
                pass(&mut host, phone, Vec::new(), page);
                host.push_pad_step(step);
                pass(&mut host, phone, Vec::new(), page);
                if let Some(to) = host.context().memory(egui::Memory::focused)
                    && reached.insert(to)
                {
                    queue.push(to);
                }
            }
        }
        for (id, rect) in &pressables {
            let stop = host
                .context()
                .read_response(*id)
                .is_some_and(|r| r.sense.is_focusable());
            assert!(
                reached.contains(id) || !stop,
                "{name}: the pad never reaches {id:?} at {rect:?}"
            );
        }
        for ((x, y), want) in taps {
            host.context().memory_mut(|m| m.surrender_focus(start));
            let at = Frame::of(host.context()).at(*x, *y);
            let mut got = Vec::new();
            for events in tap(at) {
                got.extend(pass(&mut host, phone, events, page).0);
            }
            assert_eq!(got, [*want], "{name}: a tap at ({x}, {y})");
        }
        pressables
    }

    fn words(text: &str) -> Vec<Block> {
        vec![Block::Paragraph(text.to_owned())]
    }

    /// The departure's date lines at their fullest: the contract's own.
    fn own_calendar() -> mercs_shell::shell::CalendarView {
        let mut calendar = calendar();
        calendar.lines.retain(|l| {
            ["Runs ", "The company waits", "Projected", "One outcome"]
                .iter()
                .any(|own| l.text.starts_with(own))
        });
        assert_eq!(calendar.lines.len(), 4);
        calendar.lines.insert(
            3,
            mercs_shell::shell::CalendarLine {
                warning: false,
                text: "This contract leads on to the story's last mission.".into(),
            },
        );
        calendar
    }

    /// A selected offer's date lines at their fullest: a wait, a return, a
    /// date warning with its note, a board change and an ending.
    fn calendar() -> mercs_shell::shell::CalendarView {
        let line = |warning: bool, text: &str| mercs_shell::shell::CalendarLine {
            warning,
            text: text.to_owned(),
        };
        mercs_shell::shell::CalendarView {
            date: "15 July 3044".into(),
            lines: vec![
                line(false, "Runs 1 August 3044 to 15 December 3044."),
                line(false, "The company waits 17 days for the start."),
                line(false, "Projected return: 15 December 3044."),
                line(
                    true,
                    "FEDERATED COMMONWEALTH CAMPAIGN CONTRACT is offered again afterwards, but the company would be back 15 December 3044, after its listed start of 1 December 3044.",
                ),
                line(
                    true,
                    "MERCENARY TRAINING CAMPAIGN - HANSON'S ROUGHRIDERS leaves the board when this job is taken.",
                ),
                line(
                    false,
                    "A listed start is a planning date. The contract data names no application deadline.",
                ),
                line(true, "One outcome of this contract ends the career."),
            ],
        }
    }

    fn detail() -> mercs_shell::shell::ContractDetail {
        mercs_shell::shell::ContractDetail {
            definition: "Training Campaign".into(),
            faction: "Hanson's Roughriders".into(),
            campaign_year: 3044,
            scenario: "1".into(),
            award_a: 300_000,
            salvage_allowed: true,
            terms: terms(),
            body_blocks: words("The contract's text."),
            ..Default::default()
        }
    }

    /// An authored contract's terms at their fullest: the evaluation's
    /// three fields and the briefing's mission pay, as the archive words
    /// them.
    fn terms() -> mercs_shell::shell::Terms {
        mercs_shell::shell::Terms {
            generated: None,
            declared: mercs_campaign::terms::Declared {
                maximum_pay: Some("1,500,000 C-Bills plus bounty and bonus.".into()),
                minimum_pay: Some("Bounty".into()),
                salvage_rights: Some("Excellent".into()),
            },
            mission_pay: Some("250,000 C-Bills plus bounty and bonus.".into()),
            maximum_is_whole_contract: false,
            lancemates: None,
        }
    }

    /// **MercNet**: the rows newest first, a tap on one selects it, MARK
    /// ALL READ marks; the pad starts on the selected dispatch.
    #[test]
    fn mercnet_is_the_boards() {
        let news = mercs_shell::shell::MercNetView {
            dispatches: (0..3)
                .map(|i| mercs_shell::shell::DispatchLine {
                    definition: format!("D{i}"),
                    campaign_year: 3044,
                    faction: "ComStar".into(),
                    headline: format!("Dispatch {i}"),
                    unread: i == 2,
                })
                .collect(),
            selected: 1,
            news: words("The news."),
            unread: 1,
            ..Default::default()
        };
        let pressables = check(
            "mercnet",
            &mut |context| mercnet(context, &news, &None),
            egui::Id::new(("touch-dispatch", 1usize)),
            &[
                ((100.0, 104.0 + 42.0 + 28.0), Act::SelectDispatch(2)),
                ((100.0, 104.0 + 42.0 + 56.0 + 28.0), Act::SelectDispatch(1)),
                ((100.0, 396.0), Act::MarkAllRead),
            ],
        );
        // Three rows and MARK ALL READ; the reading pane is no stop.
        assert_eq!(pressables.len(), 4);
        // The reading pane runs down beside MARK ALL READ (checklist 8),
        // to its foot, inside the no-press edge, on every display.
        runs_beside(
            "mercnet",
            &mut |context| mercnet(context, &news, &None),
            "touch-dispatch",
            "touch-mark-all-read",
        );
    }

    /// **A dispatch with no news says so** (item 28): `SIG1CAM1`'s news is
    /// the developers' placeholder, dropped from the dispatch, and the pane
    /// says there is none above the contract. A dispatch with news shows it
    /// and not the line.
    #[test]
    fn mercnet_says_when_a_dispatch_has_no_news() {
        let dispatch = mercs_campaign::records::Dispatch {
            definition: "sig1cam1".into(),
            campaign_year: 3049,
            faction: "FRR".into(),
            news: String::new(),
            body: "The contract's text.".into(),
            read: false,
        };
        let mut news = mercs_shell::shell::MercNetView {
            dispatches: vec![mercs_shell::shell::DispatchLine {
                definition: "sig1cam1".into(),
                campaign_year: 3049,
                faction: "FRR".into(),
                headline: "PERIPHERY RAID".into(),
                unread: true,
            }],
            selected_dispatch: Some(dispatch),
            body: words("The contract's text."),
            unread: 1,
            ..Default::default()
        };
        let shown = |news: &mercs_shell::shell::MercNetView| {
            let (size, density) = kit::DISPLAYS[0];
            let mut host = kit::test_host(720.0, density);
            let mut drawn = Vec::new();
            for _ in 0..2 {
                host.run(size, |context| {
                    let _ = mercnet(context, news, &None);
                    drawn = texts(context);
                });
            }
            drawn.into_iter().map(|(text, ..)| text).collect::<Vec<_>>()
        };
        let texts = shown(&news);
        assert!(
            texts.iter().any(|t| t == "No news with this contract."),
            "{texts:?}"
        );
        assert!(
            texts.iter().any(|t| t == "The contract's text."),
            "{texts:?}"
        );
        news.news = words("The news.");
        let texts = shown(&news);
        assert!(
            !texts.iter().any(|t| t == "No news with this contract."),
            "{texts:?}"
        );
    }

    /// **A pane that runs down beside a bar's lone button** (checklist 8):
    /// on every display the scroll region `region` reaches the foot of a
    /// glass button in the bar (y 420), does not cover the button `beside`
    /// and stays inside the no-press edge.
    fn runs_beside(
        name: &str,
        page: &mut dyn FnMut(&egui::Context) -> Option<Act>,
        region: &str,
        beside: &str,
    ) {
        for (size, density) in kit::DISPLAYS {
            let mut host = kit::test_host(720.0, density);
            pass(&mut host, size, Vec::new(), page);
            let (_, pressables, nopress) = pass(&mut host, size, Vec::new(), page);
            let view = host
                .context()
                .data(|d| {
                    d.get_temp::<egui::Rect>(egui::Id::new(SCROLL_CUE).with(region).with("view"))
                })
                .expect("the region's view");
            let button = pressables
                .iter()
                .find(|(id, _)| *id == egui::Id::new(beside))
                .map(|(_, rect)| *rect)
                .expect("the bar's button");
            assert!(
                view.bottom() >= button.top() + kit::GLASS_HEIGHT - 2.0
                    && view.bottom() <= nopress.bottom(),
                "{name} {size:?}: {view:?} beside {button:?} in {nopress:?}"
            );
            assert!(
                !view.intersects(button),
                "{name} {size:?}: {view:?} over {button:?}"
            );
        }
    }

    /// Every text the pass drew so far: its words, its size and face, and its
    /// rect (for the size census and a page's clipping checks).
    fn texts(context: &egui::Context) -> Vec<(String, f32, String, egui::Rect)> {
        let mut layers: Vec<egui::LayerId> = context.memory(|m| m.layer_ids().collect());
        layers.push(egui::LayerId::background());
        layers.push(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("touch-notice"),
        ));
        let mut seen = HashSet::new();
        layers.retain(|layer| seen.insert(*layer));
        let mut out = Vec::new();
        fn walk(shape: &egui::Shape, out: &mut Vec<(String, f32, String, egui::Rect)>) {
            match shape {
                egui::Shape::Text(text) => {
                    let Some(section) = text.galley.job.sections.first() else {
                        return;
                    };
                    let family = match &section.format.font_id.family {
                        egui::FontFamily::Name(name) => name.to_string(),
                        other => format!("{other:?}"),
                    };
                    out.push((
                        text.galley.job.text.clone(),
                        section.format.font_id.size,
                        family,
                        text.galley.rect.translate(text.pos.to_vec2()),
                    ));
                }
                egui::Shape::Vec(shapes) => {
                    for shape in shapes {
                        walk(shape, out);
                    }
                }
                _ => {}
            }
        }
        context.graphics(|graphics| {
            for layer in layers {
                if let Some(list) = graphics.get(layer) {
                    for clipped in list.all_entries() {
                        walk(&clipped.shape, &mut out);
                    }
                }
            }
        });
        out
    }

    /// **Contracts**: a tap on an offer selects it (a refused one too, as
    /// the desktop's), the primary accepts in the desktop's words.
    #[test]
    fn contracts_is_the_boards() {
        let board = mercs_shell::shell::ContractsView {
            board_open: true,
            offers: (0..3)
                .map(|i| mercs_shell::shell::OfferLine {
                    summary: None,
                    refusal: (i == 2).then(|| "The company is too small.".to_owned()),
                    index: i,
                    definition: format!("Offer {i}"),
                    faction: "Lyran Commonwealth".into(),
                    random: false,
                    launchable: true,
                    award_a: 450_000,
                    terms: terms(),
                    campaign_year: 3044,
                    scenario: "3".into(),
                    dates: "1 June 3044 to 15 July 3044".into(),
                })
                .collect(),
            selected: Some(0),
            detail: Some(detail()),
            mission_pending: false,
            calendar: calendar(),
        };
        check(
            "contracts",
            &mut |context| contracts(context, &board, false, false, &None),
            egui::Id::new(("touch-offer", 0usize)),
            &[
                (
                    (100.0, 104.0 + 42.0 + 56.0 * 2.0 + 28.0),
                    Act::SelectOffer(2),
                ),
                ((900.0, 396.0), Act::Accept),
            ],
        );
        runs_beside(
            "contracts",
            &mut |context| contracts(context, &board, false, false, &None),
            "touch-offers",
            "touch-accept",
        );
        // Nothing picked: the pad starts on the first row and picks nothing
        // by it, and the greyed primary is still pressed, to say why.
        let waiting = mercs_shell::shell::ContractsView {
            selected: None,
            detail: None,
            ..board
        };
        check(
            "contracts, none picked",
            &mut |context| contracts(context, &waiting, false, false, &None),
            egui::Id::new(("touch-offer", 0usize)),
            &[
                ((100.0, 104.0 + 42.0 + 28.0), Act::SelectOffer(0)),
                ((900.0, 396.0), Act::Accept),
            ],
        );
        assert_eq!(accept_label(true, false), "ACCEPT · TO BRIEFING");
        assert_eq!(accept_label(false, true), "CONTINUE CONTRACT");
        assert_eq!(accept_label(false, false), "TO BRIEFING");
    }

    /// **The Briefing**: ORDERS and JOURNAL switch the page, the right
    /// column's two segments switch it (the page's own choice), STAND DOWN
    /// and LAUNCH; the pad starts on ORDERS and reaches the video's three.
    #[test]
    fn briefing_is_the_boards() {
        let briefing = mercs_shell::shell::BriefingView {
            orders_page: words("The orders."),
            journal: Some(words("The journal.")),
            detail: detail(),
            lance: vec![mercs_shell::shell::LanceLine {
                slot: 0,
                pilot: "Kell".into(),
                is_player: true,
                mech: Some("Commando".into()),
                model: None,
                tonnage: 25,
            }],
            can_launch: true,
            ..Default::default()
        };
        let pressables = check(
            "briefing",
            &mut |context| briefing_page(context, &briefing),
            egui::Id::new(("touch-briefing-page", "ORDERS")),
            &[
                ((200.0, 86.0), Act::BriefingPage(true)),
                ((80.0, 396.0), Act::StandDown),
                ((850.0, 396.0), Act::Launch),
            ],
        );
        // ORDERS, JOURNAL, the two right segments, PAUSE and SKIP VIDEO
        // (REPLAY is greyed with no movie), STAND DOWN, LAUNCH.
        assert_eq!(pressables.len(), 8, "{pressables:?}");
    }

    fn briefing_page(
        context: &egui::Context,
        view: &mercs_shell::shell::BriefingView,
    ) -> Option<Act> {
        briefing(context, view, Some(1_000_000), &None)
    }

    /// **The orders and an article write themselves in** (`crate::write_in`)
    /// and settle on today's page: on the phone, the page `moment` seconds
    /// after it first drew (`None`: drawn still, as today), as pixels.
    fn written_in(
        page: &mut dyn FnMut(&egui::Context) -> Option<Act>,
        moment: Option<f64>,
    ) -> Vec<[u8; 4]> {
        let (size, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut painted = None;
        for clock in [0.0, moment.unwrap_or(0.0)] {
            let (paint, _) = host.run(size, |context| {
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new(crate::write_in::CLOCK), clock);
                    d.insert_temp(egui::Id::new(TITLE_STILL), moment.is_none());
                });
                let _ = page(context);
            });
            painted = Some(paint);
        }
        let mut frame = mercs_render::raster::Framebuffer::new(size.0, size.1);
        painted.unwrap().paint(&mut frame);
        frame.colour
    }

    /// **Finished, the briefing's orders and a MercNet article are today's
    /// page, pixel for pixel**; partway they are not; and a tap on LAUNCH
    /// while the orders write in still launches.
    #[test]
    fn orders_and_an_article_write_in_and_settle_on_todays_page() {
        let long =
            "Proceed to the nav point and destroy the convoy. Expect light resistance. ".repeat(8);
        let briefing = mercs_shell::shell::BriefingView {
            orders_page: words(&long),
            journal: Some(words("The journal.")),
            detail: detail(),
            can_launch: true,
            ..Default::default()
        };
        let news = mercs_shell::shell::MercNetView {
            dispatches: vec![mercs_shell::shell::DispatchLine {
                definition: "sig1cam1".into(),
                campaign_year: 3049,
                faction: "FRR".into(),
                headline: "PERIPHERY RAID".into(),
                unread: true,
            }],
            selected_dispatch: Some(mercs_campaign::records::Dispatch {
                definition: "sig1cam1".into(),
                campaign_year: 3049,
                faction: "FRR".into(),
                news: long.clone(),
                body: "The contract's text.".into(),
                read: false,
            }),
            news: words(&long),
            body: words("The contract's text."),
            unread: 1,
            ..Default::default()
        };
        type Page<'a> = &'a mut dyn FnMut(&egui::Context) -> Option<Act>;
        let pages: [(&str, Page); 2] = [
            ("briefing", &mut |context| briefing_page(context, &briefing)),
            ("mercnet", &mut |context| mercnet(context, &news, &None)),
        ];
        for (name, page) in pages {
            let today = written_in(page, None);
            let partway = written_in(page, Some(0.2));
            let finished = written_in(page, Some(30.0));
            assert!(partway != today, "{name}: partway is today's page");
            assert!(finished == today, "{name}: finished is not today's page");
        }
        // LAUNCH, tapped while the orders write in.
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let page = &mut |context: &egui::Context| {
            context.data_mut(|d| d.insert_temp(egui::Id::new(crate::write_in::CLOCK), 0.1_f64));
            briefing_page(context, &briefing)
        };
        pass(&mut host, phone, Vec::new(), page);
        pass(&mut host, phone, Vec::new(), page);
        assert!(crate::write_in::writing(host.context()));
        let at = Frame::of(host.context()).at(850.0, 396.0);
        let mut got = Vec::new();
        for events in tap(at) {
            got.extend(pass(&mut host, phone, events, page).0);
        }
        assert_eq!(got, [Act::Launch]);
        assert!(
            !crate::write_in::writing(host.context()),
            "the tap finished it"
        );
    }

    /// **Depart Starport**: DEPART (the pad's start) and BACK TO
    /// **Leaving salvage asks once on touch too** (item 20): the shell's
    /// question replaces the page, REVIEW SALVAGE is the pad's start and
    /// the safe answer, LEAVE REMAINING SALVAGE the danger, and each tap
    /// answers its own act. A long list is cut to four and counted.
    #[test]
    fn leaving_salvage_asks_once() {
        let mut view = salvage_fixture();
        view.confirm = Some(mercs_shell::shell::SalvageLeaveView {
            everything: false,
            kept: vec![
                "2 parts taken into stores".into(),
                "Atlas, stored as a Mech".into(),
            ],
            lost: (1..=6)
                .map(|n| format!("{n} recoverable parts on Hulk {n}"))
                .collect(),
        });
        let pressables = check(
            "leave salvage",
            &mut |context| salvage(context, &view, None, &None),
            egui::Id::new("touch-ask-safe"),
            &[],
        );
        assert_eq!(
            pressables.len(),
            2,
            "the two answers and nothing behind them"
        );
        let (phone, density) = kit::DISPLAYS[0];
        let mut answers = Vec::new();
        for (_, rect) in &pressables {
            let mut host = kit::test_host(720.0, density);
            let mut act = None;
            for events in tap(rect.center()) {
                let (answer, _, _) = pass(&mut host, phone, events, &mut |context| {
                    salvage(context, &view, None, &None)
                });
                act = act.or(answer);
            }
            answers.push(act);
        }
        assert!(answers.contains(&Some(Act::SalvageReview)), "{answers:?}");
        assert!(
            answers.contains(&Some(Act::SalvageLeaveRemaining)),
            "{answers:?}"
        );
        let lost = view.confirm.as_ref().unwrap().lost.clone();
        assert_eq!(
            listed(&lost),
            "1 recoverable parts on Hulk 1; 2 recoverable parts on Hulk 2; 3 recoverable parts on Hulk 3; 4 recoverable parts on Hulk 4; and 2 more."
        );
        assert_eq!(listed(&lost[..1]), "1 recoverable parts on Hulk 1.");
        // With no question the page is the salvage page again.
        view.confirm = None;
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, phone, Vec::new(), &mut |context| {
            salvage(context, &view, None, &None)
        });
        let (_, behind, _) = pass(&mut host, phone, Vec::new(), &mut |context| {
            salvage(context, &view, None, &None)
        });
        assert!(behind.len() > 2);
    }

    /// PREPARATION; DEPART greyed, and no stop, when the shell refuses.
    #[test]
    fn departure_is_the_boards() {
        let mut view = mercs_shell::shell::DepartureView {
            definition: "Training Campaign".into(),
            lance: vec![mercs_shell::shell::LanceLine {
                slot: 0,
                pilot: "Kell".into(),
                is_player: true,
                mech: None,
                model: None,
                tonnage: 0,
            }],
            can_depart: true,
            calendar: own_calendar(),
            terms: terms(),
        };
        check(
            "departure",
            &mut |context| departure(context, &view, true, None, &None),
            egui::Id::new("touch-depart"),
            &[
                ((100.0, 396.0), Act::StandDown),
                ((850.0, 396.0), Act::Depart),
            ],
        );
        view.can_depart = false;
        let pressables = check(
            "departure refused",
            &mut |context| departure(context, &view, true, None, &None),
            egui::Id::new("touch-back-to-preparation"),
            &[],
        );
        assert_eq!(pressables.len(), 1);
    }

    /// **The movies**: no tap-to-skip (a tap on the picture answers
    /// nothing), the page's button in the right letterbox bar where the pad
    /// starts, the movie's controls in the left.
    #[test]
    fn a_movie_skips_by_its_button() {
        for (skip, want) in [
            (MovieSkip::Bridge, Act::FinishTakeoff),
            (MovieSkip::MainMenu, Act::EndingToTitle),
        ] {
            check(
                "movie",
                &mut |context| movie(context, skip, &[]),
                egui::Id::new("touch-movie-skip"),
                &[((860.0, 400.0), want)],
            );
            let (phone, density) = kit::DISPLAYS[0];
            let mut host = kit::test_host(720.0, density);
            let mut got = Vec::new();
            for events in tap(Frame::of(host.context()).at(480.0, 220.0)) {
                got.extend(pass(&mut host, phone, events, &mut |c| movie(c, skip, &[])).0);
            }
            assert!(got.is_empty(), "a tap on the picture skips nothing");
        }
    }

    fn record() -> mercs_shell::shell::DebriefRecord {
        mercs_shell::shell::DebriefRecord {
            definition: "Training Campaign".into(),
            scenario: "1".into(),
            success: true,
            class: mercs_sim::result::OutcomeClass::Success,
            objectives: Vec::new(),
            settlement: mercs_campaign::settlement::Settlement {
                gross_payment: 20_000,
                compensation: 280_000,
                confirmed_kills: 2,
                expenses: 42_500,
                balance_before: 1_000_000,
                balance_after: 1_257_500,
                applied: true,
                cleanup: mercs_campaign::settlement::Cleanup::default(),
            },
            expense_breakdown: mercs_campaign::settlement::ExpenseBreakdown::default(),
            mechs_lost: Vec::new(),
            crew_lost: Vec::new(),
            aerotech_lost: None,
            salvage_allowed: true,
            salvage_withheld: None,
            table: mercs_campaign::debrief::Table {
                career: true,
                rows: vec![
                    mercs_campaign::debrief::Row {
                        time: Some((5, 12)),
                        kind: "Target",
                        objective: "Destroy the depot".into(),
                        status: "Successful",
                        reward: Some(20_000),
                    },
                    mercs_campaign::debrief::Row {
                        time: Some((7, 40)),
                        kind: "Target",
                        objective: "Destroy the depot at Kessler Ridge and the turrets on its road"
                            .into(),
                        status: "Successful",
                        reward: None,
                    },
                ],
                kills: 2,
                bounty: None,
            },
            text_name: "GRA3DBFS".into(),
            random_award: None,
        }
    }

    /// **The Debrief**: CONTINUE (the pad's start), REPORT and NEWS where
    /// the outcome has news.
    #[test]
    fn debrief_is_the_boards() {
        let view = mercs_shell::shell::DebriefView {
            record: Some(record()),
            awards: Vec::new(),
            balance: 1_257_500,
            text: Some(mercs_shell::shell::DebriefText {
                name: "GRA3DBFS".into(),
                on_file: true,
                report: vec![
                    Block::Paragraph("The report.".into()),
                    Block::Table,
                    Block::Paragraph("After the table.".into()),
                ],
                news: Some(words("The news.")),
            }),
            news_open: false,
        };
        let pressables = check(
            "debrief",
            &mut |context| debrief(context, &view, Some(1_257_500), &None),
            egui::Id::new("touch-continue"),
            &[
                ((200.0, 86.0), Act::DebriefPage(true)),
                ((850.0, 396.0), Act::ContinueDebrief),
            ],
        );
        assert_eq!(pressables.len(), 3);
        // A long objective wraps in its column, left of its time, whole.
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = debrief(context, &view, Some(1_257_500), &None);
                drawn = texts(context);
            });
        }
        let find = |words: &str| {
            drawn
                .iter()
                .find(|(text, ..)| text.starts_with(words))
                .map(|(_, _, _, rect)| *rect)
                .unwrap_or_else(|| panic!("{words} drawn: {drawn:?}"))
        };
        let (long, time) = (find("Destroy the depot at Kessler"), find("07:40"));
        assert!(long.right() <= time.left(), "{long:?} runs under {time:?}");
        assert!(long.height() > 30.0, "{long:?} wraps to two lines");
    }

    /// **The debrief says why there is no salvage** on touch, in one line in
    /// place of "Salvage: none on this contract.", where the record carries
    /// a reason; without one the line is the plain one.
    #[test]
    fn a_debrief_says_why_there_is_no_salvage() {
        use mercs_campaign::salvage::Withheld;
        for (withheld, line) in [
            (
                Some(Withheld::Training),
                "Salvage: none. Nothing is recovered from a training exercise.",
            ),
            (None, "Salvage: none on this contract."),
        ] {
            let mut record = record();
            record.salvage_allowed = false;
            record.salvage_withheld = withheld;
            let view = mercs_shell::shell::DebriefView {
                record: Some(record),
                awards: Vec::new(),
                balance: 1_257_500,
                text: None,
                news_open: false,
            };
            let (phone, density) = kit::DISPLAYS[0];
            let mut host = kit::test_host(720.0, density);
            let mut drawn = Vec::new();
            for _ in 0..2 {
                host.run(phone, |context| {
                    let _ = debrief(context, &view, Some(1_257_500), &None);
                    drawn = texts(context);
                });
            }
            let salvage: Vec<&str> = drawn
                .iter()
                .map(|(text, ..)| text.as_str())
                .filter(|text| text.starts_with("Salvage:"))
                .collect();
            assert_eq!(salvage, [line]);
        }
    }

    /// A won mission's record that offers no salvage and says why, with a
    /// cash bounty, and a report long enough to run past every fold.
    fn withheld_view() -> mercs_shell::shell::DebriefView {
        let mut record = record();
        record.salvage_allowed = false;
        record.salvage_withheld = Some(mercs_campaign::salvage::Withheld::Covert);
        record.table.bounty = Some(50_000);
        let long = "A paragraph of the report, long enough to wrap across the pane. ".repeat(4);
        let mut report = vec![Block::Title("Mission successful".into())];
        report.extend((0..4).map(|_| Block::Paragraph(long.clone())));
        report.push(Block::Table);
        report.extend((0..4).map(|_| Block::Paragraph(long.clone())));
        mercs_shell::shell::DebriefView {
            record: Some(record),
            awards: Vec::new(),
            balance: 1_257_500,
            text: Some(mercs_shell::shell::DebriefText {
                name: "MCC1DBFS".into(),
                on_file: true,
                report,
                news: None,
            }),
            news_open: false,
        }
    }

    /// **The touch debrief's reason for no salvage leads its report**: the
    /// right column is full, so the line is the report pane's first text,
    /// beside OBJECTIVES, in the cash bounty's size, drawn above the fold
    /// however long the report; once, and the foot's plain line is not
    /// drawn.
    #[test]
    fn the_touch_debriefs_no_salvage_reason_leads_the_report() {
        let view = withheld_view();
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = debrief(context, &view, Some(1_257_500), &None);
                drawn = texts(context);
            });
        }
        let line = mercs_campaign::salvage::Withheld::Covert.line();
        let salvage: Vec<_> = drawn
            .iter()
            .filter(|t| t.0.starts_with("Salvage:"))
            .collect();
        assert_eq!(salvage.len(), 1, "{drawn:?}");
        let (text, size, _, rect) = salvage[0];
        assert_eq!(text, line);
        let (_, bounty_size, _, bounty) = drawn
            .iter()
            .find(|t| t.0.starts_with("Cash bounty for"))
            .expect("the cash bounty is drawn");
        assert_eq!(size, bounty_size, "the bounty's size");
        assert!(rect.top() <= bounty.bottom(), "{rect:?} below {bounty:?}");
        let title = drawn
            .iter()
            .find(|t| t.0 == "MISSION SUCCESSFUL")
            .expect("the report's title");
        assert!(
            rect.bottom() <= title.3.top(),
            "{rect:?} under {:?}",
            title.3
        );
        assert!(
            rect.left() < 540.0 && rect.right() <= 540.0,
            "in the report pane: {rect:?}"
        );
    }

    /// **The desktop debrief's reason for no salvage sits under the cash
    /// bounty**, in its size and colour, at its left; once, the foot's
    /// plain line not drawn.
    #[test]
    fn the_desktop_debriefs_no_salvage_reason_sits_under_the_bounty() {
        let view = withheld_view();
        let record = view.record.clone().unwrap();
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-no-salvage-line-{}", std::process::id())),
        ));
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(theme::frame::HEIGHT);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run((1920, 1080), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    debrief_text(ui, &mut shell, &record, view.text.as_ref(), false, &[]);
                });
                drawn = texts(context);
            });
        }
        let salvage: Vec<_> = drawn
            .iter()
            .filter(|t| t.0.starts_with("Salvage:"))
            .collect();
        assert_eq!(salvage.len(), 1, "{drawn:?}");
        let (text, size, _, rect) = salvage[0];
        assert_eq!(text, mercs_campaign::salvage::Withheld::Covert.line());
        let bounty = drawn
            .iter()
            .find(|t| t.0.starts_with("Cash bounty for"))
            .expect("the cash bounty is drawn");
        assert_eq!(*size, bounty.1, "the bounty's size");
        let gap = rect.top() - bounty.3.bottom();
        assert!(
            (-0.5..=bounty.3.height()).contains(&gap)
                && (rect.left() - bounty.3.left()).abs() <= 0.5,
            "{rect:?} is not directly under {:?}",
            bounty.3
        );
    }

    /// **What a won contract hands over is on both debriefs once** (ADR
    /// 0326): under the desktop's cash bounty, and on touch after the
    /// report's text, which opens with the outcome.
    #[test]
    fn both_debriefs_list_what_the_contract_hands_over() {
        let line = "Salvaged weapons: 4 x Clan ER medium laser, 1 x ER PPC.";
        let mut view = withheld_view();
        view.awards = vec![line.into()];
        if let Some(text) = &mut view.text {
            text.report = vec![
                Block::Title("Mission successful".into()),
                Block::Paragraph("The report.".into()),
                Block::Table,
                Block::Paragraph("After the table.".into()),
            ];
        }
        let record = view.record.clone().unwrap();
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("mercs-awards-line-{}", std::process::id())),
        ));
        let mut host = crate::ui::UiHost::new();
        host.set_reference_height(theme::frame::HEIGHT);
        let mut desktop = Vec::new();
        for _ in 0..2 {
            host.run((1920, 1080), |context| {
                egui::CentralPanel::default().show(context, |ui| {
                    debrief_text(
                        ui,
                        &mut shell,
                        &record,
                        view.text.as_ref(),
                        false,
                        &view.awards,
                    );
                });
                desktop = texts(context);
            });
        }
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut touch = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = debrief(context, &view, Some(1_257_500), &None);
                touch = texts(context);
            });
        }
        let at = |drawn: &[(String, f32, String, egui::Rect)], words: &str| {
            let found: Vec<_> = drawn.iter().filter(|t| t.0.starts_with(words)).collect();
            assert_eq!(found.len(), 1, "{words}: {drawn:?}");
            found[0].3
        };
        assert!(at(&desktop, line).top() > at(&desktop, "Cash bounty for").top());
        assert!(at(&touch, line).top() >= at(&touch, "MISSION SUCCESSFUL").bottom());
        assert!(at(&touch, line).top() >= at(&touch, "After the table.").bottom());
    }

    /// What one debrief drew on the phone: its pixels and its texts.
    struct Debriefed {
        pixels: Vec<[u8; 4]>,
        drawn: Vec<(String, f32, String, egui::Rect)>,
    }

    impl Debriefed {
        /// The figure drawn on `label`'s line, right of it: its text and
        /// its rect.
        fn beside(&self, label: &str) -> (String, egui::Rect) {
            let (.., at) = self
                .drawn
                .iter()
                .find(|(text, ..)| text == label)
                .unwrap_or_else(|| panic!("{label} drawn: {:?}", self.drawn));
            self.drawn
                .iter()
                .filter(|(_, _, _, rect)| {
                    (rect.center().y - at.center().y).abs() < 3.0 && rect.left() > at.right()
                })
                .min_by(|a, b| a.3.left().total_cmp(&b.3.left()))
                .map(|(text, _, _, rect)| (text.clone(), *rect))
                .unwrap_or_else(|| panic!("no figure beside {label}"))
        }

        /// The C-BILLS figure in the header, right of its unit.
        fn header(&self) -> (String, egui::Rect) {
            self.beside("C-BILLS")
        }
    }

    /// Where two pictures of one size differ: how many pixels, and the
    /// range of their indices.
    fn differing(a: &[[u8; 4]], b: &[[u8; 4]]) -> String {
        let at: Vec<usize> = (0..a.len().min(b.len()))
            .filter(|&i| a[i] != b[i])
            .collect();
        format!(
            "{} pixels differ, from {:?} to {:?}",
            at.len(),
            at.first(),
            at.last()
        )
    }

    /// A figure as the shell writes it, read back.
    fn amount(text: &str) -> i32 {
        let text = text.trim();
        let (sign, digits) = match text.strip_prefix("− ") {
            Some(rest) => (-1, rest),
            None => (1, text),
        };
        sign * digits
            .replace(',', "")
            .parse::<i32>()
            .unwrap_or_else(|_| panic!("{text:?}"))
    }

    /// **The debrief `moment` seconds after it first drew** on the phone,
    /// by the test's clock (`None`: drawn still, today's page), its header
    /// showing the balance after.
    fn debriefed(record: &mercs_shell::shell::DebriefRecord, moment: Option<f64>) -> Debriefed {
        let after = record.settlement.balance_after;
        let view = mercs_shell::shell::DebriefView {
            record: Some(record.clone()),
            awards: Vec::new(),
            balance: after,
            text: None,
            news_open: false,
        };
        let (size, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut painted = None;
        let mut drawn = Vec::new();
        // The first pass counts from its start in every case, so the font
        // atlas holds the same letters whichever page the second draws.
        for (pass, clock) in [0.0, moment.unwrap_or(0.0)].into_iter().enumerate() {
            let (paint, _) = host.run(size, |context| {
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new(crate::write_in::CLOCK), clock);
                    d.insert_temp(egui::Id::new(TITLE_STILL), moment.is_none() && pass == 1);
                });
                let _ = debrief(context, &view, Some(after), &None);
                drawn = texts(context);
            });
            painted = Some(paint);
        }
        let mut frame = mercs_render::raster::Framebuffer::new(size.0, size.1);
        painted.unwrap().paint(&mut frame);
        Debriefed {
            pixels: frame.colour,
            drawn,
        }
    }

    /// The reward's count, the pause, the total's count and the end.
    const MID_REWARD: f64 = crate::count_up::REWARD_SECONDS * 0.5;
    const PAUSE: f64 = crate::count_up::REWARD_SECONDS + crate::count_up::PAUSE_SECONDS * 0.5;
    const MID_TOTAL: f64 = crate::count_up::REWARD_SECONDS
        + crate::count_up::PAUSE_SECONDS
        + crate::count_up::TOTAL_SECONDS * 0.5;

    /// **The debrief's PAY counts up, then its BALANCE and the header's
    /// C-BILLS count from the balance before to the balance after**, each
    /// figure in today's place and width throughout; finished, the page is
    /// today's, pixel for pixel; partway it is not.
    #[test]
    fn the_debrief_counts_its_pay_then_its_balance() {
        let record = record();
        let today = debriefed(&record, None);
        let (pay, before, after) = (300_000, 1_000_000, 1_257_500);
        assert_eq!(today.beside("PAY").0, "300,000");
        assert_eq!(today.beside("BALANCE").0, "1,257,500");
        assert_eq!(today.header().0, "1,257,500");
        let mid_reward = debriefed(&record, Some(MID_REWARD));
        let shown = amount(&mid_reward.beside("PAY").0);
        assert!(0 < shown && shown < pay, "partway the pay is {shown}");
        assert_eq!(
            amount(&mid_reward.beside("BALANCE").0),
            before,
            "partway through the pay the balance is the old one"
        );
        assert_eq!(amount(&mid_reward.header().0), before);
        assert!(mid_reward.pixels != today.pixels, "partway is today's page");
        let pause = debriefed(&record, Some(PAUSE));
        assert_eq!(amount(&pause.beside("PAY").0), pay);
        assert_eq!(amount(&pause.beside("BALANCE").0), before);
        let mid_total = debriefed(&record, Some(MID_TOTAL));
        let balance = amount(&mid_total.beside("BALANCE").0);
        assert!(before < balance && balance < after, "{balance}");
        assert_eq!(
            amount(&mid_total.header().0),
            balance,
            "the header counts with it"
        );
        let finished = debriefed(&record, Some(30.0));
        assert!(
            finished.pixels == today.pixels,
            "finished is not today's page: {}",
            differing(&finished.pixels, &today.pixels)
        );
        assert_eq!(finished.drawn, today.drawn);
        // Nothing moves while the figures count.
        for (moment, drawn) in [
            ("mid reward", &mid_reward),
            ("pause", &pause),
            ("mid total", &mid_total),
        ] {
            for label in ["PAY", "BALANCE"] {
                assert_eq!(
                    drawn.beside(label).1,
                    today.beside(label).1,
                    "{moment}: {label}'s figure moved"
                );
            }
            assert_eq!(
                drawn.header().1,
                today.header().1,
                "{moment}: the header's figure"
            );
            let unit = |d: &Debriefed| d.drawn.iter().find(|t| t.0 == "C-BILLS").unwrap().3;
            assert_eq!(unit(drawn), unit(&today), "{moment}: C-BILLS moved");
        }
    }

    /// **A net loss counts down**: a mission that paid nothing shows a PAY
    /// of nothing throughout, and the balance falls from before to after.
    #[test]
    fn a_net_loss_counts_the_balance_down() {
        let mut record = record();
        let s = &mut record.settlement;
        (s.gross_payment, s.compensation, s.balance_after) = (0, 0, 957_500);
        let today = debriefed(&record, None);
        let mut last = 1_000_000;
        for moment in [MID_REWARD, PAUSE, MID_TOTAL, 30.0] {
            let drawn = debriefed(&record, Some(moment));
            assert_eq!(amount(&drawn.beside("PAY").0), 0, "{moment}");
            let balance = amount(&drawn.beside("BALANCE").0);
            assert!(balance <= last && balance >= 957_500, "{moment}: {balance}");
            assert_eq!(amount(&drawn.header().0), balance, "{moment}");
            last = balance;
        }
        let mid_total = debriefed(&record, Some(MID_TOTAL));
        let balance = amount(&mid_total.beside("BALANCE").0);
        assert!(957_500 < balance && balance < 1_000_000, "{balance}");
        assert_eq!(last, 957_500);
        let finished = debriefed(&record, Some(30.0));
        assert!(
            finished.pixels == today.pixels,
            "{}",
            differing(&finished.pixels, &today.pixels)
        );
    }

    /// **A press on CONTINUE while the figures count continues**, by a tap
    /// and by the pad's A, and finishes the count on its press.
    #[test]
    fn continue_works_while_the_figures_count() {
        let view = mercs_shell::shell::DebriefView {
            record: Some(record()),
            awards: Vec::new(),
            balance: 1_257_500,
            text: None,
            news_open: false,
        };
        let (phone, density) = kit::DISPLAYS[0];
        let page = &mut |context: &egui::Context| {
            context.data_mut(|d| d.insert_temp(egui::Id::new(crate::write_in::CLOCK), 0.3_f64));
            debrief(context, &view, Some(1_257_500), &None)
        };
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, phone, Vec::new(), page);
        pass(&mut host, phone, Vec::new(), page);
        assert!(crate::count_up::counting(host.context()));
        let at = Frame::of(host.context()).at(850.0, 396.0);
        let mut got = Vec::new();
        for events in tap(at) {
            got.extend(pass(&mut host, phone, events, page).0);
        }
        assert_eq!(got, [Act::ContinueDebrief]);
        assert!(
            !crate::count_up::counting(host.context()),
            "the tap finished it"
        );
        // The pad: its first step lands on CONTINUE, its A presses it.
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, phone, Vec::new(), page);
        pass(&mut host, phone, Vec::new(), page);
        host.push_pad_step(MenuNav::Down);
        pass(&mut host, phone, Vec::new(), page);
        assert!(crate::count_up::counting(host.context()));
        host.push_pad_step(MenuNav::Accept);
        let mut got = Vec::new();
        for _ in 0..3 {
            got.extend(pass(&mut host, phone, Vec::new(), page).0);
        }
        assert_eq!(got, [Act::ContinueDebrief]);
        assert!(!crate::count_up::counting(host.context()));
    }

    /// **The desktop's Settlement column counts its income, then its
    /// balance after**, each figure as wide as today's; finished, it is
    /// today's column, its words exactly the lines it always showed.
    #[test]
    fn the_desktop_settlement_counts_and_finishes_as_today() {
        let record = record();
        let column = |moment: Option<f64>| {
            let mut host = crate::ui::UiHost::new();
            host.set_reference_height(theme::frame::HEIGHT);
            let mut painted = None;
            let mut drawn = Vec::new();
            // As on the phone: the same first pass, the same atlas.
            for (pass, clock) in [0.0, moment.unwrap_or(0.0)].into_iter().enumerate() {
                let (paint, _) = host.run((960, 600), |context| {
                    context.data_mut(|d| {
                        d.insert_temp(egui::Id::new(crate::write_in::CLOCK), clock);
                        d.insert_temp(egui::Id::new(TITLE_STILL), moment.is_none() && pass == 1);
                    });
                    egui::CentralPanel::default().show(context, |ui| {
                        let moment = debrief_count(ui, &record);
                        panel(ui, "Settlement", |ui| {
                            debrief_settlement(ui, &record, moment);
                        });
                    });
                    drawn = texts(context);
                });
                painted = Some(paint);
            }
            let mut frame = mercs_render::raster::Framebuffer::new(960, 600);
            painted.unwrap().paint(&mut frame);
            (frame.colour, drawn)
        };
        let line = |drawn: &[(String, f32, String, egui::Rect)], start: &str| {
            drawn
                .iter()
                .find(|t| t.0.starts_with(start))
                .map(|t| (t.0.clone(), t.3))
                .unwrap_or_else(|| panic!("{start}: {drawn:?}"))
        };
        let figure_of = |text: &str, label: &str| amount(&text[label.len()..]);
        let (today, today_drawn) = column(None);
        let words: Vec<&str> = today_drawn.iter().map(|t| t.0.as_str()).collect();
        for wanted in [
            "Compensation    280,000",
            "Rates and kills 20,000",
            "Confirmed kills 2",
            "Total income    300,000",
            "Balance before  1,000,000",
            "Balance after   1,257,500",
        ] {
            assert!(words.contains(&wanted), "{wanted}: {words:?}");
        }
        let (mid_reward, drawn) = column(Some(MID_REWARD));
        assert!(mid_reward != today, "partway is today's column");
        let (income, _) = line(&drawn, "Total income");
        let shown = figure_of(&income, "Total income");
        assert!(0 < shown && shown < 300_000, "{income}");
        let (after, _) = line(&drawn, "Balance after");
        assert_eq!(figure_of(&after, "Balance after"), 1_000_000);
        let (_, drawn) = column(Some(MID_TOTAL));
        let (after, rect) = line(&drawn, "Balance after");
        let shown = figure_of(&after, "Balance after");
        assert!(1_000_000 < shown && shown < 1_257_500, "{after}");
        assert_eq!(
            rect,
            line(&today_drawn, "Balance after").1,
            "the line moved"
        );
        assert_eq!(
            line(&drawn, "Total income").1,
            line(&today_drawn, "Total income").1
        );
        let (finished, finished_drawn) = column(Some(30.0));
        assert!(
            finished == today,
            "finished is not today's column: {}",
            differing(&finished, &today)
        );
        assert_eq!(finished_drawn, today_drawn);
    }

    /// **The pages that ask once**: the safe one left and the pad's start,
    /// the destructive one danger red at the right, the desktop's acts.
    #[test]
    fn a_page_asks_once() {
        check(
            "cancel contract",
            &mut |context| cancel_contract(context, &None),
            egui::Id::new("touch-ask-safe"),
            &[
                ((300.0, 300.0), Act::KeepContract),
                ((650.0, 300.0), Act::CancelContract),
            ],
        );
        check(
            "story complete",
            &mut |context| story_complete(context, &None),
            egui::Id::new("touch-ask-safe"),
            &[
                ((300.0, 300.0), Act::FinishStory(true)),
                ((650.0, 300.0), Act::FinishStory(false)),
            ],
        );
    }

    /// **Salvage**: no tabs; PARTS (chips, rows with their own TAKE, the
    /// panel's TAKE and TAKE ALL SHOWN) and WRECKS AND HOLD (STORE MECH,
    /// LEAVE MECH, LEAVE ITEM, TAKE BACK); BACK, RESET PICKS and ACCEPT
    /// SALVAGE. The pad starts on the first part row.
    #[test]
    fn salvage_is_the_boards() {
        let view = salvage_fixture();
        let pressables = check(
            "salvage parts",
            &mut |context| salvage(context, &view, Some(1_257_500), &None),
            egui::Id::new(("touch-salvage-part", 0usize, 1i32)),
            &[
                ((200.0, 108.0 + 28.0 + 57.0), Act::SalvagePick(0, 2)),
                ((550.0, 108.0 + 28.0), Act::SalvageTake(0, 1)),
                ((800.0, 396.0), Act::SalvageAccept),
                ((80.0, 396.0), Act::SalvageBack),
                ((220.0, 396.0), Act::SalvageReset),
            ],
        );
        // Chips 3, segments 2, rows 3 and their TAKEs 3, the panel's 2, the bar's 3.
        assert_eq!(pressables.len(), 16, "{pressables:?}");
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut draw = |c: &egui::Context| salvage(c, &view, None, &None);
        pass(&mut host, phone, Vec::new(), &mut draw);
        for events in tap(Frame::of(host.context()).at(850.0, 76.0)) {
            pass(&mut host, phone, events, &mut draw);
        }
        let (_, pressables, _) = pass(&mut host, phone, Vec::new(), &mut draw);
        let ids: HashSet<egui::Id> = pressables.iter().map(|(id, _)| *id).collect();
        for id in [
            egui::Id::new(("touch-salvage-store", 0usize)),
            egui::Id::new(("touch-salvage-leave-mech", 0usize)),
            egui::Id::new(("touch-salvage-leave-item", 0usize)),
            egui::Id::new(("touch-salvage-take-back", 0usize)),
        ] {
            assert!(ids.contains(&id), "WRECKS AND HOLD shows {id:?}");
        }
        for (id, rect) in &pressables {
            assert!(rect.width().min(rect.height()) >= 47.9, "{id:?} {rect:?}");
        }
        // The part's facts fit its panel on every display: no fade at the
        // foot, nothing to drag for (board 2's part left two under it).
        for (size, density) in kit::DISPLAYS {
            let mut host = kit::test_host(720.0, density);
            let mut parts = |c: &egui::Context| salvage(c, &view, None, &None);
            pass(&mut host, size, Vec::new(), &mut parts);
            pass(&mut host, size, Vec::new(), &mut parts);
            let cue = host.context().data(|d| {
                d.get_temp::<kit::ScrollCue>(egui::Id::new(SCROLL_CUE).with("touch-salvage-detail"))
            });
            assert_eq!(cue, Some(kit::ScrollCue::default()), "{size:?}");
        }
        // LEAVE MECH asks once: its press acts not, the ask's page shows;
        // KEEP MECH (the pad's start) and the pad's B close it acting not;
        // LEAVE MECH on it leaves the Mech.
        let leave = pressables
            .iter()
            .find(|(id, _)| *id == egui::Id::new(("touch-salvage-leave-mech", 0usize)))
            .map(|(_, rect)| rect.center())
            .expect("LEAVE MECH");
        let mut got = Vec::new();
        for events in tap(leave) {
            got.extend(pass(&mut host, phone, events, &mut draw).0);
        }
        assert!(got.is_empty(), "LEAVE MECH asks first: {got:?}");
        let asked = |host: &crate::ui::UiHost| {
            host.context()
                .data(|d| d.get_temp::<usize>(egui::Id::new(SALVAGE_LEAVE)))
        };
        assert_eq!(asked(&host), Some(0));
        let mut got = Vec::new();
        for events in tap(Frame::of(host.context()).at(300.0, 300.0)) {
            got.extend(pass(&mut host, phone, events, &mut draw).0);
        }
        assert!(
            got.is_empty() && asked(&host).is_none(),
            "KEEP MECH: {got:?}"
        );
        host.context()
            .data_mut(|d| d.insert_temp(egui::Id::new(SALVAGE_LEAVE), 0usize));
        assert!(salvage_ask_back(host.context()) && asked(&host).is_none());
        assert!(
            !salvage_ask_back(host.context()),
            "B with no ask is the page's back"
        );
        check(
            "leave mech",
            &mut |context| {
                context.data_mut(|d| d.insert_temp(egui::Id::new(SALVAGE_LEAVE), 0usize));
                salvage(context, &view, None, &None)
            },
            egui::Id::new("touch-ask-safe"),
            &[((650.0, 300.0), Act::SalvageLeaveMech(0))],
        );
    }

    /// A bay row: two owned (the second damaged), two for sale (the
    /// second beyond the balance).
    fn bay_row(list: BayList, index: usize) -> HangarRow {
        use mercs_shell::shell::{LabCategory, LoadoutLine, SectionLine};
        let damaged = list == BayList::Owned && index == 1;
        const NAMES: [&str; 8] = [
            "Head",
            "Centre torso",
            "Left torso",
            "Right torso",
            "Left arm",
            "Right arm",
            "Left leg",
            "Right leg",
        ];
        HangarRow {
            list,
            index,
            mech: mercs_shell::shell::MechLine {
                identity: (list == BayList::Owned).then_some(100 + index as i32),
                designation: format!("JR7-D{index}"),
                display_name: format!("Jenner {index}"),
                model: format!("Jenner {index}"),
                chassis_key: "jenner".into(),
                tonnage: 35,
                era_year: 3025,
                value: 1_000_000,
                repair_cost: if damaged { 40_000 } else { 0 },
                damaged,
                pilot: (list == BayList::Owned && index == 0).then(|| "R. Tanaka".to_owned()),
                sections: NAMES
                    .iter()
                    .enumerate()
                    .map(|(i, &name)| SectionLine {
                        name,
                        front_armor: 10,
                        rear_armor: if (1..4).contains(&i) { 4 } else { 0 },
                        internal: if damaged && i == 4 { 2 } else { 8 },
                        front_armor_max: 12,
                        rear_armor_max: if (1..4).contains(&i) { 6 } else { 0 },
                        internal_max: 8,
                        destroyed: false,
                    })
                    .collect(),
            },
            loadout: mercs_shell::shell::HangarLoadout {
                weapons: vec![LoadoutLine {
                    label: "Medium Laser, right arm, its name long enough to wrap".into(),
                    count: 2,
                    category: LabCategory::Energy,
                    technology: "Inner Sphere",
                    destroyed: false,
                    damaged: false,
                }],
                heat_sinks: 10,
                movement: 6,
                engine_rating: 210,
                ..Default::default()
            },
            price: 600_000,
            affordable: list == BayList::Owned || index == 0,
        }
    }

    /// The Hangar's view with `focus` chosen: OWNED with its first Mech
    /// selected and SELL live; FOR SALE with its second, BUY dark and why.
    fn hangar_fixture(focus: BayList) -> mercs_shell::shell::HangarView {
        let owned = vec![bay_row(BayList::Owned, 0), bay_row(BayList::Owned, 1)];
        let for_sale = vec![bay_row(BayList::ForSale, 0), bay_row(BayList::ForSale, 1)];
        let selected = match focus {
            BayList::Owned => owned[0].clone(),
            BayList::ForSale => for_sale[1].clone(),
        };
        mercs_shell::shell::HangarView {
            market_available: true,
            owned,
            for_sale,
            selected_owned: Some(0),
            selected_for_sale: Some(1),
            focus,
            selected: Some(selected),
            balance: 500_000,
            price: 600_000,
            balance_after: if focus == BayList::Owned {
                1_100_000
            } else {
                -100_000
            },
            hangar_used: 2,
            can_buy: false,
            buy_refusal: (focus == BayList::ForSale)
                .then_some("The company's balance does not cover the price."),
            can_sell: focus == BayList::Owned,
            ..Default::default()
        }
    }

    /// **A turning preview by a stepped clock** (the owner, 2026-12-09: a
    /// touch stops the turn, a drag turns it, the turn resumes 5 seconds
    /// after the last touch): `page` drawn on a 960 x 440 screen at chosen
    /// times, `turn` its preview's turn read after each pass, `at` a point
    /// in its lane. It turns by itself; a press holds it at once and while
    /// the finger stays down; a drag turns it; after the release it stays
    /// still until [`kit::TURN_RESUME_AFTER`] has passed, then turns again.
    fn turns_as_touched(
        name: &str,
        page: &mut dyn FnMut(&egui::Context),
        at: (f32, f32),
        turn: &dyn Fn(&egui::Context) -> Option<f64>,
    ) {
        let context = egui::Context::default();
        crate::ui::install_theme(&context);
        let mut pass = |time: f64, events: Vec<egui::Event>| {
            let _ = context.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(960.0, 440.0),
                    )),
                    time: Some(time),
                    events,
                    ..Default::default()
                },
                |context| page(context),
            );
            turn(&context).unwrap_or_else(|| panic!("{name}: no turn kept"))
        };
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::default(),
        };
        let from = egui::pos2(at.0, at.1);
        let to = from + egui::vec2(40.0, 0.0);
        let still = |a: f64, b: f64| (a - b).abs() < 1e-6;
        pass(0.0, Vec::new());
        let a = pass(0.1, Vec::new());
        let b = pass(0.5, Vec::new());
        assert!(!still(a, b), "{name}: it turns by itself");
        let pressed = pass(
            0.6,
            vec![egui::Event::PointerMoved(from), button(from, true)],
        );
        assert!(still(pressed, b), "{name}: a touch stops the turn at once");
        let held = pass(3.0, Vec::new());
        assert!(
            still(held, pressed),
            "{name}: held while the finger is down"
        );
        let dragged = pass(3.1, vec![egui::Event::PointerMoved(to)]);
        assert!(!still(dragged, held), "{name}: a drag turns it");
        let released = pass(3.2, vec![button(to, false), egui::Event::PointerGone]);
        assert!(still(released, dragged), "{name}");
        let waiting = pass(3.1 + kit::TURN_RESUME_AFTER - 0.2, Vec::new());
        assert!(still(waiting, released), "{name}: still until 5 s after");
        let resumed = pass(3.1 + kit::TURN_RESUME_AFTER + 0.3, Vec::new());
        assert!(!still(resumed, waiting), "{name}: it turns again after 5 s");
    }

    /// **The Hangar** (board 3): OWNED / FOR SALE, the rows, VIEW IN
    /// MECHLAB and SELL answer the desktop's acts; the pad starts on the
    /// selected bay and reaches the detail's three tabs; the drag lane is
    /// no press target and no stop, and there is no PAUSE ROTATION (the
    /// owner, 2026-12-09): a touch stops the Mech's turn, a drag turns it,
    /// it resumes 5 seconds after; a tab shows its detail, the speed's
    /// hover is page text, the sections' figures are text; on FOR SALE, BUY
    /// is dark (no stop) and its refusal is visible text.
    /// **RENAME** (tester feedback item 41, ADR 0290): an owned Mech the
    /// player named shows its model first in STATS; RENAME in
    /// the bar opens its editor in the detail's place, on the name given,
    /// and the editor's RENAME answers the shell's rename with the words
    /// typed; CANCEL closes it and answers nothing.
    #[test]
    fn the_hangar_renames_an_owned_mech() {
        let mut view = hangar_fixture(BayList::Owned);
        view.owned[0].mech.display_name = "Lucky Strike".into();
        view.selected = Some(view.owned[0].clone());
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let got = std::cell::RefCell::new(Vec::new());
        let draw = |host: &mut crate::ui::UiHost, events: Vec<egui::Event>| {
            host.push_events(events);
            let mut drawn = Vec::new();
            host.run(phone, |context| {
                got.borrow_mut()
                    .extend(hangar(context, &view, None, None, &None));
                drawn = texts(context);
            });
            drawn
        };
        let said = |drawn: &[(String, f32, String, egui::Rect)], words: &str| {
            drawn.iter().any(|(text, ..)| text.contains(words))
        };
        draw(&mut host, Vec::new());
        let drawn = draw(&mut host, Vec::new());
        assert!(said(&drawn, "BAY 1 · Lucky Strike"), "the row's name");
        assert!(
            said(&drawn, "MODEL") && said(&drawn, "Jenner 0"),
            "its model in STATS"
        );
        assert!(!said(&drawn, "MECH NAME"), "no editor yet");
        let at = |host: &crate::ui::UiHost, x, y| Frame::of(host.context()).at(x, y);
        for events in tap(at(&host, RENAME_X + RENAME_WIDTH / 2.0, 396.0)) {
            draw(&mut host, events);
        }
        let drawn = draw(&mut host, Vec::new());
        assert!(said(&drawn, "MECH NAME"), "the editor's field");
        assert!(said(&drawn, "CANCEL"));
        assert_eq!(
            host.context()
                .data(|d| d.get_temp::<String>(egui::Id::new(MECH_NAME_WORDS))),
            Some("Lucky Strike".to_owned()),
            "the field starts from the name given"
        );
        assert!(
            got.borrow().is_empty(),
            "opening the editor asks the shell nothing"
        );
        host.context().data_mut(|d| {
            d.insert_temp(egui::Id::new(MECH_NAME_WORDS), "Grey Ghost".to_owned());
        });
        for events in tap(at(&host, 856.0, 284.0)) {
            draw(&mut host, events);
        }
        assert_eq!(*got.borrow(), [Act::RenameMech(100)]);
        assert_eq!(
            host.context()
                .data(|d| d.get_temp::<String>(egui::Id::new(MECH_NAME_WORDS))),
            Some("Grey Ghost".to_owned()),
            "the words for the shell"
        );
        got.borrow_mut().clear();
        for events in tap(at(&host, 632.0, 284.0)) {
            draw(&mut host, events);
        }
        let drawn = draw(&mut host, Vec::new());
        assert!(
            got.borrow().is_empty() && !said(&drawn, "MECH NAME"),
            "CANCEL closes it"
        );
    }

    #[test]
    fn hangar_is_the_boards() {
        let owned = hangar_fixture(BayList::Owned);
        let pressables = check(
            "hangar owned",
            &mut |context| hangar(context, &owned, None, None, &None),
            egui::Id::new(("touch-bay-row", false, 0usize)),
            &[
                ((200.0, 128.0), Act::HangarList(BayList::ForSale)),
                (
                    (100.0, 161.0 + 56.0 + 28.0),
                    Act::HangarPick(BayList::Owned, 1),
                ),
                ((100.0, 396.0), Act::ViewInMechLab(0)),
                ((850.0, 396.0), Act::SellMech(100)),
            ],
        );
        // OWNED, FOR SALE, two rows, three detail tabs, VIEW IN MECHLAB,
        // RENAME, SELL; the lane is none of them.
        assert_eq!(pressables.len(), 10, "{pressables:?}");
        assert!(
            pressables
                .iter()
                .all(|(id, _)| *id != egui::Id::new("touch-bay-lane"))
        );
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let draw_pass = |host: &mut crate::ui::UiHost, events: Vec<egui::Event>| {
            host.push_events(events);
            let mut drawn = Vec::new();
            host.run(phone, |context| {
                let _ = hangar(context, &owned, None, None, &None);
                drawn = texts(context);
            });
            drawn
        };
        draw_pass(&mut host, Vec::new());
        let drawn = draw_pass(&mut host, Vec::new());
        let said = |drawn: &[(String, f32, String, egui::Rect)], words: &str| {
            drawn.iter().any(|(text, ..)| text.contains(words))
        };
        assert!(said(&drawn, "Nominal speed"), "STATS: the speed's note");
        assert!(said(&drawn, "Medium Laser"), "STATS: the weapons");
        // CONDITION: the tab, and every section's figures as text.
        for events in tap(Frame::of(host.context()).at(748.0, 128.0)) {
            draw_pass(&mut host, events);
        }
        let drawn = draw_pass(&mut host, Vec::new());
        assert_eq!(
            host.context()
                .data(|d| d.get_temp::<usize>(egui::Id::new(HANGAR_DETAIL))),
            Some(1)
        );
        assert!(said(&drawn, "LEFT ARM · "), "CONDITION: the sections");
        assert!(said(&drawn, "front 10 / 12 · rear 4 / 6"));
        // CREW: the pilot.
        for events in tap(Frame::of(host.context()).at(876.0, 128.0)) {
            draw_pass(&mut host, events);
        }
        let drawn = draw_pass(&mut host, Vec::new());
        assert!(said(&drawn, "R. Tanaka"), "CREW: the pilot");
        assert!(!said(&drawn, "PAUSE ROTATION"));
        // The Mech's lane, its whole height (to 352): a touch, a drag, the
        // 5 seconds.
        turns_as_touched(
            "hangar",
            &mut |context| {
                let _ = hangar(context, &owned, None, None, &None);
            },
            (432.0, 330.0),
            &bay_detail::preview_turn,
        );
        host.context()
            .data_mut(|d| d.insert_temp(egui::Id::new(HANGAR_DETAIL), 0usize));
        // FOR SALE: BUY dark and no stop, its refusal visible.
        let sale = hangar_fixture(BayList::ForSale);
        let pressables = check(
            "hangar for sale",
            &mut |context| hangar(context, &sale, None, None, &None),
            egui::Id::new(("touch-bay-row", true, 1usize)),
            &[
                ((60.0, 128.0), Act::HangarList(BayList::Owned)),
                ((100.0, 161.0 + 28.0), Act::HangarPick(BayList::ForSale, 0)),
            ],
        );
        // OWNED, FOR SALE, two rows, three detail tabs (BUY dark).
        assert_eq!(pressables.len(), 7, "{pressables:?}");
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = hangar(context, &sale, None, None, &None);
                drawn = texts(context);
            });
        }
        assert!(
            pressables
                .iter()
                .all(|(id, _)| *id != egui::Id::new("touch-bay-commit")),
            "BUY dark is no stop"
        );
        assert!(said(&drawn, "does not cover the price"), "BUY's refusal");
        assert!(said(&drawn, "This market is the current contract's"));
    }

    /// The Store's view: three offered lines (the second chosen), two
    /// owned (the second damaged and chosen), the three quotes, REPAIR's
    /// refused.
    fn store_fixture() -> mercs_shell::shell::StoreView {
        use mercs_campaign::career::{Item, ItemClass};
        use mercs_shell::shell::{
            LabCategory, StockAction, StockDisplay, StockKey, StockLine, StockQuote,
        };
        let line = |index: usize, label: &str, damaged: bool| StockLine {
            key: StockKey {
                index,
                item: Item {
                    class: ItemClass::Weapon,
                    catalog_index: index as i32,
                    value: 40_000,
                    installed: None,
                    damaged,
                },
            },
            label: label.into(),
            detail: format!("WEAPON / {index} · 1 slots each"),
            category: if index == 2 {
                LabCategory::Missile
            } else {
                LabCategory::Energy
            },
            condition: if damaged { "DAMAGED" } else { "INTACT" },
            quantity: 1 + index,
            slots_each: 1,
            value: 40_000,
            worth_tells: false,
            facts: vec![("Heat", "3".into()), ("Range", "270 m".into())],
        };
        let offered = vec![
            line(0, "Medium Laser", false),
            line(1, "Large Laser", false),
            line(2, "SRM 2", false),
        ];
        let owned = vec![line(5, "PPC", false), line(6, "Small Laser", true)];
        let quote = |action, key: &StockKey, delta: i32, refusal: Option<&str>| StockQuote {
            action,
            key: key.clone(),
            delta,
            after: 1_000_000 + delta,
            capacity_after: 7,
            consequence: format!("{action:?} consequence."),
            refusal: refusal.map(str::to_owned),
            many: usize::from(refusal.is_none()) * 5,
            many_delta: if refusal.is_none() { delta * 5 } else { 0 },
        };
        mercs_shell::shell::StoreView {
            read_only: false,
            display: Some(StockDisplay::Energy),
            quotes: vec![
                quote(StockAction::Buy, &offered[1].key, -100_000, None),
                quote(StockAction::Sell, &owned[1].key, 6_000, None),
                quote(
                    StockAction::Repair,
                    &owned[1].key,
                    -6_000,
                    Some("No damaged copy is owned."),
                ),
            ],
            offered_selection: Some(offered[1].key.clone()),
            owned_selection: Some(owned[1].key.clone()),
            offered,
            owned,
            query: String::new(),
            filter: mercs_shell::shell::StockFilter::All,
            balance: 1_000_000,
            used: 7,
        }
    }

    /// **The Store** (board 3): in CONTRACT STOCK the chip cycles to the
    /// next filter, a row picks by its place, BUY ONE, BUY FIVE and OPEN
    /// MECHLAB answer; the pad starts on the chosen item and reaches the modes,
    /// the chip, SEARCH and RESET VIEW; the prop's lane is no target and
    /// there is no PAUSE (the owner, 2026-12-09): a touch stops the prop's
    /// turn, a drag turns it, it resumes 5 seconds after. In OWNED, SELL
    /// ONE answers, REPAIR ONE is dark (no stop) and its refusal is text; a
    /// key in SEARCH answers its words.
    #[test]
    fn store_is_the_boards() {
        use mercs_shell::shell::{StockAction, StockFilter};
        let view = store_fixture();
        let mut stock = |context: &egui::Context| {
            context.data_mut(|d| d.insert_temp(egui::Id::new(STORE_OWNED), 0usize));
            store(context, &view, None, &None)
        };
        let pressables = check(
            "store stock",
            &mut stock,
            egui::Id::new(("touch-store-row", false, 1usize)),
            &[
                ((330.0, 128.0), Act::StockFilter(StockFilter::Energy)),
                ((400.0, 161.0 + 24.0), Act::StockPick(true, 0)),
                ((850.0, 396.0), Act::StockTransact(StockAction::Buy)),
                ((352.0, 396.0), Act::StockTransactMany(StockAction::Buy)),
                ((100.0, 396.0), Act::OpenMechLab),
            ],
        );
        // Two modes, the chip, SEARCH, RESET VIEW, three rows, OPEN
        // MECHLAB, BUY FIVE, BUY ONE.
        assert_eq!(pressables.len(), 11, "{pressables:?}");
        assert!(
            pressables
                .iter()
                .all(|(id, _)| *id != egui::Id::new("touch-store-lane"))
        );
        turns_as_touched(
            "store",
            &mut |context| {
                let _ = stock(context);
            },
            (140.0, 228.0),
            &|context| {
                store_screen::prop::yaw_pitch(context, mercs_shell::shell::StockDisplay::Energy)
                    .map(|(yaw, _)| f64::from(yaw))
            },
        );
        let mut owned_page = |context: &egui::Context| {
            context.data_mut(|d| d.insert_temp(egui::Id::new(STORE_OWNED), 1usize));
            store(context, &view, None, &None)
        };
        let pressables = check(
            "store owned",
            &mut owned_page,
            egui::Id::new(("touch-store-row", true, 6usize)),
            &[
                ((400.0, 161.0 + 24.0), Act::StockPick(false, 0)),
                ((850.0, 396.0), Act::StockTransact(StockAction::Sell)),
                ((352.0, 396.0), Act::StockTransactMany(StockAction::Sell)),
            ],
        );
        // REPAIR ONE is dark: two rows in place of three, no REPAIR.
        assert_eq!(pressables.len(), 10, "{pressables:?}");
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = owned_page(context);
                drawn = texts(context);
            });
        }
        assert!(
            drawn
                .iter()
                .any(|(text, ..)| text.contains("No damaged copy is owned.")),
            "REPAIR's refusal"
        );
        // A key in SEARCH answers with its words.
        let search = Frame::of(host.context()).at(588.0, 128.0);
        for events in tap(search) {
            host.push_events(events);
            host.run(phone, |context| {
                let _ = owned_page(context);
            });
        }
        let mut got = Vec::new();
        host.push_events(vec![egui::Event::Text("ppc".into())]);
        host.run(phone, |context| got.extend(owned_page(context)));
        assert_eq!(got, [Act::StockSearch]);
        assert_eq!(
            host.context()
                .data(|d| d.get_temp::<String>(egui::Id::new(STORE_QUERY))),
            Some("ppc".to_owned())
        );
        // No market here: OWNED alone, no commit, and the shell's reason.
        let closed = mercs_shell::shell::StoreView {
            read_only: true,
            quotes: Vec::new(),
            offered: Vec::new(),
            offered_selection: None,
            ..store_fixture()
        };
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        let mut pressables = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                pressables = kit::pressables(context);
                let _ = store(context, &closed, Some("The market is shut."), &None);
                drawn = texts(context);
            });
        }
        let ids: HashSet<egui::Id> = pressables.iter().map(|(id, _)| *id).collect();
        assert!(!ids.contains(&egui::Id::new(("touch-store-mode", "CONTRACT STOCK"))));
        assert!(!ids.contains(&egui::Id::new("touch-store-commit")));
        assert!(
            drawn
                .iter()
                .any(|(text, ..)| text.contains("The market is shut."))
        );
    }

    /// The MechLab's view: a Mech in bay 1, the centre torso chosen with
    /// three slots, the first two filled (the first changed), the rest
    /// empty; three stock lines, the second refused with its reason; HEAD's
    /// front at its most.
    fn lab_fixture() -> MechLabView {
        use mercs_shell::shell::{CriticalLine, LabInventoryLine, LabSection, MechLine};
        const NAMES: [&str; 8] = [
            "Head",
            "Left torso",
            "Centre torso",
            "Right torso",
            "Left arm",
            "Right arm",
            "Left leg",
            "Right leg",
        ];
        let sections = NAMES
            .iter()
            .enumerate()
            .map(|(index, &name)| LabSection {
                index,
                name,
                front: 9,
                rear: if (1..=3).contains(&index) { 4 } else { 0 },
                internal: 8,
                baseline_front: 9,
                baseline_rear: 4,
                damaged: false,
                destroyed: false,
                wear: 0,
                criticals: (0..12)
                    .map(|slot| CriticalLine {
                        slot,
                        code: if index == 2 && slot < 2 { 10 } else { 0 },
                        label: if index == 2 && slot < 2 {
                            "SRM 6".into()
                        } else {
                            "Empty".into()
                        },
                        technology: (index == 2 && slot < 2).then_some("Inner Sphere"),
                        category: LabCategory::Missile,
                        active: slot < 12,
                        changed: index == 2 && slot == 0,
                        damaged: false,
                        remove_refusal: None,
                        reserved: false,
                    })
                    .collect(),
                armour_max: 16,
                armour_refusals: [
                    None,
                    (index == 0).then_some("The head's armour is at its most."),
                    None,
                    None,
                ],
            })
            .collect();
        let stock = |index: usize, label: &str, refusal: Option<&'static str>| LabInventoryLine {
            index,
            quantity: 1 + index,
            ammunition: false,
            damaged: false,
            label: label.into(),
            detail: "Inner Sphere · 1 crit · 1.00 T".into(),
            category: LabCategory::Energy,
            draggable: true,
            section_refusals: [refusal; 8],
            destinations: Vec::new(),
            slots: 1,
            place_refusal: refusal,
            place_detail: refusal.map(str::to_owned),
        };
        MechLabView {
            mechs: vec![MechLine {
                identity: Some(100),
                designation: "COM-7S".into(),
                display_name: "Commando".into(),
                model: "Commando".into(),
                chassis_key: "commando".into(),
                tonnage: 25,
                era_year: 3025,
                value: 1_000_000,
                repair_cost: 0,
                damaged: false,
                pilot: None,
                sections: Vec::new(),
            }],
            focus: Some(MechLine {
                identity: Some(100),
                designation: "COM-7S".into(),
                display_name: "Commando".into(),
                model: "Commando".into(),
                chassis_key: "commando".into(),
                tonnage: 25,
                era_year: 3025,
                value: 1_000_000,
                repair_cost: 0,
                damaged: false,
                pilot: None,
                sections: Vec::new(),
            }),
            sections,
            selected_section: 2,
            consumed: 2450,
            capacity: 2500,
            remaining: 50,
            engine_rating: 150,
            movement: 6,
            balance: 1_000_000,
            shows_balance: true,
            charge: 12_400,
            balance_after: 987_600,
            pending: true,
            accept_refusal: None,
            inventory: vec![
                stock(0, "Medium Laser", None),
                stock(
                    1,
                    "Large Laser",
                    Some("does not fit: 5 t, and 0.5 t is spare"),
                ),
                stock(2, "Small Laser", None),
            ],
            armour_allowance: 850,
            armour_points: 135,
            armour_points_allowed: 152,
            ..MechLabView::default()
        }
    }

    /// **The MechLab** (board 3, its three steps and ENGINE): on every
    /// display each pressable lies inside the no-press edge and is 48 or
    /// more; the pad starts on each step's start and reaches every stop
    /// (the Mech's lane and the steppers' buttons take a finger and are no
    /// stop); a tap answers the desktop's act: a section, ADD EQUIPMENT, a
    /// slot's remove, FIT into the chosen section, an armour step, FIT XL,
    /// DISCARD & RETURN (work pending), COST DETAILS, ACCEPT; a refused row
    /// says why in red and its FIT is no target; the pad's Right on an
    /// armour stepper steps it; the chip cycles the desktop's filter; the
    /// owned Mechs' list picks.
    #[test]
    fn mechlab_is_the_boards() {
        let view = lab_fixture();
        let at_step = |step: usize| {
            let view = &view;
            move |context: &egui::Context| {
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new(LAB_STEP), step);
                    d.insert_temp(egui::Id::new(LAB_COSTS), false);
                });
                mechlab(context, view, None, None, &None)
            }
        };
        // LOADOUT: the grid, the left torso's slots, ADD EQUIPMENT, the bar.
        let pressables = check(
            "lab loadout",
            &mut at_step(0),
            egui::Id::new(("touch-lab-section", 2usize)),
            &[
                ((310.0, 232.0), Act::LabSection(5)),
                ((852.0, 184.0), Act::LabStep(1)),
                ((716.0, 240.0), Act::LabRemove(2, 0)),
                ((288.0, 396.0), Act::LabCosts(true)),
                ((850.0, 396.0), Act::LabAccept),
            ],
        );
        let ids: HashSet<egui::Id> = pressables.iter().map(|(id, _)| *id).collect();
        assert!(
            ids.contains(&egui::Id::new("touch-lab-lane")),
            "the Mech takes a finger"
        );
        // DISCARD & RETURN (work pending) asks first (the controller's
        // traps): its tap answers nothing, and the question is drawn.
        {
            let (phone, density) = kit::DISPLAYS[0];
            let mut host = kit::test_host(720.0, density);
            let mut page = at_step(0);
            pass(&mut host, phone, Vec::new(), &mut page);
            pass(&mut host, phone, Vec::new(), &mut page);
            let mut got = Vec::new();
            for events in tap(Frame::of(host.context()).at(100.0, 396.0)) {
                got.extend(pass(&mut host, phone, events, &mut page).0);
            }
            assert!(got.is_empty(), "DISCARD & RETURN asks first: {got:?}");
            let mut drawn = Vec::new();
            host.run(phone, |context| {
                let _ = page(context);
                drawn = texts(context);
            });
            assert!(drawn.iter().any(|(text, ..)| text == "KEEP EDITING"));
            host.context()
                .data_mut(|d| d.insert_temp(egui::Id::new(LAB_DISCARD), false));
        }
        // ADD EQUIPMENT: FIT into the left torso; the refused row says why.
        let pressables = check(
            "lab stock",
            &mut at_step(1),
            egui::Id::new(("touch-lab-fit", 0usize)),
            &[
                ((892.0, 188.0), Act::LabPlace(0, 2)),
                ((108.0, 128.0), Act::LabStep(0)),
            ],
        );
        let ids: HashSet<egui::Id> = pressables.iter().map(|(id, _)| *id).collect();
        assert!(
            !ids.contains(&egui::Id::new(("touch-lab-fit", 1usize))),
            "a refused FIT is dark"
        );
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let page = at_step(1);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = page(context);
                drawn = texts(context);
            });
        }
        let said = |drawn: &[(String, f32, String, egui::Rect)], words: &str| {
            drawn.iter().any(|(text, ..)| text.contains(words))
        };
        assert!(said(&drawn, "does not fit: 5 t"), "the refusal, as text");
        assert!(said(&drawn, "FIT INTO CENTRE TORSO"));
        assert!(said(&drawn, "10 free slots · 0.5 t to spare"));
        // The CATEGORY chip cycles the desktop's filter.
        for events in tap(Frame::of(host.context()).at(640.0, 128.0)) {
            host.push_events(events);
            host.run(phone, |context| {
                let _ = page(context);
            });
        }
        assert_eq!(
            host.context()
                .data(|d| d.get_temp::<StockFilter>(egui::Id::new(LAB_FILTER))),
            Some(StockFilter::Missile)
        );
        // ARMOUR: steppers by a finger, and by the pad's Right.
        check(
            "lab armour",
            &mut at_step(2),
            egui::Id::new(("touch-lab-armour", 0usize, false)),
            &[
                ((156.0, 188.0), Act::LabArmour(0, false, -1)),
                ((904.0, 188.0), Act::LabArmour(2, true, 1)),
                ((616.0, 188.0), Act::LabArmour(2, false, -1)),
            ],
        );
        let mut host = kit::test_host(720.0, density);
        let page = at_step(2);
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = page(context);
            });
        }
        host.context()
            .memory_mut(|m| m.request_focus(egui::Id::new(("touch-lab-armour", 2usize, true))));
        for _ in 0..3 {
            host.run(phone, |context| {
                let _ = page(context);
            });
        }
        host.push_pad_step(MenuNav::Right);
        let mut got = Vec::new();
        for _ in 0..3 {
            host.run(phone, |context| got.extend(page(context)));
        }
        assert_eq!(
            got,
            [Act::LabArmour(2, true, 1)],
            "the pad's Right steps REAR"
        );
        // ENGINE: FIT XL.
        check(
            "lab engine",
            &mut at_step(3),
            egui::Id::new(("touch-lab-engine", 0usize)),
            &[((844.0, 252.0), Act::LabEngine(true))],
        );
        // COST DETAILS: the cost note on the page.
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                context.data_mut(|d| d.insert_temp(egui::Id::new(LAB_COSTS), true));
                let _ = mechlab(context, &view, None, None, &None);
                drawn = texts(context);
            });
        }
        assert!(said(&drawn, "Front/rear transfers"), "COST DETAILS");
        // The owned Mechs: a row opens one.
        let mut list = lab_fixture();
        list.choosing = true;
        list.mechs.push(list.mechs[0].clone());
        check(
            "lab mechs",
            &mut |context| mechlab(context, &list, None, None, &None),
            egui::Id::new(("touch-lab-mech", 0usize)),
            &[((400.0, 161.0 + 56.0 + 28.0), Act::LabChoose(1))],
        );
    }

    /// **A design's ENGINE step** (ADR 0285, 0286): its six rows scroll
    /// above the bottom bar, three to the phone's frame. The pad's Down
    /// walks WALK, the engine, ARMOUR SPACE and on to the three switches,
    /// each in the scroll's view and above the bar when it is reached; a
    /// tap on the structure's, scrolled to, answers it; a refused switch
    /// says why in its row, is still a stop and answers nothing. A
    /// career's has its three.
    #[test]
    fn a_designs_engine_step_reaches_its_switches_above_the_bar() {
        let on_engine = |view: &MechLabView| {
            let view = view.clone();
            move |context: &egui::Context| {
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new(LAB_STEP), 3usize);
                    d.insert_temp(egui::Id::new(LAB_COSTS), false);
                });
                mechlab(context, &view, None, None, &None)
            }
        };
        let row = |i: usize| egui::Id::new(("touch-lab-engine", i));
        let mut view = lab_fixture();
        view.sink_switch = true;
        check(
            "lab engine, a design's",
            &mut on_engine(&view),
            row(0),
            &[((844.0, 252.0), Act::LabEngine(true))],
        );
        let (phone, density) = kit::DISPLAYS[0];
        let walk = |view: &MechLabView| {
            let mut page = on_engine(view);
            let mut host = kit::test_host(720.0, density);
            pass(&mut host, phone, Vec::new(), &mut page);
            pass(&mut host, phone, Vec::new(), &mut page);
            let bar = Frame::of(host.context())
                .bottom_rect(0.0, kit::BOTTOM_BAR_TOP, 0.0, 0.0)
                .top();
            let mut reached = Vec::new();
            for _ in 0..8 {
                host.push_pad_step(MenuNav::Down);
                for _ in 0..3 {
                    pass(&mut host, phone, Vec::new(), &mut page);
                }
                let Some(at) = host.context().memory(egui::Memory::focused) else {
                    continue;
                };
                // Past the last row the pad goes on to the bar.
                if !(0..6).any(|i| at == row(i) || at == row(i).with("explained")) {
                    break;
                }
                let seen = host
                    .context()
                    .data(|d| {
                        d.get_temp::<egui::Rect>(
                            egui::Id::new(SCROLL_CUE)
                                .with("touch-lab-engine")
                                .with("view"),
                        )
                    })
                    .expect("the rows' view");
                assert!(seen.bottom() <= bar, "{seen:?} under the bar at {bar}");
                let rect = host.context().read_response(at).unwrap().interact_rect;
                assert!(seen.contains_rect(rect), "{at:?} {rect:?} out of {seen:?}");
                if reached.last() != Some(&at) {
                    reached.push(at);
                }
            }
            (host, page, reached)
        };
        let (mut host, mut page, reached) = walk(&view);
        assert_eq!(reached, (0..6).map(row).collect::<Vec<_>>());
        let at = host.context().read_response(row(5)).unwrap().interact_rect;
        let mut got = Vec::new();
        for events in tap(at.center()) {
            got.extend(pass(&mut host, phone, events, &mut page).0);
        }
        assert_eq!(got, [Act::LabEndoSteel(true)]);

        // Refused: the reason in the row, the switch dark but a stop the
        // pad lands on and leaves (ADR 0034), a tap on it nothing.
        let why = "Cannot fit ferro-fibrous armour. Need 14 free slots. 9 free.";
        view.armour_refusal = Some(why.to_owned());
        let (mut host, mut page, reached) = walk(&view);
        assert_eq!(
            reached,
            [
                row(0),
                row(1),
                row(2),
                row(3),
                row(4).with("explained"),
                row(5)
            ]
        );
        let at = host.context().read_response(row(4)).unwrap().interact_rect;
        let mut got = Vec::new();
        for events in tap(at.center()) {
            got.extend(pass(&mut host, phone, events, &mut page).0);
        }
        assert!(got.is_empty(), "a refused switch answers nothing: {got:?}");
        let mut drawn = Vec::new();
        host.run(phone, |context| {
            let _ = page(context);
            drawn = texts(context);
        });
        assert!(drawn.iter().any(|(text, ..)| text == why), "the reason");

        let mut career = lab_fixture();
        let (_, _, reached) = walk(&career);
        assert_eq!(reached, [0, 1, 2].map(row), "a career's three rows");

        // A career with both kits fitted (ADR 0295): a RETURN KIT row a
        // kind, each reached by the pad above the bar, a tap the kind's
        // edit to standard.
        career.ferro_fibrous = true;
        career.endo_steel = true;
        let (mut host, mut page, reached) = walk(&career);
        assert_eq!(reached, (0..5).map(row).collect::<Vec<_>>());
        for (i, asks) in [
            (3, Act::LabFerroFibrous(false)),
            (4, Act::LabEndoSteel(false)),
        ] {
            let at = host.context().read_response(row(i)).unwrap().interact_rect;
            let mut got = Vec::new();
            for events in tap(at.center()) {
                got.extend(pass(&mut host, phone, events, &mut page).0);
            }
            assert_eq!(got, [asks]);
        }
        let mut drawn = Vec::new();
        host.run(phone, |context| {
            let _ = page(context);
            drawn = texts(context);
        });
        assert_eq!(
            drawn
                .iter()
                .filter(|(text, ..)| text == "RETURN KIT")
                .count(),
            2
        );
    }

    /// **The touch lab's section head counts reserved slots** as the
    /// desktop's does (item 62, ADR 0295): "0 / 12 free · 10 reserved",
    /// not "12 slots · 0 free" for a section they fill.
    #[test]
    fn the_touch_section_head_counts_reserved_slots() {
        let mut view = lab_fixture();
        for critical in &mut view.sections[2].criticals[2..] {
            critical.code = 9500;
            critical.label = "Ferro-fibrous armour".into();
            critical.category = LabCategory::Equipment;
            critical.reserved = true;
        }
        view.selected_section = 2;
        let page = |context: &egui::Context| {
            context.data_mut(|d| {
                d.insert_temp(egui::Id::new(LAB_STEP), 0usize);
                d.insert_temp(egui::Id::new(LAB_COSTS), false);
            });
            mechlab(context, &view, None, None, &None)
        };
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = page(context);
                drawn = texts(context);
            });
        }
        assert!(
            drawn
                .iter()
                .any(|(text, ..)| text == "0 / 12 free · 10 reserved"),
            "{:?}",
            drawn.iter().map(|(t, ..)| t).collect::<Vec<_>>()
        );
        assert!(!drawn.iter().any(|(text, ..)| text == "12 slots · 0 free"));
    }

    /// **The MechLab's GROUPS step** (tester feedback item 23): on every
    /// display each pressable lies inside the no-press edge and is 48 or
    /// more; the head has the fourth step; the pad starts on the first
    /// weapon's own group and reaches every stop; a tap on a mode answers
    /// the other mode for that group, a tap on a weapon's cell that group,
    /// and a tap on the group it is already in nothing. Under one toggle
    /// for the whole Mech the head says where the modes apply; a co-op lab
    /// offers them too and says they go to the commander (item 32); with
    /// the lab's edits refused the cells answer nothing.
    #[test]
    fn the_labs_groups_step_sets_groups_and_modes() {
        use mercs_shell::shell::{LabFireModes, LabWeaponLine};
        let mut view = lab_fixture();
        view.weapons = [
            ("Medium Laser #1", 0),
            ("Medium Laser #2", 1),
            ("LRM 10 #1", 0),
        ]
        .into_iter()
        .enumerate()
        .map(|(index, (label, group))| LabWeaponLine {
            index,
            label: label.to_owned(),
            damaged: false,
            technology: Some("Inner Sphere"),
            category: if index == 2 {
                LabCategory::Missile
            } else {
                LabCategory::Energy
            },
            group,
            groups: 1 << group,
        })
        .collect();
        view.group_fire = [false, true, false, false, false];
        let on_groups = |view: &MechLabView, coop: Option<Option<i32>>| {
            let view = view.clone();
            move |context: &egui::Context| {
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new(LAB_STEP), 4usize);
                    d.insert_temp(egui::Id::new(LAB_COSTS), false);
                });
                mechlab(context, &view, None, coop, &None)
            }
        };
        // The cells' columns end at the list's right edge, 72 wide and 8
        // apart: G1 at 536, G5 at 856. Rows of 56 from 160: the modes,
        // then a weapon each.
        check(
            "lab groups",
            &mut on_groups(&view, None),
            egui::Id::new(("touch-lab-group", 0usize, 0usize)),
            &[
                ((572.0, 188.0), Act::LabGroupFire(0, true)),
                ((652.0, 188.0), Act::LabGroupFire(1, false)),
                ((892.0, 244.0), Act::LabWeaponGroup(0, 4)),
                ((572.0, 300.0), Act::LabWeaponGroup(1, 0)),
                ((428.0, 128.0), Act::LabStep(4)),
                ((300.0, 128.0), Act::LabStep(3)),
                ((850.0, 396.0), Act::LabAccept),
            ],
        );
        // **A weapon in several groups or none** (item 29): each cell a
        // toggle of the weapon's set, a lit one too.
        let mut shared = view.clone();
        shared.shared_groups = true;
        check(
            "lab groups, shared",
            &mut on_groups(&shared, None),
            egui::Id::new(("touch-lab-group", 0usize, 0usize)),
            &[
                ((892.0, 244.0), Act::LabWeaponGroups(0, 0b1_0001)),
                ((572.0, 244.0), Act::LabWeaponGroups(0, 0)),
                ((572.0, 300.0), Act::LabWeaponGroups(1, 0b11)),
            ],
        );
        let (phone, density) = kit::DISPLAYS[0];
        let said = |drawn: &[(String, f32, String, egui::Rect)], words: &str| {
            drawn.iter().any(|(text, ..)| text.contains(words))
        };
        let drawn_of = |page: &mut dyn FnMut(&egui::Context) -> Option<Act>| {
            let mut host = kit::test_host(720.0, density);
            let mut drawn = Vec::new();
            for _ in 0..2 {
                host.run(phone, |context| {
                    let _ = page(context);
                    drawn = texts(context);
                });
            }
            drawn
        };
        let tapped = |page: &mut dyn FnMut(&egui::Context) -> Option<Act>, x: f32, y: f32| {
            let mut host = kit::test_host(720.0, density);
            pass(&mut host, phone, Vec::new(), page);
            pass(&mut host, phone, Vec::new(), page);
            let at = Frame::of(host.context()).at(x, y);
            let mut got = Vec::new();
            for events in tap(at) {
                got.extend(pass(&mut host, phone, events, page).0);
            }
            got
        };
        let drawn = drawn_of(&mut on_groups(&view, None));
        for words in [
            "GROUPS",
            "FIRE MODE",
            "CHAIN",
            "GROUP",
            "Medium Laser #1",
            "group 1 · 2 weapons in it",
            "group 2 · 1 weapon in it",
            "group keys 1 to 5 fire their group",
        ] {
            assert!(said(&drawn, words), "{words} on the GROUPS step");
        }
        // The group a weapon is already in answers nothing.
        assert_eq!(tapped(&mut on_groups(&view, None), 572.0, 244.0), []);

        // One toggle for the whole Mech: the modes stay, the head says
        // where they apply.
        let mut classic = view.clone();
        classic.fire_modes = LabFireModes::OneToggle;
        let drawn = drawn_of(&mut on_groups(&classic, None));
        assert!(said(&drawn, "modes apply under Enhanced weapon groups"));
        assert_eq!(
            tapped(&mut on_groups(&classic, None), 572.0, 188.0),
            [Act::LabGroupFire(0, true)]
        );

        // A co-op lab offers the modes too (item 32): the mode row as in
        // any lab, a tap answering the other mode, and the head says they
        // go to the commander.
        let mut coop = view.clone();
        coop.fire_modes = LabFireModes::CoOp;
        let drawn = drawn_of(&mut on_groups(&coop, Some(None)));
        assert!(said(&drawn, "FIRE MODE"), "the modes are offered");
        assert!(said(&drawn, "modes go to the commander"));
        assert!(said(&drawn, "Medium Laser #1"));
        // No Strip stands over a co-op player's lab: its rows stand the
        // Strip's height, less the no-press edge, higher.
        assert_eq!(
            tapped(
                &mut on_groups(&coop, Some(None)),
                652.0,
                188.0 - (kit::PAGE_TOP - kit::EDGE)
            ),
            [Act::LabGroupFire(1, false)]
        );

        // The lab's edits refused (no service here): the cells answer
        // nothing, and the head says why.
        let mut closed = view.clone();
        closed.edit_refusal = Some("Customising needs a repair bay.");
        assert_eq!(tapped(&mut on_groups(&closed, None), 892.0, 244.0), []);
        assert_eq!(tapped(&mut on_groups(&closed, None), 572.0, 188.0), []);
        let drawn = drawn_of(&mut on_groups(&closed, None));
        assert!(said(&drawn, "Customising needs a repair bay."));

        // The refit alone shut (a Commander's lab aboard): the groups'
        // cells answer, and GROUPS says what it says at the Starport.
        closed.groups_only = true;
        assert_eq!(
            tapped(&mut on_groups(&closed, None), 892.0, 244.0),
            [Act::LabWeaponGroup(0, 4)]
        );
        assert_eq!(
            tapped(&mut on_groups(&closed, None), 572.0, 188.0),
            [Act::LabGroupFire(0, true)]
        );
        let drawn = drawn_of(&mut on_groups(&closed, None));
        assert!(!said(&drawn, "Customising needs a repair bay."));
        // On the other steps the head says so whole, right of the steps.
        let mut host = kit::test_host(720.0, density);
        let mut line = None;
        for _ in 0..2 {
            host.run(phone, |context| {
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new(LAB_STEP), 2usize);
                    d.insert_temp(egui::Id::new(LAB_COSTS), false);
                });
                let _ = mechlab(context, &closed, None, None, &None);
                let steps = Frame::of(context).at(kit::MARGIN + 464.0, 0.0).x;
                line = texts(context)
                    .into_iter()
                    .find(|(text, ..)| text == "refit shut now · GROUPS is open")
                    .map(|(.., rect)| rect.left() > steps);
            });
        }
        assert_eq!(line, Some(true), "the head's line fits beside the steps");
        assert!(said(&drawn, "group keys 1 to 5 fire their group"));
    }

    /// [`lab_fixture`] with three weapons in their groups, so the GROUPS
    /// step has its rows.
    fn lab_fixture_armed() -> MechLabView {
        let mut view = lab_fixture();
        view.weapons = (0..3)
            .map(|index| mercs_shell::shell::LabWeaponLine {
                index,
                label: format!("Medium Laser #{}", index + 1),
                damaged: false,
                technology: Some("Inner Sphere"),
                category: LabCategory::Energy,
                group: index % 2,
                groups: 1 << (index % 2),
            })
            .collect();
        view
    }

    /// A working copy's PAINT rows, as `mechlab_screen::touch_paint` gives
    /// them.
    fn lab_paint_rows() -> mechlab_screen::TouchPaint {
        use mechlab_screen::PaintRow;
        mechlab_screen::TouchPaint {
            rows: vec![
                (PaintRow::Scheme, "COMPANY".into(), true, [true, true]),
                (PaintRow::Number, "07".into(), false, [true, true]),
                (PaintRow::Visor, "GOLD".into(), true, [true, true]),
            ],
        }
    }

    /// The working copy's line at the lab's head (`Shell::design_lab`).
    const WORKING_COPY: &str = "Working copy for YOU \u{00b7} the stock TBR00STD is kept";

    /// **The touch lab on a step** (COST DETAILS open with `costs`): a
    /// working copy's where `design` is its line (empty for none), with
    /// `paint`'s rows, a co-op player's with `coop`.
    fn lab_on(
        view: &MechLabView,
        step: usize,
        costs: bool,
        design: &str,
        paint: Option<mechlab_screen::TouchPaint>,
        coop: Option<Option<i32>>,
    ) -> impl FnMut(&egui::Context) -> Option<Act> {
        let view = view.clone();
        let design = design.to_owned();
        move |context| {
            context.data_mut(|d| {
                d.insert_temp(egui::Id::new(LAB_STEP), step);
                d.insert_temp(egui::Id::new(LAB_COSTS), costs);
                d.insert_temp(egui::Id::new(DESIGN_LAB), design.clone());
                d.insert_temp(egui::Id::new(mechlab_screen::TOUCH_PAINT), paint.clone());
            });
            mechlab(context, &view, None, coop, &None)
        }
    }

    /// The touch lab's steps for the height tests: the name, the step,
    /// whether COST DETAILS is open, the cue of the step's scroll region
    /// (by its own name, as `scroll_region` records it) and its rows'
    /// pitch. PAINT where a working copy paints, COST DETAILS where the bar
    /// offers it.
    fn lab_steps(paint: bool, costs: bool) -> Vec<(&'static str, usize, bool, egui::Id, f32)> {
        let cue = egui::Id::new(SCROLL_CUE);
        let mut steps = vec![
            (
                "LOADOUT",
                0,
                false,
                cue.with(("touch-lab-slots", 2usize)),
                kit::ROW_TWO,
            ),
            (
                "ADD EQUIPMENT",
                1,
                false,
                cue.with("touch-lab-stock"),
                kit::ROW_TWO,
            ),
            (
                "ARMOUR",
                2,
                false,
                cue.with("touch-lab-armour"),
                kit::ROW_TWO,
            ),
            (
                "ENGINE",
                3,
                false,
                cue.with("touch-lab-engine"),
                ENGINE_PITCH,
            ),
            (
                "GROUPS",
                4,
                false,
                cue.with("touch-lab-groups"),
                kit::ROW_TWO,
            ),
        ];
        if paint {
            steps.push(("PAINT", 5, false, cue.with("touch-lab-paint"), ENGINE_PITCH));
        }
        if costs {
            steps.push((
                "COST DETAILS",
                0,
                true,
                cue.with("touch-lab-costs"),
                kit::ROW_TWO,
            ));
        }
        steps
    }

    /// The frames the height tests lay the lab out on: the owner's phone
    /// and a 20:9 one at their densities, a 19.5:9 one, and 16:9 at the
    /// shell self-test's density (its stills' frame).
    const LAB_FRAMES: [((u32, u32), f64); 4] = [
        ((2772, 1272), 3.0),
        ((2400, 1080), 2.625),
        ((2340, 1080), 2.625),
        ((1920, 1080), 1.0),
    ];

    /// **Where the touch lab's content stands**, by the page's own
    /// recorded rectangles: on a screen of `size` at `density`, the union
    /// of its pressables above the bottom bar, its step's scroll region
    /// (`cue`'s view) and the words above that; the height left above it
    /// (from the Strip's foot where the shell draws the Strip, `strip`,
    /// else from the screen's top) and between it and the bar. Prints the
    /// line.
    fn lab_span(
        name: &str,
        (size, density): ((u32, u32), f64),
        strip: bool,
        cue: egui::Id,
        page: &mut dyn FnMut(&egui::Context) -> Option<Act>,
    ) -> (f32, f32) {
        let mut host = kit::test_host(720.0, density);
        pass(&mut host, size, Vec::new(), page);
        pass(&mut host, size, Vec::new(), page);
        let mut drawn = Vec::new();
        let mut pressables = Vec::new();
        host.run(size, |context| {
            pressables = kit::pressables(context);
            let _ = page(context);
            drawn = texts(context);
        });
        let context = host.context();
        let frame = Frame::of(context);
        let bar = frame.bottom_rect(0.0, kit::BOTTOM_BAR_TOP, 0.0, 0.0).top();
        let view = context
            .data(|d| d.get_temp::<egui::Rect>(cue.with("view")))
            .unwrap_or_else(|| panic!("{name} {size:?}: the step's scroll region"));
        // The words over the region count too (a title row is no
        // pressable); those inside it may lie past its fold.
        let content = pressables
            .iter()
            .map(|(_, rect)| *rect)
            .filter(|rect| rect.bottom() <= bar)
            .chain(
                drawn
                    .iter()
                    .map(|(.., rect)| *rect)
                    .filter(|rect| rect.bottom() <= view.top()),
            )
            .fold(view, |all, rect| all.union(rect));
        let from = if strip {
            frame.at(0.0, kit::TAB_ROW_BOTTOM).y
        } else {
            frame.screen.top()
        };
        let (above, below) = (content.top() - from, bar - content.bottom());
        println!(
            "lab-span\t{name}\t{}x{}\tscreen {:.1} x {:.1}\tcontent y {:.1}..{:.1}\tlist y {:.1}..{:.1}\tbar {bar:.1}\tunused above {above:.1}\tbelow {below:.1}",
            size.0,
            size.1,
            frame.screen.width(),
            frame.screen.height(),
            content.top(),
            content.bottom(),
            view.top(),
            view.bottom(),
        );
        (above, below)
    }

    /// **A working copy's touch lab uses the screen's height** (Instant
    /// Action's and multiplayer's EDIT A COPY IN MECHLAB), and so does a
    /// co-op player's: the shell draws no Strip over either, so on every
    /// frame of [`LAB_FRAMES`] no step leaves more than one of its rows
    /// unused above its content, nor between its content and the bottom
    /// bar beyond the kit's gap of 8 over the bar.
    #[test]
    fn a_working_copys_lab_uses_the_screens_height() {
        let view = lab_fixture_armed();
        let mut wide = Vec::new();
        for frame in LAB_FRAMES {
            for (lab, design, paint, coop) in [
                ("working copy", WORKING_COPY, Some(lab_paint_rows()), None),
                ("co-op", "", None, Some(Some(25_000))),
            ] {
                for (name, step, costs, cue, pitch) in lab_steps(paint.is_some(), false) {
                    let name = format!("{lab} {name}");
                    let mut page = lab_on(&view, step, costs, design, paint.clone(), coop);
                    let (above, below) = lab_span(&name, frame, false, cue, &mut page);
                    if above > pitch || below > pitch + kit::GAP {
                        wide.push(format!(
                            "{name} {:?}: {above:.1} unused above, {below:.1} below (a row {pitch})",
                            frame.0
                        ));
                    }
                }
            }
        }
        assert!(wide.is_empty(), "{wide:#?}");
    }

    /// The control: **the career's touch lab fills its page under the
    /// Strip** on the same frames, every step, COST DETAILS and the owned
    /// Mechs: no more than one of its rows unused under the Strip's foot or
    /// over the bar (beyond its gap of 8).
    #[test]
    fn the_careers_lab_fills_its_page_under_the_strip() {
        let view = lab_fixture_armed();
        let mut choosing = view.clone();
        choosing.choosing = true;
        choosing.mechs = vec![view.mechs[0].clone(); 6];
        let mut wide = Vec::new();
        for frame in LAB_FRAMES {
            let mut cases: Vec<(String, MechLabView, usize, bool, egui::Id, f32)> =
                lab_steps(false, true)
                    .into_iter()
                    .map(|(name, step, costs, cue, pitch)| {
                        (name.to_owned(), view.clone(), step, costs, cue, pitch)
                    })
                    .collect();
            cases.push((
                "OWNED MECHS".to_owned(),
                choosing.clone(),
                0,
                false,
                egui::Id::new(SCROLL_CUE).with("touch-lab-mechs"),
                kit::ROW_TWO,
            ));
            for (name, view, step, costs, cue, pitch) in cases {
                let name = format!("career {name}");
                let mut page = lab_on(&view, step, costs, "", None, None);
                let (above, below) = lab_span(&name, frame, true, cue, &mut page);
                if above > pitch || below > pitch + kit::GAP {
                    wide.push(format!(
                        "{name} {:?}: {above:.1} unused above, {below:.1} below (a row {pitch})",
                        frame.0
                    ));
                }
            }
        }
        assert!(wide.is_empty(), "{wide:#?}");
    }

    /// **A working copy's lab keeps the kit's rules where it stands**: on
    /// every display each pressable of each step lies inside the no-press
    /// edge and is 48 or more, the pad starts on the step's start and its
    /// walk reaches every stop; ADD EQUIPMENT, CANCEL, DESIGN FILE and
    /// APPLY answer a tap where they are drawn, a lane's height under the
    /// screen's top (the Strip's 104 less the no-press edge's 16).
    #[test]
    fn a_working_copys_lab_keeps_its_targets_and_the_pads_walk() {
        use mercs_shell::shell::DesignAsk;
        let view = lab_fixture_armed();
        let paint = Some(lab_paint_rows());
        let up = kit::PAGE_TOP - kit::EDGE;
        for (name, step, start, taps) in [
            (
                "working copy loadout",
                0,
                egui::Id::new(("touch-lab-section", 2usize)),
                vec![
                    ((852.0, 184.0 - up), Act::LabStep(1)),
                    ((100.0, 396.0), Act::LabDesign(DesignAsk::Cancel)),
                    ((288.0, 396.0), Act::LabDesign(DesignAsk::SaveAs)),
                    ((850.0, 396.0), Act::LabAccept),
                ],
            ),
            (
                "working copy stock",
                1,
                egui::Id::new(("touch-lab-fit", 0usize)),
                vec![((108.0, 128.0 - up), Act::LabStep(0))],
            ),
            (
                "working copy armour",
                2,
                egui::Id::new(("touch-lab-armour", 0usize, false)),
                Vec::new(),
            ),
            (
                "working copy engine",
                3,
                egui::Id::new(("touch-lab-engine", 0usize)),
                Vec::new(),
            ),
            (
                "working copy groups",
                4,
                egui::Id::new(("touch-lab-group", 0usize, 0usize)),
                vec![((300.0, 128.0 - up), Act::LabStep(3))],
            ),
            (
                "working copy paint",
                5,
                egui::Id::new(("touch-lab-paint", "SCHEME")),
                Vec::new(),
            ),
        ] {
            check(
                name,
                &mut lab_on(&view, step, false, WORKING_COPY, paint.clone(), None),
                start,
                &taps,
            );
        }
        // With no name row, the shell's notice stands in the readout's
        // place in the bar while it is up, inside the screen.
        let words =
            "Accept the MechLab work or discard it before leaving. Your edits are still here.";
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                context.data_mut(|d| {
                    d.insert_temp(egui::Id::new(LAB_STEP), 0usize);
                    d.insert_temp(egui::Id::new(LAB_COSTS), false);
                    d.insert_temp(egui::Id::new(DESIGN_LAB), WORKING_COPY.to_owned());
                });
                let _ = mechlab(context, &view, None, None, &Some(words.to_owned()));
                drawn = texts(context);
            });
        }
        let frame = Frame::of(host.context());
        let place = frame.bottom_rect(416.0, kit::BAR_BUTTON_TOP, 328.0, 48.0);
        let notice = drawn
            .iter()
            .find(|(text, ..)| text == words)
            .map(|(.., rect)| *rect)
            .expect("the notice is drawn");
        assert!(
            notice.top() >= frame.bottom_rect(0.0, kit::BOTTOM_BAR_TOP, 0.0, 0.0).top()
                && notice.bottom() <= frame.screen.bottom()
                && notice.left() >= place.left() - 0.5
                && notice.right() <= place.right() + 0.5,
            "{notice:?} in the readout's place {place:?}"
        );
        assert!(
            !drawn
                .iter()
                .any(|(text, ..)| text == "MASS" || text == "FUNDS"),
            "the readout gives way"
        );
    }

    /// **Options** (board 4): on every display each pressable lies inside
    /// the no-press edge and is at least 48 (but a row the pane's edge cuts);
    /// the pad starts on the first row, and Down walks every Gameplay row,
    /// through the scroll, on to BACK; Left or Right on a row changes the
    /// shell's setting as the desktop's switch does; GRAPHICS opens its
    /// pages and the explanation's panel; BACK answers.
    /// Repair's view: two Mechs, the second (damaged) chosen; five of its
    /// sections damaged (Right arm and Right torso queued, Left torso short
    /// of stock), the rest intact; a part missing; the queue pending.
    fn repair_fixture() -> mercs_shell::shell::RepairView {
        use mercs_shell::shell::{BulkRepair, RepairPart, RepairSection};
        const NAMES: [&str; 8] = [
            "Head",
            "Left torso",
            "Centre torso",
            "Right torso",
            "Left arm",
            "Right arm",
            "Left leg",
            "Right leg",
        ];
        let damaged = [1, 2, 3, 5, 6];
        let sections = NAMES
            .iter()
            .enumerate()
            .map(|(index, &name)| RepairSection {
                index,
                name,
                current: [10, 0, 8],
                target: [12, 0, 8],
                selected: index == 5 || index == 3,
                damaged: damaged.contains(&index),
                charge: if damaged.contains(&index) { 6_000 } else { 0 },
                short_of_stock: index == 1,
            })
            .collect();
        let quote = |repaired, charge| BulkRepair {
            repaired,
            charge,
            short: vec![("Jenner 1".into(), "Left torso: no SRM 2 in stock.".into())],
            refused: Vec::new(),
        };
        mercs_shell::shell::RepairView {
            mechs: vec![
                bay_row(BayList::Owned, 0).mech,
                bay_row(BayList::Owned, 1).mech,
            ],
            selected: 1,
            balance: 1_000_000,
            sections,
            parts: vec![RepairPart {
                section: "Left torso",
                label: "SRM 2".into(),
                source: "Store",
                charge: 8_000,
                missing: true,
                damaged: false,
            }],
            charge: 12_000,
            balance_after: 988_000,
            pending: true,
            this_mech: quote(1, 30_000),
            piloted: quote(1, 30_000),
            all: quote(1, 30_000),
            quotes: vec![BulkRepair::default(), quote(1, 30_000)],
            ..Default::default()
        }
    }

    /// **Repair** (board 3): in SECTIONS a Mech's row picks it, a damaged
    /// section's whole row toggles it in the queue (a queued one out), an
    /// intact one takes nothing and is no stop, and REPAIR THIS MECH, REPAIR
    /// PILOTED, REPAIR ALL, CLEAR QUEUE and REPAIR QUEUED SECTIONS answer;
    /// the pad starts on the chosen Mech and reaches them all. In PARTS the
    /// missing part and each one-press repair's figures and warnings are
    /// text. With no queue CLEAR QUEUE and the commit are dark and the hint
    /// says what REPAIR THIS MECH would leave, in its place.
    #[test]
    fn repair_is_the_boards() {
        use mercs_shell::shell::RepairScope;
        let view = repair_fixture();
        let mut sections = |context: &egui::Context| {
            context.data_mut(|d| d.insert_temp(egui::Id::new(REPAIR_PARTS), 0usize));
            repair(context, &view, &None)
        };
        let pressables = check(
            "repair sections",
            &mut sections,
            egui::Id::new(("touch-repair-mech", 1usize)),
            &[
                ((100.0, 133.0), Act::RepairPick(0)),
                ((400.0, 232.0), Act::RepairQueue(5, false)),
                ((700.0, 184.0), Act::RepairQueue(2, true)),
                ((848.0, 128.0), Act::RepairPress(RepairScope::Selected)),
                ((100.0, 396.0), Act::RepairPress(RepairScope::Piloted)),
                ((248.0, 396.0), Act::RepairPress(RepairScope::All)),
                ((388.0, 396.0), Act::RepairClear),
                ((850.0, 396.0), Act::RepairCommit),
            ],
        );
        // Two Mechs, two modes, REPAIR THIS MECH, five damaged sections,
        // REPAIR PILOTED, REPAIR ALL, CLEAR QUEUE, the commit.
        assert_eq!(pressables.len(), 14, "{pressables:?}");
        // HEAD is intact and not queued: no target.
        assert!(
            pressables
                .iter()
                .all(|(id, _)| *id != egui::Id::new(("touch-repair-section", 0usize)))
        );
        let mut parts_page = |context: &egui::Context| {
            context.data_mut(|d| d.insert_temp(egui::Id::new(REPAIR_PARTS), 1usize));
            repair(context, &view, &None)
        };
        let pressables = check(
            "repair parts",
            &mut parts_page,
            egui::Id::new(("touch-repair-mech", 1usize)),
            &[((848.0, 128.0), Act::RepairPress(RepairScope::Selected))],
        );
        assert_eq!(pressables.len(), 9, "{pressables:?}");
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = parts_page(context);
                drawn = texts(context);
            });
        }
        for want in [
            "SRM 2 · Left torso · MISSING · Store · 8,000",
            "REPAIR PILOTED · 30,000 · 1 Mechs · 1 not fully repaired.",
            "Jenner 1: Left torso: no SRM 2 in stock.",
            "DAMAGED · 30,000 to full · PART MISSING",
        ] {
            assert!(
                drawn.iter().any(|(text, ..)| text.contains(want)),
                "{want:?} in {drawn:?}"
            );
        }
        // No queue: CLEAR QUEUE and the commit dark, and the hint says
        // what REPAIR THIS MECH would leave.
        let idle = mercs_shell::shell::RepairView {
            pending: false,
            sections: view
                .sections
                .iter()
                .map(|s| mercs_shell::shell::RepairSection {
                    selected: false,
                    ..s.clone()
                })
                .collect(),
            ..repair_fixture()
        };
        let mut host = kit::test_host(720.0, density);
        let mut pressables = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                pressables = kit::pressables(context);
                let _ = repair(context, &idle, &None);
                drawn = texts(context);
            });
        }
        let ids: HashSet<egui::Id> = pressables.iter().map(|(id, _)| *id).collect();
        assert!(!ids.contains(&egui::Id::new("touch-repair-clear")));
        assert!(!ids.contains(&egui::Id::new("touch-repair-commit")));
        assert!(
            drawn
                .iter()
                .any(|(text, ..)| text.starts_with("Jenner 1: Left torso")),
            "the hint's warning"
        );
    }

    /// Personnel's view: the commander and R. Tanaka (chosen, seated) on
    /// the crew, one pilot for hire, two Mechs in the bay.
    fn personnel_fixture() -> mercs_shell::shell::PersonnelView {
        use mercs_shell::shell::PersonLine;
        let person = |identity: i32, name: &str, player: bool, seat: Option<&str>| PersonLine {
            records: None,
            support_selected: false,
            identity: (identity > 0).then_some(identity),
            name: name.into(),
            is_player: player,
            salary: if player { 0 } else { 4_000 },
            attributes: [-1; 8],
            assigned: seat.map(str::to_owned),
            biography: format!("{name}'s biography."),
        };
        mercs_shell::shell::PersonnelView {
            can_hire: true,
            can_release: true,
            crew: vec![
                person(1, "Commander", true, Some("COM-7S Commando, bay 1")),
                person(2, "R. Tanaka", false, Some("JR7-D Jenner, bay 2")),
            ],
            offered_crew: vec![person(0, "K. Jones", false, None)],
            mechs: vec![
                (Some(10), "COM-7S Commando".into(), Some(1)),
                (Some(11), "JR7-D Jenner".into(), Some(2)),
            ],
            selected_person: 1,
            selected_offered: Some(0),
            crew_capacity: 4,
            support_capacity: 1,
            ..Default::default()
        }
    }

    /// **Personnel** (board 3): on YOURS a family, a row, UNSEAT and VIEW
    /// ON OWNED MECH answer, the pad starts on the chosen person and
    /// reaches every stop; RELEASE asks once, its RELEASE answers and KEEP
    /// closes the ask. SEAT opens the bay's Mechs in the profile's place and
    /// a tap seats there. FOR HIRE's HIRE answers with the hall's note;
    /// COMPANY shows the insignia (none: REMOVE dark) and the records.
    #[test]
    fn personnel_is_the_boards() {
        use mercs_shell::shell::PersonnelFamily;
        let view = personnel_fixture();
        let set = |context: &egui::Context, hire: usize, seating: usize| {
            context.data_mut(|d| {
                d.insert_temp(egui::Id::new(PERSONNEL_HIRE), hire);
                d.insert_temp(egui::Id::new(PERSONNEL_SEATING), seating);
            });
        };
        let mut yours = |context: &egui::Context| {
            set(context, 0, 0);
            personnel(context, &view, None, &None)
        };
        let pressables = check(
            "personnel yours",
            &mut yours,
            egui::Id::new(("touch-person-row", true, false, 1usize)),
            &[
                (
                    (192.0, 128.0),
                    Act::PersonnelFamily(PersonnelFamily::Support),
                ),
                ((100.0, 245.0), Act::PersonPick(false, 0)),
                ((544.0, 320.0), Act::PersonUnseat),
                ((128.0, 396.0), Act::ViewOnOwnedMech),
            ],
        );
        // Three families, SEARCH, YOURS, FOR HIRE, two rows, SEAT, UNSEAT,
        // RELEASE, VIEW ON OWNED MECH.
        assert_eq!(pressables.len(), 12, "{pressables:?}");
        // RELEASE asks once: its RELEASE answers; KEEP closes the ask.
        let (phone, density) = kit::DISPLAYS[0];
        for (at, want) in [
            ((600.0, 300.0), Some(Act::PersonRelease)),
            ((300.0, 300.0), None),
        ] {
            let mut host = kit::test_host(720.0, density);
            let mut got = Vec::new();
            for point in [(860.0, 320.0), at] {
                pass(&mut host, phone, Vec::new(), &mut yours);
                let point = Frame::of(host.context()).at(point.0, point.1);
                for events in tap(point) {
                    got.extend(pass(&mut host, phone, events, &mut yours).0);
                }
            }
            assert_eq!(got, want.into_iter().collect::<Vec<_>>(), "{at:?}");
            assert_eq!(
                host.context()
                    .data(|d| d.get_temp::<usize>(egui::Id::new(PERSONNEL_RELEASE))),
                None
            );
        }
        // SEAT's list: the bay's Mechs; a tap seats.
        let mut seat = |context: &egui::Context| {
            set(context, 0, 1);
            personnel(context, &view, None, &None)
        };
        let pressables = check(
            "personnel seat",
            &mut seat,
            egui::Id::new(("touch-personnel-seat-row", 0usize)),
            &[((500.0, 308.0), Act::PersonSeat(1))],
        );
        // Three families, SEARCH, YOURS, FOR HIRE, two rows, CANCEL, two
        // Mechs, VIEW ON OWNED MECH.
        assert_eq!(pressables.len(), 12, "{pressables:?}");
        // FOR HIRE: the hall's person, HIRE, the hall's note.
        let mut hire = |context: &egui::Context| {
            set(context, 1, 0);
            personnel(context, &view, None, &None)
        };
        let pressables = check(
            "personnel hire",
            &mut hire,
            egui::Id::new(("touch-person-row", true, true, 0usize)),
            &[((860.0, 396.0), Act::PersonHire)],
        );
        assert_eq!(pressables.len(), 9, "{pressables:?}");
        let mut host = kit::test_host(720.0, density);
        let mut drawn = Vec::new();
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = hire(context);
                drawn = texts(context);
            });
        }
        for want in ["No signing fee.", "K. Jones's biography."] {
            assert!(
                drawn.iter().any(|(text, ..)| text.contains(want)),
                "{want:?}"
            );
        }
        // COMPANY: no insignia, REMOVE dark; the records.
        let company = mercs_shell::shell::PersonnelView {
            family: PersonnelFamily::Company,
            ..personnel_fixture()
        };
        let records = mercs_campaign::records::CareerRecords {
            from_founding: true,
            missions_flown: 3,
            ..Default::default()
        };
        let mut company_page = |context: &egui::Context| {
            set(context, 0, 0);
            personnel(context, &company, Some(&records), &None)
        };
        let pressables = check(
            "personnel company",
            &mut company_page,
            egui::Id::new(("touch-personnel-family", "COMPANY")),
            &[(
                (192.0, 128.0),
                Act::PersonnelFamily(PersonnelFamily::Support),
            )],
        );
        assert_eq!(pressables.len(), 4, "{pressables:?}");
        let mut host = kit::test_host(720.0, density);
        for _ in 0..2 {
            host.run(phone, |context| {
                let _ = company_page(context);
                drawn = texts(context);
            });
        }
        for want in ["No custom insignia.", "Missions flown 3"] {
            assert!(
                drawn.iter().any(|(text, ..)| text.contains(want)),
                "{want:?}"
            );
        }
    }

    /// The commander's co-op page: the commander, Raven (a player, ready)
    /// and Vance (the career's AI pilot) in the lance; Holt waiting; Raven
    /// asking for the Locust; two Mechs in the bay; a line of chat.
    fn coop_fixture() -> mercs_coop::page::CommanderPage {
        use mercs_coop::page::{LanceRow, RequestRow};
        use mercs_net::coop::{BayRow, RosterRow};
        let row = |name: &str, commander, player, key: Option<u8>, mech: &str| LanceRow {
            row: RosterRow {
                crew: 1,
                name: name.into(),
                commander,
                player,
                connected: true,
                ready: player,
                mech: Some((7, mech.into())),
                loan: false,
                allowance_left: None,
            },
            note: None,
            key: key.map(|k| [k; 32]),
            allowance: key.map(|_| mercs_campaign::coop::Allowance::Limit(50_000)),
            spent: 0,
        };
        mercs_coop::page::CommanderPage {
            aerotech: None,
            address: "127.0.0.1:47200".parse().unwrap(),
            waiting: vec![mercs_coop::lobby::Admission {
                key: [3; 32],
                name: "Holt".into(),
            }],
            lance: vec![
                row("Kestrel", true, true, None, "COM-7S Commando"),
                row("Raven", false, true, Some(2), "JR7-D Jenner"),
                row("Vance", false, false, None, "LCT-1V Locust"),
            ],
            requests: vec![RequestRow {
                key: [2; 32],
                name: "Raven".into(),
                mech: 9,
                designation: "Locust".into(),
            }],
            bay: vec![
                BayRow {
                    mech: 8,
                    designation: "COM-7S Commando".into(),
                    crewed_by: "Kestrel".into(),
                },
                BayRow {
                    mech: 9,
                    designation: "LCT-1V Locust".into(),
                    crewed_by: String::new(),
                },
            ],
            chat: vec![("Raven".into(), "Ready when you are.".into())],
            contract: None,
            in_flight: false,
            all_ready: true,
        }
    }

    /// **Co-op (host)** (board 3): ASSIGN MECH, ADMIT, TURN AWAY, GRANT,
    /// IGNORE, SEND and the ALLOWANCE stepper answer; the pad starts on the
    /// first ASSIGN MECH and reaches every stop; STOP asks once (its STOP
    /// answers); ASSIGN MECH's list offers the bay's free Mech, the taken one
    /// dark; not hosting, HOST CO-OP and LIST ON THE INTERNET answer.
    #[test]
    fn coop_hosting_is_the_boards() {
        use mercs_campaign::coop::Allowance;
        let page_view = coop_fixture();
        let state = CoopHostState {
            lobby: true,
            join_at: vec!["192.168.7.32:47200".into()],
            ..Default::default()
        };
        let raven = [2u8; 32];
        let mut hosting = |context: &egui::Context| coop(context, Some(&page_view), &state, &None);
        let pressables = check(
            "co-op hosting",
            &mut hosting,
            egui::Id::new(("touch-coop-assign", raven)),
            &[
                ((330.0, 196.0 + 25.0), Act::CoopAssigning(Some(raven))),
                ((470.0, 200.0), Act::CoopAdmit([3; 32])),
                ((600.0, 200.0), Act::CoopTurnAway([3; 32])),
                ((470.0, 286.0), Act::CoopAssign(raven, 9)),
                ((600.0, 286.0), Act::CoopIgnore(raven)),
                ((912.0, 396.0), Act::CoopAllowance(raven, true)),
                ((760.0, 396.0), Act::CoopAllowance(raven, false)),
            ],
        );
        // Raven's row, ASSIGN MECH, the stepper's stop and its two buttons,
        // ADMIT, TURN AWAY, GRANT, IGNORE, SAY, SEND, STOP.
        assert_eq!(pressables.len(), 12, "{pressables:?}");
        let _ = Allowance::Unlimited;
        // STOP asks once; its STOP answers.
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let mut got = Vec::new();
        for point in [(84.0, 396.0), (600.0, 300.0)] {
            pass(&mut host, phone, Vec::new(), &mut hosting);
            let point = Frame::of(host.context()).at(point.0, point.1);
            for events in tap(point) {
                got.extend(pass(&mut host, phone, events, &mut hosting).0);
            }
        }
        assert_eq!(got, [Act::CoopStop]);
        // ASSIGN MECH's list: the free Locust, the Commando dark; CLOSE.
        let assigning = CoopHostState {
            assigning: Some(raven),
            ..state.clone()
        };
        let mut list = |context: &egui::Context| coop(context, Some(&page_view), &assigning, &None);
        let pressables = check(
            "co-op assign",
            &mut list,
            egui::Id::new(("touch-coop-bay-row", 9)),
            &[
                ((200.0, 146.0 + 50.0 + 24.0), Act::CoopAssign(raven, 9)),
                ((888.0, 396.0), Act::CoopAssigning(None)),
            ],
        );
        assert!(
            pressables
                .iter()
                .all(|(id, _)| *id != egui::Id::new(("touch-coop-bay-row", 8)))
        );
        // Not hosting: HOST CO-OP and LIST ON THE INTERNET.
        let idle = CoopHostState {
            lobby: false,
            ..state.clone()
        };
        let mut not_hosting = |context: &egui::Context| coop(context, None, &idle, &None);
        check(
            "co-op not hosting",
            &mut not_hosting,
            egui::Id::new("touch-coop-password"),
            &[
                ((850.0, 396.0), Act::CoopHost),
                ((620.0, 240.0), Act::CoopListOnline),
                ((240.0, 280.0), Act::CoopListen),
            ],
        );
    }

    /// **A lobby on every address never says `0.0.0.0`**: the hosting
    /// page names the addresses a friend joins at.
    #[test]
    fn coop_hosting_never_says_the_wildcard() {
        let mut page_view = coop_fixture();
        page_view.address = "0.0.0.0:47100".parse().unwrap();
        let shown = |state: &CoopHostState, hosting: bool| {
            let (size, density) = kit::DISPLAYS[0];
            let mut host = kit::test_host(720.0, density);
            let mut drawn = Vec::new();
            for _ in 0..2 {
                host.run(size, |context| {
                    let _ = coop(context, hosting.then_some(&page_view), state, &None);
                    drawn = texts(context);
                });
            }
            drawn
                .into_iter()
                .map(|(text, ..)| text)
                .collect::<Vec<String>>()
        };
        // None found: no address said, and not the wildcard.
        let state = CoopHostState {
            lobby: true,
            ..Default::default()
        };
        let drawn = shown(&state, true);
        assert!(
            !drawn.iter().any(|t| t.contains("0.0.0.0")),
            "the wildcard is no address to give a friend: {drawn:?}"
        );
        // Two found: the first in the status, the second beside it.
        let state = CoopHostState {
            lobby: true,
            join_at: vec!["192.168.7.32:47100".into(), "25.4.5.6:47100".into()],
            ..Default::default()
        };
        let drawn = shown(&state, true);
        assert!(
            drawn
                .iter()
                .any(|t| t.starts_with("HOSTING · 192.168.7.32:47100")),
            "{drawn:?}"
        );
        assert!(
            drawn.iter().any(|t| t.contains("also at 25.4.5.6:47100")),
            "{drawn:?}"
        );
        assert!(!drawn.iter().any(|t| t.contains("0.0.0.0")), "{drawn:?}");
        // Not hosting: the pick and where a friend will join.
        let idle = CoopHostState {
            picker: crate::coop_host::Picker {
                label: "EVERY ADDRESS".into(),
                join: crate::coop_host::join_said(
                    crate::coop_host::Listen::Every,
                    &["192.168.7.32".parse().unwrap()],
                ),
                lever: false,
            },
            ..Default::default()
        };
        let drawn = shown(&idle, false);
        assert!(
            drawn.iter().any(|t| t == "LISTEN ON: EVERY ADDRESS"),
            "{drawn:?}"
        );
        assert!(
            drawn.iter().any(|t| t == "Join at 192.168.7.32:47100"),
            "{drawn:?}"
        );
        assert!(!drawn.iter().any(|t| t.contains("0.0.0.0")), "{drawn:?}");
    }

    /// **The volumes on touch**: the pad reaches each of them, and the
    /// music's rows, down the Sound page, a step on one moves it and keeps
    /// it chosen, and asks for that kind's sample once it is let go.
    #[test]
    fn the_pad_reaches_every_volume_and_moves_it() {
        use crate::sound_settings::{self as sound, Level};
        let mut shell = Shell::new(mercs_shell::saves::SaveStore::new(
            std::env::temp_dir().join(format!("volumes-{}", std::process::id())),
        ));
        super::super::menu_pages::reset_tab();
        super::super::menu_pages::show_tab(super::super::menu_pages::Tab::Sound);
        let mut page = |context: &egui::Context| {
            let view = mercs_shell::shell::OptionsView {
                ruleset: shell.ruleset,
                rules_preset: shell.ruleset.rules.preset(),
                presentation_preset: shell.ruleset.presentation.preset(),
            };
            options(context, &mut shell, &view).then_some(Act::OptionsBack)
        };
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let row = |label: &str| egui::Id::new(("touch-option-row", label));
        let focused = |host: &crate::ui::UiHost| host.context().memory(egui::Memory::focused);
        pass(&mut host, phone, Vec::new(), &mut page);
        pass(&mut host, phone, Vec::new(), &mut page);
        let mut walked = Vec::new();
        for _ in 0..80 {
            host.push_pad_step(MenuNav::Down);
            for _ in 0..3 {
                pass(&mut host, phone, Vec::new(), &mut page);
            }
            let now = focused(&host).expect("a stop");
            if walked.last() == Some(&now) {
                break;
            }
            walked.push(now);
        }
        for level in Level::ALL {
            assert!(
                walked.contains(&row(level.name())),
                "the walk reaches {level:?}"
            );
        }
        for music in [
            "Remade soundtrack",
            "Loop music without gaps",
            "Music in the menus",
        ] {
            assert!(walked.contains(&row(music)), "the walk reaches {music}");
        }
        // The interface's, which no other test's sound is of.
        let level = Level::Interface;
        let before = level.now();
        host.context()
            .memory_mut(|m| m.request_focus(row(level.name())));
        for _ in 0..3 {
            pass(&mut host, phone, Vec::new(), &mut page);
        }
        host.push_pad_step(MenuNav::Left);
        pass(&mut host, phone, Vec::new(), &mut page);
        pass(&mut host, phone, Vec::new(), &mut page);
        assert!(
            (level.now() - (before - 0.05)).abs() < 1e-4,
            "{}",
            level.now()
        );
        assert_eq!(focused(&host), Some(row(level.name())));
        assert_eq!(sound::take_sample(|_| true), Some(level));
        level.set(before).expect("kept for the run");
        super::super::menu_pages::reset_tab();
    }

    #[test]
    fn options_is_the_boards() {
        use mercs_campaign::ruleset::SoundPan;
        let saves = std::env::temp_dir().join(format!("wr9-touch4-options-{}", std::process::id()));
        let shell = std::cell::RefCell::new(Shell::new(mercs_shell::saves::SaveStore::new(
            saves.clone(),
        )));
        super::super::menu_pages::reset_tab();
        let mut page = |context: &egui::Context| {
            let mut shell = shell.borrow_mut();
            let view = mercs_shell::shell::OptionsView {
                ruleset: shell.ruleset,
                rules_preset: shell.ruleset.rules.preset(),
                presentation_preset: shell.ruleset.presentation.preset(),
            };
            options(context, &mut shell, &view).then_some(Act::OptionsBack)
        };
        for (size, density) in kit::DISPLAYS {
            let mut host = kit::test_host(720.0, density);
            pass(&mut host, size, Vec::new(), &mut page);
            let (_, pressables, nopress) = pass(&mut host, size, Vec::new(), &mut page);
            let frame = Frame::of(host.context());
            let (top, bottom) = (
                frame.at(0.0, OPTION_SUBTAB_TOP).y,
                frame.at(0.0, OPTION_ROWS_BOTTOM + frame.extra()).y,
            );
            assert!(pressables.len() > 8, "{size:?} {pressables:?}");
            for (id, rect) in &pressables {
                assert!(nopress.contains_rect(*rect), "{size:?}: {id:?} {rect:?}");
                let cut = (rect.top() - top).abs() < 0.5 || (rect.bottom() - bottom).abs() < 0.5;
                assert!(
                    cut || rect.width().min(rect.height()) >= 47.9,
                    "{size:?}: {id:?} {rect:?} under the smallest target"
                );
            }
        }
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let row = |label: &str| egui::Id::new(("touch-option-row", label));
        pass(&mut host, phone, Vec::new(), &mut page);
        pass(&mut host, phone, Vec::new(), &mut page);
        host.push_pad_step(MenuNav::Down);
        pass(&mut host, phone, Vec::new(), &mut page);
        let focused = |host: &crate::ui::UiHost| host.context().memory(egui::Memory::focused);
        assert_eq!(focused(&host), Some(row("Preset")), "the pad's start");
        let mut walked = vec![row("Preset")];
        // Three passes a step: the newly focused row asks its scroll to
        // show it (the next pass moves it), and the host's step reads the
        // controls of the pass before the last (`pad_target`), the rows'
        // places after the move.
        for _ in 0..60 {
            host.push_pad_step(MenuNav::Down);
            for _ in 0..3 {
                pass(&mut host, phone, Vec::new(), &mut page);
            }
            let now = focused(&host).expect("a stop");
            if walked.last() == Some(&now) {
                break;
            }
            walked.push(now);
        }
        let pan = row("Soft stereo panning");
        for id in [
            row("Difficulty"),
            row("Armour and structure multiplier (Custom)"),
            row("Aircraft pass safely overhead"),
            pan,
        ] {
            assert!(walked.contains(&id), "the walk reaches {id:?}: {walked:?}");
        }
        assert!(
            walked.contains(&egui::Id::new("touch-options-report")),
            "the walk reaches REPORT A PROBLEM: {walked:?}"
        );
        assert_eq!(walked.last(), Some(&egui::Id::new("touch-bottom-back")));
        // Left or Right on the sound's row sets it, as the desktop's switch.
        let soft = shell.borrow().ruleset.rules.sound_pan == SoundPan::Soft;
        host.context().memory_mut(|m| m.request_focus(pan));
        for _ in 0..3 {
            pass(&mut host, phone, Vec::new(), &mut page);
        }
        host.push_pad_step(if soft { MenuNav::Left } else { MenuNav::Right });
        pass(&mut host, phone, Vec::new(), &mut page);
        assert_eq!(
            shell.borrow().ruleset.rules.sound_pan == SoundPan::Soft,
            !soft,
            "the row's step sets the shell's setting"
        );
        assert_eq!(focused(&host), Some(pan), "a step on a row keeps it");
        // GRAPHICS: its six pages and the panel's words.
        host.context().memory_mut(|m| m.surrender_focus(pan));
        let graphics = Frame::of(host.context()).at(24.0 + 136.0 + 8.0 + 160.0 + 8.0 + 64.0, 40.0);
        for events in tap(graphics) {
            pass(&mut host, phone, events, &mut page);
        }
        assert_eq!(
            super::super::menu_pages::open_tab(),
            super::super::menu_pages::Tab::Graphics
        );
        let (_, pressables, _) = pass(&mut host, phone, Vec::new(), &mut page);
        let ids: HashSet<egui::Id> = pressables.iter().map(|(id, _)| *id).collect();
        for name in ["DISPLAY", "QUALITY", "COCKPIT", "HUD", "VR", "ADVANCED"] {
            assert!(
                ids.contains(&egui::Id::new(("touch-options-page", name))),
                "{name}"
            );
        }
        let explained = host
            .context()
            .data(|d| d.get_temp::<(String, String)>(egui::Id::new(OPTION_EXPLAIN)));
        assert!(explained.is_some_and(|(title, words)| title == "DISPLAY" && !words.is_empty()));
        // BACK answers.
        let mut got = Vec::new();
        for events in tap(Frame::of(host.context()).at(84.0, 396.0)) {
            got.extend(pass(&mut host, phone, events, &mut page).0);
        }
        assert_eq!(got, [Act::OptionsBack]);
        super::super::menu_pages::reset_tab();
        let _ = std::fs::remove_dir_all(saves);
    }

    /// **Board 4's Controls** (decision 8): on each display every pressable
    /// of SETTINGS, BUTTONS and FLIGHT DEVICES inside the no-press edge and
    /// 48 or more (a row cut by its scroll's edge aside); the pad's Down
    /// walk of each from its start reaches its rows and leaves by BACK;
    /// SETTINGS' steps, typed figure (the keys opened on their figures) and
    /// switch set the page's settings; BUTTONS' row starts the wait, CANCEL
    /// gives it up, CLEAR and RESET TO DEFAULTS act; a device row picks it.
    #[test]
    #[allow(clippy::too_many_lines)]
    fn controls_is_the_boards() {
        use crate::controls_page::View;
        use crate::devices::profiles::Profile;
        use crate::devices::{DeviceKind, DeviceSnapshot, Hat};
        use crate::pad_bindings::PadAction;
        let saves =
            std::env::temp_dir().join(format!("wr11-touch9-controls-{}", std::process::id()));
        let shell = std::cell::RefCell::new(Shell::new(mercs_shell::saves::SaveStore::new(
            saves.clone(),
        )));
        super::super::menu_pages::reset_tab();
        // A home of the test's own: the page reads no player's file.
        crate::controls_page::with(|page| page.flight.home = Some(saves.clone()));
        super::super::menu_pages::choose_tab(super::super::menu_pages::Tab::Controls);
        let mut page = |context: &egui::Context| {
            let mut shell = shell.borrow_mut();
            let view = mercs_shell::shell::OptionsView {
                ruleset: shell.ruleset,
                rules_preset: shell.ruleset.rules.preset(),
                presentation_preset: shell.ruleset.presentation.preset(),
            };
            options(context, &mut shell, &view).then_some(Act::OptionsBack)
        };
        let stick = |identity: &str, axes: usize, buttons: usize| DeviceSnapshot {
            identity: identity.to_owned(),
            name: "vJoy Device".to_owned(),
            kind: DeviceKind::Unknown,
            vendor: None,
            product: None,
            axes: vec![0.0; axes],
            buttons: vec![false; buttons],
            hats: vec![Hat::Centre],
        };
        let row = |label: &str| egui::Id::new(("touch-option-row", label));
        let back = egui::Id::new("touch-bottom-back");
        let focused = |host: &crate::ui::UiHost| host.context().memory(egui::Memory::focused);
        // The three sub-pages, each set up as a press of its segment would.
        let show = |sub: usize, devices: bool| {
            crate::controls_page::with(|page| {
                let view = if devices {
                    View::FlightDevices
                } else {
                    View::Controller
                };
                if page.flight.view != view {
                    super::super::devices_page::show_view(page, view);
                }
            });
            sub
        };
        crate::controls_page::with(|page| {
            let one = stick("a", 4, 12);
            page.take_devices(vec![one.clone(), stick("b", 3, 1)]);
            page.controls.bindings = Profile::ClassicSideWinder.bindings(&one);
            page.flight.selected = Some("a".to_owned());
            page.flight.row = page
                .controls
                .bindings
                .iter()
                .position(crate::devices::bindings::Binding::is_lever);
        });
        for (sub, devices) in [(0usize, false), (1, false), (0, true)] {
            let sub = show(sub, devices);
            for (size, density) in kit::DISPLAYS {
                let mut host = kit::test_host(720.0, density);
                host.context()
                    .data_mut(|d| d.insert_temp(egui::Id::new(CONTROLS_SUB), sub));
                pass(&mut host, size, Vec::new(), &mut page);
                let (_, pressables, nopress) = pass(&mut host, size, Vec::new(), &mut page);
                let frame = Frame::of(host.context());
                let (top, bottom) = (
                    frame.at(0.0, CONTROLS_TOP).y,
                    frame.at(0.0, OPTION_ROWS_BOTTOM + frame.extra()).y,
                );
                assert!(pressables.len() > 8, "{sub} {devices} {size:?}");
                for (id, rect) in &pressables {
                    assert!(
                        nopress.contains_rect(*rect),
                        "{sub} {devices} {size:?}: {id:?} {rect:?}"
                    );
                    let cut =
                        (rect.top() - top).abs() < 0.5 || (rect.bottom() - bottom).abs() < 0.5;
                    assert!(
                        cut || rect.width().min(rect.height()) >= 47.9,
                        "{sub} {devices} {size:?}: {id:?} {rect:?} under the smallest target"
                    );
                }
            }
        }
        // The pad's Down walk of a sub-page from its start, three passes a
        // step (as Options' own test).
        let walk = |host: &mut crate::ui::UiHost,
                    page: &mut dyn FnMut(&egui::Context) -> Option<Act>|
         -> Vec<egui::Id> {
            let (phone, _) = kit::DISPLAYS[0];
            host.context().memory_mut(|m| {
                if let Some(id) = m.focused() {
                    m.surrender_focus(id);
                }
            });
            pass(host, phone, Vec::new(), page);
            pass(host, phone, Vec::new(), page);
            host.push_pad_step(MenuNav::Down);
            pass(host, phone, Vec::new(), page);
            let mut walked = vec![focused(host).expect("the start")];
            for _ in 0..90 {
                host.push_pad_step(MenuNav::Down);
                for _ in 0..3 {
                    pass(host, phone, Vec::new(), page);
                }
                let now = focused(host).expect("a stop");
                if walked.last() == Some(&now) {
                    break;
                }
                walked.push(now);
            }
            walked
        };
        let (phone, density) = kit::DISPLAYS[0];
        let mut host = kit::test_host(720.0, density);
        let tap_at = |host: &mut crate::ui::UiHost,
                      page: &mut dyn FnMut(&egui::Context) -> Option<Act>,
                      at: egui::Pos2| {
            for events in tap(at) {
                pass(host, phone, events, page);
            }
        };
        // SETTINGS.
        show(0, false);
        host.context()
            .data_mut(|d| d.insert_temp(egui::Id::new(CONTROLS_SUB), 0usize));
        let walked = walk(&mut host, &mut page);
        assert_eq!(
            walked[0],
            row("Aim sensitivity, left and right"),
            "SETTINGS' start"
        );
        for id in [
            row("Rumble (nought is off)"),
            row("Swap the sticks (aim on the left)"),
            row(
                "Head tracking: OpenTrack's \"UDP over network\" output (from the next flight; Insert recentres)",
            ),
            egui::Id::new("touch-controls-address"),
            egui::Id::new("touch-controls-apply"),
        ] {
            assert!(
                walked.contains(&id),
                "SETTINGS' walk reaches {id:?}: {walked:?}"
            );
        }
        assert_eq!(walked.last(), Some(&back), "SETTINGS' walk leaves by BACK");
        // Right on a row steps its value, and the step is the setting.
        let rumble = crate::controls_page::with(|p| p.controls.settings.rumble);
        let rumble_row = row("Rumble (nought is off)");
        host.context().memory_mut(|m| m.request_focus(rumble_row));
        for _ in 0..3 {
            pass(&mut host, phone, Vec::new(), &mut page);
        }
        host.push_pad_step(if rumble < 0.5 {
            MenuNav::Right
        } else {
            MenuNav::Left
        });
        pass(&mut host, phone, Vec::new(), &mut page);
        let stepped = crate::controls_page::with(|p| p.controls.settings.rumble);
        assert!((stepped - rumble).abs() > 0.04, "{rumble} to {stepped}");
        assert_eq!(focused(&host), Some(rumble_row), "a step keeps the row");
        host.context().memory_mut(|m| m.surrender_focus(rumble_row));
        // A tap on the value types it: the keys open on their figures, the
        // figure typed is the setting; one that does not read is refused.
        let tilt = "Aim sensitivity, up and down";
        // Its row in sight first (the rumble's step scrolled past it).
        host.context().memory_mut(|m| m.request_focus(row(tilt)));
        for _ in 0..3 {
            pass(&mut host, phone, Vec::new(), &mut page);
        }
        host.context().memory_mut(|m| m.surrender_focus(row(tilt)));
        let mut value_at = None;
        for _ in 0..2 {
            let (_, pressables, _) = pass(&mut host, phone, Vec::new(), &mut page);
            value_at = pressables
                .iter()
                .find(|(id, _)| *id == egui::Id::new((CONTROLS_TYPING, tilt)).with("value"))
                .map(|(_, rect)| rect.center());
        }
        let value_at = value_at.expect("the value takes a tap");
        tap_at(&mut host, &mut page, value_at);
        assert!(crate::osk::is_open(host.context()), "the keys open");
        let mut keys = crate::osk::Keyboard::default();
        host.run(phone, |context| {
            let _ = page(context);
            let _ = keys.show_touch(context, false);
        });
        assert_eq!(keys.layer(), crate::osk::Layer::Symbols, "on their figures");
        let mut events = vec![
            egui::Event::Key {
                key: egui::Key::Backspace,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::default(),
            };
            8
        ];
        events.push(egui::Event::Text("1.5".to_owned()));
        pass(&mut host, phone, events, &mut page);
        crate::osk::close(host.context());
        let field = egui::Id::new((CONTROLS_TYPING, tilt)).with("field");
        host.context().memory_mut(|m| m.surrender_focus(field));
        pass(&mut host, phone, Vec::new(), &mut page);
        pass(&mut host, phone, Vec::new(), &mut page);
        let typed = crate::controls_page::with(|p| p.controls.settings.tilt_sensitivity);
        assert!((typed - 1.5).abs() < 1e-4, "typed {typed}");
        // A switch row flips by the pad's Right or Left on it.
        let swap = crate::controls_page::with(|p| p.controls.settings.swap_sticks);
        let swap_row = row("Swap the sticks (aim on the left)");
        host.context().memory_mut(|m| m.request_focus(swap_row));
        for _ in 0..3 {
            pass(&mut host, phone, Vec::new(), &mut page);
        }
        host.push_pad_step(if swap { MenuNav::Left } else { MenuNav::Right });
        pass(&mut host, phone, Vec::new(), &mut page);
        assert_eq!(
            crate::controls_page::with(|p| p.controls.settings.swap_sticks),
            !swap
        );
        host.context().memory_mut(|m| m.surrender_focus(swap_row));
        // BUTTONS: its segment, a row starts the wait, CANCEL gives it up,
        // CLEAR unbinds, RESET TO DEFAULTS binds it again.
        let frame = Frame::of(host.context());
        tap_at(
            &mut host,
            &mut page,
            frame.at(24.0 + 152.0 + 8.0 + 168.0 + 16.0 + 120.0 + 8.0 + 56.0, 96.0),
        );
        assert!(controls_buttons(host.context()), "BUTTONS shown");
        let walked = walk(&mut host, &mut page);
        let first = egui::Id::new(("touch-controls-action", PadAction::ALL[0].label()));
        assert_eq!(walked[0], first, "BUTTONS' start");
        let last = egui::Id::new((
            "touch-controls-action",
            PadAction::ALL[PadAction::ALL.len() - 1].label(),
        ));
        assert!(
            walked.contains(&last),
            "BUTTONS' walk reaches the last action: {walked:?}"
        );
        let reset = egui::Id::new("touch-controls-reset");
        assert!(
            walked.last() == Some(&back) || walked.last() == Some(&reset),
            "BUTTONS' walk leaves by the bar: {walked:?}"
        );
        host.context().memory_mut(|m| m.request_focus(first));
        for _ in 0..3 {
            pass(&mut host, phone, Vec::new(), &mut page);
        }
        host.push_pad_step(MenuNav::Right);
        pass(&mut host, phone, Vec::new(), &mut page);
        assert_eq!(
            focused(&host),
            Some(first.with("clear")),
            "Right reaches CLEAR"
        );
        host.context()
            .memory_mut(|m| m.surrender_focus(first.with("clear")));
        for _ in 0..3 {
            pass(&mut host, phone, Vec::new(), &mut page);
        }
        let first_at = host
            .context()
            .read_response(first)
            .map(|r| r.rect.left_center())
            .expect("the first row");
        tap_at(&mut host, &mut page, first_at + egui::vec2(40.0, 0.0));
        assert_eq!(
            crate::controls_page::with(|p| p.capturing),
            Some(PadAction::ALL[0])
        );
        let cancel = host
            .context()
            .read_response(egui::Id::new("touch-controls-cancel"))
            .map(|r| r.rect.center())
            .expect("CANCEL while waiting");
        tap_at(&mut host, &mut page, cancel);
        assert_eq!(crate::controls_page::with(|p| p.capturing), None);
        assert!(crate::controls_page::with(|p| p
            .binding_text(PadAction::ALL[0])
            .is_some()));
        let clear = host
            .context()
            .read_response(first.with("clear"))
            .map(|r| r.rect.center())
            .expect("CLEAR");
        tap_at(&mut host, &mut page, clear);
        assert!(
            crate::controls_page::with(|p| p.binding_text(PadAction::ALL[0]).is_none()),
            "CLEAR unbinds"
        );
        let reset = host
            .context()
            .read_response(reset)
            .map(|r| r.rect.center())
            .expect("RESET TO DEFAULTS");
        tap_at(&mut host, &mut page, reset);
        assert!(
            crate::controls_page::with(|p| p.binding_text(PadAction::ALL[0]).is_some()),
            "RESET binds again"
        );
        // FLIGHT DEVICES: its segment; the walk from the first device; a
        // device row picks it.
        tap_at(
            &mut host,
            &mut page,
            frame.at(24.0 + 152.0 + 8.0 + 84.0, 96.0),
        );
        assert_eq!(
            crate::controls_page::with(|p| p.flight.view),
            View::FlightDevices
        );
        crate::controls_page::with(|page| {
            let one = stick("a", 4, 12);
            page.take_devices(vec![one.clone(), stick("b", 3, 1)]);
            page.controls.bindings = Profile::ClassicSideWinder.bindings(&one);
            page.flight.selected = Some("a".to_owned());
            // BIND INPUT is available only after choosing an action.
            page.flight.search = "searchl".into();
            let matches = page.action_matches();
            assert_eq!(matches.len(), 1);
            page.choose_action(matches[0]);
        });
        let walked = walk(&mut host, &mut page);
        let device = |identity: &str| egui::Id::new(("touch-controls-device", identity));
        assert_eq!(walked[0], device("a"), "FLIGHT DEVICES' start");
        // Two columns side by side: the pad's walk from the start in all
        // four directions, again from each stop reached.
        let mut reached: HashSet<egui::Id> = HashSet::from([walked[0]]);
        let mut queue = vec![walked[0]];
        while let Some(from) = queue.pop() {
            for step in [MenuNav::Up, MenuNav::Down, MenuNav::Left, MenuNav::Right] {
                host.context().memory_mut(|m| m.request_focus(from));
                for _ in 0..3 {
                    pass(&mut host, phone, Vec::new(), &mut page);
                }
                host.push_pad_step(step);
                for _ in 0..3 {
                    pass(&mut host, phone, Vec::new(), &mut page);
                }
                if let Some(to) = focused(&host)
                    && reached.insert(to)
                {
                    queue.push(to);
                }
            }
        }
        let missed: Vec<&str> = [
            ("device b", device("b")),
            ("PROFILE", row("Profile")),
            ("APPLY", egui::Id::new("touch-controls-apply-profile")),
            ("PROFILE NAME", egui::Id::new("touch-controls-profile-name")),
            ("SAVE", egui::Id::new(("touch-controls-profile", "SAVE"))),
            (
                "EXPORT",
                egui::Id::new(("touch-controls-profile", "EXPORT")),
            ),
            ("MODE", row("Mode")),
            ("DEAD ZONE", row("Dead zone at idle")),
            ("CHOOSE ACTION", egui::Id::new("touch-choose")),
            ("BIND INPUT", egui::Id::new("touch-controls-bind")),
            ("BACK", back),
        ]
        .into_iter()
        .filter(|(_, id)| !reached.contains(id))
        .map(|(name, _)| name)
        .collect();
        assert!(
            missed.is_empty(),
            "the devices' walk never reaches {missed:?}"
        );
        host.context().memory_mut(|m| m.surrender_focus(back));
        host.context().memory_mut(|m| m.request_focus(device("b")));
        for _ in 0..3 {
            pass(&mut host, phone, Vec::new(), &mut page);
        }
        host.context()
            .memory_mut(|m| m.surrender_focus(device("b")));
        pass(&mut host, phone, Vec::new(), &mut page);
        let b = host
            .context()
            .read_response(device("b"))
            .map(|r| r.rect.center())
            .expect("the second device");
        tap_at(&mut host, &mut page, b);
        assert_eq!(
            crate::controls_page::with(|p| p.flight.selected.clone()),
            Some("b".to_owned())
        );
        // BACK answers.
        let mut got = Vec::new();
        for events in tap(frame.at(84.0, 396.0)) {
            got.extend(pass(&mut host, phone, events, &mut page).0);
        }
        assert_eq!(got, [Act::OptionsBack]);
        crate::controls_page::with(|page| {
            page.close();
            *page = crate::controls_page::Page::default();
        });
        super::super::menu_pages::reset_tab();
        let _ = std::fs::remove_dir_all(saves);
    }

    /// **The size census** behind `docs/design/touch-shell/touch-size-sheet.md`
    /// (lane wr10-touch5): every text each built page draws on the owner's
    /// phone (its words, size, family) and every pressable's size, written as
    /// tab-separated lines to the file `MERCS_TOUCH_CENSUS` names. Not a
    /// check: run alone, by name, with `--ignored`.
    #[test]
    #[ignore = "writes the size sheet's census"]
    fn touch_size_census() {
        use std::fmt::Write as _;
        let Ok(path) = std::env::var("MERCS_TOUCH_CENSUS") else {
            return;
        };
        let news = mercs_shell::shell::MercNetView {
            dispatches: (0..3)
                .map(|i| mercs_shell::shell::DispatchLine {
                    definition: format!("D{i}"),
                    campaign_year: 3044,
                    faction: "ComStar".into(),
                    headline: format!("Dispatch {i}"),
                    unread: i == 2,
                })
                .collect(),
            selected: 1,
            news: vec![Block::Paragraph("The news.".into())],
            unread: 1,
            ..Default::default()
        };
        let board = mercs_shell::shell::ContractsView {
            board_open: true,
            offers: vec![mercs_shell::shell::OfferLine {
                summary: None,
                refusal: None,
                index: 0,
                definition: "Garrison".into(),
                faction: "Lyran Commonwealth".into(),
                random: false,
                launchable: true,
                award_a: 450_000,
                terms: mercs_shell::shell::Terms {
                    generated: Some((450_000, false)),
                    ..Default::default()
                },
                campaign_year: 3044,
                scenario: "3".into(),
                dates: "One calendar month".into(),
            }],
            selected: Some(0),
            detail: Some(detail()),
            mission_pending: false,
            calendar: Default::default(),
        };
        let briefing_view = mercs_shell::shell::BriefingView {
            orders_page: words("The orders."),
            journal: Some(words("The journal.")),
            detail: detail(),
            can_launch: true,
            ..Default::default()
        };
        let depart = mercs_shell::shell::DepartureView {
            definition: "Training Campaign".into(),
            lance: Vec::new(),
            can_depart: true,
            calendar: Default::default(),
            terms: terms(),
        };
        let debrief_view = mercs_shell::shell::DebriefView {
            record: Some(record()),
            awards: Vec::new(),
            balance: 1_257_500,
            text: Some(mercs_shell::shell::DebriefText {
                name: "GRA3DBFS".into(),
                on_file: true,
                report: words("The report."),
                news: Some(words("The news.")),
            }),
            news_open: false,
        };
        let salvage_view = salvage_fixture();
        let notice = Some("The company needs a name.".to_owned());
        let saves = std::env::temp_dir().join(format!("wr10-touch5-census-{}", std::process::id()));
        let shell = std::cell::RefCell::new(Shell::new(mercs_shell::saves::SaveStore::new(
            saves.clone(),
        )));
        super::super::menu_pages::reset_tab();
        type Draw<'a> = Box<dyn FnMut(&egui::Context) -> Option<Act> + 'a>;
        let mut pages: Vec<(&str, Draw<'_>)> = vec![
            ("MercNet", Box::new(|c| mercnet(c, &news, &notice))),
            (
                "Contracts",
                Box::new(|c| contracts(c, &board, false, false, &None)),
            ),
            (
                "Briefing",
                Box::new(|c| briefing(c, &briefing_view, Some(1_000_000), &None)),
            ),
            (
                "Depart",
                Box::new(|c| departure(c, &depart, true, Some(1_000_000), &None)),
            ),
            ("Movie", Box::new(|c| movie(c, MovieSkip::Bridge, &[]))),
            (
                "Debrief",
                Box::new(|c| debrief(c, &debrief_view, Some(1_257_500), &notice)),
            ),
            ("Cancel contract", Box::new(|c| cancel_contract(c, &None))),
            (
                "Salvage, PARTS",
                Box::new(|c| {
                    c.data_mut(|d| d.insert_temp(egui::Id::new(SALVAGE_WRECKS), false));
                    salvage(c, &salvage_view, Some(1_257_500), &None)
                }),
            ),
            (
                "Salvage, WRECKS AND HOLD",
                Box::new(|c| {
                    c.data_mut(|d| d.insert_temp(egui::Id::new(SALVAGE_WRECKS), true));
                    salvage(c, &salvage_view, Some(1_257_500), &None)
                }),
            ),
            (
                "Leave Mech",
                Box::new(|c| {
                    c.data_mut(|d| d.insert_temp(egui::Id::new(SALVAGE_LEAVE), 0usize));
                    let act = salvage(c, &salvage_view, Some(1_257_500), &None);
                    c.data_mut(|d| d.remove::<usize>(egui::Id::new(SALVAGE_LEAVE)));
                    act
                }),
            ),
            (
                "Options, GAMEPLAY",
                Box::new(|c| {
                    let mut shell = shell.borrow_mut();
                    let view = mercs_shell::shell::OptionsView {
                        ruleset: shell.ruleset,
                        rules_preset: shell.ruleset.rules.preset(),
                        presentation_preset: shell.ruleset.presentation.preset(),
                    };
                    options(c, &mut shell, &view).then_some(Act::OptionsBack)
                }),
            ),
        ];
        let (phone, density) = kit::DISPLAYS[0];
        let mut out = String::new();
        for (name, page) in &mut pages {
            let mut host = kit::test_host(720.0, density);
            let mut drawn = Vec::new();
            let mut pressables = Vec::new();
            for _ in 0..3 {
                host.run(phone, |context| {
                    pressables = kit::pressables(context);
                    let _ = page(context);
                    drawn = texts(context);
                });
            }
            for (words, size, family, rect) in &drawn {
                let words: String = words
                    .chars()
                    .take(60)
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect();
                let _ = writeln!(
                    out,
                    "{name}\ttext\t{family}\t{size}\t{:.1}\t{:.1}\t{words}",
                    rect.left(),
                    rect.top()
                );
            }
            for (id, rect) in &pressables {
                let _ = writeln!(
                    out,
                    "{name}\ttarget\t{id:?}\t\t{:.1}\t{:.1}\t{:.1} x {:.1}",
                    rect.left(),
                    rect.top(),
                    rect.width(),
                    rect.height()
                );
            }
        }
        super::super::menu_pages::reset_tab();
        let _ = std::fs::remove_dir_all(saves);
        std::fs::write(path, out).expect("the census written");
    }
}
