"""The quest log."""

import eden_state
import eden_text

_COMPLETED, _MISSION, _PRIMARY, _AREA = 2, 0x10, 0x20, 0x40
_FIELDS = ("name", "description", "objectives", "location", "npc")
_ids = {}


def _log():
    return eden_state.asked("quests") or {"active": 0, "quests": []}


def _quest(quest_id):
    return next((quest for quest in _log()["quests"] if quest["id"] == quest_id), None)


class QuestData:
    quest_id = log_state = map_from = map_to = h0024 = 0
    marker_x = marker_y = 0.0
    location = name = npc = description = objectives = ""
    is_completed = is_current_mission_quest = is_area_primary = is_primary = False


def _data(quest):
    data = QuestData()
    state = quest["state"]
    data.quest_id, data.log_state = quest["id"], state
    data.map_from, data.map_to = quest["from"], quest["to"]
    # A quest with no marker has endless numbers.
    data.marker_x, data.marker_y = quest["marker"] or (float("inf"), float("inf"))
    data.is_completed, data.is_primary = bool(state & _COMPLETED), bool(state & _PRIMARY)
    data.is_current_mission_quest, data.is_area_primary = bool(state & _MISSION), bool(state & _AREA)
    return data


def set_active_quest_id(quest_id):
    if _quest(quest_id) is None:
        return False
    eden_state.order("quest", int(quest_id))
    return True


def get_active_quest_id():
    return _log()["active"] or 0


def abandon_quest_id(quest_id):
    if _quest(quest_id) is None:
        return False
    eden_state.order("abandon_quest", int(quest_id))
    return True


def request_quest_info(quest_id, update_markers=False):
    if _quest(quest_id) is None:
        return False
    eden_state.order("quest_text", int(quest_id))
    return True


def is_quest_completed(quest_id):
    quest = _quest(quest_id)
    return bool(quest and quest["state"] & _COMPLETED)


def is_quest_primary(quest_id):
    quest = _quest(quest_id)
    return bool(quest and quest["state"] & _PRIMARY)


def is_mission_map_quest_available():
    return False


def get_quest_log_ids():
    return [quest["id"] for quest in _log()["quests"]]


def _text(field):
    texts = eden_text.Requests(lambda id: (_quest(id) or {}).get(field))
    names = globals()
    names[f"request_quest_{field}"] = texts.request
    names[f"is_quest_{field}_ready"] = texts.ready
    names[f"get_quest_{field}"] = texts.get


for _field in _FIELDS:
    _text(_field)


class PyQuest:
    @staticmethod
    def get_quest_data(quest_id):
        quest = _quest(quest_id)
        return _data(quest) if quest else QuestData()

    @staticmethod
    def get_quest_log():
        return [_data(quest) for quest in _log()["quests"]]


for _name in (
    "set_active_quest_id get_active_quest_id abandon_quest_id request_quest_info is_quest_completed "
    "is_quest_primary is_mission_map_quest_available get_quest_log_ids"
).split() + [name for f in _FIELDS for name in (f"request_quest_{f}", f"is_quest_{f}_ready", f"get_quest_{f}")]:
    setattr(PyQuest, _name, staticmethod(globals()[_name]))
