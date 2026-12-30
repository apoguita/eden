"""The map: where the player is, travelling, and asking the ground."""

import eden_state

# The game's regions; -2 is international.
_INTERNATIONAL = -2


def _map():
    return eden_state.now["map"] if eden_state.now else None


def travel(map_id, region=_INTERNATIONAL, district_number=0, language=0):
    if _map() is None:
        return False
    eden_state.order("travel", int(map_id), int(region), int(district_number), int(language))
    return True


def enter_challenge():
    if _map() is None:
        return False
    eden_state.order("enter_mission")
    return True


def skip_cinematic():
    if not get_is_in_cinematic():
        return False
    eden_state.order("skip_cinematic")
    return True


def get_is_map_loaded():
    return _map() is not None


def get_map_id():
    given = _map()
    return given["id"] if given else 0


def get_is_observing():
    given = _map()
    return bool(given and given["observing"])


def get_instance_time():
    given = _map()
    return given["uptime"] if given else 0


def get_instance_type():
    given = _map()
    return 2 if given is None else 0 if given["outpost"] else 1


def get_is_in_cinematic():
    given = _map()
    return bool(given and given["cinematic"])


def _area():
    return (eden_state.asked("area") if eden_state.now else None) or {"here": None, "foes": [0, 0], "unlocked": []}


def get_foes_killed():
    return _area()["foes"][0]


def get_foes_to_kill():
    return _area()["foes"][1]


def get_region():
    return (_area()["here"] or {"region": 0})["region"]


def get_language():
    return (_area()["here"] or {"language": 0})["language"]


def get_district():
    return (_area()["here"] or {"district": 0})["district"]


def get_is_map_unlocked(map_id):
    words = _area()["unlocked"]
    return map_id // 32 < len(words) and bool(words[map_id // 32] >> map_id % 32 & 1)


def cancel_enter_challenge():
    if _map() is None:
        return False
    eden_state.order("cancel_enter")
    return True


# The DLL's districts from 1: region and language.
_DISTRICTS = ((-2, 0), (0, 0), (2, 0), (2, 2), (2, 3), (2, 4), (2, 5), (2, 9), (2, 10), (1, 0), (3, 0), (4, 0))


def _district(district):
    return _DISTRICTS[district - 1] if 1 <= district <= len(_DISTRICTS) else (get_region(), get_language())


def region_from_district(district):
    return _district(district)[0]


def language_from_district(district):
    return _district(district)[1]


def travel_to_district(map_id, district=0, district_number=0):
    region, language = _district(district)
    return travel(map_id, region, district_number, language)


def RayCast(start, unit_dir):
    hit = eden_state.ask("ray", *map(float, (*start, *unit_dir)))
    return (True, *hit) if hit else (False, 0.0, 0.0, 0.0, 0)


def RayCastTerrain(start, end):
    part = eden_state.ask("ground_ray", *map(float, start), *(float(b) - float(a) for a, b in zip(start, end)))
    return (part is not None, part if part is not None else 1.0)
