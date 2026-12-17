//! One inventory, filtered views, and quotes from the authoritative transactions.
use super::mechlab_equipment::{weapon_category, weapon_label};
use super::*;
use mercs_campaign::career::{Item, ItemClass, Offered};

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
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockQuote {
    pub action: StockAction,
    pub key: StockKey,
    pub delta: i32,
    pub after: i32,
    pub capacity_after: i32,
    pub consequence: String,
    pub refusal: Option<String>,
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
            format!("Insufficient funds: need {price}, have {balance}.")
        }
        lab::Refusal::OverCapacity { used, cost } => {
            format!("Storage full: {used} + {cost} exceeds 200 slots.")
        }
        lab::Refusal::NotRepairable => "Ammunition cannot be repaired.".into(),
        lab::Refusal::NothingToRepair => "No damaged copy is owned.".into(),
        _ => "This record is no longer available.".into(),
    }
}
fn rows(items: &[Item], state: &StockState) -> Vec<StockLine> {
    let query = state.query.to_lowercase();
    let mut rows: Vec<StockLine> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        let category = if item.class == ItemClass::Equipment {
            LabCategory::Equipment
        } else {
            weapon_category(item.catalog_index as usize)
        };
        let matches = match state.filter {
            StockFilter::All => true,
            StockFilter::Energy => category == LabCategory::Energy,
            StockFilter::Ballistic => category == LabCategory::Ballistic,
            StockFilter::Missile => category == LabCategory::Missile,
            StockFilter::Equipment => item.class == ItemClass::Equipment,
            StockFilter::Ammunition => item.class == ItemClass::Ammunition,
            StockFilter::Damaged => item.class != ItemClass::Ammunition && item.damaged,
        };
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
            continue;
        }
        if let Some(row) = rows.iter_mut().find(|r| r.key.item == *item) {
            row.quantity += 1;
            continue;
        }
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
        });
    }
    rows
}
/// The row a selection stands on: the row of its item wherever that now
/// sits (a list holds one row an item), else the first row shown. The key
/// answered is the row's own, so its index is the list's as it stands.
fn selected(rows: &[StockLine], selection: &Option<StockKey>) -> Option<StockKey> {
    selection
        .as_ref()
        .and_then(|s| rows.iter().find(|r| r.key.item == s.item))
        .or_else(|| rows.first())
        .map(|r| r.key.clone())
}
fn transact(
    career: &mut Career,
    offered: &mut Offered,
    action: StockAction,
    index: usize,
) -> Result<lab::Receipt, lab::Refusal> {
    match action {
        StockAction::Buy => lab::store_buy(career, offered, index),
        StockAction::Sell => lab::store_sell(career, offered, index),
        StockAction::Repair => lab::store_repair(career, index),
    }
}
impl Shell {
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
            let result = transact(&mut copy, &mut market, action, key.index);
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
            let price = transact(&mut priced, &mut offered.clone(), action, key.index).ok();
            let delta = price.as_ref().map_or(0, |r| r.balance_delta);
            let consequence = match action {
                StockAction::Buy => "One offered record moves into owned inventory.".into(),
                StockAction::Sell if price.as_ref().is_some_and(|r| r.destroyed) => "Sells a damaged copy at 15%; disposed of permanently. An intact selection substitutes the first damaged duplicate.".into(),
                StockAction::Sell => "One copy returns to this contract's market; credit is 60% intact or 15% damaged.".into(),
                StockAction::Repair => "Repairs the last damaged matching copy at 15% of that copy's value. Stored value is unchanged.".into(),
            };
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
                consequence,
                refusal,
            });
        }
        view
    }
    pub fn transact_stock(&mut self, action: StockAction, key: &StockKey) -> Effect {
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
        // Where the row stood in the list as the player sees it, to choose
        // its neighbour when this takes the last one.
        let stood = rows(list, &self.stock)
            .iter()
            .position(|r| r.key.item == key.item);
        match transact(career, &mut contract.offered, action, key.index) {
            Ok(receipt) => {
                // **The selection follows the item** (item 24). Clearing it
                // here sent every later press to the list's first row. The
                // row acted on stays selected while a record of it is left;
                // a repaired record is followed to the row it joins; and
                // with the last one gone, the row that took its place is
                // selected (the next one, or the last).
                let buying = action == StockAction::Buy;
                let list = if buying {
                    &contract.offered.items
                } else {
                    &career.inventory
                };
                let now = rows(list, &self.stock);
                let listed = |item: &Item| now.iter().find(|r| r.key.item == *item);
                let repaired = Item {
                    damaged: false,
                    ..key.item.clone()
                };
                let kept = listed(&key.item)
                    .or_else(|| (action == StockAction::Repair).then(|| listed(&repaired))?);
                let last_one = kept.is_none();
                let next = kept
                    .or_else(|| stood.and_then(|at| now.get(at).or(now.last())))
                    .map(|r| r.key.clone());
                if buying {
                    self.stock.offered = next;
                } else {
                    self.stock.owned = next;
                }
                // A clean lab snapshot may predate this purchase. Recreate it on
                // entry; no draft is accepted by a Store action.
                self.lab_working = None;
                self.notice = Some(format!(
                    "Transaction complete: {:+} C-bills.{}",
                    receipt.balance_delta,
                    match (last_one, action) {
                        (true, StockAction::Buy) => " That was the last one on offer.",
                        (true, StockAction::Sell) => " That was the last one in storage.",
                        _ => "",
                    }
                ));
                if action == StockAction::Sell {
                    self.check_replacement_mech();
                }
                Effect::None
            }
            Err(why) => self.refuse(stock_refusal(why)),
        }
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
    #[test]
    fn grouped_duplicate_preview_matches_sale_and_repair_and_mode_lock() {
        let mut s = fixture();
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
}
