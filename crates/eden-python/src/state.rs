//! What a script sees of a frame, and what it may ask for.
//!
//! No names and no chat are in it.

use crate::{Error, Json, object};

/// The map.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Map {
    /// The map id (`GW::Constants::MapID`).
    pub id: u32,
    /// An outpost, not an explorable area.
    pub outpost: bool,
    /// The player observes a match.
    pub observing: bool,
    /// Milliseconds in this instance.
    pub uptime: u32,
    /// The area's flags; `None`: not known, and then no script runs.
    pub flags: Option<u32>,
    /// A cinematic plays.
    pub cinematic: bool,
    /// The map's edges: low x, low y, high x, high y.
    pub rect: Option<[f32; 4]>,
    /// The area's two places on the world map (`AreaInfo::icon_start_x` on).
    pub icons: Option<[u32; 8]>,
}

/// The camera the last frame was drawn with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Where it is.
    pub eye: [f32; 3],
    /// What it looks at.
    pub target: [f32; 3],
    /// The field of view from top to bottom, radians.
    pub fov: f32,
}

/// The player's own character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Me {
    /// Its agent.
    pub agent: u32,
    /// Its player number.
    pub player: u32,
}

/// The player's party.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Party {
    /// Hard mode.
    pub hard_mode: bool,
    /// Each player's number and flags (1 connected, 2 ticked).
    pub players: Vec<(u32, u32)>,
}

/// What only a living agent has.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Living {
    /// The game's allegiance, 1 ally to 6 NPC; `None`: not known yet.
    pub allegiance: Option<u8>,
    /// Health, a fraction of the maximum.
    pub hp: f32,
    /// The maximum, 0 when unknown (the game sends it for few agents).
    pub max_hp: u32,
    /// The status word (dead, hexed...).
    pub status: u32,
    /// The level.
    pub level: u32,
    /// The team's colour.
    pub team: u8,
    /// Health a second, a fraction of the maximum.
    pub regen: f32,
    /// The skill it casts; 0 for none.
    pub skill: u32,
    /// Its professions, primary first; 0 while not known.
    pub professions: (u8, u8),
    /// Energy: a fraction of the maximum, the maximum and the fraction a
    /// second; `None` where the game does not send it.
    pub energy: Option<(f32, u32, f32)>,
    /// What it does and the weapon it holds, in the game's numbers; `None`
    /// while it is not drawn.
    pub state: Option<(u32, u8)>,
    /// Whether it glows as a boss.
    pub boss: bool,
    /// The dagger combo state the player holds on it.
    pub combo: u8,
    /// Its attack interval and modifier; `None` until the game tells.
    pub attack: Option<(f32, f32)>,
}

/// An agent's kind.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AgentKind {
    /// A player, NPC, foe, hero or pet.
    Living(Living),
    /// A chest, a signpost...
    Gadget,
    /// An item on the ground.
    Item,
}

/// One agent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Agent {
    /// The agent id.
    pub id: u32,
    /// The type-tagged model id; for an item its item id.
    pub model: u32,
    /// The kind.
    pub kind: AgentKind,
    /// Where it stands.
    pub at: [f32; 2],
    /// On which plane.
    pub plane: u32,
    /// The ground's height, when known.
    pub z: Option<f32>,
    /// Facing, radians.
    pub facing: f32,
    /// Velocity, units a second.
    pub velocity: [f32; 2],
    /// It is walking.
    pub moving: bool,
    /// The width and height of its model's box; `None` while it is not drawn.
    pub size: Option<[f32; 2]>,
}

/// The game in one frame.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    /// Milliseconds, the same all through the frame.
    pub tick: u64,
    /// The scripts' chat commands the player typed.
    pub typed: Vec<String>,
    /// What agents did since the last frame: the feed, then its four numbers.
    pub events: Vec<(char, [u32; 4])>,
    /// The map.
    pub map: Map,
    /// The camera.
    pub camera: Option<Camera>,
    /// The player's character, once the map named it.
    pub me: Option<Me>,
    /// The party, once known.
    pub party: Option<Party>,
    /// Every agent in sight.
    pub agents: Vec<Agent>,
}

impl State {
    /// What `adapter/eden_boot.py` reads.
    pub(crate) fn json(&self) -> Json {
        let map = &self.map;
        object! {
            "tick": i64::try_from(self.tick).unwrap_or(i64::MAX),
            "typed": Json::list(self.typed.iter().map(String::as_str)),
            "events": Json::list(self.events.iter().map(|(feed, numbers)| {
                let mut row = vec![Json::from(feed.to_string())];
                row.extend(numbers.iter().map(|&number| Json::from(number)));
                Json::List(row)
            })),
            "map": object! {
                "id": map.id,
                "outpost": map.outpost,
                "observing": map.observing,
                "uptime": map.uptime,
                "flags": map.flags,
                "cinematic": map.cinematic,
                "rect": map.rect.map(Vec::from),
                "icons": map.icons.map(Vec::from),
            },
            "camera": self.camera.map(|camera| object! {
                "eye": camera.eye,
                "target": camera.target,
                "fov": camera.fov,
            }),
            "me": self.me.map(|me| object! { "agent": me.agent, "player": me.player }),
            "party": self.party.as_ref().map(|party| object! {
                "hard_mode": party.hard_mode,
                "players": Json::list(party.players.iter().map(|&(player, flags)| [player, flags])),
            }),
            "agents": Json::list(self.agents.iter().map(Agent::json)),
        }
    }
}

impl Agent {
    fn json(&self) -> Json {
        let mut fields = vec![
            ("id", self.id.into()),
            ("model", self.model.into()),
            ("x", self.at[0].into()),
            ("y", self.at[1].into()),
            ("plane", self.plane.into()),
            ("z", self.z.into()),
            ("facing", self.facing.into()),
            ("vx", self.velocity[0].into()),
            ("vy", self.velocity[1].into()),
            ("moving", self.moving.into()),
            ("size", self.size.map(Vec::from).into()),
        ];
        let kind = match self.kind {
            AgentKind::Living(living) => {
                fields.extend([
                    ("allegiance", living.allegiance.into()),
                    ("hp", living.hp.into()),
                    ("max_hp", living.max_hp.into()),
                    ("status", living.status.into()),
                    ("level", living.level.into()),
                    ("team", living.team.into()),
                    ("regen", living.regen.into()),
                    ("skill", living.skill.into()),
                    ("primary", living.professions.0.into()),
                    ("secondary", living.professions.1.into()),
                    (
                        "state",
                        living
                            .state
                            .map(|(state, weapon)| Json::List(vec![state.into(), weapon.into()]))
                            .into(),
                    ),
                    ("boss", living.boss.into()),
                    ("combo", living.combo.into()),
                    (
                        "attack",
                        living
                            .attack
                            .map(|(every, modifier)| {
                                Json::List(vec![every.into(), modifier.into()])
                            })
                            .into(),
                    ),
                    (
                        "energy",
                        living
                            .energy
                            .map(|(now, max, regen)| {
                                Json::List(vec![now.into(), max.into(), regen.into()])
                            })
                            .into(),
                    ),
                ]);
                "living"
            }
            AgentKind::Gadget => "gadget",
            AgentKind::Item => "item",
        };
        fields.push(("kind", kind.into()));
        Json::Map(fields)
    }
}

/// What a script asks Eden to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    /// Walk to a point, as a click on the ground.
    Move([f32; 2]),
    /// Any other action: its name and what it takes, as `eden_state.order` wrote it.
    Do(String, Vec<String>),
}

impl Order {
    /// One line of `eden_boot.frame`'s answer.
    #[cfg_attr(not(windows), allow(dead_code, reason = "scripts run on Windows only"))]
    pub(crate) fn parse(line: &str) -> Result<Self, Error> {
        let mut words = line.split('\t');
        let name = words.next().unwrap_or_default();
        let words: Vec<String> = words.map(str::to_owned).collect();
        if name != "move" {
            return Ok(Self::Do(name.to_owned(), words));
        }
        let numbers: Option<Vec<f32>> = words
            .iter()
            .map(|w| w.parse().ok().filter(|n: &f32| n.is_finite()))
            .collect();
        match numbers.as_deref() {
            Some(&[x, y]) => Ok(Self::Move([x, y])),
            _ => Err(Error::Adapter(format!("unreadable order {line:?}"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Agent, AgentKind, Living, Map, Me, Order, Party, State};

    #[test]
    fn a_state_is_written_as_the_adapter_reads_it() {
        let state = State {
            tick: 7,
            typed: Vec::new(),
            events: vec![('n', [60, 10, 0, 5])],
            map: Map {
                id: 148,
                outpost: true,
                observing: false,
                uptime: 90,
                flags: None,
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
                players: vec![(3, 1), (4, 0)],
            }),
            agents: vec![Agent {
                id: 10,
                model: 5,
                kind: AgentKind::Living(Living {
                    allegiance: None,
                    hp: 0.5,
                    max_hp: 480,
                    status: 16,
                    level: 20,
                    team: 0,
                    regen: 0.0,
                    skill: 0,
                    professions: (1, 2),
                    energy: None,
                    state: Some((68, 7)),
                    boss: false,
                    combo: 0,
                    attack: None,
                }),
                at: [1.5, -2.0],
                plane: 0,
                z: None,
                facing: 0.0,
                velocity: [0.0, 0.0],
                moving: false,
                size: Some([24.0, 72.5]),
            }],
        };
        assert_eq!(
            state.json().to_string(),
            concat!(
                r#"{"tick":7,"typed":[],"events":[["n",60,10,0,5]],"map":{"id":148,"outpost":true,"observing":false,"uptime":90,"#,
                r#""flags":null,"cinematic":false,"rect":null,"icons":null},"camera":null,"#,
                r#""me":{"agent":10,"player":3},"#,
                r#""party":{"hard_mode":false,"players":[[3,1],[4,0]]},"#,
                r#""agents":[{"id":10,"model":5,"x":1.5,"y":-2,"plane":0,"#,
                r#""z":null,"facing":0,"vx":0,"vy":0,"moving":false,"size":[24,72.5],"allegiance":null,"#,
                r#""hp":0.5,"max_hp":480,"status":16,"level":20,"team":0,"regen":0,"skill":0,"#,
                r#""primary":1,"secondary":2,"state":[68,7],"boss":false,"combo":0,"attack":null,"energy":null,"kind":"living"}]}"#
            )
        );
    }

    #[test]
    fn orders_are_read_and_others_refused() {
        assert_eq!(
            Order::parse("move\t1.5\t-20.0").expect("an order"),
            Order::Move([1.5, -20.0])
        );
        assert_eq!(
            Order::parse("travel\t55").expect("an order"),
            Order::Do("travel".to_owned(), vec!["55".to_owned()])
        );
        for wrong in ["move", "move\t1", "move\tnan\t2", "move\t1\tx"] {
            assert!(Order::parse(wrong).is_err(), "{wrong:?}");
        }
    }
}
