//! `AlcoholWidget.cpp`'s rules, one test per rule.

use super::{AlcoholTracker, DRUNKARD_TITLE, DrinkOutcome, drink, timer_text};

/// An ordinary drink's value (not 6 or 8).
const ALE: u32 = 1;
/// The map the tests load.
const MAP: u32 = 0x1c3;
/// Another map.
const OTHER_MAP: u32 = 0x1c4;

/// A tracker on a loaded map with `points` Drunkard points.
fn loaded(points: u32) -> AlcoholTracker {
    let mut t = AlcoholTracker::default();
    t.title_full(DRUNKARD_TITLE, points);
    t.map_frame(Some(MAP), false);
    t
}

#[test]
fn a_drink_sets_sixty_seconds_per_level() {
    let mut t = loaded(0);
    assert_eq!(t.drink(1, ALE, 100), DrinkOutcome::Applied);
    assert_eq!(t.level(), 1);
    assert_eq!(t.display(100, true, false), Some(60));
    assert_eq!(t.display(130, true, false), Some(30));
}

#[test]
fn a_higher_level_adds_to_what_is_left() {
    let mut t = loaded(0);
    t.drink(1, ALE, 100);
    // 20 s later: 40 left, plus 2 levels × 60.
    t.drink(3, ALE, 120);
    assert_eq!(t.level(), 3);
    assert_eq!(t.display(120, true, false), Some(160));
    // The same for scripts, which see sober once it is over.
    assert_eq!(t.lasting(120), (3, 160));
    assert_eq!(t.lasting(280), (0, 0));
}

#[test]
fn the_same_or_lower_level_restarts_the_timer() {
    let mut t = loaded(0);
    t.drink(3, ALE, 100);
    // The level falling: 60 s per level from now, not what was left.
    t.drink(2, ALE, 110);
    assert_eq!(t.level(), 2);
    assert_eq!(t.display(110, true, false), Some(120));
    t.drink(2, ALE, 150);
    assert_eq!(t.display(150, true, false), Some(120));
}

#[test]
fn pahnai_salad_is_ignored_and_keeps_the_points_base() {
    let mut t = loaded(10);
    t.title_fast(DRUNKARD_TITLE, 11);
    assert_eq!(
        t.drink(5, drink::PAHNAI_SALAD, 100),
        DrinkOutcome::PahnaiSalad
    );
    assert_eq!(t.level(), 0);
    // The point the salad did not take is still there for the next drink.
    assert_eq!(t.points_gained(), 1);
}

#[test]
fn drink_eight_below_level_five_is_alcohol() {
    let mut t = loaded(0);
    assert_eq!(t.drink(2, drink::PAHNAI_SALAD, 100), DrinkOutcome::Applied);
    assert_eq!(t.level(), 2);
}

#[test]
fn a_lunar_diving_in_at_level_five_is_ignored() {
    let mut t = loaded(0);
    assert_eq!(t.drink(5, drink::BRANDY_OR_LUNAR, 100), DrinkOutcome::Lunar);
    assert_eq!(t.level(), 0);
    assert_eq!(t.display(100, true, true), None);
}

#[test]
fn brandy_climbing_to_five_counts() {
    let mut t = loaded(0);
    for (level, now) in [(1, 100), (2, 101), (3, 102), (4, 103)] {
        assert_eq!(
            t.drink(level, drink::BRANDY_OR_LUNAR, now),
            DrinkOutcome::Applied
        );
    }
    assert_eq!(
        t.drink(5, drink::BRANDY_OR_LUNAR, 104),
        DrinkOutcome::Applied
    );
    assert_eq!(t.level(), 5);
}

#[test]
fn a_second_level_five_without_points_is_a_lunar() {
    let mut t = loaded(50);
    for (level, now) in [(4, 100), (5, 101)] {
        t.drink(level, drink::BRANDY_OR_LUNAR, now);
    }
    let left = t.display(101, true, false);
    // No title points since: a lunar, nothing changes.
    assert_eq!(t.drink(5, drink::BRANDY_OR_LUNAR, 110), DrinkOutcome::Lunar);
    assert_eq!(t.display(101, true, false), left);
    // With a point gained it is another brandy.
    t.title_fast(DRUNKARD_TITLE, 51);
    assert_eq!(
        t.drink(5, drink::BRANDY_OR_LUNAR, 120),
        DrinkOutcome::Applied
    );
    assert_eq!(t.display(120, true, false), Some(300));
}

#[test]
fn a_fast_update_needs_a_full_row() {
    let mut t = AlcoholTracker::default();
    t.title_fast(DRUNKARD_TITLE, 9);
    assert_eq!(t.title_points(), 0);
    t.title_full(DRUNKARD_TITLE + 1, 9);
    assert_eq!(t.title_points(), 0);
    t.title_full(DRUNKARD_TITLE, 9);
    t.title_fast(DRUNKARD_TITLE, 12);
    assert_eq!(t.title_points(), 12);
}

#[test]
fn a_map_change_clears_and_rebases() {
    let mut t = loaded(10);
    t.drink(3, ALE, 100);
    t.title_fast(DRUNKARD_TITLE, 20);
    // Loading: cleared, the base not yet taken.
    t.map_frame(Some(OTHER_MAP), true);
    assert_eq!(t.level(), 0);
    assert_eq!(t.display(100, true, false), Some(0));
    t.map_frame(Some(OTHER_MAP), false);
    // The base is the points at the load, so nothing was gained.
    assert_eq!(t.points_gained(), 0);
    // The same map again changes nothing.
    t.drink(2, ALE, 200);
    t.map_frame(Some(OTHER_MAP), false);
    assert_eq!(t.level(), 2);
}

#[test]
fn only_explorable_areas_draw_and_expire() {
    let mut t = loaded(0);
    t.drink(1, ALE, 100);
    assert_eq!(t.display(100, false, false), None);
    // Past the time but not explorable: the level stays (Draw returned first).
    assert_eq!(t.display(200, false, false), None);
    assert_eq!(t.level(), 1);
    // In an explorable area the lapsed timer clears it.
    assert_eq!(t.display(200, true, false), Some(-40));
    assert_eq!(t.level(), 0);
    assert_eq!(t.display(201, true, false), Some(0));
}

#[test]
fn only_when_drunk_hides_the_sober_and_the_lapsed() {
    let mut t = loaded(0);
    assert_eq!(t.display(100, true, true), None);
    assert_eq!(t.display(100, true, false), Some(0));
    t.drink(1, ALE, 100);
    assert_eq!(t.display(130, true, true), Some(30));
    assert_eq!(t.display(161, true, true), None);
    assert_eq!(t.level(), 0);
}

#[test]
fn points_gained_wraps_as_unsigned() {
    let mut t = loaded(10);
    t.title_full(DRUNKARD_TITLE, 9);
    assert_eq!(t.points_gained(), u32::MAX);
}

#[test]
fn the_timer_reads_minutes_and_two_digit_seconds() {
    assert_eq!(timer_text(0), "0:00");
    assert_eq!(timer_text(65), "1:05");
    assert_eq!(timer_text(300), "5:00");
    // `t / 60 % 60`: an hour wraps.
    assert_eq!(timer_text(3_605), "0:05");
    assert_eq!(timer_text(-3), "0:00");
}
