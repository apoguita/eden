"""The record Py4GW's windows on this computer share (`Py4GW_Shared_Mem`).

The DLL writes it (`src/GW/multibox/manager.cpp`); Reforged reads it. This does
the same for Eden, into Reforged's own layout, so Eden and `Gw.exe` can play in
one group. It is memory of this Windows session: no other computer sees it.
"""

import ctypes
from multiprocessing import shared_memory

import eden_py4gw
import eden_state
from placeholders import NotOnEden

_EXPIRES = 5000
_PLAYER, _HERO = 0, 1
_FACTIONS = {"Kurzick": "kurzick", "Luxon": "luxon", "Imperial": "imperial", "Balthazar": "balth"}
_MISSIONS = {
    "NormalModeCompleted": "missions",
    "NormalModeBonus": "bonus",
    "HardModeCompleted": "hard_missions",
    "HardModeBonus": "hard_bonus",
}
_BAGS = {1: "Backpack", 2: "BeltPouch", 3: "Bag1", 4: "Bag2"}


def _fill(array, values):
    """The values, then zeros to the end."""
    for index in range(len(array)):
        array[index] = values[index] if index < len(values) else 0


class Writer:
    def __init__(self, account: str, window: int) -> None:
        from Py4GWCoreLib.GlobalCache.shared_memory_src.AllAccounts import AllAccounts
        from Py4GWCoreLib.GlobalCache.shared_memory_src.Globals import SHMEM_SHARED_MEMORY_FILE_NAME

        self._account, self._window = account, window
        size = ctypes.sizeof(AllAccounts)
        try:
            self._memory, first = shared_memory.SharedMemory(SHMEM_SHARED_MEMORY_FILE_NAME), False
        except FileNotFoundError:
            try:
                self._memory = shared_memory.SharedMemory(SHMEM_SHARED_MEMORY_FILE_NAME, True, size)
                first = True
            except FileExistsError:
                self._memory, first = shared_memory.SharedMemory(SHMEM_SHARED_MEMORY_FILE_NAME), False
        self._all = AllAccounts.from_buffer(self._memory.buf)
        if first:
            for options in self._all.HeroAIOptions:
                options.Following = options.Avoidance = options.Looting = True
                options.Targeting = options.Combat = True
                for index in range(len(options.Skills)):
                    options.Skills[index] = True
                options.FollowMoveThreshold = options.FollowMoveThresholdCombat = -1.0
        self._names, self._slow = {}, 0

    def close(self) -> None:
        """Gives up this account's slots, so no window waits for them."""
        if self._all is None:
            return
        for index, slot in enumerate(self._all.AccountData):
            if slot.IsSlotActive and self._all.Keys[index].HWND == self._window and slot.AccountEmail == self._account:
                ctypes.memset(ctypes.addressof(slot), 0, ctypes.sizeof(slot))
                self._all.Keys[index].HWND = 0
        self._all = None
        try:
            self._memory.close()
        except BufferError:
            # A script still looks at it; it goes with the program.
            pass

    def update(self) -> None:
        import PySystem

        now = eden_state.now
        if self._all is None or not self._account:
            return
        self._tick = PySystem.get_tick_count64() & 0xFFFFFFFF
        index = self._slot(_PLAYER, 0)
        if index is None:
            return
        slot = self._all.AccountData[index]
        slot.LastUpdated = self._tick
        if now is None or now["me"] is None:
            # Between maps: the owner stays, the data goes.
            ctypes.memset(ctypes.addressof(slot.AgentData), 0, ctypes.sizeof(slot.AgentData))
            return
        me = now["me"]["agent"]
        agents = {agent["id"]: agent for agent in now["agents"]}
        # The slow parts once a quarter second, as Reforged's own writer paces them.
        slow = self._slow == 0 or self._tick - self._slow >= 250
        self._agent(slot.AgentData, agents.get(me), me, slow)
        party = eden_state.asked("party")
        self._party(slot.AgentPartyData, party, now["me"]["player"])
        if slow:
            self._slow = self._tick
            slot.AgentData.TargetID = (eden_state.asked("player") or {}).get("target") or 0
            slot.AccountName = slot.AgentData.CharacterName
            self._progress(slot)
        for hero in party["heroes"] if party else ():
            if hero["owner"] == now["me"]["player"]:
                self._hero(hero, agents.get(hero["agent"]), me, party, slow)

    def _slot(self, entity, local):
        """This client's slot, taken if it has none; `None` when all are taken."""
        fallback = None
        for index, slot in enumerate(self._all.AccountData):
            key = slot.Key
            if slot.IsSlotActive and key.EntityType == entity and key.LocalIndex == local:
                if slot.AccountEmail == self._account:
                    if self._all.Keys[index].HWND == self._window:
                        return index
                    fallback = index if fallback is None else fallback
        if fallback is not None:
            slot = self._all.AccountData[fallback]
            # Another window of this account may be open; its slot is its own.
            if self._tick - slot.LastUpdated & 0xFFFFFFFF >= _EXPIRES and self._take(fallback):
                return self._own(fallback, entity, local)
        for index, slot in enumerate(self._all.AccountData):
            if not slot.IsSlotActive and self._all.Keys[index].HWND == 0 and self._take(index):
                return self._own(index, entity, local)
        if entity == _PLAYER:
            for index, slot in enumerate(self._all.AccountData):
                expired = self._tick - slot.LastUpdated & 0xFFFFFFFF >= _EXPIRES
                if slot.IsSlotActive and expired and self._take(index):
                    return self._own(index, entity, local)
        return None

    def _take(self, index):
        key = self._all.Keys[index]
        return eden_py4gw.reserve(ctypes.addressof(key) + type(key).HWND.offset, key.HWND, self._window)

    def _own(self, index, entity, local):
        slot = self._all.AccountData[index]
        ctypes.memset(ctypes.addressof(slot), 0, ctypes.sizeof(slot))
        slot.SlotNumber, slot.IsSlotActive, slot.LastUpdated = index, True, self._tick
        slot.IsAccount, slot.IsHero = entity == _PLAYER, entity == _HERO
        slot.AccountEmail = self._account
        slot.Key.HWND, slot.Key.EntityType, slot.Key.LocalIndex = self._window, entity, local
        self._all.Keys[index] = slot.Key
        self._slow = 0
        return index

    def _name(self, id):
        if not self._names.get(id):
            import eden_text

            self._names[id] = eden_text.text(eden_state.asked("name", id))
        return self._names[id]

    def _agent(self, out, agent, id, slow):
        if agent is None:
            return
        import PyMap

        out.AgentID, out.ZPlane, out.RotationAngle = id, agent["plane"], agent["facing"]
        out.Pos.x, out.Pos.y, out.Pos.z = agent["x"], agent["y"], agent["z"] or 0.0
        out.Velocity.x, out.Velocity.y = agent["vx"], agent["vy"]
        out.PlayerNumber = agent["model"] & 0xFFFF
        out.LoginNumber = agent["model"] & 0xFFFF if agent["model"] >> 28 == 3 else 0
        out.Level, out.EffectsMask = agent["level"], agent["status"]
        out.Profession[0], out.Profession[1] = agent["primary"], agent["secondary"]
        out.TypeMap = 0x8 if agent["status"] & 0x10 else 0
        out.ModelState, out.WeaponType = agent["state"] or (68, 0)
        out.WeaponAttackSpeed, out.AttackSpeedModifier = agent["attack"] or (0.0, 1.0)
        out.DaggerStatus = agent["combo"]
        out.Health.Current, out.Health.Max, out.Health.Regen = agent["hp"], agent["max_hp"], agent["regen"]
        energy, max_energy, regen = agent["energy"] or (0.0, 0, 0.0)
        out.Energy.Current, out.Energy.Max, out.Energy.Regen = energy, max_energy, regen
        out.Map.MapID, out.Map.Region = PyMap.get_map_id(), PyMap.get_region()
        out.Map.District, out.Map.Language = PyMap.get_district(), PyMap.get_language()
        out.Skillbar.CastingSkillID = agent["skill"]
        bar = eden_state.asked("bar", id)
        for index, slot in enumerate(bar["slots"] if bar else ()):
            skill = out.Skillbar.Skills[index]
            skill.Id, skill.Recharge, skill.Adrenaline = slot["skill"], slot["recharge"], slot["adrenaline"]
        self._buffs(out.Buffs.Buffs, eden_state.asked("effects", id))
        if slow:
            out.CharacterName = self._name(id)[:63]
            for id_, bought, level, *_ in (eden_state.asked("ranks", id) or {"attributes": []})["attributes"]:
                if id_ < len(out.Attributes.Attributes):
                    unit = out.Attributes.Attributes[id_]
                    unit.Id, unit.Value, unit.BaseValue = id_, level, bought

    def _buffs(self, out, given):
        rows = [(b["skill"], 0.0, 0.0, b["target"], 1) for b in given["buffs"]]
        rows += [
            (e["skill"], e["duration"], max(0.0, e["duration"] * 1000 - e["elapsed"]), 0, 2)
            for e in given["effects"]
        ]
        for index, unit in enumerate(out):
            if index >= len(rows) and unit.SkillId == 0:
                break
            row = rows[index] if index < len(rows) else (0, 0.0, 0.0, 0, 0)
            unit.SkillId, unit.Duration, unit.Remaining, unit.TargetAgentID, unit.Type = row

    def _party(self, out, party, player):
        if party is None:
            return
        at = next((i for i, p in enumerate(party["players"]) if p["player"] == player), 0)
        out.PartyID, out.PartyPosition, out.IsPartyLeader = party["id"], at, party["leader"]
        out.IsTicked = bool(party["players"] and party["players"][at]["flags"] & 2)

    def _hero(self, hero, agent, me, party, slow):
        index = self._slot(_HERO, hero["hero"])
        if index is None:
            return
        slot = self._all.AccountData[index]
        slot.LastUpdated = self._tick
        self._agent(slot.AgentData, agent, hero["agent"], slow)
        slot.AgentData.OwnerAgentID, slot.AgentData.HeroID = me, hero["hero"]
        slot.AgentData.LoginNumber = 0
        self._party(slot.AgentPartyData, party, hero["owner"])
        slot.AgentPartyData.IsPartyLeader = False

    def _progress(self, slot):
        import PyInventory
        from Py4GWCoreLib.native_src.context.WorldContext import WorldContext

        world, area = WorldContext.get_context(), eden_state.asked("area")

        def number(name):
            try:
                return getattr(world, name) or 0
            except NotOnEden:
                return 0

        for name, own in _FACTIONS.items():
            unit = getattr(slot.FactionData, name)
            unit.Current, unit.TotalEarned, unit.Max = (
                number(f"current_{own}"), number(f"total_earned_{own}"), number(f"max_{own}"),
            )
        slot.AgentData.Morale = number("morale")
        slot.ExperienceData.Level, slot.ExperienceData.Experience = number("level"), number("experience")
        slot.ExperienceData.CurrentSkillPoints = number("current_skill_points")
        slot.ExperienceData.TotalEarnedSkillPoints = number("total_earned_skill_points")
        for name, given in _MISSIONS.items():
            _fill(getattr(slot.MissionData, name), area[given] if area else ())
        _fill(slot.UnlockedSkills.Skills, world.unlocked_character_skills or ())
        slot.QuestLog.ActiveQuestID = world.active_quest_id
        quests = (eden_state.asked("quests") or {"quests": []})["quests"]
        for index, unit in enumerate(slot.QuestLog.Quests):
            quest = quests[index] if index < len(quests) else None
            unit.QuestID = quest["id"] if quest else 0
            unit.IsCompleted = bool(quest and quest["state"] & 2)
            unit.MarkerX, unit.MarkerY = quest["marker"] or (0.0, 0.0) if quest else (0.0, 0.0)
        characters = eden_state.asked("characters") or []
        for index, unit in enumerate(slot.AvailableCharacters.Characters):
            if index >= len(characters):
                ctypes.memset(ctypes.addressof(unit), 0, ctypes.sizeof(unit))
                continue
            given = characters[index]
            unit.Name = "".join(map(chr, given["name"]))
            unit.Level, unit.IsPvP, unit.MapID = given["level"], given["pvp"], given["map"]
            unit.Professions[0], unit.Professions[1] = given["primary"], given["secondary"]
            unit.CampaignID = given["campaign"]
        titles = {t[0]: t[2] for t in (eden_state.asked("player") or {"titles": []})["titles"]}
        for index, unit in enumerate(slot.TitlesData.Titles):
            unit.TitleID, unit.CurrentPoints = index, titles.get(index, 0)
        for id, name in _BAGS.items():
            bag, out = PyInventory.get_bag(id), getattr(slot.InventoryBags, name)
            items = {item["slot"]: item for item in bag["items"]}
            out.BagID, out.Size = id, bag["items_count"]
            for index, unit in enumerate(out.Slots):
                item = items.get(index, {"model_id": 0, "quantity": 0})
                unit.BagID, unit.Slot = id, index
                unit.ModelID, unit.Quantity = item["model_id"], item["quantity"]
