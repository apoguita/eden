//! The party feed: the game link's party messages into `eden-client`'s
//! membership (`PartyTable`) and the party window (`eden_ui::game::party`), and
//! the window's clicks out as party commands.
//!
//! As the chat feed does (`crate::chat_feed`): [`PartyInbox`] carries the
//! link's [`PartyEvent`]s and the class records' player → agent pairs from
//! the session worker to the UI thread; [`update`] copies one link message
//! into an [`eden_client::party::PartyUpdate`] field for field;
//! [`PartyHost`] keeps the table and projects the local party into a
//! `PartyView`.
//!
//! Eden's: the window opens with the first party that holds the local
//! player (the client's party frame is a HUD window shown in outposts;
//! its visibility pref is not read). A bar is named by its agent's tag text (the name
//! tags' records) and fills with the placeholder bar (no status records yet); no
//! profession tag (`166 NotifyProfessions` per agent is still to come). The party
//! size is the map's mission data row. `183 Professions` (the profession manager) is
//! kept apart from `166`: it feeds the Skills window's professions
//! (`PartyHost::professions_of`), never a bar's tag.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use eden_client::agent_stats::AgentStats;
use eden_client::party::PartyTable;
use eden_client::session::flow::PartyCommand;
use eden_client::ui_strings::{StringKey, StringService, WireText};
use eden_link::game::{ItemMessage, PartyEvent, PartyMessage};
use eden_ui::game::Tree;
use eden_ui::game::item_drop::DropConfirm;
use eden_ui::game::party::{BarFill, InviteTarget, MemberSelection, PartyWindow};

use invites::InviteFor;
pub use invites::{INVITE_DEBOUNCE, InviteDebounce, InviteParties};
pub use link::update;

mod battle;
pub mod client_party;
pub mod henchmen;
mod invites;
mod link;
mod roster;
mod select_mission;
pub mod sort;
pub mod toast_trigger;
mod window;

/// The local switch for the mission button: the pre-update client's, in
/// the party window, unless `0` (the modern separate frame, the mission start
/// frame, is not built).
const ENTER_LEGACY_ENV: &str = "EDEN_PARTY_ENTER_LEGACY";

/// The local override of where the mission button goes
/// ([`ENTER_LEGACY_ENV`]): `Some(true)` the party window, `Some(false)` its
/// own frame, `None` (unset) pref flag `0x6d` decides (the game view's
/// party show).
fn enter_override() -> Option<bool> {
    static ON: std::sync::OnceLock<Option<bool>> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var(ENTER_LEGACY_ENV)
            .ok()
            .map(|v| v.trim() != "0")
    })
}

/// The inbox's bound: the link's own ([`eden_link::game::MAX_QUEUED_PARTY_EVENTS`]).
const MAX_INBOX: usize = eden_link::game::MAX_QUEUED_PARTY_EVENTS;

/// One item on its way to the UI thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartyFeedItem {
    /// A link party event.
    Event(PartyEvent),
    /// `166 NotifyProfessions`: an agent's professions (the tag).
    Professions {
        /// The agent.
        agent: u32,
        /// Primary.
        primary: u8,
        /// Secondary.
        secondary: u8,
    },
    /// `183 Professions`: the profession manager's record (the primary profession /
    /// `…Secondary`, what the Skills window reads), apart from `166`'s tag.
    CharProfessions {
        /// The agent.
        agent: u32,
        /// Primary.
        primary: u8,
        /// Secondary.
        secondary: u8,
    },
    /// The map's mission data type and flags (the mission
    /// button), from the shell each frame.
    Mission {
        /// The instance's map type.
        kind: u32,
        /// The mission flags.
        flags: u32,
    },
    /// The map's id, from the shell each frame: the party sort's rule
    /// ([`sort`]).
    Map {
        /// The map id.
        id: u32,
    },
    /// `405 LoadMap`'s server time (a UTC `FILETIME`), carried with this feed
    /// for the HUD clock (`crate::world_ui::hud`).
    ServerTime {
        /// The `FILETIME`.
        filetime: u64,
    },
    /// `89 ClassPlayer`: the player's agent.
    PlayerAgent {
        /// The player id.
        player: u32,
        /// Its agent.
        agent: u32,
    },
    /// An agent's equip slot 0, the hands (`109`/`110`/`111`), carried with this feed for the HUD's Bundle button
    /// (`crate::world_ui::hud`). `item` 0: empty.
    HeldItem {
        /// The agent.
        agent: u32,
        /// The item in slot 0.
        item: u32,
    },
    /// `47 UpdateTeamToken` with the agent's tagged model
    /// id, carried with this feed for the Objective Timer
    /// (`AgentUpdateAllegiance`, `crate::world_ui::hud`).
    TeamToken {
        /// The agent's model id (`32 Create`'s field 1).
        model: u32,
        /// The new token.
        token: u32,
    },
    /// `113`, `62` and the levels: the instance's henchmen.
    Henchman(henchmen::HenchmanFact),
}

/// The bounded queue between the session worker and the UI thread.
#[derive(Clone, Debug, Default)]
pub struct PartyInbox(std::sync::Arc<std::sync::Mutex<VecDeque<PartyFeedItem>>>);

impl PartyInbox {
    /// Appends items (the session side); past [`MAX_INBOX`] the oldest go.
    pub fn extend(&self, items: impl IntoIterator<Item = PartyFeedItem>) {
        let Ok(mut queue) = self.0.lock() else {
            return;
        };
        for item in items {
            if queue.len() >= MAX_INBOX {
                queue.pop_front();
            }
            queue.push_back(item);
        }
    }

    /// Takes everything queued (the UI side).
    pub fn take(&self) -> Vec<PartyFeedItem> {
        self.0.lock().map_or_default(|mut q| q.drain(..).collect())
    }
}

/// The form-parties test's mission flag
/// (the mission's flags `& 0x80000`: no parties form here, e.g. a `PvP`
/// outpost).
const NO_PARTIES_FLAG: u32 = 0x8_0000;

/// The offline flow's party (invented, `eden_client::session::
/// flow::mock::MOCK_HEROES`): `player_agent` controlled and named player 1, one
/// membership stream holding that player and the seven mock heroes, and every
/// member's professions. What a live link's `409`, `89`,
/// `466`/`459`/`450`/`467` and `166` would carry; the Inventory's and the
/// Skills window's posse rows both read it through [`PartyHost::my_heroes`].
pub fn mock_party(player_agent: u32) -> Vec<PartyFeedItem> {
    use eden_client::session::flow::mock::{
        MOCK_HEROES, MOCK_PARTY, MOCK_PLAYER_ID, MOCK_PLAYER_PROFESSIONS,
    };
    let party = MOCK_PARTY;
    let player = u16::try_from(MOCK_PLAYER_ID).unwrap_or(1);
    let event = |m| PartyFeedItem::Event(PartyEvent::Message(m));
    let mut items = vec![
        PartyFeedItem::Event(PartyEvent::Controlled(player_agent)),
        PartyFeedItem::PlayerAgent {
            player: MOCK_PLAYER_ID,
            agent: player_agent,
        },
        PartyFeedItem::Professions {
            agent: player_agent,
            primary: MOCK_PLAYER_PROFESSIONS.0,
            secondary: MOCK_PLAYER_PROFESSIONS.1,
        },
        event(PartyMessage::MembershipBegin { party }),
        event(PartyMessage::MemberAdd {
            party,
            player,
            // In the world.
            flags: 1,
        }),
    ];
    for (agent, hero, primary, secondary) in MOCK_HEROES {
        items.push(event(PartyMessage::HeroAdd {
            party,
            owner: player,
            agent: u16::try_from(agent).unwrap_or(0),
            hero,
            level: 20,
        }));
        items.push(PartyFeedItem::Professions {
            agent,
            primary,
            secondary,
        });
    }
    items.push(event(PartyMessage::MembershipEnd { party }));
    // `458 Leadership {1}`: the player leads the mock party.
    items.push(event(PartyMessage::Leadership { leader: 1 }));
    items
}

/// The character client's player parties, the third party notion:
/// `177 PlayerParty {player, party}` and `176 PartyInfo {party, value}`. The
/// consider colour colours a player in an outpost by the player's party info
/// value being over 1: this value, not the party window's member count.
#[derive(Debug, Default)]
struct CharParties {
    /// Player → its party (`177`).
    party_of: BTreeMap<u32, u32>,
    /// Party → its `176` value.
    info: BTreeMap<u32, u32>,
}

impl CharParties {
    /// `176` / `177`; `true` when it was one.
    fn pump(&mut self, m: &ItemMessage) -> bool {
        use eden_link::game::CharacterMisc;
        match *m {
            ItemMessage::Service(CharacterMisc::PlayerParty {
                values: [player, party],
            }) => {
                self.party_of.insert(u32::from(player), u32::from(party));
                true
            }
            ItemMessage::Service(CharacterMisc::PartyInfo { party, value }) => {
                self.info.insert(u32::from(party), u32::from(value));
                true
            }
            _ => false,
        }
    }

    /// The size of the party `player` leads (a party's number is its
    /// leader's player number), if both messages arrived.
    fn led(&self, player: u32) -> Option<u32> {
        (self.party_of.get(&player) == Some(&player))
            .then(|| self.info.get(&player).copied())
            .flatten()
    }

    /// The player's party info value, if both messages arrived.
    fn size(&self, player: u32) -> Option<u32> {
        self.party_of
            .get(&player)
            .and_then(|party| self.info.get(party))
            .copied()
    }
}

/// The table, what it needs from the session, and the window.
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools, reason = "independent host latches")]
pub struct PartyHost {
    table: PartyTable,
    /// `34 Reporter`'s agent; the last instance's until this one names its
    /// own ([`Self::reported`]).
    controlled: Option<u32>,
    /// This instance's `34` arrived.
    reported: bool,
    /// Player id → agent, from the class records.
    agents: BTreeMap<u32, u32>,
    /// Agent → its tag name and the name's wire handle key (the name tags'
    /// text). Agent ids are reused across instances, so a different name for
    /// the same id replaces it ([`PartyHost::name_agent`]).
    names: BTreeMap<u32, (WireText, StringKey)>,
    /// The character client's parties
    /// ([`PartyHost::party_size_of`]).
    char_parties: CharParties,
    /// The map's party size (its mission data row), if known.
    party_size: Option<u32>,
    /// The most players a party may have on the map, if known.
    player_limit: Option<u32>,
    window: Option<PartyWindow>,
    /// The mission button's own frame while pref flag `0x6d` is clear.
    mission_frame: Option<eden_ui::game::party::mission_frame::MissionFrame>,
    /// Pref flag `0x6d` (`LegacyMissionStartButton`) as last set.
    legacy_mission: bool,
    /// The Playstyle Restrictions profile keeps Enter
    /// Mission greyed (`mission_entry_blocked`).
    mission_blocked: bool,
    /// The flag changed: the next [`Self::relayout`] re-projects.
    reproject: bool,
    /// The forms file, which places the window (`GmView-Party`).
    forms: Option<eden_client::ui_forms::UiForms>,
    /// Commands the window asked for since the last call.
    commands: Vec<PartyCommand>,
    /// The Select Mission dialog (`select_mission`).
    select: select_mission::SelectHost,
    /// The battle list, the registration and the guide (`battle`).
    battle: battle::BattleHost,
    /// Heroes picked in the hero picker since the last call.
    hero_adds: Vec<u32>,
    /// The Search button was pressed.
    search_pressed: bool,
    /// Hero agents whose commander button was pressed since the
    /// last call.
    commander_toggles: Vec<u32>,
    /// The pet agents whose pet button was pressed, not yet taken.
    pet_toggles: Vec<u32>,
    /// Every agent's health and status.
    stats: AgentStats,
    /// The other teams' players among the agents last seen
    /// ([`Self::set_other_teams`]).
    other_teams: BTreeSet<u32>,
    /// Agent → the dagger combo state the player holds on it
    /// (the combo state), non-zero only ([`PartyHost::set_combo`]).
    combo: BTreeMap<u32, u8>,
    /// Agent → (primary, secondary) profession (`166`).
    professions: BTreeMap<u32, (u8, u8)>,
    /// Agent → (primary, secondary) in the profession manager (`183`).
    char_professions: BTreeMap<u32, (u8, u8)>,
    /// The last [`PartyHost::advance`].
    last_tick: Option<std::time::Instant>,
    /// The last `+` press.
    invite_press: InviteDebounce,
    /// The map's mission type and flags ([`PartyFeedItem::Mission`]).
    mission: Option<(u32, u32)>,
    /// Hard mode as the server last said (`446`): what the toggle shows. The
    /// click's optimistic write (`HardModeSet`) is not shown, as in the client.
    hard_mode: bool,
    /// The hard-mode-allowed test (`StoC 112`): false until the
    /// server says (Assumed: the client starts at false too).
    hard_mode_allowed: bool,
    /// The `485 SelectWarning` dialog ([`PartyHost::select_warning`]).
    warning: Option<DropConfirm>,
    /// Hero id → (primary, secondary, level): the hero manager's hero data rows
    /// (`115`/`116`), the hero bars' tag when `166` named no professions for
    /// the hero's agent.
    hero_data: BTreeMap<u32, (u8, u8, u8)>,
    /// Hero id → the row's model words: its doll
    /// (`eden_client::party::hero_doll_kind`).
    hero_models: BTreeMap<u32, (u32, u32)>,
    /// Hero id → a mercenary hero's own name (`116`'s name, when not empty):
    /// the name the player gave that character.
    merc_names: BTreeMap<u32, String>,
    /// The hero-disabled test (`118`/`119`): the hero picker leaves these
    /// out (the client greys them; Eden's drop list has no disabled rows).
    disabled_heroes: std::collections::BTreeSet<u32>,
    /// The manual target ([`PartyHost::set_selected`]).
    selected: Option<u32>,
    /// The manual target's class flags (`86`'s; 0 for a player or an
    /// unknown class): the character's henchman test's bit ([`PartyHost::invite_target`]).
    selected_class_flags: u32,
    /// What the invite row's target was taken for, and the target
    /// ([`PartyHost::follow_invite_target`]).
    invite_row: Option<(InviteFor, Option<InviteTarget>)>,
    /// The instance type ([`PartyHost::set_instance_map`]); `None`
    /// offline (taken as an outpost).
    instance_map: Option<eden_client::agent_text::filter::MissionMap>,
    /// The instance's henchmen.
    henchmen: henchmen::Henchmen,
    /// GWToolbox's party sort ([`sort`]).
    sort: sort::PartySort,
    /// The toast triggers the party raised
    /// (`toast_trigger::party_trigger`), until taken.
    toast_taps: Vec<eden_client::qol::toast::Trigger>,
    /// The roster's pets and allies
    /// (`eden_ui::game::party::allies`).
    roster: RosterExtras,
    /// The team-display records, agent → its `170` team token, kept once per
    /// agent; a `62` drops one, the map load all.
    team_records: BTreeMap<u32, u32>,
    /// The parties whose invitation arrived (`453`), until
    /// taken (`crate::world_ui::hud::qol_social`).
    invite_taps: Vec<u32>,
    /// GWToolbox's "Tick is a toggle", given to the window.
    tick_toggle: bool,
    /// The window closed by the party toggle ([`Self::toggle`])
    /// until it toggles back or the next instance's party assign re-creates
    /// it.
    closed: bool,
}

/// What sorts the team agents into the roster's sections,
/// and GWToolbox's special NPCs (`eden_client::qol::special_npcs`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RosterExtras {
    /// The pets with pet data (`178 PetAdd` … `179 PetRemove`:
    /// The pet data.
    pub pets: std::collections::BTreeSet<u32>,
    /// Each team agent's class flags (the team-display agent's class), where
    /// the session knows them.
    pub classes: BTreeMap<u32, u32>,
    /// The special NPCs that join as allies, in order.
    pub special: Vec<u32>,
    /// The members' agents that are not in view.
    pub absent: std::collections::BTreeSet<u32>,
}

/// The mission flags' bit that keeps the hero picker away.
const HERO_ADD_BLOCKED: u32 = 0x400_0000;
/// The most heroes a player brings (the hero list hides at it).
const MOST_HEROES: usize = 7;
/// The mission type of a guild hall.
const GUILD_HALL: u32 = 4;

/// The viewpoint checks' party (`crate::world_ui::targeting::viewpoint`).
impl client_party::ClientParty for PartyHost {
    fn has_player(&self, player: u32) -> bool {
        self.client_party()
            .is_some_and(|p| p.players.iter().any(|m| m.player == player))
    }

    fn has_ally(&self, agent: u32) -> bool {
        self.client_party().is_some_and(|p| {
            p.henchmen.iter().any(|h| h.agent == agent) || p.heroes.iter().any(|h| h.agent == agent)
        })
    }
}

impl PartyHost {
    /// The forms file the window is placed by (`PartyWindow::open_placed`).
    pub fn set_forms(&mut self, forms: Option<eden_client::ui_forms::UiForms>) {
        self.forms = forms;
    }

    /// The map's party size, for the title and what a full party hides.
    pub fn set_party_size(&mut self, size: Option<u32>) {
        self.reproject |= size != self.party_size;
        self.party_size = size;
    }

    /// The most players a party may have on the map.
    pub fn set_player_limit(&mut self, limit: Option<u32>) {
        self.reproject |= limit != self.player_limit;
        self.player_limit = limit;
    }

    /// [`Self::set_player_limit`]'s.
    pub const fn map_player_limit(&self) -> Option<u32> {
        self.player_limit
    }

    /// The map's party size (`AreaInfo::max_party_size`).
    pub const fn map_party_size(&self) -> Option<u32> {
        self.party_size
    }

    /// An agent's name as the name tags have it: submitted once per name to
    /// the service; the window's bars show it. `true` when it is new or
    /// changed — an id the last instance gave another agent (the own row
    /// showed that agent's name after explorable → outpost); the old handle
    /// is released.
    pub fn name_agent(&mut self, agent: u32, name: &WireText, service: &mut StringService) -> bool {
        self.henchmen.name(agent);
        if self.names.get(&agent).is_some_and(|(n, _)| n == name) {
            return false;
        }
        let key = StringKey::Wire(service.submit_wire(name.clone()));
        if let Some((_, StringKey::Wire(old))) = self.names.insert(agent, (name.clone(), key)) {
            service.release(old);
        }
        true
    }

    /// A roster bar showing `agent` was pressed (the
    /// outpost's parent notify 7: `PartyWindow::select_member`).
    pub fn select_member(&mut self, tree: &mut Tree, agent: u32) {
        if let Some(window) = self.window.as_mut() {
            window.select_member(tree, agent);
        }
    }

    /// The member kick's send for `member`; a hero
    /// through the agent's hero record's `hero` (the client party's hero
    /// record), `None` when it is not known or past `u16`.
    fn kick_command(&self, member: MemberSelection) -> Option<PartyCommand> {
        match member {
            MemberSelection::Player(p) => Some(PartyCommand::Kick(p)),
            MemberSelection::Henchman(a) => u16::try_from(a).ok().map(PartyCommand::RemoveHenchman),
            MemberSelection::Hero { agent, .. } => {
                let hero = self.table.heroes().find(|h| h.agent == agent)?.hero;
                u16::try_from(hero).ok().map(PartyCommand::HeroDeactivate)
            }
        }
    }

    /// The manual target: the bars showing it draw selected (the ring and
    /// the gold name, the agent status frame's selected look).
    /// `class_flags`: the target's class flags (the HUD's identity), for the
    /// invite row's henchman arm.
    pub fn set_selected(&mut self, tree: &mut Tree, agent: Option<u32>, class_flags: u32) {
        self.selected = agent;
        self.selected_class_flags = class_flags;
        let party = self.target_party();
        if let Some(window) = self.window.as_mut() {
            window.set_target_party(party);
            window.set_selected(tree, agent);
        }
        self.follow_invite_target(tree);
    }

    /// `agent` is in my party: one of its players or its henchmen.
    fn is_member(&self, agent: u32) -> bool {
        self.player_of(agent).map_or_else(
            || self.is_henchman(agent),
            |player| {
                self.me() == Some(player)
                    || self.client_party().is_some_and(|p| p.has_player(player))
            },
        )
    }

    /// The manual target (`GW::Agents::GetTarget`).
    pub const fn selected(&self) -> Option<u32> {
        self.selected
    }

    /// (GWToolbox's Bonds widget): the party window's member
    /// bars, agent and absolute rect, in window order; none while closed.
    pub fn bar_rects(&self, tree: &mut Tree) -> Vec<(u32, eden_ui::game::Rect)> {
        self.window.as_ref().map_or_default(|w| w.bar_rects(tree))
    }

    /// The allies section's bars (`PartyWindow::ally_bar_rects`).
    pub fn ally_bar_rects(&self, tree: &mut Tree) -> Vec<(u32, eden_ui::game::Rect)> {
        self.window
            .as_ref()
            .map_or_default(|w| w.ally_bar_rects(tree))
    }

    /// The map's mission type and flags (the instance's map type,
    /// the mission flags), once the session named the map.
    pub const fn mission_row(&self) -> Option<(u32, u32)> {
        self.mission
    }

    /// The instance's type: the party signal — the
    /// local ready button and the others' ticks — exists only in an outpost
    /// (shown only when ready status is enabled, the agent is the controlled one, the
    /// mission map is 0 and the player is not observing). A change re-projects the
    /// window.
    pub fn set_instance_map(
        &mut self,
        tree: &mut Tree,
        map: Option<eden_client::agent_text::filter::MissionMap>,
    ) {
        if self.instance_map != map {
            self.instance_map = map;
            self.project(tree);
        }
    }

    /// `EdenPref::PartySort`: on sorts the players by `rules` (the Options
    /// party sort list, read live); a change re-projects
    /// the window.
    pub fn set_sort(
        &mut self,
        tree: &mut Tree,
        on: bool,
        rules: Vec<eden_client::party::sort::PartySorting>,
    ) {
        let switched = self.sort.set_on(on);
        if self.sort.set_rules(rules) || switched {
            self.project(tree);
        }
    }

    /// Re-projects the window (a name arrived).
    pub fn refresh(&mut self, tree: &mut Tree) {
        self.project(tree);
    }

    /// The controlled agent once this instance named it: `None` from its
    /// `405` to its `34`, where [`Self::controlled`] is the last instance's.
    pub fn reported_player(&self) -> Option<u32> {
        self.controlled.filter(|_| self.reported)
    }

    /// `34 Reporter`'s agent, if one arrived (the skillbar's agent too).
    pub fn controlled(&self) -> Option<u32> {
        self.controlled
    }

    /// Every known player's agent (GWToolbox's
    /// `GetAgentIdByLoginNumber` loop, `Pcons.cpp:722`).
    pub fn player_agents(&self) -> Vec<u32> {
        self.agents.values().copied().collect()
    }

    /// `GetIsPartyInHardMode`, the party's mode switch.
    pub const fn hard_mode(&self) -> bool {
        self.hard_mode
    }

    /// The hard-mode-allowed test (`StoC 112`),
    /// the completed-mission prompt's `GetIsHardModeUnlocked()`.
    pub const fn hard_mode_allowed(&self) -> bool {
        self.hard_mode_allowed
    }

    /// `GetIsPartyLoaded`, as my party being in the table
    /// (Assumed).
    pub fn party_loaded(&self) -> bool {
        self.client_party().is_some()
    }

    /// `GetIsLeader` (`PartyView::is_leader`, the party
    /// window's lead).
    pub fn is_leader(&self) -> bool {
        self.view().is_some_and(|v| v.is_leader())
    }

    /// `GetIsPlayerTicked`, my member's signal bit.
    pub fn my_ticked(&self) -> bool {
        let me = self.me();
        self.client_party()
            .and_then(|p| p.players.iter().find(|m| Some(m.player) == me))
            .is_some_and(eden_client::party::Member::signalled)
    }

    /// `GetPartySize`, players + heroes + henchmen of my
    /// party; 0 without one.
    pub fn client_party_size(&self) -> usize {
        self.client_party()
            .map_or(0, eden_client::party::Party::count)
    }

    /// `GetPartyPlayerCount`, the players of my party; 0 without one.
    pub fn client_party_players(&self) -> usize {
        self.client_party().map_or(0, |p| p.players.len())
    }

    /// The client party: the party my player is in.
    pub fn client_party(&self) -> Option<&eden_client::party::Party> {
        self.me().and_then(|me| self.table.party_of(me))
    }

    /// The toast triggers since the last call, oldest first.
    pub fn take_toast_taps(&mut self) -> Vec<eden_client::qol::toast::Trigger> {
        std::mem::take(&mut self.toast_taps)
    }

    /// The switch as last given.
    #[cfg(any(test, feature = "test-support"))]
    pub const fn tick_toggle(&self) -> bool {
        self.tick_toggle
    }

    /// GWToolbox's "Tick is a toggle" on the window.
    pub fn set_tick_toggle(&mut self, on: bool) {
        self.tick_toggle = on;
        if let Some(window) = self.window.as_mut() {
            window.set_tick_toggle(on);
        }
    }

    /// The agents that are players of another team, each frame.
    pub fn set_other_teams(&mut self, agents: BTreeSet<u32>) {
        self.other_teams = agents;
    }

    /// Frame time since the last call: the health rates (as the client's stats advance).
    pub fn advance(&mut self, tree: &mut Tree) {
        let now = std::time::Instant::now();
        let dt = self
            .last_tick
            .map_or(0.0, |t| now.duration_since(t).as_secs_f32());
        self.last_tick = Some(now);
        if self.stats.advance(dt) && self.window.is_some() {
            self.project(tree);
        }
    }

    /// Every agent's health and status (the target bar's too).
    pub fn stats(&self) -> &AgentStats {
        &self.stats
    }

    /// One bar's fill. While a status record is available: the fraction,
    /// the status word and the combo state (the dot frame's agent set),
    /// else the placeholder.
    fn fill(&self, agent: u32) -> BarFill {
        self.stats
            .get(agent)
            .map_or(BarFill::Placeholder, |h| BarFill::Stat {
                fraction: h.fraction(),
                status: h.status,
                combo: self.combo.get(&agent).copied().unwrap_or(0),
            })
    }

    /// OURS: the dagger combo state the player holds on `agent`, for scripts.
    #[must_use]
    pub fn combo(&self, agent: u32) -> u8 {
        self.combo.get(&agent).copied().unwrap_or(0)
    }

    /// Agent `agent`'s dagger combo state is now `combo` (`0` none); the window
    /// follows when it changed.
    pub fn set_combo(&mut self, tree: &mut Tree, agent: u32, combo: u8) {
        let old = if combo == 0 {
            self.combo.remove(&agent)
        } else {
            self.combo.insert(agent, combo)
        };
        if old.unwrap_or(0) != combo {
            self.project(tree);
        }
    }

    /// The local player id: the player whose agent is the controlled one.
    fn me(&self) -> Option<u32> {
        let controlled = self.controlled?;
        self.agents
            .iter()
            .find(|&(_, &agent)| agent == controlled)
            .map(|(&player, _)| player)
    }

    /// The mission flags: the map's mission flags, 0 before they are
    /// known.
    pub fn mission_flags(&self) -> u32 {
        self.mission.map_or(0, |(_, flags)| flags)
    }

    /// The heroes picked since the last call.
    pub fn take_hero_adds(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.hero_adds)
    }

    /// Whether the Search button was pressed since the last call.
    pub fn take_search(&mut self) -> bool {
        std::mem::take(&mut self.search_pressed)
    }

    /// The hero agents whose commander button was pressed since
    /// the last call.
    pub fn take_commander_toggles(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.commander_toggles)
    }

    /// The pet agents whose pet button was pressed since the last call.
    pub fn take_pet_toggles(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.pet_toggles)
    }

    /// Each pet button checked while `open(pet)`.
    pub fn set_pets_open(&self, tree: &mut Tree, open: &dyn Fn(u32) -> bool) {
        if let Some(window) = self.window.as_ref() {
            window.set_pets_open(tree, open);
        }
    }

    /// A pet's number in the party window: the player's active heroes,
    /// then its place among the pets (the pet manager keeps them in agent
    /// order, from 1).
    pub fn pet_number(&self, pet: u32) -> Option<u32> {
        let at = self.roster.pets.iter().position(|&p| p == pet)?;
        let heroes = u32::try_from(self.my_heroes().len()).ok()?;
        heroes.checked_add(u32::try_from(at).ok()?)?.checked_add(1)
    }

    /// Each commander button checked while `open(agent)`.
    pub fn set_commanders_open(&self, tree: &mut Tree, open: &dyn Fn(u32) -> bool) {
        if let Some(window) = self.window.as_ref() {
            window.set_commanders_open(tree, open);
        }
    }

    /// The commands since the last call, in order.
    pub fn take_commands(&mut self) -> Vec<PartyCommand> {
        std::mem::take(&mut self.commands)
    }
}

#[cfg(test)]
mod tests;
