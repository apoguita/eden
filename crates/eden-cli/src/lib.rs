//! The Eden program: the windowed client, the map viewer, replays, shots and
//! the `-image` bootstrap.
//!
//! [`main`] picks the run mode — the session ([`Mode::Session`]), `-image`
//! ([`Mode::Image`]), the map viewer, a replay or a shot — wires the log, and
//! maps the outcome to an exit code. The map load is `map_load`; the
//! headless map shot is `map_shot`.
//!
//! The composition root. This crate has the executable's three
//! jobs — reading `argv`, choosing the process exit code, and *all* subscriber
//! and exporter wiring. Its library exists only so the `eden` binary and the
//! Android shared library (`eden-android`) link the same program: its public
//! surface is the entry function(s) alone, and no other item is `pub`. The
//! command-line grammar deserves unit tests, so it lives in
//! [`eden_client::args`] and this file stays the thin part.
//!
//! # Exit codes
//!
//! Eden's, not retail's: chosen rather than matched.
//!
//! | Code | Meaning |
//! |---|---|
//! | `0` | the requested mode completed |
//! | `1` | the run failed — for `-image`, see [`eden_client::ImageError`] |
//! | `2` | the command line was rejected — see [`eden_client::ArgsError`] |
//!
//! `2` is separated from `1` because a usage error is the user's to fix and a
//! run failure usually is not, and a script driving `-image` needs to tell them
//! apart without parsing text.
//!
//! # The console and the log
//!
//! A GUI-subsystem binary in release and debug alike (not in a test build,
//! whose harness needs its console): a double-click opens no console, a
//! terminal launch attaches to that terminal, `--console` makes one. Every
//! run writes its own log file under the profile. See `console` and
//! `log_file`.

pub(crate) use eden_world::agent_view;
#[cfg(any(test, target_os = "android"))]
mod android_files;
pub(crate) use eden_feeds::armory_host;
mod audio;
pub(crate) use eden_base::game_exe;
#[cfg(test)]
mod game_exe_tests;
#[cfg(test)]
mod split_crates;
// The tables read out of the game program.
pub(crate) use eden_base::game_tables;
// `build.rs`'s pure half, compiled here for its tests.
#[cfg(test)]
mod build_info;
pub(crate) use eden_base::card_memory;
pub(crate) use eden_feeds::chat_feed;
mod console;
pub(crate) use eden_feeds::effect_feed;
pub(crate) use eden_figures::create_dolls;
pub(crate) use eden_figures::create_look;
pub(crate) use eden_figures::doll_draw;
pub(crate) use eden_mapdraw::dx9s_map;
pub(crate) use eden_mapdraw::epaint_adapter;
pub(crate) use eden_world::day_clock;
pub(crate) use eden_world::day_lights;
pub(crate) use eden_world::day_shadows;
pub(crate) use eden_world::death_tint;
mod exit_log;
mod explorer;
mod frame_stats;
pub(crate) use eden_base::frame_timing;
pub(crate) use eden_base::frame_watch;
#[cfg(test)]
pub(crate) use eden_mapdraw::gpu_test;
mod headless_picture;
mod hide_ui;
mod image_report;
mod ingame_shot;
mod light_report;
#[cfg(test)]
mod win_version;
// The feeds' one bounded inbox.
pub(crate) use eden_base::item_census;
pub(crate) use eden_feeds::inventory_feed;
mod launcher;
pub(crate) use eden_base::load_clock;
pub(crate) use eden_base::log_file;
pub(crate) use eden_feeds::loading;
pub(crate) use eden_mapdraw::map_controls;
mod map_files_live;
pub(crate) use eden_mapdraw::map_frame;
pub(crate) use eden_world::map_load;
mod map_shot;
pub(crate) use eden_mapdraw::map_surface;
mod map_view;
pub(crate) use eden_maps::maps_hud;
pub(crate) use eden_world::map_weather;
pub(crate) use eden_world::mod_swap;
// Eden's copy of the server's MOTD file (fileId 10).
pub(crate) use eden_base::motd_cache;
pub(crate) use eden_feeds::options;
// The Packet Logger's view of the live journal.
pub(crate) use eden_base::packet_tap;
// The Performance window's view of the frame phases.
pub(crate) use eden_base::perf_tap;
pub(crate) use eden_base::pipeline_cache_file;
pub(crate) use eden_feeds::party_feed;
pub(crate) use eden_figures::pregame_scene;
pub(crate) use eden_mapdraw::part_draw;
mod pregame_water;
pub(crate) use eden_feeds::qol_window;
pub(crate) use eden_world::prop_clock;
pub(crate) use eden_world::prop_lamps;
// Desktop notifications on the shell's window.
pub(crate) use eden_mapdraw::ray;
/// OURS: the Python script's host.
mod python;
mod replay;
mod script_windows;
// `report` and the line stamp.
pub(crate) use eden_base::report;
// Environment names and shared constants.
pub(crate) use eden_base::run_env;
// The player's saved files: the load and save rule.
pub(crate) use eden_base::saved_file;
pub(crate) use eden_mapdraw::scene_texture;
mod shell;
pub(crate) use eden_feeds::skill_feed;
// The settings share's export picker, world and pregame.
pub(crate) use eden_feeds::share_host;
pub(crate) use eden_feeds::skills_feed;
pub(crate) use eden_world::sky_select;
// The day sky's textures: cache and worker.
pub(crate) use eden_base::start_clock;
pub(crate) use eden_mapdraw::stage_map;
pub(crate) use eden_mapdraw::surface_retry;
mod texmod_cli;
pub(crate) use eden_feeds::toast_window;
// The trader quote service.
pub(crate) use eden_session::trader_quotes;
// GWToolbox's download cache.
// The material price viewer's GETs.
pub(crate) use eden_session::material_prices;
mod triage;
// The bug report's archive (`/bug`).
mod bug_report;
pub(crate) use eden_feeds::ui_content;
mod ui_demo;
mod ui_flow;
mod ui_pregame;
mod ui_shot;
pub(crate) use eden_figures::ui_viewport_scene;
pub(crate) use eden_mapdraw::uv_scroll;
mod version;
// `/scwiki` and `/hom`'s pages and fetch.
pub(crate) use eden_session::web_cmds;
// GWToolbox's trade and LFG feeds over eden-web.
pub(crate) use eden_session::web_feeds;
#[cfg(test)]
mod whole_tests;
pub(crate) use eden_base::world_types;
pub(crate) use eden_feeds::window_chrome;
pub(crate) use eden_hud::world_ui;

use std::ffi::OsString;
use std::process::ExitCode;

use eden_client::{Args, ArgsError, Mode};

// The viewer is `map_view`.
pub(crate) use eden_base::{START, Stamp, report_causes};
use map_controls::map_scene_camera;
pub(crate) use run_env::GAME_DAT_ENV;
#[cfg(target_os = "android")]
pub(crate) use run_env::android_shared_dir;

use crate::map_load::content::load_map_content;
use crate::map_load::loaders::{foliage_loader, map_loader, surface_loader};
use crate::map_shot::shoot::{ShotRequest, shoot_map};
#[cfg(test)]
use crate::map_view::MapView;
use crate::map_view::{aim_map, map_window, upload_map};

/// The command line was rejected.
const EXIT_USAGE: u8 = 2;

/// The requested run failed.
const EXIT_FAILED: u8 = 1;

// mimalloc is the process's allocator (the 100-player
// crowd's and the forest's per-frame lists).
#[cfg(not(target_os = "android"))]
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

/// The picture for an X11 window; Windows takes it from the executable.
#[cfg(any(test, target_os = "linux"))]
fn window_icon() -> Option<(Vec<u8>, [u32; 2])> {
    let png = include_bytes!("../assets/eden-128.png");
    let image = eden_client::decode_image("png", png).ok()?;
    let size = [image.width, image.height];
    Some((image.levels.into_iter().next()?, size))
}

/// The program: runs the mode the command line selects and returns the
/// process exit code (see the crate docs' exit code table).
pub fn main() -> ExitCode {
    START.get_or_init(std::time::Instant::now);
    version::hand_over();
    #[cfg(target_os = "linux")]
    if let Some((rgba, [width, height])) = window_icon() {
        eden_platform::set_window_icon(rgba, width, height);
    }
    // The Tracy client (the `tracy` feature; nothing otherwise).
    eden_render::profile::start();
    // `skip(1)`: retail does the same: the executable path is not an argument.
    // The retired live-dial flag is accepted and ignored.
    let raw: Vec<OsString> = std::env::args_os().skip(1).collect();
    // Eden's own `--profile`, `--container`, `--console` leave
    // the line before anything else reads it.
    let stripped = launcher::args::strip(raw);
    // A GUI-subsystem binary; the terminal it was started from, or a
    // console on `--console`, before any std stream is written.
    console::attach(stripped.as_ref().is_ok_and(|(eden, _)| eden.console));
    let (eden, raw) = match stripped {
        Ok(found) => found,
        Err(error) => {
            report(&format_args!("{error}"));
            return ExitCode::from(EXIT_USAGE);
        }
    };
    // A developer switch (any `EDEN_*` variable, any argument
    // left after Eden's own) skips the launcher. Read before this process
    // exports any variable of its own (the container order, the Options
    // switches), so only what the caller set counts.
    let switch = launcher::bypass::developer_switch(
        std::env::vars_os()
            .map(|(name, _)| name)
            .filter(|name| !android_platform_variable(name)),
        &raw,
    );
    // The profile, resolved once, before any of Eden's own files.
    if let Some(code) = start_profile(&eden) {
        return code;
    }
    let profile_root = launcher::profile::get().map(|p| p.root().to_path_buf());
    // This run's log file, before anything logs; its path is the first
    // stdout line (for a script that cannot read the pipe).
    let log = launcher::profile::logs_dir()
        .and_then(|dir| log_file::open(&dir, &version::header_line(profile_root.as_deref())));
    if let Some(path) = log_file::path() {
        use std::io::Write as _;
        let _lost = writeln!(std::io::stdout(), "eden-cli: log file {}", path.display());
    }
    // Every ending leaves a line in `eden-exit.log`; the panic hook records
    // there, and the run marker is taken.
    exit_log::install();
    launcher::crash::install_hook();
    let _exit = exit_log::OnExit;
    let previous = launcher::crash::start();
    // A settings import's or undo's files moved into place before any store
    // is read (`share_host`).
    share_host::apply_pending_at_start();
    // The Options window's saved Eden switches, before any thread starts.
    options::export_env();
    // Before any device: each loads the renderer's pipeline cache from it.
    pipeline_cache_file::install();
    // The `RUST_LOG` subscriber, stamped like `report`, to stdout and to the
    // run's log file (without `RUST_LOG`, Eden's own crates at `warn`).
    {
        use tracing_subscriber::layer::SubscriberExt as _;
        use tracing_subscriber::util::SubscriberInitExt as _;
        let file = log.map(|file| {
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_writer(file)
                .with_timer(SinceStart)
        });
        tracing_subscriber::registry()
            .with(log_filter())
            .with(
                tracing_subscriber::fmt::layer()
                    .with_writer(std::io::stdout)
                    .with_timer(SinceStart),
            )
            .with(file)
            .init();
    }

    // `eden-cli texmod …`, Eden's offline pack tools (retail has
    // no such verb).
    if let Some(code) = texmod_cli::intercept(&raw) {
        return code;
    }
    match eden_client::parse(&raw) {
        Ok(mut args) => {
            // `-authsrv`, for every live start below.
            ui_flow::live::set_authsrv(args.authsrv().map(str::to_owned));
            // `-portal`, likewise.
            ui_flow::live::set_portal(args.portal().map(str::to_owned));
            // `-email`, the login screen's preset.
            ui_pregame::set_command_line_account(
                args.auto_login()
                    .email()
                    .map(|email| email.as_str_for_login_field().encode_utf16().collect()),
            );
            // `-password`, for the first login
            // screen's sign-in.
            ui_pregame::set_command_line_password(args.take_password());
            ui_flow::live::install_file_servers();
            // `-character` in `CtoA 56`, as the client sends it.
            ui_flow::live::set_login_character(args.login_character());
            let launch_character = args.take_character();
            run(
                &args,
                launch_character,
                switch.is_none().then_some((previous, eden)),
            )
        }
        Err(error) => {
            report_usage(&error);
            ExitCode::from(EXIT_USAGE)
        }
    }
}

/// At start: resolves and installs the profile (flag, marker,
/// platform default), migrates `eden-prefs.txt` once, and exports the
/// container order. `Some(code)` when the run stops here: a usage error
/// (a relative path without the marker) is `2`, a refused location
/// (`EDEN-5107`) `1`. No platform folder (its variable unset) or no known
/// executable folder is not fatal: Eden's own files are then not kept, as
/// before, and the first one asked for says so.
fn start_profile(eden: &launcher::args::EdenArgs) -> Option<ExitCode> {
    use eden_client::setup::profile::ProfileError;
    use launcher::profile::StartError;
    let profile = match launcher::profile::resolve_process(eden.profile.as_deref()) {
        Ok(profile) => Ok(profile),
        Err(error) if error.is_usage() => {
            report(&format_args!("{error}"));
            return Some(ExitCode::from(EXIT_USAGE));
        }
        Err(
            error @ (StartError::Executable(_)
            | StartError::Profile(ProfileError::Environment { .. })),
        ) => Err(error.to_string()),
        Err(error) => {
            report(&format_args!("{error}"));
            return Some(ExitCode::from(EXIT_FAILED));
        }
    };
    let root = profile.as_ref().ok().map(|p| p.root().to_path_buf());
    launcher::profile::install(profile);
    // A restored backup's files, before anything reads them.
    if let Some(root) = &root {
        world_ui::backup::place_restored(root);
    }
    // The enabled texture packs, before anything decodes.
    if let Some(dir) = launcher::profile::mods_dir() {
        eden_client::mods::ModList::open(dir).apply();
    }
    if let Some(root) = &root {
        chat_feed::prefs::migrate(root);
    }
    match launcher::profile::export_container(eden.container.as_deref()) {
        Ok(()) => None,
        Err(error) => {
            report(&format_args!("{error}"));
            Some(ExitCode::from(if error.is_usage() {
                EXIT_USAGE
            } else {
                EXIT_FAILED
            }))
        }
    }
}

/// The default for Eden's own crates when `RUST_LOG` is unset: every
/// target that starts with `eden`.
const EDEN_WARN: &str = "eden=warn";

/// The subscriber's filter: `RUST_LOG` when set; else the default
/// plus [`EDEN_WARN`]; the MP3 quieting either way. One filter for stdout
/// and the log file.
fn log_filter() -> tracing_subscriber::EnvFilter {
    let filter = tracing_subscriber::EnvFilter::from_default_env();
    let filter = if std::env::var_os(tracing_subscriber::EnvFilter::DEFAULT_ENV).is_some() {
        filter
    } else {
        match EDEN_WARN.parse() {
            Ok(directive) => filter.add_directive(directive),
            Err(_) => filter,
        }
    };
    quiet_mp3_estimate(filter)
}

/// symphonia's MP3 demuxer logs "estimating duration from bitrate" at INFO
/// for every VBR file it opens: noise in the run log.
const MP3_ESTIMATE_QUIET: &str = "symphonia_bundle_mp3::demuxer=warn";
/// The crate family the quieting stands aside for.
const SYMPHONIA: &str = "symphonia";

/// `filter` with [`MP3_ESTIMATE_QUIET`] added, unless the user's `RUST_LOG`
/// names symphonia itself (their choice stands).
fn quiet_mp3_estimate(filter: tracing_subscriber::EnvFilter) -> tracing_subscriber::EnvFilter {
    let user_named = std::env::var(tracing_subscriber::EnvFilter::DEFAULT_ENV)
        .is_ok_and(|v| v.contains(SYMPHONIA));
    if user_named {
        return filter;
    }
    match MP3_ESTIMATE_QUIET.parse() {
        Ok(directive) => filter.add_directive(directive),
        Err(_) => filter,
    }
}

/// Dispatches to the machine the command line selected.
///
/// [`MAP_ENV`] intercepts the session mode, and that placement is deliberate:
/// the map view is not a *mode* — `eden_client::args` parses retail's command
/// line and retail has no such option. It sits ahead of the pregame because
/// the two open different windows and only one process can own an event loop.
/// `launch_character`: `-character`, for the session's first character
/// select (`ui_pregame::launch`).
///
/// `bare`: `Some` (the last start's run marker, Eden's own arguments) when no switch
/// was found: the launcher window then opens first and starts
/// the mode the user picks ([`launcher::run`]). `None` is every start of
/// today, dispatched exactly as before.
fn run(
    args: &Args,
    launch_character: Option<eden_client::CharacterName>,
    bare: Option<(
        eden_client::setup::marker::Previous,
        launcher::args::EdenArgs,
    )>,
) -> ExitCode {
    if let Some((previous, eden)) = bare {
        return launcher::run(&previous, eden);
    }
    match args.mode() {
        Mode::Image => run_image(),
        Mode::Session => match replay::request(
            std::env::var_os(PKT_ENV),
            std::env::var_os(PKT_REQUIRED_ENV).as_deref(),
        ) {
            replay::Request::Replay(path) => run_replay(&path),
            replay::Request::Refused => {
                report(&format_args!(
                    "{PKT_REQUIRED_ENV} is set and {PKT_ENV} is not, so this run is \
                     refused: falling through to a map or a live session instead \
                     would be a run that replayed nothing and exited 0"
                ));
                ExitCode::from(EXIT_FAILED)
            }
            replay::Request::NotAsked => match map_request() {
                // `EDEN_SHOT` beside `EDEN_MAP` renders one frame to a file
                // instead of opening the viewer -- `map_shot`'s module docs;
                // `EDEN_UI_INGAME_SHOT` the same with the UI on (`ingame_shot`).
                // `EDEN_PROPWIN_SHOT` the Prop window (`map_view::propwin_shot`),
                // `EDEN_EFFWIN_SHOT` the Effects window (`effects_window::shot`).
                Some(MapRequest::Map(file_id))
                    if std::env::var_os(map_view::effects_window::shot::SHOT_ENV).is_some() =>
                {
                    let dir = std::env::var_os(map_view::effects_window::shot::SHOT_ENV);
                    map_view::effects_window::shot::run(
                        file_id,
                        std::path::Path::new(&dir.unwrap_or_default()),
                    )
                }
                Some(MapRequest::Map(file_id)) => match (
                    std::env::var_os(map_view::propwin_shot::SHOT_ENV),
                    std::env::var_os(ingame_shot::SHOT_ENV),
                    std::env::var_os(map_shot::SHOT_ENV),
                ) {
                    (Some(dir), _, _) => {
                        map_view::propwin_shot::run(file_id, std::path::Path::new(&dir))
                    }
                    (None, Some(path), _) => ingame_shot::run(file_id, std::path::Path::new(&path)),
                    (None, None, Some(path)) => run_shot(file_id, std::path::Path::new(&path)),
                    (None, None, None) => run_map(file_id),
                },
                Some(MapRequest::List) => run_map_explorer(),
                None => run_session(launch_character),
            },
        },
    }
}

/// `-image`: the bootstrap machine, run to completion, then terminate.
///
/// **This function owns the runtime, and that is a correctness requirement
/// rather than a style.** Process-global
/// resources go to the composition root — subscriber, runtime, signal handlers,
/// allocator — and the async runtime is here for one specific reason: at the
/// service's ~3 MB/s a full image takes tens of minutes to over an hour, so it
/// **will** be interrupted, and resumability is mandatory.
/// That makes "who owns the runtime" really "who decides when it stops". A
/// transport that owned its runtime would kill it at the bottom of a call
/// stack when it dropped, and *stop accepting data → flush the checkpoint →
/// drop the runtime* would stop being expressible. Only this function can see
/// all three.
///
/// `enter`, not `block_on`: the call below is synchronous and blocks this
/// thread in `eden-store`'s park/unpark executor, which a runtime worker must
/// never do.
///
/// **The permit comes first**:
/// [`image_permit`], before the runtime, the container or any socket. Only
/// the client started with `-image` gets one; anything else is
/// refused and nothing is opened. The permit is lent to the file transport
/// only.
fn run_image() -> ExitCode {
    let permit = match image_permit() {
        Ok(permit) => permit,
        Err(error) => {
            report(&format_args!(
                "-image is refused before any dial: no user permit ({error})"
            ));
            return ExitCode::from(EXIT_FAILED);
        }
    };
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("eden-net")
        .build()
    {
        Ok(runtime) => runtime,
        Err(error) => {
            report(&format_args!("-image cannot start: {error}"));
            return ExitCode::from(EXIT_FAILED);
        }
    };
    let entered = runtime.enter();

    // Ctrl-C stops the run **between assets** rather than killing the process,
    // so the checkpoint that follows covers everything already fetched. A hard
    // kill is also safe -- every asset is committed durably as it lands -- but
    // it leaves a long delta log for the next open to replay, and this does
    // not.
    let cancel = eden_client::Cancel::new();
    let armed = cancel.clone();
    runtime.spawn(async move {
        if tokio::signal::ctrl_c().await.is_ok() {
            armed.stop();
        }
    });

    let mut progress = eden_client::Progress::to_stderr();
    tracing::info!("image: starting");
    // No seed list: the dependency table names the great majority of ids
    // without one. Empty rather than guessed -- see `Updates::Bootstrap`.
    let updates = eden_client::Updates::Bootstrap { seed: Vec::new() };
    let started = std::time::Instant::now();
    let outcome = eden_client::image::image(None, updates, &mut progress, &cancel, Some(&permit));
    let took = started.elapsed();

    // The ordering the runtime placement exists for: the work has returned and
    // its checkpoint is flushed, and only now does the runtime go.
    drop(entered);
    drop(runtime);

    match outcome {
        Ok(outcome) => {
            // Not `report`: that is the stderr helper below, and shadowing it
            // here makes the interrupt message fail to compile in a way that
            // reads as a type error.
            let did = outcome.report;
            // Three numbers, not one: the wire figure is the publisher's
            // compression, the container figure is Eden's, and a ratio between
            // the wrong pair means nothing.
            tracing::info!(
                assets = did.assets,
                wire_bytes = outcome.wire_bytes,
                decompressed_bytes = did.bytes,
                container_bytes = outcome.container_bytes,
                already_held = did.already_held,
                not_served = did.not_served,
                complete = did.complete,
                "image: finished"
            );
            image_report::report_sizes(&outcome);
            // The line a before/after is timed with, and
            // where the time went. The same split logs every 30 s at
            // `RUST_LOG=eden_store::net=info,eden_client::image=info`.
            let timings = progress.timings();
            report(&format_args!(
                "-image: throughput: {} assets, {} B wire, {} B decoded in {:.1} s = {:.2} MB/s wire, \
                 {:.2} MB/s decoded · head-of-line {:.1} s, inline commit {:.1} s",
                did.assets,
                outcome.wire_bytes,
                did.bytes,
                took.as_secs_f64(),
                mb_per_sec(outcome.wire_bytes, took),
                mb_per_sec(did.bytes, took),
                timings.head_of_line.as_secs_f64(),
                timings.inline_commit.as_secs_f64(),
            ));
            if let Some(split) = timings.network {
                report(&format_args!("-image: file service: {split}"));
            }
            if did.complete {
                ExitCode::SUCCESS
            } else {
                // Not a failure and not a success. The archive is exactly as
                // usable as the run got, and a re-run continues it.
                report(&format_args!(
                    "-image interrupted after {} assets; re-run to resume",
                    did.assets
                ));
                ExitCode::from(EXIT_FAILED)
            }
        }
        Err(error) => {
            report(&format_args!("-image cannot complete: {error}"));
            let mut cause: Option<&dyn std::error::Error> = std::error::Error::source(&error);
            while let Some(step) = cause {
                report(&format_args!("  caused by: {step}"));
                cause = std::error::Error::source(step);
            }
            ExitCode::from(EXIT_FAILED)
        }
    }
}

/// `bytes` over `took` in MB/s (10^6 B), for `-image`'s throughput line.
fn mb_per_sec(bytes: u64, took: std::time::Duration) -> f64 {
    let ms = u64::try_from(took.as_millis()).unwrap_or(u64::MAX).max(1);
    // Bytes per millisecond is kB/s, which an f64 holds exactly.
    let kb_per_sec = bytes.checked_div(ms).unwrap_or(0);
    f64::from(u32::try_from(kb_per_sec).unwrap_or(u32::MAX)) / 1000.0
}

/// `-image`'s permit, through the tree's one minting call
/// (`ui_flow::live::live_permit`).
fn image_permit() -> Result<eden_link::net::LiveDial, eden_link::net::NetworkError> {
    ui_flow::live::live_permit(eden_link::net::LiveSelection::Image)
}

/// The fallback a prop draws in when it has no texture of its own — one hue,
/// distinct from the textured ground so a prop reads as standing on the ground
/// rather than as part of it.
///
/// **It is no longer *every* prop.** `mesh.frag` draws
/// `base_colour` only where a part has no atlas or no texcoord, so this is now
/// what a prop falls back to when its material names no texture, or names one
/// whose ATEX would not decode. `load_content` reports how many of each.
const PROP_COLOUR: [f32; 3] = [0.72, 0.66, 0.55];

/// A decimal archive file id: draw that map instead of the pregame; or
/// [`MAP_LIST`]: the map explorer, the viewer on its map list alone.
///
/// **An environment variable and not a command-line flag, deliberately.**
/// `eden_client::args` parses *retail's* command line and retail has no such
/// option; adding one would put an Eden-only word into a grammar whose whole
/// job is to match the client's. This is a developer input to the composition
/// root, which is where the environment is read.
///
/// **There is no default id, and that is not an omission.** Eden holds no map
/// table: the 370 retail maps are FFNA type-`0x03` containers found by
/// enumerating the archive.
const MAP_ENV: &str = "EDEN_MAP";

/// `EDEN_MAP=list`: the map explorer -- the viewer opened on its map list
/// with no map loaded, and nothing else on screen. See [`run_map_explorer`].
const MAP_LIST: &str = "list";

/// What [`MAP_ENV`] asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MapRequest {
    /// `EDEN_MAP=<file id>`: the viewer on that map.
    Map(u32),
    /// `EDEN_MAP=list`: the map explorer.
    List,
}

/// See [`MAP_WINDOW_WIDTH`].
const MAP_WINDOW_HEIGHT: u32 = 768;

/// The ordinary launch: the pregame (`ui_pregame`) -- login and character
/// select on the game frame tree over the chapter's 3D backdrop, offline.
///
/// `EDEN_UI_PREGAME` now only picks the opening screen; the map explorer is
/// `EDEN_MAP=list` ([`run_map_explorer`]).
///
/// None of the paths here touches the network: the pregame
/// reads Eden's container and `EDEN_GAME_DAT` only, and `EDEN_FLOW` alone
/// selects a session flow (`ui_flow`).
fn run_session(launch_character: Option<eden_client::CharacterName>) -> ExitCode {
    // `EDEN_MAP_FILES_SWEEP=1` (with `EDEN_FLOW=live`): the headless sweep.
    if map_files_live::sweep_requested() {
        return map_files_live::run_sweep();
    }
    // The game-layer demo and the pregame screens, in that order.
    if let Some(dir) = std::env::var_os(ui_shot::SHOT_ENV) {
        return ui_shot::run_ui_shot(&ui_shot::shot_dir(&dir));
    }
    if let Some(dir) = std::env::var_os(ui_shot::WORLD_SHOT_ENV) {
        return ui_shot::run_world_ui_shot(&ui_shot::shot_dir(&dir));
    }
    if std::env::var_os(ui_demo::DEMO_ENV).is_some_and(|value| value == "1") {
        return ui_demo::run_ui_demo();
    }
    if let Some(dir) = std::env::var_os(ui_pregame::PREGAME_SHOT_ENV) {
        return ui_pregame::run_ui_pregame_shot(&ui_shot::shot_dir(&dir));
    }
    // A value `requested` does not know opens on login, said out loud.
    if let Some(value) = std::env::var_os(ui_pregame::PREGAME_ENV)
        && ui_pregame::requested(&value).is_none()
    {
        report(&format_args!(
            "{} takes 1, login, charselect or create; the pregame opens on login",
            ui_pregame::PREGAME_ENV
        ));
    }
    ui_pregame::run_ui_pregame(launch_character)
}

/// The runtime the asset chain is bound to, for as long as the window is open.
///
/// **The caller owns it, and that is the correctness requirement.** A load
/// from inside the event loop (a click in the map list) needs the transport a
/// loader holds bound to a runtime that is still alive, so the caller holds
/// the runtime across the window -- every process-global resource belongs
/// to the composition root.
///
/// `None` reports the failure.
fn pregame_runtime() -> Option<tokio::runtime::Runtime> {
    match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .thread_name("eden-net")
        .build()
    {
        Ok(runtime) => Some(runtime),
        Err(error) => {
            report(&format_args!("no runtime: {error}"));
            None
        }
    }
}

/// Reports a rejected command line.
///
/// [`ArgsError`]'s `Display` never contains a user-supplied value — see
/// `eden_client::args`, "Errors never carry a value" — which is what makes it
/// safe to render at all, whether to a terminal or to a log file.
fn report_usage(error: &ArgsError) {
    report(&format_args!("{error}"));
    report(&format_args!(
        "usage: eden-cli [-email <address>] [-password <password>] \
         [-character <name>] [-image]"
    ));
}

/// `tracing`'s timer: the same [`Stamp`] as `report`'s lines.
struct SinceStart;

impl tracing_subscriber::fmt::time::FormatTime for SinceStart {
    fn format_time(&self, w: &mut tracing_subscriber::fmt::format::Writer<'_>) -> std::fmt::Result {
        write!(w, "{Stamp}")
    }
}

// ---------------------------------------------------------------------------
// The map viewer
// ---------------------------------------------------------------------------

/// The map window's initial size.
const MAP_WINDOW_WIDTH: u32 = 1024;

/// The terrain shader's control word: textured, three-layer blend.
///
/// `x` selects textured over flat and `y` selects the blend over layer 0
/// alone. Both on is what a map looks like; the other looks are reachable by
/// changing this one constant, which is why `WindowUi::set_terrain_view` takes
/// it per frame rather than baking it at construction.
const MAP_TERRAIN_OPTIONS: [f32; 4] = [1.0, 1.0, 0.0, 0.0];

/// `EDEN_GAME_PKT=<capture>`: replay that capture into the map viewer.
///
/// **The pair `eden_link::transcript`'s own capture tests already use**, not a
/// third name for the same artefact. `EDEN_GAME_PKT_REQUIRED` turns a missing
/// capture into a refusal rather than a fall-through.
const PKT_ENV: &str = "EDEN_GAME_PKT";

/// See [`PKT_ENV`].
const PKT_REQUIRED_ENV: &str = "EDEN_GAME_PKT_REQUIRED";

/// `EDEN_GAME_PKT_BUILD=<build id>`: the client build a capture with no
/// `# GW client version` header line was recorded on, replayed through
/// `eden_link::transcript::replay_log_as`. A capture that states a build
/// replays as stated; one that states a different build is refused there.
const PKT_BUILD_ENV: &str = "EDEN_GAME_PKT_BUILD";

/// [`PKT_BUILD_ENV`]'s value: `Ok(None)` unset, `Ok(Some(id))` a decimal
/// build id, `Err` anything else (refused, never guessed).
fn pkt_build(value: Option<&std::ffi::OsStr>) -> Result<Option<u32>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    value
        .to_str()
        .and_then(|text| text.trim().parse::<u32>().ok())
        .map(Some)
        .ok_or_else(|| format!("{PKT_BUILD_ENV} is not a decimal build id"))
}

/// What [`MAP_ENV`] asks for, or `None`.
///
/// A value that is neither a decimal `u32` nor [`MAP_LIST`] is **reported**,
/// not silently ignored: a typo'd id quietly opening the pregame instead is the
/// shape of a green result from a command that ran nothing.
fn map_request() -> Option<MapRequest> {
    let raw = std::env::var_os(MAP_ENV)?;
    let text = raw.to_str().map(str::trim);
    if text.is_some_and(|text| text.eq_ignore_ascii_case(MAP_LIST)) {
        return Some(MapRequest::List);
    }
    let parsed = text.and_then(|text| text.parse::<u32>().ok());
    if parsed.is_none() {
        report(&format_args!(
            "{MAP_ENV} must be a decimal Gw.dat file id or {MAP_LIST}; the value set \
             is neither, and this run will open the pregame instead"
        ));
    }
    parsed.map(MapRequest::Map)
}

/// `EDEN_MAP=list`: the map explorer -- the viewer opened on its map list with
/// no map loaded; a click loads that map, and so does a file id typed in the
/// list's go-to box. Given an archive newer than the list's table, the list
/// also finds the maps the table lacks (`explorer::sweep`).
///
/// **Only the list and the picked map**: no pregame, no game
/// layer (the viewer opens none outside a session's shell),
/// and the list cannot be closed; the triage button
/// stays (`map_view::MapView::set_explorer`). The runtime is owned here for
/// [`run_map`]'s reasons. A shot needs a map id, so one asked for here is
/// refused rather than ignored.
fn run_map_explorer() -> ExitCode {
    if std::env::var_os(map_shot::SHOT_ENV).is_some()
        || std::env::var_os(ingame_shot::SHOT_ENV).is_some()
    {
        report(&format_args!(
            "{MAP_ENV}={MAP_LIST} opens a window; a shot needs {MAP_ENV}=<file id>"
        ));
        return ExitCode::from(EXIT_USAGE);
    }
    report(&format_args!(
        "{MAP_ENV}={MAP_LIST}: the map explorer. Pick a map from the list, or \
         type its file id in \"go to id\" (decimal, or hex after 0x); \
         RIGHT-drag to look, middle-drag to orbit, LEFT-drag to pan, wheel to \
         dolly forward, WASD to move, Space and Ctrl for up and down, Shift to \
         move faster"
    ));
    let Some(runtime) = pregame_runtime() else {
        return ExitCode::from(EXIT_FAILED);
    };
    let entered = runtime.enter();
    let outcome = load_and_show_map(None);
    drop(entered);
    drop(runtime);
    outcome
}

/// [`run_map_explorer`]'s window for the launcher, built inside
/// the launcher's loop rather than run: the same loaders and the same viewer
/// on its list ([`map_view::map_window_parts`]), its runtime held by the
/// handler and entered around each of its calls (`launcher::Entered`).
///
/// # Errors
///
/// No runtime, or a loader that would not open (each reported as today).
fn explorer_game() -> Result<eden_platform::GameStart, String> {
    let runtime =
        pregame_runtime().ok_or("Eden could not start its loading threads; see the log")?;
    let entered = runtime.enter();
    let (Some(loader), Some(surfaces), Some(foliage_chain)) = (
        map_loader(),
        surface_loader(),
        foliage_loader(crate::ui_flow::live::live_permit),
    ) else {
        return Err("The maps would not open from the game data (Gw.dat); see the log".into());
    };
    let (config, ctx, handler) =
        map_view::map_window_parts(loader, surfaces, foliage_chain, None, None);
    drop(entered);
    report(&format_args!(
        "the map explorer: pick a map from the list, or type its file id in \"go to id\""
    ));
    Ok(eden_platform::GameStart {
        config,
        egui_ctx: ctx,
        handler: Box::new(launcher::Entered::new(Some(runtime), handler)),
    })
}

/// `EDEN_MAP=<file id>`: open the map viewer on that map.
///
/// The runtime, the asset chain and the window are owned here
/// ([`pregame_runtime`]'s docs), and the guard is dropped before the runtime
/// it borrows.
fn run_map(file_id: u32) -> ExitCode {
    report(&format_args!(
        "{MAP_ENV}={file_id}: the map viewer. Terrain, textured from the map's own \
         tile array, its authored props, its sky, and its water where it has any -- \
         an interior has neither and that is not a failure. Foliage is generated \
         and drawn at mip 1 and above -- the trees and bushes -- but not the \
         mip-0 grass, which is a different renderer. The clouds still stand \
         still. RIGHT-drag to look, middle-drag to orbit, LEFT-drag \
         to pan, wheel to dolly forward, WASD to move, Space and Ctrl for up \
         and down, Shift to move faster"
    ));

    let Some(runtime) = pregame_runtime() else {
        return ExitCode::from(EXIT_FAILED);
    };
    let entered = runtime.enter();
    let outcome = load_and_show_map(Some(file_id));
    // `runtime` must outlive the window: both loaders are held for the life of
    // the viewer and `MapLoader`'s own rule is that it must not outlive the
    // runtime it was built in.
    drop(entered);
    drop(runtime);
    outcome
}

/// `EDEN_GAME_PKT=<capture>`: replay a recorded capture and show what it loaded.
///
/// **The whole viewer is the map viewer.** The capture supplies a map file id
/// and a spawn point per instance and nothing else is invented: the loader,
/// the terrain, the props and the camera are the ones `run_map` already uses.
/// The runtime is owned here for [`run_map`]'s reasons, in the same order.
fn run_replay(path: &std::path::Path) -> ExitCode {
    report(&format_args!(
        "{PKT_ENV}: replaying a recorded capture. Every map shown and every opening \
         camera comes from the capture's own 405 LoadMap records; NO AGENT IS DRAWN, \
         because none is drawable yet"
    ));
    let capture = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            report(&format_args!(
                "{PKT_ENV} names a capture that will not open: {error}"
            ));
            return ExitCode::from(EXIT_FAILED);
        }
    };
    let build = match pkt_build(std::env::var_os(PKT_BUILD_ENV).as_deref()) {
        Ok(build) => build,
        Err(refusal) => {
            report(&format_args!("{refusal}"));
            return ExitCode::from(EXIT_FAILED);
        }
    };
    let replayed = match build {
        Some(build_id) => eden_link::transcript::replay_log_as(&capture, build_id),
        None => eden_link::transcript::replay_log(&capture),
    };
    let replayed = match replayed {
        Ok(replayed) => replayed,
        Err(error) => {
            report(&format_args!("the capture would not replay: {error}"));
            report_causes(&error);
            return ExitCode::from(EXIT_FAILED);
        }
    };
    let legs = replay::Capture::from_replay(&replayed);
    report(&format_args!("{}", legs.caption()));
    for (index, label) in legs.rows() {
        report(&format_args!("  [{index}] {label}"));
    }
    let Some(opening) = legs.opening() else {
        // Not an error in `eden-link` -- a capture with nothing to load is an
        // ordinary input -- but there is no window to open on it.
        report(&format_args!(
            "the capture holds no 405 LoadMap, so there is no map to open"
        ));
        return ExitCode::from(EXIT_FAILED);
    };

    let Some(runtime) = pregame_runtime() else {
        return ExitCode::from(EXIT_FAILED);
    };
    let entered = runtime.enter();
    let outcome = load_and_show_replay(legs, opening);
    drop(entered);
    drop(runtime);
    outcome
}

/// The body of [`run_replay`], inside the runtime.
///
/// The first leg is loaded before the window opens, exactly as a named
/// `EDEN_MAP` is; the second is one click away in the leg strip.
fn load_and_show_replay(mut legs: replay::Capture, opening: replay::Leg) -> ExitCode {
    let (Some(loader), Some(surfaces), Some(foliage_chain)) = (
        map_loader(),
        surface_loader(),
        foliage_loader(crate::ui_flow::live::live_permit),
    ) else {
        return ExitCode::from(EXIT_FAILED);
    };
    skill_feed::warm_exe_table();
    let Some(content) = load_map_content(
        opening.file_id,
        &loader,
        &surfaces,
        &foliage_chain,
        Some(opening.spawn),
    ) else {
        return ExitCode::from(EXIT_FAILED);
    };
    legs.mark_shown(0);
    match map_window(loader, surfaces, foliage_chain, Some(content), Some(legs)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&format_args!("the map window cannot start: {error}"));
            report_causes(&error);
            ExitCode::from(EXIT_FAILED)
        }
    }
}

/// `EDEN_MAP` + `EDEN_SHOT`: render one frame of the map to a PNG and exit.
///
/// The runtime is owned here for [`run_map`]'s reasons. See `map_shot`'s
/// module docs for the camera and size variables.
fn run_shot(file_id: u32, path: &std::path::Path) -> ExitCode {
    report(&format_args!(
        "{MAP_ENV}={file_id} {}={}: one frame, no window",
        map_shot::SHOT_ENV,
        path.display()
    ));
    let Some(runtime) = pregame_runtime() else {
        return ExitCode::from(EXIT_FAILED);
    };
    let entered = runtime.enter();
    let outcome =
        match ShotRequest::from_env().and_then(|request| shoot_map(file_id, path, &request)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(message) => {
                report(&format_args!("{message}"));
                ExitCode::from(EXIT_FAILED)
            }
        };
    drop(entered);
    drop(runtime);
    outcome
}

/// The body of [`run_map`], inside the runtime.
fn load_and_show_map(file_id: Option<u32>) -> ExitCode {
    let (Some(loader), Some(surfaces), Some(foliage_chain)) = (
        map_loader(),
        surface_loader(),
        foliage_loader(crate::ui_flow::live::live_permit),
    ) else {
        return ExitCode::from(EXIT_FAILED);
    };
    // **A map named on the command line is loaded before the window opens; a
    // viewer opened without one starts on the list.** A failed *named* load is
    // still fatal -- somebody asked for that map by id and got nothing -- but a
    // viewer with no map named has nothing to fail at yet.
    skill_feed::warm_exe_table();
    let content = match file_id {
        Some(id) => match load_map_content(id, &loader, &surfaces, &foliage_chain, None) {
            Some(content) => Some(content),
            None => return ExitCode::from(EXIT_FAILED),
        },
        None => None,
    };
    match map_window(loader, surfaces, foliage_chain, content, None) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&format_args!("the map window cannot start: {error}"));
            report_causes(&error);
            ExitCode::from(EXIT_FAILED)
        }
    }
}

/// Android: the variables `android_main` set (its defaults and `eden-env.txt`):
/// settings, not developer switches, so the launcher runs.
#[cfg(target_os = "android")]
static ANDROID_SET: std::sync::OnceLock<Vec<std::ffi::OsString>> = std::sync::OnceLock::new();

/// Android: the shared folder when the system does not report it.
#[cfg(target_os = "android")]
const ANDROID_SHARED_FALLBACK: &str = "/storage/emulated/0/Android/data/dev.eden/files";
/// Android: the app's private files folder when the system does not report it.
#[cfg(target_os = "android")]
const ANDROID_PRIVATE_FALLBACK: &str = "/data/data/dev.eden/files";

/// Android: the profile root Eden resolves under `home` (the platform default:
/// `HOME` is all `android_main` sets).
#[cfg(target_os = "android")]
fn android_profile_root(home: &std::path::Path) -> Option<std::path::PathBuf> {
    let home = home.to_str()?.to_owned();
    eden_client::setup::profile::resolve_profile(None, std::path::Path::new("/"), |name| {
        (name == "HOME").then(|| home.clone())
    })
    .ok()
    .map(|p| p.root().to_path_buf())
}

fn android_platform_variable(name: &std::ffi::OsStr) -> bool {
    #[cfg(target_os = "android")]
    return ANDROID_SET
        .get()
        .is_some_and(|set| set.iter().any(|n| n == name));
    #[cfg(not(target_os = "android"))]
    {
        let _ = name;
        false
    }
}

/// Android entry: `NativeActivity` loads `libeden_android.so`, whose exported
/// `android_main` calls this. stdout/stderr already reach logcat (tag
/// `RustStdoutStderr`), and eden's own subscriber owns the `log` facade, so no
/// Android logger is installed here.
#[cfg(target_os = "android")]
pub fn android_main(app: eden_platform::AndroidApp) {
    version::hand_over();
    // The shared (external) files dir: adb- and USB-reachable without
    // permissions, and readable by other apps on Android 9 and 10. Only what
    // the user puts there by hand is read from it (`Gw.dat`, `eden-env.txt`);
    // the captures folder and a downloaded container stay there
    // (`android_files`). NativeActivity may not report it.
    let shared = app
        .external_data_path()
        .unwrap_or_else(|| std::path::PathBuf::from(ANDROID_SHARED_FALLBACK));
    // The app's private files dir: the profile (settings, lists, logs, the
    // system GUID) and the stdout copy.
    let files = app
        .internal_data_path()
        .unwrap_or_else(|| std::path::PathBuf::from(ANDROID_PRIVATE_FALLBACK));
    let made = (
        std::fs::create_dir_all(&shared),
        std::fs::create_dir_all(&files),
    );
    // What an earlier version kept in the shared folder moves over, once.
    let moved = match (android_profile_root(&shared), android_profile_root(&files)) {
        (Some(from), Some(to)) => {
            let mut lines = android_files::move_private((&from, &to), (&shared, &files));
            // Before this run's own logs are opened.
            lines.extend(android_files::remove_old_logs(&files, &to));
            lines
        }
        _ => vec!["no profile root; nothing moved".to_owned()],
    };
    // stdout and stderr into `files/eden-stdout.txt` (appended): logcat's
    // buffer drops them, and `report` writes only there.
    // Kept under 8 MB: the previous one becomes `eden-stdout.old.txt`.
    let stdout_file = files.join("eden-stdout.txt");
    if std::fs::metadata(&stdout_file).is_ok_and(|m| m.len() > 8 << 20) {
        let _ = std::fs::rename(&stdout_file, files.join("eden-stdout.old.txt"));
    }
    if let Ok(out) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&stdout_file)
    {
        use std::os::fd::AsRawFd as _;
        // SAFETY: dup2 onto the process's own stdout/stderr descriptors.
        unsafe {
            libc::dup2(out.as_raw_fd(), 1);
            libc::dup2(out.as_raw_fd(), 2);
        }
        println!("==== android_main start, pid {}", std::process::id());
    }
    println!(
        "android_main: files dir {}, shared dir {} ({made:?}), Gw.dat present: {}",
        files.display(),
        shared.display(),
        shared.join("Gw.dat").is_file()
    );
    for line in moved {
        println!("android_main: {line}");
    }
    // The shared `eden-env.txt`: `NAME=VALUE` lines (`#` comments) set first,
    // so they win over every default below.
    let overrides = std::fs::read_to_string(shared.join("eden-env.txt")).unwrap_or_default();
    for line in overrides
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
    {
        if let Some((name, value)) = line.split_once('=') {
            println!("android_main: eden-env.txt sets {}", name.trim());
            // SAFETY: before `main`, on the only thread eden has started.
            unsafe { std::env::set_var(name.trim(), value.trim()) };
        }
    }
    // SAFETY: before `main`, on the only thread eden has started.
    unsafe {
        // The live login's `CtoA 1` names (Windows' USERNAME/COMPUTERNAME);
        // Android has neither.
        for (name, value) in [("USERNAME", "user"), ("COMPUTERNAME", "ANDROID")] {
            if std::env::var_os(name).is_none() {
                std::env::set_var(name, value);
            }
        }
        std::env::set_var("HOME", &files);
        std::env::set_var("RUST_BACKTRACE", "1");
        // The phone's graphics defaults are the mobile tier's
        // (`eden_client::options::HwTier::Mobile`, `options::export_env`).
    }
    let set: Vec<std::ffi::OsString> = std::env::vars_os()
        .map(|(name, _)| name)
        .filter(|name| launcher::bypass::is_eden_variable(name))
        .collect();
    println!(
        "android_main: launcher runs; {} EDEN_* settings are not switches",
        set.len()
    );
    let _ = ANDROID_SET.set(set);
    // No dimming mid-session, no status bar. (`activity_as_ptr` is the Java
    // activity's JNI reference, not an `ANativeActivity*`.)
    {
        use eden_platform::WindowManagerFlags as F;
        app.set_window_flags(F::KEEP_SCREEN_ON | F::FULLSCREEN, F::empty());
    }
    run_env::set_android_dirs(shared, files);
    eden_platform::set_android_app(app);
    let code = main();
    println!("android_main: main returned {code:?}; ending the process");
    // Close the activity the orderly way (no crash, no relaunch), then end
    // the process: a cached process would run `main` again over globals
    // (the subscriber, the profile) the first run already set.
    eden_platform::finish_android_activity();
    std::thread::sleep(std::time::Duration::from_millis(300));
    std::process::exit(i32::from(code != ExitCode::SUCCESS));
}

#[cfg(test)]
mod tests {
    /// `EDEN_GAME_PKT_BUILD`: unset is no build, a decimal is that build, and
    /// anything else is refused rather than guessed.
    #[test]
    fn the_capture_build_variable_is_a_decimal_or_refused() {
        use std::ffi::OsStr;
        assert_eq!(super::pkt_build(None), Ok(None));
        assert_eq!(
            super::pkt_build(Some(OsStr::new("12345"))),
            Ok(Some(12_345))
        );
        assert_eq!(
            super::pkt_build(Some(OsStr::new(" 23456 "))),
            Ok(Some(23_456))
        );
        for bad in ["", "0x3039", "12345a", "-1"] {
            assert!(super::pkt_build(Some(OsStr::new(bad))).is_err(), "{bad:?}");
        }
    }

    /// The X11 picture decodes to its full size and is not blank.
    /// Catches a picture in a form the reader refuses.
    #[test]
    fn the_window_picture_decodes() {
        let (rgba, size) = super::window_icon().expect("decodes");
        assert_eq!((size, rgba.len()), ([128, 128], 128 * 128 * 4));
        assert!(rgba.as_chunks::<4>().0.iter().any(|texel| texel[3] == 0xff));
    }

    /// `-image` asks for the live permit before anything else, and a test
    /// process (it never says it is the client) is refused for exactly that, so
    /// `run_image` returns before a runtime, the container or a lookup exists.
    #[test]
    fn image_outside_eden_cli_is_refused_before_any_dial() {
        use eden_link::net::{DialRefusal, NetworkError};
        assert!(matches!(
            super::image_permit(),
            Err(NetworkError::DialRefused {
                reason: DialRefusal::NotTheClient
            })
        ));
    }
}
