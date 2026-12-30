# Runs after Reforged's AgentContext.py, in the same module.
import math as _math

import eden_state as _eden
import records as _records
from placeholders import NotOnEden as _NotOnEden
from Py4GWCoreLib.native_src.internals.types import GamePos as _GamePos
from Py4GWCoreLib.native_src.internals.types import Vec2f as _Vec2f

# `type`, as the game writes it.
_TYPES = {"living": 0xDB, "gadget": 0x200, "item": 0x400}
_DEAD = 0x10
# The bits of an NPC's class.
_MINION, _SPIRIT = 0x100, 0x4000


def _asked(id):
    return _eden.asked("agent", id) or {}


def _more(id):
    """What few scripts read, asked for only then."""
    def hand(slot, part):
        return _records.Lazy(lambda: (_asked(id).get("hands") or ((0, 0), (0, 0)))[slot][part])

    # Not drawn: at rest.
    def animation(part):
        return _records.Lazy(lambda: (_asked(id).get("animation") or (0, 0, 1.0))[part])

    return {
        "weapon_item_id": hand(0, 0), "weapon_item_type": hand(0, 1),
        "offhand_item_id": hand(1, 0), "offhand_item_type": hand(1, 1),
        "animation_code": animation(0), "animation_id": animation(1), "animation_speed": animation(2),
    }


def _tags(agent):
    return TagInfoStruct(
        guild_id=_asked(agent["id"]).get("guild", 0), level=agent["level"],
        primary=agent["primary"], secondary=agent["secondary"],
    )


def _owner(id):
    """0 for one that nobody made. The server does not tell whose a minion or a
    spirit is: that is refused."""
    party = _eden.asked("party") or {"players": [], "heroes": []}
    for member in party["players"] + party["heroes"]:
        pet = _eden.asked("pet", member["agent"]) if member["agent"] else None
        if pet and pet["agent"] == id:
            return member["agent"]
    if (_asked(id).get("npc") or (0, 0))[1] & (_MINION | _SPIRIT):
        raise _NotOnEden("AgentLivingStruct.owner of a minion or a spirit")
    return 0


def _record(agent):
    kind = agent["kind"]
    values = {
        "agent_id": agent["id"],
        # In frames, as in the game.
        "timer": _eden.frame - _eden.since.get(agent["id"], _eden.frame),
        "type": _TYPES[kind],
        "pos": _GamePos(agent["x"], agent["y"], agent["plane"]),
        "velocity": _Vec2f(agent["vx"], agent["vy"]),
        "rotation_angle": agent["facing"],
        "rotation_cos": _math.cos(agent["facing"]),
        "rotation_sin": _math.sin(agent["facing"]),
    }
    # 0 until the ground under it is known, as in the game.
    values["z"] = agent["z"] or 0.0
    # Three boxes, the same in the game nearly always. 0 while it is not drawn.
    width, height = agent["size"] or (0.0, 0.0)
    for box in "123":
        values[f"width{box}"], values[f"height{box}"] = width, height
    if kind == "item":
        return AgentItemStruct(**values, item_id=agent["model"])
    if kind == "gadget":
        return AgentGadgetStruct(**values)
    player = agent["model"] >> 28 == 3
    dead = bool(agent["status"] & _DEAD)
    values |= {
        "player_number": agent["model"] & 0xFFFF,
        "agent_model_type": agent["model"] >> 16 & 0xF000,
        "login_number": agent["model"] & 0xFFFF if player else 0,
        "level": agent["level"],
        "team_id": agent["team"],
        "hp": agent["hp"],
        "max_hp": agent["max_hp"],
        "effects": agent["status"],
        "is_moving": agent["moving"],
        "is_dead_by_type_map": dead,
        "hp_pips": agent["regen"],
        "skill": agent["skill"],
        "primary": agent["primary"],
        "secondary": agent["secondary"],
    }
    # The game tells the energy of few agents; of the others it is 0 there too.
    energy, max_energy, regen = agent["energy"] or (0.0, 0, 0.0)
    values |= {"energy": energy, "max_energy": max_energy, "energy_regen": regen}
    # Not drawn: standing, and what it holds is not known.
    state, weapon = agent["state"] or (68, 0)
    every, modifier = agent["attack"] or (0.0, 1.0)
    values |= {
        "model_state": state,
        "weapon_type": weapon,
        "dagger_status": agent["combo"],
        "weapon_attack_speed": every,
        "attack_speed_modifier": modifier,
    }
    values |= _more(agent["id"])
    values["tags"] = _records.Lazy(lambda: _tags(agent))
    values["owner"] = _records.Lazy(lambda: _owner(agent["id"]))
    # The bits Eden knows: dead, boss, spirit, the party's and a player's.
    values["type_map"] = (
        (0x8 if dead else 0) | (0x400 if agent["boss"] else 0) | (0x40000 if agent["allegiance"] in (4, 5) else 0) | (0x400000 if player else 0)
    )
    # Not known until the player's own team is.
    if agent["allegiance"] is not None:
        values["allegiance"] = agent["allegiance"]
    return AgentLivingStruct(**values)


AgentStruct.GetAsAgentLiving = lambda self: self if isinstance(self, AgentLivingStruct) else None
AgentStruct.GetAsAgentItem = lambda self: self if isinstance(self, AgentItemStruct) else None
AgentStruct.GetAsAgentGadget = lambda self: self if isinstance(self, AgentGadgetStruct) else None

eden_agents = _eden.per_frame(lambda now: {a["id"]: _record(a) for a in now["agents"]})


def _lists(agents):
    out = {name: [] for name in (
        "all ally neutral enemy spirit_pet minion npc_minipet living item gadget dead_ally dead_enemy"
    ).split()}
    sides = {1: "ally", 2: "neutral", 3: "enemy", 4: "spirit_pet", 5: "minion", 6: "npc_minipet"}
    for id, agent in agents.items():
        out["all"].append(id)
        if agent.is_gadget_type:
            out["gadget"].append(id)
        elif agent.is_item_type:
            out["item"].append(id)
        else:
            out["living"].append(id)
            side = sides.get(agent._eden.get("allegiance"))
            if side is not None:
                out[side].append(id)
                if side in ("ally", "enemy") and agent.is_dead:
                    out[f"dead_{side}"].append(id)
    return out


# The agent ids by group, as the DLL's shared memory sorts them.
eden_lists = _eden.per_frame(lambda now: _lists(eden_agents()))


def _context(now):
    context = AgentArrayStruct()
    context._allegiance_cache = eden_lists()
    context._agent_by_id = eden_agents()
    context._ensure_cache_up_to_date = lambda: None
    return context


_records.serve(AgentArray, _eden.per_frame(_context))
AgentArray.GetAgentByID = staticmethod(lambda agent_id: (eden_agents() or {}).get(agent_id))
AgentArray.reset_cache = AgentArray._update_cache = staticmethod(lambda: None)
