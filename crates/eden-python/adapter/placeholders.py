"""Names Reforged expects and Eden does not offer yet.

Built from Reforged's own files (`stubs/*.pyi` for the DLL's modules, the
original file for `native_src`), read as text and never run. Each name exists,
so an import works, and using it raises `NotOnEden` with the name. A name added
to Reforged therefore appears here by itself.
"""

import ast
import enum
import types


class NotOnEden(NotImplementedError):
    """A Reforged function or value Eden does not offer yet."""

    def __init__(self, name: str) -> None:
        super().__init__(f"{name} is not available on Eden yet")
        self.name = name


def _function(name: str):
    def missing(*_args, **_kwargs):
        raise NotOnEden(name)

    missing.__name__ = name.rsplit(".", 1)[-1]
    missing.__qualname__ = name
    missing.__eden_missing__ = True
    return missing


class _Value:
    """A class's field: reading it from an object or the class raises."""

    __eden_missing__ = True

    def __init__(self, name: str) -> None:
        self._name = name

    def __get__(self, _instance, _owner=None):
        raise NotOnEden(self._name)


class _Name:
    """A module's value not known from its text: it can be imported and passed
    on, and any use of it raises."""

    def __init__(self, name: str) -> None:
        object.__setattr__(self, "_eden_name", name)

    def _raise(self, *_args, **_kwargs):
        raise NotOnEden(object.__getattribute__(self, "_eden_name"))

    __getattr__ = __setattr__ = __call__ = __bool__ = __len__ = __iter__ = _raise
    __getitem__ = __int__ = __index__ = __float__ = __eq__ = __ne__ = __lt__ = _raise
    __gt__ = __le__ = __ge__ = __add__ = __radd__ = __sub__ = __rsub__ = __or__ = __ror__ = _raise
    __contains__ = __str__ = __format__ = _raise
    __hash__ = object.__hash__


def _is_enum(node: ast.ClassDef) -> bool:
    bases = {ast.unparse(base).rsplit(".", 1)[-1] for base in node.bases}
    return bool(bases & {"Enum", "IntEnum", "IntFlag", "Flag", "StrEnum"})


def _enum(node: ast.ClassDef, module: str):
    """An enum is only names and numbers: it is taken as written."""
    base = ast.unparse(node.bases[0]).rsplit(".", 1)[-1]
    members = {}
    for item in node.body:
        if isinstance(item, ast.Assign) and isinstance(item.targets[0], ast.Name):
            target, value = item.targets[0].id, item.value
        elif isinstance(item, ast.AnnAssign) and isinstance(item.target, ast.Name):
            target, value = item.target.id, item.value
        else:
            continue
        try:
            members[target] = ast.literal_eval(value) if value is not None else len(members)
        except ValueError:
            continue
    if not members:
        return _class(node, module)
    return getattr(enum, base)(node.name, members, module=module)


def _class(node: ast.ClassDef, module: str, outer: str = ""):
    name = f"{outer or module}.{node.name}"
    body = {"__module__": module, "__doc__": ast.get_docstring(node), "__eden_missing__": True}

    def __init__(self, *_args, **_kwargs):
        pass

    # Building one does nothing in the DLL that matters here; its methods and
    # fields raise. Reforged builds some at import.
    body["__init__"] = __init__
    for item in node.body:
        if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)):
            if not item.name.startswith("__"):
                kinds = {ast.unparse(d) for d in item.decorator_list}
                if "property" in kinds:
                    body[item.name] = _Value(f"{name}.{item.name}")
                else:
                    body[item.name] = staticmethod(_function(f"{name}.{item.name}"))
        elif isinstance(item, ast.ClassDef):
            body[item.name] = _enum(item, module) if _is_enum(item) else _class(item, module, name)
        elif isinstance(item, ast.AnnAssign) and isinstance(item.target, ast.Name):
            body[item.target.id] = _Value(f"{name}.{item.target.id}")
        elif isinstance(item, ast.Assign) and isinstance(item.targets[0], ast.Name):
            target = item.targets[0].id
            try:
                body[target] = ast.literal_eval(item.value)
            except ValueError:
                body[target] = _Value(f"{name}.{target}")
    return type(node.name, (), body)


def _constant(module: types.ModuleType, item: ast.Assign | ast.AnnAssign):
    """A written value: a literal, another name of the module (`A = B`), or an
    exported enum value (`Draw: Context`). `None`: not known from the text."""
    known = vars(module)
    if item.value is None:
        kind = known.get(ast.unparse(item.annotation))
        if isinstance(kind, enum.EnumMeta):
            return kind.__members__.get(item.target.id)
        return None
    try:
        return ast.literal_eval(item.value)
    except ValueError:
        pass
    parts = ast.unparse(item.value).split(".")
    value = known.get(parts[0])
    for part in parts[1:]:
        if value is None or isinstance(value, _Name):
            return None
        value = getattr(value, part, None)
    return value


def _names(tree: ast.Module):
    """The module's own definitions, past `if` and `try`."""
    todo = list(tree.body)
    while todo:
        item = todo.pop(0)
        if isinstance(item, ast.If):
            todo[:0] = item.body
        elif isinstance(item, ast.Try):
            todo[:0] = item.body
        else:
            yield item


def fill(module: types.ModuleType, source: str) -> set[str]:
    """Puts every name `source` defines into `module`; returns the names."""
    names = set()
    short = module.__name__.rsplit(".", 1)[-1]
    for item in _names(ast.parse(source)):
        # Other files import these through this one.
        if isinstance(item, ast.ImportFrom):
            for alias in item.names:
                name = alias.asname or alias.name
                setattr(module, name, _Name(f"{short}.{name}"))
            continue
        if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)):
            value, name = _function(f"{short}.{item.name}"), item.name
        elif isinstance(item, ast.ClassDef):
            value, name = (_enum if _is_enum(item) else _class)(item, short), item.name
        elif isinstance(item, (ast.Assign, ast.AnnAssign)):
            target = item.targets[0] if isinstance(item, ast.Assign) else item.target
            if not isinstance(target, ast.Name):
                continue
            name = target.id
            value = _constant(module, item)
            if value is None:
                value = _Name(f"{short}.{name}")
        else:
            continue
        setattr(module, name, value)
        names.add(name)
    return names


def merge(module: types.ModuleType, offered: dict) -> None:
    """Puts Eden's own versions over the placeholders. A class both have keeps
    the placeholder's names for what Eden's class lacks."""
    for name, value in offered.items():
        if name.startswith("__"):
            continue
        old = vars(module).get(name)
        if isinstance(value, type) and isinstance(old, type) and hasattr(old, "__eden_missing__"):
            for member, missing in vars(old).items():
                if not member.startswith("__") and not hasattr_static(value, member):
                    setattr(value, member, missing)
        setattr(module, name, value)


def hasattr_static(cls: type, name: str) -> bool:
    """Whether `cls` has `name`, without running a field's getter."""
    return any(name in vars(base) for base in cls.__mro__ if base is not object)


def is_missing(value) -> bool:
    """Whether `value` is a placeholder."""
    if isinstance(value, staticmethod):
        value = value.__func__
    if type(value) in (_Name, _Value):
        return True
    return "__eden_missing__" in getattr(value, "__dict__", {})
