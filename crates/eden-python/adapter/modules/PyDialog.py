"""The open dialog and answering it."""

import eden_state
import eden_text

_last = 0


def _open():
    return eden_state.asked("dialog")


def _answer(dialog_id):
    """Answers the open dialog as its window does. With none open the answer
    goes to the character last spoken to, as from the DLL."""
    global _last
    if eden_state.now is None:
        return False
    given = _open()
    _last = int(dialog_id)
    eden_state.order("dialog_use" if given and given["use"] else "dialog", _last)
    return True


class ActiveDialogInfo:
    dialog_id = context_dialog_id = agent_id = 0
    dialog_id_authoritative = False
    message = ""


class DialogButtonInfo:
    dialog_id = button_icon = 0
    message = message_decoded = ""
    message_decode_pending = False


class DialogInfo:
    dialog_id = flags = frame_type = event_handler = content_id = property_id = agent_id = 0
    content = ""


class DialogTextDecodedInfo:
    dialog_id = 0
    text = ""
    pending = False


# The game's own windows, from its program: the DLL's numbered dialogs.
_windows: list = []
# Which of their titles were asked for, as the DLL keeps them.
_titles: dict = {}


def _window(dialog_id):
    global _windows
    if eden_state.now is None:
        return None
    if not _windows:
        _windows = eden_state.asked("windows") or []
    return _windows[dialog_id] if 0 <= dialog_id < len(_windows) else None


def _title(dialog_id):
    if not _titles.get(dialog_id):
        _titles[dialog_id] = eden_text.text(_windows[dialog_id]["title"])
    return _titles[dialog_id]


def _reader(field):
    @staticmethod
    def read(dialog_id):
        window = _window(dialog_id)
        return window[field] if window else 0

    return read


class PyDialog:
    read_dialog_flags = _reader("flags")
    read_dialog_frame_type = _reader("name")
    read_dialog_event_handler = _reader("handler")
    read_dialog_content_id = _reader("content")
    read_dialog_property_id = _reader("property")

    @staticmethod
    def is_dialog_available(dialog_id):
        return bool(PyDialog.read_dialog_flags(dialog_id) & 1)

    @staticmethod
    def get_dialog_info(dialog_id):
        info, window = DialogInfo(), _window(dialog_id)
        info.dialog_id = dialog_id
        if window:
            info.flags, info.frame_type = window["flags"], window["name"]
            info.event_handler, info.content_id = window["handler"], window["content"]
            info.property_id, info.content = window["property"], _title(dialog_id)
        return info

    @staticmethod
    def enumerate_available_dialogs():
        _window(0)
        return [PyDialog.get_dialog_info(id) for id in range(len(_windows)) if PyDialog.is_dialog_available(id)]

    @staticmethod
    def get_dialog_text_decode_status():
        out = []
        for id in _titles if eden_state.now is not None else ():
            info = DialogTextDecodedInfo()
            info.dialog_id, info.text = id, _title(id)
            info.pending = not info.text
            out.append(info)
        return out

    @staticmethod
    def initialize():
        return True

    @staticmethod
    def terminate():
        pass

    @staticmethod
    def is_dialog_active():
        return _open() is not None

    @staticmethod
    def get_last_selected_dialog_id():
        return _last

    @staticmethod
    def get_active_dialog():
        info, given = ActiveDialogInfo(), _open()
        if given:
            info.agent_id = given["agent"]
            info.dialog_id = info.context_dialog_id = _last
            info.message = eden_text.text(given["body"])
        return info

    @staticmethod
    def get_active_dialog_buttons():
        out = []
        for option in (_open() or {"options": []})["options"]:
            button = DialogButtonInfo()
            button.dialog_id, button.button_icon = option["id"], option["icon"]
            button.message = button.message_decoded = eden_text.text(option["text"])
            button.message_decode_pending = bool(option["text"]) and not button.message
            out.append(button)
        return out

    @staticmethod
    def is_dialog_displayed(dialog_id):
        return bool(dialog_id) and _open() is not None and _last == dialog_id

    @staticmethod
    def get_dialog_text_decoded(dialog_id):
        # The low numbers are the game's windows, the others answers.
        if _window(dialog_id):
            return _title(dialog_id)
        return next((b.message for b in PyDialog.get_active_dialog_buttons() if b.dialog_id == dialog_id), "")

    @staticmethod
    def is_dialog_text_decode_pending(dialog_id):
        if _window(dialog_id):
            return dialog_id in _titles and not _title(dialog_id)
        return any(
            b.message_decode_pending for b in PyDialog.get_active_dialog_buttons() if b.dialog_id == dialog_id
        )

    @staticmethod
    def clear_cache():
        pass

    # What the DLL keeps of the game's own window messages. Eden has none, and
    # its dialogs are in `get_active_dialog`.
    @staticmethod
    def _none(*_filter, **_filters):
        return []

    get_dialog_event_logs = get_dialog_event_logs_received = get_dialog_event_logs_sent = _none
    get_dialog_callback_journal = get_dialog_callback_journal_received = get_dialog_callback_journal_sent = _none
    clear_dialog_event_logs = clear_dialog_event_logs_received = clear_dialog_event_logs_sent = clear_cache
    clear_dialog_callback_journal = clear_dialog_callback_journal_received = clear_cache
    clear_dialog_callback_journal_sent = clear_dialog_callback_journal_filtered = _none
