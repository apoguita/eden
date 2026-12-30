# Installing Eden with Py4GW Reforged

For Windows. Eden runs Py4GW Reforged by itself: there is no `Py4GW.dll`, no launcher and no `Gw.exe` running.

**Fighting, skills, dialogs and trading have not been tested on a server yet**, and nothing has been tested on the
live game. What was seen working is in [`py4gw.md`](py4gw.md).

## The ready-made release

There is nothing to install and no file to edit: Python and Reforged are inside.

1. Download `Eden-Py4GW.zip` from the [releases page](https://github.com/apoguita/eden/releases) and extract all of it
   into a folder of its own, not into "Program Files".
2. Double click `eden.exe`. Windows warns before the first start, because it is not signed: choose "More info", then
   "Run anyway". The first time, Eden asks how to set it up: "Install Eden" keeps its settings in
   `%LOCALAPPDATA%\eden`, "Portable" in `EdenData` beside `eden.exe`. Py4GW works with both.
3. Log in. Py4GW starts when you enter the first map, but not on a PvP map.

**To play without Py4GW,** untick "Run Py4GW" in Eden's Options and start Eden again. Reforged is the folder
`Py4GW_Reforged` beside `eden.exe`, and can be updated there. Scripts' errors are in `python-console.txt` in Eden's settings folder.

The rest of this page is for building it yourself.

## 1. What to install first

- **Guild Wars.** Eden reads `Gw.dat` and `Gw.exe` and never changes them.
- **[Git](https://git-scm.com)** and **[Rust](https://rustup.rs)**.
- **Visual Studio 2022**, or its Build Tools, with "Desktop development with C++".
- **[CMake](https://cmake.org/download/)** 3.24 or newer.
- **[Python 3.13, 64-bit](https://www.python.org/downloads/)**. The 32-bit Python that Reforged uses with `Gw.exe`
  does not work here. Both can be installed side by side. Reforged needs no extra packages.

To find the folder of the 64-bit Python, for steps 3 and 4:

    py -3.13-64 -c "import sys; print(sys.base_prefix)"

## 2. Download

In PowerShell, in the folder where the three projects should go:

    git clone https://github.com/apoguita/eden.git
    git clone https://github.com/apoguita/Py4GW_Reforged.git
    git clone https://github.com/apoguita/Py4GW_Reforged_Native.git
    git clone https://github.com/pybind/pybind11.git Py4GW_Reforged_Native/third_party/pybind11
    git -C Py4GW_Reforged_Native/third_party/pybind11 checkout d03662f0984f652b60e7ddce53d3868002275197

The last two lines fetch `pybind11`, which a download of Reforged Native leaves empty.

A Reforged folder you already have works too. Eden does not change its code, but widgets save their settings in it.

## 3. Build

    cd eden
    cargo build --release -p eden-cli
    cmake -S crates/eden-python/native -B target/py4gw -A x64 "-DNATIVE=../Py4GW_Reforged_Native" "-DPython_ROOT_DIR=<64-bit Python folder>"
    cmake --build target/py4gw --config Release

This makes two files:

- `target\release\eden.exe`
- `crates\eden-python\adapter\lib\eden_py4gw.cp313-win_amd64.pyd`

## 4. Switch Python on

1. Double click `target\release\eden.exe` once, finish its setup and close it. This makes Eden's settings file:
   `%LOCALAPPDATA%\eden\eden.toml`.
2. Open that file in Notepad and add this at the end, with your own folders. Keep the single quotes.

       [python]
       enabled = true
       home = '<64-bit Python folder>'
       adapter = '<eden folder>\crates\eden-python\adapter'
       reforged = '<Py4GW_Reforged folder>'

Two more lines may be added below them:

- `script = '<full path>.py'` starts this script too.
- `widgets = false` leaves the widget manager out.

## 5. Start

Double click `eden.exe` and log in. Reforged starts when you enter the first map, but not on a PvP map. Widgets that
are enabled in the Reforged folder start by themselves.

To switch Python off, set `enabled = false`. Eden then behaves as without Py4GW.

## If it does not work

- **Scripts' output and errors** are in `python-console.txt`, beside `eden.toml`. It can hold character names: look
  through it before you send it to anyone.
- **Nothing starts:** check the folders in `[python]`. `home` must hold `python313.dll`, and the `.pyd` file of step 3
  must be there.
- **CMake finds no Python, or the wrong one:** delete the folder `target\py4gw` and run both `cmake` lines again with
  the 64-bit folder in `-DPython_ROOT_DIR`.

## Making the release

After step 3, with python.org's "Windows embeddable package (64-bit)" of the same version as your Python, and
`THIRD-PARTY-NOTICES.txt` of the original Eden's release:

    py -3.13-64 crates/eden-python/pack.py <Py4GW_Reforged> <Py4GW_Reforged_Native> <embeddable zip> <THIRD-PARTY-NOTICES.txt> <new folder>\Eden-Py4GW

It makes the folder and `Eden-Py4GW.zip` beside it. Of Reforged it takes only what Git holds, and it stops when that
has changes that are not committed.

## Updating

- **Reforged:** update its folder. Then `py -3.13-64 crates/eden-python/adapter/check.py <Py4GW_Reforged folder>`
  lists what changed that Eden's adapter may have to follow.
- **Reforged Native:** update its folder and run the last `cmake` line of step 3 again.
- **Eden:** update its folder and run step 3 again.
