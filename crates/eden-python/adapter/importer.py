"""Loads the adapter's files in place of Reforged's, and nothing else.

- A module of the DLL (`stubs/PyMap.pyi`...): placeholders, with
  `modules/PyMap.py` over them when Eden has it.
- A module whose code in the DLL does not touch `Gw.exe` (`PyImGui`,
  `PySettings`...): that code, built for Eden in `lib/` (`../native`).
- A layout in `REPLACED` (`context`, `ShMem.structs`): Reforged's file runs as
  it is, as plain records (`records`); Eden's file, if any, runs after it in
  the same module.
- Any other file in `REPLACED`: placeholders from the original's text, with the
  file under `native_src/` over them.
- Everything else comes from the Reforged folder as it is.
"""

import importlib.abc
import importlib.util
import pathlib
import sys

import placeholders
import records

HERE = pathlib.Path(__file__).resolve().parent
LIB = HERE / "lib"
NATIVE = "Py4GWCoreLib.native_src."
LAYOUTS = ("context.", "ShMem.structs.")

# The files that read or call `Gw.exe` directly.
REPLACED = tuple(
    [
        f"context.{name}"
        for name in (
            "AccAgentContext AgentContext AvailableCharacterContext CharContext CinematicContext "
            "GameContext GameplayContext GuildContext InstanceInfoContext MapContext "
            "MissionMapContext PartyContext PreGameContext ServerRegionContext TextContext "
            "WorldContext WorldMapContext"
        ).split()
    ]
    + ["ShMem.SysShaMem", "ShMem.structs.AgentArraySSM", "ShMem.structs.PointersSSM"]
    + [f"internals.{name}" for name in "gw_array gw_list native_function native_symbol".split()]
    + [f"methods.{name}" for name in "PlayerMethods MapMethods ButtonMethods".split()]
)


def original(reforged: pathlib.Path, name: str) -> pathlib.Path:
    """The Reforged file a replaced module stands for."""
    return reforged / "Py4GWCoreLib" / "native_src" / (name.replace(".", "/") + ".py")


def ours(name: str) -> pathlib.Path:
    """Eden's version of a replaced module (it may not exist yet)."""
    return HERE / "native_src" / (name.replace(".", "/") + ".py")


def stubs(reforged: pathlib.Path) -> dict[str, pathlib.Path]:
    """The DLL's modules, by name."""
    return {path.stem: path for path in sorted((reforged / "stubs").glob("*.pyi"))}


class _Loader(importlib.abc.Loader):
    def __init__(self, source: pathlib.Path, own: pathlib.Path, layout: bool) -> None:
        self._source, self._own, self._layout = source, own, layout

    def exec_module(self, module) -> None:
        source = self._source.read_text(encoding="utf-8-sig")
        if self._layout:
            records.run(module, source, str(self._source))
            if self._own.exists():
                exec(compile(self._own.read_bytes(), str(self._own), "exec"), module.__dict__)
            return
        placeholders.fill(module, source)
        if self._own.exists():
            offered = {
                "__name__": module.__name__,
                "__package__": module.__package__,
                "__file__": str(self._own),
            }
            exec(compile(self._own.read_bytes(), str(self._own), "exec"), offered)
            placeholders.merge(module, offered)


class Finder(importlib.abc.MetaPathFinder):
    """The import hook (module docs)."""

    def __init__(self, reforged: pathlib.Path) -> None:
        self._files = {
            name: (path, HERE / "modules" / f"{name}.py", False)
            for name, path in stubs(reforged).items()
            if name not in sys.modules
        }
        for name in REPLACED:
            layout = name.startswith(LAYOUTS)
            self._files[NATIVE + name] = (original(reforged, name), ours(name), layout)

    def find_spec(self, fullname, path=None, target=None):
        files = self._files.get(fullname)
        if files is None:
            return None
        return importlib.util.spec_from_loader(fullname, _Loader(*files), origin=str(files[0]))


def install(reforged: pathlib.Path) -> None:
    """Puts the hook first and the Reforged folder on the path."""
    sys.path.insert(0, str(LIB))
    import eden_py4gw

    sys.modules.update(eden_py4gw.modules)
    sys.meta_path.insert(0, Finder(reforged))
    sys.path.insert(0, str(reforged))
