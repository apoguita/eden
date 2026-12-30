# Runs after Reforged's MapContext.py, in the same module.
import eden_state as _eden
import records as _records

# The game's own "none".
_NO_PAIR = 0xFFFFFFFF


def _planes():
    """The walkable planes. A cell's number counts through all of them."""
    out, first = [], 0
    planes = _eden.asked("paths") or []
    firsts = []
    for plane in planes:
        firsts.append(first)
        first += len(plane["cells"])
    portals = {
        (at, portal["to"], portal["key"]): index
        for at, plane in enumerate(planes)
        for index, portal in enumerate(plane["portals"])
    }
    for at, plane in enumerate(planes):
        first, count = firsts[at], len(plane["cells"])
        cells = [
            PathingTrapezoid(
                id=first + index, portal_left=portal[0], portal_right=portal[1],
                XTL=sides[0], XTR=sides[1], YT=sides[2], XBL=sides[3], XBR=sides[4], YB=sides[5],
                neighbor_ids=[first + other for other in beside if other < count],
            )
            for index, (beside, portal, sides) in enumerate(plane["cells"])
        ]
        made = PathingMap.__new__(PathingMap)
        made.zplane = _NO_PAIR if at == 0 else at
        made.trapezoids, made.trapezoid_count = cells, count
        made.portals = [
            Portal(
                left_layer_id=at, right_layer_id=portal["to"], flags=portal["flags"],
                pair_index=portals.get((portal["to"], at, portal["key"]), _NO_PAIR),
                count=len(portal["cells"]), trapezoid_indices=[first + cell for cell in portal["cells"]],
            )
            for portal in plane["portals"]
        ]
        made.portal_count = len(made.portals)
        out.append(made)
    return out


def _context(now):
    x0, y0, x1, y1 = now["map"]["rect"] or (0.0, 0.0, 0.0, 0.0)
    return MapContextStruct(map_id=now["map"]["id"], start_pos=Vec2f(x0, y0), end_pos=Vec2f(x1, y1))


_kept = [None, None]


def _snapshot(self):
    """Once a map: a large map has thousands of cells."""
    if _kept[0] != self.map_id or not _kept[1]:
        _kept[:] = self.map_id, _planes()
    return _kept[1]


MapContextStruct.pathing_maps_snapshot = property(_snapshot)
MapContextStruct.pathing_maps = property(_snapshot)
_records.serve(MapContext, _eden.per_frame(_context))


def _spawns(kind):
    """From the map's file, by Reforged's own reader."""

    def read(self):
        from Py4GWCoreLib.native_src.methods.FfnaMapMethods import FfnaMapMethods

        return FfnaMapMethods.GetSpawnData(self.map_id)[kind]

    return property(read)


MapContextStruct.spawns1, MapContextStruct.spawns2, MapContextStruct.spawns3 = map(_spawns, range(3))


def _get_travel_portals(context):
    """From the map's file, by Reforged's own reader."""
    from Py4GWCoreLib.native_src.methods.FfnaMapMethods import FfnaMapMethods

    return FfnaMapMethods.GetTravelPortalsForMap(context.map_id)


def _with_context(name):
    original = getattr(MapContext, name)

    def call():
        MapContext._cached_ctx = MapContext.get_context()
        return original()

    setattr(MapContext, name, staticmethod(call))


for _name in ("GetPathingMaps", "GetPathingMapsRaw", "GetTravelPortals", "GetSpawns"):
    _with_context(_name)
