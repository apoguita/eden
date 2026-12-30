//! What a script asks in the middle of its frame ([`eden_python::World`]).
//!
//! The adapter's `modules/Py*.py` ask these by name. An answer stays in this
//! process; nothing here logs.

use std::cell::RefCell;

use eden_client::pick::{MapPick, POINT_RADIUS};
use eden_client::script_files::ScriptFiles;
use eden_client::ui_strings::WireText;
use eden_hud::world_ui::script_view::ScriptHosts;
use eden_python::{Json, World, object};
use eden_ui::game::strings::{StringState, plain_text};

use crate::agent_view::api;
use crate::map_view::MapView;

/// The game's files, opened at the first question about one: `None` inside when
/// they do not open.
pub(super) type Files = Option<Option<ScriptFiles>>;

/// The map view of this frame, to be asked.
pub(super) struct Answers<'a> {
    view: RefCell<Option<&'a mut MapView>>,
    files: RefCell<&'a mut Files>,
}

impl<'a> Answers<'a> {
    pub(super) const fn new(view: Option<&'a mut MapView>, files: &'a mut Files) -> Self {
        Self {
            view: RefCell::new(view),
            files: RefCell::new(files),
        }
    }

    fn pick<R>(&self, read: impl FnOnce(&MapPick) -> R) -> Option<R> {
        let view = self.view.borrow();
        api::map_pick(view.as_ref()?.content.as_ref()).map(read)
    }

    fn paths<R>(&self, read: impl FnOnce(&eden_pathing::PathMap) -> R) -> Option<R> {
        let view = self.view.borrow();
        api::with_path_map(view.as_ref()?.content.as_ref(), read)
    }

    /// Reads the interface.
    fn hosts(&self, read: impl FnOnce(ScriptHosts<'_>) -> Option<Json>) -> Option<Json> {
        self.view
            .borrow_mut()
            .as_mut()?
            .world_ui(|ui, _, _| read(ui.script_hosts()))?
    }

    fn files<R>(&self, read: impl FnOnce(&ScriptFiles) -> R) -> Option<R> {
        let mut files = self.files.borrow_mut();
        files.get_or_insert_with(open).as_ref().map(read)
    }

    /// Where the game's texts are, and the language it is played in.
    fn texts(&self) -> Option<Json> {
        let language = self
            .view
            .borrow_mut()
            .as_mut()?
            .world_ui(|_, _, res| res.strings().language().0)?;
        self.files(|files| {
            object! {
                "language": language,
                "in_a_file": files.texts_in_a_file(),
                "files": Json::list(files.texts().iter().cloned()),
            }
        })
    }

    /// The instance's district, the foes of a vanquish, and what the character
    /// has done and unlocked, as the map windows show them.
    fn area(&self) -> Option<Json> {
        let view = self.view.borrow();
        let maps = view.as_ref()?.script_maps();
        let done = maps.completion_bits();
        let bits = |words: &[u32]| Json::list(words.iter().copied());
        Some(object! {
            "here": maps.party_search_here().map(|here| object! {
                "region": here.region,
                "language": here.language,
                "district": here.district,
            }),
            "foes": [maps.vanquish_status.0, maps.vanquish_status.1],
            "missions": bits(&done.primary),
            "bonus": bits(&done.secondary),
            "hard_missions": bits(&done.hard_primary),
            "hard_bonus": bits(&done.hard_secondary),
            "unlocked": bits(&done.unlocked),
            "vanquished": bits(&done.vanquish),
            "world_map": maps.world_map_opaque(),
        })
    }

    /// Whether a text field of the game has the keys.
    fn typing(&self) -> Option<Json> {
        let mut view = self.view.borrow_mut();
        view.as_mut()?.world_ui(|_, tree, _| {
            let edits = tree.key_focus().is_some_and(|control| {
                tree.control_mut::<eden_ui::game::widgets::edit_box::EditBox>(control)
                    .is_some()
            });
            edits.into()
        })
    }

    /// The chat's lines as the player reads them; null for one still on its
    /// way. They go to the script alone, never to a log.
    fn chat(&self) -> Option<Json> {
        let mut view = self.view.borrow_mut();
        view.as_mut()?.world_ui(|ui, _, res| {
            let keys: Vec<_> = ui.script_hosts().chat.row_keys().collect();
            Json::list(keys.into_iter().map(|key| match res.strings().get(key) {
                StringState::Ready(text) => Json::from(plain_text(&text)),
                StringState::Pending => Json::Null,
                StringState::Failed(_) => Json::from(""),
            }))
        })
    }

    /// The pet of a character, by the character's agent.
    fn pet(&self, owner: u32) -> Option<Json> {
        let mut view = self.view.borrow_mut();
        view.as_mut()?.world_ui(|ui, _, _| {
            let (pet, name) = ui.script_pet(owner)?;
            Some(object! {
                "agent": pet.agent,
                "mode": pet.mode,
                "target": pet.target,
                "name": Json::list(name.iter().copied()),
            })
        })?
    }

    /// What few scripts read of an agent.
    fn agent(&self, agent: u32) -> Option<Json> {
        let mut view = self.view.borrow_mut();
        let view = view.as_mut()?;
        let facts = crate::agent_view::hud::info_agent_facts(view.content.as_ref(), agent);
        let hands = api::agent_hands(view.content.as_ref(), agent);
        view.world_ui(|ui, _, _| {
            let effects = ui.script_hosts().effects;
            object! {
                "animation": facts.animation.map(|(code, id, speed, _)| {
                    Json::List(vec![code.into(), id.unwrap_or(0).into(), speed.into()])
                }),
                "guild": facts.guild.map_or(0, |guild| u32::from(guild.index)),
                "npc": facts.npc.map(|npc| Json::from([npc.model_file_id, npc.flags])),
                "hands": hands.map(|hands| {
                    Json::list(hands.map(|(id, kind)| [id, u32::from(kind)]))
                }),
                "modes": ui.script_modes(agent),
                "morale": effects.morale_of(agent),
                "minions": effects.minions_of(agent),
            }
        })
    }

    /// Where the flags stand: the party's, then the own heroes' in their
    /// order; null for one not placed.
    fn flags(&self) -> Option<Json> {
        let view = self.view.borrow();
        let flags = view.as_ref()?.script_maps().world_flags();
        Some(Json::list(flags.map(|flag| {
            flag.map(|at| Json::List(at.map(Json::from).to_vec()))
        })))
    }

    /// `ray`: where a ray meets the map, and on which plane. `ground_ray`: how
    /// far along it, in its own length, it meets the ground.
    fn map_ray(&self, question: &str) -> Option<Json> {
        let mut words = question.split('\t');
        let ground = words.next()? == "ground_ray";
        let numbers: Vec<f32> = words.map(str::parse).collect::<Result<_, _>>().ok()?;
        let &[x, y, z, dx, dy, dz] = numbers.as_slice() else {
            return None;
        };
        let (from, along) = ([x, y, z], [dx, dy, dz]);
        self.pick(|pick| {
            if ground {
                let mut part = 1.0;
                return pick
                    .ground_clip(from, along, &mut part)
                    .then(|| part.into());
            }
            let ([x, y, z], plane) = pick.intersection(from, along)?;
            Some(Json::List(vec![x.into(), y.into(), z.into(), plane.into()]))
        })?
    }

    /// The way between two points, `x y plane x y plane`.
    fn way(&self, question: &str) -> Option<Json> {
        let mut words = question.split('\t').skip(1);
        let mut point = || {
            let at = [words.next()?.parse().ok()?, words.next()?.parse().ok()?];
            Some(eden_pathing::MapPoint::new(
                at[0],
                at[1],
                words.next()?.parse().ok()?,
            ))
        };
        let ends = [point()?, point()?];
        let view = self.view.borrow();
        let way = crate::agent_view::api::path_between(view.as_ref()?.content.as_ref(), ends)?;
        Some(Json::list(way.iter().map(|at| {
            Json::List(vec![at.x.into(), at.y.into(), at.plane.into()])
        })))
    }

    /// An agent's coded name.
    fn name(&self, agent: u32) -> Option<Json> {
        self.view
            .borrow_mut()
            .as_mut()?
            .world_ui(|ui, _, _| ui.script_name(agent).map(coded))?
    }
}

fn open() -> Option<ScriptFiles> {
    let exe = eden_base::game_exe::program()?;
    let dat = crate::launcher::profile::game_dat()?;
    ScriptFiles::open(&dat, &exe)
}

impl World for Answers<'_> {
    fn planes(&self) -> u32 {
        self.paths(|map| planes(map).count())
            .and_then(|count| u32::try_from(count).ok())
            .unwrap_or(1)
    }

    fn ground(&self, [x, y]: [f32; 2], plane: u32) -> Option<f32> {
        self.pick(|pick| pick.altitude(eden_pathing::MapPoint::new(x, y, plane), POINT_RADIUS))
    }

    fn ray(&self, from: [f32; 3], direction: [f32; 3]) -> Option<[f32; 3]> {
        self.pick(|pick| pick.intersection(from, direction))
            .flatten()
            .map(|(hit, _)| hit)
    }

    fn cells(&self, plane: u32) -> Vec<[f32; 6]> {
        self.paths(|map| {
            map.plane(plane).map_or_default(|plane| {
                let cells = plane.trapezoids.iter();
                cells
                    .map(|t| {
                        [
                            t.x_top_left,
                            t.x_top_right,
                            t.y_top,
                            t.x_bottom_left,
                            t.x_bottom_right,
                            t.y_bottom,
                        ]
                    })
                    .collect()
            })
        })
        .unwrap_or_default()
    }

    fn ask(&self, question: &str) -> Option<String> {
        let mut words = question.split('\t');
        let name = words.next()?;
        let number = words.next().and_then(|word| word.parse::<u32>().ok());
        let answer = match (name, number) {
            ("paths", _) => self.paths(paths),
            ("texts", _) => self.texts(),
            ("name", Some(agent)) => self.name(agent),
            ("party", _) => self.hosts(party),
            ("bar", Some(agent)) => self.hosts(|h| bar(h, agent)),
            ("effects", Some(agent)) => self.hosts(|h| Some(effects(h, agent))),
            ("bags", _) => self.hosts(bags),
            ("item", Some(id)) => self.hosts(|h| item(h, id)),
            ("quests", _) => self.hosts(|h| Some(quests(h))),
            ("dialog", _) => self.hosts(dialog),
            ("area", _) => self.area(),
            ("ping", _) => self.hosts(|h| h.ping.map(|(now, average)| Json::from([now, average]))),
            ("trade", _) => self.hosts(|h| Some(trade(h))),
            ("path", _) => self.way(question),
            ("storage", _) => self.hosts(|h| Some(h.inventory.storage_shown().into())),
            ("typing", _) => self.typing(),
            ("chat", _) => self.chat(),
            ("alcohol", _) => self.hosts(|h| {
                Some(Json::List(vec![
                    u32::from(h.alcohol.0).into(),
                    u32::try_from(h.alcohol.1).ok()?.into(),
                ]))
            }),
            ("listener", _) => {
                let name = question.split('\t').nth(1)?;
                let id = crate::world_ui::script_order::listener_option(name)?;
                self.hosts(|h| Some(h.prefs.get(id).into()))
            }
            ("flags", _) => self.flags(),
            ("windows", _) => self.files(|files| {
                Json::list(files.windows().iter().map(|window| {
                    object! {
                        "handler": window.handler,
                        "name": window.name,
                        "flags": window.flags,
                        "content": window.content,
                        "property": window.property,
                        "title": Json::list(window.title_units()),
                    }
                }))
            }),
            ("hovered_item", _) => {
                let mut view = self.view.borrow_mut();
                let item = view
                    .as_mut()?
                    .world_ui(|ui, tree, _| ui.hovered_item_id(tree))?;
                Some(item.unwrap_or(0).into())
            }
            ("ray" | "ground_ray", _) => self.map_ray(question),
            ("title_tier", Some(player)) => {
                self.hosts(|h| Some(h.titles.selected(player.try_into().ok()?).into()))
            }
            ("hovered_skill", _) => {
                let mut view = self.view.borrow_mut();
                let skill = view
                    .as_mut()?
                    .world_ui(|ui, tree, _| ui.hovered_skill_id(tree))?;
                Some(skill.unwrap_or(0).into())
            }
            ("agent", Some(agent)) => self.agent(agent),
            ("pet", Some(owner)) => self.pet(owner),
            ("status", _) => self.hosts(|h| Some(u32::from(h.status).into())),
            ("account_name", _) => {
                self.hosts(|h| Some(Json::list(h.sheets.account_name()?.iter().copied())))
            }
            ("bool" | "int" | "enum", Some(index)) => self.hosts(|h| {
                let index = u8::try_from(index).ok()?;
                let id = eden_hud::world_ui::script_order::option_id(name, index)?;
                Some(h.prefs.get(id).into())
            }),
            ("characters", _) => self.hosts(|h| Some(characters(h))),
            ("ranks", Some(agent)) => self.hosts(|h| ranks(h, agent)),
            ("merchant", _) => self.hosts(|h| Some(merchant(h))),
            ("player", _) => self.hosts(|h| Some(player(h))),
            _ => None,
        }?;
        Some(answer.to_string())
    }

    fn bytes(&self, question: &str) -> Option<Vec<u8>> {
        let mut words = question.split('\t');
        let name = words.next()?;
        let number = words.next()?.parse::<u32>().ok()?;
        match name {
            "file" => {
                let stream = words.next()?.parse().ok()?;
                self.files(|files| files.read(number, stream).map(|file| file.to_vec()))?
            }
            "map" => self.files(|files| files.map(number).map(<[u8]>::to_vec))?,
            // The skill's row, as the game keeps it.
            "skill" => {
                let skill = eden_client::skill::SkillId(number);
                let table = eden_base::game_tables::exe_table()?;
                table.raw_row(skill).map(|row| row.to_vec())
            }
            _ => None,
        }
    }
}

/// A coded text's units.
fn coded(text: &WireText) -> Json {
    Json::list(text.script_units().iter().copied())
}

/// The map's planes, the ground first.
fn planes(map: &eden_pathing::PathMap) -> impl Iterator<Item = &eden_pathing::Plane> {
    (0..u32::from(u16::MAX)).map_while(|plane| map.plane(plane))
}

/// Every plane's cells and portals, as the DLL's `PathingMap` has them.
fn paths(map: &eden_pathing::PathMap) -> Json {
    Json::list(planes(map).map(|plane| {
        object! {
            "portals": Json::list(plane.portals.iter().map(|portal| object! {
                "to": portal.neighbour_plane,
                "key": portal.shared_id,
                "flags": portal.flags,
                "cells": plane.portal_trapezoids(portal).unwrap_or_default().to_vec(),
            })),
            "cells": Json::list(plane.trapezoids.iter().map(|t| Json::List(vec![
                Json::from(t.neighbours),
                Json::from(t.portals),
                Json::from([
                    t.x_top_left,
                    t.x_top_right,
                    t.y_top,
                    t.x_bottom_left,
                    t.x_bottom_right,
                    t.y_bottom,
                ]),
            ]))),
        }
    }))
}

/// The player's party, in the server's order.
fn party(hosts: ScriptHosts<'_>) -> Option<Json> {
    let host = hosts.party;
    let party = host.client_party()?;
    let professions = |agent: u32| {
        let (primary, secondary) = host.professions_of(agent).unwrap_or_default();
        [primary, secondary]
    };
    Some(object! {
        "id": party.id,
        "players": Json::list(party.players.iter().map(|member| object! {
            "player": member.player,
            "flags": member.flags,
            "agent": host.agent_of(member.player),
        })),
        "heroes": Json::list(party.heroes.iter().map(|hero| object! {
            "agent": hero.agent,
            "owner": hero.owner,
            "hero": hero.hero,
            "level": hero.level,
            "professions": professions(hero.agent),
            "mode": hosts.hud.hero_mode(hero.agent),
            "target": hosts.hud.hero_target(hero.agent),
        })),
        "henchmen": Json::list(party.henchmen.iter().map(|henchman| object! {
            "agent": henchman.agent,
            "profession": henchman.profession,
            "level": henchman.level,
        })),
        "others": party.team_agents.clone(),
        "hard_mode": host.hard_mode(),
        "hard_mode_unlocked": host.hard_mode_allowed(),
        "leader": host.is_leader(),
        "defeated": host.mission_flags() & DEFEATED != 0,
    })
}

/// The mission flag of a defeated party (`PartyContext::flag`).
const DEFEATED: u32 = 0x20;

/// One agent's skill bar.
fn bar(hosts: ScriptHosts<'_>, agent: u32) -> Option<Json> {
    let (bar, now) = hosts.skills.script_bar(agent)?;
    Some(object! {
        "disabled": bar.ai_disabled_bits(),
        "slots": Json::list(bar.slots().iter().enumerate().map(|(at, slot)| object! {
            "skill": slot.skill.0,
            "copy": slot.copy,
            "adrenaline": slot.adrenaline_displayed,
            "recharge": slot.remaining_ms(now),
            "queued": bar.is_pending(at),
        })),
    })
}

/// An agent's attributes: each one's id, bought rank, rank in effect, and what
/// lowering gives back and raising costs. And what it has learned.
fn ranks(hosts: ScriptHosts<'_>, agent: u32) -> Option<Json> {
    let sheet = hosts.sheets.sheets.get(&agent)?;
    let lines = sheet.attribute_lines(&eden_base::game_tables::exe_table()?);
    Some(object! {
        "attributes": Json::list(lines.iter().map(|line| [
            u32::from(line.attribute),
            line.level,
            line.effective,
            line.dec,
            line.inc.unwrap_or(0),
        ])),
        "learned": Json::list(sheet.learned.iter().map(|skill| skill.0)),
    })
}

/// What is on an agent, and what it maintains on others.
fn effects(hosts: ScriptHosts<'_>, agent: u32) -> Json {
    let (store, now) = hosts.effects.script_effects();
    let agent = eden_client::world::AgentId(agent);
    object! {
        "effects": Json::list(store.targets(agent).iter().map(|effect| object! {
            "skill": effect.skill.0,
            "level": effect.level,
            "id": effect.buff_id,
            "source": effect.source.0,
            "duration": effect.duration,
            "elapsed": now.saturating_sub(effect.tick_ms),
        })),
        "buffs": Json::list(hosts.effects.sources().sources(agent).iter().map(|buff| object! {
            "skill": buff.skill.0,
            "id": buff.buff_id.0,
            "target": buff.target.0,
        })),
        "morale": hosts.effects.morale_of(agent.0),
    }
}

/// The player's bags with what is in them, and the gold.
fn bags(hosts: ScriptHosts<'_>) -> Option<Json> {
    let host = hosts.inventory;
    let inventory = host.player_inventory()?;
    let (character, storage) = host.gold();
    Some(object! {
        "gold": character,
        "storage_gold": storage,
        "bags": Json::list(inventory.bags.iter().map(|bag| object! {
            "type": bag.bag_type,
            "slot": bag.slot.map(|slot| slot.0),
            "id": bag.id.0,
            "item": bag.item,
            "size": u32::try_from(bag.items.len()).unwrap_or(u32::MAX),
            "items": Json::list((0_u32..).zip(&bag.items).filter_map(|(slot, id)| {
                let id = (*id)?;
                let item = host.item(id)?;
                let model = item.high.as_ref().map_or(0, |high| high.model_id);
                Some([id, slot, model, u32::from(item.quantity)])
            })),
        })),
    })
}

/// One item, wherever it is.
fn item(hosts: ScriptHosts<'_>, id: u32) -> Option<Json> {
    let host = hosts.inventory;
    let item = host.item(id)?;
    let high = item.high.as_ref();
    let bag = item.at.and_then(|(inventory, bag, slot)| {
        let kind = host
            .player_inventory()
            .and_then(|own| own.bags.iter().find(|b| b.id == bag));
        Some(object! {
            "inventory": inventory,
            "id": bag.0,
            "slot": slot,
            "type": kind?.bag_type,
        })
    });
    let equipped = host.equipped_items().contains(&id);
    Some(object! {
        "file": item.data.file_id,
        "type": item.data.item_type,
        "material": item.data.material,
        "color": item.data.color,
        "value": item.data.value,
        "flags": item.data.flags,
        "quantity": item.quantity,
        "formula": item.formula,
        "salvageable": item.salvageable,
        "profession": item.profession,
        "customized": item.customized,
        "model": high.map_or(0, |high| high.model_id),
        "codes": high.map_or_default(|high| high.codes.clone()),
        "base_name": high.and_then(|high| high.name.as_ref()).map(coded),
        "name": host.item_name(id, 0).as_ref().map(coded),
        "bag": bag,
        "equipped": equipped,
    })
}

/// The quest log.
fn quests(hosts: ScriptHosts<'_>) -> Json {
    let log = hosts.hud.quest_log();
    object! {
        "active": log.active,
        "quests": Json::list(log.quests().iter().map(|quest| object! {
            "id": quest.id,
            "state": quest.log_state,
            "from": quest.map_from,
            "to": quest.map_to,
            // `null` where the quest has no marker.
            "marker": quest.marker,
            "location": quest.location.clone(),
            "name": quest.name.clone(),
            "npc": quest.npc.clone(),
            "description": quest.description.clone(),
            "objectives": quest.objectives.clone(),
        })),
    }
}

/// The open dialog.
fn dialog(hosts: ScriptHosts<'_>) -> Option<Json> {
    let dialog = hosts.hud.npc_dialog()?;
    Some(object! {
        "agent": dialog.agent,
        "use": dialog.mode == eden_client::npc_dialog::DialogMode::Use,
        "body": dialog.body.as_ref().map(coded),
        "options": Json::list(dialog.options.iter().map(|option| object! {
            "id": option.id,
            "icon": option.icon,
            "skill": option.skill,
            "text": option.text.as_ref().map(coded),
        })),
    })
}

/// The open merchant.
fn merchant(hosts: ScriptHosts<'_>) -> Json {
    let vendor = hosts.hud.vendor();
    let (pages, [item, price, quotes, done]) = vendor.script_pages();
    object! {
        "pages": Json::list(pages.iter().map(|page| object! {
            "service": page.service,
            "items": page.items.clone(),
        })),
        "trader_buy": vendor.trader_buy_items(),
        "trader_sell": vendor.trader_sell_items(),
        "quote": [item, price],
        "quotes": quotes,
        "done": done,
    }
}

/// The trade with another player: whether one is open, and the own offer.
fn trade(hosts: ScriptHosts<'_>) -> Json {
    let trade = hosts.inventory.trade();
    object! {
        "open": trade.open,
        "submitted": trade.submitted,
        "accepted": trade.confirmed,
        "partner": trade.player,
        "mine": Json::list(trade.mine.items.iter().map(|offer| {
            Json::from([offer.item, u32::from(offer.quantity)])
        })),
    }
}

/// The account's characters: name, level, whether PvP, the outpost it is in,
/// professions and campaign.
fn characters(hosts: ScriptHosts<'_>) -> Json {
    Json::list(hosts.hud.characters().iter().map(|card| {
        object! {
            "name": Json::list(card.name.units_for_script()),
            "level": card.level,
            "pvp": card.is_pvp,
            "map": u32::from(card.last_outpost),
            "primary": card.primary_profession,
            "secondary": card.secondary_profession,
            "campaign": card.campaign,
        }
    }))
}

/// The player's own numbers.
fn player(hosts: ScriptHosts<'_>) -> Json {
    object! {
        "target": hosts.target,
        "stats": hosts.hud.player_stats().map(Vec::from),
        "caps": Vec::from(hosts.faction_caps),
        "titles": Json::list(hosts.titles.titles().into_iter().filter_map(|title| {
            let (track, _) = hosts.titles.track(title)?;
            Some(Json::from([
                title,
                track.flags,
                track.points,
                track.tier,
                track.tier_points,
                track.next_tier,
                track.next_points,
                track.display_tier,
            ]))
        })),
    }
}
