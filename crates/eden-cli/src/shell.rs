//! One process, one window, one session:
//! the shell owns the session flow ([`FlowHost`]) and hosts either the
//! pregame screens ([`UiDemo`] over `PregameContent`) or the map viewer
//! ([`MapView`]) on the same window, switching between frames.
//!
//! **What a switch rebuilds**: both are `eden_platform::SurfaceHandler`s, and
//! the hosted handler is dropped before the other is built on the same
//! window. The client does the same in one window. **The renderer is not
//! rebuilt**: the client creates its device once, so the old host's
//! `eden_render::WindowUi` goes to the new one, which keeps its device, surface
//! and swapchain and rebuilds only its own parts (`WindowUi::add_scene` /
//! `drop_scene`; a new device was ~0.8 s of world entry). The session survives
//! because the shell, not the screens, owns it: rebuilt screens take it back
//! with a [`SessionResume`] (roster and stage).
//!
//! **The path**: Play → `StoC 405` (`FlowStage::InWorld`) → the map loads on
//! a worker under the screens' loading screen, its bar fed the load's
//! reading → the viewer takes the window, and the loading screen fades out
//! over the world's first frames (`crate::loading`). The screens' engine
//! caches go with the window (`SceneCache`): to the world's game layer, and back.
//! The way back is the world's logout dialog ([`crate::world_ui`]) : its
//! Character Select is [`FlowCommand::LeaveWorld`] (`CtoS 8`, the server's
//! close, character select on the same account link), its Log Out signs out.
//! The window's close exits, in the world too, as retail's Alt+F4 does, after
//! Log Out's goodbye ([`FlowHost::goodbye`], on the host's drop). A session
//! that ends under the world (a game or account failure) brings the screens
//! back at the login screen. A redirect (`StoC 421`, every in-game map change)
//! keeps the world: the viewer loads the next instance's map in place under the
//! join's loading screen.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::process::ExitCode;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use eden_client::PregameCharacters;
use eden_client::friends::FriendTable;
use eden_client::session::flow::{
    AccountId, AccountPrefs, FlowStage, FlowUpdate, GameJoin, MapEntry, PrefsBlob,
};
use eden_platform::{
    CloseDecision, FrameOutput, GameKeyboard, SurfaceHandler, SurfaceSize, WindowTarget,
};
use eden_ui::game::screens::PregameModel;

use crate::loading;
use crate::map_load;
use crate::map_load::content::MapContent;
use crate::map_view::{MapLoaders, MapView};
use crate::ui_demo::overlay::GameOverlay;
use crate::ui_demo::{SceneCache, UiDemo, WindowSpec, archive_present, millis, window_config};
use crate::ui_flow::{
    self, FlowCommand, FlowHost, FlowMode, LaunchSlot, PlayedSlot, RerollSlot, SessionInbox,
    SessionLink, SessionResume, SessionUpdate, StatusSlot,
};
use crate::world_ui::{WorldRequest, WorldUi};

/// How often the shell looks at the session and a world load while nothing
/// else wakes the window.
const POLL: Duration = Duration::from_millis(50);

/// District counts kept until the world takes them (Eden's bound).
const MAX_DISTRICT_COUNTS: usize = 16;

/// Where the session is, as the shell hosts it.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Place {
    /// The screens are hosted.
    Pregame,
    /// `StoC 405` arrived: the map loads; the screens (their loading screen)
    /// are still hosted.
    LoadingWorld(MapEntry),
    /// The viewer is hosted.
    World(MapEntry),
}

/// What the shell does after an update or a load.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    /// Load this map on a worker.
    LoadWorld(MapEntry),
    /// The map loaded: the viewer takes the window.
    ShowWorld,
    /// The world is over: the screens take the window back, rebuilt where the
    /// session stands ([`ShellCore::resume`]).
    ShowScreens,
    /// The server moved the player to another instance (`StoC 421`): the
    /// viewer stays and loads this map in place.
    SwitchMap(MapEntry),
    /// The session left the world while its map was loading: the load goes
    /// (and is told to stop).
    DropLoad,
}

/// The shell's decisions, apart from any window: what an update or a load
/// means for what is hosted.
#[derive(Debug)]
struct ShellCore {
    place: Place,
    /// The last roster the server sent, for screens rebuilt after the world.
    roster: Option<Arc<PregameCharacters>>,
    /// The flow's stage, as its updates said.
    stage: FlowStage,
    /// `LeaveWorld` went out for this world (a second ask sends nothing).
    leaving: bool,
    /// The last join: the loading screen the world fades out is built from it.
    join: Option<GameJoin>,
    /// The mission and mission map kind of the last join's `409`
    /// ([`ShellCore::instance`]).
    loaded: Option<(u32, u32)>,
    /// OURS: the last `409` for scripts, and how many came since the last join.
    /// It may be read a frame before its join, which then must not drop it.
    told: Option<(u32, u32)>,
    told_since_join: u32,
    /// The last map-load reading the screens were given.
    progress: Option<f32>,
    /// The login's account prefs blob (`AtoC 22`, read only): the world's
    /// and rebuilt screens' Options model import it (`crate::options`).
    account_prefs: Option<AccountPrefs>,
    /// The account windows' rows once a map changed them this login (the
    /// client's window layout outlives a map): the next map's world takes
    /// them over the login blob's. A new login clears them.
    account_windows: Option<eden_ui::game::LayoutFile>,
    /// The logged-in account (`FlowUpdate::Account`): the chat on disk's key
    /// (`crate::chat_feed::disk`). Never logged.
    account: Option<AccountId>,
    /// The playing character's prefs blob (`StoC 181`) and its key, until the
    /// world's Options model takes it.
    char_prefs: Option<(String, PrefsBlob)>,
    /// The friend table, kept for the session from the login's feed: the
    /// world's friends window reads it.
    friends: FriendTable,
    /// The current territory: the account join's request
    /// territory, then each redirect's (`GameJoin::territory`).
    territory: i32,
    /// District counts (`AtoC 26`) until the world's district lists take
    /// them (bounded by the flow's own queue).
    district_counts: Vec<eden_client::maps::world_map::district::counts::CountReport>,
    /// `AtoC 12` whispers until the world's chat takes them (at most
    /// [`MAX_WHISPERS`], the oldest dropped).
    whispers: Vec<eden_client::friends::whisper::IncomingWhisper>,
    /// `AtoC 13` system texts until the world's chat takes them (as
    /// `whispers`).
    system_texts: Vec<eden_client::chat::system_text::SystemText>,
    /// A refused in-game redirect (its net error and what it asked for) until
    /// the world's UI shows it.
    redirect_refused: Option<(u32, eden_client::session::play::InstanceAsk)>,
}

/// Whispers kept for the world's chat (Eden's bound).
const MAX_WHISPERS: usize = 64;

impl ShellCore {
    /// The session's mission and mission map kind: the last join's `409`'s
    /// once it arrived, else the join's own (a redirect into a guild match
    /// names the guild hall; its `409` names the battle).
    fn instance(&self) -> Option<(u32, Option<u32>)> {
        let join = self.join?;
        Some(
            self.loaded
                .map_or((join.map_id, join.mission_map), |(mission, map)| {
                    (mission, Some(map))
                }),
        )
    }

    /// OURS: for scripts, the mission and whether it is an outpost, once this
    /// instance's `409` said so. `None` until then: a script is not told a
    /// guess. The offline flow has no `409`; `offline` is its view's answer.
    fn entered(&self, offline: Option<bool>) -> Option<(u32, bool)> {
        let join = self.join?;
        match self.told {
            Some((mission, eden_client::instance::OUTPOST)) => Some((mission, true)),
            Some((mission, eden_client::instance::EXPLORABLE)) => Some((mission, false)),
            Some(_) => None,
            None => offline.map(|outpost| (join.map_id, outpost)),
        }
    }

    /// The next instance's join: the last one's `409` goes. OURS: for the
    /// scripts it goes only when it is not this instance's already.
    fn joined(&mut self, join: GameJoin) {
        // One `409` is the last join's; a second is already this one's.
        let last = u32::from(self.join.is_some());
        self.told_since_join = self.told_since_join.saturating_sub(last).min(1);
        if self.told_since_join == 0 {
            self.told = None;
        }
        self.join = Some(join);
        self.loaded = None;
    }

    /// Takes the last `409` of this frame's map messages.
    fn map_data(&mut self, messages: &[eden_link::game::MapMessage]) {
        for message in messages {
            if let eden_link::game::MapMessage::InstanceInfo { mission, map, .. } = *message {
                self.loaded = Some((u32::from(mission), u32::from(map)));
                self.told = self.loaded;
                self.told_since_join = self.told_since_join.saturating_add(1);
            }
        }
    }

    const fn new() -> Self {
        Self {
            place: Place::Pregame,
            roster: None,
            stage: FlowStage::Login { failure: None },
            leaving: false,
            join: None,
            loaded: None,
            told: None,
            told_since_join: 0,
            progress: None,
            account_prefs: None,
            account_windows: None,
            account: None,
            char_prefs: None,
            friends: FriendTable::new(),
            territory: 0,
            district_counts: Vec::new(),
            whispers: Vec::new(),
            system_texts: Vec::new(),
            redirect_refused: None,
        }
    }

    /// The world's map load read `fraction`: the update for the screens'
    /// loading screen while they are up and the reading moved, else `None`.
    fn load_progress(&mut self, fraction: f32) -> Option<SessionUpdate> {
        if !matches!(self.place, Place::LoadingWorld(_)) || self.progress == Some(fraction) {
            return None;
        }
        self.progress = Some(fraction);
        Some(SessionUpdate::LoadProgress(fraction))
    }

    /// The window's close in the world: exit at once, as retail's Alt+F4;
    /// `None` elsewhere (the screens decide).
    const fn world_close(&self) -> Option<CloseDecision> {
        match self.place {
            Place::World(_) => Some(CloseDecision::Exit),
            Place::Pregame | Place::LoadingWorld(_) => None,
        }
    }

    /// "Character Select" was asked for: `true` when `LeaveWorld` is to go
    /// out (once per world shown).
    const fn leave_world(&mut self) -> bool {
        let first = matches!(self.place, Place::World(_)) && !self.leaving;
        if first {
            self.leaving = true;
        }
        first
    }

    /// A login starts, before any message of its link: what the last login's
    /// servers sent and no world took goes, for another account may play.
    fn login_started(&mut self) {
        self.friends.clear();
        self.whispers.clear();
        self.system_texts.clear();
        self.redirect_refused = None;
        self.district_counts.clear();
        self.char_prefs = None;
        self.account_prefs = None;
        self.account = None;
    }

    /// One update, in order.
    fn follow(&mut self, update: &SessionUpdate) -> Option<Act> {
        match update {
            SessionUpdate::Roster(roster) => {
                self.roster = Some(Arc::clone(roster));
                None
            }
            SessionUpdate::Flow(FlowUpdate::Stage(stage)) => {
                self.stage = *stage;
                if matches!(stage, FlowStage::Connecting) {
                    self.login_started();
                }
                match (self.place, *stage) {
                    // The first map; or a redirect before it finished
                    // loading, whose next instance's map replaces that load.
                    (Place::Pregame | Place::LoadingWorld(_), FlowStage::InWorld(entry)) => {
                        self.place = Place::LoadingWorld(entry);
                        self.progress = None;
                        Some(Act::LoadWorld(entry))
                    }
                    // The screens are still up (the load failed, or the
                    // session ended under it): they follow on their own.
                    (Place::LoadingWorld(_), FlowStage::Login { .. } | FlowStage::CharSelect) => {
                        self.place = Place::Pregame;
                        Some(Act::DropLoad)
                    }
                    (Place::World(_), FlowStage::Login { .. } | FlowStage::CharSelect) => {
                        self.place = Place::Pregame;
                        Some(Act::ShowScreens)
                    }
                    // A redirect (`Joining`, then the next instance's
                    // `InWorld`): every in-game map change. The world stays
                    // hosted; the screens never come back for it.
                    (Place::World(_), FlowStage::InWorld(entry)) => {
                        self.place = Place::World(entry);
                        self.leaving = false;
                        Some(Act::SwitchMap(entry))
                    }
                    _ => None,
                }
            }
            SessionUpdate::Flow(FlowUpdate::GameJoin(join)) => {
                self.joined(*join);
                // A redirect's territory (kept on −3); the account join's is
                // its request's (`Session::current_territory`).
                if let Some(t) = join.territory {
                    self.territory = t;
                }
                None
            }
            SessionUpdate::Flow(FlowUpdate::DistrictCounts(reports)) => {
                for r in reports {
                    if self.district_counts.len() >= MAX_DISTRICT_COUNTS {
                        self.district_counts.remove(0);
                    }
                    self.district_counts.push(*r);
                }
                None
            }
            SessionUpdate::Flow(FlowUpdate::Account(id)) => {
                self.account = Some(*id);
                None
            }
            SessionUpdate::Flow(FlowUpdate::AccountPrefs(prefs)) => {
                self.account_prefs = Some(prefs.clone());
                // The prefs login: the blob's windows, nothing kept.
                self.account_windows = None;
                None
            }
            SessionUpdate::Flow(FlowUpdate::CharPrefs { character, blob }) => {
                self.char_prefs = Some((character.clone(), blob.clone()));
                None
            }
            SessionUpdate::Flow(FlowUpdate::Whispers(whispers)) => {
                for w in whispers {
                    if self.whispers.len() >= MAX_WHISPERS {
                        self.whispers.remove(0);
                    }
                    self.whispers.push(w.clone());
                }
                None
            }
            SessionUpdate::Flow(FlowUpdate::SystemTexts(texts)) => {
                for t in texts {
                    if self.system_texts.len() >= MAX_WHISPERS {
                        self.system_texts.remove(0);
                    }
                    self.system_texts.push(t.clone());
                }
                None
            }
            SessionUpdate::Flow(FlowUpdate::RedirectRefused { error, ask }) => {
                use eden_client::session::flow::PlayRefusal;
                crate::bug_report::refused::note(*error, PlayRefusal::Instance(*ask));
                self.redirect_refused = Some((*error, *ask));
                None
            }
            SessionUpdate::Flow(FlowUpdate::Friends(events)) => {
                for event in events {
                    self.friends.apply(event);
                }
                None
            }
            // Kept for the next login's `CtoA 35`.
            SessionUpdate::Flow(FlowUpdate::Motd(file)) => {
                crate::motd_cache::store(file);
                None
            }
            SessionUpdate::Flow(_)
            | SessionUpdate::LoadProgress(_)
            | SessionUpdate::ChapterMasks { .. } => None,
        }
    }

    /// The world load ended: `loaded`, or it would not load (the caller
    /// leaves the world). A load the session already left is dropped.
    const fn world_loaded(&mut self, loaded: bool) -> Option<Act> {
        match self.place {
            Place::LoadingWorld(entry) if loaded => {
                self.place = Place::World(entry);
                self.leaving = false;
                Some(Act::ShowWorld)
            }
            _ => None,
        }
    }

    /// The `[territory, language]` prefs: the login blob's, 0 when absent (as
    /// Play's `district::play_district` reads them), for the world map's
    /// preferred district type.
    fn district_prefs(&self) -> [u32; 2] {
        use eden_client::options::value::{DISTRICT_LAST_LANGUAGE, DISTRICT_LAST_TERRITORY};
        let pref = |index| {
            self.account_prefs
                .as_ref()
                .and_then(|p| eden_client::options::wire::account_value(&p.0, index))
                .unwrap_or(0)
        };
        [pref(DISTRICT_LAST_TERRITORY), pref(DISTRICT_LAST_LANGUAGE)]
    }

    /// Where rebuilt screens stand.
    fn resume(&self) -> SessionResume {
        SessionResume {
            roster: self.roster.clone(),
            stage: self.stage,
            account_prefs: self.account_prefs.clone(),
            // The shell's (`Shell::played`), filled in `show_screens`.
            played: None,
        }
    }

    /// The screens are hosted (their updates go to them).
    const fn screens_hosted(&self) -> bool {
        !matches!(self.place, Place::World(_))
    }

    /// A login or game session is live, as the last updates said: past the
    /// portal (the login link up or coming up), at character select, creating
    /// or in a game instance. The Android session service keeps it while the
    /// app is away (`eden_platform`'s `SurfaceHandler::session_live`).
    const fn session_live(&self) -> bool {
        !matches!(
            self.stage,
            FlowStage::Login { .. }
                | FlowStage::SecondFactor { .. }
                | FlowStage::ChooseAccount { .. }
        )
    }
}

/// What has the window.
enum Hosted {
    Screens(Box<UiDemo>),
    World(Box<MapView>),
    /// Between a drop and a build, and before the surface.
    Nothing,
}

/// The shell (see the module docs).
struct Shell {
    ctx: egui::Context,
    spec: WindowSpec,
    window: Option<Arc<WindowTarget>>,
    size: SurfaceSize,
    host: FlowHost,
    inbox: SessionInbox,
    /// The screens' last Play, kept across their rebuild (`PlayedCard`).
    played: PlayedSlot,
    /// `-character`, until the first character select takes it.
    launch: LaunchSlot,
    /// A reroll in flight (`ui_flow::RerollRequest`).
    reroll: RerollSlot,
    /// The player's status (`ui_flow::OnlineStatus`).
    status: StatusSlot,
    /// A "Gather Inventories" scan between two worlds.
    gather: Option<eden_client::account_inv::gather::Gather>,
    core: ShellCore,
    hosted: Hosted,
    /// Opened at the first world, kept for the session (`ui_flow::world_loaders`).
    loaders: Option<Arc<MapLoaders>>,
    world_load: Option<map_load::Background<MapContent>>,
    /// The screens' engine caches while the world has the window, for the
    /// screens rebuilt after it (`SceneCache`).
    scene_cache: Option<SceneCache>,
    /// `EDEN_FRAME_TIMING` is set: each switch logs its phases.
    timing: bool,
    /// The one sound engine, handed to every host so music and voices live
    /// across a switch (`crate::audio`).
    audio: crate::audio::SharedAudio,
    /// Ctrl+Shift+H's state, carried across a switch: the client's interface
    /// hiding covers both the screens and the world (`crate::hide_ui`).
    ui_hidden: bool,
    /// The last world's chat, for the next world (pref `EdenKeepChat`,
    /// `crate::chat_feed::KeptChat`): taken when the world goes, given to
    /// the next one; dropped at the login screen (another account may play).
    kept_chat: Option<crate::chat_feed::KeptChat>,
    /// The last world's Help window keep, for the next world; dropped at the
    /// login screen.
    kept_help: crate::world_ui::KeptHelp,
    /// The report window's last reason, likewise.
    kept_report: eden_client::report::Reason,
    /// The account whose chat on disk the worlds already read (pref
    /// `EdenSaveChat`): read once, for the account's first world.
    chat_read_for: Option<AccountId>,
    /// Whether that chat did not read: then not saved over.
    chat_held: crate::saved_file::Held,
    /// The agent-model warm-up ([`Shell::start_agent_warmup`]), told the
    /// roster's characters first.
    warmup: Option<eden_client::agent_model::AgentWarmup>,
    /// GWToolbox's window title and taskbar flash
    /// (`crate::qol_window`).
    qol_window: crate::qol_window::QolWindow,
    /// GWToolbox's desktop notifications (`crate::toast_window`).
    toast_window: crate::toast_window::ToastWindow,
    /// Session updates a minimised tick held back: a map change and what came
    /// after it, for the next frame ([`Shell::pump_updates`]).
    held_updates: Vec<FlowUpdate<eden_client::world::WorldEvent>>,
    /// OURS: the Python script, when switched on (`crate::python`).
    scripts: crate::python::ScriptHost,
}

/// Splits `updates` at the first one that changes the place (a stage change or
/// a game join) when `hold_place`: those before it are followed now, it and
/// the rest are held. Without `hold_place` nothing is held.
fn split_at_place_change<W>(
    mut updates: Vec<FlowUpdate<W>>,
    hold_place: bool,
) -> (Vec<FlowUpdate<W>>, Vec<FlowUpdate<W>>) {
    let at = updates
        .iter()
        .position(|u| matches!(u, FlowUpdate::Stage(_) | FlowUpdate::GameJoin(_)))
        .filter(|_| hold_place)
        .unwrap_or(updates.len());
    let held = updates.split_off(at);
    (updates, held)
}

impl Shell {
    /// The hosted window's sound to the foreground or background.
    fn audio_foreground(&self, foreground: bool) {
        let audio = match &self.hosted {
            Hosted::Screens(screens) => screens.audio(),
            Hosted::World(view) => view.audio(),
            Hosted::Nothing => None,
        };
        if let Some(audio) = audio {
            audio.borrow_mut().update(foreground);
        }
    }

    fn new(ctx: egui::Context, spec: WindowSpec, host: FlowHost) -> Self {
        Self {
            ctx,
            spec,
            window: None,
            size: SurfaceSize {
                width: 0,
                height: 0,
            },
            host,
            inbox: Rc::new(RefCell::new(VecDeque::new())),
            played: PlayedSlot::default(),
            launch: LaunchSlot::default(),
            reroll: RerollSlot::default(),
            status: StatusSlot::default(),
            gather: None,
            core: ShellCore::new(),
            hosted: Hosted::Nothing,
            loaders: None,
            world_load: None,
            scene_cache: None,
            timing: std::env::var_os(crate::frame_timing::FRAME_TIMING_ENV).is_some(),
            audio: crate::audio::Audio::open_shared(),
            ui_hidden: false,
            kept_chat: None,
            kept_help: crate::world_ui::KeptHelp::default(),
            kept_report: eden_client::report::Reason::default(),
            chat_read_for: None,
            chat_held: crate::saved_file::Held::default(),
            warmup: None,
            qol_window: crate::qol_window::QolWindow::default(),
            toast_window: crate::toast_window::ToastWindow::default(),
            held_updates: Vec::new(),
            scripts: crate::python::ScriptHost::from_profile(),
        }
    }

    /// OURS: the script's frame, after the world's own. Off without its switch.
    fn script_frame(&mut self) {
        if !self.scripts.on() {
            return;
        }
        let offline = self.host.offline_player().is_some();
        let state = match &mut self.hosted {
            Hosted::World(view) if self.world_load.is_none() => {
                let offline = offline.then(|| view.instance_outpost());
                self.core.entered(offline).and_then(|(mission, outpost)| {
                    let world = self.host.world();
                    crate::python::state(&mut self.scripts, view, &world, mission, outpost)
                })
            }
            _ => None,
        };
        let window = self.window.as_deref();
        let view = match &mut self.hosted {
            Hosted::World(view) if state.is_some() => Some(&mut **view),
            _ => None,
        };
        for order in self
            .scripts
            .frame(state.as_ref(), view, &self.ctx, window, self.size)
        {
            match (order, &mut self.hosted) {
                // As the `Move` hotkey's walk; none while the view is detached.
                (eden_python::Order::Move(at), Hosted::World(view)) if !view.detached() => {
                    view.walk_to(at);
                }
                (eden_python::Order::Do(name, words), Hosted::World(view)) => {
                    view.world_ui(|ui, tree, _| ui.script_order(tree, &name, &words));
                }
                _ => {}
            }
        }
    }

    /// Starts expanding the player skeletons on a worker now, while the
    /// pregame waits on the servers (OURS: the client expands each on first
    /// sight; `agent_model::warmup`); the session's maps take them
    /// (`agent_view::offline_set::load_session`). The chain is the session world's agent
    /// loader's (`agent_view::offline_set::open_loader`), so the forms are the ones it
    /// would expand.
    fn start_agent_warmup(&mut self) {
        let game_dat = crate::launcher::profile::game_dat();
        let archive = eden_client::agent_model::archive_unless_container(None, game_dat.as_deref());
        match eden_client::agent_model::AgentWarmup::start_container_then_legacy(None, archive) {
            Ok(warmup) => {
                self.host.world().set_agent_warmup(warmup.clone());
                self.warmup = Some(warmup);
            }
            Err(error) => {
                ui_flow::report(&format_args!("agent warm-up: no thread: {error}"));
            }
        }
    }

    /// One switch's phases, with `EDEN_FRAME_TIMING` only: the old host's
    /// drop and the new one's build (its own line splits the screens').
    fn log_switch(&self, to: &'static str, began: Instant, dropped: Duration) {
        if self.timing {
            tracing::info!(
                to,
                drop_ms = millis(dropped),
                build_ms = millis(began.elapsed().saturating_sub(dropped)),
                "shell: switched"
            );
        }
    }

    /// Drops what has the window, its own way out first; the screens leave
    /// their caches behind. Returns its renderer, for the next host.
    fn drop_hosted(&mut self) -> Option<eden_render::WindowUi> {
        match std::mem::replace(&mut self.hosted, Hosted::Nothing) {
            Hosted::Screens(mut screens) => {
                screens.exiting();
                self.ui_hidden = screens.interface_hidden();
                self.scene_cache = screens.take_cache();
                screens.take_renderer()
            }
            Hosted::World(mut view) => {
                view.exiting();
                // The observer's hide box shows the interface as it goes.
                let boxed = view
                    .world_ui(|ui, _, _| ui.hide_box_hides())
                    .unwrap_or(false);
                self.ui_hidden = view.interface_hidden() && !boxed;
                view.world_ui(|ui, tree, _| ui.leaving(tree));
                // GWToolbox's Chat Log: the chat outlives the character; with
                // `EdenSaveChat` it goes to disk too.
                let chat = view.world_ui(|ui, tree, _| {
                    let (kept, keep) = ui.keep_chat(tree);
                    (kept, keep, ui.save_chat())
                });
                if let Some((kept, keep, save)) = chat {
                    if save {
                        self.save_chat(&kept);
                    }
                    self.kept_chat = keep.then_some(kept);
                }
                if let Some(kept) = view.world_ui(|ui, _, _| ui.help_keep()) {
                    self.kept_help = kept;
                }
                if let Some(picked) = view.world_ui(|ui, _, _| ui.report_picked()) {
                    self.kept_report = picked;
                }
                // The session keeps its web-feed drivers.
                if let Some(feeds) = view.world_ui(|ui, _, _| ui.take_web_feeds()) {
                    self.host.set_web_feeds(feeds);
                }
                self.scene_cache = view.take_overlay().map(GameOverlay::into_cache);
                view.take_renderer()
            }
            Hosted::Nothing => None,
        }
    }

    /// What every new host needs first, window or not: the old one gone and
    /// the font atlas owed to the next host's UI pass ([`resend_font_atlas`];
    /// none at the start). Returns the old host's renderer: the next host
    /// keeps its device and swapchain (`WindowUi::with_scene_from`).
    fn prepare_host(&mut self) -> Option<eden_render::WindowUi> {
        let kept = self.drop_hosted();
        resend_font_atlas(&self.ctx);
        kept
    }

    /// The screens take the window, with the session (`resume`: where they
    /// stand after the world).
    fn show_screens(&mut self, resume: Option<SessionResume>) {
        let began = Instant::now();
        let kept = self.prepare_host();
        let dropped = began.elapsed();
        let Some(window) = self.window.clone() else {
            return;
        };
        let mut screens = Box::new(
            UiDemo::new(&self.spec, self.ctx.clone())
                .with_cache(self.scene_cache.take())
                .with_audio(Rc::clone(&self.audio))
                .with_renderer(kept),
        );
        screens.set_interface_hidden(self.ui_hidden);
        screens.surface_ready(window, self.size);
        // Updates that arrived for the screens that are gone.
        self.inbox.borrow_mut().clear();
        let link = SessionLink {
            commands: self.host.commands(),
            inbox: Rc::clone(&self.inbox),
            played: Rc::clone(&self.played),
            launch: Rc::clone(&self.launch),
            reroll: Rc::clone(&self.reroll),
            status: Rc::clone(&self.status),
        };
        let resume = resume.map(|r| SessionResume {
            played: self.played.borrow().clone(),
            ..r
        });
        if !screens.attach_session(link, resume) {
            ui_flow::report(&format_args!(
                "the screens did not build; no session for them"
            ));
        }
        self.hosted = Hosted::Screens(screens);
        self.log_switch("screens", began, dropped);
    }

    /// The viewer on `content`, with all that the map's upload reads: the
    /// window's surface is all it still needs.
    fn world_view(
        &mut self,
        loaders: Arc<MapLoaders>,
        content: Option<MapContent>,
        kept: Option<eden_render::WindowUi>,
    ) -> Box<MapView> {
        let mut view = Box::new(MapView::new(loaders, content, None, self.ctx.clone()));
        view.set_renderer(kept);
        view.set_audio(Rc::clone(&self.audio));
        view.set_interface_hidden(self.ui_hidden);
        // A redirect's map draws the session's agents too.
        view.set_session_world(self.host.world());
        // The world's game layer: its dialogs (`world_ui`). Without one the
        // world still shows, with no way back but the window's close. Before
        // the renderer: the map's upload reads its options to build the
        // picture's pipelines ahead (`MapView::prepare_post`).
        let device = [self.size.width, self.size.height];
        match GameOverlay::open_with(self.scene_cache.take(), device, WorldUi::build) {
            Ok(overlay) => view.set_overlay(overlay),
            Err(error) => ui_flow::report(&format_args!("the world's UI will not open: {error}")),
        }
        // And whether the map has a day (`MapView::load_content`).
        if let Some((mission, map)) = self.core.instance() {
            view.set_map_mission(Some(mission), map);
        }
        view
    }

    /// The viewer takes the window on `content`.
    fn show_world(&mut self, content: MapContent) {
        let (Some(window), Some(loaders)) = (self.window.clone(), self.loaders.clone()) else {
            return;
        };
        let began = Instant::now();
        let kept = self.prepare_host();
        let dropped = began.elapsed();
        let mut view = self.world_view(loaders, Some(content), kept);
        view.surface_ready(window, self.size);
        // The session's web-feed drivers, pumped by the world's UI
        // (kept by the host when there is none).
        if view.world_ui(|_, _, _| ()).is_some() {
            let feeds = self.host.take_web_feeds();
            view.world_ui(|ui, _, _| ui.set_web_feeds(feeds));
        }
        // The account's inventory snapshot and aliases.
        if let Some(account) = self.core.account {
            view.world_ui(|ui, _, _| ui.set_account(account));
        }
        // The Reroll window's characters; a reroll's follow-ups.
        let played = self.played.borrow().clone();
        let reroll = ui_flow::take_played_reroll(&self.reroll);
        // The roster, and a scan whose reroll was played.
        let gather = WorldUi::gather_hand_off(self.gather.take(), reroll.is_some());
        let roster = played.clone();
        view.world_ui(|ui, _, _| ui.set_gather(roster, gather));
        view.world_ui(|ui, _, _| {
            ui.set_reroll_roster(played);
            if let Some(plan) = reroll {
                ui.reroll_arrived(plan);
            }
        });
        let save = view.world_ui(|ui, _, _| ui.save_chat()).unwrap_or(false);
        let kept = self.kept_chat.take().or_else(|| {
            // The account's first world reads its chat on disk.
            let account = self.core.account?;
            if !save || self.chat_read_for == Some(account) {
                return None;
            }
            self.chat_read_for = Some(account);
            let root = crate::chat_feed::disk::root()?;
            let path = crate::chat_feed::disk::account_file(&root, account);
            crate::chat_feed::disk::load(&path, &mut self.chat_held)
        });
        if let Some(kept) = kept {
            view.world_ui(|ui, tree, _| ui.restore_chat(tree, kept));
        }
        let kept = std::mem::take(&mut self.kept_help);
        view.world_ui(|ui, _, _| ui.help_restore(kept));
        let picked = self.kept_report;
        view.world_ui(|ui, _, _| ui.set_report_picked(picked));
        // The offline flow sends no `409 MapData` and no party: its player is
        // the controlled agent (the party row, the Inventory doll, the bars)
        // in the mock party with seven heroes (the posse rows).
        // The player status "online" went out with the Play (`CtoA 14 {1}`,
        // `session::play`): the table's own status is online. Then the
        // status the screens' Play sent, when they played; each world
        // shown is a map load (`StatusMemory::map_loaded`).
        let sent = self.status.borrow_mut().sent.take();
        self.core
            .friends
            .set_player_status(sent.unwrap_or(eden_client::friends::status::ONLINE));
        let mine = self.core.friends.player_status();
        self.status.borrow_mut().memory.map_loaded(mine);
        if let Some(agent) = self.host.offline_player() {
            // The offline flow's friend feed (`mock_hud::friends`).
            if self.core.friends.entries().next().is_none() {
                for event in crate::ui_flow::mock_hud::friends() {
                    self.core.friends.apply(&event);
                }
            }
            view.world_party(crate::party_feed::mock_party(agent), None);
            // The offline player counts as a `PvP` character, so the equipment
            // templates' `SaveLoad` shows (live: the join's `prebuilt`, the
            // played card's `is_pvp`).
            view.world_ui(|ui, _, _| ui.set_prebuilt(true));
        }
        // The login's account prefs into the world's Options model (read only).
        if let Some(prefs) = self.core.account_prefs.as_ref() {
            view.world_ui(|ui, _, _| ui.import_account_prefs(&prefs.0));
            // The client's windows: the account's, as this login left them.
            let session = self.core.account_windows.as_ref();
            view.world_ui(|ui, _, _| ui.set_account_layout(&prefs.0, session));
        }
        // The mobile interface, on or off for the whole map.
        view.world_ui(|ui, tree, _| ui.latch_mobile(tree));
        // The loading screen closes over the world and fades out there
        // (`crate::loading`'s module docs).
        if let Some(join) = self.core.join {
            let spec = loading::spec_for(join, &crate::ui_pregame::exe_tables().0);
            view.world_ui(|ui, tree, res| ui.fade_loading(tree, res, &spec));
        }
        // A map shown is GWToolbox's zoning flash cause.
        view.world_ui(|ui, _, _| ui.qol_attention(eden_client::qol::attention::Attention::Zoning));
        // And its map change ("Party Ready" forgotten).
        self.toast_window.zoned();
        self.hosted = Hosted::World(view);
        self.host.world_entered();
        self.log_switch("world", began, dropped);
    }

    /// The world UI's answers since the last frame: Character Select leaves
    /// the world, Log Out signs out.
    fn follow_world_ui(&mut self) {
        self.pump_world_feeds();
        self.follow_world_orders();
    }

    /// GWToolbox's desktop notifications, then the title and taskbar flash
    /// (the toasts' title tags go into the title qol sets). Each frame, and
    /// each minimised tick.
    fn follow_window_notices(&mut self) {
        let Hosted::World(view) = &mut self.hosted else {
            return;
        };
        let toasts = view.world_ui(|ui, _, res| (ui.toast_input(), res.strings().language()));
        if let Some((input, language)) = toasts {
            if input.test {
                let outcome = self.toast_window.test(self.window.as_deref(), language);
                let line = crate::toast_window::TestLine::of(&outcome);
                view.world_ui(|ui, tree, _| ui.toast_tested(tree, &line, language));
            }
            self.toast_window
                .follow(self.window.as_deref(), language, &input);
        }
        let qol = view.world_ui(|ui, _, _| ui.qol_window());
        self.qol_window.follow(
            self.window.as_deref(),
            self.spec.title,
            qol,
            self.toast_window.title_tags(),
        );
    }

    /// The session's feeds into the world's view and UI, each frame.
    fn pump_world_feeds(&mut self) {
        let Hosted::World(view) = &mut self.hosted else {
            return;
        };
        // The link's chat goes to the world's chat window first, its party
        // feed to the party window.
        view.world_chat(self.host.take_chat_feed());
        // The Server Info widget's address line.
        let server = self.core.join.and_then(|join| join.server);
        view.world_ui(|ui, _, _| ui.qol_server_host(server));
        let instance = self.core.instance();
        let mission = instance.map(|(mission, _)| mission);
        let party_size = mission
            .and_then(|mission| u16::try_from(mission).ok())
            .and_then(|map| crate::ui_pregame::exe_tables().0.party_size(map));
        // The map's type and flags ride the feed: the party window's mission
        // button.
        let mut party = self.host.take_party();
        let map = mission.and_then(|mission| u16::try_from(mission).ok());
        if let Some((kind, flags)) =
            map.and_then(|map| crate::ui_pregame::exe_tables().0.kind_flags(map))
        {
            party.push(crate::party_feed::PartyFeedItem::Mission { kind, flags });
        }
        let heroes_changed = !party.is_empty();
        // The map's id: the party sort's rule (`party_feed`).
        if let Some(id) = map {
            party.push(crate::party_feed::PartyFeedItem::Map { id: u32::from(id) });
        }
        view.world_party(party, party_size);
        // The name tags' hero arm (the agent's coded name).
        if heroes_changed && let Some(heroes) = view.world_ui(|ui, _, _| ui.hero_names()) {
            self.host.world().set_heroes(heroes);
        }
        view.set_map_mission(mission, instance.and_then(|(_, map)| map));
        // The live prebuilt flag is the player's own (`MapView`'s frame,
        // `SessionWorld::controlled_prebuilt`), not the join's card `is_pvp`,
        // which reads a PvE character as `PvP`.
        let maps = self.host.world().take_map_messages();
        self.core.map_data(&maps);
        view.world_maps(maps);
        // The district lists: counts, territories; their `CtoA 11` out.
        let home = self
            .core
            .roster
            .as_ref()
            .and_then(|r| i32::try_from(r.territory()).ok())
            .unwrap_or(0);
        let prefs = self.core.district_prefs();
        view.world_districts(
            std::mem::take(&mut self.core.district_counts),
            self.core.territory,
            home,
            prefs,
        );
        for q in view.take_count_queries() {
            self.host.send(FlowCommand::QueryInstanceCount {
                mission: q.mission,
                territory: q.territory,
                game_type: q.game_type,
            });
        }
        view.world_guild(self.host.world().guild_view());
        self.host.world().set_outpost(view.instance_outpost());
        view.world_guild_table(&self.host.world());
        // The costume auras (held in the session until the
        // world's UI is up to feed them to the agent view).
        {
            let world = self.host.world();
            view.world_ui(|ui, _, _| ui.pump_costume_auras(&world));
        }
        // The table's broadcasts go to the friends window (dropped while the
        // world's UI is not up: the window rebuilds from the table on open).
        let notices = self.core.friends.take_notices();
        let friends = &self.core.friends;
        let world = self.host.world();
        view.world_ui(|ui, _, _| ui.pump_friends(friends, notices, &world));
        // `AtoC 12` whispers into the chat, through pref `0x55`'s filter,
        // once the world's UI is up to take them.
        if view.world_ui(|_, _, _| ()).is_some() {
            let whispers = std::mem::take(&mut self.core.whispers);
            let friends = &self.core.friends;
            view.world_ui(|ui, _, _| ui.pump_whispers(whispers, friends));
            // `AtoC 13` system texts (`system_text`).
            let texts = std::mem::take(&mut self.core.system_texts);
            view.world_ui(|ui, _, _| ui.pump_system_texts(texts, friends));
            if let Some((error, ask)) = self.core.redirect_refused.take() {
                view.world_ui(|ui, tree, _| ui.redirect_refused(tree, error, ask));
            }
        }
        // The cinematic stays queued (capped) until the world's UI is up to
        // play it: a mission's intro `259`/`260` can land before it.
        if view.world_ui(|_, _, _| ()).is_some() {
            let cinematic = self.host.world().take_cinematic();
            // GWToolbox's cinematic flash cause.
            if crate::qol_window::cinematic_cause(&cinematic) {
                use eden_client::qol::attention::Attention;
                view.world_ui(|ui, _, _| ui.qol_attention(Attention::Cinematic));
            }
            view.world_cinematic(cinematic);
        }
        view.world_skills(self.host.take_skills());
        view.world_buffs(&self.host.take_buffs());
        // The inventory stays queued until the world's UI is up to keep it.
        if view.world_ui(|_, _, _| ()).is_some() {
            let items = self.host.take_items();
            self.host.world().face_sources(&items);
            self.host.world().player_statuses(&items);
            view.world_map_items(&items);
            view.world_ui(|ui, tree, _| ui.pump_items(items, tree));
        }
        // The playing character's prefs (`StoC 181`) once the world's UI is up.
        if let Some((character, blob)) = self.core.char_prefs.take()
            && view
                .world_ui(|ui, _, _| ui.import_char_prefs(character.clone(), &blob.0))
                .is_none()
        {
            self.core.char_prefs = Some((character, blob));
        }
    }

    /// The world's orders and the world UI's requests, through the dead and
    /// detached gates.
    fn follow_world_orders(&mut self) {
        let Hosted::World(view) = &mut self.hosted else {
            return;
        };
        let requests = view
            .world_ui(|ui, _, _| ui.take_requests())
            .unwrap_or_default();
        // The maps' and the agent view's orders (`26`/`27`/`43`/`177`/`193`),
        // on the item path.
        let observing = view.world_ui(|ui, _, _| ui.observer()).unwrap_or(false);
        // The client's own gates while the player is dead
        // (`eden_client::world::refused_while_dead`): nothing is sent.
        let dead = self.host.world().player_dead();
        // A detached view (the explorer view in a session) sends nothing the
        // player does in the world (`map_view::detached`); the last gate,
        // behind the input's.
        let detached = view.detached();
        // The view left another map: the session's own
        // loads again, under the join's loading screen.
        if view.take_return_asked()
            && let Place::World(entry) = self.core.place
        {
            let spec = self
                .core
                .join
                .map(|join| loading::spec_for(join, &crate::ui_pregame::exe_tables().0));
            view.return_to_session(entry, spec);
        }
        let orders = view.take_world_orders();
        let asked = requests.iter().filter_map(|r| match r {
            WorldRequest::Item(command) => Some(*command),
            _ => None,
        });
        let sent: Vec<_> = orders.iter().copied().chain(asked).collect();
        view.world_travels_sent(&sent);
        for command in orders {
            if dead && eden_client::world::refused_while_dead(&command) {
                tracing::debug!("an order refused while dead");
                continue;
            }
            if detached && crate::map_view::detached::refuses(&command) {
                tracing::debug!("an order dropped: the view is detached");
                continue;
            }
            // GWToolbox's `kTravel` gate (the
            // world UI's requests pass it in `take_requests`).
            if view
                .world_ui(|ui, _, _| ui.playstyle_refuses(&command))
                .unwrap_or(false)
            {
                continue;
            }
            self.host.send(FlowCommand::map_select(&command, observing));
        }
        for request in requests {
            self.follow_world_request(request, dead, detached, observing);
        }
    }

    /// One world UI request: refused while dead or detached, else sent or
    /// acted on.
    fn follow_world_request(
        &mut self,
        request: WorldRequest,
        dead: bool,
        detached: bool,
        observing: bool,
    ) {
        match request {
            WorldRequest::Item(command)
                if dead && eden_client::world::refused_while_dead(&command) =>
            {
                tracing::debug!("an order refused while dead");
            }
            WorldRequest::Skill(command)
                if dead && eden_client::world::skill_refused_while_dead(&command) =>
            {
                tracing::debug!("a skill refused while dead");
            }
            WorldRequest::Item(command)
                if detached && crate::map_view::detached::refuses(&command) =>
            {
                tracing::debug!("an order dropped: the view is detached");
            }
            WorldRequest::Skill(command)
                if detached && crate::map_view::detached::refuses_skill(&command) =>
            {
                tracing::debug!("a skill dropped: the view is detached");
            }
            WorldRequest::CharacterSelect => self.leave_world(),
            WorldRequest::LogOut => self.host.send(FlowCommand::SignOut),
            WorldRequest::Chat { agent, text } => {
                self.host.send(FlowCommand::Chat { agent, text });
            }
            // The chat's `/armory`: a local preview, nothing sent.
            WorldRequest::Armory(line) => {
                if let Err(warning) = self.host.world().armory_command(&line) {
                    crate::report(&format_args!("{warning}"));
                }
            }
            WorldRequest::Party(command) => self.host.send(FlowCommand::Party(command)),
            WorldRequest::Skill(command) => self.host.send(FlowCommand::Skill(command)),
            WorldRequest::StopClientControl => {
                let _ = self
                    .host
                    .world()
                    .with_world(eden_client::world::World::player_stop_client_control);
                // The character's removal reaches the walk: autorun off, so it
                // does not run on past an attack's target.
                if let Hosted::World(view) = &mut self.hosted {
                    view.remove_walk_client_control();
                }
            }
            WorldRequest::Item(command) => {
                self.host.send(FlowCommand::map_select(&command, observing));
            }
            WorldRequest::CinematicSkip => self.host.send(FlowCommand::CinematicSkip),
            WorldRequest::InterfaceHidden(hidden) => {
                self.ui_hidden = hidden;
                if let Hosted::World(view) = &mut self.hosted {
                    view.set_interface_hidden(hidden);
                }
            }
            WorldRequest::SavePrefs(prefs) => self.host.send(FlowCommand::SavePrefs(prefs)),
            WorldRequest::Language(language) => self.host.send(FlowCommand::Language(language)),
            WorldRequest::SaveWindows(change) => {
                self.core.account_windows = Some(change.rows);
                let wire = change
                    .wire
                    .into_iter()
                    .map(
                        |(serial, flags, edges)| eden_client::prefs::windows::WireWindow {
                            serial,
                            flags,
                            edges,
                        },
                    )
                    .collect();
                self.host.send(FlowCommand::SaveWindows(wire));
            }
            // The observer's leave: `CtoA 41`.
            WorldRequest::RedirectMission(to) => {
                self.host.send(FlowCommand::RedirectMission(to));
            }
            // GWToolbox's `kLogout {character_select 1}`.
            WorldRequest::Reroll { slot, plan } => self.reroll(slot, plan),
            // The scan's next character, a bare reroll.
            WorldRequest::Gather { slot, scan } => {
                self.reroll(slot, eden_client::qol::reroll::Plan::default());
                self.gather = self.reroll.borrow().is_some().then_some(*scan);
            }
            // The status selector: the table's own status, then
            // `CtoA 14` (the user's action).
            WorldRequest::PlayerStatus(status) => {
                if self.core.friends.set_player_status(status) {
                    tracing::info!(status, "friends window: CtoA 14 SetPlayerStatus sent");
                    self.host.send(FlowCommand::PlayerStatus(u32::from(status)));
                }
            }
            // `FriendAdd` / the friend removal / the friend category update /
            // the friend rename apply on the table, then send (the
            // window's user actions).
            WorldRequest::Friend(request) => {
                if let Some(send) = self.core.friends.request(&request) {
                    tracing::info!(?send, "friends window: friend request sent");
                    self.host.send(FlowCommand::Friend(send));
                }
            }
        }
    }

    /// The redirect's map, loaded by the viewer in place under the join's
    /// loading screen.
    fn switch_map(&mut self, entry: MapEntry) {
        let spec = self
            .core
            .join
            .map(|join| loading::spec_for(join, &crate::ui_pregame::exe_tables().0));
        if let Hosted::World(view) = &mut self.hosted {
            // `EdenSaveChat`: the chat goes to disk on every map change.
            let chat = view.world_ui(|ui, tree, _| ui.save_chat().then(|| ui.keep_chat(tree).0));
            // GWToolbox's zoning flash cause.
            view.world_ui(|ui, _, _| {
                ui.qol_attention(eden_client::qol::attention::Attention::Zoning);
            });
            // GWToolbox's `OnMapChange`.
            self.toast_window.zoned();
            // GWToolbox's `kMapLoaded` record.
            let mine = self.core.friends.player_status();
            self.status.borrow_mut().memory.map_loaded(mine);
            view.load_session_map(entry, spec);
            if let Some(Some(kept)) = chat {
                self.save_chat(&kept);
            }
        }
    }

    /// Writes `kept` to the logged-in account's chat file
    /// (`crate::chat_feed::disk`); nothing without an account or a chat dir.
    fn save_chat(&mut self, kept: &crate::chat_feed::KeptChat) {
        let (Some(account), Some(root)) = (self.core.account, crate::chat_feed::disk::root())
        else {
            return;
        };
        let path = crate::chat_feed::disk::account_file(&root, account);
        crate::chat_feed::disk::save(&path, kept, &mut self.chat_held);
    }

    /// The Reroll window's click: the request kept for the
    /// screens and the next world, then "Character Select" (GWToolbox's
    /// `PendingLogout`). Nothing for the playing card.
    fn reroll(&mut self, slot: usize, plan: eden_client::qol::reroll::Plan) {
        let request = ui_flow::RerollRequest::new(self.played.borrow().as_ref(), slot, plan);
        if let Some(request) = request {
            self.reroll.replace(Some(request));
            self.leave_world();
        }
    }

    /// "Character Select", once per world.
    fn leave_world(&mut self) {
        if self.core.leave_world() {
            self.host.send(FlowCommand::LeaveWorld);
        }
    }

    /// The session's agents, for its maps: the world the flow's worker
    /// builds (`MapAgentsFrom::session`).
    fn world_agents(&self) -> crate::map_load::content::MapAgentsFrom {
        let synthetic = crate::map_load::content::MapAgentsFrom::synthetic_requested();
        crate::map_load::content::MapAgentsFrom::session(
            self.host.world(),
            synthetic,
            ui_flow::mock_requested(),
        )
    }

    /// Starts `entry`'s map on a worker; one that cannot start leaves the
    /// world at once.
    fn load_world(&mut self, entry: MapEntry) {
        let began = Instant::now();
        if self.loaders.is_none() {
            self.loaders = ui_flow::world_loaders().map(|(loader, surfaces, foliage_chain)| {
                Arc::new(MapLoaders {
                    loader,
                    surfaces,
                    foliage_chain,
                })
            });
        }
        let Some(loaders) = self.loaders.clone() else {
            return self.world_failed();
        };
        // A redirect's map supersedes a load still running.
        if let Some(old) = self.world_load.take() {
            old.cancel();
        }
        let spawn = Some((entry.spawn[0], entry.spawn[1]));
        let file_id = entry.map_file_id;
        let agents = self.world_agents();
        let renderer = match &mut self.hosted {
            Hosted::Screens(screens) => screens.renderer_mut(),
            Hosted::World(view) => view.renderer_mut(),
            Hosted::Nothing => None,
        };
        crate::card_memory::CARD.ask(renderer.map(|r| r.card_probe()));
        let what = format!("map {file_id}: its load starts, the loaders opened");
        crate::load_clock::report_since(&what, began);
        match map_load::Background::spawn(file_id, move |progress| {
            crate::skill_feed::warm_exe_table();
            crate::map_load::content::load_map_content_with(
                file_id,
                &loaders.loader,
                &loaders.surfaces,
                // The foliage loads after the world shows (`map_view::load`).
                None,
                spawn,
                agents,
                progress,
            )
        }) {
            Ok(load) => self.world_load = Some(load),
            Err(error) => {
                ui_flow::report(&format_args!("map {file_id}: no loading thread: {error}"));
                self.world_failed();
            }
        }
    }

    /// The world will not show: the player leaves it (the screens follow the
    /// flow back to character select).
    fn world_failed(&mut self) {
        self.world_load = None;
        let _ = self.core.world_loaded(false);
        self.host.send(FlowCommand::LeaveWorld);
    }

    fn poll_world_load(&mut self) {
        let Some(load) = self.world_load.as_ref() else {
            return;
        };
        match load.poll() {
            map_load::Poll::Pending => {
                let fraction = load.progress.snapshot().fraction();
                if let Some(update) = self.core.load_progress(fraction) {
                    self.inbox.borrow_mut().push_back(update);
                }
            }
            map_load::Poll::Ready(Some(content)) => {
                self.world_load = None;
                if self.core.world_loaded(true) == Some(Act::ShowWorld) {
                    self.show_world(content);
                }
            }
            map_load::Poll::Ready(None) | map_load::Poll::Lost => {
                ui_flow::report(&format_args!(
                    "map {} would not load; back to character select",
                    load.id
                ));
                self.world_failed();
            }
        }
    }

    /// The session's updates since the last frame, held ones first. With
    /// `hold_place` (a minimised tick) a map change or join and everything
    /// after it is held for the next frame, so the world never takes the next
    /// map's feeds before its switch. `true`: something is held.
    fn pump_updates(&mut self, hold_place: bool) -> bool {
        let mut updates = std::mem::take(&mut self.held_updates);
        updates.extend(self.host.drain());
        let (now, held) = split_at_place_change(updates, hold_place);
        self.held_updates = held;
        for update in now {
            self.follow_update(SessionUpdate::from_flow(update));
        }
        !self.held_updates.is_empty()
    }

    /// One session update: the shell's decision first, then the screens',
    /// when they are hosted.
    fn follow_update(&mut self, update: SessionUpdate) {
        // The roster's characters' skeletons are warmed first.
        if let (SessionUpdate::Roster(roster), Some(warmup)) = (&update, &self.warmup) {
            warmup.prioritize(
                roster
                    .characters()
                    .iter()
                    .map(|card| card.appearance_word)
                    .collect(),
            );
        }
        // The offline flow sends no `409 MapData`: its stand-in per join
        // (`mock_hud::instance_info`).
        if let (SessionUpdate::Flow(FlowUpdate::GameJoin(join)), Some(_)) =
            (&update, self.host.offline_player())
        {
            let map = crate::maps_hud::join_mission_map(join.map_id, join.mission_map);
            self.host
                .world()
                .push_map_messages([crate::ui_flow::mock_hud::instance_info(join.map_id, map)]);
        }
        match self.core.follow(&update) {
            // The rebuilt screens stand at this stage already.
            Some(Act::ShowScreens) => {
                let resume = self.core.resume();
                self.show_screens(Some(resume));
                if matches!(self.core.stage, FlowStage::Login { .. }) {
                    self.kept_chat = None;
                    self.kept_help = crate::world_ui::KeptHelp::default();
                    self.kept_report = eden_client::report::Reason::default();
                    self.chat_read_for = None;
                    self.chat_held = crate::saved_file::Held::default();
                }
                return;
            }
            Some(Act::LoadWorld(entry)) => self.load_world(entry),
            Some(Act::SwitchMap(entry)) => self.switch_map(entry),
            // Dropped, the load is cancelled (`map_load::Background`).
            Some(Act::DropLoad) => self.world_load = None,
            Some(Act::ShowWorld) | None => {}
        }
        if self.core.screens_hosted() {
            self.inbox.borrow_mut().push_back(update);
        }
    }

    /// The session's updates since the last frame: the shell's decisions
    /// first, then the screens', when they are hosted.
    fn pump(&mut self) {
        self.pump_updates(false);
        // The creator instance's `380` for the creation screens (which chapters
        // may be chosen). The creator instance's other item messages are
        // dropped: no world consumes them (assumed: nothing of the creator
        // instance carries into the world).
        if self.core.screens_hosted()
            && matches!(
                self.core.stage,
                FlowStage::CreateJoining | FlowStage::Creating
            )
        {
            for message in self.host.take_items() {
                if let eden_link::game::ItemMessage::ChapterMask(values) = message {
                    let (pvm, pvp) = eden_ui::game::screens::CreationModel::chapter_masks(values);
                    self.inbox
                        .borrow_mut()
                        .push_back(SessionUpdate::ChapterMasks { pvm, pvp });
                }
            }
        }
    }
}

/// Makes egui hand the next renderer the whole font atlas: a shared context
/// sent it once, to the renderer just dropped (the garbled-text failure
/// `UiTextures::append` names). Measured on egui 0.36: re-setting the
/// same font definitions sends nothing; this does.
///
/// **Nothing before the context's first run**: there are no fonts yet (egui
/// panics if asked), and the first run sends the atlas whole by itself. The
/// font texture is allocated empty (`[0, 0]`) until that run sets it.
pub(crate) fn resend_font_atlas(ctx: &egui::Context) {
    // OURS: the scripts' textures were sent once too.
    crate::script_windows::resend(ctx);
    let sent = ctx
        .tex_manager()
        .read()
        .meta(egui::TextureId::default())
        .filter(|meta| meta.resolution != [0, 0])
        .map(|meta| meta.options);
    let Some(options) = sent else {
        return;
    };
    #[expect(
        clippy::redundant_closure_for_method_calls,
        reason = "the method path is not general over `FontsView`'s lifetime"
    )]
    let image = ctx.fonts(|fonts| fonts.image());
    ctx.tex_manager().write().set(
        egui::TextureId::default(),
        egui::epaint::ImageDelta::full(image, options),
    );
}

impl SurfaceHandler for Shell {
    fn surface_ready(&mut self, window: Arc<WindowTarget>, size: SurfaceSize) {
        self.window = Some(window);
        self.size = size;
        self.show_screens(None);
    }

    fn surface_suspended(&mut self) {
        ui_flow::report(&format_args!(
            "window: suspended (the native window is gone)"
        ));
        // No frame runs while suspended, so the sound's focus is set here:
        // background = muted unless "play in the background" is on.
        eden_platform::loop_step("shell suspend: audio");
        self.audio_foreground(false);
        eden_platform::loop_step("shell suspend: pipeline cache");
        crate::pipeline_cache_file::save_as_it_leaves();
        eden_platform::loop_step("shell suspend: crash marker");
        crate::launcher::crash::away(true);
    }

    fn session_live(&self) -> bool {
        self.core.session_live()
    }

    fn surface_restored(&mut self, window: Arc<WindowTarget>, size: SurfaceSize) {
        crate::launcher::crash::away(false);
        eden_platform::loop_step("shell restore: audio");
        self.audio_foreground(true);
        eden_platform::loop_step("shell restore: surface");
        self.window = Some(Arc::clone(&window));
        self.size = size;
        let extent = [size.width.max(1), size.height.max(1)];
        let renderer = match &mut self.hosted {
            Hosted::Screens(screens) => {
                screens.window_replaced(Arc::clone(&window), size);
                screens.renderer_mut()
            }
            Hosted::World(view) => {
                view.window_replaced(Arc::clone(&window), size);
                view.renderer_mut()
            }
            Hosted::Nothing => None,
        };
        match renderer.map(|r| r.replace_window(window, extent)) {
            Some(Ok(())) => ui_flow::report(&format_args!(
                "window: restored on a new native window ({}x{})",
                extent[0], extent[1]
            )),
            Some(Err(error)) => {
                ui_flow::report(&format_args!(
                    "window: the restored surface failed: {error}"
                ));
            }
            None => {}
        }
    }

    fn surface_resized(&mut self, size: SurfaceSize) {
        self.size = size;
        match &mut self.hosted {
            Hosted::Screens(screens) => screens.surface_resized(size),
            Hosted::World(view) => view.surface_resized(size),
            Hosted::Nothing => {}
        }
    }

    fn frame(&mut self, input: egui::RawInput) -> FrameOutput {
        // The stall watchdog's marks (`crate::frame_watch`).
        crate::frame_watch::begin();
        self.pump();
        crate::frame_watch::mark("shell: flow updates");
        self.poll_world_load();
        crate::frame_watch::mark("shell: world load poll");
        let mut out = match &mut self.hosted {
            Hosted::Screens(screens) => screens.frame(input),
            Hosted::World(view) => {
                // The tap / hold timer's due holds, as keys.
                let held = view
                    .world_ui(super::world_ui::WorldUi::gamepad_tick)
                    .unwrap_or_default();
                for key in held {
                    view.game_keyboard(key);
                }
                view.pad_view_actions();
                let looking = view.looking();
                view.world_ui(|ui, _, _| ui.hide_box_events(&input.events, looking));
                // Cursor mode's virtual cursor into the
                // frame's pointer input.
                let mut input = input;
                view.world_ui(|ui, tree, _| ui.gamepad_pointer(tree, &mut input));
                // OURS: the scripts' windows are over the game's.
                self.scripts.input(&mut input, self.ctx.pixels_per_point());
                let out = view.frame(input);
                crate::frame_watch::mark("shell: world view frame");
                self.follow_world_ui();
                self.follow_window_notices();
                out
            }
            Hosted::Nothing => FrameOutput {
                platform_output: egui::PlatformOutput::default(),
                repaint_after: POLL,
                exit: false,
                capture_pointer: false,
                window: None,
            },
        };
        self.script_frame();
        // The session moves and a load finishes with no input.
        if self.world_load.is_some() || matches!(self.hosted, Hosted::World(_)) {
            out.repaint_after = out.repaint_after.min(POLL);
        }
        crate::frame_watch::end(out.repaint_after);
        out
    }

    /// Minimised: the world's draw-free part of a frame, so notifications
    /// and the title flash still fire. The session's updates (whispers,
    /// friends, system texts) and feeds go into the world UI and its orders
    /// go out. A map change waits for the next frame, with every update and
    /// feed after it; so does everything drawn or heard. The session's own
    /// load replies go out from its worker, frame or not.
    fn tick(&mut self) -> std::time::Duration {
        if !matches!(self.hosted, Hosted::World(_)) {
            return std::time::Duration::MAX;
        }
        eden_platform::loop_step("shell tick: session updates");
        let held = self.pump_updates(true);
        if !held && matches!(self.hosted, Hosted::World(_)) {
            eden_platform::loop_step("shell tick: world ui");
            self.follow_world_ui();
            self.script_frame();
        }
        eden_platform::loop_step("shell tick: window notices");
        self.follow_window_notices();
        POLL
    }

    /// The window's close ends the run, in the world as retail's Alt+F4
    /// does (module docs); the screens decide their own.
    fn close_requested(&mut self) -> CloseDecision {
        if let Some(decision) = self.core.world_close() {
            return decision;
        }
        match &mut self.hosted {
            Hosted::Screens(screens) => screens.close_requested(),
            Hosted::World(_) | Hosted::Nothing => CloseDecision::Exit,
        }
    }

    fn window_state(&mut self, state: eden_platform::OsWindowState) {
        crate::window_chrome::save_os_window(state);
    }

    fn exiting(&mut self) {
        if let Some(load) = self.world_load.take() {
            load.cancel();
        }
        self.scripts.end();
        // Before the renderer goes.
        crate::pipeline_cache_file::save_at_exit();
        drop(self.drop_hosted());
    }

    fn keyboard_captured(&self) -> bool {
        match &self.hosted {
            Hosted::Screens(screens) => screens.keyboard_captured(),
            // OURS: a script's text box holds the keys, before the walk and chat.
            Hosted::World(view) => !self.scripts.takes_keys() && view.keyboard_captured(),
            Hosted::Nothing => false,
        }
    }

    fn camera_press(&self, button: egui::PointerButton) -> bool {
        match &self.hosted {
            Hosted::World(view) => !self.scripts.takes_mouse() && view.camera_press(button),
            Hosted::Screens(_) | Hosted::Nothing => false,
        }
    }

    fn game_keyboard(&mut self, event: GameKeyboard) {
        match &mut self.hosted {
            Hosted::Screens(screens) => screens.game_keyboard(event),
            Hosted::World(view) => {
                self.scripts.note_game_key(&event);
                // A keyboard key down or up: the pad may stop being the input.
                if let GameKeyboard::Key { pressed, .. } = event {
                    view.world_ui(|ui, _, _| {
                        ui.keyboard_used();
                        if pressed {
                            ui.user_input();
                        }
                    });
                }
                view.game_keyboard(event);
            }
            Hosted::Nothing => {}
        }
    }

    fn touch_stick_at(&self, pos: [f32; 2], size: SurfaceSize) -> bool {
        match &self.hosted {
            Hosted::World(view) => view.touch_stick_at(pos, size),
            Hosted::Screens(_) | Hosted::Nothing => false,
        }
    }

    fn touch_camera_at(&self, pos: [f32; 2], size: SurfaceSize) -> bool {
        match &self.hosted {
            Hosted::World(view) => view.touch_camera_at(pos, size),
            Hosted::Screens(_) | Hosted::Nothing => false,
        }
    }

    /// In the world, the pad's actions as presses of the keys bound to
    /// them (`world_ui::gamepad`), routed as the keyboard's; the keyless
    /// ones the world UI left to the map view's routes.
    fn gamepad(&mut self, events: &[eden_platform::gamepad::PadEvent]) {
        if let Hosted::World(view) = &mut self.hosted {
            use eden_platform::gamepad::PadEvent;
            if events.iter().any(|e| {
                matches!(
                    e,
                    PadEvent::Axis { .. } | PadEvent::Button { down: true, .. }
                )
            }) {
                view.world_ui(|ui, _, _| ui.user_input());
            }
            let keys = view
                .world_ui(|ui, tree, res| ui.gamepad_keys(tree, res, events))
                .unwrap_or_default();
            for key in keys {
                view.game_keyboard(key);
            }
            view.pad_view_actions();
        }
    }
}

/// The session flow `mode` in one window: the screens, then the world.
/// `launch_character`: `-character`, which the session's first character
/// select selects (`ui_flow::LaunchSlot`).
pub(crate) fn run(
    mode: FlowMode,
    spec: &WindowSpec,
    launch_character: Option<eden_client::CharacterName>,
) -> ExitCode {
    if !archive_present() {
        return ExitCode::FAILURE;
    }
    let looks = PregameModel::demo().roster;
    let host = match FlowHost::start(mode, &looks, ui_flow::mock_map()) {
        Ok(host) => host,
        Err(refusal) => {
            ui_flow::report(&format_args!("{}: {refusal}", ui_flow::FLOW_ENV));
            return ExitCode::FAILURE;
        }
    };
    if let FlowMode::Mock { otp, .. } = mode {
        ui_flow::report(&format_args!(
            "offline session flow; log in with any account and password {:?}{}",
            ui_flow::MOCK_PASSWORD,
            if otp {
                ", then the code in the password field"
            } else {
                ""
            }
        ));
    }
    // The viewer's loads enter a runtime, as the replay viewer's do.
    let runtime = crate::pregame_runtime();
    let entered = runtime.as_ref().map(tokio::runtime::Runtime::enter);
    let ctx = egui::Context::default();
    let config = window_config(spec);
    crate::ui_pregame::start_backdrop();
    let mut shell = Shell::new(ctx.clone(), spec.clone(), host);
    shell.launch.replace(launch_character);
    shell.start_agent_warmup();
    let outcome = match eden_platform::run(&config, &ctx, shell) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            ui_flow::report(&format_args!("the window cannot start: {error}"));
            ExitCode::FAILURE
        }
    };
    drop(entered);
    drop(runtime);
    outcome
}

/// The live session's window for the launcher, built
/// inside the launcher's loop (`eden_platform::run_launcher`) rather than
/// run: [`run`]'s live path with the launcher's pick as the selection. The
/// refusals are [`run`]'s, as text for the launcher's F8.
///
/// # Errors
///
/// No game data, or the live flow refused (`FlowStartError`'s text).
pub(crate) fn launched_live(
    pick: eden_link::net::LauncherPick,
) -> Result<eden_platform::GameStart, String> {
    let selection = eden_link::net::LiveSelection::Launcher(pick);
    let runtime = crate::pregame_runtime();
    let entered = runtime.as_ref().map(tokio::runtime::Runtime::enter);
    // With no archive the session plays while it
    // downloads - the container served on demand from the file service,
    // opened before any reader, at the one mint (assumed: always, as the client
    // streams; a complete container is asked for nothing).
    let on_demand = if crate::launcher::profile::game_dat().is_some() {
        None
    } else {
        if runtime.is_none() {
            return Err("No game data, and Eden could not start the download; see the log".into());
        }
        let permit = ui_flow::live::live_permit(selection).map_err(|e| e.to_string())?;
        let mut session = eden_client::setup::download::OnDemandSession::open_live(None, &permit)
            .map_err(|p| format!("EDEN-{} {}", p.code, p.message))?;
        // The game program first (the download's first file; a cut-off one may lack it),
        // before anything resolves it.
        if !session.ensure_exe() {
            ui_flow::report(&format_args!(
                "live: the announced game program is not in the data"
            ));
        }
        // The whole download goes on while the game plays,
        // over the session's one writer (paused when the window closes).
        session.fill_in_background();
        ui_flow::report(&format_args!(
            "live: no Gw.dat; Eden's container is served on demand from the file service, and \
             the rest downloads meanwhile"
        ));
        Some(session)
    };
    crate::start_clock::lap("data source");
    // The login screen's files and tables, beside the session's own setup:
    // local reads only.
    crate::ui_pregame::start_backdrop();
    crate::ui_pregame::start_exe_tables();
    let host = ui_flow::live::live_host_for(selection).map_err(|refusal| refusal.to_string())?;
    crate::start_clock::lap("session setup");
    ui_flow::launched(FlowMode::Live);
    let spec = crate::ui_pregame::shell_spec();
    let ctx = egui::Context::default();
    let config = window_config(&spec);
    let mut shell = Shell::new(ctx.clone(), spec, host);
    crate::start_clock::lap("sound");
    shell.start_agent_warmup();
    drop(entered);
    Ok(eden_platform::GameStart {
        config,
        egui_ctx: ctx,
        handler: Box::new(crate::launcher::Entered::new(runtime, shell).keeping(on_demand)),
    })
}

#[cfg(test)]
mod tests;
