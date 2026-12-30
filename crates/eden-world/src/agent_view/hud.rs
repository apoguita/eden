//! The HUD's view of the agent view (`crate::world_ui::hud`): each drawn
//! agent's identity (tagged model id, agent type, team token, its NPC
//! class's flags, for the target bar's relation and backdrop), and the
//! selection clears the target
//! bar asks for (its close button, a death with relation ≠ 1).

use std::collections::BTreeMap;

use eden_client::world::AgentId;

use super::GHOST_ID_BASE;
use super::{live_mut_of, live_of};

/// The drawn model's pick cylinder under the agent's scale: radius, height.
pub(super) fn model_size(
    scene: &eden_client::agent_model::AgentScene,
    agent: u32,
) -> Option<[f32; 2]> {
    let (placement, index) = scene.placement(agent)?;
    let cylinder = scene.model(index)?.pick_cylinder();
    Some([
        cylinder.radius * placement.scale,
        (cylinder.top - cylinder.bottom) * placement.scale,
    ])
}
pub use eden_base::world_types::Identity;

pub use eden_base::world_types::InfoAgentFacts;

/// Every drawn agent's identity and every agent's of the session's table
/// (the observer mission map's dots), from the session's world; empty for
/// the offline set (its agents have no records).
pub fn identities(
    content: Option<&crate::map_load::content::MapContent>,
) -> BTreeMap<u32, Identity> {
    let Some(live) = live_of(content) else {
        return BTreeMap::new();
    };
    let Some(session) = live.session.as_ref() else {
        return BTreeMap::new();
    };
    let ids: std::collections::BTreeSet<u32> = live
        .world
        .agents()
        .map(|(id, _)| id)
        .filter(|&id| id < GHOST_ID_BASE)
        .chain(live.table.iter().map(|t| t.id))
        .collect();
    session
        .with_world_flags(|world, flags| {
            ids.iter()
                .filter_map(|&id| {
                    let (model_id, kind, team_token) = world.identity(AgentId(id))?;
                    Some((
                        id,
                        Identity {
                            model_id,
                            kind,
                            team_token,
                            class_flags: flags(model_id).flags,
                            primary: flags(model_id).primary,
                        },
                    ))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// `agent`'s game-plane point now (the point at a time), for
/// the Pcons window's final-room check; `None` without a session or agent.
pub fn agent_xy(
    content: Option<&crate::map_load::content::MapContent>,
    agent: u32,
) -> Option<[f32; 2]> {
    let live = live_of(content)?;
    let session = live.session.as_ref()?;
    session
        .with_world(|w| {
            w.motion(AgentId(agent)).map(|m| {
                let p = m.point_at(w.now(), None);
                [p.x, p.y]
            })
        })
        .flatten()
}

/// [`InfoAgentFacts`] of `agent` (all `None` offline).
pub fn info_agent_facts(
    content: Option<&crate::map_load::content::MapContent>,
    agent: u32,
) -> InfoAgentFacts {
    let Some(live) = live_of(content) else {
        return InfoAgentFacts::default();
    };
    let Some(session) = live.session.as_ref() else {
        return InfoAgentFacts::default();
    };
    let id = AgentId(agent);
    let read = session
        .with_world(|w| {
            let motion = w
                .motion(id)
                .map(|m| (m.velocity_at(w.now()), m.point.plane));
            (motion, w.identity(id).map(|(model, _, _)| model))
        })
        .unwrap_or_default();
    let (motion, model) = read;
    let scene = &live.world;
    let bounds = model_size(scene, agent);
    let animation = scene.animator(agent).map(|animator| {
        let state = animator.state().map_or(0, u32::from);
        (
            state,
            scene.sequence_id(agent),
            animator.rate(),
            scene.sequence_length(agent),
        )
    });
    InfoAgentFacts {
        class: model.and_then(|m| session.class_info(m)),
        bounds,
        animation,
        weapon: session.lead_item_type(agent),
        velocity: motion.map(|(v, _)| v),
        plane: motion.map(|(_, p)| p),
        npc: model.and_then(|m| session.class_record(m)),
        guild: session.agent_guild_info(agent),
        sex: match session.agent_kind(agent) {
            Some(eden_client::agent_model::AgentKind::Player { appearance, .. }) => {
                eden_client::ui_creation::appearance_sex(appearance)
            }
            _ => 0,
        },
    }
}

/// Agent `agent`'s identity from the session's world, drawn or not (the
/// name tags' own team token while the controlled agent's model is not
/// drawn); `None` offline or for an agent the world does not know.
pub fn session_identity(
    content: Option<&crate::map_load::content::MapContent>,
    agent: u32,
) -> Option<Identity> {
    let live = live_of(content)?;
    let session = live.session.as_ref()?;
    let (model_id, kind, team_token) = session
        .with_world(|world| world.identity(AgentId(agent)))
        .flatten()?;
    Some(Identity {
        model_id,
        kind,
        team_token,
        class_flags: session.class_flags(model_id),
        primary: 0,
    })
}

/// Every session agent's coded name this frame, drawn or not (the party
/// window's rows); empty offline.
pub fn session_names(
    content: Option<&crate::map_load::content::MapContent>,
) -> std::sync::Arc<BTreeMap<u32, eden_client::ui_strings::WireText>> {
    let Some(live) = live_of(content) else {
        return std::sync::Arc::default();
    };
    if live.session.is_none() {
        return std::sync::Arc::default();
    }
    // The frame's shared map, not a copy.
    std::sync::Arc::clone(&live.names)
}

/// A selection removal / a manual selection of 0: the selection goes if
/// it is `agent`.
pub fn deselect(content: Option<&crate::map_load::content::MapContent>, agent: u32) {
    let Some(mut live) = live_mut_of(content) else {
        return;
    };
    if live.selection.agent == Some(agent) {
        live.selection.agent = None;
    }
}
