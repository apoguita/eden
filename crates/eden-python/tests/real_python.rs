//! The real Python and the unchanged `Py4GW` Reforged, on an invented map.
//!
//! ```text
//! EDEN_TEST_PYTHON=<Python 3.13 folder> EDEN_TEST_REFORGED=<Reforged folder> \
//!     cargo test -p eden-python -- --ignored
//! ```
//!
//! `Py4GW` keeps settings in the Reforged folder: give it a copy.
#![cfg(windows)]

use std::path::{Path, PathBuf};

use eden_python::{
    Agent, AgentKind, Config, Living, Map, Me, Order, Party, Player, Screen, Scripts, State, World,
};

/// Flat ground.
struct Flat;

impl World for Flat {
    fn planes(&self) -> u32 {
        1
    }
    fn ground(&self, _: [f32; 2], plane: u32) -> Option<f32> {
        (plane == 0).then_some(0.0)
    }
    fn ray(&self, _: [f32; 3], _: [f32; 3]) -> Option<[f32; 3]> {
        None
    }
    fn cells(&self, _: u32) -> Vec<[f32; 6]> {
        Vec::new()
    }
    fn ask(&self, question: &str) -> Option<String> {
        // The script waits for its party.
        (question == "party").then(|| {
            concat!(
                r#"{"id":1,"players":[{"player":3,"agent":10,"flags":1}],"heroes":[],"#,
                r#""henchmen":[],"others":[],"hard_mode":false,"#,
                r#""hard_mode_unlocked":false,"leader":true,"defeated":false}"#
            )
            .to_owned()
        })
    }
    fn bytes(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
}

fn state(x: f32) -> State {
    State {
        tick: 1000,
        typed: Vec::new(),
        events: Vec::new(),
        map: Map {
            id: 148,
            outpost: true,
            observing: false,
            uptime: 5000,
            flags: Some(0),
            cinematic: false,
            rect: None,
            icons: None,
        },
        camera: None,
        me: Some(Me {
            agent: 10,
            player: 3,
        }),
        party: Some(Party {
            hard_mode: false,
            players: vec![(3, 1)],
        }),
        agents: vec![Agent {
            id: 10,
            model: 0x3000_0003,
            kind: AgentKind::Living(Living {
                allegiance: Some(1),
                hp: 1.0,
                max_hp: 480,
                status: 0,
                level: 20,
                team: 0,
                regen: 0.0,
                skill: 0,
                professions: (1, 0),
                energy: None,
                state: None,
                boss: false,
                combo: 0,
                attack: None,
            }),
            at: [x, 50.0],
            plane: 0,
            z: None,
            facing: 0.0,
            velocity: [0.0, 0.0],
            moving: false,
            size: None,
        }],
    }
}

#[test]
#[ignore = "needs 64-bit Python 3.13 and a Py4GW Reforged folder"]
fn the_first_script_walks() {
    let folder = |name: &str| PathBuf::from(std::env::var_os(name).expect(name));
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let console = std::env::temp_dir().join(format!("eden-python-{}.txt", std::process::id()));
    let config = Config {
        home: folder("EDEN_TEST_PYTHON"),
        adapter: here.join("adapter"),
        reforged: folder("EDEN_TEST_REFORGED"),
        script: Some(here.join("scripts").join("first_step.py")),
        widgets: false,
        console: console.clone(),
    };
    let player = Player {
        account: String::new(),
        window: 0,
    };
    let scripts = Scripts::start(&config, &player).expect("Python starts");
    let screen = Screen {
        size: [800.0, 600.0],
        ..Screen::default()
    };
    let frame = |state: Option<&State>| scripts.frame(state, &screen, &Flat);
    assert_eq!(frame(None).expect("no map").orders, []);
    // The script starts a frame or two after the library.
    let orders = (0..5)
        .map(|_| frame(Some(&state(100.0))).expect("a map").orders)
        .find(|orders| !orders.is_empty())
        .unwrap_or_default();
    let text = std::fs::read_to_string(&console).expect("the console file");
    let _left = std::fs::remove_file(&console);
    // Reforged asks for the combat events by itself.
    let events = Order::Do("events".to_owned(), vec!["1".to_owned()]);
    assert_eq!(orders, [events, Order::Move([500.0, 50.0])], "{text}");
    assert!(text.contains("player 10 at 100, 50"), "{text}");
    // Later frames cost little: the library is loaded once.
    let start = std::time::Instant::now();
    for _ in 0..200 {
        let _orders = frame(Some(&state(100.0))).expect("a frame");
    }
    println!("200 frames: {:?}", start.elapsed());
}
