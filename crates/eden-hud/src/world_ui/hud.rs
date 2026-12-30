//! The world's combat HUD windows: the target bar and the skill monitor under
//! it.
//!
//! Fed from three places, each frame:
//! - the link's `159`/`160`/`162`/`163` notifies ([`HudHost::pump`], from
//!   `WorldUi::pump_items`) into `eden_client::casting::CastFeed`, whose
//!   queues run on the host's clock into the monitors;
//! - the agent view's selection (the name tags' `selected`: Eden's
//!   selection is the client's **manual** one) and each drawn agent's
//!   identity (`eden_world::agent_view::hud::identities`);
//! - the party feed's health, status, professions and names.
//!
//! The target bar clears the selection through [`WorldUi::take_deselections`]:
//! its close button (a manual selection of nothing), and a selected agent that
//! is dead with a relation other than 1 (the death status update). **Eden's**:
//! the death rule is applied to a dead selection, not to the transition (a
//! corpse selected after death drops too); the map is the viewer's
//! (`VIEWER_MAP`, explorable) and there are no mission flags; an NPC's class
//! flags are `86`'s, kept by the session world per tagged model id, so a
//! same-team NPC reads relation 1 / 6 / 5 / 4 as its class says; the combo dot
//! is the skillbar state's `92 ComboState` on the target (stored at once, not
//! through the agent's effect queue — `eden_client::skillbar::state`'s recorded
//! divergence); an item target is named the item's coded name and a gadget its
//! own else its class's name (`263`/`275`), both through the name tags' names
//! (`WorldUi::name_ground_items`, the session's `NameBook`).
//!
//! Eden-original glue; the rules are `eden_client::target_bar`'s and
//! `eden_client::casting`'s.

use std::time::Instant;

use eden_client::casting::{CastFeed, SkillMonitors};
use eden_client::skillbar::SkillId;
use eden_client::ui_strings::StringKey;
use eden_link::game::ItemMessage;
use eden_ui::game::skill_monitor::MonitorWindow;
use eden_ui::game::target::TargetWindow;
use eden_ui::game::{Notify, Tree};

use super::WorldUi;

use frame::bar_fill;
pub use shot_pages::FACTION_SHOT_PAGE;

/// The HUD windows and their state.
#[derive(Debug)]
pub struct HudHost {
    casts: CastFeed,
    /// The caster animations the feed raised, until the agent view takes
    /// them (`WorldUi::take_cast_views`); bounded by `frame::MAX_CAST_VIEWS`.
    cast_views: Vec<eden_client::casting::CastView>,
    monitors: SkillMonitors,
    /// GWToolbox's Skill Monitor widget.
    pub(super) skill_history: skill_history::SkillHistoryHost,
    /// The client's cast bar.
    warmup: eden_client::skill_warmup::SkillWarmup,
    warmup_window: Option<eden_ui::game::skill_warmup::WarmupWindow>,
    target: Option<TargetWindow>,
    monitor: Option<MonitorWindow>,
    /// The monitor row under the pointer this frame, for its skill tip
    /// ([`Self::track_monitor_tip`]).
    monitor_tip: Option<(SkillId, eden_ui::game::Rect)>,
    /// Selections to clear, oldest first.
    deselect: Vec<u32>,
    /// The agent the target bar shows.
    target_agent: Option<u32>,
    epoch: Instant,
    /// The experience bar (`xp_bar`).
    xp_bar: xp_bar::XpBarHost,
    /// The in-game clock (`game_clock`).
    game_clock: game_clock::GameClockHost,
    /// The damage monitor (`damage_monitor`).
    damage: damage_monitor::DamageHost,
    /// The mission HUD (`mission`).
    pub(super) mission: mission::MissionHost,
    /// The quest log (`quests`).
    pub(super) quests: quests::QuestHost,
    /// The weapon bar (`weapons`).
    weapons: weapons::WeaponHost,
    /// The Bundle button (`bundle`).
    bundle: bundle::BundleHost,
    /// The hero command panels (`heroes`).
    heroes: heroes::HeroHost,
    /// The player's pet panel (`pet`).
    pet: pet::PetHost,
    /// The minion list (`minions`).
    pub(in crate::world_ui) minions: minions::MinionsHost,
    /// The NPC / gadget dialog (`npc`).
    npc: npc::NpcHost,
    /// Coded lines for the chat (channel 10): the party search's.
    notes: Vec<Vec<u16>>,
    /// The shot pages' windows (`shot`).
    pub(super) shot: shot::HudShot,
    /// The player's health and energy bars (`stats`).
    stats: stats::StatHost,
    /// The guild window (`guild`).
    pub(super) guild: guild::GuildHost,
    /// The friends window (`friends`).
    pub(super) friends: friends::FriendsHost,
    /// The observer window (`observer`).
    observer: observer::ObserverHost,
    /// The observer's parties HUD (`observed`).
    observed: observed::ObservedHost,
    /// The observer's auto-viewpoint box (`observe_auto`).
    observe_auto: observe_auto::ObserveAutoHost,
    /// The party window while observing (`observe_switch`).
    observe_switch: observe_switch::ObserveSwitchHost,
    /// The merchant window (`vendor`).
    vendor: vendor::VendorHost,
    /// The salvage window (`salvage`).
    salvage: salvage::SalvageHost,
    /// The upgrade session and window (`upgrade`).
    upgrade: upgrade::UpgradeHost,
    /// The Score Chart (`score_chart`).
    score_chart: score_chart::ScoreChartHost,
    /// GWToolbox's lines, widgets and flash causes (`qol`).
    qol: qol::QolHost,
    /// GWToolbox's Drop Tracker (`drop_tracker`).
    drop_tracker: drop_tracker::DropTracker,
    /// GWToolbox's Obfuscator and the player table's names (`obfuscator`).
    obfuscator: obfuscator::Obfuscator,
    /// GWToolbox's Builds and Hero Builds windows (`builds`).
    builds: builds::BuildsHost,
    /// The merchant's hidden-items file (`merchant_hidden`).
    merchant_hidden: merchant_hidden::MerchantHidden,
    /// GWToolbox's Timer and Latency widgets, `/age2` (`timers`).
    pub(super) timers: timers::TimersHost,
    /// GWToolbox's Travel window (`travel`).
    travel: travel::TravelHost,
    /// The Game view's full-screen label (`game_label`).
    game_label: game_label::GameLabelHost,
    /// The reward screen (`reward_screen`).
    reward_screen: reward_screen::RewardScreenHost,
    /// The `NotifyText` window (`notify_text`).
    notify_text: notify_text::NotifyTextHost,
    /// The Book window (`book`).
    book: book::BookHost,
    /// The Hint window (`hints`).
    hints: hints::HintsHost,
    /// The Announcement window (`announcement`).
    announcement: announcement::AnnouncementHost,
    /// The skill tome window (`skill_tome`).
    pub(super) skill_tome: skill_tome::SkillTomeHost,
    /// The Signet of Capture dialog (`skill_capture`).
    pub(super) skill_capture: skill_capture::SkillCaptureHost,
    /// The faction donation page's shot page is shown.
    faction_shot: bool,
    /// GWToolbox's Party Search window (`party_search`).
    pub(super) party_search: party_search::PartySearchHost,
    /// The Party Broadcast's once-told notice (`trade_feed`).
    broadcast_notice: trade_feed::BroadcastNotice,
    /// The Tournament Information window (`auto_tourn`).
    pub(super) auto_tourn: auto_tourn::AutoTournHost,
    /// The Feat board (`feat_board`).
    pub(super) feat_board: feat_board::FeatBoardHost,
    /// The hair stylist.
    pub(super) hair: hair_stylist::HairHost,
    /// The mercenary hero registration.
    pub(super) merc: mercenary_roster::MercHost,
    /// GWToolbox's Trade window.
    pub(super) trade_window: trade_window::TradeWindowHost,
    /// The material price viewer.
    pub(super) material_prices: material_prices::MaterialPricesHost,
    // GWToolbox's GWMarket window.
    /// GWToolbox's GWMarket window.
    pub(super) market_window: market_window::MarketWindowHost,
    /// GWToolbox's Reroll window (`reroll`).
    reroll: reroll::RerollHost,
    /// GWToolbox's Collector's Edition dances.
    collector: eden_client::qol::collector_dance::CollectorDance,
    /// The party window's pets and allies (`allies`).
    allies: allies::AlliesHost,
    /// GWToolbox's Observer Module (`qol_observer`).
    qol_observer: qol_observer::QolObserver,
    /// GWToolbox's Agent Appearance window (`qol_appearance`).
    qol_appearance: qol_appearance::QolAppearance,
    /// The weather settings window.
    pub(in crate::world_ui) weather_editor: weather_editor::WeatherEditorHost,
    /// GWToolbox's Day and Night window (`day_night`).
    pub day_night: day_night::DayNightHost,
    /// GWToolbox's social switches (`qol_social`).
    social: qol_social::SocialHost,
    /// GWToolbox's dev-tool windows (`dev_tools`).
    pub dev_tools: dev_tools::DevToolsHost,
    /// GWToolbox's Target Info window (`target_info`).
    target_info: target_info::TargetInfoHost,
    /// GWToolbox's Info window (`info_window`).
    info_window: info_window::InfoWindowHost,
    /// The message-log rings (the Info window's logs; a
    /// later timeline reads the same).
    pub(super) message_log: eden_client::qol::message_log::MessageLog,
}

impl Default for HudHost {
    fn default() -> Self {
        Self {
            casts: CastFeed::default(),
            cast_views: Vec::new(),
            monitors: SkillMonitors::default(),
            skill_history: skill_history::SkillHistoryHost::default(),
            warmup: eden_client::skill_warmup::SkillWarmup::default(),
            warmup_window: None,
            target: None,
            monitor: None,
            monitor_tip: None,
            deselect: Vec::new(),
            target_agent: None,
            epoch: Instant::now(),
            xp_bar: xp_bar::XpBarHost::default(),
            game_clock: game_clock::GameClockHost::default(),
            damage: damage_monitor::DamageHost::default(),
            mission: mission::MissionHost::default(),
            quests: quests::QuestHost::default(),
            weapons: weapons::WeaponHost::default(),
            bundle: bundle::BundleHost::default(),
            heroes: heroes::HeroHost::with_store(eden_feeds::chat_feed::prefs::store()),
            pet: pet::PetHost::default(),
            minions: minions::MinionsHost::default(),
            npc: npc::NpcHost::default(),
            notes: Vec::new(),
            shot: shot::HudShot::default(),
            stats: stats::StatHost::default(),
            guild: guild::GuildHost::default(),
            friends: friends::FriendsHost::default(),
            observer: observer::ObserverHost::default(),
            observed: observed::ObservedHost::default(),
            observe_auto: observe_auto::ObserveAutoHost::default(),
            observe_switch: observe_switch::ObserveSwitchHost::default(),
            vendor: vendor::VendorHost::default(),
            salvage: salvage::SalvageHost::default(),
            upgrade: upgrade::UpgradeHost::default(),
            score_chart: score_chart::ScoreChartHost::default(),
            qol: qol::QolHost::default(),
            drop_tracker: drop_tracker::DropTracker::default(),
            obfuscator: obfuscator::Obfuscator::default(),
            builds: builds::BuildsHost::default(),
            merchant_hidden: merchant_hidden::MerchantHidden::default(),
            timers: timers::TimersHost::default(),
            travel: travel::TravelHost::default(),
            game_label: game_label::GameLabelHost::default(),
            reward_screen: reward_screen::RewardScreenHost::default(),
            notify_text: notify_text::NotifyTextHost::default(),
            book: book::BookHost::default(),
            hints: hints::HintsHost::default(),
            announcement: announcement::AnnouncementHost::default(),
            skill_tome: skill_tome::SkillTomeHost::default(),
            skill_capture: skill_capture::SkillCaptureHost::default(),
            faction_shot: false,
            party_search: party_search::PartySearchHost::default(),
            broadcast_notice: trade_feed::BroadcastNotice::default(),
            auto_tourn: auto_tourn::AutoTournHost::default(),
            feat_board: feat_board::FeatBoardHost::default(),
            hair: hair_stylist::HairHost::new(eden_base::flow_mode::mock_flow()),
            merc: mercenary_roster::MercHost::new(eden_base::flow_mode::mock_flow()),
            trade_window: trade_window::TradeWindowHost::default(),
            material_prices: material_prices::MaterialPricesHost::default(),
            // GWToolbox's GWMarket window.
            market_window: market_window::MarketWindowHost::default(),
            reroll: reroll::RerollHost::default(),
            collector: eden_client::qol::collector_dance::CollectorDance::default(),
            allies: allies::AlliesHost::default(),
            qol_observer: qol_observer::QolObserver::default(),
            qol_appearance: qol_appearance::QolAppearance::default(),
            weather_editor: weather_editor::WeatherEditorHost::default(),
            day_night: day_night::DayNightHost::default(),
            social: qol_social::SocialHost::default(),
            dev_tools: dev_tools::DevToolsHost::default(),
            target_info: target_info::TargetInfoHost::default(),
            info_window: info_window::InfoWindowHost::default(),
            message_log: eden_client::qol::message_log::MessageLog::default(),
        }
    }
}

impl WorldUi {
    /// The quest log's double-clicked quests' `mapTo` since the last call
    /// (`eden_maps::maps_hud` travels to the nearest outpost).
    pub fn take_quest_travels(&mut self) -> Vec<u32> {
        self.hud.quests.take_travels()
    }

    /// The world map's "Set active quest": the quest log's own row
    /// click, so `CtoS 20` goes out with the next frame's commands.
    pub fn select_quest(&mut self, id: u32) {
        self.hud.quests.select(id);
    }

    /// `/quest` submitted (`world_ui::chat_cmds`).
    pub fn ping_quest(&mut self) {
        self.hud.quests.ping();
    }

    /// The submitted `/quest`'s lines, once decoded.
    pub fn take_quest_ping(
        &mut self,
        res: &mut eden_ui::game::Resources,
    ) -> Option<eden_ui::game::quest_ping::QuestPing> {
        self.hud.quests.take_ping(res.strings())
    }

    /// `/duncan`'s quest, its coded status text (`None` without
    /// it; `world_ui::chat_cmds::part1`).
    pub fn quest_objectives(&self, id: u32) -> Option<Vec<u16>> {
        self.hud.quests.objectives_of(id)
    }
}

mod bundle;
mod frame;
mod link;
mod shot_pages;
mod social;
mod windows;
// GWToolbox's dev-tool windows.
pub mod dev_tools;
// GWToolbox's Clock widget, placed and saved.
mod clock_host;
// GWToolbox's Duping window.
pub(super) mod duping;
// GWToolbox's Materials window (quotes).
pub(super) mod materials;
// GWToolbox's AoE effect tracker, fed.
pub(super) mod aoe;
// The hovered skill for its rings.
pub(super) mod friends;
mod guild;
// The hair stylist (`StoC InteractUi` kind 3).
pub(super) mod hair_stylist;
// The mercenary roster (`StoC InteractUi` kind 4).
pub(super) mod mercenary_roster;
pub(super) use guild::literal;
mod heroes;
mod minions;
mod mission;
mod npc;
mod observe_auto;
mod observe_switch;
mod observed;
mod observer;
mod pet;
pub mod qol;
mod skill_rings;
// The Drop Tracker.
mod drop_tracker;
// The Obfuscator and the player table's names.
mod obfuscator;
// The Builds and Hero Builds windows.
mod builds;
// Lazy chest looting.
mod lazy_chest;
// The merchant's hidden-items file.
mod merchant_hidden;
// The party window's pets and allies.
mod allies;
// GWToolbox's hotkeys and their window.
mod qol_hotkeys;
// GWToolbox's Observer Module.
mod qol_observer;
// The Agent Appearance window's host.
mod qol_appearance;
// The Day and Night window's host.
pub(super) mod day_night;
pub(super) mod weather_editor;
// Auto-accept, Away / Online, the tick toggle.
mod qol_social;
// GWToolbox's InfoWindow.
mod info_window;
// GWToolbox's TargetInfoWindow.
mod target_info;
// The client's network status light (`DnStat`).
pub mod qol_net_status;
// The widgets' saved places and the lock switch.
mod qol_layout;
// GWToolbox's "Toolbox Settings" block.
mod quests;
mod salvage;
mod score_chart;
pub mod toolbox_settings;
// GWToolbox's Skill Monitor widget.
mod skill_history;
// GWToolbox's timers.
pub(super) mod shot;
// The damage monitor.
mod damage_monitor;
// The in-game clock.
mod game_clock;
mod stats;
pub mod timers;
// The experience bar.
mod xp_bar;
// Twitch chat.
mod travel;
// The Game view's full-screen label.
mod game_label;
pub use game_label::SHOT_PAGE as GAME_LABEL_SHOT_PAGE;
// The reward screen.
mod reward_screen;
pub use reward_screen::SHOT_PAGE as REWARD_SCREEN_SHOT_PAGE;
// The Hint window.
mod hints;
// The NotifyText window.
mod notify_text;
// The Book window.
mod book;
pub use book::CIPHER_SHOT_PAGE as BOOK_CIPHER_SHOT_PAGE;
// The Announcement window.
mod announcement;
pub use hints::SHOT_PAGE as HINT_SHOT_PAGE;
// The skill tome window.
pub(super) mod skill_tome;
pub use skill_tome::SHOT_PAGE as SKILL_TOME_SHOT_PAGE;
// The Signet of Capture dialog.
pub(super) mod skill_capture;
pub use npc::PLACE_SHOT_PAGE as SKILL_PLACE_SHOT_PAGE;
pub use npc::SKILL_HOVER_SHOT_PAGE as NPC_SKILL_HOVER_SHOT_PAGE;
pub use skill_capture::SHOT_PAGE as SKILL_CAPTURE_SHOT_PAGE;

impl HudHost {
    /// The NPC dialog's skill option under the pointer (`npc::NpcHost::hovered_skill`).
    pub(super) fn npc_hovered_skill(
        &self,
        tree: &eden_ui::game::Tree,
    ) -> Option<(eden_client::skill::SkillId, eden_ui::game::FrameId)> {
        self.npc.hovered_skill(tree)
    }

    /// The mercenary roster's player: the controlled appearance word and
    /// player `player`'s name in the player table.
    pub(super) fn set_merc_own(&mut self, appearance: Option<u32>, player: Option<u32>) {
        let name = player
            .and_then(|p| u16::try_from(p).ok())
            .and_then(|slot| self.obfuscator.player_name(slot));
        self.merc.set_own(appearance.zip(name));
    }

    /// A rotation entry in the quest log, its `map_to`
    /// (`quests::QuestHost::daily_map_to`).
    pub fn daily_map_to(
        &self,
        kind: eden_client::daily_quests::Kind,
        quest: eden_client::daily_quests::Quest,
    ) -> Option<u16> {
        self.quests.daily_map_to(kind, quest)
    }

    /// The reward screen's and the cipher window's model scenes, each frame.
    ///
    /// # Errors
    ///
    /// A GPU condition building or showing the scene.
    pub fn feed_reward_model(
        &mut self,
        viewports: &mut eden_render::ui_viewport::UiViewports,
        worker: &mut eden_figures::ui_viewport_scene::doll_worker::DollWorker,
    ) -> Result<(), eden_render::RenderError> {
        self.reward_screen.feed(viewports, worker)?;
        // The cipher window's case, on the same path.
        self.book.feed(viewports, worker)
    }

    /// The renderer was lost: the reward screen's model and the cipher's
    /// case are asked for again.
    pub(super) fn new_renderer(&mut self) {
        self.reward_screen.new_renderer();
        self.book.new_renderer();
    }

    /// A party window commander button on `agent`'s hero.
    pub fn toggle_hero_panel(&mut self, tree: &mut Tree, agent: u32) {
        self.heroes.toggle(tree, agent);
    }

    /// A party window pet button on `pet`.
    pub fn toggle_pet_panel(&mut self, pet: u32) {
        self.pet.toggle(pet);
    }
}
// The Party Search window.
pub(super) mod party_search;
// The Tournament Information window.
pub mod auto_tourn;
// The Feat board.
pub(super) mod feat_board;
// The reroll window.
pub mod reroll;
// GWToolbox's trade feed into the trade channel.
mod trade_feed;
// GWToolbox's Trade window.
pub mod trade_window;
// The material price viewer.
pub mod material_prices;
// GWToolbox's GWMarket window.
pub mod market_shop;
pub mod market_shop_window;
pub mod market_window;
mod upgrade;
mod vendor;
pub use vendor::ItemTipShot;
mod weapons;
// The windows' one coded-string pool.
mod wire_pool;

impl HudHost {
    /// OURS: the quest log, for a Python script.
    pub const fn quest_log(&self) -> &eden_client::quest_log::QuestLog {
        self.quests.log()
    }

    /// OURS: `agent`'s attack interval and modifier, for a Python script.
    pub fn attack_interval(&self, agent: u32) -> Option<(f32, f32)> {
        self.casts.attack_interval(agent)
    }

    /// OURS: the account's characters, for a Python script; empty until the
    /// screens gave them.
    pub fn characters(&self) -> &[eden_client::pregame::CharacterCard] {
        let played = self.reroll.roster.as_ref();
        played.map_or(&[], |played| played.roster.characters())
    }

    /// OURS: the skill `agent` casts, for a Python script.
    pub fn casting(&self, agent: u32) -> Option<SkillId> {
        self.casts.current(agent)
    }

    /// OURS: the merchant window, for a Python script.
    pub const fn vendor(&self) -> &vendor::VendorHost {
        &self.vendor
    }

    /// The open NPC dialog, for GWToolbox's speech.
    pub const fn npc_dialog(&self) -> Option<&eden_client::npc_dialog::Dialog> {
        self.npc.open_dialog()
    }

    /// The NPC dialog buttons' texts sent since the last call.
    pub fn take_sent_dialog_texts(&mut self) -> Vec<eden_client::ui_strings::WireText> {
        self.npc.take_sent_texts()
    }

    /// The merchant window (the NPC speech's vendor lines).
    pub const fn vendor_mut(&mut self) -> &mut vendor::VendorHost {
        &mut self.vendor
    }

    /// The host's clock, seconds.
    fn now(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    /// The skill monitor row under the pointer this frame (the session's
    /// monitor, else a shot page's), for [`Self::monitor_tip`].
    pub fn track_monitor_tip(&mut self, tree: &mut Tree) {
        self.monitor_tip = self
            .monitor
            .as_ref()
            .and_then(|m| m.hovered(tree))
            .or_else(|| self.shot.monitor_tip(tree));
    }

    /// What [`Self::track_monitor_tip`] found: the row's skill and rect.
    pub const fn monitor_tip(&self) -> Option<(SkillId, eden_ui::game::Rect)> {
        self.monitor_tip
    }

    /// The hero commander panels' portrait scenes and agents.
    pub fn hero_dolls(&self) -> Vec<(eden_ui::game::ViewportId, u32)> {
        let mut dolls = self.heroes.dolls();
        dolls.extend(self.pet.dolls());
        dolls.extend(self.shot.hero_dolls());
        // The Priest's hero card.
        dolls.extend(self.vendor.unlock_hero_dolls());
        dolls
    }

    /// The Priest's hero card doll's subject (`vendor`).
    pub fn unlock_hero_doll_kind(
        &self,
        viewport: eden_ui::game::ViewportId,
    ) -> Option<eden_client::agent_model::AgentKind> {
        self.vendor.unlock_hero_doll_kind(viewport)
    }

    /// The guild emblemer's doll's design (`vendor::VendorHost`).
    pub fn tabard_design(&self) -> Option<eden_client::tabard::GuildTabard> {
        self.vendor.tabard_design()
    }

    /// The guild emblemer's doll's `0x6a` preset since the last call.
    pub fn take_tabard_zoom(&mut self) -> Option<u32> {
        self.vendor.take_tabard_zoom()
    }

    /// The guild level: the player's guild's level (0 unguilded).
    pub fn guild_level(&self) -> u32 {
        self.guild.own_level()
    }

    /// The host's clock, ms.
    fn now_ms(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    /// The player's stats, once a `233` arrived (the Hero window's).
    pub fn player_stats(&self) -> Option<[i32; eden_client::player_stats::STATS]> {
        self.xp_bar.values()
    }

    /// The status line of a party whose leader picks a battle, or `None`.
    pub const fn set_battle_status(&mut self, line: Option<StringKey>) {
        self.mission.set_selecting(line);
    }

    /// The session's map, for the quest log's mission heading.
    pub fn set_mission(&mut self, mission: Option<u32>) {
        self.quests.set_mission(mission);
    }

    /// `409`'s mission and observer byte (the observer host's mode).
    pub fn set_instance_observer(&mut self, mission: u32, observer: u8) {
        self.observer.set_instance(mission, observer);
    }

    /// The score-team enumeration found a team (the Start menu's `0x2000`).
    pub fn score_team(&self) -> bool {
        self.score_chart.any_team()
    }

    /// The observer flag.
    pub const fn observer(&self) -> bool {
        self.observer.observer()
    }

    /// The HUD builder creates the own-character HUD
    /// only when not observing: this host's
    /// part of it (`LevelProgress`, the mission progress panel, `WeaponBar`,
    /// `TaskTracker`, `Bundle`) stays shut while observing.
    fn sync_observing(&mut self) {
        let on = self.observer();
        self.xp_bar.set_observing(on);
        self.mission.set_observing(on);
        self.quests.set_observing(on);
        self.weapons.set_observing(on);
        self.bundle.set_observing(on);
    }

    /// The observer's camera agent (`172`), with its count.
    pub fn observer_follow(&self) -> Option<(u32, u64)> {
        self.observer.follow()
    }

    /// The observer's camera marker (`173`), with its
    /// count.
    pub fn observer_marker(&self) -> Option<(u32, u64)> {
        self.observer.follow_marker()
    }

    /// The selections `172` / `173` asked for.
    pub fn take_observer_selects(&mut self) -> Vec<crate::world_ui::targeting::Select> {
        self.observer.take_selects()
    }

    /// The merchant session's pages (tests).
    #[cfg(test)]
    pub fn vendor_pages(&self) -> usize {
        self.vendor.page_count()
    }

    /// The skill page's free uses of `unlock` (tests).
    #[cfg(test)]
    pub fn unlock_uses(&self, unlock: u32) -> u32 {
        self.vendor.unlock_uses(unlock)
    }

    /// How many teams the team-party table holds (`429`).
    pub fn observed_team_count(&self) -> usize {
        self.observed.team_parties().len()
    }

    /// Every party of the team `token` in the team-party table.
    pub fn team_parties_of(&self, token: u32) -> Vec<u32> {
        self.observed.parties_of(token)
    }

    /// The team-party table's first party of `token` (tests).
    #[cfg(test)]
    pub fn observed_party_of(&self, token: u32) -> Option<u32> {
        self.observed.party_of(token)
    }

    /// A notify for the HUD: the close button. `true` when taken.
    pub fn on_notify(&mut self, tree: &mut Tree, notify: Notify, selected: Option<u32>) -> bool {
        if self.xp_bar.on_notify(notify)
            || self.heroes.on_notify(tree, notify, selected)
            || self.pet.on_notify(tree, notify, selected)
            || self.minions.on_notify(tree, notify)
            || self.quests.on_notify(tree, notify)
            || self.weapons.on_notify(tree, notify)
            || self.bundle.on_notify(notify)
            || self.npc.on_notify(tree, notify)
            || self.guild.on_notify(tree, notify)
            || self.friends.on_notify(tree, notify)
            || self.observer.on_notify(tree, notify)
            || self.auto_tourn.on_notify(tree, notify)
            || self.feat_board.on_notify(tree, notify)
            || self.hair.on_notify(tree, notify)
            || self.merc.on_notify(tree, notify)
            || self.observe_switch.on_notify(tree, notify)
            || self.observed.on_notify(tree, notify)
            || self.observe_auto.on_notify(notify, std::time::Instant::now())
            || self.vendor.on_notify(tree, notify)
            || self.salvage.on_notify(tree, notify)
            || self.upgrade.on_notify(tree, notify)
            || self.score_chart.on_notify(tree, notify)
            || self.travel.on_notify(tree, notify)
            || self.party_search.on_notify(notify)
            || self.trade_window.on_notify(tree, notify)
            || self.material_prices.on_notify(notify)
            // GWToolbox's GWMarket window.
            || self.market_window.on_notify(tree, notify)
            || self.drop_tracker.on_notify(notify)
            || self.builds.on_notify(notify)
            || self.reroll.on_notify(tree, notify)
            // The Observer Export window.
            || self.qol_observer.on_notify(tree, notify)
            // The Agent Appearance window.
            || self.qol_appearance.on_notify(tree, notify)
            || self.weather_editor.on_notify(tree, notify)
            || self.day_night.on_notify(tree, notify)
            // The Info window's headers.
            || self.info_window.on_notify(tree, notify)
            // The Hotkeys window.
            || self.qol.hotkeys.on_notify(tree, notify)
            // The Notepad's tab menu and rename box.
            || self.qol.notepad_on_notify(tree, notify)
            // The main window's buttons.
            || self.qol.main_window.on_notify(notify)
            // A hint's close box.
            || self.hints.on_notify(tree, notify)
            // The Announcement window's close box.
            || self.announcement.on_notify(tree, notify)
            // The Book window's close bookmark.
            || self.book.on_notify(notify)
            // The skill tome window.
            || self.skill_tome.on_notify(tree, notify)
            // The Signet of Capture dialog.
            || self.skill_capture.on_notify(tree, notify)
            // The dev-tool windows.
            || self.dev_tools.on_notify(tree, notify)
        {
            return true;
        }
        let Notify::Activated(id) = notify else {
            return false;
        };
        if self.target.as_ref().is_some_and(|t| t.close == id) {
            self.deselect.extend(selected);
            return true;
        }
        false
    }

    /// Whether a row or a window animates.
    pub fn animating(&self) -> bool {
        self.monitors.animating() || !self.warmup.is_empty() || self.damage.animating()
    }

    /// The damage monitor's hovered icon tip: skill, icon rect, place.
    pub const fn damage_tip(
        &self,
    ) -> Option<(
        SkillId,
        eden_ui::game::Rect,
        eden_ui::game::widgets::tooltip::TipPlacement,
    )> {
        self.damage.tip()
    }

    /// A hit for the damage monitor: `damage` points from `skill`.
    pub fn damage_hit(&mut self, damage: i32, skill: u32) {
        self.damage.hit(damage, skill);
    }

    /// A bound action for the HUD's windows (the quest log's `L`); a
    /// dialog opened shows its pin when `pinning` (pref `0x67`). `true` when
    /// taken.
    pub fn key(&mut self, tree: &mut Tree, action: u16, repeat: bool, pinning: bool) -> bool {
        if action == quests::TOGGLE_QUEST_LOG {
            return repeat || self.quests.key(tree, action, pinning);
        }
        if action == guild::TOGGLE_GUILD {
            return repeat || self.guild.key(tree, action, pinning);
        }
        if action == friends::TOGGLE_FRIENDS {
            return repeat || self.friends.key(tree, action, pinning);
        }
        if action == observer::TOGGLE_OBSERVER {
            return repeat || self.observer.key(tree, action);
        }
        // The party toggle's observing arm (the own-party arm is
        // `PartyHost::toggle`, `WorldUi::key_action`'s).
        if action == observe_switch::TOGGLE_PARTY && self.observer() {
            return repeat || self.observe_switch.toggle(tree);
        }
        if action == score_chart::TOGGLE_SCORE_CHART {
            return repeat || self.score_chart.key(tree, action);
        }
        !repeat && self.weapons.key(action)
    }

    /// The active weapon set as drawn.
    pub const fn active_weapons(&self) -> eden_ui::game::weapon_bar::SlotView {
        self.weapons.active()
    }

    /// The gamepad's weapon-set cycle (`0x13b` forward, `0x13c` back):
    /// `weapons::WeaponHost::cycle`.
    pub fn cycle_weapon_set(&mut self, forward: bool) -> bool {
        self.weapons.cycle(forward)
    }

    /// One message into `source`'s ring, as its `Debug`
    /// text, while that source records (nothing is formatted otherwise).
    pub fn log_message(
        &mut self,
        source: eden_client::qol::message_log::Source,
        message: &dyn std::fmt::Debug,
    ) {
        if self.message_log.recording(source) {
            self.message_log.push(source, 0, &format!("{message:?}"));
        }
    }

    /// The HUD windows' hovered item tip: the weapon bar's slot (its items,
    /// `weapons::WeaponHost::tip_item`), else a merchant / trader row's
    /// (`vendor::VendorHost::tip_item`), with the owner's absolute
    /// rect.
    pub fn item_tip_owner(
        &self,
        tree: &Tree,
    ) -> Option<(eden_feeds::inventory_feed::TipItems, eden_ui::game::Rect)> {
        self.weapons
            .tip_item(tree)
            .or_else(|| self.vendor.tip_item(tree))
    }

    /// The selections to clear since the last call.
    pub fn take_deselections(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.deselect)
    }

    /// The alert-allowed test and the controlled agent for the weapon bar's next
    /// press (its call, `CtoS 37`).
    pub fn set_alert(&mut self, alert: bool, controlled: Option<u32>) {
        self.weapons.set_alert(alert, controlled);
        // Ctrl+click on a sender is a `user:` search.
        self.trade_window.ctrl = alert;
    }

    /// The weapon bar's calls become item pings while `on`.
    pub fn set_shorthand_ping(&mut self, on: bool) {
        self.weapons.set_shorthand_ping(on);
    }

    /// The blocked calls' `[lead, off]` items.
    pub fn take_weapon_pings(&mut self) -> Vec<[u32; 2]> {
        self.weapons.take_pings()
    }

    /// The weapon hands changed ([`weapons::WeaponHost::hands_changed`]).
    pub fn weapons_hands_changed(&mut self, [lead, off]: [Option<u32>; 2]) {
        self.weapons.hands_changed(lead, off);
    }

    /// `item` leaves every weapon set (the client removes it from all).
    pub fn weapons_remove_item(&mut self, item: u32) {
        self.weapons.remove_item(item);
    }

    /// One `327` / `328` replayed into the weapon bar.
    pub fn weapons_pump(&mut self, m: &ItemMessage) {
        self.weapons.pump(m);
    }

    /// A hero's AI mode, as the server last said.
    pub fn hero_mode(&self, agent: u32) -> Option<u32> {
        self.heroes.mode(agent)
    }

    /// OURS: the foe a hero is locked on, 0 for none, for scripts.
    pub fn hero_target(&self, agent: u32) -> u32 {
        self.heroes.target(agent)
    }

    /// The stat bar and its agent when `n` is a press on the health or
    /// energy bar (`stats`).
    pub fn stat_pressed(
        &self,
        tree: &mut Tree,
        n: Notify,
    ) -> Option<(eden_ui::game::stat_globe::Stat, u32)> {
        self.stats.pressed(tree, n)
    }

    /// The skill monitor row's skill when `n` is a press on one
    /// (`MonitorWindow::pressed`).
    pub fn monitor_pressed(&self, tree: &mut Tree, n: Notify) -> Option<SkillId> {
        self.monitor.as_ref()?.pressed(tree, n)
    }

    /// The controlled character holds a bundle (the Bundle button is shown;
    /// the agent's bundle item, as of the last frame).
    pub fn holds_bundle(&self) -> bool {
        self.bundle.shown()
    }
}

impl WorldUi {
    /// The equipment's costume auras into the cast feed (the agent view links
    /// them as the server's `0x06` / `0x07`).
    pub fn pump_costume_auras(&mut self, world: &eden_session::session_world::SessionWorld) {
        for (agent, aura, on) in world.take_costume_auras() {
            self.hud.casts.aura(agent, aura, on);
        }
        // Monologs as emote lines need the speakers' names.
        self.agent_monolog_lines(world);
    }

    /// The server refused an in-game redirect: its error box over the world.
    pub fn redirect_refused(
        &mut self,
        tree: &mut Tree,
        error: u32,
        ask: eden_client::session::play::InstanceAsk,
    ) {
        let text = eden_ui::game::screens::login::instance_error_text(error, ask.district);
        self.hud.observer.refused(tree, text);
    }

    /// The manual selection `(0)` from a targeting action: `agent`, the
    /// selection, goes with the HUD's own clears.
    pub(super) fn hud_deselect(&mut self, agent: u32) {
        if !self.hud.deselect.contains(&agent) {
            self.hud.deselect.push(agent);
        }
    }

    /// B's bundle drop ([`bundle::BundleHost::drop_held`]).
    pub(super) fn pad_drop_bundle(&mut self) -> bool {
        self.hud.bundle.drop_held()
    }

    /// The selections the HUD clears since the last call (the client's
    /// selection remove).
    pub fn take_deselections(&mut self) -> Vec<u32> {
        self.hud.take_deselections()
    }
}

#[cfg(test)]
mod tests {
    use eden_client::game_order::GameOrder;
    use eden_client::inventory::ItemOrder;
    use eden_client::weapon_bar::SETS;
    use eden_link::game::ItemMessage;
    use eden_ui::game::Tree;

    use super::{HudHost, weapons};
    use crate::world_ui::test_support::stepped_1280x720 as tree;

    /// The server never answered a weapon set press before the travel: the
    /// new instance's items free the bar, the same set still active. **Fails
    /// if** `380` does not reach the weapon bar.
    #[test]
    fn a_new_instance_frees_a_weapon_set_press() {
        let mut tree = eden_ui::game::test_support::tree([1280, 800]);
        let mut ui = crate::world_ui::WorldUi::default();
        let set = |set| ItemMessage::EquipSetActivate { inventory: 1, set };
        ui.pump_items(vec![set(0)], &mut tree);
        let press = |ui: &mut crate::world_ui::WorldUi, tree: &mut Tree| {
            assert!(ui.key_action(tree, weapons::ACTIVATE_SET_FIRST + 1, false, false));
            ui.hud.weapons.take_requests()
        };
        assert_eq!(press(&mut ui, &mut tree), [1]);
        assert_eq!(press(&mut ui, &mut tree), [0; 0], "one at a time");
        ui.pump_items(vec![ItemMessage::ChapterMask([0; 4]), set(0)], &mut tree);
        assert_eq!(press(&mut ui, &mut tree), [1]);
    }

    /// Another instance closes the NPC windows and forgets the goal texts.
    /// **Fails if** one of them is missing from `HudHost::instance_changed`.
    #[test]
    fn a_new_instance_closes_the_npc_windows_and_the_goals() {
        use eden_client::ui_strings::StringService;
        use eden_link::game::MissionMessage;
        let mut tree = eden_ui::game::test_support::tree([1280, 800]);
        let mut service = StringService::unavailable();
        let mut hud = HudHost::default();
        for kind in [1, 3, 4] {
            let ask = ItemMessage::InteractUi {
                agent: 5,
                kind,
                flags: 0,
            };
            hud.auto_tourn.pump(&ask);
            hud.hair.pump(&ask);
            hud.merc.pump(&ask);
        }
        let blurb = |text: u16| MissionMessage::Blurb {
            text: eden_link::kinds::EncodedText(vec![text]),
            flags: 0,
        };
        hud.mission.pump(&blurb(0x120), 0);
        let mut frame = |hud: &mut HudHost| {
            hud.auto_tourn.frame(&mut tree, &mut service);
            hud.hair.frame(&mut tree, None);
            hud.merc.frame(&mut tree, None);
            [
                hud.auto_tourn.is_open(),
                hud.hair.is_open(),
                hud.merc.is_open(),
            ]
        };
        assert_eq!(frame(&mut hud), [true; 3]);
        hud.pump_party(&[eden_feeds::party_feed::PartyFeedItem::ServerTime { filetime: 0 }]);
        assert_eq!(frame(&mut hud), [false; 3]);
        hud.mission.pump(&blurb(0x121), 0);
        assert_eq!(hud.mission.blurb_count(), 1, "the new map's own");
    }

    /// **DEEP WOUND SHOWS ON THE TARGET BAR**: a deep-wounded target's fill
    /// is the stat fill, so the bar draws Deep Wound's 0.8 reach and its cap
    /// overlay as the party bar does; other skins and fractions as before; no
    /// record stays the unavailable skin.
    #[test]
    fn deep_wound_reaches_the_target_bar() {
        use eden_client::target_bar::status;
        use eden_ui::game::party::bar::{DEEP_WOUND_CAP, health_cap, health_skin};
        let wounded = super::bar_fill(Some(status::DEEP_WOUND), 0.5);
        assert_eq!(health_cap(wounded), DEEP_WOUND_CAP);
        assert_eq!(health_skin(wounded), (5, 0.5 * DEEP_WOUND_CAP));
        let poisoned = super::bar_fill(Some(status::POISONED), 0.5);
        assert_eq!(
            (health_cap(poisoned), health_skin(poisoned)),
            (1.0, (7, 0.5))
        );
        let unknown = super::bar_fill(None, 0.5);
        assert_eq!(
            health_skin(unknown),
            (eden_client::target_bar::SKIN_UNAVAILABLE, 1.0)
        );
    }

    /// The controlled agent.
    const AGENT: u32 = 7;
    /// `409`'s mission played, then the one observed.
    const PLAYED: u32 = 248;
    const OBSERVED: u32 = 5;
    /// The guarded windows, by frame name.
    const OWN_HUD: [&str; 3] = ["LevelProgress", "WeaponBar", "Bundle"];

    /// Pref `0x67`: the quest log, the guild window and the friends window open
    /// with the pin while it is set, without it otherwise.
    #[test]
    fn dialogs_show_the_pin_with_dialog_pinning() {
        use eden_ui::game::friends_window::FRAME_NAME as FRIENDS;
        use eden_ui::game::widgets::window_frame::{Window, style};
        let mut t = tree();
        let mut hud = HudHost::default();
        let root = t.root();
        let pin = |t: &mut Tree, name: &'static str| {
            let id = t.find_child_by_name(root, name).expect(name);
            t.control_mut::<Window>(id).expect("a window").style() & style::PIN != 0
        };
        let toggles = [
            super::quests::TOGGLE_QUEST_LOG,
            super::guild::TOGGLE_GUILD,
            super::friends::TOGGLE_FRIENDS,
        ];
        for pinning in [true, false] {
            for action in toggles {
                assert!(hud.key(&mut t, action, false, pinning));
            }
            assert_eq!(pin(&mut t, "Quest"), pinning, "quest log");
            assert_eq!(pin(&mut t, "Guild"), pinning, "guild");
            assert_eq!(pin(&mut t, FRIENDS), pinning, "friends");
            for action in toggles {
                hud.key(&mut t, action, false, pinning);
            }
        }
    }

    /// A hovered slot whose set holds one item shows that item's tip, a set of two the
    /// two-item tip (lead first), an empty one none.
    #[test]
    fn a_weapon_slot_shows_its_items_tip() {
        use eden_feeds::inventory_feed::TipItems;
        use eden_ui::game::GameInput;
        use eden_ui::game::weapon_bar::WeaponBarFrame;
        let mut t = tree();
        let mut hud = HudHost::default();
        for (set, lead, off) in [(0, 5, 0), (1, 6, 7)] {
            hud.weapons.pump(&ItemMessage::EquipSet {
                inventory: 1,
                set,
                lead,
                off,
            });
        }
        hud.weapons
            .frame(&mut t, [true; SETS], [None; SETS], |_| None);
        let root = t.root();
        let bar = t.find_child_by_name(root, "WeaponBar").expect("the bar");
        let at = t.abs_rect(bar).expect("placed");
        let centre = |i: u8| {
            let r = WeaponBarFrame::slot_rect(at, i);
            [r.x + r.w / 2.0, r.y + r.h / 2.0]
        };
        t.input(GameInput::PointerMoved(centre(0)));
        let (items, rect) = hud.item_tip_owner(&t).expect("one item");
        assert_eq!(items, TipItems::One(5));
        assert_eq!(rect, WeaponBarFrame::slot_rect(at, 0));
        t.input(GameInput::PointerMoved(centre(1)));
        let (items, rect) = hud.item_tip_owner(&t).expect("two items");
        assert_eq!(items, TipItems::Dual(6, 7));
        assert_eq!(rect, WeaponBarFrame::slot_rect(at, 1));
        t.input(GameInput::PointerMoved(centre(2)));
        assert_eq!(hud.item_tip_owner(&t), None, "empty");
    }

    /// With the shorthand ping on, the player's alert press of a
    /// set blocks its `CtoS 37` and hands over the set's two items; without
    /// the alert nothing is pinged or called; with the switch off the call
    /// goes as before.
    ///
    /// Fails when `press` has no `shorthand_ping` branch (a call, no ping).
    #[test]
    fn the_shorthand_ping_replaces_the_weapon_call() {
        let press = |alert: bool, shorthand: bool| {
            let mut t = tree();
            let mut hud = HudHost::default();
            hud.weapons.pump(&ItemMessage::EquipSet {
                inventory: 1,
                set: 0,
                lead: 5,
                off: 6,
            });
            hud.weapons
                .frame(&mut t, [true; SETS], [None; SETS], |_| None);
            hud.set_alert(alert, Some(AGENT));
            hud.set_shorthand_ping(shorthand);
            assert!(hud.weapons.key(weapons::ACTIVATE_SET_FIRST));
            (hud.take_weapon_pings(), hud.weapons.take_calls().len())
        };
        assert_eq!(
            press(true, true),
            (vec![[5, 6]], 0),
            "pinged, the call blocked"
        );
        assert_eq!(press(false, true), (Vec::new(), 0), "no alert: nothing");
        assert_eq!(
            press(true, false),
            (Vec::new(), 1),
            "switch off: the client's call"
        );
    }

    /// A set with a two-handed weapon and a shield is the weapon alone to
    /// every reader: the drawn bar, the shorthand ping and the alert's call.
    /// The swap to the one-handed set brings the shield back. **Fails if** a
    /// reader takes the stored pair.
    #[test]
    fn a_two_handed_set_shows_and_calls_no_shield() {
        use eden_ui::game::inventory::SlotItem;
        const STAFF: u32 = 5;
        const SHIELD: u32 = 6;
        const SWORD: u32 = 7;
        let item = |id| {
            Some(SlotItem {
                file_id: id,
                quantity: 1,
                flags: if id == STAFF {
                    eden_client::inventory::ITEM_FLAG_TWO_HANDED
                } else {
                    0
                },
                color: 0,
                material: 0,
                highlight: None,
                rarity_border: false,
            })
        };
        let mut t = tree();
        let mut hud = HudHost::default();
        for (set, lead) in [(0, STAFF), (1, SWORD)] {
            hud.weapons.pump(&ItemMessage::EquipSet {
                inventory: 1,
                set,
                lead,
                off: SHIELD,
            });
        }
        let active = |hud: &mut HudHost, t: &mut Tree| {
            hud.weapons.frame(t, [true; SETS], [None; SETS], item);
            hud.active_weapons().items.map(|i| i.map(|i| i.file_id))
        };
        assert_eq!(active(&mut hud, &mut t), [Some(STAFF), None]);
        hud.set_alert(true, Some(AGENT));
        assert!(hud.weapons.key(weapons::ACTIVATE_SET_FIRST));
        assert!(
            matches!(
                hud.weapons.take_calls()[..],
                [ItemOrder::Game(GameOrder::AlertWielding {
                    first: STAFF,
                    second: 0,
                    ..
                })]
            ),
            "the call names the staff alone"
        );
        hud.set_shorthand_ping(true);
        assert!(hud.weapons.key(weapons::ACTIVATE_SET_FIRST));
        assert_eq!(hud.take_weapon_pings(), vec![[STAFF, 0]]);
        assert!(hud.weapons.key(weapons::ACTIVATE_SET_FIRST + 1));
        assert_eq!(hud.take_weapon_pings(), vec![[SWORD, SHIELD]]);
        hud.weapons.pump(&ItemMessage::EquipSetActivate {
            inventory: 1,
            set: 1,
        });
        assert_eq!(active(&mut hud, &mut t), [Some(SWORD), Some(SHIELD)]);
        assert_eq!(hud.weapons.set_items().len(), 4, "the stored pairs stay");
    }

    /// A press of the active weapon set drops a carried bundle, by its key and
    /// by a cycle that lands on it; without a bundle it sends nothing, and
    /// another set is asked for as ever.
    /// Catches a flag that stays in hand on the active set's key.
    #[test]
    fn the_active_weapon_set_drops_a_carried_bundle() {
        use eden_client::inventory::tools::item_type::BUNDLE;
        let mut t = tree();
        let mut hud = HudHost::default();
        hud.weapons.pump(&ItemMessage::EquipSet {
            inventory: 1,
            set: 0,
            lead: 5,
            off: 0,
        });
        let press = |hud: &mut HudHost, t: &mut Tree, action: u16, slots: [bool; SETS]| {
            hud.bundle.frame(t, Some(AGENT), |_| Some(BUNDLE));
            hud.weapons.set_carrying(hud.bundle.shown());
            hud.weapons.frame(t, slots, [None; SETS], |_| None);
            assert!(hud.weapons.key(action));
            let drops = hud
                .weapons
                .take_calls()
                .iter()
                .filter(|o| matches!(o, ItemOrder::Game(GameOrder::DropBundleItem)))
                .count();
            (drops, hud.weapons.take_requests())
        };
        let first = weapons::ACTIVATE_SET_FIRST;
        let all = [true; SETS];
        assert_eq!(press(&mut hud, &mut t, first, all), (0, vec![]), "empty");
        hud.bundle.held(AGENT, 9);
        assert_eq!(press(&mut hud, &mut t, first, all), (1, vec![]), "carrying");
        let alone = [true, false, false, false];
        let cycle = weapons::CYCLE_EQUIPMENT;
        assert_eq!(press(&mut hud, &mut t, cycle, alone), (1, vec![]), "cycle");
        assert_eq!(
            press(&mut hud, &mut t, first + 1, all),
            (0, vec![1]),
            "other"
        );
        assert_eq!(press(&mut hud, &mut t, first, all), (0, vec![]), "pending");
    }

    /// One frame of this host's guarded windows, as `hud_windows` runs them.
    fn frame(hud: &mut HudHost, tree: &mut Tree) -> [bool; 3] {
        hud.sync_observing();
        hud.xp_bar.frame(tree, Some(AGENT));
        hud.weapons
            .frame(tree, [true; SETS], [None; SETS], |_| None);
        hud.bundle.frame(tree, Some(AGENT), |_| None);
        let root = tree.root();
        OWN_HUD.map(|name| tree.find_child_by_name(root, name).is_some())
    }

    /// The HUD builder builds its windows only when
    /// not observing: the XP bar, the weapon bar (and its F1)
    /// and the bundle button go at the observe join and come back after.
    ///
    /// Fails when `sync_observing` sets nothing: they stay.
    #[test]
    fn the_own_hud_closes_while_observing() {
        let mut tree = tree();
        let mut hud = HudHost::default();
        hud.xp_bar.pump(&ItemMessage::PlayerStatInit {
            values: [1; eden_client::player_stats::STATS],
        });
        hud.weapons.pump(&ItemMessage::EquipSet {
            inventory: 1,
            set: 0,
            lead: 0,
            off: 0,
        });
        hud.set_instance_observer(PLAYED, 0);
        assert_eq!(frame(&mut hud, &mut tree), [true; 3], "playing");
        hud.set_instance_observer(OBSERVED, 1);
        assert_eq!(frame(&mut hud, &mut tree), [false; 3], "observing");
        assert!(
            !hud.weapons.key(weapons::ACTIVATE_SET_FIRST),
            "no weapon bar, no F1"
        );
        hud.set_instance_observer(PLAYED, 0);
        assert_eq!(frame(&mut hud, &mut tree), [true; 3], "back");
    }
}
