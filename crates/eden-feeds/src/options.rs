//! The Options window's host (`eden_ui::game::options`): the pref model, its file, the open window,
//! and the hand-off to the code that honours each setting.
//!
//! - **The file** is Eden's prefs store (`eden_base::prefs`: `[prefs]`
//!   in the profile's `eden.toml`, or
//!   [`STORE_ENV`](eden_base::prefs::STORE_ENV)), which
//!   the chat's `ChatState` shares: a write keeps the lines it does not own
//!   (`OptionsPrefs::merge_into`, over the store's lines). Saved on every change; a change to an
//!   account pref, or to the playing character's, also goes to the servers
//!   (`OptionsHost::take_prefs_save`), as the client's does.
//! - **Opening** is the client's: the bound action `0x8d` (F11) toggles
//!   the dialog, `0xc1` opens it on the Interface tab; the tab shown last is
//!   shown again (a process-lifetime value, as in the client), and
//!   with it the Eden tab's category (Eden's own).
//! - **Eden's switches** (the Eden tab's categories) that the renderer
//!   reads once through an environment variable are handed over at start by
//!   [`export_env`]: the saved value, else the default, goes to
//!   `eden_render::switches` (which every reader of those variables asks,
//!   never the process environment)
//!   unless the user set that variable, which wins for the run (its control
//!   is then greyed). A change is handed to `eden_render::switches` at once
//!   (`OptionsHost::hand_over`) and applies live or at the next map load,
//!   as the Graphics page's note says.
//! - **Consumers wired now**: the item rarity border and GWToolbox's
//!   inventory features (`crate::inventory_feed`), the name tags' prefs
//!   (`world_ui`), the camera's invert, field of view, rotation speed and
//!   smoothing (`agent_view`), the window's borderless state at start and on
//!   a change (client value `0x25`, `crate::window_chrome`), the clock mode and the chat
//!   timestamps (`world_ui::hud`), the compass lock (`crate::maps_hud`),
//!   Escape closing windows (flag `0x45`, the tree), the pregame scene
//!   (`crate::ui_pregame`), the Control page's binds and the Interface page's
//!   window boxes, and the vertical sync, frame limiter, best texture
//!   filtering, SSAO, the reflections and the anti-aliasing
//!   (`apply_graphics`), the double tap
//!   to auto run (`world_ui`, `agent_view`). Every other control is shown and saved with no consumer
//!   yet.
//!
//! Eden-original glue; the window and its prefs follow the
//! modules named.

// GWToolbox's list settings.
pub mod lists;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use eden_client::keybinds::names::KeyNames;
use eden_client::keybinds::{KeyBinds, KeyBindsFile, KeySlot};
use eden_client::options::{
    CameraPrefs, EdenPref, HwTier, OptionsPrefs, PrefId, enum_pref, flag, save, value, wire,
};
use eden_client::prefs::{BlobLoad, PrefLocation, load_blob};
use eden_client::setup::settings::EMAIL_KEY;
use eden_client::ui_forms::UiForms;
use eden_client::ui_strings::{Language, StringKey};
use eden_platform::FrameLimiter;
use eden_render::swapchain::VSYNC_SWITCH;
use eden_render::terrain::pass::TERRAIN_QUALITY_SWITCH;
use eden_render::{TEX_FILTER_SWITCH, TEXTURE_LOD_SWITCH};
use eden_ui::game::options::keys::KeysData;
use eden_ui::game::options::pages::{Action, EDEN_TAB, HUD_WINDOWS, INTERFACE_TAB};
use eden_ui::game::options::{
    ACTION_OPEN, ACTION_OPEN_INTERFACE, ACTION_SEARCH, OptionsContext, OptionsEvent, OptionsWindow,
    SearchWindow,
};
use eden_ui::game::place::{PlaceHandles, PlaceTarget};
use eden_ui::game::{FrameId, Notify, Resources, Tree, UiScaleLevel};

/// The borderless window's variable (`crate::window_chrome`), which client
/// value `0x25` stands for here.
const BORDERLESS_ENV: &str = crate::window_chrome::BORDERLESS_ENV;
use crate::window_chrome::WindowMode;
#[cfg(test)]
use eden_base::device_tier::decide_tier;
use eden_base::device_tier::{SHOT_ENVS, reference_run};
pub use eden_base::device_tier::{baked_shadows_only, hw_tier, tier_defaults};
use eden_base::game_tables::FileState;
#[cfg(test)]
use eden_render::device::HwClass;

/// A live change of the window mode, for the open window's host
/// ([`take_window_mode_request`]): the Options host and the window host are
/// different owners, so the request waits here as the switch itself does.
static WINDOW_MODE_REQUEST: std::sync::Mutex<Option<WindowMode>> = std::sync::Mutex::new(None);

/// Asks the open window to take `mode`.
fn request_window_mode(mode: WindowMode) {
    *WINDOW_MODE_REQUEST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(mode);
}

/// The window mode the Options window asked for since the last call; the
/// window host applies it (`crate::window_chrome::WindowChrome::live_window_mode`).
pub fn take_window_mode_request() -> Option<WindowMode> {
    WINDOW_MODE_REQUEST
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take()
}

/// The prefs the user's own environment fixed for this run, read once
/// before [`export_env`] adds Eden's.
static USER_ENV: OnceLock<Vec<PrefId>> = OnceLock::new();

/// The prefs an environment variable the user set fixes for this run.
fn user_env() -> &'static [PrefId] {
    USER_ENV.get_or_init(|| fixed_by(|name| std::env::var_os(name).is_some()))
}

/// The prefs fixed by the variables that `is_set`.
fn fixed_by(is_set: impl Fn(&str) -> bool) -> Vec<PrefId> {
    let mut fixed: Vec<PrefId> = EdenPref::ALL
        .iter()
        .copied()
        .filter(|p| p.env().is_some_and(&is_set))
        .map(PrefId::Eden)
        .collect();
    // The client options a switch stands for (the window's, then
    // [`apply_graphics`]'s).
    for (name, id) in [
        (BORDERLESS_ENV, PrefId::Value(value::SCREEN_BORDERLESS)),
        (VSYNC_SWITCH, PrefId::Flag(flag::VERTICAL_SYNC)),
        (AO_SWITCH, PrefId::Flag(flag::SSAO)),
        (eden_render::antialias::AA_SWITCH, PrefId::AntiAlias),
        (TEX_FILTER_SWITCH, PrefId::Value(value::TEX_FILTER_MODE)),
        (TEXTURE_LOD_SWITCH, PrefId::Value(value::TEXTURE_LOD)),
        (
            TERRAIN_QUALITY_SWITCH,
            PrefId::Enum(enum_pref::TERRAIN_QUALITY),
        ),
        (REFLECT_DETAIL_SWITCH, PrefId::Enum(enum_pref::REFLECTIONS)),
        (
            eden_base::world_types::POST_PROCESS_SWITCH,
            PrefId::Flag(flag::POST_PROCESS),
        ),
    ] {
        if is_set(name) {
            fixed.push(id);
        }
    }
    fixed
}

/// The ambient occlusion switch (`EdenPref::AmbientOcclusion`'s).
const AO_SWITCH: &str = "EDEN_AO";

/// The water reflection's detail, 0..=3 (`crate::map_view::upload`): the
/// client's "Reflections" (choice preference 2).
pub const REFLECT_DETAIL_SWITCH: &str = "EDEN_WATER_REFLECT_DETAIL";

/// Hands the client graphics options Eden's renderer honours to it (each
/// applies as the client's does, at once):
///
/// - "Wait for vertical sync" (flag `0x41`) → [`VSYNC_SWITCH`], the
///   swapchain's present mode (`eden_render::swapchain`);
/// - "Frame Limiter" (choice preference 7) with the vertical sync → the window's
///   frame pacing (`eden_platform::set_frame_limiter`);
/// - "Use best texture filtering" (value `0x16`) → [`TEX_FILTER_SWITCH`],
///   the samplers' anisotropy (`eden_render`'s `anisotropy` module);
/// - "Texture Quality" (value `0x15` `TextureLod`) → [`TEXTURE_LOD_SWITCH`],
///   the top mip levels every texture drops; the shown map uploads again;
/// - "Shader Quality" (choice preference 3) → the technique every material
///   decoded after it picks (`eden_client::dx9s_material::set_shader_quality`);
/// - "Shadow quality" (choice preference 4) → Eden's sun shadow map side
///   ([`shadow_size_for`]) while the Eden row "Shadow map size" was never set;
/// - "Terrain Quality" (choice preference 5) → [`TERRAIN_QUALITY_SWITCH`],
///   High's anisotropic request on the terrain's stages; the shown map
///   uploads again;
/// - "SSAO" (flag `0x64`) → [`AO_SWITCH`], the AO pass (GTAO). The client runs it
///   only inside post-processing (flag `0x2c`), and Eden's own row
///   (`EdenAmbientOcclusion`) still turns it off: all three on;
/// - "Reflections" (choice preference 2) → [`REFLECT_DETAIL_SWITCH`],
///   what the water's reflection holds (the water render, read per frame, so
///   a change applies live). Eden's own row (`EDEN_WATER_REFLECT`) still turns
///   the reflection off;
/// - "Anti-Aliasing" (`PrefId::AntiAlias`) →
///   `eden_render::antialias::AA_SWITCH`: None, FXAA, MSAA 2x/3x/4x/8x;
/// - "Post-processing" (flag `0x2c`) →
///   `death_tint::POST_PROCESS_SWITCH`: off, the client draws no death tint;
/// - "Enhanced Draw Distance" (flag `0x54`) →
///   `eden_client::map_content::detail`, at the next map load.
///
/// A switch the user's environment set wins for the run (its row is greyed).
fn apply_graphics(prefs: &OptionsPrefs) {
    let fixed = user_env();
    let on_off = |on: bool| if on { "1" } else { "0" };
    if !fixed.contains(&PrefId::Flag(flag::VERTICAL_SYNC)) {
        eden_render::switches::set(VSYNC_SWITCH, on_off(prefs.flag(flag::VERTICAL_SYNC)));
    }
    let vsync = eden_render::switches::on(VSYNC_SWITCH);
    eden_platform::set_frame_limiter(
        FrameLimiter::from_pref(prefs.get(PrefId::Enum(enum_pref::FRAME_LIMITER))),
        vsync,
    );
    let filtering = PrefId::Value(value::TEX_FILTER_MODE);
    if !fixed.contains(&filtering) {
        eden_render::switches::set(TEX_FILTER_SWITCH, on_off(prefs.on(filtering)));
    }
    let eden_ao = PrefId::Eden(EdenPref::AmbientOcclusion);
    if !fixed.contains(&eden_ao) {
        let ao = prefs.flag(flag::POST_PROCESS) && prefs.flag(flag::SSAO) && prefs.on(eden_ao);
        eden_render::switches::set(AO_SWITCH, on_off(ao));
    }
    // The AO's resolution follows
    // "Shader Quality"; `EdenAoHalf` on forces half; a user's
    // `EDEN_AO_HALF` wins outright. The map view rebuilds the AO when the
    // switch moves (`MapView::apply_switches`), at once.
    let ao_half = PrefId::Eden(EdenPref::AoHalf);
    if !fixed.contains(&ao_half) {
        let half = ao_half_for(
            prefs.get(PrefId::Enum(enum_pref::SHADER_QUALITY)),
            prefs.on(ao_half),
        );
        eden_render::switches::set(eden_render::shadow::contact::AO_HALF_SWITCH, on_off(half));
    }
    // "Shader Quality" Low turns the contact shadows off whatever
    // `EdenContactShadows` says; a user's `EDEN_CONTACT` wins outright. Set
    // after `export_env`'s row value, as the AO half is.
    let contact = PrefId::Eden(EdenPref::ContactShadows);
    if !fixed.contains(&contact) {
        let on = contact_for(
            prefs.get(PrefId::Enum(enum_pref::SHADER_QUALITY)),
            prefs.on(contact),
        );
        eden_render::switches::set(CONTACT_SWITCH, on_off(on));
    }
    // "Shader Quality" picks every material's technique from here on.
    eden_client::dx9s_material::set_shader_quality(
        prefs.get(PrefId::Enum(enum_pref::SHADER_QUALITY)),
    );
    // "Shadow quality" sizes Eden's sun shadow map while its own row was
    // never set and the tier gives it no default (the row, once set, wins).
    let size = PrefId::Eden(EdenPref::ShadowSize);
    if !fixed.contains(&size) && !prefs.is_set(size) && !prefs.is_tier_default(size) {
        eden_render::switches::set(
            eden_render::shadow::settings::SIZE_SWITCH,
            shadow_size_for(prefs.get(PrefId::Enum(enum_pref::SHADOW_QUALITY))),
        );
    }
    // "Post-processing" gates the death tint's draw.
    let post = PrefId::Flag(flag::POST_PROCESS);
    if !fixed.contains(&post) {
        eden_render::switches::set(
            eden_base::world_types::POST_PROCESS_SWITCH,
            on_off(prefs.flag(flag::POST_PROCESS)),
        );
    }
    for (switch, id) in [
        (TEXTURE_LOD_SWITCH, PrefId::Value(value::TEXTURE_LOD)),
        (
            TERRAIN_QUALITY_SWITCH,
            PrefId::Enum(enum_pref::TERRAIN_QUALITY),
        ),
    ] {
        if !fixed.contains(&id) {
            eden_render::switches::set(switch, &prefs.get(id).to_string());
        }
    }
    let reflections = PrefId::Enum(enum_pref::REFLECTIONS);
    if !fixed.contains(&reflections) {
        let detail = prefs.get(reflections).to_string();
        eden_render::switches::set(REFLECT_DETAIL_SWITCH, &detail);
    }
    // "Anti-Aliasing" (enum 1 + flag 0x63, the drop list's row 0..5) →
    // `eden_render::antialias`: the world window rebuilds at the next frame,
    // as the client applies it at once.
    if !fixed.contains(&PrefId::AntiAlias) {
        let row = prefs.get(PrefId::AntiAlias).to_string();
        eden_render::switches::set(eden_render::antialias::AA_SWITCH, &row);
    }
    // GWToolbox's `/fps` cap, the client's `-fps` parameter.
    let cap = prefs.get(PrefId::Eden(EdenPref::FrameCap));
    // On Android, no cap set = 60 (battery, heat; phone panels run 90-120 Hz).
    #[cfg(target_os = "android")]
    let cap = if cap == 0 { 60 } else { cap };
    eden_platform::set_frame_cap(cap);
    // "Enhanced Draw Distance" (`NoLod`, the client's maximum detail): the
    // haze and the scattered plants' reach, read at the next map load.
    eden_client::map_content::detail::set_max_detail(prefs.flag(flag::NO_LOD));
}

/// Eden's sun shadow map side for "Shadow quality" (choice preference 4:
/// Off 0, Low 1, Medium 2, High 3, Ultra 4). The client's level sizes only
/// its character shadows; Eden's sun shadow has no client counterpart, so
/// the level picks among Eden's sides: Ultra 4096, High 3072, below 2048.
const fn shadow_size_for(shadow_quality: u32) -> &'static str {
    if shadow_quality >= SHADOW_QUALITY_ULTRA {
        "4096"
    } else if shadow_quality >= SHADOW_QUALITY_HIGH {
        "3072"
    } else {
        "2048"
    }
}

/// "Shadow quality" High.
const SHADOW_QUALITY_HIGH: u32 = 3;

/// "Shadow quality" Ultra.
const SHADOW_QUALITY_ULTRA: u32 = 4;

/// Whether the AO runs at half
/// resolution, from "Shader Quality" (choice preference 3, `0xac89` Low 1,
/// `0xac8a` Medium 2, `0xac8b` High 3; the client offers those three) and
/// Eden's `EdenAoHalf` row: Low, or the row on, is half; Medium and High full.
/// A value past the three (none the dialog writes) reads as its nearest: below
/// 1 as Low.
const fn ao_half_for(shader_quality: u32, eden_half: bool) -> bool {
    eden_half || shader_quality <= SHADER_QUALITY_LOW
}

/// "Shader Quality"'s Low (`0xac89`).
const SHADER_QUALITY_LOW: u32 = 1;

/// Whether the contact shadows run, from "Shader Quality" (as
/// [`ao_half_for`] reads it) and Eden's `EdenContactShadows` row: off at
/// Low (or below), else the row.
const fn contact_for(shader_quality: u32, eden_contact: bool) -> bool {
    eden_contact && shader_quality > SHADER_QUALITY_LOW
}

/// The contact shadows' switch (`EdenPref::ContactShadows`'s, read by
/// `eden_render::shadow::frame`).
const CONTACT_SWITCH: &str = "EDEN_CONTACT";

/// Where the prefs file is, if anywhere (none in a test build).
fn store() -> Option<PathBuf> {
    eden_base::prefs::store()
}

/// The client's LOCAL INI (the archive file id 3, `eden_client::options::wire`),
/// the wanted keys only, read once per process from `EDEN_GAME_DAT`'s archive;
/// empty (reported once) when there is none. Read only.
fn local_ini() -> &'static [(&'static str, String)] {
    static LOCAL: OnceLock<Vec<(&'static str, String)>> = OnceLock::new();
    LOCAL.get_or_init(|| {
        let Some(dat) = eden_base::profile::game_dat() else {
            return Vec::new();
        };
        wire::read_local(Path::new(&dat))
            .inspect_err(|e| {
                eden_base::report(&format_args!("options: no client local prefs ({e})"));
            })
            .unwrap_or_default()
    })
}

/// The LOCAL INI's Interface size keys (`wire::LOCAL_INI`): the desktop's and
/// the mobile interface's.
const UI_SCALE_KEYS: [&str; 2] = ["UiScale", "MobileUiScale"];

/// Whether [`OptionsHost::load`] imports the client INI's `UiScale`. Test
/// builds and the shot runs ([`SHOT_ENVS`]) do not, so they lay out at Normal
/// whatever the archive's player chose; the
/// window does. Every other INI key is imported either way.
fn imports_client_ui_scale() -> bool {
    !cfg!(any(test, feature = "test-support"))
        && !SHOT_ENVS.iter().any(|env| std::env::var_os(env).is_some())
}

/// The LOCAL INI's device rows the mobile tier keeps out: Gw.dat's INI is the
/// machine's that wrote it (a desktop's, copied to the phone), so its
/// anti-aliasing, reflections, texture filter and interface size would
/// replace the phone's defaults (`hw_tier::tier_default`, the large
/// interface).
const MOBILE_SKIPPED_KEYS: [&str; 6] = [
    "MultiSample",
    "PostProcFXAA",
    "Reflections",
    "TexFilterMode",
    UI_SCALE_KEYS[0],
    UI_SCALE_KEYS[1],
];

/// Whether this run takes the LOCAL INI's device rows: not on the mobile
/// tier ([`MOBILE_SKIPPED_KEYS`]).
fn imports_client_device_rows() -> bool {
    hw_tier() != Some(HwTier::Mobile)
}

/// The LOCAL INI's text language key.
const LANGUAGE_KEY: &str = "Language";

/// Whether this run takes the LOCAL INI's text language while the player has
/// chosen none in Eden: not on a phone, whose archive is another machine's
/// copy, nor in a test build or a headless run ([`REFERENCE_ENVS`]).
fn imports_client_language() -> bool {
    !cfg!(any(test, feature = "test-support"))
        && !cfg!(target_os = "android")
        && !reference_run(|env| std::env::var_os(env).is_some())
}

/// The LOCAL INI pairs to import: all of them, less [`UI_SCALE_KEYS`] unless
/// `ui_scale`, less [`MOBILE_SKIPPED_KEYS`] unless `device`, less
/// [`LANGUAGE_KEY`] unless `language`.
fn ini_pairs(
    pairs: &[(&'static str, String)],
    ui_scale: bool,
    device: bool,
    language: bool,
) -> Vec<(&'static str, String)> {
    pairs
        .iter()
        .filter(|(key, _)| ui_scale || !UI_SCALE_KEYS.contains(key))
        .filter(|(key, _)| device || !MOBILE_SKIPPED_KEYS.contains(key))
        .filter(|(key, _)| language || *key != LANGUAGE_KEY)
        .cloned()
        .collect()
}

/// The version line (`crate::version`): the selected game executable's build
/// and Eden's version; and its tip's lines, the profile and the game-data
/// folder.
fn version_line() -> (String, [String; 2]) {
    let folders = eden_base::version::folder_lines(
        eden_base::profile::get().map(eden_client::setup::profile::Profile::root),
        eden_base::profile::game_data(),
    );
    let line = format!(
        "{} - {}",
        eden_base::version::client_line(client_build()),
        crate::version::eden_version()
    );
    (line, folders)
}

/// The build number read last, with the program it was read from.
struct ProgramBuild(Mutex<Option<(FileState, Option<u32>)>>);

static CLIENT_BUILD: ProgramBuild = ProgramBuild(Mutex::new(None));

impl ProgramBuild {
    fn note(&self, program: FileState, build: Option<u32>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some((program, build));
    }

    /// The number of the program at `exe`: the noted one while that file is
    /// the same, else what `read` gives.
    fn of(&self, exe: &Path, read: impl FnOnce(&Path) -> Option<u32>) -> Option<u32> {
        let now = FileState::now(exe)?;
        if let Some((program, build)) = &*self.0.lock().unwrap_or_else(PoisonError::into_inner)
            && *program == now
        {
            return *build;
        }
        let build = read(exe);
        self.note(now, build);
        build
    }
}

/// A live start read `program`'s build number: [`client_build`] takes it.
pub fn note_client_build(program: FileState, build: u32) {
    CLIENT_BUILD.note(program, Some(build));
}

/// The selected game executable's build number (the live flow's pick:
/// `eden_base::game_exe::game_exe` beside `EDEN_GAME_DAT`, else `EDEN_GAME_EXE`), read
/// once for each program; `None` without one or when it does not read.
pub fn client_build() -> Option<u32> {
    CLIENT_BUILD.of(&eden_base::game_exe::program()?, |exe| {
        eden_client::session::ExeLinkInputs::from_exe(exe)
            .map(|inputs| inputs.build_id())
            .ok()
    })
}

/// The model in the file at `path` ([`load_file`]) over this run's tier's
/// defaults ([`hw_tier`]).
fn load(path: Option<&Path>) -> OptionsPrefs {
    let mut prefs = load_file(path);
    prefs.set_tier(hw_tier());
    prefs
}

/// The model in the file at `path`, at defaults when there is none; a line
/// it skipped is reported.
fn load_file(path: Option<&Path>) -> OptionsPrefs {
    let Some(path) = path else {
        return OptionsPrefs::new();
    };
    let Some(text) = eden_base::prefs::read_text(path) else {
        return OptionsPrefs::new();
    };
    let (prefs, notes) = OptionsPrefs::decode(&text);
    for note in notes {
        eden_base::report(&format_args!("{}: {note}; skipped", path.display()));
    }
    prefs
}

/// What [`export_env`] handed over, by variable name ([`handed_over`]).
static HANDED_OVER: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();

/// Every Eden switch's text from `prefs` (saved, else the tier's or the
/// spec's default), less the ones the user's environment fixed (`fixed`:
/// their variables stand as the user set them).
fn eden_exports(prefs: &OptionsPrefs, fixed: &[PrefId]) -> Vec<(&'static str, &'static str)> {
    EdenPref::ALL
        .iter()
        .copied()
        .filter(|&p| !fixed.contains(&PrefId::Eden(p)))
        .filter_map(|p| Some((p.env()?, p.env_text(prefs.get(PrefId::Eden(p))))))
        .collect()
}

/// Hands the Eden switches (saved, else their defaults) and the client
/// graphics options Eden honours ([`apply_graphics`]) to
/// `eden_render::switches`, which every reader of their variables asks
/// (module docs), so a run with no Options window (a headless shot) draws
/// what the window would. Call first thing in `main`, before any map or
/// window opens; a variable the user set is left alone.
pub fn export_env() {
    let fixed = user_env();
    let prefs = load(store().as_deref());
    // Every switch, saved or at its default: a pref's default (the client's
    // first-run configuration) need not be the renderer's own unset value.
    let mut exports = eden_exports(&prefs, fixed);
    let screen = PrefId::Value(value::SCREEN_BORDERLESS);
    if prefs.is_set(screen) && !fixed.contains(&screen) {
        let mode = WindowMode::from_pref(prefs.get(screen));
        exports.push((BORDERLESS_ENV, mode.switch_text()));
    }
    for &(name, text) in &exports {
        eden_render::switches::set(name, text);
    }
    let _ = HANDED_OVER.set(exports);
    apply_graphics(&prefs);
    apply_download_speed(&prefs);
    apply_gamepad(&prefs);
}

/// `id` as [`OptionsHost::load`] will read it, for a reader before any
/// window: the prefs file's value, else the client's LOCAL INI's, else the
/// spec's default.
pub fn saved(id: PrefId) -> u32 {
    let mut prefs = load_file(store().as_deref());
    if !prefs.is_set(id) {
        wire::import_ini(&mut prefs, &ini_pairs(local_ini(), false, false, false));
    }
    prefs.get(id)
}

/// The text language's preference.
const LANGUAGE: PrefId = PrefId::Value(value::LANGUAGE);

/// The language the first screen opens in: the one chosen in Eden, else the
/// one the client saved ([`imports_client_language`]), else English; English
/// in the headless runs (`REFERENCE_ENVS`).
pub fn start_language() -> Language {
    if reference_run(|env| std::env::var_os(env).is_some()) {
        return Language::ENGLISH;
    }
    let client = if imports_client_language() {
        local_ini()
    } else {
        &[]
    };
    language_at_start(load_file(store().as_deref()), client)
}

/// [`start_language`] from Eden's `prefs` and the `client`'s LOCAL INI pairs.
/// A value that is no language, or none, is English (the client then takes the
/// system's).
fn language_at_start(mut prefs: OptionsPrefs, client: &[(&'static str, String)]) -> Language {
    wire::import_ini(&mut prefs, &ini_pairs(client, false, false, true));
    language_of(&prefs)
}

/// The text language in `prefs`.
fn language_of(prefs: &OptionsPrefs) -> Language {
    u8::try_from(prefs.get(LANGUAGE)).map_or(Language::ENGLISH, Language)
}

/// GWToolbox's Gamepad module switch to the pad reads
/// (`eden_platform::gamepad::set_focus_rule`).
fn apply_gamepad(prefs: &OptionsPrefs) {
    eden_platform::gamepad::set_focus_rule(prefs.on(PrefId::Eden(EdenPref::GamepadModule)));
}

/// GWToolbox's Download Speed row to the file service
/// (`eden_client::options::set_download_speed`): every file connection
/// opened from here on takes it. A user's `EDEN_FILE_MAX_WINDOW` wins (the
/// store reads it).
fn apply_download_speed(prefs: &OptionsPrefs) {
    let id = PrefId::Eden(EdenPref::DownloadSpeed);
    if !user_env().contains(&id) {
        eden_client::options::set_download_speed(prefs.on(id));
    }
}

/// The values [`export_env`] handed over at start, which a triage repro
/// carries as the variables they stand for (`crate::triage::eden_env`).
pub fn handed_over() -> &'static [(&'static str, &'static str)] {
    HANDED_OVER.get().map_or(&[], Vec::as_slice)
}

/// The model, its file and the open window.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools, reason = "independent host switches")]
pub struct OptionsHost {
    prefs: OptionsPrefs,
    /// The model as this session loaded it (`/config load` /
    /// `toggle`'s "value last saved to disk": Eden writes its file at each
    /// change, so the file as the session began stands in).
    loaded: OptionsPrefs,
    /// OURS: what a Python script set for as long as scripts run: the option,
    /// the player's own value and the script's. Never saved.
    lent: Vec<(PrefId, u32, u32)>,
    store: Option<PathBuf>,
    window: Option<OptionsWindow>,
    /// A shot's pages held at their ends.
    shot_end: bool,
    /// A shot's page held on this row.
    shot_pref: Option<eden_client::options::EdenPref>,
    /// The session was last seen in an explorable area
    /// ([`Self::hide_in_explorable`]).
    in_explorable: bool,
    /// The tab shown last.
    tab: usize,
    /// The Eden tab's category shown last (kept as the tab is).
    category: usize,
    /// A window the settings search asked for ([`Self::take_window_request`]).
    window_request: Option<u32>,
    /// The camera prefs [`Self::camera`] last reported.
    camera_sent: Option<CameraPrefs>,
    /// The Interface size [`Self::scale_request`] last reported.
    scale_sent: Option<u32>,
    /// The text language [`Self::language_request`] last reported, at first
    /// the loaded one: the screens opened in it ([`start_language`]).
    language_sent: Language,
    /// The text language [`Self::take_language_told`] last reported, at first
    /// the loaded one: the flow starts with it.
    language_told: Language,
    /// The mobile interface is on for this map: its own Interface size counts.
    mobile: bool,
    /// The window mode last asked of the window
    /// ([`Self::window_mode_change`]); `None`: the start's stands.
    mode_sent: Option<WindowMode>,
    /// The Control page's binds and tables.
    keys: KeysHost,
    /// Per [`HUD_WINDOWS`] row: the frame last seen and whether it was
    /// shown ([`Self::apply_windows`]).
    windows_applied: Vec<Option<(FrameId, bool)>>,
    /// Customize mode's move handles while the Interface page is shown
    /// (`eden_ui::game::place`).
    place: PlaceHandles,
    /// Each listed HUD window's visibility when the handles opened, for
    /// "Undo Changes" (the customize's `PrefWindow` snapshots).
    undo_visible: Vec<(PrefId, u32)>,
    /// An account pref changed since [`Self::take_prefs_save`]
    /// (`options::save::is_account_pref`).
    account_dirty: bool,
    /// The playing character's CHAR pref changed since then
    /// (`options::save::is_char_pref`, with a character known).
    char_dirty: bool,
    /// GWToolbox's list settings and their file.
    lists: lists::ListsHost,
    /// A list whose "Add current target" was pressed
    /// ([`Self::take_add_target`]).
    add_target: Option<eden_client::qol::lists::ListId>,
    /// A pref changed outside the dialog ([`Self::set_pref`],
    /// e.g. a window's close box): the open dialog shows the model again.
    resync: bool,
    /// Lists changed outside their editors (an import, its undo): the open
    /// dialog's editors take the host's rows before they are used again
    /// ([`Self::show_lists`]).
    relist: bool,
    /// The last open's time and its build's parts (window, lists, version
    /// band), logged at the first laid frame after it ([`Self::frame`]).
    opened: Option<OpenTiming>,
    /// A toolbox window's place or size, or a row of the dialog, changed and
    /// is not saved yet: a drag changes it every frame, so it is saved once
    /// it settles ([`Self::settle_save`]).
    save_pending: bool,
    /// ... and it changed this frame (the drag goes on).
    save_moved: bool,
    /// The prefs file writes so far (tests count them).
    #[cfg(test)]
    saves: u32,
}

/// An open's timing for the debug log.
#[derive(Clone, Copy, Debug)]
struct OpenTiming {
    at: std::time::Instant,
    window: std::time::Duration,
    lists: std::time::Duration,
    version: std::time::Duration,
}

/// Prefs to save ([`OptionsHost::take_prefs_save`]): the model, and which
/// locations changed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrefsChange {
    /// The model as it now stands.
    pub prefs: Box<OptionsPrefs>,
    /// An account pref changed.
    pub account: bool,
    /// The playing character's pref changed.
    pub character: bool,
}

/// The HUD window that gets no handle: the input guide.
const NO_HANDLE: &str = "InputGuide";
/// HUD windows that never take a centred anchor: `StClock`. Assumed: no other
/// listed window is one.
const FORCE_EDGE: [&str; 1] = ["StClock"];

/// The key binds the Control page edits.
#[derive(Debug, Default)]
struct KeysHost {
    /// The binds the viewer runs with (`set_binds`), then the page's.
    binds: Option<KeyBinds>,
    /// The binds under Eden's local file (the
    /// client's defaults patched by the account blob's `'K'` record),
    /// when the account's blob was read; else the defaults are.
    base: Option<KeyBinds>,
    /// Binds the page changed, for the viewer to take.
    out: Option<KeyBinds>,
}

impl KeysHost {
    /// The Control page's data, when the binds are known.
    fn data(&self) -> Option<KeysData> {
        Some(KeysData {
            names: KeyNames::client(),
            binds: self.binds.clone()?,
            defaults: KeyBinds::defaults(),
        })
    }

    /// The page changed the binds: keep them, write Eden's local rebind
    /// file (the slots that differ from the binds under it: the account's `'K'` record stays the server's and is
    /// never copied into the file), and hold them for the viewer.
    fn changed(&mut self, binds: KeyBinds) {
        let under = self.base.clone().unwrap_or_else(KeyBinds::defaults);
        let mut file = KeyBindsFile::default();
        for code in 0..eden_client::keybinds::SLOT_COUNT {
            let Some(slot) = u8::try_from(code).ok().and_then(KeySlot::new) else {
                continue;
            };
            if binds.value(slot) != under.value(slot) {
                file.rebinds.insert(slot, binds.value(slot));
            }
        }
        // The interface chord (Eden's, `hide-ui`): kept when the file moved it.
        file.hide_ui = (binds.hide_ui() != under.hide_ui()).then_some(binds.hide_ui());
        // The pad's buttons (Eden's, `pad`): those off the client's tables.
        file.pad = KeyBindsFile::pad_rebinds(&binds);
        eden_base::keybinds_file::save_keybinds(&file);
        self.binds = Some(binds.clone());
        self.out = Some(binds);
    }
}

/// The game closes or changes screens: a change of its last frame is kept.
impl Drop for OptionsHost {
    fn drop(&mut self) {
        self.flush_save();
    }
}

impl Default for OptionsHost {
    fn default() -> Self {
        Self::load()
    }
}

impl OptionsHost {
    /// The model from Eden's prefs file, over the client's LOCAL INI
    /// ([`local_ini`]; the file's values win).
    pub fn load() -> Self {
        let store = store();
        let mut prefs = load(store.as_deref());
        let ini = ini_pairs(
            local_ini(),
            imports_client_ui_scale(),
            imports_client_device_rows(),
            imports_client_language(),
        );
        let imported = wire::import_ini(&mut prefs, &ini);
        // The client's own sound values (numbers only), so a muted bus says
        // where it came from.
        let sound: Vec<String> = local_ini()
            .iter()
            .filter(|(key, _)| key.starts_with("Vol") || key.starts_with("Sound"))
            .map(|(key, value)| format!("{key}={value}"))
            .collect();
        if !sound.is_empty() {
            eden_base::report(&format_args!(
                "options: the client's local sound prefs (Gw.dat file 3): {}",
                sound.join(" ")
            ));
        }
        if imported.skipped > 0 {
            eden_base::report(&format_args!(
                "options: {} client local prefs would not parse; skipped",
                imported.skipped
            ));
        }
        apply_graphics(&prefs);
        Self {
            language_sent: language_of(&prefs),
            language_told: language_of(&prefs),
            loaded: prefs.clone(),
            lent: Vec::new(),
            prefs,
            store,
            window: None,
            shot_end: false,
            shot_pref: None,
            in_explorable: false,
            tab: 0,
            category: 0,
            window_request: None,
            camera_sent: None,
            scale_sent: None,
            mobile: false,
            mode_sent: None,
            keys: KeysHost::default(),
            windows_applied: Vec::new(),
            place: PlaceHandles::default(),
            undo_visible: Vec::new(),
            account_dirty: false,
            char_dirty: false,
            lists: lists::ListsHost::default(),
            add_target: None,
            resync: false,
            relist: false,
            opened: None,
            save_pending: false,
            save_moved: false,
            #[cfg(test)]
            saves: 0,
        }
    }

    /// The model, when an account pref or the playing character's pref
    /// changed since the last call: the flow uploads it
    /// (`Flow::save_prefs`).
    pub fn take_prefs_save(&mut self) -> Option<PrefsChange> {
        let account = std::mem::take(&mut self.account_dirty);
        let character = std::mem::take(&mut self.char_dirty);
        (account || character).then(|| PrefsChange {
            prefs: Box::new(self.own_prefs()),
            account,
            character,
        })
    }

    /// OURS: sets an option for a Python script, without saving it.
    pub fn lend_pref(&mut self, id: PrefId, value: u32) {
        let now = self.prefs.get(id);
        self.lent
            .retain(|&(lent, _, script)| lent != id || script == now);
        let own = match self.lent.iter().position(|&(lent, ..)| lent == id) {
            Some(at) => self.lent.swap_remove(at).1,
            None => now,
        };
        self.prefs.set(id, value);
        self.lent.push((id, own, self.prefs.get(id)));
        self.resync = true;
    }

    /// OURS: the scripts ended: every option they set is the player's again.
    pub fn take_back_prefs(&mut self) {
        self.prefs = self.own_prefs();
        self.lent.clear();
        self.resync = true;
    }

    /// The model as the player has it. One the player changed since a script
    /// set it is the player's.
    fn own_prefs(&self) -> OptionsPrefs {
        let mut prefs = self.prefs.clone();
        for &(id, own, script) in &self.lent {
            if prefs.get(id) == script {
                prefs.set(id, own);
            }
        }
        prefs
    }

    /// The text language, when the player changed it since the last call: the
    /// flow tells the login server (`Flow::set_language`).
    pub fn take_language_told(&mut self) -> Option<u32> {
        let now = language_of(&self.prefs);
        (std::mem::replace(&mut self.language_told, now) != now).then(|| u32::from(now.0))
    }

    /// A change to `id`: which location it dirties.
    fn mark_dirty(&mut self, id: PrefId) {
        self.account_dirty |= save::is_account_pref(id);
        self.char_dirty |= self.prefs.character().is_some() && save::is_char_pref(id);
    }

    /// The playing character's blob (`StoC 181`): `character` becomes the
    /// model's current character, its CHAR records the imported layer. Only
    /// counts are reported.
    pub fn import_character(&mut self, character: String, blob: &[u8]) {
        let (load, imported) = wire::import_character(&mut self.prefs, character, blob);
        apply_graphics(&self.prefs);
        if !matches!(load, BlobLoad::Walked { complete: true }) {
            eden_base::report(&format_args!("options: character prefs blob: {load:?}"));
        }
        tracing::info!(
            applied = imported.applied,
            ignored = imported.ignored,
            "options: character prefs imported"
        );
    }

    /// [`Self::load`] with the binds the Control page edits.
    pub fn with_binds(binds: KeyBinds) -> Self {
        let mut host = Self::load();
        host.set_binds(binds);
        host
    }

    /// The binds the viewer runs with: the Control page edits these.
    pub fn set_binds(&mut self, binds: KeyBinds) {
        self.keys.binds = Some(binds);
    }

    /// The login's account blob (`AtoC 22`, read only): its flag and value
    /// records into the model's imported layer (under Eden's file), and its
    /// `'K'` record under Eden's local rebinds: the binds become the client's defaults, patched by the account's
    /// record, then by Eden's file, and the viewer takes them
    /// ([`Self::take_binds`]). Only counts are reported.
    pub fn import_account(&mut self, blob: &[u8]) {
        let (load, imported) = wire::import_account(&mut self.prefs, blob);
        apply_graphics(&self.prefs);
        if !matches!(load, BlobLoad::Walked { complete: true }) {
            eden_base::report(&format_args!("options: account prefs blob: {load:?}"));
        }
        tracing::info!(
            applied = imported.applied,
            ignored = imported.ignored,
            "options: account prefs imported"
        );
        let mut base = KeyBinds::defaults();
        let _ = load_blob(PrefLocation::Account, blob, &mut base);
        let mut binds = base.clone();
        if let Some(file) = eden_base::keybinds_file::read_keybinds() {
            binds.apply_file(&file);
        }
        self.keys.base = Some(base);
        self.keys.binds = Some(binds.clone());
        self.keys.out = Some(binds);
    }

    /// The binds the Control page changed since the last call.
    pub fn take_binds(&mut self) -> Option<KeyBinds> {
        self.keys.out.take()
    }

    /// A key went down: the Control page's armed key box takes it (as
    /// key code `ui_key`). `true` when it did; the key then does nothing
    /// else.
    pub fn capture_key(&mut self, tree: &mut Tree, ui_key: Option<u8>) -> bool {
        let (Some(window), Some(slot)) = (self.window.as_mut(), ui_key.and_then(KeySlot::new))
        else {
            return false;
        };
        window.capture_key(tree, slot)
    }

    /// The Interface page's visibility on Eden's HUD frames: a hidden window stays
    /// hidden whatever its owner does (an owner showing it again, a target bar on a
    /// new target, is undone the same frame); a box turned back on shows the frame
    /// once, after which its owner's own visibility stands.
    pub fn apply_windows(&mut self, tree: &mut Tree) {
        self.windows_applied.resize(HUD_WINDOWS.len(), None);
        let root = tree.root();
        for (hud, applied) in HUD_WINDOWS.iter().zip(self.windows_applied.iter_mut()) {
            let Some(frame) = tree.find_child_by_name(root, hud.name) else {
                *applied = None;
                continue;
            };
            let shown = self.prefs.on(PrefId::WindowVisible(hud.pref));
            if !shown && tree.visible(frame) {
                tree.set_visible(frame, false);
            }
            if *applied != Some((frame, shown)) {
                // A frame at its default needs nothing on its first sight.
                if applied.is_some() || !shown {
                    tree.set_visible(frame, shown);
                }
                *applied = Some((frame, shown));
            }
        }
    }
    pub const fn prefs(&self) -> &OptionsPrefs {
        &self.prefs
    }

    /// GWToolbox's list settings, read live by their
    /// features (the file is read on the first call).
    pub fn lists(&mut self) -> &eden_client::qol::lists::Lists {
        self.lists.get()
    }

    /// The lists' revision (`lists::ListsHost::revision`).
    pub fn lists_revision(&mut self) -> u64 {
        self.lists.revision()
    }

    /// A save still waiting ([`Self::settle_save`]) written now: the dialog or
    /// the game closes, or the settings share's backup copies the file next.
    pub fn flush_save(&mut self) {
        if self.save_pending {
            self.save();
        }
    }

    /// Imported prefs (the settings share, `crate::share_host`): set, saved
    /// and in effect as a change in the dialog is.
    pub fn import_prefs(&mut self, prefs: &[(PrefId, u32)]) {
        self.import_prefs_under(prefs, user_env());
    }

    /// [`Self::import_prefs`]; the prefs in `fixed` (the user's environment
    /// set them for this run) are saved only.
    fn import_prefs_under(&mut self, prefs: &[(PrefId, u32)], fixed: &[PrefId]) {
        let mut changed = Vec::new();
        for &(id, value) in prefs {
            if self.prefs.set(id, value) {
                changed.push(id);
            }
        }
        if changed.is_empty() {
            return;
        }
        self.save();
        self.resync = true;
        changed.retain(|id| !fixed.contains(id));
        self.changed(&changed);
    }

    /// An imported list stored (the settings share, `crate::share_host`).
    pub fn import_list(
        &mut self,
        id: eden_client::qol::lists::ListId,
        rows: Vec<eden_client::qol::lists::Row>,
    ) {
        self.lists.set(id, rows);
        self.relist = true;
    }

    /// The prefs and the lists read again from their files (the settings
    /// share's undo put them back): the playing character and the values the
    /// client's file and the servers gave are kept, what changed is handed
    /// over as a change in the dialog is, and the window shows it. No store
    /// in a test build: the prefs stay.
    pub fn reload_stores(&mut self) {
        self.reload_stores_with(&OptionsPrefs::new());
    }

    /// [`Self::reload_stores`], the values of `over` set and saved over the
    /// file's ([`OptionsPrefs::put_over`]).
    pub fn reload_stores_with(&mut self, over: &OptionsPrefs) {
        if let Some(path) = self.store.as_deref() {
            let mut prefs = load(Some(path));
            let put = prefs.put_over(over);
            prefs.keep_session(&self.prefs);
            let old = std::mem::replace(&mut self.prefs, prefs);
            // The file's own text is the newest state.
            self.save_pending = false;
            if put {
                self.save();
            }
            let changed = self.changed_since(&old);
            self.changed(&changed);
            self.resync = true;
        }
        self.lists.reload();
        self.relist = true;
    }

    /// The prefs whose value differs from `old`'s, less those the user's
    /// environment fixed.
    fn changed_since(&self, old: &OptionsPrefs) -> Vec<PrefId> {
        let set = [old, &self.prefs]
            .into_iter()
            .flat_map(|p| p.set_values().chain(p.character_values()));
        let ids: std::collections::BTreeSet<PrefId> = set.map(|(id, _)| id).collect();
        ids.into_iter()
            .filter(|&id| old.get(id) != self.prefs.get(id) && !user_env().contains(&id))
            .collect()
    }

    /// The open dialog's editors take the host's rows where they differ: an
    /// edit goes by the rows shown.
    fn show_lists(&mut self, tree: &mut Tree) {
        if !std::mem::take(&mut self.relist) {
            return;
        }
        let Some(window) = self.window.as_mut() else {
            return;
        };
        for id in eden_client::qol::lists::ListId::ALL {
            let rows = self.lists.get().get(id);
            if window.list_editor(id).is_some_and(|e| e.rows() != rows) {
                window.set_list_rows(tree, id, rows.to_vec());
            }
        }
    }

    /// The options and the lists kept in `folder` (a test's).
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_folder(&mut self, folder: &Path) {
        self.store = Some(folder.join(eden_client::setup::settings::SETTINGS_FILE));
        self.lists.set_store(folder.join(lists::STORE_FILE));
    }

    /// `id`'s value as a server's blob brings it (a test's).
    #[cfg(any(test, feature = "test-support"))]
    pub fn serve(&mut self, id: PrefId, value: u32) {
        assert!(self.prefs.import(id, value));
    }

    /// `id`'s rows set (a test's; the editor's go through
    /// [`Self::on_notify`]).
    #[cfg(any(test, feature = "test-support"))]
    pub fn set_list(
        &mut self,
        id: eden_client::qol::lists::ListId,
        rows: Vec<eden_client::qol::lists::Row>,
    ) {
        self.lists.set(id, rows);
    }

    /// A list whose "Add current target" was pressed
    /// since the last call.
    pub fn take_add_target(&mut self) -> Option<eden_client::qol::lists::ListId> {
        self.add_target.take()
    }

    /// List `id`'s rows replaced (the host's edit: a fetched token),
    /// saved, and shown in the open editor.
    pub fn replace_list(
        &mut self,
        tree: &mut Tree,
        id: eden_client::qol::lists::ListId,
        rows: Vec<eden_client::qol::lists::Row>,
    ) {
        self.lists.set(id, rows);
        let rows = self.lists.get().get(id).to_vec();
        if let Some(window) = self.window.as_mut() {
            window.set_list_rows(tree, id, rows);
        }
    }

    /// The pack files at `paths` installed at the top of the
    /// texture-pack list (the page's "Add...", a drop on the window) and
    /// shown in the open dialog; the paths refused.
    pub fn install_mods(
        &mut self,
        tree: &mut Tree,
        paths: &[std::path::PathBuf],
    ) -> lists::Refused {
        use eden_client::qol::lists::ListId;
        let refused = self.lists.install_mods(paths);
        let rows = self.lists.get().get(ListId::Mods).to_vec();
        if let Some(window) = self.window.as_mut() {
            window.set_list_rows(tree, ListId::Mods, rows);
        }
        refused
    }

    /// Whether an NPC is targeted (the open editors'
    /// "Add current target").
    pub fn set_target_available(&mut self, tree: &mut Tree, available: bool) {
        if let Some(window) = self.window.as_mut() {
            window.set_target_available(tree, available);
        }
    }

    /// `row` appended to list `id` (the open editor's,
    /// so a later edit keeps it), saved and read live.
    pub fn add_list_row(
        &mut self,
        tree: &mut Tree,
        id: eden_client::qol::lists::ListId,
        row: eden_client::qol::lists::Row,
    ) {
        self.show_lists(tree);
        if let Some(window) = self.window.as_mut()
            && window.push_list_row(tree, id, row.clone())
        {
            for (id, rows) in window.take_lists() {
                self.lists.set(id, rows);
            }
            return;
        }
        let mut rows = self.lists.get().get(id).to_vec();
        if rows.len() < eden_client::qol::lists::MAX_ROWS {
            rows.push(row);
        }
        self.lists.set(id, rows);
    }

    /// Whether the dialog is open (the main window's Settings
    /// button is lit while it is).
    pub const fn is_open(&self) -> bool {
        self.window.is_some()
    }

    /// The open dialog's check box over `pref` (tests).
    #[cfg(any(test, feature = "test-support"))]
    pub fn check_of(&self, pref: PrefId) -> Option<FrameId> {
        self.window.as_ref().and_then(|w| w.check_of(pref))
    }

    /// A bound action: `0x8d` toggles the dialog, `0xc1` opens it on the
    /// Interface tab (in world only). `true` when it was one of the two.
    pub fn action(
        &mut self,
        tree: &mut Tree,
        forms: Option<&UiForms>,
        action: u16,
        pregame: bool,
    ) -> bool {
        match action {
            ACTION_OPEN => {
                if let Some(window) = self.window.take() {
                    self.remember(&window);
                    window.close(tree);
                } else {
                    self.open(tree, forms, pregame, self.tab);
                }
                true
            }
            // Eden's "Search options" (unbound unless the System page bound
            // it): open or bring forward, the field focused and empty.
            ACTION_SEARCH => {
                if self.window.is_none() {
                    self.open(tree, forms, pregame, self.tab);
                }
                if let Some(window) = self.window.as_mut() {
                    window.focus_search(tree);
                    tree.raise_top_level(window.window);
                }
                true
            }
            ACTION_OPEN_INTERFACE if !pregame => {
                if let Some(window) = self.window.as_mut() {
                    window.select(tree, INTERFACE_TAB);
                } else {
                    self.open(tree, forms, false, INTERFACE_TAB);
                }
                true
            }
            _ => false,
        }
    }

    /// A key in a screen with no binds of its own (the UI demo): F11, the
    /// default bind of `0x8d` (slot `0x2a`), toggles the
    /// dialog. `true` when it took the key.
    pub fn default_key(
        &mut self,
        tree: &mut Tree,
        forms: Option<&UiForms>,
        key: &eden_ui::game::KeyEvent,
        ui_key: Option<u8>,
        pregame: bool,
    ) -> bool {
        /// The game's key code for F11.
        const F11_SLOT: u8 = 0x2a;
        if ui_key != Some(F11_SLOT) || !key.pressed {
            return false;
        }
        if !key.repeat {
            self.action(tree, forms, ACTION_OPEN, pregame);
        }
        true
    }

    /// Opens the dialog on `tab`.
    pub fn open(&mut self, tree: &mut Tree, forms: Option<&UiForms>, pregame: bool, tab: usize) {
        if self.window.is_none() {
            let context = OptionsContext {
                pregame,
                tab,
                category: self.category,
            };
            let at = std::time::Instant::now();
            let locked = user_env().to_vec();
            let keys = if pregame { None } else { self.keys.data() };
            let mut window = OptionsWindow::open(tree, forms, &self.prefs, context, locked, keys);
            window.set_windows(search_windows(pregame));
            let window_t = at.elapsed();
            // The list rows' editors.
            window.set_lists(tree, self.lists.get(), &lists::context());
            let lists_t = at.elapsed();
            // The versions, with the folders in their tip.
            let (line, folders) = version_line();
            window.set_version_line(tree, &line, &folders);
            self.opened = Some(OpenTiming {
                at,
                window: window_t,
                lists: lists_t.saturating_sub(window_t),
                version: at.elapsed().saturating_sub(lists_t),
            });
            self.window = Some(window);
        }
    }

    /// A notify from the tree: the dialog's are taken (`None`), the rest
    /// passed on.
    pub fn on_notify(&mut self, tree: &mut Tree, notify: Notify) -> Option<Notify> {
        if self.place.on_notify(tree, notify) {
            return None;
        }
        self.show_lists(tree);
        let Some(window) = self.window.as_mut() else {
            return Some(notify);
        };
        let event = window.notify(tree, &mut self.prefs, notify);
        let undo = window.take_undo();
        if let Some(binds) = window.take_binds() {
            self.keys.changed(binds);
        }
        // An edited list is saved and read live. One kept at another length
        // (a row past the list's limit moved up, a pack that could not be
        // deleted) is shown again: the next edit goes by the rows shown.
        for (id, rows) in window.take_lists() {
            let edited = rows.len();
            self.lists.set(id, rows);
            let kept = self.lists.get().get(id);
            if kept.len() != edited {
                window.set_list_rows(tree, id, kept.to_vec());
            }
        }
        // A list's host button: "Add current target" is the HUD's; the
        // texture packs' "Add..." opens the file picker here (none in a
        // test build).
        match window.take_add_target() {
            Some(eden_client::qol::lists::ListId::Mods) => {
                let picked = if cfg!(any(test, feature = "test-support")) {
                    None
                } else {
                    eden_platform::picker::pick(
                        eden_platform::picker::PickKind::TexturePack,
                        "Add a texture pack",
                        None,
                    )
                };
                if let Some(path) = picked {
                    self.install_mods(tree, &[path]);
                }
            }
            Some(id) => self.add_target = Some(id),
            None => {}
        }
        if undo {
            self.undo_layout(tree);
        }
        match event {
            OptionsEvent::Pass(n) => return Some(n),
            OptionsEvent::Handled => {}
            OptionsEvent::Changed(ids) => {
                self.changed(&ids);
                // A slider's drag changes its row every frame.
                self.save_pending = true;
                self.save_moved = true;
            }
            OptionsEvent::Closed => {
                if let Some(window) = self.window.take() {
                    self.remember(&window);
                    window.close(tree);
                }
                self.flush_save();
            }
            OptionsEvent::OpenWindow(id) => self.window_request = Some(id),
        }
        None
    }

    /// The prefs `ids` changed: handed to what reads them, and marked for
    /// the servers.
    fn changed(&mut self, ids: &[PrefId]) {
        self.hand_over(ids);
        if let Some(mode) = self.window_mode_change(ids, user_env()) {
            eden_render::switches::set(BORDERLESS_ENV, mode.switch_text());
            request_window_mode(mode);
        }
        apply_graphics(&self.prefs);
        for &id in ids {
            self.mark_dirty(id);
        }
    }

    /// Hands each changed Eden graphics row to the renderer's switches
    /// (`eden_render::switches`): a per-frame reader takes it at the next
    /// frame, a map-load reader at the next map load, and the map view pushes
    /// the shadow mode and the stage clamp into the live renderer
    /// (`map_view::MapView::apply_switches`). A row the user's environment
    /// fixed is greyed and never changes.
    fn hand_over(&self, ids: &[PrefId]) {
        for &id in ids {
            let PrefId::Eden(pref) = id else {
                continue;
            };
            if let Some(name) = pref.env() {
                eden_render::switches::set(name, pref.env_text(self.prefs.get(id)));
            }
            if pref == EdenPref::DownloadSpeed {
                apply_download_speed(&self.prefs);
            }
            if pref == EdenPref::GamepadModule {
                apply_gamepad(&self.prefs);
            }
        }
    }

    /// Writes a waiting save once a frame passed without another change (the
    /// drag or resize ended).
    fn settle_save(&mut self) {
        if std::mem::take(&mut self.save_moved) || !self.save_pending {
            return;
        }
        self.save();
    }

    /// Value `0x25` (`ScreenBorderless`) among `ids`: the window's new mode
    /// (windowed, borderless, windowed full screen) when it differs from the
    /// one last asked (the start's at first); `None` when it did not change
    /// or the user's environment fixed it (`fixed`). The client applies it at
    /// once.
    fn window_mode_change(&mut self, ids: &[PrefId], fixed: &[PrefId]) -> Option<WindowMode> {
        let id = PrefId::Value(value::SCREEN_BORDERLESS);
        if !ids.contains(&id) || fixed.contains(&id) {
            return None;
        }
        let mode = WindowMode::from_pref(self.prefs.get(id));
        let was = self
            .mode_sent
            .unwrap_or_else(crate::window_chrome::window_mode_requested);
        self.mode_sent = Some(mode);
        (mode != was).then_some(mode)
    }

    /// Lays the dialog's tabs once their labels landed and follows a resize.
    pub fn frame(&mut self, tree: &mut Tree, res: &mut Resources) {
        self.settle_save();
        self.show_lists(tree);
        if let Some(window) = self.window.as_mut() {
            if std::mem::take(&mut self.resync) {
                window.sync(tree, &self.prefs);
            }
            let laid = std::time::Instant::now();
            window.layout_tabs(tree, res);
            if let Some(o) = self.opened.take() {
                tracing::debug!(
                    total_ms = o.at.elapsed().as_secs_f64() * 1e3,
                    window_ms = o.window.as_secs_f64() * 1e3,
                    lists_ms = o.lists.as_secs_f64() * 1e3,
                    version_ms = o.version.as_secs_f64() * 1e3,
                    layout_ms = laid.elapsed().as_secs_f64() * 1e3,
                    "options: open to first laid frame"
                );
            }
        }
        // A changed pack list restyles the UI at once.
        if self.lists.take_mods_changed() {
            res.forget_images();
        }
        self.customize(tree);
        // The hovered Eden row's hint, over the dialog.
        if let Some(window) = self.window.as_mut() {
            window.hint_frame(tree, res, &self.prefs);
            if self.shot_end {
                window.scroll_to_end(tree);
            }
            if let Some(pref) = self.shot_pref {
                window.show_pref(tree, pref);
            }
        }
    }

    /// Customize mode: the Interface page shown opens a
    /// move handle over each listed HUD window that exists;
    /// leaving the page or closing the dialog takes them away. While open,
    /// the handles place their windows.
    fn customize(&mut self, tree: &mut Tree) {
        let shown = self
            .window
            .as_ref()
            .is_some_and(|w| w.active() == INTERFACE_TAB);
        // The mobile interface places the HUD itself.
        if !shown || tree.is_mobile() {
            if self.place.is_open() {
                self.place.close(tree);
            }
            self.undo_visible.clear();
            return;
        }
        if !self.place.is_open() {
            let root = tree.root();
            let targets: Vec<PlaceTarget> = HUD_WINDOWS
                .iter()
                .filter(|hud| hud.name != NO_HANDLE)
                .filter_map(|hud| {
                    Some(PlaceTarget {
                        frame: tree.find_child_by_name(root, hud.name)?,
                        title: Some(StringKey::Id(hud.title)),
                        force_edge: FORCE_EDGE.contains(&hud.name),
                    })
                })
                .collect();
            self.place = PlaceHandles::open(tree, &targets);
            // The dialog stays over the handles.
            if let Some(w) = self.window.as_ref() {
                tree.raise_top_level(w.window);
            }
        }
        // The boxes' snapshot, once per showing of the page: with no window
        // to hold a handle the handles never open, and a snapshot retaken
        // each call would never see a change.
        if self.undo_visible.is_empty() {
            self.undo_visible = HUD_WINDOWS
                .iter()
                .map(|hud| PrefId::WindowVisible(hud.pref))
                .map(|id| (id, self.prefs.get(id)))
                .collect();
        }
        self.place.sync(tree);
        // "Undo Changes" is on while a window differs from its snapshot.
        let changed = self.place.changed()
            || self
                .undo_visible
                .iter()
                .any(|&(id, v)| self.prefs.get(id) != v);
        if let Some(w) = self.window.as_ref() {
            w.set_action_enabled(tree, Action::UndoChanges, changed);
        }
    }

    /// "Undo Changes": every listed HUD window back to its place and
    /// visibility as the Interface page found them (the customize's revert:
    /// each window's snapshot set back).
    fn undo_layout(&mut self, tree: &mut Tree) {
        self.place.undo(tree);
        for (id, value) in self.undo_visible.clone() {
            self.set_pref(id, value);
        }
    }

    /// The mobile interface is on: from here on its own Interface size is the
    /// UI's, its default too.
    pub const fn use_mobile_scale(&mut self) {
        self.mobile = true;
    }

    /// The preference with the Interface size that counts.
    const fn scale_pref(&self) -> PrefId {
        if self.mobile {
            PrefId::Value(value::MOBILE_UI_SCALE)
        } else {
            PrefId::Enum(enum_pref::INTERFACE_SIZE)
        }
    }

    /// The Interface size (choice preference 6) as the UI scale level, when it
    /// changed since the last call; at the first call only when the user
    /// chose one (else the host's own level stands).
    /// The Interface size the player picked outside the dialog (a mobile
    /// pinch), saved; not sent back as a request.
    pub fn set_interface_size(&mut self, level: UiScaleLevel) {
        let value = u32::from_le_bytes(level.value().to_le_bytes());
        self.set_pref(self.scale_pref(), value);
        self.scale_sent = Some(value);
    }

    pub fn scale_request(&mut self) -> Option<UiScaleLevel> {
        let id = self.scale_pref();
        let now = self.prefs.get(id);
        let first = self.scale_sent.is_none();
        if self.scale_sent == Some(now) {
            return None;
        }
        self.scale_sent = Some(now);
        if first && !self.mobile && !self.prefs.is_set(id) {
            // A phone's ~6" panel needs the large interface until the player
            // picks one (pinch steps it too).
            #[cfg(target_os = "android")]
            return Some(UiScaleLevel::Level3);
            #[cfg(not(target_os = "android"))]
            return None;
        }
        // The pref stores −1 ("Small") as `u32::MAX`.
        let level = i32::from_le_bytes(now.to_le_bytes());
        UiScaleLevel::ALL.into_iter().find(|l| l.value() == level)
    }

    /// The text language, when it changed since the last call (the dialog, an
    /// import, a restored backup).
    pub fn language_request(&mut self) -> Option<Language> {
        let now = language_of(&self.prefs);
        (std::mem::replace(&mut self.language_sent, now) != now).then_some(now)
    }

    /// The language the player picked outside the dialog (F8), saved; not
    /// sent back as a request.
    pub fn set_language(&mut self, language: Language) {
        self.set_pref(LANGUAGE, u32::from(language.0));
        self.language_sent = language_of(&self.prefs);
    }

    /// The camera prefs, and whether they changed since the last call (the
    /// first call counts as a change).
    pub fn camera(&mut self, gamepad_mode: bool) -> (CameraPrefs, bool) {
        let now = self.prefs.camera().in_gamepad_mode(gamepad_mode);
        let changed = self.camera_sent != Some(now);
        self.camera_sent = Some(now);
        (now, changed)
    }

    /// A pref a surface outside the dialog writes (the maps' writes,
    /// `crate::maps_hud`); saved when it changed.
    pub fn set_pref(&mut self, id: PrefId, value: u32) {
        if self.prefs.set(id, value) {
            self.mark_dirty(id);
            let dragged = match id {
                PrefId::ToolboxWindow(..) => true,
                // Its window's sliders, and "Reset", which sets all of them.
                PrefId::Eden(pref) => pref.is_day_night(),
                _ => false,
            };
            if dragged {
                // Saved once the drag settles, not every frame of it.
                self.save_pending = true;
                self.save_moved = true;
            } else {
                self.save();
            }
            self.resync = true;
            // `/fps` reaches the pacing at once.
            if id == PrefId::Eden(EdenPref::FrameCap) {
                apply_graphics(&self.prefs);
            }
            // Likewise the file service's next connection.
            if id == PrefId::Eden(EdenPref::DownloadSpeed) {
                apply_download_speed(&self.prefs);
            }
            if id == PrefId::Eden(EdenPref::GamepadModule) {
                apply_gamepad(&self.prefs);
            }
        }
    }

    /// A pref's value in the model.
    pub fn pref(&self, id: PrefId) -> u32 {
        self.prefs.get(id)
    }

    /// A pref's value as this session loaded it (`/config`).
    pub fn loaded_pref(&self, id: PrefId) -> u32 {
        self.loaded.get(id)
    }

    /// text preference 0 `Email`, the login's remembered account:
    /// the [`EMAIL_KEY`] line of Eden's prefs
    /// file. The client keeps it in the archive file 3, which Eden never reads
    /// for it. Content: never logged. Empty when there is none.
    pub fn remembered_account(&self) -> Vec<u16> {
        let Some(text) = self.store.as_deref().and_then(eden_base::prefs::read_text) else {
            return Vec::new();
        };
        text.lines()
            .skip(1)
            .map(str::trim)
            .find_map(|line| {
                let (key, value) = line.split_once(' ').unwrap_or((line, ""));
                (key == EMAIL_KEY).then(|| value.trim().encode_utf16().collect())
            })
            .unwrap_or_default()
    }

    /// The account login's write after a successful login: text preference 0 is set to
    /// `account` when flag preference `0x2d` is on, else to `""`.
    pub fn remember_account(&self, account: &[u16]) {
        let Some(path) = self.store.as_deref() else {
            return;
        };
        let keep = self.prefs.get(PrefId::Flag(flag::EMAIL_ADDRESS)) != 0;
        let text = if keep {
            String::from_utf16_lossy(account)
                .chars()
                .filter(|c| !c.is_control())
                .collect()
        } else {
            String::new()
        };
        eden_base::prefs::write_key(path, EMAIL_KEY, &text);
    }

    /// Writes the model into the file, keeping the lines it does not own; a
    /// failure is reported and changes nothing else.
    fn save(&mut self) {
        // The whole model is written, a pending place or size with it.
        self.save_pending = false;
        #[cfg(test)]
        {
            self.saves = self.saves.saturating_add(1);
        }
        let Some(path) = self.store.as_deref() else {
            return;
        };
        let old = eden_base::prefs::read_text(path).unwrap_or_default();
        let text = self.own_prefs().merge_into(&old);
        eden_base::prefs::write_text(path, &text);
    }

    /// GWToolbox's `hide_when_entering_explorable`
    /// (`SettingsWindow.cpp` 358, on `InstanceLoadInfo`): with
    /// `EdenOptionsHideInExplorable` on, entering an explorable area closes
    /// the dialog. `explorable` is this frame's instance (`None` while
    /// loading: no change).
    pub fn hide_in_explorable(&mut self, tree: &mut Tree, explorable: Option<bool>) {
        let Some(now) = explorable else {
            return;
        };
        let entered = now && !self.in_explorable;
        self.in_explorable = now;
        if entered
            && self
                .prefs
                .get(PrefId::Eden(EdenPref::OptionsHideInExplorable))
                != 0
        {
            self.close(tree);
        }
    }

    /// Closes the dialog (a screen reset).
    pub fn close(&mut self, tree: &mut Tree) {
        self.place.close(tree);
        self.shot_end = false;
        self.shot_pref = None;
        if let Some(window) = self.window.take() {
            self.remember(&window);
            window.close(tree);
        }
        self.flush_save();
    }

    /// The window the settings search activated, once: a Start menu item's
    /// number (`eden_client::start_menu::Item`), or [`ARMORY_WINDOW`].
    pub fn take_window_request(&mut self) -> Option<u32> {
        self.window_request.take()
    }

    /// The open window's Drops page button
    /// shows `blocked`; `true` once after it was pressed.
    pub fn blocked_drops(&mut self, tree: &mut Tree, blocked: usize) -> bool {
        self.window
            .as_mut()
            .is_some_and(|w| w.blocked_drops(tree, blocked))
    }

    /// The open window's host line `status` (`OptionsWindow::set_status`).
    pub fn set_status(
        &mut self,
        tree: &mut Tree,
        status: eden_ui::game::options::pages::Status,
        line: Option<(eden_client::ui_strings::StringKey, Option<[u8; 4]>)>,
    ) {
        if let Some(w) = self.window.as_mut() {
            w.set_status(tree, status, line);
        }
    }

    /// The open window's host line `status` of runtime text
    /// (`OptionsWindow::set_status_text`).
    pub fn set_status_text(
        &mut self,
        tree: &mut Tree,
        status: eden_ui::game::options::pages::Status,
        line: Option<(&str, Option<[u8; 4]>)>,
    ) {
        if let Some(w) = self.window.as_mut() {
            w.set_status_text(tree, status, line);
        }
    }

    /// The open window's rows `which` picks shown or hidden
    /// (`OptionsWindow::set_rows_shown`).
    pub fn set_rows_shown(
        &mut self,
        tree: &mut Tree,
        which: impl Fn(&eden_ui::game::options::pages::Row) -> bool,
        shown: bool,
    ) {
        if let Some(w) = self.window.as_mut() {
            w.set_rows_shown(tree, which, shown);
        }
    }

    /// The open window's `action` buttons labelled `key`
    /// (`OptionsWindow::set_action_label`).
    pub fn set_action_label(
        &mut self,
        tree: &mut Tree,
        action: eden_ui::game::options::pages::Action,
        key: eden_client::ui_strings::StringKey,
    ) {
        if let Some(w) = self.window.as_mut() {
            w.set_action_label(tree, action, key);
        }
    }

    /// The open window's "Reset" confirm, opened (a shot page's;
    /// `OptionsWindow::ask_reset`).
    pub fn ask_reset(&mut self, tree: &mut Tree) {
        if let Some(w) = self.window.as_mut() {
            w.ask_reset(tree);
        }
    }

    /// The open window's host buttons pressed since the last call
    /// (`OptionsWindow::take_pressed`).
    pub fn take_pressed(&mut self) -> Vec<eden_ui::game::options::pages::Action> {
        self.window
            .as_mut()
            .map_or_default(eden_ui::game::options::OptionsWindow::take_pressed)
    }

    /// Up / Down / Escape for the settings search while its field has the
    /// keyboard. `true` when it took the key.
    pub fn search_key(&mut self, tree: &mut Tree, key: &eden_ui::game::KeyEvent) -> bool {
        key.pressed
            && self
                .window
                .as_mut()
                .is_some_and(|w| w.search_key(tree, key.key))
    }

    /// Keeps the tab and the Eden category `window` shows for the next open.
    fn remember(&mut self, window: &OptionsWindow) {
        self.tab = window.active();
        self.category = window.category();
    }

    /// Opens the dialog on General with `query` typed into its search (a
    /// shot page).
    pub fn open_search(&mut self, tree: &mut Tree, forms: Option<&UiForms>, query: &str) {
        self.open(tree, forms, false, 0);
        if let Some(window) = self.window.as_mut() {
            window.type_search(tree, query);
        }
    }

    /// Opens the dialog on the Eden tab's section `category`, on `feature`'s
    /// list entry when one is named (a shot page).
    pub fn open_eden(
        &mut self,
        tree: &mut Tree,
        forms: Option<&UiForms>,
        category: usize,
        feature: Option<eden_ui::game::options::nest::Feature>,
    ) {
        self.category = category;
        self.open(tree, forms, false, EDEN_TAB);
        if let (Some(window), Some(feature)) = (self.window.as_mut(), feature) {
            let entry = window
                .entries()
                .iter()
                .position(|e| e.features.contains(&feature));
            if let Some(entry) = entry {
                window.select_feature(tree, entry);
            }
        }
    }

    /// GWToolbox's title-bar cog: the dialog opened on the Eden tab (or
    /// kept open) with toolbox window `slot`'s settings shown.
    pub fn show_toolbox_window(&mut self, tree: &mut Tree, forms: Option<&UiForms>, slot: u8) {
        self.open(tree, forms, false, EDEN_TAB);
        if let Some(window) = self.window.as_mut() {
            window.show_toolbox_window(tree, slot);
        }
    }

    /// (a shot's): the open pages held at their ends
    /// each frame (the layout settles over the first frames).
    pub fn hold_at_end(&mut self) {
        self.shot_end = true;
    }

    /// (a shot's): the page held on `pref`'s row each frame.
    pub fn hold_on(&mut self, pref: eden_client::options::EdenPref) {
        self.shot_pref = Some(pref);
    }

    /// The Eden tab with a list's editor at the top of its
    /// page (a shot page; `lists::SHOT_LIST_ENV` names the list by its file
    /// key, the Health widget's thresholds by default).
    pub fn open_list_shot(&mut self, tree: &mut Tree, forms: Option<&UiForms>) {
        let list = lists::shot_list();
        self.open(tree, forms, false, EDEN_TAB);
        if let Some(window) = self.window.as_mut() {
            window.reveal_list(tree, list);
        }
    }

    /// The Eden tab with its first row's hint pinned (a shot
    /// page: the shots have no pointer).
    pub fn open_hint_shot(&mut self, tree: &mut Tree, forms: Option<&UiForms>) {
        self.open_eden(tree, forms, 0, None);
        if let Some(window) = self.window.as_mut() {
            window.pin_hint(true);
        }
    }
}

/// The settings search's id for the Armory (past every Start menu item).
pub const ARMORY_WINDOW: u32 = 0x100;

/// The windows the settings search lists by name: the Start menu items Eden has a window for (labelled by the menu's
/// own strings; not Log Out, Party, the observer's leave
/// prompt, nor Options itself), then Eden's Armory. In the pregame they are
/// listed greyed.
pub fn search_windows(pregame: bool) -> Vec<SearchWindow> {
    use eden_client::start_menu::{Item, Window};
    let enabled = !pregame;
    Item::all()
        .filter(|item| {
            !matches!(
                item.window(),
                Window::LogoutDialog | Window::Party | Window::LeaveObserve | Window::Options
            )
        })
        .map(|item| SearchWindow {
            name: StringKey::Id(item.description(false)),
            id: u32::from(item.index()),
            enabled,
        })
        .chain(std::iter::once(SearchWindow {
            name: StringKey::Eden {
                text: eden_client::eden_text::EdenText::ArmoryTitle,
                num: None,
            },
            id: ARMORY_WINDOW,
            enabled,
        }))
        .collect()
}

/// The vertical field of view the camera draws with for `CameraFov`
/// degrees: the client's diagonal-on-4:3 option converted to vertical
/// (the perspective fov conversion, `eden_mapdraw::map_controls::FOV_Y`'s
/// formula: `2 · atan(0.6 · tan(fov / 2))`).
pub fn camera_fov_y(degrees: u32) -> f32 {
    #[allow(clippy::cast_precision_loss, reason = "50..=100")]
    fov_y_of_diagonal((degrees as f32).to_radians())
}

/// A client field of view (`radians`, the diagonal of a 4:3 frame) as the
/// vertical one it projects with, `2 · atan(0.6 · tan(fov / 2))`. The game
/// camera's option ([`camera_fov_y`]) and the pregame scene's both pass through
/// it.
pub fn fov_y_of_diagonal(radians: f32) -> f32 {
    /// A 4:3 frame's height over its diagonal.
    const HEIGHT_OVER_DIAGONAL: f32 = 0.6;
    let half = radians / 2.0;
    2.0 * (HEIGHT_OVER_DIAGONAL * half.tan()).atan()
}

#[cfg(test)]
mod tests;
