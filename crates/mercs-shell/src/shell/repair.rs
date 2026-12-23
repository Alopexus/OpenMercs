use super::*;
use mercs_campaign::career::{Item, ItemClass};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairPart {
    pub section: &'static str,
    pub label: String,
    pub source: &'static str,
    pub charge: i32,
    pub missing: bool,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepairSection {
    pub index: usize,
    pub name: &'static str,
    pub current: [i32; 3],
    pub target: [i32; 3],
    pub selected: bool,
    pub damaged: bool,
    /// What repairing this section alone would charge, and whether it wants
    /// replacement stock the company does not hold. Zero and false on an
    /// intact section.
    pub charge: i32,
    pub short_of_stock: bool,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RepairView {
    pub deployed: bool,
    pub mechs: Vec<MechLine>,
    pub selected: usize,
    pub balance: i32,
    pub free: bool,
    pub sections: Vec<RepairSection>,
    pub parts: Vec<RepairPart>,
    pub charge: i32,
    pub structure_charge: i32,
    pub balance_after: i32,
    pub pending: bool,
    pub refusal: Option<String>,
    pub stock_consumed: usize,
    /// What each one-press repair would do now, quoted by running it on a
    /// copy of the career: the selected Mech, the piloted Mechs, and all.
    pub this_mech: BulkRepair,
    pub piloted: BulkRepair,
    pub all: BulkRepair,
    /// What REPAIR THIS MECH would do for each Mech in the list, by hangar
    /// index, so a row's price is the price its button charges.
    pub quotes: Vec<BulkRepair>,
}

/// Which Mechs a one-press repair takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairScope {
    /// The Mech selected in the bay.
    Selected,
    /// Every Mech with a pilot seated, the commander's included.
    Piloted,
    /// Every Mech in the hangar, the piloted ones first, so a balance that
    /// runs short is spent on the lance.
    All,
}

/// What a one-press repair did, or would do.
///
/// **Not the original's.** Its bay repairs one Mech at a time from the
/// sections queued on it; this presses the queue and the commit together, and
/// over several Mechs, through the same plan and the same atomic commit. A
/// Mech is never half-charged: each one either commits whole or is left.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BulkRepair {
    /// Mechs repaired, wholly or in part.
    pub repaired: usize,
    pub charge: i32,
    /// Mechs repaired in part, by name, with what was left and why.
    pub short: Vec<(String, String)>,
    /// Damaged Mechs left as they were, by name, with the reason.
    pub refused: Vec<(String, String)>,
}

impl BulkRepair {
    /// Whether pressing it would do anything.
    #[must_use]
    pub fn available(&self) -> bool {
        self.repaired > 0
    }
}

/// The sections a full repair of `mech` restores: those short of the
/// reference, or missing a component it carries.
fn damaged_sections(mech: &Mech, reference: &MekConfig) -> [bool; 8] {
    let current = lab::repair_levels(&mech.config);
    let targets = lab::repair_levels(reference);
    std::array::from_fn(|i| {
        current[i].iter().zip(targets[i]).any(|(c, t)| *c < t)
            || mercs_campaign::combat::section_missing(&mech.config, reference, i)
            || damaged_part_in(mech, i)
    })
}

/// Whether section `index` has a damaged part fitted (ADR 0336).
pub(super) fn damaged_part_in(mech: &Mech, index: usize) -> bool {
    mech.config.pieces.get(index).is_some_and(|piece| {
        let cells = piece.active_critical_slots();
        mech.fitted_damaged().any(|code| cells.contains(&code))
    })
}

/// Charge a committed repair to the career's records and to the pilot's.
fn record_repair(career: &mut Career, pilot: Option<(Identity, String)>, charge: i64) {
    career.records.repairs_charged = career.records.repairs_charged.saturating_add(charge);
    if let Some((id, name)) = pilot {
        let stats = career.records.pilot_mut(id, &name);
        stats.repairs_charged = stats.repairs_charged.saturating_add(charge);
    }
}

fn pilot_of(career: &Career, index: usize) -> Option<(Identity, String)> {
    let id = career.hangar.get(index)?.assigned_crew?;
    career
        .crew
        .iter()
        .find(|p| p.identity == Some(id))
        .map(|p| (id, p.name.clone()))
}

/// The hangar indices `scope` takes, in the order they are repaired.
fn scope_order(career: &Career, scope: RepairScope, selected: usize) -> Vec<usize> {
    let piloted = |i: &usize| career.hangar[*i].assigned_crew.is_some();
    let every = 0..career.hangar.len();
    match scope {
        RepairScope::Selected => every.filter(|i| *i == selected).collect(),
        RepairScope::Piloted => every.filter(piloted).collect(),
        RepairScope::All => every
            .clone()
            .filter(piloted)
            .chain(every.filter(|i| !piloted(i)))
            .collect(),
    }
}

/// A one-press repair of one Mech, planned against the career as it stands.
enum Whole {
    /// Nothing to do: intact, or nothing the plan would change.
    Nothing,
    Refused(String),
    Repair {
        reference: MekConfig,
        selection: [bool; 8],
        charge: i32,
        /// Sections left for want of stock, by name.
        left: Vec<&'static str>,
    },
}

/// At base a stock shortage skips that section. On deployment keep its
/// structure work and name the outstanding parts in both quotes.
fn plan_whole(career: &Career, index: usize, source: &impl ResourceSource) -> Whole {
    let Some(mech) = career.hangar.get(index) else {
        return Whole::Nothing;
    };
    let Some(reference) = reference(mech, source) else {
        return Whole::Refused("No repair reference is available.".into());
    };
    let mut selection = damaged_sections(mech, &reference);
    if !selection.iter().any(|s| *s) {
        return Whole::Nothing;
    }
    let mut plan = lab::repair_plan(career, mech, &reference, selection);
    let mut left = Vec::new();
    if plan.needs.iter().any(|n| n.missing) {
        for need in plan.needs.iter().filter(|n| n.missing) {
            if !left.contains(&SECTION_NAMES[need.section]) {
                left.push(SECTION_NAMES[need.section]);
            }
            if !career.deployment.is_deployed() {
                selection[need.section] = false;
            }
        }
        if !career.deployment.is_deployed() {
            plan = lab::repair_plan(career, mech, &reference, selection);
        }
    }
    if let Some(reason) = plan.refusal {
        return Whole::Refused(reason);
    }
    if !plan.pending {
        return Whole::Nothing;
    }
    Whole::Repair {
        reference,
        selection,
        charge: plan.charge,
        left,
    }
}

fn short_reason(left: &[&str], deployed: bool) -> String {
    if deployed {
        return format!(
            "{}: armour and structure only. Parts still required.",
            left.join(", ")
        );
    }
    format!("{} not repaired, no replacement stock.", left.join(", "))
}

/// What pressing REPAIR THIS MECH on the Mech at `index` would do now,
/// without doing it.
fn quote_whole(career: &Career, index: usize, source: &impl ResourceSource) -> BulkRepair {
    let name = || career.mech_name(&career.hangar[index]);
    match plan_whole(career, index, source) {
        Whole::Nothing => BulkRepair::default(),
        Whole::Refused(reason) => BulkRepair {
            refused: vec![(name(), reason)],
            ..BulkRepair::default()
        },
        Whole::Repair { charge, left, .. } => BulkRepair {
            repaired: 1,
            charge,
            short: if left.is_empty() {
                Vec::new()
            } else {
                vec![(name(), short_reason(&left, career.deployment.is_deployed()))]
            },
            refused: Vec::new(),
        },
    }
}

/// Repair every damaged section of each Mech in `order`, one atomic commit a
/// Mech, against the career as each commit leaves it: a part taken from stock
/// for one Mech is not there for the next, and neither is the money.
///
/// A Mech short of stock is repaired in every other section and named. One
/// the balance cannot cover is left and named, and the walk goes on.
fn bulk_repair(career: &mut Career, order: &[usize], source: &impl ResourceSource) -> BulkRepair {
    let mut done = BulkRepair::default();
    for &index in order {
        let name = || career.mech_name(&career.hangar[index]);
        let (reference, selection, left) = match plan_whole(career, index, source) {
            Whole::Nothing => continue,
            Whole::Refused(reason) => {
                done.refused.push((name(), reason));
                continue;
            }
            Whole::Repair {
                reference,
                selection,
                left,
                ..
            } => (reference, selection, left),
        };
        let name = name();
        let pilot = pilot_of(career, index);
        match lab::repair_commit(career, index, &reference, selection) {
            Ok(receipt) => {
                let charge = -receipt.balance_delta;
                record_repair(career, pilot, i64::from(charge));
                done.repaired += 1;
                done.charge = done.charge.saturating_add(charge);
                if !left.is_empty() {
                    done.short
                        .push((name, short_reason(&left, career.deployment.is_deployed())));
                }
            }
            Err(reason) => done.refused.push((name, reason)),
        }
    }
    done
}

pub(super) fn reference(mech: &Mech, source: &impl ResourceSource) -> Option<MekConfig> {
    let mut config = mech
        .repair_config
        .clone()
        .unwrap_or_else(|| mech.config.clone());
    let levels = mech.repair_levels.or_else(|| {
        source
            .mek(&mech.designation)
            .map(|c| lab::repair_levels(&c))
    })?;
    for (p, levels) in config.pieces.iter_mut().zip(levels) {
        p.armor = levels[0];
        p.rear_armor = levels[1];
        p.internal = levels[2];
    }
    Some(config)
}
/// **Whether `mech` shows wear by its own records**: armour or structure under
/// the levels its repair restores, or a component its repair reference
/// carries gone, or a damaged part. It needs no archive, so it can answer on entering the bay; a
/// Mech never damaged has no levels and reads unworn.
fn worn(mech: &Mech) -> bool {
    let current = lab::repair_levels(&mech.config);
    mech.repair_levels.is_some_and(|levels| {
        current
            .iter()
            .zip(levels)
            .any(|(now, full)| now.iter().zip(full).any(|(n, f)| *n < f))
    }) || mech.repair_config.as_ref().is_some_and(|reference| {
        (0..8).any(|i| mercs_campaign::combat::section_missing(&mech.config, reference, i))
    }) || mech.fitted_damaged().next().is_some()
}

impl Shell {
    /// **The bay opens on a Mech that needs it.** Entering with an intact
    /// Mech selected moves the selection to the first worn one, taking the
    /// piloted Mechs first as REPAIR ALL does. A worn selection is kept.
    pub(super) fn select_a_damaged_mech(&mut self) {
        let Some(career) = &self.career else {
            return;
        };
        if career.hangar.get(self.selection.mech).is_some_and(worn) {
            return;
        }
        let order = scope_order(career, RepairScope::All, self.selection.mech);
        if let Some(&index) = order.iter().find(|&&i| worn(&career.hangar[i])) {
            self.selection.mech = index;
        }
    }

    pub fn queue_repair_section(&mut self, section: usize, selected: bool) {
        if let Some(value) = self.repair_selection.get_mut(section) {
            *value = selected;
        }
    }
    pub fn queue_all_repairs(&mut self) {
        self.repair_selection = [true; 8];
    }
    pub fn abandon_repairs(&mut self) {
        self.repair_selection = [false; 8];
    }
    pub(super) fn repair_blocks_navigation(&mut self) -> bool {
        if self.screen == Screen::Repair && self.repair_selection.iter().any(|s| *s) {
            self.notice = Some("Accept repairs or clear the repair queue before leaving.".into());
            true
        } else {
            false
        }
    }
    pub fn commit_repairs(&mut self, source: &impl ResourceSource) -> Effect {
        if !self.require_service(Service::Repair) {
            return Effect::None;
        }
        if self
            .lab_working
            .as_ref()
            .is_some_and(|d| d.mech.pending_change)
        {
            return self.refuse("Accept or discard the MechLab work before repairing.");
        }
        let Some(career) = &mut self.career else {
            return self.refuse("No career is open.");
        };
        let Some(mech) = career.hangar.get(self.selection.mech) else {
            return self.refuse("Choose a Mech.");
        };
        let Some(reference) = reference(mech, source) else {
            return self.refuse("No repair reference is available.");
        };
        let pilot = pilot_of(career, self.selection.mech);
        let partial = career.deployment.is_deployed()
            && lab::repair_plan(career, mech, &reference, self.repair_selection)
                .needs
                .iter()
                .any(|n| n.missing);
        match lab::repair_commit(
            career,
            self.selection.mech,
            &reference,
            self.repair_selection,
        ) {
            Ok(receipt) => {
                record_repair(career, pilot, -i64::from(receipt.balance_delta));
                self.repair_selection = [false; 8];
                self.lab_working = None;
                self.notice = Some(format!(
                    "Repairs complete: {} C-bills.{}",
                    -receipt.balance_delta,
                    if partial {
                        " Missing parts are still required."
                    } else {
                        ""
                    }
                ));
                Effect::None
            }
            Err(reason) => self.refuse(reason),
        }
    }
    /// **Repair every damaged section of the Mechs `scope` takes**, in one
    /// press: the queue and the commit together, a Mech at a time. Whatever
    /// was queued by hand is cleared, since the press has repaired past it.
    pub fn repair_scope(&mut self, scope: RepairScope, source: &impl ResourceSource) -> Effect {
        if !self.require_service(Service::Repair) {
            return Effect::None;
        }
        if self
            .lab_working
            .as_ref()
            .is_some_and(|d| d.mech.pending_change)
        {
            return self.refuse("Accept or discard the MechLab work before repairing.");
        }
        let selected = self.selection.mech;
        let Some(career) = &mut self.career else {
            return self.refuse("No career is open.");
        };
        let order = scope_order(career, scope, selected);
        let done = bulk_repair(career, &order, source);
        self.repair_selection = [false; 8];
        if done.repaired > 0 {
            self.lab_working = None;
        }
        let mut notice = match done.repaired {
            0 if done.refused.is_empty() => "Nothing to repair.".to_owned(),
            0 => "Nothing was repaired.".to_owned(),
            1 => format!(
                "Repaired 1 Mech: {} C-bills.",
                mercs_campaign::debrief::grouped(done.charge)
            ),
            n => format!(
                "Repaired {n} Mechs: {} C-bills.",
                mercs_campaign::debrief::grouped(done.charge)
            ),
        };
        for (name, why) in done.short.iter().chain(&done.refused) {
            notice.push_str(&format!(" {name}: {why}"));
        }
        self.notice = Some(notice);
        Effect::None
    }
    /// Compatibility caller for the established career walk: full preview/commit.
    pub fn repair_selected(&mut self, source: &impl ResourceSource) -> Effect {
        self.queue_all_repairs();
        self.commit_repairs(source)
    }
    pub fn repair_view(&self, source: &impl ResourceSource) -> RepairView {
        let Some(career) = &self.career else {
            return RepairView::default();
        };
        let mut view = RepairView {
            deployed: career.deployment.is_deployed(),
            mechs: career
                .hangar
                .iter()
                .map(|m| self.mech_line(m, source))
                .collect(),
            selected: self.selection.mech,
            balance: career.balance,
            balance_after: career.balance,
            free: career.mode == Mode::Mercenary,
            ..Default::default()
        };
        let quote = |scope| {
            let mut copy = career.clone();
            let order = scope_order(&copy, scope, view.selected);
            bulk_repair(&mut copy, &order, source)
        };
        view.this_mech = quote(RepairScope::Selected);
        view.piloted = quote(RepairScope::Piloted);
        view.all = quote(RepairScope::All);
        view.quotes = (0..career.hangar.len())
            .map(|index| quote_whole(career, index, source))
            .collect();
        let Some(mech) = career.hangar.get(view.selected) else {
            view.refusal = Some("Choose a Mech.".into());
            return view;
        };
        let Some(reference) = reference(mech, source) else {
            view.refusal = Some("No repair reference is available.".into());
            return view;
        };
        let targets = lab::repair_levels(&reference);
        let damaged = damaged_sections(mech, &reference);
        for (i, current) in lab::repair_levels(&mech.config).into_iter().enumerate() {
            let alone = damaged[i].then(|| {
                let mut only = [false; 8];
                only[i] = true;
                lab::repair_plan(career, mech, &reference, only)
            });
            view.sections.push(RepairSection {
                index: i,
                name: SECTION_NAMES[i],
                current,
                target: targets[i],
                selected: self.repair_selection[i],
                damaged: damaged[i],
                charge: alone.as_ref().map_or(0, |plan| plan.charge),
                short_of_stock: alone
                    .as_ref()
                    .is_some_and(|plan| plan.needs.iter().any(|n| n.missing)),
            });
        }
        let plan = lab::repair_plan(career, mech, &reference, self.repair_selection);
        view.charge = plan.charge;
        view.structure_charge = plan.structure_charge;
        view.balance_after = career.balance.wrapping_sub(plan.charge);
        view.pending = self.repair_selection.iter().any(|s| *s);
        view.refusal = plan.refusal;
        if view.deployed && view.pending && !plan.pending && plan.needs.iter().any(|n| n.missing) {
            view.refusal =
                Some("Armour and structure are intact. Replacements are still unavailable.".into());
        }
        view.stock_consumed = plan
            .needs
            .iter()
            .filter(|n| n.stock_index.is_some())
            .count();
        // **The parts the bay's one action would use**: the queue's when there
        // is one, and a whole repair's otherwise, so the list is never empty
        // beside a button that is about to take stock.
        let parts = if view.pending {
            plan.needs
        } else {
            lab::repair_plan(career, mech, &reference, damaged).needs
        };
        let mut deferred = [false; 8];
        for part in &parts {
            deferred[part.section] |= view.deployed && part.missing;
        }
        view.parts = parts
            .into_iter()
            .map(|n| RepairPart {
                section: SECTION_NAMES[n.section],
                label: if n.mended {
                    format!(
                        "{} · Damaged",
                        mechlab::critical_label(n.code as u16, &mech.config)
                    )
                } else if n.class == ItemClass::Equipment && n.sourcing == lab::Sourcing::Charged {
                    mechlab::critical_label(n.code as u16, &mech.config)
                } else {
                    stock::item_label(&Item {
                        class: n.class,
                        catalog_index: n.catalog_index,
                        value: 0,
                        installed: None,
                        damaged: false,
                    })
                },
                source: if n.mended {
                    "REPAIRED ON THE MECH"
                } else if deferred[n.section] {
                    "DEFERRED"
                } else {
                    match n.sourcing {
                        lab::Sourcing::FromStock => "STOCK / no charge",
                        lab::Sourcing::FromStockAndCharged => "STOCK + CHARGE",
                        lab::Sourcing::Charged => "CHARGE / no stock",
                    }
                },
                charge: n.charge,
                missing: n.missing,
            })
            .collect();
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancelled_queue_blocks_navigation_and_preserves_custom_targets() {
        let mut shell = Shell::new(SaveStore::new(PathBuf::from("unused-repair-test")));
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", 1_000_000);
        let mut mech = super::super::tests::mech("cmd00std");
        mech.config.pieces.push(mercs_formats::mek::MekPiece {
            armor: 7,
            rear_armor: 0,
            internal: 3,
            critical_slots: [0; 12],
            critical_slot_count: 6,
            location_metadata: 0,
        });
        mech.config.pieces[0].armor = 7;
        mech.repair_levels = Some(lab::repair_levels(&mech.config));
        mech.config.pieces[0].armor = 1;
        career.hangar.push(mech);
        shell.career = Some(career);
        shell.select_tab(Tab::Repair);
        shell.queue_repair_section(0, true);
        let before = shell.career.clone();
        let view = shell.repair_view(&super::super::tests::NoSource);
        assert_eq!(view.charge, 6 * 625);
        assert!(!shell.can_save());
        shell.select_tab(Tab::Store);
        assert_eq!(shell.screen, Screen::Repair);
        shell.select_tab(Tab::MechLab);
        assert_eq!(shell.screen, Screen::Repair);
        shell.abandon_repairs();
        assert_eq!(shell.career, before);
        assert!(shell.can_save());
        shell.queue_repair_section(0, true);
        shell.commit_repairs(&super::super::tests::NoSource);
        assert_eq!(
            shell.career.as_ref().unwrap().hangar[0].config.pieces[0].armor,
            7
        );
        assert!(!shell.repair_view(&super::super::tests::NoSource).pending);
    }

    /// A Mech with its head six armour points short, 6 × 625 to repair, and,
    /// when `laser` is set, its left torso destroyed with a laser in it.
    fn damaged(name: &str, laser: bool) -> Mech {
        let mut mech = super::super::tests::mech(name);
        for slots in [[0; 12], [5602, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]] {
            mech.config.pieces.push(mercs_formats::mek::MekPiece {
                armor: 7,
                rear_armor: 0,
                internal: 3,
                critical_slots: slots,
                critical_slot_count: 1,
                location_metadata: 0,
            });
        }
        mech.repair_levels = Some(lab::repair_levels(&mech.config));
        mech.repair_config = Some(mech.config.clone());
        mech.config.display_name = name.into();
        mech.config.pieces[0].armor = 1;
        if laser {
            mech.config.pieces[1].armor = 0;
            mech.config.pieces[1].internal = 0;
        }
        mech
    }

    fn pilot(identity: Identity, mech: Identity) -> Person {
        Person {
            resource: None,
            name: format!("Pilot {identity}"),
            identity: Some(identity),
            assigned_mech: Some(mech),
            attributes: [0; mercs_campaign::career::ATTRIBUTE_SLOTS],
            salary: 0,
            text_a: String::new(),
            text_b: String::new(),
            biography: String::new(),
            is_player: false,
        }
    }

    /// A Commander company with `mechs`, the first `piloted` of them seated.
    fn bay(balance: i32, mechs: Vec<Mech>, piloted: usize) -> Shell {
        let mut shell = Shell::new(SaveStore::new(PathBuf::from("unused-repair-test")));
        let mut career = Career::new(Mode::MercenaryCommander, "s", "u", "p", balance);
        for (i, mut mech) in mechs.into_iter().enumerate() {
            let id = career.allocate_identity();
            mech.identity = Some(id);
            if i < piloted {
                let person = career.allocate_identity();
                career.crew.push(pilot(person, id));
                mech.assigned_crew = Some(person);
            }
            career.hangar.push(mech);
        }
        shell.career = Some(career);
        shell.select_tab(Tab::Repair);
        shell
    }

    fn head_armour(shell: &Shell, index: usize) -> i32 {
        shell.career.as_ref().unwrap().hangar[index].config.pieces[0].armor
    }

    /// **One press repairs every Mech in its scope, and the quote is what it
    /// charges.** The piloted Mech is second in the hangar and is repaired
    /// first, so a balance that covers one repair goes to the lance; the other
    /// is named as refused.
    #[test]
    fn repair_all_mechs_spends_on_the_piloted_first_and_charges_its_quote() {
        let source = super::super::tests::NoSource;
        let mut shell = bay(
            6 * 625,
            vec![damaged("Spare", false), damaged("Lance", false)],
            0,
        );
        let career = shell.career.as_mut().unwrap();
        let person = career.allocate_identity();
        let seat = career.hangar[1].identity.unwrap();
        career.crew.push(pilot(person, seat));
        career.hangar[1].assigned_crew = Some(person);
        let quote = shell.repair_view(&source).all;
        assert_eq!(quote.repaired, 1);
        assert_eq!(quote.charge, 6 * 625);
        assert_eq!(quote.refused.len(), 1);
        assert_eq!(quote.refused[0].0, "Spare");
        shell.repair_scope(RepairScope::All, &source);
        assert_eq!(head_armour(&shell, 1), 7, "the piloted Mech is repaired");
        assert_eq!(head_armour(&shell, 0), 1, "the spare is left");
        assert_eq!(shell.career.as_ref().unwrap().balance, 0);
        assert_eq!(
            shell.career.as_ref().unwrap().records.repairs_charged,
            i64::from(quote.charge)
        );
        let notice = shell.notice.clone().unwrap();
        assert!(notice.starts_with("Repaired 1 Mech"), "{notice}");
        assert!(notice.contains("Spare:"), "{notice}");
        assert!(!shell.repair_view(&source).all.available());
    }

    /// **The bay opens on a Mech that needs it**: the first worn one, piloted
    /// first, unless the selection is already worn.
    #[test]
    fn entering_the_bay_selects_a_damaged_mech() {
        let mut intact = damaged("Intact", false);
        intact.config.pieces[0].armor = 7;
        let mechs = vec![intact, damaged("Spare", false), damaged("Lance", false)];
        let mut shell = bay(1_000_000, mechs, 0);
        let career = shell.career.as_mut().unwrap();
        let person = career.allocate_identity();
        let seat = career.hangar[2].identity.unwrap();
        career.crew.push(pilot(person, seat));
        career.hangar[2].assigned_crew = Some(person);
        shell.select_tab(Tab::Hangar);
        shell.select_mech(0);
        shell.select_tab(Tab::Repair);
        assert_eq!(shell.selection.mech, 2, "the piloted worn Mech first");
        shell.select_tab(Tab::Hangar);
        shell.select_mech(1);
        shell.select_tab(Tab::Repair);
        assert_eq!(shell.selection.mech, 1, "a worn selection is kept");
    }

    /// Piloted takes only the seated Mechs, and the selected Mech only itself.
    #[test]
    fn piloted_and_selected_repair_only_their_own() {
        let source = super::super::tests::NoSource;
        let mechs = vec![
            damaged("A", false),
            damaged("B", false),
            damaged("C", false),
        ];
        let mut shell = bay(1_000_000, mechs, 1);
        shell.repair_scope(RepairScope::Piloted, &source);
        assert_eq!(
            (0..3).map(|i| head_armour(&shell, i)).collect::<Vec<_>>(),
            [7, 1, 1]
        );
        shell.select_mech(2);
        shell.repair_scope(RepairScope::Selected, &source);
        assert_eq!(
            (0..3).map(|i| head_armour(&shell, i)).collect::<Vec<_>>(),
            [7, 1, 7]
        );
        shell.repair_scope(RepairScope::Piloted, &source);
        assert_eq!(shell.notice.as_deref(), Some("Nothing to repair."));
    }

    #[test]
    fn dropship_queue_and_bulk_repair_keep_a_missing_part_outstanding() {
        let source = super::super::tests::NoSource;
        for queue in [false, true] {
            let mut shell = bay(1_000_000, vec![damaged("Holed", true)], 1);
            shell
                .career
                .as_mut()
                .unwrap()
                .deployment
                .depart("test".into())
                .unwrap();
            if queue {
                shell.queue_all_repairs();
            }
            let preview = shell.repair_view(&source);
            let charge = if queue {
                preview.charge
            } else {
                preview.this_mech.charge
            };
            assert!(preview.refusal.is_none() && charge > 0);
            assert!(
                preview
                    .parts
                    .iter()
                    .any(|p| p.missing && p.source == "DEFERRED")
            );
            if queue {
                shell.commit_repairs(&source);
            } else {
                shell.repair_scope(RepairScope::Selected, &source);
            }
            let career = shell.career.as_ref().unwrap();
            assert_eq!(career.balance, 1_000_000 - charge);
            let torso = &career.hangar[0].config.pieces[1];
            assert_eq!(
                (torso.internal, torso.armor, torso.critical_slots[0]),
                (3, 7, 0)
            );
            assert!(shell.repair_view(&source).sections[1].damaged);
            assert_eq!(shell.repair_view(&source).this_mech.charge, 0);
        }
    }

    #[test]
    fn a_section_short_of_stock_is_left_and_the_rest_repaired() {
        let source = super::super::tests::NoSource;
        let mut shell = bay(1_000_000, vec![damaged("Holed", true)], 1);
        shell.queue_all_repairs();
        assert!(shell.repair_view(&source).refusal.is_some());
        shell.abandon_repairs();
        let quote = shell.repair_view(&source).this_mech;
        assert_eq!(quote.repaired, 1);
        assert_eq!(quote.short.len(), 1);
        assert!(quote.short[0].1.contains("Left torso"), "{:?}", quote.short);
        shell.repair_scope(RepairScope::Selected, &source);
        assert_eq!(head_armour(&shell, 0), 7);
        let torso = &shell.career.as_ref().unwrap().hangar[0].config.pieces[1];
        assert_eq!(torso.internal, 0, "the section short of stock is left");
        assert!(shell.notice.clone().unwrap().contains("Left torso"));
    }
}
