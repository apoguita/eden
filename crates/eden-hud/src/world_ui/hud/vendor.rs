//! The merchant window (`eden_client::vendor`, `eden_ui::game::vendor`): the
//! link's service messages (`ItemMessage::Service`) into the session, the
//! window following its pages, and Buy out as `CtoS 77`, Sell as `77`, or
//! `74` for a whole stack (`vendor::gives_whole_stacks`). **Real
//! sends** on the item path, one tracing line each, as the NPC dialog's
//! replies. The crafter's page
//! counts the basic bags' materials
//! (`craft::ElementCache`) at each projection and sends Craft as `CtoS 77`.
//!
//! Eden-original glue; the rules are `eden_client::vendor`'s.

use eden_feeds::wire_release::release_all;
use std::collections::BTreeMap;

use eden_client::agent_text::names;
use eden_client::inventory::ItemOrder;
use eden_client::inventory::naming::{self, ItemTables};
use eden_client::inventory::{BASIC_BAG_SLOTS, Item};
use eden_client::ui_art::ItemDye;
use eden_client::ui_forms::UiForms;
use eden_client::ui_strings::{StringKey, StringService, WireHandle};
use eden_client::vendor::acct_name as acct_name_rules;
use eden_client::vendor::bags::{self, HeaderText};
use eden_client::vendor::craft::{self, CraftClick, ElementCache, Funds};
use eden_client::vendor::guild_faction as guild_faction_rules;
use eden_client::vendor::guild_register as guild_register_rules;
use eden_client::vendor::guild_service as guild_service_rules;
use eden_client::vendor::guild_tabard as guild_tabard_rules;
use eden_client::vendor::trader::{self, TraderPage, TraderState};
use eden_client::vendor::unlock_skill as unlock_skill_rules;
use eden_client::vendor::{self, ServiceUpdate, VendorEvent, VendorSession, service};
use eden_link::game::{CharacterMisc, ItemMessage, TransactionEvent, WordList};
use eden_ui::game::vendor::craft::{CELLS, CellView, CraftView};
use eden_ui::game::vendor::{
    BagView, HeaderView, PageKind, PageView, ProfessionsView, RowView, VendorNotify, VendorView,
    VendorWindow,
};
use eden_ui::game::{Notify, Resources, Tree, UiSound};

use eden_feeds::inventory_feed::InventoryHost;

/// A player-inventory page's item filter.
#[derive(Clone, Copy, Debug)]
enum RowFilter {
    /// The Sell page's (none).
    All,
    /// The trader's Sell page, by catalog (`trader::takes`).
    Catalog(u32),
    /// The customize filter (`vendor::customize`).
    Customize,
}

/// The page kind Eden draws for a service (the others `Pending`).
const fn kind_of(service: u8) -> Option<PageKind> {
    match service {
        service::BUY => Some(PageKind::Buy),
        service::COLLECT => Some(PageKind::Collect),
        service::CRAFT => Some(PageKind::Craft),
        service::SELL => Some(PageKind::Sell),
        service::TRADE_BUY => Some(PageKind::TradeBuy),
        service::TRADE_SELL => Some(PageKind::TradeSell),
        service::CUSTOMIZE => Some(PageKind::Customize),
        _ => None,
    }
}

/// The quotes kept between two takes.
const MAX_QUOTES: usize = 16;

/// The session and its window.
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools, reason = "independent host switches")]
pub struct VendorHost {
    /// The last quoted item (`StoC QuotedItemPrice`'s
    /// `itemid`), for the Info window's "Quoted Item".
    quoted: Option<u32>,
    /// OURS: the last quote's item and price, and how many transactions
    /// succeeded, for a Python script.
    script: [u32; 4],
    session: VendorSession,
    window: Option<VendorWindow>,
    /// The shown pages' indices into the session's, and the active one.
    active: usize,
    /// The selected row of the active page.
    selected: Option<usize>,
    /// The selected row's item, kept across a list that changes under it.
    selected_id: Option<u32>,
    /// The next rows drawn select their first ([`first_selected`] pages).
    pick_first: bool,
    /// The detail's quantity and its maximum (the last view's).
    quantity_max: u32,
    /// The detail's quantity.
    quantity: u32,
    /// A service error for the next frame's error box.
    pending_error: Option<u32>,
    /// A sale waits for the confirm to open.
    asking: bool,
    /// GWToolbox's `disable_gold_selling_confirmation`.
    skip_gold_confirm: bool,
    /// The equipped group is shown (its button keeps no pref).
    equipped_shown: bool,
    /// The bag prefs `0x3d` … `0x4f` (`bags::BAG_PREFS`) as last read.
    bag_flags: [bool; bags::BAG_PREFS.len()],
    /// Pref writes for the Options model (the pref flag set).
    pref_writes: Vec<(u8, bool)>,
    /// The controlled agent's primary profession
    /// (the controlled agent's primary profession), for the
    /// trader's preselect.
    primary: Option<u8>,
    /// The group headers' composed texts, by (bag, bag item, empty).
    headers: BTreeMap<(u8, Option<u32>, bool), StringKey>,
    /// Sounds for the window.
    sounds: Vec<u32>,
    /// Item names submitted for the open window, by (item, count override),
    /// released when it closes.
    names: BTreeMap<(u32, u16), StringKey>,
    handles: Vec<WireHandle>,
    /// The detail's description (`TxtDesc`): its item and count override,
    /// and its handle (`None`: empty); released when the selection moves.
    desc: Option<(u32, u16, Option<WireHandle>)>,
    /// The active page's rows as the last frame drew them.
    drawn: Vec<DrawnRow>,
    /// The `247 TradeQuote`s since the last
    /// [`Self::take_quotes`] (the Materials window's `kVendorQuote`).
    quotes: Vec<(u32, u32)>,
    /// A trader trade succeeded (`204` on a trader
    /// page) since the last [`Self::take_trader_success`].
    trader_success: bool,
    dirty: bool,
    orders: Vec<ItemOrder>,
    /// GWToolbox's bulk trader transaction (`bulk`).
    bulk: bulk::BulkHost,
    /// character stat 0xd (`craft::CRAFT_STAT`), the crafter's second cost.
    craft_stat: u32,
    /// The basic bags' materials at the last projection (the crafter's).
    cache: ElementCache,
    /// The guild lord's Add Service page (service 5).
    guild: guild_service::GuildServiceHost,
    /// The Priest of Balthazar's skill unlock page (service 16).
    unlock: unlock_skill::UnlockSkillHost,
    /// The guild emblemer's tabard designer (service 9).
    tabard: guild_tabard::TabardHost,
    /// The Guild Registrar's page (service 8).
    register: guild_register::GuildRegisterHost,
    /// The faction donation page (service 6).
    faction: guild_faction::GuildFactionHost,
    /// The account-name page (service 0).
    acct: acct_name::AcctNameHost,
    /// The collector page's `197` text, submitted once (`None`: not yet).
    collect_text: Option<StringKey>,
    /// Each page's opening for the NPC speech (`kVendorWindow`): its
    /// service, the session's agent and a collector's coded text.
    speech_pages: Vec<(u8, u32, Option<eden_client::ui_strings::WireText>)>,
    /// Its need-more text and the count it was composed for.
    collect_need: Option<(u32, StringKey)>,
    /// The collector page's need and the matching stacks `(id, count)` as
    /// the last frame counted them (the exchange's give).
    collect_give: (u32, Vec<(u32, u16)>),
    /// GWToolbox's merchant filters on the Sell page.
    merchant_filters: eden_client::qol::merchant::MerchantPrefs,
    /// The weapon sets' items.
    merchant_sets: Vec<u32>,
}

mod acct_name;
mod bulk;
mod guild_faction;
pub(crate) use guild_faction::PlayerSide as FactionPlayer;
mod guild_register;
mod guild_service;
mod guild_tabard;
#[cfg(test)]
mod itemtip_tests;
mod shot;
pub use shot::ItemTipShot;
mod unlock_hero;
mod unlock_item;
mod unlock_skill;

/// The pages whose item list selects the first row added (the merchant's, the
/// crafter's and the trader's buy list). The player-inventory pages and the
/// collector's list open with nothing chosen.
fn first_selected(kind: PageKind) -> bool {
    matches!(kind, PageKind::Buy | PageKind::Craft | PageKind::TradeBuy)
}

/// One drawn row's facts, for the action.
#[derive(Clone, Copy, Debug)]
struct DrawnRow {
    id: u32,
    /// The item's value.
    value: u32,
    /// The item count: a sale of all of it is `CtoS 74`
    /// (`vendor::gives_whole_stacks`).
    count: u16,
    /// `ItemData.flags`.
    flags: u32,
    /// In the equipped group.
    equipped: bool,
    /// The item formula (the crafter's rows).
    formula: Option<u32>,
    /// The item formula multiplier.
    multiplier: u32,
}

/// One bag group of a player-inventory page.
#[derive(Clone, Copy, Debug)]
struct Group {
    /// bag slot (`bags::ORDER`).
    bag: u8,
    /// The item that is the bag (the bag item id).
    bag_item: Option<u32>,
    /// Its button is enabled (the bag exists; equipped always).
    enabled: bool,
    /// Its button is checked: the group is shown.
    checked: bool,
    /// Its first row and its row count (0 while hidden).
    first: usize,
    count: usize,
}

impl VendorHost {
    /// One item-feed message.
    pub fn pump(&mut self, m: &ItemMessage) {
        // `15` / `28`: the account's features and skill unlocks, the Priest of
        // Balthazar's page's.
        if let ItemMessage::Account(a) = m {
            self.unlock.pump_account(a);
            return;
        }
        let ItemMessage::Service(c) = m else {
            // An inventory or gold change: the open window re-reads (the Sell
            // list).
            if !self.session.pages().is_empty() {
                self.dirty = true;
            }
            return;
        };
        if self.service_page(c) {
            return;
        }
        // `132` also gathers for the item page.
        if let CharacterMisc::Words {
            list: WordList::ItemList,
            words,
        } = c
        {
            self.unlock.gather_items(words);
        }
        if let CharacterMisc::ServiceBegin { .. } = c {
            // A new dialog's tabs start empty.
            self.unlock.begin_offers();
        }
        if let Some(update) = service_update(c) {
            self.apply(update);
        }
    }

    /// The messages of a service page with its own window: opening one, its
    /// lists and answers. `false`: the merchant session's message.
    #[expect(clippy::too_many_lines, reason = "one arm per service message")]
    fn service_page(&mut self, c: &CharacterMisc) -> bool {
        // The guild lord's page (service 5): its own window, which replaces
        // a merchant's (the client's is the same dialog).
        match c {
            CharacterMisc::ServiceGuildAdd {
                transaction: guild_service_rules::SERVICE,
                values: [offered, owned],
            } => {
                self.take_over(guild_service_rules::SERVICE);
                self.guild.open(*offered, *owned);
            }
            // The Priest of Balthazar's skill page (service 16): its own
            // window; its list comes on the skill feed (`pump_skills`).
            CharacterMisc::ServiceBasic {
                transaction: unlock_skill_rules::SERVICE,
                ..
            } => {
                self.take_over(unlock_skill_rules::SERVICE);
                self.unlock.open();
                self.unlock.offer(unlock_skill_rules::SERVICE);
            }
            // The Priest's Unlock Hero / Unlock Item services (14,
            // 15): tabs of the skill page's dialog (the item
            // and hero pages); not merchant pages.
            CharacterMisc::ServiceBasic {
                transaction: unlock_skill_rules::UNLOCK_HERO | unlock_skill_rules::UNLOCK_ITEM,
                ..
            } => {
                if let CharacterMisc::ServiceBasic { transaction, .. } = c {
                    self.unlock.offer(*transaction);
                }
            }
            // The guild emblemer's tabard designer (service 9): its own
            // window, the service's value the price.
            CharacterMisc::ServiceBasic {
                transaction: guild_tabard_rules::SERVICE,
                value,
            } => {
                self.take_over(guild_tabard_rules::SERVICE);
                self.tabard.open(*value);
            }
            // The Guild Registrar (service 8): its own window, the service's
            // value the price.
            CharacterMisc::ServiceBasic {
                transaction: guild_register_rules::SERVICE,
                value,
            } => {
                self.take_over(guild_register_rules::SERVICE);
                self.register.open(*value);
            }
            // The account-name page (service 0): its own window.
            CharacterMisc::ServiceBasic {
                transaction: acct_name_rules::SERVICE,
                ..
            } => {
                self.take_over(acct_name_rules::SERVICE);
                self.acct.open();
            }
            CharacterMisc::Transaction {
                event: TransactionEvent::ServiceSuccess,
                transaction: acct_name_rules::SERVICE,
            } => {
                self.acct.on_success();
            }
            CharacterMisc::ServiceError {
                transaction: acct_name_rules::SERVICE,
                error,
            } => {
                self.acct.on_error(*error);
            }
            CharacterMisc::Transaction {
                event: TransactionEvent::ServiceSuccess,
                transaction: guild_register_rules::SERVICE,
            } => {
                self.register.on_success();
            }
            // The faction donation page (service 6):
            // its own window, the faction its letter's.
            CharacterMisc::ServiceGuildFaction {
                transaction: guild_faction_rules::SERVICE,
                faction,
            } => {
                self.take_over(guild_faction_rules::SERVICE);
                self.faction.open(*faction);
            }
            CharacterMisc::Transaction {
                event: TransactionEvent::ServiceSuccess,
                transaction: guild_faction_rules::SERVICE,
            } => {
                self.faction.on_answer(None);
            }
            CharacterMisc::ServiceError {
                transaction: guild_faction_rules::SERVICE,
                error,
            } => {
                self.faction.on_answer(Some(*error));
            }
            CharacterMisc::ServiceError {
                transaction: guild_register_rules::SERVICE,
                error,
            } => {
                self.register.on_error(*error);
            }
            CharacterMisc::Transaction {
                event: TransactionEvent::ServiceSuccess,
                transaction: guild_tabard_rules::SERVICE,
            } => {
                self.tabard.on_success();
            }
            CharacterMisc::ServiceError {
                transaction: guild_tabard_rules::SERVICE,
                error,
            } => {
                self.tabard.on_error(*error);
            }
            CharacterMisc::Transaction {
                event: TransactionEvent::ServiceSuccess,
                transaction: unlock_skill_rules::SERVICE,
            } => {
                self.unlock.on_success();
            }
            CharacterMisc::ServiceError {
                transaction: unlock_skill_rules::SERVICE,
                error,
            } => {
                self.unlock.on_error(*error);
            }
            // The hero page's list and answers (service 14).
            CharacterMisc::HeroList { heroes, .. } => {
                self.unlock.hero_list(heroes);
            }
            CharacterMisc::Transaction {
                event: TransactionEvent::ServiceSuccess,
                transaction: unlock_skill_rules::UNLOCK_HERO,
            } => {
                self.unlock.on_hero_success();
            }
            CharacterMisc::ServiceError {
                transaction: unlock_skill_rules::UNLOCK_HERO,
                error,
            } => {
                self.unlock.on_hero_error(*error);
            }
            // The item page's answers (service 15).
            CharacterMisc::Transaction {
                event: TransactionEvent::ServiceSuccess,
                transaction: unlock_skill_rules::UNLOCK_ITEM,
            } => {
                self.unlock.on_item_success();
            }
            CharacterMisc::ServiceError {
                transaction: unlock_skill_rules::UNLOCK_ITEM,
                error,
            } => {
                self.unlock.on_item_error(*error);
            }
            CharacterMisc::ServiceUnlock { values: [old, new] } => {
                self.unlock.replace_item(*old, *new);
            }
            // `133` ends the item page's list.
            CharacterMisc::Transaction {
                event: TransactionEvent::ItemListFinalize,
                transaction,
            } => {
                self.unlock.finalize_items(*transaction);
            }
            CharacterMisc::Transaction {
                event: TransactionEvent::ServiceSuccess,
                transaction: guild_service_rules::SERVICE,
            } => {
                self.guild.on_success();
            }
            CharacterMisc::ServiceError {
                transaction: guild_service_rules::SERVICE,
                error,
            } => {
                self.guild.on_error(*error);
            }
            _ => return false,
        }
        true
    }

    /// A service window of its own (`service`) replaces the merchant's and
    /// every other service's.
    fn take_over(&mut self, service: u8) {
        self.session.close();
        self.drop_pages(Some(service));
        self.dirty = true;
    }

    /// Every service page goes, but `keep`'s.
    fn drop_pages(&mut self, keep: Option<u8>) {
        if keep != Some(guild_service_rules::SERVICE) {
            self.guild.drop_page();
        }
        if keep != Some(unlock_skill_rules::SERVICE) {
            self.unlock.drop_page();
        }
        if keep != Some(guild_tabard_rules::SERVICE) {
            self.tabard.drop_page();
        }
        if keep != Some(guild_register_rules::SERVICE) {
            self.register.drop_page();
        }
        if keep != Some(acct_name_rules::SERVICE) {
            self.acct.drop_page();
        }
        if keep != Some(guild_faction_rules::SERVICE) {
            self.faction.drop_page();
        }
    }

    /// The pages opened since the last call, for the NPC speech: service,
    /// agent, a collector's coded text.
    pub fn take_speech_pages(
        &mut self,
    ) -> Vec<(u8, u32, Option<eden_client::ui_strings::WireText>)> {
        std::mem::take(&mut self.speech_pages)
    }

    /// The merchant window is open (GWToolbox's `Vendor` frame).
    pub const fn is_open(&self) -> bool {
        self.window.is_some()
    }

    /// The hovered row's item tip (every page kind: merchant,
    /// trader, rune trader, crafter, collector) and the row's absolute rect,
    /// for the inventory host's one item tip.
    pub fn tip_item(
        &self,
        tree: &Tree,
    ) -> Option<(eden_feeds::inventory_feed::TipItems, eden_ui::game::Rect)> {
        let (item, rect) = self.window.as_ref()?.hovered_item(tree)?;
        Some((eden_feeds::inventory_feed::TipItems::One(item), rect))
    }

    /// The open trader's Buy page items
    /// (`GetMerchantItems(TraderBuy)`); empty without one.
    pub fn trader_buy_items(&self) -> Vec<u32> {
        self.trader_items(vendor::service::TRADE_BUY)
    }

    /// The open trader's Sell-page items (the
    /// player's own, `GetMerchantItems(TraderSell)`), as
    /// [`Self::trader_buy_items`].
    pub fn trader_sell_items(&self) -> Vec<u32> {
        self.trader_items(vendor::service::TRADE_SELL)
    }

    fn trader_items(&self, service: u8) -> Vec<u32> {
        self.session
            .pages()
            .iter()
            .find(|p| p.service == service)
            .map_or_default(|p| match &p.trader {
                Some(t) if !t.rows.is_empty() => t.rows.iter().map(|&(item, _)| item).collect(),
                _ => p.items.clone(),
            })
    }

    /// The quotes since the last call.
    pub fn take_quotes(&mut self) -> Vec<(u32, u32)> {
        std::mem::take(&mut self.quotes)
    }

    /// `kVendorTransComplete` since the last call.
    pub fn take_trader_success(&mut self) -> bool {
        std::mem::take(&mut self.trader_success)
    }

    /// OURS: the open merchant's pages, and the last quote's item and price, how
    /// many quotes came and how many transactions succeeded, for a Python script.
    pub fn script_pages(&self) -> (&[vendor::Page], [u32; 4]) {
        (self.session.pages(), self.script)
    }

    /// The session's pages (tests).
    /// The last quoted item.
    pub const fn quoted(&self) -> Option<u32> {
        self.quoted
    }

    #[cfg(test)]
    pub fn page_count(&self) -> usize {
        self.session.pages().len()
    }

    fn apply(&mut self, update: ServiceUpdate) {
        if let ServiceUpdate::Quote { item, price } = &update {
            self.quoted = Some(*item);
            let [_, _, quotes, done] = self.script;
            self.script = [*item, *price, quotes.wrapping_add(1), done];
            self.bulk_quote(*item, *price);
            // Kept for the Materials window (a few:
            // one quote is asked at a time).
            if self.quotes.len() < MAX_QUOTES {
                self.quotes.push((*item, *price));
            }
        }
        match self.session.apply(update) {
            Some(VendorEvent::Page { new, index }) => {
                let page = self.session.pages().get(index);
                let service = page.map(|p| p.service);
                let drawn = service.and_then(kind_of).is_some();
                if let (Some(page), Some(agent)) = (page, self.session.agent())
                    && self.speech_pages.len() < MAX_QUOTES
                {
                    let text = page.collect.as_ref().and_then(|(_, t)| t.clone());
                    self.speech_pages.push((page.service, agent, text));
                }
                tracing::info!(?service, new, drawn, "merchant page");
                if new {
                    // A new session's window replaces the guild page's.
                    self.drop_pages(None);
                    self.collect_text = None;
                    self.collect_need = None;
                    self.active = 0;
                    self.selected = None;
                    self.selected_id = None;
                    self.pick_first = true;
                    self.equipped_shown = false;
                }
            }
            Some(VendorEvent::Succeeded { service, sound }) => {
                tracing::info!(service, "merchant: StoC 204 ServiceSuccess");
                let [.., done] = &mut self.script;
                *done = done.wrapping_add(1);
                if matches!(
                    service,
                    vendor::service::TRADE_BUY | vendor::service::TRADE_SELL
                ) {
                    self.trader_success = true;
                    self.bulk_complete();
                }
                self.sounds.extend(sound);
            }
            Some(VendorEvent::Failed { service, text }) => {
                tracing::warn!(service, text, "merchant: StoC 198 ServiceError");
                self.pending_error = Some(text);
            }
            // A service error: the box, then the window's reset to idle.
            Some(VendorEvent::TraderFailed { service, failure }) => {
                tracing::warn!(service, failure.text, "trader: StoC 198 ServiceError");
                self.pending_error = Some(failure.text);
                self.bulk_reject();
                if let Some(c) = failure.cancel {
                    tracing::info!(?c, "trader: CtoS 75 OrderTransactCancel sent");
                    self.orders.push(ItemOrder::Transact(c.order()));
                }
            }
            // A trader page's reset on a new list (`CtoS 75`).
            Some(VendorEvent::Send(c)) => {
                tracing::info!(?c, "trader: CtoS sent");
                self.orders.push(ItemOrder::Transact(c.order()));
            }
            Some(VendorEvent::Traded) | None => {}
        }
        self.dirty = true;
    }

    /// The shown pages: the session's of a kind Eden draws.
    fn shown(&self) -> Vec<(usize, PageKind)> {
        self.session
            .pages()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| kind_of(p.service).map(|k| (i, k)))
            .collect()
    }

    /// The active page's items, and on a player-inventory page its groups.
    fn rows_of(&self, inventory: &InventoryHost) -> (Vec<u32>, Vec<Group>) {
        let shown = self.shown();
        let Some(&(index, kind)) = shown.get(self.active) else {
            return (Vec::new(), Vec::new());
        };
        let ids = match kind {
            PageKind::Buy | PageKind::Craft | PageKind::Collect => self
                .session
                .pages()
                .get(index)
                .map_or_default(|p| p.items.clone()),
            // A row whose item's profession (`346`) is not the checked one hides.
            PageKind::TradeBuy => self
                .session
                .pages()
                .get(index)
                .and_then(|p| p.trader.as_ref())
                .map_or_default(|t| {
                    t.rows
                        .iter()
                        .map(|r| r.0)
                        .filter(|&id| inventory.item(id).is_none_or(|i| t.row_shown(i.profession)))
                        .collect()
                }),
            PageKind::Sell => return self.groups_of(inventory, RowFilter::All),
            PageKind::TradeSell => {
                let catalog = self
                    .session
                    .pages()
                    .get(index)
                    .and_then(|p| p.trader.as_ref())
                    .map_or(0, |t| t.catalog);
                return self.groups_of(inventory, RowFilter::Catalog(catalog));
            }
            PageKind::Customize => return self.groups_of(inventory, RowFilter::Customize),
        };
        (ids, Vec::new())
    }

    /// Per group in `bags::ORDER` its button, and the items of each checked
    /// group (every item but type 6, and the page's item filter:
    /// [`RowFilter`]).
    fn groups_of(&self, inventory: &InventoryHost, filter: RowFilter) -> (Vec<u32>, Vec<Group>) {
        let mut ids = Vec::new();
        let mut groups = Vec::with_capacity(bags::ORDER.len());
        for bag in bags::ORDER {
            let (items, bag_item) = if bag == bags::EQUIPPED {
                (inventory.equipped_items(), None)
            } else {
                inventory.bag_contents(bag)
            };
            let present = bag == bags::EQUIPPED || bag_item.is_some();
            let checked = bags::initially_checked(bag, present, self.equipped_shown, |pref| {
                bags::BAG_PREFS
                    .iter()
                    .position(|&p| p == pref)
                    .and_then(|i| self.bag_flags.get(i))
                    .copied()
                    .unwrap_or(false)
            });
            let first = ids.len();
            if checked {
                ids.extend(items.into_iter().filter(|&id| {
                    inventory.item(id).is_some_and(|i| {
                        i.data.item_type != vendor::SELL_UNLISTED_TYPE
                            && match filter {
                                // GWToolbox's `OnAddItemToWindow`
                                // on the Sell list (tab `0xb`).
                                RowFilter::All => !self.merchant_filters.hides(
                                    &eden_client::qol::merchant::MerchantItem::of(
                                        i,
                                        self.merchant_sets.contains(&id),
                                    ),
                                    inventory.merchant_hidden(),
                                ),
                                RowFilter::Catalog(c) => trader::takes(c, filter_item(i)),
                                RowFilter::Customize => {
                                    vendor::customize::can_customize(i.data.flags, i.quantity)
                                }
                            }
                    })
                }));
            }
            groups.push(Group {
                bag,
                bag_item,
                enabled: present,
                checked,
                first,
                count: ids.len().saturating_sub(first),
            });
        }
        (ids, groups)
    }

    /// The window follows the session.
    #[allow(clippy::too_many_lines, reason = "one projection of the active page")]
    pub fn frame(
        &mut self,
        tree: &mut Tree,
        forms: Option<&UiForms>,
        service: &mut StringService,
        inventory: &InventoryHost,
        name_of: impl Fn(u32) -> Option<StringKey>,
        tables: &dyn ItemTables,
    ) {
        let gold = inventory.character_gold();
        let title = self
            .session
            .agent()
            .and_then(&name_of)
            .unwrap_or(StringKey::Id(UNKNOWN_NAME));
        self.guild.frame(tree, forms, title, gold);
        self.unlock.frame(
            tree,
            forms,
            title,
            Some(unlock_skill::ItemInputs {
                service,
                inventory,
                tables,
            }),
        );
        self.tabard.frame(tree, forms, title, gold);
        self.register.frame(tree, forms, title, gold);
        self.acct.frame(tree, title);
        self.faction.frame(tree, service, title);
        // The Ctrl+quote prompt and its loop.
        self.bulk_frame(tree, inventory);
        let shown = self.shown();
        if shown.is_empty() {
            if let Some(w) = self.window.take() {
                w.close(tree);
            }
            self.release(service);
            return;
        }
        if !std::mem::take(&mut self.dirty) && self.window.is_some() {
            return;
        }
        self.trader_sell_upkeep(inventory);
        // A new Buy list checks the primary profession's button.
        if let Some(page) = self.session.trader_mut(service::TRADE_BUY) {
            page.preselect(self.primary);
        }
        self.active = self.active.min(shown.len().saturating_sub(1));
        let Some(&(index, kind)) = shown.get(self.active) else {
            return;
        };
        let factor = self
            .session
            .pages()
            .get(index)
            .map_or(vendor::DEFAULT_FACTOR, |p| p.factor);
        let trader = self
            .session
            .pages()
            .get(index)
            .and_then(|p| p.trader.clone());
        // Every row's count override: the trader pages', none on the
        // merchant's.
        let count = trader
            .as_ref()
            .map_or(0, |t| u16::try_from(t.count_override).unwrap_or(u16::MAX));
        let (ids, groups) = self.rows_of(inventory);
        let equipped: Vec<u32> = groups
            .iter()
            .filter(|g| g.bag == bags::EQUIPPED)
            .flat_map(|g| ids.iter().skip(g.first).take(g.count).copied())
            .collect();
        if kind == PageKind::Craft {
            self.cache = element_cache(inventory);
        }
        let mut rows = Vec::with_capacity(ids.len());
        self.drawn.clear();
        for &id in &ids {
            let Some(item) = inventory.item(id) else {
                continue;
            };
            self.drawn.push(DrawnRow {
                id,
                value: item.data.value,
                count: item.quantity,
                flags: item.data.flags,
                equipped: equipped.contains(&id),
                formula: craft::formula_of(item),
                multiplier: craft::formula_multiplier(item),
            });
            let name = if let Some(&k) = self.names.get(&(id, count)) {
                k
            } else {
                let key = naming::coded_name(item, vendor::name_flags(u32::from(count)), count)
                    .map_or(StringKey::Id(0), |w| {
                        let handle = service.submit_wire(w);
                        self.handles.push(handle);
                        StringKey::Wire(handle)
                    });
                self.names.insert((id, count), key);
                key
            };
            let price = match kind {
                PageKind::Buy => vendor::buy_unit_price(factor, item.data.value),
                PageKind::Sell => vendor::sell_unit_price(item.data.value),
                // The list's value for the row; a sale's price is the quote.
                PageKind::TradeBuy => trader
                    .as_ref()
                    .and_then(|t| t.rows.iter().find(|r| r.0 == id))
                    .map_or(0, |r| r.1),
                PageKind::TradeSell => trader.as_ref().and_then(|t| t.price_of(id)).unwrap_or(0),
                // The recipe's gold for one.
                PageKind::Craft => craft::formula_of(item)
                    .and_then(craft::formula_def)
                    .map_or(0, |d| d.gold),
                // The page's flat price.
                PageKind::Customize => self.session.pages().get(index).map_or(0, |p| p.price),
                // A reward has no price: the trophy pays.
                PageKind::Collect => 0,
            };
            rows.push((
                RowView {
                    item: id,
                    name,
                    icon: Some((
                        item.data.file_id,
                        ItemDye {
                            flags: item.data.flags,
                            color: item.data.color,
                            material: item.data.material,
                        },
                    )),
                    price,
                    count: matches!(kind, PageKind::Sell | PageKind::TradeSell)
                        .then_some(item.quantity),
                    craft: (kind == PageKind::Craft)
                        .then(|| craft_view(item, 1, &self.cache, self.craft_stat))
                        .flatten(),
                },
                item.data.flags,
                item.quantity,
            ));
        }
        // The selection follows its item when the list changes (a group
        // hidden or shown; an item no longer listed leaves nothing selected).
        if let Some(id) = self.selected_id {
            self.selected = self.drawn.iter().position(|r| r.id == id);
        }
        // The item lists select the first row added: a page opens with its
        // first item chosen.
        if std::mem::take(&mut self.pick_first) && !rows.is_empty() {
            if self.selected.is_none() && first_selected(kind) {
                self.selected = Some(0);
            }
        } else if rows.is_empty() {
            self.pick_first = self.selected.is_none();
        }
        self.selected = self.selected.filter(|&s| s < rows.len());
        self.selected_id = self.selected.and_then(|s| self.drawn.get(s)).map(|r| r.id);
        let (bag_views, headers) = self.groups_view(&groups, service, inventory);
        let chosen = self.selected.and_then(|s| rows.get(s));
        // Buy's quantity follows the gold; a sale runs to the stack.
        let (max, quantity_shown) = match (kind, chosen) {
            (PageKind::Buy, Some((r, flags, _))) => {
                let q = vendor::buy_quantity(r.price, gold, *flags);
                (q.max, q.shown)
            }
            (PageKind::Sell, Some((_, _, count))) => (u32::from(*count), *count > 1),
            // The edit's maximum, shown past one.
            (PageKind::Craft, Some((r, ..))) => {
                let max = self.craft_max(inventory.item(r.item), gold);
                (max, max > 1)
            }
            _ => (1, false),
        };
        self.quantity_max = max.max(1);
        self.quantity = self.quantity.clamp(1, max.max(1));
        let collect = (kind == PageKind::Collect)
            .then(|| self.collect_state(index, inventory, service))
            .flatten();
        let action_enabled = match (kind, chosen) {
            // The gate: nothing still needed and a reward. Eden: a trophy the
            // item store has not seen yet (no icon) waits; its need would read
            // 0 and send an empty exchange.
            (PageKind::Collect, Some(_)) => collect.as_ref().is_some_and(|c| {
                c.trophy.is_none_or(|(icon, _)| icon.is_some())
                    && vendor::collect::action_enabled(c.remaining, true)
            }),
            (PageKind::Buy, Some((r, ..))) => {
                vendor::can_afford(r.price.saturating_mul(self.quantity), gold)
            }
            (PageKind::Sell, Some(_)) => true,
            // Affordable at all.
            (PageKind::Craft, Some((r, ..))) => self.craft_max(inventory.item(r.item), gold) != 0,
            (PageKind::TradeBuy | PageKind::TradeSell, _) => {
                trader.as_ref().is_some_and(|t| t.can_transact(gold))
            }
            (PageKind::Customize, Some((r, flags, quantity))) => vendor::customize::action_enabled(
                true,
                vendor::customize::can_customize(*flags, *quantity),
                gold,
                r.price,
            ),
            _ => false,
        };
        // The trader's detail is the quote (the trade-quote message shows it,
        // the reset to idle hides it); the merchant's is the selection.
        let held = trader.as_ref().is_some_and(|t| {
            matches!(
                t.state,
                TraderState::HaveQuote | TraderState::TransactPending
            )
        });
        let (detail_shown, detail_price) = match (kind, chosen) {
            (PageKind::TradeBuy | PageKind::TradeSell, _) => {
                (held, trader.as_ref().map_or(0, |t| t.price))
            }
            (_, Some((r, ..))) => (true, r.price.saturating_mul(self.quantity)),
            _ => (false, 0),
        };
        let detail_craft = chosen
            .filter(|_| kind == PageKind::Craft)
            .and_then(|(r, ..)| inventory.item(r.item))
            .and_then(|item| craft_view(item, self.quantity, &self.cache, self.craft_stat));
        let desc_item = self.selected_id.filter(|_| detail_shown);
        let detail_desc = self.detail_desc(desc_item, count, service, inventory, tables);
        let quote = kind.is_trader().then(|| {
            trader
                .as_ref()
                .is_some_and(|t| t.quote_enabled(chosen.map(|(_, _, count)| u32::from(*count))))
        });
        let view = VendorView {
            title,
            tabs: shown.iter().map(|&(_, k)| k).collect(),
            active: self.active,
            page: PageView {
                kind,
                rows: rows.into_iter().map(|(r, ..)| r).collect(),
                selected: self.selected,
                quantity: self.quantity,
                quantity_shown,
                action_enabled,
                gold,
                bags: bag_views,
                headers,
                detail_shown,
                detail_price,
                detail_desc,
                quote,
                help: trader.as_ref().and_then(TraderPage::help),
                professions: trader
                    .as_ref()
                    .filter(|t| kind == PageKind::TradeBuy && t.has_professions())
                    .map(|t| ProfessionsView {
                        checked: t.profession_checked,
                    }),
                detail_craft,
                collect,
            },
        };
        match self.window.as_mut() {
            Some(w) => w.update(tree, forms, &view),
            None => self.window = Some(VendorWindow::open(tree, forms, &view)),
        }
        self.bulk_help(tree, service);
        let confirm = std::mem::take(&mut self.asking)
            .then_some(self.selected_id)
            .flatten()
            .map(|item| self.confirm_text(item, service, inventory));
        if let Some(w) = self.window.as_mut() {
            for file_id in self.sounds.drain(..) {
                w.play(tree, UiSound { file_id });
            }
            if let Some(text) = self.pending_error.take() {
                w.show_error(tree, text);
            }
            if let Some(text) = confirm {
                w.ask_sell(tree, text);
            }
        }
    }

    /// The collector page `index`'s parts (`vendor::collect`): the trophy
    /// (the sample's model and count to turn in), what is still needed
    /// against the basic bags' matching stacks, and its `197` text; the
    /// need and stacks are kept for the exchange.
    fn collect_state(
        &mut self,
        index: usize,
        inventory: &InventoryHost,
        service: &mut StringService,
    ) -> Option<eden_ui::game::vendor::CollectView> {
        use vendor::collect;
        let (trophy, text) = self.session.pages().get(index)?.collect.clone()?;
        if self.collect_text.is_none() {
            self.collect_text = text.map(|w| {
                let handle = service.submit_wire(w);
                self.handles.push(handle);
                StringKey::Wire(handle)
            });
        }
        let sample = (trophy != 0).then(|| inventory.item(trophy)).flatten();
        let need = collect::need(sample.map(|i| i.quantity));
        let stacks = sample.map_or_else(Vec::new, |s| trophy_stacks(inventory, s, trophy));
        let counts: Vec<u16> = stacks.iter().map(|&(_, c)| c).collect();
        let remaining = collect::remaining(need, &counts);
        self.collect_give = (need, stacks);
        // The need-more text encodes `(0x3c9, 1 remaining, 10 coded item name
        // (trophy, 0, 1))`, composed again when the count moves.
        if remaining != 0 && self.collect_need.is_none_or(|(n, _)| n != remaining) {
            self.collect_need = sample
                .and_then(|s| naming::coded_name(s, naming::flag::NONE, 1))
                .and_then(|name| names::naming(collect::NEED_MORE, &name, Some(remaining)))
                .map(|wire| {
                    let handle = service.submit_wire(wire);
                    self.handles.push(handle);
                    (remaining, StringKey::Wire(handle))
                });
        }
        let icon = sample.map(|i| {
            (
                i.data.file_id,
                ItemDye {
                    flags: i.data.flags,
                    color: i.data.color,
                    material: i.data.material,
                },
            )
        });
        Some(eden_ui::game::vendor::CollectView {
            trophy: (trophy != 0).then_some((icon, need)),
            remaining,
            need_text: self
                .collect_need
                .filter(|&(n, _)| n == remaining)
                .map(|(_, k)| k),
            text: self.collect_text,
        })
    }

    /// The trader's Sell page, shown or not (each page is a frame from the
    /// open): a price check for the rows it lists newly, and the quoted
    /// stack's count after an inventory change (`trader::TraderPage::
    /// on_inventory`).
    fn trader_sell_upkeep(&mut self, inventory: &InventoryHost) {
        let Some(catalog) = self
            .session
            .trader_mut(service::TRADE_SELL)
            .map(|t| t.catalog)
        else {
            return;
        };
        let (listed, _) = self.groups_of(inventory, RowFilter::Catalog(catalog));
        let Some(page) = self.session.trader_mut(service::TRADE_SELL) else {
            return;
        };
        let quote_count = (page.quote_item != 0)
            .then(|| inventory.item(page.quote_item))
            .flatten()
            .filter(|i| i.at.is_some())
            .map(|i| u32::from(i.quantity));
        let outcome = page.on_inventory(quote_count);
        let checks = page.price_checks(&listed);
        for c in outcome.cancel.into_iter().chain(checks) {
            tracing::info!(?c, "trader: CtoS sent");
            self.orders.push(ItemOrder::Transact(c.order()));
        }
        self.sounds.extend(outcome.sound);
    }

    /// Text `0x8dcf` with the item's coded name `(item, 0xff, 0)` as param 10.
    fn confirm_text(
        &mut self,
        item: u32,
        service: &mut StringService,
        inventory: &InventoryHost,
    ) -> StringKey {
        let Some(wire) = inventory
            .item_name(item, naming::flag::ALL)
            .and_then(|name| names::naming(vendor::SELL_CONFIRM_TEXT, &name, None))
        else {
            return StringKey::Id(vendor::SELL_CONFIRM_TEXT);
        };
        let handle = service.submit_wire(wire);
        self.handles.push(handle);
        StringKey::Wire(handle)
    }

    /// The bag buttons, and the shown groups' bag headers.
    fn groups_view(
        &mut self,
        groups: &[Group],
        service: &mut StringService,
        inventory: &InventoryHost,
    ) -> (Vec<BagView>, Vec<HeaderView>) {
        let views = groups
            .iter()
            .map(|g| BagView {
                bag: g.bag,
                enabled: g.enabled,
                checked: g.checked,
            })
            .collect();
        let mut headers = Vec::new();
        for g in groups.iter().filter(|g| g.checked) {
            let key = (g.bag, g.bag_item, g.count == 0);
            let text = if let Some(&k) = self.headers.get(&key) {
                k
            } else {
                let name = if g.bag == bags::EQUIPPED {
                    bags::equipped_name()
                } else {
                    g.bag_item
                        .and_then(|item| inventory.item_name(item, bags::BAG_NAME_FLAGS))
                };
                let wire = match bags::header_text(name.is_some(), g.count) {
                    HeaderText::None => None,
                    HeaderText::Name => name,
                    HeaderText::Empty => name.as_ref().and_then(bags::empty_header),
                };
                let k = wire.map_or(StringKey::Id(0), |w| {
                    let handle = service.submit_wire(w);
                    self.handles.push(handle);
                    StringKey::Wire(handle)
                });
                self.headers.insert(key, k);
                k
            };
            headers.push(HeaderView {
                before: g.first,
                text,
            });
        }
        (views, headers)
    }

    /// The bag prefs (`bags::BAG_PREFS`), from the Options model before
    /// [`Self::frame`]; a change redraws.
    pub fn set_bag_prefs(&mut self, flags: [bool; bags::BAG_PREFS.len()]) {
        if flags != self.bag_flags {
            self.bag_flags = flags;
            self.dirty = true;
        }
    }

    /// The controlled agent's primary profession, before [`Self::frame`];
    /// a change redraws (a waiting preselect takes it).
    pub fn set_primary(&mut self, primary: Option<u8>) {
        if primary != self.primary {
            self.primary = primary;
            self.dirty = true;
        }
    }

    /// The bag selector's pref writes since the last call.
    pub fn take_pref_writes(&mut self) -> Vec<(u8, bool)> {
        std::mem::take(&mut self.pref_writes)
    }

    /// A notify for the window. `true` when taken.
    pub fn on_notify(&mut self, tree: &mut Tree, n: Notify) -> bool {
        if self.guild.on_notify(tree, n)
            || self.unlock.on_notify(tree, n)
            || self.tabard.on_notify(tree, n)
            || self.register.on_notify(tree, n)
            || self.acct.on_notify(tree, n)
            || self.faction.on_notify(tree, n)
            || self.bulk_notify(tree, n)
        {
            return true;
        }
        let Some(w) = self.window.as_mut() else {
            return false;
        };
        match w.notify(tree, n) {
            VendorNotify::Pass(_) => return false,
            VendorNotify::Consumed => {}
            VendorNotify::Tab(tab) => {
                // Each trader page resets, cancelling a quote asked or held
                // (`CtoS 75`).
                self.reset_traders();
                self.active = tab;
                self.selected = None;
                self.selected_id = None;
                self.pick_first = true;
                self.quantity = 1;
            }
            VendorNotify::Row(row) => {
                self.selected = Some(row);
                self.selected_id = self.drawn.get(row).map(|r| r.id);
                self.quantity = 1;
            }
            // The pref first, then the list shows or hides the group.
            VendorNotify::Bag { bag, on } => {
                if bag == bags::EQUIPPED {
                    self.equipped_shown = on;
                }
                if let Some((pref, on)) = bags::toggle(bag, on) {
                    if let Some(i) = bags::BAG_PREFS.iter().position(|&p| p == pref)
                        && let Some(f) = self.bag_flags.get_mut(i)
                    {
                        *f = on;
                    }
                    self.pref_writes.push((pref, on));
                }
            }
            VendorNotify::SellConfirmed => self.sell_selected(),
            VendorNotify::Profession(p) => {
                if let Some(page) = self.session.trader_mut(service::TRADE_BUY) {
                    page.check_profession(p);
                }
            }
            // The quantity's set rule (0, empty or past the maximum: the maximum).
            VendorNotify::Quantity(q) => {
                self.quantity = vendor::quantity_set(q, 1, self.quantity_max);
            }
            // The quantity spinner (step 1).
            VendorNotify::QuantitySpin(up) => {
                self.quantity = vendor::quantity_spin(self.quantity, 1, self.quantity_max, up);
            }
            VendorNotify::Action => self.act(),
            VendorNotify::Quote => {
                // Ctrl held: the quantity prompt instead (`bulk`).
                let kind = self.shown().get(self.active).map(|&(_, k)| k);
                let row = self.selected.and_then(|s| self.drawn.get(s)).map(|r| r.id);
                let bulk = kind
                    .zip(row)
                    .is_some_and(|(k, item)| self.ask_bulk(k, item));
                if !bulk {
                    self.quote();
                }
            }
            VendorNotify::Exit => {
                // A trader page's destroy cancels as its reset does.
                self.reset_traders();
                // Exit closes the window; nothing is sent.
                self.session.close();
                if let Some(w) = self.window.take() {
                    w.close(tree);
                }
            }
        }
        self.dirty = true;
        true
    }

    /// Every trader page's reset to idle; the cancels are sent.
    fn reset_traders(&mut self) {
        let services: Vec<u8> = self
            .session
            .pages()
            .iter()
            .filter(|p| p.trader.is_some())
            .map(|p| p.service)
            .collect();
        for s in services {
            if let Some(c) = self.session.trader_mut(s).and_then(TraderPage::reset) {
                tracing::info!(?c, "trader: CtoS 75 OrderTransactCancel sent");
                self.orders.push(ItemOrder::Transact(c.order()));
            }
        }
    }

    /// Request Quote on the selected row (a trader page).
    fn quote(&mut self) {
        let shown = self.shown();
        let Some(&(index, _)) = shown.get(self.active) else {
            return;
        };
        let Some(&row) = self.selected.and_then(|s| self.drawn.get(s)) else {
            return;
        };
        let service = self.session.pages().get(index).map(|p| p.service);
        let command = service
            .and_then(|s| self.session.trader_mut(s))
            .and_then(|t| t.request_quote(row.id));
        if let Some(c) = command {
            tracing::info!(?c, "trader: CtoS 76 OrderTransactPropose sent");
            self.orders.push(ItemOrder::Transact(c.order()));
        }
    }

    /// Buy or Sell on the selected row (the rows as the last frame drew
    /// them).
    fn act(&mut self) {
        let shown = self.shown();
        let Some(&(index, kind)) = shown.get(self.active) else {
            return;
        };
        if kind.is_trader() {
            let service = self.session.pages().get(index).map(|p| p.service);
            let command = service
                .and_then(|s| self.session.trader_mut(s))
                .and_then(TraderPage::transact);
            if let Some(c) = command {
                tracing::info!(?c, "trader: CtoS 74 OrderTransact sent");
                self.orders.push(ItemOrder::Transact(c.order()));
            }
            return;
        }
        let Some(&row) = self.selected.and_then(|s| self.drawn.get(s)) else {
            return;
        };
        let quantity = u8::try_from(self.quantity).unwrap_or(u8::MAX);
        let command = match kind {
            PageKind::Buy => self.session.buy(index, row.id, quantity, row.value),
            PageKind::Craft => match self.craft(index, row, quantity) {
                Some(CraftClick::Order(c)) => Some(c),
                Some(CraftClick::TooManyStacks) => {
                    tracing::warn!(id = row.id, "crafter: over 16 stacks, nothing sent");
                    self.pending_error = Some(craft::TOO_MANY_STACKS_TEXT);
                    None
                }
                None => None,
            },
            PageKind::TradeBuy | PageKind::TradeSell => None,
            PageKind::Sell => {
                // A marked item asks first; the customized test is `Pending`
                // (`314` is not on the item feed) and the market cost is 0.
                if self.sell_asks(&row) {
                    tracing::info!(id = row.id, "merchant sell: confirm opens");
                    self.asking = true;
                    return;
                }
                self.session
                    .sell(index, row.id, (quantity, row.count), row.value)
            }
            // The exchange click: no confirm; the stacks smallest first.
            PageKind::Collect => {
                let (need, stacks) = &self.collect_give;
                let Some(give) = vendor::collect::exchange_order(*need, stacks) else {
                    tracing::warn!(id = row.id, "collector: the stacks do not cover the need");
                    return;
                };
                if let Some(c) = self.session.collect(index, row.id, &give, stacks) {
                    tracing::info!(?c, "collector: OrderTransact sent");
                    self.orders.push(ItemOrder::Transact(c.order()));
                }
                return;
            }
            // Customize: no quantity arrays (`CtoS 74`). `Pending`: the market-cost
            // confirm.
            PageKind::Customize => {
                if let Some(c) = self.session.customize(index, row.id) {
                    tracing::info!(?c, "weaponsmith: CtoS 74 OrderTransact sent");
                    self.orders.push(ItemOrder::Transact(c.order()));
                }
                return;
            }
        };
        if let Some(c) = command {
            tracing::info!(?c, "merchant: OrderTransact sent");
            self.orders.push(ItemOrder::Transact(c.order()));
        }
    }

    /// Craft on page `index` for `quantity` of `row`'s item.
    fn craft(&mut self, index: usize, row: DrawnRow, quantity: u8) -> Option<CraftClick> {
        let def = row.formula.and_then(craft::formula_def)?;
        self.session
            .craft(index, row.id, quantity, def, row.multiplier, &self.cache)
    }

    /// The most affordable count and the caps for `item` (0 without its
    /// formula).
    fn craft_max(&self, item: Option<&Item>, gold: u32) -> u32 {
        let Some(item) = item else {
            return 0;
        };
        let Some(def) = craft::formula_of(item).and_then(craft::formula_def) else {
            return 0;
        };
        let funds = Funds {
            gold,
            stat: self.craft_stat,
            cache: &self.cache,
        };
        craft::max_affordable(
            def,
            craft::formula_multiplier(item),
            &funds,
            item.data.flags,
        )
    }

    /// Character stat 0xd as the Hero window reads it (the crafter's second
    /// cost).
    pub fn set_craft_stat(&mut self, stat: u32) {
        if self.craft_stat != stat {
            self.craft_stat = stat;
            self.dirty = true;
        }
    }

    /// The crafter's measured code layout ([`VendorWindow::measure`]).
    pub fn measure(&mut self, tree: &mut Tree, res: &mut Resources) {
        if let Some(w) = self.window.as_mut() {
            w.measure(tree, res);
        }
        self.guild.measure(tree, res);
        self.unlock.measure(tree, res);
        self.tabard.stage(tree, res);
        self.faction.measure(tree, res);
        self.register.measure(tree, res);
        self.acct.measure(tree, res);
    }

    /// The account-name page's rows (the last Play's roster) and the
    /// account's name (`48 AcctNameData`).
    pub fn set_acct_inputs(
        &mut self,
        roster: Option<std::sync::Arc<eden_client::PregameCharacters>>,
        account: Option<&[u16]>,
    ) {
        self.acct.set_inputs(roster, account);
    }

    /// The account-name page's success lines since the last call (coded
    /// units, chat channel `acct_name::SUCCESS_CHANNEL`).
    pub fn take_acct_lines(&mut self) -> Vec<Vec<u16>> {
        self.acct.take_lines()
    }

    /// The faction donation page's guild inputs.
    pub fn set_faction_guild(&mut self, guild: guild_faction_rules::GuildSide) {
        self.faction.set_guild(guild);
    }

    /// … and its player inputs.
    pub fn set_faction_player(&mut self, player: FactionPlayer) {
        self.faction.set_player(player);
    }

    /// The faction donation page's shot page, each pass.
    pub fn faction_shot(
        &mut self,
        tree: &mut Tree,
        res: &mut Resources,
        service: &mut StringService,
    ) {
        self.faction.shot(tree, res, service);
    }

    /// The tabard designer's guild facts (the guild id,
    /// the client's guild rank, the guild tabard).
    pub fn set_guild_facts(&mut self, facts: guild_tabard_rules::GuildFacts) {
        self.register.set_in_guild(facts.in_guild);
        self.tabard.set_guild(facts);
    }

    /// The Priest's hero card doll (`unlock_hero`), while shown.
    pub fn unlock_hero_dolls(&self) -> Vec<(eden_ui::game::ViewportId, u32)> {
        self.unlock.hero_dolls()
    }

    /// The hero card doll's subject.
    pub fn unlock_hero_doll_kind(
        &self,
        viewport: eden_ui::game::ViewportId,
    ) -> Option<eden_client::agent_model::AgentKind> {
        self.unlock.hero_doll_kind(viewport)
    }

    /// The tabard designer's doll's design while the full page is up.
    pub fn tabard_design(&self) -> Option<eden_client::tabard::GuildTabard> {
        self.tabard.doll_design()
    }

    /// The tabard designer's doll's zoom preset since the last call.
    pub fn take_tabard_zoom(&mut self) -> Option<u32> {
        self.tabard.take_doll_zoom()
    }

    /// The skill unlock page's inputs: the exe's skill table, the
    /// Balthazar balance (stat `0xb`), the primary profession.
    pub fn set_unlock_inputs(
        &mut self,
        rows: Option<eden_client::skill::SkillData>,
        balance: u32,
        primary: Option<u8>,
    ) {
        self.unlock.set_inputs(rows, balance, primary);
    }

    /// GWToolbox's merchant filters; a change (of the switches,
    /// the weapon sets' items or, `list_changed`, the per-item list)
    /// re-reads the page.
    pub fn set_merchant_filters(
        &mut self,
        prefs: eden_client::qol::merchant::MerchantPrefs,
        sets: Vec<u32>,
        list_changed: bool,
    ) {
        if self.merchant_filters != prefs || self.merchant_sets != sets || list_changed {
            self.merchant_filters = prefs;
            self.merchant_sets = sets;
            self.dirty = true;
        }
    }

    /// GWToolbox's `hide_known_skills` on the skill unlock page.
    pub fn set_unlock_hide_known(&mut self, on: bool) {
        self.unlock.set_hide_known(on);
    }

    /// GWToolbox's `disable_gold_selling_confirmation`.
    pub const fn set_skip_gold_confirm(&mut self, on: bool) {
        self.skip_gold_confirm = on;
    }

    /// Whether selling `row` asks first (customized `Pending`, market cost 0),
    /// without the gold/green flag's ask while `SkipGoldSellConfirm` is on.
    const fn sell_asks(&self, row: &DrawnRow) -> bool {
        eden_client::qol::popups::sell_asks(
            row.flags,
            row.equipped,
            false,
            0,
            self.skip_gold_confirm,
        )
    }

    /// The skill page's free uses of `unlock` (tests).
    #[cfg(test)]
    pub fn unlock_uses(&self, unlock: u32) -> u32 {
        self.unlock.uses(unlock)
    }

    /// The skill feed's `224` / `225`, for the skill unlock page.
    pub fn pump_skills(&mut self, messages: &[eden_link::game::SkillMessage]) {
        self.unlock.pump_skills(messages);
    }

    /// The sell frame's sell after the confirm: the
    /// selected item at the detail's quantity.
    fn sell_selected(&mut self) {
        let shown = self.shown();
        let Some(&(index, PageKind::Sell)) = shown.get(self.active) else {
            return;
        };
        let Some(&row) = self.selected.and_then(|s| self.drawn.get(s)) else {
            return;
        };
        let quantity = u8::try_from(self.quantity).unwrap_or(u8::MAX);
        if let Some(c) = self
            .session
            .sell(index, row.id, (quantity, row.count), row.value)
        {
            tracing::info!(?c, "merchant: OrderTransact sent (confirmed)");
            self.orders.push(ItemOrder::Transact(c.order()));
        }
    }

    /// The orders since the last call.
    pub fn take_orders(&mut self) -> Vec<ItemOrder> {
        let mut orders = std::mem::take(&mut self.orders);
        orders.extend(self.guild.take_orders().into_iter().map(ItemOrder::Game));
        orders.extend(self.unlock.take_orders().into_iter().map(ItemOrder::Game));
        orders.extend(
            self.unlock
                .take_transacts()
                .into_iter()
                .map(|c| ItemOrder::Transact(c.order())),
        );
        orders.extend(self.tabard.take_orders().into_iter().map(ItemOrder::Game));
        orders.extend(self.register.take_orders().into_iter().map(ItemOrder::Game));
        orders.extend(self.acct.take_orders());
        orders.extend(self.faction.take_orders().into_iter().map(ItemOrder::Game));
        orders
    }

    /// Input in the world (the interaction-dialog close) or a new instance:
    /// the window goes; nothing is sent.
    pub fn reset(&mut self) {
        self.session.clear();
        self.drop_pages(None);
        self.dirty = true;
    }

    fn release(&mut self, service: &mut StringService) {
        self.names.clear();
        self.headers.clear();
        self.collect_text = None;
        self.collect_need = None;
        self.bulk_release();
        release_all(service, self.handles.drain(..));
        if let Some((_, _, Some(handle))) = self.desc.take() {
            service.release(handle);
        }
    }

    /// The detail's `TxtDesc` for `item` (the rows' flags and count override,
    /// level 0); a new item's is composed, the last one's released. `None`:
    /// empty (text 1).
    fn detail_desc(
        &mut self,
        item: Option<u32>,
        count: u16,
        service: &mut StringService,
        inventory: &InventoryHost,
        tables: &dyn ItemTables,
    ) -> Option<StringKey> {
        let same = matches!(
            (self.desc, item),
            (Some((had, c, _)), Some(now)) if had == now && c == count
        );
        if !same {
            if let Some((_, _, Some(handle))) = self.desc.take() {
                service.release(handle);
            }
            self.desc = item.map(|id| {
                let flags = vendor::name_flags(u32::from(count));
                let handle = inventory
                    .item(id)
                    .and_then(|it| naming::coded_description(it, flags, count, 0, tables))
                    .map(|wire| service.submit_wire(wire));
                (id, count, handle)
            });
        }
        self.desc
            .and_then(|(_, _, handle)| handle)
            .map(StringKey::Wire)
    }
}

/// `c` as the merchant session's update; `None` when it is not one of its
/// messages.
fn service_update(c: &CharacterMisc) -> Option<ServiceUpdate> {
    Some(match c {
        CharacterMisc::ServiceBegin { agent } => ServiceUpdate::Begin { agent: *agent },
        CharacterMisc::Words {
            list: WordList::ItemList,
            words,
        } => ServiceUpdate::Items(words.clone()),
        CharacterMisc::ServiceInventory { transaction, bits } => ServiceUpdate::Inventory {
            service: *transaction,
            factor: f32::from_bits(*bits),
        },
        CharacterMisc::Transaction {
            event: TransactionEvent::ServiceSuccess,
            transaction,
        } => ServiceUpdate::Success {
            service: *transaction,
        },
        CharacterMisc::ServiceError { transaction, error } => ServiceUpdate::Error {
            service: *transaction,
            error: *error,
        },
        // The trader's.
        CharacterMisc::ServiceTrade {
            transaction,
            catalog,
            values: [count, _],
        } => ServiceUpdate::Trade {
            service: *transaction,
            catalog: *catalog,
            count: u32::from(*count),
        },
        CharacterMisc::Words {
            list: WordList::ValueList,
            words,
        } => ServiceUpdate::Values(words.clone()),
        CharacterMisc::Transaction {
            event: TransactionEvent::ItemValueListFinalize,
            transaction,
        } => ServiceUpdate::ValueListFinalize {
            service: *transaction,
        },
        CharacterMisc::TradeQuote {
            values: [item, price],
        } => ServiceUpdate::Quote {
            item: *item,
            price: *price,
        },
        // The services with no page yet: their kind,
        // for the NPC → service table.
        // `195`: the Customize page's price (the others' pages are not
        // drawn; `VendorSession` drops them).
        CharacterMisc::ServiceBasic { transaction, value } => {
            tracing::info!(transaction, value, "StoC 195 ServiceBasic");
            ServiceUpdate::Basic {
                service: *transaction,
                value: *value,
            }
        }
        // `197`: the collector page over the gathered list.
        CharacterMisc::ServiceCollect { transaction, text } => ServiceUpdate::Collect {
            service: *transaction,
            text: names::wire_name(&text.0),
        },
        CharacterMisc::ServiceGuildAdd { transaction, .. }
        | CharacterMisc::ServiceGuildFaction { transaction, .. } => {
            tracing::info!(transaction, "service with no Eden page (StoC 200/201)");
            return None;
        }
        other => {
            tracing::debug!(?other, "service message (no merchant use yet)");
            return None;
        }
    })
}

/// The matching stacks `(id, count)`: the basic bags' items of the trophy's
/// kind (Assumed: its model and type stand for the item definition the client
/// compares), the sample `trophy` itself excluded.
fn trophy_stacks(inventory: &InventoryHost, sample: &Item, trophy: u32) -> Vec<(u32, u16)> {
    let mut stacks = Vec::new();
    for bag in 0..BASIC_BAG_SLOTS {
        for id in inventory.bag_contents(bag).0 {
            if id == trophy {
                continue;
            }
            if let Some(item) = inventory.item(id)
                && item.data.file_id == sample.data.file_id
                && item.data.item_type == sample.data.item_type
            {
                stacks.push((id, item.quantity));
            }
        }
    }
    stacks
}

/// The element cache, reset over the player's basic bags.
fn element_cache(inventory: &InventoryHost) -> ElementCache {
    let mut cache = ElementCache::default();
    for bag in 0..BASIC_BAG_SLOTS {
        for id in inventory.bag_contents(bag).0 {
            if let Some(item) = inventory.item(id) {
                cache.add(id, item);
            }
        }
    }
    cache
}

/// For `quantity` of the recipe: each material's need and holding, and the stat
/// cell when the recipe costs the stat; `None` without the item's formula (or
/// the table).
fn craft_view(item: &Item, quantity: u32, cache: &ElementCache, stat: u32) -> Option<CraftView> {
    let def = craft::formula_of(item).and_then(craft::formula_def)?;
    let n = craft::formula_multiplier(item);
    let mut cells = [None; CELLS];
    for (cell, m) in cells.iter_mut().zip(&def.materials) {
        *cell = Some(CellView {
            element: m.element,
            need: m.count.saturating_mul(n).saturating_mul(quantity),
            have: cache.count(m.element),
        });
    }
    Some(CraftView {
        cells,
        stat: (def.stat != 0).then(|| (def.stat.saturating_mul(quantity), stat)),
    })
}

/// What the item filter reads of `item` (its codes when high detail is known).
fn filter_item(item: &eden_client::inventory::Item) -> trader::FilterItem<'_> {
    trader::FilterItem {
        item_type: item.data.item_type,
        flags: item.data.flags,
        codes: item.high.as_ref().map_or(&[][..], |h| h.codes.as_slice()),
    }
}

/// Text 3: the title when the NPC is gone.
const UNKNOWN_NAME: u32 = 3;

impl crate::world_ui::WorldUi {
    /// The account feature rows (id, value 1, value 2;
    /// the Info window's "Account Features").
    pub(in crate::world_ui) fn account_features(&self) -> Vec<(u32, u32, u32)> {
        self.hud.vendor.unlock.features().rows().collect()
    }

    /// The account feature total `(feature)` over the
    /// account's feature rows (`StoC 15`).
    pub(in crate::world_ui) fn account_feature_total(&self, feature: u32) -> u32 {
        self.hud.vendor.unlock.features().total(feature)
    }

    /// The merchant host's frame over the session's inventory and names.
    pub(super) fn vendor_frame(
        &mut self,
        tree: &mut Tree,
        service: &mut StringService,
        tables: &dyn ItemTables,
    ) {
        let party = &self.party_host;
        self.hud.vendor.frame(
            tree,
            self.forms.as_ref(),
            service,
            &self.inventory_host,
            |agent| party.name_of(agent),
            tables,
        );
    }
}

#[cfg(test)]
mod qol_msgs_tests {
    use super::{DrawnRow, VendorHost};

    /// With the switch a gold/green item (flag `0x10`)
    /// sells without the confirm; an equipped one still asks; off, both
    /// ask. Catches the host not reading its switch.
    #[test]
    fn the_gold_confirm_switch_reaches_the_sale() {
        let row = |flags, equipped| DrawnRow {
            id: 1,
            value: 10,
            count: 1,
            flags,
            equipped,
            formula: None,
            multiplier: 0,
        };
        let mut host = VendorHost::default();
        assert!(host.sell_asks(&row(0x10, false)), "off by default");
        host.set_skip_gold_confirm(true);
        assert!(!host.sell_asks(&row(0x10, false)));
        assert!(host.sell_asks(&row(0, true)), "equipped still asks");
        host.set_skip_gold_confirm(false);
        assert!(host.sell_asks(&row(0x10, false)));
    }
}

#[cfg(test)]
mod page_tests {
    use eden_client::inventory::naming;
    use eden_client::ui_strings::StringService;
    use eden_ui::game::{FrameId, Notify, Tree};

    use super::super::ItemTipShot;
    use crate::world_ui::WorldUi;
    use crate::world_ui::test_support::plain_1280x800 as tree;

    /// The merchant window's frame, with no item names.
    fn frame(ui: &mut WorldUi, tree: &mut Tree, service: &mut StringService) {
        ui.hud.vendor.frame(
            tree,
            None,
            service,
            &ui.inventory_host,
            |_| None,
            &naming::NoTables,
        );
    }

    fn tab_and_row_frames(ui: &WorldUi) -> (Vec<FrameId>, Vec<FrameId>) {
        ui.hud
            .vendor
            .window
            .as_ref()
            .map(eden_ui::game::vendor::VendorWindow::tab_and_row_frames)
            .expect("open")
    }

    /// The item lists select the first row added: the rune trader's Buy page
    /// opens with its first row chosen, without an order; its Sell page (a
    /// player-inventory list) opens with none, and going back to Buy chooses
    /// its first row again. Fails without `pick_first` (nothing chosen).
    #[test]
    fn a_buy_list_opens_with_its_first_row_chosen() {
        let mut tree = tree();
        let mut ui = WorldUi::default();
        ui.open_item_tip_shot(&mut tree, ItemTipShot::RuneTraderSell);
        let mut service = StringService::unavailable();
        frame(&mut ui, &mut tree, &mut service);
        assert_eq!(ui.hud.vendor.selected, None, "the Sell page");
        let (tabs, _) = tab_and_row_frames(&ui);
        ui.hud
            .vendor
            .on_notify(&mut tree, Notify::CheckedOn(tabs[0]));
        frame(&mut ui, &mut tree, &mut service);
        assert_eq!(ui.hud.vendor.selected, Some(0), "the Buy page");
        assert!(ui.hud.vendor.take_orders().is_empty(), "no order");
    }

    /// A merchant on the mobile interface (its pages placed by the `…Mobile`
    /// forms): opening it, choosing each row and changing the page send
    /// nothing; only Buy, Sell and the others' buttons do. **Fails if** any of
    /// them sends: a purchase or a sale nobody asked for.
    #[test]
    fn the_mobile_merchant_sends_nothing_without_a_button() {
        let mut tree = tree();
        tree.set_mobile_places(&[]);
        let mut ui = WorldUi::default();
        ui.open_item_tip_shot(&mut tree, ItemTipShot::Merchant);
        let mut service = StringService::unavailable();
        frame(&mut ui, &mut tree, &mut service);
        assert!(ui.hud.vendor.take_orders().is_empty(), "opening");
        let (tabs, _) = tab_and_row_frames(&ui);
        assert_ne!(tabs.len(), 0);
        for &tab in tabs.iter().chain(tabs.first()) {
            ui.hud.vendor.on_notify(&mut tree, Notify::CheckedOn(tab));
            frame(&mut ui, &mut tree, &mut service);
            assert!(ui.hud.vendor.take_orders().is_empty(), "a page change");
            let (_, rows) = tab_and_row_frames(&ui);
            for row in rows {
                ui.hud.vendor.on_notify(&mut tree, Notify::Activated(row));
                frame(&mut ui, &mut tree, &mut service);
                assert!(ui.hud.vendor.take_orders().is_empty(), "a row chosen");
            }
        }
    }
}
