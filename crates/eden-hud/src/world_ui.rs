//! The world's game content (`ui_demo::overlay::GameOverlay` over the map
//! viewer): [`WorldUi`], which holds every in-world window's host, and what
//! the shell trades with it: the requests it makes ([`WorldRequest`], carried
//! out by `crate::shell`), the name tags' inputs ([`TagView`],
//! [`NameContext`]). The hover pick is `eden_world::agent_view`'s.
//!
//! This file keeps the state, the setters the shell calls, the loading
//! screen's fade and the logout dialog (the bound action `0x87`), the shot
//! page list and the `Content` impl. The jobs live in the child modules:
//! `input` (notifies, keys, the selection), `pumps` (the link's messages each
//! frame), `frame` (the per-frame stages), `name_tags` (the agents' tags and
//! types), `doll` (the Inventory, Armory and posse dolls), `shot_pages`; each
//! window has its own host module (`hud`, `titles`, `chat_cmds`, ...).
//!
//! Eden-original; no reference-project provenance. The name tags' rules are
//! `eden_client::agent_text`'s and `eden_ui::game::agent_text`'s.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use eden_client::agent_text::NameTags;
use eden_client::agent_text::filter::{MissionMap, NameFilter};
use eden_client::keybinds::KeyBinds;
use eden_client::loading_art::loading_screen_file;
use eden_client::skillbar::sealed::SealedDeck;
use eden_client::skillbar::view::MissionFacts;
use eden_client::ui_forms::UiForms;
use eden_client::ui_strings::Language;
use eden_render::ui_viewport::UiViewports;
use eden_ui::game::agent_text::AgentNames;
use eden_ui::game::party::PartyWindow;
use eden_ui::game::screens::loading::{LoadingProgress, LoadingSpec};
use eden_ui::game::screens::logout::LogoutDialog;
use eden_ui::game::skillbar::demo::SkillbarDemo;
use eden_ui::game::{DrawList, KeyEvent, Notify, Resources, Tree, work};

use eden_feeds::chat_feed::ChatHost;

pub use eden_base::world_types::AgentType;
use eden_feeds::loading::LoadingHost;
use eden_feeds::party_feed::PartyHost;
use eden_feeds::ui_content::Content;
pub use eden_feeds::world_request::WorldRequest;
use eden_figures::ui_viewport_scene::doll_worker::DollWorker;

pub use eden_base::world_types::FlagHotkey;

pub use eden_base::world_types::HoverPointer;

pub use eden_base::world_types::NameContext;

pub use eden_base::world_types::TagAgent;

pub use eden_base::world_types::TagView;

pub use eden_base::world_types::TimerClock;

use doll::{DollHost, feed_doll};
pub use eden_base::world_types::VIEWER_MAP;
use frame::BarNameMemo;
use pumps::item_requests;

/// The mission flags: Eden has no mission flags (no team colours).
const VIEWER_MISSION_FLAGS: u32 = 0;

/// The world's game content.
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools, reason = "independent window switches")]
pub struct WorldUi {
    /// `/chest` asked this frame (the window opens with the tree).
    chest_requested: bool,
    /// `/weather` and `/climate` typed since the map view last
    /// took them (`chat_cmds::weather`).
    weather_cmds: Vec<eden_client::weather::command::Command>,
    /// `/enter`, `/button`, `/chat`, `/duncan` asked this frame
    /// (`chat_cmds::part1`).
    chat_cmds_part1: chat_cmds::part1::Part1Host,
    /// `/pref`, `/custommarker` (`chat_cmds::part2`).
    chat_cmds_part2: chat_cmds::part2::Part2Host,
    /// `/exportskills`' decode (`chat_cmds::part3`).
    chat_cmds_part3: chat_cmds::part3::Part3Host,
    /// `/addhero` / `/addhenchman`'s name wait and the outpost's
    /// henchmen (`party_add`).
    party_add: party_add::PartyAddHost,
    /// The `qol_chat_colours` shot page is open (its lines are
    /// pumped from the shot's string hook).
    chat_colours_shot: bool,
    /// That page ended: the shot's string hook empties the log.
    chat_colours_clear: bool,
    /// The shot's last page and the placements the run began with: each
    /// new page starts from them, as a page shot alone.
    shot_places: Option<(usize, eden_ui::game::LayoutFile)>,
    /// The item tip shot page open, and whether its pointer has
    /// been put over the first slot or row.
    item_tip_shot: Option<(hud::ItemTipShot, bool)>,
    /// The Priest's item (or, c, hero) page shot is open.
    priest_items_shot: bool,
    dialog: Option<LogoutDialog>,
    requests: Vec<WorldRequest>,
    /// OURS: see [`script_events`].
    script_events: script_events::ScriptEvents,
    /// OURS: the ping, current and average, for scripts.
    script_ping: Option<(u32, u32)>,
    /// OURS: see [`script_view`].
    script_commands: script_view::ScriptCommands,
    /// The loading screen while it fades out over the world.
    pub loading: LoadingHost,
    /// The forms file, for the loading screen's placement.
    forms: Option<UiForms>,
    /// The chat window and its model.
    chat: ChatHost,
    /// The shot's synthetic skillbar (page `skillbar`); the live bar is
    /// wired from the session's `HotKeyState`.
    skillbar: Option<SkillbarDemo>,
    /// The viewer's key binds (from config): which game action a key is,
    /// for the chat's bound keys. `None`: no bound key
    /// reaches the chat.
    binds: Option<KeyBinds>,
    /// The pad's bindings and sticks ([`gamepad`]).
    gamepad: gamepad::GamepadHost,
    /// The name tag frames.
    names: AgentNames,
    /// Each agent's name flag word, and the diff into tag messages.
    tags: NameTags,
    /// The name tag rules shot page is open ([`name_tags::RULES_SHOT_PAGE`]).
    tag_rules_shot: bool,
    /// The name filters and the Alt / Control holds.
    filter: NameFilter,
    /// The keys down that are bound to the alert action `0x94`
    /// (the alert-allowed test, [`calls`]).
    alert_keys: BTreeSet<u8>,
    /// The keys down that are bound to the suppress-actions action `0xD0`
    /// (Shift by default): a hero's skill slot then switches the skill.
    suppress_keys: BTreeSet<u8>,
    /// What the map allows of a skill ([`Self::set_skill_place`]).
    skill_place: MissionFacts,
    /// `380`'s campaigns: for a roleplaying character, for a `PvP` one.
    chapters: Option<(u8, u8)>,
    /// The played character is a `PvP` one ([`Self::set_prebuilt`]).
    prebuilt: bool,
    /// The sealed missions' pool and the number it was drawn from
    /// ([`Self::sealed_deck`]).
    sealed: Option<(u32, Option<Arc<SealedDeck>>)>,
    /// The Shift / Alt keys down ([`storage_click`]).
    held_mods: storage_click::HeldMods,
    /// The Hero window's Titles page ([`titles`]).
    titles: titles::TitlesHost,
    /// The agents with the boss glow (`AgentNotify`
    /// [`eden_client::casting::notify::GLOW`]) and whether each was dead at
    /// its last status, for the "Boss kill" screenshot; cleared at a map load.
    boss_glow: BTreeMap<u32, bool>,
    /// The agents wielding a weapon, this frame.
    armed: BTreeSet<u32>,
    /// When each alerted agent's combat bit ends
    /// (`eden_client::qol::agent_appearance::ALERT_SECONDS` after its last
    /// alert).
    alerts: BTreeMap<u32, std::time::Instant>,
    /// The shadow-step mark (`Minimap`'s
    /// `shadowstep_location`).
    shadow_step: eden_client::maps::compass::ranges::ShadowStep,
    /// GWToolbox's Alcohol widget ([`alcohol`], OURS).
    alcohol: alcohol::AlcoholHost,
    /// GWToolbox's Pcons window ([`pcons`], OURS; it sends).
    pcons: pcons::PconsHost,
    /// The refillers' names from the game ([`pcon_names`], OURS).
    pcon_names: pcon_names::PconNames,
    /// GWToolbox's faction warning ([`faction_warning`], OURS).
    faction_warning: faction_warning::FactionWarningHost,
    /// GWToolbox's Favor overlay ([`favor`], OURS).
    favor: favor::FavorHost,
    /// The Options' "Send test notification" was pressed (the shell sends
    /// it, [`toast`]).
    toast_test: bool,
    /// GWToolbox's Playbooks ([`playbook`], OURS).
    playbook: playbook::PlaybookHost,
    /// GWToolbox's Backup module ([`backup`]).
    backup: backup::BackupHost,
    /// The settings share's export picker (`eden_feeds::share_host`).
    share: eden_feeds::share_host::ShareHost,
    /// GWToolbox's Teamspeak 3 and 5 modules ([`teamspeak`]; they send).
    ts3: teamspeak::Ts3Host,
    /// GWToolbox's Twitch module ([`twitch`]; it sends).
    twitch: twitch::TwitchHost,
    /// The party damage meter ([`damage`]).
    damage: damage::DamageHost,
    /// The party skill statistics ([`skill_stats`]).
    skill_stats: skill_stats::SkillStatsHost,
    /// GWToolbox's skill bar effect monitor.
    skillbar_effects: Option<eden_ui::game::skillbar_effects::SkillbarEffects>,
    /// The Ctrl+click prints to team chat ([`ctrl_prints`]).
    ctrl_prints: ctrl_prints::CtrlPrints,
    /// The title tracker ([`title_track`]).
    title_track: title_track::TitleTrackHost,
    /// The account inventory ([`account_inv`]).
    pub account_inv: account_inv::AccountInvHost,
    /// The friend aliases ([`friend_alias`]).
    friend_alias: friend_alias::FriendAliasHost,
    /// `StoC 14` texts for the next system-text pump
    /// (`system_text`).
    game_texts: Vec<eden_client::chat::system_text::SystemText>,
    /// The whisper redirect ([`offline_whisper`]).
    offline_whisper: offline_whisper::OfflineWhisperHost,
    /// GWToolbox's Duping window ([`hud::duping`]).
    duping: hud::duping::DupingHost,
    /// GWToolbox's Materials window ([`hud::materials`]).
    materials: hud::materials::MaterialsHost,
    /// The AoE effect tracker ([`hud::aoe`]).
    aoe: hud::aoe::AoeHost,
    /// The Daily Quests window ([`daily_quests`]).
    daily: daily_quests::DailyHost,
    /// The completed-mission prompt ([`enter_prompt`]).
    enter: enter_prompt::EnterHost,
    /// `/explore` and its confirm box (`chat_cmds::explore`).
    explore: chat_cmds::explore::ExploreHost,
    /// `/cam`'s orders for the map view (`chat_cmds::cam`).
    cam: chat_cmds::cam::CamOrders,
    /// The Completion window ([`completion`]).
    completion: completion::CompletionHost,
    /// The Audio Settings window ([`audio_settings`]).
    pub audio_settings: audio_settings::AudioHost,
    /// The open [`tb_window_shots`] page's switch.
    tb_window_shot: Option<eden_client::options::EdenPref>,
    /// The bug report window ([`bug_window`]).
    bug: bug_window::BugHost,
    /// The Help window ([`help_window`]).
    help: help_window::HelpHost,
    /// The client's Party Search window ([`party_list`]).
    party_list: party_list::PartyListHost,
    /// The client's report window ([`report_window`]).
    report: report_window::ReportHost,
    /// The Playstyle Restrictions window ([`playstyle`]).
    playstyle: playstyle::PlaystyleHost,
    /// NPC dialogs read aloud ([`npc_speech`]).
    speech: npc_speech::SpeechHost,
    /// The weapon pings waiting for their text ([`item_ping`]).
    item_pings: item_ping::PingHost,
    /// `/target <name>`'s search ([`target_search`]).
    target_search: target_search::SearchHost,
    /// `FlagHero` hotkeys fired, for the maps HUD
    /// ([`Self::take_flag_hotkeys`]).
    flag_hotkeys: Vec<FlagHotkey>,
    /// `Move` hotkeys' destinations, for the agent view
    /// ([`Self::take_move_hotkeys`]).
    move_hotkeys: Vec<[f32; 2]>,
    /// The Clicker hotkey's clicks, for the map view's input
    /// ([`Self::take_clicker_clicks`]).
    clicker_clicks: u32,
    /// The player's `model_state` this frame
    /// ([`Self::set_own_model_state`]).
    own_model_state: Option<u32>,
    /// `242`'s token, once one arrived.
    own_team_token: Option<u32>,
    /// GWToolbox's automatic senders ([`auto_sends`]).
    auto_sends: auto_sends::AutoSendsHost,
    /// `/useskill`'s loop ([`use_skill`]).
    use_skill: use_skill::UseSkillHost,
    /// The controlled character's sex index ([`Self::set_controlled_sex`]),
    /// the Titles rows' (from the character's appearance).
    controlled_sex: u8,
    /// Agents a tag click selected, oldest first ([`Self::take_selections`]).
    selections: Vec<u32>,
    /// The viewpoint the viewer chose while observing
    /// ([`Self::observer_choice`]), and whether the free camera flies.
    observer_choice: Option<eden_world::agent_view::input::ObserverPick>,
    observer_free: bool,
    /// The drawn selection as the last name-tag frame saw it
    /// (the manual selection), for a `/` chat line's agent id.
    selected: Option<u32>,
    /// The shot's synthetic party window (page `party`).
    party: Option<PartyWindow>,
    /// The session's party: its table and window (`eden_feeds::party_feed`).
    party_host: PartyHost,
    /// The session's skillbar state and the controlled agent's bar
    /// (`eden_feeds::skill_feed`).
    skill_host: eden_feeds::skill_feed::SkillHost,
    /// The session's buffs and the controlled agent's effect monitor
    /// (`eden_feeds::effect_feed`).
    effect_host: eden_feeds::effect_feed::EffectHost,
    /// The session's inventory and the Inventory Bags window
    /// (`eden_feeds::inventory_feed`).
    inventory_host: eden_feeds::inventory_feed::InventoryHost,
    /// The Armory (OURS, `eden_feeds::armory_host`).
    armory: eden_feeds::armory_host::ArmoryHost,
    /// The Armory's preview doll (`eden_ui::game::armory::ARMORY_DOLL`).
    pub armory_doll: DollHost,
    /// The guild emblemer's doll (`eden_ui::game::vendor::guild_tabard::
    /// TABARD_DOLL`).
    pub tabard_doll: DollHost,
    /// The hair stylist's `Preview` doll (`eden_ui::game::hair_stylist::HAIR_DOLL`).
    pub hair_doll: DollHost,
    /// The Dye dialog's `Preview` doll (`eden_ui::game::dye::DYE_DOLL`).
    pub dye_doll: DollHost,
    /// The mercenary roster's `Preview` doll
    /// (`eden_ui::game::mercenary_roster::MERC_DOLL`).
    pub merc_doll: DollHost,
    /// The Armory window's size last laid out ([`Self::relayout_armory`]).
    armory_size: Option<[f32; 2]>,
    /// The Inventory dialog's doll ([`Self::set_doll_subject`]).
    pub doll: DollHost,
    /// The Options window and its prefs (`eden_feeds::options`), opened by the
    /// bound action `0x8d` (F11).
    pub options: eden_feeds::options::OptionsHost,
    /// The target bar and the skill monitor (`hud`).
    pub hud: hud::HudHost,
    /// The Skills and Attributes window (`eden_feeds::skills_feed`), toggled by
    /// the bound action `0x8f` (`K`).
    skills: eden_feeds::skills_feed::SkillsHost,
    /// The Skills window's posse dolls ([`Self::set_posse_subjects`]).
    pub posse_dolls: eden_feeds::skills_feed::PosseDolls,
    /// Decodes and builds every doll above off the frame.
    pub doll_worker: DollWorker,
    /// The targeting actions (`targeting`).
    targeting: targeting::Targeting,
    /// The cinematic (`cinematic`): `254`–`261`, its effects and camera.
    cinematic: cinematic::CinematicHost,
    /// The agent dialogue panel (`agent_dialogue`), `158`.
    agent_dialogue: agent_dialogue::AgentDialogueHost,
    /// The interaction list (`proximity`).
    proximity: proximity::ProximityHost,
    /// The unlock blurb (`unlock_blurb`), `23`.
    unlock_blurb: unlock_blurb::UnlockBlurbHost,
    /// The session's half of the name tags' input ([`NameContext`]).
    pub name_context: NameContext,
    /// This frame's drawn agents as target picking reads them, and their
    /// consider colours, from [`Self::name_tags`]: the compass dots and the
    /// selection ring read the same.
    agent_types: BTreeMap<u32, AgentType>,
    /// The selected agent last logged as having no name ([`Self::report_unnamed`]).
    unnamed_reported: Option<u32>,
    /// The agents holding an NPC bang, whose quest bit
    /// (`eden_client::npc_bang::Bangs::status`) [`name_tags::char_type`] sets
    /// ([`Self::set_quest_npcs`]).
    quest_npcs: BTreeSet<u32>,
    /// The floaters over the agents (`floats`).
    floats: floats::FloatHost,
    /// The mobile interface (`mobile`).
    mobile: mobile::MobileHost,
    /// The Start menu (`start_menu`): its button, menu and placed icons.
    start_menu: start_menu::StartMenuHost,
    /// Its drag ghost and icon tip this frame.
    start_menu_overlay: start_menu::Overlay,
    /// Bound actions a Start menu item asked of the view (the world and
    /// mission maps: `MapView` owns them), taken by `take_view_actions`.
    view_actions: Vec<eden_client::keybinds::KeyAction>,
    /// The remembered dialogs reopened for this world (`reopen`).
    reopened: bool,
    /// Presses no world UI host took, for the map surfaces `MapView` owns
    /// (the world map's buttons, `eden_maps::maps_hud`); taken by
    /// [`WorldUi::take_unclaimed`].
    unclaimed: Vec<Notify>,
    /// The world map is open and opaque (`eden_maps::maps_hud`, set each
    /// frame): the game keys stop ([`WorldUi::set_world_map_opaque`]).
    world_map_opaque: bool,
    /// `CloseAllPanels` pressed; `close_ui::close_all` runs at
    /// the next `after_input` (it needs `Resources`).
    close_all_pending: bool,
    /// The gamepad's party offer (`party_context`).
    party_context: party_context::PartyContextHost,
    /// `/scwiki` / `/hom`'s pages and fetch, taken by
    /// `WorldUi::take_web_urls` (`chat_cmds::web`).
    web: eden_session::web_cmds::WebCmds,
    /// Each player's bar name, built again only when its
    /// source name, its number or the switch changed ([`frame::bar_name_cached`]).
    bar_names: std::collections::HashMap<u32, BarNameMemo>,
    /// The live session's web-feed drivers while this world shows
    /// (empty offline; `hud::trade_feed`'s `set_web_feeds`).
    web_feeds: eden_session::web_feeds::host::WebFeeds,
}

impl WorldUi {
    /// GWToolbox's "Guild Wars cursor size" (`EdenCursorSize`), px; the
    /// client's own 32 (unscaled) while the Mouse Settings module is off.
    pub fn cursor_side(&self) -> u16 {
        use eden_client::options::{EdenPref, PrefId};
        if self
            .options
            .prefs()
            .get(PrefId::Eden(EdenPref::MouseFixModule))
            == 0
        {
            return eden_ui::game::cursor::CURSOR_SIDE[0];
        }
        let pref = PrefId::Eden(EdenPref::CursorSize);
        u16::try_from(self.options.prefs().get(pref)).unwrap_or(32)
    }

    /// The binds the viewer reads keys with ([`Self::binds`]).
    pub fn set_binds(&mut self, binds: KeyBinds) {
        self.options.set_binds(binds.clone());
        self.gamepad.set_pad(binds.pad());
        self.binds = Some(binds);
    }

    /// The binds the Options window's Control page changed since the last
    /// call: the viewer takes them for the walk and its own keys.
    pub fn take_binds(&mut self) -> Option<KeyBinds> {
        let binds = self.options.take_binds()?;
        self.gamepad.set_pad(binds.pad());
        self.binds = Some(binds.clone());
        Some(binds)
    }

    /// Builds the world's windows: the chat window when the forms file has
    /// its forms; the dialog opens later, and the shell hands over the
    /// loading screen ([`Self::fade_loading`]).
    pub fn build(
        tree: &mut Tree,
        _res: &mut Resources,
        forms: Option<UiForms>,
    ) -> Box<dyn Content> {
        let mut chat = ChatHost::with_store(eden_feeds::chat_feed::prefs::store());
        if let Some(forms) = &forms {
            chat.open(tree, forms);
        }
        let mut ui = Self {
            forms,
            chat,
            ..Self::default()
        };
        ui.party_host.set_forms(ui.forms.clone());
        ui.apply_options(tree);
        Box::new(ui)
    }

    /// The Options window's prefs into the consumers this host owns: the
    /// name tags' filter (a change resets the held keys) and the inventory's
    /// switches.
    fn apply_options(&mut self, tree: &mut Tree) {
        let prefs = self.options.prefs();
        let names = prefs.name_prefs();
        if *self.filter.prefs() != names {
            self.filter = NameFilter::new(names);
        }
        // "Do not close windows when I press escape" (flag `0x45`).
        tree.set_close_on_escape(!prefs.flag(eden_client::options::flag::KEEP_WINDOWS_ON_ESCAPE));
        let features = prefs.inventory();
        self.inventory_host
            .set_features(tree, self.forms.as_ref(), features);
    }

    /// The Options window's camera prefs for the viewer, and whether they
    /// changed since it last asked (`eden_feeds::options::OptionsHost::camera`).
    pub fn camera_prefs(&mut self) -> (eden_client::options::CameraPrefs, bool) {
        // The smoothing as the client's gamepad mode picks it.
        self.options.camera(self.gamepad.gamepad_mode())
    }

    /// The drop filter's model-id lists from the
    /// Options lists, with their revision, when the session holds another
    /// revision (`sent`) (`eden_world::agent_view::api::apply_drop_lists`).
    pub fn drop_lists(
        &mut self,
        sent: Option<u64>,
    ) -> Option<(u64, eden_client::drop_filter::DropLists)> {
        let revision = self.options.lists_revision();
        (sent != Some(revision)).then(|| {
            (
                revision,
                eden_client::drop_filter::DropLists::of(self.options.lists()),
            )
        })
    }

    /// The Drops page button shows `blocked`;
    /// `true` once after it was pressed (`eden_feeds::options::OptionsHost`).
    pub fn blocked_drops(&mut self, tree: &mut Tree, blocked: usize) -> bool {
        self.options.blocked_drops(tree, blocked)
    }

    /// Pref flag `0x17`, mouse walking (the Options box "Disable mouse
    /// walking" clear): `eden_world::agent_view::input::apply_mouse_prefs`.
    pub fn mouse_walking(&self) -> bool {
        self.options
            .prefs()
            .flag(eden_client::options::flag::MOUSE_WALKING)
    }

    /// Enum pref 4, the Shadow quality:
    /// `eden_world::agent_view::apply_shadow_quality`.
    pub fn shadow_quality(&self) -> u32 {
        self.options.prefs().get(eden_client::options::PrefId::Enum(
            eden_client::options::enum_pref::SHADOW_QUALITY,
        ))
    }

    /// Pref flag `0x42`, double tap forward to auto run:
    /// `eden_world::agent_view::input::apply_walk_prefs`.
    pub fn walk_double_tap(&self) -> bool {
        self.options
            .prefs()
            .flag(eden_client::options::flag::DOUBLE_TAP_WALK)
    }

    /// The login's account prefs blob (`AtoC 22`, read only) into the
    /// Options model; its key binds reach the viewer through
    /// [`Self::take_binds`] (`eden_feeds::options::OptionsHost::import_account`).
    pub fn import_account_prefs(&mut self, blob: &[u8]) {
        self.options.import_account(blob);
    }

    /// The playing character's prefs blob (`StoC 181`) into the Options
    /// model, as `character`'s.
    pub fn import_char_prefs(&mut self, character: String, blob: &[u8]) {
        // The account inventory's character.
        self.account_inv.set_character(&character);
        self.options.import_character(character, blob);
    }

    /// The Options window's model, for the viewer's own consumers (the
    /// compass lock, `eden_maps::maps_hud`).
    pub const fn option_prefs(&self) -> &eden_client::options::OptionsPrefs {
        self.options.prefs()
    }

    /// A pref the maps write (`eden_feeds::options::OptionsHost::set_pref`).
    pub fn set_option_pref(&mut self, id: eden_client::options::PrefId, value: u32) {
        self.options.set_pref(id, value);
    }

    /// The chat's keep for the next world (`eden_feeds::chat_feed::KeptChat`) and
    /// whether it outlives a character change (pref `EdenKeepChat`).
    pub fn keep_chat(&self, tree: &mut Tree) -> (eden_feeds::chat_feed::KeptChat, bool) {
        (self.chat.keep(tree), self.options.prefs().keep_chat())
    }

    /// Pref `EdenSaveChat`: the chat is saved to disk per account
    /// (`eden_feeds::chat_feed::disk`).
    pub fn save_chat(&self) -> bool {
        self.options.prefs().save_chat()
    }

    /// The last world's chat keep, back in this world's chat.
    pub fn restore_chat(&mut self, tree: &mut Tree, kept: eden_feeds::chat_feed::KeptChat) {
        self.chat.restore(tree, kept);
    }

    /// The session's map: the quest log's mission heading (the session's
    /// mission's name, `0x463`).
    pub fn set_mission(&mut self, mission: Option<u32>) {
        self.hud.set_mission(mission);
        // A skill template's preview (its `PvP` versions).
        self.skills.set_mission(mission);
        // The Alcohol widget's map (`GW::Map::GetMapID`).
        self.alcohol.set_mission(mission);
        // The timers' map (`hud::timers`).
        self.hud.timers.set_mission(mission);
        // The drop log's map (`hud::drop_tracker`).
        self.drop_tracker_mission(mission);
        // The special NPCs' map (`hud::allies`).
        self.qol_allies_mission(mission);
        // A new map resets the Observer Module.
        self.qol_observer_mission(mission);
        // The Completion window's Hall of Monuments check.
        self.completion.set_mission(mission);
    }

    /// `409 MapData`'s mission and observer byte
    /// (`eden_client::observer::ObserverMode`).
    pub fn set_instance_observer(&mut self, mission: u32, observer: u8) {
        self.hud.set_instance_observer(mission, observer);
    }

    /// `409 MapData`'s seventh field: the Skills window's shared-elites rule
    /// (`eden_feeds::skills_feed::SkillsHost::set_mission_tail`).
    pub fn set_mission_tail(&mut self, tail: Option<u8>) {
        self.skills.set_mission_tail(tail);
    }

    /// The cinematic's shake orders since the last call,
    /// for the camera manager's one shake (`eden_world::agent_view::input::camera_shakes`).
    pub fn take_cinematic_shakes(&mut self) -> Vec<cinematic::ShakeOrder> {
        self.cinematic.take_shakes()
    }

    /// The cinematic's sound orders since the last call.
    pub fn take_cinematic_audio(&mut self) -> Vec<cinematic::CineAudio> {
        self.cinematic.take_audio()
    }

    /// The cinematic's `PostProcOverride*` calls.
    pub fn take_cinematic_post(&mut self) -> Vec<eden_client::post_override::PostOverrideCall> {
        self.cinematic.take_post()
    }

    /// The pad's sticks (left, right).
    pub const fn gamepad_sticks(&self) -> [[f32; 2]; 2] {
        self.gamepad.sticks()
    }

    /// The cinematic's `EnvFade(a, b)` calls.
    pub fn take_cinematic_env_fades(&mut self) -> Vec<(u16, u16)> {
        self.cinematic.take_env_fades()
    }

    /// The speakers' lip sync deformer orders
    /// (`crate::audio::Audio::take_lip_sync`), to the next frame's casts.
    pub fn cinematic_lip_sync(&mut self, views: Vec<eden_client::casting::CastView>) {
        if !views.is_empty() {
            self.cinematic.lip_sync(views);
        }
    }

    /// `count` `caption` sound triggers fired
    /// (`CinematicHost::caption_trigger`).
    pub fn cinematic_caption_triggers(&mut self, count: usize) {
        for _ in 0..count {
            self.cinematic.caption_trigger();
        }
    }

    /// The `FlagHero` hotkeys fired since the last call.
    pub fn take_flag_hotkeys(&mut self) -> Vec<FlagHotkey> {
        std::mem::take(&mut self.flag_hotkeys)
    }

    /// The player's `model_state` from the agent view.
    pub fn set_own_model_state(&mut self, state: Option<u32>) {
        self.own_model_state = state;
    }

    /// The `Move` hotkeys' walks since the last call.
    pub fn take_move_hotkeys(&mut self) -> Vec<[f32; 2]> {
        std::mem::take(&mut self.move_hotkeys)
    }

    /// The heroes' agents and names, for the session's name tags
    /// (`PartyHost::hero_names`).
    pub fn hero_names(&self) -> Vec<(u32, eden_client::ui_strings::WireText)> {
        self.party_host.hero_names()
    }

    /// The observer flag.
    pub fn observer(&self) -> bool {
        self.hud.observer()
    }

    /// The agent the own-character HUD shows: the controlled one, unless
    /// observing (health, energy, the skill bar, effects and upkeep show only
    /// when not observing).
    pub fn own_hud_agent(&self) -> Option<u32> {
        self.party_host.controlled().filter(|_| !self.observer())
    }

    /// The observer's camera agent (`172 ObserverViewpointAgent`) and its
    /// count, for the view's camera (`eden_world::agent_view::input::set_observer_follow`).
    pub fn observer_follow(&self) -> Option<(u32, u64)> {
        self.hud.observer_follow()
    }

    /// The observer's camera marker (`173
    /// ObserverViewpointMarker`) and its count (`MapView` turns it into the
    /// marker's ground point).
    pub fn observer_marker(&self) -> Option<(u32, u64)> {
        self.hud.observer_marker()
    }

    /// The elite skills the world map's
    /// `hide_captured_elites` hides (`elites::Settings::captured`): the
    /// learnt ones of the player's two professions
    /// (`SkillsHost::player_learned`), and the others the playing
    /// character's Completion record keeps - every other one without a
    /// record. `None` (nothing hides) before the player's professions.
    /// The controlled agent's bar, slot order (0:
    /// empty), for GWToolbox's `HaveHos`.
    pub fn player_bar_skills(&self) -> Vec<u32> {
        self.party_host
            .controlled()
            .map_or_default(|me| self.skill_host.bar_skill_ids(me))
    }

    /// The character's learnt skills (see the caller).
    pub fn player_learned(&self) -> Option<Vec<u32>> {
        use eden_client::maps::world_map::elites::{ELITE_BOSSES, Settings};
        let (primary, secondary) = self
            .party_host
            .controlled()
            .and_then(|a| self.party_host.professions_of(a))?;
        let data = eden_feeds::skill_feed::exe_table()?;
        let mut learnt = self.skills.player_learned().unwrap_or_default();
        learnt.sort_unstable();
        let record = self.completion.playing_skills();
        Some(
            ELITE_BOSSES
                .iter()
                .map(|boss| u32::from(boss.skill))
                .filter(|&id| {
                    data.get(eden_client::skillbar::SkillId(id))
                        .is_some_and(|skill| {
                            let own = skill.profession == primary || skill.profession == secondary;
                            Settings::captured(
                                own,
                                learnt.binary_search(&id).is_ok(),
                                record
                                    .map(|bits| eden_client::maps::world_map::icons::bit(bits, id)),
                            )
                        })
                })
                .collect(),
        )
    }

    /// The world is on screen: `spec`'s loading screen, its load done,
    /// closes and fades out over it in 1.5 s, as the client's does.
    pub fn fade_loading(&mut self, tree: &mut Tree, res: &mut Resources, spec: &LoadingSpec) {
        let done = LoadingProgress::map_load(1.0);
        self.loading
            .begin(tree, res, self.forms.as_ref(), spec, done);
        self.loading.close();
    }

    /// A map the viewer's own list loads, at `fraction`: the client's loading
    /// screen in place of an egui bar. There is no join, so it is the default
    /// screen (region 0), unnamed, with no address.
    pub fn begin_loading(&mut self, tree: &mut Tree, res: &mut Resources, fraction: f32) {
        let spec = LoadingSpec {
            mission: 0,
            image_file: loading_screen_file(None),
            name_id: None,
            server_address: None,
            mobile: false,
        };
        self.begin_loading_spec(tree, res, &spec, fraction);
    }

    /// A map the session's redirect loads (`StoC 421`, the world stays up):
    /// the join's own loading screen, at `fraction`.
    pub fn begin_loading_spec(
        &mut self,
        tree: &mut Tree,
        res: &mut Resources,
        spec: &LoadingSpec,
        fraction: f32,
    ) {
        let first = LoadingProgress::map_load(fraction);
        self.loading
            .begin(tree, res, self.forms.as_ref(), spec, first);
    }

    /// The list load's reading, `0..=1`.
    pub fn loading_progress(&mut self, fraction: f32) {
        self.loading.progress(fraction);
    }

    /// The list load is done (or gone): the screen fades out.
    pub fn close_loading(&mut self) {
        self.loading.close();
    }

    /// The bound action `0x87`: the dialog, unless it is up already;
    /// `in_world`: the player is in the world (Character Select).
    pub fn open_logout(&mut self, tree: &mut Tree, res: &mut Resources, in_world: bool) {
        if self.dialog.is_none() {
            self.dialog = Some(LogoutDialog::open(tree, res, in_world));
        }
    }

    /// The open dialog's frames.
    #[cfg(any(test, feature = "test-support"))]
    pub const fn dialog(&self) -> Option<&LogoutDialog> {
        self.dialog.as_ref()
    }

    /// The player's pickup sounds since the last call
    /// (`eden_client::pickup_sound`).
    pub fn take_pickup_sounds(&mut self) -> Vec<u32> {
        self.inventory_host.take_pickup_sounds()
    }

    /// The join's instance type (`None` before one), for the Skills
    /// window's outpost-only edits and the skillbar's press and cast gates.
    pub fn set_mission_map(&mut self, map: Option<u32>) {
        self.skills.set_mission_map(map);
        self.skill_host.set_mission_map(map);
        // The timers' instance type (`hud::timers`).
        self.hud.timers.set_mission_map(map);
    }

    /// The prebuilt flag: a `PvP` character (the equipment
    /// templates' `SaveLoad` button and their Load).
    pub fn set_prebuilt(&mut self, prebuilt: bool) {
        self.skills.set_prebuilt(prebuilt);
        self.prebuilt = prebuilt;
    }

    /// What the session's map allows of a skill (`MissionFacts::of`).
    pub fn set_skill_place(&mut self, place: MissionFacts) {
        self.skill_place = place;
    }

    /// [`Self::set_skill_place`]'s with the account's campaigns and, in a
    /// sealed mission, the day's pool.
    fn skill_facts(&mut self) -> MissionFacts {
        let mut facts = self.skill_place.clone();
        if let Some((roleplaying, pvp)) = self.chapters {
            facts.chapter_mask = u32::from(if self.prebuilt { pvp } else { roleplaying });
        }
        if facts.sealed {
            let seed =
                eden_client::options::PrefId::Value(eden_client::options::value::SEALED_SEED);
            facts.deck = self.sealed_deck(self.options.pref(seed));
            facts.primary = (self.party_host.controlled())
                .and_then(|a| self.party_host.professions_of(a))
                .map_or(0, |(primary, _)| primary);
        }
        facts
    }

    /// The pool `seed` draws, drawn once.
    fn sealed_deck(&mut self, seed: u32) -> Option<Arc<SealedDeck>> {
        if self.sealed.as_ref().is_none_or(|(drawn, _)| *drawn != seed) {
            let deck = eden_base::game_tables::sealed_lists()
                .and_then(|lists| SealedDeck::draw(lists, seed));
            self.sealed = Some((seed, deck.map(Arc::new)));
        }
        self.sealed.as_ref()?.1.clone()
    }

    /// The Skills window's host.
    #[cfg(any(test, feature = "test-support"))]
    pub fn skills_mut(&mut self) -> &mut eden_feeds::skills_feed::SkillsHost {
        &mut self.skills
    }

    /// The cinematic's drawn view, `(eye, look_at, fov)`, while one plays.
    /// The probes reach the cinematic first (the look-at advance, the
    /// sounds' positions, the agent's height), then the camera's override advance's
    /// smoothing runs.
    pub fn cinematic_camera(
        &mut self,
        agent_point: &dyn Fn(u16) -> Option<[f32; 3]>,
        height: &dyn Fn(u16) -> Option<f32>,
        terrain: &dyn Fn([f32; 2]) -> Option<f32>,
    ) -> Option<([f32; 3], [f32; 3], f32)> {
        self.cinematic.world_frame(agent_point, height, terrain);
        self.cinematic.camera()
    }

    /// The requests since the last call, in order.
    pub fn take_requests(&mut self) -> Vec<WorldRequest> {
        // A profession tome's use held for the prompt.
        self.skill_tome_hold_uses();
        if let Some(change) = self.options.take_prefs_save() {
            self.requests.push(WorldRequest::SavePrefs(change));
        }
        if let Some(language) = self.options.take_language_told() {
            self.requests.push(WorldRequest::Language(language));
        }
        // GWToolbox's `kTravel` gate.
        let mut requests = std::mem::take(&mut self.requests);
        requests.retain(|r| !matches!(r, WorldRequest::Item(o) if self.playstyle_refuses(o)));
        // No attack or skill order outside an explorable area
        // (the attack and skill orders' map gate);
        // none while a cinematic plays.
        order_gate::gate(self.name_context.map, self.cinematic_playing(), requests)
    }

    /// **The one cinematic gate** the world UI's input and order paths call:
    /// whether a cinematic plays (here: the cinematic camera runs). While it
    /// does, the client takes no game key (targeting, skills, interact, the
    /// menus) and no click, and hides the agents' UI, name tags included.
    /// Callers: [`WorldUi::key_action`] and `key_first` (keys and hotkeys),
    /// `order_gate::gate` (orders on the world), `use_skill_frame` (the
    /// `/useskill` loop pauses) and the name tags' word.
    pub fn cinematic_playing(&self) -> bool {
        self.cinematic.camera().is_some()
    }

    /// The agents tag clicks selected since the last call, in order, for the
    /// viewer's selection.
    pub fn take_selections(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.selections)
    }

    /// Whether the world map is open and opaque (`MapsHud::world_map_opaque`):
    /// while it is, the keys stop but `maps_hud::world::OPAQUE_MAP_ACTIONS`.
    pub const fn set_world_map_opaque(&mut self, opaque: bool) {
        self.world_map_opaque = opaque;
    }

    /// The presses no world UI host took since the last call (the map
    /// surfaces' buttons).
    pub fn take_unclaimed(&mut self) -> Vec<Notify> {
        std::mem::take(&mut self.unclaimed)
    }

    /// The session's controlled agent (`409`), the one a self-row click
    /// selects.
    pub fn controlled_agent(&self) -> Option<u32> {
        self.party_host.controlled()
    }

    /// A skill is carried from the Skills window: a world click is its drop.
    pub fn carrying_skill(&self) -> bool {
        self.skills.carrying()
    }

    /// A kit's tool drag is on (`eden_feeds::inventory_feed`): a world click
    /// ends it.
    pub const fn tool_active(&self) -> bool {
        self.inventory_host.tool_active()
    }

    /// A world click while something is carried: a tool drag ends
    /// (assumed); else the carried skill drops (`eden_feeds::skills_feed`).
    pub fn drop_on_world(&mut self, tree: &mut Tree) {
        if !self.inventory_host.cancel_tool(tree) {
            self.skills.drop_on_world();
        }
    }
}

impl Content for WorldUi {
    /// [`Self::on_notify_input`].
    fn on_notify(&mut self, tree: &mut Tree, res: &mut Resources, notify: Notify) {
        self.on_notify_input(tree, res, notify);
    }

    /// [`Self::key_first_input`].
    fn key_first(
        &mut self,
        tree: &mut Tree,
        res: &mut Resources,
        key: &KeyEvent,
        ui_key: Option<u8>,
    ) -> bool {
        self.key_first_input(tree, res, key, ui_key)
    }

    /// The prompt's string lands after the open: the window follows it. The
    /// loading screen's fade advances.
    #[allow(
        clippy::too_many_lines,
        reason = "one after-input pass over the windows"
    )]
    fn after_input(&mut self, tree: &mut Tree, res: &mut Resources) {
        if std::mem::take(&mut self.close_all_pending) {
            self.close_ui(tree, res, false);
        }
        if let Some(dialog) = self.dialog.as_mut() {
            dialog.relayout(tree, res);
        }
        self.loading.frame(tree, res);
        // The cinematic's clock and effects (the height: the last drawn frame's
        // agent's height).
        self.cinematic.frame(tree, &|_| None);
        // The one cinematic gate hides the game controls
        // (the labels once, at the start) and shows them again when it ends.
        let playing = self.cinematic_playing();
        if playing && !tree.controls_hidden() {
            self.game_label_hide_all(tree);
        }
        tree.set_controls_hidden(playing);
        // A detached view keeps a few windows only.
        self.explore_hud(tree);
        // The banners to the Game view's label (the banner label).
        for spec in self.cinematic.take_banners() {
            self.game_label_ask(spec);
        }
        work::part("loading and cinematic");
        self.mobile_frame(tree);
        self.menu_frame(tree, res);
        // A drag may have resized the party or the inventory window.
        self.party_host.relayout(tree);
        self.party_host.select_measure(tree, res);
        self.inventory_host.relayout(tree);
        self.skills.relayout(tree);
        self.skills.fit_templates(tree, res);
        self.relayout_armory(tree);
        work::part("window sizes");
        let skill_host = &mut self.skill_host;
        self.chat.layout(tree, res, || skill_host.data());
        self.skills.read_table(|| skill_host.data());
        self.suggest_frame(tree, res);
        work::part("chat window");
        self.account_inv_filter(tree, res);
        self.hud.reward_screen_layout_shot(tree, res);
        self.hud.cipher_layout_shot(tree, res);
        work::part("account inventory and rewards");
        // `hide_when_entering_explorable`.
        let explorable = self
            .name_context
            .map
            .filter(|&m| m != MissionMap::Loading)
            .map(|m| m == MissionMap::Explorable);
        self.options.hide_in_explorable(tree, explorable);
        self.options.frame(tree, res);
        work::part("options window");
        self.qol_appearance_fit(tree, res);
        self.open_search_window(tree, res);
        self.options.apply_windows(tree);
        work::part("windows of the options");
        // The Start menu (`start_menu`): its button, the open menu's layout,
        // and pref `0x69` on its drags and placed icons.
        let ctx = self.start_menu_context();
        let dragging = self
            .options
            .prefs()
            .flag(eden_client::options::flag::START_MENU_DRAGGING);
        self.start_menu.frame(tree, res, ctx, dragging);
        self.start_menu_overlay = self.start_menu.track(tree);
        work::part("start menu");
        self.skill_host.advance(tree);
        let hd_ui = self.options.prefs().flag(eden_client::options::flag::HD_UI);
        self.effect_host
            .set_hd_ui(tree, hd_ui, self.skill_host.table());
        self.effect_host.advance(tree, self.skill_host.table());
        // The effect monitor's tips, cleared by "No skill tips on effect
        // monitors" (flag `0x33`; the upkeep monitor's tip is not).
        let no_effect_tips = self
            .options
            .prefs()
            .flag(eden_client::options::flag::NO_EFFECT_TIPS);
        self.effect_host.track_tip(tree, no_effect_tips);
        // The skill monitor rows' tips (`hud`, `MonitorWindow::hovered`).
        self.hud.track_monitor_tip(tree);
        // GWToolbox's countdowns (the Eden: Interface tab; OURS).
        let timers = self.options.prefs().timers();
        let effects = &self.effect_host;
        self.skill_host
            .set_overlay(tree, &timers, |s| effects.remaining(s));
        self.skillbar_effects_frame(tree, &timers);
        self.effect_host.set_countdown(tree, &timers);
        // GWToolbox's bounty kill counter on the monitor.
        let prefs = self.options.prefs();
        let pref = |p| prefs.get(eden_client::options::PrefId::Eden(p));
        let shown = pref(eden_client::options::EdenPref::BountyKillTracker) != 0;
        let text_px = pref(eden_client::options::EdenPref::BountyKillTextSize);
        // Its "Text color", "Text shadow", "Background".
        let colour = |p| eden_client::qol::colour::rgba(pref(p));
        let colours = eden_ui::game::widgets::countdown::OverlayColours {
            text: colour(eden_client::options::EdenPref::BountyKillColourText),
            shadow: colour(eden_client::options::EdenPref::BountyKillColourShadow),
            background: colour(eden_client::options::EdenPref::BountyKillColourBackground),
        };
        let book = self.titles.book();
        self.effect_host
            .bounty_kills(tree, shown, text_px, colours, |t| {
                book.track(t).map(|(inv, _)| inv.points)
            });
        self.upkeep_actions(tree);
        work::part("skill bar and effects");
        // GWToolbox's Alcohol widget and Pcons window (OURS).
        self.gwtb_frame(tree);
        work::part("toolbox windows");
        self.party_host.advance(tree);
        self.party_host.relayout(tree);
        // The `party` page's demo window, likewise.
        if let Some(party) = self.party.as_mut() {
            party.relayout_if_resized(tree);
        }
        self.inventory_host.set_posse(
            tree,
            self.forms.as_ref(),
            self.party_host.controlled(),
            self.party_host.my_heroes(),
        );
        // The Skills window's posse reads the same party.
        let party = &self.party_host;
        self.skills
            .set_posse(party.reported_player(), party.my_heroes(), |a| {
                party.professions_of(a)
            });
        self.skills.set_player_stats(self.hud.player_stats());
        // The list's `PvP` versions follow the map's row.
        self.skills.set_mission_row(self.party_host.mission_row());
        let place = self.skill_facts();
        self.skills.set_place(place.clone());
        self.skill_host.set_place(place);
        // "Show concise skill descriptions" (pref flag `0x32`) into every
        // description.
        self.skills
            .set_describe_context(eden_client::skill::DescribeContext {
                concise_pref: self
                    .options
                    .prefs()
                    .flag(eden_client::options::flag::CONCISE_SKILL_TEXT),
                costume_mission: self.skill_place.costume,
            });
        // The equipment templates: the Inventory's `SaveLoad` and what a
        // Load reads.
        let (prebuilt, map) = self.skills.template_context();
        self.inventory_host
            .set_template_context(tree, self.forms.as_ref(), prebuilt, map);
        // The `PvP` equipment lists' profession: the picked agent's class
        // (`0xb`, any, without one).
        let party = &self.party_host;
        let primary = |a| party.professions_of(a).map(|(p, _)| u32::from(p));
        let profession = party
            .controlled()
            .and_then(primary)
            .unwrap_or(eden_client::pvp_catalogue::ANY_PROFESSION);
        self.inventory_host
            .set_pvp_professions(tree, profession, primary);
        // The cape slot.
        let guild_level = self.hud.guild_level();
        self.inventory_host
            .set_guild_level(tree, self.forms.as_ref(), guild_level);
        self.skills
            .set_equipment(self.inventory_host.equipment_view());
        self.skills.set_observer(self.hud.observer());
        if let Some(value) = self.inventory_host.take_template_pick() {
            self.skills
                .open_templates(tree, value, eden_ui::game::templates::TYPE_EQUIPMENT);
        }
        work::part("party and inventory windows");
        // A Skills window drag may drop on the HUD bar; its edits reach the
        // HUD bar's state as the client's one state takes them.
        let hud = self
            .skills
            .drag_point(tree)
            .and_then(|p| self.skill_host.slot_at(tree, p));
        self.skills.set_hd_ui(hd_ui);
        self.skills.set_forms(tree, self.forms.as_ref());
        let target = self.skills.frame(tree, res, hud);
        self.skill_host.set_drop_target(tree, target);
        self.skill_host.set_hd_ui(tree, hd_ui);
        self.skill_host.set_key_badges(tree, self.binds.as_ref());
        self.skill_host.frame(tree, self.skills.is_open());
        work::part("skills window");
        self.hud.measured_frame(tree, self.forms.as_ref(), res);
        work::part("hud windows");
        // The Playbooks window's columns, each wide enough for its head.
        self.playbook_measure(tree, res);
        // The hair stylist's picks draw the Armory's creation face dolls.
        let hair_faces = self.hud.hair.face_request();
        // The mercenary roster's slots too.
        let merc_faces = self.hud.merc.face_request();
        if hair_faces.is_some() || merc_faces.iter().any(Option::is_some) {
            self.armory.ensure_face_dolls(res);
        }
        self.armory.set_hair_faces(hair_faces);
        self.armory.set_merc_faces(merc_faces);
        // The Playstyle window's label column.
        self.playstyle.measure(tree, res);
        // The Materials window's columns.
        self.materials.measure(tree, res);
        work::part("playbooks, playstyle, materials");
        // The dialogue panels and the unlock blurbs size by
        // their landed texts, measured with this pass's resources.
        self.agent_dialogue.layout(tree, res);
        self.unlock_blurb.layout(tree, res);
        // `/quest`'s lines, once decoded.
        self.quest_ping_frame(res);
        // `/addhero` / `/addhenchman` once the names decoded.
        self.party_add_frame(res);
        // `/chest`, `/xunlai` (`CmdChest`).
        // The Inventory dialog's docked bag (value preference 9).
        let bag_pref =
            eden_client::options::PrefId::Value(eden_client::options::value::INVENTORY_BAG);
        if let Some(raw) = self
            .inventory_host
            .sync_attached_bag(self.options.pref(bag_pref))
        {
            self.options.set_pref(bag_pref, raw);
        }
        if std::mem::take(&mut self.chest_requested) {
            let opened = self.inventory_host.toggle_storage(tree);
            tracing::info!(opened, "/chest: the storage window toggled");
        }
        work::part("dialogues and storage");
        self.guild_layout(tree, res);
        work::part("guild window");
        self.inventory_host.measure_storage(tree, res);
        // The desktop's unclaimed items dialog, once per map.
        self.inventory_host
            .unclaimed_frame(tree, self.forms.as_ref());
        // The Armory's wrapping check box labels.
        self.armory.measure(tree, res);
        work::part("storage and armory");
        let edits = self.skills.take_requests();
        self.skill_host.mirror(tree, &edits);
        self.requests.extend(edits);
        for text in self.skills.take_chat_texts() {
            self.chat.add_text(tree, &text);
        }
        for (channel, units) in self.skills.take_lines() {
            self.chat.system_line(channel, units);
        }
        self.inventory_host.advance();
        self.requests
            .extend(item_requests(self.inventory_host.take_commands()));
        // A Titles row's check: `CtoS 88 SetTitle`.
        self.requests
            .extend(item_requests(self.titles.take_orders()));
        // Where the Inventory's buttons stand now: its doll keeps between.
        self.doll.room = self.inventory_host.doll_room(tree);
    }

    /// The fade runs without input.
    fn animating(&self) -> bool {
        self.loading.is_up()
            || self.skill_host.is_up()
            || self.effect_host.animating()
            || self.inventory_host.animating()
            || self.hud.animating()
    }

    /// The loading screen follows the scale and the window.
    fn rescaled(&mut self, tree: &mut Tree, res: &mut Resources) {
        self.loading.resize(tree, res, self.forms.as_ref());
        self.party_host.relayout(tree);
        self.skill_host.relayout(tree);
        self.inventory_host.relayout(tree);
        self.skills.relayout(tree);
        self.relayout_armory(tree);
        // The title tracker fitted and kept on the
        // screen at once on a scale change, not only at its next frame.
        self.title_track_fit(tree, res);
    }

    fn ui_scale_request(&mut self) -> Option<eden_ui::game::UiScaleLevel> {
        self.options.scale_request()
    }

    fn language_request(&mut self) -> Option<Language> {
        self.options.language_request()
    }

    fn language_chosen(&mut self, language: Language) {
        self.options.set_language(language);
    }

    fn reset(&mut self, tree: &mut Tree, _res: &mut Resources) {
        if let Some(dialog) = self.dialog.take() {
            dialog.close(tree);
        }
        self.options.close(tree);
        self.skills.close(tree);
        self.floats.close(tree);
    }

    fn load_viewports(&mut self, _viewports: Option<&mut UiViewports>) {}

    /// The Inventory, Armory and posse dolls: a new subject is decoded and
    /// built on the dolls' worker and shown when it arrives; the tree's drag
    /// and wheel turn a doll's camera.
    fn feed_viewports(
        &mut self,
        viewports: &mut UiViewports,
        frame: &eden_feeds::ui_content::ViewportFrameInput<'_>,
    ) -> Result<(), eden_render::RenderError> {
        let inventory = eden_ui::game::inventory::equipment::INVENTORY_DOLL;
        feed_doll(
            &mut self.doll,
            &mut self.doll_worker,
            viewports,
            (inventory, None),
            frame,
            "inventory doll",
        )?;
        let armory = eden_ui::game::armory::ARMORY_DOLL;
        feed_doll(
            &mut self.armory_doll,
            &mut self.doll_worker,
            viewports,
            (armory, None),
            frame,
            "armory doll",
        )?;
        feed_doll(
            &mut self.tabard_doll,
            &mut self.doll_worker,
            viewports,
            (eden_ui::game::vendor::guild_tabard::TABARD_DOLL, None),
            frame,
            "tabard doll",
        )?;
        feed_doll(
            &mut self.hair_doll,
            &mut self.doll_worker,
            viewports,
            // The stylist's preview: input preset 3, zoomed in on the head.
            (
                eden_ui::game::hair_stylist::HAIR_DOLL,
                Some(eden_figures::ui_viewport_scene::HAIR_INPUT_PRESET),
            ),
            frame,
            "hair doll",
        )?;
        feed_doll(
            &mut self.dye_doll,
            &mut self.doll_worker,
            viewports,
            (eden_ui::game::dye::DYE_DOLL, None),
            frame,
            "dye doll",
        )?;
        feed_doll(
            &mut self.merc_doll,
            &mut self.doll_worker,
            viewports,
            (eden_ui::game::mercenary_roster::MERC_DOLL, None),
            frame,
            "mercenary doll",
        )?;
        self.armory.feed_faces(viewports, frame.scene_textures)?;
        // The reward screen's model.
        self.hud
            .feed_reward_model(viewports, &mut self.doll_worker)?;
        self.posse_dolls.feed(viewports, &mut self.doll_worker)
    }

    fn shot_pages(&self) -> &'static [&'static str] {
        &SHOT_PAGES
    }

    /// The shot page `page` (`shot_pages`' order; `shot_pages::open_shot_page`).
    fn shot_page(&mut self, tree: &mut Tree, res: &mut Resources, page: usize) {
        self.open_shot_page(tree, res, page);
    }

    fn paint_over(&mut self, tree: &Tree, out: &mut DrawList, res: &mut Resources) {
        if let Some(bar) = self.skillbar.as_mut() {
            bar.paint_over(tree, out, res);
        }
        self.skills.paint_over(tree, out, res);
        let no_tips = self
            .options
            .prefs()
            .flag(eden_client::options::flag::NO_SKILLBAR_TIPS);
        // Else a capture or tome dialog's row, its own skill tip. Every skill
        // row's tip takes the skill bar's placement.
        let row_placement = self.skill_host.tip_placement();
        let hovered = self.skill_host.hovered_tip(tree, no_tips).or_else(|| {
            let row = self.hud.skill_capture.hovered_skill(tree);
            row.or_else(|| self.hud.skill_tome.hovered_skill(tree))
                .map(|(skill, frame)| {
                    (
                        eden_client::skillbar::SkillId(skill.0),
                        frame,
                        row_placement,
                    )
                })
        });
        let host = &mut self.skill_host;
        // Else a Skill List row's (one frame draws every row).
        let hovered = hovered
            .and_then(|(s, f, p)| Some((s, tree.abs_rect(f)?, p)))
            .or_else(|| {
                let (skill, rect) = self.hud.dev_tools.skill_list_tip()?;
                Some((skill, rect, row_placement))
            });
        self.skills
            .paint_hud_tip(tree, hovered, || host.data(), out, res);
        // The effect monitor's tip (`effect_feed`, gated on flag `0x33`).
        match self.effect_host.tip() {
            Some(eden_ui::game::effects::HoveredEffect::Skill {
                skill,
                rank,
                cell,
                placement,
            }) => {
                let host = &mut self.skill_host;
                self.skills.paint_rank_tip(
                    tree,
                    (skill, rank),
                    cell,
                    &placement,
                    || host.data(),
                    out,
                    res,
                );
            }
            Some(eden_ui::game::effects::HoveredEffect::Stat {
                text,
                cell,
                placement,
            }) => eden_ui::game::widgets::tooltip::draw_line_tip_placed(
                out,
                res,
                tree.scale(),
                cell,
                &placement,
                &[text],
            ),
            None => {}
        }
        // An NPC dialog's skill option (icon `0x1b`): the client's whole
        // interact button has a tip of the option's skill, with its context-free
        // range; no other option has a tip.
        if let Some((skill, frame)) = self.hud.npc_hovered_skill(tree)
            && let Some(owner) = tree.abs_rect(frame)
        {
            let host = &mut self.skill_host;
            self.skills.paint_range_tip(
                tree,
                eden_client::skillbar::SkillId(skill.0),
                owner,
                &eden_ui::game::widgets::tooltip::TipPlacement::default(),
                || host.data(),
                out,
                res,
            );
        }
        // A skill monitor row's tip: the context-free range, the default
        // placement.
        if let Some((skill, row)) = self.hud.monitor_tip() {
            let host = &mut self.skill_host;
            self.skills.paint_range_tip(
                tree,
                skill,
                row,
                &eden_ui::game::widgets::tooltip::TipPlacement::default(),
                || host.data(),
                out,
                res,
            );
        }
        // A damage monitor icon's tip: the context-free range, beside the icon,
        // away from it.
        if let Some((skill, icon, placement)) = self.hud.damage_tip() {
            let host = &mut self.skill_host;
            self.skills
                .paint_range_tip(tree, skill, icon, &placement, || host.data(), out, res);
        }
        // The hovered inventory item's tip (the item tip).
        self.inventory_host.paint_tip(tree, out, res);
        // An equipment template's hovered piece, the same tip.
        self.skills.paint_template_tip(tree, out, res);
        // A Titles row's rank tip.
        self.titles.paint_tip(tree, out, res);
        // The Help window's hovered link.
        self.help_paint_tip(tree, out, res);
        // An Account Inventory row's, the same tip.
        self.account_inv.paint_tip(tree, out, res);
        // The Start menu's drag ghost and a placed icon's tip.
        let costume = self.start_menu.context().costume_mission;
        self.start_menu_overlay.paint(tree, out, res, costume);
    }

    fn shot_strings_landed(&mut self, tree: &mut Tree, res: &mut Resources) -> bool {
        let party_list = self.party_list.layout(tree, res);
        let report = self.report_relayout(tree, res);
        let tags = self.tag_rules_shot_place(tree, res);
        // The Trade window's rows, as each frame in the game.
        let trade = self.hud.trade_window.is_open();
        self.trade_window_measure(tree, res);
        let battle = self.party_host.battle_shot_landed(tree, res);
        self.skills.fill_template_name(tree, res.strings())
            || party_list
            || report
            || tags
            || trade
            || battle
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

// GWToolbox's Alcohol widget and Pcons window.
mod shot_names;
use shot_names::SHOT_PAGES;

pub mod account_inv;
mod alcohol;
// GWToolbox's Audio Settings.
pub mod audio_settings;
// The bug report window (`/bug`).
mod bug_window;
// GWToolbox's Backup module.
pub mod backup;
// GWToolbox's Teamspeak 3 and 5 modules.
mod teamspeak;
// GWToolbox's Twitch module.
mod twitch;
// GWToolbox's Playstyle Restrictions window.
mod playstyle;
// GWToolbox's automatic senders.
mod auto_sends;
mod calls;
// GWToolbox's chat commands.
mod chat_cmds;
mod close_ui;
mod gold_cmds;
mod party_add;
mod party_context;
// The client's Party Search window.
mod party_list;
// The client's report window.
mod report_window;
mod template_cmds;
// GWToolbox's `/useskill` loop.
mod agent_dialogue;
// The interaction list (`ProximityInteractions`).
pub mod cinematic;
mod proximity;
mod unlock_blurb;
mod use_skill;
// The chat's command suggestions.
mod command_suggest;
// GWToolbox's Completion window.
mod completion;
// The Ctrl+click prints.
mod ctrl_prints;
mod daily_quests;
mod damage;
pub mod doll;
mod enter_prompt;
mod faction_warning;
mod favor;
// GWToolbox's Playbooks: the Current Playbook widget and the Playbooks window.
mod floats;
mod frame;
mod playbook;
// GWToolbox's friend aliases on whispers.
mod friend_alias;
mod fx_block;
// The pad's buttons as the bound keys.
mod gamepad;
pub use gamepad::SCROLL_SOURCE;
// The Help window.
mod help_window;
pub use help_window::KeptHelp;
pub mod hud;
pub mod ingame;
mod input;
mod mobile;
pub use mobile::PIXELS_PER_INCH;
pub use mobile::fingers::STICK_WIDTH;
mod name_tags;
// GWToolbox's NPC dialogs read aloud.
pub mod npc_speech;
// GWToolbox's shorthand weapon ping.
mod item_ping;
// GWToolbox's `/target`.
mod target_search;
// GWToolbox's `/disableheroskill`.
mod skip_cmds;
// The attack / skill orders' map gate.
mod offline_whisper;
mod order_gate;
mod party_marks;
mod pcon_names;
mod pcons;
mod pumps;
pub mod reopen;
/// OURS: what a script sees of an agent.
pub mod script_events;
pub mod script_order;
pub mod script_view;
mod skill_stats;
// GWToolbox's skill bar effect monitor.
mod skillbar_effects;
// `Content::shot_page`'s pages.
mod shot_pages;
pub mod start_menu;
mod storage_click;
mod system_text;
pub mod targeting;
mod tb_window_shots;
mod title_track;
mod titles;
// Desktop notifications' world input.
pub mod toast;

#[cfg(test)]
mod hd_icon_tests;
#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;
