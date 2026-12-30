//! The skill feed: the game link's skill messages into `eden-client`'s
//! `HotKeyState` and the controlled agent's HUD skillbar
//! (`eden_ui::game::skillbar`).
//!
//! As the chat and party feeds do: [`SkillInbox`] carries the link's
//! [`SkillMessage`]s from the session worker to the UI thread; [`event`]
//! copies one into an [`eden_client::skillbar::SkillbarEvent`] field for
//! field; [`SkillHost`] keeps the state,
//! opens the bar for the controlled agent (`409 MapData`'s, from the party
//! feed) and syncs it with the broadcasts each apply raised, and runs the
//! sweeps on frame time.
//!
//! Eden's: the skill table is the game executable beside `EDEN_GAME_DAT` (as the shot's
//! real page); without it the bar shows no skill rows.
//!
//! **The map** is the join's instance type ([`SkillHost::set_mission_map`];
//! explorable before a join, the offline viewer's and the shots'). It picks the
//! HUD bar's look (an outpost adds the skill picker; the bar is rebuilt when it
//! changes) and every gate below. A slot press runs the slot's use
//! (`eden_client::skillbar::press`): **in an outpost a press opens or closes
//! the Skills window for the slot's agent** and sends nothing — Ctrl held sends
//! the alert `CtoS 35 {9, agent}` instead; **in an explorable area it casts**
//! through `eden_client::skillbar::order::activate` (`CtoS 70`/`39`). A
//! `UseSkill1..8` key goes straight to the skill-use order, whose map gate
//! sends nothing in an outpost. A cast sent from an outpost gets the connection
//! dropped.
//!
//! The bar is a drop target for the Skills window's drags (`crate::skills_feed`
//! owns the drag): [`SkillHost::slot_at`], [`SkillHost::set_drop_target`], and
//! [`SkillHost::mirror`] writes the window's bar edits into the HUD state as the
//! client writes them before the server's answer. While a Skills window is open
//! the picker slots darken (`SkillHost::set_window_open`).
//!
//! Not yet: the slot tips, the stipulation inputs (selection, weapon), the
//! facts listed at [`SkillHost::use_slot`], a HUD slot drag (the client drags a
//! filled slot only on a map value other than 0 and 1).
//!
//! **OURS**: GWToolbox's recharge countdown, border and duration paint on
//! the bar ([`SkillHost::set_overlay`], `eden_ui::game::widgets::countdown`), switched
//! on the Eden: Interface tab.
//!
//! Eden-original; the overlay's rules are GWToolbox's
//! (`eden_ui::game::widgets::countdown`).

use std::time::Instant;

pub use eden_base::game_tables::exe_table;
use eden_base::game_tables::exe_table_ready;
#[cfg(test)]
use eden_base::game_tables::table_from;
use eden_client::keybinds::{KeyAction, KeyBinds, USE_SKILL_FIRST};
use eden_client::options::TimerPrefs;
use eden_client::skill::SkillData;
use eden_client::skill::SkillType;
use eden_client::skillbar::order::{
    OrderContext, Selection, TargetFacts, activate, check_target_type,
};
use eden_client::skillbar::press::{ALERT_SKILL_SLOT, BarKind, Press, PressInput, slot_press};
use eden_client::skillbar::state::ApplyContext;
use eden_client::skillbar::view::{MissionFacts, StipulationInputs, skill_is_accessible};
use eden_client::skillbar::{
    HOT_KEYS, HotKeyState, MapKind, SkillId, SkillRow, SkillRows, SkillbarCommand, SkillbarEvent,
    UiEvent,
};
use eden_client::skillbar::{edit, keys};
use eden_client::world::AgentId;
use eden_link::game::SkillMessage;
use eden_ui::game::mobile_hud::thumbs::ClusterForm;
use eden_ui::game::skillbar::layout::SLOTS;
use eden_ui::game::skillbar::slot::SlotOverlay;
use eden_ui::game::skillbar::{BarSync, SkillBarUi, hud_default_rect};
use eden_ui::game::weapon_bar::SlotView;
use eden_ui::game::widgets::countdown::ms_of;
use eden_ui::game::{Notify, Tree};

/// The inbox's bound: the link's own.
const MAX_INBOX: usize = eden_link::game::MAX_QUEUED_SKILL_EVENTS;

/// The bounded queue between the session worker and the UI thread.
pub type SkillInbox = eden_base::inbox::Inbox<SkillMessage, MAX_INBOX>;

/// One link skill message as the bar's input; `None` for the two bitmaps
/// (the skills window's) and any message this build of the link adds.
#[allow(clippy::too_many_lines, reason = "one arm per skill message")]
pub fn event(message: &SkillMessage) -> Option<SkillbarEvent> {
    let a = AgentId;
    let s = |id: eden_link::game::SkillId| SkillId(id.0);
    Some(match message {
        SkillMessage::HotKey {
            agent,
            hot_key,
            key,
        } => SkillbarEvent::HotKey {
            agent: a(agent.0),
            hot_key: u32::from(*hot_key),
            skill: s(key.skill),
            copy: key.copy,
        },
        SkillMessage::HotKeys(bar) => SkillbarEvent::HotKeys {
            agent: a(bar.agent.0),
            count: u32::from(bar.skill_len).min(u32::try_from(HOT_KEYS).unwrap_or(u32::MAX)),
            skills: bar.skills.map(SkillId),
            copies: bar.copies,
            flag: u32::from(bar.flag),
        },
        SkillMessage::AdrenalineBoost { agent, amount } => SkillbarEvent::AdrenalineBoost {
            agent: a(agent.0),
            amount: *amount,
        },
        SkillMessage::AdrenalineClear { agent } => {
            SkillbarEvent::AdrenalineClear { agent: a(agent.0) }
        }
        SkillMessage::AdrenalineSet { agent, key, value } => SkillbarEvent::AdrenalineSet {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
            value: *value,
        },
        SkillMessage::AdrenalineSpend { agent, key } => SkillbarEvent::AdrenalineSpend {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
        },
        SkillMessage::OrderCancel { agent, key } => SkillbarEvent::OrderCancel {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
        },
        SkillMessage::OrderComplete { agent, key } => SkillbarEvent::OrderComplete {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
        },
        SkillMessage::OrderIssue { agent, key } => SkillbarEvent::OrderIssue {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
        },
        SkillMessage::Recharge {
            agent,
            key,
            seconds,
        } => SkillbarEvent::Recharge {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
            seconds: *seconds,
        },
        SkillMessage::RechargeComplete { agent, key } => SkillbarEvent::RechargeComplete {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
        },
        SkillMessage::RechargePerm { agent, key } => SkillbarEvent::RechargePerm {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
        },
        SkillMessage::RechargeSet {
            agent,
            key,
            total_seconds,
            remaining_seconds,
        } => SkillbarEvent::RechargeSet {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
            total_seconds: *total_seconds,
            remaining_seconds: *remaining_seconds,
        },
        SkillMessage::ClientFlags { flags } => SkillbarEvent::ClientFlags { flags: *flags },
        SkillMessage::Combo {
            caster,
            target,
            state,
        } => SkillbarEvent::Combo {
            caster: a(caster.0),
            target: a(target.0),
            state: *state,
        },
        SkillMessage::DisableAi {
            agent,
            hot_key,
            disabled,
        } => SkillbarEvent::DisableAi {
            agent: a(agent.0),
            hot_key: u32::from(*hot_key),
            disabled: u32::from(*disabled),
        },
        SkillMessage::DisableAiBits { agent, bits } => SkillbarEvent::DisableAiBits {
            agent: a(agent.0),
            bits: u32::from(*bits),
        },
        SkillMessage::Prioritize { agent, key } => SkillbarEvent::Prioritize {
            agent: a(agent.0),
            skill: s(key.skill),
            copy: key.copy,
        },
        SkillMessage::Unprioritize { agent } => SkillbarEvent::Unprioritize { agent: a(agent.0) },
        _ => return None,
    })
}

/// [`warm_exe_table`]'s thread was started.
static WARMING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// `EDEN_FRAME_TIMING` set (a file or `1`): the table's two timing lines,
/// once per process and once per world UI.
fn timing_reported() -> bool {
    std::env::var_os(eden_base::frame_timing::FRAME_TIMING_ENV).is_some()
}

/// Starts reading [`exe_table`] on a thread of its own, once per process,
/// beside the map load: no load waits for it, and a shot that never opens
/// the world UI does not either. Without a thread the frame reads it.
pub fn warm_exe_table() {
    use std::sync::atomic::Ordering;
    if WARMING.swap(true, Ordering::Relaxed) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("skill-table".into())
        .spawn(|| {
            let began = Instant::now();
            let read = exe_table().is_some();
            if timing_reported() {
                eden_base::report(&format_args!(
                    "skill table: read {read} in {:.1} ms (warm thread)",
                    began.elapsed().as_secs_f64() * 1000.0
                ));
            }
        });
    if let Err(error) = spawned {
        WARMING.store(false, Ordering::Relaxed);
        eden_base::report(&format_args!(
            "skill table: no warm thread ({error}); the world UI's first frame reads it"
        ));
    }
}

/// What a world UI's first take of [`exe_table`] cost its frame.
fn frame_take() -> Option<SkillData> {
    let ready = exe_table_ready();
    let warming = WARMING.load(std::sync::atomic::Ordering::Relaxed);
    let began = Instant::now();
    let table = exe_table();
    if timing_reported() {
        let how = match (ready, warming) {
            (true, _) => "ready",
            (false, true) => "waited for the warm thread",
            (false, false) => "read on the frame",
        };
        eden_base::report(&format_args!(
            "skill table: the world UI's frame took it in {:.1} ms ({how})",
            began.elapsed().as_secs_f64() * 1000.0
        ));
    }
    table
}

/// The bar's skill table: the exe's, or none.
#[derive(Debug)]
enum Rows {
    Exe(Box<SkillData>),
    None,
}

impl SkillRows for Rows {
    fn row(&self, skill: SkillId) -> Option<SkillRow> {
        match self {
            Self::Exe(data) => data.row(skill),
            Self::None => None,
        }
    }

    fn icon_file(&self, skill: SkillId, hd_ui: bool, tame_content: bool) -> Option<u32> {
        match self {
            Self::Exe(data) => data.icon_file(skill, hd_ui, tame_content),
            Self::None => None,
        }
    }
}

/// The instance type before a join names one (module docs).
const OFFLINE_MAP: MapKind = MapKind::Explorable;

/// What a press on a HUD or hero bar slot asks of the world UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarPress {
    /// Nothing to send (refused, an empty slot, a drag of nothing).
    Nothing,
    /// A command to send.
    Send(SkillbarCommand),
    /// The Skills window opens for `agent`, or closes.
    ToggleSkillsWindow(u32),
}

/// Ctrl + press on a slot in an outpost: the skill slot's alert for `agent`.
const fn alert_slot(agent: AgentId) -> BarPress {
    BarPress::Send(SkillbarCommand::AlertSimple {
        alert: ALERT_SKILL_SLOT,
        agent,
    })
}

/// The state, the table and the controlled agent's bar.
#[derive(Debug)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "independent display flags of one bar"
)]
pub struct SkillHost {
    state: HotKeyState,
    rows: Option<Rows>,
    controlled: Option<AgentId>,
    bar: Option<SkillBarUi>,
    /// The mobile interface's action cluster, which takes the bar's place.
    cluster: Option<ClusterForm>,
    /// The instance type, the join's; `None` before one ([`OFFLINE_MAP`]).
    mission_map: Option<u32>,
    /// A Skills window is open: the picker slots darken.
    window_open: bool,
    /// Pref `HdUi` ("Enable HD Skill Icons"): the bars draw a skill's HD icon
    /// file where it has one.
    hd_ui: bool,
    /// The HUD slots' key badges ([`SkillHost::set_key_badges`]).
    key_badges: [Option<u32>; 8],
    /// The millisecond clock's origin.
    epoch: Instant,
    /// The last [`SkillHost::advance`].
    last_tick: Instant,
    /// The broadcasts not yet synced to a bar.
    events: Vec<UiEvent>,
    /// The broadcasts the HUD bar took that the hero panels' bars have not
    /// ([`SkillHost::sync_bars`]).
    others: Vec<UiEvent>,
    /// The hero panels' bars' last sweep step.
    others_tick: Instant,
    /// The alert-allowed test for the next press or key ([`SkillHost::set_alert`]).
    alert: bool,
    /// The suppress-actions key is held ([`SkillHost::set_suppress`]).
    suppress: bool,
    /// What the map allows ([`SkillHost::set_place`]).
    place: MissionFacts,
    /// The last cast removed the client control (taken by
    /// [`SkillHost::take_stop_client_control`]).
    stop_client_control: bool,
}

impl Default for SkillHost {
    fn default() -> Self {
        Self {
            state: HotKeyState::new(),
            rows: None,
            controlled: None,
            bar: None,
            cluster: None,
            mission_map: None,
            window_open: false,
            hd_ui: false,
            key_badges: [None; 8],
            epoch: Instant::now(),
            last_tick: Instant::now(),
            events: Vec::new(),
            others: Vec::new(),
            others_tick: Instant::now(),
            alert: false,
            suppress: false,
            place: MissionFacts::default(),
            stop_client_control: false,
        }
    }
}

impl SkillHost {
    /// The HUD slot under the pointer that shows a tip, with the slot frame
    /// and the bar's tip placement (the slot holds a skill, and the bar or the
    /// player's preference allows the tip).
    pub fn hovered_tip(
        &self,
        tree: &Tree,
        no_skillbar_tips: bool,
    ) -> Option<(
        SkillId,
        eden_ui::game::FrameId,
        eden_ui::game::widgets::tooltip::TipPlacement,
    )> {
        let bar = self.bar.as_ref()?;
        let slot = bar.hovered_slot(tree)?;
        let skill = self.state.bar(bar.agent)?.slot(usize::from(slot))?.skill;
        let frame = *bar.slots.get(usize::from(slot))?;
        bar.shows_tip(!skill.is_none(), no_skillbar_tips)
            .then(|| (skill, frame, bar.tip_placement()))
    }

    /// The skill bar's tip placement, which every skill row's tip (the Skill
    /// List, the capture and tome dialogs) takes too; the default placement
    /// without a bar.
    pub fn tip_placement(&self) -> eden_ui::game::widgets::tooltip::TipPlacement {
        self.bar.as_ref().map_or_else(
            Default::default,
            eden_ui::game::skillbar::SkillBarUi::tip_placement,
        )
    }

    /// Milliseconds since the host began (the millisecond clock's stand-in).
    fn now_ms(&self) -> u32 {
        u32::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u32::MAX)
    }

    /// OURS: `agent`'s bar and the clock its recharges are on, for a Python
    /// script.
    pub fn script_bar(&self, agent: u32) -> Option<(&eden_client::skillbar::HotKeyBar, u32)> {
        Some((self.state.bar(AgentId(agent))?, self.now_ms()))
    }

    /// The table ([`exe_table`]: warmed by the map load, else read here;
    /// [`frame_take`] times it).
    fn rows(&mut self) {
        if self.rows.is_none() {
            self.rows = Some(frame_take().map_or(Rows::None, |data| Rows::Exe(Box::new(data))));
        }
    }

    /// The exe's skill table itself, if it read (the upkeep monitor's).
    pub fn data(&mut self) -> Option<SkillData> {
        self.rows();
        match self.rows.as_ref() {
            Some(Rows::Exe(data)) => Some((**data).clone()),
            _ => None,
        }
    }

    /// A test's skill table in place of the exe's.
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_data(&mut self, data: SkillData) {
        self.rows = Some(Rows::Exe(Box::new(data)));
    }

    /// The dagger combo state the player holds on `target`
    /// (the combo state, from `92 ComboState`), for the target bar's
    /// dot; 0 for none, or a state past a byte.
    pub fn combo_state(&self, target: u32) -> u8 {
        u8::try_from(self.state.combo_state(AgentId(target))).unwrap_or(0)
    }

    /// The skill table, for the effect monitor (`crate::effect_feed`).
    pub fn table(&mut self) -> &dyn SkillRows {
        self.rows();
        self.rows.get_or_insert(Rows::None)
    }

    /// The controlled agent changed (`409 MapData`): the bar follows it.
    pub fn set_controlled(&mut self, tree: &mut Tree, agent: Option<u32>) {
        let agent = agent.map(AgentId);
        if agent == self.controlled {
            return;
        }
        self.controlled = agent;
        if let Some(bar) = self.bar.take() {
            bar.close(tree);
        }
        self.sync(tree);
    }

    /// Another instance: leaving a game server drops every bar with its
    /// recharges and combos, and the bar opens again on the new `218`.
    pub fn instance_changed(&mut self, tree: &mut Tree) {
        self.state = HotKeyState::new();
        self.events.clear();
        self.others.clear();
        if let Some(bar) = self.bar.take() {
            bar.close(tree);
        }
    }

    /// The mobile interface is on for this world: the bar's slots stand in
    /// the action cluster `form` from now on.
    pub fn set_cluster(&mut self, tree: &mut Tree, form: ClusterForm) {
        self.cluster = Some(form);
        if let Some(bar) = self.bar.take() {
            bar.close(tree);
        }
        self.sync(tree);
    }

    /// The weapon set the action cluster's action button shows.
    pub fn set_action_weapon(&self, tree: &mut Tree, slot: SlotView) {
        if let Some(cluster) = self.bar.as_ref().and_then(SkillBarUi::cluster) {
            cluster.set_weapon(tree, slot);
        }
    }

    /// Takes the messages into the state and syncs the bar.
    #[allow(clippy::needless_pass_by_value, reason = "the frame's drained batch")]
    pub fn pump(&mut self, tree: &mut Tree, messages: Vec<SkillMessage>) {
        if messages.is_empty() {
            return;
        }
        let ctx = ApplyContext {
            now_ms: self.now_ms(),
            player_agent: self.controlled,
            controlled: self.controlled,
            defer_latch: false,
        };
        let mut events = std::mem::take(&mut self.events);
        self.rows();
        let table = self.rows.take().unwrap_or(Rows::None);
        for e in messages.iter().filter_map(event) {
            id_log::message(&self.state, &e);
            // A malformed message changes nothing (the state refuses it).
            let _ = self.state.apply(e, &ctx, &table, &mut events);
        }
        self.rows = Some(table);
        self.events = events;
        self.sync(tree);
    }

    /// `214`'s bar half on the controlled agent's bar
    /// (`HotKeyState::on_skill_capture_complete`), synced.
    pub fn capture_complete(&mut self, tree: &mut Tree, (target, source, copy): (u32, u32, u32)) {
        let Some(agent) = self.controlled else {
            return;
        };
        let mut events = std::mem::take(&mut self.events);
        self.state.on_skill_capture_complete(
            agent,
            (SkillId(target), SkillId(source), copy),
            &mut events,
        );
        self.events = events;
        self.sync(tree);
    }

    /// Opens the bar once the controlled agent has one, then syncs it with
    /// the broadcasts since the last sync.
    fn sync(&mut self, tree: &mut Tree) {
        // With no controlled bar (an observer) the broadcasts have no reader:
        // they are dropped, not kept until a bar opens (they would grow for
        // the whole observed match and arrive in one burst).
        let Some(agent) = self.controlled else {
            self.events.clear();
            return;
        };
        if self.state.bar(agent).is_none() {
            self.events.clear();
            return;
        }
        let map = self.map();
        // The client builds the bar for the map it opens on: a new instance type
        // is a new bar (its style and mode edge).
        if self.bar.as_ref().is_some_and(|b| b.map() != map)
            && let Some(bar) = self.bar.take()
        {
            bar.close(tree);
        }
        if self.bar.is_none() {
            use eden_ui::game::layout::{FramePosition, frame_flags};
            let screen = tree.scale().screen;
            let root = tree.root();
            let rect = hud_default_rect(screen);
            let bar = match self.cluster.clone() {
                Some(form) => SkillBarUi::open_cluster(tree, rect, map, agent, form),
                None => SkillBarUi::open(tree, root, rect, BarKind::Hud, map, agent),
            };
            // The bar keeps the bottom, centred across, when the window
            // resizes.
            let size = tree.content_size(root);
            tree.set_position(
                bar.bar,
                FramePosition::from_rect(rect, size, frame_flags::BOTTOM),
            );
            // Its saved row, window preference 0x17.
            tree.set_hud_key(bar.bar, eden_ui::game::layout::hud::SKILL_BAR);
            self.bar = Some(bar);
        }
        let now_ms = self.now_ms();
        let events = std::mem::take(&mut self.events);
        self.others.extend_from_slice(&events);
        self.rows();
        let table = self.rows.take().unwrap_or(Rows::None);
        let place = self.place.clone();
        let accessible = |id: SkillId, row: &SkillRow| skill_is_accessible(id, Some(row), &place);
        let input = BarSync {
            state: &self.state,
            rows: &table,
            now_ms,
            map,
            window_open: self.window_open,
            accessible: &accessible,
            stipulation: StipulationInputs {
                controlled: true,
                ..StipulationInputs::default()
            },
            tame_content: false,
            hd_ui: self.hd_ui,
            key_badges: self.key_badges,
        };
        if let Some(bar) = self.bar.as_mut() {
            bar.sync(tree, &input, &events);
        }
        self.rows = Some(table);
    }

    /// The hero commander panels' bars, each bound to its hero's agent: each
    /// from the same hotkey state and table as the HUD bar, with the broadcasts
    /// since the last call; their sweeps step on frame time.
    pub fn sync_bars<'a>(
        &mut self,
        tree: &mut Tree,
        bars: impl Iterator<Item = &'a mut SkillBarUi>,
    ) {
        let now = Instant::now();
        let dt = now.duration_since(self.others_tick).as_secs_f32();
        self.others_tick = now;
        let events = std::mem::take(&mut self.others);
        self.rows();
        let table = self.rows.take().unwrap_or(Rows::None);
        let place = self.place.clone();
        let accessible = |id: SkillId, row: &SkillRow| skill_is_accessible(id, Some(row), &place);
        let input = BarSync {
            state: &self.state,
            rows: &table,
            now_ms: self.now_ms(),
            map: self.map(),
            window_open: self.window_open,
            accessible: &accessible,
            stipulation: StipulationInputs::default(),
            tame_content: false,
            hd_ui: self.hd_ui,
            // A hero's bar is not the controlled agent's: no badges.
            key_badges: [None; 8],
        };
        for bar in bars {
            bar.advance(tree, dt);
            bar.sync(tree, &input, &events);
        }
        self.rows = Some(table);
    }

    /// How many of `agent`'s slots hold a skill in the hotkey state; `None`
    /// before a `218 SkillHotKeys` made its bar (the hero panels' live
    /// probe, `crate::world_ui::hud::heroes`).
    pub fn bar_skills(&self, agent: u32) -> Option<usize> {
        let bar = self.state.bar(AgentId(agent))?;
        Some(
            (0..SLOTS)
                .filter(|&i| bar.slot(i).is_some_and(|s| !s.skill.is_none()))
                .count(),
        )
    }

    /// `agent`'s bar's AI-disabled word (`Skillbar::disabled`,
    /// `100` / `101`); `None` before its bar.
    pub fn ai_disabled_bits(&self, agent: u32) -> Option<u32> {
        self.state
            .bar(AgentId(agent))
            .map(eden_client::skillbar::HotKeyBar::ai_disabled_bits)
    }

    /// (GWToolbox's Bonds widget, `GetPlayerSkillbar`): `agent`'s
    /// bar's skills in slot order, 0 for an empty slot; empty before its bar.
    pub fn bar_skill_ids(&self, agent: u32) -> Vec<u32> {
        let Some(bar) = self.state.bar(AgentId(agent)) else {
            return Vec::new();
        };
        (0..SLOTS)
            .map(|i| bar.slot(i).map_or(0, |s| s.skill.0))
            .collect()
    }

    /// Frame time since the last call: the sweeps; a sweep that finished
    /// re-syncs the bar (ready may now show).
    pub fn advance(&mut self, tree: &mut Tree) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        if self.bar.as_mut().is_some_and(|b| b.advance(tree, dt)) {
            self.sync(tree);
        }
    }

    /// GWToolbox's skill bar overlay (`eden_ui::game::widgets::countdown`, **OURS**):
    /// each slot's countdown and border per `prefs`, and its paint by
    /// `uptime` — the seconds left on the player's own effect of that skill
    /// (`SkillbarWidget::Update`: a hex skill's is never read).
    pub fn set_overlay(
        &mut self,
        tree: &mut Tree,
        prefs: &TimerPrefs,
        uptime: impl Fn(SkillId) -> Option<f32>,
    ) {
        self.rows();
        let (Some(agent), Some(bar)) = (self.controlled, self.bar.as_ref()) else {
            return;
        };
        let rows = self.rows.as_ref();
        let slots = self.state.bar(agent);
        let overlays: [SlotOverlay; SLOTS] = std::array::from_fn(|i| {
            let skill = slots
                .and_then(|b| b.slot(i))
                .map_or(SkillId(0), |s| s.skill);
            let hex = rows
                .and_then(|r| r.row(skill))
                .is_some_and(|r| r.kind == SkillType::HEX.0);
            let left = (!skill.is_none() && !hex)
                .then(|| uptime(skill))
                .flatten()
                .map_or(0, ms_of);
            SlotOverlay::from_prefs(prefs, left)
        });
        bar.set_overlay(tree, &overlays);
    }

    /// The controlled bar's slots by hotkey: each slot's absolute rect and
    /// skill, `None` for a hex skill's (never read, `SkillbarWidget::Update`);
    /// `None` without a bar.
    pub fn slots_for_effects(
        &mut self,
        tree: &Tree,
    ) -> Option<[(eden_ui::game::Rect, Option<SkillId>); SLOTS]> {
        self.rows();
        let (agent, bar) = (self.controlled?, self.bar.as_ref()?);
        let rows = self.rows.as_ref();
        let slots = self.state.bar(agent);
        let mut out = [(eden_ui::game::Rect::default(), None); SLOTS];
        for (i, (o, &frame)) in out.iter_mut().zip(&bar.slots).enumerate() {
            let skill = slots
                .and_then(|b| b.slot(i))
                .map_or(SkillId(0), |s| s.skill);
            let hex = rows
                .and_then(|r| r.row(skill))
                .is_some_and(|r| r.kind == SkillType::HEX.0);
            *o = (
                tree.abs_rect(frame)?,
                (!skill.is_none() && !hex).then_some(skill),
            );
        }
        Some(out)
    }

    /// The alert-allowed test for the presses and keys dispatched next: the
    /// press's outpost alert and the cast's call flag (the skill-use order
    /// sets `alert` when alerts are allowed (the alert key); a Ctrl+click also
    /// casts).
    pub fn set_alert(&mut self, alert: bool) {
        self.alert = alert;
    }

    /// What the map and the account allow: a skill they rule out is covered
    /// on every bar, and the cast's campaign gate reads the same.
    pub fn set_place(&mut self, place: MissionFacts) {
        self.place = place;
    }

    /// Whether the suppress-actions key is held for the presses and keys
    /// dispatched next: a hero's slot then switches that skill off or on for
    /// the hero's own use.
    pub fn set_suppress(&mut self, suppress: bool) {
        self.suppress = suppress;
    }

    /// Whether a bar is up (the window keeps drawing for its sweeps).
    pub fn is_up(&self) -> bool {
        self.bar.is_some()
    }

    /// A notify: a press on one of the bar's slots
    /// ([`Self::press_slot`]); anything else is handed back.
    pub fn on_notify(
        &mut self,
        tree: &mut Tree,
        notify: Notify,
        selected: Option<u32>,
    ) -> Result<BarPress, Notify> {
        let Some(hot_key) = self.bar.as_ref().and_then(|b| b.pressed(notify)) else {
            return Err(notify);
        };
        Ok(self.press_slot(tree, hot_key, selected))
    }

    /// The join's instance type (`crate::maps_hud::MapsHud::mission_map`);
    /// `None` before a join. The gates read it at once; the bar is rebuilt
    /// at the next [`Self::frame`].
    pub fn set_mission_map(&mut self, map: Option<u32>) {
        self.mission_map = map;
    }

    /// The instance type as the bar's rules read it.
    pub fn map(&self) -> MapKind {
        self.mission_map.map_or(OFFLINE_MAP, MapKind::from_wire)
    }

    /// Each frame: a new map rebuilds the bar, and the picker slots are
    /// darkened while a Skills window is open (`window_open`).
    pub fn frame(&mut self, tree: &mut Tree, window_open: bool) {
        let rebuilt = self.bar.as_ref().is_some_and(|b| b.map() != self.map());
        if rebuilt || self.window_open != window_open {
            self.window_open = window_open;
            self.sync(tree);
        }
        // A reshaped bar (customize mode) re-grids its slots.
        if let Some(bar) = self.bar.as_mut() {
            bar.follow(tree);
        }
    }

    /// Pref `HdUi`: a change re-picks the bar's icons at once, as the client's
    /// skill image reloads its icon on that pref's change.
    pub fn set_hd_ui(&mut self, tree: &mut Tree, on: bool) {
        if self.hd_ui != on {
            self.hd_ui = on;
            self.sync(tree);
        }
    }

    /// Each HUD slot's key badge from `binds`: the badge of the first key bound
    /// to that slot's skill use. A rebind re-draws the bar at once.
    pub fn set_key_badges(&mut self, tree: &mut Tree, binds: Option<&KeyBinds>) {
        let badges = std::array::from_fn(|i| {
            let i = u16::try_from(i).ok()?;
            binds?.badge_cell(KeyAction(USE_SKILL_FIRST.checked_add(i)?))
        });
        if self.key_badges != badges {
            self.key_badges = badges;
            self.sync(tree);
        }
    }

    /// The HUD bar's agent and the slot under `point` (absolute units), for a
    /// Skills window drag's drop.
    pub fn slot_at(&self, tree: &Tree, point: [f32; 2]) -> Option<(u32, u8)> {
        let bar = self.bar.as_ref()?;
        Some((bar.agent.0, bar.slot_at(tree, point)?))
    }

    /// The drop highlight on the HUD slot a drag would drop on; `None`
    /// clears it.
    pub fn set_drop_target(&mut self, tree: &mut Tree, slot: Option<u8>) {
        if let Some(bar) = self.bar.as_mut() {
            bar.set_drop_target(tree, slot);
        }
    }

    /// The Skills window's bar edits, written into the one skill hotkey state
    /// before the server's echo, as the client does: `92` sets a slot, `94` /
    /// `95` swap the two slots holding the sent keys. Nothing is sent from
    /// here.
    pub fn mirror(&mut self, tree: &mut Tree, requests: &[crate::world_request::WorldRequest]) {
        use crate::world_request::WorldRequest as R;
        use eden_client::game_order::GameOrder as G;
        use eden_client::inventory::ItemOrder as I;
        if requests.is_empty() {
            return;
        }
        let map = self.map();
        let mut events = std::mem::take(&mut self.events);
        for request in requests {
            let set = match *request {
                R::Item(I::Game(G::SkillSetHotKey {
                    agent,
                    hot_key,
                    skill,
                    copy,
                })) => Some((AgentId(agent), hot_key, SkillId(skill), copy)),
                R::Skill(SkillbarCommand::SetHotKey {
                    agent,
                    hot_key,
                    skill,
                    copy,
                }) => Some((agent, hot_key, skill, copy)),
                _ => None,
            };
            if let Some((agent, hot_key, skill, copy)) = set {
                let _ = edit::set_hot_key(
                    &mut self.state,
                    map,
                    agent,
                    hot_key,
                    skill,
                    copy,
                    &mut events,
                );
                continue;
            }
            let swap = match *request {
                R::Skill(SkillbarCommand::SwapHotKeys {
                    agent,
                    skill_a,
                    copy_a,
                    skill_b,
                    copy_b,
                }) => self
                    .slot_of(agent, skill_a, copy_a)
                    .zip(self.slot_of(agent, skill_b, copy_b))
                    .map(|(a, b)| (agent, a, b)),
                R::Skill(SkillbarCommand::SwapHotKeysBlank {
                    agent,
                    skill,
                    copy,
                    empty_hot_key,
                }) => self
                    .slot_of(agent, skill, copy)
                    .map(|a| (agent, a, empty_hot_key)),
                _ => None,
            };
            if let Some((agent, a, b)) = swap {
                let _ = edit::swap_hot_keys(&mut self.state, agent, a, b, &mut events);
            }
        }
        self.events = events;
        self.sync(tree);
    }

    /// The slot of `agent`'s bar holding `(skill, copy)`.
    fn slot_of(&self, agent: AgentId, skill: SkillId, copy: u32) -> Option<u8> {
        let bar = self.state.bar(agent)?;
        (0..HOT_KEYS)
            .find(|&i| bar.slot(i).is_some_and(|s| s.key() == (skill, copy)))
            .and_then(|i| u8::try_from(i).ok())
    }

    /// The skill slot's use for the controlled agent's slot
    /// (`eden_client::skillbar::press::slot_press`): the picker opens the
    /// Skills window, Ctrl in an outpost alerts, a cast casts; a drag (an empty
    /// slot, or the bar outside both map kinds) does nothing here.
    fn press_slot(&mut self, tree: &mut Tree, hot_key: u8, selected: Option<u32>) -> BarPress {
        let Some(agent) = self.controlled else {
            return BarPress::Nothing;
        };
        match self.press(agent, hot_key, BarKind::Hud) {
            Press::Cast => self
                .use_slot(tree, hot_key, selected)
                .map_or(BarPress::Nothing, BarPress::Send),
            Press::AlertSimple => alert_slot(agent),
            Press::ToggleSkillsWindow => BarPress::ToggleSkillsWindow(agent.0),
            // The hero rows need a hero bar; a HUD drag is not done yet.
            Press::Drag | Press::HeroAiToggle | Press::HeroPriorityToggle => BarPress::Nothing,
        }
    }

    /// A press on `hero`'s commander panel bar: in an explorable area the
    /// hero uses the slot's skill first, on the selected target (0 without
    /// one); the prioritised slot's press clears it. The order names the
    /// slot's skill and copy; the server's answer marks the slot, nothing
    /// here does. In an outpost the press opens the Skills window for the
    /// hero, with Ctrl held it alerts.
    pub fn press_hero(&self, hero: u32, hot_key: u8, selected: Option<u32>) -> BarPress {
        let agent = AgentId(hero);
        match self.press(agent, hot_key, BarKind::Hero) {
            Press::HeroPriorityToggle => self
                .hero_priority(agent, hot_key, selected)
                .map_or(BarPress::Nothing, BarPress::Send),
            Press::HeroAiToggle => {
                BarPress::Send(SkillbarCommand::HeroDisableAi { agent, hot_key })
            }
            Press::AlertSimple => alert_slot(agent),
            Press::ToggleSkillsWindow => BarPress::ToggleSkillsWindow(hero),
            // An empty slot drags nothing; a hero's bar never casts.
            Press::Drag | Press::Cast => BarPress::Nothing,
        }
    }

    /// The order that toggles the priority of a hero's slot: cleared when the
    /// slot has it, else set on the selected target (0: none).
    fn hero_priority(
        &self,
        agent: AgentId,
        hot_key: u8,
        selected: Option<u32>,
    ) -> Option<SkillbarCommand> {
        let bar = self.state.bar(agent)?;
        let (skill, copy) = bar.slot(usize::from(hot_key))?.key();
        Some(if bar.prioritized() == hot_key {
            SkillbarCommand::HeroUnprioritize { agent, skill, copy }
        } else {
            SkillbarCommand::HeroPrioritize {
                agent,
                skill,
                copy,
                target: AgentId(selected.unwrap_or(0)),
            }
        })
    }

    /// A hero's skill key (no key is bound to it by default): the same orders
    /// as a press on the hero's bar, but it never opens the Skills window and
    /// never alerts.
    fn hero_key(&self, hero: u32, hot_key: u8, selected: Option<u32>) -> Option<SkillbarCommand> {
        let agent = AgentId(hero);
        match keys::hero_key(self.has_skill(agent, hot_key), self.suppress, self.map())? {
            keys::HeroKey::DisableAi => Some(SkillbarCommand::HeroDisableAi { agent, hot_key }),
            keys::HeroKey::TogglePriority => self.hero_priority(agent, hot_key, selected),
        }
    }

    /// Whether `agent`'s slot `hot_key` holds a skill.
    fn has_skill(&self, agent: AgentId, hot_key: u8) -> bool {
        self.state
            .bar(agent)
            .and_then(|b| b.slot(usize::from(hot_key)))
            .is_some_and(|s| !s.skill.is_none())
    }

    /// What a press on slot `hot_key` of `agent`'s `kind` bar does here.
    fn press(&self, agent: AgentId, hot_key: u8, kind: BarKind) -> Press {
        let map = self.map();
        let press = slot_press(PressInput {
            style: kind.slot_style(map),
            map,
            alert_held: self.alert,
            suppress_held: self.suppress,
            is_hero: kind == BarKind::Hero,
            has_skill: self.has_skill(agent, hot_key),
        });
        eden_base::report::ui_demo_report(&format_args!(
            "skillbar: {kind:?} slot {hot_key} pressed on map {map:?}: {press:?}"
        ));
        press
    }

    /// A bound key (`skillbar::keys`): `UseSkill1..8` casts the controlled
    /// agent's slot, a hero's skill key orders that hero's (`heroes`: the
    /// player's own, in party order). A repeat is dropped.
    pub fn key(
        &mut self,
        tree: &mut Tree,
        action: u16,
        repeat: bool,
        selected: Option<u32>,
        heroes: &[u32],
    ) -> Option<SkillbarCommand> {
        match keys::key_down(KeyAction(action), repeat)? {
            keys::SkillKey::Player { hot_key } => self.use_slot(tree, hot_key, selected),
            keys::SkillKey::Hero { hero, hot_key } => {
                let agent = *heroes.get(usize::from(hero))?;
                self.hero_key(agent, hot_key, selected)
            }
        }
    }

    /// the skill-use order, from a press's cast ([`Self::press_slot`]) or
    /// a key: the cast's command, the slot marked pending, its alert flag the
    /// alert hold's (a call, sent). The map gate refuses outside
    /// an explorable area (nothing sent). Not yet: the suppress modifier (never
    /// held), the target facts (only "self" is known: every other candidate is
    /// a character with relation 0), the player's death.
    fn use_slot(
        &mut self,
        tree: &mut Tree,
        hot_key: u8,
        selected: Option<u32>,
    ) -> Option<SkillbarCommand> {
        let agent = self.controlled?;
        let ctx = OrderContext {
            map: self.map(),
            now_ms: self.now_ms(),
            player_present: true,
            player_dead: false,
            mission_unrestricted: self.place.template || self.place.sealed,
            chapter_mask: self.place.chapter_mask,
        };
        let selection = Selection {
            manual: selected.map(AgentId),
            auto: None,
            auto_intent: false,
        };
        let check = |tt: u8, a: AgentId| {
            let facts = TargetFacts {
                is_character: true,
                is_self: a == agent,
                ..TargetFacts::default()
            };
            check_target_type(tt, &facts)
        };
        self.rows();
        let table = self.rows.take().unwrap_or(Rows::None);
        let mut events = std::mem::take(&mut self.events);
        let activation = activate(
            &mut self.state,
            &ctx,
            &table,
            agent,
            hot_key,
            selection,
            self.alert,
            &check,
            &mut events,
        );
        self.rows = Some(table);
        self.events = events;
        self.sync(tree);
        match activation.order {
            Ok(ordered) => {
                self.stop_client_control |= ordered.stop_client_control;
                Some(ordered.command)
            }
            Err(refusal) => {
                eden_base::report::ui_demo_report(&format_args!(
                    "skillbar: slot {hot_key} not cast, nothing sent ({refusal:?})"
                ));
                None
            }
        }
    }

    /// What `/useskill`'s loop reads of the controlled
    /// agent's slot `hot_key` (`eden_client::qol::use_skill`): `None`
    /// without a bar; a filled slot's row from the exe table (its
    /// `GetRecharge()` is `remaining_ms`, its adrenaline, the queue the bar's
    /// pending casts).
    pub fn use_skill_slot(&mut self, hot_key: u8) -> Option<eden_client::qol::use_skill::BarSlot> {
        use eden_client::qol::use_skill::{BarSlot, SlotFacts};
        let agent = self.controlled?;
        let now = self.now_ms();
        let bar = self.state.bar(agent)?;
        let slot = *bar.slot(usize::from(hot_key))?;
        let queued = (0..HOT_KEYS).any(|i| bar.is_pending(i));
        if slot.skill.is_none() {
            return Some(BarSlot::Known(SlotFacts::default()));
        }
        let data = self.data();
        let Some((record, aftercast)) = data
            .as_ref()
            .and_then(|d| Some((*d.get(slot.skill)?, d.aftercast(slot.skill)?)))
        else {
            return Some(BarSlot::NoRow);
        };
        Some(BarSlot::Known(SlotFacts {
            skill: slot.skill.0,
            recharge_ms: slot.remaining_ms(now),
            adrenaline: slot.adrenaline_pending,
            adrenaline_cost: record.adrenaline,
            kind: record.skill_type,
            activation: record.activation,
            aftercast,
            queued,
        }))
    }

    /// `/useskill`'s cast of slot `hot_key` at
    /// `selected`, as a key press casts it (the skill-use order; GWCA's
    /// `UseSkill(slot, target)`).
    pub fn use_skill_cast(
        &mut self,
        tree: &mut Tree,
        hot_key: u8,
        selected: Option<u32>,
    ) -> Option<SkillbarCommand> {
        self.use_slot(tree, hot_key, selected)
    }

    /// Whether a cast since the last call dropped the player's client
    /// control: the player's skill order
    /// removes the client control before its send unless the type is a fast
    /// boost or the skill keeps movement (`Ordered::stop_client_control`), so
    /// the server's approach path for an out-of-range target moves the drawn
    /// copy.
    pub fn take_stop_client_control(&mut self) -> bool {
        std::mem::take(&mut self.stop_client_control)
    }

    /// The player's skill order on its way out, for the opt-in skill id log
    /// ([`id_log::ENV`]).
    pub fn log_order(&self, command: &SkillbarCommand) {
        id_log::order(&self.state, self.controlled, command);
    }

    /// The bar follows a resize.
    pub fn relayout(&mut self, tree: &mut Tree) {
        if let Some(bar) = self.bar.as_mut() {
            bar.relayout(tree);
        }
    }
}

mod id_log;

#[cfg(test)]
mod tests;
