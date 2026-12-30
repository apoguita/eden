# Runs after Reforged's PreGameContext.py, in the same module.
import records as _records

# Scripts run in the world only, where the game has no such record.
_records.serve(PreGameContext, lambda: None)
