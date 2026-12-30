# Eden fork: Py4GW support

Read this first, then `docs/py4gw.md`: what is known so far and what is still open.

## Goal

Py4GW scripts work with Eden. Eden is a separate client written in Rust, so nothing that reads or hooks
`Gw.exe` works on it. Eden has to offer the game state and take commands, and Py4GW has to use that.

**No design is chosen yet.** Explain the options to the owner and agree on one before writing code.

## The projects

| project | where | what it is |
|---|---|---|
| Eden (this one) | here | the client. The original is `544449/eden` |
| Py4GW Reforged | `~/Py4GW_Reforged` | the Python library, widgets and bots |
| Py4GW Reforged Native | `~/Py4GW_Reforged_Native` | `Py4GW.dll`: 32-bit C++, loaded into `Gw.exe` |
| Py4GW Stealth | `~/Py4GW_Stealth` | a port of the library that works from outside `Gw.exe` |
| Kryta | `~/Documents/GitHub/Kryta` | the owner's Guild Wars server, used for tests |

Each has its own `AGENTS.md`. Read it before changing anything there, and change another project only when
asked to.

## Working with the owner

- A question is not a command: answer it and change nothing.
- Explain a design in plain words, one idea at a time, before offering choices.
- Bring something that works, tested by you. Do not hand over test steps for what you can test yourself.
- A passing test is not a working feature. Say what was seen working in Eden and what was not.
- Say short, true things. Do not guess: check the code.
- Use the game's own words (skill, effect), not another game's.
- The owner runs commits, pushes and other Git changes. Give the commands one at a time.

## Rules

- **Test on Kryta, not on the live game,** unless the owner asks for the live game.
- **Keep players' data private.** Eden never logs names, chat or passwords. A connection for scripts must not
  either, and must be reachable from this computer only.
- **Off by default.** Without the switch for it, Eden behaves as before.
- Never print Kryta's `tools/client/keys.txt`: it also holds the server's private key.
- Check both licences before copying code between projects. Eden is AGPL-3.0-or-later.
- Eden's author does not accept "botting or cheating" (`CONTRIBUTING.md`), so this work stays in the fork. Do not
  open a pull request to the original with it. Keep it on its own branch, so that `main` can follow the original.
- Eden's code rules and tests are in `CONTRIBUTING.md`. Comments mark Eden's own behaviour with `OURS`.

## Build and test

    cargo build --release -p eden-cli
    cargo fmt --all --check
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    VK_ICD_FILENAMES=none cargo test --workspace

Running Eden needs a Guild Wars installation (`Gw.dat` and `Gw.exe`), which it only reads.
How to start it on Kryta is in `docs/py4gw.md`.
