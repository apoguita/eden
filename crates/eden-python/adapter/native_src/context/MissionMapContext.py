# Runs after Reforged's MissionMapContext.py, in the same module.
import records as _records

# The mission map is Eden's own; to a script it is closed.
_records.serve(MissionMapContext, lambda: None)
