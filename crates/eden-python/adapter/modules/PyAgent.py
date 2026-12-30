"""Agents, their names and what the player does to them."""

import eden_state
import eden_text


def _agent(agent_id):
    now = eden_state.now
    return next((a for a in now["agents"] if a["id"] == agent_id), None) if now else None


def _party():
    return eden_state.asked("party") or {"players": [], "heroes": []}


def get_agent_enc_name(agent_id):
    return eden_text.raw(eden_state.asked("name", int(agent_id)))


def get_controlled_character_id():
    now = eden_state.now
    return now["me"]["agent"] if now and now["me"] else 0


def get_observing_id():
    return get_controlled_character_id() if not is_observing() else 0


def get_target_id():
    return (eden_state.asked("player") or {}).get("target") or 0


def is_observing():
    now = eden_state.now
    return bool(now and now["map"]["observing"])


def get_amount_of_players_in_instance():
    now = eden_state.now
    return sum(a["model"] >> 28 == 3 for a in now["agents"]) if now else 0


def get_agent_id_by_login_number(login_number):
    now = eden_state.now
    for agent in now["agents"] if now else ():
        if agent["kind"] == "living" and agent["model"] >> 28 == 3 and agent["model"] & 0xFFFF == login_number:
            return agent["id"]
    return 0


def get_player_name_by_login_number(login_number):
    return eden_text.text(eden_state.asked("name", get_agent_id_by_login_number(login_number)))


def get_hero_agent_id(hero_index):
    """0 is the player, 1 the first hero of the party."""
    heroes = _party()["heroes"]
    if hero_index == 0:
        return get_controlled_character_id()
    return heroes[hero_index - 1]["agent"] if 0 < hero_index <= len(heroes) else 0


def get_agent_is_targettable(agent_id):
    return _agent(agent_id) is not None


def change_target(agent_id):
    if _agent(agent_id) is None:
        return False
    eden_state.order("target", int(agent_id))
    return True


def move(x, y, zplane=0):
    from Py4GWCoreLib.native_src.methods.PlayerMethods import PlayerMethods

    PlayerMethods.Move(x, y, zplane)
    return True


def interact_agent(agent_id, call_target=False):
    if not agent_id:
        return False
    eden_state.order("interact", int(agent_id), int(bool(call_target)))
    return True


def call_target(agent_id):
    return interact_agent(agent_id, True)


def send_dialog(dialog_id):
    from PyDialog import _answer

    return _answer(dialog_id)
