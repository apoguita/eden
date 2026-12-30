"""The game's coded texts (names, quests, items).

Reforged decodes them itself (`native_src/internals/string_table.py`), from the
files of `Gw.dat` that Eden reads for it. A text may take a frame or two.
"""


def raw(units: list | None) -> list:
    """The bytes the DLL gives for a coded text, its end included."""
    if not units:
        return []
    if units[-1] != 0:
        units = [*units, 0]
    return [byte for unit in units for byte in (unit & 0xFF, unit >> 8)]


def text(units: list | None) -> str:
    """The text; empty until it is known."""
    from Py4GWCoreLib.native_src.internals.string_table import decode

    return decode(bytes(raw(units))) if units else ""


class Requests:
    """The DLL's `request_…`, `is_…_ready` and `get_…` of one kind of text:
    `units(id)` gives the coded one."""

    def __init__(self, units) -> None:
        self._units, self._known = units, {}

    def request(self, id: int) -> None:
        self._known.pop(id, None)
        self.ready(id)

    def ready(self, id: int) -> bool:
        if id not in self._known:
            units = self._units(id)
            found = text(units)
            if units and not found:
                return False
            self._known[id] = found
        return True

    def get(self, id: int) -> str:
        return self._known.get(id, "")
