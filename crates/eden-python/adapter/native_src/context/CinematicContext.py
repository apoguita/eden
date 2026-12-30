# Runs after Reforged's CinematicContext.py, in the same module.
import eden_state as _eden
import records as _records

# Reforged takes `h0004` for "a cinematic plays".
_records.serve(
    Cinematic, _eden.per_frame(lambda now: CinematicStruct(h0004=int(now["map"]["cinematic"])))
)
