# Runs after Reforged's GuildContext.py, in the same module.
import records as _records

# Eden does not tell scripts of the guild yet: as without one.
_records.serve(GuildContext, lambda: None)
