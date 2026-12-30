//! GWToolbox's chat commands in the world
//! (`eden_client::qol::chat_commands`). A typed line that is one of them is
//! answered here and never goes out as a line; the sends are the client's
//! own `CtoS`, only on that typed line, each logged:
//!
//! - `/tick`: `CtoS` party signal (`PartyCommand::Signal`), flipped.
//! - `/hm` `/nm`: `CtoS 155` (`PartyCommand::HardMode`), on a change only.
//! - `/leave`: the party window's Leave button
//!   (`PartyHost::leave_commands`), in a party of more than one.
//! - `/morale`: the team line (`CtoS 100`) at 100 morale, else `CtoS 35
//!   {7, me}`.
//! - `/call`: `CtoS 35 {10, target}` for the selected agent.
//! - `/dropbuff <skill>`: `CtoS 41` for my first buff of that skill.
//! - `/afk`: `CtoA 14` status Away (`WorldRequest::PlayerStatus`).
//! - `/useskill <slot>`: sets the loop (`world_ui::use_skill`), which then
//!   casts the slot on recharge through the bar's own cast (`CtoS`), until
//!   GWToolbox's stops.
//! - `/quest`: once the active quest's name and objectives have
//!   decoded, up to three party lines (`CtoS 100`, `'#'`): its name, its one
//!   open step, its wiki link (`eden_ui::game::quest_ping`). Not gated, as
//!   none of these commands is. **Logged without its lines**: their text,
//!   count and lengths are the decoded quest text's (the `/quest` surface).
//!
//! Local only: `/volume` (the client's volume prefs), `/show` `/hide`
//! `/toggle` (Eden's GWToolbox windows' switches), `/version` (three
//! local lines, `version`), `/weather` `/climate` (the map view's
//! weather, `weather`).
//!
//! Eden-original glue; the rules are `eden_client::qol::chat_commands`'.

use eden_client::chat::{ChatTab, CommType, compose};
use eden_client::eden_text::{EdenText, template};
use eden_client::game_order::GameOrder;
use eden_client::inventory::ItemOrder;
use eden_client::options::PrefId;
use eden_client::qol::chat_commands::{
    self, ChatCommand, MORALE_CALL, MORALE_NONE, NO_MORALE_LINE, TARGET_CALL,
};
use eden_client::session::flow::PartyCommand;

use super::{WorldRequest, WorldUi};
use eden_base::saved_file::HeldFiles;

impl WorldUi {
    /// The world map panel's "Hard mode" box
    /// (`GW::PartyMgr::SetHardMode`): `CtoS` hard mode, the click's send.
    pub fn hard_mode_request(&mut self, on: bool) {
        tracing::info!(on, "world map panel: hard mode");
        self.requests
            .push(WorldRequest::Party(PartyCommand::HardMode(on)));
    }

    /// GWToolbox's chat command `typed`, answered: `false` when it is not
    /// one (the line goes on as before).
    #[allow(
        clippy::too_many_lines,
        reason = "one dispatch over every chat command"
    )]
    pub(super) fn chat_command(&mut self, typed: &[u16]) -> bool {
        if self.script_commands.takes(typed) {
            return true;
        }
        let Some(command) = chat_commands::parse(typed) else {
            return false;
        };
        // A module that is off registers none of its commands.
        if command
            .module()
            .is_some_and(|m| self.options.pref(PrefId::Eden(m)) == 0)
        {
            return false;
        }
        match command {
            ChatCommand::Tick => {
                let ready = !self.party_host.my_ticked();
                tracing::info!(ready, "/tick: party signal sent");
                self.requests
                    .push(WorldRequest::Party(PartyCommand::Signal(ready)));
            }
            ChatCommand::Mode(hard) => {
                let current = self.party_host.hard_mode();
                let unlocked = self.party_host.hard_mode_allowed();
                if let Some(on) = chat_commands::mode_order(hard, current, unlocked) {
                    tracing::info!(on, "/hm /nm: CtoS 155 sent");
                    self.requests
                        .push(WorldRequest::Party(PartyCommand::HardMode(on)));
                }
            }
            ChatCommand::Leave => {
                if self.party_host.client_party_size() > 1 {
                    tracing::info!("/leave: party leave sent");
                    let leave = self.party_host.leave_commands();
                    self.requests.extend(leave.map(WorldRequest::Party));
                }
            }
            ChatCommand::Morale => self.cmd_morale(),
            ChatCommand::Call => {
                if let Some(agent) = self.selected {
                    tracing::info!(agent, "/call: CtoS 35 sent");
                    self.cmd_alert(TARGET_CALL, agent);
                }
            }
            ChatCommand::DropBuff(skill) => self.cmd_drop_buff(skill),
            ChatCommand::Volume(Some((pref, v))) => {
                self.options.set_pref(PrefId::Value(pref), v);
            }
            ChatCommand::Volume(None) => self.cmd_line(EdenText::CmdVolumeSyntax),
            ChatCommand::Afk => {
                tracing::info!("/afk: status Away (CtoA 14) sent");
                self.requests.push(WorldRequest::PlayerStatus(
                    eden_client::friends::status::AWAY,
                ));
            }
            // `CmdUseSkill` (`world_ui::use_skill`).
            ChatCommand::UseSkill(arg) => {
                if self.use_skill_map_ready() {
                    match arg {
                        Some(arg) => self.use_skill_command(arg),
                        None => self.cmd_line(EdenText::CmdUseSkillSyntax),
                    }
                }
            }
            ChatCommand::Toggle { name, action } => {
                for pref in chat_commands::matching_windows(name.as_deref()) {
                    let id = PrefId::Eden(pref);
                    let shown = self.options.prefs().get(id) != 0;
                    let on = chat_commands::toggled(action, shown);
                    self.options.set_pref(id, u32::from(on));
                }
            }
            // `CmdTP` over the Options lists
            // (`hud::travel`).
            ChatCommand::Travel(args) => self.qol_tp_command(&args),
            // `CmdPingQuest` → `QuestPing::Init`; the lines go
            // from `quest_ping_frame` once decoded.
            ChatCommand::Quest => {
                tracing::info!("/quest: the active quest's lines asked for");
                self.ping_quest();
            }
            // `CmdTarget` (`super::target_search`).
            ChatCommand::Target(command) => self.cmd_target(command),
            ChatCommand::PingItem(which) => self.cmd_ping_item(which),
            // `CmdMarkTarget` / `CmdClearMarkTarget` on the current target.
            ChatCommand::MarkTarget(action) => {
                let target = self.selected.and_then(|id| {
                    let typed = self.agent_types.get(&id)?;
                    Some((id, eden_maps::maps_hud::dots::mark_of(typed)))
                });
                if let Ok(mut marks) = eden_maps::maps_hud::dots::MARKED_TARGETS.lock() {
                    marks.apply(action, target);
                }
            }
            ChatCommand::Hero(order) => self.cmd_hero(order),
            ChatCommand::DropItem(drop) => self.cmd_drop_item(drop),
            // `CmdWithdraw` / `CmdDeposit` (`world_ui::gold_cmds`).
            ChatCommand::Withdraw(arg) => self.cmd_gold(arg, true),
            ChatCommand::Deposit(arg) => self.cmd_gold(arg, false),
            // `CmdReapplyTitle` (`world_ui::gold_cmds`).
            ChatCommand::Title(arg) => self.cmd_title(arg),
            // `CmdAddHero` / `CmdAddHenchman` (`world_ui::party_add`).
            ChatCommand::AddHero(search) => self.cmd_add_party(search, true),
            ChatCommand::AddHenchman(search) => self.cmd_add_party(search, false),
            // `CmdReroll` (`hud::reroll`).
            ChatCommand::Reroll(arg) => self.cmd_reroll(arg.as_deref()),
            // `CmdLoad` / `CmdPingBuild` (`world_ui::template_cmds`).
            ChatCommand::Load(args) => self.cmd_load(&args),
            ChatCommand::PingBuild(names) => self.cmd_ping_build(&names),
            // `CmdFps` (the pacing's `-fps` parameter) and
            // `CmdResize` (the window, `eden_feeds::qol_window`).
            ChatCommand::Fps(arg) => self.cmd_fps(arg),
            ChatCommand::Resize(Some(size)) => self.qol_resize(size),
            ChatCommand::Resize(None) => self.cmd_line(EdenText::CmdResizeSyntax),
            // `CmdChest` once the map is ready (`IsMapReady`).
            ChatCommand::Chest => {
                if self.alcohol.mission().is_some() && self.party_host.controlled().is_some() {
                    self.chest_requested = true;
                }
            }
            // `CmdDisableHeroSkill` (`super::skip_cmds`).
            ChatCommand::DisableHeroSkill(order) => self.cmd_disable_hero_skill(order),
            // `CmdSCWiki`, `CmdHom` (`web`).
            ChatCommand::ScWiki(terms) => self.cmd_scwiki(&terms),
            ChatCommand::Hom(rest) => self.cmd_hom(&rest),
            // `CmdPricecheck` (`eden_session::web_feeds::host`).
            ChatCommand::PriceCheck(item) => self.cmd_pc(item.as_deref()),
            // `CmdHeroBehaviour`'s name arm (`super::party_add`).
            ChatCommand::HeroNamed { order, search } => self.cmd_hero_named(order, search),
            // (chat commands part 1, `part1`).
            ChatCommand::Enter(arg) => self.cmd_enter(arg.as_deref()),
            ChatCommand::Button(labels) => self.cmd_button(labels),
            ChatCommand::ChatTab(tab) => self.cmd_chat_tab(tab),
            ChatCommand::Duncan => self.cmd_duncan(),
            ChatCommand::Teamspeak(which) => self.cmd_teamspeak(which),
            ChatCommand::Tb(command) => self.cmd_tb(command),
            // (chat commands part 2, `part2`).
            ChatCommand::Pref(args) => self.cmd_pref(args),
            ChatCommand::CustomMarker(args) => self.cmd_custom_marker(&args),
            // (chat commands part 3, `part3`).
            ChatCommand::Config(args) => self.cmd_config(&args),
            ChatCommand::TbSetting(args) => self.cmd_tb_setting(&args),
            ChatCommand::ExportSkills => self.cmd_export_skills(),
            ChatCommand::LiteCensus(args) => self.cmd_lite_census(&args),
            // `/version` (`version`).
            ChatCommand::Version => self.cmd_version(),
            ChatCommand::Weather(command) => self.weather_cmds.push(command), // `weather`
            ChatCommand::Explore => self.cmd_explore(),                       // `explore`
            // The triage capture (`explore`).
            ChatCommand::Bug => self.cmd_bug(),
            ChatCommand::Cam(command) => self.cmd_cam(command),
            // The dailies' commands (`super::daily_quests`).
            ChatCommand::Daily(command) => self.cmd_daily(command),
        }
        true
    }

    /// `CmdPingEquipment` (`IsMapReady`: not loading, not
    /// observing): the equipped items through the `PingItem`
    /// (`super::item_ping`), party chat.
    fn cmd_ping_item(&mut self, which: Result<Vec<(u8, u8)>, Option<String>>) {
        if self.name_context.map == Some(eden_client::agent_text::filter::MissionMap::Loading)
            || self.hud.observer()
        {
            return;
        }
        match which {
            Err(None) => self.cmd_line(EdenText::CmdPingItemMissing),
            Err(Some(word)) => {
                let language = self.chat_language();
                let line = template(EdenText::CmdPingItemUnknown, language).replace("%1", &word);
                self.cmd_text(&line);
            }
            Ok(slots) => {
                let items: Vec<(u32, u8)> = slots
                    .into_iter()
                    .filter_map(|(slot, parts)| {
                        Some((self.inventory_host.equipped_at(slot)?, parts))
                    })
                    .collect();
                tracing::info!(items = items.len(), "/pingitem: party pings queued");
                self.item_pings.queue(items);
            }
        }
    }

    /// `CmdHeroBehaviour` over the player's heroes (GWCA's
    /// `hero_flags`; `hero_index` 1-based in their party order, assumed for
    /// `GetPartyHeroByID`'s index): a behaviour is sent only when it differs
    /// from the hero's (`SetHeroBehavior`), `CtoS 21`; `target` sets the
    /// priority target to the selection, `CtoS 22` (`SetHeroTarget`, the
    /// panel's lock). **OURS**: GWToolbox's `target` also calls
    /// `SetHeroBehavior(agent, 0xff)`, which Eden does not send.
    fn cmd_hero(&mut self, order: Option<chat_commands::HeroOrder>) {
        use chat_commands::HeroOrder;
        let Some(order) = order else {
            self.cmd_line(EdenText::CmdHeroSyntax);
            return;
        };
        let heroes = self.party_host.my_heroes();
        let index = match order {
            HeroOrder::Behaviour { index, .. } | HeroOrder::Target { index } => index,
        };
        let chosen: Vec<u32> = match index {
            None => heroes,
            Some(i) => {
                if let Some(&agent) = i
                    .checked_sub(1)
                    .and_then(|k| heroes.get(usize::try_from(k).ok()?))
                {
                    vec![agent]
                } else {
                    tracing::info!(index = i, "/hero: failed to find hero");
                    return;
                }
            }
        };
        self.send_hero_order(order, chosen);
    }

    /// `CmdHeroBehaviour`'s `flag_hero` over `chosen`: the behaviour, sent
    /// when it changes, or the priority target (shared by the
    /// index and name arms).
    pub(super) fn send_hero_order(&mut self, order: chat_commands::HeroOrder, chosen: Vec<u32>) {
        use chat_commands::HeroOrder;
        for agent in chosen {
            let command = match order {
                HeroOrder::Behaviour { mode, .. } => {
                    if self.hud.hero_mode(agent) == Some(mode) {
                        continue;
                    }
                    tracing::info!(agent, mode, "/hero: AI mode (CtoS 21) sent");
                    GameOrder::CommandAiMode { agent, mode }
                }
                HeroOrder::Target { .. } => {
                    let target = self.selected.unwrap_or(0);
                    tracing::info!(
                        agent,
                        target,
                        "/hero target: priority target (CtoS 22) sent"
                    );
                    GameOrder::CommandAiPriorityTarget { agent, target }
                }
            };
            self.requests.push(WorldRequest::game(command));
        }
    }

    /// `CmdDropItem`: explorable only; every carried stack of the
    /// model (not customised), or up to `quantity` items, dropped (`CtoS 44`).
    fn cmd_drop_item(&mut self, drop: Option<(u32, u16)>) {
        use eden_client::agent_text::filter::MissionMap;
        let map = self.name_context.map;
        if map == Some(MissionMap::Loading) || self.hud.observer() {
            return;
        }
        if map != Some(MissionMap::Explorable) {
            self.cmd_line(EdenText::CmdDropItemExplorable);
            return;
        }
        let Some((model, quantity)) = drop else {
            self.cmd_line(EdenText::CmdDropItemSyntax);
            return;
        };
        let mut remaining = quantity;
        let mut dropped = 0u16;
        for (item, have) in self.inventory_host.carried_by_model(model) {
            let take = if quantity == 0 {
                have
            } else {
                have.min(remaining)
            };
            // `CtoS 44`'s count is a byte (stacks hold at most 250).
            let Ok(count) = u8::try_from(take) else {
                continue;
            };
            if count == 0 {
                continue;
            }
            tracing::info!(item, count, "/dropitem: CtoS 44 sent");
            self.requests.push(WorldRequest::Item(ItemOrder::Drop {
                item,
                quantity: count,
            }));
            dropped = dropped.saturating_add(take);
            if quantity != 0 {
                remaining = remaining.saturating_sub(take);
                if remaining == 0 {
                    break;
                }
            }
        }
        if dropped == 0 {
            let language = self.chat_language();
            let line =
                template(EdenText::CmdDropItemNone, language).replace("%1", &model.to_string());
            self.cmd_text(&line);
        }
    }

    /// `CmdFps`: no argument shows the limit; a number sets it
    /// (`EdenPref::FrameCap`, which `eden_feeds::options` hands to the pacing).
    fn cmd_fps(&mut self, arg: chat_commands::FpsArg) {
        use eden_client::options::EdenPref;
        use eden_client::qol::chat_commands::FpsArg;
        let id = PrefId::Eden(EdenPref::FrameCap);
        match arg {
            FpsArg::Show => match self.options.pref(id) {
                0 => self.cmd_line(EdenText::CmdFpsNotSet),
                limit => {
                    let language = self.chat_language();
                    let text =
                        eden_client::eden_text::resolve(EdenText::CmdFpsSet, Some(limit), language);
                    self.cmd_text(&text);
                }
            },
            FpsArg::Set(limit) => {
                tracing::info!(limit, "/fps: frame cap set");
                self.options.set_pref(id, limit);
            }
            FpsArg::Bad => self.cmd_line(EdenText::CmdFpsSyntax),
        }
    }

    /// `QuestPing::Update`: the submitted `/quest`'s lines, once
    /// decoded, to the party chat in GWToolbox's order (`CtoS 100`, agent 0,
    /// as `compose` gives a `'#'` line). The one reader of the sealed lines:
    /// each moves into its request, nothing else sees it, and nothing is
    /// logged (module docs).
    pub(super) fn quest_ping_frame(&mut self, res: &mut eden_ui::game::Resources) {
        let Some(ping) = self.take_quest_ping(res) else {
            return;
        };
        for text in ping.into_party_lines() {
            self.requests.push(WorldRequest::Chat { agent: 0, text });
        }
    }

    /// `CmdMorale`: at 100 the team line, else the morale stat's call.
    fn cmd_morale(&mut self) {
        let Some(me) = self.party_host.controlled() else {
            return;
        };
        if self.effect_host.morale_of(me) == MORALE_NONE {
            let typed: Vec<u16> = NO_MORALE_LINE.encode_utf16().collect();
            if let Ok(compose::Outgoing::Send { agent, text }) =
                compose::compose(ChatTab::All, &typed, &[], self.selected)
            {
                tracing::info!("/morale: team chat line (CtoS 100) sent");
                self.requests.push(WorldRequest::Chat { agent, text });
            }
        } else {
            tracing::info!("/morale: CtoS 35 sent");
            self.cmd_alert(MORALE_CALL, me);
        }
    }

    /// `CtoS 35 OrderAlertSimple {alert, agent}`.
    fn cmd_alert(&mut self, alert: u8, agent: u32) {
        self.requests
            .push(WorldRequest::game(GameOrder::AlertSimple { alert, agent }));
    }

    /// `CmdDropBuff`: a known skill's first buff I maintain, dropped.
    fn cmd_drop_buff(&mut self, skill: Option<u32>) {
        // `GetSkillConstantData(skill_id)`: a row of the skill table.
        let data = self.skill_host.data();
        let known = |id: u32| {
            data.as_ref()
                .is_some_and(|d| d.get(eden_client::skill::SkillId(id)).is_some())
        };
        let Some(skill) = skill.filter(|&s| known(s)) else {
            self.cmd_line(EdenText::CmdDropBuffSyntax);
            return;
        };
        let Some(me) = self.party_host.controlled() else {
            return;
        };
        let buff = self
            .effect_host
            .buffs_of(me)
            .into_iter()
            .find(|b| b.skill == skill);
        if let Some(b) = buff {
            tracing::info!(buff = b.buff_id, "/dropbuff: CtoS 41 sent");
            self.requests
                .push(WorldRequest::Item(ItemOrder::CancelBuff {
                    buff_id: b.buff_id,
                }));
        }
    }

    /// A syntax line into the chat (GWToolbox's `Log::Warning`).
    pub(super) fn cmd_line(&mut self, text: EdenText) {
        let language = self.chat_language();
        self.cmd_text(template(text, language));
    }

    /// One of Eden's own notices as a local chat line.
    pub fn eden_notice(&mut self, text: &str) {
        self.cmd_text(text);
    }

    /// One local line for each of `files` not named yet, from the first
    /// frame that knows the language.
    pub fn say_held_files(&mut self, files: &std::sync::Mutex<HeldFiles>) {
        let Some(language) = self.seen_language() else {
            return;
        };
        let names = files.lock().map_or_default(|mut f| f.take());
        for name in names {
            self.cmd_text(&template(EdenText::SavedFileHeld, language).replacen("{}", &name, 1));
        }
    }

    /// The warning that the card is short of memory, from the first frame
    /// that knows the language.
    pub fn say_card_memory(&mut self, card: &eden_base::card_memory::Watch) {
        if let Some(language) = self.seen_language() {
            self.cmd_text(template(eden_base::card_memory::WARNING, language));
            card.said();
        }
    }

    /// A local line of `text` (a template already filled).
    pub(super) fn cmd_text(&mut self, text: &str) {
        self.chat.system_text(CommType::Global.wire(), text);
    }
}

#[cfg(test)]
mod tests;

// `/scwiki` and `/hom`.
mod web;

// Chat commands part 1 (`/enter`, `/button`, `/chat`, `/duncan`,
// `/tb`).
pub(super) mod part1;

// Chat commands part 2 (`/pref`, `/custommarker`).
pub(super) mod part2;

// Chat commands part 3 (`/config`, `/exportskills`, `/litecensus`).
pub(super) mod part3;

// `/version`.
mod version;

// `/weather`, `/climate`.
mod weather;
// `/explore` and its confirm box.
pub(super) mod explore;
// `/cam`, `/camera`.
pub(super) mod cam;
