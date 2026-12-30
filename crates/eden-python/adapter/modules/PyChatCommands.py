"""Commands of scripts, typed in Eden's chat. Eden keeps the line back when its
command is one of these (`eden_state.commands`)."""

import eden_state

_handlers = {}


def _tell():
    eden_state.order("commands", ",".join(_handlers))


def register(name, fn):
    _handlers[name.lstrip("/").lower()] = fn
    _tell()


def unregister(name):
    known = _handlers.pop(name.lstrip("/").lower(), None) is not None
    _tell()
    return known


def clear():
    _handlers.clear()
    _tell()


def is_registered(name):
    return name.lstrip("/").lower() in _handlers


def list():
    return [*_handlers]


def _typed(line):
    """A line of the player's that starts with one of the commands."""
    name, _, raw = line.lstrip("/").partition(" ")
    handler = _handlers.get(name.lower())
    if handler is not None:
        handler(raw.split(), raw)
