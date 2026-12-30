"""What agents do, as it happens: the messages the DLL records, by its rules
(`src/listeners/agent_events_listener.cpp`)."""

import collections
import struct
import types

import eden_state

PyEventType = types.SimpleNamespace(
    SKILL_ACTIVATED=1,
    ATTACK_SKILL_ACTIVATED=2,
    SKILL_STOPPED=3,
    SKILL_FINISHED=4,
    ATTACK_SKILL_FINISHED=5,
    INTERRUPTED=6,
    INSTANT_SKILL_ACTIVATED=7,
    ATTACK_SKILL_STOPPED=8,
    ATTACK_STARTED=13,
    ATTACK_STOPPED=14,
    MELEE_ATTACK_FINISHED=15,
    DISABLED=16,
    KNOCKED_DOWN=17,
    CASTTIME=18,
    DAMAGE=30,
    CRITICAL=31,
    ARMOR_IGNORING=32,
    HEALING=33,
    CURRENT_HEALTH=34,
    CURRENT_ENERGY=35,
    HEALTH_REGEN_CHANGE=36,
    ENERGY_REGEN_CHANGE=37,
    REACHED_MAXHP=38,
    EFFECT_APPLIED=40,
    EFFECT_REMOVED=41,
    EFFECT_ON_TARGET=42,
    EFFECT_RENEWED=43,
    ENERGY_GAINED=50,
    ENERGY_SPENT=51,
    SKILL_DAMAGE=60,
    SKILL_ACTIVATE_PACKET=70,
    SKILL_RECHARGE=80,
    SKILL_RECHARGED=81,
)
_T = PyEventType
_CAPACITY = 1000

# Whole numbers without another agent, by the game's number for them.
_ALONE = {
    60: _T.SKILL_ACTIVATED, 50: _T.ATTACK_SKILL_ACTIVATED, 59: _T.SKILL_STOPPED, 58: _T.SKILL_FINISHED,
    46: _T.ATTACK_SKILL_FINISHED, 35: _T.INTERRUPTED, 48: _T.INSTANT_SKILL_ACTIVATED,
    49: _T.ATTACK_SKILL_STOPPED, 3: _T.ATTACK_STOPPED, 1: _T.MELEE_ATTACK_FINISHED, 8: _T.DISABLED,
    6: _T.EFFECT_APPLIED, 7: _T.EFFECT_REMOVED, 10: _T.SKILL_DAMAGE,
    32: _T.REACHED_MAXHP,
}  # fmt: skip
# With the agent it is done to.
_AT = {60: _T.SKILL_ACTIVATED, 50: _T.ATTACK_SKILL_ACTIVATED, 4: _T.ATTACK_STARTED}
_FLOATS = {
    63: _T.KNOCKED_DOWN, 61: _T.CASTTIME, 62: _T.ENERGY_SPENT, 33: _T.CURRENT_ENERGY,
    34: _T.CURRENT_HEALTH, 43: _T.ENERGY_REGEN_CHANGE, 44: _T.HEALTH_REGEN_CHANGE,
}  # fmt: skip
_HITS = {16: _T.DAMAGE, 17: _T.CRITICAL}
_SKILLS = {"s": _T.SKILL_ACTIVATE_PACKET, "r": _T.SKILL_RECHARGE, "d": _T.SKILL_RECHARGED}


class PyRawAgentEvent:
    def __init__(self, timestamp=0, event_type=0, agent_id=0, value=0, target_id=0, float_value=0.0):
        self.timestamp, self.event_type, self.agent_id = timestamp, event_type, agent_id
        self.value, self.target_id, self.float_value = value, target_id, float_value
        self.agent_max_hp = self.agent_max_energy = self.target_max_hp = self.target_max_energy = 0

    def as_tuple(self):
        return (self.timestamp, self.event_type, self.agent_id, self.value, self.target_id, self.float_value)

    def __repr__(self):
        return f"PyRawAgentEvent{self.as_tuple()}"


_events = collections.deque(maxlen=_CAPACITY)
_on = False


def _read(feed, id, agent, other, value):
    """The event's type, agent, value, other agent and float; `None` for one
    the DLL leaves out."""
    if feed in _SKILLS:
        if feed == "s" and not id:
            return None
        return _SKILLS[feed], agent, id, 0, float(value)
    if feed == "f":
        amount = struct.unpack("<f", value.to_bytes(4, "little"))[0]
        if other:
            if id == 55:
                return (_T.HEALING if amount > 0 else _T.ARMOR_IGNORING), agent, 0, other, amount
            return (_HITS[id], agent, 0, other, amount) if id in _HITS else None
        return (_FLOATS[id], agent, 0, 0, amount) if id in _FLOATS else None
    if other:
        # An effect names who casts it first; the others who is hit.
        if id == 20:
            return _T.EFFECT_ON_TARGET, other, value, agent, 0.0
        return (_AT[id], agent, 0 if id == 4 else value, other, 0.0) if id in _AT else None
    if id == 52:
        return _T.ENERGY_GAINED, agent, 0, 0, float(value)
    return (_ALONE[id], agent, value, 0, 0.0) if id in _ALONE else None


def _take(given):
    import PySystem

    now = PySystem.get_tick_count64()
    for row in given:
        event = _read(*row)
        if event is not None:
            kind, agent, value, other, amount = event
            _events.append(PyRawAgentEvent(now, kind, agent, value, other, amount))


def enable():
    global _on
    _on = True
    eden_state.order("events", 1)


def disable():
    global _on
    _on = False
    _events.clear()
    eden_state.order("events", 0)


def is_enabled():
    return _on


def get_and_clear_events():
    # On from the start in the DLL; here from the first reader.
    if not _on:
        enable()
    out = list(_events)
    _events.clear()
    return out


def peek_events():
    return list(_events)


def get_event_count():
    return len(_events)


def get_capacity():
    return _CAPACITY
