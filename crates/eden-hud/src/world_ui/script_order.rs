//! OURS: a Python script's actions (`eden-python`), as the orders a click
//! makes. They leave through [`WorldUi::take_requests`], so the map, cinematic
//! and playstyle rules hold for them too.

use eden_client::game_order::GameOrder;
use eden_client::inventory::{BagId, BagSlot, ItemOrder};
use eden_client::options::PrefId;
use eden_client::session::flow::PartyCommand;
use eden_client::skillbar::{SkillId, SkillbarCommand};
use eden_client::world::AgentId;
use eden_feeds::inventory_feed::ScriptTrade;
use eden_link::game::{TransactOrder, TransactSide};
use eden_ui::game::Tree;

use super::{WorldRequest, WorldUi};

/// What a script's order takes.
struct Words<'a>(std::slice::Iter<'a, String>);

impl Words<'_> {
    fn text(&mut self) -> Option<&str> {
        self.0.next().map(String::as_str)
    }

    fn number<T: std::str::FromStr>(&mut self) -> Option<T> {
        self.text()?.parse().ok()
    }

    fn on(&mut self) -> Option<bool> {
        self.number::<u8>().map(|on| on != 0)
    }

    /// A list, its numbers between commas.
    fn numbers<T: std::str::FromStr>(&mut self) -> Option<Vec<T>> {
        let text = self.text()?;
        text.split(',')
            .filter(|word| !word.is_empty())
            .map(|word| word.parse().ok())
            .collect()
    }

    /// One side of a trade: its gold, items and quantities.
    fn side(&mut self) -> Option<TransactSide> {
        let mut side = TransactSide {
            gold: self.number()?,
            ..TransactSide::default()
        };
        let items = self.numbers()?;
        let quantities = self.numbers()?;
        if items.len() > side.items.len() || quantities.len() > items.len() {
            return None;
        }
        side.count = u8::try_from(items.len()).ok()?;
        for (to, from) in side.items.iter_mut().zip(&items) {
            *to = *from;
        }
        side.quantities
            .iter_mut()
            .take(items.len())
            .for_each(|quantity| *quantity = 1);
        for (to, from) in side.quantities.iter_mut().zip(&quantities) {
            *to = *from;
        }
        Some(side)
    }
}

/// The game's option `index` of a kind.
#[must_use]
pub fn option_id(kind: &str, index: u8) -> Option<PrefId> {
    let id = match kind {
        "bool" => PrefId::Flag(index),
        "int" => PrefId::Value(index),
        "enum" => PrefId::Enum(index),
        _ => return None,
    };
    eden_client::options::spec(id).map(|_| id)
}

impl WorldUi {
    /// Does what a script asked. `false`: no such order, or not one that can be
    /// made now.
    pub fn script_order(&mut self, tree: &mut Tree, name: &str, words: &[String]) -> bool {
        let mut words = Words(words.iter());
        self.script_act(tree, name, &mut words).is_some()
    }

    fn script_act(&mut self, tree: &mut Tree, name: &str, w: &mut Words<'_>) -> Option<()> {
        match name {
            "option" => {
                let kind = w.text()?.to_owned();
                let id = option_id(&kind, w.number()?)?;
                let value = w.number()?;
                self.options.set_pref(id, value);
            }
            // The chest, as `/chest` opens it; an open one stays.
            "storage" => {
                self.chest_requested =
                    !self.inventory_host.storage_shown() && self.party_host.controlled().is_some();
            }
            // The own guild hall, as `/tp gh` goes there.
            "guild_hall" => {
                self.hud.travel_to_hall().then_some(())?;
            }
            // The own pet: how it fights, and whom. Only what changes goes
            // out, as from the DLL.
            "pet" => {
                let (mode, target) = (w.number::<u32>()?, w.number::<u32>()?);
                let pet = self.qol_pet_of(self.party_host.controlled()?)?;
                let agent = pet.agent;
                if mode >= eden_client::qol::pet_hotkey::AI_MODES {
                    return None;
                }
                if pet.target != target {
                    let order = GameOrder::CommandAiPriorityTarget { agent, target };
                    self.requests.push(WorldRequest::game(order));
                }
                if pet.mode != mode {
                    let order = GameOrder::CommandAiMode { agent, mode };
                    self.requests.push(WorldRequest::game(order));
                }
            }
            // To the character selection.
            "logout" => self.requests.push(WorldRequest::CharacterSelect),
            // Whether what agents do is kept for the script.
            "events" => self.script_events.on = w.on()?,
            // Online, away...: as the friends window numbers it.
            "status" => {
                let status = w.number()?;
                self.requests.push(WorldRequest::PlayerStatus(status));
            }
            name if name.starts_with("trade_") => {
                let act = script_trade(name, w)?;
                self.inventory_host.script_trade(tree, act).then_some(())?;
            }
            // An agent, 0 for none.
            "target" => self.selections.push(w.number()?),
            // An agent, and whether it is called.
            "interact" => {
                let agent = w.number()?;
                let call = w.on()?;
                let action = self.targeting.world_action(agent, self.armed());
                self.world_action_on(agent, action, call);
            }
            // A slot of the bar, 0 to 7, and the agent it is for, 0 for none.
            "skill" => {
                let slot = w.number()?;
                let target = w.number::<u32>()?;
                let command =
                    self.skill_host
                        .use_skill_cast(tree, slot, (target != 0).then_some(target))?;
                self.push_skill(command);
            }
            "chat" => {
                let line = eden_ui::game::chat::SentLine {
                    tab: eden_client::chat::ChatTab::All,
                    typed: w.text()?.encode_utf16().collect(),
                    name: Vec::new(),
                };
                if self.chat_command(&line.typed) {
                    return Some(());
                }
                let (agent, text) = eden_feeds::chat_feed::compose_line(&line, self.selected)?;
                self.requests.push(WorldRequest::Chat { agent, text });
            }
            // A line only the player sees, on a channel.
            "chat_line" => {
                let channel = w.number::<u8>()?;
                self.chat.system_text(channel, w.text()?);
            }
            // The scripts' own commands, all of them.
            "commands" => {
                self.script_commands.names = w
                    .text()?
                    .split(',')
                    .filter(|name| !name.is_empty())
                    .map(str::to_owned)
                    .collect();
            }
            "skip_cinematic" => {
                if self.cinematic_playing() {
                    self.requests.push(WorldRequest::CinematicSkip);
                }
            }
            "quest" => self.select_quest(w.number()?),
            _ if self.script_small_act(name, w).is_some() => {}
            _ => {
                let request = self
                    .script_party_order(name, w)
                    .map(WorldRequest::Party)
                    .or_else(|| self.script_item_order(name, w).map(WorldRequest::Item))
                    .or_else(|| script_bar_order(name, w).map(WorldRequest::Skill))
                    .or_else(|| script_game_order(name, w).map(WorldRequest::game))?;
                self.requests.push(request);
            }
        }
        Some(())
    }

    /// The helps of the DLL that are no order to the server; `None` for
    /// another name.
    fn script_small_act(&mut self, name: &str, w: &mut Words<'_>) -> Option<()> {
        match name {
            // One of the DLL's listeners: Eden's own option for the same.
            "listener" => {
                let id = listener_option(w.text()?)?;
                let value = w.number()?;
                self.options.lend_pref(id, value);
            }
            "listeners_back" => self.options.take_back_prefs(),
            // The picture of a drink: how strong, and its kind.
            "drunk" => {
                let (level, drink) = (w.number()?, w.number()?);
                self.alcohol.picture(level, drink);
            }
            "cancel_enter" => self.cmd_enter_cancel(),
            _ => return None,
        }
        Some(())
    }

    fn script_party_order(&self, name: &str, w: &mut Words<'_>) -> Option<PartyCommand> {
        Some(match name {
            "tick" => PartyCommand::Signal(w.on()?),
            "leave_party" => PartyCommand::Leave,
            "invite" => PartyCommand::InviteMember(w.number()?),
            "invite_name" => {
                let name: Vec<u16> = w.text()?.encode_utf16().collect();
                PartyCommand::InviteByName(eden_client::session::flow::InviteName::new(&name)?)
            }
            "add_henchman" => PartyCommand::InviteHenchman(w.number()?),
            "kick_henchman" => PartyCommand::RemoveHenchman(w.number()?),
            "kick_player" => PartyCommand::Kick(w.number()?),
            "kick_hero" => PartyCommand::HeroDeactivate(w.number()?),
            "hard_mode" => {
                let on = w.on()?;
                if on && !self.party_host.hard_mode_allowed() {
                    return None;
                }
                PartyCommand::HardMode(on)
            }
            "enter_mission" => PartyCommand::EnterMission,
            "accept_party" => PartyCommand::InviteAccept(w.number()?),
            "decline_party" => PartyCommand::InviteDecline(w.number()?),
            _ => return None,
        })
    }

    /// The bag the game numbers `bag` (1 the backpack).
    fn script_bag(&self, bag: u8) -> Option<BagId> {
        let slot = BagSlot(bag.checked_sub(1)?);
        let inventory = self.inventory_host.player_inventory()?;
        Some(inventory.bag_at(slot)?.id)
    }

    fn script_item_order(&self, name: &str, w: &mut Words<'_>) -> Option<ItemOrder> {
        let host = &self.inventory_host;
        let known = |item: u32| host.item(item).map(|_| item);
        Some(match name {
            "use_item" => ItemOrder::Use {
                item: known(w.number()?)?,
            },
            "equip" => {
                let item = known(w.number()?)?;
                let agent = w.number()?;
                if agent == 0 || Some(agent) == self.party_host.controlled() {
                    ItemOrder::Equip { item }
                } else {
                    ItemOrder::EquipHero { agent, item }
                }
            }
            "drop" => ItemOrder::Drop {
                item: known(w.number()?)?,
                quantity: w.number()?,
            },
            "drop_gold" => {
                let amount = w.number()?;
                (amount <= host.gold().0).then_some(ItemOrder::DropGold { amount })?
            }
            "destroy" => ItemOrder::Destroy {
                item: known(w.number()?)?,
            },
            "identify" => ItemOrder::Interact {
                tool: known(w.number()?)?,
                item: known(w.number()?)?,
            },
            "salvage" => {
                let kit = known(w.number()?)?;
                let item = w.number()?;
                ItemOrder::SalvageBegin {
                    inventory: host.item(item)?.at?.0,
                    kit,
                    item,
                }
            }
            "salvage_materials" => ItemOrder::SalvageMaterial,
            "salvage_done" => ItemOrder::SalvageEnd,
            "salvage_cancel" => ItemOrder::SalvageCancel,
            // An item, a bag as the game numbers it, a slot, and how many: 0 or
            // the whole stack moves the item itself.
            "move_item" => {
                let item = w.number()?;
                let bag = self.script_bag(w.number()?)?;
                let slot = w.number()?;
                let quantity = w.number()?;
                let stack = u32::from(host.item(item)?.quantity);
                if quantity == 0 || quantity >= stack {
                    ItemOrder::Move { item, bag, slot }
                } else {
                    ItemOrder::MoveQuantity {
                        item,
                        quantity,
                        bag,
                        slot,
                    }
                }
            }
            // The character's gold and the storage's, which add up to the same
            // as before.
            "gold" => {
                let (character, storage) = (w.number::<u32>()?, w.number::<u32>()?);
                let (carried, stored) = host.gold();
                (character.checked_add(storage)? == carried.checked_add(stored)?)
                    .then_some(ItemOrder::TransferGold { character, storage })?
            }
            "drop_buff" => ItemOrder::CancelBuff {
                buff_id: w.number()?,
            },
            "weapon_set" => ItemOrder::EquipSet { set: w.number()? },
            "abandon_quest" => ItemOrder::QuestAbort { quest: w.number()? },
            "quest_text" => ItemOrder::QuestDesc { quest: w.number()? },
            // The kind of trade, then what is given and what is received.
            "trade" => ItemOrder::Transact(TransactOrder::Quantity {
                transaction: w.number()?,
                give: w.side()?,
                recv: w.side()?,
            }),
            "quote" => ItemOrder::Transact(TransactOrder::Propose {
                transaction: w.number()?,
                flag: 0,
                give: w.side()?,
                recv: w.side()?,
            }),
            _ => return None,
        })
    }
}

/// Eden's option for what one of the DLL's listeners does.
#[must_use]
pub fn listener_option(name: &str) -> Option<PrefId> {
    use eden_client::options::EdenPref as E;
    Some(PrefId::Eden(match name {
        "hide_known_skills" => E::HideKnownSkills,
        "hide_nonelites_on_capture" => E::HideNonElitesOnCapture,
        "signet_of_capture_limit" => E::LimitSignetsOfCapture,
        "faction_warning" => E::FactionWarn,
        "faction_warn_percent" => E::FactionWarnPercent,
        "cinematic_skip" => E::AutoSkipCinematic,
        "auto_return_on_defeat" => E::AutoReturnOnDefeat,
        "disable_gold_confirmation" => E::SkipGoldSellConfirm,
        "auto_cancel_ua" => E::DropUaOnCast,
        "auto_open_use_key" => E::AutoChestKey,
        "auto_open_use_lockpick" => E::AutoChestLockpick,
        "faction_donate_skip_name" => E::SkipFactionDonateName,
        "keep_current_quest" => E::QuestKeepCurrent,
        "tick_toggle" => E::TickIsToggle,
        _ => return None,
    }))
}

fn script_trade(name: &str, w: &mut Words<'_>) -> Option<ScriptTrade> {
    Some(match name {
        "trade_ask" => ScriptTrade::Ask(w.number()?),
        "trade_accept" => ScriptTrade::Accept,
        "trade_cancel" => ScriptTrade::Cancel,
        "trade_change" => ScriptTrade::Change,
        "trade_submit" => ScriptTrade::Submit(w.number()?),
        "trade_offer" => ScriptTrade::Offer(w.number()?, w.number()?),
        "trade_take_back" => ScriptTrade::TakeBack(w.number()?),
        _ => return None,
    })
}

/// The bar's orders that are not casts.
fn script_bar_order(name: &str, w: &mut Words<'_>) -> Option<SkillbarCommand> {
    let agent = |w: &mut Words<'_>| w.number().map(AgentId);
    Some(match name {
        // A hero, its slot: on or off, whichever it is not.
        "hero_ai" => SkillbarCommand::HeroDisableAi {
            agent: agent(w)?,
            hot_key: w.number()?,
        },
        // A hero, the skill and its copy, the target.
        "hero_skill" => SkillbarCommand::HeroPrioritize {
            agent: agent(w)?,
            skill: SkillId(w.number()?),
            copy: w.number()?,
            target: agent(w)?,
        },
        "load_bar" => {
            let agent = agent(w)?;
            let ids = w.numbers::<u32>()?;
            let mut skills = [SkillId(0); eden_client::skillbar::HOT_KEYS];
            if ids.len() > skills.len() {
                return None;
            }
            for (to, from) in skills.iter_mut().zip(&ids) {
                *to = SkillId(*from);
            }
            SkillbarCommand::SetHotKeys {
                agent,
                count: u8::try_from(skills.len()).ok()?,
                skills,
            }
        }
        _ => return None,
    })
}

fn script_game_order(name: &str, w: &mut Words<'_>) -> Option<GameOrder> {
    Some(match name {
        // Back to the outpost after a defeat.
        "return" => GameOrder::SelectOffer,
        "dialog" => GameOrder::InteractResponse {
            option: w.number()?,
        },
        "dialog_use" => GameOrder::UseResponse {
            option: w.number()?,
        },
        "add_hero" => GameOrder::HeroActivate { hero: w.number()? },
        "hero_mode" => GameOrder::CommandAiMode {
            agent: w.number()?,
            mode: w.number()?,
        },
        "hero_target" => GameOrder::CommandAiPriorityTarget {
            agent: w.number()?,
            target: w.number()?,
        },
        // A hero and a place; `inf` takes the flag away.
        "flag" => GameOrder::MoveToPoint {
            agent: w.number()?,
            x_bits: w.number::<f32>()?.to_bits(),
            y_bits: w.number::<f32>()?.to_bits(),
            plane: 0,
        },
        "flag_all" => GameOrder::MoveToPointParty {
            x_bits: w.number::<f32>()?.to_bits(),
            y_bits: w.number::<f32>()?.to_bits(),
            plane: 0,
        },
        // A map, its region (-2 is international), district and language.
        "travel" => GameOrder::TravelMission {
            mission: w.number()?,
            territory: w.number::<i32>()?.to_le_bytes()[0],
            district: w.number()?,
            language: w.number()?,
            flag: 1,
        },
        "title" => GameOrder::SetTitle { title: w.number()? },
        "no_title" => GameOrder::SetTitleNone,
        // A listing of the party search: its kind and text.
        "search" => {
            let mode = w.number()?;
            let text: Vec<u16> = w.text().unwrap_or_default().encode_utf16().collect();
            eden_client::game_order::search_begin(mode, &text)
        }
        "search_end" => GameOrder::SearchEnd,
        // Out of a guild hall, as the world map's button.
        "leave_hall" => GameOrder::TravelMissionLogin { flag: 1 },
        // Kurzick or Luxon, and how much, at the character who takes it.
        "faction" => GameOrder::GuildAdjustFaction {
            value: 0,
            faction: w.number()?,
            amount: w.number()?,
        },
        "profession" => GameOrder::SetProfessionSecondary {
            agent: w.number()?,
            profession: w.number()?,
        },
        "attributes" => {
            let agent = w.number()?;
            let ids = w.numbers::<u32>()?;
            let values = w.numbers::<u32>()?;
            let mut attributes = [0; eden_client::game_order::ATTRIB_SET_ALL];
            let mut ranks = [0; eden_client::game_order::ATTRIB_SET_ALL];
            if ids.len() != values.len() || ids.len() > attributes.len() {
                return None;
            }
            for (to, from) in attributes.iter_mut().zip(&ids) {
                *to = *from;
            }
            for (to, from) in ranks.iter_mut().zip(&values) {
                *to = *from;
            }
            GameOrder::AttribSetAll {
                agent,
                count: u8::try_from(ids.len()).ok()?,
                attributes,
                ranks,
            }
        }
        "cancel" => GameOrder::OrderCancel,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use eden_client::session::flow::PartyCommand;
    use eden_ui::game::{ScaleInputs, Tree, UiScale, UiScaleLevel};

    use super::{WorldRequest, WorldUi};

    fn order(ui: &mut WorldUi, name: &str, words: &[&str]) -> bool {
        let words: Vec<String> = words.iter().map(|&word| word.to_owned()).collect();
        let scale = UiScale::new(
            ScaleInputs::desktop(UiScaleLevel::Normal),
            &eden_ui::game::test_support::resources().heights(0),
            [1280, 800],
        );
        ui.script_order(&mut Tree::new(scale), name, &words)
    }

    /// A script's order leaves with the player's own.
    #[test]
    fn an_order_is_a_request() {
        let mut ui = WorldUi::default();
        assert!(order(&mut ui, "kick_hero", &["7"]));
        assert!(matches!(
            ui.requests.as_slice(),
            [WorldRequest::Party(PartyCommand::HeroDeactivate(7))]
        ));
    }

    /// A world with what the actions need: a player in a party of theirs, bags
    /// with three items, gold, a pet, a trade, a weapon in hand, a bar of eight
    /// skills, a foe (11), an NPC (12) and an item on the ground (13).
    fn world(tree: &mut Tree) -> WorldUi {
        use eden_client::inventory::{
            BagId, InventoryUpdate as I, ItemData, PLAYER_INVENTORY_KIND,
        };
        const INV: u16 = 1;
        let mut ui = WorldUi::default();
        let mut updates = vec![
            I::Create {
                inventory: INV,
                kind: PLAYER_INVENTORY_KIND,
            },
            I::Gold {
                inventory: INV,
                account: false,
                delta: 500,
            },
            I::Gold {
                inventory: INV,
                account: true,
                delta: 900,
            },
        ];
        updates.extend(
            [(0, BagId(60)), (1, BagId(61))].map(|(index, bag)| I::AddBag {
                inventory: INV,
                bag_type: 1,
                index,
                bag,
                slots: 10,
                item: 0,
            }),
        );
        for (item, slot) in [(70, 0), (71, 1), (72, 2)] {
            updates.push(I::Detail {
                item,
                data: ItemData {
                    file_id: item,
                    ..ItemData::default()
                },
                formula: 0,
                salvageable: 1,
                high: None,
            });
            updates.push(I::Place {
                inventory: INV,
                item,
                bag: BagId(60),
                slot,
            });
        }
        updates.push(I::Trade(
            eden_client::inventory::trade::TradeMessage::PartnerAccepted { player: 4 },
        ));
        for update in updates {
            ui.inventory_host.put_test_item(update);
        }
        ui.inventory_host.take_commands();
        ui.pump_party(
            vec![eden_feeds::party_feed::PartyFeedItem::Event(
                eden_link::game::PartyEvent::Controlled(10),
            )],
            None,
            tree,
        );
        ui.pump_items(
            vec![eden_link::game::ItemMessage::Service(
                eden_link::game::CharacterMisc::PetAdd {
                    owner: 10,
                    pet: 31,
                    name: eden_link::guild::EncodedText(Vec::new()),
                    values: [0, 0],
                    mode: 0,
                },
            )],
            tree,
        );
        fight(&mut ui, tree);
        ui.requests.clear();
        ui
    }

    /// The weapon, the skills and the other agents of [`world`].
    fn fight(ui: &mut WorldUi, tree: &mut Tree) {
        use eden_client::inventory::{BagId, InventoryUpdate as I, ItemData, bag_type};
        use eden_client::skill::{SkillData, SkillRecord, SkillType};
        use eden_client::world::AgentKind;
        use eden_link::game::{BuffAgentId, HOT_KEYS, HotKeyBar, SkillMessage};

        use crate::world_ui::tests::{identity, tag_agent, tag_view};
        const PLAYER: u32 = 10;
        const FOE: u8 = 5;
        for update in [
            I::AddBag {
                inventory: 1,
                bag_type: bag_type::EQUIPPED,
                index: 20,
                bag: BagId(80),
                slots: 9,
                item: 0,
            },
            I::Detail {
                item: 73,
                data: ItemData {
                    file_id: 73,
                    flags: crate::world_ui::calls::ITEM_FLAG_ATTACKS,
                    ..ItemData::default()
                },
                formula: 0,
                salvageable: 0,
                high: None,
            },
            I::Place {
                inventory: 1,
                item: 73,
                bag: BagId(80),
                slot: 0,
            },
        ] {
            ui.inventory_host.put_test_item(update);
        }
        ui.inventory_host.take_commands();
        // Each skill is for a foe (`target_type::FOE`): spells, the last an attack.
        let skill = |kind| SkillRecord {
            skill_type: SkillType(kind),
            target: FOE,
            ..SkillRecord::default()
        };
        let mut skills = vec![skill(5); 8];
        skills.push(skill(0x0E));
        ui.skill_host
            .set_data(SkillData::from_parts(skills, vec![], vec![], vec![]));
        ui.skill_host.set_controlled(tree, Some(PLAYER));
        ui.skill_host.pump(
            tree,
            vec![SkillMessage::HotKeys(HotKeyBar::full(
                BuffAgentId(PLAYER),
                [1, 2, 3, 4, 5, 6, 7, 8],
                [0; HOT_KEYS],
                1,
            ))],
        );
        let near = |id| tag_agent(id, [40.0, 0.0, 0.0]);
        let view = tag_view(Some(PLAYER), [PLAYER, 11, 12, 13].map(near).to_vec());
        let known = [
            (PLAYER, identity(0x3000_0003, AgentKind::Living, 7)),
            (11, identity(0x2000_0010, AgentKind::Living, 0x7777)),
            (12, identity(0x2000_0011, AgentKind::Living, 0x6e6f_6e63)),
            (13, identity(77, AgentKind::Item, 0)),
        ]
        .into();
        let stats = eden_client::agent_stats::AgentStats::default();
        ui.targeting
            .snapshot(Some(&view), &known, &stats, Some(PLAYER));
    }

    /// Reforged's own calls, the orders the adapter makes of them
    /// (`test_adapter.py` checks that half) and what Eden sends for each.
    #[test]
    fn reforged_s_actions_become_the_game_s_messages() {
        let table = include_str!("../../../eden-python/adapter/tests/actions.txt");
        let mut wrong = Vec::new();
        for line in table.lines().filter(|line| !line.starts_with('#')) {
            let mut parts = line.split(" | ");
            let [Some(call), Some(order), Some(sent)] = std::array::from_fn(|_| parts.next())
            else {
                panic!("{line}");
            };
            let mut tree = eden_ui::game::test_support::tree([1280, 800]);
            let mut ui = world(&mut tree);
            let mut words = order.split('\t').map(str::to_owned);
            let name = words.next().unwrap_or_default();
            let words: Vec<String> = words.collect();
            let done = ui.script_order(&mut tree, &name, &words);
            let mut out: Vec<String> = ui.requests.iter().map(|r| format!("{r:?}")).collect();
            let trade = ui.inventory_host.take_commands();
            out.extend(trade.iter().map(|order| format!("{order:?}")));
            let out = if done {
                out.join(" + ")
            } else {
                "refused".to_owned()
            };
            if out != sent {
                wrong.push(format!("{call} | {order} | {out}"));
            }
        }
        assert!(
            wrong.is_empty(),
            "not as in the table:\n{}",
            wrong.join("\n")
        );
    }

    /// A listener is an option for as long as scripts run: what is saved stays
    /// the player's.
    #[test]
    fn a_listener_is_not_saved() {
        let id = super::listener_option("cinematic_skip").expect("an option");
        let percent = super::listener_option("faction_warn_percent").expect("an option");
        let mut ui = WorldUi::default();
        ui.options.set_pref(id, 1);
        let own = ui.options.pref(percent);
        for value in ["1", "0"] {
            assert!(order(&mut ui, "listener", &["cinematic_skip", value]));
        }
        assert!(order(&mut ui, "listener", &["faction_warn_percent", "33"]));
        assert_eq!([ui.options.pref(id), ui.options.pref(percent)], [0, 33]);
        // Any account option saves the whole model.
        let filter = ui.options.pref(super::PrefId::ChatFilter);
        ui.options.set_pref(super::PrefId::ChatFilter, filter ^ 1);
        let saved = ui.options.take_prefs_save().expect("a change to save");
        assert_eq!([saved.prefs.get(id), saved.prefs.get(percent)], [1, own]);
        assert!(ui.options.take_prefs_save().is_none());
        // What the player changes meanwhile stays.
        ui.options.set_pref(percent, 44);
        assert!(order(&mut ui, "listeners_back", &[]));
        assert_eq!([ui.options.pref(id), ui.options.pref(percent)], [1, 44]);
    }

    /// One that is unknown, incomplete, or of an item nobody has does nothing.
    #[test]
    fn what_cannot_be_done_is_refused() {
        let mut ui = WorldUi::default();
        for (name, words) in [
            ("no such order", &["1"][..]),
            ("kick_hero", &[]),
            ("kick_hero", &["seven"]),
            ("use_item", &["5"]),
            ("drop", &["5", "1"]),
            ("drop_gold", &["1"]),
            ("gold", &["1", "0"]),
            ("hard_mode", &["1"]),
            ("option", &["enum", "250", "1"]),
        ] {
            assert!(!order(&mut ui, name, words), "{name} {words:?}");
        }
        assert_eq!(ui.requests.len(), 0);
    }

    /// A script's command typed in the chat is its own; the rest is the game's.
    #[test]
    fn a_typed_command_goes_to_its_script_once() {
        let typed = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
        let mut ui = WorldUi::default();
        assert!(!ui.script_commands.takes(&typed("/loot all")));
        assert!(order(&mut ui, "commands", &["loot,follow"]));
        assert!(ui.script_commands.takes(&typed("/Loot all")));
        assert!(!ui.script_commands.takes(&typed("/looting")));
        assert!(!ui.script_commands.takes(&typed("loot all")));
        assert_eq!(ui.take_script_lines(), ["/Loot all"]);
        assert_eq!(ui.take_script_lines().len(), 0);
        // What was typed is in no log.
        assert!(ui.script_commands.takes(&typed("/loot secret")));
        assert!(!format!("{:?}", ui.script_commands).contains("secret"));
    }
}
