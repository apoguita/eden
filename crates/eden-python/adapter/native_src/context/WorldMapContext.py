# Runs after Reforged's WorldMapContext.py, in the same module.
import records as _records

# The world map is Eden's own; to a script it is closed.
_records.serve(WorldMapContext, lambda: None)
