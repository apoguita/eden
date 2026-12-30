# Runs after Reforged's CharContext.py, in the same module.
import eden_state as _eden
import records as _records


def _context(now):
    given = now["map"]
    # While observing, the client's two map ids differ; Reforged only compares them.
    values = {"current_map_id": given["id"], "map_id": given["id"], "is_explorable": int(not given["outpost"])}
    if not given["observing"]:
        values["observe_map_id"] = given["id"]
    if now["me"] is not None:
        values["player_number"] = now["me"]["player"]
    here = (_eden.asked("area") or {"here": None})["here"]
    if here:
        values["district_number"], values["language"] = here["district"], here["language"]
    return CharContextStruct(**values)


_records.serve(CharContext, _eden.per_frame(_context))
