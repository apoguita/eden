//! The inventory feed: the game link's inventory messages (`StoC`
//! 313–354) into `eden-client`'s `InventoryStore` and the Inventory Bags
//! window (`eden_ui::game::inventory`).
//!
//! As the effect feed does: [`ItemInbox`] carries the link's
//! [`ItemMessage`]s from the session worker to the UI thread; [`update`]
//! copies one into an `InventoryUpdate`; [`InventoryHost`] keeps the store
//! and the window, which the bound action `0xb8` (`ToggleAllBags`, F9)
//! opens and closes, and runs GWToolbox's Identify All
//! (`eden_client::inventory::tools`) from an identification kit's right-click
//! menu, its `CtoS 108` orders carried out as `WorldRequest::Item`.

use crate::wire_release::release_all;
use std::time::Instant;

use eden_client::eden_text::EdenText;
use eden_client::inventory::naming;
use eden_client::inventory::sorting::SortJob;
use eden_client::inventory::tools::{
    self, IdentifyAll, IdentifyFilter, SalvageAll, SalvageFilter, Step,
};
use eden_client::inventory::trade::TradeItem;
use eden_client::inventory::use_tool::UseAction;
use eden_client::inventory::{BagSlot, InventoryStore, ItemOrder};
use eden_client::item_name::ItemNames;
use eden_client::options::{InventoryFeatures, OptionsPrefs};
use eden_client::ui_forms::UiForms;
use eden_client::ui_strings::StringKey;
use eden_client::ui_strings::{StringService, WireHandle, WireText};
use eden_client::web_feeds::market::sell::SellTexts;
use eden_client::web_feeds::market::shop::ShopEdit;
use eden_link::game::ItemMessage;
use eden_ui::game::inventory::confirm::DestroyConfirm;
use eden_ui::game::inventory::equip_set::{self, EquipSetWindow};
use eden_ui::game::inventory::equipment::EquipmentWindow;
use eden_ui::game::inventory::gold::GoldSplit;
use eden_ui::game::inventory::storage::StorageWindow;
use eden_ui::game::inventory::trade::TradeWindow;
use eden_ui::game::inventory::{BagView, InventoryBags, InventoryView, LISTED_BAGS, SlotItem};
use eden_ui::game::item_split::QuantityBox;
use eden_ui::game::{FrameId, Tree};

pub use link::update;
use menu::eden;

/// The inbox's bound: the link's own.
const MAX_INBOX: usize = eden_link::game::MAX_QUEUED_ITEM_EVENTS;

/// `ToggleAllBags` (F9).
pub const TOGGLE_ALL_BAGS: u16 = 0xb8;
/// `ToggleInventoryWindow` (I).
pub const TOGGLE_INVENTORY: u16 = 0x8b;
/// `CloseAllPanels`: closes the inventory windows.
pub const CLOSE_ALL_PANELS: u16 = 0x85;
/// `OpenBackpack` (F5), `OpenBelt` (F6), `OpenBag1` (F7), `OpenBag2` (F8):
/// the strip's keys, bag slots 0–3.
pub const OPEN_BAGS: [u16; 4] = [0xb2, 0xb3, 0xb4, 0xb5];
/// The basic bag slots (`slot < 5`), the ones whose header has a title.
const BASIC_BAGS: usize = 5;
/// The HUD form that holds the Trade button.
const HUD_FORM: &str = "GmView";

/// The bounded queue between the session worker and the UI thread.
pub type ItemInbox = eden_base::inbox::Inbox<ItemMessage, MAX_INBOX>;

/// What a row of the open menu does.
#[derive(Clone, Debug)]
enum MenuRow {
    /// Start Identify All.
    Identify(IdentifyFilter),
    /// Salvage All over these: its prompt.
    SalvageAsk(SalvageFilter),
    /// GWToolbox's Sort Inventory.
    Sort,
    /// "Hide / Show this when selling" for this model id.
    MerchantToggle(u32),
    /// "Guild Wars Wiki" (`SearchWiki(wiki_name)`).
    Wiki,
    /// "Search on GWMarket" (`GWMarketWindow::SearchItem(wiki_name)`).
    MarketSearch,
    /// "Sell Item on GWMarket" (`GWMarketWindow::AddItemToSell`).
    SellOnMarket,
}

/// `pending_add_to_sell`: the item, its texts on their way, and the
/// listing made of them.
#[derive(Debug, Default)]
struct MarketSell {
    /// Whether the player has a shop.
    shop: bool,
    item: Option<u32>,
    texts: Option<SellTexts>,
    listing: Option<ShopEdit>,
    /// The sell shot page opened the bags window.
    shot_bags: bool,
}

/// The open slot menu: the kit it is for and what its rows do.
#[derive(Debug)]
struct SlotMenu {
    item: u32,
    rows: Vec<MenuRow>,
}

/// A running batch job.
#[derive(Debug)]
enum Job {
    /// Identify All.
    Identify(IdentifyAll),
    /// Salvage All.
    Salvage(SalvageAll),
    /// Sort Inventory.
    Sort(SortJob),
}

/// The trade partner's name in the window's strings (wire keys).
#[derive(Debug)]
struct PartnerNames {
    title: StringKey,
    offer: StringKey,
    prompt: StringKey,
    /// "…is being changed", by item count.
    changing: Vec<StringKey>,
    /// "…has yet to make an offer", by item count.
    pending: Vec<StringKey>,
    /// Every handle above, released with the window.
    handles: Vec<WireHandle>,
    /// The partner's coded name, for a completed trade's
    /// chat lines.
    coded: WireText,
}

/// Which way a storage gold prompt moves the gold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Transfer {
    /// Into storage.
    Deposit,
    /// Out of storage.
    Withdraw,
}

/// The store, the window and the batch job.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools, reason = "independent host switches")]
pub struct InventoryHost {
    /// The saved attached bag as last read (bag slot + 1, 0 = none) and a
    /// write the host owes the Options model.
    attached_bag: u32,
    attached_bag_write: Option<u32>,
    store: InventoryStore,
    window: Option<InventoryBags>,
    /// The bag slot of each page the window shows, in its order.
    pages: Vec<BagSlot>,
    /// A book container's page dragged now (`set_book_drag`): its picture
    /// lights the bag slots as a drag from outside the pages.
    book_drag: Option<SlotItem>,
    menu: Option<SlotMenu>,
    /// The open destroy prompt (the trash).
    confirm: Option<DestroyConfirm>,
    /// Its name: `None` until composed, then its wire handle if any.
    #[allow(
        clippy::option_option,
        reason = "not composed / composed without / with a handle"
    )]
    confirm_named: Option<Option<WireHandle>>,
    /// The equipment pane (`0x8b`).
    equip: Option<EquipmentWindow>,
    /// The Xunlai storage window (`StoC 131` kind 0).
    storage: Option<StorageWindow>,
    /// The profile blocks the chest (GWToolbox
    /// blocks `kShowXunlaiChest`), and an open it refused since the last
    /// [`Self::take_storage_denied`].
    storage_block: (bool, bool),
    /// The items clicked (no drag) since the world last took
    /// them ([`Self::take_clicks`]).
    clicks: Vec<u32>,
    /// The click extras' prompts and queues.
    storage_click: storage_click::ClickState,
    /// GWToolbox's `hide_from_merchant_items` (the slot menu's
    /// "Hide this when selling"), and whether it changed since the world
    /// last took it ([`Self::take_merchant_hidden_changed`]).
    merchant_hidden: (eden_client::qol::merchant::HiddenItems, bool),
    /// Its gold prompt, and which way the gold goes.
    split: Option<(GoldSplit, Transfer)>,
    /// The trade window (prompt or trade controls).
    trade: Option<TradeWindow>,
    /// The offer's quantity prompt (the trade cart's add, a stack).
    offer_split: Option<QuantityBox>,
    /// The `PvP` equipment window (`pvp`).
    pvp: pvp::PvpHost,
    /// The partner's name keys, once composed.
    partner_names: Option<PartnerNames>,
    /// The item-name lines over my cart and the partner's, with the offers
    /// they were composed for.
    offer_names: [Option<(Vec<TradeItem>, WireHandle)>; 2],
    /// A completed trade's chat lines (chat channel 10).
    trade_lines: Vec<Vec<u16>>,
    /// The trade prompt's View was pressed
    /// ([`InventoryHost::take_trade_viewed`]).
    trade_viewed: bool,
    /// Wire strings to release.
    stale_wires: Vec<WireHandle>,
    /// The basic bag slots' header titles: the bag item and its coded name.
    bag_titles: [Option<(u32, Option<WireHandle>)>; BASIC_BAGS],
    /// The Weapon Sets dialog.
    equip_set: Option<EquipSetWindow>,
    /// Which weapon sets are enabled, as the host
    /// last set them from the prefs ([`Self::set_weapon_sets`]).
    weapon_sets: [bool; equip_set::SETS],
    /// The pane's character carries a bundle ([`Self::set_bundle`]).
    bundle: bool,
    /// The dialog's check changes the host has not written to the prefs.
    weapon_set_changes: Vec<(usize, bool)>,
    /// The HUD Trade button.
    trade_button: Option<FrameId>,
    /// The selection it would trade with.
    trade_target: Option<u32>,
    /// The running job.
    job: Option<Job>,
    /// Orders for the game link, oldest first.
    commands: Vec<ItemOrder>,
    /// The millisecond clock's origin.
    epoch: Instant,
    /// The controlled agent, then the player's heroes (the posse).
    posse: Vec<u32>,
    /// The posse roster's selection (the selected agent set); `None`: the
    /// controlled agent.
    posse_selected: Option<u32>,
    /// The player is female (the silhouettes' sheet).
    female: bool,
    /// What the pane last drew with.
    female_shown: bool,
    /// The Options window's switches: "Show item rarity border" (General;
    /// off by default) and GWToolbox's features (Eden: Interface),
    /// set by `crate::options` through [`Self::set_features`].
    features: InventoryFeatures,
    /// An item dropped on the world (`ground`).
    ground: ground::GroundDrop,
    /// The player's pickups' sound files since the last take
    /// ([`Self::take_pickup_sounds`]).
    pickup_sounds: Vec<u32>,
    /// Items a `338` swap took out of the weapon sets since the
    /// last take ([`Self::take_set_removals`]), bounded by
    /// [`MAX_SET_REMOVALS`].
    set_removals: Vec<u32>,
    /// Weapons dropped over another frame, for the weapon bar
    /// ([`Self::take_unclaimed_weapon_drops`]).
    weapon_drops: Vec<(u32, [f32; 2])>,
    /// The player's prebuilt flag and the instance type: the `SaveLoad`
    /// button and its menu ([`Self::set_template_context`]).
    template_context: (bool, Option<u32>),
    /// The guild level: the cape slot ([`Self::set_guild_level`]).
    guild_level: u32,
    /// The `SaveLoad` menu's pick, for the world UI
    /// ([`Self::take_template_pick`]).
    template_pick: Option<u32>,
    /// The hovered item's tip (`tip`).
    tip: tip::HoverTip,
    /// The mobile page's chosen item.
    mobile: mobile::MobilePage,
    /// The desktop's unclaimed items dialog (`unclaimed`).
    unclaimed: unclaimed::Unclaimed,
    /// A kit's tool drag (`tool`).
    tool: Option<tool::ToolDrag>,
    /// The last salvage kit applied (`tool`).
    salvage_kit: Option<u32>,
    /// A kit waiting to be held again (`tool::KitReuse`).
    kit_reuse: Option<tool::KitReuse>,
    /// The item whose "Guild Wars Wiki" (`false`) or "Search on GWMarket"
    /// (`true`) was picked, its names on their way, and the search URLs to
    /// open ([`Self::wiki_frame`], [`Self::take_wiki_urls`]).
    wiki: (Option<(u32, bool)>, ItemNames, Vec<String>),
    /// The English names to search the market for
    /// ([`Self::take_market_searches`]).
    market_searches: Vec<String>,
    /// "Sell Item on GWMarket" ([`Self::market_sell_frame`]).
    market_sell: MarketSell,
    /// Upgrade components dropped on items, with the target's inventory
    /// (`tool`), taken by the upgrade session.
    upgrade_drops: Vec<(eden_client::inventory::use_tool::ComponentApply, u16)>,
    /// The Dye dialog (`dye`).
    dye: Option<dye::DyeHost>,
    /// The Dye dialog's slot tips (`dye`).
    dye_tips: dye::DyeTips,
    /// The refillers' items seen since the last take
    /// (`eden_client::pcons::live_names`), at most [`MAX_PCON_NAMES`].
    pcon_names: Vec<PconSeen>,
}

/// OURS: the most refiller names kept between takes (the world UI takes
/// them every frame).
const MAX_PCON_NAMES: usize = 32;

/// A refiller's item seen: its model, its coded name (if it came with
/// one) and its model file (masked; 0 unknown).
pub type PconSeen = (u32, Option<eden_client::ui_strings::WireText>, u32);

mod equipment_window;
mod item_drop;
mod link;
mod lookup;
mod market;
mod menu;
mod notify;
mod prompts;
mod storage_window;
mod trading;

#[cfg(test)]
mod attached_bag_tests;
#[cfg(test)]
mod instance_tests;
#[cfg(test)]
mod market_sell_tests;
#[cfg(test)]
mod pickup_tests;
#[cfg(test)]
mod split_drop_tests;
#[cfg(test)]
mod swap_tests;
#[cfg(test)]
mod unequip_tests;

/// OURS: the most swap set-removals kept between takes (the world UI takes
/// them every frame; two per swap).
const MAX_SET_REMOVALS: usize = 64;
mod bag_drop;
mod demo;
mod dye;
mod ground;
mod mobile;
mod pvp;
mod salvage_prompt;
mod storage_click;
mod tip;
mod tool;
mod unclaimed;

pub use tip::TipItems;

impl Default for InventoryHost {
    fn default() -> Self {
        Self {
            attached_bag: 0,
            attached_bag_write: None,
            store: InventoryStore::default(),
            window: None,
            pages: Vec::new(),
            book_drag: None,
            menu: None,
            confirm: None,
            confirm_named: None,
            equip: None,
            storage: None,
            storage_block: (false, false),
            clicks: Vec::new(),
            storage_click: storage_click::ClickState::default(),
            merchant_hidden: Default::default(),
            split: None,
            trade: None,
            offer_split: None,
            pvp: pvp::PvpHost::default(),
            partner_names: None,
            offer_names: [None, None],
            trade_lines: Vec::new(),
            trade_viewed: false,
            stale_wires: Vec::new(),
            bag_titles: [None; BASIC_BAGS],
            equip_set: None,
            weapon_sets: [true; equip_set::SETS],
            bundle: false,
            weapon_set_changes: Vec::new(),
            trade_button: None,
            trade_target: None,
            job: None,
            commands: Vec::new(),
            epoch: Instant::now(),
            posse: Vec::new(),
            posse_selected: None,
            female: false,
            female_shown: false,
            features: OptionsPrefs::new().inventory(),
            ground: ground::GroundDrop::default(),
            pickup_sounds: Vec::new(),
            set_removals: Vec::new(),
            weapon_drops: Vec::new(),
            template_context: (false, None),
            guild_level: 0,
            template_pick: None,
            tip: tip::HoverTip::default(),
            mobile: mobile::MobilePage::default(),
            unclaimed: unclaimed::Unclaimed::default(),
            tool: None,
            salvage_kit: None,
            kit_reuse: None,
            wiki: (None, ItemNames::default(), Vec::new()),
            market_searches: Vec::new(),
            market_sell: MarketSell::default(),
            upgrade_drops: Vec::new(),
            dye: None,
            dye_tips: dye::DyeTips::default(),
            pcon_names: Vec::new(),
        }
    }
}

impl InventoryHost {
    /// The store, for GWToolbox's Account Inventory.
    pub const fn store(&self) -> &InventoryStore {
        &self.store
    }

    /// Milliseconds since the host began.
    fn now_ms(&self) -> u32 {
        u32::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u32::MAX)
    }

    /// A double click on `item` in `page`'s slot `slot`
    /// (`tools::double_click`): an order, or a kit's tool drag (`tool`).
    fn use_item(&mut self, tree: &mut Tree, page: FrameId, slot: usize, item: u32) {
        match tools::double_click(&self.store, item) {
            Some(UseAction::Order(command)) => self.commands.push(command),
            Some(UseAction::Tool(mode)) => self.start_tool(tree, page, slot, item, mode),
            None => {}
        }
    }

    /// The instance's type, for the drop gate.
    pub const fn set_mission_map(
        &mut self,
        map: Option<eden_client::agent_text::filter::MissionMap>,
    ) {
        self.ground.set_map(map);
    }

    /// Releases the wire strings closed trade windows and prompts held.
    pub fn release_wires(&mut self, service: &mut StringService) {
        self.stale_wires.extend(self.ground.take_released());
        release_all(service, self.stale_wires.drain(..));
    }

    /// Another instance gives the item ids out again: every prompt and batch
    /// job that would order about an old one ends, and nothing is sent.
    pub fn new_instance(&mut self, tree: &mut Tree) {
        self.job = None;
        self.close_confirm(tree);
        self.ground.new_instance(tree);
        self.close_salvage_prompt(tree);
        self.storage_click.split_moves.clear();
        for prompt in [self.storage_click.split.take(), self.offer_split.take()]
            .into_iter()
            .flatten()
        {
            prompt.close(tree);
        }
        if let Some((split, _)) = self.split.take() {
            split.close(tree);
        }
    }

    /// Re-projects every open inventory window (a pref changed).
    fn refresh_all(&mut self, tree: &mut Tree, forms: Option<&UiForms>) {
        if self.window.is_some() {
            let view = self.view();
            if let Some(w) = self.window.as_mut() {
                w.update(tree, &view);
            }
        }
        self.refresh_equip(tree, forms);
        self.refresh_storage(tree);
        self.refresh_trade(tree);
        self.refresh_dye(tree);
    }

    /// `OpenBackpack` .. `OpenBag2` (`0xb2`–`0xb5`): the dialog, its bag
    /// `bag` docked or undocked.
    pub fn open_bag(&mut self, tree: &mut Tree, forms: Option<&UiForms>, bag: usize) {
        if self.equip.is_none() {
            let view = self.equip_view();
            self.equip = forms.and_then(|f| EquipmentWindow::open(tree, f, &view));
            self.restore_docked();
            // A key that opened the dialog shows its bag (Assumed: the saved
            // bag being that one does not close it again).
            if self.equip.as_ref().and_then(EquipmentWindow::docked_bag) != Some(bag) {
                self.toggle_docked(bag);
            }
        } else {
            self.toggle_docked(bag);
        }
        self.refresh_equip(tree, forms);
    }

    /// Toggling a bag: docks `bag`, or undocks it; docking saves `bag + 1`,
    /// undocking saves nothing.
    fn toggle_docked(&mut self, bag: usize) {
        let Some(e) = self.equip.as_mut() else {
            return;
        };
        e.toggle_bag(bag);
        if e.docked_bag() == Some(bag) {
            let raw = u32::try_from(bag).map_or(0, |b| b.saturating_add(1));
            self.attached_bag = raw;
            self.attached_bag_write = Some(raw);
        }
    }

    /// As the inventory opens: the saved attached bag docked again
    /// when the player still carries a bag there.
    fn restore_docked(&mut self) {
        let Some(bag) = self.attached_bag.checked_sub(1) else {
            return;
        };
        let carried = u8::try_from(bag)
            .ok()
            .and_then(|b| self.store.player()?.bag_at(BagSlot(b)))
            .is_some();
        let Some(e) = self.equip.as_mut() else {
            return;
        };
        if carried
            && let Ok(bag) = usize::try_from(bag)
            && e.docked_bag() != Some(bag)
        {
            e.toggle_bag(bag);
        }
    }

    /// Each frame, `pref` (the saved attached bag in the Options model):
    /// the host's owed write first, else the model's value is adopted.
    pub fn sync_attached_bag(&mut self, pref: u32) -> Option<u32> {
        if let Some(write) = self.attached_bag_write.take() {
            return Some(write);
        }
        self.attached_bag = pref;
        None
    }

    /// One bag's slots as a page draws them, with a basic bag's title.
    fn bag_view(&self, slot: BagSlot) -> Option<BagView> {
        let items = self.store.bag_items(slot)?;
        let title = self
            .bag_titles
            .get(usize::from(slot.0))
            .copied()
            .flatten()
            .and_then(|(_, h)| h.map(StringKey::Wire));
        Some(BagView {
            slots: items.iter().map(|id| self.slot_item((*id)?)).collect(),
            title,
        })
    }

    /// Each basic bag slot's header shows its bag item's name, composed when
    /// the bag changes; the windows are projected
    /// again then.
    pub fn name_bags(
        &mut self,
        tree: &mut Tree,
        forms: Option<&UiForms>,
        service: &mut StringService,
    ) {
        let mut changed = false;
        for slot in 0..BASIC_BAGS {
            let bag = u8::try_from(slot)
                .ok()
                .and_then(|s| self.store.bag_item(BagSlot(s)));
            let held = self.bag_titles.get(slot).copied().flatten();
            let same = held.map(|(item, _)| item) == bag;
            if same && held.is_none_or(|(_, h)| h.is_some()) {
                continue;
            }
            // Without the item's details yet, asked again next frame.
            let name = bag.and_then(|item| self.item_name(item, naming::flag::COUNT));
            if same && name.is_none() {
                continue;
            }
            if let Some((_, Some(handle))) = held {
                self.stale_wires.push(handle);
            }
            let title = bag.map(|item| (item, name.map(|wire| service.submit_wire(wire))));
            if let Some(t) = self.bag_titles.get_mut(slot) {
                *t = title;
            }
            changed = true;
        }
        if changed {
            self.refresh_all(tree, forms);
        }
    }

    /// The item on bag page `bag`, slot `slot`.
    /// The items clicked since the last call, the player's
    /// inventory, the storage window's shown pane while it is open
    /// (`GetIsStorageOpen`, `GetStoragePage`), and where orders go.
    pub fn take_clicks(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.clicks)
    }

    /// See [`Self::take_clicks`].
    pub fn push_orders(&mut self, orders: impl IntoIterator<Item = ItemOrder>) {
        self.commands.extend(orders);
    }

    /// One tick of the running job; its orders queue for the link.
    pub fn advance(&mut self) {
        let now = self.now_ms();
        let step = match self.job.as_mut() {
            Some(Job::Identify(job)) => job.step(&self.store, now),
            Some(Job::Salvage(job)) => job.step(&self.store, now),
            Some(Job::Sort(job)) => job.step(&self.store, now),
            None => return,
        };
        match step {
            Step::Send(command) => self.commands.push(command),
            Step::SendAll(commands) => self.commands.extend(commands),
            Step::Wait => {}
            Step::Done => self.job = None,
            Step::TimedOut => {
                tracing::info!("inventory: a batch step did not land in time; the job stops");
                if matches!(self.job, Some(Job::Salvage(_))) {
                    self.commands.push(ItemOrder::SalvageCancel);
                }
                self.job = None;
            }
        }
    }

    /// Whether a job runs (the window keeps ticking).
    pub fn animating(&self) -> bool {
        self.job.is_some()
    }

    /// The orders since the last call, oldest first.
    /// The player's pickup sounds since the last call.
    pub fn take_pickup_sounds(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.pickup_sounds)
    }

    /// The items swapped into a storage bag since the last take,
    /// for the weapon sets (`EquipSets::remove_item`).
    pub fn take_set_removals(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.set_removals)
    }

    pub fn take_commands(&mut self) -> Vec<ItemOrder> {
        let trade = self.store.trade_mut().take_commands();
        self.commands
            .extend(trade.into_iter().map(ItemOrder::Trade));
        self.commands.extend(self.pvp.take_orders());
        std::mem::take(&mut self.commands)
    }

    /// The player's prebuilt flag and the instance type, for the
    /// equipment pane's `SaveLoad` button; an open pane follows.
    pub fn set_template_context(
        &mut self,
        tree: &mut Tree,
        forms: Option<&UiForms>,
        prebuilt: bool,
        mission_map: Option<u32>,
    ) {
        if self.template_context != (prebuilt, mission_map) {
            self.template_context = (prebuilt, mission_map);
            self.refresh_equip(tree, forms);
        }
    }

    /// The controlled agent's primary profession and, by `hero`, each
    /// hero's, for the `PvP` equipment window's lists.
    pub fn set_pvp_professions(
        &mut self,
        tree: &mut Tree,
        profession: u32,
        hero: impl Fn(u32) -> Option<u32>,
    ) {
        self.pvp.set_professions(tree, profession, hero);
    }

    /// The `PvP` equipment window's shot page (`world_ui`'s `pvp_item`):
    /// every chapter (the mask `0xff`), no spec. An
    /// Elementalist (6) with the first staff picked. The portraits hold
    /// `player`'s doll, as the game's always do.
    pub fn open_pvp_shot(&mut self, tree: &mut Tree, player: u32) {
        /// The shot's profession: Elementalist.
        const ELEMENTALIST: u32 = 6;
        /// item type staff.
        const STAFF: u32 = 0x1a;
        self.pvp.set_posse(tree, vec![(player, None)]);
        self.pvp.pump(tree, &[ItemMessage::ChapterMask([0xff; 4])]);
        self.pvp.set_professions(tree, ELEMENTALIST, |_| None);
        if !self.pvp.is_open() {
            self.pvp.toggle(tree, None);
            self.pvp.pick_first_of_type(tree, STAFF);
        }
    }

    /// A shot page's end: every inventory window and prompt, the `PvP`
    /// equipment window and the shot's item tip closed.
    pub fn close_shot(&mut self, tree: &mut Tree) {
        self.close_all(tree);
        if self.pvp.is_open() {
            self.pvp.toggle(tree, None);
        }
        self.close_tip_shot();
    }

    /// The player's guild's level, for the cape slot; an open pane follows.
    pub fn set_guild_level(&mut self, tree: &mut Tree, forms: Option<&UiForms>, level: u32) {
        if self.guild_level != level {
            self.guild_level = level;
            self.refresh_equip(tree, forms);
        }
    }

    /// The `SaveLoad` menu's pick since the last call.
    pub fn take_template_pick(&mut self) -> Option<u32> {
        self.template_pick.take()
    }

    /// The controlled character's equipment for an equipment template's
    /// Load: its inventory and, per slot, whether the item there is a `PvP`
    /// one and its index in the client's table.
    pub fn equipment_view(&self) -> Option<crate::skills_feed::EquipmentView> {
        let controlled = self.posse.first().copied();
        let inventory = controlled.and_then(|a| self.store.inventory_of_agent(a, controlled))?;
        let mut view = crate::skills_feed::EquipmentView {
            inventory,
            ..Default::default()
        };
        if let Some(items) = self.store.equipped_in(inventory) {
            for (slot, id) in view.slots.iter_mut().zip(items) {
                *slot = id.and_then(|id| self.store.item(id)).map(|item| {
                    let codes = item.high.as_ref().map_or(&[][..], |h| &h.codes);
                    eden_client::template::apply::Equipped::of(item.data.flags, codes)
                });
            }
        }
        Some(view)
    }

    /// `ToggleAllBags`: opens the window, or closes it.
    pub fn toggle(&mut self, tree: &mut Tree) {
        if let Some(w) = self.window.take() {
            w.close(tree);
        } else {
            let view = self.view();
            self.window = Some(InventoryBags::open(tree, &view));
        }
    }

    /// `CloseAllPanels`: every inventory window and prompt.
    pub fn close_all(&mut self, tree: &mut Tree) {
        if let Some((split, _)) = self.split.take() {
            split.close(tree);
        }
        self.close_confirm(tree);
        self.menu = None;
        if let Some(w) = self.window.take() {
            w.close(tree);
        }
        self.close_equipment(tree);
        if let Some(s) = self.storage.take() {
            s.close(tree);
        }
        if self.trade.is_some() {
            self.store.trade_mut().abort();
            self.close_trade(tree);
        }
        if let Some(d) = self.equip_set.take() {
            d.close(tree);
        }
        self.close_dye(tree);
        self.close_unclaimed(tree);
    }

    /// A window's close box: `true` when `frame` is one of these (closed).
    pub fn close_clicked(&mut self, tree: &mut Tree, frame: eden_ui::game::FrameId) -> bool {
        if self.dye_close_clicked(tree, frame) || self.unclaimed_close_clicked(tree, frame) {
            return true;
        }
        if self.window.as_ref().is_some_and(|w| w.window == frame)
            && let Some(w) = self.window.take()
        {
            w.close(tree);
            return true;
        }
        if self.equip.as_ref().is_some_and(|e| e.window == frame) {
            self.close_equipment(tree);
            return true;
        }
        if self.equip_set.as_ref().is_some_and(|d| d.window == frame)
            && let Some(d) = self.equip_set.take()
        {
            d.close(tree);
            return true;
        }
        if self.trade.as_ref().is_some_and(|t| t.window == frame) {
            self.store.trade_mut().abort();
            self.close_trade(tree);
            return true;
        }
        if self.storage.as_ref().is_some_and(|s| s.window == frame)
            && let Some(s) = self.storage.take()
        {
            if let Some((split, _)) = self.split.take() {
                split.close(tree);
            }
            s.close(tree);
            return true;
        }
        false
    }

    /// Whether the character the pane shows ([`Self::doll_agent`]) carries a
    /// bundle, each frame: its hand items rest meanwhile.
    pub fn set_bundle(&mut self, tree: &mut Tree, forms: Option<&UiForms>, on: bool) {
        if self.bundle != on {
            self.bundle = on;
            self.refresh_equip(tree, forms);
        }
    }

    /// The weapons dropped over another frame since the last call: item and
    /// point (the weapon bar's drag-to-equip, `world_ui::hud`).
    pub fn take_unclaimed_weapon_drops(&mut self) -> Vec<(u32, [f32; 2])> {
        std::mem::take(&mut self.weapon_drops)
    }

    /// `item`'s "Hide this when selling" row (an item with a
    /// model id and a value), or "Show this when selling" once listed.
    fn merchant_row(&self, item: u32) -> Option<(StringKey, MenuRow)> {
        use eden_client::qol::merchant::{HiddenItems, MerchantItem};
        let it = MerchantItem::of(self.store.item(item)?, false);
        HiddenItems::can_flag(&it).then(|| {
            let text = if self.merchant_hidden.0.contains(it.model_id) {
                EdenText::MerchantShowWhenSelling
            } else {
                EdenText::MerchantHideWhenSelling
            };
            (eden(text, None), MenuRow::MerchantToggle(it.model_id))
        })
    }

    /// The merchant's per-item list.
    pub const fn merchant_hidden(&self) -> &eden_client::qol::merchant::HiddenItems {
        &self.merchant_hidden.0
    }

    /// The list as its file holds it (not a change).
    pub fn set_merchant_hidden(&mut self, list: eden_client::qol::merchant::HiddenItems) {
        self.merchant_hidden = (list, false);
    }

    /// The slot menu's row pressed on `model`.
    #[cfg(any(test, feature = "test-support"))]
    pub fn toggle_merchant_hidden(&mut self, model: u32) {
        self.merchant_hidden.0.toggle(model);
        self.merchant_hidden.1 = true;
    }

    /// The slot menu changed the list since the last call.
    pub const fn take_merchant_hidden_changed(&mut self) -> bool {
        std::mem::replace(&mut self.merchant_hidden.1, false)
    }

    /// OURS: what a Python script does in a trade, as the window's buttons. `false`:
    /// it cannot be done now.
    pub fn script_trade(&mut self, tree: &mut Tree, act: ScriptTrade) -> bool {
        let gold = self.store.gold().0;
        let trade = self.store.trade();
        let (open, submitted) = (trade.open, trade.submitted);
        let done = match act {
            ScriptTrade::Ask(agent) => {
                self.close_trade(tree);
                self.store.trade_mut().request(agent);
                return true;
            }
            _ if !open => false,
            ScriptTrade::Accept => self.store.trade_mut().confirm(),
            ScriptTrade::Cancel => {
                self.store.trade_mut().abort();
                self.close_trade(tree);
                return true;
            }
            ScriptTrade::Change => submitted && self.store.trade_mut().modify(0),
            ScriptTrade::Submit(offered) => {
                !submitted && offered <= gold && self.store.trade_mut().submit(offered)
            }
            ScriptTrade::Offer(item, quantity) => {
                let Some(stack) = self.store.item(item).map(|item| item.quantity.max(1)) else {
                    return false;
                };
                let quantity = if quantity == 0 { stack } else { quantity };
                quantity <= stack && {
                    self.offer_quantity(item, quantity);
                    true
                }
            }
            ScriptTrade::TakeBack(item) => {
                let offered = trade.mine.items.iter().any(|offer| offer.item == item);
                if offered {
                    self.store.trade_mut().take_back(Some(item));
                }
                offered
            }
        };
        if done {
            self.refresh_trade(tree);
        }
        done
    }

    /// OURS: the trade with another player, for a Python script.
    pub const fn trade(&self) -> &eden_client::inventory::trade::TradeSession {
        self.store.trade()
    }

    /// Which weapon sets the Weapon Sets dialog enables (the weapon bar's
    /// slots).
    pub fn weapon_sets(&self) -> [bool; equip_set::SETS] {
        self.weapon_sets
    }

    /// The weapon sets as the prefs hold them.
    pub const fn set_weapon_sets(&mut self, sets: [bool; equip_set::SETS]) {
        self.weapon_sets = sets;
    }

    /// The dialog's check changes since the last call, `(set, on)`, for the
    /// host to write to the prefs.
    pub fn take_weapon_set_changes(&mut self) -> Vec<(usize, bool)> {
        std::mem::take(&mut self.weapon_set_changes)
    }

    /// The refillers' items seen since the last call.
    pub fn take_pcon_names(&mut self) -> Vec<PconSeen> {
        std::mem::take(&mut self.pcon_names)
    }

    /// A Salvage All / Identify All job runs (its `355`s are not the salvage
    /// window's).
    pub const fn job_active(&self) -> bool {
        self.job.is_some()
    }

    /// The Options window's switches changed: every open window redraws its
    /// slots, and the next slot menu follows them.
    pub fn set_features(
        &mut self,
        tree: &mut Tree,
        forms: Option<&UiForms>,
        features: InventoryFeatures,
    ) {
        if self.features != features {
            self.features = features;
            self.refresh_all(tree, forms);
        }
    }

    /// The window's size may have changed (a resize drag, a rescale); the
    /// `PvP` equipment window's too (`pvp::PvpHost::relayout`).
    pub fn relayout(&mut self, tree: &mut Tree) {
        if let Some(w) = self.window.as_ref() {
            w.layout(tree);
        }
        self.pvp.relayout(tree);
    }

    /// The listed bags of the player's inventory as the window draws them;
    /// their slots go to [`Self::pages`].
    fn view(&mut self) -> InventoryView {
        self.pages = (0..LISTED_BAGS)
            .map(BagSlot)
            .filter(|&slot| self.store.bag_items(slot).is_some())
            .collect();
        let bags = self
            .pages
            .iter()
            .filter_map(|&slot| self.bag_view(slot))
            .collect();
        InventoryView { bags }
    }
}

/// OURS: what a Python script does in a trade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScriptTrade {
    /// Asks the player with this agent.
    Ask(u32),
    /// Accepts both offers.
    Accept,
    /// Ends the trade.
    Cancel,
    /// Takes the submitted offer back.
    Change,
    /// Submits the offer with this gold.
    Submit(u32),
    /// Offers this many of an item, 0 for all.
    Offer(u32, u16),
    /// Takes an item out of the offer.
    TakeBack(u32),
}
