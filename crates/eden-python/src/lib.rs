//! OURS: Python inside Eden, for `Py4GW` scripts (`docs/py4gw.md`).
//!
//! Eden drives it: once a frame [`Scripts::frame`] hands over what the game
//! shows ([`State`]) and gets back what the script asks for ([`Order`]) and
//! what its windows show ([`Drawing`]). The
//! Python half is `adapter/`, beside this crate's sources.
//!
//! `python313.dll` is loaded when a script is switched on, so Eden starts
//! without Python installed. Windows only.

use std::path::{Path, PathBuf};

mod json;
#[cfg(windows)]
mod runtime;
mod state;
mod windows;
mod world;

pub use json::Json;
pub use state::{Agent, AgentKind, Camera, Living, Map, Me, Order, Party, State};
pub use windows::{Drawing, Input, Mesh, Screen, Texture, Vertex};
pub use world::World;

/// What a frame of the script gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// What it asks Eden to do.
    pub orders: Vec<Order>,
    /// What its windows show.
    pub drawing: Drawing,
}

/// What to run, and with what.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The folder of 64-bit Python 3.13 (`python313.dll`, `Lib`).
    pub home: PathBuf,
    /// The adapter's folder (`eden_boot.py`).
    pub adapter: PathBuf,
    /// The `Py4GW` Reforged folder, used as it is.
    pub reforged: PathBuf,
    /// The script to start with; `None`: the one `Py4GW.ini` names, if any, or
    /// one picked in the console.
    pub script: Option<PathBuf>,
    /// Whether `Py4GW`'s widget manager runs.
    pub widgets: bool,
    /// The file the script's lines go to.
    pub console: PathBuf,
}

/// Why no script runs.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// Not on this system.
    #[error("scripts run on Windows only")]
    NotHere,
    /// A file or folder of [`Config`] is not there.
    #[error("no {what} at {}", path.display())]
    Missing {
        /// What it is.
        what: &'static str,
        /// Where it was looked for.
        path: PathBuf,
    },
    /// The library did not load (a 32-bit Python does not).
    #[error("{} did not load (Windows error {code}); Eden needs 64-bit Python 3.13", path.display())]
    Library {
        /// The library.
        path: PathBuf,
        /// `GetLastError`.
        code: u32,
    },
    /// The library lacks a function.
    #[error("the Python library has no {0}")]
    Symbol(&'static str),
    /// A path or text Python cannot take.
    #[error("not usable by Python: {0}")]
    Text(String),
    /// The adapter raised.
    #[error("the adapter failed: {0}")]
    Adapter(String),
}

/// `CMakeLists.txt`'s module.
const NATIVE: &str = "eden_py4gw.cp313-win_amd64.pyd";

/// Who plays, and where. No `Debug`: the account's name is never logged.
#[derive(Clone, Default)]
#[allow(missing_debug_implementations, reason = "the account's name")]
pub struct Player {
    /// The account's name: `Py4GW` keeps its settings under it.
    pub account: String,
    /// Eden's window (`HWND`), 0 for none.
    pub window: isize,
}

impl Config {
    /// Fails on the first part that is not there.
    fn check(&self) -> Result<(), Error> {
        let parts = [
            ("python313.dll", self.home.join("python313.dll")),
            ("adapter", self.adapter.join("eden_boot.py")),
            (
                "built part of Py4GW (native/CMakeLists.txt)",
                self.adapter.join("lib").join(NATIVE),
            ),
            (
                "Py4GW Reforged library",
                self.reforged.join("Py4GWCoreLib").join("__init__.py"),
            ),
        ];
        let script = self.script.clone().map(|path| ("script", path));
        for (what, path) in parts.into_iter().chain(script) {
            if !path.is_file() {
                return Err(Error::Missing { what, path });
            }
        }
        Ok(())
    }

    /// `eden_boot.start`'s options.
    fn options(&self, player: &Player) -> Result<String, Error> {
        let text = |path: &Path| {
            path.to_str()
                .map(json::string)
                .ok_or_else(|| Error::Text(path.display().to_string()))
        };
        Ok(format!(
            "{{\"reforged\":{},\"script\":{},\"console\":{},\"widgets\":{},\"account\":{},\"window\":{},\"world\":{}}}",
            text(&self.reforged)?,
            self.script
                .as_deref()
                .map_or_else(|| Ok("null".to_owned()), text)?,
            text(&self.console)?,
            self.widgets,
            json::string(&player.account),
            player.window,
            world::table()
        ))
    }
}

/// The running Python. It stays on the thread that started it.
#[derive(Debug)]
pub struct Scripts {
    #[cfg(windows)]
    python: runtime::Python,
}

impl Scripts {
    /// Starts Python. The library and the script load at the first map.
    ///
    /// # Errors
    ///
    /// When a part of `config` is not there or Python does not start.
    pub fn start(config: &Config, player: &Player) -> Result<Self, Error> {
        #[cfg(not(windows))]
        {
            let _unused = (config, player);
            Err(Error::NotHere)
        }
        #[cfg(windows)]
        {
            config.check()?;
            let python = runtime::Python::start(&config.home, &config.adapter)?;
            python.call("start", &config.options(player)?)?;
            Ok(Self { python })
        }
    }

    /// One frame: `state` is `None` outside a map; `screen` is the window and
    /// its input; `world` answers what the script asks in between.
    ///
    /// # Errors
    ///
    /// When the adapter itself raises. A script's own errors go to the console
    /// file and stop the script.
    pub fn frame(
        &self,
        state: Option<&State>,
        screen: &Screen,
        world: &dyn World,
    ) -> Result<Frame, Error> {
        let text = format!(
            "{{\"state\":{},\"screen\":{}}}",
            Json::from(state.map(State::json)),
            screen.json()
        );
        #[cfg(not(windows))]
        {
            let _unused = (text, world);
            Err(Error::NotHere)
        }
        #[cfg(windows)]
        {
            // The orders' length in four bytes, the orders, the drawing.
            let answer = world::during(world, || self.python.call("frame", &text))?;
            let parts = answer.split_first_chunk::<4>().and_then(|(length, rest)| {
                let length = usize::try_from(u32::from_le_bytes(*length)).ok()?;
                rest.split_at_checked(length)
            });
            let (orders, drawing) =
                parts.ok_or_else(|| Error::Adapter("the answer is not readable".to_owned()))?;
            Ok(Frame {
                orders: String::from_utf8_lossy(orders)
                    .lines()
                    .map(Order::parse)
                    .collect::<Result<_, _>>()?,
                drawing: Drawing::parse(drawing)?,
            })
        }
    }
}

impl Drop for Scripts {
    /// The scripts end and settings not yet written are written. Python itself
    /// stays loaded until Eden's end.
    fn drop(&mut self) {
        #[cfg(windows)]
        let _ended = self.python.call("stop", "");
    }
}
