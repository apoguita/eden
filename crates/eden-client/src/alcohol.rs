//! GWToolbox's Alcohol widget (`AlcoholWidget.cpp`): the drunk level and
//! the time it has left, kept from `StoC 107 DrinkingIntoxication(level,
//! drink)` (GWCA's `PostProcess {level, tint}`) and the Drunkard
//! title's points. Local only in Eden: nothing is sent.
//!
//! | Here | GWToolbox (`origin/dev` `090f4ef59`, `GWToolboxdll/Widgets/AlcoholWidget.cpp`) |
//! |---|---|
//! | [`AlcoholTracker::map_frame`] | `Update` :70 (a map change clears everything; once loaded, the title's points are the base) |
//! | [`AlcoholTracker::drink`] | `AlcUpdate` :87 (the post-process callback) |
//! | [`AlcoholTracker::points_gained`] | `GetAlcoholTitlePointsGained` :62 (`u32` arithmetic) |
//! | [`AlcoholTracker::title_full`] / [`AlcoholTracker::title_fast`] | `GetAlcoholTitlePoints` :49 (`world->titles[Drunkard].current_points`, 0 without a row) |
//! | [`AlcoholTracker::display`] | `Draw` :126 (explorable only; the time left; a lapsed timer clears the level, "the game won't send through the signal") |
//! | [`timer_text`] | `Draw` :165 (`"%1ld:%02ld"`) |
//! | [`AlcoholTracker::level`] | `GetAlcoholLevel` :82 (the Pcons window's alcohol rule, `Pcons.cpp` :807) |
//!
//! The rules (`AlcUpdate`): a drink-8 level 5 message is Pahnai Salad
//! and ignored (:90). Every other message takes the title's points gained
//! since the last one (:93). Drink 6 is both Krytan Brandy and a
//! lunar fortune: a level 5 that jumped past level 4, or a second level 5
//! with no points gained, is the lunar and ignored (alcohol climbs 1 → 5,
//! a lunar dives in at 5; :95–:107). A higher level adds 60 s per level to
//! what is left (:109–:118); the same or a lower level restarts at 60 s per
//! level (:119–:122).
//!
//! The drink values 6 and 8 are GWToolbox's numbers. The Drunkard title's id 7 is
//! GWCA's `TitleID::Drunkard` (`client_ids`).
//!
//! Eden's divergence: the clock is the caller's whole seconds (GWToolbox's
//! `time(nullptr)`), so tests are deterministic; a negative time left shows
//! as `0:00` (GWToolbox prints its one frame of `"%02ld"` of a negative).
//!
//! Source: transcribed from GWToolbox++ `AlcoholWidget.{h,cpp}`
//! (`origin/dev` `090f4ef59`). GWCA names are labels only.

#[cfg(test)]
mod tests;

/// `TitleID::Drunkard` (GWCA `Constants.h`).
pub const DRUNKARD_TITLE: u32 = 7;
/// Seconds of drunkenness per level (`60 * level`, :116 / :120).
pub const SECONDS_PER_LEVEL: i64 = 60;
/// Seconds per minute, for [`timer_text`].
const SECONDS_PER_MINUTE: i64 = 60;
/// Minutes per hour: the timer shows `t / 60 % 60` minutes (:165).
const MINUTES_PER_HOUR: i64 = 60;

/// The drink values GWToolbox tests (`packet->tint`).
pub mod drink {
    /// Krytan Brandy and the lunar fortunes (:95).
    pub const BRANDY_OR_LUNAR: u32 = 6;
    /// Pahnai Salad at level [`super::level::PAHNAI`] (:90).
    pub const PAHNAI_SALAD: u32 = 8;
}

/// The levels GWToolbox tests.
pub mod level {
    /// Pahnai Salad's level (:90).
    pub const PAHNAI: u8 = 5;
    /// The top level: Krytan Brandy's and a lunar's (:98).
    pub const TOP: u8 = 5;
}

/// What a `StoC 107` did ([`AlcoholTracker::drink`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrinkOutcome {
    /// Pahnai Salad: nothing changed, not even the title's base (:90).
    PahnaiSalad,
    /// A lunar fortune at level 5: only the brandy check's state moved
    /// (:103).
    Lunar,
    /// The level and the timer were set.
    Applied,
}

/// The widget's state (`AlcoholWidget`'s members).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AlcoholTracker {
    /// `alcohol_level`.
    level: u8,
    /// `last_alcohol`: when the timer was last set, the caller's seconds.
    last: i64,
    /// `alcohol_time`: seconds queued from [`Self::last`].
    queued: i64,
    /// `prev_packet_tint_6_level`.
    prev_tint6: u8,
    /// `prev_alcohol_title_points`.
    prev_points: u32,
    /// The Drunkard title's row: `None` until a full update made it.
    points: Option<u32>,
    /// `map_id`: the map the base was taken on.
    map: Option<u32>,
}

impl AlcoholTracker {
    /// `GetAlcoholLevel`: the current level (0 sober).
    #[must_use]
    pub const fn level(&self) -> u8 {
        self.level
    }

    /// OURS: the level and the seconds it lasts, for scripts; `(0, 0)` sober.
    #[must_use]
    pub fn lasting(&self, now: i64) -> (u8, i64) {
        let left = self.last.saturating_add(self.queued).saturating_sub(now);
        if self.level == 0 || left <= 0 {
            return (0, 0);
        }
        (self.level, left)
    }

    /// `GetAlcoholTitlePoints`: the Drunkard title's points, 0 with no row.
    #[must_use]
    pub fn title_points(&self) -> u32 {
        self.points.unwrap_or(0)
    }

    /// A full title update (`246`): `title`'s row with `points`.
    pub fn title_full(&mut self, title: u32, points: u32) {
        if title == DRUNKARD_TITLE {
            self.points = Some(points);
        }
    }

    /// A fast title update (`245`): changes a row a full update made (the
    /// title book's rule, `crate::titles::TitleBook::apply`).
    pub fn title_fast(&mut self, title: u32, points: u32) {
        if title == DRUNKARD_TITLE
            && let Some(p) = self.points.as_mut()
        {
            *p = points;
        }
    }

    /// `Update` (:70), each frame: `map` the current map, `loading` while
    /// the instance loads. A new map clears the level and the timer; once
    /// it is loaded the title's points become the base.
    pub fn map_frame(&mut self, map: Option<u32>, loading: bool) {
        if self.map != map {
            self.last = 0;
            self.queued = 0;
            self.level = 0;
            self.prev_tint6 = 0;
            if !loading {
                self.map = map;
                self.prev_points = self.title_points();
            }
        }
    }

    /// `GetAlcoholTitlePointsGained` (:62): the points since the last call,
    /// the base moved to now. `u32` arithmetic, as GWToolbox's (a drop
    /// wraps to a large gain).
    pub fn points_gained(&mut self) -> u32 {
        let current = self.title_points();
        let gained = current.wrapping_sub(self.prev_points);
        self.prev_points = current;
        gained
    }

    /// `AlcUpdate` (:87): a `StoC 107` with `level` and drink `tint`
    /// at `now` (whole seconds).
    pub fn drink(&mut self, level: u8, tint: u32, now: i64) -> DrinkOutcome {
        if tint == drink::PAHNAI_SALAD && level == level::PAHNAI {
            return DrinkOutcome::PahnaiSalad;
        }
        let gained = self.points_gained();
        if tint == drink::BRANDY_OR_LUNAR {
            // A jump past level 4, or a second level 5 with no points: a
            // lunar (:98–:105).
            let jumped = self.prev_tint6 < level::TOP.saturating_sub(1);
            let again = self.prev_tint6 == level::TOP && gained < 1;
            if level == level::TOP && (jumped || again) {
                self.prev_tint6 = level;
                return DrinkOutcome::Lunar;
            }
            self.prev_tint6 = level;
        }
        if level > self.level {
            if self.level != 0 {
                // What was left of the drink going (:113).
                self.queued = self.queued.saturating_add(self.last).saturating_sub(now);
            }
            let added =
                SECONDS_PER_LEVEL.saturating_mul(i64::from(level.saturating_sub(self.level)));
            self.queued = self.queued.saturating_add(added);
        } else {
            self.queued = SECONDS_PER_LEVEL.saturating_mul(i64::from(level));
        }
        self.last = now;
        self.level = level;
        DrinkOutcome::Applied
    }

    /// `Draw` (:126)'s decision at `now`: the seconds left to show, `None`
    /// when the widget draws nothing. Only in an explorable area; with
    /// `only_when_drunk` (`Settings::only_show_when_drunk`), only while
    /// drunk. A lapsed timer clears the level (:144) — but only here, and
    /// only in an explorable area, as GWToolbox's.
    pub fn display(&mut self, now: i64, explorable: bool, only_when_drunk: bool) -> Option<i64> {
        if !explorable {
            return None;
        }
        if only_when_drunk && self.level == 0 {
            return None;
        }
        let mut left = 0;
        if self.level != 0 {
            left = self.last.saturating_add(self.queued).saturating_sub(now);
            if left < 0 {
                self.level = 0;
            }
        }
        if only_when_drunk && left < 0 {
            return None;
        }
        Some(left)
    }
}

/// The timer's text (:165, `"%1ld:%02ld"` of `t / 60 % 60`, `t % 60`); a
/// negative `left` reads `0:00` (Eden's).
#[must_use]
#[allow(
    clippy::integer_division,
    clippy::arithmetic_side_effects,
    reason = "whole minutes of a non-negative count; the divisors are non-zero constants"
)]
pub fn timer_text(left: i64) -> String {
    let left = left.max(0);
    let minutes = left / SECONDS_PER_MINUTE % MINUTES_PER_HOUR;
    let seconds = left % SECONDS_PER_MINUTE;
    format!("{minutes}:{seconds:02}")
}
