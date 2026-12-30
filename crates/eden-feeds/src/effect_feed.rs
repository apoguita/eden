//! The effect feed: the game link's buff messages (`StoC` 63–68) into
//! `eden-client`'s `BuffStore` and the controlled agent's effect monitor
//! (`eden_ui::game::effects`).
//!
//! As the skill feed does: [`BuffInbox`] carries the link's
//! [`BuffMessage`]s from the session worker to the UI thread; [`update`]
//! copies one into an [`eden_client::effects::BuffUpdate`]; [`EffectHost`]
//! keeps every agent's buffs, the controlled agent's `EffectList` (`409
//! MapData`'s agent, from the party feed) and its monitor, and runs the
//! icons' timers on frame time. The skill table (icons, types) is the skill
//! feed's.
//!
//! The upkeep monitor (`SkillUpkeep`) is `eden_ui::game::upkeep::UpkeepUi`
//! over `eden_client::buffs`: `63`/`64` into its
//! source store, the controlled agent's list, and its clicks — a single
//! click selects the buff's target, a double click drops the buff
//! (`CtoS 41`), a single click with the link modifier is the alert (`CtoS
//! 33`, logged: the modifier is not read). One upkeep display (the effect
//! monitor has no upkeep list of its own).
//!
//! `156 MoralePercent` and `147 MinionCount` are kept per agent and go with
//! an agent's list ([`EffectList::morale`], [`EffectList::minions`]): the
//! monitor's, a pet or hero panel's.
//!
//! **OURS**: GWToolbox's duration countdown on the monitor
//! ([`EffectHost::set_countdown`], `eden_ui::game::widgets::countdown`), switched on
//! the Eden: Interface tab.

use std::time::Instant;

use eden_client::effects::{BuffChange, BuffStore, BuffUpdate, EffectList, HardModeTask};
use eden_client::options::TimerPrefs;
use eden_client::skill::SkillData;
use eden_client::skillbar::{SkillId, SkillRows};
use eden_client::world::AgentId;
use eden_link::game::BuffMessage;
use eden_ui::game::effects::{EffectMonitor, UPKEEP_FROM_BOTTOM, UPKEEP_SIZE};
use eden_ui::game::upkeep::UpkeepUi;
use eden_ui::game::widgets::countdown::Format;
use eden_ui::game::{Rect, Tree};

/// The upkeep monitor's default rect on a `screen`: `[GmView] SkillUpkeep`
/// 304,658 416×32 locked `b`, centred across, its distance to the bottom
/// kept. Not truncated: the default's centre is the screen's exactly, which
/// anchors the icons right (`UpkeepList::anchor`); a truncated left edge put
/// it a fraction left of centre at some scales, anchoring them left.
pub fn upkeep_rect(screen: Rect) -> Rect {
    let [w, h] = UPKEEP_SIZE;
    Rect::new(
        screen.w * 0.5 - w * 0.5,
        screen.h - UPKEEP_FROM_BOTTOM,
        w,
        h,
    )
}

/// The inbox's bound: the link's own.
const MAX_INBOX: usize = eden_link::game::MAX_QUEUED_BUFF_EVENTS;

/// The shot page's agent ([`EffectHost::open_shot`]).
const SHOT_AGENT: u32 = 1;
/// The shot page's invented buffs: `(skill id, duration s)`, untimed for
/// `None` — whole seconds, a decimal, one over GWToolbox's one-hour cap
/// and one with no duration (neither of the last two shows a countdown).
const SHOT_BUFFS: [(u32, Option<f32>); 6] = [
    (1, Some(45.0)),
    (2, Some(8.0)),
    (3, Some(0.5)),
    (4, Some(4000.0)),
    (5, None),
    // The hard-mode buff, for the vanquish
    // counter ([`SHOT_VANQUISH`]).
    (eden_client::effects::HARD_MODE_SKILL.0, None),
];
/// The shot page's **invented** vanquish
/// counts, `(killed, left)`.
const SHOT_VANQUISH: (u32, u32) = (37, 38);
/// The shot page's **invented** minion count.
const SHOT_MINIONS: u32 = 10;
/// The shot page's **invented** morale, a penalty.
const SHOT_MORALE: u32 = 85;

/// The bounded queue between the session worker and the UI thread.
pub type BuffInbox = eden_base::inbox::Inbox<BuffMessage, MAX_INBOX>;

/// One link buff message as the store's input; `None` for any message this
/// build of the link adds. A level is the wire's `u32` as the client's int.
pub fn update(message: &BuffMessage) -> Option<BuffUpdate> {
    let a = |id: eden_link::game::BuffAgentId| AgentId(id.0);
    let s = |id: u16| SkillId(u32::from(id));
    let level = |l: u32| l.cast_signed();
    Some(match *message {
        BuffMessage::SourceAdd {
            agent,
            target,
            skill,
            buff_id,
            ..
        } => BuffUpdate::SourceAdd {
            agent: a(agent),
            target: a(target),
            skill: s(skill),
            buff_id,
        },
        BuffMessage::SourceRemove { agent, buff_id } => BuffUpdate::SourceRemove {
            agent: a(agent),
            buff_id,
        },
        BuffMessage::TargetAdd {
            agent,
            source,
            skill,
            level: l,
            buff_id,
        } => BuffUpdate::TargetAdd {
            agent: a(agent),
            source: a(source),
            skill: s(skill),
            level: level(l),
            buff_id,
        },
        BuffMessage::TargetAddTimed {
            agent,
            skill,
            level: l,
            buff_id,
            duration,
        } => BuffUpdate::TargetAddTimed {
            agent: a(agent),
            skill: s(skill),
            level: level(l),
            buff_id,
            duration,
        },
        BuffMessage::TargetExtendTimed {
            agent,
            level: l,
            buff_id,
            duration,
        } => BuffUpdate::TargetExtend {
            agent: a(agent),
            level: level(l),
            buff_id,
            duration,
        },
        BuffMessage::TargetRemove { agent, buff_id } => BuffUpdate::TargetRemove {
            agent: a(agent),
            buff_id,
        },
        _ => return None,
    })
}

/// A shot page's list on `agent`: the first three of [`SHOT_BUFFS`]
/// (**invented**, all timed), as the server would send them, and
/// [`SHOT_MORALE`].
pub fn shot_list(agent: u32, rows: &dyn SkillRows) -> EffectList {
    let mut store = BuffStore::default();
    let agent = AgentId(agent);
    for (buff_id, &(skill, duration)) in (1u32..).zip(SHOT_BUFFS.iter().take(3)) {
        let update = BuffUpdate::TargetAddTimed {
            agent,
            skill: SkillId(skill),
            level: 0,
            buff_id,
            duration: duration.unwrap_or(60.0),
        };
        let _ = store.apply(update, 0);
    }
    let mut list = EffectList::default();
    list.set_agent(Some(agent), &store, rows, 0);
    list.morale = Some(SHOT_MORALE);
    list
}

/// The store, the controlled agent's list and its monitor.
#[derive(Debug)]
pub struct EffectHost {
    store: BuffStore,
    list: EffectList,
    /// The pet and hero panels' effect rows' lists, by agent ([`EffectHost::watch`]).
    watched: std::collections::BTreeMap<u32, EffectList>,
    /// The skills the list took since [`EffectHost::take_met`].
    met: Vec<SkillId>,
    monitor: Option<EffectMonitor>,
    /// The upkeep monitor (`SkillUpkeep`) and its agent.
    upkeep: Option<(UpkeepUi, Option<u32>)>,
    /// The upkeep's source store (the buff manager's source side).
    sources: eden_client::buffs::BuffStore,
    /// The millisecond clock's origin.
    epoch: Instant,
    /// Each agent's morale (`156 MoralePercent`); absent is 100.
    morale: std::collections::BTreeMap<u32, u32>,
    /// Each agent's minion count (`147 MinionCount`); absent is 0.
    minions: std::collections::BTreeMap<u32, u32>,
    /// What hard mode has to be done on this map.
    pub hard_mode: HardModeTask,
    /// The last [`EffectHost::advance`].
    last_tick: Instant,
    /// The monitor's tip under the pointer ([`EffectHost::track_tip`]).
    tip: Option<eden_ui::game::effects::HoveredEffect>,
    /// GWToolbox's bounty kill counts
    /// ([`EffectHost::bounty_kills`]).
    bounties: eden_client::qol::bounty_kills::BountyKills,
    /// GWToolbox's spirit timers
    /// ([`EffectHost::spirits`]) and the spirits seen last frame.
    spirits: eden_client::spirit_track::SpiritTracker,
    spirits_seen: std::collections::BTreeSet<u32>,
}

/// The effect monitor's countdown colours
/// (`EffectsMonitorWidget`'s "Text color", "Text shadow", "Effect duration
/// background").
fn effect_colours(prefs: &TimerPrefs) -> eden_ui::game::widgets::countdown::OverlayColours {
    let [text, shadow, background] = prefs.effect_colours.map(eden_client::qol::colour::rgba);
    eden_ui::game::widgets::countdown::OverlayColours {
        text,
        shadow,
        background,
    }
}

impl Default for EffectHost {
    fn default() -> Self {
        Self {
            store: BuffStore::default(),
            list: EffectList::default(),
            watched: std::collections::BTreeMap::new(),
            met: Vec::new(),
            monitor: None,
            upkeep: None,
            sources: eden_client::buffs::BuffStore::new(),
            epoch: Instant::now(),
            last_tick: Instant::now(),
            morale: std::collections::BTreeMap::new(),
            minions: std::collections::BTreeMap::new(),
            hard_mode: HardModeTask::default(),
            tip: None,
            bounties: eden_client::qol::bounty_kills::BountyKills::default(),
            spirits: eden_client::spirit_track::SpiritTracker::default(),
            spirits_seen: std::collections::BTreeSet::new(),
        }
    }
}

impl EffectHost {
    /// Milliseconds since the host began (the millisecond clock's stand-in).
    fn now_ms(&self) -> u32 {
        u32::try_from(self.epoch.elapsed().as_millis()).unwrap_or(u32::MAX)
    }

    /// OURS: every agent's effects and the clock their ticks are on, for a
    /// Python script.
    pub fn script_effects(&self) -> (&BuffStore, u32) {
        (&self.store, self.now_ms())
    }

    /// The controlled agent (`409 MapData`): the list is rebuilt for it
    /// (the agent set) and the monitor opens.
    pub fn set_controlled(&mut self, tree: &mut Tree, agent: Option<u32>, rows: &dyn SkillRows) {
        let agent = agent.map(AgentId);
        if agent == self.list.agent {
            return;
        }
        let now_ms = self.now_ms();
        self.list.set_agent(agent, &self.store, rows, now_ms);
        self.set_stats();
        self.met.extend(self.list.icons().iter().map(|i| i.skill));
        match (agent.is_some(), self.monitor.take()) {
            (true, Some(m)) => self.monitor = Some(m),
            (true, None) => self.monitor = Some(EffectMonitor::open(tree)),
            (false, Some(m)) => m.close(tree),
            (false, None) => {}
        }
        self.sync(tree, rows);
    }

    /// Another instance: leaving a game server clears the buff manager, so
    /// the old instance's effects, upkeeps and tracked spirits go (their
    /// removes never come) and the monitor stays empty until the new
    /// instance sends its own. The agent id may be the same in both.
    pub fn instance_changed(&mut self, tree: &mut Tree, rows: &dyn SkillRows) {
        self.store.clear();
        self.sources = eden_client::buffs::BuffStore::new();
        // An agent id of the old instance may name another agent here.
        self.morale.clear();
        self.minions.clear();
        let _ = self.spirits.clear();
        self.spirits_seen.clear();
        let now_ms = self.now_ms();
        // Emptied, not made anew: an open panel tells a pop by its number.
        for list in std::iter::once(&mut self.list).chain(self.watched.values_mut()) {
            list.set_agent(list.agent, &self.store, rows, now_ms);
        }
        // The same agent rebuilds nothing: unbind first.
        if let Some((ui, bound)) = self.upkeep.as_ref() {
            ui.set_agent(tree, None, &self.sources);
            ui.set_agent(tree, bound.map(AgentId), &self.sources);
        }
        self.sync(tree, rows);
    }

    /// Takes the messages into the store; the list follows its agent's.
    pub fn pump(&mut self, tree: &mut Tree, messages: &[BuffMessage], rows: &dyn SkillRows) {
        if messages.is_empty() {
            return;
        }
        let now_ms = self.now_ms();
        for m in messages {
            match *m {
                BuffMessage::Morale { agent, percent } => {
                    self.morale.insert(agent.0, percent);
                }
                BuffMessage::Minions { agent, count } => {
                    self.minions.insert(agent.0, count);
                }
                _ => {}
            }
        }
        self.set_stats();
        for u in messages.iter().filter_map(update) {
            if let Some(change) = self.store.apply(u, now_ms) {
                self.list.apply(&change, rows, now_ms);
                for list in self.watched.values_mut() {
                    list.apply(&change, rows, now_ms);
                }
                if let BuffChange::TargetAdded { agent, buff } = change
                    && Some(agent) == self.list.agent
                {
                    self.met.push(buff.skill);
                }
            }
        }
        self.sync(tree, rows);
    }

    /// Keeps an effect list for each of `agents` (the open pet and hero
    /// panels' agents), built from the store when first asked for, and
    /// drops the rest.
    pub fn watch(&mut self, agents: &[u32], rows: &dyn SkillRows) {
        self.watched.retain(|a, _| agents.contains(a));
        let now_ms = self.now_ms();
        for &a in agents {
            self.watched.entry(a).or_insert_with(|| {
                let mut list = EffectList::default();
                list.hd_ui = self.list.hd_ui;
                list.set_agent(Some(AgentId(a)), &self.store, rows, now_ms);
                list
            });
        }
        self.set_stats();
    }

    /// Each list's morale and minion count, its agent's.
    fn set_stats(&mut self) {
        for list in std::iter::once(&mut self.list).chain(self.watched.values_mut()) {
            let of = |stat: &std::collections::BTreeMap<u32, u32>| {
                list.agent.and_then(|a| stat.get(&a.0).copied())
            };
            let (morale, minions) = (of(&self.morale), of(&self.minions));
            let morale = morale.filter(|&p| p != eden_ui::game::effects::MORALE_NONE);
            list.set_stats(morale, minions.unwrap_or(0));
        }
    }

    /// The effects on a watched agent ([`EffectHost::watch`]).
    pub fn watched(&self, agent: u32) -> Option<&EffectList> {
        self.watched.get(&agent)
    }

    /// The skills of the effects the monitor took since the last call.
    pub fn take_met(&mut self) -> Vec<SkillId> {
        std::mem::take(&mut self.met)
    }

    fn sync(&self, tree: &mut Tree, rows: &dyn SkillRows) {
        if let Some(m) = self.monitor.as_ref() {
            m.sync(tree, &self.list, rows);
        }
    }

    /// The upkeep monitor: `63`/`64` into the source store, its broadcasts
    /// to the list; the window opens for `controlled` once the skill table
    /// is there (`skills`), and rebinds when the agent changes.
    pub fn pump_upkeep(
        &mut self,
        tree: &mut Tree,
        controlled: Option<u32>,
        skills: Option<SkillData>,
        messages: &[BuffMessage],
    ) {
        use eden_client::buffs::{BuffEvent, BuffId};
        let mut broadcasts = Vec::new();
        for m in messages {
            let ev = match *m {
                BuffMessage::SourceAdd {
                    agent,
                    target,
                    skill,
                    value,
                    buff_id,
                } => BuffEvent::SourceAdd {
                    target: AgentId(target.0),
                    agent: AgentId(agent.0),
                    skill: SkillId(u32::from(skill)),
                    value: value.cast_signed(),
                    buff_id: BuffId(buff_id),
                },
                BuffMessage::SourceRemove { agent, buff_id } => BuffEvent::SourceRemove {
                    agent: AgentId(agent.0),
                    buff_id: BuffId(buff_id),
                },
                _ => continue,
            };
            broadcasts.extend(self.sources.apply(ev));
        }
        if self.upkeep.is_none()
            && controlled.is_some()
            && let Some(skills) = skills
        {
            use eden_ui::game::layout::{FramePosition, frame_flags};
            let root = tree.root();
            let rect = upkeep_rect(tree.rect(root).unwrap_or_default());
            let ui = UpkeepUi::open(tree, root, rect, skills);
            // `[GmView]` `SkillUpkeep` locks `b`.
            let size = tree.content_size(root);
            tree.set_position(
                ui.frame,
                FramePosition::from_rect(rect, size, frame_flags::BOTTOM),
            );
            // Its saved row, window preference 0x1a.
            tree.set_hud_key(ui.frame, eden_ui::game::layout::hud::SKILL_UPKEEP);
            self.upkeep = Some((ui, None));
        }
        if let Some((ui, bound)) = self.upkeep.as_mut() {
            if *bound == controlled {
                for b in &broadcasts {
                    ui.on_broadcast(tree, b);
                }
            } else {
                ui.set_agent(tree, controlled.map(AgentId), &self.sources);
                *bound = controlled;
            }
        }
    }

    /// Closes the upkeep monitor (observing, the upkeep frame is not built);
    /// [`Self::pump_upkeep`] reopens it.
    pub fn close_upkeep(&mut self, tree: &mut Tree) {
        if let Some((ui, _)) = self.upkeep.take() {
            ui.close(tree);
        }
    }

    /// The upkeep tip's target names (the agent's name): `name` answers an
    /// agent, `None` when not known.
    pub fn name_upkeep_targets(
        &self,
        tree: &mut Tree,
        name: impl Fn(u32) -> Option<eden_client::ui_strings::StringKey>,
    ) {
        if let Some((ui, _)) = self.upkeep.as_ref() {
            ui.name_targets(tree, |agent| name(agent.0));
        }
    }

    /// The source store (every agent's maintained buffs): a pet panel's
    /// upkeep row reads its pet's.
    pub const fn sources(&self) -> &eden_client::buffs::BuffStore {
        &self.sources
    }

    /// (`/morale`): `agent`'s morale (`156`), 100 when none
    /// came.
    pub fn morale_of(&self, agent: u32) -> u32 {
        self.morale
            .get(&agent)
            .copied()
            .unwrap_or(eden_client::qol::chat_commands::MORALE_NONE)
    }

    /// OURS: how many minions `agent` controls, for scripts; 0 when none came.
    pub fn minions_of(&self, agent: u32) -> u32 {
        self.minions.get(&agent).copied().unwrap_or(0)
    }

    /// (GWToolbox's Bonds widget, `GetPlayerBuffs`): `agent`'s
    /// maintained buffs.
    pub fn buffs_of(&self, agent: u32) -> Vec<eden_client::qol::bonds::Buff> {
        self.sources
            .sources(AgentId(agent))
            .iter()
            .map(|s| eden_client::qol::bonds::Buff {
                buff_id: s.buff_id.0,
                skill: s.skill.0,
                target: s.target.0,
            })
            .collect()
    }

    /// The effects on `agent` with the level each was cast
    /// at (the buff target, `65` / `66`).
    pub fn effects_on(&self, agent: u32) -> Vec<eden_client::qol::bonds::PartyEffect> {
        self.store
            .targets(AgentId(agent))
            .iter()
            .map(|t| eden_client::qol::bonds::PartyEffect {
                agent,
                skill: t.skill.0,
                level: t.level,
            })
            .collect()
    }

    /// The upkeep clicks since the last call (`alive`: the agent validate).
    pub fn take_upkeep_actions(
        &mut self,
        tree: &mut Tree,
        alive: impl Fn(u32) -> bool,
    ) -> Vec<eden_client::buffs::UpkeepAction> {
        let Some((ui, _)) = self.upkeep.as_ref() else {
            return Vec::new();
        };
        ui.relayout(tree);
        // The link modifier (the alert-allowed test) is not read here.
        ui.take_actions(tree, false, |a| alive(a.0))
    }

    /// Pref `HdUi`: a change re-picks the icons at once, as the skill bar's
    /// ([`eden_client::effects::icon_art`]).
    pub fn set_hd_ui(&mut self, tree: &mut Tree, on: bool, rows: &dyn SkillRows) {
        if self.list.hd_ui != on {
            for list in std::iter::once(&mut self.list).chain(self.watched.values_mut()) {
                list.hd_ui = on;
            }
            self.sync(tree, rows);
        }
    }

    /// Frame time since the last call: the icons' timers (blink, dim).
    pub fn advance(&mut self, tree: &mut Tree, rows: &dyn SkillRows) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32();
        self.last_tick = now;
        if self.list.animating() {
            self.list.advance(dt);
            self.sync(tree, rows);
        }
        for list in self.watched.values_mut().filter(|l| l.animating()) {
            list.advance(dt);
        }
    }

    /// Seconds left on the controlled agent's timed effect of `skill`, if
    /// one runs (GWToolbox's skill bar paint reads it).
    pub fn remaining(&self, skill: SkillId) -> Option<f32> {
        self.list
            .icons()
            .iter()
            .find(|i| i.skill == skill)
            .and_then(eden_client::effects::EffectIcon::remaining)
    }

    /// Seconds left on the controlled agent's timed effect of `skill` and its
    /// share of the duration (1 without one), while time is left
    /// (`SkillbarWidget::Update`'s `Effect`).
    pub fn left_and_share(&self, skill: SkillId) -> Option<(f32, f32)> {
        let icon = self.list.icons().iter().find(|i| i.skill == skill)?;
        let left = icon.remaining().filter(|&s| s > 0.0)?;
        Some((left, icon.bar().unwrap_or(1.0)))
    }

    /// The controlled agent's effects, each skill with its
    /// seconds left if timed (GWToolbox's `GetPlayerEffects`).
    pub fn effects(&self) -> Vec<(SkillId, Option<f32>)> {
        self.list
            .icons()
            .iter()
            .map(|i| (i.skill, i.remaining()))
            .collect()
    }

    /// The controlled agent's effects as GWToolbox's Info
    /// window lists them: effect id, attribute level, skill, seconds left.
    pub fn effect_rows(&self) -> Vec<(u32, i32, SkillId, Option<f32>)> {
        self.list
            .icons()
            .iter()
            .flat_map(|i| {
                let left = i.remaining();
                i.effects()
                    .map(move |(id, level)| (id, level, i.skill, left))
            })
            .collect()
    }

    /// `agent`'s upkeeps as GWToolbox's "Buffs" lists them
    /// (the agent's buffs): the skill and the agent it is maintained on.
    pub fn buff_rows(&self, agent: u32) -> Vec<(u32, u32)> {
        self.sources
            .sources(eden_client::world::AgentId(agent))
            .iter()
            .map(|s| (s.skill.0, s.target.0))
            .collect()
    }

    /// The monitor's tip under the pointer this frame
    /// (`EffectMonitor::hovered`), for the paint ([`Self::tip`]); none
    /// while `no_tips` (pref `0x33`).
    pub fn track_tip(&mut self, tree: &mut Tree, no_tips: bool) {
        self.tip = self.monitor.as_ref().and_then(|m| m.hovered(tree, no_tips));
    }

    /// The monitor's frame, while it is open.
    pub fn monitor_frame(&self) -> Option<eden_ui::game::FrameId> {
        self.monitor.as_ref().map(|m| m.frame)
    }

    /// The tip [`Self::track_tip`] found.
    pub const fn tip(&self) -> Option<eden_ui::game::effects::HoveredEffect> {
        self.tip
    }

    /// GWToolbox's duration countdown on the monitor (**OURS**), per the
    /// Eden: Interface tab.
    pub fn set_countdown(&self, tree: &mut Tree, prefs: &TimerPrefs) {
        if let Some(m) = self.monitor.as_ref() {
            m.set_countdown(tree, Format::effect(prefs), effect_colours(prefs));
        }
    }

    /// GWToolbox's "Track nearby spirit timers"
    /// (`EffectsMonitorWidget`, `track_spirit_effects`) for one frame:
    /// `casts` the controlled agent's executed skills, `spirits` the allied
    /// living spirits now (agent, name id), `duration` a spirit skill's
    /// seconds. A tracked spirit is a timed effect of its skill on the
    /// controlled agent's list (buff id `spirit_track::effect_id`); off
    /// removes them.
    pub fn spirits(
        &mut self,
        tree: &mut Tree,
        rows: &dyn SkillRows,
        on: bool,
        casts: &[SkillId],
        spirits: &[(u32, u32)],
        duration: impl Fn(SkillId) -> f32,
    ) {
        use eden_client::spirit_track::{SpiritChange, effect_id};
        let mut changes = Vec::new();
        if on {
            let now_ms = self.now_ms();
            for &skill in casts {
                changes.extend(self.spirits.cast(skill, now_ms));
            }
            let now: std::collections::BTreeSet<u32> = spirits.iter().map(|s| s.0).collect();
            for &(agent, name) in spirits {
                if !self.spirits_seen.contains(&agent) {
                    changes.extend(self.spirits.spawn(agent, name, now_ms));
                }
            }
            for agent in self.spirits.tracked() {
                if !now.contains(&agent) {
                    changes.extend(self.spirits.removed(agent));
                }
            }
            self.spirits.expire(now_ms);
            self.spirits_seen = now;
        } else {
            changes = self.spirits.clear();
            self.spirits_seen.clear();
        }
        let Some(agent) = self.list.agent else {
            return;
        };
        if changes.is_empty() {
            return;
        }
        let now_ms = self.now_ms();
        for change in changes {
            let (skill, add) = match change {
                SpiritChange::Track(s) => (s, true),
                SpiritChange::Untrack(s) => (s, false),
            };
            let buff_id = effect_id(skill);
            let mut updates = vec![BuffUpdate::TargetRemove { agent, buff_id }];
            if add {
                updates.push(BuffUpdate::TargetAddTimed {
                    agent,
                    skill,
                    level: 0,
                    buff_id,
                    duration: duration(skill),
                });
            }
            for u in updates {
                if let Some(c) = self.store.apply(u, now_ms) {
                    self.list.apply(&c, rows, now_ms);
                }
            }
        }
        self.sync(tree, rows);
    }

    /// The session's foes killed and left, for every list's hard-mode icon,
    /// with the map's task ([`EffectHost::hard_mode`]);
    /// `counter_px` is the text size of GWToolbox's counter on the monitor's
    /// (`show_vanquish_counter`), `None` while that is off.
    pub fn vanquish(&mut self, tree: &mut Tree, counts: (u32, u32), counter_px: Option<u32>) {
        let task = self.hard_mode;
        for list in std::iter::once(&mut self.list).chain(self.watched.values_mut()) {
            list.vanquish = counts;
            list.hard_mode = task;
        }
        if let Some(m) = self.monitor.as_ref() {
            m.set_vanquish(tree, counts, task, counter_px);
        }
    }

    /// GWToolbox's `BountyKillTrackerWidget` each frame.
    /// The controlled agent's effects and `points(title)` (the title book)
    /// update the counts, which run whether or not it is `shown` (as
    /// GWToolbox's hooks do). While shown, the monitor draws them on their
    /// icons, `text_px` tall (clamped to 16..=48, as `LoadSettings` does), in
    /// `colours`.
    pub fn bounty_kills(
        &mut self,
        tree: &mut Tree,
        shown: bool,
        text_px: u32,
        colours: eden_ui::game::widgets::countdown::OverlayColours,
        points: impl Fn(u32) -> Option<u32>,
    ) {
        let effects: Vec<u32> = self.list.icons().iter().map(|i| i.skill.0).collect();
        self.bounties.update(&effects, points);
        if let Some(m) = self.monitor.as_ref() {
            let kills = if shown {
                self.bounties
                    .kills()
                    .map(|(s, k)| (SkillId(s), k))
                    .collect()
            } else {
                Vec::new()
            };
            m.set_kills(tree, kills, text_px, colours);
        }
    }

    /// The `effects_timers` shot page (`EDEN_UI_WORLD_SHOT`): the monitor
    /// over **invented** buffs on [`SHOT_AGENT`] ([`SHOT_BUFFS`]: the skill
    /// table's first ids, timed or not), with the countdown per `prefs`.
    pub fn open_shot(&mut self, tree: &mut Tree, rows: &dyn SkillRows, prefs: &TimerPrefs) {
        self.close_shot(tree);
        let now_ms = self.now_ms();
        let agent = AgentId(SHOT_AGENT);
        for (buff_id, &(skill, duration)) in (1u32..).zip(SHOT_BUFFS.iter()) {
            let update = match duration {
                Some(duration) => BuffUpdate::TargetAddTimed {
                    agent,
                    skill: SkillId(skill),
                    level: 0,
                    buff_id,
                    duration,
                },
                None => BuffUpdate::TargetAdd {
                    agent,
                    source: AgentId(0),
                    skill: SkillId(skill),
                    level: 0,
                    buff_id,
                },
            };
            let _ = self.store.apply(update, now_ms);
        }
        self.list.set_agent(Some(agent), &self.store, rows, now_ms);
        self.list.morale = Some(SHOT_MORALE);
        self.list.minions = SHOT_MINIONS;
        let monitor = EffectMonitor::open(tree);
        monitor.sync(tree, &self.list, rows);
        monitor.set_countdown(tree, Format::effect(prefs), effect_colours(prefs));
        let counter = prefs.effect_durations.then_some(prefs.effect_text_px);
        self.list.vanquish = SHOT_VANQUISH;
        self.hard_mode = HardModeTask::Vanquish;
        self.list.hard_mode = self.hard_mode;
        monitor.set_vanquish(tree, SHOT_VANQUISH, self.hard_mode, counter);
        self.monitor = Some(monitor);
        self.end_pops(tree);
    }

    /// The monitor's icons at rest, for a picture.
    pub fn end_pops(&self, tree: &mut Tree) {
        if let Some(m) = self.monitor.as_ref() {
            eden_ui::game::effects::end_pops(tree, m.frame);
        }
    }

    /// Closes the shot page's monitor and forgets its buffs.
    pub fn close_shot(&mut self, tree: &mut Tree) {
        if let Some(m) = self.monitor.take() {
            m.close(tree);
        }
        self.store = BuffStore::default();
        self.list = EffectList::default();
    }

    /// Whether an icon's timer runs (the window keeps drawing).
    pub fn animating(&self) -> bool {
        self.list.animating()
    }
}

#[cfg(test)]
mod spirit_tests {
    use super::*;

    /// No skill rows: every icon in the "other" group.
    struct NoRows;
    impl SkillRows for NoRows {
        fn row(&self, _: SkillId) -> Option<eden_client::skillbar::SkillRow> {
            None
        }
        fn icon_file(&self, _: SkillId, _: bool, _: bool) -> Option<u32> {
            None
        }
    }

    /// Applies `u` to the host's store and list, as a pumped message does.
    fn give(host: &mut EffectHost, u: BuffUpdate) {
        let now_ms = host.now_ms();
        if let Some(c) = host.store.apply(u, now_ms) {
            host.list.apply(&c, &NoRows, now_ms);
        }
    }

    /// **NO GHOST EFFECTS AFTER A MAP CHANGE**: an expired timed effect dims
    /// and keeps its slot until its remove, which then leaves no slot; a
    /// new instance empties the monitor even when the controlled agent's id
    /// is the same, and only the new instance's effects show. Fails when
    /// nothing is cleared at the instance change.
    #[test]
    #[allow(clippy::assert_is_empty, reason = "test")]
    fn a_new_instance_leaves_no_ghost_effects() {
        let mut tree = eden_ui::game::test_support::tree([1280, 800]);
        let mut host = EffectHost::default();
        host.set_controlled(&mut tree, Some(5), &NoRows);
        let me = AgentId(5);
        let timed = |skill, buff_id| BuffUpdate::TargetAddTimed {
            agent: me,
            skill: SkillId(skill),
            level: 0,
            buff_id,
            duration: 1.0,
        };
        give(&mut host, timed(10, 1));
        give(&mut host, timed(11, 2));
        host.list.advance(2.0);
        let dims: Vec<f32> = host.list.icons().iter().map(|i| i.alpha).collect();
        assert_eq!(
            dims,
            [eden_client::effects::DIM_ALPHA; 2],
            "expired: dimmed"
        );
        let remove = BuffUpdate::TargetRemove {
            agent: me,
            buff_id: 1,
        };
        give(&mut host, remove);
        let left: Vec<SkillId> = host.list.icons().iter().map(|i| i.skill).collect();
        assert_eq!(left, [SkillId(11)], "the remove leaves no slot");
        host.morale.insert(5, 40);
        host.instance_changed(&mut tree, &NoRows);
        assert_eq!(host.morale_of(5), 100, "the old instance's morale");
        host.set_controlled(&mut tree, Some(5), &NoRows);
        assert!(host.list.icons().is_empty(), "the old instance's effect");
        assert!(host.store.targets(me).is_empty());
        give(&mut host, timed(12, 1));
        let now: Vec<SkillId> = host.list.icons().iter().map(|i| i.skill).collect();
        assert_eq!(now, [SkillId(12)]);
    }

    /// An agent's morale is on its own list, the monitor's or a hero panel's,
    /// whichever came first, and goes at 100 and with the instance.
    ///
    /// Fails when 100 is kept as a morale, or the panel's list is made anew at
    /// the instance change.
    #[test]
    fn a_morale_is_on_its_agents_list() {
        let mut tree = eden_ui::game::test_support::tree([1280, 800]);
        let mut host = EffectHost::default();
        let morale = |agent, percent| BuffMessage::Morale {
            agent: eden_link::game::BuffAgentId(agent),
            percent,
        };
        host.pump(&mut tree, &[morale(5, 110), morale(9, 85)], &NoRows);
        host.set_controlled(&mut tree, Some(5), &NoRows);
        host.watch(&[9], &NoRows);
        let both = |host: &EffectHost| (host.list.morale, host.watched(9).and_then(|l| l.morale));
        assert_eq!(both(&host), (Some(110), Some(85)));
        host.pump(&mut tree, &[morale(5, 100), morale(9, 70)], &NoRows);
        assert_eq!(both(&host), (None, Some(70)));
        let pop = |host: &EffectHost| host.watched(9).map(|l| l.stat_popped()[0]);
        let before = pop(&host);
        host.instance_changed(&mut tree, &NoRows);
        host.watch(&[9], &NoRows);
        assert_eq!(both(&host), (None, None), "the old instance's");
        host.pump(&mut tree, &[morale(9, 70)], &NoRows);
        assert!(pop(&host) > before, "a pop an open panel can tell");
    }

    /// An agent's minion count is on its own list, the monitor's or a hero
    /// panel's, whichever came first, and goes at 0 and with the instance.
    ///
    /// Fails when `set_stats` is gone from `watch`, `set_controlled` or
    /// `instance_changed`.
    #[test]
    fn a_minion_count_is_on_its_agents_list() {
        let mut tree = eden_ui::game::test_support::tree([1280, 800]);
        let mut host = EffectHost::default();
        let minions = |agent, count| BuffMessage::Minions {
            agent: eden_link::game::BuffAgentId(agent),
            count,
        };
        host.pump(&mut tree, &[minions(5, 3), minions(9, 10)], &NoRows);
        host.set_controlled(&mut tree, Some(5), &NoRows);
        host.watch(&[9], &NoRows);
        let counts = |host: &EffectHost| (host.list.minions, host.watched(9).map(|l| l.minions));
        assert_eq!(counts(&host), (3, Some(10)));
        host.pump(&mut tree, &[minions(9, 0), minions(5, 4)], &NoRows);
        assert_eq!(counts(&host), (4, Some(0)));
        host.set_controlled(&mut tree, Some(6), &NoRows);
        assert_eq!(host.list.minions, 0, "another agent has its own");
        host.set_controlled(&mut tree, Some(5), &NoRows);
        assert_eq!(host.list.minions, 4);
        host.instance_changed(&mut tree, &NoRows);
        assert_eq!(host.list.minions, 0, "the old instance's");
    }

    /// The hard-mode icon stands before every other, whenever it came, and the
    /// foes' counts reach the monitor's list and a hero panel's, and stay when
    /// the controlled agent changes.
    ///
    /// Fails when the icon sorts by the skill's own group, or `vanquish` leaves
    /// out the watched lists.
    #[test]
    fn the_hard_mode_icon_is_first_and_has_the_counts() {
        use eden_client::effects::HARD_MODE_SKILL;
        let mut tree = eden_ui::game::test_support::tree([1280, 800]);
        let mut host = EffectHost::default();
        host.set_controlled(&mut tree, Some(5), &NoRows);
        for (skill, buff_id) in [(SkillId(10), 1), (HARD_MODE_SKILL, 2), (SkillId(11), 3)] {
            let buff = BuffUpdate::TargetAdd {
                agent: AgentId(5),
                source: AgentId(0),
                skill,
                level: 0,
                buff_id,
            };
            give(&mut host, buff);
        }
        let order: Vec<SkillId> = host.list.icons().iter().map(|i| i.skill).collect();
        assert_eq!(order, [HARD_MODE_SKILL, SkillId(10), SkillId(11)]);
        host.watch(&[9], &NoRows);
        host.hard_mode = HardModeTask::Vanquish;
        host.vanquish(&mut tree, (4, 197), None);
        host.set_controlled(&mut tree, Some(6), &NoRows);
        assert_eq!(host.list.vanquish, (4, 197));
        assert_eq!(host.watched(9).map(|l| l.vanquish), Some((4, 197)));
        assert_eq!(host.list.hard_mode, HardModeTask::Vanquish);
        let panel = host.watched(9).map(|l| l.hard_mode);
        assert_eq!(panel, Some(HardModeTask::Vanquish));
    }

    /// A cast then its spirit puts a timed icon of the
    /// skill on the controlled agent's list; the spirit leaving removes it;
    /// the switch off removes it too. Fails when the icon stays after the
    /// spirit left.
    #[test]
    fn a_summoned_spirit_shows_on_the_monitor_until_it_leaves() {
        let mut tree = eden_ui::game::test_support::tree([1280, 800]);
        let mut host = EffectHost::default();
        host.set_controlled(&mut tree, Some(5), &NoRows);
        let bloodsong = SkillId(1253);
        let dur = |_| 30.0;
        host.spirits(&mut tree, &NoRows, true, &[bloodsong], &[], dur);
        assert!(host.list.icons().is_empty(), "the cast alone");
        host.spirits(&mut tree, &NoRows, true, &[], &[(77, 0x4071)], dur);
        let icons: Vec<SkillId> = host.list.icons().iter().map(|i| i.skill).collect();
        assert_eq!(icons, [bloodsong]);
        assert!(
            host.list
                .icons()
                .first()
                .and_then(eden_client::effects::EffectIcon::remaining)
                .is_some(),
            "timed"
        );
        host.spirits(&mut tree, &NoRows, true, &[], &[], dur);
        assert!(host.list.icons().is_empty(), "the spirit left");
        host.spirits(&mut tree, &NoRows, true, &[bloodsong], &[(78, 0x4071)], dur);
        assert_eq!(host.list.icons().len(), 1);
        host.spirits(&mut tree, &NoRows, false, &[], &[(78, 0x4071)], dur);
        assert!(host.list.icons().is_empty(), "the switch off");
    }
}
