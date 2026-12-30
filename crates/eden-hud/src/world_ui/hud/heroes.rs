//! The hero command panels (`eden_ui::game::hero_panel`): one per hero of the player's in the party table, and where each one
//! was last put.
//!
//! - **Rows.** The party's heroes, the ordinal their place in it. A new hero
//!   takes the lowest free of the seven slots (a hero already listed keeps its
//!   own); a hero gone frees its slot.
//! - **State.** The AI mode is `114 HeroActivate`'s, then the `StoC` 98 echo's;
//!   the lock shows locked while `StoC` 99's priority target is non-zero. Nothing
//!   on the panel is predicted.
//! - **Sends.** The mode buttons (`CtoS 21`) and the lock (`CtoS 22`) are
//!   sent on the item path, each with a log
//!   line.
//! - **Open state.** The per-slot window preference `0x37`–`0x39` /
//!   `0x62`–`0x65` row's visible bit: a hero first seen opens its panel only
//!   when its slot's bit is set; the close box closes it (the bit clears) until
//!   its commander button opens it.
//!
//! **GWToolbox's position memory** (`HeroPanelPositionModule`):
//! a panel's Moved records its place
//! by slot and by hero (both maps, always); a panel opening is placed from
//! the map `EdenPref::HeroPanelByHero` picks (by hero by default;
//! GWToolbox defaults to the slot), through
//! `Tree::set_window_rect` before its first draw, or, with nothing stored,
//! records where it is (the slot's own placement). The two maps are kept in Eden's
//! prefs file (`eden_feeds::chat_feed::prefs`, never the server's ACCT prefs) as
//! `HeroPanelSlot` and `HeroPanelHero` lines of `key:x,y` pairs (frame
//! units, top-left); their 150 ms save debounce is not needed (a Moved
//! comes at the drop).
//!
//! Source: the position memory from GWToolbox
//! `HeroPanelPositionModule.cpp`; the rest is the client's behaviour.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use eden_client::game_order::GameOrder;
use eden_client::inventory::ItemOrder;
use eden_client::skillbar::MapKind;
use eden_client::ui_strings::StringKey;
use eden_link::game::ItemMessage;
use eden_ui::game::hero_panel::{
    CommanderAction, CommanderPanel, CommanderView, PANELS, slot_window,
};
use eden_ui::game::skillbar::SkillBarUi;
use eden_ui::game::stat_globe::StatView;
use eden_ui::game::{Notify, Rect, Tree, ViewportId};

/// The by-slot map's key in the prefs file.
const SLOT_KEY: &str = "HeroPanelSlot";
/// The by-hero map's key.
const HERO_KEY: &str = "HeroPanelHero";

/// One hero's row as the host projects it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct HeroRow {
    /// The hero's agent.
    pub agent: u32,
    /// `EHero`.
    pub hero: u32,
    /// The profession tag.
    pub tag: Option<StringKey>,
    /// The name.
    pub name: StringKey,
    /// The health bar.
    pub health: StatView,
    /// The energy bar.
    pub energy: StatView,
    /// What reached the row from the link ([`HeroProbe`]).
    pub probe: HeroProbe,
}

/// What the link gave one hero's panel, reported on each change so the log
/// names the missing input: the health and energy maxima (from `StoC` 159/162,
/// `None` before any for the agent) and the skills on its bar (`218
/// SkillHotKeys`, `None` before one).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct HeroProbe {
    /// The health record's maximum.
    pub health_max: Option<u32>,
    /// The energy record's maximum.
    pub energy_max: Option<u32>,
    /// The bar's filled slots.
    pub skills: Option<usize>,
}

/// An open panel and whose it is.
#[derive(Debug)]
struct Open {
    hero: u32,
    panel: CommanderPanel,
}

/// The panels, the modes and the remembered places.
#[derive(Debug, Default)]
pub(crate) struct HeroHost {
    /// By slot.
    open: BTreeMap<usize, Open>,
    /// Agent → hero behaviour (`114`, then the `98` echo).
    modes: BTreeMap<u32, u32>,
    /// Agent → its priority target (`99`; 0 none): the lock shows locked
    /// while non-zero.
    targets: BTreeMap<u32, u32>,
    /// Agents whose panel the close box hid, or whose slot's row visible bit
    /// was clear when they were first seen.
    closed: BTreeSet<u32>,
    /// The agents in the rows of the last frame that held the account's rows.
    seen: BTreeSet<u32>,
    /// The map's first party is in: its rows (with the account's rows in) were
    /// opened by their slots' bits; a hero first seen after it opens nothing.
    assigned: bool,
    /// GWToolbox's `saved_positions_by_index`.
    by_slot: BTreeMap<u32, [f32; 2]>,
    /// GWToolbox's `saved_positions_by_id`.
    by_hero: BTreeMap<u32, [f32; 2]>,
    /// The prefs file; `None` keeps nothing.
    store: Option<PathBuf>,
    /// The clicks' `21` / `22`, for the host to send.
    orders: Vec<ItemOrder>,
    /// Each agent's last reported [`HeroProbe`].
    probes: BTreeMap<u32, HeroProbe>,
}

impl HeroHost {
    /// A host keeping its places in `store`, loaded now.
    pub(crate) fn with_store(store: Option<PathBuf>) -> Self {
        let mut host = Self::default();
        if let Some(text) = store
            .as_deref()
            .and_then(eden_feeds::chat_feed::prefs::read_text)
        {
            for line in text.lines().map(str::trim) {
                let (key, value) = line.split_once(' ').unwrap_or((line, ""));
                match key {
                    SLOT_KEY => host.by_slot = decode(value),
                    HERO_KEY => host.by_hero = decode(value),
                    _ => {}
                }
            }
        }
        host.store = store;
        host
    }

    /// Another instance: the old one's agents have no mode and no priority
    /// target in it until its own `114` and `99`.
    pub(crate) fn map_loaded(&mut self) {
        self.modes.clear();
        self.targets.clear();
    }

    /// `114`'s mode; `117` drops it.
    #[allow(clippy::collapsible_match, reason = "one arm per hero message")]
    pub(crate) fn pump(&mut self, m: &ItemMessage) {
        match *m {
            ItemMessage::HeroActivate { agent, mode, .. } => {
                self.modes.insert(agent, mode);
            }
            ItemMessage::HeroDeactivate { agent } => {
                self.modes.remove(&agent);
                self.targets.remove(&agent);
            }
            // Both only touch an active hero's record.
            ItemMessage::HeroAiMode { agent, mode } => {
                if let Some(m) = self.modes.get_mut(&agent) {
                    *m = mode;
                }
            }
            ItemMessage::HeroPriorityTarget { agent, target } => {
                if self.modes.contains_key(&agent) {
                    self.targets.insert(agent, target);
                }
            }
            _ => {}
        }
    }

    /// One frame: the panels follow `rows` (party order) on `map`
    /// (the instance type, the skill bars' style); `by_hero` is
    /// `EdenPref::HeroPanelByHero`; `pinning` is pref `0x67`: the panels keep
    /// their pin only while it is set; `snap` is `EdenPref::HeroPanelSnap`
    /// (`CommanderPanel::snap`); `ready`: the tree holds the account's rows, so
    /// a hero first seen opens by its slot's row visible bit (none is decided
    /// before).
    pub(crate) fn frame(
        &mut self,
        tree: &mut Tree,
        rows: &[HeroRow],
        map: MapKind,
        (by_hero, pinning, snap): (bool, bool, bool),
        ready: bool,
    ) {
        // Gone, or now someone else's agent: the slot frees.
        let gone: Vec<usize> = self
            .open
            .iter()
            .filter(|(_, o)| {
                !rows
                    .iter()
                    .any(|r| r.hero == o.hero && r.agent == o.panel.agent())
            })
            .map(|(&slot, _)| slot)
            .collect();
        for slot in gone {
            if let Some(o) = self.open.remove(&slot) {
                o.panel.close(tree);
            }
        }
        self.closed.retain(|a| rows.iter().any(|r| r.agent == *a));
        self.probes
            .retain(|a, _| rows.iter().any(|r| r.agent == *a));
        for row in rows {
            if self.probes.insert(row.agent, row.probe) != Some(row.probe) {
                let p = row.probe;
                eden_base::report::ui_demo_report(&format_args!(
                    "hero panel: agent {} health max {:?}, energy max {:?}, bar skills {:?}",
                    row.agent, p.health_max, p.energy_max, p.skills
                ));
            }
        }
        for (ordinal, row) in (0u32..).zip(rows) {
            let view = CommanderView {
                agent: row.agent,
                ordinal,
                tag: row.tag,
                name: row.name,
                mode: self.modes.get(&row.agent).copied(),
                locked: self.targets.get(&row.agent).is_some_and(|&t| t != 0),
                health: row.health,
                energy: row.energy,
                map,
            };
            if let Some(o) = self.open.values_mut().find(|o| o.hero == row.hero) {
                o.panel.update(tree, &view);
                continue;
            }
            if self.closed.contains(&row.agent) {
                continue;
            }
            // A hero in the map's first party: its slot's panel opens when the
            // slot's row visible bit is set. A hero first seen after it opens
            // nothing. Either way a closed one waits for its commander button.
            // Not before the tree holds the account's rows.
            let index = usize::try_from(ordinal).unwrap_or(usize::MAX);
            if !self.seen.contains(&row.agent) {
                if !ready {
                    continue;
                }
                let kept = !self.assigned
                    && slot_window(index)
                        .and_then(|k| tree.placements().rows.get(&k))
                        .is_some_and(|r| r.visible);
                if !kept {
                    self.closed.insert(row.agent);
                    continue;
                }
            }
            let free = |s: &usize| !self.open.contains_key(s);
            let Some(slot) = Some(index)
                .filter(|s| *s < PANELS && free(s))
                .or_else(|| (0..PANELS).find(free))
            else {
                continue;
            };
            let panel = CommanderPanel::open(tree, slot, &view);
            self.restore(tree, slot, row.hero, &panel, by_hero);
            self.open.insert(
                slot,
                Open {
                    hero: row.hero,
                    panel,
                },
            );
        }
        if ready {
            self.seen = rows.iter().map(|r| r.agent).collect();
            self.assigned |= !rows.is_empty();
        }
        for o in self.open.values() {
            o.panel.show_pin(tree, pinning);
            o.panel.snap(tree, snap);
        }
    }

    /// `RestorePanelPositions` for one panel.
    fn restore(
        &mut self,
        tree: &mut Tree,
        slot: usize,
        hero: u32,
        panel: &CommanderPanel,
        by_hero: bool,
    ) {
        let slot_key = u32::try_from(slot).unwrap_or(u32::MAX);
        let saved = if by_hero {
            self.by_hero.get(&hero)
        } else {
            self.by_slot.get(&slot_key)
        };
        let Some(rect) = tree.rect(panel.window) else {
            return;
        };
        match saved {
            Some(&[x, y]) => {
                let screen = tree.rect(tree.root()).unwrap_or(rect);
                let x = x.clamp(0.0, (screen.w - rect.w).max(0.0));
                let y = y.clamp(0.0, (screen.h - rect.h).max(0.0));
                // The window's row takes it: a resize re-resolves from here.
                tree.set_window_rect(panel.window, Rect::new(x, y, rect.w, rect.h));
            }
            None => self.remember(slot_key, hero, [rect.x, rect.y]),
        }
    }

    /// `RememberPosition`: both maps.
    fn remember(&mut self, slot: u32, hero: u32, at: [f32; 2]) {
        self.by_slot.insert(slot, at);
        if hero != 0 {
            self.by_hero.insert(hero, at);
        }
    }

    /// A notify on a panel: a Moved is remembered and saved; a click is
    /// queued ([`Self::take_orders`]). `true` when taken.
    pub(crate) fn on_notify(
        &mut self,
        tree: &mut Tree,
        notify: Notify,
        selected: Option<u32>,
    ) -> bool {
        if let Notify::Moved(id) = notify {
            let Some((&slot, hero)) = self
                .open
                .iter()
                .find(|(_, o)| o.panel.window == id)
                .map(|(s, o)| (s, o.hero))
            else {
                return false;
            };
            if let Some(r) = tree.rect(id) {
                self.remember(u32::try_from(slot).unwrap_or(u32::MAX), hero, [r.x, r.y]);
                self.save();
            }
            return true;
        }
        let Some((&slot, action)) = self
            .open
            .iter()
            .find_map(|(s, o)| o.panel.action(notify).map(|a| (s, a)))
        else {
            return false;
        };
        match action {
            CommanderAction::AiMode { agent, mode } => {
                tracing::info!(agent, mode, "hero AI mode (CtoS 21) sent");
                self.orders
                    .push(ItemOrder::Game(GameOrder::CommandAiMode { agent, mode }));
            }
            CommanderAction::Lock { agent, locked } => {
                // A locked hero unlocks; else the active selection.
                let target = if locked { 0 } else { selected.unwrap_or(0) };
                tracing::info!(agent, target, "hero priority target (CtoS 22) sent");
                self.orders
                    .push(ItemOrder::Game(GameOrder::CommandAiPriorityTarget {
                        agent,
                        target,
                    }));
            }
            CommanderAction::Closed { agent } => {
                self.closed.insert(agent);
                if let Some(o) = self.open.remove(&slot) {
                    o.panel.close(tree);
                }
            }
        }
        true
    }

    /// A press on an open panel's skill bar: the hero and the slot.
    fn skill_pressed(&self, notify: Notify) -> Option<(u32, u8)> {
        self.open
            .values()
            .find_map(|o| o.panel.skill_pressed(notify))
    }

    /// Whether `agent`'s commander panel is open.
    pub(crate) fn is_open(&self, agent: u32) -> bool {
        self.open.values().any(|o| o.panel.agent() == agent)
    }

    /// The party window's commander button: an open panel closes
    /// (as its close box, Assumed), a closed one opens at the next frame.
    pub(crate) fn toggle(&mut self, tree: &mut Tree, agent: u32) {
        if let Some(slot) = self
            .open
            .iter()
            .find(|(_, o)| o.panel.agent() == agent)
            .map(|(&s, _)| s)
        {
            tracing::info!(agent, "hero commander button: panel closed");
            self.closed.insert(agent);
            if let Some(o) = self.open.remove(&slot) {
                o.panel.close(tree);
            }
        } else {
            tracing::info!(agent, "hero commander button: panel opened");
            self.closed.remove(&agent);
        }
    }

    /// Each open panel's portrait scene and hero agent.
    pub(crate) fn dolls(&self) -> Vec<(ViewportId, u32)> {
        self.open
            .values()
            .map(|o| (o.panel.doll(), o.panel.agent()))
            .collect()
    }

    /// The heroes whose panel is open.
    pub(crate) fn open_heroes(&self) -> Vec<u32> {
        self.open.values().map(|o| o.panel.agent()).collect()
    }

    /// `agent`'s effects row from its list, when its panel is open.
    pub(crate) fn set_effects(
        &mut self,
        tree: &mut Tree,
        agent: u32,
        list: &eden_client::effects::EffectList,
        rows: &dyn eden_client::skillbar::SkillRows,
    ) {
        if let Some(o) = self.open.values_mut().find(|o| o.panel.agent() == agent) {
            o.panel.set_effects(tree, list, rows);
        }
    }

    /// Every open panel's upkeep row from the source store: the buffs its hero
    /// maintains, their tips naming the targets by `name`.
    pub(crate) fn set_upkeeps(
        &mut self,
        tree: &mut Tree,
        store: &eden_client::buffs::BuffStore,
        skills: Option<&eden_client::skill::SkillData>,
        name: impl Fn(u32) -> Option<StringKey>,
    ) {
        for o in self.open.values_mut() {
            o.panel.set_upkeep(tree, store, skills.cloned());
            o.panel
                .upkeep_row()
                .name_targets(tree, |agent| name(agent.0));
        }
    }

    /// The upkeep rows' clicks since the last call, as the upkeep
    /// monitor's (`alive`: whether the agent is there).
    pub(crate) fn take_upkeep_actions(
        &mut self,
        tree: &mut Tree,
        alive: impl Fn(u32) -> bool,
    ) -> Vec<eden_client::buffs::UpkeepAction> {
        self.open
            .values()
            .flat_map(|o| {
                o.panel
                    .upkeep_row()
                    .take_actions(tree, false, |a| alive(a.0))
            })
            .collect()
    }

    /// Each open panel's skill bar, for the skill host's sync.
    pub(crate) fn bars_mut(&mut self) -> impl Iterator<Item = &mut SkillBarUi> {
        self.open.values_mut().map(|o| o.panel.bar_mut())
    }

    /// The orders since the last call.
    pub(crate) fn take_orders(&mut self) -> Vec<ItemOrder> {
        std::mem::take(&mut self.orders)
    }

    /// OURS: an agent's priority target, 0 for none.
    pub(super) fn target(&self, agent: u32) -> u32 {
        self.targets.get(&agent).copied().unwrap_or(0)
    }

    /// `agent`'s AI mode as the server last said (`114` / `98`).
    pub(crate) fn mode(&self, agent: u32) -> Option<u32> {
        self.modes.get(&agent).copied()
    }

    /// No panel has a remembered place any more.
    pub(super) fn forget_places(&mut self) {
        self.by_slot.clear();
        self.by_hero.clear();
        self.save();
    }

    /// Writes both maps into the prefs file.
    fn save(&self) {
        let Some(path) = self.store.as_deref() else {
            return;
        };
        eden_feeds::chat_feed::prefs::write_key(path, SLOT_KEY, &encode(&self.by_slot));
        eden_feeds::chat_feed::prefs::write_key(path, HERO_KEY, &encode(&self.by_hero));
    }
}

impl super::HudHost {
    /// A press on a commander panel's skill bar: the hero and the slot.
    pub fn hero_skill_pressed(&self, notify: Notify) -> Option<(u32, u8)> {
        self.heroes.skill_pressed(notify)
    }
}

/// `key:x,y` pairs, space-separated.
fn encode(map: &BTreeMap<u32, [f32; 2]>) -> String {
    map.iter()
        .map(|(k, [x, y])| format!("{k}:{x},{y}"))
        .collect::<Vec<_>>()
        .join(" ")
}

/// [`encode`]'s inverse; a malformed pair is skipped.
fn decode(value: &str) -> BTreeMap<u32, [f32; 2]> {
    value
        .split_whitespace()
        .filter_map(|pair| {
            let (k, xy) = pair.split_once(':')?;
            let (x, y) = xy.split_once(',')?;
            let at = [x.parse::<f32>().ok()?, y.parse::<f32>().ok()?];
            at.iter()
                .all(|v| v.is_finite())
                .then_some((k.parse().ok()?, at))
        })
        .collect()
}

/// A row with nothing known of its hero but who it is.
#[cfg(test)]
fn hero_row(agent: u32, hero: u32) -> HeroRow {
    HeroRow {
        agent,
        hero,
        tag: None,
        name: eden_client::ui_strings::StringKey::Id(0),
        health: eden_ui::game::stat_globe::StatView::unavailable(),
        energy: eden_ui::game::stat_globe::StatView::unavailable(),
        probe: HeroProbe::default(),
    }
}

/// A tree whose seven slot rows have their visible bit set (every panel
/// left open), or clear for the slots in `closed`.
#[cfg(test)]
fn tree_with_slots(closed: &[usize]) -> Tree {
    let mut tree = eden_ui::game::test_support::tree([1280, 720]);
    let mut file = tree.placements().clone();
    for slot in 0..PANELS {
        if let Some(key) = slot_window(slot) {
            let row = eden_ui::game::WindowPlacement::reset(!closed.contains(&slot));
            file.rows.insert(key, row);
        }
    }
    tree.apply_placements(&file);
    tree
}

#[cfg(test)]
fn kept_tree() -> Tree {
    tree_with_slots(&[])
}

/// Sets every slot row's visible bit, the rest of each row kept.
#[cfg(test)]
fn keep_slots(tree: &mut Tree) {
    let mut file = tree.placements().clone();
    for key in (0..PANELS).filter_map(slot_window) {
        file.rows
            .entry(key)
            .and_modify(|r| r.visible = true)
            .or_insert(eden_ui::game::WindowPlacement::reset(true));
    }
    tree.apply_placements(&file);
}

/// The open rule: each hero of the map's first party opens its panel only when
/// its slot's row visible bit is set, and none before the tree holds the
/// account's rows; a hero added mid-map opens nothing; a closed one opens by
/// its commander button. Catches a panel opened with its slot's bit clear,
/// before the account's rows, or for a mid-map joiner.
#[cfg(test)]
mod reopen_tests {

    use super::{HeroHost, MapKind, hero_row, tree_with_slots};

    /// Another instance: an agent id used again has neither the old one's mode
    /// nor its priority target.
    #[test]
    fn a_new_instance_has_no_priority_targets() {
        let mut host = HeroHost::default();
        host.modes.insert(5, 1);
        host.pump(&super::ItemMessage::HeroPriorityTarget {
            agent: 5,
            target: 9,
        });
        assert_eq!(host.targets.get(&5), Some(&9));
        host.map_loaded();
        assert!(host.modes.is_empty() && host.targets.is_empty());
    }

    #[test]
    fn a_heros_panel_reopens_by_its_slots_row_visible_bit() {
        let mut tree = tree_with_slots(&[0, 2]);
        let mut host = HeroHost::default();
        let rows = [hero_row(30, 5), hero_row(31, 6), hero_row(32, 7)];
        let flags = (false, false, false);
        host.frame(&mut tree, &rows, MapKind::Outpost, flags, false);
        assert!(host.open.is_empty(), "not before the account's rows");
        host.frame(&mut tree, &rows, MapKind::Outpost, flags, true);
        let open: Vec<_> = host.open.iter().map(|(&s, o)| (s, o.hero)).collect();
        assert_eq!(open, [(1, 6)], "slot 1 alone was left open");
        assert!(!host.is_open(30) && host.is_open(31) && !host.is_open(32));
        host.frame(&mut tree, &rows, MapKind::Outpost, flags, true);
        assert_eq!(host.open.len(), 1, "a closed one stays closed");
        host.toggle(&mut tree, 30);
        host.frame(&mut tree, &rows, MapKind::Outpost, flags, true);
        assert!(host.is_open(30), "its commander button opens it");
        // A hero added mid-map opens nothing, its slot's bit set or not.
        let joined = [
            hero_row(30, 5),
            hero_row(31, 6),
            hero_row(32, 7),
            hero_row(33, 8),
        ];
        host.frame(&mut tree, &joined, MapKind::Outpost, flags, true);
        assert!(!host.is_open(33), "the hero add opens no panel");
        host.toggle(&mut tree, 33);
        host.frame(&mut tree, &joined, MapKind::Outpost, flags, true);
        assert!(host.is_open(33), "its commander button opens it");
    }
}

/// GWToolbox's `HeroPanelPositionModule` (`saved_positions_by_id` /
/// `_by_index`, `RememberPosition`, `RestorePanelPositions`) through the
/// host: two heroes, their panels moved, the party reordered.
#[cfg(test)]
mod position_tests {
    use std::path::PathBuf;

    use eden_client::options::{EdenPref, OptionsPrefs, PrefId};
    use eden_ui::game::{FrameId, Notify, Rect, Tree};

    use super::{HeroHost, HeroRow, MapKind, hero_row};

    /// Two `EHero`s and their agents.
    const A: (u32, u32) = (5, 30);
    const B: (u32, u32) = (17, 31);

    fn tree() -> Tree {
        super::kept_tree()
    }

    /// One frame of the party `heroes`, in party order, every slot left open; a party
    /// with a new hero is a map load's first party (a hero added mid-map opens nothing).
    fn party(host: &mut HeroHost, tree: &mut Tree, heroes: &[(u32, u32)], by_hero: bool) {
        super::keep_slots(tree);
        if heroes.iter().any(|&(_, agent)| !host.seen.contains(&agent)) {
            host.assigned = false;
        }
        let rows: Vec<HeroRow> = heroes
            .iter()
            .map(|&(hero, agent)| hero_row(agent, hero))
            .collect();
        host.frame(tree, &rows, MapKind::Outpost, (by_hero, false, false), true);
    }

    /// Hero `hero`'s open panel: its slot and window.
    fn panel(host: &HeroHost, hero: u32) -> (usize, FrameId) {
        host.open
            .iter()
            .find(|(_, o)| o.hero == hero)
            .map(|(&slot, o)| (slot, o.panel.window))
            .expect("the hero's panel is open")
    }

    fn at(tree: &Tree, window: FrameId) -> [f32; 2] {
        tree.rect(window).map(|r| [r.x, r.y]).expect("the panel")
    }

    /// The user drags `hero`'s panel to `to` and drops it.
    fn drag(host: &mut HeroHost, tree: &mut Tree, hero: u32, to: [f32; 2]) {
        let (_, window) = panel(host, hero);
        let r = tree.rect(window).expect("the panel");
        tree.set_window_rect(window, Rect::new(to[0], to[1], r.w, r.h));
        assert!(host.on_notify(tree, Notify::Moved(window), None));
    }

    /// Party A, B with both panels moved, then the party empties and comes
    /// back as B, A: the slots swap.
    fn swap(host: &mut HeroHost, tree: &mut Tree, by_hero: bool) {
        party(host, tree, &[A, B], by_hero);
        assert_eq!((panel(host, A.0).0, panel(host, B.0).0), (0, 1));
        drag(host, tree, A.0, [500.0, 300.0]);
        drag(host, tree, B.0, [100.0, 500.0]);
        party(host, tree, &[], by_hero);
        assert!(host.open.is_empty());
        party(host, tree, &[B, A], by_hero);
        assert_eq!((panel(host, B.0).0, panel(host, A.0).0), (0, 1));
    }

    /// By hero, each panel follows its hero to its new
    /// slot.
    ///
    /// Fails when `restore` reads the by-slot map in both modes.
    #[test]
    fn by_hero_each_panel_follows_its_hero_across_slots() {
        let mut tree = tree();
        let mut host = HeroHost::default();
        swap(&mut host, &mut tree, true);
        assert_eq!(at(&tree, panel(&host, A.0).1), [500.0, 300.0]);
        assert_eq!(at(&tree, panel(&host, B.0).1), [100.0, 500.0]);
    }

    /// By slot (GWToolbox's default, the client's own), unchanged: the slot
    /// keeps its place, whoever is in it.
    ///
    /// Fails when `restore` reads the by-hero map in both modes.
    #[test]
    fn by_slot_each_slot_keeps_its_place() {
        let mut tree = tree();
        let mut host = HeroHost::default();
        swap(&mut host, &mut tree, false);
        assert_eq!(at(&tree, panel(&host, B.0).1), [500.0, 300.0], "slot 0");
        assert_eq!(at(&tree, panel(&host, A.0).1), [100.0, 500.0], "slot 1");
    }

    /// A hero seen for the first time keeps the slot's placement and is
    /// learned, in both maps (`RememberPosition` on a miss).
    ///
    /// Fails when a miss is not remembered.
    #[test]
    fn a_hero_seen_first_keeps_the_slots_place_and_is_learned() {
        let mut tree = tree();
        let mut host = HeroHost::default();
        party(&mut host, &mut tree, &[A], true);
        let place = at(&tree, panel(&host, A.0).1);
        let screen = tree.rect(tree.root()).map(|r| [r.w, r.h]).expect("root");
        let default = eden_ui::game::hero_panel::default_rect(0, screen);
        assert_eq!(place, [default.x, default.y], "the slot's placement");
        assert_eq!(host.by_hero.get(&A.0), Some(&place));
        assert_eq!(host.by_slot.get(&0), Some(&place));
    }

    /// Both maps stay current whatever the mode: a drag in hero mode places
    /// the slot in slot mode, and a drag in slot mode places the hero in
    /// hero mode.
    ///
    /// Fails when `remember` keeps only the by-slot map.
    #[test]
    fn a_mode_switch_finds_both_maps_current() {
        let mut tree = tree();
        let mut host = HeroHost::default();
        party(&mut host, &mut tree, &[A], true);
        drag(&mut host, &mut tree, A.0, [400.0, 200.0]);
        assert_eq!(host.by_slot.get(&0), Some(&[400.0, 200.0]));
        party(&mut host, &mut tree, &[], true);
        party(&mut host, &mut tree, &[B], false);
        assert_eq!(at(&tree, panel(&host, B.0).1), [400.0, 200.0], "slot 0");
        drag(&mut host, &mut tree, B.0, [200.0, 100.0]);
        assert_eq!(host.by_hero.get(&B.0), Some(&[200.0, 100.0]));
        party(&mut host, &mut tree, &[], false);
        party(&mut host, &mut tree, &[A, B], true);
        assert_eq!(at(&tree, panel(&host, A.0).1), [400.0, 200.0]);
        assert_eq!(at(&tree, panel(&host, B.0).1), [200.0, 100.0]);
    }

    /// Both maps go to Eden's prefs file at a drop and come back from it.
    ///
    /// Fails when `decode` returns nothing.
    #[test]
    fn the_places_round_trip_through_the_prefs_file() {
        let dir: PathBuf =
            std::env::temp_dir().join(format!("eden-hero-places-{}", std::process::id()));
        let path = dir.join("prefs.toml");
        let _ = std::fs::remove_file(&path);
        let mut tree = tree();
        let mut host = HeroHost::with_store(Some(path.clone()));
        party(&mut host, &mut tree, &[A, B], true);
        drag(&mut host, &mut tree, A.0, [321.5, 123.25]);
        let again = HeroHost::with_store(Some(path.clone()));
        assert_eq!(again.by_hero, host.by_hero);
        assert_eq!(again.by_slot, host.by_slot);
        assert_eq!(again.by_hero.get(&A.0), Some(&[321.5, 123.25]));
        assert_eq!(again.by_slot.get(&0), Some(&[321.5, 123.25]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The mouse drags `window`'s caption until its top-left is at `to` and
    /// drops it; the notifies go to the host.
    fn mouse_drag(host: &mut HeroHost, tree: &mut Tree, window: FrameId, to: [f32; 2]) {
        use eden_ui::game::GameInput;
        let r = tree.abs_rect(window).expect("the panel");
        let k = tree.scale().px_per_unit;
        let grab = [(r.x + r.w * 0.5) * k, (r.y + 6.0) * k];
        let drop = [grab[0] + (to[0] - r.x) * k, grab[1] + (to[1] - r.y) * k];
        let mut notes = tree.input(GameInput::PointerMoved(grab));
        for (pos, pressed) in [(grab, true), (drop, false)] {
            if !pressed {
                notes.extend(tree.input(GameInput::PointerMoved(pos)));
            }
            notes.extend(tree.input(GameInput::PointerButton {
                pos,
                primary: true,
                pressed,
            }));
        }
        for n in notes {
            host.on_notify(tree, n, None);
        }
    }

    /// Snapping is off by default. On, B dropped near A's bottom snaps flush
    /// under it and the two join; a drag of A then moves both, and both
    /// places are remembered. Off, B lands where the cursor put it.
    ///
    /// Fails when `frame` never calls `CommanderPanel::snap`.
    #[test]
    fn snapped_panels_join_and_the_stack_moves_and_is_remembered() {
        let prefs = OptionsPrefs::new();
        assert_eq!(prefs.get(PrefId::Eden(EdenPref::HeroPanelSnap)), 0);
        for snap in [false, true] {
            let mut tree = tree();
            let mut host = HeroHost::default();
            let rows = [hero_row(A.1, A.0), hero_row(B.1, B.0)];
            host.frame(
                &mut tree,
                &rows,
                MapKind::Outpost,
                (true, false, snap),
                true,
            );
            let (a, b) = (panel(&host, A.0).1, panel(&host, B.0).1);
            let ra = tree.rect(a).expect("A");
            mouse_drag(&mut host, &mut tree, b, [ra.x + 4.0, ra.bottom() + 5.0]);
            host.frame(
                &mut tree,
                &rows,
                MapKind::Outpost,
                (true, false, snap),
                true,
            );
            let joined = |host: &HeroHost, tree: &mut Tree, hero: u32| {
                host.open
                    .values()
                    .find(|o| o.hero == hero)
                    .map(|o| o.panel.joined(tree))
            };
            if !snap {
                assert_eq!(at(&tree, b), [ra.x + 4.0, ra.bottom() + 5.0], "off");
                assert_eq!(joined(&host, &mut tree, B.0), Some([false; 2]));
                continue;
            }
            assert_eq!(at(&tree, b), [ra.x, ra.bottom()], "flush under A");
            assert_eq!(joined(&host, &mut tree, A.0), Some([false, true]));
            assert_eq!(joined(&host, &mut tree, B.0), Some([true, false]));
            mouse_drag(&mut host, &mut tree, a, [ra.x + 30.0, ra.y + 20.0]);
            let under = [ra.x + 30.0, ra.bottom() + 20.0];
            assert_eq!(at(&tree, b), under, "the stack moved");
            assert_eq!(host.by_hero.get(&B.0), Some(&under), "and is remembered");
        }
    }
}

#[cfg(test)]
mod pin_tests {

    use super::{HeroHost, MapKind, hero_row};

    /// The hero panels keep their pin only while pref `0x67` is set.
    /// **Fails if** the panel keeps its pin with dialog pinning off.
    #[test]
    fn the_hero_panels_pin_follows_dialog_pinning() {
        let mut tree = super::kept_tree();
        let mut host = HeroHost::default();
        let rows = [hero_row(30, 1)];
        for pinning in [false, true] {
            host.frame(
                &mut tree,
                &rows,
                MapKind::Outpost,
                (false, pinning, false),
                true,
            );
            let pin = host
                .open
                .values()
                .next()
                .map(|o| o.panel.pin_shown(&mut tree));
            assert_eq!(pin, Some(pinning), "pinning {pinning}");
        }
    }
}
