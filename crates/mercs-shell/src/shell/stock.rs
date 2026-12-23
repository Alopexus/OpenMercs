//! One inventory, filtered views, and quotes from the authoritative transactions.
use super::mechlab_equipment::{technology, tons, weapon_category, weapon_label};
use super::*;
use mercs_campaign::career::{Item, ItemClass, Offered};
use mercs_campaign::debrief::grouped;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StockFilter {
    #[default]
    All,
    Energy,
    Ballistic,
    Missile,
    Ammunition,
    Equipment,
    Damaged,
}

impl StockFilter {
    pub const ALL: [Self; 7] = [
        Self::All,
        Self::Energy,
        Self::Ballistic,
        Self::Missile,
        Self::Ammunition,
        Self::Equipment,
        Self::Damaged,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Energy => "ENERGY",
            Self::Ballistic => "BALLISTIC",
            Self::Missile => "MISSILE",
            Self::Ammunition => "AMMO",
            Self::Equipment => "EQUIPMENT",
            Self::Damaged => "DAMAGED",
        }
    }
    /// **Whether the tab lists an item**: a weapon's tab its weapons, AMMO
    /// every weapon's ammunition and nothing else, ALL both. The store's
    /// tabs and the Mechlab's inventory read this one rule. `category` is
    /// the item's own, or for ammunition that of the weapon it feeds.
    #[must_use]
    pub fn lists(self, category: LabCategory, ammunition: bool, damaged: bool) -> bool {
        match self {
            Self::All => true,
            Self::Ammunition => ammunition,
            Self::Energy => !ammunition && category == LabCategory::Energy,
            Self::Ballistic => !ammunition && category == LabCategory::Ballistic,
            Self::Missile => !ammunition && category == LabCategory::Missile,
            Self::Equipment => !ammunition && category == LabCategory::Equipment,
            Self::Damaged => !ammunition && damaged,
        }
    }
}

/// **Whether two records are copies of one item**, one row of a list with
/// its count: nothing the player is shown and nothing that sets a price
/// tells them apart. The class, the catalogue's index (a Clan weapon's is
/// not its Inner Sphere twin's), the stored value and the condition do;
/// ammunition has no condition. The installed handle does not: a kept
/// number no screen shows and no price reads, which a heat sink carries
/// from the market and one taken off a Mech has not.
pub(super) fn same_copy(a: &Item, b: &Item) -> bool {
    a.class == b.class
        && a.catalog_index == b.catalog_index
        && a.value == b.value
        && (a.class == ItemClass::Ammunition || a.damaged == b.damaged)
}
/// Copies of one item in a list ([`copies`]): the first's index and the
/// last's, and how many.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Copies {
    pub first: usize,
    pub last: usize,
    pub count: usize,
}
/// **A list's rows**: the records `same` calls copies of one another under
/// the first of them, in the list's order. An action on a row takes its
/// `last` copy: a row stands where its first copy does, so it keeps its
/// place while any is left.
pub(super) fn copies(items: &[Item], same: impl Fn(&Item, &Item) -> bool) -> Vec<Copies> {
    let mut rows: Vec<Copies> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if let Some(row) = rows.iter_mut().find(|row| same(&items[row.first], item)) {
            row.last = index;
            row.count += 1;
        } else {
            rows.push(Copies {
                first: index,
                last: index,
                count: 1,
            });
        }
    }
    rows
}
/// Whether `items` holds this item in the same condition at another value:
/// two rows that would read alike, so each says what it is worth.
pub(super) fn worth_tells(items: &[Item], item: &Item) -> bool {
    items.iter().any(|other| {
        other.value != item.value
            && same_copy(
                other,
                &Item {
                    value: other.value,
                    ..item.clone()
                },
            )
    })
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockAction {
    Buy,
    Sell,
    Repair,
}

/// Presentation family only, not the selected catalogue item's geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StockDisplay {
    Energy,
    Ballistic,
    Missile,
    Ammunition,
    Equipment,
}
impl StockDisplay {
    pub fn label(self) -> &'static str {
        match self {
            Self::Energy => "ENERGY DISPLAY",
            Self::Ballistic => "BALLISTIC DISPLAY",
            Self::Missile => "MISSILE DISPLAY",
            Self::Ammunition => "AMMUNITION DISPLAY",
            Self::Equipment => "EQUIPMENT DISPLAY",
        }
    }
    fn item(item: &Item) -> Self {
        match item.class {
            ItemClass::Ammunition => Self::Ammunition,
            ItemClass::Equipment => Self::Equipment,
            ItemClass::Weapon => match weapon_category(item.catalog_index as usize) {
                LabCategory::Energy => Self::Energy,
                LabCategory::Ballistic => Self::Ballistic,
                LabCategory::Missile => Self::Missile,
                LabCategory::Equipment => Self::Equipment,
            },
        }
    }
}

/// A real collection index plus the record seen when it was selected. A stale
/// UI event cannot operate on an unrelated record shifted into that position.
/// A *selection* is kept by the record alone ([`selected`]): a row is every
/// equal record, and its index moves whenever a record before it is bought,
/// sold or repaired.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockKey {
    pub index: usize,
    pub item: Item,
}
impl StockKey {
    /// Whether the row is `item`'s: a copy of its record ([`same_copy`]).
    #[must_use]
    pub fn is_row_of(&self, item: &Item) -> bool {
        same_copy(&self.item, item)
    }
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockLine {
    pub key: StockKey,
    pub label: String,
    pub detail: String,
    pub category: LabCategory,
    pub condition: &'static str,
    pub quantity: usize,
    pub slots_each: i32,
    pub value: i32,
    /// Another row of the list is this item in the same condition at
    /// another value ([`worth_tells`]): the row says its own.
    pub worth_tells: bool,
    /// The item's details from the shell's weapon table, each a name and
    /// its figure ([`facts`]); none for equipment.
    pub facts: Vec<(&'static str, String)>,
}
/// How many BUY FIVE and SELL FIVE take at most.
pub const STOCK_MANY: usize = 5;
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockQuote {
    pub action: StockAction,
    pub key: StockKey,
    pub delta: i32,
    pub after: i32,
    pub capacity_after: i32,
    pub consequence: String,
    pub refusal: Option<String>,
    /// How many of [`STOCK_MANY`] the FIVE button would take as things
    /// stand (the stock, the funds and the storage), and what they come to;
    /// none with the single action refused.
    pub many: usize,
    pub many_delta: i32,
}
/// **What one record after another of a row comes to** (the pad's
/// quantity window): each count's total, the first one's, the first two's
/// and on, run on copies as [`Shell::transact_stock_up_to`] runs them, and
/// what stops one more.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StockRun {
    /// The balance's change for one, for two, and on; as many as can be had.
    pub totals: Vec<i32>,
    /// What stops one more; none while every one wanted can be had.
    pub stop: Option<StockStop>,
}
/// What stops a [`StockRun`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockStop {
    /// The row has no more: the market's last one, or the last one owned.
    Gone,
    /// The funds reach no further.
    Funds,
    /// The storage has no room for another.
    Storage,
    /// The market is shut, or the record is gone.
    Refused,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoreView {
    pub read_only: bool,
    pub display: Option<StockDisplay>,
    pub offered: Vec<StockLine>,
    pub owned: Vec<StockLine>,
    pub offered_selection: Option<StockKey>,
    pub owned_selection: Option<StockKey>,
    pub quotes: Vec<StockQuote>,
    pub query: String,
    pub filter: StockFilter,
    pub balance: i32,
    pub used: i32,
}
#[derive(Debug, Default)]
pub(super) struct StockState {
    focus_owned: bool,
    query: String,
    filter: StockFilter,
    offered: Option<StockKey>,
    owned: Option<StockKey>,
}

pub(super) fn item_label(item: &Item) -> String {
    match item.class {
        ItemClass::Weapon => weapon_label(item.catalog_index as usize),
        ItemClass::Ammunition => format!("{} ammo", weapon_label(item.catalog_index as usize)),
        ItemClass::Equipment => match item.catalog_index {
            0 => "Engine refit",
            1 => "Single heat sink",
            2 => "Double heat sink",
            3 => "Upgrade heat sinks",
            4 => "Downgrade heat sinks",
            5 => "CASE",
            6 => "Jump jet",
            7 => "Ferro-fibrous armour",
            8 => "Endo steel",
            9 => "Armour refit",
            10 => "MASC",
            11 => "Refit action 11",
            _ => "Unknown equipment",
        }
        .into(),
    }
}
pub(super) fn stock_refusal(why: lab::Refusal) -> String {
    match why {
        lab::Refusal::Unaffordable { price, balance } => {
            format!(
                "Insufficient funds: need {}, have {}.",
                grouped(price),
                grouped(balance)
            )
        }
        lab::Refusal::OverCapacity { used, cost } => {
            format!(
                "Storage full: {} + {cost} exceeds {} slots.",
                grouped(used),
                grouped(STORAGE_CAPACITY)
            )
        }
        lab::Refusal::NotRepairable => "Ammunition cannot be repaired.".into(),
        lab::Refusal::NothingToRepair => "No damaged copy is owned.".into(),
        lab::Refusal::AlreadyIntact => "This copy is intact.".into(),
        _ => "This record is no longer available.".into(),
    }
}
fn rows(items: &[Item], state: &StockState) -> Vec<StockLine> {
    let query = state.query.to_lowercase();
    let mut rows: Vec<StockLine> = Vec::new();
    // The words are made once a kind ([`same_copy`]'s), not once a record: a
    // full hold is thousands of records of a few dozen kinds. A kind the
    // search or the
    // filter leaves out holds no row.
    let mut kinds: std::collections::HashMap<_, Option<usize>> = Default::default();
    for (index, item) in items.iter().enumerate() {
        let kind = (
            item.class.code(),
            item.catalog_index,
            item.value,
            item.damaged && item.class != ItemClass::Ammunition,
        );
        if let Some(row) = kinds.get(&kind) {
            if let Some(row) = *row {
                rows[row].quantity += 1;
            }
            continue;
        }
        let category = if item.class == ItemClass::Equipment {
            LabCategory::Equipment
        } else {
            weapon_category(item.catalog_index as usize)
        };
        let matches =
            state
                .filter
                .lists(category, item.class == ItemClass::Ammunition, item.damaged);
        let label = item_label(item);
        let class = match item.class {
            ItemClass::Weapon => "WEAPON",
            ItemClass::Ammunition => "AMMO",
            ItemClass::Equipment => "EQUIPMENT",
        };
        let detail = format!(
            "{class} / {} · {} slots each",
            item.catalog_index,
            lab::slot_cost(item)
        );
        if !matches || !format!("{label} {detail}").to_lowercase().contains(&query) {
            kinds.insert(kind, None);
            continue;
        }
        kinds.insert(kind, Some(rows.len()));
        rows.push(StockLine {
            key: StockKey {
                index,
                item: item.clone(),
            },
            label,
            detail,
            category,
            condition: if item.class == ItemClass::Ammunition {
                "AMMO"
            } else if item.damaged {
                "DAMAGED"
            } else {
                "INTACT"
            },
            quantity: 1,
            slots_each: lab::slot_cost(item),
            value: item.value,
            worth_tells: worth_tells(items, item),
            facts: facts(item),
        });
    }
    rows
}
/// **A weapon's or its ammunition's details** for the store, each a name
/// and its figure, from the shell's weapon table
/// (`catalog::SHELL_WEAPONS`): after the technology, which the Mechlab's
/// inventory line also names first and in the same words, in the order of
/// the original's weapons table (Type, Heat, Damage, Range, Mass, Crit,
/// Ammo). A negative damage is per missile. The range is the table's
/// maximum, in metres (its unit: BattleTech's long range at thirty metres a
/// hex), and the minimum the simulation applies, where it applies one, in
/// metres ([`simulated_minimum_metres`]): not the table's tabletop hexes.
/// Ammunition names the weapon it feeds and its shots, one ton a record.
/// None for equipment.
fn facts(item: &Item) -> Vec<(&'static str, String)> {
    let Some(row) = (item.class != ItemClass::Equipment)
        .then(|| usize::try_from(item.catalog_index).ok())
        .flatten()
        .and_then(|index| mercs_campaign::catalog::SHELL_WEAPONS.get(index))
    else {
        return Vec::new();
    };
    let shots = (
        "Shots a ton",
        if row.ammunition_per_ton > 0 {
            row.ammunition_per_ton.to_string()
        } else {
            "\u{2014}".to_owned()
        },
    );
    let slots = ("Critical slots", lab::slot_cost(item).to_string());
    let technology = ("Technology", technology(row).to_owned());
    if item.class == ItemClass::Ammunition {
        return vec![
            technology,
            ("Feeds", weapon_label(item.catalog_index as usize)),
            shots,
            ("Mass", tons(100)),
            slots,
        ];
    }
    let damage = match row.damage {
        0 => "\u{2014}".to_owned(),
        missile if missile < 0 => format!("{} a missile", -missile),
        damage => damage.to_string(),
    };
    let range = match (
        row.maximum_range,
        simulated_minimum_metres(item.catalog_index),
    ) {
        (maximum, _) if maximum <= 0 => "\u{2014}".to_owned(),
        (maximum, minimum) if minimum > 0 => format!("{maximum} m, minimum {minimum} m"),
        (maximum, _) => format!("{maximum} m"),
    };
    let mut facts = vec![
        technology,
        ("Heat", row.heat.to_string()),
        ("Damage", damage),
        ("Range", range),
        ("Mass", tons(row.mass)),
        slots,
    ];
    if row.ammunition_per_ton > 0 {
        facts.push(shots);
    }
    facts
}
/// **The minimum range the simulation applies to weapon record `index`**,
/// in whole metres: the record's own gate (`+0x4C`, read from
/// `mercs_sim::weapon_catalog`), which no weapon pace changes, so it holds
/// in both presets. Thirty on the LRMs and the Clan SRMs and Streaks; zero
/// elsewhere, the Streak SRM 2's quarter-metre gate included.
fn simulated_minimum_metres(index: i32) -> i32 {
    u32::try_from(index)
        .ok()
        .and_then(mercs_sim::weapon_catalog::class)
        .map_or(0, |class| {
            (class.minimum_range_units / mercs_sim::audio::UNITS_PER_METRE).round() as i32
        })
}
/// What up to [`STOCK_MANY`] of the row of `key` come to ([`run_of`]).
fn many_of(
    career: &Career,
    offered: &Offered,
    state: &StockState,
    trade: Trade,
    key: &StockKey,
) -> (usize, i32) {
    let run = run_of(career, offered, state, trade, key, STOCK_MANY);
    (run.totals.len(), run.totals.last().copied().unwrap_or(0))
}
/// **Up to `wanted` of the row of `key`, one after another**: the presses
/// run on copies, one record at a time on the row's own record as it
/// stands, as [`Shell::transact_stock_up_to`] runs them, each count's total
/// kept, and what stopped one more.
fn run_of(
    career: &Career,
    offered: &Offered,
    state: &StockState,
    trade: Trade,
    key: &StockKey,
    wanted: usize,
) -> StockRun {
    let (mut career, mut offered) = (career.clone(), offered.clone());
    let (mut index, mut delta) = (key.index, 0i32);
    let shown = !rows(std::slice::from_ref(&key.item), state).is_empty();
    let mut run = StockRun::default();
    while run.totals.len() < wanted {
        let receipt = match transact(&mut career, &mut offered, trade, index) {
            Ok(receipt) => receipt,
            Err(why) => {
                run.stop = Some(match why {
                    lab::Refusal::Unaffordable { .. } => StockStop::Funds,
                    lab::Refusal::OverCapacity { .. } => StockStop::Storage,
                    _ => StockStop::Refused,
                });
                break;
            }
        };
        delta = delta.wrapping_add(receipt.balance_delta);
        run.totals.push(delta);
        let list = if trade.action == StockAction::Buy {
            &offered.items
        } else {
            &career.inventory
        };
        // The row stands where the first of its records does.
        let Some(first) = list.iter().position(|i| shown && same_copy(i, &key.item)) else {
            if run.totals.len() < wanted {
                run.stop = Some(StockStop::Gone);
            }
            break;
        };
        index = first;
    }
    run
}
/// The row a selection stands on: the row of its item wherever that now
/// sits (a list holds one row an item), else the first row shown. The key
/// answered is the row's own, so its index is the list's as it stands.
fn selected(rows: &[StockLine], selection: &Option<StockKey>) -> Option<StockKey> {
    selection
        .as_ref()
        .and_then(|s| rows.iter().find(|r| same_copy(&r.key.item, &s.item)))
        .or_else(|| rows.first())
        .map(|r| r.key.clone())
}
/// An action, and which copy a sale and a repair take:
/// [`Shell::sells_the_picked_copy`].
#[derive(Debug, Clone, Copy)]
struct Trade {
    action: StockAction,
    picked: bool,
}
/// The single transaction on the row of the record at `index`. **The row's
/// last copy is taken**: the copies are equal, and a row stands in its list
/// where its first one does, so taking the first sent a row whose copies
/// stand apart (one sold back goes to the market's end) down the list.
fn transact(
    career: &mut Career,
    offered: &mut Offered,
    trade: Trade,
    index: usize,
) -> Result<lab::Receipt, lab::Refusal> {
    let list = if trade.action == StockAction::Buy {
        &offered.items
    } else {
        &career.inventory
    };
    let index = list
        .get(index)
        .and_then(|item| list.iter().rposition(|i| same_copy(i, item)))
        .unwrap_or(index);
    match (trade.action, trade.picked) {
        (StockAction::Buy, _) => lab::store_buy(career, offered, index),
        (StockAction::Sell, true) => lab::store_sell_picked(career, offered, index),
        (StockAction::Sell, false) => lab::store_sell(career, offered, index),
        (StockAction::Repair, true) => lab::store_repair_picked(career, index),
        (StockAction::Repair, false) => lab::store_repair(career, index),
    }
}
/// What an action's quote says it does, for its single press.
fn consequence(trade: Trade, scrapped: bool) -> &'static str {
    match (trade.action, trade.picked) {
        (StockAction::Buy, _) => "One offered record moves into owned inventory.",
        (StockAction::Sell, true) if scrapped => {
            "Sells this damaged copy at 15%. It is scrapped and cannot be bought back."
        }
        (StockAction::Sell, true) => "One copy returns to this contract's market at 60%.",
        (StockAction::Sell, false) if scrapped => {
            "Sells a damaged copy at 15%; disposed of permanently. An intact selection substitutes the first damaged duplicate."
        }
        (StockAction::Sell, false) => {
            "One copy returns to this contract's market; credit is 60% intact or 15% damaged."
        }
        (StockAction::Repair, true) => {
            "Repairs a damaged copy at 15% of its value. Its stored value is unchanged."
        }
        (StockAction::Repair, false) => {
            "Repairs the last damaged matching copy at 15% of that copy's value. Stored value is unchanged."
        }
    }
}
impl Shell {
    /// **Whether SELL and REPAIR act on the row picked** (ADR 0336). The
    /// original sells a damaged copy first when an intact one is picked
    /// (`0x10004455`), at 15% instead of 60%, and repairs the last damaged
    /// copy whichever is picked; Classic keeps both.
    #[must_use]
    pub fn sells_the_picked_copy(&self) -> bool {
        self.ruleset.rules.preset() != Preset::Classic
    }
    fn trade(&self, action: StockAction) -> Trade {
        Trade {
            action,
            picked: self.sells_the_picked_copy(),
        }
    }
    pub fn filter_stock(&mut self, query: String, filter: StockFilter) {
        self.stock.focus_owned = false;
        self.stock.query = query;
        self.stock.filter = filter;
    }
    pub fn select_stock(&mut self, offered: bool, key: StockKey) {
        self.stock.focus_owned = !offered;
        if offered {
            self.stock.offered = Some(key);
        } else {
            self.stock.owned = Some(key);
        }
    }
    pub fn store_view(&self) -> StoreView {
        let Some(career) = &self.career else {
            return StoreView::default();
        };
        let empty = Offered::default();
        let offered = self.contract.as_ref().map_or(&empty, |c| &c.offered);
        let mut view = StoreView {
            offered: rows(&offered.items, &self.stock),
            owned: rows(&career.inventory, &self.stock),
            query: self.stock.query.clone(),
            filter: self.stock.filter,
            balance: career.balance,
            used: lab::used_capacity(career),
            ..Default::default()
        };
        view.read_only = self.service_refusal(Service::EquipmentMarket).is_some();
        if view.read_only {
            view.offered.clear();
        }
        view.offered_selection = selected(&view.offered, &self.stock.offered);
        view.owned_selection = selected(&view.owned, &self.stock.owned);
        let focus = if self.stock.focus_owned {
            view.owned_selection.as_ref()
        } else {
            view.offered_selection.as_ref()
        };
        view.display = focus
            .map(|key| StockDisplay::item(&key.item))
            .or(match view.filter {
                StockFilter::Energy => Some(StockDisplay::Energy),
                StockFilter::Ballistic => Some(StockDisplay::Ballistic),
                StockFilter::Missile => Some(StockDisplay::Missile),
                StockFilter::Ammunition => Some(StockDisplay::Ammunition),
                StockFilter::Equipment => Some(StockDisplay::Equipment),
                _ => None,
            });
        if view.read_only {
            return view;
        }
        for (action, key) in [
            (StockAction::Buy, &view.offered_selection),
            (StockAction::Sell, &view.owned_selection),
            (StockAction::Repair, &view.owned_selection),
        ] {
            let Some(key) = key else {
                continue;
            };
            let mut copy = career.clone();
            let mut market = offered.clone();
            let trade = self.trade(action);
            let result = transact(&mut copy, &mut market, trade, key.index);
            // Refused quotes still show the exact proposed debit, including the
            // last damaged match's value. The transaction is re-run with funds
            // and capacity cleared solely to obtain its receipt.
            let refusal = if career.mode != Mode::MercenaryCommander {
                Some("Store is locked in Mercenary mode.".into())
            } else if self.contract.is_none() {
                Some("No contract market is open.".into())
            } else {
                result.as_ref().err().copied().map(stock_refusal)
            };
            let mut priced = career.clone();
            priced.balance = i32::MAX;
            if action == StockAction::Buy {
                priced.inventory.clear();
            }
            let price = transact(&mut priced, &mut offered.clone(), trade, key.index).ok();
            let delta = price.as_ref().map_or(0, |r| r.balance_delta);
            let consequence =
                consequence(trade, price.as_ref().is_some_and(|r| r.destroyed)).into();
            view.quotes.push(StockQuote {
                action,
                key: key.clone(),
                delta,
                after: career.balance.wrapping_add(delta),
                capacity_after: if result.is_ok() {
                    lab::used_capacity(&copy)
                } else {
                    view.used
                        + if action == StockAction::Buy {
                            lab::slot_cost(&key.item)
                        } else {
                            0
                        }
                },
                many_delta: 0,
                many: 0,
                consequence,
                refusal,
            });
            let quote = view.quotes.last_mut().expect("just pushed");
            if quote.refusal.is_none() && action != StockAction::Repair {
                (quote.many, quote.many_delta) = many_of(career, offered, &self.stock, trade, key);
            }
        }
        view
    }
    /// **Up to `wanted` of the row of `key`, one after another**, as
    /// [`Self::transact_stock_up_to`] would take them as things stand: the
    /// pad's quantity window's figures and its bound. None with the market
    /// shut.
    pub fn stock_run(&self, action: StockAction, key: &StockKey, wanted: usize) -> StockRun {
        let refused = StockRun {
            totals: Vec::new(),
            stop: Some(StockStop::Refused),
        };
        let (Some(career), Some(contract)) = (&self.career, &self.contract) else {
            return refused;
        };
        if career.mode != Mode::MercenaryCommander
            || self.service_refusal(Service::EquipmentMarket).is_some()
        {
            return refused;
        }
        let list = if action == StockAction::Buy {
            &contract.offered.items
        } else {
            &career.inventory
        };
        if list.get(key.index) != Some(&key.item) {
            return refused;
        }
        run_of(
            career,
            &contract.offered,
            &self.stock,
            self.trade(action),
            key,
            wanted,
        )
    }
    /// One BUY ONE, SELL ONE or REPAIR ONE: [`Self::transact_stock_up_to`]
    /// with one wanted.
    pub fn transact_stock(&mut self, action: StockAction, key: &StockKey) -> Effect {
        self.transact_stock_up_to(action, key, 1)
    }
    /// **BUY FIVE and SELL FIVE** (and ONE, with `wanted` 1): up to
    /// `wanted` records of the row of `key`, one after another, each the
    /// single action at its own price, as many as the row holds and the
    /// funds and the storage allow. The selection follows the item as for
    /// one. With fewer than wanted the notice says how many and what
    /// stopped it; with none, the refusal is BUY ONE's.
    pub fn transact_stock_up_to(
        &mut self,
        action: StockAction,
        key: &StockKey,
        wanted: usize,
    ) -> Effect {
        if !self.require_service(Service::EquipmentMarket) {
            return Effect::None;
        }
        if self.lab_blocks_navigation() {
            return Effect::None;
        }
        let Some(career) = &mut self.career else {
            return self.refuse("No career is open.");
        };
        if career.mode != Mode::MercenaryCommander {
            return self.refuse("Store is locked in Mercenary mode.");
        }
        let Some(contract) = &mut self.contract else {
            return self.refuse("No contract market is open.");
        };
        let list = if action == StockAction::Buy {
            &contract.offered.items
        } else {
            &career.inventory
        };
        if list.get(key.index) != Some(&key.item) {
            return self.refuse("Stock changed. Select the item again.");
        }
        let wanted = wanted.max(1);
        let mut key = key.clone();
        let (mut done, mut total, mut last_one, mut stopped) = (0usize, 0i32, false, None);
        while done < wanted {
            match self.stock_step(action, &key) {
                Ok((receipt, kept)) => {
                    done += 1;
                    total = total.wrapping_add(receipt.balance_delta);
                    let Some(kept) = kept else {
                        last_one = true;
                        break;
                    };
                    key = kept;
                    // A sale that ends the session (no Mech, and none can be
                    // afforded) is the last, as with SELL ONE.
                    if self.cinematic.is_some() {
                        break;
                    }
                }
                Err(why) => {
                    stopped = Some(why);
                    break;
                }
            }
        }
        if done == 0 {
            let why = stopped.unwrap_or(lab::Refusal::NoSuchRecord);
            return self.refuse(stock_refusal(why));
        }
        let last = match (last_one, action) {
            (true, StockAction::Buy) => " That was the last one on offer.",
            (true, StockAction::Sell) => " That was the last one in storage.",
            _ => "",
        };
        let verb = match action {
            StockAction::Buy => "Bought",
            StockAction::Sell => "Sold",
            StockAction::Repair => "Repaired",
        };
        // The sign said, the digits grouped in threes as the screen's own
        // figures are.
        let total = format!("{}{}", if total < 0 { "" } else { "+" }, grouped(total));
        self.notice = Some(if wanted == 1 {
            format!("Transaction complete: {total} C-bills.{last}")
        } else if done == wanted {
            format!("{verb} {done}, {total} C-bills.{last}")
        } else {
            let why = stopped.map_or_else(String::new, |why| format!(" {}", stock_refusal(why)));
            format!("{verb} {done} of {wanted}, {total} C-bills.{last}{why}")
        });
        Effect::None
    }
    /// One record of the row of `key` bought, sold or repaired, and the
    /// selection moved on as the player sees it: the receipt, and the row's
    /// key while a record of it is left.
    fn stock_step(
        &mut self,
        action: StockAction,
        key: &StockKey,
    ) -> Result<(lab::Receipt, Option<StockKey>), lab::Refusal> {
        let trade = self.trade(action);
        let (Some(career), Some(contract)) = (&mut self.career, &mut self.contract) else {
            return Err(lab::Refusal::NoSuchRecord);
        };
        let list = if action == StockAction::Buy {
            &contract.offered.items
        } else {
            &career.inventory
        };
        // Where the row stood in the list as the player sees it, to choose
        // its neighbour when this takes the last one.
        let stood = rows(list, &self.stock)
            .iter()
            .position(|r| same_copy(&r.key.item, &key.item));
        let receipt = transact(career, &mut contract.offered, trade, key.index)?;
        // **The selection follows the item** (item 24). Clearing it here
        // sent every later press to the list's first row. The row acted on
        // stays selected while a record of it is left; a repaired record is
        // followed to the row it joins; and with the last one gone, the row
        // that took its place is selected (the next one, or the last).
        let buying = action == StockAction::Buy;
        let list = if buying {
            &contract.offered.items
        } else {
            &career.inventory
        };
        let now = rows(list, &self.stock);
        let listed = |item: &Item| now.iter().find(|r| same_copy(&r.key.item, item));
        let repaired = Item {
            damaged: false,
            ..key.item.clone()
        };
        let kept = listed(&key.item)
            .or_else(|| (action == StockAction::Repair).then(|| listed(&repaired))?)
            .map(|r| r.key.clone());
        let next = kept.clone().or_else(|| {
            stood
                .and_then(|at| now.get(at).or(now.last()))
                .map(|r| r.key.clone())
        });
        if buying {
            self.stock.offered = next;
        } else {
            self.stock.owned = next;
        }
        // A clean lab snapshot may predate this purchase. Recreate it on
        // entry; no draft is accepted by a Store action.
        self.lab_working = None;
        if action == StockAction::Sell {
            self.check_replacement_mech();
        }
        Ok((receipt, kept))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn display_follows_owned_ammo_and_empty_category_without_inventing_stock() {
        let mut shell = fixture();
        shell.career.as_mut().unwrap().inventory.push(Item {
            class: ItemClass::Ammunition,
            catalog_index: 56,
            value: 0,
            installed: None,
            damaged: false,
        });
        assert_eq!(shell.store_view().display, Some(StockDisplay::Energy));
        let owned = shell.store_view().owned[0].key.clone();
        shell.select_stock(false, owned);
        assert_eq!(shell.store_view().display, Some(StockDisplay::Ammunition));
        shell.filter_stock("no matching stock".into(), StockFilter::Missile);
        let view = shell.store_view();
        assert!(view.offered.is_empty() && view.owned.is_empty());
        assert_eq!(view.display, Some(StockDisplay::Missile));
        assert!(view.quotes.is_empty());
    }
    fn fixture() -> Shell {
        let mut shell = Shell::new(SaveStore::new(PathBuf::from("unused-store-test")));
        shell.career = Some(Career::new(
            Mode::MercenaryCommander,
            "s",
            "u",
            "p",
            100_000,
        ));
        shell.contract = Some(super::super::tests::blank_contract());
        shell.contract.as_mut().unwrap().offered.items = vec![
            Item {
                class: ItemClass::Weapon,
                catalog_index: 56,
                value: 40_000,
                installed: None,
                damaged: false,
            },
            Item {
                class: ItemClass::Equipment,
                catalog_index: 8,
                value: 0,
                installed: None,
                damaged: false,
            },
        ];
        shell
    }
    /// **Copies are one row** though a market's record carries an installed
    /// handle and one taken off a Mech none (no screen shows it): the count
    /// is of both, SELL takes one at a time and stays on the row, and the
    /// last one's neighbour is selected. A damaged one and one of another
    /// value are rows of their own, and the two that would read alike say
    /// their worth.
    #[test]
    fn copies_that_read_alike_are_one_row() {
        let mut s = fixture();
        let sink = |value, installed, damaged| Item {
            class: ItemClass::Equipment,
            catalog_index: 2,
            value,
            installed,
            damaged,
        };
        let ammunition = |damaged| Item {
            class: ItemClass::Ammunition,
            damaged,
            ..sink(20_000, None, false)
        };
        let career = s.career.as_mut().unwrap();
        // Rich enough to replace a Mech: no sale ends the session.
        career.balance = 200_000_000;
        career.inventory = vec![
            sink(10_000, Some(80), false),
            ammunition(false),
            sink(10_000, None, false),
            sink(10_000, None, false),
            ammunition(true),
        ];
        let owned = |s: &Shell| -> Vec<(i32, usize)> {
            s.store_view()
                .owned
                .iter()
                .map(|l| (l.value, l.quantity))
                .collect()
        };
        assert_eq!(owned(&s), [(10_000, 3), (20_000, 2)]);
        let row = s.store_view().owned[0].key.clone();
        s.select_stock(false, row);
        for left in [2, 1] {
            press(&mut s, StockAction::Sell);
            assert_eq!(owned(&s)[0], (10_000, left));
            let on = s.store_view().owned_selection.unwrap();
            assert_eq!(on.item.class, ItemClass::Equipment);
        }
        press(&mut s, StockAction::Sell);
        assert_eq!(owned(&s), [(20_000, 2)]);
        let on = s.store_view().owned_selection.unwrap();
        assert_eq!(on.item.class, ItemClass::Ammunition, "its neighbour");

        s.career.as_mut().unwrap().inventory = vec![
            sink(10_000, None, false),
            sink(2_000, None, false),
            sink(10_000, None, true),
            sink(10_000, None, false),
        ];
        let lines = s.store_view().owned;
        let told: Vec<_> = lines
            .iter()
            .map(|l| (l.value, l.condition, l.quantity, l.worth_tells))
            .collect();
        assert_eq!(
            told,
            [
                (10_000, "INTACT", 2, true),
                (2_000, "INTACT", 1, true),
                (10_000, "DAMAGED", 1, false),
            ]
        );
    }
    /// **Ammunition is on ALL and AMMO alone**, not on the tab of the weapon
    /// it feeds.
    #[test]
    fn a_weapons_tab_lists_no_ammunition() {
        let mut s = fixture();
        let item = |class, catalog_index| Item {
            class,
            catalog_index,
            value: 1_000,
            installed: None,
            damaged: false,
        };
        // An LRM 20, an LB-X autocannon and a laser, each with a ton.
        s.career.as_mut().unwrap().inventory = [35, 47, 56]
            .into_iter()
            .flat_map(|i| [item(ItemClass::Weapon, i), item(ItemClass::Ammunition, i)])
            .collect();
        for (filter, weapons, rounds) in [
            (StockFilter::All, 3, 3),
            (StockFilter::Missile, 1, 0),
            (StockFilter::Ballistic, 1, 0),
            (StockFilter::Energy, 1, 0),
            (StockFilter::Ammunition, 0, 3),
            (StockFilter::Equipment, 0, 0),
        ] {
            s.filter_stock(String::new(), filter);
            let view = s.store_view();
            let of = |class| {
                view.owned
                    .iter()
                    .filter(|l| l.key.item.class == class)
                    .count()
            };
            assert_eq!(
                (of(ItemClass::Weapon), of(ItemClass::Ammunition)),
                (weapons, rounds),
                "{filter:?}"
            );
        }
    }
    #[test]
    fn filtered_indices_stale_events_and_selection_after_removal() {
        let mut s = fixture();
        s.filter_stock("endo".into(), StockFilter::Equipment);
        let v = s.store_view();
        assert_eq!(v.offered.len(), 1);
        assert_eq!(v.offered[0].key.index, 1);
        let key = v.offered[0].key.clone();
        s.transact_stock(StockAction::Buy, &key);
        assert_eq!(s.career.as_ref().unwrap().inventory[0].catalog_index, 8);
        assert!(s.store_view().offered_selection.is_none());
        let before = s.career.clone();
        s.transact_stock(StockAction::Buy, &key);
        assert_eq!(s.career, before);
        s.filter_stock(String::new(), StockFilter::All);
        assert_eq!(
            s.store_view().offered_selection.unwrap().item.catalog_index,
            56
        );
    }
    /// A market of three rows (two lasers, one Endo steel, six of a third
    /// weapon), as the store lists it.
    fn market() -> Shell {
        let mut s = fixture();
        let weapon = |catalog_index, value| Item {
            class: ItemClass::Weapon,
            catalog_index,
            value,
            installed: None,
            damaged: false,
        };
        let items = &mut s.contract.as_mut().unwrap().offered.items;
        items.insert(1, weapon(56, 40_000));
        items.extend(std::iter::repeat_n(weapon(58, 9_000), 6));
        s
    }
    /// BUY ONE as the store's screens press it: the quote of the view drawn.
    fn press(s: &mut Shell, action: StockAction) -> StockQuote {
        let view = s.store_view();
        let quote = view
            .quotes
            .iter()
            .find(|q| q.action == action)
            .expect("a quote for the selection")
            .clone();
        s.transact_stock(action, &quote.key);
        quote
    }
    fn count(lines: &[StockLine], catalog_index: i32) -> usize {
        lines
            .iter()
            .filter(|l| l.key.item.catalog_index == catalog_index)
            .map(|l| l.quantity)
            .sum()
    }
    /// **Item 24**: the third row bought five times is five of that row:
    /// its count falls by one a press, the first row is untouched, and the
    /// row stays selected.
    #[test]
    fn buy_one_keeps_its_row_selected_and_counts_it_down() {
        let mut s = market();
        let view = s.store_view();
        assert_eq!(view.offered.len(), 3);
        assert_eq!((view.offered[0].quantity, view.offered[2].quantity), (2, 6));
        s.select_stock(true, view.offered[2].key.clone());
        for bought in 1..=5 {
            let quote = press(&mut s, StockAction::Buy);
            assert_eq!(quote.key.item.catalog_index, 58, "press {bought}");
            let view = s.store_view();
            assert_eq!(count(&view.offered, 58), 6 - bought, "press {bought}");
            assert_eq!(count(&view.offered, 56), 2, "the first row is untouched");
            assert_eq!(count(&view.owned, 58), bought);
            assert_eq!(view.balance, 100_000 - 9_000 * bought as i32);
            assert_eq!(
                view.offered_selection.map(|k| k.item.catalog_index),
                Some(58),
                "still selected after press {bought}"
            );
        }
    }
    /// The last one of an item: the selection moves to the row that took
    /// its place, the notice says so, and nothing else is bought.
    #[test]
    fn buying_the_last_one_selects_its_neighbour_and_says_so() {
        let mut s = market();
        let view = s.store_view();
        // The middle row, Endo steel, is the only one of its kind.
        assert_eq!(view.offered[1].quantity, 1);
        s.select_stock(true, view.offered[1].key.clone());
        press(&mut s, StockAction::Buy);
        let view = s.store_view();
        assert_eq!(view.offered.len(), 2);
        assert_eq!(
            view.offered_selection.map(|k| k.item.catalog_index),
            Some(58),
            "the row that took its place"
        );
        assert!(s.notice.as_deref().unwrap().contains("last one"));
        assert_eq!(s.career.as_ref().unwrap().inventory.len(), 1);
        // The last row's last one: the selection falls back to the row above.
        for _ in 0..6 {
            press(&mut s, StockAction::Buy);
        }
        let view = s.store_view();
        assert_eq!(count(&view.owned, 58), 6);
        assert_eq!(
            view.offered_selection.map(|k| k.item.catalog_index),
            Some(56)
        );
        assert_eq!(count(&view.offered, 56), 2, "and none of it was bought");
    }
    /// A purchase refused for funds leaves the row selected, and a filter
    /// or a search does not drop a selection that is still listed.
    #[test]
    fn a_refusal_a_filter_and_a_search_keep_the_selection() {
        let mut s = market();
        s.career.as_mut().unwrap().balance = 20_000;
        let row = s.store_view().offered[2].key.clone();
        s.select_stock(true, row);
        press(&mut s, StockAction::Buy);
        press(&mut s, StockAction::Buy);
        // 2,000 left: the third press is refused and buys nothing.
        let quote = press(&mut s, StockAction::Buy);
        assert!(quote.refusal.is_some());
        let view = s.store_view();
        assert_eq!((view.balance, count(&view.owned, 58)), (2_000, 2));
        let selected = |s: &Shell| {
            s.store_view()
                .offered_selection
                .map(|k| k.item.catalog_index)
        };
        assert_eq!(selected(&s), Some(58));
        s.filter_stock(String::new(), StockFilter::Energy);
        assert!(
            count(&s.store_view().offered, 58) > 0,
            "the fixture's weapons are energy"
        );
        assert_eq!(selected(&s), Some(58), "still listed under the filter");
        s.filter_stock("endo".into(), StockFilter::All);
        assert_eq!(selected(&s), Some(8), "not listed: the first row shown");
        s.filter_stock(String::new(), StockFilter::All);
        assert_eq!(selected(&s), Some(58), "and back when it is listed again");
    }
    /// SELL keeps its row while a copy is owned and moves on with the last
    /// one; REPAIR follows the repaired record to the row it joins.
    #[test]
    fn sell_and_repair_follow_the_item() {
        let mut s = market();
        let weapon = |catalog_index, value, damaged| Item {
            class: ItemClass::Weapon,
            catalog_index,
            value,
            installed: None,
            damaged,
        };
        s.career.as_mut().unwrap().inventory = vec![
            weapon(56, 40_000, false),
            weapon(58, 9_000, false),
            weapon(58, 9_000, false),
            weapon(57, 30_000, true),
            weapon(57, 30_000, false),
        ];
        let owned = |s: &Shell| s.store_view().owned_selection.map(|k| k.item);
        let row = s.store_view().owned[1].key.clone();
        assert_eq!(row.item.catalog_index, 58);
        s.select_stock(false, row);
        press(&mut s, StockAction::Sell);
        assert_eq!(owned(&s).map(|i| i.catalog_index), Some(58));
        assert_eq!(count(&s.store_view().owned, 58), 1);
        assert_eq!(
            count(&s.store_view().owned, 56),
            1,
            "the first row is untouched"
        );
        press(&mut s, StockAction::Sell);
        assert!(s.notice.as_deref().unwrap().contains("last one"));
        // Its place is now the damaged laser's row.
        let damaged = owned(&s).expect("the row that took its place");
        assert_eq!((damaged.catalog_index, damaged.damaged), (57, true));
        press(&mut s, StockAction::Repair);
        let repaired = owned(&s).expect("the repaired record's row");
        assert_eq!((repaired.catalog_index, repaired.damaged), (57, false));
        let view = s.store_view();
        assert_eq!(
            view.owned
                .iter()
                .find(|l| l.key.item == repaired)
                .unwrap()
                .quantity,
            2
        );
    }
    /// An intact row of two (40,000 each), and two damaged copies, one of
    /// them worth 20,000: three rows, the damaged ones first and last.
    fn both_rows(ruleset: Ruleset) -> Shell {
        let mut s = fixture();
        s.ruleset = ruleset;
        let copy = |value, damaged| Item {
            class: ItemClass::Weapon,
            catalog_index: 56,
            value,
            installed: None,
            damaged,
        };
        let career = s.career.as_mut().unwrap();
        // Rich enough to replace a Mech: no sale ends the session.
        career.balance = 200_000_000;
        career.inventory = vec![
            copy(40_000, true),
            copy(40_000, false),
            copy(40_000, false),
            copy(20_000, true),
        ];
        s
    }
    /// Presses `action` on the row at `at` as the screens do; the funds'
    /// change, which is the quote's, and what is owned after.
    fn on_row(s: &mut Shell, at: usize, action: StockAction) -> (i32, Vec<(i32, bool)>) {
        let row = s.store_view().owned[at].key.clone();
        s.select_stock(false, row);
        let funds = s.career.as_ref().unwrap().balance;
        let quote = press(s, action);
        let career = s.career.as_ref().unwrap();
        let paid = career.balance - funds;
        if quote.refusal.is_none() {
            assert_eq!(paid, quote.delta, "the price shown is the one paid");
        }
        let owned = career.inventory.iter().map(|i| (i.value, i.damaged));
        (paid, owned.collect())
    }
    /// **Under Enhanced SELL sells the copy on the row picked** (ADR 0336),
    /// at its own price: the intact row's at 60%, back to the market; the
    /// damaged row's at 15%, scrapped. A custom ruleset is Enhanced's.
    #[test]
    fn enhanced_sells_the_copy_on_the_picked_row() {
        let mut custom = Ruleset::ENHANCED;
        custom.rules.leg_loss = Ruleset::CLASSIC.rules.leg_loss;
        assert_eq!(custom.rules.preset(), Preset::Custom);
        for ruleset in [Ruleset::ENHANCED, custom] {
            let mut s = both_rows(ruleset);
            let market = s.contract.as_ref().unwrap().offered.items.len();
            let (paid, owned) = on_row(&mut s, 1, StockAction::Sell);
            assert_eq!(paid, 24_000);
            assert_eq!(owned, [(40_000, true), (40_000, false), (20_000, true)]);
            let on_offer = |s: &Shell| s.contract.as_ref().unwrap().offered.items.len();
            assert_eq!(on_offer(&s), market + 1, "back to the market");
            let (paid, owned) = on_row(&mut s, 2, StockAction::Sell);
            assert_eq!((paid, owned.len()), (3_000, 2), "the 20,000 one at 15%");
            assert!(
                owned.contains(&(40_000, true)),
                "the other damaged one stays"
            );
            assert_eq!(on_offer(&s), market + 1, "scrapped");
        }
    }
    /// SELL FIVE stays on the row picked: the two intact ones and no
    /// damaged one. The pad's quantity window counts the same two.
    #[test]
    fn enhanced_sell_five_stays_on_the_picked_row() {
        let mut s = both_rows(Ruleset::ENHANCED);
        let row = s.store_view().owned[1].key.clone();
        s.select_stock(false, row.clone());
        let run = s.stock_run(StockAction::Sell, &row, STOCK_MANY);
        assert_eq!(run.totals, [24_000, 48_000]);
        assert_eq!(run.stop, Some(StockStop::Gone));
        let quote = press_five(&mut s, StockAction::Sell);
        assert_eq!((quote.many, quote.many_delta), (2, 48_000));
        let career = s.career.as_ref().unwrap();
        assert_eq!(career.balance, 200_048_000);
        assert!(career.inventory.iter().all(|i| i.damaged));
        assert_eq!(career.inventory.len(), 2);
    }
    /// **Under Enhanced REPAIR mends the copy picked**, at 15% of its own
    /// value, and is refused on an intact row, damaged copies beside it or
    /// not.
    #[test]
    fn enhanced_repairs_the_copy_on_the_picked_row() {
        let mut s = both_rows(Ruleset::ENHANCED);
        let (paid, owned) = on_row(&mut s, 1, StockAction::Repair);
        assert_eq!((paid, owned.len()), (0, 4));
        assert_eq!(s.notice.as_deref(), Some("This copy is intact."));
        let (paid, owned) = on_row(&mut s, 0, StockAction::Repair);
        assert_eq!(paid, -6_000, "the first copy, not the last");
        assert_eq!(owned[0], (40_000, false));
        assert_eq!(owned[3], (20_000, true));
    }
    /// **Classic keeps the original's sale and repair** (`0x10004455`): an
    /// intact row sells the first damaged copy, at 15%, and REPAIR on any
    /// row mends the last.
    #[test]
    fn classic_sells_a_damaged_copy_first_and_repairs_the_last() {
        let mut s = both_rows(Ruleset::CLASSIC);
        let (paid, owned) = on_row(&mut s, 1, StockAction::Sell);
        assert_eq!(paid, 6_000);
        assert_eq!(owned, [(40_000, false), (40_000, false), (20_000, true)]);
        let (paid, owned) = on_row(&mut s, 0, StockAction::Repair);
        assert_eq!(paid, -3_000);
        assert!(owned.iter().all(|(_, damaged)| !damaged));
    }
    #[test]
    fn grouped_duplicate_preview_matches_sale_and_repair_and_mode_lock() {
        let mut s = fixture();
        s.ruleset = Ruleset::CLASSIC;
        let item = s.contract.as_ref().unwrap().offered.items[0].clone();
        let mut damaged = item.clone();
        damaged.damaged = true;
        damaged.value = 20_000;
        s.career.as_mut().unwrap().inventory = vec![item.clone(), item, damaged];
        let before = s.career.clone();
        let v = s.store_view();
        assert_eq!(s.career, before);
        assert_eq!(v.owned.len(), 2);
        assert_eq!(v.owned[0].quantity, 2);
        let sell = v
            .quotes
            .iter()
            .find(|q| q.action == StockAction::Sell)
            .unwrap();
        assert_eq!(sell.delta, 3_000);
        assert!(sell.consequence.contains("permanently"));
        let repair = v
            .quotes
            .iter()
            .find(|q| q.action == StockAction::Repair)
            .unwrap();
        assert_eq!(repair.delta, -3_000);
        s.transact_stock(StockAction::Sell, &sell.key);
        assert_eq!(s.career.as_ref().unwrap().balance, sell.after);
        assert_eq!(s.career.as_ref().unwrap().inventory.len(), 2);
        assert!(
            s.store_view()
                .quotes
                .iter()
                .find(|q| q.action == StockAction::Repair)
                .unwrap()
                .refusal
                .is_some()
        );
        s.career.as_mut().unwrap().mode = Mode::Mercenary;
        let before = s.career.clone();
        s.transact_stock(StockAction::Sell, &sell.key);
        assert_eq!(s.career, before);
    }
    /// BUY FIVE or SELL FIVE as the store's screens press it: the quote of
    /// the view drawn, up to [`STOCK_MANY`].
    fn press_five(s: &mut Shell, action: StockAction) -> StockQuote {
        let quote = s
            .store_view()
            .quotes
            .into_iter()
            .find(|q| q.action == action)
            .expect("a quote for the selection");
        s.transact_stock_up_to(action, &quote.key, STOCK_MANY);
        quote
    }
    /// A row whose copies stand apart in the list (one sold back goes to the
    /// market's end) keeps its place while any is left, bought or sold.
    #[test]
    fn a_row_with_copies_apart_keeps_its_place() {
        let mut s = market();
        s.career.as_mut().unwrap().balance = 200_000_000;
        let laser = s.contract.as_ref().unwrap().offered.items[0].clone();
        s.contract
            .as_mut()
            .unwrap()
            .offered
            .items
            .push(laser.clone());
        let place = |lines: &[StockLine]| lines.iter().position(|l| l.key.item == laser);
        s.select_stock(true, s.store_view().offered[0].key.clone());
        for left in [2, 1] {
            press(&mut s, StockAction::Buy);
            let view = s.store_view();
            assert_eq!(count(&view.offered, 56), left);
            assert_eq!(place(&view.offered), Some(0), "{left} left on offer");
        }
        let other = s.contract.as_ref().unwrap().offered.items[1].clone();
        s.career.as_mut().unwrap().inventory = vec![laser.clone(), other, laser.clone()];
        s.select_stock(false, s.store_view().owned[0].key.clone());
        press(&mut s, StockAction::Sell);
        assert_eq!(place(&s.store_view().owned), Some(0), "one left in storage");
    }
    /// **The pad's quantity window's figures** on the third row (six on
    /// offer at 9,000): each count's total to the six, stopped by the
    /// market's stock; with 30,000 to spend, three and the funds; with the
    /// storage full but one copy's room, one and the storage. Owned, the
    /// row's every copy, and none of the store's money moved by asking.
    #[test]
    fn a_stock_run_counts_to_the_first_bound() {
        let mut s = market();
        let row = s.store_view().offered[2].key.clone();
        let before = s.career.clone();
        let run = s.stock_run(StockAction::Buy, &row, usize::MAX);
        assert_eq!(
            run.totals,
            (1..=6).map(|n| -9_000 * n).collect::<Vec<_>>(),
            "six on offer"
        );
        assert_eq!(run.stop, Some(StockStop::Gone));
        assert_eq!(s.career, before, "asking moves nothing");
        let few = s.stock_run(StockAction::Buy, &row, 2);
        assert_eq!((few.totals, few.stop), (vec![-9_000, -18_000], None));
        s.career.as_mut().unwrap().balance = 30_000;
        let run = s.stock_run(StockAction::Buy, &row, usize::MAX);
        assert_eq!((run.totals.len(), run.stop), (3, Some(StockStop::Funds)));
        s.career.as_mut().unwrap().balance = 100_000;
        let each = lab::slot_cost(&row.item);
        let room = lab::used_capacity(s.career.as_ref().unwrap());
        let filler = Item {
            class: ItemClass::Ammunition,
            catalog_index: 0,
            value: 1,
            installed: None,
            damaged: false,
        };
        let fill = lab::slot_cost(&filler);
        let career = s.career.as_mut().unwrap();
        while lab::used_capacity(career) + fill + each <= STORAGE_CAPACITY {
            career.inventory.push(filler.clone());
        }
        let run = s.stock_run(StockAction::Buy, &row, usize::MAX);
        assert_eq!(run.stop, Some(StockStop::Storage), "{room} used before");
        assert!(
            !run.totals.is_empty() && run.totals.len() < 6,
            "{:?}",
            run.totals
        );
        let mut s = market();
        let row = s.store_view().offered[2].key.clone();
        s.select_stock(true, row);
        press_five(&mut s, StockAction::Buy);
        let owned = s
            .store_view()
            .owned
            .into_iter()
            .find(|l| l.key.item.catalog_index == 58)
            .expect("bought");
        let run = s.stock_run(StockAction::Sell, &owned.key, usize::MAX);
        assert_eq!(
            (run.totals.len(), run.stop),
            (owned.quantity, Some(StockStop::Gone))
        );
        assert!(run.totals.iter().all(|t| *t > 0), "a sale credits");
    }
    /// **BUY FIVE** on the third row (six on offer at 9,000): five of that
    /// row at the single price, the row still selected, the first row
    /// untouched, and the notice says five. The quote said so first.
    #[test]
    fn buy_five_buys_five_at_the_single_price_and_keeps_the_row() {
        let mut s = market();
        let row = s.store_view().offered[2].key.clone();
        s.select_stock(true, row);
        let quote = press_five(&mut s, StockAction::Buy);
        assert_eq!((quote.many, quote.many_delta), (5, -45_000), "the quote");
        let view = s.store_view();
        assert_eq!(count(&view.owned, 58), 5);
        assert_eq!(count(&view.offered, 58), 1);
        assert_eq!(count(&view.offered, 56), 2, "the first row is untouched");
        assert_eq!(view.balance, 100_000 - 45_000);
        assert_eq!(
            view.offered_selection.map(|k| k.item.catalog_index),
            Some(58)
        );
        let notice = s.notice.clone().unwrap();
        assert!(notice.contains("Bought 5"), "{notice}");
        assert!(!notice.contains(" of 5"), "{notice}");
        // Its figure is grouped in threes, as every other on the screen.
        assert_eq!(notice, "Bought 5, -45,000 C-bills.");
    }
    /// One FIVE leaves the career, the market and the selection exactly as
    /// five ONEs do, a damaged duplicate sold first included.
    #[test]
    fn a_five_is_five_ones() {
        for action in [StockAction::Buy, StockAction::Sell] {
            let after = |five: bool| {
                let mut s = market();
                s.career.as_mut().unwrap().balance = 200_000_000;
                let copy = |damaged| Item {
                    class: ItemClass::Weapon,
                    catalog_index: 58,
                    value: 9_000,
                    installed: None,
                    damaged,
                };
                s.career.as_mut().unwrap().inventory =
                    [false, true, false, false, false, false].map(copy).to_vec();
                let view = s.store_view();
                s.select_stock(true, view.offered[2].key.clone());
                s.select_stock(false, view.owned[0].key.clone());
                if five {
                    press_five(&mut s, action);
                } else {
                    for _ in 0..5 {
                        press(&mut s, action);
                    }
                }
                let view = s.store_view();
                (s.career, s.contract, view)
            };
            assert!(after(true) == after(false), "{action:?}");
        }
    }
    /// With fewer on offer than five: all there are, the notice says how
    /// many and that they were the last, and nothing of the row that took
    /// the selection is bought.
    #[test]
    fn buy_five_stops_at_the_stock_and_says_how_many() {
        let mut s = market();
        let row = s.store_view().offered[0].key.clone();
        assert_eq!(row.item.catalog_index, 56);
        s.select_stock(true, row);
        assert_eq!(s.store_view().quotes[0].many, 2, "the quote: two of five");
        press_five(&mut s, StockAction::Buy);
        let view = s.store_view();
        assert_eq!(count(&view.owned, 56), 2);
        assert_eq!(count(&view.offered, 56), 0);
        assert_eq!(count(&view.offered, 8), 1, "the next row is untouched");
        assert_eq!(view.balance, 100_000 - 80_000);
        let notice = s.notice.clone().unwrap();
        assert!(notice.contains("Bought 2 of 5"), "{notice}");
        assert!(notice.contains("last one on offer"), "{notice}");
        assert_eq!(
            view.offered_selection.map(|k| k.item.catalog_index),
            Some(8),
            "the row that took its place"
        );
    }
    /// With funds for two: two, and the notice says the funds stopped it.
    #[test]
    fn buy_five_stops_at_the_funds_and_says_so() {
        let mut s = market();
        s.career.as_mut().unwrap().balance = 20_000;
        let row = s.store_view().offered[2].key.clone();
        s.select_stock(true, row);
        assert_eq!(s.store_view().quotes[0].many, 2);
        press_five(&mut s, StockAction::Buy);
        let view = s.store_view();
        assert_eq!((count(&view.owned, 58), view.balance), (2, 2_000));
        let notice = s.notice.clone().unwrap();
        assert!(notice.contains("Bought 2 of 5"), "{notice}");
        assert!(notice.contains("Insufficient funds"), "{notice}");
        assert!(
            notice.ends_with("-18,000 C-bills. Insufficient funds: need 9,000, have 2,000."),
            "{notice}"
        );
        // And with nothing affordable it buys none, as BUY ONE refuses.
        let quote = press_five(&mut s, StockAction::Buy);
        assert!(quote.refusal.is_some() && quote.many == 0);
        assert_eq!(count(&s.store_view().owned, 58), 2);
        assert!(
            s.notice
                .as_deref()
                .unwrap()
                .starts_with("Insufficient funds")
        );
    }
    /// With storage for one more: one, and the notice says storage.
    #[test]
    fn buy_five_stops_at_the_storage_and_says_so() {
        let mut s = market();
        let slots = lab::slot_cost(&s.contract.as_ref().unwrap().offered.items[3]);
        assert!(slots >= 1);
        let filler = Item {
            class: ItemClass::Ammunition,
            catalog_index: 47,
            value: 0,
            installed: None,
            damaged: false,
        };
        let room = slots as usize;
        s.career.as_mut().unwrap().inventory =
            std::iter::repeat_n(filler, STORAGE_CAPACITY as usize - room).collect();
        let row = s.store_view().offered[2].key.clone();
        s.select_stock(true, row);
        press_five(&mut s, StockAction::Buy);
        let view = s.store_view();
        assert_eq!(count(&view.owned, 58), 1);
        let notice = s.notice.clone().unwrap();
        assert!(notice.contains("Bought 1 of 5"), "{notice}");
        assert!(notice.contains("Storage full"), "{notice}");
    }
    /// **The hold is far past the original's 200 slots**: a company with 200
    /// filled buys on, one with [`STORAGE_CAPACITY`] filled is told the
    /// figure, and that full hold comes back whole from its save.
    #[test]
    fn a_hold_past_two_hundred_slots_buys_on_and_a_full_one_survives_its_save() {
        let ammunition = |value| Item {
            class: ItemClass::Ammunition,
            catalog_index: 47,
            value,
            installed: None,
            damaged: false,
        };
        let mut s = market();
        s.career.as_mut().unwrap().inventory = vec![ammunition(0); 200];
        let row = s.store_view().offered[2].key.clone();
        s.select_stock(true, row);
        press(&mut s, StockAction::Buy);
        let view = s.store_view();
        assert_eq!(count(&view.owned, 58), 1, "{:?}", s.notice);
        assert_eq!(view.used, 200 + lab::slot_cost(&view.owned[1].key.item));

        let career = s.career.as_mut().unwrap();
        career.inventory.clear();
        // Forty kinds: the list holds a row a kind, however many of each.
        let mut kinds = (0..40).map(ammunition).cycle();
        while lab::used_capacity(career) < STORAGE_CAPACITY {
            career.inventory.push(kinds.next().unwrap());
        }
        let view = s.store_view();
        assert_eq!(view.used, STORAGE_CAPACITY);
        assert_eq!(view.owned.len(), 40);
        assert_eq!(
            view.owned.iter().map(|l| l.quantity).sum::<usize>(),
            STORAGE_CAPACITY as usize
        );
        press(&mut s, StockAction::Buy);
        let notice = s.notice.clone().unwrap();
        assert!(
            notice.contains(&format!("exceeds {} slots", grouped(STORAGE_CAPACITY))),
            "{notice}"
        );
        let root = std::env::temp_dir().join(format!("mercs-full-hold-{}", std::process::id()));
        s.store = SaveStore::new(root.clone());
        assert!(s.write_slot(AUTOSAVE).is_ok());
        let file = s.store.load(AUTOSAVE).unwrap();
        assert_eq!(file.career.inventory, s.career.as_ref().unwrap().inventory);
        let _ = std::fs::remove_dir_all(root);
    }
    /// **SELL FIVE** undoes BUY FIVE at the sale's own price, and stops at
    /// what is owned, saying how many.
    #[test]
    fn sell_five_undoes_buy_five_and_stops_at_what_is_owned() {
        let mut s = market();
        // Rich enough to replace a Mech: no sale ends the session.
        s.career.as_mut().unwrap().balance = 200_000_000;
        let row = s.store_view().offered[2].key.clone();
        s.select_stock(true, row);
        press_five(&mut s, StockAction::Buy);
        let owned = s
            .store_view()
            .owned
            .iter()
            .find(|l| l.key.item.catalog_index == 58)
            .unwrap()
            .key
            .clone();
        s.select_stock(false, owned);
        let quote = press_five(&mut s, StockAction::Sell);
        assert_eq!((quote.many, quote.many_delta), (5, 5 * 5_400));
        let view = s.store_view();
        assert_eq!(count(&view.owned, 58), 0);
        assert_eq!(count(&view.offered, 58), 6, "back on the market");
        assert_eq!(view.balance, 200_000_000 - 45_000 + 27_000);
        let notice = s.notice.clone().unwrap();
        assert!(notice.contains("Sold 5"), "{notice}");
        assert!(notice.contains("last one in storage"), "{notice}");
        // Two owned: SELL FIVE sells the two.
        s.career.as_mut().unwrap().inventory = vec![
            Item {
                class: ItemClass::Weapon,
                catalog_index: 56,
                value: 40_000,
                installed: None,
                damaged: false,
            };
            2
        ];
        let owned = s.store_view().owned[0].key.clone();
        s.select_stock(false, owned);
        press_five(&mut s, StockAction::Sell);
        assert!(s.career.as_ref().unwrap().inventory.is_empty());
        assert!(s.notice.as_deref().unwrap().contains("Sold 2 of 5"));
    }
    /// With no Mech and no money for one, the first sale ends the session:
    /// SELL FIVE sells that one and no more.
    #[test]
    fn sell_five_stops_at_the_sale_that_ends_the_session() {
        let mut s = market();
        let copy = s.contract.as_ref().unwrap().offered.items[3].clone();
        s.career.as_mut().unwrap().inventory = vec![copy; 5];
        press_five(&mut s, StockAction::Sell);
        assert!(s.cinematic().is_some());
        assert_eq!(s.career.as_ref().unwrap().inventory.len(), 4);
        assert!(s.notice.as_deref().unwrap().contains("Sold 1 of 5"));
    }
    /// In Mercenary mode the store is locked for FIVE as for ONE.
    #[test]
    fn buy_five_and_sell_five_are_locked_in_mercenary_mode() {
        let mut s = market();
        s.career.as_mut().unwrap().inventory = vec![Item {
            class: ItemClass::Weapon,
            catalog_index: 56,
            value: 40_000,
            installed: None,
            damaged: false,
        }];
        s.career.as_mut().unwrap().mode = Mode::Mercenary;
        let before = (s.career.clone(), s.contract.clone());
        for action in [StockAction::Buy, StockAction::Sell] {
            let quote = press_five(&mut s, action);
            assert!(quote.refusal.is_some() && quote.many == 0);
            assert_eq!((s.career.clone(), s.contract.clone()), before);
            assert!(s.notice.as_deref().unwrap().contains("locked"));
        }
    }
    /// **The details** of a laser, a missile launcher, an autocannon and
    /// its ammunition, from the shell's weapon table; none for equipment.
    #[test]
    fn a_weapons_details_come_from_the_weapon_table() {
        let item = |class, catalog_index| Item {
            class,
            catalog_index,
            value: 1,
            installed: None,
            damaged: false,
        };
        let shown = facts;
        fn owned(list: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
            list.iter().map(|(k, v)| (*k, (*v).to_owned())).collect()
        }
        assert_eq!(
            shown(&item(ItemClass::Weapon, 56)),
            owned(&[
                ("Technology", "Inner Sphere"),
                ("Heat", "3"),
                ("Damage", "5"),
                ("Range", "270 m"),
                ("Mass", "1.00 T"),
                ("Critical slots", "1"),
            ]),
            "the medium laser"
        );
        assert_eq!(
            shown(&item(ItemClass::Weapon, 35)),
            owned(&[
                ("Technology", "Inner Sphere"),
                ("Heat", "6"),
                ("Damage", "1 a missile"),
                ("Range", "630 m, minimum 30 m"),
                ("Mass", "10.00 T"),
                ("Critical slots", "5"),
                ("Shots a ton", "6"),
            ]),
            "the LRM 20"
        );
        assert_eq!(
            shown(&item(ItemClass::Weapon, 47)),
            owned(&[
                ("Technology", "Inner Sphere"),
                ("Heat", "3"),
                ("Damage", "10"),
                ("Range", "450 m"),
                ("Mass", "12.00 T"),
                ("Critical slots", "7"),
                ("Shots a ton", "10"),
            ]),
            "the AC/10"
        );
        assert_eq!(
            shown(&item(ItemClass::Ammunition, 47)),
            owned(&[
                ("Technology", "Inner Sphere"),
                ("Feeds", "AC/10"),
                ("Shots a ton", "10"),
                ("Mass", "1.00 T"),
                ("Critical slots", "1"),
            ]),
            "the AC/10's ammunition"
        );
        assert_eq!(
            shown(&item(ItemClass::Weapon, 23))[0],
            ("Technology", "Clan".to_owned()),
            "an ER medium laser"
        );
        assert!(shown(&item(ItemClass::Equipment, 1)).is_empty());
        // On the line the store lists.
        let s = market();
        assert_eq!(
            s.store_view().offered[0].facts,
            shown(&item(ItemClass::Weapon, 56))
        );
    }
    /// **A range's minimum is the simulation's**, in metres: the record's
    /// gate in `mercs_sim::weapon_catalog`, which no pace changes, so the
    /// line is the same in both presets. The LRMs read thirty metres; the
    /// Clan LRMs, SRMs and Streaks too, where the table has none; a PPC,
    /// whose table holds three hexes, and a medium laser show none.
    #[test]
    fn a_ranges_minimum_is_the_simulations_in_metres() {
        use mercs_sim::weapons::{WeaponPace, paced};
        let range = |catalog_index: i32| {
            let item = Item {
                class: ItemClass::Weapon,
                catalog_index,
                value: 1,
                installed: None,
                damaged: false,
            };
            facts(&item)
                .into_iter()
                .find(|(name, _)| *name == "Range")
                .map(|(_, figure)| figure)
        };
        for (index, shown) in [
            (35, "630 m, minimum 30 m"),
            (36, "630 m, minimum 30 m"),
            (37, "630 m, minimum 30 m"),
            (38, "630 m, minimum 30 m"),
            (0, "1000 m, minimum 30 m"),
            (4, "497 m, minimum 30 m"),
            (53, "540 m"),
            (56, "270 m"),
            (42, "270 m"),
        ] {
            assert_eq!(range(index).as_deref(), Some(shown), "record {index}");
        }
        // Every record: a minimum shown is the simulation's, in whole
        // metres, under every pace; none is shown where it rounds to none.
        let paces = [
            WeaponPace::Recovered,
            WeaponPace::Retimed,
            WeaponPace::Rebalanced,
            WeaponPace::Ranged,
        ];
        for index in 0..mercs_sim::weapon_catalog::CATALOG_LEN as u32 {
            let class = mercs_sim::weapon_catalog::class(index).unwrap();
            let metres = (class.minimum_range_units / mercs_sim::audio::UNITS_PER_METRE).round();
            for pace in paces {
                let paced = paced(class, Some(index), pace);
                assert_eq!(
                    paced.minimum_range_units, class.minimum_range_units,
                    "record {index} under {pace:?}"
                );
            }
            let figure = range(index as i32).unwrap();
            assert!(!figure.contains("hex"), "record {index}: {figure}");
            let minimum = figure.split_once(", minimum ").map(|(_, m)| m.to_owned());
            if metres > 0.0 {
                assert_eq!(minimum, Some(format!("{metres} m")), "record {index}");
            } else {
                assert_eq!(minimum, None, "record {index}: {figure}");
            }
        }
    }
}
