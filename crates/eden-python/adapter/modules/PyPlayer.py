"""The player's own numbers and actions."""

from enum import IntEnum

import eden_state
import eden_text
import PyAgent as _agent
import PyChat as _chat
import PySystem

_chat_lines = None


class PlayerStatus(IntEnum):
    Offline = 0
    Online = 1
    DND = 2
    Away = 3


# The DLL's fields and the names of the same in the game's own record.
_STATS = (
    "morale experience level current_kurzick total_earned_kurzick max_kurzick current_luxon "
    "total_earned_luxon max_luxon current_imperial total_earned_imperial max_imperial current_balth "
    "total_earned_balth max_balth current_skill_points total_earned_skill_points"
).split()


class PyPlayer:
    def __init__(self):
        self.GetContext()

    def GetContext(self):
        from Py4GWCoreLib.native_src.context.WorldContext import WorldContext

        self.id = self.agent = _agent.get_controlled_character_id()
        self.target_id = _agent.get_target_id()
        self.mouse_over_id = 0
        self.observing_id = _agent.get_observing_id()
        world = WorldContext.get_context()
        for name in _STATS:
            value = 0
            if world is not None:
                try:
                    value = getattr(world, name) or 0
                except NotImplementedError:
                    pass
            setattr(self, name, value)

    @property
    def account_name(self):
        units = eden_state.asked("account_name")
        return bytes(eden_text.raw(units)).decode("utf-16-le", "replace").rstrip("\0")

    @property
    def account_email(self):
        return PySystem.get_account_email()

    def GetPlayerStatus(self):
        return eden_state.asked("status") or 0

    def SetPlayerStatus(self, status):
        if eden_state.now is None or status not in list(PlayerStatus):
            return False
        eden_state.order("status", int(status))
        return True

    def Istyping(self):
        return bool(eden_state.asked("typing"))

    def RequestChatHistory(self):
        """The lines the chat shows now, decoded."""
        global _chat_lines
        _chat_lines = eden_state.asked("chat")

    def IsChatHistoryReady(self):
        """Once every line's text is known, which takes some frames."""
        global _chat_lines
        if _chat_lines is None or None in _chat_lines:
            _chat_lines = eden_state.asked("chat")
        return _chat_lines is not None and None not in _chat_lines

    def GetChatHistory(self):
        return [line for line in _chat_lines or () if line]

    def SendDialog(self, dialog_id):
        _agent.send_dialog(dialog_id)

    def ChangeTarget(self, target_id):
        return _agent.change_target(target_id)

    def InteractAgent(self, agent_id, call_target):
        return _agent.interact_agent(agent_id, call_target)

    def CallTarget(self, agent_id):
        return _agent.call_target(agent_id)

    def IsAgentIDValid(self, agent_id):
        return _agent.get_agent_is_targettable(agent_id)

    def SendChatCommand(self, msg):
        _chat.send_chat("/", msg)

    def SendChat(self, channel, msg):
        _chat.send_chat(channel, msg)

    def SendWhisper(self, name, msg):
        _chat.send_chat_by_name(name, msg)

    def SendFakeChat(self, channel, message):
        _chat.send_fake_chat(channel, message)

    def SendFakeChatColored(self, channel, message, r, g, b):
        _chat.send_fake_chat_colored(channel, message, r, g, b)


def set_active_title(title_id):
    eden_state.order("title", int(title_id))
    return True


def remove_active_title():
    eden_state.order("no_title")
    return True


def get_title_ids():
    return [title[0] for title in (eden_state.asked("player") or {"titles": []})["titles"]]


def get_player_agent_id(player_id):
    return _agent.get_agent_id_by_login_number(player_id)


def get_amount_of_players_in_instance():
    return _agent.get_amount_of_players_in_instance()


def get_player_number():
    now = eden_state.now
    return now["me"]["player"] if now and now["me"] else 0


def get_player_name(player_id=0):
    return _agent.get_player_name_by_login_number(player_id or get_player_number())


def change_second_profession(profession, hero_index=0):
    import PySkillbar

    return PySkillbar.change_second_profession(profession, hero_index)
