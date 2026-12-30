//! The shell's decisions, headless: what each session update means for what
//! has the window. The window glue (building `UiDemo` / `MapView` on a
//! surface) needs a window and is checked by eye.

use std::sync::Arc;
use std::time::{Duration, Instant};

use eden_client::PregameCharacters;
use eden_client::session::flow::{FlowFailure, FlowStage, FlowUpdate, MapEntry};
use eden_core::Password;
use eden_platform::CloseDecision;
use eden_ui::game::screens::PregameModel;

use super::{Act, Place, ShellCore};
use crate::ui_flow::{FlowCommand, FlowHost, FlowMode, MOCK_PASSWORD, SessionUpdate};

const ENTRY: MapEntry = MapEntry {
    map_file_id: 214_476,
    spawn: [1.0, 2.0],
    plane: 0,
};

fn stage(stage: FlowStage) -> SessionUpdate {
    SessionUpdate::Flow(FlowUpdate::Stage(stage))
}

/// The screens' loading screen gets the map load's reading while the map
/// loads, once per change; the join is kept for the fade
/// the world shows (`world_ui`).
#[test]
fn the_screens_get_the_map_load_reading_once_per_change() {
    let reading = |update: Option<SessionUpdate>| match update {
        Some(SessionUpdate::LoadProgress(fraction)) => Some(fraction),
        _ => None,
    };
    let join = eden_client::session::flow::GameJoin {
        map_id: 449,
        mission_map: None,
        server: None,
        territory: None,
        prebuilt: false,
    };
    let mut core = ShellCore::new();
    assert_eq!(reading(core.load_progress(0.5)), None, "no world loading");
    core.follow(&SessionUpdate::Flow(FlowUpdate::GameJoin(join)));
    assert_eq!(core.join.map(|j| j.map_id), Some(449));
    core.follow(&stage(FlowStage::InWorld(ENTRY)));
    assert_eq!(reading(core.load_progress(0.5)), Some(0.5));
    assert_eq!(reading(core.load_progress(0.5)), None, "unchanged");
    assert_eq!(reading(core.load_progress(0.75)), Some(0.75));
    core.world_loaded(true);
    assert_eq!(reading(core.load_progress(1.0)), None, "the world is up");
}

fn roster() -> SessionUpdate {
    SessionUpdate::Roster(Arc::new(PregameCharacters::from_login(0, 0, Vec::new())))
}

/// Play → the map loads with the screens up → the viewer → "Character
/// Select" → the screens rebuilt on the session's roster at its stage.
#[test]
fn the_world_comes_and_goes_and_the_screens_come_back_where_the_session_is() {
    let mut core = ShellCore::new();
    assert_eq!(core.follow(&roster()), None);
    assert_eq!(core.follow(&stage(FlowStage::CharSelect)), None);
    assert_eq!(core.follow(&stage(FlowStage::Joining)), None);
    assert_eq!(
        core.follow(&stage(FlowStage::InWorld(ENTRY))),
        Some(Act::LoadWorld(ENTRY))
    );
    assert!(core.screens_hosted(), "the loading screen is the screens'");
    assert_eq!(core.world_loaded(true), Some(Act::ShowWorld));
    assert_eq!(core.place, Place::World(ENTRY));
    assert!(!core.screens_hosted());

    assert_eq!(core.follow(&stage(FlowStage::LeavingWorld)), None);
    assert_eq!(
        core.follow(&stage(FlowStage::CharSelect)),
        Some(Act::ShowScreens)
    );
    let resume = core.resume();
    assert_eq!(resume.stage, FlowStage::CharSelect);
    assert!(resume.roster.is_some(), "the roster the server sent");
    assert!(core.screens_hosted());

    // An ordinary Play again.
    assert_eq!(
        core.follow(&stage(FlowStage::InWorld(ENTRY))),
        Some(Act::LoadWorld(ENTRY))
    );
}

/// A session that ends under the world brings the screens back at the login
/// screen, the failure with them.
#[test]
fn a_failure_in_the_world_brings_the_screens_back_at_login() {
    let mut core = ShellCore::new();
    core.follow(&stage(FlowStage::InWorld(ENTRY)));
    core.world_loaded(true);
    let failed = FlowStage::Login {
        failure: Some(FlowFailure::GameDisconnected),
    };
    assert_eq!(core.follow(&stage(failed)), Some(Act::ShowScreens));
    assert_eq!(core.resume().stage, failed);
}

/// A map that will not load never takes the window; the screens, still up,
/// follow the flow back to character select themselves (no rebuild).
#[test]
fn a_map_that_will_not_load_leaves_the_screens_up() {
    let mut core = ShellCore::new();
    core.follow(&stage(FlowStage::InWorld(ENTRY)));
    assert_eq!(core.world_loaded(false), None);
    assert_eq!(core.follow(&stage(FlowStage::LeavingWorld)), None);
    // No rebuild: only the (already gone) load is let go.
    assert_eq!(
        core.follow(&stage(FlowStage::CharSelect)),
        Some(Act::DropLoad)
    );
    assert_eq!(core.place, Place::Pregame);
}

/// "Character Select" sends `LeaveWorld` once per world shown, and never
/// outside one.
#[test]
fn character_select_leaves_each_world_once() {
    let mut core = ShellCore::new();
    assert!(!core.leave_world(), "no world yet");
    core.follow(&stage(FlowStage::InWorld(ENTRY)));
    assert!(!core.leave_world(), "still loading: the screens are up");
    core.world_loaded(true);
    assert!(core.leave_world());
    assert!(!core.leave_world(), "sent already");
    core.follow(&stage(FlowStage::CharSelect));
    assert!(!core.leave_world(), "left");
    core.follow(&stage(FlowStage::InWorld(ENTRY)));
    core.world_loaded(true);
    assert!(core.leave_world(), "the next world's own");
}

/// The session's maps draw the world the flow's worker builds, not the viewer's
/// synthetic set.
#[test]
fn the_sessions_maps_draw_the_flows_world() {
    let host = FlowHost::start(
        FlowMode::Mock {
            otp: false,
            accounts: 1,
        },
        &PregameModel::demo().roster,
        ENTRY,
    )
    .expect("the mock flow starts");
    let world = host.world();
    let shell = super::Shell::new(
        egui::Context::default(),
        crate::ui_pregame::shell_spec(),
        host,
    );
    assert!(matches!(
        shell.world_agents(),
        crate::map_load::content::MapAgentsFrom::Session(w) if w.shares(&world)
    ));
}

/// The shell's own start, up to the window: a fresh Context, the session
/// started, the first host prepared, then a second host after the context ran
/// (a switch). The window half (`surface_ready` on a live surface) is the
/// window check's.
#[test]
fn the_shell_starts_on_a_fresh_context_and_switches_without_panicking() {
    let ctx = egui::Context::default();
    let host = FlowHost::start(
        FlowMode::Mock {
            otp: false,
            accounts: 1,
        },
        &PregameModel::demo().roster,
        ENTRY,
    )
    .expect("the mock flow starts");
    let mut shell = super::Shell::new(ctx.clone(), crate::ui_pregame::shell_spec(), host);
    shell.prepare_host();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.label("Eden");
    });
    out.textures_delta.clear();
    shell.prepare_host();
    let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
        ui.label("Eden");
    });
    let resent = out.textures_delta.set.iter().any(|(id, deltas)| {
        *id == egui::TextureId::default() && deltas.iter().any(|d| d.pos.is_none())
    });
    out.textures_delta.clear();
    assert!(resent, "the switch's host gets the atlas");
}

/// A redirect (`StoC 421`: `Joining`, then the next instance's `InWorld`)
/// keeps the world hosted: the viewer switches maps in place, the screens
/// never come back, and the close still exits. Before the first map is up,
/// the next map replaces its load.
#[test]
fn a_redirect_keeps_the_world_and_switches_its_map() {
    const NEXT: MapEntry = MapEntry {
        map_file_id: 292_251,
        spawn: [0.5, -6157.0],
        plane: 2,
    };
    let mut core = ShellCore::new();
    assert_eq!(
        core.follow(&stage(FlowStage::InWorld(ENTRY))),
        Some(Act::LoadWorld(ENTRY))
    );
    // Redirected while the first map loads: the next map's load replaces it.
    assert_eq!(core.follow(&stage(FlowStage::Joining)), None);
    assert_eq!(
        core.follow(&stage(FlowStage::InWorld(NEXT))),
        Some(Act::LoadWorld(NEXT))
    );
    assert_eq!(core.place, Place::LoadingWorld(NEXT));
    assert_eq!(core.world_loaded(true), Some(Act::ShowWorld));
    assert!(core.leave_world(), "Character Select once");

    // In the world: Joining keeps it; the next InWorld switches in place.
    assert_eq!(core.follow(&stage(FlowStage::Joining)), None);
    assert!(!core.screens_hosted(), "the world stays during the join");
    assert_eq!(
        core.follow(&stage(FlowStage::InWorld(ENTRY))),
        Some(Act::SwitchMap(ENTRY))
    );
    assert_eq!(core.place, Place::World(ENTRY));
    assert!(!core.screens_hosted());
    assert_eq!(core.world_close(), Some(CloseDecision::Exit));
    assert!(core.leave_world(), "a new world: Character Select again");
}

/// The window's close in the world exits at once (retail's Alt+F4); elsewhere
/// the screens decide.
#[test]
fn the_window_close_in_the_world_exits() {
    let mut core = ShellCore::new();
    assert_eq!(core.world_close(), None, "the screens' own");
    core.follow(&stage(FlowStage::InWorld(ENTRY)));
    assert_eq!(core.world_close(), None, "loading: the screens are up");
    core.world_loaded(true);
    assert_eq!(core.world_close(), Some(CloseDecision::Exit));
    core.follow(&stage(FlowStage::CharSelect));
    assert_eq!(core.world_close(), None, "back at the screens");
}

/// The window's close in the world exits (retail's Alt+F4); on the way out
/// the flow says Log Out's goodbye without the 4 s leave wait, and the
/// worker has ended before the exit goes on.
#[test]
fn the_exit_from_the_world_says_the_goodbye_first() {
    let host = FlowHost::start(
        FlowMode::Mock {
            otp: false,
            accounts: 1,
        },
        &PregameModel::demo().roster,
        ENTRY,
    )
    .expect("the mock flow starts");
    host.send(FlowCommand::SignIn(
        eden_client::session::flow::LoginName::new("someone@example.invalid".to_owned()),
        Password::new(MOCK_PASSWORD.to_owned()),
    ));
    let deadline = Instant::now() + Duration::from_secs(4);
    let mut stage = FlowStage::Login { failure: None };
    let mut played = false;
    while !matches!(stage, FlowStage::InWorld(_)) && Instant::now() < deadline {
        for update in host.drain() {
            if let FlowUpdate::Stage(now) = update {
                stage = now;
            }
        }
        if stage == FlowStage::CharSelect && !played {
            host.send(FlowCommand::Play(0));
            played = true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(stage, FlowStage::InWorld(ENTRY));

    let began = Instant::now();
    assert!(host.goodbye(), "the worker ended in time");
    assert!(
        began.elapsed() < Duration::from_secs(1),
        "no leave wait: {:?}",
        began.elapsed()
    );
    let last = host
        .drain()
        .into_iter()
        .filter_map(|update| match update {
            FlowUpdate::Stage(stage) => Some(stage),
            _ => None,
        })
        .next_back();
    assert_eq!(last, Some(FlowStage::Login { failure: None }), "signed out");
    // A second goodbye (the host's drop) finds the worker gone.
    assert!(host.goodbye());
}

/// The decisions over the real offline flow, driven as the shell drives it:
/// sign in, Play, the map "loads", Character Select, Play again.
#[test]
fn the_offline_flow_runs_through_the_shell_core() {
    let host = FlowHost::start(
        FlowMode::Mock {
            otp: false,
            accounts: 1,
        },
        &PregameModel::demo().roster,
        ENTRY,
    )
    .expect("the mock flow starts");
    let mut core = ShellCore::new();
    let until = |core: &mut ShellCore, want: fn(&Act) -> bool| -> Option<Act> {
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            for update in host.drain() {
                if let Some(act) = core.follow(&SessionUpdate::from_flow(update))
                    && want(&act)
                {
                    return Some(act);
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        None
    };

    host.send(FlowCommand::SignIn(
        eden_client::session::flow::LoginName::new("someone@example.invalid".to_owned()),
        Password::new(MOCK_PASSWORD.to_owned()),
    ));
    host.send(FlowCommand::Play(0));
    // Play is refused until character select; ask again once there.
    let deadline = Instant::now() + Duration::from_secs(4);
    while core.stage != FlowStage::CharSelect && Instant::now() < deadline {
        for update in host.drain() {
            core.follow(&SessionUpdate::from_flow(update));
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(core.stage, FlowStage::CharSelect);
    host.send(FlowCommand::Play(0));
    assert_eq!(
        until(&mut core, |act| matches!(act, Act::LoadWorld(_))),
        Some(Act::LoadWorld(ENTRY))
    );
    assert_eq!(core.world_loaded(true), Some(Act::ShowWorld));

    host.send(FlowCommand::LeaveWorld);
    assert_eq!(
        until(&mut core, |act| *act == Act::ShowScreens),
        Some(Act::ShowScreens)
    );
    assert_eq!(core.resume().stage, FlowStage::CharSelect);
    assert_eq!(
        core.resume().roster.map(|r| r.characters().len()),
        Some(PregameModel::demo().roster.characters().len()),
        "the server's roster, kept across the world"
    );

    host.send(FlowCommand::Play(1));
    assert!(until(&mut core, |act| matches!(act, Act::LoadWorld(_))).is_some());
}

/// The Reroll window's click becomes the shell's request only for
/// another card of the listed roster; the next world takes its plan only
/// once the screens played it, and only once.
///
/// Fails when `take_played_reroll` ignores `played` (an unplayed request's plan
/// armed in a world).
#[test]
fn a_reroll_reaches_only_the_world_its_character_plays() {
    use std::cell::RefCell;
    use std::rc::Rc;

    use eden_client::qol::reroll::{Origin, Plan};

    use crate::ui_flow::{PlayedCard, RerollRequest, RerollSlot, take_played_reroll};

    let roster = Arc::clone(&PregameModel::demo().roster);
    let played = PlayedCard {
        roster: Arc::clone(&roster),
        index: 1,
    };
    let plan = Plan {
        back: Some(Origin {
            mission: 449,
            region: 2,
            language: 3,
            district: 1,
        }),
        leader: None,
        // The build to load crosses with the plan.
        load: Some(eden_client::qol::reroll::PendingLoad {
            build: eden_client::qol::builds::Build {
                code: "OAhjQoGYIP3hhWVVaO5EBzzlBA".to_owned(),
                ..eden_client::qol::builds::Build::default()
            },
            at: std::time::Instant::now(),
        }),
        revert: None,
        failed: None,
    };
    assert!(
        RerollRequest::new(None, 2, plan.clone()).is_none(),
        "no list"
    );
    assert!(
        RerollRequest::new(Some(&played), 1, plan.clone()).is_none(),
        "the playing card"
    );
    let beyond = roster.characters().len();
    assert!(RerollRequest::new(Some(&played), beyond, plan.clone()).is_none());
    let request = RerollRequest::new(Some(&played), 2, plan.clone()).expect("another card");
    assert_eq!((request.to.index, request.played), (2, false));

    let slot: RerollSlot = Rc::new(RefCell::new(None));
    assert_eq!(take_played_reroll(&slot), None, "no reroll");
    slot.replace(Some(request));
    assert_eq!(take_played_reroll(&slot), None, "not played yet");
    assert!(slot.borrow().is_some(), "kept for the screens");
    if let Some(r) = slot.borrow_mut().as_mut() {
        r.played = true;
    }
    assert_eq!(take_played_reroll(&slot), Some(plan));
    assert_eq!(take_played_reroll(&slot), None, "once");
}

/// The session leaving the world while its map loads, to character select or
/// to the login screen, lets the load go, so it is told to stop (its late
/// failure would otherwise send a stray leave), and a load that finishes
/// afterwards is dropped. **Fails if** the shell keeps the load running or
/// takes its world.
#[test]
fn leaving_during_the_load_drops_it() {
    let left = [
        FlowStage::CharSelect,
        FlowStage::Login {
            failure: Some(FlowFailure::GameDisconnected),
        },
    ];
    for to in left {
        let label = format!("{to:?}");
        let mut core = ShellCore::new();
        core.follow(&stage(FlowStage::InWorld(ENTRY)));
        assert_eq!(core.follow(&stage(to)), Some(Act::DropLoad), "{label}");
        assert_eq!(core.place, Place::Pregame, "{label}");
        assert_eq!(core.world_loaded(true), None, "{label}");
        assert_eq!(core.place, Place::Pregame, "{label}");
    }
}

/// The Android session service runs only for a live session: not on the
/// login screen, the code prompt or the account chooser; yes from the login
/// link on, at character select and in the world; no again after a failure.
#[test]
fn a_session_is_live_from_the_login_link_to_the_world() {
    let mut core = ShellCore::new();
    assert!(!core.session_live(), "the login screen");
    let _ = core.follow(&stage(FlowStage::Connecting));
    assert!(core.session_live(), "the login link");
    let _ = core.follow(&stage(FlowStage::CharSelect));
    assert!(core.session_live(), "character select");
    let _ = core.follow(&stage(FlowStage::InWorld(ENTRY)));
    assert!(core.session_live(), "in the world");
    let _ = core.follow(&stage(FlowStage::Login {
        failure: Some(FlowFailure::GameDisconnected),
    }));
    assert!(!core.session_live(), "back at the login screen");
}

/// A second login starts with an empty friend table and nothing of the first
/// one waiting, and keeps the friends its own link sends before the account is
/// known; a map change keeps the table. **Fails if** the login clears nothing,
/// clears once the account is known, or a map change clears.
#[test]
fn a_second_login_has_none_of_the_firsts_friends() {
    use eden_client::friends::FriendEvent;
    use eden_client::session::flow::AccountId;
    let friend = |id: u8| {
        SessionUpdate::Flow(FlowUpdate::Friends(vec![FriendEvent::Data {
            state: 1,
            guid: [id; 16],
            friend_name: vec![u16::from(id)],
        }]))
    };
    let account = |id: u8| SessionUpdate::Flow(FlowUpdate::Account(AccountId([id; 16])));
    let guids = |core: &ShellCore| {
        core.friends
            .entries()
            .map(|f| f.guid[0])
            .collect::<Vec<_>>()
    };
    let mut core = ShellCore::new();
    core.follow(&stage(FlowStage::Connecting));
    core.follow(&friend(1));
    core.follow(&account(1));
    core.follow(&friend(2));
    core.follow(&stage(FlowStage::CharSelect));
    core.follow(&stage(FlowStage::InWorld(ENTRY)));
    core.world_loaded(true);
    core.follow(&stage(FlowStage::Joining));
    core.follow(&stage(FlowStage::InWorld(ENTRY)));
    assert_eq!(guids(&core), [1, 2], "a map change keeps the table");
    core.char_prefs = Some((String::new(), super::PrefsBlob(Vec::new())));
    core.whispers
        .push(eden_client::friends::whisper::IncomingWhisper {
            sender: vec![1],
            text: vec![1],
        });
    core.account_prefs = Some(super::AccountPrefs(Vec::new()));
    let seen = core.friends.generation();

    core.follow(&stage(FlowStage::Login { failure: None }));
    core.follow(&stage(FlowStage::Connecting));
    assert_eq!(guids(&core), Vec::<u8>::new());
    assert_ne!(
        core.friends.generation(),
        seen,
        "its readers see the change"
    );
    assert_eq!(core.friends.take_notices(), []);
    assert!(core.char_prefs.is_none() && core.whispers.is_empty());
    assert!(core.account.is_none() && core.account_prefs.is_none());
    core.follow(&friend(3));
    core.follow(&account(2));
    core.follow(&stage(FlowStage::CharSelect));
    assert_eq!(guids(&core), [3], "the second account's own");
}

/// A minimised tick follows the updates before a map change and holds the
/// change and everything after it for the next frame; a frame holds nothing.
/// Catches the next map's whispers or feeds reaching the old map's world before
/// its switch, or a tick that drops what it held.
#[test]
fn a_minimised_tick_holds_a_map_change_and_what_follows_it() {
    use super::split_at_place_change;
    let updates = || -> Vec<FlowUpdate<u32>> {
        vec![
            FlowUpdate::World(1),
            FlowUpdate::CurrentCharacter(Some(0)),
            FlowUpdate::Stage(FlowStage::InWorld(ENTRY)),
            FlowUpdate::World(2),
        ]
    };
    let worlds = |list: &[FlowUpdate<u32>]| -> Vec<Option<u32>> {
        list.iter()
            .map(|u| match u {
                FlowUpdate::World(n) => Some(*n),
                _ => None,
            })
            .collect()
    };
    let (now, held) = split_at_place_change(updates(), true);
    assert_eq!(worlds(&now), [Some(1), None]);
    assert_eq!(held.len(), 2);
    assert!(matches!(held.first(), Some(FlowUpdate::Stage(_))));
    assert_eq!(worlds(&held).last(), Some(&Some(2)));
    let (now, held) = split_at_place_change(updates(), false);
    assert_eq!(now.len(), 4, "a frame follows everything");
    assert!(held.is_empty());
    let join = FlowUpdate::GameJoin(eden_client::session::flow::GameJoin {
        map_id: 449,
        mission_map: None,
        server: None,
        territory: None,
        prebuilt: false,
    });
    let (now, held) = split_at_place_change(vec![FlowUpdate::World(3), join], true);
    assert_eq!((now.len(), held.len()), (1, 1), "a join is held too");
}

/// The observer's hide box through the window's own input: ticked by a click,
/// its label counts down, and 11 s with no input hide the interface and the
/// cursor. A move to the same place, a release and the wheel are no input; a
/// move to a new place shows both again. Leaving hidden does not hide the
/// screens. Needs the archive; skipped without it.
///
/// Fails when every `PointerMoved` is an input (it never hides).
#[test]
fn the_observers_hide_box_hides_the_interface_after_eleven_still_seconds() {
    use eden_platform::SurfaceHandler as _;
    /// The box's second row on a 1280 x 800 window, and a point on the world.
    const HIDE: egui::Pos2 = egui::pos2(1081.0, 67.0);
    const WORLD: egui::Pos2 = egui::pos2(700.0, 300.0);
    let Some(mut shell) = shell_in_a_world(|_| ()) else {
        return;
    };
    let frame = |shell: &mut super::Shell, events: Vec<egui::Event>| {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1280.0, 800.0),
            )),
            events,
            ..egui::RawInput::default()
        };
        shell.frame(input).platform_output.cursor_icon
    };
    let button = |pressed| egui::Event::PointerButton {
        pos: HIDE,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let wait = |shell: &mut super::Shell, seconds| {
        on_world(shell, |ui| ui.hide_box_wait(Duration::from_secs(seconds)));
    };
    let hidden = |shell: &super::Shell| match &shell.hosted {
        super::Hosted::World(view) => view.interface_hidden(),
        _ => panic!("no world"),
    };
    on_world(&mut shell, |ui| ui.set_instance_observer(542, 1));
    frame(&mut shell, Vec::new());
    frame(&mut shell, vec![egui::Event::PointerMoved(HIDE)]);
    frame(&mut shell, vec![button(true)]);
    frame(&mut shell, vec![button(false)]);
    frame(&mut shell, vec![egui::Event::PointerMoved(WORLD)]);
    assert_eq!(on_world(&mut shell, |ui| ui.hide_box_countdown()), None);
    wait(&mut shell, 5);
    let none = [
        egui::Event::PointerMoved(WORLD),
        button(false),
        egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, 1.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        },
    ];
    frame(&mut shell, none.to_vec());
    let left = on_world(&mut shell, |ui| ui.hide_box_countdown());
    assert!(matches!(left, Some(5 | 6)), "on the label: {left:?}");
    assert!(!hidden(&shell));
    wait(&mut shell, 6);
    frame(&mut shell, none.to_vec());
    let cursor = frame(&mut shell, none.to_vec());
    assert!(hidden(&shell), "11 s without an input");
    assert_eq!(cursor, egui::CursorIcon::None, "the cursor too");
    frame(&mut shell, vec![egui::Event::PointerMoved(HIDE)]);
    let cursor = frame(&mut shell, Vec::new());
    assert!(!hidden(&shell), "a real move shows it");
    assert_ne!(cursor, egui::CursorIcon::None);
    wait(&mut shell, 11);
    frame(&mut shell, Vec::new());
    assert!(hidden(&shell), "and it hides again");
    drop(shell.drop_hosted());
    assert!(!shell.ui_hidden, "the screens show");
}

/// `f` on the world UI of `shell`.
fn on_world<R>(shell: &mut super::Shell, f: impl FnOnce(&mut crate::world_ui::WorldUi) -> R) -> R {
    let super::Hosted::World(view) = &mut shell.hosted else {
        panic!("no world");
    };
    view.world_ui(|ui, _, _| f(ui)).expect("the world's UI")
}

/// The world goes (Character Select, Log Out, a reroll, a disconnect, the
/// exit) with two playbooks open and unsaved under one title: both are files
/// after it. Needs the archive for the viewer's loaders; skipped without it.
/// **Fails if** the shell drops the world without saving its editors.
#[test]
fn a_dropped_world_saves_its_open_playbooks() {
    let dir = std::env::temp_dir().join(format!("eden-leaving-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let Some(mut shell) = shell_in_a_world(|view| {
        view.world_ui(|ui, tree, _| {
            ui.edit_test_playbook(tree, dir.clone(), "Bridge");
            ui.edit_test_playbook(tree, dir.clone(), "Bridge");
        })
        .expect("the world's UI");
    }) else {
        return;
    };
    drop(shell.drop_hosted());
    let saved = ["Bridge.json", "Bridge (2).json"].map(|f| dir.join(f).exists());
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(saved, [true; 2]);
}

/// The map every window reads: the join's until its `409`, then the `409`'s
/// (a guild match's redirect names the hall 4 with map 2, its `409` the
/// battle 171 with map 1), until the next join. **Fails if** the join's
/// mission outlives the `409`, or the `409` the next join.
#[test]
fn the_map_data_names_the_instance_until_the_next_join() {
    let join = |map_id, mission_map| {
        SessionUpdate::Flow(FlowUpdate::GameJoin(eden_client::session::flow::GameJoin {
            map_id,
            mission_map,
            server: None,
            territory: None,
            prebuilt: false,
        }))
    };
    let mut core = ShellCore::new();
    assert_eq!(core.instance(), None);
    core.follow(&join(4, Some(2)));
    assert_eq!(core.instance(), Some((4, Some(2))), "the redirect's");
    core.map_data(&[crate::ui_flow::mock_hud::instance_info(171, 1)]);
    assert_eq!(core.instance(), Some((171, Some(1))), "the 409's");
    core.map_data(&[]);
    assert_eq!(core.instance(), Some((171, Some(1))), "kept");
    core.follow(&join(4, Some(2)));
    assert_eq!(core.instance(), Some((4, Some(2))), "the way back");
}

/// A shell whose window a world has, with its game layer up and `with` run
/// on it; `None` (reported) without the archive.
fn shell_in_a_world(with: impl FnOnce(&mut super::MapView)) -> Option<super::Shell> {
    use crate::ui_demo::overlay::GameOverlay;
    use crate::world_ui::WorldUi;
    if !crate::ui_demo::real_data::archive_named() {
        return None;
    }
    let (loader, surfaces, foliage_chain) =
        crate::ui_flow::world_loaders().expect("the archive opens");
    let loaders = Arc::new(super::MapLoaders {
        loader,
        surfaces,
        foliage_chain,
    });
    let ctx = egui::Context::default();
    let host = FlowHost::start(
        FlowMode::Mock {
            otp: false,
            accounts: 1,
        },
        &PregameModel::demo().roster,
        ENTRY,
    )
    .expect("the mock flow starts");
    let mut view = super::MapView::new(loaders, None, None, ctx.clone());
    view.set_overlay(
        GameOverlay::open_with(None, [1280, 800], WorldUi::build).expect("the layer opens"),
    );
    with(&mut view);
    let mut shell = super::Shell::new(ctx, crate::ui_pregame::shell_spec(), host);
    shell.hosted = super::Hosted::World(Box::new(view));
    Some(shell)
}

/// **The viewer knows the session's map before its renderer is built**: the
/// first map's upload asks whether it has a day.
///
/// Fails when `world_view` is without the session's instance.
#[test]
#[ignore = "requires the real Gw.dat (4.2 GB), not present in CI or on a machine without the game"]
fn the_first_world_knows_its_map_before_its_renderer() {
    let Some(mut shell) = shell_in_a_world(|_| {}) else {
        return;
    };
    let (loader, surfaces, foliage_chain) =
        crate::ui_flow::world_loaders().expect("the archive opens");
    let loaders = Arc::new(super::MapLoaders {
        loader,
        surfaces,
        foliage_chain,
    });
    let join = eden_client::session::flow::GameJoin {
        map_id: 638,
        mission_map: None,
        server: None,
        territory: None,
        prebuilt: false,
    };
    shell
        .core
        .follow(&SessionUpdate::Flow(FlowUpdate::GameJoin(join)));
    let mut view = shell.world_view(loaders, None, None);
    let map = view.world_ui(|ui, _, _| ui.day_inputs().map);
    assert_eq!(map, Some(638));
}

/// OURS: a script gets no map before the server named the instance, so it
/// never takes an outpost for an explorable area.
#[test]
fn a_script_waits_for_the_instance_type() {
    let mut core = ShellCore::new();
    assert_eq!(core.entered(Some(true)), None, "no join");
    let join = eden_client::session::flow::GameJoin {
        map_id: 148,
        mission_map: Some(1),
        server: None,
        territory: None,
        prebuilt: false,
    };
    core.follow(&SessionUpdate::Flow(FlowUpdate::GameJoin(join)));
    assert_eq!(core.entered(None), None, "the 409 is not here yet");
    assert_eq!(core.entered(Some(true)), Some((148, true)), "offline");
    core.told = Some((148, eden_client::instance::OUTPOST));
    assert_eq!(core.entered(None), Some((148, true)));
    core.told = Some((148, eden_client::instance::EXPLORABLE));
    assert_eq!(core.entered(None), Some((148, false)));
    core.told = Some((148, 2));
    assert_eq!(core.entered(None), None, "loading");
}

/// OURS: walking through a doorway, the new instance's `409` may be read a
/// frame before its join. **Fails if** that join drops it: a script then waits
/// for the map for good.
#[test]
fn a_script_keeps_a_map_named_before_its_join() {
    let join = |map_id| {
        SessionUpdate::Flow(FlowUpdate::GameJoin(eden_client::session::flow::GameJoin {
            map_id,
            mission_map: Some(1),
            server: None,
            territory: None,
            prebuilt: false,
        }))
    };
    let named = |map| [crate::ui_flow::mock_hud::instance_info(map, 1)];
    let mut core = ShellCore::new();
    core.follow(&join(165));
    core.map_data(&named(165));
    assert_eq!(core.entered(None), Some((165, false)));
    core.map_data(&named(161));
    core.follow(&join(161));
    assert_eq!(core.entered(None), Some((161, false)), "its own, kept");
    core.follow(&join(165));
    assert_eq!(core.entered(None), None, "the last map's, dropped");
    core.map_data(&named(165));
    assert_eq!(core.entered(None), Some((165, false)));
}
