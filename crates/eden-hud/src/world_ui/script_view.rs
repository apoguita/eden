//! OURS: what the interface knows that a Python script reads (`eden-python`).
//! Names are given to the script, in this process, and never logged.

use super::WorldUi;

/// What is known of a living agent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScriptAgent {
    /// The game's allegiance, 1 ally to 6 NPC; `None` until the player's own
    /// team or the agent's is known.
    pub allegiance: Option<u8>,
    /// Health, status and level.
    pub health: eden_client::agent_stats::AgentHealth,
    /// The team's colour.
    pub team: u8,
    /// The skill it casts; 0 for none.
    pub skill: u32,
    /// Whether it glows as a boss.
    pub boss: bool,
    /// The dagger combo state the player holds on it.
    pub combo: u8,
    /// Its attack interval and modifier; `None` until the game tells.
    pub attack: Option<(f32, f32)>,
    /// Its professions, primary first; 0 while not known.
    pub professions: (u8, u8),
    /// Energy, which the game sends for few agents.
    pub energy: Option<eden_client::agent_stats::AgentHealth>,
}

/// The parts of the interface a script's questions are answered from.
#[derive(Clone, Copy)]
pub struct ScriptHosts<'a> {
    /// The party.
    pub party: &'a eden_feeds::party_feed::PartyHost,
    /// The skill bars.
    pub skills: &'a eden_feeds::skill_feed::SkillHost,
    /// The effects.
    pub effects: &'a eden_feeds::effect_feed::EffectHost,
    /// The items.
    pub inventory: &'a eden_feeds::inventory_feed::InventoryHost,
    /// The quest log, the dialog and the merchant.
    pub hud: &'a super::hud::HudHost,
    /// The attributes and learned skills.
    pub sheets: &'a eden_feeds::skills_feed::SkillsHost,
    /// The titles.
    pub titles: &'a eden_client::titles::TitleBook,
    /// The most Kurzick, Luxon, Balthazar and Imperial faction it can hold.
    pub faction_caps: [u32; 4],
    /// The ping, current and average, in milliseconds; `None` offline.
    pub ping: Option<(u32, u32)>,
    /// The alcohol level and the seconds it lasts.
    pub alcohol: (u8, i64),
    /// The chat. Its lines go to the script alone, never to a log.
    pub chat: &'a eden_feeds::chat_feed::ChatHost,
    /// The player's own status, as the friends window numbers it.
    pub status: u8,
    /// The player's options.
    pub prefs: &'a eden_client::options::OptionsPrefs,
    /// The selected agent.
    pub target: Option<u32>,
}

impl std::fmt::Debug for ScriptHosts<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ScriptHosts")
    }
}

/// The player's party.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptParty {
    /// Hard mode.
    pub hard_mode: bool,
    /// Each player's number and flags.
    pub players: Vec<(u32, u32)>,
}

/// The chat commands scripts gave, and their lines typed since the last frame.
#[derive(Default)]
pub(super) struct ScriptCommands {
    pub(super) names: Vec<String>,
    typed: Vec<String>,
}

impl std::fmt::Debug for ScriptCommands {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ScriptCommands")
    }
}

impl ScriptCommands {
    /// Keeps `typed` for its script when it is one's command.
    pub(super) fn takes(&mut self, typed: &[u16]) -> bool {
        // Eden without a script stops here.
        if self.names.is_empty() || typed.first() != Some(&u16::from(b'/')) {
            return false;
        }
        let line = String::from_utf16_lossy(typed);
        let name = line.get(1..).unwrap_or_default().split(' ').next();
        let known = name.is_some_and(|n| self.names.contains(&n.to_lowercase()));
        if known {
            self.typed.push(line);
        }
        known
    }
}

impl WorldUi {
    /// The scripts' commands the player typed since the last call.
    pub fn take_script_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.script_commands.typed)
    }

    /// One living agent.
    pub fn script_agent(&self, agent: u32) -> ScriptAgent {
        let own = self
            .own_token_override()
            .map(|(_, token)| token)
            .or_else(|| self.name_context.own.map(|own| own.team_token));
        ScriptAgent {
            allegiance: self.name_identity(agent).zip(own).map(|(i, own)| {
                eden_client::target_bar::relation(i.team_token, own, i.model_id, i.class_flags)
                    as u8
            }),
            health: self
                .party_host
                .stats()
                .get(agent)
                .copied()
                .unwrap_or_default(),
            team: self.party_host.stats().team(agent),
            skill: self.hud.casting(agent).map_or(0, |skill| skill.0),
            boss: self.boss_glow.contains_key(&agent),
            combo: self.party_host.combo(agent),
            attack: self.hud.attack_interval(agent),
            professions: self.party_host.professions_of(agent).unwrap_or_default(),
            energy: self.party_host.stats().energy(agent).copied(),
        }
    }

    /// See [`ScriptHosts`].
    pub fn script_hosts(&self) -> ScriptHosts<'_> {
        ScriptHosts {
            party: &self.party_host,
            skills: &self.skill_host,
            effects: &self.effect_host,
            inventory: &self.inventory_host,
            hud: &self.hud,
            sheets: &self.skills,
            titles: self.titles.book(),
            faction_caps: self.faction_warning.caps(),
            prefs: self.options.prefs(),
            ping: self.script_ping,
            alcohol: self.alcohol.lasting(),
            chat: &self.chat,
            status: self.hud.friends.own_status(),
            target: self.selected,
        }
    }

    /// The pet of the character with this agent, and its coded name.
    pub fn script_pet(&self, owner: u32) -> Option<(eden_client::qol::pet_hotkey::Pet, &[u16])> {
        let pet = self.qol_pet_of(owner)?;
        Some((pet, self.qol_pet_name(pet.agent).unwrap_or_default()))
    }

    /// A player's modes as the game's bits: 1 Dhuum's Covenant, 2 Melandru's
    /// Accord, 4 Reforged.
    pub fn script_modes(&self, agent: u32) -> u32 {
        self.qol_badges_of(agent).0
    }

    /// The item under the mouse in the bags or the storage.
    pub fn hovered_item_id(&self, tree: &mut eden_ui::game::Tree) -> Option<u32> {
        self.inventory_host.hovered_item(tree).map(|(item, _)| item)
    }

    /// `agent`'s name as the game codes it.
    pub fn script_name(&self, agent: u32) -> Option<&eden_client::ui_strings::WireText> {
        self.party_host
            .coded_name(agent)
            .or_else(|| self.name_context.names.get(&agent))
    }

    /// The controlled agent and its player number, once this instance named
    /// both.
    pub fn script_player(&self) -> Option<(u32, u32)> {
        let agent = self.party_host.reported_player()?;
        Some((agent, self.party_host.player_of(agent)?))
    }

    /// The party, once it is known.
    pub fn script_party(&self) -> Option<ScriptParty> {
        self.party_host.party_loaded().then(|| ScriptParty {
            hard_mode: self.party_host.hard_mode(),
            players: self
                .party_host
                .client_players()
                .iter()
                .map(|member| (member.player, member.flags))
                .collect(),
        })
    }
}
