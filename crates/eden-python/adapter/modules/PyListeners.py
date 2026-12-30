"""The DLL's switches for small helps in the game. Eden has options of its own
for the same, and a switch here is that option."""

import eden_state

# One name of the DLL's to Eden's option; two have more than one.
_ONE = (
    "signet_of_capture_limit faction_warning cinematic_skip auto_return_on_defeat disable_gold_confirmation "
    "auto_cancel_ua faction_donate_skip_name keep_current_quest"
).split()
_PARTS = {
    "skill_list_filter": ["hide_known_skills", "hide_nonelites_on_capture"],
    "auto_open_locked_chest": ["auto_open_use_key", "auto_open_use_lockpick"],
}
# What a script wants of the parts, from Eden's options at the first use.
_wanted: dict = {}


def _get(option):
    return eden_state.asked("listener", option) or 0


def _set(option, value):
    if eden_state.now is not None:
        eden_state.order("listener", option, int(value))


def _part(option):
    return _wanted.setdefault(option, bool(_get(option)))


def _set_part(name, option, value):
    on = is_enabled(name)
    _wanted[option] = bool(value)
    if on:
        _set(option, value)


def list():
    return ["merchant", "agent_events", *_ONE, *_PARTS]


def is_enabled(name):
    if name == "agent_events":
        import PyAgentEvents

        return PyAgentEvents.is_enabled()
    if name in _PARTS:
        return _on.get(name, any(_get(option) for option in _PARTS[name]))
    return name == "merchant" or (name in _ONE and bool(_get(name)))


_on: dict = {}


def set_enabled(name, enabled):
    if name == "agent_events":
        import PyAgentEvents

        PyAgentEvents.enable() if enabled else PyAgentEvents.disable()
    elif name in _PARTS:
        for option in _PARTS[name]:
            _set(option, _part(option) and enabled)
        _on[name] = bool(enabled)
    elif name in _ONE:
        _set(name, bool(enabled))
    else:
        # Prices are always known on Eden.
        return name == "merchant" and bool(enabled)
    return True


def enable(name):
    return set_enabled(name, True)


def disable(name):
    return set_enabled(name, False)


def toggle(name):
    return set_enabled(name, not is_enabled(name))


def set_hide_known_skills(value):
    _set_part("skill_list_filter", "hide_known_skills", value)


def get_hide_known_skills():
    return _part("hide_known_skills")


def set_hide_nonelites_on_capture(value):
    _set_part("skill_list_filter", "hide_nonelites_on_capture", value)


def get_hide_nonelites_on_capture():
    return _part("hide_nonelites_on_capture")


def set_faction_warn_percent(percent):
    _set("faction_warn_percent", min(max(int(percent), 0), 100))


def get_faction_warn_percent():
    return _get("faction_warn_percent")


def set_auto_open_use_key(value):
    _set_part("auto_open_locked_chest", "auto_open_use_key", value)


def get_auto_open_use_key():
    return _part("auto_open_use_key")


def set_auto_open_use_lockpick(value):
    _set_part("auto_open_locked_chest", "auto_open_use_lockpick", value)


def get_auto_open_use_lockpick():
    return _part("auto_open_use_lockpick")
