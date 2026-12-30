# Runs after Reforged's ServerRegionContext.py, in the same module.
import eden_state as _eden
import records as _records


def _region(now):
    import PyMap

    return ServerRegionStruct(region_id=PyMap.get_region())


_records.serve(ServerRegion, _eden.per_frame(_region))
