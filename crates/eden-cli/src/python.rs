//! OURS: the Python script of `[python]` in `eden.toml` (`docs/py4gw.md`).
//!
//! It runs when the folder `Py4GW_Reforged` is beside `eden.exe`, as in the
//! release with Py4GW, or with `enabled = true`; the option "Run Py4GW" turns
//! either off. Otherwise nothing of Python is loaded.

mod answers;

use std::path::Path;
use std::sync::Mutex;
use std::time::Instant;

use eden_client::setup::settings::{PythonSettings, SETTINGS_FILE, Settings};
use eden_client::world::{Altitude, NoGround, WorldSnapshot};
use eden_python::{
    Agent, AgentKind, Camera, Config, Drawing, Living, Map, Me, Order, Party, Player, Scripts,
    State,
};

use crate::map_view::MapView;
use crate::script_windows::WindowInput;
use crate::ui_flow::session_world::SessionWorld;

/// The script's lines, in the profile and not in its logs folder: they may
/// hold names, and a bug report takes the logs.
const CONSOLE_FILE: &str = "python-console.txt";

/// The library's folder beside `eden.exe`.
const REFORGED: &str = "Py4GW_Reforged";

/// Where the script stands.
#[derive(Debug)]
enum Stage {
    /// Switched off, or stopped by an error.
    Off,
    /// Python starts at the first map.
    Waiting(Config),
    Running(Scripts),
}

/// The account that signed in, for the scripts' settings only. Never logged.
static ACCOUNT: Mutex<String> = Mutex::new(String::new());

/// The login screen signs in with this account.
pub(crate) fn signs_in(account: &str) {
    if let Ok(mut kept) = ACCOUNT.lock() {
        account.clone_into(&mut kept);
    }
}

/// The script of this run.
#[derive(Debug)]
pub(crate) struct ScriptHost {
    stage: Stage,
    since: Instant,
    /// The agents' rows, kept between frames.
    rows: WorldSnapshot,
    /// What the mouse and keys did, for the script's windows.
    input: WindowInput,
    /// The game's files a script read.
    files: answers::Files,
}

/// What to run; `None` when it is off. `root` is the profile, `program` Eden's
/// own folder: what `[python]` does not name is looked for there.
fn config(python: &PythonSettings, root: &Path, program: &Path) -> Option<Result<Config, String>> {
    let library = program.join(REFORGED);
    let shipped = library.join("Py4GWCoreLib").join("__init__.py").is_file();
    if python.refused || !(python.enabled || shipped) {
        return None;
    }
    let beside = program.join("python");
    let build = || {
        Ok(Config {
            home: python
                .home
                .as_ref()
                .map_or_else(|| beside.join("runtime"), |p| root.join(p)),
            adapter: python
                .adapter
                .as_ref()
                .map_or_else(|| beside.join("adapter"), |p| root.join(p)),
            reforged: match &python.reforged {
                Some(path) => root.join(path),
                None if shipped => library.clone(),
                None => return Err("[python] reforged is not set".to_owned()),
            },
            script: python.script.as_ref().map(|p| root.join(p)),
            widgets: !python.no_widgets,
            console: root.join(CONSOLE_FILE),
        })
    };
    Some(build())
}

impl ScriptHost {
    /// The profile's `[python]`.
    pub(crate) fn from_profile() -> Self {
        let stage = match profile_config() {
            None => Stage::Off,
            Some(Ok(config)) => {
                crate::report(&format_args!(
                    "python: switched on, starts at the first map"
                ));
                Stage::Waiting(config)
            }
            Some(Err(why)) => {
                crate::report(&format_args!("python: {why}"));
                Stage::Off
            }
        };
        Self {
            stage,
            since: Instant::now(),
            rows: WorldSnapshot::default(),
            input: WindowInput::default(),
            files: None,
        }
    }

    /// Whether a script runs or waits for a map.
    pub(crate) const fn on(&self) -> bool {
        !matches!(self.stage, Stage::Off)
    }

    /// The window's input before the game's: the script's windows take theirs.
    /// `scale` is the pixels in a point.
    pub(crate) fn input(&mut self, input: &mut egui::RawInput, scale: f32) {
        if matches!(self.stage, Stage::Running(_)) {
            self.input.take(input, scale);
        }
    }

    /// See [`WindowInput::note_game_key`].
    pub(crate) fn note_game_key(&mut self, event: &eden_platform::GameKeyboard) {
        if matches!(self.stage, Stage::Running(_)) {
            self.input.note_game_key(event);
        }
    }

    /// See [`WindowInput::takes_keys`].
    pub(crate) const fn takes_keys(&self) -> bool {
        self.input.takes_keys()
    }

    /// See [`WindowInput::takes_mouse`].
    pub(crate) const fn takes_mouse(&self) -> bool {
        self.input.takes_mouse()
    }

    /// Eden closes.
    pub(crate) fn end(&mut self) {
        self.stage = Stage::Off;
    }

    /// One frame of the script, its windows shown on `ctx`, `size` in pixels.
    /// `None` outside a map. An error of the adapter ends it; the script's own
    /// errors are in its console file. `view` answers its questions.
    pub(crate) fn frame(
        &mut self,
        state: Option<&State>,
        view: Option<&mut MapView>,
        ctx: &egui::Context,
        window: Option<&eden_platform::WindowTarget>,
        size: eden_platform::SurfaceSize,
    ) -> Vec<Order> {
        if let Stage::Waiting(config) = &self.stage
            && state.is_some()
        {
            let player = Player {
                account: ACCOUNT.lock().map_or_default(|kept| kept.clone()),
                window: handle(window),
            };
            match Scripts::start(config, &player) {
                Ok(scripts) => {
                    crate::report(&format_args!("python: started"));
                    self.stage = Stage::Running(scripts);
                }
                Err(why) => return self.stop(&why, ctx),
            }
        }
        let Stage::Running(scripts) = &self.stage else {
            return Vec::new();
        };
        match scripts.frame(
            state,
            &self.input.screen(size),
            &answers::Answers::new(view, &mut self.files),
        ) {
            Ok(frame) => {
                self.input.show(ctx, &frame.drawing);
                frame.orders
            }
            Err(why) => self.stop(&why, ctx),
        }
    }

    fn stop(&mut self, why: &eden_python::Error, ctx: &egui::Context) -> Vec<Order> {
        self.input.show(ctx, &Drawing::default());
        // An adapter's error may quote the script's data: not for the log.
        if matches!(why, eden_python::Error::Adapter(_)) {
            crate::report(&format_args!("python: stopped, the adapter failed"));
        } else {
            crate::report(&format_args!("python: not started: {why}"));
        }
        self.stage = Stage::Off;
        // The options the script held are the player's again.
        vec![Order::Do("listeners_back".to_owned(), Vec::new())]
    }
}

/// The window's `HWND`; 0 without one.
fn handle(window: Option<&eden_platform::WindowTarget>) -> isize {
    #[cfg(windows)]
    return window
        .and_then(eden_platform::WindowTarget::win32_handle)
        .unwrap_or_default();
    #[cfg(not(windows))]
    return window.map_or(0, |_| 0);
}

/// [`config`] of the resolved profile.
fn profile_config() -> Option<Result<Config, String>> {
    let file = crate::launcher::profile::data_file(SETTINGS_FILE)?;
    // No file yet: a first start.
    let settings = Settings::load(&file).ok()?.unwrap_or_default();
    let program = std::env::current_exe().ok()?;
    config(&settings.python(), file.parent()?, program.parent()?)
}

/// What is known of an agent only while it is drawn: its state and weapon, and
/// its model's size.
type Drawn = (Option<(u32, u8)>, Option<[f32; 2]>);

fn drawn_agents(view: &MapView, rows: &WorldSnapshot) -> std::collections::BTreeMap<u32, Drawn> {
    use crate::agent_view::api::{agent_size, agent_state};
    let content = view.content.as_ref();
    rows.agents
        .iter()
        .map(|row| row.id.0)
        .map(|id| (id, (agent_state(content, id), agent_size(content, id))))
        .collect()
}

/// This frame for the script; `None` until the instance is entered.
pub(crate) fn state(
    host: &mut ScriptHost,
    view: &mut MapView,
    world: &SessionWorld,
    mission: u32,
    outpost: bool,
) -> Option<State> {
    let rows = &mut host.rows;
    let pick = crate::agent_view::api::map_pick(view.content.as_ref());
    // Where Eden's own agents stand, once the map is loaded.
    let ground = pick.map(eden_client::agent_ground::AgentGround::new);
    let ground: &dyn Altitude = ground.as_ref().map_or(&NoGround, |ground| ground);
    world.with_world(|w| w.snapshot_into(ground, rows))?;
    let flags = u16::try_from(mission)
        .ok()
        .and_then(|m| crate::ui_pregame::exe_tables().0.kind_flags(m))
        .map(|(_, flags)| flags);
    let icons = u16::try_from(mission)
        .ok()
        .and_then(|m| crate::ui_pregame::exe_tables().0.world_map(m))
        .map(|(_, [[a, b, c, d], [e, f, g, h]])| [a, b, c, d, e, f, g, h]);
    let rect = pick.map(eden_client::pick::MapPick::map_rect);
    let camera = view
        .script_camera()
        .map(|(eye, target, fov)| Camera { eye, target, fov });
    let rows = &host.rows;
    let drawn = drawn_agents(view, rows);
    // A map just entered has no player yet: still loading for a script.
    let known = view.world_ui(|ui, _, _| ui.observer() || ui.script_player().is_some())?;
    if !known {
        return None;
    }
    view.world_ui(|ui, _, _| State {
        tick: u64::try_from(host.since.elapsed().as_millis()).unwrap_or(u64::MAX),
        typed: ui.take_script_lines(),
        events: ui
            .take_script_events()
            .iter()
            .map(|e| (e.feed, [e.id, e.agent, e.other, e.value]))
            .collect(),
        map: Map {
            id: mission,
            outpost,
            observing: ui.observer(),
            uptime: rows.time_ms,
            flags,
            cinematic: ui.cinematic_playing(),
            rect,
            icons,
        },
        camera,
        me: ui
            .script_player()
            .map(|(agent, player)| Me { agent, player }),
        party: ui.script_party().map(|party| Party {
            hard_mode: party.hard_mode,
            players: party.players,
        }),
        agents: rows
            .agents
            .iter()
            .filter_map(|row| {
                Some(Agent {
                    id: row.id.0,
                    model: row.model_id,
                    kind: match row.kind {
                        eden_client::world::AgentKind::Living => {
                            let known = ui.script_agent(row.id.0);
                            AgentKind::Living(Living {
                                allegiance: known.allegiance,
                                hp: known.health.cur,
                                max_hp: known.health.max,
                                status: known.health.status,
                                level: known.health.level,
                                team: known.team,
                                regen: known.health.rate,
                                skill: known.skill,
                                professions: known.professions,
                                energy: known.energy.map(|e| (e.cur, e.max, e.rate)),
                                state: drawn.get(&row.id.0).and_then(|drawn| drawn.0),
                                boss: known.boss,
                                combo: known.combo,
                                attack: known.attack,
                            })
                        }
                        eden_client::world::AgentKind::Gadget(_) => AgentKind::Gadget,
                        eden_client::world::AgentKind::Item => AgentKind::Item,
                        eden_client::world::AgentKind::Other(_) => return None,
                    },
                    at: [row.point.x, row.point.y],
                    plane: row.point.plane,
                    z: row.z,
                    facing: row.facing,
                    velocity: row.velocity,
                    moving: row.moving,
                    size: drawn.get(&row.id.0).and_then(|drawn| drawn.1),
                })
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{PythonSettings, config};

    fn on() -> PythonSettings {
        PythonSettings {
            enabled: true,
            reforged: Some(PathBuf::from("reforged")),
            script: Some(PathBuf::from("bot.py")),
            ..PythonSettings::default()
        }
    }

    #[test]
    fn off_without_the_switch() {
        let off = PythonSettings {
            enabled: false,
            ..on()
        };
        assert_eq!(config(&off, Path::new("p"), Path::new("e")), None);
    }

    #[test]
    fn paths_are_under_the_profile_and_python_beside_eden() {
        let found = config(&on(), Path::new("p"), Path::new("e"))
            .expect("on")
            .expect("whole");
        assert_eq!(found.script, Some(Path::new("p").join("bot.py")));
        assert!(found.widgets);
        assert_eq!(found.adapter, Path::new("e").join("python").join("adapter"));
        assert_eq!(found.home, Path::new("e").join("python").join("runtime"));
        assert_eq!(found.console, Path::new("p").join("python-console.txt"));
    }

    #[test]
    fn a_missing_key_is_named() {
        let settings = PythonSettings {
            reforged: None,
            ..on()
        };
        assert_eq!(
            config(&settings, Path::new("p"), Path::new("e")),
            Some(Err("[python] reforged is not set".to_owned()))
        );
    }

    /// The release with Py4GW: nothing is written in `eden.toml`.
    #[test]
    fn the_library_beside_eden_is_found_and_can_be_turned_off() {
        let program = std::env::temp_dir().join(format!("eden-py4gw-{}", std::process::id()));
        let library = program.join("Py4GW_Reforged");
        let core = library.join("Py4GWCoreLib");
        std::fs::create_dir_all(&core).expect("a folder");
        std::fs::write(core.join("__init__.py"), "").expect("a file");
        let bare = PythonSettings::default();
        let found = config(&bare, Path::new("p"), &program);
        let refused = PythonSettings {
            refused: true,
            ..on()
        };
        let off = config(&refused, Path::new("p"), &program);
        std::fs::remove_dir_all(&program).expect("removed");
        assert_eq!(found.expect("on").expect("whole").reforged, library);
        assert_eq!(off, None);
    }
}
