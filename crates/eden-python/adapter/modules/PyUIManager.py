"""The windows of `Gw.exe`. Eden draws its own, so there are none of these:
looking one up finds nothing, as when it is closed in the game."""


import eden_state


def _option(kind, index):
    """One of the game's options; 0 when there is none of that number."""
    return eden_state.ask(kind, int(index)) or 0


def _set_option(kind, index, value):
    if eden_state.ask(kind, int(index)) is None:
        return False
    eden_state.order("option", kind, int(index), int(value))
    return True


class UIManager:
    @staticmethod
    def get_frame_array():
        return []

    get_overlay_frame_ids = get_popup_frame_ids = get_frame_hierarchy = get_frame_array

    @staticmethod
    def get_frame_id_by_label(_label):
        return 0

    @staticmethod
    def get_frame_id_by_hash(_hash):
        return 0

    @staticmethod
    def get_child_frame_id(_parent_hash, _child_offsets):
        return 0

    @staticmethod
    def get_frame_coords_by_hash(_hash):
        return []

    @staticmethod
    def frame_exists_by_frame_id(_frame_id):
        return False

    @staticmethod
    def get_root_frame_id():
        return 0

    @staticmethod
    def get_enum_preference(pref):
        return _option("enum", pref)

    @staticmethod
    def get_int_preference(pref):
        return _option("int", pref)

    @staticmethod
    def get_bool_preference(pref):
        return bool(_option("bool", pref))

    @staticmethod
    def set_enum_preference(pref, value):
        return _set_option("enum", pref, value)

    @staticmethod
    def set_int_preference(pref, value):
        return _set_option("int", pref, value)

    @staticmethod
    def set_bool_preference(pref, value):
        return _set_option("bool", pref, value)

    @staticmethod
    def get_text_language():
        import eden_state

        return (eden_state.asked("texts") or {"language": 0})["language"]

    @staticmethod
    def get_frame_limit():
        """None of the DLL's: Eden's own setting rules."""
        return 0

    @staticmethod
    def is_ui_drawn():
        return True

    @staticmethod
    def is_shift_screenshot():
        return False

    @staticmethod
    def is_world_map_showing():
        import eden_state

        return (eden_state.asked("area") or {"world_map": False})["world_map"]

    @staticmethod
    def is_window_visible(_window_id):
        return False
