//! The world's UI: the dialog's answers become the shell's requests.

use eden_client::world::AgentKind;
use eden_ui::game::screens::logout::LogoutDialog;
use eden_ui::game::{KeyEvent, Modifiers, Notify, Resources, Tree, UiKey};

use super::{WorldRequest, WorldUi};
use crate::world_ui::test_support::on_1280x800 as tree;
use eden_feeds::ui_content::Content;
use eden_ui::game::test_support::stepped_resources as res;
use eden_world::agent_view::hud::Identity;

/// The world's content with the chat window built from the made-up forms.
fn chat_world(tree: &mut Tree, res: &mut Resources) -> Box<dyn Content> {
    let forms = eden_ui::game::test_support::CHAT_FORMS.as_bytes();
    let forms = eden_client::ui_forms::UiForms::parse(forms).expect("forms");
    WorldUi::build(tree, res, Some(forms))
}

fn world_ui(content: &mut Box<dyn Content>) -> &mut WorldUi {
    content
        .as_any_mut()
        .and_then(|a| a.downcast_mut::<WorldUi>())
        .expect("a WorldUi")
}

/// A record with no class flags.
pub(super) fn identity(model_id: u32, kind: AgentKind, team_token: u32) -> Identity {
    Identity {
        model_id,
        kind,
        team_token,
        class_flags: 0,
        primary: 0,
    }
}

/// A view of the drawn `agents`: no viewpoint, an empty table.
pub(super) fn tag_view(own: Option<u32>, agents: Vec<super::TagAgent>) -> super::TagView {
    super::TagView {
        camera: tag_camera(),
        viewpoint: None,
        own,
        agents,
        table: Vec::new(),
    }
}

/// The open dialog's frames (the content keeps it private).
fn dialog(ui: &WorldUi) -> &LogoutDialog {
    ui.dialog.as_ref().expect("the dialog is up")
}

/// A template link may be clicked before the Skills window was ever open: the
/// table its bar is decoded by is there from the first frame. **Fails if** only
/// the Skills window or a tip reads it (the template window opened empty).
#[test]
fn the_template_windows_have_the_skill_table_from_the_first_frame() {
    use eden_client::skill::{SkillData, SkillRecord};
    let mut res = res();
    let mut tree = tree(&res);
    let mut content = chat_world(&mut tree, &mut res);
    let table = SkillData::from_parts(vec![SkillRecord::default()], vec![], vec![], vec![]);
    world_ui(&mut content).skill_host.set_data(table);
    assert!(world_ui(&mut content).skills.skill_data().is_none());
    content.after_input(&mut tree, &mut res);
    assert!(world_ui(&mut content).skills.skill_data().is_some());
}

/// Retail: while the world map is
/// opaque the game keys stop. A walk key the world UI leaves for the walk
/// is taken and dropped. M (`0x8c`), F12 (`0x87`) and Escape still go on
/// to toggling the map, the logout dialog and closing the map. Closed, the walk
/// key goes on again. Fails with no gate, or a gate that also takes M.
#[test]
fn the_opaque_world_map_stops_the_game_keys() {
    use eden_client::keybinds::{KeyBinds, KeySlot, action};

    /// The game's key codes for W, M and F12.
    const W: u8 = 0x57;
    const M: u8 = 0x4d;
    const F12: u8 = 0x2b;
    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    let mut binds = KeyBinds::unbound();
    binds.set(KeySlot::new(W).expect("W"), action::MOVE_FORWARD.0);
    binds.set(
        KeySlot::new(M).expect("M"),
        eden_maps::maps_hud::world::OPEN_WORLD_MAP.0,
    );
    binds.set(KeySlot::new(F12).expect("F12"), action::LOGOUT_DIALOG.0);
    ui.set_binds(binds);
    let press = |key: UiKey| KeyEvent {
        key,
        pressed: true,
        repeat: false,
        mods: Modifiers::default(),
    };
    let mut first = |ui: &mut WorldUi, key: UiKey, ui_key: u8| {
        ui.key_first(&mut tree, &mut res, &press(key), Some(ui_key))
    };
    assert!(!first(&mut ui, UiKey::Other(u32::from(W)), W), "the walk's");
    ui.set_world_map_opaque(true);
    assert!(first(&mut ui, UiKey::Other(u32::from(W)), W), "dropped");
    assert!(!first(&mut ui, UiKey::Other(u32::from(M)), M), "the toggle");
    assert!(
        !first(&mut ui, UiKey::Other(u32::from(F12)), F12),
        "Log Out"
    );
    assert!(!first(&mut ui, UiKey::Escape, 0x09), "the map's Close");
    ui.set_world_map_opaque(false);
    assert!(
        !first(&mut ui, UiKey::Other(u32::from(W)), W),
        "the walk's again"
    );
}

/// The world map info panel's Travel is a default button: its Space and Enter
/// beat the game actions, so the opaque map's key gate never sees them. Space
/// bound to a game action, the map opaque,
/// nothing focused: the world UI leaves Space and Enter, and the tree presses
/// the default button; Escape reaches the cancel button. Closed panel: the gate
/// drops Space again. Fails without the `registered_key_target` early return in
/// `key_first`.
#[test]
fn space_and_enter_reach_the_default_button_over_the_opaque_world_map() {
    use eden_client::keybinds::{KeyBinds, KeySlot, action};
    use eden_ui::game::widgets::button::{Button, ButtonSkin};
    use eden_ui::game::{FrameSpec, Rect, TextSource};

    /// The game's key codes for Space and Enter.
    const SPACE: u8 = 0x15;
    const ENTER: u8 = 0x14;
    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    let mut binds = KeyBinds::unbound();
    binds.set(KeySlot::new(SPACE).expect("Space"), action::AUTORUN.0);
    ui.set_binds(binds);
    ui.set_world_map_opaque(true);
    let button = || {
        Box::new(Button::new(
            eden_ui::game::ui_art::RichText::default(),
            TextSource::None,
            ButtonSkin::Standard,
        ))
    };
    let root = tree.root();
    let panel = tree.add(
        root,
        FrameSpec::new(Rect::new(100.0, 100.0, 400.0, 300.0), button()),
    );
    let travel = tree.add(
        panel,
        FrameSpec::new(Rect::new(300.0, 260.0, 80.0, 24.0), button()),
    );
    let cancel = tree.add(
        panel,
        FrameSpec::new(Rect::new(200.0, 260.0, 80.0, 24.0), button()),
    );
    tree.set_default_button(panel, Some(travel));
    tree.set_cancel_button(panel, Some(cancel));
    assert_eq!(
        tree.key_focus(),
        None,
        "the port list never takes the focus"
    );
    let mut press = |ui: &mut WorldUi, tree: &mut Tree, key: UiKey, ui_key: u8| {
        let event = KeyEvent {
            key,
            pressed: true,
            repeat: false,
            mods: Modifiers::default(),
        };
        if ui.key_first(tree, &mut res, &event, Some(ui_key)) {
            return Vec::new();
        }
        let notifies = tree.key(event).notifies;
        let up = KeyEvent {
            pressed: false,
            ..event
        };
        let _ = tree.key(up);
        notifies
    };
    assert_eq!(
        press(&mut ui, &mut tree, UiKey::Space, SPACE),
        [Notify::Activated(travel)],
        "Space presses Travel"
    );
    assert_eq!(
        press(&mut ui, &mut tree, UiKey::Enter, ENTER),
        [Notify::Activated(travel)],
        "Enter presses Travel"
    );
    assert_eq!(
        press(&mut ui, &mut tree, UiKey::Escape, 0x09),
        [Notify::Activated(cancel)],
        "Escape presses Cancel"
    );
    tree.remove(panel);
    assert!(
        press(&mut ui, &mut tree, UiKey::Space, SPACE).is_empty(),
        "no panel: the opaque map drops Space"
    );
}

/// Feeds a key's notifies to the content, as the scene does.
fn key(ui: &mut WorldUi, tree: &mut Tree, res: &mut Resources, key: UiKey) {
    let event = KeyEvent {
        key,
        pressed: true,
        repeat: false,
        mods: Modifiers::default(),
    };
    for notify in tree.key(event).notifies {
        ui.on_notify(tree, res, notify);
    }
}

#[test]
fn each_logout_answer_sends_its_request_and_closes_the_dialog() {
    for (answer, requests) in [
        // The character-select button.
        (None, vec![WorldRequest::CharacterSelect]),
        (Some(UiKey::Enter), vec![WorldRequest::LogOut]),
        (Some(UiKey::Escape), vec![]),
    ] {
        let mut res = res();
        let mut tree = tree(&res);
        let mut ui = WorldUi::default();
        ui.open_logout(&mut tree, &mut res, true);
        if let Some(pressed) = answer {
            key(&mut ui, &mut tree, &mut res, pressed);
        } else {
            let button = dialog(&ui).character_select.expect("in the world");
            ui.on_notify(&mut tree, &mut res, Notify::Activated(button));
        }
        assert_eq!(ui.take_requests(), requests, "{answer:?}");
        assert!(ui.dialog.is_none(), "{answer:?}");
        assert!(ui.take_requests().is_empty(), "taken once: {answer:?}");
    }
}

#[test]
fn a_second_open_keeps_the_first_dialog() {
    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    ui.open_logout(&mut tree, &mut res, true);
    let first = dialog(&ui).window;
    ui.open_logout(&mut tree, &mut res, true);
    assert_eq!(dialog(&ui).window, first);
    // Notifies from other frames are not the dialog's.
    let root = tree.root();
    ui.on_notify(&mut tree, &mut res, Notify::Activated(root));
    assert!(ui.dialog.is_some());
    assert_eq!(ui.take_requests(), []);
}

/// A map the viewer's own list loads shows the client's loading screen on the
/// world's layer (no egui bar): up while it loads, faded out at the close.
#[test]
fn a_list_load_shows_the_loading_screen_then_fades_it() {
    use eden_ui::game::screens::loading::{LoadingPhase, ProgressBar, code};

    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    ui.begin_loading(&mut tree, &mut res, 0.25);
    ui.after_input(&mut tree, &mut res);
    assert_eq!(ui.loading.phase(), Some(LoadingPhase::Showing));
    assert!(ui.animating(), "the window keeps drawing while it loads");
    let frame = tree
        .children(tree.root())
        .last()
        .copied()
        .expect("the screen");
    let bar = tree.child(frame, code::BAR).expect("the bar");
    let percent = tree.control_mut::<ProgressBar>(bar).map(|b| b.percent());
    assert_eq!(percent, Some(25));
    ui.close_loading();
    ui.after_input(&mut tree, &mut res);
    assert_eq!(ui.loading.phase(), Some(LoadingPhase::Fading));
}

/// The item feed's split hands each kind of message to its host: `196
/// ServiceBegin` / `202 ServiceInventory` to the merchant window,
/// `TeamParty` (`428`–`430`) to the team-party table the switch's tabs come
/// from, `15 Feature` to the skill page (an elite's free uses are features
/// 3 + `0x2d`, `a − b` each) and `48` / `50 AcctNameData` to the account page,
/// although `Service` messages go to the stats half. Fails when one of
/// `Service`, `TeamParty` or `Account` is dropped from `pump_items`' split,
/// or the account loop reads `messages` alone.
#[test]
fn each_kind_of_item_message_reaches_its_host() {
    use eden_link::game::{CharacterMisc, ItemMessage, MiscMessage};
    use eden_link::guild::EncodedText;
    // Party 1, token `att1`.
    const TOKEN: u32 = 0x6174_7431;
    let res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();

    let service = ItemMessage::Service;
    ui.pump_items(
        vec![
            service(CharacterMisc::ServiceBegin { agent: 7 }),
            service(CharacterMisc::ServiceInventory {
                transaction: eden_client::vendor::service::BUY,
                bits: 1.0f32.to_bits(),
            }),
        ],
        &mut tree,
    );
    assert_eq!(ui.hud.vendor_pages(), 1, "the merchant window");

    ui.pump_items(
        vec![ItemMessage::TeamParty(MiscMessage::TeamPartyBase {
            a: 1,
            b: TOKEN,
            c: 6,
            color: 1,
            territory: 1,
            name: EncodedText("Team".encode_utf16().collect()),
        })],
        &mut tree,
    );
    assert_eq!(
        ui.hud.observed_party_of(TOKEN),
        Some(1),
        "the observer table"
    );

    let feature = |feature, a, b| {
        ItemMessage::Account(MiscMessage::AccountFeature {
            feature,
            values: [a, b],
        })
    };
    ui.pump_items(vec![feature(3, 2, 1), feature(0x2d, 4, 1)], &mut tree);
    assert_eq!(ui.hud.unlock_uses(4), 4, "the skill page");

    let name: Vec<u16> = "Acct Example".encode_utf16().collect();
    ui.pump_items(
        vec![ItemMessage::Service(CharacterMisc::AcctNameData {
            name: EncodedText(name.clone()),
            stats: [0, 0, 0, 0, 0, 42],
        })],
        &mut tree,
    );
    assert_eq!(
        ui.skills.account_name(),
        Some(name.as_slice()),
        "the account page"
    );
    assert_eq!(ui.skills.account_stats(), Some([0, 0, 0, 0, 0, 42]));
    ui.pump_items(
        vec![ItemMessage::Service(CharacterMisc::AcctStats {
            stats: [0, 0, 0, 0, 0, 43],
        })],
        &mut tree,
    );
    assert_eq!(ui.skills.account_stats(), Some([0, 0, 0, 0, 0, 43]));
}

/// The viewpoint orders in the requests, in order.
fn viewpoints(ui: &mut WorldUi) -> Vec<eden_client::game_order::GameOrder> {
    use eden_client::game_order::GameOrder;
    use eden_client::inventory::ItemOrder;
    ui.take_requests()
        .into_iter()
        .filter_map(|r| match r {
            WorldRequest::Item(ItemOrder::Game(
                c @ (GameOrder::SetViewpointPlayer { .. } | GameOrder::SetViewpointAgent { .. }),
            )) => Some(c),
            _ => None,
        })
        .collect()
}

/// Observing, a single click on a player follows it.
/// The world click runs
/// the selection's viewpoint half on every click: a player's agent orders `CtoS
/// 68 {player}`, any other `CtoS 66 {agent}`; the server's `172` is the
/// camera's agent. Not observing, another player's agent orders nothing. Fails
/// when `self.viewpoint(agent)` is dropped from `world_clicks`.
#[test]
fn observing_a_world_click_orders_the_viewpoint() {
    use eden_client::game_order::GameOrder;
    use eden_feeds::party_feed::PartyFeedItem;
    let res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    ui.pump_party(
        vec![PartyFeedItem::PlayerAgent {
            player: 1,
            agent: 0x36,
        }],
        None,
        &mut tree,
    );
    ui.world_clicks(&[(0x36, false)]);
    assert_eq!(viewpoints(&mut ui), [], "not observing: another player");
    ui.set_instance_observer(542, 1);
    ui.world_clicks(&[(0x36, false)]);
    assert_eq!(
        viewpoints(&mut ui),
        [GameOrder::SetViewpointPlayer { player: 1 }]
    );
    ui.world_clicks(&[(0x16, true)]);
    assert_eq!(
        viewpoints(&mut ui),
        [GameOrder::SetViewpointAgent { agent: 0x16 }],
        "an NPC (the Guild Lord's 66)"
    );
}

/// While the free camera flies a key's target orders the viewpoint too, and
/// that, as a click or the Auto box's tick, is the viewer's choice; the server's
/// own `172` with its selection is none.
///
/// Fails when the order is sent without the free camera.
#[test]
fn a_target_key_chooses_the_viewpoint_only_in_the_free_camera() {
    use eden_client::game_order::GameOrder;
    use eden_link::game::{CharacterMisc, ItemMessage};
    use eden_world::agent_view::input::ObserverPick;
    let res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    ui.set_instance_observer(542, 1);
    ui.follow_target_key(0x16);
    assert_eq!(viewpoints(&mut ui), []);
    assert_eq!(ui.observer_choice(true), None);
    ui.follow_target_key(0x16);
    let follow = [GameOrder::SetViewpointAgent { agent: 0x16 }];
    assert_eq!(viewpoints(&mut ui), follow);
    assert_eq!(ui.observer_choice(true), Some(ObserverPick::Agent(0x16)));
    assert_eq!(ui.observer_choice(true), None, "once");
    let shown = CharacterMisc::ViewpointAgent { agent: 7, flag: 1 };
    ui.pump_items(vec![ItemMessage::Service(shown)], &mut tree);
    assert_eq!(ui.take_selections(), [7]);
    assert_eq!(ui.observer_choice(true), None, "the server's");
}

/// Observing, a party bar's press (`SelectAgent`) orders the
/// viewpoint once; its double click (select, then the world click's action)
/// still orders one. Fails with two when `ActAgent` runs `select_agent` +
/// `world_clicks`.
#[test]
fn observing_a_party_bar_orders_one_viewpoint() {
    use eden_client::game_order::GameOrder;
    use eden_feeds::party_feed::PartyFeedItem;
    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    ui.pump_party(
        vec![PartyFeedItem::PlayerAgent {
            player: 9,
            agent: 0x3e,
        }],
        None,
        &mut tree,
    );
    ui.set_instance_observer(542, 1);
    let follow = [GameOrder::SetViewpointPlayer { player: 9 }];
    ui.on_notify(&mut tree, &mut res, Notify::SelectAgent { agent: 0x3e });
    assert_eq!(viewpoints(&mut ui), follow);
    ui.on_notify(&mut tree, &mut res, Notify::ActAgent { agent: 0x3e });
    assert_eq!(viewpoints(&mut ui), follow);
}

/// Observing, a mission-map dot press selects the agent and orders its
/// viewpoint, `CtoS 66` for an NPC; its double click orders one too. **Fails
/// if** the press is dropped.
#[test]
fn observing_a_mission_map_dot_orders_the_viewpoint() {
    use eden_client::game_order::GameOrder;
    use eden_client::maps::mission_map::layers::{DOT_PICK_DOUBLE, DOT_PICK_SINGLE};
    let mut ui = WorldUi::default();
    ui.set_instance_observer(542, 1);
    let follow = [GameOrder::SetViewpointAgent { agent: 0x16 }];
    ui.map_dot_pick(DOT_PICK_SINGLE, 0x16);
    assert_eq!(viewpoints(&mut ui), follow);
    assert_eq!(ui.take_selections(), [0x16]);
    ui.map_dot_pick(DOT_PICK_DOUBLE, 0x16);
    assert_eq!(viewpoints(&mut ui), follow);
    assert_eq!(ui.take_selections(), [0x16]);
}

#[test]
fn reset_closes_the_dialog() {
    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    ui.open_logout(&mut tree, &mut res, true);
    let window = dialog(&ui).window;
    ui.reset(&mut tree, &mut res);
    assert!(ui.dialog.is_none());
    assert!(tree.rect(window).is_none());
}

/// The world's chat: built from the forms, fed a synthetic line, shown in the
/// log; its notifies are forwarded; the logout dialog still answers beside it.
#[test]
fn the_chat_window_is_built_and_fed() {
    use eden_client::chat::CommType;
    use eden_client::ui_strings::StringService;

    let mut res = res();
    let mut tree = tree(&res);
    let mut content = chat_world(&mut tree, &mut res);
    assert_eq!(tree.children(tree.root()).len(), 1, "the chat window");
    let ui = world_ui(&mut content);
    ui.chat.system_line(10, vec![0x108, 0x107, 0x41, 0x1]);
    let mut service = StringService::unavailable();
    // The frame's link messages: one more line.
    let link = vec![eden_feeds::chat_feed::link_message(
        10,
        &[0x108, 0x107, 0x41, 0x1],
    )];
    ui.pump_chat(link, &mut tree, &mut res, &mut service);
    assert_eq!(
        ui.chat.model().lines().len(),
        2,
        "the queued line and the link's"
    );
    assert_eq!(service.wires(), 2);
    // The content forwards the window's notifies: untick the All box.
    let all = ui.chat.window().expect("open").filters.1[0];
    ui.on_notify(&mut tree, &mut res, Notify::CheckedOff(all));
    assert!(ui.chat.model().is_filtered(CommType::All));
    assert_eq!(
        ui.chat.model().shown().count(),
        2,
        "both notices are type 10"
    );
    ui.open_logout(&mut tree, &mut res, true);
    let button = dialog(ui).character_select.expect("in the world");
    ui.on_notify(&mut tree, &mut res, Notify::Activated(button));
    assert_eq!(ui.take_requests(), [WorldRequest::CharacterSelect]);
}

/// Through the world's content: Enter (the binds' `0x88`) focuses the
/// chat input, after which every key is the input's (typing never walks:
/// the tree reports it consumed); while the logout dialog is up the chat
/// takes no key (its Enter is the dialog's); a key bound to nothing of the
/// chat's goes on.
#[test]
fn enter_focuses_the_chat_and_the_logout_dialog_keeps_its_keys() {
    use eden_client::keybinds::{KeyBinds, KeySlot};

    /// The game's key codes for Enter and W.
    const ENTER: u8 = 0x14;
    const W: u8 = 0x57;
    /// The defaults' Enter action.
    const OPEN_CHAT: u16 = 0x88;
    let mut res = res();
    let mut tree = tree(&res);
    let mut content = chat_world(&mut tree, &mut res);
    let ui = world_ui(&mut content);
    let mut binds = KeyBinds::unbound();
    binds.set(KeySlot::new(ENTER).expect("a slot"), OPEN_CHAT);
    ui.set_binds(binds);
    let event = |key| KeyEvent {
        key,
        pressed: true,
        repeat: false,
        mods: Modifiers::default(),
    };
    let edit = ui.chat.window().expect("open").edit;

    // The logout dialog (modal) is up: the chat leaves Enter to it.
    ui.open_logout(&mut tree, &mut res, true);
    assert!(!ui.key_first(&mut tree, &mut res, &event(UiKey::Enter), Some(ENTER)));
    if let Some(open) = ui.dialog.take() {
        open.close(&mut tree);
    }

    assert!(!ui.key_first(&mut tree, &mut res, &event(UiKey::Char('w')), Some(W)));
    assert!(ui.key_first(&mut tree, &mut res, &event(UiKey::Enter), Some(ENTER)));
    assert_eq!(tree.key_focus(), Some(edit));
    assert!(
        tree.key(event(UiKey::Char('w'))).consumed,
        "the focused input takes the walk's key"
    );
}

/// The send box: Enter on a typed line asks the shell
/// for `CtoS 100` with the composed text — the All tab's `!` designator —
/// and the selection as a `/` line's agent; the input empties and lets go.
/// Fails without `take_sent`'s drain in `ChatHost::key` (no request).
#[test]
fn enter_on_a_typed_line_asks_for_a_chat_send() {
    use eden_client::keybinds::{KeyBinds, KeySlot};

    const ENTER: u8 = 0x14;
    const OPEN_CHAT: u16 = 0x88;
    let mut res = res();
    let mut tree = tree(&res);
    let mut content = chat_world(&mut tree, &mut res);
    let ui = world_ui(&mut content);
    let mut binds = KeyBinds::unbound();
    binds.set(KeySlot::new(ENTER).expect("a slot"), OPEN_CHAT);
    ui.set_binds(binds);
    let enter = KeyEvent {
        key: UiKey::Enter,
        pressed: true,
        repeat: false,
        mods: Modifiers::default(),
    };
    let send = |ui: &mut WorldUi, tree: &mut Tree, res: &mut Resources, line: &str| {
        assert!(ui.key_first(tree, res, &enter, Some(ENTER)), "opens");
        for ch in line.chars() {
            tree.text(ch);
        }
        assert!(ui.key_first(tree, res, &enter, Some(ENTER)), "sends");
        assert_eq!(tree.key_focus(), None, "the input lets go");
        ui.take_requests()
    };
    let units = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    assert_eq!(
        send(ui, &mut tree, &mut res, "hi"),
        [WorldRequest::Chat {
            agent: 0,
            text: units("!hi"),
        }]
    );
    ui.selected = Some(9);
    assert_eq!(
        send(ui, &mut tree, &mut res, "/age"),
        [WorldRequest::Chat {
            agent: 9,
            text: units("/age"),
        }]
    );
    assert!(
        send(ui, &mut tree, &mut res, "/help").is_empty(),
        "a local command"
    );
    // It opens the Help window.
    let help = eden_ui::game::layout::WindowKey(0x41);
    assert_eq!(tree.windows_keyed(help.0..=help.0).len(), 1);
    // `/armory` is the Armory's preview: kept off the wire, handed to the
    // shell. Fails when the composed `Chat` arm comes first.
    assert_eq!(
        send(ui, &mut tree, &mut res, "/armory reset"),
        [WorldRequest::Armory("/armory reset".to_owned())]
    );
    // GWToolbox's `auto_url` (on): a URL in a
    // party line goes out as a template link; off, unchanged. Fails without
    // `auto_url::rewrite` in the send path.
    assert_eq!(
        send(ui, &mut tree, &mut res, "#see http://x.invalid"),
        [WorldRequest::Chat {
            agent: 0,
            text: units("#see [http://x.invalid;http://x.invalid]"),
        }]
    );
    ui.options.set_pref(
        eden_client::options::PrefId::Eden(eden_client::options::EdenPref::ChatAutoUrl),
        0,
    );
    assert_eq!(
        send(ui, &mut tree, &mut res, "#see http://x.invalid"),
        [WorldRequest::Chat {
            agent: 0,
            text: units("#see http://x.invalid"),
        }]
    );
    let printed = format!(
        "{:?}",
        WorldRequest::Chat {
            agent: 1,
            text: units("zq"),
        }
    );
    assert!(
        !printed.contains("zq") && !printed.contains("122"),
        "{printed}"
    );
}

/// One synthetic agent for the name tags.
pub(super) fn tag_agent(id: u32, position: [f32; 3]) -> super::TagAgent {
    super::TagAgent {
        id,
        position,
        height: 0.0,
        facing: [1.0, 0.0],
        hovered: false,
        selected: false,
        player: false,
        name: None,
        plate: None,
        kind: Some(eden_client::agent_model::AgentKind::Npc {
            model_file_id: 270_415,
        }),
        pickable: true,
    }
}

/// Eye 100 above the origin, looking along `+y`.
fn tag_camera() -> eden_client::pick::PickCamera {
    eden_client::pick::PickCamera {
        eye: [0.0, 0.0, -100.0],
        target: [0.0, 100.0, -100.0],
        up: [0.0, 0.0, -1.0],
        fov_y_radians: 1.0,
        aspect: 1.0,
        far: 48_000.0,
    }
}

/// The name tag's bits from the viewer's state: hover highlights, the
/// selection is the evaluated target (never the auto target), in range within
/// 1500 of the viewpoint only when there is one; Eden's characters pass no
/// filter (no relation).
#[test]
fn an_agents_name_word_comes_from_hover_selection_and_range() {
    use eden_client::agent_text::filter::show_mask;
    use eden_client::agent_text::name_flag as f;
    let mut agent = tag_agent(3, [0.0, 1000.0, 0.0]);
    let all = show_mask::ALLIES_EXPLORABLE | show_mask::FOES_EXPLORABLE;
    assert_eq!(
        super::name_tags::name_word(&agent, None, all, show_mask::NEARBY),
        0
    );
    assert_eq!(
        super::name_tags::name_word(&agent, Some([0.0, 0.0, 0.0]), 0, 0),
        f::IN_RANGE
    );
    assert_eq!(
        super::name_tags::name_word(&agent, Some([0.0, 2000.0, 0.0]), 0, 0),
        f::IN_RANGE
    );
    assert_eq!(
        super::name_tags::name_word(&agent, Some([0.0, 2600.0, 0.0]), 0, 0),
        0
    );
    agent.hovered = true;
    agent.selected = true;
    assert_eq!(
        super::name_tags::name_word(&agent, None, 0, 0),
        f::HIGHLIGHTED | f::EVALUATED_TARGET
    );
}

/// A tag's Agent Appearance key: a gadget and an item are their own types
/// with no allegiance or relations, a player carries its relations, an NPC
/// none, the selection is targeted; so a friends rule colours a friend's
/// tag, an enemy rule an enemy's, a gadget rule a gadget's, nothing else.
/// **Fails if** an object keys as an NPC, a player's relations are lost,
/// or an NPC takes a player's relations.
#[test]
fn a_tags_appearance_key_types_objects_and_carries_player_relations() {
    use eden_client::agent_text::filter::CharType;
    use eden_client::qol::agent_appearance::{
        AgentType as Kind, Relation, Rule, Rules, allegiance_bit, flag, relation, type_bit,
    };
    use eden_client::target_cycle::type_word;
    let typed = |object: Option<u32>, player: bool| super::AgentType {
        ty: CharType {
            player,
            relation: (!player && object.is_none())
                .then_some(eden_client::agent_text::filter::Relation::Enemy),
            ..CharType::default()
        },
        party_size: 1,
        consider: 0,
        team: None,
        word: 0,
        health: 1.0,
        living: object.is_none(),
        object,
        identifier: 0,
        profession: 0,
        boss: false,
        weapon: false,
        combat: false,
        enc_name: 0,
    };
    let key = super::name_tags::tag_key;
    let mut agent = tag_agent(3, [0.0, 0.0, 0.0]);
    let gadget = key(
        &agent,
        &typed(Some(type_word::GADGET), false),
        None,
        relation::FRIEND,
    );
    assert_eq!(
        (gadget.kind, gadget.allegiance, gadget.relations),
        (Kind::Gadget, None, 0)
    );
    let item = key(&agent, &typed(Some(type_word::ITEM), false), None, 0);
    assert_eq!(item.kind, Kind::Item);
    let enemy = key(&agent, &typed(None, false), Some(3), relation::FRIEND);
    assert_eq!(
        (enemy.kind, enemy.allegiance, enemy.relations),
        (Kind::Npc, Some(3), 0)
    );
    assert_ne!(enemy.flags & flag::TARGETED, 0, "the selection");
    agent.player = true;
    let friend = key(&agent, &typed(None, true), None, relation::FRIEND);
    assert_eq!(friend.kind, Kind::Player);
    assert_ne!(friend.relations & relation::FRIEND, 0);
    let stranger = key(&agent, &typed(None, true), None, 0);
    let text = |types, colour| Rule {
        agent_types: types,
        override_text_color: true,
        color_text: colour,
        ..Rule::default()
    };
    let rules = Rules::compile(
        vec![
            Rule {
                relation: Relation::Friend,
                ..text(type_bit(Kind::Player), 0xff60_60ff)
            },
            Rule {
                allegiances: allegiance_bit(3),
                ..text(type_bit(Kind::Npc), 0xffff_0000)
            },
            text(type_bit(Kind::Gadget), 0xffff_ff00),
        ],
        0,
        false,
    );
    let colour = |k: eden_client::qol::agent_appearance::MatchKey| {
        eden_client::qol::name_colours::tag_colour(&rules.matches(&k))
    };
    assert_eq!(colour(friend), Some(0xff60_60ff));
    assert_eq!(colour(stranger), None);
    assert_eq!(colour(enemy), Some(0xffff_0000));
    assert_eq!(colour(gadget), Some(0xffff_ff00));
    assert_eq!(colour(item), None);
}

/// `/marktarget` puts `MARKED` in the marked agent's key until
/// `/marktarget remove`; a selectable gadget's key is targettable (an
/// unselectable one's is not) and carries its gadget id, a ground item's
/// its item model id, a living agent's its untagged model id. **Fails if**
/// a mark is not keyed, targettable ignores the selectable bits, or an
/// object keys identifier 0.
#[test]
fn a_tag_key_carries_marks_targettable_and_object_ids() {
    use eden_client::qol::agent_appearance::flag;
    use eden_client::qol::agent_appearance::marks::MarkAction;
    use eden_client::target_cycle::type_word;

    const AGENT: u32 = 0x7e77;
    let mut ui = WorldUi::default();
    assert_eq!(
        ui.appearance_identifier(&identity(0x2000_0123, AgentKind::Living, 0)),
        0x123
    );
    assert_eq!(
        ui.appearance_identifier(&identity(8141, AgentKind::Gadget(2), 0)),
        8141
    );
    assert_eq!(
        ui.appearance_identifier(&identity(77, AgentKind::Item, 0)),
        0,
        "no high-detail record yet"
    );
    let typed = super::AgentType {
        ty: eden_client::agent_text::filter::CharType::default(),
        party_size: 1,
        consider: 0,
        team: None,
        word: 0,
        health: 1.0,
        living: false,
        object: Some(type_word::GADGET),
        identifier: 8141,
        profession: 0,
        boss: false,
        weapon: false,
        combat: false,
        enc_name: 5,
    };
    let agent = tag_agent(AGENT, [0.0, 0.0, 0.0]);
    let key = |t: &super::AgentType| super::name_tags::tag_key(&agent, t, None, 0);
    assert_eq!(key(&typed).identifier, 8141);
    assert_ne!(key(&typed).flags & flag::TARGETTABLE, 0, "a gadget");
    let unselectable = super::TagAgent {
        pickable: false,
        ..tag_agent(AGENT, [0.0, 0.0, 0.0])
    };
    assert_eq!(
        super::name_tags::tag_key(&unselectable, &typed, None, 0).flags & flag::TARGETTABLE,
        0,
        "its selectable bits fail"
    );
    assert_eq!(key(&typed).flags & flag::MARKED, 0);
    ui.selected = Some(AGENT);
    ui.agent_types.insert(AGENT, typed);
    let run = |ui: &mut WorldUi, line: &str| {
        let units: Vec<u16> = line.encode_utf16().collect();
        assert!(ui.chat_command(&units), "{line}");
    };
    run(&mut ui, "/marktarget");
    assert_ne!(key(&typed).flags & flag::MARKED, 0, "marked");
    let units: Vec<u16> = "/marktarget remove".encode_utf16().collect();
    assert_eq!(
        eden_client::qol::chat_commands::parse(&units),
        Some(eden_client::qol::chat_commands::ChatCommand::MarkTarget(
            MarkAction::Remove
        ))
    );
    run(&mut ui, "/marktarget remove");
    assert_eq!(key(&typed).flags & flag::MARKED, 0, "removed");
    run(&mut ui, "/marktarget");
    ui.set_mission(Some(28));
    assert_ne!(key(&typed).flags & flag::MARKED, 0, "each frame's mission");
    let load = eden_feeds::party_feed::PartyFeedItem::ServerTime { filetime: 0 };
    ui.pump_party(vec![load], None, &mut tree(&res()));
    assert_eq!(key(&typed).flags & flag::MARKED, 0, "a map load");
}

/// The tags follow the agents: a hovered agent gets a frame at the hover
/// layer, an agent with nothing gets none, an agent that left takes its tag
/// with it, and no view at all clears them; a tag's click comes out as a
/// selection, once.
#[test]
fn name_tags_follow_hover_and_departures_and_a_tag_click_selects() {
    use eden_client::ui_strings::StringService;
    let mut res = res();
    let mut tree = tree(&res);
    let mut service = StringService::unavailable();
    let mut ui = WorldUi::default();
    let mut hovered = tag_agent(3, [0.0, 500.0, -102.0]);
    hovered.hovered = true;
    let plain = tag_agent(4, [10.0, 500.0, -102.0]);
    let view = tag_view(None, vec![hovered.clone(), plain.clone()]);
    ui.frame(&mut tree, &mut res, &mut service, Some(&view));
    let frame = ui.names().frame(3).expect("the hovered agent's tag");
    assert_eq!(tree.layer(frame), -6);
    assert!(ui.names().frame(4).is_none(), "nothing shows agent 4");
    assert_eq!(service.wires(), 1, "the name is kept while the tag is");
    // Agent 3 leaves: its tag goes and its name is released.
    let left = super::TagView {
        agents: vec![plain],
        table: Vec::new(),
        ..view.clone()
    };
    ui.frame(&mut tree, &mut res, &mut service, Some(&left));
    assert!(ui.names().is_empty());
    assert_eq!(service.wires(), 0);
    ui.frame(&mut tree, &mut res, &mut service, Some(&view));
    assert_eq!(ui.names().len(), 1);
    ui.frame(&mut tree, &mut res, &mut service, None);
    assert!(ui.names().is_empty(), "no agents: no tags");
    // The click.
    ui.on_notify(&mut tree, &mut res, Notify::SelectAgent { agent: 3 });
    assert_eq!(ui.take_selections(), [3]);
    assert!(ui.take_selections().is_empty(), "taken once");
}

/// With the session's records (`NameContext`) an outpost's other
/// player is an ally (the relation read: same team token, player
/// tag), so Control's `ShowTargets` hold (`FOES_ELSEWHERE`, which admits
/// relation 1) tags it with its name; a non-combatant NPC (relation 6) is
/// not in that mask. Without the hold, or without records, nothing shows.
#[test]
fn an_outpost_control_hold_tags_the_players_by_their_records() {
    use eden_client::agent_text::filter::{MissionMap, action};
    use eden_client::agent_text::names::player_name;
    use eden_client::ui_strings::StringService;

    const TEAM: u32 = 7;
    let mut res = res();
    let mut tree = tree(&res);
    let mut service = StringService::unavailable();
    let mut ui = WorldUi::default();
    let mut player = tag_agent(4, [0.0, 500.0, -102.0]);
    player.player = true;
    player.kind = None;
    player.name = player_name(&[0x41, 0x62]);
    let mut npc = tag_agent(5, [10.0, 500.0, -102.0]);
    npc.kind = None;
    npc.name = player_name(&[0x43]);
    let view = tag_view(None, vec![player, npc]);
    let context = super::NameContext {
        map: Some(MissionMap::Outpost),
        identities: std::rc::Rc::new(
            [
                (4, identity(0x3000_0002, AgentKind::Living, TEAM)),
                (
                    5,
                    identity(
                        0x2000_0005,
                        AgentKind::Living,
                        eden_client::target_bar::token::NON_COMBATANT,
                    ),
                ),
            ]
            .into(),
        ),
        own: Some(identity(0x3000_0001, AgentKind::Living, TEAM)),
        names: std::sync::Arc::default(),
    };
    ui.set_name_context(context.clone());
    ui.frame(&mut tree, &mut res, &mut service, Some(&view));
    assert!(ui.names().is_empty(), "no hold, no hover: no tags");
    ui.filter.key(action::SHOW_TARGETS, true);
    ui.frame(&mut tree, &mut res, &mut service, Some(&view));
    assert!(ui.names().frame(4).is_some(), "the ally player is tagged");
    assert!(ui.names().frame(5).is_none(), "an NPC is not in the mask");
    // No records (the offline set's default): the hold admits nothing.
    let mut bare = WorldUi::default();
    bare.filter.key(action::SHOW_TARGETS, true);
    bare.frame(&mut tree, &mut res, &mut service, Some(&view));
    assert!(bare.names().is_empty());
}

/// Alt (the binds' `0x89`) flips the ally-names flag while held, Control's
/// `0x94` the foe one; a key bound to something else does nothing, and a
/// lost focus lets go of both.
#[test]
fn the_bound_alt_and_control_hold_the_name_filters() {
    use eden_client::agent_text::filter::{action, game_flag};
    use eden_client::keybinds::{KeyBinds, KeySlot};
    /// key code left Alt and left Control (`eden_platform::keys`), and `W`.
    const ALT: u8 = 0x00;
    const CONTROL: u8 = 0x01;
    const W: u8 = 0x57;
    let mut ui = WorldUi::default();
    let mut binds = KeyBinds::unbound();
    binds.set(KeySlot::new(ALT).expect("a slot"), action::SHOW_OTHERS);
    binds.set(KeySlot::new(CONTROL).expect("a slot"), action::SHOW_TARGETS);
    binds.set(KeySlot::new(W).expect("a slot"), 0xad);
    ui.set_binds(binds);
    ui.name_key(ALT, true);
    assert_eq!(ui.filter.game_flags(), game_flag::ALLY_NAMES);
    ui.name_key(W, true);
    assert_eq!(
        ui.filter.game_flags(),
        game_flag::ALLY_NAMES,
        "not a filter key"
    );
    ui.name_key(CONTROL, true);
    assert_eq!(
        ui.filter.game_flags(),
        game_flag::ALLY_NAMES | game_flag::FOE_NAMES
    );
    ui.name_key(ALT, false);
    assert_eq!(ui.filter.game_flags(), game_flag::FOE_NAMES);
    ui.release_name_keys();
    assert_eq!(ui.filter.game_flags(), 0);
}

/// The Alt hold's mask carries ground items (`0x400`) and gadgets (`0x200`):
/// an item's word passes the filter through the item's type test, while
/// a character with no record does not.
#[test]
fn the_alt_hold_shows_ground_item_names() {
    use eden_client::agent_text::filter::{MissionMap, game_flag, show_names_mask};
    use eden_client::agent_text::name_flag;
    use eden_client::target_cycle::type_word;
    let agent = tag_agent(7, [0.0; 3]);
    let ty = super::name_tags::char_type(agent.player, None, None, false, false, false);
    for map in [MissionMap::Explorable, MissionMap::Outpost] {
        let alt = show_names_mask(game_flag::ALLY_NAMES, map, false);
        let item =
            super::name_tags::typed_name_word(&agent, &ty, Some(type_word::ITEM), None, alt, 0);
        assert_ne!(item & name_flag::PASSES_FILTER, 0, "{map:?}");
        let none =
            super::name_tags::typed_name_word(&agent, &ty, Some(type_word::ITEM), None, 0, 0);
        assert_eq!(none & name_flag::PASSES_FILTER, 0, "no hold, no filter");
        let bare = super::name_tags::typed_name_word(&agent, &ty, None, None, alt, 0);
        assert_eq!(bare & name_flag::PASSES_FILTER, 0);
    }
}

/// An NPC holding a bang has the quest bit, which the pick-type test's mask `4`
/// admits, so the show-names-near mask (`0x404`) shows its name near; the same
/// agent without a bang is not admitted. Fixture: no record (no relation, no
/// class flags), so the quest shortcut is the only way in. Fails without `if
/// quest { word |= status::QUEST }` in `char_type`.
#[test]
fn a_bang_holders_name_passes_the_nearby_names_mask() {
    use eden_client::agent_text::filter::status;
    use eden_client::agent_text::name_flag;
    const NEAR: u32 = 0x404;
    let agent = tag_agent(7, [0.0; 3]);
    let quest = super::name_tags::char_type(agent.player, None, None, false, false, true);
    let plain = super::name_tags::char_type(agent.player, None, None, false, false, false);
    assert_ne!(quest.status & status::QUEST, 0, "the bang's bit");
    assert_eq!(plain.status & status::QUEST, 0, "no bang, no bit");
    let near = super::name_tags::typed_name_word(&agent, &quest, None, None, 0, NEAR);
    assert_ne!(near & name_flag::PASSES_TRANSIENT_FILTER, 0, "shown near");
    let none = super::name_tags::typed_name_word(&agent, &plain, None, None, 0, NEAR);
    assert_eq!(
        none & name_flag::PASSES_TRANSIENT_FILTER,
        0,
        "not without a bang"
    );
}

/// `eden_client::agent_text::filter::consider` restates the selection
/// ring's consider colours (eden-client may not name eden-render): the two
/// cannot drift.
#[test]
fn the_tags_consider_colours_are_the_rings() {
    use eden_client::agent_text::filter::consider;
    use eden_render::select_ring as ring;
    assert_eq!(
        [
            consider::ENEMY,
            consider::NPC,
            consider::FRIENDLY,
            consider::GREY,
            consider::OWN,
            consider::PARTY,
            consider::ALONE,
        ],
        [
            ring::CONSIDER_ENEMY,
            ring::CONSIDER_ALLEGIANCE_6,
            ring::CONSIDER_FRIENDLY,
            ring::CONSIDER_GREY,
            ring::CONSIDER_PLAYER_FLAG_4,
            ring::CONSIDER_PLAYER_PARTY,
            ring::CONSIDER_PLAYER_ALONE,
        ]
    );
}

/// Tab (`TargetNextEnemy`) in an outpost runs the outpost mask
/// (`0x2000001`: allies), so it cycles the other players there; the
/// explorable mask (foes) finds none and clears.
#[test]
fn tab_in_an_outpost_cycles_the_ally_players() {
    use eden_client::agent_stats::AgentStats;
    use eden_client::agent_text::filter::MissionMap;
    use eden_client::target_cycle::action;

    use super::targeting::{Select, Targeting};

    const TEAM: u32 = 7;
    let own = tag_agent(1, [0.0, 0.0, 0.0]);
    let mut player = tag_agent(4, [0.0, 500.0, 0.0]);
    player.player = true;
    let view = tag_view(Some(1), vec![own, player]);
    let identities = [
        (1, identity(0x3000_0001, AgentKind::Living, TEAM)),
        (4, identity(0x3000_0002, AgentKind::Living, TEAM)),
    ]
    .into();
    let mut targeting = Targeting::default();
    targeting.snapshot(Some(&view), &identities, &AgentStats::default(), Some(1));
    assert_eq!(
        targeting.action(action::NEXT_FOE, false, MissionMap::Outpost, false),
        Some(Select::Agent(4))
    );
    assert_eq!(
        targeting.action(action::NEXT_FOE, false, MissionMap::Explorable, false),
        Some(Select::Clear),
        "no foes"
    );
}

/// The interaction list measures from the viewpoint position in 3D, and an
/// item agent hands out its item id (the Pickup row's icon).
#[test]
fn the_interaction_list_measures_from_the_viewpoint_in_3d() {
    use eden_client::agent_stats::AgentStats;

    use super::targeting::Targeting;

    let view = super::TagView {
        viewpoint: Some([10.0, 0.0, 0.0]),
        ..tag_view(
            Some(1),
            vec![
                tag_agent(1, [0.0, 0.0, 0.0]),
                tag_agent(4, [110.0, 0.0, 100.0]),
                tag_agent(5, [10.0, 50.0, 0.0]),
            ],
        )
    };
    let identities = [
        (1, identity(0x3000_0001, AgentKind::Living, 7)),
        (4, identity(0x2000_0002, AgentKind::Living, 7)),
        (5, identity(77, AgentKind::Item, 7)),
    ]
    .into();
    let mut targeting = Targeting::default();
    targeting.snapshot(Some(&view), &identities, &AgentStats::default(), Some(1));
    let distances: Vec<(u32, f32)> = targeting
        .proximity_candidates(false)
        .iter()
        .map(|c| (c.agent, c.distance_sq))
        .collect();
    assert_eq!(distances, [(4, 20_000.0), (5, 2_500.0)]);
    assert_eq!(targeting.item_id(5), Some(77));
    assert_eq!(targeting.item_id(4), None);
}

/// An observed guild hall's Guild Lord and bodyguards have rows: `170
/// NotifyTeamDisplay {agent, token, _}` on an explorable map (the team-display
/// notify) adds the agent to every party of its team as a team agent; the
/// observed roster then carries it. Outside an explorable map nothing joins.
/// Fails without the `170` arm in `pump_items` (no row).
#[test]
fn a_team_display_npc_joins_its_teams_party_rows() {
    use eden_client::agent_text::filter::MissionMap;
    use eden_link::game::{CharacterMisc, ItemMessage, MiscMessage};
    const TOKEN: u32 = 0x6174_7431;
    const PARTY: u32 = 4;
    const GUILD_LORD: u32 = 77;
    let res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    let base = ItemMessage::TeamParty(MiscMessage::TeamPartyBase {
        a: u16::try_from(PARTY).expect("a party id"),
        b: TOKEN,
        c: 6,
        color: 1,
        territory: 1,
        name: eden_link::guild::EncodedText("Team".encode_utf16().collect()),
    });
    let display = || {
        ItemMessage::Service(CharacterMisc::TeamDisplay {
            agent: GUILD_LORD,
            values: [TOKEN, 0x2000_0000], // a monster's class
        })
    };
    let has_lord = |ui: &WorldUi| {
        ui.party_host
            .party_roster(PARTY)
            .is_some_and(|(_, team)| team.iter().flatten().any(|b| b.agent == Some(GUILD_LORD)))
    };
    ui.set_name_context(super::NameContext {
        map: Some(MissionMap::Outpost),
        ..super::NameContext::default()
    });
    ui.pump_items(vec![base.clone(), display()], &mut tree);
    assert!(!has_lord(&ui), "not on an explorable map");
    ui.set_name_context(super::NameContext {
        map: Some(MissionMap::Explorable),
        ..super::NameContext::default()
    });
    ui.pump_items(vec![base, display()], &mut tree);
    assert!(has_lord(&ui), "the Guild Lord's row");
}

/// On a team map an agent's dot / ring colour is the consider colour's team
/// arm: the team's colour, which the observer's mission-map dots read through
/// `AgentType::consider`; off a team map the relation colour stays. An agent of
/// the table that is not drawn is typed too, for those dots, and gets no name
/// tag. Fails when `agent_type` has no team arm (the relation's green), or only
/// the drawn agents are typed.
#[test]
fn a_team_maps_agent_types_take_the_team_colour_drawn_or_not() {
    use eden_client::agent_stats::notify::TEAM_COLOR;
    use eden_client::agent_text::filter::{MISSION_TEAM_FLAG, MissionMap};
    use eden_client::ui_strings::StringService;
    use eden_link::game::ItemMessage;
    const DRAWN: u32 = 9;
    const UNDRAWN: u32 = 10;
    const TEAM: u32 = 2;
    let mut res = res();
    let mut tree = tree(&res);
    let mut service = StringService::unavailable();
    let mut ui = WorldUi::default();
    ui.party_host.pump(
        &mut tree,
        vec![eden_feeds::party_feed::PartyFeedItem::Mission {
            kind: 0,
            flags: MISSION_TEAM_FLAG,
        }],
    );
    let team = |agent| ItemMessage::AgentNotify {
        id: TEAM_COLOR,
        agent,
        src: 0,
        value: TEAM,
        float: false,
    };
    ui.pump_items(vec![team(DRAWN), team(UNDRAWN)], &mut tree);
    ui.set_name_context(super::NameContext {
        map: Some(MissionMap::Explorable),
        ..super::NameContext::default()
    });
    let view = super::TagView {
        table: vec![eden_base::world_types::TableAgent {
            id: UNDRAWN,
            position: [4_000.0, 4_000.0],
            player: false,
        }],
        ..tag_view(None, vec![tag_agent(DRAWN, [0.0, 500.0, -102.0])])
    };
    ui.frame(&mut tree, &mut res, &mut service, Some(&view));
    let colour = eden_client::observer::team_colour(TEAM);
    let typed = ui.agent_types().get(&DRAWN);
    assert_eq!(typed.map(|t| t.consider), colour, "drawn");
    assert_eq!(typed.and_then(|t| t.team), colour, "drawn");
    let consider = ui.agent_types().get(&UNDRAWN).map(|t| t.consider);
    assert_eq!(consider, colour, "undrawn");
    assert!(
        ui.names().frame(UNDRAWN).is_none(),
        "no tag for an undrawn agent"
    );
}

/// The cast bar through the host. A
/// 3 s spell warmup (`0x3D` override, then `0x3C`) of the controlled agent
/// reaches `HudHost::warmup` in `hud_frame` and opens the `SkillWarmup`
/// window; the same cast of another agent opens none (the skill warmup takes
/// the controlled agent's only).
///
/// Fails when `hud_frame` lacks `self.hud.warmup.apply(..)`.
#[test]
fn a_long_cast_of_the_controlled_agent_opens_the_cast_bar() {
    use eden_client::casting::notify::{SPELL_OVERRIDE_TIME, SPELL_WARMUP};
    use eden_client::ui_strings::StringService;
    use eden_link::game::{ItemMessage, PartyEvent};
    const PLAYER: u32 = 7;
    const OTHER: u32 = 8;
    const SKILL: u32 = 5;
    const CAST_SECONDS: f32 = 3.0;
    let cast = |agent: u32| {
        let notify = |id, value, float| ItemMessage::AgentNotify {
            id,
            agent,
            src: 0,
            value,
            float,
        };
        vec![
            notify(SPELL_OVERRIDE_TIME, CAST_SECONDS.to_bits(), true),
            notify(SPELL_WARMUP, SKILL, false),
        ]
    };
    let opened = |agent: u32| {
        let res = res();
        let mut tree = tree(&res);
        let mut service = StringService::unavailable();
        let mut ui = WorldUi::default();
        ui.party_host.pump(
            &mut tree,
            vec![eden_feeds::party_feed::PartyFeedItem::Event(
                PartyEvent::Controlled(PLAYER),
            )],
        );
        ui.pump_items(cast(agent), &mut tree);
        ui.hud_frame(
            &mut tree,
            &mut service,
            None,
            &std::collections::BTreeMap::new(),
        );
        let root = tree.root();
        tree.find_child_by_name(root, "SkillWarmup").is_some()
    };
    assert!(opened(PLAYER), "the controlled agent's cast bar");
    assert!(!opened(OTHER), "another agent's cast shows no bar");
}

/// `/target nearest` selects the nearest NPC of the pool,
/// `/target 4` the one whose untagged model id is 4, `/target 9` none;
/// a name with no named candidates searches and ends with nothing
/// selected. Fails when the model id is kept tagged (`0x2000_0004`) in
/// `command_pool`.
#[test]
fn target_selects_as_target_nearest() {
    use eden_client::agent_stats::AgentStats;
    use eden_client::ui_strings::StringService;

    let mut res = res();
    let mut service = StringService::unavailable();
    let view = tag_view(
        Some(1),
        vec![
            tag_agent(1, [0.0, 0.0, 0.0]),
            tag_agent(2, [100.0, 0.0, 0.0]),
            tag_agent(3, [300.0, 0.0, 0.0]),
        ],
    );
    let identities = [
        (1, identity(0x3000_0001, AgentKind::Living, 0)),
        (2, identity(0x2000_0007, AgentKind::Living, 0)),
        (3, identity(0x2000_0004, AgentKind::Living, 0)),
    ]
    .into();
    let mut ui = WorldUi::default();
    ui.targeting
        .snapshot(Some(&view), &identities, &AgentStats::default(), Some(1));
    let line = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let select = |ui: &mut WorldUi, typed: &str| {
        assert!(ui.chat_command(&line(typed)), "{typed}");
        std::mem::take(&mut ui.selections)
    };
    assert_eq!(select(&mut ui, "/target nearest"), [2]);
    assert_eq!(select(&mut ui, "/tgt 4"), [3]);
    assert!(select(&mut ui, "/target 9").is_empty(), "expected none");
    assert!(
        select(&mut ui, "/target merchant").is_empty(),
        "expected none"
    );
    ui.target_search_frame(&mut res, &mut service);
    ui.target_search_frame(&mut res, &mut service);
    assert!(ui.target_search.idle(), "no names: the search ends");
    assert!(
        std::mem::take(&mut ui.selections).is_empty(),
        "expected none"
    );
}

/// Only the `327` / `328` after a batch's last item move are
/// replayed over the hands' local set update (a `327` before the move is
/// the client's older state). Fails when every `327` of the batch is replayed.
#[test]
fn only_the_set_messages_after_the_last_move_are_replayed() {
    use eden_link::game::ItemMessage as I;
    let set = |set: u8, lead: u32| I::EquipSet {
        inventory: 1,
        set,
        lead,
        off: 0,
    };
    let place = I::Place {
        moved: true,
        inventory: 1,
        item: 9,
        bag_id: 2,
        slot: 0,
    };
    let batch = vec![
        set(0, 5),
        place,
        set(1, 7),
        I::EquipSetActivate {
            inventory: 1,
            set: 1,
        },
    ];
    let after = super::pumps::weapon_sets_after_moves(&batch);
    assert_eq!(after.len(), 2);
    assert!(matches!(
        after.first(),
        Some(I::EquipSet {
            set: 1,
            lead: 7,
            ..
        })
    ));
    assert_eq!(super::pumps::weapon_sets_after_moves(&[set(0, 5)]).len(), 1);
}

/// Outposts show enemies by token:
/// with the session's own token from `242`, an NPC of another token is
/// still an enemy and one of the same token an ally; a zero `242` keeps the
/// agent's own token. Fails when a zero token is taken as the own token.
#[test]
fn the_own_token_never_hides_a_real_enemy() {
    use eden_client::agent_text::filter::Relation;
    use eden_client::target_bar::relation;
    let own = identity(0x3000_0001, AgentKind::from_wire(1), 5);
    let mut ui = WorldUi::default();
    ui.set_own_team_token(0);
    ui.set_name_context(super::NameContext {
        own: Some(own),
        ..super::NameContext::default()
    });
    let token = ui.name_context.own.map(|o| o.team_token).expect("own");
    assert_eq!(token, 5, "a zero 242 keeps the agent's token");
    ui.set_own_team_token(9);
    ui.set_name_context(super::NameContext {
        own: Some(own),
        ..super::NameContext::default()
    });
    let token = ui.name_context.own.map(|o| o.team_token).expect("own");
    assert_eq!(relation(0x7777, token, 0x2000_0010, 0), Relation::Enemy);
    assert_eq!(relation(9, token, 0x2000_0010, 0x30), Relation::Ally);
}

/// An agent of the session's table that is not drawn still joins the targeting
/// pool with its record, so a ground item's click finds it as an item (the
/// client's item exists without a model). Fails without the table loop in
/// `Targeting::snapshot`.
#[test]
fn an_undrawn_ground_item_is_still_a_world_target() {
    use eden_client::agent_stats::AgentStats;
    use eden_client::world_action::TargetKind;

    use super::targeting::Targeting;

    let own = tag_agent(1, [0.0, 0.0, 0.0]);
    let view = super::TagView {
        table: vec![eden_base::world_types::TableAgent {
            id: 25,
            position: [40.0, 0.0],
            player: false,
        }],
        ..tag_view(Some(1), vec![own])
    };
    let identities = [
        (1, identity(0x3000_0001, AgentKind::Living, 7)),
        (25, identity(0x44, AgentKind::Item, 0)),
    ]
    .into();
    let mut targeting = Targeting::default();
    targeting.snapshot(Some(&view), &identities, &AgentStats::default(), Some(1));
    assert_eq!(targeting.world_target(25, false), Some(TargetKind::Item));
}

/// The XP bar's "Spend Attribute Points" button opens
/// the Skills and Attributes window, and a second click leaves it open (show, not
/// toggle). Fails when the click only clears the flag.
#[test]
fn the_level_up_button_opens_the_skills_window() {
    use eden_link::game::ItemMessage;
    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    ui.hud.xp_bar_mut().pump(&ItemMessage::PlayerStatInit {
        values: [1; eden_client::player_stats::STATS],
    });
    ui.hud.xp_bar_mut().frame(&mut tree, None);
    let button = ui.hud.xp_bar_mut().level_up_button().expect("the button");
    assert!(!ui.skills.is_open());
    ui.on_notify(&mut tree, &mut res, Notify::Activated(button));
    assert!(ui.skills.is_open(), "opened");
    ui.on_notify(&mut tree, &mut res, Notify::Activated(button));
    assert!(ui.skills.is_open(), "still open");
}

/// While a cinematic plays the one gate (`cinematic_playing`) hides every game
/// control, the cinematic's layer and skip button stay, and its end shows the
/// controls as they were. Fails when the gate is not applied in `after_input`
/// (the window still shown).
#[test]
fn a_cinematic_hides_the_game_controls_and_its_end_restores_them() {
    use eden_link::game::CinematicMessage;
    use eden_ui::game::{FrameSpec, Rect};

    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    let root = tree.root();
    let window = tree.add(
        root,
        FrameSpec::new(
            Rect::new(0.0, 0.0, 200.0, 100.0),
            Box::new(eden_ui::game::widgets::panel::Panel::new(0, None)),
        ),
    );
    let closed = tree.add(
        root,
        FrameSpec::new(
            Rect::new(300.0, 0.0, 200.0, 100.0),
            Box::new(eden_ui::game::widgets::panel::Panel::new(0, None)),
        ),
    );
    tree.set_visible(closed, false);
    let cam = ([0.0; 3], [1.0, 0.0, 0.0], 1.0);
    let start = vec![
        CinematicMessage::Script {
            bytes: super::cinematic::shot_invented(),
        },
        CinematicMessage::Script { bytes: Vec::new() },
        CinematicMessage::Play,
        CinematicMessage::ActivateChain { chain: 1 },
    ];
    ui.pump_cinematic(&mut tree, start, cam);
    ui.after_input(&mut tree, &mut res);
    assert!(ui.cinematic_playing());
    assert!(!tree.shown(window), "a game control is hidden");
    // The root's other children: the cinematic's layer and skip button,
    // and the HUD's StartMenuBar (a game control).
    let others: Vec<_> = tree
        .children(root)
        .iter()
        .copied()
        .filter(|&f| f != window && f != closed)
        .collect();
    let (controls, own): (Vec<_>, Vec<_>) =
        others.into_iter().partition(|&f| tree.code(f).is_some());
    assert_eq!(own.len(), 2, "the layer and the skip button");
    assert!(
        own.iter().all(|&f| tree.shown(f)),
        "the cinematic's frames stay"
    );
    assert!(!controls.is_empty() && controls.iter().all(|&f| !tree.shown(f)));
    // `254 Abort` ends it at the next advance (its lists cleared).
    ui.pump_cinematic(&mut tree, vec![CinematicMessage::Abort], cam);
    ui.after_input(&mut tree, &mut res);
    assert!(!ui.cinematic_playing());
    assert!(tree.shown(window), "shown again at the end");
    assert!(!tree.shown(closed), "a window closed before stays closed");
    assert!(controls.iter().all(|&f| tree.shown(f)), "the HUD's back");
}

/// The Armory's doll takes its agent's links (the items in hand, previews
/// included), as the Inventory doll does.
#[test]
fn the_armory_doll_takes_the_links() {
    use eden_client::agent_model::link::{LinkedItem, Links};
    let res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    let mut links: Links = Default::default();
    links[1] = Some(LinkedItem {
        slot: 0,
        file_id: 1234,
        item_type: 0x1a,
        dye: eden_client::agent_model::ground_item::ItemDye {
            color: 0,
            flags: 0,
            material: 0,
        },
    });
    let _ = ui.armory_frame(&mut tree, None, (None, links));
    assert_eq!(ui.armory_doll.wanted_links, links);
}

/// The Titles page is built once per frame: two builds reading different sexes
/// would re-make and release every row's wire before it could land. Fails when
/// the second frame's wires differ.
#[test]
fn the_titles_page_keeps_its_wires_across_frames() {
    let mut res = res();
    let mut tree = tree(&res);
    let mut service = eden_client::ui_strings::StringService::unavailable();
    let mut ui = WorldUi::default();
    ui.skills.open_hero_shot(&mut tree, (Some(7), Vec::new()));
    ui.skills.select_hero_page(&mut tree, 1);
    ui.titles.open_shot();
    ui.controlled_sex = 1;
    let mut frames = Vec::new();
    for _ in 0..2 {
        ui.frame(&mut tree, &mut res, &mut service, None);
        ui.hud_frame(
            &mut tree,
            &mut service,
            None,
            &std::collections::BTreeMap::new(),
        );
        frames.push(ui.titles.wires().to_vec());
    }
    assert!(!frames[0].is_empty(), "the ranked rows submit their names");
    assert_eq!(frames[0], frames[1], "the second frame keeps the wires");
}

/// The doll shot's `EDEN_DOLL_WORN` takes a whole appearance
/// word and a piece's dye (`item@color.material`); `EDEN_DOLL_HELD` places
/// a headpiece (equip slot 4) on link 2, as the world links a non-composite
/// head item.
#[test]
fn the_doll_shot_takes_an_appearance_word_dyes_and_a_headpiece() {
    use eden_client::agent_model::AgentKind;
    use eden_client::agent_model::link::LINK_2;
    let kind = super::shot_names::doll_worn_kind("0x946a468f:477@9.8,478").expect("reads");
    let AgentKind::Player { appearance, worn } = kind else {
        panic!("a player");
    };
    assert_eq!(appearance, 0x946a_468f);
    assert_eq!(worn.len(), 2);
    assert_eq!(worn[0].item_id, 477);
    assert_eq!(
        worn[0].dye,
        Some(eden_client::PieceDye {
            color: 9,
            material: 8
        })
    );
    assert_eq!(worn[1].item_id, 478);
    assert!(super::shot_names::doll_worn_kind("0xzz:477").is_none());
    let links = eden_client::agent_model::link::figure_links(
        &super::shot_names::doll_held_slots("0:0,0:0,0:0,0:0,16:0xd181").expect("reads"),
    );
    let head = links[LINK_2].expect("the headpiece is linked");
    assert_eq!((head.slot, head.file_id), (4, 0xd181));
}

/// The remembered bar name is the one `bar_name` builds, for
/// a player, and is built again when the name, the number or the switch
/// changes. Catches a stale memo (a new number or name keeping the old bar
/// name).
#[test]
fn a_remembered_bar_name_follows_its_name_number_and_switch() {
    use eden_client::agent_text::names::player_name;
    use eden_client::qol::party_names::{PartyNamePrefs, bar_name};
    let on = PartyNamePrefs {
        player_numbers: true,
        ..PartyNamePrefs::default()
    };
    let name = |s: &str| player_name(&s.encode_utf16().collect::<Vec<_>>()).expect("a name");
    let (ann, bea) = (name("Ann"), name("Bea"));
    let mut memo = std::collections::HashMap::new();
    let mut got = |player, switches, text| {
        super::frame::bar_name_cached(&mut memo, (7, Some(player)), switches, text, |_| None)
    };
    let want = |player, (prefs, here), text| bar_name(prefs, here, Some(player), text, |_| None);
    for (player, switches, text) in [
        (3, (on, true), &ann),
        (3, (on, true), &ann),
        (4, (on, true), &ann),
        (4, (on, true), &bea),
        (4, (on, false), &bea),
        (4, (on, true), &bea),
    ] {
        assert_eq!(got(player, switches, text), want(player, switches, text));
    }
}

/// The own-token override does not write the records map; the controlled
/// agent's record reads it through `name_identity`, any other record as built.
/// Fails when `name_identity` lacks the override.
#[test]
fn the_own_token_override_leaves_the_records_unwritten() {
    use eden_link::game::PartyEvent;
    let record = |token| identity(0x3000_0001, AgentKind::from_wire(1), token);
    let res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    ui.party_host.pump(
        &mut tree,
        vec![eden_feeds::party_feed::PartyFeedItem::Event(
            PartyEvent::Controlled(7),
        )],
    );
    ui.set_own_team_token(9);
    let mut identities = std::collections::BTreeMap::new();
    identities.insert(7, record(5));
    identities.insert(8, record(5));
    ui.set_name_context(super::NameContext {
        own: Some(record(5)),
        identities: std::rc::Rc::new(identities),
        ..super::NameContext::default()
    });
    assert_eq!(ui.name_context.identities[&7].team_token, 5, "unwritten");
    assert_eq!(ui.name_identity(7).map(|i| i.team_token), Some(9));
    assert_eq!(ui.name_identity(8).map(|i| i.team_token), Some(5));
    assert_eq!(ui.name_context.own.map(|o| o.team_token), Some(9));
}

/// `405` in the feed is the new instance for every host that keeps things per
/// agent: the Skills window forgets the last one's player until this one's
/// `34`. **Fails if** the reset is not wired to `405`.
#[test]
fn a_new_instance_forgets_the_last_ones_player() {
    use eden_feeds::party_feed::PartyFeedItem;
    use eden_link::game::{PartyEvent, SkillBits, SkillMessage};
    let named = |agent| PartyFeedItem::Event(PartyEvent::Controlled(agent));
    let learned = |bits| {
        vec![SkillMessage::CharacterLearned(
            SkillBits::from_words(vec![bits]).expect("one word"),
        )]
    };
    let res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    ui.pump_party(vec![named(7)], None, &mut tree);
    ui.pump_skills(learned(1 << 3), &mut tree);
    assert_eq!(ui.party_host.reported_player(), Some(7));
    assert_eq!(ui.skills.player_learned(), Some(vec![3]));

    let load = PartyFeedItem::ServerTime { filetime: 0 };
    ui.pump_party(vec![load], None, &mut tree);
    assert_eq!(ui.party_host.reported_player(), None);
    assert_eq!(ui.skills.player_learned(), None);
    ui.pump_skills(learned(1 << 5), &mut tree);
    ui.pump_party(vec![named(9)], None, &mut tree);
    assert_eq!(ui.party_host.reported_player(), Some(9));
    assert_eq!(ui.skills.player_learned(), Some(vec![5]));
}

/// A full shot run: a new page starts from the placements the run began
/// with, as a page shot alone; the page's own later levels keep what it
/// moved. Fails without `reset_shot_places` in `open_shot_page`.
#[test]
fn a_shot_page_starts_from_the_runs_first_placements() {
    use eden_ui::game::WindowKey;
    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    let page = |ui: &WorldUi, name: &str| {
        ui.shot_pages()
            .iter()
            .position(|&p| p == name)
            .unwrap_or_else(|| panic!("no shot page {name}"))
    };
    let key = WindowKey(1);
    let (alcohol, pcons) = (page(&ui, "alcohol"), page(&ui, "pcons"));
    ui.shot_page(&mut tree, &mut res, alcohol);
    let first = tree.placements().clone();
    // A page moves something (a drag, a resize).
    tree.set_column_width(key, 1, Some(50.0));
    ui.shot_page(&mut tree, &mut res, alcohol);
    assert_eq!(
        tree.column_width(key, 1),
        Some(50.0),
        "the page's next level keeps it"
    );
    ui.shot_page(&mut tree, &mut res, pcons);
    assert_eq!(
        tree.column_width(key, 1),
        None,
        "the next page starts afresh"
    );
    assert_eq!(tree.placements(), &first);
}

/// A full shot run: each page's windows go when the next page opens, so a
/// page shows only its own. A HUD page's (the weather editor, `hud::shot`),
/// a page filled by `shot_names` (the Hint window) and the `PvP` equipment
/// window each closed by a page of another kind. Fails when the HUD pages'
/// close, the named pages' close or the inventory's close is left out of
/// `close_shot_pages`.
#[test]
fn a_shot_page_leaves_no_window_for_the_next() {
    let mut res = res();
    let mut tree = tree(&res);
    let mut ui = WorldUi::default();
    let mut service = eden_client::ui_strings::StringService::unavailable();
    let root = tree.root();
    let page = |ui: &WorldUi, name: &str| {
        ui.shot_pages()
            .iter()
            .position(|&p| p == name)
            .unwrap_or_else(|| panic!("no shot page {name}"))
    };
    let weather = page(&ui, "hud_weather_editor");
    ui.shot_page(&mut tree, &mut res, weather);
    assert!(tree.find_child_by_name(root, "EdenWeatherEditor").is_some());
    let pvp = page(&ui, "pvp_item");
    ui.shot_page(&mut tree, &mut res, pvp);
    assert!(
        tree.find_child_by_name(root, "EdenWeatherEditor").is_none(),
        "the weather editor closed"
    );
    assert!(tree.find_child_by_name(root, "PvpItemCreate").is_some());
    let hint = page(&ui, "hud_hint");
    ui.shot_page(&mut tree, &mut res, hint);
    ui.hints_frame(&mut tree, &mut res, &mut service);
    assert!(
        tree.find_child_by_name(root, "PvpItemCreate").is_none(),
        "the PvP equipment window closed"
    );
    assert!(tree.find_child_by_name(root, "Hint").is_some());
    let alcohol = page(&ui, "alcohol");
    ui.shot_page(&mut tree, &mut res, alcohol);
    ui.hints_frame(&mut tree, &mut res, &mut service);
    assert!(
        tree.find_child_by_name(root, "Hint").is_none(),
        "the hint closed"
    );
}

/// A text language chosen in the world (F8 or the Options window) is asked
/// for the login server once.
#[test]
fn a_changed_language_is_asked_for_the_login_server_once() {
    let mut ui = WorldUi::default();
    let mut asked = || -> Vec<u32> {
        let requests = ui.take_requests().into_iter();
        let told = requests.filter_map(|r| match r {
            WorldRequest::Language(language) => Some(language),
            _ => None,
        });
        let told = told.collect();
        ui.options
            .set_language(eden_client::ui_strings::Language(3));
        told
    };
    assert_eq!(asked(), []);
    assert_eq!(asked(), [3]);
    assert_eq!(asked(), []);
}
