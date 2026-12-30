"""What is on an agent and what it maintains, from Eden's own lists."""

import eden_state


class EffectType:
    skill_id = attribute_level = effect_id = agent_id = timestamp = time_elapsed = time_remaining = 0
    duration = 0.0


class BuffType:
    skill_id = buff_id = target_agent_id = 0


def _of(agent_id):
    return eden_state.asked("effects", int(agent_id)) or {"effects": [], "buffs": []}


def get_effects(agent_id):
    out = []
    now = eden_state.now
    for given in _of(agent_id)["effects"]:
        effect = EffectType()
        effect.skill_id, effect.attribute_level = given["skill"], given["level"]
        effect.effect_id, effect.agent_id = given["id"], given["source"]
        effect.duration, effect.time_elapsed = given["duration"], given["elapsed"]
        # Without a duration the DLL's number wraps around; Reforged reads 0.
        effect.time_remaining = max(0, int(given["duration"] * 1000) - given["elapsed"])
        effect.timestamp = max(0, now["tick"] - given["elapsed"])
        out.append(effect)
    return out


def get_buffs(agent_id):
    out = []
    for given in _of(agent_id)["buffs"]:
        buff = BuffType()
        buff.skill_id, buff.buff_id, buff.target_agent_id = given["skill"], given["id"], given["target"]
        out.append(buff)
    return out


def effect_count(agent_id):
    return len(_of(agent_id)["effects"])


def buff_count(agent_id):
    return len(_of(agent_id)["buffs"])


def effect_exists(agent_id, skill_id):
    return any(effect["skill"] == skill_id for effect in _of(agent_id)["effects"])


def buff_exists(agent_id, skill_id):
    return any(buff["skill"] == skill_id for buff in _of(agent_id)["buffs"])


def drop_buff(buff_id):
    eden_state.order("drop_buff", int(buff_id))
    return True


def get_alcohol_level():
    return (eden_state.asked("alcohol") or (0, 0))[0]


def get_alcohol_time_remaining():
    """In milliseconds."""
    return (eden_state.asked("alcohol") or (0, 0))[1] * 1000


def get_drunk_af(intensity, tint):
    """The picture only."""
    if eden_state.now is not None:
        eden_state.order("drunk", min(max(int(intensity), 0), 5), int(tint))


class PyEffects:
    GetAlcoholLevel = staticmethod(get_alcohol_level)
    GetAlcoholTimeRemaining = staticmethod(get_alcohol_time_remaining)

    @staticmethod
    def ApplyDrunkEffect(intensity=0, tint=0):
        get_drunk_af(intensity, tint)

    def __init__(self, agent_id):
        self._agent = agent_id

    def GetEffects(self):
        return get_effects(self._agent)

    def GetBuffs(self):
        return get_buffs(self._agent)

    def GetEffectCount(self):
        return effect_count(self._agent)

    def GetBuffCount(self):
        return buff_count(self._agent)

    def EffectExists(self, skill_id):
        return effect_exists(self._agent, skill_id)

    def BuffExists(self, skill_id):
        return buff_exists(self._agent, skill_id)

    def DropBuff(self, skill_id):
        for buff in _of(self._agent)["buffs"]:
            if buff["skill"] == skill_id:
                drop_buff(buff["id"])
