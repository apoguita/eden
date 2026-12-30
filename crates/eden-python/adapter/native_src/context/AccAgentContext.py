# Runs after Reforged's AccAgentContext.py, in the same module.
import eden_state as _eden
import records as _records

_records.serve(
    AccAgentContext,
    _eden.per_frame(lambda now: AccAgentContextStruct(instance_timer=now["map"]["uptime"])),
)
