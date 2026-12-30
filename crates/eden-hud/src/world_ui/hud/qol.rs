//! GWToolbox's quality-of-life items on the world UI, the rules
//! `eden_client::qol`'s:
//!
//! - the chat lines for friends and players ([`WorldUi::qol_friends`]): the
//!   friend table's status notices, the feed's player rows (`89` / `90`,
//!   tapped by `eden_feeds::chat_feed`, [`QolTap`]) and the client party's
//!   players, each frame;
//! - the Health and Distance widgets ([`WorldUi::qol_frame`]): the selected
//!   agent's health record and its distance from the controlled agent;
//! - the hidden skill descriptions (the Options switches, the instance type,
//!   the Alt hold) into the skill tips;
//! - the taskbar flash's world causes (a trade opening, a name ping; the
//!   shell adds zoning and the cinematic, [`WorldUi::qol_attention`]) and the
//!   title's name, for the shell ([`WorldUi::qol_window`]).
//!
//! **Eden's** choices: the Alt hold is the name filter's `ShowOthers` hold
//! (control action `0x89`, default Alt), not the key's own state (GWToolbox
//! reads `GetKeyState(VK_MENU)`); "already present" for an outpost join is the
//! slot already holding that name (GWToolbox asks `GetAgentByID(agent_id)`);
//! the party is looked at every frame (GWToolbox looks on `PartyPlayerAdd` /
//! `PartyPlayerRemove` in an outpost, which names the same changes).
//!
//! Nothing here sends. Names stay in memory and are never logged.
//!
//! Source: GWToolbox++ `GameSettings.cpp`, `ChatSettings.cpp`,
//! `HealthWidget.cpp`, `DistanceWidget.cpp` (`origin/dev` `090f4ef59`) through
//! `eden_client::qol`.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use eden_client::agent_text::filter::{MissionMap, game_flag};
use eden_client::chat::CommType;
use eden_client::chat::WireSink;
use eden_client::eden_text::{EdenText, resolve};
use eden_client::friends::{FriendNotice, FriendTable};
use eden_client::qol::attention::{Attention, sanitize_name};
use eden_client::qol::enemies::{self, EnemyTracker};
use eden_client::qol::lines::{self, Instance, Line, PartyWatch};
use eden_client::qol::lists::ListId;
use eden_client::qol::resign::{PartyPlayer, ResignWatch};
use eden_client::qol::{QolPrefs, bonds, clock, widgets};
use eden_client::ui_strings::{Language, StringKey, StringService, WireHandle, WireText};
use eden_ui::game::Tree;
use eden_ui::game::bonds::{BondIcon, BondsGrid, BondsView};
use eden_ui::game::line_widget::{DISTANCE_RECT, HEALTH_RECT, LineWidget, SERVER_INFO_RECT};
use eden_ui::game::list_window::{ListRow, ListWindow, Piece};

use super::super::{TagView, WorldUi};
pub use eden_feeds::chat_feed::qol_filter::QolChatFilter;

pub use eden_feeds::chat_feed::qol_filter::QolTap;

pub use eden_base::world_types::QolWindowInput;

/// The flash causes kept until the shell asks (Eden's bound; one of each).
const MAX_CAUSES: usize = 4;

/// GWToolbox's `SETTLE_MS` as a duration.
const SETTLE: Duration = Duration::from_millis(lines::SETTLE_MS);

/// The qol items' state.
#[derive(Debug, Default)]
pub struct QolHost {
    /// The player table's names by slot (`89` / `90`).
    pub(super) names: BTreeMap<u16, Vec<u16>>,
    /// The player slots whose character is a friend
    /// (`FriendType::Friend`), from the last friend table.
    pub(in crate::world_ui) friend_players: std::collections::BTreeSet<u16>,
    /// The pattern list, compiled once per change.
    patterns: eden_client::qol::chat_filter::PatternSet,
    /// The trade alerts' text and patterns, parsed once per
    /// change.
    trade_alerts: (String, Vec<eden_client::web_feeds::SearchPattern>),
    /// `MessageOnPartyChange`'s memory.
    party: PartyWatch,
    /// `instance_entered_at`: the last map load (`405`).
    entered: Option<Instant>,
    /// Flash causes not yet taken by the shell.
    causes: Vec<Attention>,
    /// A trade session was open at the last look.
    trade_open: bool,
    /// A zoning whose instance kind was not known yet
    /// (loading): its focus waits for it (`is_explorable`).
    zoning_focus: bool,
    /// The Agent Appearance rules the name tags read, for the current map;
    /// a change re-sends the tags.
    pub(in crate::world_ui) tag_rules: eden_maps::maps_hud::dots::AppearanceRules,
    /// The `/marktarget` marks' change count the tags were last sent with.
    marks_seen: u64,
    /// The Server Info widget.
    server_info: Option<LineWidget>,
    /// The last join's game server address.
    pub(in crate::world_ui) server_host: Option<eden_client::qol::server_info::ServerHost>,
    /// The client's connection light (`super::qol_net_status`).
    pub(in crate::world_ui) net_status: super::qol_net_status::NetStatusHost,
    /// `/transmo` orders not yet taken by the map view.
    transmo: Vec<eden_client::qol::transmo::TransmoOrder>,
    /// The target being added to the transmo list,
    /// waiting for its name (`pending_transmo_add_name`).
    transmo_add: Option<TransmoAdd>,
    /// A replaced pending add's name handle, released at the next frame
    /// (the add has no string service).
    transmo_release: Vec<WireHandle>,
    /// GWToolbox's hotkeys (`super::qol_hotkeys`).
    pub(in crate::world_ui) hotkeys: super::qol_hotkeys::HotkeysHost,
    /// The string service's language at the last frame (the Observer Parties
    /// title's, `super::qol_observer`).
    pub(super) language: Option<Language>,
    health: Option<LineWidget>,
    /// The target the Health widget shows (agent, fraction,
    /// maximum), for its Ctrl+click print.
    health_target: Option<(u32, f32, u32)>,
    distance: Option<LineWidget>,
    /// Placed and saved (`super::clock_host`).
    clock: super::clock_host::ClockHost,
    /// `ResignLogModule`'s statuses, and a map load not yet applied to them.
    resign: ResignWatch,
    resign_reset: bool,
    notepad: Notepad,
    /// A test's clock, `(UTC FILETIME, zone offset s)`, in place of the
    /// OS's; `None` in the game.
    pub(super) clock_at: Option<(u64, i64)>,
    /// GWToolbox's "Toolbox Settings" block (`super::toolbox_settings`).
    pub(super) toolbox: super::toolbox_settings::ToolboxSettingsHost,
    /// GWToolbox's Enemy Window.
    enemies: Enemies,
    /// GWToolbox's Bonds widget.
    bonds: Option<BondsGrid>,
    /// GWToolbox's Exploitable Corpses widget.
    corpses: Option<LineWidget>,
    /// The player table's badge words (`60` / `90`).
    badges: eden_client::qol::beta_modes::BadgeTable,
    /// The widgets' saved places (`super::qol_layout`).
    layout: super::qol_layout::LayoutStore,
    /// Each toolbox window's Position /
    /// Size rows as last written (`eden_ui::game::toolbox::sync_geometry`).
    geometry: std::collections::BTreeMap<u8, [u32; 4]>,
    /// Each toolbox window's snap rows as last
    /// seen (`eden_ui::game::toolbox::sync_snap`).
    snap: std::collections::BTreeMap<u8, eden_ui::game::toolbox::SnapSync>,
    /// GWToolbox's main window (`main_window`).
    pub(super) main_window: main_window::MainHost,
    /// `/resize`'s size, not yet taken by the shell.
    pub(in crate::world_ui) resize: Option<(i32, i32)>,
}

impl QolHost {
    /// Every open widget at its saved place, locked or not
    /// by GWToolbox's "Unlock Move All" (`EdenPref::WidgetsUnlocked`); a
    /// finished user move or size is saved. The Clock keeps its own prefs.
    pub(super) fn place_widgets(&mut self, tree: &mut Tree, unlocked: bool) {
        let widgets = [
            &mut self.health,
            &mut self.distance,
            &mut self.corpses,
            &mut self.server_info,
        ];
        for w in widgets.into_iter().flatten() {
            self.layout.place(tree, w, unlocked);
        }
        // The other widgets, by frame name.
        for name in super::qol_layout::PLACED_BY_NAME {
            self.layout.place_named(tree, name, unlocked);
        }
        self.clock.set_unlocked(tree, unlocked);
    }

    /// The widget `name` was moved by its host (kept
    /// on the screen), not by the user: its place is not saved.
    pub(super) fn host_moved(&mut self, tree: &Tree, name: &'static str) {
        self.layout.host_moved(tree, name);
    }

    /// The widget `name` is placed by its
    /// host (the timers' column), not kept clear by its default place's rule.
    pub(super) fn host_claims(&mut self, tree: &Tree, name: &'static str) {
        self.layout.host_claims(tree, name);
    }
}

/// The Enemy Window: the tracked enemies, the window, and the shown names'
/// handles (kept in the string service while their row shows).
#[derive(Debug, Default)]
struct Enemies {
    tracker: EnemyTracker,
    window: Option<ListWindow>,
    names: BTreeMap<u32, (WireText, WireHandle)>,
    /// The tracker's clock's start.
    epoch: Option<Instant>,
    /// A test's clock, milliseconds, in place of the epoch's.
    now_at: Option<u64>,
}

impl Enemies {
    /// Milliseconds on the tracker's clock.
    fn now_ms(&mut self) -> u64 {
        self.now_at.unwrap_or_else(|| {
            let epoch = *self.epoch.get_or_insert_with(Instant::now);
            u64::try_from(epoch.elapsed().as_millis()).unwrap_or(u64::MAX)
        })
    }

    /// `agent`'s name handle for `name`, submitted on first sight or change.
    fn name(&mut self, sink: &mut dyn WireSink, agent: u32, name: &WireText) -> WireHandle {
        if let Some((n, h)) = self.names.get(&agent)
            && n == name
        {
            return *h;
        }
        let handle = sink.submit(name.clone());
        if let Some((_, old)) = self.names.insert(agent, (name.clone(), handle)) {
            sink.release(old);
        }
        handle
    }

    /// Releases the names of agents not in `keep`.
    fn release_except(&mut self, sink: &mut dyn WireSink, keep: &[u32]) {
        let gone: Vec<u32> = self
            .names
            .keys()
            .copied()
            .filter(|a| !keep.contains(a))
            .collect();
        for agent in gone {
            if let Some((_, handle)) = self.names.remove(&agent) {
                sink.release(handle);
            }
        }
    }
}

/// The clock's UTC now and the OS's zone offset, seconds east
/// (UTC when the OS will not say); `injected` wins.
pub(super) fn clock_source(injected: Option<(u64, i64)>) -> (u64, i64) {
    injected.unwrap_or_else(|| {
        let now = eden_client::player_stats::filetime_now();
        (now, eden_platform::utc_offset_seconds(now).unwrap_or(0))
    })
}

impl QolHost {
    /// A map load (`405`): the outpost joins wait [`SETTLE`] again, the
    /// party watch records afresh, the resigns are forgotten.
    pub fn map_loaded(&mut self) {
        self.entered = Some(Instant::now());
        self.party.reset();
        self.resign_reset = true;
    }

    /// Queues a flash cause (once each).
    pub fn cause(&mut self, cause: Attention) {
        if !self.causes.contains(&cause) && self.causes.len() < MAX_CAUSES {
            self.causes.push(cause);
        }
    }

    /// The trade session's state this frame: its opening is the trade
    /// cause (`kTradeSessionStart`).
    fn trade(&mut self, open: bool) {
        if open && !self.trade_open {
            self.cause(Attention::Trade);
        }
        self.trade_open = open;
    }

    /// The map was loaded at least [`SETTLE`] ago.
    fn settled(&self) -> bool {
        self.entered.is_some_and(|t| t.elapsed() > SETTLE)
    }

    /// `player`'s resign status (the Info window's
    /// "Resign Log").
    pub(super) fn resign_status(&self, player: u32) -> eden_client::qol::resign::Status {
        self.resign.status(player)
    }

    /// `slot`'s name.
    pub(super) fn name(&self, slot: Option<u32>) -> Option<&[u16]> {
        let slot = u16::try_from(slot?).ok()?;
        self.names.get(&slot).map(Vec::as_slice)
    }

    /// Shows `lines` in `widget` (opened at `origin` named `name`), or
    /// closes it when `None`.
    fn show(
        widget: &mut Option<LineWidget>,
        tree: &mut Tree,
        lines: Option<Vec<String>>,
        origin: eden_ui::game::Rect,
        name: &'static str,
    ) {
        match lines {
            Some(lines) => widget
                .get_or_insert_with(|| LineWidget::new(origin, name))
                .set(tree, &lines),
            None => {
                if let Some(w) = widget.take() {
                    w.close(tree);
                }
            }
        }
    }

    /// The widgets' texts, for the tests.
    #[cfg(test)]
    fn widget_texts(&self, tree: &mut Tree) -> [Vec<String>; 2] {
        [
            self.health.as_ref().map_or_default(|w| w.texts(tree)),
            self.distance.as_ref().map_or_default(|w| w.texts(tree)),
        ]
    }
}

/// `BondsWidget::Draw`'s layout: the grid beside the party window's `bars`
/// (agent, absolute rect, in window order), a cell a bar's height, and the
/// drawn bonds with their icons (`icon`: file id and border cell). Eden's
/// party window has no allies' section, so no bar is an ally's.
pub(super) fn bonds_view(
    prefs: bonds::BondPrefs,
    bars: &[(u32, eden_ui::game::Rect)],
    columns: &[u32],
    buffs: &[bonds::Buff],
    icon: impl Fn(u32) -> (Option<u32>, u32),
) -> (BondsView, Vec<bonds::Cell>) {
    let members: Vec<bonds::Member> = bars
        .iter()
        .map(|&(agent, _)| bonds::Member { agent, ally: false })
        .collect();
    let top = bars.iter().map(|(_, r)| r.y).fold(f32::INFINITY, f32::min);
    let bottom = bars
        .iter()
        .map(|(_, r)| r.y + r.h)
        .fold(f32::NEG_INFINITY, f32::max);
    let left = bars.iter().map(|(_, r)| r.x).fold(f32::INFINITY, f32::min);
    let right = bars
        .iter()
        .map(|(_, r)| r.x + r.w)
        .fold(f32::NEG_INFINITY, f32::max);
    // `img_width`: the first bar's height.
    let cell = bars.first().map_or(0.0, |(_, r)| r.h);
    #[allow(clippy::cast_precision_loss, reason = "at most eight columns")]
    let width = cell * columns.len() as f32;
    let cells = bonds::cells(&prefs, columns, &members, buffs);
    let icons = cells
        .iter()
        .map(|c| {
            let (icon, border_cell) = icon(c.skill);
            BondIcon {
                row: c.row,
                column: c.column,
                icon,
                border_cell,
                overlay: None,
            }
        })
        .collect();
    let view = BondsView {
        rect: eden_ui::game::Rect::new(
            #[allow(clippy::cast_precision_loss, reason = "at most 500 px")]
            bonds::window_x(left, right, width, prefs.offset as f32, prefs.overlay),
            top,
            width,
            bottom - top,
        ),
        rows: bars
            .iter()
            .zip(&members)
            .map(|((_, r), m)| (!m.ally || prefs.allies).then_some([r.y - top, r.h]))
            .collect(),
        cell,
        icons,
        background: Some(eden_client::qol::colour::rgba(prefs.background)),
    };
    (view, cells)
}

/// What the grid's press does (`bonds::press`): nothing without one.
fn bond_press(
    prefs: bonds::BondPrefs,
    grid: (&[u32], &[bonds::Member]),
    drawn: (&[bonds::Cell], &[bonds::Buff]),
    pressed: Option<(usize, usize)>,
) -> bonds::Press {
    pressed.map_or(bonds::Press::None, |at| {
        bonds::press(&prefs, grid, drawn, at)
    })
}

impl WorldUi {
    /// The Options switches.
    pub(super) fn qol_prefs(&self) -> QolPrefs {
        QolPrefs::from_prefs(self.options.prefs())
    }

    /// `GetInstanceType() == Outpost`, `None` while loading (the viewer's
    /// own map is explorable, `super::super::VIEWER_MAP`).
    pub(super) fn qol_outpost(&self) -> Option<bool> {
        match self.name_context.map.unwrap_or(super::super::VIEWER_MAP) {
            MissionMap::Outpost => Some(true),
            MissionMap::Explorable => Some(false),
            MissionMap::Loading => None,
        }
    }

    /// GWToolbox's chat filter into the chat feed, before each
    /// push (the switches, our slot and our name as the player rows gave it).
    pub(in crate::world_ui) fn qol_chat_filter(&mut self) {
        let filter = self.qol_chat_filter_now();
        self.chat.set_qol_filter(filter);
        // `ClearChatOnHide`.
        let prefs = self.qol_prefs();
        self.chat.set_clear_on_hide(prefs.clear_chat_on_hide);
        // "Block messages from inactive chat channels".
        self.chat.set_block_inactive(prefs.block_inactive_channels);
    }

    /// The chat filter as the prefs and lists stand.
    fn qol_chat_filter_now(&mut self) -> QolChatFilter {
        let me = self.qol_me().and_then(|p| u16::try_from(p).ok());
        let name = self.hud.qol.name(me.map(u32::from)).map(<[u16]>::to_vec);
        let prefs = self.qol_prefs();
        // The words and players lists, read live.
        let content_prefs =
            eden_client::qol::chat_filter::ContentPrefs::from_prefs(self.options.prefs());
        let lists = self.options.lists();
        let content = eden_client::qol::chat_filter::ContentFilter::new(
            content_prefs,
            lists.get(ListId::ChatWords),
            lists.get(ListId::ChatAuthors),
        )
        // The regular expressions, compiled per change.
        .with_compiled(
            self.hud
                .qol
                .patterns
                .update(lists.get(ListId::ChatPatterns)),
        );
        let blocked: Vec<u16> = self
            .hud
            .qol
            .names
            .iter()
            .filter(|(_, n)| content.author_blocked(n))
            .map(|(&slot, _)| slot)
            .collect();
        // The Trade window's local trade filter.
        let text = super::trade_feed::trade_alerts_text(lists.get(ListId::TradeAlerts));
        let trade = super::trade_feed::trade_prefs(|p| {
            self.options
                .prefs()
                .get(eden_client::options::PrefId::Eden(p))
                != 0
        });
        let cache = &mut self.hud.qol.trade_alerts;
        if cache.0 != text {
            cache.1 = eden_client::web_feeds::parse_patterns(&text);
            cache.0 = text;
        }
        QolChatFilter::new(prefs.chat_filter, me, name)
            .with_content(content, blocked)
            .with_trade(trade, cache.1.clone())
    }

    /// The controlled character's player slot.
    fn qol_me(&self) -> Option<u32> {
        self.party_host
            .controlled()
            .and_then(|a| self.party_host.player_of(a))
    }

    /// The agent whose clickable name tag is under the pointer, for the agent
    /// view's hover (`eden_world::agent_view::selection::set_tag_under`).
    pub fn tag_under(&self, tree: &mut Tree) -> Option<u32> {
        self.names.hovered_agent(tree)
    }

    /// The game server the last join named
    /// (`GameJoin::server`; the shell sets it every frame).
    pub fn qol_server_host(&mut self, server: Option<[u8; 4]>) {
        self.hud.qol.server_host = server.map(eden_client::qol::server_info::ServerHost);
    }

    /// GWToolbox's Server Info widget
    /// (`eden_client::qol::server_info`): line 1 the game server's address,
    /// line 2 the region of the instance
    /// `here` (`eden_maps::maps_hud::MapsHud::party_search_here`); hidden while
    /// the switch is off or neither is known.
    pub fn qol_server_info(
        &mut self,
        tree: &mut Tree,
        here: Option<eden_client::qol::party_search::Here>,
    ) {
        use eden_client::qol::server_info::region_key;
        let on = self.qol_prefs().server_info;
        let key = here.filter(|_| on).and_then(|h| region_key(&h));
        // GWToolbox's "city, country" under the address.
        let location = self.qol_server_location(on);
        let address: Vec<String> = self
            .hud
            .qol
            .server_host
            .filter(|_| on)
            .map(eden_client::qol::server_info::ServerHost::line)
            .into_iter()
            .chain(location)
            .collect();
        if key.is_none() && address.is_empty() {
            if let Some(w) = self.hud.qol.server_info.take() {
                w.close(tree);
            }
            return;
        }
        let keys: Vec<StringKey> = key.into_iter().collect();
        self.hud
            .qol
            .server_info
            .get_or_insert_with(|| LineWidget::new(SERVER_INFO_RECT, "QolServerInfo"))
            .set_texts_then_keys(tree, &address, &keys);
    }

    /// The Server Info widget's address line, for the tests.
    #[cfg(test)]
    fn qol_server_info_texts(&self, tree: &mut Tree) -> Vec<String> {
        self.hud
            .qol
            .server_info
            .as_ref()
            .map_or_default(|w| w.texts(tree))
    }

    /// The Server Info widget's keys, for the tests.
    #[cfg(test)]
    fn qol_server_info_keys(&self, tree: &mut Tree) -> Vec<StringKey> {
        self.hud
            .qol
            .server_info
            .as_ref()
            .map_or_default(|w| w.keys(tree))
    }

    /// The name tags' Agent Appearance rules for `map` (mission id, 0 unknown)
    /// and `outpost`, compiled again when the rules file is saved or the map
    /// changes (the compass's file and seeded defaults); true when they or the
    /// `/marktarget` marks changed since the last frame (the tags are then
    /// re-sent).
    pub(in crate::world_ui) fn qol_tag_rules(&mut self, map: u32, outpost: bool) -> bool {
        let marks = eden_maps::maps_hud::dots::marks_generation();
        let marked = std::mem::replace(&mut self.hud.qol.marks_seen, marks) != marks;
        self.hud.qol.tag_rules.get(map, outpost).1 || marked
    }

    /// The name tag colour the rules give `key`'s agent
    /// (`ApplyNameTagColor`); `None` keeps the client's.
    pub(in crate::world_ui) fn qol_tag_colour(
        &self,
        key: &eden_client::qol::agent_appearance::MatchKey,
    ) -> Option<u32> {
        let rules = self.hud.qol.tag_rules.compiled()?;
        eden_client::qol::name_colours::tag_colour(&rules.matches(key))
    }

    /// A flash cause from the shell (zoning, a cinematic).
    pub fn qol_attention(&mut self, cause: Attention) {
        self.hud.qol.cause(cause);
    }

    /// `/resize`'s size for the shell's window (`eden_feeds::qol_window`).
    pub fn qol_resize(&mut self, size: (i32, i32)) {
        self.hud.qol.resize = Some(size);
    }

    /// Player `slot`'s name (the player table's, `89` /
    /// `90`), as `GW::PlayerMgr::GetPlayerName` gives it to `/hom`; `None`
    /// for the controlled character's slot when `slot` is `None`.
    pub fn qol_player_name(&self, slot: Option<u32>) -> Option<String> {
        let slot = slot.or_else(|| self.qol_me());
        self.hud
            .qol
            .name(slot)
            .filter(|n| !n.is_empty())
            .map(String::from_utf16_lossy)
    }

    /// The window's title and flash for the shell; the causes are taken.
    pub fn qol_window(&mut self) -> QolWindowInput {
        let prefs = self.qol_prefs();
        let name = self
            .hud
            .qol
            .name(self.qol_me())
            .map(sanitize_name)
            .filter(|n| !n.is_empty());
        let causes = std::mem::take(&mut self.hud.qol.causes);
        // `OnMapTravel`'s focus needs the instance's
        // kind; while loading, the zoning waits for it.
        let outpost = self.qol_outpost();
        let zoned = causes.contains(&Attention::Zoning) || self.hud.qol.zoning_focus;
        self.hud.qol.zoning_focus = zoned && outpost.is_none();
        let explorable = outpost == Some(false);
        let focus = causes
            .iter()
            .filter(|&&c| c != Attention::Zoning)
            .any(|&c| prefs.focus.focuses(c, explorable))
            || (zoned && outpost.is_some() && prefs.focus.focuses(Attention::Zoning, explorable));
        QolWindowInput {
            title_on: prefs.window_title,
            name,
            flash: causes.into_iter().any(|c| prefs.flash.flashes(c)),
            focus,
            resize: self.hud.qol.resize.take(),
        }
    }

    /// One chat line, composed in the last frame's language.
    fn qol_line(&mut self, line: &Line) {
        let language = self.hud.qol.language.unwrap_or(Language(0));
        // GWToolbox's lines go to `CHANNEL_GLOBAL`; its `Log::Warning` to
        // the warning colour.
        let channel = if *line == Line::LastToResign {
            CommType::Warning
        } else {
            CommType::Global
        };
        if let Some(units) = line.compose(language) {
            self.chat.system_line(channel.wire(), units);
        }
    }

    /// The friend and player lines and the name ping, with the friend table
    /// (`notices`: the table's broadcasts since the last frame, before the
    /// friends window takes them), into the chat.
    pub fn qol_friends(&mut self, table: &FriendTable, notices: &[FriendNotice]) {
        for line in self.qol_lines(table, notices) {
            self.qol_line(&line);
        }
    }

    /// [`Self::qol_friends`]'s lines, and its flash causes queued.
    fn qol_lines(&mut self, table: &FriendTable, notices: &[FriendNotice]) -> Vec<Line> {
        let prefs = self.qol_prefs();
        let mut out: Vec<Line> = Vec::new();
        // `FriendStatusCallback`: an entry changed status.
        for n in notices {
            if let FriendNotice::Updated { id, old_status, .. } = *n
                && let Some(now) = table.get(id)
                && let Some(line) = lines::friend_status(&prefs.lines, old_status, now)
            {
                out.push(line);
            }
        }
        let outpost = self.qol_outpost() == Some(true);
        let at = Instance {
            outpost,
            settled: self.hud.qol.settled() && self.party_host.controlled().is_some(),
        };
        let me = self.qol_me();
        let own = self.hud.qol.name(me).map(sanitize_name);
        let members = self.party_host.client_players();
        let (party, resign_log) = self.qol_resign_look(&members);
        for tap in self.chat.take_qol_taps() {
            match tap {
                QolTap::Ping(name) => {
                    if own.as_deref() == Some(name.as_slice()) {
                        self.hud.qol.cause(Attention::NamePing);
                    }
                }
                // `CheckAndWarnIfNotResigned`.
                QolTap::Resigned(name) => {
                    if resign_log
                        && self.hud.qol.resign.resigned(&name, &party)
                        && prefs.last_to_resign
                        && me.is_some_and(|me| self.hud.qol.resign.last_to_resign(me, &party))
                    {
                        out.push(Line::LastToResign);
                    }
                }
                QolTap::Player { slot, name } => {
                    let present = self.hud.qol.names.get(&slot) == Some(&name);
                    let friend = lines::online_friend(table.entries(), &name);
                    if let Some(line) =
                        lines::player_joined(&prefs.lines, at, &name, present, friend)
                    {
                        out.push(line);
                    }
                    self.hud.qol.names.insert(slot, name);
                }
                // The row's badges change.
                QolTap::Badges { slot, set, clear } => {
                    self.hud.qol.badges.update(slot, set, clear);
                }
                QolTap::Blank { slot } => {
                    // A blank row loses its badges too.
                    self.hud.qol.badges.blank(slot);
                    let name = self.hud.qol.names.remove(&slot);
                    let friend = name
                        .as_deref()
                        .and_then(|n| lines::online_friend(table.entries(), n));
                    if let Some(line) =
                        lines::player_left(&prefs.lines, outpost, name.as_deref(), friend)
                    {
                        out.push(line);
                    }
                }
            }
        }
        // `MessageOnPartyChange`.
        if let Some(me) = me {
            let players: Vec<u32> = members.iter().map(|m| m.player).collect();
            for (joined, player) in self.hud.qol.party.look(outpost, &players, me) {
                if let Some(line) = self
                    .hud
                    .qol
                    .name(Some(player))
                    .and_then(|name| lines::party_line(&prefs.lines, joined, name))
                {
                    out.push(line);
                }
            }
        }
        // `kTradeSessionStart`.
        let open = self.inventory_host.trade_open();
        self.hud.qol.trade(open);
        out
    }

    /// `ResignLogModule`: the party's players (`members`) as it reads them; a
    /// map load forgets the resigns, every look updates the states. Also
    /// whether the module is on: off, no states are kept and no line comes.
    fn qol_resign_look(
        &mut self,
        members: &[eden_client::party::Member],
    ) -> (Vec<PartyPlayer>, bool) {
        let party: Vec<PartyPlayer> = members
            .iter()
            .map(|m| PartyPlayer {
                player: m.player,
                connected: m.flags & eden_client::party::FLAG_LOW != 0,
                name: self
                    .hud
                    .qol
                    .name(Some(m.player))
                    .map_or_default(<[u16]>::to_vec),
            })
            .collect();
        let resign_log = {
            use eden_client::options::{EdenPref, PrefId};
            self.options
                .prefs()
                .on(PrefId::Eden(EdenPref::ResignLogModule))
        };
        if std::mem::take(&mut self.hud.qol.resign_reset) && resign_log {
            self.hud.qol.resign.map_loaded(&party);
        }
        if resign_log {
            self.hud.qol.resign.update(&party);
        }
        (party, resign_log)
    }

    /// `notify` is a click on the Health widget's line: the
    /// target it shows (agent, fraction, maximum), `Some(None)` with none.
    #[allow(
        clippy::option_option,
        reason = "not the widget's / no target / the target"
    )]
    pub(in crate::world_ui) fn qol_health_click(
        &self,
        notify: eden_ui::game::Notify,
    ) -> Option<Option<(u32, f32, u32)>> {
        let eden_ui::game::Notify::Activated(frame) = notify else {
            return None;
        };
        self.hud
            .qol
            .health
            .as_ref()
            .is_some_and(|w| w.has(frame))
            .then_some(self.hud.qol.health_target)
    }

    /// `click_to_print_health`: the Health widget's lines take
    /// clicks only while Ctrl (the Alert hold) is down with the switch on;
    /// `target` is kept for the click.
    fn qol_health_clickable(&mut self, tree: &mut Tree, target: Option<(u32, f32, u32)>) {
        self.hud.qol.health_target = target;
        let clickable = self.alert_held()
            && self.options.prefs().get(eden_client::options::PrefId::Eden(
                eden_client::options::EdenPref::HealthClickPrint,
            )) != 0;
        if let Some(w) = &self.hud.qol.health {
            w.set_clickable(tree, clickable);
        }
    }

    /// The widgets and the skill tips' descriptions, each frame. `target`:
    /// the selected agent with its health fraction and maximum (0 unknown).
    #[allow(
        clippy::too_many_lines,
        reason = "one frame of the widgets, widget by widget"
    )]
    pub(in crate::world_ui) fn qol_frame(
        &mut self,
        tree: &mut Tree,
        service: &StringService,
        view: Option<&TagView>,
        target: Option<(u32, f32, u32)>,
    ) {
        let language = service.language();
        self.hud.qol.language = Some(language);
        let prefs = self.qol_prefs();
        let outpost = self.qol_outpost();
        let in_outpost = outpost == Some(true);
        // `OnSetFrameSkillDescription`: Alt is the name filter's `0x89` hold.
        let names = self.filter.prefs().ally_names;
        let alt = (self.filter.game_flags() & game_flag::ALLY_NAMES != 0) != names;
        self.skills
            .set_hide_descriptions(prefs.hides_skill_description(outpost, alt));
        let header = |text: EdenText| resolve(text, None, language);
        // `HealthWidget::Draw`.
        let health = (prefs.health.drawn(in_outpost))
            .then_some(target)
            .flatten()
            .map(|(_, fraction, max)| {
                vec![
                    header(EdenText::QolHealthHeader),
                    widgets::health_percent(fraction),
                    widgets::health_points(fraction, max),
                ]
            });
        QolHost::show(
            &mut self.hud.qol.health,
            tree,
            health,
            HEALTH_RECT,
            "QolHealth",
        );
        self.qol_health_clickable(tree, target);
        // The thresholds' colour.
        self.qol_health_colour(tree, target);
        // `DistanceWidget::Draw`: from the observed agent (the controlled
        // one, else the offline set's player), not to itself.
        let me = self
            .party_host
            .controlled()
            .or_else(|| view.and_then(|v| v.own));
        let plane = |id: u32| {
            view.and_then(|v| v.agents.iter().find(|a| a.id == id))
                .map(|a| [a.position[0], a.position[1]])
        };
        let dist = prefs
            .distance
            .drawn(in_outpost)
            .then_some(())
            .and(target)
            .and_then(|(agent, ..)| {
                let me = me.filter(|&m| m != agent)?;
                Some(widgets::distance(plane(me)?, plane(agent)?))
            });
        let distance = dist.map(|d| {
            vec![
                header(EdenText::QolDistanceHeader),
                widgets::distance_percent(d),
                widgets::distance_units(d),
            ]
        });
        QolHost::show(
            &mut self.hud.qol.distance,
            tree,
            distance,
            DISTANCE_RECT,
            "QolDistance",
        );
        // The percent line in its range's colour.
        self.qol_distance_colour(tree, dist);
        // `ItemTooltipModule::OnGetItemDescription`: Alt as above.
        self.inventory_host
            .set_hide_item_descriptions(prefs.hides_item_description(outpost, alt));
        // `ItemTooltipModule`'s `show_salvage_info`.
        self.inventory_host
            .set_show_salvage_info(prefs.show_salvage_info);
        // `high_price_threshold`.
        self.inventory_host
            .set_high_price_threshold(self.options.pref(eden_client::options::PrefId::Eden(
                eden_client::options::EdenPref::HighPriceThreshold,
            )));
        // `ClockWidget::Draw`: the local time (`GetLocalTime`).
        let (utc, offset) = clock_source(self.hud.qol.clock_at);
        let clock = prefs.clock.shown.then(|| {
            let now = clock::time_of_day(clock::local_filetime(utc, offset));
            let words = [header(EdenText::QolClockAm), header(EdenText::QolClockPm)];
            clock::clock_text(now, prefs.clock, [words[0].as_str(), words[1].as_str()])
        });
        // GWToolbox's place, size and text size, kept.
        {
            use eden_client::options::{CLOCK_PLACE_PREFS, EdenPref, PrefId};
            let get = |p| self.options.pref(PrefId::Eden(p));
            let saved = CLOCK_PLACE_PREFS.map(get);
            let px = get(EdenPref::ClockWidgetTextSize);
            let unlocked = get(EdenPref::WidgetsUnlocked) != 0;
            let alpha = get(EdenPref::ToolboxAlpha);
            if let Some(place) = self.hud.qol.clock.frame(tree, clock.as_deref(), px, saved) {
                for (p, v) in CLOCK_PLACE_PREFS.into_iter().zip(place) {
                    self.options.set_pref(PrefId::Eden(p), v);
                }
            }
            // Every widget's place and the lock switch.
            // Shift held picks a snap frame on a drop.
            self.hud.qol.layout.gesture = self.held_mods.shift_held();
            self.hud.qol.place_widgets(tree, unlocked);
            // The widgets' snap rows.
            let mut writes = Vec::new();
            self.hud.qol.layout.sync_snap_rows(
                tree,
                |p| self.options.pref(p),
                |p, v| writes.push((p, v)),
            );
            // Their Position / Size rows and locks.
            self.hud.qol.layout.sync_layout_rows(
                tree,
                |p| self.options.pref(p),
                |p, v| writes.push((p, v)),
            );
            for (p, v) in writes {
                self.options.set_pref(p, v);
            }
            // GWToolbox's "Global Alpha".
            eden_ui::game::toolbox::set_alpha(tree, alpha);
            // Each window's titlebar, close box,
            // auto size and collapse sizes, with the Toolbox Settings block.
            self.toolbox_settings_frame(tree, language);
            // Position / Size rows.
            let mut writes = Vec::new();
            // First the snapped windows' places.
            eden_ui::game::toolbox::sync_snap(
                tree,
                &mut self.hud.qol.snap,
                |p| self.options.pref(p),
                |p, v| writes.push((p, v)),
            );
            for (p, v) in writes.drain(..) {
                self.options.set_pref(p, v);
            }
            eden_ui::game::toolbox::sync_geometry(
                tree,
                &mut self.hud.qol.geometry,
                |p| self.options.pref(p),
                |p, v| writes.push((p, v)),
            );
            for (p, v) in writes {
                self.options.set_pref(p, v);
            }
        }
        // `NotePadWindow`: its close box turns the switch off.
        let title = header(EdenText::QolNotepadTitle);
        if self.hud.qol.notepad_frame(tree, prefs.notepad, &title) {
            self.options.set_pref(
                eden_client::options::PrefId::Eden(eden_client::options::EdenPref::Notepad),
                0,
            );
        }
        // The window and map-change triggers.
        self.qol_hotkeys_frame(tree);
        // The text sizes, and GWToolbox's main window.
        self.qol_text_sizes(tree);
        self.qol_main_window(tree);
    }

    /// The name tags' title lines, each frame after the tags' messages
    /// (`eden_client::qol::name_title`): a player's displayed title while
    /// hovered in an outpost (the client's text data), else GWToolbox's
    /// lockpick count on a locked chest's tag that is not hovered.
    pub(in crate::world_ui) fn qol_titles(
        &mut self,
        tree: &mut Tree,
        sink: &mut dyn eden_client::chat::WireSink,
        view: Option<&TagView>,
    ) {
        use eden_client::qol::{lockpicks, name_title};
        let Some(view) = view else {
            return;
        };
        let prefs = self.qol_prefs();
        let outpost = self.qol_outpost() == Some(true);
        let controlled = self.party_host.controlled();
        let mut lockpick_count = None;
        for a in &view.agents {
            if self.names.frame(a.id).is_none() {
                continue;
            }
            let title =
                if name_title::shows_lockpicks(prefs.lockpick_line, a.name.as_ref(), a.hovered) {
                    let n = *lockpick_count.get_or_insert_with(|| {
                        lockpicks::count(self.inventory_host.bag_models(lockpicks::COUNTED_BAGS))
                    });
                    // GWToolbox leaves the colour as the message had it: none.
                    lockpicks::title(n).map(|t| (t, 0))
                } else {
                    let sex = match &a.kind {
                        Some(eden_client::agent_model::AgentKind::Player {
                            appearance, ..
                        }) => eden_client::ui_creation::appearance_sex(*appearance),
                        _ => 0,
                    };
                    self.party_host
                        .player_of(a.id)
                        .and_then(|p| u16::try_from(p).ok())
                        .and_then(|p| self.titles.player_title(p, sex))
                        .filter(|(tier, _)| {
                            name_title::shows_player_title(a.player, *tier, a.hovered, outpost)
                        })
                        // Never over one's own
                        // character, as in the client.
                        .filter(|_| Some(a.id) != controlled)
                        .map(|(_, text)| {
                            let consider = self.agent_types.get(&a.id).map_or(0, |t| t.consider);
                            (text, name_title::title_colour(consider))
                        })
                };
            // A hovered ground item's salvage, price,
            // Nicholas and account sections, a line each in its colour.
            let lines = if let Some(t) = title {
                vec![t]
            } else {
                let language = self.hud.qol.language.unwrap_or(Language(0));
                self.item_tag_title(a.id, a.hovered, language)
            };
            self.names.set_title_lines(tree, sink, a.id, lines);
            // The player's badges.
            let badges = self.qol_badges_of(a.id);
            self.names.set_badges(tree, a.id, badges);
            // The status word's bit 31 marker.
            let status = self.agent_types.get(&a.id).map_or(0, |t| t.ty.status);
            self.names.set_status(tree, a.id, status);
        }
    }

    /// Agent `agent`'s player row's badge word (none for an
    /// agent that is no player).
    pub(in crate::world_ui) fn qol_badges_of(
        &self,
        agent: u32,
    ) -> eden_client::qol::beta_modes::BetaModes {
        self.agent_player_id(agent)
            .and_then(|p| u16::try_from(p).ok())
            .map_or_default(|p| self.hud.qol.badges.get(p))
    }

    /// An agent's player id, read off the agent's current `32` model id
    /// (`MODEL_TAG_PLAYER | player`; an NPC has none), not `89`'s player →
    /// agent map, whose agent ids go stale when a later agent reuses them.
    fn agent_player_id(&self, agent: u32) -> Option<u32> {
        use eden_client::qol::special_npcs::TAG_MASK;
        use eden_client::target_bar::MODEL_TAG_PLAYER;
        let model = self.name_context.identities.get(&agent)?.model_id;
        (model & TAG_MASK == MODEL_TAG_PLAYER).then_some(model & !TAG_MASK)
    }

    /// GWToolbox's `IsMelandrusAccord` for the played
    /// character, `PriceSwitches::from_prefs`' second argument (the trader
    /// quotes' tooltip hookup, `pcons.rs` `gwtb_frame`).
    pub fn qol_melandrus_accord(&self) -> bool {
        self.party_host
            .controlled()
            .is_some_and(|a| self.qol_badges_of(a).melandrus_accord())
    }

    /// GWToolbox's Enemy Window and Bonds widget, each frame
    /// after the name tags (`sink` keeps the enemies' names; `view`: the
    /// drawn agents).
    pub(in crate::world_ui) fn qol_lists(
        &mut self,
        tree: &mut Tree,
        sink: &mut dyn WireSink,
        view: Option<&TagView>,
    ) {
        let prefs = self.qol_prefs();
        let outpost = self.qol_outpost() == Some(true);
        self.qol_enemy_window(tree, sink, view, &prefs, outpost);
        // GWToolbox's Duping window (`super::duping`).
        self.duping_frame(tree, view);
        // GWToolbox's Materials window, quotes (`super::materials`).
        self.materials_frame(tree);
        // The AoE tracker's packets with this frame's agents.
        self.aoe_frame(view);
        self.qol_bonds(tree, &prefs, outpost);
        // Skill history: beside the party window, as the Bonds widget.
        self.skill_history_frame(tree, outpost);
        self.qol_corpses(tree, view, &prefs, outpost);
        // The Drop Tracker (`super::drop_tracker`).
        self.qol_drop_log(tree, sink, &prefs);
        // The Builds windows (`super::builds`).
        self.qol_builds(tree);
        // The party window's pets and allies
        // (`super::allies`).
        self.qol_allies(tree);
        // The Observer Module and its Observer Parties
        // window (`super::qol_observer`).
        self.qol_observer(tree);
        // The Agent Appearance window.
        self.qol_appearance(tree);
        // The weather settings window.
        self.weather_editor(tree);
        // The Day and Night window.
        self.day_night_window(tree);
        // The corpses widget's text size.
        self.qol_text_sizes(tree);
    }

    /// Outside outposts, the
    /// unused corpses in range a skill can exploit, while the bar holds such
    /// a skill (or always, with that switch off).
    fn qol_corpses(
        &mut self,
        tree: &mut Tree,
        view: Option<&TagView>,
        prefs: &QolPrefs,
        outpost: bool,
    ) {
        use eden_client::qol::corpses;
        let skills = self.skill_host.data();
        let me = self
            .party_host
            .controlled()
            .or_else(|| view.and_then(|v| v.own));
        let has_skill = self.party_host.controlled().is_some_and(|m| {
            corpses::has_exploiting_skill(self.skill_host.bar_skill_ids(m).into_iter().filter_map(
                |s| {
                    skills
                        .as_ref()
                        .and_then(|d| d.get(eden_client::skill::SkillId(s)))
                        .map(|r| r.flags.0)
                },
            ))
        });
        let at = me.and_then(|m| {
            view.and_then(|v| v.agents.iter().find(|a| a.id == m))
                .map(|a| [a.position[0], a.position[1]])
        });
        let line = prefs
            .corpses
            .drawn(outpost, has_skill)
            .then_some(())
            .and(at.zip(view))
            .map(|(at, view)| {
                let bodies = view.agents.iter().map(|a| {
                    let [dx, dy] = [a.position[0] - at[0], a.position[1] - at[1]];
                    corpses::Body {
                        player: a.player,
                        status: self.party_host.stats().get(a.id).map_or(0, |h| h.status),
                        class_flags: self
                            .name_context
                            .identities
                            .get(&a.id)
                            .map_or(0, |i| i.class_flags),
                        distance_sq: dx * dx + dy * dy,
                    }
                });
                let n = corpses::count(bodies, prefs.corpses.range);
                let language = self.hud.qol.language.unwrap_or(Language::ENGLISH);
                let text = if n == 1 {
                    EdenText::QolCorpseOne
                } else {
                    EdenText::QolCorpseMany
                };
                vec![resolve(text, Some(n), language)]
            });
        QolHost::show(
            &mut self.hud.qol.corpses,
            tree,
            line,
            eden_ui::game::line_widget::CORPSES_RECT,
            "QolCorpses",
        );
    }

    /// `EnemyWindow::Draw`: shown by its switch (its close box turns it
    /// off); the living enemies near the observed agent, nearest first.
    #[allow(
        clippy::too_many_lines,
        reason = "`Draw` and `DrawEnemies` in one pass"
    )]
    fn qol_enemy_window(
        &mut self,
        tree: &mut Tree,
        sink: &mut dyn WireSink,
        view: Option<&TagView>,
        prefs: &QolPrefs,
        outpost: bool,
    ) {
        use eden_client::agent_stats::STATUS_DEAD;
        use eden_client::agent_text::filter::Relation;
        let p = prefs.enemies;
        if !p.shown {
            if let Some(w) = self.hud.qol.enemies.window.take() {
                w.close(tree);
            }
            self.hud.qol.enemies.release_except(sink, &[]);
            return;
        }
        let language = self.hud.qol.language.unwrap_or(Language::ENGLISH);
        if self.hud.qol.enemies.window.is_none() {
            let title = resolve(EdenText::OptionsEnemyWindow, None, language);
            self.hud.qol.enemies.window =
                Some(ListWindow::open_enemies(tree, &title, "QolEnemies"));
        }
        // `GetObservingAgent()`: the controlled agent, else the offline
        // set's player.
        let me = self
            .party_host
            .controlled()
            .or_else(|| view.and_then(|v| v.own));
        let plane = |id: u32| {
            view.and_then(|v| v.agents.iter().find(|a| a.id == id))
                .map(|a| [a.position[0], a.position[1]])
        };
        let seen: Option<Vec<enemies::Seen>> = me.and_then(plane).zip(view).map(|(at, view)| {
            view.agents
                .iter()
                .map(|a| {
                    let health = self
                        .party_host
                        .stats()
                        .get(a.id)
                        .copied()
                        .unwrap_or_default();
                    let [dx, dy] = [a.position[0] - at[0], a.position[1] - at[1]];
                    enemies::Seen {
                        agent: a.id,
                        enemy: self.agent_types.get(&a.id).and_then(|t| t.ty.relation)
                            == Some(Relation::Enemy),
                        alive: health.status & STATUS_DEAD == 0,
                        hp: health.fraction(),
                        casting: self.hud.casts.current(a.id).map(|s| s.0),
                        distance_sq: dx * dx + dy * dy,
                    }
                })
                .collect()
        });
        let now = self.hud.qol.enemies.now_ms();
        self.hud.qol.enemies.tracker.update(
            now,
            outpost,
            seen.as_deref(),
            prefs.enemies.hp_threshold(),
        );
        let skills = self.skill_host.data();
        let tracked: Vec<enemies::Tracked> = self
            .hud
            .qol
            .enemies
            .tracker
            .rows(p.range)
            .copied()
            .collect();
        let mut rows = Vec::new();
        let mut shown = Vec::new();
        for e in &tracked {
            let agent = view.and_then(|v| v.agents.iter().find(|a| a.id == e.agent));
            // `if (agent_name_str.empty()) continue;`
            let Some(name) = agent
                .and_then(|a| a.name.as_ref())
                .or_else(|| self.name_context.names.get(&e.agent))
            else {
                continue;
            };
            let handle = self.hud.qol.enemies.name(sink, e.agent, name);
            shown.push(e.agent);
            let health = self
                .party_host
                .stats()
                .get(e.agent)
                .copied()
                .unwrap_or_default();
            let (level, skill) = enemies::name_line(&p, e, now);
            let mut text = Vec::new();
            if level {
                let lvl = resolve(EdenText::QolEnemyLevel, Some(health.level), language);
                text.push(Piece::Plain(format!("{lvl} ")));
            }
            text.push(Piece::Key(StringKey::Wire(handle)));
            if let Some(name_id) = skill.and_then(|s| {
                skills
                    .as_ref()
                    .and_then(|d| d.get(eden_client::skill::SkillId(s)))
                    .map(|r| r.name_id)
            }) {
                text.push(Piece::Plain(" - ".to_owned()));
                text.push(Piece::Key(StringKey::Id(name_id)));
            }
            // The pips as the client's regen arrows.
            let pips = enemies::regen_pips(health.max, health.rate).unwrap_or(0);
            rows.push(ListRow {
                agent: Some(e.agent),
                selected: agent.is_some_and(|a| a.selected),
                bar: None,
                // The client's native bar, its
                // skin by the status word as the party bar's.
                health: Some(eden_ui::game::party::bar::BarFill::Stat {
                    fraction: health.fraction(),
                    status: health.status,
                    combo: 0,
                }),
                text,
                colour: enemies::NAME_COLOUR,
                pips,
                columns: [String::new(), enemies::since_text(e, now)],
            });
        }
        self.hud.qol.enemies.release_except(sink, &shown);
        let closed = self.hud.qol.enemies.window.as_mut().is_some_and(|w| {
            w.set(tree, rows);
            w.take_closed(tree)
        });
        if closed {
            self.options.set_pref(
                eden_client::options::PrefId::Eden(eden_client::options::EdenPref::EnemyWindow),
                0,
            );
        }
    }

    /// `BondsWidget::Draw`: beside the party window's bars, the player's
    /// bonds on each member; a click on one drops it (`CtoS 41`, the
    /// upkeep's drop) while `click_to_drop` is on.
    fn qol_bonds(&mut self, tree: &mut Tree, prefs: &QolPrefs, outpost: bool) {
        use eden_client::inventory::ItemOrder;
        let b = prefs.bonds;
        let me = self.party_host.controlled();
        let skills = self.skill_host.data();
        let weapon_spell = |skill: u32| {
            skills
                .as_ref()
                .and_then(|d| d.get(eden_client::skill::SkillId(skill)))
                .is_some_and(|r| r.skill_type == eden_client::skill::SkillType::WEAPON_SPELL)
        };
        let columns = me.map_or_default(|m| {
            bonds::columns(&self.skill_host.bar_skill_ids(m), &b, weapon_spell)
        });
        let bars = self.party_host.bar_rects(tree);
        // `if (bond_list.empty()) return;` and the party window's bars.
        if !b.drawn(outpost) || columns.is_empty() || bars.is_empty() {
            if let Some(g) = self.hud.qol.bonds.take() {
                g.close(tree);
            }
            return;
        }
        let Some(me) = me else {
            return;
        };
        let buffs = self.effect_host.buffs_of(me);
        let hd_ui = self.options.prefs().flag(eden_client::options::flag::HD_UI);
        let icon = |skill: u32| {
            let id = eden_client::skill::SkillId(skill);
            let data = skills.as_ref();
            let elite = data
                .and_then(|d| d.get(id))
                .is_some_and(|r| r.flags.has(eden_client::skill::SkillFlags::ELITE));
            (
                data.and_then(|d| d.icon_file_id(id, hd_ui, false)),
                u32::from(elite),
            )
        };
        let (mut grid_view, cells) = bonds_view(b, &bars, &columns, &buffs, icon);
        // The player's and heroes' effects in their columns,
        // overlaid when cast below the current attribute level.
        let members: Vec<bonds::Member> = bars
            .iter()
            .map(|&(agent, _)| bonds::Member { agent, ally: false })
            .collect();
        let mut agents = vec![me];
        agents.extend(self.party_host.my_heroes());
        let effects: Vec<bonds::PartyEffect> = agents
            .iter()
            .flat_map(|&a| self.effect_host.effects_on(a))
            .collect();
        // GWToolbox's `duration0 == 0x20000` skip: here, a skill the player
        // maintains on that agent (assumed; it is drawn as a bond already).
        let maintained =
            |agent: u32, skill: u32| buffs.iter().any(|x| x.target == agent && x.skill == skill);
        let skills_host = &self.skills;
        let current = |agent: u32, skill: u32| {
            let attribute = skills
                .as_ref()?
                .get(eden_client::skill::SkillId(skill))?
                .attribute;
            skills_host
                .attribute_level(agent, attribute)
                .and_then(|l| i32::try_from(l).ok())
        };
        let overlay = eden_client::qol::colour::rgba(b.low_attribute);
        for (c, low) in bonds::effect_cells((&columns, &members), &effects, maintained, current) {
            let (icon, border_cell) = icon(c.skill);
            grid_view.icons.push(BondIcon {
                row: c.row,
                column: c.column,
                icon,
                border_cell,
                overlay: low.then_some(overlay),
            });
        }
        let grid = self
            .hud
            .qol
            .bonds
            .get_or_insert_with(|| BondsGrid::open(tree));
        grid.set(tree, grid_view, b.clickable());
        let pressed = grid.take_pressed(tree);
        match bond_press(b, (&columns, &members), (&cells, &buffs), pressed) {
            bonds::Press::None => {}
            bonds::Press::Drop(ids) => {
                for buff_id in ids {
                    tracing::info!(buff = buff_id, "bonds widget drop (CtoS 41) sent");
                    self.requests
                        .push(eden_feeds::world_request::WorldRequest::Item(
                            ItemOrder::CancelBuff { buff_id },
                        ));
                }
            }
            bonds::Press::Cast { skill, target } => self.bond_cast(tree, me, skill, target),
        }
    }

    /// `UseBuff` (`BondsWidget.cpp` 98–126): in an explorable area, not
    /// observing, the bond's first bar slot cast at `target` when it is
    /// recharged, through the bar's own cast (the skill-use order).
    fn bond_cast(&mut self, tree: &mut Tree, me: u32, skill: u32, target: u32) {
        use eden_client::qol::use_skill::BarSlot;
        if self.name_context.map != Some(MissionMap::Explorable) || self.observer() {
            return;
        }
        let bar = self.skill_host.bar_skill_ids(me);
        let Some(hot_key) = bonds::cast_slot(&bar, skill).and_then(|s| u8::try_from(s).ok()) else {
            return;
        };
        let ready = matches!(
            self.skill_host.use_skill_slot(hot_key),
            Some(BarSlot::Known(f)) if f.recharge_ms == 0
        );
        if !ready {
            return;
        }
        if let Some(command) = self.skill_host.use_skill_cast(tree, hot_key, Some(target)) {
            tracing::info!(skill, target, "bonds widget cast (the skill-use order)");
            self.push_skill(command);
        }
    }

    /// The widgets' texts (health, distance), for the tests.
    #[cfg(test)]
    fn qol_widget_texts(&self, tree: &mut Tree) -> [Vec<String>; 2] {
        self.hud.qol.widget_texts(tree)
    }

    /// The clock's text, for the tests.
    #[cfg(test)]
    fn qol_clock_text(&self, tree: &mut Tree) -> Vec<String> {
        self.hud.qol.clock.texts(tree)
    }
}

// The widgets' text sizes; GWToolbox's main window.
mod badge_shot;
mod notepad_widget;
mod transmo;
pub(super) use badge_shot::BadgeShot;
use notepad_widget::Notepad;
use transmo::TransmoAdd;
pub(in crate::world_ui) use transmo::arg_line;

pub(super) mod main_window;
// `/tb reset`.
mod reset;
pub(super) mod text_size;
// GWToolbox's colours.
pub(super) mod colours;

#[cfg(test)]
mod tests;
