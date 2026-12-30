//! The session's drawn world, shared between the flow's worker (which builds
//! it from the game link's messages, `super::world_feed`) and the viewer
//! (which draws it): the `eden_client::world::World` itself behind one lock,
//! and the agent kinds its tagged model ids draw as
//! (`eden_client::agent_model::AgentKinds`).
//!
//! **The world, not a snapshot, crosses**: a snapshot's heights come from
//! the ground it is taken on, and the ground is the viewer's (its terrain
//! and its pick), so the viewer takes the snapshot itself
//! ([`SessionWorld::snapshot`]). The worker holds the lock only for one
//! message or one frame; the viewer for one snapshot.
//!
//! **The kinds** come from the game link's class records (`86` NPCs, `89`
//! players: `eden_link::kinds::KindEvent`, mapped by the live adapter) or,
//! offline, from the mock's script (`eden_client::session::flow::mock::
//! mock_world_kinds`). They are kept across instances: a model id is a tag
//! the next instance's records overwrite.
//!
//! **The names** a name tag shows come from the same
//! records: `86`'s class name, `89`'s player name (coded as the client codes
//! it), `155`'s own name ([`SessionWorld::insert_names`]), resolved per agent
//! for each frame (`eden_client::agent_text::names::NameBook`). They are
//! personal data: sealed `WireText`s, never logged, never in a `Debug`.
//!
//! **The controlled agent** is `34 Reporter`'s
//! ([`SessionWorld::set_controlled`]): the world's local player once its `32`
//! created it. The client reaches the same agent another way: `89`'s agent for
//! `409 MapData`'s **player id**. The viewer's walk and clicks queue their
//! orders here ([`SessionWorld::push_moves`]) for the worker to send on the
//! link.
//!
//! Nothing here logs.
//!
//! **The viewer's half** is `crate::agent_view::offline_set::load_session`: the
//! session's maps draw it through `DrawnFacings` (`crate::map_load::content::MapAgentsFrom`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

pub use eden_base::armory_view::ArmoryView;

pub use eden_base::armory_view::costume_sets;
pub use eden_base::world_types::ClassWords;
use eden_client::agent_model::ground_item::GroundItem;
use eden_client::agent_model::{AgentKind, AgentKinds};
use eden_client::agent_text::names::NameBook;
use eden_client::armory::{
    CostumeSets, EQUIP_SLOTS, EquipSlot, Preview, Slots, appearance_profession,
};
use eden_client::inventory::ItemData;
use eden_client::map_content::path::advance_view_on;
use eden_client::session::flow::{MapEntry, MoveCommand};
use eden_client::ui_strings::WireText;
use eden_client::walk::camera::sight::state::{SightRecords, SightState};
use eden_client::world::{
    AgentId, Altitude, Replica, StallNotice, World, WorldError, WorldSnapshot,
};
use eden_link::guild::GuildTable;
use eden_pathing::navmesh::{Navmesh, PropStates};

/// One name record (`eden_link::kinds::KindEvent`'s names).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NameRecord {
    /// A class record's name, by tagged model id (`86`, `89`); `None`
    /// forgets it (`90`, or a name that did not validate).
    Class {
        /// The tagged model id.
        model_id: u32,
        /// The coded name.
        name: Option<WireText>,
    },
    /// An agent's own name (`155`; a gadget's `275`).
    Own {
        /// The agent.
        agent: u32,
        /// The coded name.
        name: Option<WireText>,
    },
    /// A gadget class's name (`263`), by its untagged class id.
    GadgetClass {
        /// The class id.
        class: u32,
        /// The coded name.
        name: Option<WireText>,
    },
}

/// The shared world (see the module docs). Cloning shares it.
#[derive(Clone, Debug, Default)]
pub struct SessionWorld(Arc<Mutex<Shared>>);

#[derive(Debug)]
struct Shared {
    /// The last frame's names, handed out again
    /// while a new frame's are equal (no copy downstream).
    frame_names: std::sync::Arc<BTreeMap<u32, WireText>>,
    world: World,
    kinds: AgentKinds,
    /// `87`'s composite pieces by NPC tag, kept across instances as the
    /// kinds are ([`SessionWorld::insert_npc_pieces`]).
    pieces: BTreeMap<u32, Vec<u32>>,
    /// `89`'s players by tag: their agent and appearance word, for
    /// dressing ([`Shared::redress`]).
    players: BTreeMap<u32, (u32, u32)>,
    /// `89`'s flag word by the player's agent
    /// (the player table's flags; [`SessionWorld::controlled_prebuilt`]).
    player_flags: BTreeMap<u32, u32>,
    /// Each agent's equip slots by `EquipSlot` (equip slot; `110` /
    /// `111` mapped from equip slot, `109`'s two), item ids.
    equipment: BTreeMap<u32, Vec<u32>>,
    /// The item stream's item data (`352`/`353`), by item id, bounded by
    /// [`MAX_ITEMS`].
    items: BTreeMap<u32, eden_client::inventory::ItemData>,
    /// The item param of the items whose high detail came (its code
    /// stream), by item id, bounded by [`MAX_ITEMS`]: a bundle's wield.
    item_params: BTreeMap<u32, u32>,
    /// The damage type of the same items (value `0x24b`, sub `0xe`):
    /// a wielded wand's or staff's weapon sound.
    item_damage: BTreeMap<u32, u32>,
    /// The names the records gave.
    names: NameBook,
    /// `86`'s class words by tagged model id, kept across instances as the
    /// kinds are.
    class_flags: BTreeMap<u32, ClassWords>,
    /// The instance's map, once one was entered.
    map: Option<MapEntry>,
    /// Counts instances entered: a viewer drops what it drew for an older one.
    instance: u64,
    /// The link's map messages not yet taken by the viewer's map surfaces
    /// (`crate::maps_hud`), bounded by [`MAX_MAP_MESSAGES`].
    map_messages: std::collections::VecDeque<eden_link::game::MapMessage>,
    /// `411`'s music cues not yet taken by the viewer's sound
    /// (`crate::audio`), bounded by [`MAX_MUSIC_CUES`].
    music_cues: std::collections::VecDeque<u32>,
    /// The link's ping times (current,
    /// average), copied each worker pass.
    ping: (u32, u32),
    /// `69`–`71`'s shakes not yet taken by the camera
    /// (`crate::agent_view`), bounded by [`MAX_MUSIC_CUES`].
    camera_shakes: std::collections::VecDeque<CameraShake>,
    /// The drop filter (`eden_client::drop_filter`): its
    /// settings, each item's `309` owner and its model id.
    drops: DropState,
    /// The link's `252` `(killed, active)`.
    vanquish: (u32, u32),
    /// `254`–`261` not yet taken by the viewer's cinematic host, bounded by
    /// [`MAX_MAP_MESSAGES`].
    cinematic: std::collections::VecDeque<eden_link::game::CinematicMessage>,
    /// The guild table, kept across instances as the
    /// client's guild context is; the `Guid`s in it are stored, never logged.
    guilds: GuildTable,
    /// Each agent's guild index (`159 NotifyDword`, character notify `0x1E` →
    /// the guild notify);
    /// 0 or absent: none.
    agent_guilds: BTreeMap<u32, u16>,
    /// The agents whose `72 CapeVisUpdate` hid their cape
    /// ([`Shared::recape`]); the instance's.
    capes_hidden: std::collections::BTreeSet<u32>,
    /// The agent view's map type is 0: the instance is an outpost (the viewer's
    /// instance type, [`SessionWorld::set_outpost`]).
    outpost: bool,
    /// `34 Reporter`'s agent: the player's controlled character, the world's
    /// local player once it is created ([`SessionWorld::set_controlled`]). Kept
    /// across instances: the next instance's `34` names its own.
    controlled: Option<u32>,
    /// The controlled agent's last `240`/`241` status word
    /// ([`SessionWorld::player_statuses`]), handed to each new local player.
    player_status: u32,
    /// The viewer's movement orders for the link, oldest first, bounded by
    /// [`MAX_MOVES`] ([`SessionWorld::push_moves`]).
    moves: std::collections::VecDeque<MoveCommand>,
    /// Who runs the drawn copies' clock ([`ViewClock`]).
    clock: ViewClock,
    /// The agent-model warm-up the session started
    /// ([`SessionWorld::set_agent_warmup`]).
    agent_warmup: Option<eden_client::agent_model::AgentWarmup>,
    /// The agent files the session's maps decoded
    /// ([`SessionWorld::agent_decodes`]).
    agent_decodes: eden_client::agent_model::SharedDecodes,
    /// The Armory's preview over the controlled character's equipment
    /// (**OURS**, `eden_client::armory::Preview`): drawn, never sent; reset
    /// on a new instance.
    armory: Preview,
    /// The client's costume tables (`eden_client::armory::CostumeSets`),
    /// from the game executable beside `EDEN_GAME_DAT` ([`costume_sets`]); empty
    /// without one: no costume override.
    costumes: CostumeSets,
    /// Each player agent's linked costume auras `[body, hat]`
    /// (`eden_client::agent_model::dress::costume_auras`) …
    costume_auras: BTreeMap<u32, [Option<u32>; 2]>,
    /// … and the aura notify calls not yet taken
    /// ([`SessionWorld::take_costume_auras`]): `(agent, aura, on)`.
    aura_changes: Vec<(u32, u32, bool)>,
    /// `174`'s feed (the switch, the agent view's redraws;
    /// `eden_client::agent_model::class_override`).
    class_override: eden_client::agent_model::class_override::OverrideFeed,
    /// The instance's `273 PropState` records, merged
    /// (`eden_pathing::navmesh::PropStates`): the worker's and the viewer's
    /// navmeshes read their blocked planes from here
    /// ([`SessionWorld::sync_navmesh`]). Reset at the link's map load
    /// ([`SessionWorld::begin_instance`]).
    props: PropStates,
    /// The same records as the sight state update leaves them, per tag
    /// (`eden_client::walk::camera::sight::state::SightRecords`): the
    /// viewer's camera reads its `Sight` instance states from here
    /// ([`SessionWorld::sync_sight`]). Reset with `props`.
    sight: SightRecords,
    /// [`SessionWorld::begin_instance`] ran and [`SessionWorld::enter`] has
    /// not yet: what is recorded now is already the new instance's.
    begun: bool,
}

/// Who calls the per-frame agent advance on the drawn copies (the client: once per frame),
/// and the time each side has to account for.
///
/// **The viewer, once it draws the instance** ([`SessionWorld::viewer_frame`]):
/// the drawn copy then moves exactly once per drawn frame, by that frame's
/// time, as the client's does. The worker's own 15 ms passes advanced it on
/// a cadence of their own, so a drawn frame could find the agents where the
/// last one did: their animation velocity zeroed and a running agent
/// dropped to idle for that frame and restarted its run cycle on the next.
/// **The worker** before that, and again when the viewer has drawn nothing
/// for [`VIEWER_HANDBACK_MS`] (a closed or stalled window: the world's timers
/// and stall notice still run). OURS: the two threads are Eden's; the client
/// has one.
#[derive(Debug, Default)]
struct ViewClock {
    /// The viewer drives the clock; the worker's milliseconds since the
    /// viewer's last frame, while it waits to hand back.
    viewer: Option<u32>,
    /// Milliseconds the worker advanced since it took the clock back from
    /// the viewer: the viewer's next frame leaves them out, so no time is
    /// counted twice. `None`: the viewer never had it, or has it again.
    worker_ms: Option<u32>,
    /// The viewer's frame time below a whole millisecond, carried
    /// (the per-frame agent advance takes whole milliseconds).
    carry: f32,
    /// The stall notices the viewer's frames answered with, for the worker
    /// to send (the only sender), oldest first, bounded by
    /// [`MAX_STALL_NOTICES`].
    notices: std::collections::VecDeque<StallNotice>,
}

/// How long the viewer may draw nothing before the worker runs the drawn
/// copies' clock again (Eden's: longer than any frame short of a map load).
pub const VIEWER_HANDBACK_MS: u32 = 500;

/// The most stall notices kept for the worker (they alternate; a stalled
/// worker keeps the newest).
const MAX_STALL_NOTICES: usize = 8;

/// Milliseconds per second, the viewer's frame time to the per-frame agent advance's unit.
const MS_PER_SECOND: f32 = 1000.0;

/// The most movement orders kept for the worker (a stalled worker keeps the
/// newest).
const MAX_MOVES: usize = 64;

/// The most item records kept for dressing (an item past it is not
/// recorded, and a player wearing it is drawn without that piece).
const MAX_ITEMS: usize = 16_384;

/// The most map messages kept for the viewer (the oldest go past it).
const MAX_MAP_MESSAGES: usize = 4096;

/// The most music cues kept (a cue only sets the music event).
const MAX_MUSIC_CUES: usize = 64;
/// `/armory`'s piece table, built at its first use.
static ARMORY_CATALOG: std::sync::OnceLock<Option<eden_client::armory::Catalog>> =
    std::sync::OnceLock::new();

/// The prebuilt flag's bit of the player's flag word.
const PLAYER_FLAG_PREBUILT: u32 = 0x800;

/// Whether a player flag word marks a prebuilt (`PvP`) character.
const fn prebuilt(flags: u32) -> bool {
    flags & PLAYER_FLAG_PREBUILT != 0
}

/// A `69`–`71` shake as the link typed it: the magnitude's and
/// the seconds' bits, and its source.
pub type CameraShake = ([u32; 2], eden_link::game::ShakeAt);

/// The inputs (`eden_client::drop_filter`).
#[derive(Debug, Default)]
struct DropState {
    rules: eden_client::drop_filter::DropRules,
    /// The model-id lists (GWToolbox's defaults until the Options
    /// lists arrive) and their revision (`None`: the defaults).
    lists: eden_client::drop_filter::DropLists,
    lists_revision: Option<u64>,
    /// `309 Assign`'s owner, by item.
    owners: BTreeMap<u32, u32>,
    /// The high detail's model id and mod codes (pcons blue), by item, bounded
    /// by [`MAX_ITEMS`].
    details: BTreeMap<u32, (u32, Vec<u32>)>,
    /// Each drawn ground item agent's filter
    /// decision at its first sighting with its item data (`true`: hidden,
    /// GWToolbox's `suppressed_packets`), kept while the agent is in the
    /// frame; cleared on map load and, the hidden ones, by the Drops page's
    /// "Spawn all blocked items" ([`SessionWorld::spawn_blocked_drops`]).
    decided: BTreeMap<u32, bool>,
}

impl DropState {
    /// Item `item`'s high detail, as the latest `353`/`354` gave it.
    fn note_detail(&mut self, item: u32, high: &eden_link::game::ItemDetailHigh) {
        if self.details.len() < MAX_ITEMS || self.details.contains_key(&item) {
            self.details
                .insert(item, (high.field_28, high.codes.clone()));
        }
    }
}

impl Default for Shared {
    fn default() -> Self {
        Self {
            world: World::new(Replica::View),
            kinds: AgentKinds::default(),
            pieces: BTreeMap::new(),
            players: BTreeMap::new(),
            player_flags: BTreeMap::new(),
            equipment: BTreeMap::new(),
            items: BTreeMap::new(),
            item_params: BTreeMap::new(),
            item_damage: BTreeMap::new(),
            names: NameBook::default(),
            frame_names: std::sync::Arc::default(),
            class_flags: BTreeMap::new(),
            map: None,
            instance: 0,
            map_messages: std::collections::VecDeque::new(),
            music_cues: std::collections::VecDeque::new(),
            ping: (0, 0),
            camera_shakes: std::collections::VecDeque::new(),
            drops: DropState::default(),
            vanquish: (0, 0),
            cinematic: std::collections::VecDeque::new(),
            guilds: GuildTable::default(),
            agent_guilds: BTreeMap::new(),
            capes_hidden: std::collections::BTreeSet::new(),
            outpost: false,
            controlled: None,
            player_status: 0,
            moves: std::collections::VecDeque::new(),
            clock: ViewClock::default(),
            agent_warmup: None,
            agent_decodes: eden_client::agent_model::SharedDecodes::default(),
            armory: Preview::default(),
            costumes: costume_sets().clone(),
            costume_auras: BTreeMap::new(),
            aura_changes: Vec::new(),
            class_override: eden_client::agent_model::class_override::OverrideFeed::default(),
            props: PropStates::default(),
            sight: SightRecords::default(),
            begun: false,
        }
    }
}

impl Shared {
    /// What the old instance's messages told of its agents: their ids are
    /// used again in the next one. Class names stay, as kinds do.
    fn forget_instance(&mut self) {
        // The new agent's `240` brings its own status.
        self.player_status = 0;
        self.names.clear_unique();
        self.agent_guilds.clear();
        self.capes_hidden.clear();
        // Their equipment, flags and linked auras go with the old agents
        // (a reused id would draw, and count as armed with, the old
        // occupant's weapons until its own `109`/`110`).
        self.equipment.clear();
        self.player_flags.clear();
        self.costume_auras.clear();
        // `ItemDrops::OnMapLoad` clears the owners.
        self.drops.owners.clear();
        // The overrides are the old agents'.
        self.kinds.clear_class_overrides();
        self.class_override.clear();
        // The gadgets' paints and the team parties too.
        self.kinds.clear_instance_paints();
    }

    /// The name plate's name: the agent's coded name as the client decorates
    /// it: a player in a guild whose record exists (the guild tag) gets the
    /// tag, the template by the relation
    /// ([`eden_client::agent_text::names::guild_template`]). `None` when it is
    /// the plain name. The coded name itself adds no tag: every other window
    /// shows the plain name.
    fn plate_name(&self, agent: u32, model_id: u32) -> Option<WireText> {
        use eden_client::agent_text::names::{guild_tagged, guild_template};
        let name = self.names.coded_name(agent, model_id)?;
        let player = matches!(self.kinds.get(model_id), Some(AgentKind::Player { .. }));
        let guild = self.agent_guilds.get(&agent).copied().unwrap_or(0);
        let record = (player && guild != 0)
            .then(|| self.guilds.record(guild))
            .flatten()?;
        let own = self.guilds.own_index() == guild;
        let ally_rank = self.guilds.ally_rank(guild);
        let template = guild_template(self.outpost, own, ally_rank);
        guild_tagged(template, &name, &record.tag.0)
    }

    /// Each `89` player's kind: its appearance and the worn pieces its agent's
    /// equipment names (`eden_client::agent_model::dress`).
    ///
    /// The controlled character is drawn in the Armory's effective slots
    /// ([`Self::drawn_slots`]); every player gets the client's costume
    /// override for its appearance's profession (`dress::dressed_pieces`).
    fn redress(&mut self) {
        let dressed: Vec<(u32, AgentKind)> = self
            .players
            .iter()
            .map(|(&model_id, &(agent, real))| {
                let slots = self.drawn_slots(agent);
                // The Armory's restyle draws the controlled player only.
                let (appearance, worn) = if self.controlled == Some(agent) {
                    eden_client::armory::style::styled_worn(
                        real,
                        &slots,
                        &self.armory,
                        &self.costumes,
                    )
                } else {
                    let worn = eden_client::agent_model::dress::dressed_pieces(
                        &slots,
                        appearance_profession(real),
                        &self.costumes,
                    );
                    (real, worn)
                };
                (model_id, AgentKind::Player { appearance, worn })
            })
            .collect();
        for (model_id, kind) in dressed {
            self.kinds.insert(model_id, kind);
        }
        self.rewield();
        self.recape();
        self.relink_costume_auras();
    }

    /// Each player's costume auras: the aura notify, off / on, wherever its
    /// real slots 7 / 8 now link a different aura than before
    /// ([`Shared::aura_changes`]).
    fn relink_costume_auras(&mut self) {
        use eden_client::agent_model::dress::{costume_aura_changes, costume_auras};
        let agents: Vec<u32> = self.players.values().map(|&(agent, _)| agent).collect();
        for agent in agents {
            let now = costume_auras(&self.real_slots(agent), &self.costumes);
            let was = self.costume_auras.insert(agent, now).unwrap_or_default();
            for (aura, on) in costume_aura_changes(was, now) {
                self.aura_changes.push((agent, aura, on));
            }
        }
    }

    /// `110` restarts `agent`'s equipment: the auras it linked go off, and
    /// the next [`Shared::relink_costume_auras`] links them afresh (a new
    /// instance's agent view has none).
    fn unlink_costume_auras(&mut self, agent: u32) {
        let was = self.costume_auras.remove(&agent).unwrap_or_default();
        for aura in was.into_iter().flatten() {
            self.aura_changes.push((agent, aura, false));
        }
    }

    /// Each player's cape (`eden_client::agent_model::dress::shown_cape`) over
    /// its guild index, its guild's record and `72`'s hide.
    fn recape(&mut self) {
        use eden_client::agent_model::dress::shown_cape;
        let capes: Vec<(u32, eden_client::tabard::GuildTabard)> = self
            .players
            .values()
            .filter_map(|&(agent, _)| {
                let guild = self.agent_guilds.get(&agent).copied().unwrap_or(0);
                let cape = shown_cape(self.capes_hidden.contains(&agent), guild, |g| {
                    self.guilds.record(g).map(|r| (r.level, r.cape))
                })?;
                Some((agent, cape))
            })
            .collect();
        self.kinds.replace_capes(capes);
    }

    /// `agent`'s equip slots' item data as equipped (unknown items empty).
    fn real_slots(&self, agent: u32) -> Slots {
        let mut real: Slots = [None; EQUIP_SLOTS];
        if let Some(slots) = self.equipment.get(&agent) {
            for (held, &id) in real.iter_mut().zip(slots) {
                *held = (id != 0).then(|| self.items.get(&id).copied()).flatten();
            }
        }
        real
    }

    /// `agent`'s equip slots' item data (unknown items empty): the real
    /// ones, under the Armory's preview for the controlled character.
    fn drawn_slots(&self, agent: u32) -> Slots {
        let real = self.real_slots(agent);
        if self.controlled == Some(agent) {
            self.armory.effective(&real)
        } else {
            real
        }
    }

    /// Each equipped agent's wield kind from its slots 0 and 1
    /// (`eden_client::agent_model::wield`): an empty slot or an item whose data
    /// has not come is type `0x2e`. And its linked items (the weapons drawn in
    /// its hands) from its drawn slots.
    fn rewield(&mut self) {
        use eden_client::agent_model::link::{Links, links_of};
        use eden_client::agent_model::wield::{
            DAMAGE_TYPE_DEFAULT, WieldItem, weapon_sound, wield_of,
        };
        let item = |id: u32| {
            let data = self.items.get(&id).filter(|_| id != 0)?;
            Some(WieldItem {
                item_type: data.item_type,
                param: self.item_params.get(&id).copied().unwrap_or(0),
            })
        };
        let wields: Vec<(u32, u8, u8)> = self
            .equipment
            .iter()
            .map(|(&agent, slots)| {
                // The Armory's previewed weapons for the controlled one.
                let previewed = |slot: usize| {
                    let preview = self.armory.slot(EquipSlot::from_index(slot)?)?;
                    (self.controlled == Some(agent)).then_some((preview.file_id != 0).then_some(
                        WieldItem {
                            item_type: preview.item_type,
                            param: 0,
                        },
                    ))
                };
                let held = |slot: usize| {
                    previewed(slot).unwrap_or_else(|| slots.get(slot).copied().and_then(item))
                };
                // The damage type is the lead's alone; a previewed lead's
                // damage type is not known (the default's source).
                let damage = slots
                    .first()
                    .and_then(|id| self.item_damage.get(id))
                    .copied()
                    .unwrap_or(DAMAGE_TYPE_DEFAULT);
                (
                    agent,
                    wield_of(held(0), held(1)),
                    weapon_sound(held(0), damage),
                )
            })
            .collect();
        for (agent, wield, sound) in wields {
            self.kinds.set_wield(agent, wield);
            self.kinds.set_weapon_sound(agent, sound);
        }
        // The non-composite items become linked models
        // (`eden_client::agent_model::link`).
        let links: Vec<(u32, Links)> = self
            .equipment
            .keys()
            .map(|&agent| (agent, links_of(&self.drawn_slots(agent))))
            .collect();
        for (agent, links) in links {
            self.kinds.set_links(agent, links);
        }
    }

    /// The controlled character's agent and `89` appearance, by the player
    /// tag its agent was created with: [`Self::players`] keeps earlier
    /// instances' rows, whose agent ids are used again. `None` until the
    /// agent is created and its row is this instance's.
    fn controlled_player(&self) -> Option<(u32, u32)> {
        let agent = self.controlled?;
        let (tag, _, _) = self.world.identity(AgentId(agent))?;
        self.players.get(&tag).copied().filter(|&(a, _)| a == agent)
    }

    /// The controlled character's sex index, from its `89` appearance; `None`
    /// before both are known.
    fn controlled_sex(&self) -> Option<u8> {
        let (_, appearance) = self.controlled_player()?;
        u8::try_from(eden_client::ui_creation::appearance_sex(appearance)).ok()
    }

    /// The kinds plus each ground item in `snapshot` whose item data is
    /// known (`eden_client::agent_model::ground_item`): a def-4 agent's model
    /// id is its item id, drawn with the controlled character's sex. The ground
    /// items the drop filter hides taken out of `snapshot`
    /// (`eden_client::drop_filter::hidden`). Decided once per agent, at its
    /// first sighting with its item data (GWToolbox's `OnAgentAdd`); a later
    /// rule change moves no drop already seen, either way
    /// (`DropState::decided`). An agent without item data yet is drawn and
    /// decided later.
    fn drop_filtered(
        &mut self,
        mut snapshot: eden_client::world::WorldSnapshot,
    ) -> eden_client::world::WorldSnapshot {
        use eden_client::world::AgentKind as Kind;
        let present: std::collections::BTreeSet<u32> = snapshot
            .agents
            .iter()
            .filter(|row| row.kind == Kind::Item)
            .map(|row| row.id.0)
            .collect();
        let drops = &mut self.drops;
        drops.decided.retain(|agent, _| present.contains(agent));
        let any = drops.rules.any() || drops.lists.hides_any();
        let (items, controlled) = (&self.items, self.controlled);
        snapshot.agents.retain(|row| {
            if row.kind != Kind::Item {
                return true;
            }
            if let Some(&hidden) = drops.decided.get(&row.id.0) {
                return !hidden;
            }
            let item = row.model_id;
            let Some(data) = items.get(&item) else {
                return true;
            };
            let hidden = any
                && eden_client::drop_filter::hidden(
                    &drops.rules,
                    &drops.lists,
                    data,
                    drops.details.get(&item).map(|(model, codes)| {
                        eden_client::drop_filter::DropDetail::of(data, *model, codes)
                    }),
                    drops.owners.get(&item).copied(),
                    controlled,
                );
            drops.decided.insert(row.id.0, hidden);
            !hidden
        });
        snapshot
    }

    /// Each drawn ground item with its item data, for
    /// GWToolbox's Loot Beacons: where it lies, `GetRarity` (the high
    /// detail's blue; white before it, as [`Self::drop_filtered`]) and
    /// whether it is unreserved or reserved for the controlled agent (the
    /// `309` owner, as `drop_filter::hidden`).
    fn loot_drops(
        &self,
        snapshot: &eden_client::world::WorldSnapshot,
    ) -> Vec<eden_client::loot_beacons::LootDrop> {
        use eden_client::drop_filter::{DropDetail, Rarity};
        snapshot
            .agents
            .iter()
            .filter(|row| row.kind == eden_client::world::AgentKind::Item)
            .filter_map(|row| {
                let item = row.model_id;
                let data = self.items.get(&item)?;
                let detail = self.drops.details.get(&item);
                let blue =
                    detail.is_some_and(|(model, codes)| DropDetail::of(data, *model, codes).blue);
                // The trader price's key (`GetPriceByItem`): the high detail's model and mods.
                let quote = detail.and_then(|(model, codes)| {
                    eden_client::qol::trader_quotes::quote_key_of(data.item_type, *model, codes)
                });
                let owner = self.drops.owners.get(&item).copied().filter(|&o| o != 0);
                Some(eden_client::loot_beacons::LootDrop {
                    agent: row.id.0,
                    pos: [row.point.x, row.point.y],
                    plane: row.point.plane,
                    z: row.z.unwrap_or(0.0),
                    rarity: Rarity::of(data.flags, blue),
                    mine: owner.is_none() || owner == self.controlled,
                    quote,
                })
            })
            .collect()
    }

    fn with_ground_items(&self, snapshot: &eden_client::world::WorldSnapshot) -> AgentKinds {
        let mut kinds = self.kinds.clone();
        let sex = self.controlled_sex().unwrap_or(0);
        for row in &snapshot.agents {
            if row.kind != eden_client::world::AgentKind::Item {
                continue;
            }
            if let Some(data) = self.items.get(&row.model_id) {
                let item = GroundItem {
                    file_id: data.file_id,
                    flags: data.flags,
                    color: data.color,
                    material: data.material,
                    sex,
                };
                kinds.insert_ground_item(row.model_id, AgentKind::GroundItem(item));
            }
        }
        kinds
    }

    /// The controlled agent, once it is in the world, is its local player
    /// (`World::set_local_player`); a new instance's world gets it again.
    fn bind_local_player(&mut self) {
        let Some(id) = self.controlled.map(AgentId) else {
            return;
        };
        if self.world.contains(id) && self.world.local_player().map(|p| p.agent) != Some(id) {
            self.world.set_local_player(id);
            // The status the record already holds (a new
            // instance's world, a status that came first).
            let _ = self.world.set_local_player_status(self.player_status);
        }
    }
}

/// What the world map reads of the guild table ([`SessionWorld::guild_view`]).
/// The `Guid`'s `Debug` redacts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GuildView {
    /// The guild GUID, `None` when zero.
    pub guid: Option<eden_link::guild::Guid>,
    /// The guild hall the guild table names.
    pub hall_mission: u32,
    /// The guest test (`GuildTable::is_guest`), the half of
    /// the own-guild-hall test the guild table holds.
    pub guest: bool,
}

impl Default for GuildView {
    fn default() -> Self {
        Self {
            guid: None,
            hall_mission: eden_link::guild::NO_HALL_MISSION,
            guest: false,
        }
    }
}

impl SessionWorld {
    fn lock(&self) -> Option<MutexGuard<'_, Shared>> {
        // A worker that panicked mid-message leaves no world worth drawing.
        self.0.lock().ok()
    }

    /// The link's map load (`GameLink::map_load`): what the link tells from
    /// now on is the new instance's. The live adapter calls it where it sees
    /// the load, since the same pass can bring the new agents' equipment and
    /// names, before the flow's worker enters the map ([`Self::enter`]).
    ///
    /// Every prop layer is open again, as the client does with the map it
    /// loads, and every `Sight` instance state is `0`.
    pub fn begin_instance(&self) {
        if let Some(mut shared) = self.lock() {
            shared.props.reset();
            shared.sight.reset();
            shared.forget_instance();
            shared.begun = true;
        }
    }

    /// A new instance on `entry`'s map: an empty view world. The old one's
    /// records go too, unless [`Self::begin_instance`] dropped them already.
    pub fn enter(&self, entry: MapEntry) {
        if let Some(mut shared) = self.lock() {
            shared.world = World::new(Replica::View);
            if !std::mem::take(&mut shared.begun) {
                shared.forget_instance();
            }
            // GWToolbox's `suppressed_packets`, cleared on map load.
            shared.drops.decided.clear();
            shared.map = Some(entry);
            shared.instance = shared.instance.wrapping_add(1);
            // GWToolbox's preview ends with the map (its doc: zoning resets it).
            shared.armory.reset();
            shared.redress();
            // The worker runs the new instance until the viewer draws it.
            shared.clock = ViewClock::default();
        }
    }

    /// The viewer's frame of `dt` seconds (the per-frame agent advance from the drawn
    /// frame, [`ViewClock`]): the drawn copies advance by it, less what the
    /// worker advanced since the viewer's last frame, in whole milliseconds
    /// (the rest carried); from now on the worker leaves the clock to the
    /// viewer. A stall notice is queued for the worker.
    pub fn viewer_frame(&self, dt: f32, navmesh: Option<&Navmesh>) {
        let Some(mut shared) = self.lock() else {
            return;
        };
        let clock = &mut shared.clock;
        let total = dt.max(0.0).mul_add(MS_PER_SECOND, clock.carry);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a frame's whole milliseconds, non-negative and saturating"
        )]
        let whole = total.floor() as u32;
        #[allow(clippy::cast_precision_loss, reason = "a frame's milliseconds")]
        let rest = total - whole as f32;
        clock.carry = rest;
        let elapsed = whole.saturating_sub(clock.worker_ms.take().unwrap_or(0));
        clock.viewer = Some(0);
        match advance_view_on(&mut shared.world, navmesh, elapsed) {
            Ok(Some(notice)) => {
                let notices = &mut shared.clock.notices;
                if notices.len() >= MAX_STALL_NOTICES {
                    notices.pop_front();
                }
                notices.push_back(notice);
            }
            Ok(None) => {}
            Err(error) => tracing::debug!(%error, "session world: a viewer frame was refused"),
        }
        shared.bind_local_player();
    }

    /// The worker's pass, `elapsed_ms` after its last: while the viewer
    /// drives the clock, the oldest stall notice the viewer's frames queued;
    /// otherwise (before the viewer's first frame, or once it has drawn
    /// nothing for [`VIEWER_HANDBACK_MS`]) the drawn copies advance here, by
    /// everything since the viewer's last frame on a hand-back. `None`
    /// inside when the lock is poisoned.
    ///
    /// # Errors
    ///
    /// As `World::advance_view`.
    pub fn worker_frame(
        &self,
        elapsed_ms: u32,
        navmesh: Option<&Navmesh>,
    ) -> Option<Result<Option<StallNotice>, WorldError>> {
        let mut shared = self.lock()?;
        let clock = &mut shared.clock;
        let elapsed = match clock.viewer {
            Some(idle) => {
                let idle = idle.saturating_add(elapsed_ms);
                if idle < VIEWER_HANDBACK_MS {
                    clock.viewer = Some(idle);
                    return Some(Ok(clock.notices.pop_front()));
                }
                // The viewer stopped drawing: everything since its last frame.
                clock.viewer = None;
                clock.worker_ms = Some(0);
                idle
            }
            None => elapsed_ms,
        };
        clock.worker_ms = clock.worker_ms.map(|ms| ms.saturating_add(elapsed));
        let out = advance_view_on(&mut shared.world, navmesh, elapsed);
        shared.bind_local_player();
        Some(out)
    }

    /// Runs `f` on the world (the worker: one message, one frame); `None` if
    /// the lock is poisoned.
    pub fn with_world<R>(&self, f: impl FnOnce(&mut World) -> R) -> Option<R> {
        self.lock().map(|mut shared| {
            let out = f(&mut shared.world);
            shared.bind_local_player();
            out
        })
    }

    /// `89`: tag `model_id`'s player is `agent` wearing `appearance`; it is
    /// drawn dressed in its equipment from now on.
    pub fn set_player(&self, model_id: u32, agent: u32, appearance: u32) {
        if let Some(mut shared) = self.lock() {
            shared.players.insert(model_id, (agent, appearance));
            shared.redress();
        }
    }

    /// `110 EquipInitPlayer`: `agent`'s equip slots in equip slot
    /// order, item ids (0 = empty), kept by `EquipSlot`
    /// (`EquipSlot::from_char_slot`, as the client maps them).
    pub fn equip(&self, agent: u32, slots: &[u32]) {
        let mut by_slot = vec![0; EQUIP_SLOTS];
        for (char_slot, &item) in slots.iter().enumerate() {
            if let Some(held) =
                EquipSlot::from_char_slot(char_slot).and_then(|slot| by_slot.get_mut(slot.index()))
            {
                *held = item;
            }
        }
        if let Some(mut shared) = self.lock() {
            shared.unlink_costume_auras(agent);
            shared.equipment.insert(agent, by_slot);
            shared.redress();
        }
    }

    /// The costume auras' aura notify calls since the last take:
    /// `(agent, aura, on)`, for the cast feed
    /// (`eden_client::casting::CastFeed::aura`).
    pub fn take_costume_auras(&self) -> Vec<(u32, u32, bool)> {
        self.lock()
            .map_or_default(|mut shared| std::mem::take(&mut shared.aura_changes))
    }

    /// `109 EquipInitMonster`: `agent`'s two wielded items (slots 0 and 1).
    pub fn equip_monster(&self, agent: u32, items: [u32; 2]) {
        if let Some(mut shared) = self.lock() {
            let slots = shared.equipment.entry(agent).or_default();
            if slots.len() < items.len() {
                slots.resize(items.len(), 0);
            }
            for (held, item) in slots.iter_mut().zip(items) {
                *held = item;
            }
            shared.redress();
        }
    }

    /// `111 EquipUpdate`: `agent`'s equip slot `slot` holds `item`
    /// (0 = empty); a slot past equip slot's is dropped.
    pub fn equip_slot(&self, agent: u32, slot: u32, item: u32) {
        let Some(slot) = usize::try_from(slot)
            .ok()
            .and_then(EquipSlot::from_char_slot)
        else {
            return;
        };
        if let Some(mut shared) = self.lock() {
            let slots = shared.equipment.entry(agent).or_default();
            if slots.len() < EQUIP_SLOTS {
                slots.resize(EQUIP_SLOTS, 0);
            }
            if let Some(held) = slots.get_mut(slot.index()) {
                *held = item;
            }
            // A real equip shows over the Armory's preview of that slot.
            if shared.controlled == Some(agent) {
                shared.armory.real_changed(slot);
            }
            shared.redress();
        }
    }

    /// The Armory's view of the controlled character: its profession
    /// (`89`'s appearance) and its effective slots; `None` before both the
    /// controlled agent and its appearance are known.
    pub fn armory_view(&self) -> Option<ArmoryView> {
        let shared = self.lock()?;
        let (agent, real) = shared.controlled_player()?;
        let appearance = shared.armory.appearance(real);
        Some(ArmoryView {
            profession: appearance_profession(appearance),
            appearance,
            slots: shared.drawn_slots(agent),
            previewing: shared.armory.is_active(),
            // The drawn sex: a restyle's icons are drawn for it.
            sex: u8::try_from(eden_client::ui_creation::appearance_sex(appearance))
                .unwrap_or_default(),
        })
    }

    /// Previews `piece` on the controlled character (`Preview::apply` over
    /// its effective slots) and redresses it. Local only: nothing is sent.
    /// `false` without a controlled character or for no Armory item type.
    pub fn armory_apply(&self, piece: ItemData) -> bool {
        let Some(mut shared) = self.lock() else {
            return false;
        };
        let Some(agent) = shared.controlled else {
            return false;
        };
        let drawn = shared.drawn_slots(agent);
        let Shared {
            armory, costumes, ..
        } = &mut *shared;
        let applied = armory.apply(piece, &drawn, costumes);
        shared.redress();
        applied
    }

    /// `/armory` (`eden_client::armory::ArmoryCommand`, OURS): `typed`, a
    /// chat line, run on the controlled character's preview. Local only:
    /// nothing is sent. `Ok(false)` when the line is not `/armory`.
    ///
    /// # Errors
    ///
    /// GWToolbox's warning (the syntax line, or "Failed to find armor
    /// item"), or that there is no controlled character.
    pub fn armory_command(&self, typed: &str) -> Result<bool, String> {
        use eden_client::armory::{ArmoryAction, Catalog, parse_command};
        let Some(command) = parse_command(typed) else {
            return Ok(false);
        };
        let command = command.map_err(|e| e.to_string())?;
        let catalog = ARMORY_CATALOG
            .get_or_init(|| {
                Catalog::labelled()
                    .ok()
                    .map(eden_base::armory_view::with_unnamed)
            })
            .as_ref()
            .ok_or("the Armory's piece table will not parse")?;
        let view = self
            .armory_view()
            .ok_or("no controlled character to preview on")?;
        match command
            .resolve(catalog, view.profession, &view.slots)
            .map_err(|e| e.to_string())?
        {
            ArmoryAction::Apply(data) => {
                self.armory_apply(data);
            }
            ArmoryAction::Clear(slot) => self.armory_clear(slot),
            ArmoryAction::Reset => self.armory_reset(),
        }
        Ok(true)
    }

    /// Restyles the controlled character (`eden_client::armory::style`):
    /// drawn, never sent. `false` without one, or for a change its word
    /// cannot take.
    pub fn armory_restyle(&self, change: eden_client::armory::style::StyleChange) -> bool {
        let Some(mut shared) = self.lock() else {
            return false;
        };
        let Some((_, real)) = shared.controlled_player() else {
            return false;
        };
        let drawn = shared.armory.appearance(real);
        let Some(word) = eden_client::armory::style::restyle(drawn, change) else {
            return false;
        };
        shared.armory.restyle(word);
        shared.redress();
        true
    }

    /// Shows the controlled character's `slot` empty (the Armory's "None").
    pub fn armory_clear(&self, slot: EquipSlot) {
        if let Some(mut shared) = self.lock() {
            shared.armory.clear(slot);
            shared.redress();
        }
    }

    /// The controlled character back in its real equipment (the Armory's
    /// "Reset").
    pub fn armory_reset(&self) {
        if let Some(mut shared) = self.lock() {
            shared.armory.reset();
            shared.redress();
        }
    }

    /// The item stream's item data (`352`/`353`'s low half).
    pub fn insert_items(
        &self,
        items: impl IntoIterator<Item = (u32, eden_client::inventory::ItemData)>,
    ) {
        if let Some(mut shared) = self.lock() {
            let mut changed = false;
            for (item, data) in items {
                if shared.items.len() < MAX_ITEMS || shared.items.contains_key(&item) {
                    shared.items.insert(item, data);
                    changed = true;
                }
            }
            if changed {
                shared.redress();
            }
        }
    }

    /// The item stream's item param answers (the high details' codes,
    /// `eden_client::agent_model::wield::find_rvals`).
    pub fn insert_item_params(&self, params: impl IntoIterator<Item = (u32, u32)>) {
        if let Some(mut shared) = self.lock() {
            let mut changed = false;
            for (item, param) in params {
                if shared.item_params.len() < MAX_ITEMS || shared.item_params.contains_key(&item) {
                    shared.item_params.insert(item, param);
                    changed = true;
                }
            }
            if changed {
                shared.rewield();
            }
        }
    }

    /// The item stream's damage type answers (the high details'
    /// codes, `eden_client::agent_model::wield::find_rval2`).
    pub fn insert_item_damage(&self, damage: impl IntoIterator<Item = (u32, u32)>) {
        if let Some(mut shared) = self.lock() {
            let mut changed = false;
            for (item, damage) in damage {
                if shared.item_damage.len() < MAX_ITEMS || shared.item_damage.contains_key(&item) {
                    shared.item_damage.insert(item, damage);
                    changed = true;
                }
            }
            if changed {
                shared.rewield();
            }
        }
    }

    /// `89`'s flag word for the player whose agent is `agent`.
    pub fn set_player_flags(&self, agent: u32, flags: u32) {
        if let Some(mut shared) = self.lock() {
            shared.player_flags.insert(agent, flags);
        }
    }

    /// The player's prebuilt flag: bit `0x800` of the player's own `89` flag word;
    /// `None` with no row yet (the client answers 0 then). Assumed: the client's own
    /// row is the one whose agent is the controlled one.
    pub fn controlled_prebuilt(&self) -> Option<bool> {
        let shared = self.lock()?;
        let agent = shared.controlled?;
        shared
            .player_flags
            .get(&agent)
            .map(|&flags| prebuilt(flags))
    }

    /// `34 Reporter`: `agent` is the player's controlled character, the
    /// world's local player as soon as it exists.
    pub fn set_controlled(&self, agent: u32) {
        if let Some(mut shared) = self.lock() {
            shared.controlled = Some(agent);
            shared.bind_local_player();
        }
    }

    /// The session's agent-model warm-up (OURS, `crate::shell`), which every
    /// map's agent loader subscribes to (`crate::agent_view::offline_set::load_session`).
    pub fn set_agent_warmup(&self, warmup: eden_client::agent_model::AgentWarmup) {
        if let Some(mut shared) = self.lock() {
            shared.agent_warmup = Some(warmup);
        }
    }

    /// The session's agent-model warm-up, if one runs.
    pub fn agent_warmup(&self) -> Option<eden_client::agent_model::AgentWarmup> {
        self.lock()?.agent_warmup.clone()
    }

    /// The decoded agent files every map's agent loader of this session
    /// shares (OURS).
    pub fn agent_decodes(&self) -> Option<eden_client::agent_model::SharedDecodes> {
        Some(self.lock()?.agent_decodes.clone())
    }

    /// Queues the viewer's movement orders for the worker to send.
    pub fn push_moves(&self, moves: impl IntoIterator<Item = MoveCommand>) {
        if let Some(mut shared) = self.lock() {
            for command in moves {
                if shared.moves.len() >= MAX_MOVES {
                    shared.moves.pop_front();
                }
                shared.moves.push_back(command);
            }
        }
    }

    /// Takes the queued movement orders (the worker side).
    pub fn take_moves(&self) -> Vec<MoveCommand> {
        self.lock()
            .map_or_default(|mut shared| shared.moves.drain(..).collect())
    }

    /// Records what tagged model ids draw as. An NPC whose `87` pieces
    /// arrived draws as its pieces on `86`'s file, the skeleton
    /// ([`Self::insert_npc_pieces`]).
    pub fn insert_kinds(&self, kinds: impl IntoIterator<Item = (u32, AgentKind)>) {
        if let Some(mut shared) = self.lock() {
            for (model_id, kind) in kinds {
                let kind = match (kind, shared.pieces.get(&model_id)) {
                    (AgentKind::Npc { model_file_id }, Some(parts)) if !parts.is_empty() => {
                        AgentKind::CompositeNpc {
                            skeleton_file_id: model_file_id,
                            parts: parts.clone(),
                        }
                    }
                    (kind, _) => kind,
                };
                shared.kinds.insert(model_id, kind);
            }
        }
    }

    /// `87 ClassMonsterComposite`'s pieces for NPC tag `model_id`.
    /// The NPC then draws as `CompositeNpc`: `86`'s model file is the
    /// skeleton (its `0x0FA1`, no `0x0FA0` geometry), the pieces its parts.
    /// Either record may come first; no pieces leave `86`'s file drawn alone.
    pub fn insert_npc_pieces(&self, model_id: u32, parts: Vec<u32>) {
        if let Some(mut shared) = self.lock() {
            let kind = match shared.kinds.get(model_id) {
                Some(
                    AgentKind::Npc {
                        model_file_id: skeleton_file_id,
                    }
                    | AgentKind::CompositeNpc {
                        skeleton_file_id, ..
                    },
                ) if !parts.is_empty() => Some(AgentKind::CompositeNpc {
                    skeleton_file_id: *skeleton_file_id,
                    parts: parts.clone(),
                }),
                _ => None,
            };
            if let Some(kind) = kind {
                shared.kinds.insert(model_id, kind);
            }
            shared.pieces.insert(model_id, parts);
        }
    }

    /// `263`, the gadget class message: gadget class `class` draws `model_file_id` at
    /// `scale` percent (`AgentKinds::insert_gadget`).
    pub fn insert_gadget_class(&self, class: u32, model_file_id: u32, scale: u8) {
        if let Some(mut shared) = self.lock() {
            shared.kinds.insert_gadget(class, model_file_id, scale);
        }
    }

    /// Sets gadget class `class`'s word to `word` (`263`'s second word, `264`'s
    /// `1`; `AgentKinds::set_gadget_class_word`), read by the agent view's
    /// select guard each frame.
    pub fn set_gadget_class_word(&self, class: u32, word: u32) {
        if let Some(mut shared) = self.lock() {
            shared.kinds.set_gadget_class_word(class, word);
        }
    }

    /// `345`, item `item` is being picked up
    /// (`eden_client::qol::select_guard::Pickups`); the next
    /// [`SessionWorld::snapshot`] resolves it to the agent drawing it.
    pub fn item_picked_up(&self, item: u32) {
        if let Some(mut shared) = self.lock() {
            shared.kinds.pickups_mut().picked_up(item);
        }
    }

    /// Agent `agent` was created or destroyed: a ground item's
    /// pickup refusal goes with the old agent
    /// (`eden_client::qol::select_guard::Pickups::forget`).
    pub fn agent_renewed(&self, agent: u32) {
        if let Some(mut shared) = self.lock() {
            shared.kinds.pickups_mut().forget(agent);
        }
    }

    /// `277`, the gadget state message: gadget agent `agent`'s state word
    /// (`AgentKinds::set_gadget_state`), read by the agent view each frame.
    pub fn set_gadget_state(&self, agent: u32, state: u32) {
        if let Some(mut shared) = self.lock() {
            shared.kinds.set_gadget_state(agent, state);
        }
    }

    /// `274` / `276` on gadget agent `agent`
    /// (`AgentKinds::set_gadget_paint`), read by the agent view each frame.
    pub fn set_gadget_paint(
        &self,
        agent: u32,
        paint: eden_client::agent_model::gadget::GadgetPaint,
    ) {
        if let Some(mut shared) = self.lock() {
            shared.kinds.set_gadget_paint(agent, paint);
        }
    }

    /// `429`'s parties (`AgentKinds::apply_team_party`).
    pub fn apply_team_parties(
        &self,
        updates: impl IntoIterator<Item = eden_client::observed_parties::TeamPartyUpdate>,
    ) {
        let mut updates = updates.into_iter().peekable();
        if updates.peek().is_none() {
            return;
        }
        if let Some(mut shared) = self.lock() {
            for update in updates {
                shared.kinds.apply_team_party(update);
            }
        }
    }

    /// Team `token`'s first party's colour id
    /// (the team party id `(token, 0)` → the party colour) and
    /// its guild cape (the party tabard), for a prop's `272`.
    pub fn team_party(
        &self,
        token: u32,
    ) -> Option<(u32, Option<eden_client::tabard::GuildTabard>)> {
        let shared = self.lock()?;
        let colour = shared.kinds.team_colour(token)?;
        Some((colour, shared.kinds.team_tabard(token)))
    }

    /// Records names (`eden_link::kinds::KindEvent`'s, mapped by the live
    /// adapter; the mock's, offline).
    pub fn insert_names(&self, records: impl IntoIterator<Item = NameRecord>) {
        if let Some(mut shared) = self.lock() {
            for record in records {
                match record {
                    NameRecord::Class { model_id, name } => shared.names.set_class(model_id, name),
                    NameRecord::Own { agent, name } => shared.names.set_unique(agent, name),
                    NameRecord::GadgetClass { class, name } => {
                        shared.names.set_gadget_class(class, name);
                    }
                }
            }
        }
    }

    /// Records `86`'s class words by tagged model id.
    pub fn insert_class_flags(&self, flags: impl IntoIterator<Item = (u32, ClassWords)>) {
        if let Some(mut shared) = self.lock() {
            shared.class_flags.extend(flags);
        }
    }

    /// The character size adjustments: `86`'s by tagged model id and
    /// `154`'s by agent (`AgentKinds::scale_for_row`).
    pub fn insert_adjustments(
        &self,
        classes: impl IntoIterator<Item = (u32, u32)>,
        agents: impl IntoIterator<Item = (u32, u32)>,
    ) {
        if let Some(mut shared) = self.lock() {
            for (model_id, adjustment) in classes {
                shared.kinds.set_npc_adjustment(model_id, adjustment);
            }
            for (agent, adjustment) in agents {
                shared.kinds.set_unique_adjustment(agent, adjustment);
            }
        }
    }

    /// [`Self::with_world`], `f` also given [`Self::class_flags`]' lookup,
    /// under the one lock (a lock per agent before).
    pub fn with_world_flags<R>(
        &self,
        f: impl FnOnce(&mut World, &dyn Fn(u32) -> ClassWords) -> R,
    ) -> Option<R> {
        self.lock().map(|mut guard| {
            let shared = &mut *guard;
            let class_flags = &shared.class_flags;
            let flags = |model_id: u32| class_flags.get(&model_id).copied().unwrap_or_default();
            let out = f(&mut shared.world, &flags);
            shared.bind_local_player();
            out
        })
    }

    /// The agents wielding a weapon
    /// (`AgentKinds::armed_agents`).
    pub fn armed_agents(&self) -> std::collections::BTreeSet<u32> {
        self.lock().map_or_else(Default::default, |shared| {
            shared.kinds.armed_agents().collect()
        })
    }

    /// The class flags of `model_id`'s NPC class; 0 for a player tag or an
    /// unknown class (the relation read reads none for a player).
    pub fn class_flags(&self, model_id: u32) -> u32 {
        self.lock()
            .and_then(|shared| shared.class_flags.get(&model_id).map(|w| w.flags))
            .unwrap_or(0)
    }

    /// What `agent` draws as: its tagged model id's kind (the Inventory
    /// doll's subject; the viewer may be drawing another set, `EDEN_AGENTS`,
    /// whose agent ids are not the session's).
    pub fn agent_kind(&self, agent: u32) -> Option<AgentKind> {
        let shared = self.lock()?;
        let (model_id, _, _) = shared.world.identity(eden_client::world::AgentId(agent))?;
        shared.kinds.get(model_id).cloned()
    }

    /// Whether tagged model id `model_id` has a kind
    /// (an NPC class's `86` arrived): GWToolbox's transmo creates a class
    /// record only when there is none.
    pub fn has_kind(&self, model_id: u32) -> bool {
        self.lock()
            .is_some_and(|shared| shared.kinds.get(model_id).is_some())
    }

    /// `agent`'s guild as GWToolbox's Info window shows it
    /// (`DrawGuildInfo`): the index (`159`'s `0x1E`), the record's coded name
    /// and tag, faction and faction points; `None` without a guild or record.
    pub fn agent_guild_info(&self, agent: u32) -> Option<eden_base::world_types::InfoGuild> {
        let shared = self.lock()?;
        let index = shared
            .agent_guilds
            .get(&agent)
            .copied()
            .filter(|&g| g != 0)?;
        let r = shared.guilds.record(index)?;
        Some(eden_base::world_types::InfoGuild {
            index,
            name: r.name.0.clone(),
            tag: r.tag.0.clone(),
            faction: r.faction,
            points: r.faction_points,
        })
    }

    /// Tagged model id `model_id`'s NPC class record as
    /// "Add current target" reads it (`86`'s model file and flags, `87`'s
    /// first piece); `None` without an NPC record.
    pub fn class_record(&self, model_id: u32) -> Option<eden_client::qol::transmo::ClassRecord> {
        let shared = self.lock()?;
        let (model_file_id, model_file_data) = match shared.kinds.get(model_id)? {
            AgentKind::Npc { model_file_id } => (*model_file_id, 0),
            AgentKind::CompositeNpc {
                skeleton_file_id,
                parts,
            } => (*skeleton_file_id, parts.first().copied().unwrap_or(0)),
            _ => return None,
        };
        Some(eden_client::qol::transmo::ClassRecord {
            model_file_id,
            model_file_data,
            flags: shared.class_flags.get(&model_id).map_or(0, |w| w.flags),
        })
    }

    /// `agent`'s NPC words as GWToolbox's voice reads them: its model file
    /// (`NPC::model_file_id`), first model piece (`model_files[0]`, 0
    /// without), appearance and NPC id; `None` for a non-NPC.
    pub fn voice_npc(&self, agent: u32) -> Option<eden_base::world_types::VoiceNpc> {
        let shared = self.lock()?;
        let (model_id, _, _) = shared.world.identity(eden_client::world::AgentId(agent))?;
        let (model_file_id, first_piece) = match shared.kinds.get(model_id)? {
            AgentKind::Npc { model_file_id } => (*model_file_id, 0),
            AgentKind::CompositeNpc {
                skeleton_file_id,
                parts,
            } => (*skeleton_file_id, parts.first().copied().unwrap_or(0)),
            _ => return None,
        };
        Some(eden_base::world_types::VoiceNpc {
            model_file_id,
            first_piece,
            appearance: shared
                .class_flags
                .get(&model_id)
                .map_or(0, |w| w.appearance),
            // `player_number`: the NPC id, the tagged model id less its tag.
            npc_id: eden_client::qol::transmo::class_of(model_id).unwrap_or(model_id),
        })
    }

    /// Tagged model id `model_id`'s `86` words and coded
    /// class name (the Info window's NPC block); `None` without an `86`.
    pub fn class_info(
        &self,
        model_id: u32,
    ) -> Option<(ClassWords, Option<eden_client::ui_strings::WireText>)> {
        let shared = self.lock()?;
        let words = *shared.class_flags.get(&model_id)?;
        Some((words, shared.names.class_name(model_id)))
    }

    /// Agent `agent`'s lead weapon's item type (slot 0's, as `rewield` reads
    /// it); `None` when empty or not known.
    pub fn lead_item_type(&self, agent: u32) -> Option<u8> {
        let shared = self.lock()?;
        let id = shared
            .equipment
            .get(&agent)?
            .first()
            .copied()
            .filter(|&id| id != 0)?;
        shared.items.get(&id).map(|data| data.item_type)
    }

    /// OURS: what `agent` holds in its weapon hand and its off-hand, for
    /// scripts: the item's id and type, 0 for none. `None`: not told.
    pub fn hand_items(&self, agent: u32) -> Option<[(u32, u8); 2]> {
        let shared = self.lock()?;
        let slots = shared.equipment.get(&agent)?;
        Some([0, 1].map(|slot| {
            let id = slots.get(slot).copied().unwrap_or(0);
            let known = shared.items.get(&id).filter(|_| id != 0);
            (id, known.map_or(0, |data| data.item_type))
        }))
    }

    /// The item ids `agent` wears by `EquipSlot` index (0: empty), as its
    /// equipment messages set them: all slots (`110`, `111`), or a
    /// monster's two hands alone (`109`). `None`: none came for it. The
    /// Armory's preview is not in them.
    pub fn equipment_ids(&self, agent: u32) -> Option<Vec<u32>> {
        self.lock()?.equipment.get(&agent).cloned()
    }

    /// The warmup notifies' turns (`World::face_source`): each attack, skill
    /// or spell warmup with a source turns its agent to face the source, as the
    /// client does (else attackers swing in whatever direction they stand).
    pub fn face_sources(&self, messages: &[eden_link::game::ItemMessage]) {
        use eden_client::casting::notify::FACE_SOURCE;
        use eden_client::world::AgentId;
        let turns: Vec<(u32, u32)> = messages
            .iter()
            .filter_map(|m| match *m {
                eden_link::game::ItemMessage::AgentNotify {
                    id,
                    agent,
                    src,
                    float: false,
                    ..
                } if FACE_SOURCE.contains(&id) && src != 0 => Some((agent, src)),
                _ => None,
            })
            .collect();
        if turns.is_empty() {
            return;
        }
        self.with_world(|world| {
            for (agent, src) in turns {
                // A side not drawn yet has nothing to turn.
                let _ = world.face_source(AgentId(agent), AgentId(src));
            }
        });
    }

    /// Whether the controlled agent's last status word carries
    /// the dead bit ([`Self::player_statuses`]).
    pub fn player_dead(&self) -> bool {
        self.lock()
            .is_some_and(|shared| shared.player_status & eden_client::agent_stats::STATUS_DEAD != 0)
    }

    /// `240`/`241` for the controlled agent: the local player's status word,
    /// whose dead bit refuses every movement order and stops the walk in
    /// progress (`World::set_local_player_status`); the stopped turn's `CtoS
    /// 64` is queued for the worker.
    pub fn player_statuses(&self, messages: &[eden_link::game::ItemMessage]) {
        let Some(mut shared) = self.lock() else {
            return;
        };
        let Some(controlled) = shared.controlled else {
            return;
        };
        for m in messages {
            let eden_link::game::ItemMessage::AgentStatus { agent, status, .. } = *m else {
                continue;
            };
            if agent != controlled {
                continue;
            }
            shared.player_status = status;
            match shared.world.set_local_player_status(status) {
                Ok(Some(rotate)) => {
                    if shared.moves.len() >= MAX_MOVES {
                        shared.moves.pop_front();
                    }
                    shared.moves.push_back(MoveCommand::Rotate(rotate));
                }
                Ok(None) => {}
                Err(error) => tracing::debug!(%error, "session world: a status was refused"),
            }
        }
    }

    /// [`Self::agent_kind`] with its cape (`shown_cape`), as the world loads
    /// it: a doll's subject.
    pub fn agent_key(&self, agent: u32) -> Option<eden_client::agent_model::ModelKey> {
        let shared = self.lock()?;
        let (model_id, _, _) = shared.world.identity(eden_client::world::AgentId(agent))?;
        let kind = shared.kinds.get(model_id).cloned()?;
        Some(eden_client::agent_model::ModelKey {
            kind,
            cape: shared.kinds.cape(agent),
        })
    }

    /// Agent `agent`'s linked items (the weapons in its hands, from its
    /// equipped slots, `Self::rewield`); none for an unknown agent.
    pub fn agent_links(&self, agent: u32) -> eden_client::agent_model::link::Links {
        self.lock()
            .map_or_default(|shared| shared.kinds.links(agent))
    }

    /// What a window's figure of `agent` holds, from the same slots as
    /// [`Self::agent_links`] (`eden_client::agent_model::link::figure_links`).
    pub fn figure_links(&self, agent: u32) -> eden_client::agent_model::link::Links {
        self.lock().map_or_default(|shared| {
            eden_client::agent_model::link::figure_links(&shared.drawn_slots(agent))
        })
    }

    /// The controlled character's sex index: a composite item's icon and ground
    /// model are drawn for it.
    pub fn controlled_sex(&self) -> Option<u8> {
        self.lock()?.controlled_sex()
    }

    /// The viewer's frame: the agents standing on `ground`, the kinds, their
    /// names, and the instance count (0: no instance entered yet, so no
    /// agents); `None` only if the lock is poisoned.
    pub fn snapshot(&self, ground: &dyn Altitude) -> Option<SessionFrame> {
        let mut shared = self.lock()?;
        let snapshot = shared.world.snapshot(ground);
        // The `345`s resolved to their ground agents before the
        // drop filter, so a hidden item keeps its flag.
        shared.kinds.pickups_mut().resolve(
            snapshot
                .agents
                .iter()
                .filter(|row| row.kind == eden_client::world::AgentKind::Item)
                .map(|row| (row.id.0, row.model_id)),
        );
        let snapshot = shared.drop_filtered(snapshot);
        let mut names: BTreeMap<u32, WireText> = snapshot
            .agents
            .iter()
            .filter_map(|row| {
                let name = match row.kind {
                    // A gadget's; `model_id` its class.
                    eden_client::world::AgentKind::Gadget(_) => {
                        shared.names.gadget_name(row.id.0, row.model_id)
                    }
                    _ => shared.names.coded_name(row.id.0, row.model_id),
                }?;
                Some((row.id.0, name))
            })
            .collect();
        // A name can come before its agent (a henchman's does).
        for (agent, name) in shared.names.unique_names() {
            names.entry(agent).or_insert_with(|| name.clone());
        }
        let plates = snapshot
            .agents
            .iter()
            .filter_map(|row| Some((row.id.0, shared.plate_name(row.id.0, row.model_id)?)))
            .collect();
        // One shared map while the names hold.
        if *shared.frame_names != names {
            shared.frame_names = std::sync::Arc::new(names);
        }
        let names = std::sync::Arc::clone(&shared.frame_names);
        let kinds = shared.with_ground_items(&snapshot);
        let item_types = snapshot
            .agents
            .iter()
            .filter(|row| row.kind == eden_client::world::AgentKind::Item)
            .filter_map(|row| Some((row.id.0, shared.items.get(&row.model_id)?.item_type)))
            .collect();
        let loot = shared.loot_drops(&snapshot);
        Some(SessionFrame {
            snapshot,
            kinds,
            names,
            plates,
            item_types,
            loot,
            instance: shared.instance,
            controlled: shared.world.local_player().map(|p| p.agent.0),
            reported: shared.controlled,
        })
    }

    /// Queues the link's map messages (the worker side; exploration bits and
    /// others' compass strokes, `crate::maps_hud`). A `273 PropState` is
    /// also kept at once for the navmeshes and the camera, so none waits on the
    /// viewer.
    pub fn push_map_messages(
        &self,
        messages: impl IntoIterator<Item = eden_link::game::MapMessage>,
    ) {
        if let Some(mut shared) = self.lock() {
            for message in messages {
                if let eden_link::game::MapMessage::PropState {
                    tag,
                    state,
                    changed,
                } = message
                {
                    shared.props.apply(tag, state, changed);
                    shared.sight.apply(tag, state, changed);
                }
                if shared.map_messages.len() >= MAX_MAP_MESSAGES {
                    shared.map_messages.pop_front();
                }
                shared.map_messages.push_back(message);
            }
        }
    }

    /// `state`'s `Sight` instance states from the kept `273` records
    /// (`SightState::sync`: re-read only after a change, so a state built
    /// after the records still reads them).
    pub fn sync_sight(&self, state: &mut SightState) {
        if let Some(shared) = self.lock() {
            state.sync(&shared.sight);
        }
    }

    /// `navmesh`'s blocked planes from the kept `273` records
    /// (`Navmesh::sync_props`: re-read only after a change).
    pub fn sync_navmesh(&self, navmesh: &mut Navmesh) {
        if let Some(shared) = self.lock() {
            navmesh.sync_props(&shared.props);
        }
    }

    /// The kept `273` records (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn prop_states(&self) -> PropStates {
        self.lock().map_or_default(|shared| shared.props.clone())
    }

    /// The kept `273` records as the camera reads them (tests).
    #[cfg(test)]
    pub fn sight_records(&self) -> SightRecords {
        self.lock().map_or_default(|shared| shared.sight.clone())
    }

    /// Takes the queued map messages (the viewer side).
    pub fn take_map_messages(&self) -> Vec<eden_link::game::MapMessage> {
        self.lock()
            .map_or_default(|mut shared| shared.map_messages.drain(..).collect())
    }

    /// Queues the cinematic messages (the worker side).
    pub fn push_cinematic(
        &self,
        messages: impl IntoIterator<Item = eden_link::game::CinematicMessage>,
    ) {
        if let Some(mut shared) = self.lock() {
            for message in messages {
                if shared.cinematic.len() >= MAX_MAP_MESSAGES {
                    shared.cinematic.pop_front();
                }
                shared.cinematic.push_back(message);
            }
        }
    }

    /// Takes the queued cinematic messages (the viewer side).
    pub fn take_cinematic(&self) -> Vec<eden_link::game::CinematicMessage> {
        self.lock()
            .map_or_default(|mut shared| shared.cinematic.drain(..).collect())
    }

    /// Queues `411`'s music cues (the worker side).
    pub fn push_music_cues(&self, cues: impl IntoIterator<Item = u32>) {
        if let Some(mut shared) = self.lock() {
            for cue in cues {
                if shared.music_cues.len() >= MAX_MUSIC_CUES {
                    shared.music_cues.pop_front();
                }
                shared.music_cues.push_back(cue);
            }
        }
    }

    /// Takes the queued music cues (the viewer side).
    pub fn take_music_cues(&self) -> Vec<u32> {
        self.lock()
            .map_or_default(|mut shared| shared.music_cues.drain(..).collect())
    }

    /// The link's ping times (the worker side) and
    /// its `252` vanquish counts.
    pub fn set_ping(&self, times: (u32, u32), vanquish: (u32, u32)) {
        if let Some(mut shared) = self.lock() {
            shared.ping = times;
            shared.vanquish = vanquish;
        }
    }

    /// The timers' clock (the viewer side): the instance
    /// counter, the drawn copies' clock once `31 Connect` seeded it
    /// (`GW::Map::GetInstanceTime`), and the ping times.
    pub fn timer_clock(&self) -> Option<eden_base::world_types::TimerClock> {
        let shared = self.lock()?;
        Some(eden_base::world_types::TimerClock {
            instance: shared.instance,
            instance_ms: shared.world.is_seeded().then(|| shared.world.now()),
            ping: shared.ping,
            vanquish: shared.vanquish,
            // The map file and spawn.
            load: shared.map.map(|m| (m.map_file_id, m.spawn)),
        })
    }

    /// Queues a `69`–`71` shake (the worker side).
    pub fn push_camera_shake(&self, shake: CameraShake) {
        if let Some(mut shared) = self.lock() {
            if shared.camera_shakes.len() >= MAX_MUSIC_CUES {
                shared.camera_shakes.pop_front();
            }
            shared.camera_shakes.push_back(shake);
        }
    }

    /// The drop filter's settings (the viewer side, each frame).
    pub fn set_drop_rules(&self, rules: eden_client::drop_filter::DropRules) {
        if let Some(mut shared) = self.lock() {
            shared.drops.rules = rules;
        }
    }

    /// The model-id lists at `revision` (the viewer side, when they
    /// change: [`Self::drop_lists_revision`]).
    pub fn set_drop_lists(&self, revision: u64, lists: eden_client::drop_filter::DropLists) {
        if let Some(mut shared) = self.lock() {
            shared.drops.lists = lists;
            shared.drops.lists_revision = Some(revision);
        }
    }

    /// How many drawn drops the filter blocked
    /// (the Drops page button's count, `suppressed_packets.size()`).
    pub fn blocked_drops(&self) -> usize {
        self.lock().map_or(0, |shared| {
            shared.drops.decided.values().filter(|&&h| h).count()
        })
    }

    /// "Spawn all blocked items"
    /// (`SpawnSuppressedItems`, `ItemDrops.cpp` 532–543): every blocked drop
    /// is drawn again, and stays drawn.
    pub fn spawn_blocked_drops(&self) {
        if let Some(mut shared) = self.lock() {
            for hidden in shared.drops.decided.values_mut() {
                *hidden = false;
            }
        }
    }

    /// The revision of the drop lists held (`None`: the defaults).
    pub fn drop_lists_revision(&self) -> Option<u64> {
        self.lock().and_then(|shared| shared.drops.lists_revision)
    }

    /// The item inputs from the link's item messages: `309`'s
    /// owner and the high detail's model id and codes (the worker side).
    pub fn note_drop_items(&self, messages: &[eden_link::game::ItemMessage]) {
        use eden_link::game::ItemMessage as I;
        let Some(mut shared) = self.lock() else {
            return;
        };
        for m in messages {
            match m {
                I::Assign { item, owner, .. } => {
                    shared.drops.owners.insert(*item, u32::from(*owner));
                }
                I::DetailHigh { item, high } => shared.drops.note_detail(*item, high),
                // Every detail of a known item ends its assignment (`350`, `351`,
                // `353`, `354`; GWToolbox's `OnItemReuseId` agrees on `354`).
                I::DetailAll(lo, high) | I::DetailAllReset(lo, high) => {
                    shared.drops.owners.remove(&lo.item);
                    shared.drops.note_detail(lo.item, high);
                }
                // A low detail also revokes the high.
                I::DetailLow(lo) | I::DetailLowReset(lo) => {
                    shared.drops.owners.remove(&lo.item);
                    shared.drops.details.remove(&lo.item);
                }
                _ => {}
            }
        }
    }

    /// `174 OverrideClass(agent, class)` (the worker side):
    /// the agent draws as the class, unless `BlockAvatarForm` drops it for the controlled
    /// agent (`class_override::OverrideFeed::apply`).
    pub fn override_class(&self, agent: u32, class: u32) {
        if let Some(mut shared) = self.lock() {
            let shared = &mut *shared;
            let controlled = shared.controlled;
            shared
                .class_override
                .apply(&mut shared.kinds, (agent, class), controlled);
        }
    }

    /// `BlockAvatarForm` (the viewer, each frame).
    pub fn set_avatar_block(&self, block: bool) {
        if let Some(mut shared) = self.lock() {
            shared.class_override.block = block;
        }
    }

    /// Takes the queued override redraws (the viewer side).
    pub fn take_class_overrides(&self) -> Vec<(u32, bool)> {
        self.lock()
            .map_or_default(|mut shared| shared.class_override.take())
    }

    /// Takes the queued shakes (the viewer side).
    pub fn take_camera_shakes(&self) -> Vec<CameraShake> {
        self.lock()
            .map_or_default(|mut shared| shared.camera_shakes.drain(..).collect())
    }

    /// Applies the guild messages to the guild table (the worker side; the
    /// offline flow's `mock_hud::guild`).
    pub fn apply_guild(&self, messages: &[eden_link::game::GuildMisc]) {
        if messages.is_empty() {
            return;
        }
        if let Some(mut shared) = self.lock() {
            for message in messages {
                shared.guilds.apply(message);
                // `307` ends the login's list and every later change.
                if let eden_link::game::GuildMisc::Sequence { sequence } = message {
                    let roster = shared.guilds.roster();
                    eden_base::report(&format_args!(
                        "guild: sequence {sequence}, {} members, {} invitations",
                        roster.members().len(),
                        roster.invitations().len()
                    ));
                }
            }
            // A record's cape or level may have changed.
            shared.recape();
        }
    }

    /// The world map's two guild reads: the guild GUID (`None`
    /// without a guild) and the hall whose tag it keeps.
    pub fn guild_view(&self) -> GuildView {
        self.lock().map_or_default(|shared| GuildView {
            guid: shared
                .guilds
                .has_guild()
                .then(|| shared.guilds.guild_guid()),
            hall_mission: shared.guilds.hall_mission(),
            guest: shared.guilds.is_guest(),
        })
    }

    /// Reads the guild table (the offline flow's guild answers,
    /// `mock_hud::guild_answer`).
    pub fn with_guild<R>(&self, f: impl FnOnce(&GuildTable) -> R) -> Option<R> {
        self.lock().map(|shared| f(&shared.guilds))
    }

    /// The heroes' agents and names (`PartyHost::hero_names`), for the tags.
    pub fn set_heroes(&self, heroes: Vec<(u32, eden_client::ui_strings::WireText)>) {
        if let Some(mut shared) = self.lock() {
            shared.names.set_heroes(heroes);
        }
    }

    /// `agent`'s coded name (its own, else a hero's, else its class's; no guild tag), for
    /// the guild window's own-row test (the guild character name).
    pub fn coded_name(&self, agent: u32) -> Option<eden_client::ui_strings::WireText> {
        let shared = self.lock()?;
        let (model_id, _, _) = shared.world.identity(eden_client::world::AgentId(agent))?;
        shared.names.coded_name(agent, model_id)
    }

    /// Records `159`'s character notify `0x1E` (the agent's guild notify `(agent,
    /// index)`): each agent's guild index, 0 for none (the worker side).
    pub fn insert_agent_guilds(&self, guilds: impl IntoIterator<Item = (u32, u16)>) {
        if let Some(mut shared) = self.lock() {
            for (agent, guild) in guilds {
                if guild == 0 {
                    shared.agent_guilds.remove(&agent);
                } else {
                    shared.agent_guilds.insert(agent, guild);
                }
            }
            shared.recape();
        }
    }

    /// Agent `agent`'s guild index (the guild notify), 0
    /// for none or unknown.
    pub fn agent_guild(&self, agent: u32) -> u16 {
        self.lock()
            .and_then(|shared| shared.agent_guilds.get(&agent).copied())
            .unwrap_or(0)
    }

    /// `72 CapeVisUpdate`: agent `agent`'s cape shown or hidden.
    pub fn set_cape_visible(&self, agent: u32, visible: bool) {
        if let Some(mut shared) = self.lock() {
            if visible {
                shared.capes_hidden.remove(&agent);
            } else {
                shared.capes_hidden.insert(agent);
            }
            shared.recape();
        }
    }

    /// The instance is an outpost (the agent view's map type is 0): the name
    /// tags' guild templates follow it (the viewer, each frame).
    pub fn set_outpost(&self, outpost: bool) {
        if let Some(mut shared) = self.lock() {
            shared.outpost = outpost;
        }
    }

    /// The guild window's read (`world_ui::hud::guild`): a copy of the guild
    /// table when it changed since `seen` (its generation), and the `306`
    /// responses and the new invitations since the last call.
    pub fn guild_snapshot(
        &self,
        seen: Option<u64>,
    ) -> (
        Option<GuildTable>,
        Vec<(u32, u8)>,
        Vec<eden_link::guild::roster::Invitation>,
    ) {
        self.lock().map_or_default(|mut shared| {
            let responses = shared.guilds.roster_mut().take_responses();
            let arrived = shared.guilds.roster_mut().take_arrived();
            let changed = seen != Some(shared.guilds.generation());
            (changed.then(|| shared.guilds.clone()), responses, arrived)
        })
    }

    /// The instance's map, once one was entered.
    #[cfg(any(test, feature = "test-support"))]
    pub fn map(&self) -> Option<MapEntry> {
        self.lock()?.map
    }

    /// Whether `other` is this same world (a clone of it).
    #[cfg(any(test, feature = "test-support"))]
    pub fn shares(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

/// One viewer frame of the session's world ([`SessionWorld::snapshot`]).
#[derive(Debug)]
pub struct SessionFrame {
    /// The agents, standing on the viewer's ground.
    pub snapshot: WorldSnapshot,
    /// What their tagged model ids draw as.
    pub kinds: AgentKinds,
    /// Each agent's coded name, when the records gave one
    /// (the agent's coded name: its own, else its class's). Shared,
    /// the same `Arc` while the names hold.
    pub names: std::sync::Arc<BTreeMap<u32, WireText>>,
    /// The name plates' names where they differ: a guild member's, tagged
    /// (the character's coded name).
    pub plates: BTreeMap<u32, WireText>,
    /// Each ground item agent's item type, for its drop sound.
    pub item_types: Vec<(u32, u8)>,
    /// Each ground item agent for GWToolbox's Loot
    /// Beacons (`SessionShared::loot_drops`).
    pub loot: Vec<eden_client::loot_beacons::LootDrop>,
    /// Which instance (changes on every map entered, a redirect's too; 0
    /// before the first).
    pub instance: u64,
    /// The world's local player: the controlled agent, once it is in the
    /// world.
    pub controlled: Option<u32>,
    /// `34 Reporter`'s agent, whether or not it is in the world yet.
    pub reported: Option<u32>,
}

#[cfg(test)]
mod tests;
