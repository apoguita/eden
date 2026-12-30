"""Puts Eden with Py4GW Reforged in one folder and one zip: nothing to install,
no file to edit. Run it with 64-bit Python 3.13, after both builds of
`docs/py4gw-install.md`.

    py -3.13-64 crates/eden-python/pack.py <Reforged> <Reforged Native> <embed.zip> <THIRD-PARTY-NOTICES> <out folder>

`embed.zip` is python.org's "Windows embeddable package (64-bit)" of the same
version as the Python that runs this. Of Reforged only what Git holds is taken:
nobody's settings, accounts or logs.
"""

import pathlib
import shutil
import subprocess
import sys
import zipfile

HERE = pathlib.Path(__file__).resolve().parent
EDEN = HERE.parent.parent
# Of no use in Eden, or not for players.
LEFT_OUT = (
    ".github/", "_re_session/", "docs/", "Examples and tests/", "offsets/", "Py4GW_Reforged_Launcher/",
    "Addons/", "Py4GW.dll", "Py4GW_Reforged_Launcher.exe", "error log.txt", "inventory dump",
    "AGENTS.md", "CLAUDE.md", ".gitignore", ".gitattributes", "clean_python_cache.bat",
)
# `tkinter` and `turtle` are not in the embeddable package, and widgets use them.
TKINTER = ("_tkinter.pyd", "tcl86t.dll", "tk86t.dll", "zlib1.dll")
README = """Eden with Py4GW Reforged

1. Extract the whole zip into a folder of its own, for example C:\\Eden-Py4GW.
   Not into "Program Files": Py4GW saves its settings in this folder.
2. Double click eden.exe. The first time, Eden asks how to set it up. Both answers
   work: "Install Eden" keeps Eden's settings in your Windows user folder,
   "Portable" keeps them in this folder. If you already use Eden, it does not ask.
3. Log in. Py4GW starts when you enter the first map, but not on a PvP map.

Python is inside: there is nothing to install.

To play without Py4GW, untick "Run Py4GW" in Eden's Options and start Eden again.

If something fails, look at python-console.txt in Eden's settings folder:
%LOCALAPPDATA%\\eden, or EdenData in this folder for "Portable". It can hold
character names: look through it before you send it to anyone.

Fighting, skills, dialogs and trading by scripts have not been tested on a
server yet.

Source and licence: https://github.com/apoguita/eden (AGPL-3.0-or-later).
The licences of the other parts are in the folder "licenses".
"""


def copy(source: pathlib.Path, target: pathlib.Path) -> None:
    target.parent.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(source, target)


def runtime(embed: pathlib.Path, target: pathlib.Path) -> None:
    with zipfile.ZipFile(embed) as packed:
        packed.extractall(target)
    installed = pathlib.Path(sys.base_prefix)
    for name in TKINTER:
        copy(installed / "DLLs" / name, target / name)
    skip = shutil.ignore_patterns("__pycache__", "test")
    shutil.copytree(installed / "Lib" / "tkinter", target / "Lib" / "tkinter", ignore=skip)
    copy(installed / "Lib" / "turtle.py", target / "Lib" / "turtle.py")
    for name in ("tcl8", "tcl8.6", "tk8.6"):
        shutil.copytree(installed / "tcl" / name, target / "tcl" / name)
    # Only these folders are searched, never another Python of the computer.
    (target / "python313._pth").write_text("python313.zip\n.\nLib\n", encoding="ascii")
    version = "%d.%d.%d" % sys.version_info[:3]
    said = subprocess.run([target / "python.exe", "-V"], capture_output=True, text=True, check=True).stdout
    if said.split()[-1] != version:
        sys.exit(f"{embed} is {said.strip()}, this is {version}: use the same version")


def reforged(source: pathlib.Path, target: pathlib.Path) -> None:
    listed = subprocess.run(["git", "ls-files", "-z"], cwd=source, capture_output=True, check=True).stdout
    changed = subprocess.run(
        ["git", "status", "--porcelain", "--untracked-files=no"], cwd=source, capture_output=True, text=True, check=True
    ).stdout
    if changed:
        sys.exit(f"{source} has changes that are not committed:\n{changed}")
    for name in listed.decode("utf-8").split("\0"):
        if name and not name.startswith(LEFT_OUT):
            copy(source / name, target / name)


def licences(native: pathlib.Path, notices: pathlib.Path, library: pathlib.Path, target: pathlib.Path) -> None:
    copy(EDEN / "LICENSE", target / "Eden.txt")
    copy(EDEN / "NOTICE", target / "Eden NOTICE.txt")
    copy(notices, target / "Eden THIRD-PARTY-NOTICES.txt")
    copy(library / "LICENSE", target / "Py4GW Reforged.txt")
    copy(native / "LICENSE", target / "Py4GW Reforged Native.txt")
    parts = native / "third_party"
    for name in ("freetype", "imgui", "pybind11"):
        found = next(path for path in (parts / name).iterdir() if path.name.upper().startswith("LICENSE"))
        copy(found, target / f"{name}.txt")
    # Not in the Native folder.
    for path in (HERE / "licenses").iterdir():
        copy(path, target / path.name)
    for path in (parts / "imgui" / "addons").glob("*/*"):
        if path.name.upper().startswith("LICENSE"):
            copy(path, target / f"{path.parent.name}.txt")


def main() -> None:
    library, native, embed, notices, out = (pathlib.Path(given).resolve() for given in sys.argv[1:6])
    if out.exists():
        sys.exit(f"{out} is there already: choose a new folder")
    copy(EDEN / "target" / "release" / "eden.exe", out / "eden.exe")
    (out / "README.txt").write_text(README, encoding="ascii", newline="\r\n")
    skip = shutil.ignore_patterns("__pycache__", "tests", "check.py", "matched.json")
    shutil.copytree(HERE / "adapter", out / "python" / "adapter", ignore=skip)
    runtime(embed, out / "python" / "runtime")
    reforged(library, out / "Py4GW_Reforged")
    licences(native, notices, library, out / "licenses")
    shutil.make_archive(str(out), "zip", out.parent, out.name)
    print(out.with_name(out.name + ".zip"))


if __name__ == "__main__":
    main()
