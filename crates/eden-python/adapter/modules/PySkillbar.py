"""The skill bars, and using what is on them."""

import eden_state
from PySkill import SkillID

_EMPTY = {"skill": 0, "copy": 0, "adrenaline": 0, "recharge": 0, "queued": False}


def _bar(agent_id):
    return eden_state.asked("bar", int(agent_id)) if agent_id else None


def _own():
    import PyAgent

    return PyAgent.get_controlled_character_id()


def _hero(hero_index):
    import PyAgent

    return PyAgent.get_hero_agent_id(hero_index)


def _party():
    return (eden_state.asked("party") or {"heroes": []})["heroes"]


class SkillbarSkill:
    def __init__(self, slot=_EMPTY):
        self.id = SkillID(slot["skill"])
        self.adrenaline_a = self.adrenaline_b = slot["adrenaline"]
        # When it is ready, on the clock `get_recharge` counts by.
        self.recharge = eden_state.now["tick"] + slot["recharge"] if slot["recharge"] else 0
        self.get_recharge = slot["recharge"]
        self.event = 0


def get_hovered_skill_id():
    return eden_state.asked("hovered_skill") or 0


class Skillbar:
    def GetHoveredSkill(self):
        return get_hovered_skill_id()

    def __init__(self):
        self.GetContext()

    def GetContext(self):
        agent = _own()
        bar = _bar(agent)
        self.agent_id = agent if bar else 0
        self.disabled = bar["disabled"] if bar else 0
        self.casting = int(any(slot["queued"] for slot in bar["slots"])) if bar else 0
        self.skills = [SkillbarSkill(slot) for slot in bar["slots"]] if bar else [SkillbarSkill() for _ in range(8)]

    def GetSkill(self, slot):
        _check(slot)
        return self.skills[slot - 1]

    def GetHeroSkillbar(self, hero_index):
        bar = _bar(_hero(hero_index))
        return [SkillbarSkill(slot) for slot in bar["slots"]] if bar else []

    def UseSkill(self, slot, target=0):
        _check(slot)
        return use_skill(slot - 1, target)

    def UseSkillTargetless(self, slot):
        _check(slot)
        return use_skill(slot - 1, 0)

    def HeroUseSkill(self, target_agent_id, skill_number, hero_idx):
        return hero_use_skill(target_agent_id, skill_number, hero_idx)

    def ChangeHeroSecondary(self, hero_index, profession):
        return change_second_profession(profession, hero_index)

    def LoadSkillTemplate(self, skill_template):
        return load_skill_template(skill_template)

    def LoadHeroSkillTemplate(self, hero_index, skill_template):
        return load_skill_template(skill_template, hero_index)


def _check(slot):
    if not 1 <= slot <= 8:
        raise IndexError(f"Skill slot out of range (must be between 1 and 8) Given: {slot}")


def get_skill_slot(skill_id):
    """0 for the first slot; -1 when the bar does not have it."""
    bar = _bar(_own())
    return next((i for i, s in enumerate(bar["slots"]) if s["skill"] == skill_id), -1) if bar else -1


def use_skill(slot, target=0):
    eden_state.order("skill", int(slot), int(target))
    return True


def point_blank_use_skill(slot):
    return use_skill(slot, 0)


def use_skill_by_id(skill_id, target=0):
    slot = get_skill_slot(skill_id)
    return slot >= 0 and use_skill(slot, target)


def hero_use_skill(target_agent_id, skill_number, hero_index):
    """The hero uses it as soon as it can. `skill_number` and `hero_index`
    count from 1."""
    hero = _hero(hero_index) if hero_index > 0 else 0
    bar = _bar(hero)
    if bar is None or not 1 <= skill_number <= 8:
        return False
    slot = bar["slots"][skill_number - 1]
    if not slot["skill"]:
        return False
    if not target_agent_id:
        import PyAgent

        target_agent_id = PyAgent.get_target_id()
    eden_state.order("hero_skill", hero, slot["skill"], slot["copy"], int(target_agent_id))
    return True


def change_second_profession(profession, hero_index=0):
    agent = _hero(hero_index)
    if not agent:
        return False
    eden_state.order("profession", agent, int(profession))
    return True


def load_skillbar(skill_ids, hero_index=0):
    agent = _hero(hero_index)
    if not agent or len(skill_ids) > 8:
        return False
    eden_state.order("load_bar", agent, ",".join(str(int(id)) for id in skill_ids))
    return True


def set_attributes(attribute_ids, attribute_values, hero_index=0):
    agent = _hero(hero_index)
    if not agent or len(attribute_ids) != len(attribute_values) or len(attribute_ids) > 16:
        return False
    eden_state.order(
        "attributes",
        agent,
        ",".join(str(int(id)) for id in attribute_ids),
        ",".join(str(int(value)) for value in attribute_values),
    )
    return True


_LETTERS = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"


def decode_skill_template(template):
    """The game's own code for a build: six bits a letter, lowest first."""
    try:
        bits = [_LETTERS.index(letter) >> bit & 1 for letter in template.strip() for bit in range(6)]
    except ValueError:
        return {}
    at = 0

    def take(count):
        nonlocal at
        if at + count > len(bits):
            raise ValueError
        value = sum(bit << i for i, bit in enumerate(bits[at : at + count]))
        at += count
        return value

    try:
        kind = take(4)
        # A newer code starts with its kind, 14, before the version.
        if (take(4) if kind == 14 else kind) != 0:
            return {}
        wide = take(2) * 2 + 4
        primary, secondary = take(wide), take(wide)
        count = take(4)
        wide = take(4) + 4
        attributes = [(take(wide), take(4)) for _ in range(count)]
        wide = take(4) + 8
        skills = [take(wide) for _ in range(8)]
    except ValueError:
        return {}
    if not 0 < primary <= 10 or secondary > 10:
        return {}
    return {
        "profession": primary,
        "secondary_profession": secondary,
        "skills": skills,
        "attributes": [{"id": id, "level": level} for id, level in attributes],
    }


def _professions(agent_id):
    now = eden_state.now
    own = next((a for a in now["agents"] if a["id"] == agent_id), None) if now else None
    if own and own["primary"]:
        return own["primary"], own["secondary"]
    hero = next((h for h in _party() if h["agent"] == agent_id), None)
    return tuple(hero["professions"]) if hero else (0, 0)


def load_skill_template(template, hero_index=0):
    build = decode_skill_template(template)
    agent = _hero(hero_index)
    now = eden_state.now
    if not build or not agent or not now["map"]["outpost"]:
        return False
    primary, secondary = _professions(agent)
    # A build of another primary profession is refused.
    if primary != build["profession"]:
        return False
    if build["secondary_profession"] not in (0, secondary):
        change_second_profession(build["secondary_profession"], hero_index)
    load_skillbar(build["skills"], hero_index)
    attributes = build["attributes"]
    return set_attributes([a["id"] for a in attributes], [a["level"] for a in attributes], hero_index)
