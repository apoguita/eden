"""The game as Eden gave it for this frame, and what the script asks of it."""

import json

# This frame, from Eden's `state` JSON; `None` outside a map.
now: dict | None = None
frame = 0
# The frame each agent appeared in, by its id, and the map's time then.
since: dict = {}
_uptime = 0
# The Reforged folder.
reforged = ""
_orders: list = []
_asked: dict = {}


def ask(question: str, *args):
    """Eden's answer to a question now, in the middle of the frame; `None` for
    none. The questions are in `eden-cli`'s `python/answers.rs`."""
    import eden_py4gw

    text = eden_py4gw.ask("\t".join(map(str, (question, *args))))
    return json.loads(text) if text else None


def asked(question: str, *args):
    """`ask`, once a frame for the same question."""
    key = (question, *args)
    if key not in _asked:
        _asked[key] = ask(*key)
    return _asked[key]


def begin(state: dict | None) -> None:
    """A new frame."""
    global now, frame, since, _uptime
    now = state
    frame += 1
    uptime = state["map"]["uptime"] if state else 0
    # Another map: its agents are others, also under the same ids.
    known = since if uptime >= _uptime else {}
    _uptime = uptime
    since = {a["id"]: known.get(a["id"], frame) for a in state["agents"]} if state else {}
    _asked.clear()


def order(name: str, *args) -> None:
    """Asks Eden for an action; it goes through the rules a click passes."""
    _orders.append([name, *args])


def take_orders() -> list:
    """The orders since the last call."""
    out = list(_orders)
    _orders.clear()
    return out


def per_frame(build):
    """Runs `build(state)` once a frame; `None` outside a map."""
    kept_frame, kept = -1, None

    def get():
        nonlocal kept_frame, kept
        if kept_frame != frame:
            kept = None if now is None else build(now)
            kept_frame = frame
        return kept

    return get
