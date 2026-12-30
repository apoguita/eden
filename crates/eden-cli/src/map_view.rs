//! The map viewer: one window over one map (or the map list), its load on a
//! worker, its frame and its input. One process, one window: the viewer is
//! a handler a shell can host, not only a loop `map_window` runs.
//!
//! Split into `load` (the map load, its install
//! and its progress panel), `camera` (the orbit, the glide, the one matrix),
//! `triage` (the capture), `upload` (upload and aim, shared with the headless
//! shot), `list` (the map list panel), `keys` (the keyboard). The window, the
//! state and the handler's frame stay here.
//!
//! Eden-original.

mod camera;
pub(crate) mod detached;
mod device;
mod draw;
mod input;
mod keys;
mod list;
mod session;
// `MapView::frame`'s phases.
mod frame;
mod load;
// The Effect viewer's window.
pub(crate) mod effects_window;
pub(crate) mod exit_bar;
mod props_window;
// The explorer's prop selection.
mod physics;
mod select;
// The Prop window, headless (`EDEN_PROPWIN_SHOT`).
pub(crate) mod propwin_shot;
mod triage;
// The bug report (`/bug`): the grab, the window's clicks, the archive.
mod bug;
// GWToolbox's automatic screenshots.
mod auto_shot;
pub(crate) use crate::surface_retry;
pub(crate) use auto_shot::{SHOTS_DIR, shots_dir};
mod upload;
mod vis;

pub(crate) use load::{EXPLORER_START_ENV, explorer_spawn};
pub(crate) use upload::{aim_map, upload_map};

use eden_ui::game::screens::loading::LoadingSpec;
use eden_ui::game::work;

use crate::map_load;
use crate::map_load::clock::MapClock;
use crate::map_load::content::MapContent;
use crate::{MAP_WINDOW_HEIGHT, MAP_WINDOW_WIDTH, map_scene_camera, report};
use list::MapList;
use load::show_load_progress;

use draw::ui_draw;

/// Opens the window and draws `content` until it is closed.
pub(crate) fn map_window(
    loader: eden_client::map_content::geometry::MapLoader,
    surfaces: eden_client::map_content::textures::SurfaceLoader,
    foliage_chain: eden_client::map_content::foliage::draw::FoliageLoader,
    content: Option<MapContent>,
    replay: Option<crate::replay::Capture>,
) -> Result<(), eden_platform::PlatformError> {
    let (config, ctx, handler) = map_window_parts(loader, surfaces, foliage_chain, content, replay);
    eden_platform::run(&config, &ctx, handler)
}

/// [`map_window`]'s window, context and viewer, not yet run: the launcher
/// builds the map explorer's window inside its own loop.
pub(crate) fn map_window_parts(
    loader: eden_client::map_content::geometry::MapLoader,
    surfaces: eden_client::map_content::textures::SurfaceLoader,
    foliage_chain: eden_client::map_content::foliage::draw::FoliageLoader,
    content: Option<MapContent>,
    replay: Option<crate::replay::Capture>,
) -> (eden_platform::WindowConfig, egui::Context, MapView) {
    let ctx = egui::Context::default();
    // No map and no capture: the map explorer (`EDEN_MAP=list`), the list
    // alone until a map is picked ([`MapView::set_explorer`]).
    let explorer = content.is_none() && replay.is_none();
    let title = match (content.as_ref(), replay.is_some()) {
        (Some(content), true) => format!("Eden -- replay, map {}", content.file_id),
        (Some(content), false) => format!("Eden -- map {}", content.file_id),
        (None, _) => "Eden -- map explorer".to_string(),
    };
    let loaders = MapLoaders {
        loader,
        surfaces,
        foliage_chain,
    };
    let mut handler = MapView::new(std::sync::Arc::new(loaders), content, replay, ctx.clone());
    if explorer {
        handler.set_explorer();
    } else {
        // A viewer opened on a map (`EDEN_MAP=<id>`, a
        // replay) has no session and no player either: no occluder fade, as
        // the explorer; the list's "prop fade" row turns it on.
        handler.set_occluder_fade(false);
    }
    let config = eden_platform::WindowConfig {
        title,
        width: MAP_WINDOW_WIDTH,
        height: MAP_WINDOW_HEIGHT,
        borderless: crate::window_chrome::borderless_requested(),
        cover_monitor: crate::window_chrome::window_mode_requested().covers_monitor(),
        // The focus-on-launch switch.
        focus_on_launch: crate::qol_window::focus_on_launch(),
        restore: None,
    };
    (config, ctx, handler)
}

impl MapView {
    /// The viewer as a handler, before any surface: a window's loop
    /// ([`map_window`]) or a shell hosting it on its own window drives it
    /// (`eden_platform::SurfaceHandler`). `ctx` is the loop's egui context.
    pub(crate) fn new(
        loaders: std::sync::Arc<MapLoaders>,
        content: Option<MapContent>,
        replay: Option<crate::replay::Capture>,
        ctx: egui::Context,
    ) -> Self {
        Self {
            content,
            loaders,
            path_source_set: false,
            loading: None,
            arrived: None,
            camera_hover: std::cell::Cell::new(false),
            installing: None,
            foliage_load: None,
            foliage_fade: None,
            parts_wait: None,
            runtime: tokio::runtime::Handle::try_current().ok(),
            list: MapList::new(),
            props_window: props_window::PropsWindow::default(),
            pinch: crate::ui_demo::pinch::Pinch::with_step(crate::ui_demo::pinch::NOTCH_OUT),
            effects_window: effects_window::EffectsWindow::default(),
            replay,
            pending_textures: crate::epaint_adapter::UiTextures::default(),
            orbit: None,
            cinematic_hold: None,
            clipboard: eden_platform::SystemClipboard::new(),
            clock: MapClock::new(),
            glide: crate::map_controls::ClickGlide::default(),
            ctx,
            renderer: None,
            size: eden_platform::SurfaceSize {
                width: 0,
                height: 0,
            },
            failed: None,
            recovered: None,
            surface: None,
            build_retry: surface_retry::BuildRetry::default(),
            ui_layers: crate::epaint_adapter::LayerMeshes::default(),
            triage: None,
            bug: bug::BugState::default(),
            auto_shot: false,
            window_shot: None,
            triage_status: None,
            aim: crate::triage::Aim::default(),
            timing: crate::frame_timing::FrameTiming::from_env(),
            frame_stats: crate::frame_stats::FrameStats::default(),
            overlay: None,
            world_covered: false,
            maps_hud: crate::maps_hud::MapsHud::default(),
            hotkeys: keys::ViewHotkeys::default(),
            dev: crate::agent_view::DevSettings::load(),
            armory_switch: false,
            fov_y: crate::map_controls::FOV_Y,
            binds: crate::agent_view::input::key_binds(),
            loading_screen: None,
            session_pending: None,
            loading_spec: None,
            session_world: None,
            session_file: None,
            returning: false,
            return_asked: false,
            chrome: crate::window_chrome::WindowChrome::from_env(),
            audio: None,
            player_dead_seen: None,
            world_orders: Vec::new(),
            ui_hidden: false,
            chrome_art: crate::window_chrome::ChromeArt::default(),
            explorer: false,
            explore_warned: false,
            exit_armed: None,
            exit_now: false,
            select: select::SelectHost::default(),
            physics: physics::PhysicsHost::default(),
        }
    }

    /// The map explorer (`EDEN_MAP=list`): the list, always open on the left,
    /// and the map picked from it. The props always draw: `eden-dev.txt`'s
    /// "props" switch is overridden on. No occluder fade: there is no player
    /// for a prop to hide. Triage: Ctrl+Shift+F9 works (Ctrl and Shift fly the
    /// camera down and fast on the way to F9); `/bug` arms it from a world's
    /// chat. Ctrl+Shift+H (`crate::hide_ui`) still hides and shows the list.
    pub(crate) fn set_explorer(&mut self) {
        self.explorer = true;
        self.list.place(false);
        self.dev.props = true;
        // No player for a prop to hide: no occluder fade (the list's "prop
        // fade" row turns it on).
        self.set_occluder_fade(false);
        // The map list from the archive, or from the container without one.
        self.list.start_sweep();
    }

    /// The props' occluder fade on or off (`MapClock::occluder_fade`), with
    /// the list's "prop fade" row showing it. The client's rule fades a prop
    /// between the camera and the player; a viewer with no session has none.
    pub(crate) fn set_occluder_fade(&mut self, on: bool) {
        self.clock.occluder_fade = on;
        self.list.prop_fade = on;
    }

    /// The interface toggle (`crate::hide_ui`): the game layer's UI frames,
    /// the caption buttons and the egui panels hide, or show again.
    pub(crate) fn set_interface_hidden(&mut self, hidden: bool) {
        self.ui_hidden = hidden;
        self.chrome.set_ui_hidden(hidden);
        if let Some(overlay) = self.overlay.as_mut() {
            overlay.set_interface_hidden(hidden);
        }
        if hidden {
            // The list is not drawn: its last rect covers nothing.
            self.list.panel = None;
        } else {
            self.bug_interface_shown();
        }
    }

    /// Whether the interface toggle hides the interface.
    pub(crate) const fn interface_hidden(&self) -> bool {
        self.ui_hidden
    }

    /// Whether the pointer turns the camera.
    pub(crate) fn looking(&self) -> bool {
        crate::agent_view::input::mouse_looking(self.content.as_ref())
    }

    /// Flips the interface toggle.
    pub(super) fn toggle_interface(&mut self) {
        self.set_interface_hidden(!self.ui_hidden);
    }

    /// (OURS): detaches the view from
    /// the session's character on the same map, or brings it back
    /// (`agent_view::api::set_detached`: the character stops, the free camera is
    /// held on, the agents hide, no world input orders anything). The Dev
    /// menu's "Explorer view" box follows. Only in a session.
    ///
    /// Brought back from another map (a list click while
    /// detached), the session's own map is asked for again.
    pub(crate) fn set_detached(&mut self, on: bool) {
        if !on && self.away() {
            self.return_asked = true;
        }
        self.dev.explorer_view = on && self.session_world.is_some();
        if self.dev.explorer_view && !self.detached() {
            // The explorer's list comes with it.
            self.list.open_panel();
        }
        crate::agent_view::api::set_detached(self.content.as_ref(), self.dev.explorer_view);
    }

    /// The explorer's exit this frame (`exit_bar`): its button, or an Esc
    /// no text box, popup or capture took.
    fn exit_frame(&mut self, ctx: &egui::Context, kind: Option<exit_bar::ExitKind>, pressed: bool) {
        let Some(kind) = kind else {
            self.exit_armed = None;
            return;
        };
        let now = ctx.input(|input| input.time);
        if self
            .exit_armed
            .is_some_and(|at| now - at > exit_bar::ARM_SECONDS)
        {
            self.exit_armed = None;
        }
        let escape = ctx.input(exit_bar::escape_pressed)
            && !ctx.egui_wants_keyboard_input()
            && !egui::Popup::is_any_open(ctx)
            && self.triage.is_none()
            && !self.aim.armed();
        let verdict = if pressed {
            Some(exit_bar::EscapeVerdict::Exit)
        } else {
            escape.then(|| exit_bar::on_escape(kind, self.exit_armed, now))
        };
        match (verdict, kind) {
            (None, _) => {}
            (Some(exit_bar::EscapeVerdict::Arm), _) => {
                self.exit_armed = Some(now);
                ctx.request_repaint_after(std::time::Duration::from_secs(4));
            }
            (Some(exit_bar::EscapeVerdict::Exit), exit_bar::ExitKind::BackToGame) => {
                self.exit_armed = None;
                self.set_detached(false);
                let line = eden_client::eden_text::EdenText::ExploreOff;
                self.world_ui(|ui, _, _| ui.explore_line(line));
            }
            (Some(exit_bar::EscapeVerdict::Exit), exit_bar::ExitKind::ExitExplorer) => {
                crate::report(&format_args!("the map explorer: exit asked"));
                self.exit_now = true;
            }
        }
    }

    /// Whether the view is detached ([`MapView::set_detached`]): the shell
    /// then sends none of the world's orders (`Shell::follow_world_ui`).
    ///
    /// A session's view on another map is detached too.
    pub(crate) fn detached(&self) -> bool {
        crate::agent_view::api::detached(self.content.as_ref()) || self.away()
    }

    /// OURS: a script's walk to a point, as the `Move` hotkey's.
    pub(crate) fn walk_to(&self, at: [f32; 2]) {
        crate::agent_view::input::walk_to(self.content.as_ref(), at);
    }

    /// OURS: what the maps know of the instance and the character, for scripts.
    pub(crate) const fn script_maps(&self) -> &crate::maps_hud::MapsHud {
        &self.maps_hud
    }

    /// OURS: the camera the frame is drawn with, for scripts: its place, what
    /// it looks at and its field of view.
    pub(crate) fn script_camera(&self) -> Option<([f32; 3], [f32; 3], f32)> {
        self.orbit
            .map(|orbit| (orbit.eye(), orbit.focus(), self.fov_y))
    }

    /// The player's character gave up the client control (an attack, follow,
    /// interact, pickup or use order): the walk stops too, autorun off
    /// (`agent_view::api::drop_own_control`).
    pub(crate) fn remove_walk_client_control(&mut self) {
        crate::agent_view::api::drop_own_control(self.content.as_ref());
    }

    /// A session's view shows another map (a list click
    /// while detached) and its own is not on its way back in.
    fn away(&self) -> bool {
        self.foreign_map() && !self.returning
    }

    /// Whether the view left a foreign map since the last
    /// call: the shell answers with [`Self::return_to_session`].
    pub(crate) const fn take_return_asked(&mut self) -> bool {
        std::mem::replace(&mut self.return_asked, false)
    }

    /// Loads the session's own map (`entry`, the shell's)
    /// again after a look at another, as [`Self::load_session_map`], the
    /// instance's `/explore` warning kept (it is the same instance).
    pub(crate) fn return_to_session(
        &mut self,
        entry: eden_client::session::flow::MapEntry,
        spec: Option<LoadingSpec>,
    ) {
        let warned = self.explore_warned;
        self.load_session_map(entry, spec);
        self.explore_warned = warned;
    }

    /// The game orders since the last call, for the shell to
    /// hand the game link.
    pub(crate) fn take_world_orders(&mut self) -> Vec<eden_client::inventory::ItemOrder> {
        std::mem::take(&mut self.world_orders)
    }

    /// The orders the shell sends now, from every window: the travel confirm
    /// repeats the last travel among them.
    pub(crate) fn world_travels_sent(&mut self, orders: &[eden_client::inventory::ItemOrder]) {
        self.maps_hud.travels_sent(orders);
    }

    /// Plays through `audio` (the shell's engine) instead of opening one.
    pub(crate) fn set_audio(&mut self, audio: crate::audio::SharedAudio) {
        self.audio = Some(audio);
    }

    /// A cinematic's `EnvFade(a, b)` calls on the
    /// loaded map: recorded (`eden_client::map_content::sky::push_env_fade`), the
    /// environment decoded again (`crate::map_load::content::refresh_environment`) and uploaded.
    fn apply_env_fades(&mut self, fades: &[(u16, u16)]) {
        let Some(content) = self.content.as_mut() else {
            return;
        };
        for &(a, b) in fades {
            eden_client::map_content::sky::push_env_fade(content.file_id, a, b);
        }
        let Some(loader) = crate::map_load::loaders::session_map_loader() else {
            return;
        };
        crate::map_load::content::refresh_environment(content, &loader);
        if let Some(renderer) = self.renderer.as_mut() {
            if let Some(scene) = eden_render::WorldFrame::world_scene(renderer) {
                scene.clear_subject(eden_render::Subject::Environment);
            }
            if let Err(error) = upload::upload_environment(content, renderer, &mut self.clock) {
                report(&format_args!(
                    "cinematic EnvFade: the environment upload failed: {error}"
                ));
            }
        }
    }

    /// The renderer, for the window's next host (`crate::shell`).
    /// The sound, when it is open (the app going to the background mutes it).
    pub(crate) fn audio(&self) -> Option<&crate::audio::SharedAudio> {
        self.audio.as_ref()
    }

    /// The game layer drawn over the world, its input taken first.
    pub(crate) fn set_overlay(&mut self, mut overlay: crate::ui_demo::overlay::GameOverlay) {
        overlay.set_interface_hidden(self.ui_hidden);
        self.overlay = Some(overlay);
        // The game frames keep their places; the map list moves off them.
        self.list.place(true);
        // The chat reads its bound keys with the viewer's binds.
        let binds = self.binds.clone();
        self.world_ui(|ui, _, _| ui.set_binds(binds));
    }

    /// Whether the game layer's focused control holds the keyboard: not while
    /// an egui widget has the focus, which wins (a press on an egui window
    /// leaves the tree's focus as it was).
    fn game_holds_keyboard(&self) -> bool {
        !self.ctx.egui_wants_keyboard_input()
            && self
                .overlay
                .as_ref()
                .is_some_and(crate::ui_demo::overlay::GameOverlay::keyboard_captured)
    }

    /// The game layer, taken off the world (the shell keeps its caches).
    pub(crate) const fn take_overlay(&mut self) -> Option<crate::ui_demo::overlay::GameOverlay> {
        self.overlay.take()
    }
}

/// The map viewer's state between frames.
#[allow(clippy::struct_excessive_bools, reason = "independent view switches")]
pub(crate) struct MapView {
    /// The map on screen, or `None` when the viewer has not been given one.
    ///
    /// **`Option` because browsing is now the entry**, not a fallback: a viewer
    /// opened without `EDEN_MAP` starts with the list up and nothing drawn,
    /// which is the state it is opened in.
    pub(crate) content: Option<MapContent>,
    /// The three asset chains, **held open for the life of the window** and
    /// shared with the loading thread. See [`MapLoaders`].
    loaders: std::sync::Arc<MapLoaders>,
    /// The quest path's planner was handed a reader of `loaders`.
    path_source_set: bool,
    /// The load running on a worker thread, if any. See [`map_load`].
    loading: Option<map_load::Background<MapContent>>,
    /// A finished load's content, held for ONE frame so the bar can say
    /// "GPU upload" before the upload blocks the next frame.
    arrived: Option<MapContent>,
    /// A right press at the pointer was the 3D view's, with no egui panel or
    /// game frame that takes one on it, last frame (`Self::camera_press`).
    camera_hover: std::cell::Cell<bool>,
    /// The arrived map going on screen one step per frame, behind the
    /// loading screen (`load::Install`).
    installing: Option<load::Install>,
    /// The shown map's foliage, loading on a worker after the map showed.
    foliage_load: Option<map_load::Background<eden_client::map_content::foliage::draw::MapFoliage>>,
    /// When the late foliage arrived: it fades in over `load::FOLIAGE_FADE_IN`.
    foliage_fade: Option<std::time::Instant>,
    /// The map whose parts wait for their pipelines, and since when
    /// ([`MapView::poll_waiting_parts`]).
    parts_wait: Option<load::PartsWait>,
    /// The runtime `run_map` entered, re-entered by the loading thread: a
    /// network-backed chain spawns its fetches on it.
    runtime: Option<tokio::runtime::Handle>,
    /// The list panel, and the click it is holding.
    list: MapList,
    /// The explorer's Props window (`props_window`), opened from the list.
    props_window: props_window::PropsWindow,
    /// Mobile: the two-finger pinch, sent as the wheel (`MapView::pinch_input`).
    pinch: crate::ui_demo::pinch::Pinch,
    /// The explorer's Effects window (`effects_window`), opened from the list.
    effects_window: effects_window::EffectsWindow,
    /// The recorded capture's legs, when the viewer was opened on one.
    ///
    /// **`Option`, and the whole difference between the two entry points.**
    /// `None` is the map browser; `Some` is a replay, and then every map on
    /// screen and every opening camera came out of the capture.
    replay: Option<crate::replay::Capture>,
    /// Texture uploads egui has emitted but the GPU has not taken yet.
    ///
    /// **Carried rather than dropped when a frame is skipped** (the old egui
    /// pregame's Trap 2, `UiTextures::append`): egui emits each delta once, so a
    /// frame that does not present still owes them, and losing them loses the
    /// font atlas for the rest of the run.
    pending_textures: crate::epaint_adapter::UiTextures,
    /// The camera, as **state the user steers** rather than a derivation.
    ///
    /// `None` until the window exists, because the opening pose needs an
    /// aspect and a field of view; the surface supplies both.
    orbit: Option<eden_render::controls::Orbit>,
    /// The gameplay orbit and field of view a playing cinematic took the
    /// view from, handed back at its end.
    cinematic_hold: Option<(eden_render::controls::Orbit, f32)>,
    /// The OS clipboard egui's copies go to. The workspace builds `egui-winit`
    /// without its clipboard (`Cargo.toml`, the `arboard` note), so egui's
    /// `OutputCommand::CopyText` would otherwise be dropped.
    clipboard: eden_platform::SystemClipboard,
    /// What the water surface moves on. See [`MapClock`].
    clock: MapClock,
    /// The double-click glide: a depth pick under the cursor, then an eased
    /// move of the orbit focus onto it. See [`crate::map_controls::ClickGlide`].
    glide: crate::map_controls::ClickGlide,
    ctx: egui::Context,
    renderer: Option<eden_render::WindowUi>,
    /// The game layer's cached runs, converted once each.
    ui_layers: crate::epaint_adapter::LayerMeshes,
    size: eden_platform::SurfaceSize,
    /// The last render failure, **recorded and not fatal**.
    ///
    /// **It does not end the loop**: that is right for a diagnostic mode that
    /// draws one picture and wrong for a window somebody is dragging, where a
    /// single failed acquire would close the viewer mid-gesture. It is reported once
    /// per distinct failure and the loop keeps running, so a transient fault
    /// costs a frame rather than the session.
    failed: Option<String>,
    /// The failure the world was last rebuilt for
    /// (`eden_render::WindowUi::rebuild_world`), once per failure; cleared
    /// by a presented frame.
    recovered: Option<String>,
    /// The window the renderer was built on, so a lost
    /// device can be built again on it (`MapView::rebuild_lost_device`).
    surface: Option<std::sync::Arc<eden_platform::WindowTarget>>,
    /// The renderer build tried again after it failed (`surface_retry`).
    build_retry: surface_retry::BuildRetry,
    /// A triage capture waiting for its frame and depth texel (`triage`).
    triage: Option<crate::triage::Pending>,
    /// The bug report's grab, its archive's contents and its saved path
    /// (`bug`).
    bug: bug::BugState,
    /// An automatic screenshot's readback is due (`auto_shot`).
    auto_shot: bool,
    /// That readback is a toolbox window's screenshot: its crop (`auto_shot`).
    window_shot: Option<crate::world_ui::hud::toolbox_settings::WindowShot>,
    /// The last capture's path, or why it failed; shown top right.
    triage_status: Option<String>,
    /// Where a capture points: Ctrl+Shift+F9 at the pointer, `/bug` at the next
    /// map click ([`crate::triage::Aim`]).
    pub(crate) aim: crate::triage::Aim,
    /// `EDEN_FRAME_TIMING`'s file, when it is set (`frame_timing`).
    timing: Option<crate::frame_timing::FrameTiming>,
    /// The frame-time histogram (`frame_stats`): its log line and the triage
    /// report's.
    frame_stats: crate::frame_stats::FrameStats,
    /// The game layer over the world (`crate::world_ui`), when a session's
    /// shell gave the viewer one.
    overlay: Option<crate::ui_demo::overlay::GameOverlay>,
    /// Last frame the opaque world map covered the world.
    world_covered: bool,
    /// The compass on the game layer (`crate::maps_hud`).
    maps_hud: crate::maps_hud::MapsHud,
    /// Ctrl+Shift+F9 and Escape while the walk held the keyboard (a plain
    /// F9 goes to the game binds: `ToggleAllBags`).
    hotkeys: keys::ViewHotkeys,
    /// Eden's dev settings (`agent_view::DevSettings`, `eden-dev.txt`) and
    /// the view's own switches. Local, never sent.
    dev: crate::agent_view::DevSettings,
    /// The Armory's main-window switch as last seen
    /// (`WorldUi::follow_switch`).
    armory_switch: bool,
    /// The projection's vertical field of view: the Options window's
    /// `CameraFov` (`crate::options::camera_fov_y`), else the viewer's.
    fov_y: f32,
    /// The key binds (`agent_view::input::key_binds`: the client's defaults from
    /// its executable, then Eden's local file): the walk's and the view's.
    pub(crate) binds: eden_client::keybinds::KeyBinds,
    /// The map the game layer's loading screen is up for (`load`).
    loading_screen: Option<u32>,
    /// A session map change waiting to start (`StoC 421`,
    /// [`Self::load_session_map`]): the map, its spawn, its loading screen.
    session_pending: Option<(eden_client::session::flow::MapEntry, Option<LoadingSpec>)>,
    /// The loading screen of the load running, when it is the session's
    /// (`None`: a list load's default screen).
    loading_spec: Option<LoadingSpec>,
    /// The session's world, when a session hosts the viewer: a session map
    /// change draws its agents (`load::agents_from`).
    session_world: Option<crate::ui_flow::session_world::SessionWorld>,
    /// The session's map file (its first map, then each `StoC 421`'s): a
    /// drawn map that is not it (a list click, a replay leg, the old map
    /// while the session's next one loads) has no mission id the maps HUD may
    /// show (`crate::maps_hud::MapsHud::foreign_map`).
    session_file: Option<u32>,
    /// The session's own map is on its way in
    /// ([`MapView::load_session_map`]), so a foreign map still drawn no
    /// longer counts as away; a list click clears it.
    returning: bool,
    /// The view left a foreign map
    /// ([`MapView::set_detached`]`(false)`): the shell loads the session's
    /// map again ([`MapView::take_return_asked`]).
    return_asked: bool,
    /// The borderless window's caption buttons and frame (`window_chrome`),
    /// drawn by egui here: the viewer has no game art of its own.
    chrome: crate::window_chrome::WindowChrome,
    /// The process's sound engine: the shell's, or opened at the first frame.
    audio: Option<crate::audio::SharedAudio>,
    /// The controlled player's dead bit last frame (`None`: no
    /// session world yet), for the death / resurrection sounds.
    player_dead_seen: Option<bool>,
    /// Game orders the maps and the agent view gave (flags, strokes, travel,
    /// target selection) until the shell takes them
    /// ([`MapView::take_world_orders`]).
    world_orders: Vec<eden_client::inventory::ItemOrder>,
    /// Ctrl+Shift+H hid the interface (`crate::hide_ui`): the game layer's UI
    /// and every egui panel; the world draws on.
    ui_hidden: bool,
    /// The caption buttons' sheet for the egui chrome (no game layer).
    chrome_art: crate::window_chrome::ChromeArt,
    /// The map explorer: the list and the picked map only
    /// ([`MapView::set_explorer`]).
    explorer: bool,
    /// This instance's explorable warning was confirmed
    /// (`detached::explore`); a server map change clears it.
    explore_warned: bool,
    /// The explorer's exit (`exit_bar`): when a first Esc asked for a
    /// second, and the window ends after this frame.
    exit_armed: Option<f64>,
    exit_now: bool,
    /// The explorer's prop selection, wireframe and properties
    /// window (`select`).
    select: select::SelectHost,
    /// The prop physics overlay (`physics`).
    physics: physics::PhysicsHost,
}

/// Orders kept for the shell between frames (a viewer without a session
/// keeps only the newest).
const MAX_WORLD_ORDERS: usize = 64;

/// The viewer's renderer in the log's build lines (`surface_retry`).
const RENDERER: &str = "the map renderer";

/// The three asset chains the map window loads from, shared with the thread
/// that does the loading.
///
/// **Held open for the life of the window**: opening a chain is most of what a
/// load costs. Geometry, textures and foliage are separate chains because they
/// fail independently (`surface_loader`'s docs).
pub(crate) struct MapLoaders {
    pub(crate) loader: eden_client::map_content::geometry::MapLoader,
    pub(crate) surfaces: eden_client::map_content::textures::SurfaceLoader,
    pub(crate) foliage_chain: eden_client::map_content::foliage::draw::FoliageLoader,
}

impl eden_platform::SurfaceHandler for MapView {
    fn surface_ready(
        &mut self,
        window: std::sync::Arc<eden_platform::WindowTarget>,
        size: eden_platform::SurfaceSize,
    ) {
        self.size = size;
        self.surface = Some(std::sync::Arc::clone(&window));

        // The opening pose, per map. `Orbit::framing` shares its 20 % margin
        // with `frame_bounding_box` rather than restating it, so the viewer
        // opens where the derived camera would have put it -- and can then be
        // moved, which is the whole difference.
        //
        // `OPENING_PITCH` is 0.9 rad and NOT plan view, and that is numerical
        // rather than aesthetic: at `PITCH_LIMIT` the view direction sits 0.57°
        // from `basis.up`, `Orbit::camera` hands that same `up` to `look_at`,
        // and the screen-up axis is then a cross product of two nearly-parallel
        // vectors -- so it swings on a sub-degree change and the picture spins.
        // **`opening_orbit`, not `frame_on`**: a replay leg opens at the
        // capture's spawn and a map picked from the list opens framed, and that
        // choice belongs in one place for both entry points.
        //
        // No map yet (the map explorer, `EDEN_MAP=list`): no pose until a
        // pick installs one (`load`), but the renderer is still built --
        // returning here left the window with no renderer, so neither the
        // list nor a picked map ever drew.
        if let Some((bounds, spawn)) = self
            .content
            .as_ref()
            .map(|content| (content.bounds, content.spawn))
        {
            // A named view (`EDEN_CAMERA`) wins.
            let named = camera::env_orbit();
            match named.map_or_else(|| crate::replay::opening_orbit(bounds, spawn), Ok) {
                Ok(orbit) => self.orbit = Some(orbit),
                Err(error) => {
                    report(&format_args!(
                        "no opening camera ({error}); the window will draw the clear \
                         colour until a map is picked"
                    ));
                }
            }
        }

        if let (Some(timing), Some(kept)) = (self.timing.as_mut(), self.renderer.as_ref()) {
            // A kept device's counters carry the last host's builds.
            timing.since(kept.pipeline_stats());
        }
        // The renderer the window's last host left (`crate::shell`), when
        // there is one: its device and swapchain take the world.
        let built = eden_render::WindowUi::with_scene_from(
            self.renderer.take(),
            window,
            [size.width, size.height],
            map_scene_camera(),
            // Construction-time only: `upload_map` replaces it with the map's
            // own rig (`prop_rig`) once content is loaded.
            eden_render::light::rig_uniform(),
        );
        match built {
            Ok(renderer) => {
                crate::bug_report::machine::note_card(renderer.card_probe());
                self.renderer = Some(renderer);
                self.build_retry.built(RENDERER);
                // The first world's agents: as a map switch's
                // (`agent_view::api::load_off_frame`).
                crate::agent_view::api::load_off_frame(self.content.as_ref());
                match self.load_content() {
                    Ok(parts) => {
                        let shown = self.content.as_ref().map(|content| {
                            (
                                content.file_id,
                                content.terrain.patches().len(),
                                content.tiles.len(),
                            )
                        });
                        if let Some((file_id, patches, tiles)) = shown {
                            tracing::info!(
                                file_id,
                                terrain_patches = patches,
                                tile_slices = tiles,
                                prop_parts = parts,
                                width = size.width,
                                height = size.height,
                                "map: renderer ready"
                            );
                            report(&format_args!(
                                "map {file_id}: {patches} textured terrain patches over \
                                 {tiles} tile slices, and {parts} prop parts; the window \
                                 is drawing"
                            ));
                            self.list.status = Some(format!(
                                "map {file_id}: {patches} patches, {tiles} tile slices, \
                                 {parts} prop parts"
                            ));
                        } else {
                            report(&format_args!(
                                "the window is drawing; pick a map from the list"
                            ));
                            self.list.status =
                                Some("no map loaded -- pick one from the list".to_string());
                        }
                    }
                    Err(error) => {
                        report(&format_args!("{error}"));
                        self.note_failure(&error);
                    }
                }
                self.aim();
            }
            Err(error) => self.build_failed(&error),
        }
    }

    /// The keyboard (`map_view::keys`): the walk holds it, and so does a
    /// focused game control (the chat's message edit), whose typed text then
    /// never enters egui.
    fn keyboard_captured(&self) -> bool {
        self.walk_holds_keyboard() || self.game_holds_keyboard()
    }

    /// The camera's buttons over the 3D view: the right button's
    /// look (the viewer and the follow camera) and the middle button's
    /// orbit. The left button is the world's click and the viewer's pan, so
    /// it keeps the cursor.
    fn camera_press(&self, button: egui::PointerButton) -> bool {
        matches!(
            button,
            egui::PointerButton::Secondary | egui::PointerButton::Middle
        ) && self.camera_hover.get()
    }

    /// A key goes the held keys' way; typed text to the game layer's focused
    /// control, if any (no IME over the world).
    fn game_keyboard(&mut self, event: eden_platform::GameKeyboard) {
        if let eden_platform::GameKeyboard::Text(text) = &event {
            if let Some(overlay) = self.overlay.as_mut() {
                overlay.game_text(text);
            }
            return;
        }
        self.name_key(&event);
        self.held_key(&event);
    }

    fn surface_resized(&mut self, size: eden_platform::SurfaceSize) {
        self.size = size;
        self.build_retry.wake(std::time::Instant::now());
        if let Some(renderer) = self.renderer.as_mut()
            && let Err(error) = renderer.resize([size.width, size.height])
        {
            report(&format_args!("the map renderer will not resize: {error}"));
            self.note_failure(&error);
            if !error.is_device_lost() {
                return;
            }
            self.rebuild_lost_device();
        }
        if let Some(overlay) = self.overlay.as_mut() {
            overlay.set_device([size.width, size.height]);
        }
        // The aspect changed, so the matrix both passes share has changed.
        self.aim();
    }

    #[allow(
        clippy::too_many_lines,
        reason = "one egui pass in order; the window command added two field lines (window_chrome)"
    )]
    #[allow(clippy::similar_names, reason = "voice and voices of one view")]
    fn frame(&mut self, mut input: egui::RawInput) -> eden_platform::FrameOutput {
        let began = std::time::Instant::now();
        // (`frames_in_flight` 2): no wait here. This
        // frame's CPU work overlaps the last frame's GPU work; the render
        // waits it before its uploads, and every host write that can come
        // earlier waits it where it writes (`eden_render::frame_gate`).
        // `EDEN_FRAME_TIMING=1`'s stage split (`frame_timing`).
        let mut split = crate::frame_timing::FrameSplit::start(began);
        let focused = input.focused;
        self.clicker_input(&mut input);
        self.touch_input(&mut input);
        self.pinch_input(&mut input);
        let (window, chrome) = self.take_input(&mut input, &mut split);
        // **The load advances here, before the panel is drawn.** A click from
        // last frame starts a worker; a finished worker's map is installed one
        // frame after it arrives. See `MapView::apply_pending`.
        self.apply_pending();
        // Was "input+load", now split by the marks above.
        split.mark("load");
        // With a game layer the load shows as its loading screen instead.
        let loading = self
            .loading
            .as_ref()
            .filter(|_| self.overlay.is_none())
            .map(|load| (load.id, load.progress.snapshot()));

        // The list draws into a side panel; the map is drawn under it by the
        // terrain pass and `Scene`, which do not go through egui.
        let ctx = self.ctx.clone();
        let shown = self.content.as_ref().map(|content| content.file_id);
        // A session's detached view shows the list and
        // the Prop window again.
        let detached = self.detached();
        let selected_prop = self.selected_prop();
        let list = &mut self.list;
        let props_window = &mut self.props_window;
        let effects_window = &mut self.effects_window;
        let physics_host = &mut self.physics;
        // A session picks the map: no list, no dev row for it.
        let session = self.session_world.is_some();
        let mut replay = self.replay.as_mut();
        // The response the camera is steered from, allocated inside the pass
        // and read after it.
        let mut steering = None;
        let triage_status = self.triage_status.as_deref();
        // The bug report's grab shows no corner popup: its window follows.
        let triage_busy = self.triage.is_some() && !self.bug.grabbing();
        let triage_armed = self.aim.armed();
        // Ctrl+Shift+H: no panel at all, the map's viewport only
        // (`crate::hide_ui`).
        let panels = !self.ui_hidden;
        // The explorer's prop properties window.
        let select = &mut self.select;
        let sheet = self.chrome_art.texture(&ctx, &chrome);
        // The explorer's exit (`exit_bar`).
        let exit_kind = exit_bar::kind(session, detached, self.explorer);
        let exit_armed = self.exit_armed.is_some();
        let mut exit_pressed = false;
        let mut output = ctx.run_ui(input, |ui| {
            // Mobile: the on-screen stick's ring and knob while a finger holds it.
            #[cfg(target_os = "android")]
            if let Some((origin, [x, y])) = eden_platform::gamepad::android::stick_shown() {
                let ppp = ui.ctx().pixels_per_point();
                let radius = ui.ctx().content_rect().height()
                    * eden_platform::gamepad::android::STICK_RADIUS;
                let centre = egui::pos2(origin[0] / ppp, origin[1] / ppp);
                let painter = ui.ctx().layer_painter(egui::LayerId::new(
                    egui::Order::Foreground,
                    egui::Id::unique("eden_touch_stick"),
                ));
                let white = egui::Color32::from_white_alpha(90);
                painter.circle_stroke(centre, radius, egui::Stroke::new(3.0, white));
                #[allow(clippy::arithmetic_side_effects, reason = "screen points")]
                painter.circle_filled(centre + egui::vec2(x, y) * radius, radius * 0.35, white);
            }
            // The legs first: it is a top strip and the list is a side panel,
            // so the strip claims its height before the panel takes the rest.
            //
            // `as_deref_mut` rather than a move: `run_ui` takes an `FnMut`, so
            // the closure may run more than once and cannot consume the
            // borrow.
            if panels {
                if let Some(legs) = replay.as_deref_mut() {
                    crate::replay::show_legs(legs, ui);
                }
                list.show_unless_session(ui, shown, session, detached);
                if !session || detached {
                    props_window.show(ui, list, selected_prop, physics_host);
                    effects_window.show(ui, list.effects_window, list);
                }
                if let Some((file_id, snapshot)) = loading {
                    show_load_progress(ui, file_id, snapshot);
                }
            }
            if let Some(kind) = exit_kind {
                exit_pressed |= exit_bar::show(ui.ctx(), kind, exit_armed);
            }
            if panels {
                // The explorer too: Ctrl+Shift flies its
                // camera down and fast on the way to F9.
                crate::triage::show(ui, triage_status, triage_busy, triage_armed);
                let overlay = select.show(ui.ctx(), select::PhysicsRows::of(physics_host));
                physics_host.overlay = overlay;
            }
            // **The viewport is whatever the panels left, and it is allocated
            // as a widget.** The map is drawn under the UI by the terrain pass
            // and `Scene`, so there is no `egui::Image` to interact with --
            // but without a `Response` there is nobody for egui to route the
            // pointer to, and the camera would be back to reading raw events.
            // `Sense::click_and_drag` is what makes the drag reach
            // `map_controls::steer_orbit`.
            steering =
                Some(ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag()));
            // OURS: the scripts' windows, over the game's interface.
            crate::script_windows::paint(ui.ctx());
            chrome.paint(ui.ctx(), sheet);
        });

        split.mark("egui");
        // A selected label's Ctrl+C (and a row's "copy")
        // reaches the OS clipboard.
        serve_copies(&mut output.platform_output, &mut self.clipboard);
        self.exit_frame(&ctx, exit_kind, exit_pressed);
        // **Steered after the UI pass, because the response is its input.**
        // egui has by then decided whether this frame's drag belonged to the
        // map or to a panel, which is the question the old raw-event path
        // could not ask.
        let moved = steering
            .as_ref()
            .is_some_and(|response| self.steer(&ctx, response));
        let glided = self.glide_frame(&ctx, steering.as_ref(), moved);
        self.select_frame(&ctx, steering.as_ref());
        // `/bug` typed in the chat arms the capture.
        let bug = self
            .world_ui(|ui, _, _| ui.take_bug_asked())
            .unwrap_or(false);
        self.triage_input(&ctx, steering.as_ref(), bug);
        self.props_window_frame();
        self.effects_window_frame();
        self.dev_frame();
        self.set_hover_pointer(&ctx, steering.as_ref());
        let ppp = ctx.pixels_per_point();
        if self.world_ui(|ui, _, _| ui.take_autorun_press()) == Some(true) {
            crate::agent_view::input::toggle_autorun(self.content.as_ref());
        }
        let autorun = crate::agent_view::input::autorun(self.content.as_ref());
        self.world_ui(|ui, tree, _| ui.set_mobile_view(tree, ppp, autorun));
        self.world_ui_prefs_frame();
        self.world_drop_frame();
        split.mark("steer+world ui input");
        self.observer_frame();
        crate::agent_view::input::walk_frame(
            self.content.as_ref(),
            &ctx,
            steering.as_ref(),
            &mut self.orbit,
            self.dev,
        );
        self.clock
            .set_frozen(self.dev.freeze && self.session_world.is_none());
        split.mark("walk+world+camera");
        self.world_orders_frame();
        work::part("world orders");
        // The look captures the pointer, so turning does not stop when the
        // cursor reaches the screen edge (`FrameOutput::capture_pointer`):
        // the free viewer's right drag, or the follow camera's look, which
        // the right button holds whatever the left does.
        let looking = steering
            .as_ref()
            .is_some_and(|response| response.dragged_by(egui::PointerButton::Secondary))
            || crate::agent_view::input::mouse_looking(self.content.as_ref());
        // **Aimed every frame once there is water, not only on a gesture.**
        // The camera has not changed, but `plane_z` and `time` have: the whole
        // surface rises and falls on the client's four-sine bob and the two
        // layers scroll along the map's wind. A camera-only trigger would draw
        // a frozen sea. Everything else `aim` sets is idempotent, so the extra
        // calls cost one matrix build.
        let animated = self
            .content
            .as_ref()
            .is_some_and(|content| content.water.is_some() || content.agents.animates())
            || self.clock.props.animates()
            // Its schedule and easing run on frames.
            || self.clock.weather.running();
        // A cinematic holds the view.
        let cinematic = self.cinematic_camera_frame();
        // The agent view's UI hides while one plays.
        crate::agent_view::api::set_cinematic(self.content.as_ref(), self.cinematic_hold.is_some());
        // A cinematic's start turns the prop fade off and
        // the zone fade off: no prop fades for the cinematic's camera.
        // Applied with the occluder fade switch in `agent_view::animate`.
        self.clock.cinematic = self.cinematic_hold.is_some();
        // While the opaque world map covers the world (its
        // render is skipped), the props' and agents' poses are not built
        // either; the frame that uncovers it aims again.
        let covered = self.maps_hud.world_map_opaque() && !self.ui_hidden;
        let uncovered = std::mem::replace(&mut self.world_covered, covered) && !covered;
        work::part("cinematic camera");
        if !covered && (moved || glided || animated || cinematic || uncovered) {
            self.aim();
        }
        split.mark("scene (props, agents)");
        self.dolls_frame();
        work::part("doll subjects");
        // The agents have moved: their name tags, then the game layer's draw.
        let mut gw = self.world_draw();
        work::part("the frame's end");
        self.sound_frame(&mut gw, focused);
        work::part("sound");
        // The observer's hide box takes the cursor with the interface.
        let no_cursor = looking
            || self
                .world_ui(|ui, _, _| ui.hide_box_hides())
                .unwrap_or(false);
        self.set_world_cursor(gw.as_ref(), no_cursor, &mut output.platform_output);
        // A game edit holding the keyboard (the chat's) asks for the OS text
        // input; an egui text box's own request is kept.
        let ppp = ctx.pixels_per_point();
        if let Some(ime) = self.overlay.as_mut().and_then(|o| o.ime_output(ppp)) {
            output.platform_output.ime = Some(ime);
        }

        work::part("cursor and text input");
        split.mark("world ui+sound");
        // The selected prop's wireframe, through this frame's camera.
        self.select_wireframe(&mut output);
        self.physics_wireframe(&mut output);
        let pending = std::mem::take(&mut self.pending_textures);
        let (textures, ui_frame) = ui_draw(
            &ctx,
            &mut output,
            (gw.as_ref(), &mut self.ui_layers),
            pending,
        );
        split.mark("ui draw");

        // **The clear is the map's own haze colour where there is one.** The game
        // guarantees continuity at the horizon by construction -- the shell's
        // bottom rim IS the map's haze record's `color` and distant terrain fogs to it
        // -- so anything the shell does not cover reads as
        // distance rather than as a hole. Read before the renderer is borrowed
        // because both live on `self`.
        // The zone-blended haze once a frame has applied one (`aim_map`).
        let clear = match self.clock.zone_haze() {
            Some([r, g, b]) => [r, g, b, 1.0],
            None => {
                crate::map_frame::clear_colour(self.content.as_ref().and_then(|c| c.sky.as_ref()))
            }
        };

        self.apply_shadow_request();
        // A URL sent to the browser while Eden fills the
        // screen minimises the window, as the client's
        // URL launch does in
        // its full screen mode.
        let launched = self.maps_hud.take_url_launched();
        let window = window.or_else(|| {
            (launched && self.world_ui(|ui, _, _| ui.fills_screen()).unwrap_or(false))
                .then_some(eden_platform::WindowCommand::Minimise)
        });
        // The Options window's window-mode change, applied to the open window
        // at once (it is rare; it goes before this frame's other command).
        let window = self.chrome.live_window_mode().or(window);
        let retry = self.retry_build();
        let Some(renderer) = self.renderer.as_mut() else {
            self.pending_textures = textures.owed();
            return eden_platform::FrameOutput {
                platform_output: output.platform_output,
                // A failed build waits for its next try (`retry_build`).
                repaint_after: retry.unwrap_or(std::time::Duration::MAX),
                exit: self.exit_now,
                capture_pointer: false,
                window,
            };
        };

        // Awake until a requested pick lands and while a glide runs; otherwise
        // the loop sleeps on `Duration::MAX` with the answer still in flight.
        let busy = self.glide.is_busy() || renderer.depth_pick_busy() || self.triage.is_some();
        // The game layer's 3D viewports (the Inventory doll) take this frame's
        // camera input and load what they show.
        if let (Some(gw), Some(overlay)) = (gw.as_ref(), self.overlay.as_mut())
            && let Err(error) = overlay.feed_viewports(renderer.viewports(), gw)
        {
            crate::report(&format_args!(
                "world ui: a viewport would not update: {error}"
            ));
        }
        // The dolls' share of the frame (`ui_viewport_scene::doll_worker`).
        split.mark("ui viewports");
        let meshes = ui_frame.meshes();
        let segments = ui_frame.segments(&meshes);
        // The world map faded in covers the frame; the world under it is not
        // drawn (OURS). The interface hidden hides the map too: the world
        // draws.
        renderer.set_world_covered(self.maps_hud.world_map_opaque() && !self.ui_hidden);
        // GPU timestamps only while the profiler window is open or a bug
        // report is grabbed.
        let timed = crate::perf_tap::gpu_wanted() || self.bug.grabbing();
        if let Err(error) = renderer.set_gpu_timing(timed) {
            static WARNED: std::sync::atomic::AtomicBool =
                std::sync::atomic::AtomicBool::new(false);
            if !WARNED.swap(true, std::sync::atomic::Ordering::Relaxed) {
                tracing::warn!(%error, "profiler: GPU timing did not start");
            }
        }
        let uploads = textures.uploads();
        let sent = (
            uploads.len(),
            uploads.iter().map(|upload| upload.pixels.len()).sum(),
        );
        let drawn = renderer.render_segments(clear, &uploads, &segments, || {});
        // Before a lost device is rebuilt (`recover_failed_frame`), which
        // drops what is owed.
        self.pending_textures = textures.settle(&drawn, |id| renderer.free_texture(id));
        let presented = matches!(drawn, Ok(eden_render::Frame::Presented));
        // One Tracy frame mark per presented frame.
        if presented {
            eden_render::profile::frame();
        }
        if presented {
            self.frame_stats.frame(
                began,
                renderer.last_phases(),
                (renderer.pipeline_stats(), renderer.memory_stats()),
                &crate::frame_stats::FrameDetail {
                    split: &split,
                    passes: renderer.last_cpu_phases(),
                    sent,
                    gpu: renderer.last_gpu_phases(),
                },
            );
            // The same phases, for the Performance window.
            crate::perf_tap::frame(
                began,
                (split.marks(), renderer.last_cpu_phases()),
                renderer.last_phases().submit_and_wait,
                renderer.last_gpu_phases(),
            );
        }
        if presented && let Some(timing) = self.timing.as_mut() {
            split.mark("render");
            let agents = crate::agent_view::api::take_agent_stages(self.content.as_ref());
            timing.slow_frame(
                began,
                &split,
                agents,
                (renderer.last_phases(), renderer.last_gpu_phases()),
            );
            timing.swapchain(renderer.swapchain_description());
            timing.agents(agents.drawn);
            if let Some(scene) = renderer.scene() {
                let stats = scene.last_record_stats();
                timing.runs(stats.runs_kept, stats.runs_recorded);
            }
            // The host's stages, then the props' and agents' shares of them.
            let (effects, effect_draws) = self.clock.props.last_costs();
            let host: Vec<eden_render::CpuPhase> = split
                .marks()
                .iter()
                .copied()
                .chain([
                    ("prop effects", effects),
                    ("prop effect draws", effect_draws),
                    ("agents advance", agents.advance),
                    ("agents pick", agents.pick),
                    ("agents sync", agents.sync),
                    ("agents pose", agents.pose),
                ])
                .collect();
            if !timing.frame(
                began,
                (
                    renderer.last_phases(),
                    renderer.last_gpu_phases(),
                    (&host, renderer.last_cpu_phases()),
                ),
                renderer.pipeline_stats(),
            ) {
                self.timing = None;
            }
        }
        let repaint_now = match &drawn {
            // `animated` keeps the loop awake for the water. Without it the
            // viewer sleeps on `Duration::MAX` between gestures, which is the
            // right default for a still picture and wrong for a moving sea.
            Ok(eden_render::Frame::Presented) => moved || animated || glided || busy,
            // The swapchain is out of date -- a window being dragged, or a
            // restored Android surface. Tried again soon (`retry_within`), not
            // at once: a surface stuck at a zero extent spun the loop. Nothing
            // was uploaded, so this frame's texture work is still owed.
            Ok(eden_render::Frame::SkippedNeedsResize) => false,
            Err(error) => {
                // **Reported, not fatal.** A viewer that closed on the first
                // failed acquire would shut mid-gesture; a frame is cheap to
                // lose and a session is not.
                self.note_failure(error);
                // A lost device is rebuilt, not retried.
                error.is_device_lost()
            }
        };
        let recover = self.recover_failed_frame(&drawn, presented);
        let repaint_now = repaint_now || recover;

        self.finish_triage(presented);
        // The bug report window's clicks (`bug`).
        self.bug_frame();
        // The saved files that did not read, named in the chat once.
        let held = &crate::saved_file::HELD_FILES;
        if held.lock().is_ok_and(|f| f.is_waiting()) {
            self.world_ui(|ui, _, _| ui.say_held_files(held));
        }
        if crate::card_memory::CARD.owes_line() {
            self.world_ui(|ui, _, _| ui.say_card_memory(&crate::card_memory::CARD));
        }
        // GWToolbox's automatic screenshots (`auto_shot`).
        self.auto_screenshot(presented);

        let retry = drawn.as_ref().ok().and_then(|frame| frame.retry_within());
        let repaint_after = self
            .repaint_after(repaint_now, &output)
            .min(retry.unwrap_or(std::time::Duration::MAX));

        eden_platform::FrameOutput {
            platform_output: output.platform_output,
            repaint_after,
            exit: self.exit_now,
            capture_pointer: looking,
            window,
        }
    }

    fn close_requested(&mut self) -> eden_platform::CloseDecision {
        eden_platform::CloseDecision::Exit
    }

    fn exiting(&mut self) {
        // A worker still loading must not outlive the runtime it entered by
        // much; cancelling makes it stop at its next stage.
        if let Some(load) = self.loading.take() {
            load.cancel();
        }
        if let Some(load) = self.foliage_load.take() {
            load.cancel();
        }
        tracing::info!(
            file_id = self.content.as_ref().map(|content| content.file_id),
            "map: window closed"
        );
    }
}

/// Whether the viewer's egui draws over `pos` (points), as last laid out: a
/// window or area (the closed list's button, the triage
/// panel) or the open map list's `panel`. egui paints after the game layer
/// ([`ui_draw`]), so its cursor stays there ([`world_cursor`]). The map's own
/// response is the background layer's and covers nothing. OURS.
/// Egui's copies this frame (a selected label's Ctrl+C,
/// `Context::copy_text`) written to `clipboard` and taken out of `out`. Only
/// the last copy matters, as a clipboard holds one text.
fn serve_copies(out: &mut egui::PlatformOutput, clipboard: &mut dyn eden_platform::Clipboard) {
    let mut last = None;
    out.commands.retain(|command| match command {
        egui::OutputCommand::CopyText(text) => {
            last = Some(text.clone());
            false
        }
        _ => true,
    });
    if let Some(text) = last {
        clipboard.write(text);
    }
}

#[cfg(test)]
mod copy_tests {
    /// A clipboard that keeps what it is given.
    #[derive(Default)]
    struct Kept(Vec<String>);

    impl eden_platform::Clipboard for Kept {
        fn read(&mut self) -> Option<String> {
            self.0.last().cloned()
        }

        fn write(&mut self, text: String) {
            self.0.push(text);
        }
    }

    /// Egui's copy reaches the clipboard (once, the last
    /// text), and the frame's other commands stay for the platform. A
    /// selected label's Ctrl+C is egui's own `Event::Copy` → `copy_text`.
    /// Fails if the write is dropped.
    #[test]
    fn a_copy_reaches_the_clipboard() {
        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            ui.ctx().copy_text("first".to_owned());
            ui.ctx().copy_text("map 13565".to_owned());
            ui.ctx().open_url(egui::OpenUrl::same_tab("about:blank"));
        });
        let mut kept = Kept::default();
        super::serve_copies(&mut output.platform_output, &mut kept);
        assert_eq!(kept.0, vec!["map 13565".to_owned()]);
        assert!(
            output
                .platform_output
                .commands
                .iter()
                .all(|c| !matches!(c, egui::OutputCommand::CopyText(_))),
            "taken out"
        );
        assert!(
            !output.platform_output.commands.is_empty(),
            "the rest stays"
        );
        // epaint 0.37 debug-asserts a dropped delta is empty (the fonts).
        output.textures_delta.clear();
    }
}

fn egui_covers(ctx: &egui::Context, panel: Option<egui::Rect>, pos: egui::Pos2) -> bool {
    panel.is_some_and(|rect| rect.contains(pos))
        || ctx
            .layer_id_at(pos)
            .is_some_and(|layer| layer.order != egui::Order::Background)
}

/// The cursor over the world: hidden during a mouse look (the cursor hidden;
/// egui-winit re-shows a cursor image every frame), egui's own over its windows
/// and panels (`None`), else the game layer's (`gw`: the arrow over the game, a
/// frame's own cursor over it).
const fn world_cursor(
    gw: eden_ui::game::CursorKind,
    over_egui: bool,
    looking: bool,
) -> Option<eden_ui::game::CursorKind> {
    if looking {
        Some(eden_ui::game::CursorKind::Hidden)
    } else if over_egui {
        None
    } else {
        Some(gw)
    }
}

/// The pointer over `map` (its own layer), whatever buttons are held:
/// `contains_pointer`, not `triage::map_pointer`'s `hovered`. egui un-hovers
/// every widget it is not interacting with while a button is down, and a
/// release of ANY button ends the map's drag — so with the left held after
/// the right's release (left+right walk, then right up) the map was never
/// hovered again until the left came up, the steering's ground froze, and
/// the click-hold walk did not follow the cursor. The client's click-hold walk
/// follows every move over the game view.
fn held_map_pointer(ctx: &egui::Context, map: &egui::Response) -> Option<egui::Pos2> {
    if !map.contains_pointer() {
        return None;
    }
    let global = ctx.input(|input| input.pointer.hover_pos())?;
    (ctx.layer_id_at(global) == Some(map.layer_id)).then(|| {
        ctx.layer_transform_from_global(map.layer_id)
            .map_or(global, |from_global| from_global.mul_pos(global))
    })
}

#[cfg(test)]
mod tests {
    /// **`271` / `272` REACH THE MAP'S PROPS AS PAINTS**: a
    /// colour as itself, a team as its first party's colour, `0` while no party
    /// is known, and team `0` as the revert. Catches both dropped by
    /// `world_maps` (the obelisk's banners never change).
    #[test]
    fn prop_colours_and_teams_become_paints() {
        use super::draw::{PropPaint, prop_paint};
        use eden_link::game::MapMessage;
        let cape = eden_client::tabard::GuildTabard {
            emblem: 9,
            ..Default::default()
        };
        let parties = |team: u32| match team {
            2 => Some((6, None)),
            4 => Some((5, Some(cape))),
            _ => None,
        };
        assert_eq!(
            prop_paint(
                &MapMessage::PropColor {
                    tag: 6059,
                    color: 2
                },
                &parties
            ),
            Some(PropPaint::Colour {
                tag: 6059,
                colour: 2
            })
        );
        assert_eq!(
            prop_paint(&MapMessage::PropTeam { tag: 6059, team: 2 }, &parties),
            Some(PropPaint::Team {
                tag: 6059,
                colour: Some(6),
                tabard: None
            })
        );
        // A guild party's cape rides along.
        assert_eq!(
            prop_paint(&MapMessage::PropTeam { tag: 6059, team: 4 }, &parties),
            Some(PropPaint::Team {
                tag: 6059,
                colour: Some(5),
                tabard: Some(cape)
            })
        );
        assert_eq!(
            prop_paint(&MapMessage::PropTeam { tag: 6059, team: 3 }, &parties),
            Some(PropPaint::Team {
                tag: 6059,
                colour: Some(0),
                tabard: None
            })
        );
        assert_eq!(
            prop_paint(&MapMessage::PropTeam { tag: 6059, team: 0 }, &parties),
            Some(PropPaint::Team {
                tag: 6059,
                colour: None,
                tabard: None
            })
        );
        assert_eq!(
            prop_paint(&MapMessage::PartyError { code: 1 }, &parties),
            None
        );
    }

    /// The window's size, points (the shell's `DEMO_SIZE`).
    const SCREEN: egui::Vec2 = egui::vec2(1280.0, 800.0);

    /// One viewer egui pass as `MapView::frame` draws it (the list, an egui
    /// window, the map's response); the window's centre.
    fn viewer_frame(ctx: &egui::Context, list: &mut super::MapList) -> egui::Pos2 {
        let id = egui::Id::unique("an egui window");
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, SCREEN)),
            ..egui::RawInput::default()
        };
        let mut open = true;
        let mut output = ctx.run_ui(input, |ui| {
            list.show(ui, None);
            egui::Window::new("An egui window")
                .id(id)
                .open(&mut open)
                .default_width(320.0)
                .show(ui.ctx(), |ui| ui.label("A window over the map."));
            ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());
        });
        output.textures_delta.clear();
        ctx.memory(|m| m.area_rect(id))
            .expect("the window")
            .center()
    }

    /// With the left button held after a left+right walk's
    /// right release, egui un-hovers the map, so `triage::map_pointer` loses
    /// the cursor while `held_map_pointer` keeps following it.
    #[test]
    fn the_held_pointer_follows_the_cursor_after_the_other_button_is_released() {
        use egui::{Event, PointerButton, Pos2};
        let ctx = egui::Context::default();
        let button = |pos, button, pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        // One frame with `events`; the pointer the map reports both ways.
        let frame = |events: Vec<Event>| -> (Option<Pos2>, Option<Pos2>) {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Pos2::ZERO, SCREEN)),
                events,
                ..egui::RawInput::default()
            };
            let mut seen = (None, None);
            let mut output = ctx.run_ui(input, |ui| {
                let map = ui.allocate_response(ui.available_size(), egui::Sense::click_and_drag());
                seen = (
                    super::held_map_pointer(ui.ctx(), &map),
                    crate::triage::map_pointer(ui.ctx(), &map),
                );
            });
            output.textures_delta.clear();
            seen
        };
        let start = egui::pos2(300.0, 300.0);
        let moved = egui::pos2(420.0, 360.0);
        frame(vec![Event::PointerMoved(start)]);
        frame(vec![button(start, PointerButton::Primary, true)]);
        frame(vec![button(start, PointerButton::Secondary, true)]);
        frame(vec![button(start, PointerButton::Secondary, false)]);
        let (held, hovered) = frame(vec![Event::PointerMoved(moved)]);
        assert_eq!(
            hovered, None,
            "egui un-hovers the map: the premise of the held walk"
        );
        assert_eq!(held, Some(moved), "the held walk follows the cursor");
    }

    /// What egui draws over the game layer keeps egui's
    /// cursor — its windows and the open map list — and the map
    /// does not.
    #[test]
    fn egui_covers_its_windows_and_the_open_list_but_not_the_map() {
        let ctx = egui::Context::default();
        let mut list = super::MapList::new();
        // The first frame only sizes the window.
        viewer_frame(&ctx, &mut list);
        let toggle = viewer_frame(&ctx, &mut list);
        let panel = list.panel.expect("the bare viewer's list is open");
        assert!(
            super::egui_covers(&ctx, list.panel, toggle),
            "an egui window"
        );
        assert!(
            super::egui_covers(&ctx, list.panel, panel.center()),
            "the list"
        );
        let map = egui::pos2(SCREEN.x * 0.5, SCREEN.y * 0.25);
        assert!(!panel.contains(map));
        assert!(!super::egui_covers(&ctx, list.panel, map), "the map");
        assert!(
            !super::egui_covers(&ctx, None, panel.center()),
            "a closed list covers nothing"
        );
    }

    /// Over the world the cursor is the game layer's, hidden
    /// during a mouse look, and egui's own over egui.
    #[test]
    fn the_world_shows_the_game_cursor_except_over_egui_and_while_looking() {
        use eden_ui::game::{CursorKind, SystemCursor};
        let hand = CursorKind::System(SystemCursor::Hand);
        assert_eq!(
            super::world_cursor(CursorKind::ARROW, false, false),
            Some(CursorKind::ARROW)
        );
        assert_eq!(super::world_cursor(hand, false, false), Some(hand));
        assert_eq!(super::world_cursor(hand, true, false), None, "egui's");
        for over_egui in [false, true] {
            assert_eq!(
                super::world_cursor(hand, over_egui, true),
                Some(CursorKind::Hidden),
                "the look hides it"
            );
        }
    }

    /// The world's game layer turns its
    /// arrow into the client's cursor art (`8957`), not egui's icon.
    #[test]
    #[ignore = "requires the real Gw.dat (4.2 GB), not present in CI or on a machine without the game"]
    fn the_worlds_layer_draws_the_game_arrow_from_the_real_archive() {
        if !crate::ui_demo::real_data::archive_named() {
            return;
        }
        let ctx = egui::Context::default();
        let mut overlay = crate::ui_demo::overlay::GameOverlay::open_with(
            None,
            [1280, 800],
            crate::world_ui::WorldUi::build,
        )
        .expect("the layer opens");
        let gw = overlay.frame(&mut egui::RawInput::default(), &ctx);
        let kind = super::world_cursor(gw.cursor, false, false).expect("the layer's");
        assert_eq!(kind, eden_ui::game::CursorKind::ARROW, "over the game");
        let mut out = egui::PlatformOutput::default();
        overlay.apply_cursor(kind, &mut out);
        let image = out.cursor_image.expect("the client's art");
        assert_eq!(image.size, [32, 32]);
        assert_eq!(out.cursor_icon, egui::CursorIcon::Default);
    }

    /// The viewer over the real archive, no map and no window; `None`
    /// (reported) without the archive.
    fn real_view(ctx: &egui::Context) -> Option<super::MapView> {
        if !crate::ui_demo::real_data::archive_named() {
            return None;
        }
        let (loader, surfaces, foliage_chain) =
            crate::ui_flow::world_loaders().expect("the archive opens");
        let loaders = std::sync::Arc::new(super::MapLoaders {
            loader,
            surfaces,
            foliage_chain,
        });
        Some(super::MapView::new(loaders, None, None, ctx.clone()))
    }

    /// Frames drawn while no renderer builds keep their uploads for the one
    /// that does; a lost device drops what was owed to it, and the game
    /// layer then sends every texture it draws again. **Fails if** the
    /// frame with no renderer drops its work, or `drop_device` leaves the
    /// game layer or the owed work alone. After the drop egui hands the next
    /// renderer its whole font atlas again (it sent it once, to the renderer
    /// just dropped). Needs the archive for the viewer's loaders; skipped
    /// without it. **Fails if** the rebuild stops resending the atlas.
    #[test]
    fn each_renderer_gets_every_ui_texture() {
        use crate::epaint_adapter::{UiTextures, texture_id};
        use eden_platform::SurfaceHandler as _;
        let whole = |textures: &UiTextures| -> std::collections::HashSet<_> {
            let uploads = textures.uploads();
            uploads.iter().filter(|u| u.whole).map(|u| u.id).collect()
        };
        let font = texture_id(egui::TextureId::default());
        let white = texture_id(eden_ui::game::WHITE.texture_id());
        let whole_font_sets = |ctx: &egui::Context| {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                ui.label("Eden");
            });
            let whole = out
                .textures_delta
                .set
                .iter()
                .filter(|(id, _)| **id == egui::TextureId::default())
                .flat_map(|(_, deltas)| deltas.iter())
                .filter(|delta| delta.pos.is_none())
                .count();
            out.textures_delta.clear();
            whole
        };
        let ctx = egui::Context::default();
        let Some(mut view) = real_view(&ctx) else {
            return;
        };
        view.set_overlay(
            crate::ui_demo::overlay::GameOverlay::open_with(
                None,
                [1280, 800],
                crate::world_ui::WorldUi::build,
            )
            .expect("the layer opens"),
        );
        for _ in 0..3 {
            let _ = view.frame(egui::RawInput::default());
        }
        let owed = whole(&view.pending_textures);
        assert!(owed.contains(&font), "egui's atlas is kept");
        assert!(owed.contains(&white), "the game layer's textures are kept");

        // The label's glyphs are in the atlas before the device goes.
        let _ = whole_font_sets(&ctx);
        view.drop_device();
        assert!(whole(&view.pending_textures).is_empty(), "the old device's");
        let gw = view.overlay.as_mut().expect("the layer").draw();
        let sent = whole(&UiTextures::from_game_ui(&gw));
        let layers = gw.layers.iter().flat_map(|layer| layer.draws.iter());
        let drawn: Vec<_> = gw
            .draws
            .iter()
            .chain(layers)
            .map(|draw| texture_id(draw.mesh.texture_id))
            .collect();
        assert!(!drawn.is_empty(), "the layer draws");
        for id in drawn {
            assert!(sent.contains(&id), "{id:?} is drawn and was not sent again");
        }
        assert_eq!(whole_font_sets(&ctx), 1, "the next renderer's atlas");
    }
}
