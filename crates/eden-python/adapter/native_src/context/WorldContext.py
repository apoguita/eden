# Runs after Reforged's WorldContext.py, in the same module.
import eden_state as _eden
import records as _records
from Py4GWCoreLib.native_src.internals.types import GamePos as _GamePos

# The character's numbers, in the order the server sends them (`player_stats`).
_STATS = (
    "experience current_kurzick total_earned_kurzick current_luxon total_earned_luxon "
    "current_imperial total_earned_imperial unk_faction4 unk_faction5 level morale current_balth "
    "total_earned_balth current_skill_points total_earned_skill_points"
).split()
# What the other lists of `area` are here.
_DONE = {
    "missions_completed": "missions",
    "missions_bonus": "bonus",
    "missions_completed_hm": "hard_missions",
    "missions_bonus_hm": "hard_bonus",
    "unlocked_maps": "unlocked",
    "vanquished_areas": "vanquished",
}


class _Npcs:
    """The NPC models here, by their number, as the game's array holds them."""

    def __init__(self, known):
        self._known = known

    def __len__(self):
        return max(self._known, default=-1) + 1

    def __getitem__(self, id):
        return self._known.get(id)

    def __iter__(self):
        return iter(self._known.values())


def _npcs(now):
    known = {}
    for agent in now["agents"]:
        id = agent["model"] & 0xFFFF
        if agent["kind"] == "living" and agent["model"] >> 28 != 3 and id not in known:
            npc = (_eden.asked("agent", agent["id"]) or {}).get("npc")
            if npc:
                known[id] = NPC_ModelStruct(model_file_id=npc[0], npc_flags=npc[1])
    return _Npcs(known)


_npcs_now = _eden.per_frame(_npcs)


class _World(WorldContextStruct):
    """The game's record; the parts that take a question ask it when read."""

    def _party_agents(self):
        party = _eden.asked("party") or {"players": [], "heroes": []}
        return [m["agent"] for m in party["players"] + party["heroes"] if m["agent"]]

    @property
    def party_morale(self):
        return [
            PartyMoraleLinkStruct(party_member_info=PartyMemberMoraleInfoStruct(
                agent_id=id, agent_id_dupe=id, morale=(_eden.asked("agent", id) or {}).get("morale", 100),
            ))
            for id in self._party_agents()
        ] or None

    @property
    def controlled_minions(self):
        counts = {id: (_eden.asked("agent", id) or {}).get("minions", 0) for id in self._party_agents()}
        return [ControlledMinionsStruct(agent_id=id, minion_count=n) for id, n in counts.items() if n] or None

    @property
    def npc_models(self):
        return _npcs_now()

    @property
    def hero_flags(self):
        """The own heroes', in their order."""
        me, party = _eden.now["me"], _eden.asked("party")
        flags = (_eden.asked("flags") or [None] * 8)[1:]
        own = [h for h in party["heroes"] if me and h["owner"] == me["player"]] if party else []
        return [
            HeroFlagStruct(
                hero_id=hero["hero"], agent_id=hero["agent"], level=hero["level"],
                hero_behavior=hero["mode"] or 0, locked_target_id=hero["target"],
                flag_ptr=Vec2f(*(flag or (math.inf, math.inf))),
            )
            for hero, flag in zip(own, flags)
        ]

    @property
    def all_flag(self):
        flag = (_eden.asked("flags") or [None])[0]
        return Vec3f(*flag, 0.0) if flag else None

    @property
    def party_attributes(self):
        out = []
        for agent in self._party_agents():
            given = _eden.asked("ranks", agent)
            if given:
                attributes = [
                    AttributeStruct(
                        attribute_id=id, level_base=bought, level=level,
                        decrement_points=back, increment_points=cost,
                    )
                    for id, bought, level, back, cost in given["attributes"]
                ]
                out.append(PartyAttributeStruct(agent_id=agent, attributes=attributes))
        return out or None

    @property
    def party_effects(self):
        out = []
        for agent in self._party_agents():
            given = _eden.asked("effects", agent)
            if given and (given["effects"] or given["buffs"]):
                out.append(AgentEffectsStruct(
                    agent_id=agent,
                    effects=[
                        EffectStruct(
                            skill_id=e["skill"], attribute_level=e["level"], effect_id=e["id"],
                            agent_id=e["source"], duration=e["duration"],
                            timestamp=max(0, _eden.now["tick"] - e["elapsed"]),
                        )
                        for e in given["effects"]
                    ],
                    buffs=[
                        BuffStruct(skill_id=b["skill"], buff_id=b["id"], target_agent_id=b["target"])
                        for b in given["buffs"]
                    ],
                ))
        return out or None

    @property
    def party_profession_states(self):
        agents = {a["id"]: a for a in _eden.now["agents"] if a["kind"] == "living"}
        return [
            ProfessionStateStruct(
                agent_id=id, primary=agents[id]["primary"], secondary=agents[id]["secondary"]
            )
            for id in self._party_agents() if id in agents
        ] or None

    @property
    def party_skillbars(self):
        out = []
        for agent in self._party_agents():
            bar = _eden.asked("bar", agent)
            if bar:
                skills = [
                    SkillbarSkillStruct(
                        skill_id=s["skill"], adrenaline_a=s["adrenaline"], adrenaline_b=s["adrenaline"],
                        recharge=_eden.now["tick"] + s["recharge"] if s["recharge"] else 0, event=0,
                    )
                    for s in bar["slots"]
                ]
                casts = [SkillbarCastStruct(skill_id=s["skill"]) for s in bar["slots"] if s["queued"]]
                out.append(SkillbarStruct(
                    agent_id=agent, skills=skills, disabled=bar["disabled"], casted_skills=casts
                ))
        return out or None

    @property
    def quest_log(self):
        def quest(q):
            text = {f"{name}_encoded_str": "".join(map(chr, q[name])) for name in
                    ("location", "name", "npc", "description", "objectives")}
            marker = _GamePos(*q["marker"], 0) if q["marker"] else None
            return QuestStruct(
                quest_id=q["id"], log_state=q["state"], map_from=q["from"], map_to=q["to"],
                marker=marker, **text,
            )

        return [quest(q) for q in (_eden.asked("quests") or {"quests": []})["quests"]] or None

    @property
    def active_quest_id(self):
        return (_eden.asked("quests") or {"active": 0})["active"] or 0

    @property
    def merch_items(self):
        pages = (_eden.asked("merchant") or {"pages": []})["pages"]
        return [item for page in pages for item in page["items"]] or None

    @property
    def titles(self):
        """By the title's number; `None` for one the character has nothing of."""
        given = {title[0]: title for title in (_eden.asked("player") or {"titles": []})["titles"]}
        return [
            TitleStruct(
                props=t[1], current_points=t[2], current_title_tier_index=t[3],
                points_needed_current_rank=t[4], next_title_tier_index=t[5],
                points_needed_next_rank=t[6],
            ) if (t := given.get(id)) else TitleStruct(
                props=0, current_points=0, current_title_tier_index=0,
                points_needed_current_rank=0, next_title_tier_index=0, points_needed_next_rank=0,
            )
            for id in range(max(given, default=-1) + 1)
        ] or None

    @property
    def players(self):
        agents = {a["id"]: a for a in _eden.now["agents"] if a["model"] >> 28 == 3}
        out = []
        for agent in agents.values():
            units = _eden.asked("name", agent["id"]) or []
            out.append(PlayerStruct(
                agent_id=agent["id"], player_number=agent["model"] & 0xFFFF,
                primary=agent["primary"], secondary=agent["secondary"],
                reforged_or_dhuums_flags=_records.Lazy(
                    lambda id=agent["id"]: (_eden.asked("agent", id) or {}).get("modes", 0)
                ),
                name_enc_encoded_str="".join(map(chr, units)),
            ))
        return out or None

    @property
    def learnable_character_skills(self):
        return None

    @property
    def unlocked_character_skills(self):
        """The learned skills as bits, 32 a number."""
        me = _eden.now["me"]
        given = _eden.asked("ranks", me["agent"]) if me else None
        if not given:
            return None
        words = [0] * (max(given["learned"], default=-1) // 32 + 1)
        for skill in given["learned"]:
            words[skill // 32] |= 1 << skill % 32
        return words or None


class _Account:
    """Eden keeps the name; the numbers of the old ladder are not known."""

    wins = losses = rating = qualifier_points = rank = tournament_reward_points = 0

    @property
    def account_name_str(self):
        return "".join(map(chr, _eden.asked("account_name") or ())) or None


_World.account_info = _Account()
# The title a player shows.
PlayerStruct.active_title_tier = property(lambda self: _eden.asked("title_tier", self.player_number) or 0)


def _context(now):
    me = now["me"]
    party = _eden.asked("party")
    values = {
        "player_controlled_character": me and PlayerControlledCharacterStruct(agent_id=me["agent"]),
        "is_hard_mode_unlocked": int(bool(party and party["hard_mode_unlocked"])),
    }
    if me:
        values["player_number"] = me["player"]
    stats = (_eden.asked("player") or {"stats": None})["stats"]
    for name, value in zip(_STATS, stats or ()):
        values[name] = values[f"{name}_dupe"] = value & 0xFFFFFFFF
    caps = (_eden.asked("player") or {"caps": [0] * 4})["caps"]
    values |= zip(("max_kurzick", "max_luxon", "max_balth", "max_imperial"), caps)
    area = _eden.asked("area")
    if area:
        values["foes_killed"], values["foes_to_kill"] = area["foes"]
        values |= {name: area[given] or None for name, given in _DONE.items()}
    return _World(**values)


_records.serve(WorldContext, _eden.per_frame(_context))
