//! GWToolbox's Alcohol widget in the world (**OURS**): the link's
//! `107 DrinkingIntoxication` and the Drunkard title's `245` / `246` into
//! `eden_client::alcohol::AlcoholTracker`, the map and instance type each
//! frame, and `eden_ui::game::alcohol::AlcoholWidget` open while the Eden
//! option `EdenAlcoholWidget` is on and the tracker has something to show.
//! Nothing is sent.
//!
//! Eden-original glue; the rules are `eden_client::alcohol`'s.

use std::time::Instant;

use eden_client::agent_text::filter::MissionMap;
use eden_client::alcohol::{AlcoholTracker, DrinkOutcome, timer_text};
use eden_client::options::{EdenPref, OptionsPrefs, PrefId};
use eden_link::game::{CharacterMisc, ItemMessage, TitleMessage};
use eden_ui::game::Tree;
use eden_ui::game::alcohol::{AlcoholView, AlcoholWidget};

/// The shot page's time left: a level-3 drink 40 s in (2:20).
const SHOT_LEFT: i64 = 140;

impl super::WorldUi {
    /// The world's frame step: the Options model and the instance type into
    /// [`AlcoholHost::frame`].
    pub(super) fn alcohol_frame(&mut self, tree: &mut Tree) {
        self.alcohol
            .frame(tree, self.options.prefs(), self.name_context.map);
    }
}

/// The tracker, the widget, the map.
#[derive(Debug)]
pub(crate) struct AlcoholHost {
    tracker: AlcoholTracker,
    widget: Option<AlcoholWidget>,
    /// The clock's zero (GWToolbox's `time(nullptr)` is whole seconds).
    epoch: Instant,
    /// `GW::Map::GetMapID()`: the session's mission.
    mission: Option<u32>,
    /// The shot page's fixed time left (no live clock in a still).
    shot: Option<i64>,
    /// `107`'s `(level, drink)` since [`super::WorldUi::take_drink_post`].
    drinks: Vec<(u8, u32)>,
}

impl Default for AlcoholHost {
    fn default() -> Self {
        Self {
            tracker: AlcoholTracker::default(),
            widget: None,
            epoch: Instant::now(),
            mission: None,
            shot: None,
            drinks: Vec::new(),
        }
    }
}

impl super::WorldUi {
    /// The drinks' post-process override calls since the last take
    /// (`eden_client::post_override::drinking_calls`, `level / 5`): none
    /// while *Post-processing* is off (the client does nothing
    /// before the post-process create); with `EdenPconsHideDrunkEffect` every
    /// drink arrives at amount 0, as GWToolbox's `suppress_drunk_effect`.
    pub fn take_drink_post(&mut self) -> Vec<eden_client::post_override::PostOverrideCall> {
        let drinks = std::mem::take(&mut self.alcohol.drinks);
        drink_post(
            &drinks,
            eden_render::switches::on(eden_world::death_tint::POST_PROCESS_SWITCH),
            self.options
                .prefs()
                .get(PrefId::Eden(EdenPref::PconsHideDrunkEffect))
                != 0,
        )
    }
}

/// [`super::WorldUi::take_drink_post`]'s rule over `drinks`, with the post
/// effects `on` and the drunk effect `suppressed`.
fn drink_post(
    drinks: &[(u8, u32)],
    on: bool,
    suppressed: bool,
) -> Vec<eden_client::post_override::PostOverrideCall> {
    if !on {
        return Vec::new();
    }
    drinks
        .iter()
        .filter_map(|&(level, drink)| {
            let amount = if suppressed {
                0.0
            } else {
                f32::from(level) / 5.0
            };
            eden_client::post_override::drinking_calls(drink, amount)
        })
        .flatten()
        .collect()
}

impl AlcoholHost {
    /// Whole seconds since [`Self::epoch`].
    fn now(&self) -> i64 {
        i64::try_from(self.epoch.elapsed().as_secs()).unwrap_or(i64::MAX)
    }

    /// The session's mission (`GW::Map::GetMapID()`).
    pub(crate) const fn set_mission(&mut self, mission: Option<u32>) {
        self.mission = mission;
    }

    /// The session's mission, for the Pcons window (`super::pcons`).
    pub(crate) const fn mission(&self) -> Option<u32> {
        self.mission
    }

    /// `GetAlcoholLevel`: the Pcons window's alcohol rule reads it
    /// (`Pcons.cpp:807`).
    pub(crate) const fn level(&self) -> u8 {
        self.tracker.level()
    }

    /// OURS: see [`AlcoholTracker::lasting`].
    pub(crate) fn lasting(&self) -> (u8, i64) {
        self.tracker.lasting(self.now())
    }

    /// OURS: the picture of a drink, for a script. The level stays.
    pub(crate) fn picture(&mut self, level: u8, drink: u32) {
        self.drinks.push((level, drink));
    }

    /// One link message: `107` and the Drunkard title's points.
    pub(crate) fn pump(&mut self, m: &ItemMessage) {
        match m {
            ItemMessage::Service(CharacterMisc::Intoxication { level, drink }) => {
                self.drinks.push((*level, *drink));
                let outcome = self.tracker.drink(*level, *drink, self.now());
                if outcome != DrinkOutcome::Applied {
                    tracing::debug!(level, drink, ?outcome, "alcohol: StoC 107 ignored");
                }
            }
            ItemMessage::Title(TitleMessage::UpdateFull { title, inv, .. }) => {
                self.tracker.title_full(*title, inv.points);
            }
            ItemMessage::Title(TitleMessage::UpdateFast { title, points }) => {
                self.tracker.title_fast(*title, *points);
            }
            _ => {}
        }
    }

    /// Each frame (`AlcoholWidget::Update` then `Draw`): `instance` the
    /// instance type (`None`: the viewer's, `super::VIEWER_MAP`). The widget
    /// opens, follows and closes with the option and the tracker's answer.
    pub(crate) fn frame(
        &mut self,
        tree: &mut Tree,
        prefs: &OptionsPrefs,
        instance: Option<MissionMap>,
    ) {
        let instance = instance.unwrap_or(super::VIEWER_MAP);
        let on = |p| prefs.get(PrefId::Eden(p)) != 0;
        self.tracker
            .map_frame(self.mission, instance == MissionMap::Loading);
        let left = if self.shot.is_some() {
            self.shot
        } else if on(EdenPref::AlcoholWidget) {
            self.tracker.display(
                self.now(),
                instance == MissionMap::Explorable,
                on(EdenPref::AlcoholOnlyDrunk),
            )
        } else {
            None
        };
        match (left, self.widget.as_ref()) {
            (Some(left), Some(w)) => w.update(
                tree,
                &AlcoholView {
                    timer: timer_text(left),
                },
            ),
            (Some(left), None) => {
                self.widget = Some(AlcoholWidget::open(
                    tree,
                    &AlcoholView {
                        timer: timer_text(left),
                    },
                ));
            }
            (None, Some(_)) => {
                if let Some(w) = self.widget.take() {
                    w.close(tree);
                }
            }
            (None, None) => {}
        }
    }

    /// The shot page: the widget at a fixed [`SHOT_LEFT`].
    pub(crate) fn open_shot(&mut self, tree: &mut Tree) {
        self.close(tree);
        self.shot = Some(SHOT_LEFT);
        self.widget = Some(AlcoholWidget::open(
            tree,
            &AlcoholView {
                timer: timer_text(SHOT_LEFT),
            },
        ));
    }

    /// Closes the widget (a shot page's reset).
    pub(crate) fn close(&mut self, tree: &mut Tree) {
        self.shot = None;
        if let Some(w) = self.widget.take() {
            w.close(tree);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test fixtures")]

    use super::*;
    use eden_client::alcohol::DRUNKARD_TITLE;
    use eden_ui::game::scale::{ScaleInputs, UiScale, UiScaleLevel};

    fn tree() -> Tree {
        Tree::new(UiScale {
            inputs: ScaleInputs {
                level: UiScaleLevel::Normal,
                text_adjust: 0,
                dpi_step: 0,
                language: 0,
            },
            chrome: 1.0,
            px_per_unit: 1.0,
            font_unit: 1.0,
            screen: [1280.0, 800.0],
            device: [1280, 800],
        })
    }

    fn prefs(shown: bool) -> OptionsPrefs {
        let mut p = OptionsPrefs::default();
        p.set(PrefId::Eden(EdenPref::AlcoholWidget), u32::from(shown));
        p
    }

    fn drink(level: u8) -> ItemMessage {
        ItemMessage::Service(CharacterMisc::Intoxication { level, drink: 1 })
    }

    fn open(host: &AlcoholHost, tree: &Tree) -> bool {
        host.widget.is_some()
            && tree
                .find_child_by_name(tree.root(), eden_ui::game::alcohol::FRAME_NAME)
                .is_some()
    }

    #[test]
    fn the_option_and_the_instance_open_the_widget() {
        let mut tree = tree();
        let mut host = AlcoholHost::default();
        host.set_mission(Some(1));
        // Off by default (GWToolbox's widgets are hidden by default).
        let explorable = Some(MissionMap::Explorable);
        host.frame(&mut tree, &OptionsPrefs::default(), explorable);
        assert!(!open(&host, &tree));
        host.frame(&mut tree, &prefs(true), explorable);
        assert!(open(&host, &tree));
        // An outpost hides it.
        host.frame(&mut tree, &prefs(true), Some(MissionMap::Outpost));
        assert!(!open(&host, &tree));
    }

    #[test]
    fn a_drink_reaches_the_tracker_and_the_title_its_base() {
        let mut tree = tree();
        let mut host = AlcoholHost::default();
        host.set_mission(Some(1));
        host.pump(&ItemMessage::Title(TitleMessage::UpdateFast {
            title: DRUNKARD_TITLE,
            points: 3,
        }));
        host.frame(&mut tree, &prefs(true), Some(MissionMap::Explorable));
        host.pump(&drink(2));
        assert_eq!(host.tracker.level(), 2);
        host.frame(&mut tree, &prefs(true), Some(MissionMap::Explorable));
        let w = host.widget.as_ref().unwrap();
        // 120 s (a second may tick between the drink and the frame).
        let timer = w.timer(&mut tree).unwrap();
        assert!(timer == "2:00" || timer == "1:59", "{timer}");
        // A new map clears it.
        host.set_mission(Some(2));
        host.frame(&mut tree, &prefs(true), Some(MissionMap::Loading));
        assert_eq!(host.tracker.level(), 0);
    }

    /// A drink reaches the override at `level / 5`; suppressed it arrives
    /// sober (a revert); with post effects off nothing is called.
    #[test]
    #[allow(clippy::assert_is_empty, reason = "test fixtures")]
    fn a_drink_drives_the_post_override_unless_suppressed_or_post_off() {
        use eden_client::post_override::{PostOverrideCall, drinking_calls};
        let mut host = AlcoholHost::default();
        host.pump(&drink(3));
        assert_eq!(host.drinks, vec![(3, 1)]);
        assert_eq!(
            drink_post(&host.drinks, true, false),
            drinking_calls(1, 0.6).expect("kind 1")
        );
        assert_eq!(
            drink_post(&host.drinks, true, true),
            vec![PostOverrideCall::Revert { seconds: 1.0 }]
        );
        assert!(drink_post(&host.drinks, false, false).is_empty());
    }
}
