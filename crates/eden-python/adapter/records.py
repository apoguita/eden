"""Runs Reforged's memory layouts as plain records.

Reforged describes `Gw.exe`'s memory with `ctypes` structures and follows
pointers. Eden has no such memory. Its files are still run as they are, with
this `ctypes` for them alone: a structure is a Python object whose fields Eden
sets. The helper properties (`is_dead`...) then come from Reforged's own code,
and a field Eden did not set raises `NotOnEden`.
"""

import ast
import builtins
import ctypes as real
import types

from placeholders import NotOnEden, _function


class Lazy:
    """A field's value that is asked for only when a script reads it."""

    def __init__(self, get) -> None:
        self.get = get


class _Field:
    def __init__(self, owner: str, name: str) -> None:
        self._full, self._name = f"{owner}.{name}", name

    def __get__(self, instance, _owner=None):
        if instance is None:
            return self
        try:
            value = instance._eden[self._name]
        except KeyError:
            raise NotOnEden(self._full) from None
        return value.get() if isinstance(value, Lazy) else value

    def __set__(self, instance, value) -> None:
        instance._eden[self._name] = value


class _Computed:
    """A property of the original; a value Eden set for it comes first."""

    def __init__(self, inner: property, name: str) -> None:
        self._inner, self._name = inner, name
        self.__doc__ = inner.__doc__

    def __get__(self, instance, owner=None):
        if instance is None:
            return self
        if self._name in instance._eden:
            value = instance._eden[self._name]
            return value.get() if isinstance(value, Lazy) else value
        return self._inner.__get__(instance, owner)

    def __set__(self, instance, value) -> None:
        instance._eden[self._name] = value


class _Meta(type):
    def __mul__(cls, _count):
        return cls

    __rmul__ = __mul__


class Record(metaclass=_Meta):
    """Stands for `ctypes.Structure` and `ctypes.Union`."""

    def __init_subclass__(cls, **kwargs) -> None:
        super().__init_subclass__(**kwargs)
        for field in cls.__dict__.get("_fields_", ()):
            if field[0] not in cls.__dict__:
                setattr(cls, field[0], _Field(cls.__name__, field[0]))
        for name, value in list(cls.__dict__.items()):
            if isinstance(value, property):
                setattr(cls, name, _Computed(value, name))

    def __init__(self, **values) -> None:
        object.__setattr__(self, "_eden", values)


def _ctypes() -> types.ModuleType:
    module = types.ModuleType("ctypes")
    module.__dict__.update({k: v for k, v in vars(real).items() if not k.startswith("__")})
    module.Structure = module.Union = Record
    module.POINTER = lambda _kind: real.c_uint32
    for name in ("cast", "pointer", "addressof", "sizeof", "byref", "string_at", "wstring_at", "memmove"):
        setattr(module, name, _function(f"ctypes.{name} on the game's memory"))
    return module


_CTYPES = _ctypes()


def _import(name, globals=None, locals=None, fromlist=(), level=0):
    if name == "ctypes" and level == 0:
        return _CTYPES
    return builtins.__import__(name, globals, locals, fromlist, level)


_BUILTINS = {**vars(builtins), "__import__": _import}


def _runs(item: ast.stmt) -> bool:
    """Whether a top-level statement is kept: size checks and `X.enable()`
    (which follows a pointer each frame) are not."""
    if isinstance(item, ast.Assert):
        return False
    return not (
        isinstance(item, ast.Expr)
        and isinstance(item.value, ast.Call)
        and isinstance(item.value.func, ast.Attribute)
        and item.value.func.attr == "enable"
    )


def run(module: types.ModuleType, source: str, path: str) -> None:
    """Runs the original `source` in `module`. Its facades (the classes with
    `get_context`) raise until Eden's file gives them a source."""
    tree = ast.parse(source, path)
    tree.body = [item for item in tree.body if _runs(item)]
    module.__dict__["__builtins__"] = _BUILTINS
    exec(compile(tree, path, "exec"), module.__dict__)
    for value in list(vars(module).values()):
        if isinstance(value, type) and value.__module__ == module.__name__ and "_update_ptr" in vars(value):
            for name in ("get_ptr", "get_context", "_update_ptr", "enable", "disable"):
                if name in vars(value):
                    setattr(value, name, staticmethod(_function(f"{value.__name__}.{name}")))


def serve(facade: type, context) -> None:
    """Gives `facade` its data: `context()` returns this frame's record, or
    `None` while there is none, as the original does between maps."""
    facade.get_context = staticmethod(context)
    facade.enable = facade.disable = staticmethod(lambda: None)
