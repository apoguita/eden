# Runs after Reforged's InstanceInfoContext.py, in the same module.
import eden_state as _eden
import records as _records

_LOADING = InstanceInfoStruct(instance_type=2)


def eden_area(map_id):
    """The game's own row about a map."""
    import struct

    import eden_py4gw

    if map_id not in _areas:
        row = eden_py4gw.bytes(f"map\t{map_id}")
        names = [name for name, _ in AreaInfoStruct._fields_]
        fits = len(row) == 4 * len(names)
        _areas[map_id] = (
            AreaInfoStruct(**dict(zip(names, struct.unpack(f"<{len(names)}I", row)))) if fits else None
        )
    return _areas[map_id]


_areas = {}
_context = _eden.per_frame(
    lambda now: InstanceInfoStruct(
        instance_type=0 if now["map"]["outpost"] else 1, current_map_info=eden_area(now["map"]["id"])
    )
)
# Between maps the game keeps this context, and says "loading".
_records.serve(InstanceInfo, lambda: _context() or _LOADING)
