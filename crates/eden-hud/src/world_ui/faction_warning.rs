//! GWToolbox's faction warning (`eden_client::faction_warn`) in the world.
//! Nothing is sent: the warning is a local chat line in the warning colour
//! (GWToolbox's `Log::Warning`).
//!
//! Inputs: the session's mission and instance type; the player's stats
//! (character stat 1, 2, 3, the HUD's `233`/`238` copy); the faction caps from
//! `234`/`235` in the item feed.
//!
//! Eden-original glue; the rules are the module's.

use eden_client::agent_text::filter::MissionMap;
use eden_client::chat::CommType;
use eden_client::eden_text::{EdenText, template};
use eden_client::faction_warn::{FactionState, FactionWarn, Side, Warning, stat};
use eden_client::options::{EdenPref, PrefId};
use eden_client::ui_strings::Language;
use eden_link::game::ItemMessage;
use eden_ui::game::Tree;

/// faction rows of the caps: Kurzick, Luxon.
const KURZICK: usize = 0;
const LUXON: usize = 1;

/// The faction warning's state.
#[derive(Debug, Default)]
pub(crate) struct FactionWarningHost {
    faction: FactionWarn,
    /// `234`/`235`: the Kurzick and Luxon caps. OURS: then Balthazar's and the
    /// Imperial one, for scripts.
    caps: [u32; 4],
}

impl FactionWarningHost {
    /// OURS: the caps, for scripts; 0 until the game tells.
    pub(super) const fn caps(&self) -> [u32; 4] {
        self.caps
    }
}

/// The warning's chat text in `language`.
fn warning_text(w: Warning, language: Language) -> String {
    let (text, nums) = match w {
        Warning::Earned {
            side: Side::Kurzick,
            current,
            max,
        } => (EdenText::FactionWarnKurzickEarned, [current, max]),
        Warning::Earned {
            side: Side::Luxon,
            current,
            max,
        } => (EdenText::FactionWarnLuxonEarned, [current, max]),
        Warning::Greater {
            other: Side::Kurzick,
        } => (EdenText::FactionWarnKurzickGreater, [0, 0]),
        Warning::Greater { other: Side::Luxon } => (EdenText::FactionWarnLuxonGreater, [0, 0]),
    };
    template(text, language)
        .replace("%num1%", &nums[0].to_string())
        .replace("%num2%", &nums[1].to_string())
}

impl super::WorldUi {
    /// The item feed's faction caps (from `234` Kurzick).
    pub(super) fn faction_warning_item(&mut self, m: &ItemMessage) {
        if let ItemMessage::FactionMax { faction, max } = m
            && let Some(cap) = self.faction_warning.caps.get_mut(faction.char_faction())
        {
            *cap = *max;
        }
    }

    /// Each frame: the faction check.
    pub(super) fn faction_warning_frame(&mut self, tree: &Tree) {
        let prefs = self.options.prefs();
        let warn = prefs.get(PrefId::Eden(EdenPref::FactionWarn)) != 0;
        let percent = prefs.get(PrefId::Eden(EdenPref::FactionWarnPercent));
        let instance = self.name_context.map.unwrap_or(super::VIEWER_MAP);
        let values = self.hud.player_stats();
        let stat_of = |s: usize| {
            values
                .and_then(|v| v.get(s).copied())
                .map_or(0, |v| u32::try_from(v).unwrap_or(0))
        };
        let faction = FactionState {
            outpost: instance == MissionMap::Outpost,
            map: self.alcohol.mission(),
            current: [stat_of(stat::KURZICK), stat_of(stat::LUXON)],
            kurzick_total: stat_of(stat::KURZICK_TOTAL),
            max: [
                self.faction_warning.caps.get(KURZICK).copied().unwrap_or(0),
                self.faction_warning.caps.get(LUXON).copied().unwrap_or(0),
            ],
        };
        if let Some(w) = self.faction_warning.faction.check(warn, percent, &faction) {
            let language = Language(u8::try_from(tree.scale().inputs.language).unwrap_or(0));
            tracing::info!(?w, "faction warning");
            self.chat
                .system_text(CommType::Warning.wire(), &warning_text(w, language));
        }
    }

    /// `[(current, cap); 2]`, Kurzick then Luxon (the title
    /// tracker's faction strips; GWToolbox's `current_kurzick` /
    /// `max_kurzick`, …).
    pub(super) fn faction_points(&self) -> [(u32, u32); 2] {
        let values = self.hud.player_stats();
        let stat_of = |s: usize| {
            values
                .and_then(|v| v.get(s).copied())
                .map_or(0, |v| u32::try_from(v).unwrap_or(0))
        };
        let cap = |i: usize| self.faction_warning.caps.get(i).copied().unwrap_or(0);
        [
            (stat_of(stat::KURZICK), cap(KURZICK)),
            (stat_of(stat::LUXON), cap(LUXON)),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::super::WorldUi;

    /// `234`/`235` reach the faction caps the warning reads.
    #[test]
    fn the_faction_caps_come_from_the_item_feed() {
        use eden_link::game::ItemMessage;
        use eden_network::game::typed::FactionPoints;
        let mut ui = WorldUi::default();
        ui.faction_warning_item(&ItemMessage::FactionMax {
            faction: FactionPoints::Nomad,
            max: 12_000,
        });
        assert_eq!(ui.faction_warning.caps, [0, 12_000, 0, 0]);
    }
}
