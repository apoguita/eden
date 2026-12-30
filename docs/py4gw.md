# Py4GW and Eden: starting notes

Written 2026-12-29 from Eden 0.261229.7 (`5d61211`). Py4GW Reforged runs in Eden: see "The design".
Installing it: [`py4gw-install.md`](py4gw-install.md).
Paths are under `crates/` unless they say otherwise.

## Why Py4GW cannot attach as it is

- Reforged is a 32-bit DLL that hooks `Gw.exe` and its Direct3D 9 drawing. Eden is a 64-bit program that draws with
  Vulkan.
- Stealth finds its data at addresses inside `Gw.exe`. Eden has its own data, laid out by Rust.

What can be kept is the top of Py4GW: the Python classes scripts call (`Agent`, `Player`, `Map`, `Party`,
`Skillbar`...). What has to be new is where those classes get their data and send their actions.

## What Eden has

| what | where |
|---|---|
| agents and how they move | `eden-client/src/world/` (`World`) |
| the running session: world, names, controlled agent, moves to send | `eden-session/src/session_world.rs` (`SessionWorld`, behind a lock) |
| inventory, party, skills, effects, chat | `eden-feeds/src/*_feed.rs` |
| path finding | `eden-pathing` |
| every order the client can send | `eden-orders/src/lib.rs` (`GameOrder`, `ItemOrder`, `TradeOrder`) |
| what the game windows ask of the session | `eden-feeds/src/world_request.rs` (`WorldRequest`) |
| where those requests are carried out | `eden-cli/src/shell.rs` (`follow_world_request`) |
| the client's rules on when an order may be sent | `eden-hud/src/world_ui/order_gate.rs` |
| a websocket server for programs on this computer | `eden-web/src/local_ws.rs` (`LocalHub`), used by `eden-session/src/web_feeds/livesplit.rs` |

- `LocalHub` listens on 127.0.0.1 only and sits behind a switch, but it only sends: what a client sends is read
  and dropped. Taking commands would have to be added.
- An order from a script should pass the same rules as a click. `order_gate` runs in `WorldUi::take_requests`, so
  an order put in after that point skips it. Moves do not go through it: they are queued with
  `SessionWorld::push_moves`.
- Only `eden-cli` puts the crates together, and each crate may name only some others. Read the head of
  `eden-link/src/lib.rs` and `eden-web/src/lib.rs` before choosing where new code goes.

## What Py4GW needs

- **The functions scripts reach the game through** are listed in `Py4GW_Reforged/stubs/*.pyi`, 45 files.
- **Drawing is the largest.** 250 Python files under `Py4GWCoreLib`, `Widgets` and `Bots` import `PyImGui`, far
  more than any other game module. Those windows are drawn inside `Gw.exe` today.
- **Reforged also reads game memory directly** in `Py4GWCoreLib/native_src/context`. None of that exists in Eden,
  so each class that uses it needs another source.
- **Some modules only make sense on `Gw.exe`**, such as `PyScanner`, which searches the program's memory.
- **Reforged already has a local connection**, `py4gw_bridge/`: JSON messages over TCP, each with a 4-byte length in
  front (`transport.py`). It is worth reading before inventing another message format.

## The design

Agreed with the owner on 2026-12-29:

- **Reforged is used as it is.** One Reforged folder serves `Gw.exe` and Eden, and nothing in it is changed.
- **Python runs inside Eden** (64-bit Python 3.13). There is no second program and no copy of the game's memory.
- **Eden takes the DLL's place.** `eden-python/adapter/` offers the DLL's modules (`PyAgent`, `PyMap`...) and its own
  version of the 28 files in `Py4GWCoreLib/native_src` that read the game's memory. An import hook puts them in.
- **What does not touch `Gw.exe` is the DLL's own code.** ImGui, the script and widget hosts, callbacks, console,
  settings, JSON, keys, mouse and overlay are built from the Reforged Native folder as one 64-bit module,
  `eden_py4gw`. Nothing of it is copied into this repository.
- **What Eden does not offer yet says so.** The names come from Reforged's own files, so all of them exist, and using
  one raises `NotOnEden`: "`PyImGui.begin` is not available on Eden yet". It does not give an invented value.

| part | where |
|---|---|
| starts Python, one call a frame | `eden-python/src/` |
| the 64-bit build of the DLL's sources | `eden-python/native/` |
| draws the scripts' windows, gives them mouse and keys | `eden-cli/src/script_windows.rs` |
| answers a script's questions in the middle of a frame | `eden-cli/src/python/answers.rs` |
| carries out a script's orders, by Eden's own rules | `eden-hud/src/world_ui/script_order.rs` |
| keeps what agents do, for `PyAgentEvents` | `eden-hud/src/world_ui/script_events.rs` |
| the record other game windows read | `eden-python/adapter/eden_shared.py` |
| fills in the frame, carries out the orders | `eden-cli/src/python.rs`, `Shell::script_frame` in `eden-cli/src/shell.rs` |
| what is known of an agent and the party | `eden-hud/src/world_ui/script_view.rs` |
| the script's start and the order of a frame | `eden-python/adapter/eden_boot.py` |
| Eden's versions of the DLL's modules | `eden-python/adapter/modules/` |
| Eden's versions of the 28 files | `eden-python/adapter/native_src/` |
| the 28 names, the import hook | `eden-python/adapter/importer.py` |

Each frame Eden hands over the map, the player, the party and the agents, and gets back the orders. As with the DLL,
no script runs before the first map or on a PvP map. A script's walk is the `Move` hotkey's walk.

There are three ways between a script and Eden, all inside the one program:

- **The frame's state:** map, camera, player, party and agents (`eden_state.now`).
- **Questions:** everything else is asked when a script wants it, once a frame (`eden_state.asked`), or as bytes for
  files, maps and skills (`eden_py4gw.bytes`).
- **Orders:** `eden_state.order(name, ...)`. They go out after the script's frame, through the same rules as a click.

### Building the native part

Once, and again after updating Reforged Native:

    cmake -S crates/eden-python/native -B target/py4gw -A x64 -DNATIVE=<Reforged Native folder>
    cmake --build target/py4gw --config Release

The result is `eden-python/adapter/lib/eden_py4gw.cp313-win_amd64.pyd`. Git leaves it out.

### Switching it on

It runs by itself when the folder `Py4GW_Reforged` is beside `eden.exe`, as in the release (`eden-python/pack.py`). The
option "Run Py4GW" turns it off from the next start. Without that folder it is off, unless the profile's `eden.toml`
says so:

    [python]
    enabled = true
    home = '<folder of 64-bit Python 3.13>'
    adapter = '<this repository>/crates/eden-python/adapter'
    reforged = '<Py4GW Reforged folder>'
    script = '<script>.py'   # may be left out
    widgets = true           # false: without the widget manager

Without `home` and `adapter`, Eden looks in `python/runtime` and `python/adapter` beside `eden.exe`. The script's lines
go to `python-console.txt` in the profile. They can hold names, so they are kept out of Eden's logs.

### After updating Reforged

    py -3.13 crates/eden-python/adapter/check.py <Reforged folder>

It lists new, removed and changed names and files since the last match. `--missing` lists every name of the DLL's
modules that is not on Eden yet. `--accept` makes this Reforged the new match (`matched.json`).

### Tests

    py -3.13 -B crates/eden-python/adapter/tests/test_check.py
    py -3.13 -B crates/eden-python/adapter/tests/test_adapter.py <Reforged folder>
    EDEN_TEST_PYTHON=<Python folder> EDEN_TEST_REFORGED=<Reforged folder> cargo test -p eden-python -- --ignored

### What was seen working

On 2026-12-29, with an unchanged copy of Reforged:

- **In the offline demo:** the widget manager with its usual widgets, HeroAI among them. The other 178 widgets were
  switched on one after another and only these failed: `PacketSnifferTester` and `AccountData` (not on Eden, below),
  and `UI_Listener` and `Native Button Test Harness` (faults in the files themselves: a function the DLL does not
  have, an index into a `bool`). Typing and clicking in a script's window,
  and a chat command of a script. The bots' windows opened. The table of the
  game's windows (`PyDialog.enumerate_available_dialogs`) with their titles.
- **On Kryta:** reading map, agents, bags, gold, titles, factions and characters; heights, travel portals and spawn
  points; targeting, walking, travelling to another outpost and back, equipping, unequipping and moving an item, an
  effect given and removed, online status, the storage window, chat lines and chat history, ping, listener switches.
  28 crossings of the doorway between 165 and 161 in a row.
  A route of Reforged's behaviour trees (`beautiful_pre_searing`'s way points): 164, on foot through 146 and 161, into
  165. No whole bot has finished a run: they fight, trade or wait for `Map.IsOutpost()`, which Kryta never makes true
  (below). `Farmer Hamnet Bot` travels to 165 and waits there for that reason.
- **With a simulated server** (invented map, foes and answers, no Eden window): the whole unchanged `Farmer Hamnet Bot`
  made its rounds through the adapter: travel, walk out, target, attack, skills, both foes dead, back to town. This
  shows that the calls it makes are there, not what a real server answers.
- **Checked by tests only.** Kryta's server does not answer these messages yet, and the demo has no server: attacking
  and skills on foes, heroes, pets, dialogs, merchants, quests, trade, party search, guild hall, faction, titles, return
  to outpost, hard mode. `adapter/tests/actions.txt` lists Reforged's own calls for them, the order the adapter makes
  and the message Eden sends. Two tests check the two halves. What a real server answers is not covered.

### Good to know

- **Settings are the DLL's settings.** Widgets save in the Reforged folder, so both clients share them.
- **The overlay opens a window of its own** over the whole desktop, which lets clicks through, as with the DLL.
  Drawings in the world are not hidden by what stands before them.
- **The shared record** carries the player's and the heroes' data to other game windows on this computer. Pets are
  not in it. Without an account name there is none.
- **Names and chat reach scripts, never Eden's logs.** The console file `python-console.txt` holds what scripts print.
- **Listeners are Eden's own options.** `PyListeners` and `Party.SetTickasToggle` set them only while scripts run:
  Eden saves the player's own value and returns to it when scripts end. Reforged's settings set all of them at its
  start, so with `widgets = true` its window decides. Eden has no option for `remove_cast_bar_minimum` and
  `skip_campaign_prompt`; they stay off.
- **An agent's box** (`width1`, `height1`) is its pick cylinder's radius and height. That these are the same numbers is
  Eden's assumption, not checked against `Gw.exe`.
- **A map just entered counts as loading** until Eden knows the player and the server named the instance (`409`). That
  message can be read a frame before its join; `ShellCore::told` keeps it, or scripts would wait for the map for good.
- **`PyAgentEvents`** starts with the first reader. Reforged's own combat queue is one.

### Not on Eden

`check.py --missing` lists every name. The larger groups:

- **Never:** what works on `Gw.exe` itself: `PyScanner`, `PyPacketSniffer`, reading or creating the game's own window
  frames (`PyUIManager`).
- **Not built:** friend list, guild, particles, recolouring agents, name obfuscator, game textures, travel to another
  guild's hall, answering a party search by `SearchPartyReply`, the character's id, the
  old ladder's numbers (0).
- **Getters that refuse** (`NotOnEden`), 9 of 304 called in the running Eden. Of `Agent`: `GetOvercast`, and the
  drawing details `GetAnimationType`, `GetGround`, `GetNameProperties`, `GetNameTagXYZ`, `GetTerrainNormalXYZ`,
  `GetTransmogNPCID`, `GetVisualEffects`; and `Player.GetPlayerUUID`. `Agent.GetOwnerID` answers for all but minions
  and spirits. Eden knows neither overcast nor whose a minion is, and a 0 would be a wrong answer. A script that calls
  one of these can stop there: elementalist and minion master builds among them.

## Starting Eden on Kryta

Seen working on 2026-12-29 with Eden 0.261229.5: login, character list, entering a map. This version has not been
tried yet.

Start the server from the Kryta folder with `target/debug/kryta-supervisor.exe`, unless it already runs. It uses
ports 6112 (login), 6113 (world), 6601 (portal) and 6602 (panel).

Put an `eden.toml` in a profile folder of its own, outside this repository:

    [paths]
    gw_dat = '<Guild Wars folder>\Gw.dat'
    gw_exe = '<Guild Wars folder>\Gw.exe'

    [data]
    source = "gw-dat"

    [servers]
    auth = "127.0.0.1"
    portal = "http://127.0.0.1:6601"
    file = ["127.0.0.1"]
    key_file = '<Kryta folder>\tools\client\keys.txt'

    [prefs]
    EdenPartyBroadcast = 0
    EdenFavorAutoCheck = 0

Then, in Git Bash:

    EDEN_FLOW=live target/release/eden.exe --profile '<profile folder>' -email <account>

- **Without `EDEN_FLOW=live`, Eden opens an offline demo** when it is given arguments.
- **`EDEN_LIVE_JOURNAL=<file>`** writes one line per message: its number, direction, length and whether Eden handled
  it.
- **`EdenPartyBroadcast`** is on by default. It sends party searches and nearby players' names to
  `party.gwtoolbox.com`.
- **`EdenFavorAutoCheck`** is on by default. It sends `/favor` every 30 seconds, which Kryta does not know.
- The account's portal token has to be a GUID.

What differs on Kryta:

- Kryta names every map explorable in `409` (`game/src/Server/Packets/InstancePackets.rs`, `instance_load_info`), so
  `Map.IsExplorable()` is true in Ascalon City. Eden reports what the server says.
  Kryta's own recordings (`recordings/client`, header 410) have the real server's value: 0 for the outposts 164 and
  165, 1 for 145, 146 and 161. For 148 they hold both, 0 mostly.
- Colours in the server's chat lines show as text, such as `<c=@Warning>`. The original client draws them.
- Kryta's custom maps and titles reach the original client through `Kryta.dll`, which Eden cannot load.
- An empty "would like to trade with you" window can appear on entering a map. That was a fault of Kryta, fixed in its
  code but not yet running on the server.

Two changes to Eden were proposed to the owner and not decided: a command-line switch for the server's key, and
connecting at once when `-authsrv` is given. They would replace the `eden.toml` and `EDEN_FLOW` above.
