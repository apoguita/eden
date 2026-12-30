"""Compares Reforged with what this adapter was last matched to:

    py -3.13 check.py <Reforged folder>            what changed since then
    py -3.13 check.py <Reforged folder> --missing  every name not on Eden yet
    py -3.13 check.py <Reforged folder> --accept   this Reforged is the new match

Run it after updating Reforged. It reads the files and runs nothing of them.
It ends with 1 when something changed. A new name needs no work to be safe:
using it says "not available on Eden yet".
"""

import argparse
import ast
import hashlib
import json
import pathlib
import sys
import types

import importer
import placeholders

MATCHED = importer.HERE / "matched.json"


def _members(node: ast.ClassDef, name: str):
    for item in node.body:
        if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)):
            yield f"{name}.{item.name}", ast.unparse(item.args)
        elif isinstance(item, ast.ClassDef):
            yield f"{name}.{item.name}", ""
            yield from _members(item, f"{name}.{item.name}")
        elif isinstance(item, ast.AnnAssign) and isinstance(item.target, ast.Name):
            yield f"{name}.{item.target.id}", ast.unparse(item.annotation)
        elif isinstance(item, ast.Assign) and isinstance(item.targets[0], ast.Name):
            target = item.targets[0].id
            if target != "_fields_":
                yield f"{name}.{target}", ast.unparse(item.value)
            elif isinstance(item.value, ast.List):
                for field in item.value.elts:
                    if isinstance(field, ast.Tuple) and isinstance(field.elts[0], ast.Constant):
                        yield f"{name}.{field.elts[0].value}", ast.unparse(field.elts[1])


def names(source: str) -> dict[str, str]:
    """Every name `source` defines, with its shape: a function's arguments, a
    field's type, a value. Overloads are joined."""
    out: dict[str, str] = {}
    for item in placeholders._names(ast.parse(source)):
        if isinstance(item, (ast.FunctionDef, ast.AsyncFunctionDef)):
            found = [(item.name, ast.unparse(item.args))]
        elif isinstance(item, ast.ClassDef):
            found = [(item.name, ""), *_members(item, item.name)]
        elif isinstance(item, (ast.Assign, ast.AnnAssign)):
            target = item.targets[0] if isinstance(item, ast.Assign) else item.target
            if not isinstance(target, ast.Name):
                continue
            found = [(target.id, ast.unparse(item.value or item.annotation))]
        else:
            continue
        for name, shape in found:
            old = out.get(name)
            # A field written both in `_fields_` and as an annotation.
            out[name] = shape if old in (None, shape) else f"{old} | {shape}"
    return out


def read(reforged: pathlib.Path) -> dict[str, dict]:
    """Each file the adapter stands for: its hash (line ends aside), its names."""
    files = {f"stubs/{name}.pyi": path for name, path in importer.stubs(reforged).items()}
    for name in importer.REPLACED:
        files[f"native_src/{name.replace('.', '/')}.py"] = importer.original(reforged, name)
    out = {}
    for name, path in files.items():
        if path.exists():
            source = path.read_text(encoding="utf-8-sig")
            digest = hashlib.sha256(source.encode()).hexdigest()
            out[name] = {"hash": digest, "names": names(source)}
    return out


def unlisted(reforged: pathlib.Path) -> list[str]:
    """Files of `native_src` that read the game's memory and are not replaced."""
    root = reforged / "Py4GWCoreLib" / "native_src"
    known = {importer.original(reforged, name) for name in importer.REPLACED}
    signs = ("NativeSymbol(", "NativeFunction(", "from_address(", "ctypes.cast(", " cast(")
    out = []
    for path in sorted(root.rglob("*.py")):
        if path not in known:
            source = path.read_text(encoding="utf-8-sig")
            if any(sign in source for sign in signs):
                out.append(path.relative_to(root).as_posix())
    return out


def compare(old: dict[str, dict], new: dict[str, dict]) -> list[str]:
    """What changed, one line each."""
    out = [f"new file: {name}" for name in new if name not in old]
    out += [f"removed file: {name}" for name in old if name not in new]
    for file in sorted(set(old) & set(new)):
        if old[file]["hash"] == new[file]["hash"]:
            continue
        before, after = old[file]["names"], new[file]["names"]
        lines = [f"  new: {name}" for name in after if name not in before]
        lines += [f"  removed: {name}" for name in before if name not in after]
        lines += [
            f"  changed: {name}: {before[name]} -> {after[name]}"
            for name in after
            if name in before and before[name] != after[name]
        ]
        out += [f"changed file: {file}", *(lines or ["  the same names, other code"])]
    return out


def _offered(path: pathlib.Path) -> set[str]:
    return set(names(path.read_text(encoding="utf-8"))) if path.exists() else set()


def _native(now: dict[str, dict]) -> dict[str, set[str]]:
    """The names of the modules built from the DLL's own source."""
    sys.path.insert(0, str(importer.HERE / "lib"))
    try:
        import eden_py4gw
    except ImportError:
        print("The native module is not built: its names count as missing.", file=sys.stderr)
        return {}

    def walk(owner, prefix=""):
        for name, value in vars(owner).items():
            yield prefix + name
            if isinstance(value, (type, types.ModuleType)) and prefix.count(".") < 3:
                yield from walk(value, f"{prefix}{name}.")

    out = {}
    for name, module in eden_py4gw.modules.items():
        out[name] = set(walk(module))
        # A stub writes a submodule as a value of a class: `implot: _ImPlotModule`.
        for value, shape in now.get(f"stubs/{name}.pyi", {"names": {}})["names"].items():
            if shape.startswith("_") and hasattr(module, value):
                out[name].update(walk(getattr(module, value), f"{shape}."))
    return out


def missing(now: dict[str, dict]) -> dict[str, list[str]]:
    """The DLL modules' functions and values Eden's files do not define."""
    out = {}
    native = _native(now)
    for file, entry in now.items():
        kind, rest = file.split("/", 1)
        if kind != "stubs":
            continue
        module = pathlib.PurePath(rest).stem
        have = _offered(importer.HERE / "modules" / f"{module}.py") | native.get(module, set())
        owners = {name.rsplit(".", 1)[0] for name in entry["names"] if "." in name}
        out[file] = [
            name
            for name in entry["names"]
            if name not in owners and "__" not in name and name not in have
        ]
    return out


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    parser.add_argument("reforged", type=pathlib.Path)
    parser.add_argument("--missing", action="store_true")
    parser.add_argument("--accept", action="store_true")
    args = parser.parse_args()
    now = read(args.reforged)
    if not any(file.startswith("stubs/") for file in now):
        print(f"{args.reforged} is not a Reforged folder: it has no stubs.")
        return 2
    if args.missing:
        for file, lacking in missing(now).items():
            for name in lacking:
                print(f"{pathlib.PurePath(file).stem}.{name}")
        return 0
    if args.accept:
        MATCHED.write_text(json.dumps(now, indent=1, sort_keys=True) + "\n", encoding="utf-8", newline="\n")
        print(f"Matched: {len(now)} files.")
        return 0
    old = json.loads(MATCHED.read_text(encoding="utf-8")) if MATCHED.exists() else {}
    lines = compare(old, now)
    lines += [f"reads the game's memory, not replaced: {file}" for file in unlisted(args.reforged)]
    print("\n".join(lines) or f"Nothing changed: {len(now)} files match.")
    return 1 if lines else 0


if __name__ == "__main__":
    sys.exit(main())
