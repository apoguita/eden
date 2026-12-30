//! What the rest of eden-cli reads from and sets on the map's agents:
//! water, mission, territory, drops, orders, stages, the pick world, the
//! cinematic / detached latches and the agents' points and kinds.

use eden_client::agent_model::AgentKind;
use eden_client::inventory::ItemOrder;
use eden_client::pick::MapPick;
use eden_client::ui_strings::WireText;

use super::MapAgents;
use super::{inner_of, live_mut_of, live_of};
use eden_session::session_world::SessionWorld;

/// This frame's water surface (world `z`, the bobbing sea level)
/// and its record's `mode`, `None` where no water draws: what
/// the character's water state reads (`eden_client::wading`).
pub fn set_water(content: Option<&crate::map_load::content::MapContent>, water: Option<(f32, u8)>) {
    if let Some(mut live) = live_mut_of(content) {
        live.water_now = water;
    }
}

/// Where the player stood in the last drawn frame, while they moved: the rings
/// around their feet (`eden_client::day_night::water`).
pub fn player_walks(content: &crate::map_load::content::MapContent) -> Option<[f32; 3]> {
    let inner = content.agents.inner.as_ref()?;
    inner.live.borrow().walks
}

/// The session's mission, for
/// the footstep's wading land type (`eden_client::wading::DRY_MISSION`).
pub fn set_mission(content: Option<&crate::map_load::content::MapContent>, mission: Option<u32>) {
    if let Some(mut live) = live_mut_of(content) {
        live.mission = mission;
    }
}

/// The account's home territory, for
/// the tame-content test ([`eden_client::agent_model::cast::is_content_tame`]).
pub fn set_home_territory(content: Option<&crate::map_load::content::MapContent>, territory: i32) {
    if let Some(mut live) = live_mut_of(content) {
        live.content_tame = eden_client::agent_model::cast::is_content_tame(territory);
    }
}

/// The local player's dead bit (status `& 0x10`, the
/// status word the view keeps) and whether the view is observing
/// (the observer flag); `(false, false)` with no agents or no player.
pub fn player_death(content: &crate::map_load::content::MapContent) -> (bool, bool) {
    content
        .agents
        .inner
        .as_ref()
        .map_or((false, false), |inner| {
            let live = inner.live.borrow();
            let dead = live.player_id().is_some_and(|id| {
                live.world.status_word(id) & eden_client::agent_model::death::STATUS_DEAD != 0
            });
            (dead, live.observing)
        })
}

impl MapAgents {
    /// Whether there are agents to keep repainting for.
    pub fn animates(&self) -> bool {
        self.inner.is_some()
    }
}

/// While something is dragged onto the world — a compass flag being placed
/// (`eden_maps::maps_hud`) or a carried skill (`eden_feeds::skills_feed`) —
/// the next world click is its drop, not a walk.
pub fn set_world_drop(content: Option<&crate::map_load::content::MapContent>, on: bool) {
    if let Some(mut live) = live_mut_of(content) {
        live.world_drop = on;
    }
}

/// A drop on the world since the last call: the ground point the click's
/// ray met, `None` when it met nothing.
#[allow(
    clippy::option_option,
    reason = "no drop / a drop that met nothing / a point"
)]
pub fn take_world_drop(
    content: Option<&crate::map_load::content::MapContent>,
) -> Option<Option<[f32; 2]>> {
    live_mut_of(content).and_then(|mut live| live.world_drop_point.take())
}

/// The compass's eight flag points (`None` where no flag shows) into the
/// world: each placed flag stands as its slot's model on the map's height
/// (`eden_client::agent_model::world_flags`). Nothing happens before the
/// map's ground pick loads; a flag whose model is still loading comes on a
/// later frame.
pub fn set_world_flags(
    content: Option<&crate::map_load::content::MapContent>,
    points: &[Option<[f32; 2]>; eden_client::maps::compass::flags::FLAG_SLOTS],
) {
    use eden_client::agent_model::world_flags::{FlagModelLoad, flag_model};
    let Some(inner) = inner_of(content) else {
        return;
    };
    let Some(pick) = inner.pick.as_ref() else {
        return;
    };
    let mut live = inner.live.borrow_mut();
    let live = &mut *live;
    // Each placed slot's model, asked for once a frame (a loaded one is a
    // lookup).
    let mut models: Vec<(u32, FlagModelLoad)> = Vec::new();
    for (slot, point) in points.iter().enumerate() {
        let file = flag_model(slot);
        if point.is_none() || models.iter().any(|(f, _)| *f == file) {
            continue;
        }
        let load = match live.effect_model(inner, file) {
            super::effects::EffectLoad::Done(Some(model)) => FlagModelLoad::Loaded {
                sequence: model.sequence,
                length: model.length,
            },
            super::effects::EffectLoad::Done(None) => FlagModelLoad::Refused,
            super::effects::EffectLoad::Loading => FlagModelLoad::Loading,
        };
        models.push((file, load));
    }
    let altitude = |[x, y]: [f32; 2]| {
        pick.altitude(
            eden_pathing::MapPoint::new(x, y, 0),
            eden_client::pick::POINT_RADIUS,
        )
    };
    let model = |file: u32| {
        models
            .iter()
            .find(|(f, _)| *f == file)
            .map_or(FlagModelLoad::Loading, |(_, load)| *load)
    };
    live.ghosts.sync_flags(points, altitude, model);
}

/// The ghosts standing for the world's flags: `(model, position)` by slot
/// ([`set_world_flags`]'s test).
#[cfg(any(test, feature = "test-support"))]
pub fn world_flag_ghosts(
    content: Option<&crate::map_load::content::MapContent>,
) -> Vec<(usize, u32, [f32; 3])> {
    let Some(live) = live_of(content) else {
        return Vec::new();
    };
    (0..eden_client::maps::compass::flags::FLAG_SLOTS)
        .filter_map(|slot| {
            let ghost = live.ghosts.get(live.ghosts.flags().ghost(slot)?)?;
            Some((slot, ghost.model_file_id, ghost.position))
        })
        .collect()
}

/// The local player's `model_state` (in GWCA's `AgentLiving`; the animator's
/// agent flags); `None` without a drawn player.
pub fn player_model_state(content: Option<&crate::map_load::content::MapContent>) -> Option<u32> {
    let live = live_of(content)?;
    let player = live.player_id()?;
    live.world
        .animator(player)
        .map(eden_client::agent_model::AgentAnimator::agent_flags)
}

/// OURS: the way from a point to another as a click on the ground walks it, for
/// scripts; `None` when there is none.
pub fn path_between(
    content: Option<&crate::map_load::content::MapContent>,
    [from, to]: [eden_pathing::MapPoint; 2],
) -> Option<Vec<eden_pathing::MapPoint>> {
    use eden_pathing::{PathOutcome, SearchLimits, path_to_point};
    // A script's way may cross the whole map: no cost is too high.
    let limits = SearchLimits {
        max_cost: f32::MAX,
        max_count: 4096,
    };
    let mut live = live_mut_of(content)?;
    let live = &mut *live;
    let session = live.session.as_ref()?;
    let nav = live.session_player.navmesh(session)?;
    match path_to_point(nav.map(), nav.blocked(), from, to, limits) {
        // Scripts often do not know the goal's plane: its place on another is it.
        PathOutcome::Found(way) | PathOutcome::Partial(way) => {
            Some(way.iter().map(|step| step.point).collect())
        }
        // One that ends short of the goal is no way there.
        PathOutcome::Walked(_) | PathOutcome::NoPath(_) => None,
    }
}

/// OURS: agent `id`'s `model_state` and `weapon_type` (GWCA's `AgentLiving`),
/// for scripts; `None` while it is not drawn.
pub fn agent_state(
    content: Option<&crate::map_load::content::MapContent>,
    id: u32,
) -> Option<(u32, u8)> {
    let live = live_of(content)?;
    let flags = live.world.animator(id)?.agent_flags();
    Some((flags, live.weapon_sounds.get(&id).copied().unwrap_or(0)))
}

/// OURS: what agent `id` holds in its two hands, for scripts
/// ([`eden_session::SessionWorld::hand_items`]).
pub fn agent_hands(
    content: Option<&crate::map_load::content::MapContent>,
    id: u32,
) -> Option<[(u32, u8); 2]> {
    live_of(content)?.session.as_ref()?.hand_items(id)
}

/// OURS: the width and height of agent `id`'s box (GWCA's `width1` and
/// `height1`), for scripts: its pick cylinder, as in the Info window. `None`
/// while it is not drawn.
pub fn agent_size(
    content: Option<&crate::map_load::content::MapContent>,
    id: u32,
) -> Option<[f32; 2]> {
    super::hud::model_size(&live_of(content)?.world, id)
}

/// The window's agent view: new models load off the frame thread
/// ([`super::model_loads`]) from the content's FIRST sync on. A map's first sync is
/// its first `MapView::aim`, which runs before its first [`super::input::walk_frame`]; left
/// to `walk_frame`, it would decode and upload every model of the map in one
/// frame. In the client too, agents arrive over several frames as their models
/// become ready.
pub fn load_off_frame(content: Option<&crate::map_load::content::MapContent>) {
    if let Some(mut live) = live_mut_of(content) {
        live.loads.background = true;
    }
}

/// Whether `content`'s agents load off the frame thread; `None` without an
/// agent view ([`load_off_frame`]'s test).
#[cfg(any(test, feature = "test-support"))]
pub fn loads_off_frame(content: Option<&crate::map_load::content::MapContent>) -> Option<bool> {
    live_of(content).map(|live| live.loads.background)
}

/// The drop lists' revision the session holds: `None` without a
/// session, `Some(None)` before any ([`apply_drop_lists`]).
#[allow(
    clippy::option_option,
    reason = "no session / a session without lists / its revision"
)]
pub fn drop_lists_revision(
    content: Option<&crate::map_load::content::MapContent>,
) -> Option<Option<u64>> {
    let live = live_of(content)?;
    live.session.as_ref().map(SessionWorld::drop_lists_revision)
}

/// The drop filter's model-id lists (the Options
/// lists) at `revision` into the session, when it holds another one
/// ([`drop_lists_revision`]).
pub fn apply_drop_lists(
    content: Option<&crate::map_load::content::MapContent>,
    revision: u64,
    lists: eden_client::drop_filter::DropLists,
) {
    let Some(inner) = inner_of(content) else {
        return;
    };
    if let Some(session) = inner.live.borrow().session.as_ref() {
        session.set_drop_lists(revision, lists);
    }
}

/// How many drawn drops the session's filter
/// blocked; `None` without a session.
pub fn blocked_drops(content: Option<&crate::map_load::content::MapContent>) -> Option<usize> {
    let live = live_of(content)?;
    live.session.as_ref().map(SessionWorld::blocked_drops)
}

/// The Drops page's "Spawn all blocked items"
/// into the session.
pub fn spawn_blocked_drops(content: Option<&crate::map_load::content::MapContent>) {
    let Some(inner) = inner_of(content) else {
        return;
    };
    if let Some(session) = inner.live.borrow().session.as_ref() {
        session.spawn_blocked_drops();
    }
}

/// The loaded map's pick (the quest ribbon's heights); `None` without one.
pub fn map_pick(content: Option<&crate::map_load::content::MapContent>) -> Option<&MapPick> {
    inner_of(content)?.pick.as_ref()
}

/// OURS: the instance map's path map, for scripts; `None` before it loads.
pub fn with_path_map<R>(
    content: Option<&crate::map_load::content::MapContent>,
    read: impl FnOnce(&eden_pathing::PathMap) -> R,
) -> Option<R> {
    let mut live = live_mut_of(content)?;
    let live = &mut *live;
    let session = live.session.as_ref()?;
    live.session_player
        .navmesh(session)
        .map(|navmesh| read(navmesh.map()))
}

pub use eden_base::frame_timing::AgentStages;

/// The agent view's stage times since the last call.
pub fn take_agent_stages(content: Option<&crate::map_load::content::MapContent>) -> AgentStages {
    live_mut_of(content).map_or_default(|mut live| std::mem::take(&mut live.stage_times))
}

/// The game orders the agent view gave since the last call (`CtoS 193`).
pub fn take_orders(content: Option<&crate::map_load::content::MapContent>) -> Vec<ItemOrder> {
    live_mut_of(content).map_or_default(|mut live| std::mem::take(&mut live.orders))
}

/// Whether a cinematic plays, each frame. While one does
/// the agent view's UI is hidden, as in the client: the character draws no
/// character bar ([`eden_client::char_bar::gate`]'s `ui_visible`), and no
/// agent is hovered or picked. The hover a cinematic found is dropped.
pub fn set_cinematic(content: Option<&crate::map_load::content::MapContent>, playing: bool) {
    if let Some(inner) = inner_of(content) {
        let mut live = inner.live.borrow_mut();
        if playing && !live.cinematic {
            live.hover = None;
            live.tag_under = None;
        }
        live.cinematic = playing;
    }
}

/// (OURS): detaches the view from the
/// session's character, or brings it back. Entering stops the character as
/// the cancel action does (`CtoS 40` and the stop, queued before
/// the gates close), turns the client's debug camera on and holds it on,
/// drops the hover and any click not yet cast, and from the next frame no
/// agent is drawn. While detached the walk takes no key, stick or held
/// button and no click picks or walks. Leaving turns the follow camera back
/// on and shows the agents. Nothing without a session's player.
pub fn set_detached(content: Option<&crate::map_load::content::MapContent>, on: bool) {
    let Some(inner) = inner_of(content) else {
        return;
    };
    inner.live.borrow_mut().set_detached(on);
}

/// Client control of the character was removed: autorun goes off and the walk
/// stops. Nothing without a session's player.
pub fn drop_own_control(content: Option<&crate::map_load::content::MapContent>) {
    if let Some(mut live) = live_mut_of(content) {
        live.drop_own_control();
    }
}

/// Whether [`set_detached`] holds the view away from the character.
pub fn detached(content: Option<&crate::map_load::content::MapContent>) -> bool {
    live_of(content).is_some_and(|live| live.detached)
}

/// Agent `id`'s kind as last drawn (the Inventory doll's subject).
pub fn agent_kind(
    content: Option<&crate::map_load::content::MapContent>,
    id: u32,
) -> Option<AgentKind> {
    let inner = inner_of(content)?;
    inner.live.borrow().kinds.get(&id).cloned()
}

/// Where drawn agent `id` stands (game world, −Z up): the cinematic's
/// character look-at.
pub fn agent_point(
    content: Option<&crate::map_load::content::MapContent>,
    id: u32,
) -> Option<[f32; 3]> {
    let live = live_of(content)?;
    live.world.placement(id).map(|(p, _)| p.position)
}

/// The terrain's altitude at `(x, y)` (game world, −Z up): the cinematic's
/// statement-9 position, the same heightmap the agents stand on.
pub fn terrain_altitude(
    content: Option<&crate::map_load::content::MapContent>,
    xy: [f32; 2],
) -> Option<f32> {
    let inner = inner_of(content)?;
    eden_base::ground::Ground::of(&inner.terrain)
        .position((xy[0], xy[1]))
        .map(|[_, _, z]| z)
}

impl MapAgents {
    /// The ground under `xy` for the air fog's base (`map_view::upload`): the
    /// agents' heightmap ([`terrain_altitude`]), else, with no agent set, the
    /// map's own (plain headless shots kept none, so the base fell back
    /// to the free camera's focus, thousands of units up).
    pub fn fog_ground(&self, xy: [f32; 2]) -> Option<f32> {
        let terrain = match self.inner.as_ref() {
            Some(inner) => &inner.terrain,
            None => self.ground.as_ref()?,
        };
        eden_base::ground::Ground::of(terrain)
            .position((xy[0], xy[1]))
            .map(|[_, _, z]| z)
    }
}

/// This frame's ground items with their coded names, for
/// GWToolbox's Loot Beacons; none without a session.
pub fn loot_drops(
    content: Option<&crate::map_load::content::MapContent>,
) -> Vec<(eden_client::loot_beacons::LootDrop, Option<WireText>)> {
    let Some(live) = live_of(content) else {
        return Vec::new();
    };
    live.loot
        .iter()
        .map(|d| (*d, live.names.get(&d.agent).cloned()))
        .collect()
}

/// The beacons' beams and rings, drawn from the next
/// upload (`eden_maps::maps_hud::loot_beacons`).
pub fn set_loot_beacons(
    content: Option<&crate::map_load::content::MapContent>,
    beams: &[eden_render::scene::particles::ParticleVertex],
    rings: &[eden_render::scene::particles::ParticleVertex],
) {
    if let Some(inner) = inner_of(content) {
        let mut live = inner.live.borrow_mut();
        live.loot_beams.clear();
        live.loot_beams.extend_from_slice(beams);
        live.loot_rings.clear();
        live.loot_rings.extend_from_slice(rings);
    }
}

/// The loaded map's rect, for the compass terrain
/// (`eden_maps::maps_hud`); `None` without a pick.
pub fn map_rect(content: Option<&crate::map_load::content::MapContent>) -> Option<[f32; 4]> {
    inner_of(content)?.pick.as_ref().map(MapPick::map_rect)
}

/// Whether the map's agent layer is there to stage the Effect viewer on.
pub fn has_stage(content: Option<&crate::map_load::content::MapContent>) -> bool {
    content.is_some_and(|c| c.agents.inner.is_some())
}

/// Hands the Effect viewer `command` (`super::viewer_play`); `false` without
/// an agent layer.
pub fn viewer_command(
    content: Option<&crate::map_load::content::MapContent>,
    command: super::viewer_play::ViewerCommand,
) -> bool {
    let Some(inner) = inner_of(content) else {
        return false;
    };
    inner.live.borrow_mut().viewer.push(command);
    true
}

/// The Effect viewer's play status and the dummy's foot.
pub fn viewer_status(
    content: Option<&crate::map_load::content::MapContent>,
) -> (super::viewer_play::PlayStatus, Option<[f32; 3]>) {
    inner_of(content).map_or((super::viewer_play::PlayStatus::Idle, None), |inner| {
        let live = inner.live.borrow();
        (live.viewer_status(), live.viewer.foot())
    })
}

/// Hands the Effect viewer the composite its next skill play plays;
/// `false` without an agent layer.
pub fn viewer_set_skill(
    content: Option<&crate::map_load::content::MapContent>,
    composite: eden_client::effect_index::compose::Composite,
) -> bool {
    let Some(inner) = inner_of(content) else {
        return false;
    };
    inner.live.borrow_mut().viewer.set_skill(composite);
    true
}

/// The Effect viewer's live numbers (particles, their box).
pub fn viewer_stats(
    content: Option<&crate::map_load::content::MapContent>,
) -> super::viewer_play::stage::StageStats {
    inner_of(content).map_or_else(Default::default, |inner| inner.live.borrow().viewer.stats())
}

/// The Effect viewer's authoring view: the playing effect's clouds, its
/// emitters' bands.
pub fn viewer_authoring(
    content: Option<&crate::map_load::content::MapContent>,
) -> super::viewer_play::authoring::AuthoringFrame {
    inner_of(content).map_or_else(Default::default, |inner| {
        inner.live.borrow().viewer.authoring()
    })
}

/// Texture file `file` decoded for a window (a skill icon): its size and
/// RGBA8 texels; `None` when it will not decode. Through a loader of its
/// own, opened once.
pub fn decode_ui_texture(file: u32) -> Option<([usize; 2], Vec<u8>)> {
    use std::sync::{Mutex, OnceLock};
    static LOADER: OnceLock<Option<Mutex<eden_client::agent_model::AgentLoader>>> = OnceLock::new();
    let loader = LOADER
        .get_or_init(|| super::offline_set::open_loader("skill icons").map(Mutex::new))
        .as_ref()?;
    let texture = loader.lock().ok()?.load_texture(file)?;
    let size = [texture.width(), texture.height()].map(|v| usize::try_from(v).unwrap_or(0));
    let pixels = texture.pixels();
    let need = size[0].saturating_mul(size[1]).saturating_mul(4);
    (need <= pixels.len()).then(|| (size, pixels.to_vec()))
}

/// Model `file`'s authoring view read headless, through a loader of its
/// own (the Effects window's shot; [`super::viewer_play::authoring::headless`]).
pub fn headless_authoring(
    file: u32,
    seconds: f32,
) -> super::viewer_play::authoring::AuthoringFrame {
    super::offline_set::open_loader("effects shot").map_or_else(Default::default, |loader| {
        super::viewer_play::authoring::headless(&loader, file, seconds)
    })
}

/// The Effect viewer's dummy facing and the target dummy's foot.
pub fn viewer_line(
    content: Option<&crate::map_load::content::MapContent>,
) -> ([f32; 2], Option<[f32; 3]>) {
    inner_of(content).map_or((super::viewer_play::DUMMY_FACING, None), |inner| {
        let live = inner.live.borrow();
        (live.viewer.facing(), live.viewer.target_foot())
    })
}

/// The Effect viewer's skill play: each event's length once fired.
pub fn viewer_skill_lengths(
    content: Option<&crate::map_load::content::MapContent>,
) -> Vec<Option<f32>> {
    inner_of(content).map_or_else(Vec::new, |inner| inner.live.borrow().viewer.skill_lengths())
}

/// The Effect viewer's play clock, while a play is up.
pub fn viewer_clock(
    content: Option<&crate::map_load::content::MapContent>,
) -> Option<super::viewer_play::transport::PlayClock> {
    let inner = inner_of(content)?;
    inner.live.borrow().viewer.clock()
}

/// The effect and aura tables from the game executable beside `EDEN_GAME_DAT`, each
/// read once.
pub fn effect_tables() -> (
    Option<&'static eden_client::agent_model::cast::EffectTable>,
    Option<&'static eden_client::agent_model::cast::EffectTable>,
) {
    (super::effects::effect_table(), super::effects::aura_table())
}
