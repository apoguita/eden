# Runs after Reforged's GameplayContext.py, in the same module.
import records as _records

# The mission map's zoom, of a map that is closed to a script.
_records.serve(GameplayContext, lambda: None)
