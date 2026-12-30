"""Eden's way in: `start` once, `frame` every frame, `stop` at the end.

The hosts of the script and of the widget manager, the callbacks, the console
and the settings are the DLL's own code (`eden_py4gw`, built by `../native`).
This file runs them in the DLL's order (`src/Py4GW.cpp`: `UpdateLoopStep`, then
`DrawLoop`). As there, nothing runs before the first map or on a PvP map.
"""

import json
import os
import pathlib
import sys
import traceback

import eden_state

# The map flags on which the DLL runs no script.
_PVP = 0x40001
# Names `egui` and ImGui differ in.
_KEYS = {
    "ArrowDown": "DownArrow",
    "ArrowLeft": "LeftArrow",
    "ArrowRight": "RightArrow",
    "ArrowUp": "UpArrow",
    "OpenBracket": "LeftBracket",
    "CloseBracket": "RightBracket",
    "Backtick": "GraveAccent",
    "Equals": "Equal",
    "Quote": "Apostrophe",
} | {f"Num{digit}": str(digit) for digit in range(10)}

_given: dict = {}
_native = None
_shared = None
_stage = "waiting"
_reported: set = set()


def start(options: str) -> bytes:
    """Remembers what to run. The library loads at the first map."""
    _given.update(json.loads(options))
    # Names and chat may be in a script's lines: they go to this file only.
    pathlib.Path(_given["console"]).write_text("", encoding="utf-8")
    console = open(_given["console"], "a", encoding="utf-8", buffering=1)
    # A program with no console has neither.
    sys.stdout = sys.stdout or console
    sys.stderr = sys.stderr or console
    sys.unraisablehook = _callback_failed
    eden_state.reforged = _given["reforged"]
    # Reforged opens its own files by paths relative to its folder, as the DLL
    # sets it. Eden's paths are whole.
    os.chdir(_given["reforged"])

    import importer

    importer.install(pathlib.Path(_given["reforged"]))
    return b""


def _callback_failed(failure) -> None:
    """A frame callback raised. The DLL goes on with the next one; the console
    names each failure once."""
    from placeholders import NotOnEden

    error, name = failure.exc_value, failure.object
    key = (str(name), type(error), str(error))
    if key in _reported:
        return
    _reported.add(key)
    if isinstance(error, NotOnEden):
        log("Warning", "PyCallback", f"Callback '{name}': {error}")
    else:
        text = "".join(traceback.format_exception(error))
        log("Error", "PyCallback", f"Callback '{name}': {text}")


def log(level: str, sender: str, message: str) -> None:
    """A line in the Py4GW console."""
    import PySystem

    PySystem.Console.Log(sender, message, getattr(PySystem.MessageType, level))


def _load() -> None:
    """The DLL's `RunAutoexecOnce` and `RunWidgetManagerOnce`; a script of
    Eden's own settings goes before the one of `Py4GW.ini`."""
    global _native, _stage
    import eden_py4gw

    _native = eden_py4gw
    folder = pathlib.Path(_given["console"]).parent
    _native.setup(
        _given["reforged"],
        str(folder / "python-imgui.ini"),
        _given["console"],
        _given["account"],
        _given["window"],
        _given["world"],
    )


def _start_hosts() -> None:
    global _stage
    import PySettings
    import PySystem

    _stage = "running"
    script = _given["script"] or PySettings.py4gw_ini().get("settings", "autoexec_script", "")
    if script:
        # Without the library a script says why it failed, and so does this.
        PySystem.script_control.load(script) and PySystem.script_control.run()
    if _given["widgets"]:
        PySystem.widget_manager.start()


def _tell(now: dict | None) -> None:
    """What the overlay's own code reads of the frame (`../native/game.cpp`)."""
    if now is None:
        _native.map(0, False, False, False)
        return
    area, camera, me = now["map"], now["camera"], now["me"]
    _native.map(area["id"], True, area["outpost"], area["observing"])
    _native.area(area["rect"] or [], area["icons"] or [])
    if camera is not None:
        _native.camera(camera["eye"], camera["target"], camera["fov"])
    own = next((a for a in now["agents"] if me and a["id"] == me["agent"]), None)
    _native.player(own is not None, own["z"] or 0.0 if own else 0.0, own["plane"] if own else 0)


def _happened(now: dict | None) -> None:
    if now and now["events"]:
        import PyAgentEvents

        PyAgentEvents._take(now["events"])


def _share() -> None:
    """This account's record for the other game windows on this computer."""
    global _shared
    if not _given["account"]:
        return
    if _shared is None:
        import eden_shared

        _shared = eden_shared.Writer(_given["account"], _given["window"])
    try:
        _shared.update()
    except Exception as failure:
        # The scripts go on without it; the console says why.
        _shared.close()
        _given["account"] = ""
        print(f"The record for the other game windows stopped: {failure!r}", file=sys.stderr)


def _typed(now: dict | None) -> None:
    """Runs the scripts' chat commands the player typed."""
    commands = sys.modules.get("PyChatCommands")
    for line in now["typed"] if now and commands else ():
        try:
            commands._typed(line)
        except Exception as error:
            log("Error", "PyChatCommands", "".join(traceback.format_exception(error)))


def _input(screen: dict) -> None:
    calls = {
        "pointer": _native.mouse_move,
        "gone": _native.mouse_gone,
        "button": _native.mouse_button,
        "wheel": _native.wheel,
        "held": _native.held,
        "text": _native.text,
        "focus": _native.focus,
        "key": lambda name, down: _native.key(_KEYS.get(name, name), down),
    }
    for name, *values in screen["input"]:
        calls[name](*values)


def _answer(orders: list = (), drawing: bytes = b"") -> bytes:
    text = "\n".join("\t".join(map(str, order)) for order in orders).encode()
    return len(text).to_bytes(4, "little") + text + drawing


def frame(given: str) -> bytes:
    """One frame. `given` is the JSON of `eden-python`'s `lib.rs`; its state is
    null outside a map. Returns the orders' length, the orders, one a line and
    its words split by tabs, and the windows' drawing."""
    global _stage
    given = json.loads(given)
    now = given["state"]
    if _stage == "stopped" or (_stage == "waiting" and now is None):
        return _answer()
    # Flags Eden does not know count as PvP.
    if now is not None and (now["map"]["flags"] is None or now["map"]["flags"] & _PVP):
        return _answer()
    eden_state.begin(now)
    if _native is None:
        _load()
    _tell(now)
    ready = _native.begin()
    if ready:
        if _stage == "waiting":
            _start_hosts()
        _typed(now)
        if _stage == "running":
            _share()
        _happened(now)
        _native.update()
    _input(given["screen"])
    _native.new_frame(*given["screen"]["size"], given["screen"]["seconds"])
    shutdown = _native.draw(ready)
    drawing = _native.render()
    orders = eden_state.take_orders()
    if shutdown:
        stop("")
        return _answer([["listeners_back"]])
    return _answer(orders, drawing)


def stop(_nothing: str) -> bytes:
    """Eden closes, or the player shut Py4GW down in its console."""
    global _stage
    if _native is not None and _stage != "stopped":
        if _shared is not None:
            _shared.close()
        _native.end()
    _stage = "stopped"
    return b""
