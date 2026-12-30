//! The link's messages into the world UI each frame: chat, party, skills,
//! buffs, items and cinematics, and the requests the item orders become.

use eden_client::agent_text::filter::MissionMap;
use eden_client::qol::message_log::Source;
use eden_client::ui_strings::StringService;
use eden_ui::game::screens::CreationModel;
use eden_ui::game::{Resources, Tree};

use super::{WorldRequest, WorldUi, fx_block, targeting};
use eden_feeds::chat_feed::Sinks;

/// The inventory's orders as requests. A trade request goes as
/// the player's trade order sends it: the client control removed first, then `CtoS 73`
/// — the server walks the player to the partner and the drawn copy follows it.
pub(super) fn item_requests(
    commands: Vec<eden_client::inventory::ItemOrder>,
) -> impl Iterator<Item = WorldRequest> {
    use eden_client::inventory::ItemOrder;
    use eden_client::inventory::trade::TradeOrder;
    commands.into_iter().flat_map(|command| {
        let approach = matches!(command, ItemOrder::Trade(TradeOrder::Request { .. }))
            .then_some(WorldRequest::StopClientControl);
        approach.into_iter().chain([WorldRequest::Item(command)])
    })
}

/// The `327` / `328` messages after the last item move (`318` /
/// `331` place, `338` swap, `324`-family removes) of a batch, in wire order.
pub(super) fn weapon_sets_after_moves(
    messages: &[eden_link::game::ItemMessage],
) -> Vec<eden_link::game::ItemMessage> {
    use eden_link::game::ItemMessage as I;
    let last_move = messages
        .iter()
        .rposition(|m| matches!(m, I::Place { .. } | I::Swap { .. } | I::Remove { .. }));
    messages
        .iter()
        .skip(last_move.map_or(0, |i| i.saturating_add(1)))
        .filter(|m| matches!(m, I::EquipSet { .. } | I::EquipSetActivate { .. }))
        .cloned()
        .collect()
}

impl WorldUi {
    /// The glow and status messages of one batch:
    /// a glowing agent (`AgentNotify` `GLOW`) is kept with its dead bit; its
    /// `241` status turning dead takes the "Boss kill" screenshot
    /// (`eden_client::timers::boss_killed`). The set is dropped while loading.
    pub(super) fn boss_kill_pass(&mut self, stats: &[eden_link::game::ItemMessage]) {
        use eden_link::game::ItemMessage;
        /// The glowing agents kept (one instance's bosses).
        const MAX_GLOWING: usize = 1024;
        if self.name_context.map == Some(MissionMap::Loading) {
            self.boss_glow.clear();
            return;
        }
        for m in stats {
            match *m {
                ItemMessage::AgentNotify { id, agent, .. }
                    if id == eden_client::casting::notify::GLOW =>
                {
                    if self.boss_glow.len() < MAX_GLOWING || self.boss_glow.contains_key(&agent) {
                        self.boss_glow.entry(agent).or_insert(false);
                    }
                }
                ItemMessage::AgentStatus {
                    agent,
                    status,
                    init,
                } => {
                    let Some(was_dead) = self.boss_glow.get_mut(&agent) else {
                        continue;
                    };
                    let dead = status & eden_client::agent_stats::STATUS_DEAD != 0;
                    let killed = !init && eden_client::timers::boss_killed(true, *was_dead, status);
                    *was_dead = dead;
                    if killed {
                        self.timers_completion(eden_client::timers::Completion::BossKill);
                    }
                }
                _ => {}
            }
        }
    }

    /// The link's chat since the last frame (with the player rows that name
    /// its senders, `eden_feeds::chat_feed::ChatFeedItem`), into the log; rows
    /// whose strings landed show.
    pub fn pump_chat(
        &mut self,
        messages: impl IntoIterator<Item = impl Into<eden_feeds::chat_feed::ChatFeedItem>>,
        tree: &mut Tree,
        res: &mut Resources,
        service: &mut StringService,
    ) {
        // The `/favor` answers; `/age`'s reply
        // prints `/age2` (`hud::timers`).
        let mut messages: Vec<eden_feeds::chat_feed::ChatFeedItem> =
            messages.into_iter().map(Into::into).collect();
        // The answers to the automatic `/favor` are taken out.
        self.favor_chat(&mut messages);
        self.timers_chat(&messages);
        // The Packet Logger's "Log NPC Dialogs" (`95`).
        self.packet_logger_chat(&messages);
        self.qol_chat_filter();
        // The Obfuscator's names (`hud::obfuscator`).
        self.qol_hide_names(&messages, res, service);
        // NPC lines to the emote channel (`agent_dialogue`).
        self.redirect_npc_lines(&mut messages);
        self.chat.push(messages);
        self.chat.set_observing(self.observer());
        let mut sinks = Sinks {
            service,
            strings: res.strings(),
        };
        self.chat.pump(tree, &mut sinks);
    }

    /// The link's party feed since the last frame, into the table; the
    /// party window follows it. `party_size`: the map's (its mission
    /// data), if known.
    pub fn pump_party(
        &mut self,
        items: Vec<eden_feeds::party_feed::PartyFeedItem>,
        party_size: Option<u32>,
        tree: &mut Tree,
    ) {
        self.party_host.set_party_size(party_size);
        let limit = self
            .alcohol
            .mission()
            .and_then(|map| u16::try_from(map).ok())
            .and_then(|map| eden_base::game_tables::exe_tables().0.player_limit(map));
        self.party_host.set_player_limit(limit);
        // A party change reads the Party Search's local
        // rows again next frame.
        if !items.is_empty() {
            self.hud.party_search.local_changed();
        }
        // The map load's instance reset (`405`, as the HUD's).
        if items
            .iter()
            .any(|i| matches!(i, eden_feeds::party_feed::PartyFeedItem::ServerTime { .. }))
        {
            self.instance_changed(tree);
        }
        self.hud.pump_party(&items);
        // An incoming invite shows the
        // party window in a detached view.
        if items.iter().any(|i| {
            matches!(
                i,
                eden_feeds::party_feed::PartyFeedItem::Event(eden_link::game::PartyEvent::Message(
                    eden_link::game::PartyMessage::Invitation {
                        event: eden_link::game::InvitationEvent::Received,
                        ..
                    }
                ))
            )
        }) {
            self.explore_invited();
        }
        // `47`'s tokens, the Objective Timer's.
        for item in &items {
            if let eden_feeds::party_feed::PartyFeedItem::TeamToken { model, token } = *item {
                self.timers_allegiance(model, token);
            }
        }
        self.party_host.pump(tree, items);
    }

    /// The link's skill messages since the last frame, into the state; the
    /// controlled agent's bar follows them (`eden_feeds::skill_feed`).
    pub fn pump_skills(&mut self, messages: Vec<eden_link::game::SkillMessage>, tree: &mut Tree) {
        self.skill_host.set_controlled(tree, self.own_hud_agent());
        if !messages.is_empty() {
            // The count cap before the counts land.
            self.skills.set_limit_signets(
                self.options.prefs().get(eden_client::options::PrefId::Eden(
                    eden_client::options::EdenPref::LimitSignetsOfCapture,
                )) != 0,
            );
            self.skills.pump(&messages);
            for m in &messages {
                self.script_events.skill(m);
            }
            // The Codex Arena's pool, kept for its battles too.
            for m in &messages {
                if let &eden_link::game::SkillMessage::InventorySetSeal { seed, .. } = m {
                    let id = eden_client::options::value::SEALED_SEED;
                    (self.options).set_pref(eden_client::options::PrefId::Value(id), seed);
                }
            }
            // `224` / `225`: the Priest of Balthazar's skill page.
            self.hud.pump_vendor_skills(&messages);
            // `29`, the skill tome's unlocked set.
            self.hud.skill_tome.pump_skills(&messages);
            // `220`, a skill learned while capturing.
            self.hud.skill_capture.pump_skills(&messages);
        }
        // `92 ComboState`'s targets: their party rows' combo dot follows the
        // state the skill state kept.
        let combos: Vec<u32> = messages
            .iter()
            .filter_map(|m| match m {
                eden_link::game::SkillMessage::Combo { target, .. } => Some(target.0),
                _ => None,
            })
            .collect();
        self.skill_host.pump(tree, messages);
        for agent in combos {
            let combo = self.skill_host.combo_state(agent);
            self.party_host.set_combo(tree, agent, combo);
        }
    }

    /// Another instance (`405`): what these hosts keep per agent is the old
    /// one's, and its ids are used again. The new one's skills, effects and
    /// agents come only once the `405` is answered. A map loaded again in the
    /// same instance (the explorer view's return) keeps all of it.
    fn instance_changed(&mut self, tree: &mut Tree) {
        self.floats.close(tree);
        self.skill_host.instance_changed(tree);
        let rows = self.skill_host.table();
        self.effect_host.instance_changed(tree, rows);
        self.skills.instance_changed(tree);
        self.damage_new_instance();
        self.playstyle.map_loaded();
        // The `/marktarget` marks (`ResetAppearanceCache`).
        if let Ok(mut marks) = eden_maps::maps_hud::dots::MARKED_TARGETS.lock() {
            marks.clear();
        }
    }

    /// The link's buff messages since the last frame, into the store; the
    /// controlled agent's effect monitor follows them (`eden_feeds::effect_feed`).
    pub fn pump_buffs(&mut self, messages: &[eden_link::game::BuffMessage], tree: &mut Tree) {
        // "Hide Spiritual Possession and Lucky Aura".
        let kept = self.pcons_hide_lunar(messages);
        let messages = kept.as_deref().unwrap_or(messages);
        let controlled = self.own_hud_agent();
        if self.observer() {
            self.effect_host.close_upkeep(tree);
        }
        let rows = self.skill_host.table();
        self.effect_host.set_controlled(tree, controlled, rows);
        self.effect_host.pump(tree, messages, rows);
        let skills = self.skill_host.data();
        self.effect_host
            .pump_upkeep(tree, controlled, skills, messages);
        self.help_effects();
    }

    /// The link's inventory messages since the last frame, into the store;
    /// an open Inventory Bags window follows them (`eden_feeds::inventory_feed`).
    #[allow(clippy::too_many_lines, reason = "one call per item hook")]
    pub fn pump_items(&mut self, messages: Vec<eden_link::game::ItemMessage>, tree: &mut Tree) {
        if !messages.is_empty() {
            // `380` opens each instance's stream, its items next.
            if messages
                .iter()
                .any(|m| matches!(m, eden_link::game::ItemMessage::ChapterMask(_)))
            {
                self.hud.new_items();
                self.inventory_host.new_instance(tree);
            }
            // `107` and the Drunkard title, the Alcohol widget's.
            for m in &messages {
                if let &eden_link::game::ItemMessage::ChapterMask(values) = m {
                    self.chapters = Some(CreationModel::chapter_masks(values));
                }
                // The event message log's tap.
                self.hud.log_message(Source::Event, m);
                self.alcohol.pump(m);
                self.pcons_item(m);
                self.script_events.item(m);
                // The dungeon / mission completions.
                self.timers_item(m);
                self.faction_warning_item(m);
                self.damage_item(m);
                self.skill_stats_item(m);
                // The skill monitor: `GenericValue` interrupted.
                self.hud.skill_history.item(m);
                // `178` / `179`, the party window's pets.
                self.qol_allies_item(m);
                // The Observer Module's notifies.
                self.qol_observer_item(m);
                // `StoC 14`, the game server's system text.
                self.system_text_item(m);
                // `61` / `378` / `431`, the Game view's label.
                self.game_label_item(m);
                // `158`, the agent dialogue panel.
                self.agent_dialogue_item(m);
                // `23`, the unlock blurb.
                self.unlock_blurb_item(m);
                // `310`–`312`, the Book window.
                self.book_item(m);
                // The Packet Logger's "Log NPC Dialogs".
                self.packet_logger_item(m);
            }
            // `214`, the capture done.
            for m in &messages {
                self.capture_complete_item(m, tree);
            }
            // `56`–`59`, the attributes onto the agents' sheets.
            for m in &messages {
                if let eden_link::game::ItemMessage::Attrib(attrib) = m {
                    self.skills.pump_attrib(attrib);
                }
            }
            // `348`: an equipment template dialog waiting on it.
            for m in &messages {
                if let eden_link::game::ItemMessage::PvpEquipSpec { inventory, entries } = m {
                    let entries: Vec<_> = entries
                        .iter()
                        .map(eden_feeds::skills_feed::spec_entry)
                        .collect();
                    self.skills.equip_spec(tree, *inventory, &entries);
                }
            }
            self.hud.pump_heroes(&messages);
            // The floaters read the notifies before the bars apply them.
            let stats = self.party_host.stats();
            self.floats.pump(
                &messages,
                self.party_host.controlled(),
                self.options.prefs(),
                |agent| stats.get(agent).map_or(0, |h| h.max),
            );
            self.help_hits();
            // The sets' messages after the batch's last item move,
            // replayed over the hands' local update below (wire order).
            let after_moves = weapon_sets_after_moves(&messages);
            let hands_before = self.inventory_host.weapon_hands();
            // The agents' health and status go to the party bars; `53
            // AttackInterval` to the HUD's cast feed, whose auto-attacks and
            // attack skills swing only after it (`CastFeed::set_attack_interval`).
            let (stats, messages): (Vec<_>, Vec<_>) = messages.into_iter().partition(|m| {
                matches!(
                    m,
                    eden_link::game::ItemMessage::AgentNotify { .. }
                        | eden_link::game::ItemMessage::AgentStatus { .. }
                        | eden_link::game::ItemMessage::AgentDestroyed { .. }
                        | eden_link::game::ItemMessage::BlankAgent { .. }
                        | eden_link::game::ItemMessage::AttackInterval { .. }
                        | eden_link::game::ItemMessage::LaunchPoint { .. }
                        | eden_link::game::ItemMessage::ProjectileLand { .. }
                        | eden_link::game::ItemMessage::EffectPoint { .. }
                        | eden_link::game::ItemMessage::PlayerStatInit { .. }
                        | eden_link::game::ItemMessage::PlayerStatUpdate { .. }
                        | eden_link::game::ItemMessage::Mission(_)
                        | eden_link::game::ItemMessage::Quest(_)
                        | eden_link::game::ItemMessage::Title(_)
                        | eden_link::game::ItemMessage::Error { .. }
                        | eden_link::game::ItemMessage::HardModeAllowed { .. }
                        | eden_link::game::ItemMessage::EquipSet { .. }
                        | eden_link::game::ItemMessage::EquipSetActivate { .. }
                        | eden_link::game::ItemMessage::Interact(_)
                        | eden_link::game::ItemMessage::HeroData(_)
                        | eden_link::game::ItemMessage::HeroEnabled { .. }
                        | eden_link::game::ItemMessage::ObserveGameEntry(_)
                        | eden_link::game::ItemMessage::ObserveGameListFinalize
                        // `428`–`430`: the team-party table, the observer's
                        // party switch and parties HUD.
                        | eden_link::game::ItemMessage::TeamParty(_)
                        // The battle list and the registration.
                        | eden_link::game::ItemMessage::PartyBattle(_)
                        // `15` / `28`: the account's features and skill
                        // unlocks (the Priest of Balthazar's skill page).
                        | eden_link::game::ItemMessage::Account(_)
                        // The party search table.
                        | eden_link::game::ItemMessage::PartySearch(_)
                        // The auto-tournament catalog
                        // and parties, and `131` kind 1, which opens the
                        // Tournament window (kind 0 stays the storage's); kind 2,
                        // the Feat board; kind 3, the hair stylist.
                        | eden_link::game::ItemMessage::AutoTourn(_)
                        | eden_link::game::ItemMessage::InteractUi { kind: 1..=3, .. }
                        // The NPC services (`195`–`206`, `132`/`249` lists):
                        // the merchant / trader window, the observer's
                        // viewpoint, the Score Chart.
                        | eden_link::game::ItemMessage::Service(_)
                )
            });
            // The AoE tracker's packets (before the effect
            // blocks: GWToolbox's tracker hooks the packets themselves).
            self.aoe_pump(&stats);
            // The consumable effects GWToolbox blocks.
            let stats = fx_block::for_ui(stats, self);
            self.party_host.pump_stats(tree, &stats);
            self.hud.pump(tree, &stats);
            // `172` / `173`'s manual selection.
            for select in self.hud.take_observer_selects() {
                match select {
                    targeting::Select::Agent(agent) => self.selections.push(agent),
                    targeting::Select::Clear => {
                        if let Some(agent) = self.selected {
                            self.hud_deselect(agent);
                        }
                    }
                }
            }
            // `170` / `62` / `90`, in wire order: the party's team agents
            // (the team-party table just pumped; `hud::allies`).
            self.qol_team_agents(tree);
            // An open merchant window re-reads on an inventory or gold change.
            self.hud.pump_inventory(&messages);
            let mut titled = false;
            for m in &stats {
                if let eden_link::game::ItemMessage::Title(title) = m {
                    self.titles.pump(title);
                    titled = true;
                }
            }
            if titled {
                self.skills
                    .set_title_ranks(self.titles.book().skill_ranks());
                self.playstyle.progress_changed();
            }
            // "Title maxed" (`GetIsMapLoaded && !IsLoadingScreenShown`).
            if self.titles.take_maxed()
                && self
                    .name_context
                    .map
                    .is_some_and(|m| m != MissionMap::Loading)
            {
                self.timers_completion(eden_client::timers::Completion::TitleMaxed);
            }
            // The "Boss kill" screenshot (`OnUpdateAgentState`).
            self.boss_kill_pass(&stats);
            // The Hero window's Factions maxima (`234`–`237`) and account
            // page (`48`–`50`). `48`–`50` are `Service` messages,
            // which the partition above moved into `stats`.
            for m in messages.iter().chain(&stats) {
                use eden_link::game::{CharacterMisc as C, ItemMessage as I};
                match m {
                    I::FactionMax { faction, max } => {
                        self.skills.set_faction_max(faction.char_faction(), *max);
                    }
                    I::Service(C::AcctNameData { name, stats }) => {
                        self.skills.set_account(Some(&name.0), Some(*stats));
                    }
                    I::Service(C::AcctName { name }) => {
                        self.skills.set_account(Some(&name.0), None);
                    }
                    I::Service(C::AcctStats { stats }) => {
                        self.skills.set_account(None, Some(*stats));
                    }
                    _ => {}
                }
            }
            self.inventory_host
                .pump(tree, self.forms.as_ref(), messages);
            // The client's own equip-set update from the inventory's local add
            // / remove on the weapon hands (`EquipSets::hands_changed`); a
            // `327` / `328` the server sent after the batch's last move still
            // wins.
            let hands = self.inventory_host.weapon_hands();
            if hands != hands_before {
                self.hud.weapons_hands_changed(hands);
                for m in &after_moves {
                    self.hud.weapons_pump(m);
                }
            }
            // An item a `338` swapped into a storage bag leaves
            // the weapon sets (the inventory's swap → every equip set's removal).
            for item in self.inventory_host.take_set_removals() {
                self.hud.weapons_remove_item(item);
            }
            // A trade request is accepted on arrival.
            self.requests
                .extend(item_requests(self.inventory_host.take_commands()));
        }
    }

    /// The link's cinematic messages (`254`–`261`), with the viewer's
    /// gameplay camera (`eye`, `focus`, fov) for the script to capture.
    pub fn pump_cinematic(
        &mut self,
        tree: &mut Tree,
        messages: Vec<eden_link::game::CinematicMessage>,
        gameplay: ([f32; 3], [f32; 3], f32),
    ) {
        let (eye, focus, fov) = gameplay;
        self.cinematic
            .set_gameplay(eden_client::cinematic::Pose::from_camera(eye, focus, fov));
        self.cinematic.pump(tree, messages);
    }
}
