//! Every Eden row in Options shows a hover hint — what it
//! does, then its default.
//!
//! **The client's own Options tip**: its option rows have no tip; the one tip
//! on an Options page is the sound page's `DirectSong` status, a plain text tip
//! at [`TipPlacement::default`] (the tip's bottom-left on the owner's
//! top-right). Eden's hints are drawn that way: the text tip's skin, border and
//! width.
//!
//! The text is GWToolbox's help where it has one (the `CheckboxWithHelp` /
//! `ShowHelp` string, cited at each arm; "GWToolbox++" / "Toolbox" read
//! "Eden" where the sentence says what the program does), Eden's own for the
//! rest; the default line comes from the model
//! (`eden_client::options::OptionsPrefs::default_of`), so it cannot drift from
//! the real default.
//!
//! **Eden's**: the hint is drawn by an overlay frame while its row is hovered
//! (as `tooltip::draw_line_tip` tips are), not as a popup. Its owner is what
//! the row shows — its control and its label's text — not the row's frames,
//! which span the page (`OptionsWindow::hint_for`).
//!
//! Source: GWToolbox++ `origin/dev` `090f4ef59` for the cited texts.

use eden_client::eden_text::EdenText as T;
use eden_client::options::{Domain, EdenPref, OptionsPrefs, PrefId, spec};
use eden_client::ui_art::RichText;
use eden_client::ui_strings::StringKey;

use super::super::strings::StringState;
use super::super::widgets::tooltip::{self, TipPlacement};
use super::super::{Control, DrawList, FrameId, FrameSpec, FrameView, Rect, Resources, Tree};
use super::pages::{Action, Row, Text};

/// The client's line break between the hint and its default line (string
/// id 2, `"\n"`).
const LINE_BREAK: u32 = 2;
/// The hint text's band cache frame.
const HINT_FRAME: FrameId = FrameId::synthetic(u32::MAX - 4);

/// `pref`'s row hint; `None` for a pref with no row (set elsewhere).
/// No longer exhaustive. A pref with a row and no hint
/// fails `hints::tests::only_a_pref_without_a_row_has_no_hint`, not the
/// build.
#[must_use]
#[allow(clippy::too_many_lines, reason = "one arm per pref")]
pub const fn hint(pref: EdenPref) -> Option<T> {
    use EdenPref as P;
    Some(match pref {
        P::Shadows => T::HintShadows,
        P::Oit => T::HintOit,
        P::AmbientOcclusion => T::HintAmbientOcclusion,
        P::AoHalf => T::HintAoHalf,
        P::ScreenLight => T::HintScreenLight,
        P::ReflectionProbe => T::HintReflectionProbe,
        P::AgentShadowCut => T::HintAgentShadowCut,
        P::WaterReflections => T::HintWaterReflections,
        P::WaterDepth => T::HintWaterDepth,
        P::SnowGlint => T::HintSnowGlint,
        P::HeatHaze => T::HintHeatHaze,
        P::Particles => T::HintParticles,
        P::TerrainGloss => T::HintTerrainGloss,
        P::CloudSheet => T::HintCloudSheet,
        P::ShoreFoam => T::HintShoreFoam,
        P::StageClamp => T::HintStageClamp,
        P::CameraSmoothing => T::HintCameraSmoothing,
        P::CompassFlagLayout => T::HintCompassFlagLayout,
        P::HeroFlagNumbers => T::HintHeroFlagNumbers,
        // `Minimap.cpp` "Hide GW compass pings" help, less its minimap
        // clause (Eden has no GWToolbox minimap).
        P::HideCompassPings => T::HintHideCompassPings,
        P::PathingMapCompass => T::HintPathingMapCompass,
        P::PathingMapMissionMap => T::HintPathingMapMissionMap,
        P::PathingMapWorldMap => T::HintPathingMapWorldMap,
        P::PathingMapGradient => T::HintPathingMapGradient,
        P::VanquishOverlay => T::HintVanquishOverlay,
        P::VanquishMissionMap => T::HintVanquishMissionMap,
        P::VanquishCompass => T::HintVanquishCompass,
        P::VanquishWorldMap => T::HintVanquishWorldMap,
        P::VanquishColourInaccessible => T::HintVanquishColourInaccessible,
        P::VanquishColourBorder => T::HintVanquishColourBorder,
        P::VanquishColourFog => T::HintVanquishColourFog,
        P::VanquishColourFrontier => T::HintVanquishColourFrontier,
        P::VanquishColourCompass => T::HintVanquishColourCompass,
        P::VanquishColourAlive => T::HintVanquishColourAlive,
        P::VanquishColourStale => T::HintVanquishColourStale,
        P::VanquishColourOutline => T::HintVanquishColourOutline,
        P::VanquishMarkerSize => T::HintVanquishMarkerSize,
        // `MissionMapWidget.cpp`'s helps.
        P::MissionMapWalkable => T::HintMissionMapWalkable,
        P::MissionMapWalkShade => T::HintMissionMapWalkShade,
        P::MissionMapWalkBorder => T::HintMissionMapWalkBorder,
        P::MissionMapMinimap => T::HintMissionMapMinimap,
        P::MissionMapAgents => T::HintMissionMapAgents,
        P::MissionMapClickTarget => T::HintMissionMapClickTarget,
        // Eden's words (no help line there).
        P::MissionMapRanges => T::HintMissionMapRanges,
        P::MissionMapPings => T::HintMissionMapPings,
        // `Minimap.cpp` 1050's help; Eden's words
        // for the rest (`SymbolsRenderer.cpp` 80-81 for the modifier).
        P::MissionMapSymbols => T::HintMissionMapSymbols,
        P::MinimapAllQuests => T::HintMinimapAllQuests,
        P::MinimapNorthColour => T::HintMinimapNorthColour,
        P::MinimapMarkerColour => T::HintMinimapMarkerColour,
        P::MinimapSymbolModifier => T::HintMinimapSymbolModifier,
        // Eden's words.
        P::MinimapCompassSymbols => T::HintMinimapCompassSymbols,
        P::MinimapHideQuestMarker => T::HintMinimapHideQuestMarker,
        // GWToolbox's help (agents: Eden's words).
        P::MinimapHideCompassAgents => T::HintMinimapHideCompassAgents,
        P::MinimapAgentAppearance => T::HintMinimapAgentAppearance,
        P::MinimapHideCompassDrawings => T::HintMinimapHideCompassDrawings,
        // Drawings Eden's words, pings GWToolbox's.
        P::MinimapDrawingsColour => T::HintMinimapDrawingsColour,
        P::MinimapPingsColour => T::HintMinimapPingsColour,
        // Eden's words.
        P::MinimapHosColour => T::HintMinimapHosColour,
        P::MinimapChainAggroColour => T::HintMinimapChainAggroColour,
        P::MinimapResAggroColour => T::HintMinimapResAggroColour,
        P::MinimapShadowStepColour => T::HintMinimapShadowStepColour,
        P::MinimapShadowStepMarkColour => T::HintMinimapShadowStepMarkColour,
        P::MinimapShadowStepLineColour => T::HintMinimapShadowStepLineColour,
        P::MinimapShadowStepLineMaxColour => T::HintMinimapShadowStepLineMaxColour,
        P::MinimapMaxRangeBegin => T::HintMinimapMaxRangeBegin,
        P::MinimapMaxRangeEnd => T::HintMinimapMaxRangeEnd,
        P::CompassRanges => T::HintCompassRanges,
        P::PathingMapContours => T::HintPathingMapContours,
        P::PathingMapDimBlocked => T::HintPathingMapDimBlocked,
        P::PathingMapFillColour => T::HintPathingMapFillColour,
        P::PathingMapShadowColour => T::HintPathingMapShadowColour,
        P::PathingMapOutlineColour => T::HintPathingMapOutlineColour,
        P::PathingMapContourStep => T::HintPathingMapContourStep,
        // `PartyWindowModule.cpp` 1070.
        P::PartySort => T::HintPartySort,
        // `HeroPanelPositionModule.cpp` 161.
        P::HeroPanelByHero => T::HintHeroPanelByHero,
        P::HeroPanelSnap => T::HintHeroPanelSnap,
        P::XpProgressLabel => T::HintXpProgress,
        P::SkillRecharge => T::HintSkillRecharge,
        P::SkillRoundUp | P::EffectRoundUp => T::HintRoundUp,
        // `SkillbarWidget.cpp` 486.
        P::SkillDecimals | P::EffectDecimals => T::HintDecimals,
        // `SkillbarWidget.cpp` 481.
        P::SkillDurationPaint => T::HintDurationPaint,
        // `SkillbarWidget.cpp` 447, 458.
        P::SkillMediumThreshold => T::HintMediumThreshold,
        P::SkillShortThreshold => T::HintShortThreshold,
        P::SkillTextSize => T::HintSkillTextSize,
        P::EffectDurations => T::HintEffectDurations,
        P::EffectMaxSeconds => T::HintEffectMaxSeconds,
        // Eden's words (no help there).
        P::EffectVanquishCounter => T::HintEffectVanquishCounter,
        // Eden's words.
        P::EffectTrackSpirits => T::HintEffectTrackSpirits,
        P::KeepChat => T::HintKeepChat,
        P::SaveChat => T::HintSaveChat,
        P::CommandSuggest => T::HintCommandSuggest,
        P::ItemHighlight => T::HintItemHighlight,
        P::IdentifyAllMenu => T::HintIdentifyAllMenu,
        P::SalvageAllMenu => T::HintSalvageAllMenu,
        P::SortInventoryMenu => T::HintSortInventoryMenu,
        P::AlcoholWidget => T::HintAlcoholWidget,
        // `AlcoholWidget.cpp` 184.
        P::AlcoholOnlyDrunk => T::HintAlcoholOnlyDrunk,
        P::PconsWindow => T::HintPconsWindow,
        // `PconsWindow.cpp` 856, 877 ("Toolbox" -> "Eden").
        P::PconsDisableNotFound => T::HintPconsDisableNotFound,
        P::PconsDelay => T::HintPconsDelay,
        P::LunarsDelay => T::HintLunarsDelay,
        // `PconsWindow.cpp` 80 (`disable_cons_on_vanquish_completion_hint`).
        P::PconsOffVanquish => T::HintPconsOffVanquish,
        P::PconsOffDungeon => T::HintPconsOffDungeon,
        // `PconsWindow.cpp` 78.
        P::PconsOffMission => T::HintPconsOffMission,
        // Eden's words (the checkbox has no help).
        P::PconsOffCinematic => T::HintPconsOffCinematic,
        P::QuestPath => T::HintQuestPath,
        P::QuestPathCompass
        | P::QuestPathMissionMap
        | P::QuestPathWorldMap
        | P::QuestPathTerrain => T::HintQuestPathWhere,
        // `PathfindingWindow.cpp` 2629.
        P::QuestPathRecalc => T::HintQuestPathRecalc,
        // `PathfindingWindow.cpp` 608-609's helps; the colours' are Eden's.
        P::NavmeshOverlay => T::HintNavmeshOverlay,
        P::NavmeshSampleSpacing => T::HintNavmeshSampleSpacing,
        P::NavmeshWallColour | P::NavmeshWallColourHi => T::HintNavmeshWallColour,
        P::NavmeshConnectionColour | P::NavmeshConnectionColourHi => {
            T::HintNavmeshConnectionColour
        }
        P::NavmeshWorldWidth | P::NavmeshWorldWidthPixels => T::HintNavmeshWorldWidth,
        P::QuestDoubleClickTravel => T::HintQuestDoubleClickTravel,
        P::WorldMapQuestMenu => T::HintWorldMapQuestMenu,
        P::WorldMapEliteLocations => T::HintWorldMapEliteLocations,
        // OURS.
        P::WorldMapWheelZoom => T::HintWorldMapWheelZoom,
        // The panel buttons' tooltips
        // (`WorldMapWidget.cpp` 1085, 1108, 1115).
        P::WorldMapLockedColour => T::HintWorldMapLockedColour,
        P::WorldMapQuestOtherColour => T::HintWorldMapQuestOtherColour,
        P::WorldMapQuestActiveColour => T::HintWorldMapQuestActiveColour,
        // `QuestModule.cpp` 752.
        P::QuestKeepCurrent => T::HintQuestKeepCurrent,
        P::QuestFetchMissing => T::HintQuestFetchMissing,
        P::WindowTitle => T::HintWindowTitle,
        // `GameSettings.cpp` 804 (the flash group's help).
        P::FlashZoning | P::FlashCinematic | P::FlashTrade | P::FlashNamePing => T::HintFlashGroup,
        // `GameSettings.cpp` 818 ("GWToolbox++" -> "Eden").
        P::FocusLaunch | P::FocusZoning | P::FocusTrade => T::HintFocusGroup,
        P::HealthWidget => T::HintHealthWidget,
        P::HealthHideOutpost
        | P::DistanceHideOutpost
        | P::BondsHideOutpost
        | P::TimerHideOutpost
        | P::DamageHideOutpost => T::HintHideOutpost,
        P::DistanceWidget => T::HintDistanceWidget,
        P::BlockFactionFloat
        | P::BlockXpFloat
        | P::BlockZeroXpFloat
        | P::BlockZeroFloat
        | P::BlockDamageReceivedFloat
        | P::BlockDamageDealtFloat
        | P::BlockHealReceivedFloat
        | P::BlockHealGivenFloat => T::HintBlockFloat,
        P::FriendLogin
        | P::FriendLogout
        | P::FriendJoinOutpost
        | P::FriendLeaveOutpost
        | P::PlayerJoinParty
        | P::PlayerLeaveParty
        | P::PlayerJoinOutpost
        | P::PlayerLeaveOutpost => T::HintChatNotice,
        // `GameSettings.cpp` 2005.
        P::HideSkillDescExplorable | P::HideSkillDescOutpost => T::HintHideSkillDesc,
        // `ItemTooltipModule.cpp` 474.
        P::HideItemDescExplorable | P::HideItemDescOutpost => T::HintHideItemDesc,
        P::ChatTimestamp24h => T::HintChatTimestamp24h,
        P::ChatTimestampSeconds => T::HintChatTimestampSeconds,
        P::ClockWidget => T::HintClockWidget,
        P::ClockWidget24h => T::HintClock24h,
        P::ClockWidgetSeconds => T::HintClockSeconds,
        P::HideStorePromo => T::HintHideStorePromo,
        P::LastToResign => T::HintLastToResign,
        P::Notepad => T::HintNotepad,
        P::LockpickLine => T::HintLockpickLine,
        // `GameSettings.cpp` 76 (`combine_overhead_numbers_help`).
        P::CombineFloaters => T::HintCombineFloaters,
        // `GameSettings.cpp` 1900.
        P::HideKnownSkills => T::HintHideKnownSkills,
        P::EnemyWindow => T::HintEnemyWindow,
        P::EnemyLevel => T::HintEnemyLevel,
        P::EnemyLastSkill => T::HintEnemyLastSkill,
        P::Bonds => T::HintBonds,
        P::BondsClickDrop => T::HintBondsClickDrop,
        P::BondsClickCast => T::HintBondsClickCast,
        // `BondsWidget.cpp` 478.
        P::BondsAllies => T::HintBondsAllies,
        P::MerchantHideUnsellable => T::HintMerchantHideUnsellable,
        P::MerchantHideGolds => T::HintMerchantHideGolds,
        P::MerchantHideWeaponSets => T::HintMerchantHideWeaponSets,
        P::CorpseWidget => T::HintCorpseWidget,
        P::CorpseOnlyWithSkill => T::HintCorpseOnlyWithSkill,
        // `ChatFilter.cpp` 971, 980, 989, 1004, 1010, 1014, 35 (1020/1022).
        P::ChatHideItemCannotBeUsed => T::HintChatFilterItemCannotBeUsed,
        P::ChatHideInvalidTarget => T::HintChatFilterInvalidTarget,
        P::ChatHideOpeningChests => T::HintChatFilterOpeningChests,
        P::ChatHidePvp => T::HintChatFilterPvp,
        P::ChatHideChallenge => T::HintChatFilterChallenge,
        P::ChatHideAway => T::HintChatFilterAway,
        P::ChatHideTargetingMine | P::ChatHideTargetingOthers => T::HintChatFilterTargeting,
        P::ChatHideSelfDropRare
        | P::ChatHideSelfDropCommon
        | P::ChatHideAllyDropRare
        | P::ChatHideAllyDropCommon
        | P::ChatHideAllyPickupRare
        | P::ChatHideAllyPickupCommon
        | P::ChatHidePlayerPickupRare
        | P::ChatHidePlayerPickupCommon
        | P::ChatHideGuildAnnouncement
        | P::ChatHideHoh
        | P::ChatHideFavor
        | P::ChatHidePlayingFor
        | P::ChatHideTitle
        | P::ChatHideFaction
        | P::ChatHideInventoryFull
        | P::ChatHideAlreadyIdentified
        | P::ChatHideNotEnoughEnergy
        | P::ChatHideSkillPoints
        | P::ChatHideNineRings
        | P::ChatHideLunars
        | P::ChatHideNoOneHears
        | P::ChatHideSalvage
        | P::ChatHideAshes => T::HintChatFilter,
        P::DropTracking => T::HintDropTracking,
        P::DropTrackerWindow => T::HintDropTrackerWindow,
        // `Obfuscator.cpp` 981, 998.
        P::HideNames => T::HintHideNames,
        P::HideNamesOthers => T::HintHideNamesOthers,
        // Eden's words (GWToolbox's help is "May require a GW
        // restart"; Eden applies it at once).
        P::HideNamesFriends => T::HintHideNamesFriends,
        P::HideNamesSelf => T::HintHideNamesSelf,
        P::StorageCtrlClick => T::HintStorageCtrlClick,
        P::StorageToCurrentPane => T::HintStorageToCurrentPane,
        P::StorageMaterialsToCurrentPane => T::HintStorageMaterials,
        // `GameSettings.cpp` 1819 ("Toolbox" -> "Eden").
        P::LazyChestLooting => T::HintLazyChestLooting,
        P::BuildsWindow => T::HintBuildsWindow,
        P::HeroBuildsWindow => T::HintHeroBuildsWindow,
        P::RerollWindow => T::HintRerollWindow,
        P::ArmoryWindow => T::HintArmoryWindow,
        // `GameSettings.cpp` 1836.
        P::CollectorsEditionEmotes => T::HintCollectorsEdition,
        // `PartyWindowModule.cpp` 1059.
        P::PartySpecialNpcs => T::HintPartySpecialNpcs,
        // `PartyWindowModule.cpp` 1035-1036; `ChatFilter.cpp` 942.
        P::PartyPlayerNumbers => T::HintPartyPlayerNumbers,
        P::PartyEliteSummons => T::HintPartyEliteSummons,
        P::PartyRemoveDeadImperials => T::HintPartyRemoveDeadImperials,
        P::ChatBlockInactiveChannels => T::HintChatBlockInactiveChannels,
        // `ObserverModule.cpp` 1573-1574.
        P::ObserverModule => T::HintObserverModule,
        P::ObserverExplorable => T::HintObserverExplorable,
        // `ObserverPartyWindow.cpp` 696, `ObserverPlayerWindow.cpp` 410.
        P::ObserverPartyWindow | P::ObserverPlayerWindow | P::ObserverTargetWindow => {
            T::HintObserverWindow
        }
        P::ObserverExportWindow => T::HintObserverExport,
        // `TargetInfoWindow.h`'s `Description`.
        P::TargetInfoWindow => T::HintTargetInfoWindow,
        P::TargetInfoAutoHide => T::HintTargetInfoAutoHide,
        // OURS (GWToolbox's window and its section boxes have none).
        P::InfoWindow => T::HintInfoWindow,
        P::InfoShowPlayer
        | P::InfoShowTarget
        | P::InfoShowMap
        | P::InfoShowDialog
        | P::InfoShowMobcount
        | P::InfoShowItem
        | P::InfoShowQuest
        | P::InfoShowResignlog
        | P::InfoShowWidgets
        | P::InfoShowOpenChest => T::HintInfoSection,
        // `ItemTooltipModule.cpp` 487.
        P::ShowSalvageInfo => T::HintShowSalvageInfo,
        // `ItemTooltipModule.cpp` `show_account_inventory`'s help.
        P::ShowAccountInventory => T::HintShowAccountInventory,
        // `GameSettings.cpp` 1827, 1828, 1829.
        P::TickIsToggle => T::HintTickIsToggle,
        P::AutoAcceptInvites => T::HintAutoAcceptInvites,
        P::AutoAcceptJoinRequests => T::HintAutoAcceptJoin,
        P::AutoAcceptFriends | P::AutoAcceptGuild | P::AutoAcceptAlliance => T::HintAutoAcceptFrom,
        // `GameSettings.cpp` 1853, 1855, 1916, 1892.
        P::AutoSetAway => T::HintAutoSetAway,
        P::AutoSetAwayDelay => T::HintAutoSetAwayDelay,
        P::AutoSetOnline => T::HintAutoSetOnline,
        P::RememberOnlineStatus => T::HintRememberOnlineStatus,
        P::SkipGoldSellConfirm => T::HintSkipGoldSellConfirm,
        P::ClearChatOnHide => T::HintClearChatOnHide,
        // `ChatSettings.cpp` 567-569's help.
        P::NpcBubblesAsChat => T::HintNpcBubblesAsChat,
        P::NpcDialogToEmote => T::HintNpcDialogToEmote,
        P::WhisperEchoToWhisper => T::HintWhisperEchoToWhisper,
        // `ChatSettings.cpp` 597's help.
        P::ChatOpenLinks => T::HintChatOpenLinks,
        P::ServerInfoWidget => T::HintServerInfoWidget,
        P::HotkeysWindow => T::HintHotkeysWindow,
        P::HotkeyAutoTriggers => T::HintHotkeyAutoTriggers,
        // `ToolboxSettings.cpp` 307.
        P::WidgetsUnlocked => T::HintWidgetsUnlocked,
        P::ToolboxClampWindows => T::HintToolboxClampWindows,
        P::ToolboxHideOnLoading => T::HintToolboxHideOnLoading,
        P::ToolboxCloseOutpost => T::HintToolboxCloseOutpost,
        P::ToolboxCloseExplorable => T::HintToolboxCloseExplorable,
        P::ToolboxCogOutpost => T::HintToolboxCogOutpost,
        P::ToolboxCogExplorable => T::HintToolboxCogExplorable,
        P::ToolboxShotOutpost => T::HintToolboxShotOutpost,
        P::ToolboxShotExplorable => T::HintToolboxShotExplorable,
        P::SaveLocationData => T::HintSaveLocationData,
        P::EnemyRange => T::HintEnemyRange,
        // `EnemyWindow.cpp` 296.
        P::EnemyHpPercent => T::HintEnemyHpPercent,
        P::EnemyLastSkillMs => T::HintEnemyLastSkillMs,
        P::CorpseRange => T::HintCorpseRange,
        P::HighPriceThreshold => T::HintHighPriceThreshold,
        P::BondsOffset => T::HintBondsOffset,
        P::BondsOverlayParty => T::HintBondsOverlayParty,
        P::BondsWeaponSpells => T::HintBondsWeaponSpells,
        P::PlaybookWidget => T::HintPlaybookWidget,
        P::PlaybookShowEmpty => T::HintPlaybookShowEmpty,
        P::PlaybookTextSize => T::HintPlaybookTextSize,
        P::PlaybookTextColour => T::HintPlaybookTextColour,
        P::PlaybookShowDistance => T::HintPlaybookShowDistance,
        P::PlaybookShowButton => T::HintPlaybookShowButton,
        P::PlaybooksWindow => T::HintPlaybooksWindow,
        P::PlaybookDrawMinimap
        | P::PlaybookDrawMissionMap
        | P::PlaybookDrawWorldMap
        | P::PlaybookDrawWorld => T::HintPlaybookDraw,
        P::ObserverTrimHench => T::HintObserverTrimHench,
        P::QuestPathAllQuests => T::HintQuestPathAllQuests,
        P::EffectsColourText => T::HintEffectsColourText,
        P::EffectsColourShadow => T::HintEffectsColourShadow,
        P::EffectsColourBackground => T::HintEffectsColourBackground,
        P::FavorTextSize => T::HintFavorTextSize,
        P::ItemOverlayOutpost | P::ItemOverlayExplorable => T::HintItemOverlayWhere,
        P::TimerSpiritEoe
        | P::TimerSpiritQz
        | P::TimerSpiritFamine
        | P::TimerSpiritSymbiosis
        | P::TimerSpiritWinnowing
        | P::TimerSpiritUnion
        | P::TimerSpiritShelter
        | P::TimerSpiritDisplacement
        | P::TimerSpiritLife
        | P::TimerSpiritRecuperation
        | P::TimerSpiritWinds
        | P::TimerSpiritFrozenSoil => T::HintTimerSpirit,
        P::BondsEnabled => T::HintBondsEnabled,
        P::PconsPerRow => T::HintPconsPerRow,
        P::PconsSize => T::HintPconsSize,
        P::DamageWidth => T::HintDamageWidth,
        P::DamageTimeout => T::HintDamageTimeout,
        // `MouseFix.cpp` 518-519's help.
        P::CursorSize => T::HintCursorSize,
        P::DamageOverlayParty => T::HintDamageOverlayParty,
        P::DamageOffset => T::HintDamageOffset,
        P::DamageShowConditionDps => T::HintDamageShowConditionDps,
        P::MinimapHeroFlagColour => T::HintMinimapHeroFlagColour,
        P::MinimapHeroFlagThickness => T::HintMinimapHeroFlagThickness,
        P::MinimapHeroControlsBackground => T::HintMinimapHeroControlsBackground,
        P::MinimapBackgroundColour => T::HintMinimapBackgroundColour,
        P::MinimapShowHiddenNpcs => T::HintMinimapShowHiddenNpcs,
        P::MinimapReducePingSpam => T::HintMinimapReducePingSpam,
        P::MinimapDrawKey => T::HintMinimapDrawKey,
        P::MinimapTargetKey => T::HintMinimapTargetKey,
        P::MinimapMoveToKey => T::HintMinimapMoveToKey,
        P::MinimapTargetGadgets => T::HintMinimapTargetGadgets,
        // The text sizes (`HealthWidget.cpp` 111's help
        // where 0 draws nothing), the main window.
        P::HealthTextHeader
        | P::HealthTextPercent
        | P::HealthTextAbsolute
        | P::DistanceTextHeader
        | P::DistanceTextPercent
        | P::DistanceTextAbsolute
        | P::TimerExtraTextSize => T::HintTextSizeNotDrawn,
        P::TimerTextSize
        | P::LatencyTextSize
        | P::CorpsesTextSize
        | P::NotepadTextSize
        | P::EffectsTextSize
        | P::GoldTextSize
        | P::FpsTextSize => T::HintTextSize,
        P::MainWindow => T::HintMainWindowShown,
        // `MainWindow.cpp` 37.
        P::MainWindowOnePanel => T::HintMainWindowOnePanel,
        P::MainWindowIcons => T::HintMainWindowIcons,
        P::MainWindowCentre => T::HintMainWindowCentre,
        P::BreakoutSnap => T::HintBreakoutSnap,
        P::MainShowPcons
        | P::MainShowHotkeys
        | P::MainShowBuilds
        | P::MainShowHeroBuilds
        | P::MainShowTravel
        | P::MainShowNotepad
        | P::MainShowObjectives
        | P::MainShowDailyQuests
        | P::MainShowAccountInv
        | P::MainShowCompletion
        | P::MainShowDropTracker
        | P::MainShowEnemies
        | P::MainShowObserverExport
        | P::MainShowObserverParties
        | P::MainShowObserverPlayer
        | P::MainShowObserverTarget
        | P::MainShowTargetInfo
        | P::MainShowInfo
        | P::MainShowPartySearch
        | P::MainShowPartyStats
        | P::MainShowReroll
        | P::MainShowArmory
        | P::MainShowTrade
        | P::MainShowDamage
        | P::MainShowSettings
        | P::MainShowMarket
        | P::MainShowMaterialPrices
        | P::MainShowPacketLogger
        | P::MainShowStringDecoder
        | P::MainShowPerformance
        | P::MainShowSkillList
        | P::MainShowDoorMonitor
        | P::MainShowGamePreferences
        | P::MainShowActiveQuest
        | P::MainShowAlcohol
        | P::MainShowBonds
        | P::MainShowBountyKills
        | P::MainShowClock
        | P::MainShowDistance
        | P::MainShowCorpses
        | P::MainShowFps
        | P::MainShowFavor
        | P::MainShowGold
        | P::MainShowHealth
        | P::MainShowLatency
        | P::MainShowServerInfo
        | P::MainShowTimer
        | P::MainShowTitleTracker
        | P::MainShowVanquish
        | P::MainShowDayNight => T::HintShowInMainWindow,
        P::BreakoutPcons
        | P::BreakoutHotkeys
        | P::BreakoutBuilds
        | P::BreakoutHeroBuilds
        | P::BreakoutTravel
        | P::BreakoutNotepad
        | P::BreakoutObjectives
        | P::BreakoutDailyQuests
        | P::BreakoutAccountInv
        | P::BreakoutCompletion
        | P::BreakoutDropTracker
        | P::BreakoutEnemies
        | P::BreakoutObserverExport
        | P::BreakoutObserverParties
        | P::BreakoutObserverPlayer
        | P::BreakoutObserverTarget
        | P::BreakoutTargetInfo
        | P::BreakoutInfo
        | P::BreakoutPartySearch
        | P::BreakoutPartyStats
        | P::BreakoutReroll
        | P::BreakoutArmory
        | P::BreakoutTrade
        | P::BreakoutDamage
        | P::BreakoutSettings
        | P::BreakoutMarket
        | P::BreakoutMaterialPrices
        | P::BreakoutHealth
        | P::BreakoutDistance
        | P::BreakoutCorpses
        | P::BreakoutServerInfo
        | P::BreakoutClock
        | P::BreakoutTimer
        | P::BreakoutLatency
        | P::BreakoutVanquish
        | P::BreakoutFavor
        | P::BreakoutTitleTracker
        | P::BreakoutAlcohol
        | P::BreakoutBonds
        | P::BreakoutBountyKills
        | P::BreakoutGold
        | P::BreakoutFps
        | P::BreakoutActiveQuest
        | P::BreakoutPacketLogger
        | P::BreakoutStringDecoder
        | P::BreakoutPerformance
        | P::BreakoutSkillList
        | P::BreakoutDoorMonitor
        | P::BreakoutGamePreferences
        | P::BreakoutDayNight => T::HintBreakoutButton,
        // The colour rows (no GWToolbox help).
        P::SkillColourLong
        | P::SkillColourMedium
        | P::SkillColourShort
        | P::SkillColourText
        | P::SkillColourOutline
        | P::SkillColourBorder
        | P::PconsEnabledColour
        | P::DistanceColourAdjacent
        | P::DistanceColourNearby
        | P::DistanceColourArea
        | P::DistanceColourEarshot
        | P::DistanceColourCast
        | P::DistanceColourSpirit
        | P::DistanceColourCompass
        | P::TitleColourBackground
        | P::TitleColourLabel
        | P::TitleColourTier
        | P::TitleColourBar
        | P::TitleColourOverlay
        | P::SalvageColour
        | P::BondsBackground
        | P::DamageColourBackground
        | P::DamageColourDamage
        | P::DamageColourRecent
        | P::DamageColourHealing
        | P::PriceColour
        | P::NicholasColour
        | P::ChatTimestampColour
        | P::ChatSenderLocal
        | P::ChatMessageLocal
        | P::ChatSenderGuild
        | P::ChatMessageGuild
        | P::ChatSenderTeam
        | P::ChatMessageTeam
        | P::ChatSenderTrade
        | P::ChatMessageTrade
        | P::ChatSenderAlliance
        | P::ChatMessageAlliance
        | P::ChatSenderWhispers
        | P::ChatMessageWhispers
        | P::ChatSenderEmotes
        | P::ChatMessageEmotes
        | P::ChatSenderOther
        | P::ChatMessageOther
        | P::ChatTokenCinName
        | P::ChatTokenItemCommon
        | P::ChatTokenItemEnhance
        | P::ChatTokenItemUncommon
        | P::ChatTokenItemRare
        | P::ChatTokenItemUnique
        | P::ChatTokenItemUniquePvp
        | P::ChatTokenItemDull
        | P::ChatTokenItemBasic
        | P::ChatTokenItemBonus
        | P::ChatTokenItemAssign
        | P::ChatTokenItemCustom
        | P::ChatTokenItemRestrict
        | P::ChatTokenItemSell
        | P::ChatTokenLabel
        | P::ChatTokenQuest
        | P::ChatTokenSkillDull
        | P::ChatTokenWarning
        | P::BountyKillColourText
        | P::BountyKillColourShadow
        | P::BountyKillColourBackground
        // The skill monitor's six colours.
        | P::SkillMonitorIndicatorColour
        | P::SkillMonitorBackground
        | P::SkillMonitorCompleted
        | P::SkillMonitorCasting
        | P::SkillMonitorCancelled
        | P::SkillMonitorInterrupted
        | P::SkillEffectColourText
        | P::SkillEffectColourBackground
        | P::SkillEffectColourProgress
        | P::SkillEffectColourBorder => T::HintColour,
        // `ChatFilter.cpp` 1031 / 1073.
        P::ChatFilterByContent => T::HintChatByContent,
        P::ChatContentLocal
        | P::ChatContentGuild
        | P::ChatContentTeam
        | P::ChatContentTrade
        | P::ChatContentAlliance
        | P::ChatContentEmotes => T::HintChatContentChannel,
        P::ChatFilterByAuthor => T::HintChatByAuthor,
        // `GameSettings.cpp` 1878.
        P::BlockEnterAreaMessage => T::HintBlockEnterArea,
        // `GameSettings.cpp` 1880, 1882.
        P::BlockVanquishCompletePopup => T::HintBlockVanquishPopup,
        P::HideDungeonChestPopup => T::HintHideDungeonChestPopup,
        // `HintsModule.cpp` 346.
        P::OnlyShowHintsOnce => T::HintOnlyShowHintsOnce,
        // `InventoryManager.cpp` 2026.
        P::ChangeSecondaryForTome => T::HintChangeSecondaryForTome,
        // Eden's (`GameSettings.cpp` 1917 has none).
        P::HideNonElitesOnCapture => T::HintHideNonElitesOnCapture,
        // Eden's (`GameSettings.cpp` 1955 has none).
        P::SkipFactionDonateName => T::HintSkipFactionDonateName,
        // `GameSettings.cpp` 1910.
        P::LimitSignetsOfCapture => T::HintLimitSignetsOfCapture,
        // `GameSettings.cpp` 1936.
        P::RemoveMinSkillWarmup => T::HintRemoveMinSkillWarmup,
        // `TravelWindow.cpp` 1065.
        P::RetryMapTravel => T::HintRetryMapTravel,
        // `GameSettings.cpp` 1825.
        P::ShorthandItemPing => T::HintShorthandItemPing,
        P::HotkeyClicker => T::HintHotkeyClicker,
        P::HotkeyCoinDrop => T::HintHotkeyCoinDrop,
        P::HotkeyClickerDelay => T::HintHotkeyClickerDelay,
        P::TravelWindow => T::HintTravelWindow,
        P::PartySearchWindow => T::HintPartySearchWindow,
        P::HideDropPurple
        | P::HideDropGold
        | P::HideDropGreen
        | P::HideDropPartyPurple
        | P::HideDropPartyGold
        | P::HideDropPartyGreen
        | P::HideDropWhite
        | P::HideDropBlue
        | P::HideDropPartyWhite
        | P::HideDropPartyBlue => T::HintHideDrop,
        // `GameSettings.cpp` 1945.
        P::StopScreenShake => T::HintStopScreenShake,
        P::FreeCamKeepHeight => T::HintFreeCamKeepHeight,
        // GWToolbox's help texts (`.cpp` 294, 304).
        P::FreeCamSmoothing => T::HintFreeCamSmoothing,
        P::CameraRotationMultiplier => T::HintCameraRotationMultiplier,
        P::FreeCamSpeed => T::HintFreeCamSpeed,
        P::CameraMaxDistance => T::HintCameraMaxDistance,
        // `GameSettings.cpp` 1905's help.
        P::CameraNoSmoothingPad => T::HintCameraNoSmoothingPad,
        // `SkillRangeRingsModule.cpp` 292's help, the
        // module's description and Eden's hints for the rest.
        P::SkillRingsAtTarget => T::HintSkillRingsAtTarget,
        P::SkillRingsEnabled => T::HintSkillRingsEnabled,
        P::SkillRingsDistance => T::HintSkillRingsDistance,
        P::SkillRingsThickness => T::HintSkillRingsThickness,
        P::SkillRingsOpacity => T::HintSkillRingsOpacity,
        P::SkillRingsLift => T::HintSkillRingsLift,
        P::SkillRingsAoeColour => T::HintSkillRingsAoeColour,
        P::SkillRingsEarshotColour => T::HintSkillRingsEarshotColour,
        P::SkillRingsEffectColour => T::HintSkillRingsEffectColour,
        // The module's description, `DangerRingsModule.cpp`
        // 243's help and Eden's hints for the rest.
        P::DangerRingsEnabled => T::HintDangerRingsEnabled,
        P::DangerRingsDistance => T::HintDangerRingsDistance,
        P::DangerRingsThickness => T::HintDangerRingsThickness,
        P::DangerRingsRimOpacity => T::HintDangerRingsRimOpacity,
        P::DangerRingsFillOpacity => T::HintDangerRingsFillOpacity,
        P::DangerRingsLift => T::HintDangerRingsLift,
        P::DangerRingsPulse => T::HintDangerRingsPulse,
        // The module's description, its help texts
        // (`LootBeaconsModule.cpp` 723, 729) and Eden's for the beam.
        P::LootBeaconsEnabled => T::HintLootBeaconsEnabled,
        P::LootBeaconsWhite => T::HintLootBeaconsWhite,
        P::LootBeaconsBlue => T::HintLootBeaconsBlue,
        P::LootBeaconsPurple => T::HintLootBeaconsPurple,
        P::LootBeaconsGold => T::HintLootBeaconsGold,
        P::LootBeaconsGreen => T::HintLootBeaconsGreen,
        P::LootBeaconsReserved => T::HintLootBeaconsReserved,
        P::LootBeaconsBeamHeight => T::HintLootBeaconsBeamHeight,
        // `LootBeaconsModule.cpp` 659's help and Eden's for the rest.
        P::LootBeaconsValueLow => T::HintLootBeaconsValueLow,
        P::LootBeaconsValueHigh => T::HintLootBeaconsValueHigh,
        P::LootBeaconsValueLowThreshold => T::HintLootBeaconsValueLowThreshold,
        P::LootBeaconsValueHighThreshold => T::HintLootBeaconsValueHighThreshold,
        P::LootBeaconsValueLowColour => T::HintLootBeaconsValueLowColour,
        P::LootBeaconsValueHighColour => T::HintLootBeaconsValueHighColour,
        P::FactionLeaderboardWindow => T::HintFactionLeaderboardWindow,
        // `GameSettings.cpp` 1977 (`doesnt_affect_me`).
        P::BlockTonicFx | P::BlockSweetFx | P::BlockBottleRocketFx | P::BlockSnowmanFx => {
            T::HintBlockOthersFx
        }
        P::BlockPartyPopperFx | P::BlockFireworkFx => T::HintBlockFx,
        P::TimerWidget => T::HintTimerWidget,
        P::TimerInstance => T::HintTimerInstance,
        // `TimerWidget.cpp` 488.
        P::TimerNeverReset => T::HintTimerNeverReset,
        P::TimerAlsoInstance => T::HintTimerAlsoInstance,
        P::TimerDecimals => T::HintTimerDecimals,
        P::TimerPrintZoning => T::HintTimerPrintZoning,
        P::TimerDeep | P::TimerUrgoz | P::TimerTraps | P::TimerDoa => T::HintTimerExtra,
        // `TimerWidget.cpp` 526.
        P::TimerSpirits => T::HintTimerSpirits,
        // `GameSettings.cpp` 1861 ("GWToolbox++" -> "Eden"), 1859.
        P::AutoAge2OnAge => T::HintAutoAge2,
        P::AutoAgeOnVanquish => T::HintAutoAgeVanquish,
        P::LatencyWidget => T::HintLatencyWidget,
        P::LatencyAverage => T::HintLatencyAverage,
        P::LatencyRedThreshold => T::HintLatencyRed,
        P::TimerStopAtObjective => T::HintTimerStopObjective,
        P::TimerPrintObjective => T::HintTimerPrintObjective,
        P::VanquishWidget => T::HintVanquishWidget,
        P::ShotOnVanquish
        | P::ShotOnMission
        | P::ShotOnDungeon
        | P::ShotOnTitleMaxed
        | P::ShotOnBossKill => {
            T::HintAutoShot
        }
        // (GWToolbox has no help: OURS).
        P::LockAlliesOnCall => T::HintLockAlliesOnCall,
        // `DupingWindow.cpp` 337-356 (one help: the
        // thresholds').
        P::DupingWindow => T::HintDupingWindow,
        P::MaterialsWindow => T::HintMaterialsWindow,
        P::MaterialsManageGold => T::HintMaterialsManageGold,
        P::MaterialsUseStock => T::HintMaterialsUseStock,
        P::ChatHideFriendlyBubbles => T::HintChatHideFriendlyBubbles,
        P::ChatHidePlayerBubbles => T::HintChatHidePlayerBubbles,
        // (`AoeEffects.cpp` 323's help on the colours).
        P::MissionMapEffects => T::HintMissionMapEffects,
        P::CompassAoe => T::HintCompassAoe,
        P::AoeEnemyColour | P::AoeAllyColour => T::HintAoeColour,
        P::DupingHideEmpty => T::HintDupingHideEmpty,
        P::DupingRange => T::HintDupingRange,
        P::DupingShowSouls | P::DupingShowWaters | P::DupingShowMinds => T::HintDupingCounters,
        P::DupingSoulsPercent | P::DupingWatersPercent | P::DupingMindsPercent => {
            T::HintDupingThreshold
        }
        // (`ToolboxTheme.cpp` 420 has no help: OURS).
        P::ToolboxAlpha => T::HintToolboxAlpha,
        P::ObjectiveTimer => T::HintObjectiveTimer,
        P::ObjectiveDecimal => T::HintObjectiveDecimal,
        P::ObjectiveStartColumn | P::ObjectiveEndColumn | P::ObjectiveTimeColumn => {
            T::HintObjectiveColumn
        }
        // `ObjectiveTimerWindow.cpp` 1023, 1006.
        P::ObjectiveAutoAge => T::HintObjectiveAutoAge,
        P::ObjectiveDetailed => T::HintObjectiveDetailed,
        P::ObjectiveStartDate => T::HintObjectiveStartDate,
        P::ObjectiveDebugEvents => T::HintObjectiveDebugEvents,
        P::ObjectiveCurrentRunWindow => T::HintObjectiveCurrentRunWindow,
        P::ObjectiveSaveRuns => T::HintObjectiveSaveRuns,
        P::ObjectivePastRuns => T::HintObjectivePastRuns,
        // `GameSettings.cpp` 1941.
        P::FactionWarn => T::HintFactionWarn,
        P::FactionWarnPercent => T::HintFactionWarnPercent,
        P::FavorWidget => T::HintFavorWidget,
        P::FavorHideNone => T::HintFavorHideNone,
        P::FavorTextColour => T::HintFavorTextColour,
        // `FavorTracker.cpp` 260's help.
        P::FavorAutoCheck => T::HintFavorAutoCheck,
        P::FavorSound => T::HintFavorSound,
        P::FavorSoundFile => T::HintFavorSoundFile,
        P::DropTrackerIconSize => T::HintDropTrackerIconSize,
        P::DailyNicholasGotts => T::HintDailyNicholasGotts,
        P::SortEquipmentPack => T::HintSortEquipmentPack,
        P::DamageWindow => T::HintDamageWindow,
        P::SkillStatsWindow => T::HintSkillStatsWindow,
        P::TitleTracker => T::HintTitleTracker,
        P::TitleHideCompleted => T::HintTitleHideCompleted,
        // `TitleTrackerWidget.cpp` 490.
        P::TitleAutoMap => T::HintTitleAutoMap,
        P::TitleBarHeight => T::HintTitleBarHeight,
        P::TitleHeroSort => T::HintTitleHeroSort,
        P::TitleTierProgress => T::HintTitleTierProgress,
        P::TitleShowLow => T::HintTitleShow,
        P::AccountInvWindow => T::HintAccountInvWindow,
        // `FriendListWindow.cpp` 1292.
        P::FriendAliasWhisper => T::HintFriendAliasWhisper,
        P::DailyQuestsWindow => T::HintDailyQuestsWindow,
        P::DailyMission
        | P::DailyBounty
        | P::DailyCombat
        | P::DailyVanquish
        | P::DailyWanted
        | P::DailyNicholas
        | P::DailyWeeklyPve
        | P::DailyWeeklyPvp => T::HintDailyColumn,
        P::DailyOtherSearing => T::HintDailyOtherSearing,
        P::DailyDays => T::HintDailyDays,
        // `DailyQuestsWindow.cpp` 1558.
        P::DailyZmAlert => T::HintDailyZmAlert,
        // `GameSettings.cpp` 1911 ("Gwtoolbox" -> "Eden"), 1884.
        P::EnterPrompt => T::HintEnterPrompt,
        P::BlockDropSparkle => T::HintBlockDropSparkle,
        P::BlockAvatarForm => T::HintBlockAvatarForm,
        P::BlockWeaponSkin => T::HintBlockWeaponSkin,
        // `InventoryManager.cpp` 2050, 2048, 2018.
        P::IdentifyAllCtrlClick => T::HintIdentifyAllCtrlClick,
        P::SalvageAllCtrlClick => T::HintSalvageAllCtrlClick,
        // `InventoryManager.cpp` 1979, 1992-2015.
        P::InventoryWholeStacks => T::HintInventoryWholeStacks,
        P::InventoryMenuExplorable | P::InventoryMenuOutpost => T::HintInventoryMenuIn,
        P::SalvageFromBackpack
        | P::SalvageFromBeltPouch
        | P::SalvageFromBag1
        | P::SalvageFromBag2 => T::HintSalvageFromBag,
        // GWToolbox's help, 1999-2012.
        P::SalvageRareMats => T::HintSalvageRareMats,
        P::SalvageNicholasItems => T::HintSalvageNicholasItems,
        P::IdentifyGreens => T::HintIdentifyGreens,
        // GWToolbox's help, 599.
        P::ChatAutoUrl => T::HintChatAutoUrl,
        P::ChatFontSize => T::HintChatFontSize,
        P::ReuseSalvageKit => T::HintReuseSalvageKit,
        P::ReuseIdKit => T::HintReuseIdKit,
        P::InventoryWikiLink => T::HintInventoryWikiLink,
        P::InventoryMarketSearch => T::HintInventoryMarketSearch,
        P::TradeOnDoubleClick | P::TradeOnAltClick => T::HintTradeClick,
        P::AccountInvGather => T::HintAccountInvGather,
        P::TraderValueForMats => T::HintTraderValueForMats,
        // `PriceCheckerModule.cpp` 356.
        P::MerchantPriceInAccord => T::HintMerchantPriceInAccord,
        P::TraderPrices => T::HintTraderPrices,
        P::ShowNicholasInfo => T::HintShowNicholasInfo,
        P::LoginLogo => T::HintLoginLogo,
        P::TradeFeedKamadan => T::HintTradeFeedKamadan,
        P::TradeFeedAscalon => T::HintTradeFeedAscalon,
        P::TradeWindow => T::HintTradeWindow,
        P::LiveSplit => T::HintLiveSplit,
        P::LiveSplitPort => T::HintLiveSplitPort,
        P::LiveSplitFormat => T::HintLiveSplitFormat,
        P::ServerLocation => T::HintServerLocation,
        P::PartyBroadcast => T::HintPartyBroadcast,
        P::MarketWindow => T::HintMarketWindow,
        P::MaterialPricesWindow => T::HintMaterialPricesWindow,
        P::TravelCloseOnTravel => T::HintTravelCloseOnTravel,
        P::TravelCollapseOnTravel => T::HintTravelCollapseOnTravel,
        P::TravelSearchEnglish => T::HintTravelSearchEnglish,
        P::TravelZaishenButtons => T::HintTravelZaishenButtons,
        P::BuildsHideExplorable => T::HintBuildsHideExplorable,
        P::BuildsOrderByName => T::HintBuildsOrderByName,
        P::BuildsAutoLoadPcons => T::HintBuildsAutoLoadPcons,
        P::BuildsSendPcons => T::HintBuildsSendPcons,
        P::HeroBuildsHideExplorable => T::HintHeroBuildsHideExplorable,
        P::BuildsOneTeam | P::HeroBuildsOneTeam => T::HintBuildsOneTeam,
        P::HeroBuildsFilterProfession => T::HintHeroBuildsFilterProfession,
        P::HeroBuildsSortProfession => T::HintHeroBuildsSortProfession,
        P::TradeFilterAlerts => T::HintTradeFilterAlerts,
        P::TradeFilterLocal => T::HintTradeFilterLocal,
        // `PartyDamage.cpp` 883 (the others: no help).
        P::DamageBarsLeft => T::HintDamageBarsLeft,
        P::DamageShowDamage => T::HintDamageShowDamage,
        P::DamageShowHealing => T::HintDamageShowHealing,
        P::DamageShowDps => T::HintDamageShowDps,
        // `PconsWindow.cpp` 964 (the others: no help).
        P::PconsShowEnableButton => T::HintPconsShowEnableButton,
        P::PconsOffMapChange => T::HintPconsOffMapChange,
        P::PconsHideCityExplorable => T::HintPconsHideCity,
        // `PconsWindow.cpp`'s helps.
        P::PconsTickWithPcons => T::HintPconsTickWithPcons,
        P::PconsShowStorage => T::HintPconsShowStorage,
        P::PconsShiftCategory => T::HintPconsShiftCategory,
        P::PconsShowAutoOff => T::HintPconsShowAutoOff,
        P::PconsOffFinalRoom => T::HintPconsOffFinalRoom,
        P::PconsOffObjectives => T::HintPconsOffObjectives,
        P::PconsHideLunarSkills => T::HintPconsHideLunarSkills,
        P::PconsByCharacter => T::HintPconsByCharacter,
        P::PconsRefill => T::HintPconsRefill,
        // `CartographerWidget.cpp`'s `kOptions` helps and
        // "Enabled"'s `ShowHelp`, shortened.
        P::CartoEnabled => T::HintCartoEnabled,
        P::CartoShowFog => T::HintCartoShowFog,
        P::CartoWholeContinent => T::HintCartoWholeContinent,
        P::CartoShowUncoverable => T::HintCartoUncoverable,
        P::CartoGateGlitch => T::HintCartoGateGlitch,
        P::CartoShowUnexpected => T::HintCartoUnexpected,
        P::CartoBirdsEye => T::HintCartoBirdsEye,
        P::CartoShowStandCells => T::HintCartoStandCells,
        P::CartoShowGrid => T::HintCartoGrid,
        P::CartoSetQuestMarker => T::HintCartoQuestMarker,
        // `BackupModule.cpp` 474-476 have no help: OURS.
        P::BackupTextFiles => T::HintBackupTextFiles,
        P::BackupImageFiles => T::HintBackupImageFiles,
        P::BackupAudioFiles => T::HintBackupAudioFiles,
        // `DownloadSpeedModule.h`'s description.
        P::DownloadSpeed => T::HintDownloadSpeed,
        // `GoldWidget.h`, `FpsWidget.h`'s descriptions; their rows' help is
        // the other widgets'.
        P::GoldWidget => T::HintGoldWidget,
        P::FpsWidget => T::HintFpsWidget,
        // OURS: `ActiveQuestWidget.h` has no description.
        P::ActiveQuestWidget => T::HintActiveQuestWidget,
        P::GoldTextColour => T::HintGoldTextColour,
        P::FpsTextColour => T::HintFpsTextColour,
        // `DiscordModule.cpp` 749-773: not built (`registry::NOT_BUILT`).
        P::DiscordEnabled
        | P::DiscordHideOffline
        | P::DiscordShowLocation
        | P::DiscordShowCharacter
        | P::DiscordShowParty => T::HintNotImplemented,
        // `TeamspeakModule.cpp` 500.
        P::Teamspeak3Enabled => T::HintTeamspeak3Enabled,
        // `Teamspeak5Module.cpp` 542 (`gwtoolbox_teamspeak5_description`).
        P::Teamspeak5Enabled => T::HintTeamspeak5Enabled,
        // `TwitchModule.cpp` 465, 490, 491.
        P::TwitchEnabled => T::HintTwitchEnabled,
        // 484, 487 have no help: Eden's words.
        P::TwitchShowMessages => T::HintTwitchShowMessages,
        P::TwitchColour => T::HintTwitchColour,
        P::TwitchNotifyLeave => T::HintTwitchNotifyLeave,
        P::TwitchNotifyJoin => T::HintTwitchNotifyJoin,
        // `AccountInventoryWindow.cpp` 2361–2379's texts.
        P::AccountInvHideEquipment => T::HintAccountInvHideEquipment,
        P::AccountInvHideEquipmentPack => T::HintAccountInvHideEquipmentPack,
        P::AccountInvHideUnclaimed => T::HintAccountInvHideUnclaimed,
        P::AccountInvHideHeroArmor => T::HintAccountInvHideHeroArmor,
        P::AccountInvMergeStacks => T::HintAccountInvMergeStacks,
        P::AccountInvHideOtherAccounts => T::HintAccountInvHideOtherAccounts,
        P::AccountInvDetailedView => T::HintAccountInvDetailedView,
        // `GWMarketWindow.cpp` 1812–1814 (no help there: OURS, its rule).
        P::MarketAutoRefresh => T::HintMarketAutoRefresh,
        P::MarketRefreshInterval => T::HintMarketRefreshInterval,
        // GWToolbox has no help for these: OURS.
        P::CompletionHideMissions => T::HintCompletionHideMissions,
        P::CompletionHideVanquishes => T::HintCompletionHideVanquishes,
        P::CompletionHideSkills => T::HintCompletionHideSkills,
        P::CompletionThisAccount => T::HintCompletionThisAccount,
        P::CompletionHideUnlocked => T::HintCompletionHideUnlocked,
        P::CompletionHideAchievements => T::HintCompletionHideAchievements,
        P::CompletionHomFetch => T::HintCompletionHomFetch,
        P::CompletionShowAsList => T::HintCompletionShowAsList,
        P::CompletionHideHats => T::HintCompletionHideHats,
        P::SkillStatsAbsValues => T::HintSkillStatsAbsValues,
        // The Ctrl+click prints (they send to team chat).
        P::HealthClickPrint => T::HintHealthClickPrint,
        P::TimerClickPrint => T::HintTimerClickPrint,
        P::DamageClickPrint => T::HintDamageClickPrint,
        P::SkillStatsClickPrint => T::HintSkillStatsClickPrint,
        P::SkillStatsPercValues => T::HintSkillStatsPercValues,
        P::SkillMonitorWidget => T::HintSkillMonitorWidget,
        P::SkillMonitorHideOutpost => T::HintSkillMonitorHideOutpost,
        P::SkillMonitorAllies => T::HintSkillMonitorAllies,
        P::SkillMonitorFlip => T::HintSkillMonitorFlip,
        P::SkillMonitorOverlay => T::HintSkillMonitorOverlay,
        P::SkillMonitorOffset => T::HintSkillMonitorOffset,
        P::SkillMonitorThreshold => T::HintSkillMonitorThreshold,
        P::SkillMonitorIndicatorHeight => T::HintSkillMonitorIndicatorHeight,
        P::SkillMonitorBorder => T::HintSkillMonitorBorder,
        P::SkillMonitorLength => T::HintSkillMonitorLength,
        P::SkillMonitorTimeout => T::HintSkillMonitorTimeout,
        P::SkillEffectMonitor => T::HintSkillEffectMonitor,
        P::SkillEffectSize => T::HintSkillEffectSize,
        P::SkillEffectOffset => T::HintSkillEffectOffset,
        P::SkillEffectSymmetric => T::HintSkillEffectSymmetric,
        P::SkillEffectMultiple => T::HintSkillEffectMultiple,
        P::SkillEffectFlipOrder => T::HintSkillEffectFlipOrder,
        P::SkillEffectTextColour => T::HintSkillEffectTextColour,
        P::SkillEffectBarColour => T::HintSkillEffectBarColour,
        P::SkillEffectTextSize => T::HintSkillEffectTextSize,
        P::OptionsHideInExplorable => T::HintHideInExplorable,
        // `ObserverPlayerWindow.cpp` 383–392 (no help
        // there: OURS).
        P::ObsPlayerTracking => T::HintObsPlayerTracking,
        P::ObsPlayerComparison => T::HintObsPlayerComparison,
        P::ObsPlayerOnSelf => T::HintObsPlayerOnSelf,
        P::ObsPlayerAttempts => T::HintObsPlayerAttempts,
        P::ObsPlayerCancels => T::HintObsPlayerCancels,
        P::ObsPlayerInterrupts => T::HintObsPlayerInterrupts,
        P::ObsPlayerFinishes => T::HintObsPlayerFinishes,
        P::ObsPlayerIntegrity => T::HintObsPlayerIntegrity,
        P::ObsPlayerDamage => T::HintObsPlayerDamage,
        P::ObsPlayerDamageDetails => T::HintObsPlayerDamageDetails,
        P::ObsPartyKills => T::HintObsPartyKills,
        P::ObsPartyPlayerNumber => T::HintObsPartyPlayerNumber,
        P::ObsPartyProfession => T::HintObsPartyProfession,
        P::ObsPartyMaxHp => T::HintObsPartyMaxHp,
        P::ObsPartyGuildTag => T::HintObsPartyGuildTag,
        P::ObsPartyGuildRating => T::HintObsPartyGuildRating,
        P::ObsPartyGuildRank => T::HintObsPartyGuildRank,
        P::ObsPartyDeaths => T::HintObsPartyDeaths,
        P::ObsPartyKdr => T::HintObsPartyKdr,
        P::ObsPartyCancels => T::HintObsPartyCancels,
        P::ObsPartyInterrupts => T::HintObsPartyInterrupts,
        P::ObsPartyKnockdowns => T::HintObsPartyKnockdowns,
        P::ObsPartyAttacksReceived => T::HintObsPartyAttacksReceived,
        P::ObsPartyAttacksDealt => T::HintObsPartyAttacksDealt,
        P::ObsPartyCritsReceived => T::HintObsPartyCritsReceived,
        P::ObsPartyCritsDealt => T::HintObsPartyCritsDealt,
        P::ObsPartySkillsReceived => T::HintObsPartySkillsReceived,
        P::ObsPartySkillsDealt => T::HintObsPartySkillsDealt,
        P::ObsPartySkillsUsed => T::HintObsPartySkillsUsed,
        P::ObsPartyDamageDealt => T::HintObsPartyDamageDealt,
        P::ObsPartyDamageReceived => T::HintObsPartyDamageReceived,
        P::ObsPartyHealingDealt => T::HintObsPartyHealingDealt,
        P::ObsPartyHealingReceived => T::HintObsPartyHealingReceived,
        P::TtsProvider => T::HintTtsProvider,
        P::MarketPurchaseReport => T::HintMarketPurchaseReport,
        P::CompletionHeroPortraits => T::HintCompletionHeroPortraits,
        P::AutoChestKey => T::HintAutoChestKey,
        P::AutoChestLockpick => T::HintAutoChestLockpick,
        P::DropUaOnCast => T::HintDropUaOnCast,
        // `GameSettings.cpp` 1844.
        P::AutoReturnOnDefeat => T::HintAutoReturnOnDefeat,
        P::AutoSkipCinematic => T::HintAutoSkipCinematic,
        P::Py4Gw => T::HintPy4Gw,
        P::CompletionWindow => T::HintCompletionWindow,
        P::CompletionHideDone => T::HintCompletionHideDone,
        P::AudioWindow => T::HintAudioWindow,
        P::PlaystyleWindow => T::HintPlaystyleWindow,
        P::TtsDialogs => T::HintTtsDialogs,
        // `TextToSpeechModule.cpp` 1861, 1868, 1891, 1893.
        P::TtsFirstSentence => T::HintTtsFirstSentence,
        P::TtsFirstDialog => T::HintTtsFirstDialog,
        P::TtsStopOnClose => T::HintTtsStopOnClose,
        P::TtsOutposts => T::HintTtsInOutposts,
        P::TtsExplorable => T::HintTtsInExplorable,
        // GWToolbox's help for the bubble rows (1926, 1946-1960).
        P::TtsBubblesOutpost => T::HintTtsOutposts,
        P::TtsBubblesExplorable => T::HintTtsExplorable,
        P::TtsBubblesParty => T::HintTtsBubblesParty,
        P::TtsGoodbyes => T::HintTtsGoodbyes,
        P::TtsNonFriendly => T::HintTtsNonFriendly,
        P::TtsBubbleRange => T::HintTtsBubbleRange,
        P::TtsRaceHuman
        | P::TtsRaceCharr
        | P::TtsRaceNorn
        | P::TtsRaceAsura
        | P::TtsRaceTengu
        | P::TtsRaceDwarf
        | P::TtsRaceCentaur => T::HintTtsRace,
        P::TtsVendors => T::HintTtsVendors,
        // Toasts: one hint per kind of row (no GWToolbox help).
        P::ToastWhisper
        | P::ToastGuild
        | P::ToastAlliance
        | P::ToastTeam
        | P::ToastInvite
        | P::ToastLastToReady
        | P::ToastEveryoneReady
        | P::ToastResurrected => T::HintToastEvent,
        P::FlashWhisper
        | P::FlashGuild
        | P::FlashAlliance
        | P::FlashTeam
        | P::FlashInvite
        | P::FlashLastToReady
        | P::FlashEveryoneReady
        | P::FlashResurrected => T::HintFlashEvent,
        P::ToastWhenMinimised | P::ToastWhenBackground | P::ToastWhenFocused => T::HintToastWhen,
        P::ToastInOutpost | P::ToastInExplorable => T::HintToastWhere,
        // `ToastNotifications.cpp` 603.
        P::ToastChangeTitle => T::HintToastChangeTitle,
        P::QuestPathDotted => T::HintQuestPathDotted,
        // `QuestModule.cpp`'s "Line thickness" has no help; Eden's words.
        P::QuestPathWidth | P::QuestPathWidthPixels => T::HintQuestPathThickness,
        // `GameWorldRenderer.cpp` 590 / 594 / 624.
        P::QuestLineColour => T::HintQuestLineColour,
        P::QuestLineDistance => T::HintQuestLineDistance,
        P::QuestLineFog => T::HintQuestLineFog,
        P::QuestLineOcclude => T::HintQuestLineOcclude,
        // `:602`.
        P::QuestLineLift => T::HintQuestLineLift,
        // `:521`.
        P::QuestLineLerp => T::HintQuestLineLerp,
        // `BondsWidget.cpp` 505-508.
        P::BondsLowAttributeOverlay => T::HintBondsLowAttributeOverlay,
        // `FriendListWindow.cpp`'s helps.
        P::FriendsShowMyStatus => T::HintFriendsShowMyStatus,
        P::FriendsOutpostShowAs => T::HintFriendsOutpostShowAs,
        P::FriendsExplorableShowAs => T::HintFriendsExplorableShowAs,
        P::FriendsLockSize => T::HintFriendsLockSize,
        P::FriendsLockMove => T::HintFriendsLockMove,
        P::FriendsHoverColour => T::HintFriendsHoverColour,
        P::FriendsAddOfflineWhispered => T::HintFriendsAddOfflineWhispered,
        // `ClockWidget.cpp` 82 (its slider's label: no help).
        P::ClockWidgetTextSize => T::HintClockTextSize,
        // OURS.
        P::RenderScale => T::HintRenderScale,
        // OURS.
        P::ShadowSize => T::HintShadowSize,
        P::ShadowFarHalf => T::HintShadowFarHalf,
        P::ShadowTransmit => T::HintShadowTransmit,
        P::ContactShadows => T::HintContactShadows,
        // Eden's words.
        P::AgentAppearanceWindow => T::HintAgentAppearanceWindow,
        // OURS.
        P::HealthBarWidth => T::HintHealthBarWidth,
        P::HealthBarHeight => T::HintHealthBarHeight,
        // Eden's words.
        P::HotkeysActiveInHeader => T::HintHotkeysActiveInHeader,
        P::HotkeysRunInHeader => T::HintHotkeysRunInHeader,
        // GWToolbox's `/fps` (`ChatCommands.cpp` `fps_syntax`).
        P::FrameCap => T::HintFrameCap,
        // `BountyKillTrackerWidget::Description`; OURS.
        P::BountyKillTracker => T::HintBountyKillTracker,
        P::BountyKillTextSize => T::HintBountyKillTextSize,
        // `PacketLoggerWindow.cpp` `ShowHelp`; the timestamp
        // rows have none (OURS).
        P::PacketLoggerWindow => T::HintPacketLoggerWindow,
        P::PacketLoggerTimestamp => T::HintPacketLoggerTimestamp,
        P::PacketLoggerShowHours
        | P::PacketLoggerShowMinutes
        | P::PacketLoggerShowSeconds
        | P::PacketLoggerShowMillis => T::HintPacketLoggerTimestampPart,
        // OURS (GWToolbox's window has no help).
        P::StringDecoderWindow => T::HintStringDecoderWindow,
        // OURS; the CSV row is `PerformanceWindow.cpp` `ShowHelp`.
        P::PerformanceWindow => T::HintPerformanceWindow,
        // OURS.
        P::SkillListWindow => T::HintSkillListWindow,
        // OURS.
        P::DoorMonitorWindow => T::HintDoorMonitorWindow,
        // OURS.
        P::GamePreferencesWindow => T::HintGamePreferencesWindow,
        P::PerformanceSlowThreshold => T::HintPerformanceSlowThreshold,
        P::PerformanceStreamCsv => T::HintPerformanceStreamCsv,
        P::Weather => T::HintWeather,
        P::WeatherAuto => T::HintWeatherAuto,
        P::WeatherChangeMin => T::HintWeatherChangeMin,
        P::WeatherChangeMax => T::HintWeatherChangeMax,
        P::WeatherFog => T::HintWeatherFog,
        P::WeatherSandstorm => T::HintWeatherSandstorm,
        P::WeatherVolumetric => T::HintWeatherVolumetric,
        P::WeatherHideMapOwn => T::HintWeatherHideMapOwn,
        // One hint for the conditions' rows, one for
        // the chances (GWToolbox 1403 / 1579).
        P::WeatherHeavyRain
        | P::WeatherLightRain
        | P::WeatherSnow
        | P::WeatherAshfall
        | P::WeatherBlizzard => T::HintWeatherCondition,
        P::WeatherChanceTemperateLightRain
        | P::WeatherChanceTemperateHeavyRain
        | P::WeatherChanceTemperateFog
        | P::WeatherChanceTropicalHeavyRain
        | P::WeatherChanceTropicalLightRain
        | P::WeatherChanceTropicalFog
        | P::WeatherChanceAridLightRain
        | P::WeatherChanceDesertousLightRain
        | P::WeatherChanceDesertousSandstorm
        | P::WeatherChanceMountainousSnow
        | P::WeatherChanceMountainousBlizzard
        | P::WeatherChanceVolcanicAshfall
        | P::WeatherChanceVolcanicFog => T::HintWeatherChance,
        P::WeatherClimate => T::HintWeatherClimate,
        P::WeatherWindow => T::HintWeatherWindow,
        P::PconsTitleStatus => T::HintPconsTitleStatus,
        P::PconsHideDrunkText => T::HintPconsHideDrunkText,
        P::PconsHideAirText => T::HintPconsHideAirText,
        P::PconsHideDrunkEmotes => T::HintPconsHideDrunkEmotes,
        P::PconsHideDrunkEffect => T::HintPconsHideDrunkEffect,
        // The switch's is GWToolbox's `Description()`, the placed sun's its
        // `HelpMarker`.
        P::DayNight => T::DayNightTip,
        P::DayNightWindow => T::DayNightWindowHint,
        P::DayNightChangeTime => T::DayNightHintChangeTime,
        P::DayNightClockMode => T::DayNightHintClock,
        P::DayNightCycleMinutes => T::DayNightHintCycle,
        P::DayNightFixedHour => T::DayNightHintFixedHour,
        P::DayNightPlaceSun => T::DayNightHintPlaceSun,
        P::DayNightSunAzimuth => T::DayNightHintSunAzimuth,
        P::DayNightSunElevation => T::DayNightHintSunElevation,
        // append above this line
        // every pref with no row (set by the pcons
        // window, the map's marker menu, the Clock widget's place, the world
        // map's elite filter panel, ...) has none. The tests
        // `every_eden_row_has_a_hint_in_every_language` and
        // `only_a_pref_without_a_row_has_no_hint` hold the registry and this
        // list together.
        _ => return None,
    })
}

/// An Eden page button's hint.
#[must_use]
pub const fn action_hint(action: Action) -> Option<T> {
    match action {
        Action::BindSearchKey => Some(T::HintBindSearchKey),
        // (`ItemDrops.cpp` 621 has no help: OURS).
        Action::SpawnBlockedDrops => Some(T::HintSpawnBlockedDrops),
        Action::FavorCheckNow => Some(T::HintFavorCheckNow),
        Action::FavorSoundPlay => Some(T::HintFavorSoundPlay),
        Action::FavorSoundReset => Some(T::HintFavorSoundReset),
        // (`TextToSpeechModule.cpp` 1901 has no help: OURS).
        Action::TtsSignup => Some(T::HintTtsSignup),
        // (`BackupModule.cpp` 480 / 492 have no help: OURS).
        Action::BackupCreate => Some(T::HintBackupCreate),
        Action::BackupBrowse => Some(T::HintBackupBrowse),
        // `TeamspeakModule.cpp` 523's two tooltips, as one.
        Action::Teamspeak3Status | Action::Teamspeak5Status | Action::TwitchStatus => {
            Some(T::HintTeamspeak3Status)
        }
        Action::TwitchGetToken => Some(T::HintTwitchGetToken),
        Action::ShareExport => Some(T::HintShareExport),
        Action::ShareImport => Some(T::HintShareImport),
        Action::ShareUndo => Some(T::HintShareUndo),
        Action::ToastTest => Some(T::HintToastTest),
        Action::SoundDefaults | Action::WindowDefaults | Action::UndoChanges | Action::Pending => {
            None
        }
    }
}

const fn eden(text: T) -> StringKey {
    StringKey::Eden { text, num: None }
}

const fn text_key(text: Text) -> StringKey {
    match text {
        Text::Client(id) => StringKey::Id(id),
        Text::Eden(t) => eden(t),
    }
}

/// The line of `pref`'s default in `prefs`, its device class's (inverted rows
/// show the box's state): on/off, the value, or the drop list's default item.
#[must_use]
pub fn default_keys(
    prefs: &OptionsPrefs,
    pref: EdenPref,
    inverted: bool,
    items: Option<&[(Text, u32)]>,
) -> Vec<StringKey> {
    let id = PrefId::Eden(pref);
    let (Some(s), Some(default)) = (spec(id), prefs.default_of(id)) else {
        return Vec::new();
    };
    if let Some(items) = items
        && let Some(&(label, _)) = items.iter().find(|&&(_, v)| v == default)
    {
        return vec![eden(T::HintDefaultChoice), text_key(label)];
    }
    match s.domain {
        Domain::Bool => {
            vec![on_off_line((default != 0) != inverted)]
        }
        Domain::Range(..) | Domain::Set(_) => match super::values::default_key(id, default) {
            Some(value) => vec![eden(T::HintDefaultChoice), value],
            None => vec![StringKey::Eden {
                text: T::HintDefaultValue,
                num: Some(default),
            }],
        },
    }
}

/// The default line of a box that starts `on` or off.
const fn on_off_line(on: bool) -> StringKey {
    eden(if on {
        T::HintDefaultOn
    } else {
        T::HintDefaultOff
    })
}

/// A row's hint, then a line break and its default in `prefs`; `None` for a
/// row that is not Eden's (the client's own rows have no tip).
#[must_use]
#[allow(clippy::too_many_lines, reason = "one arm per row kind")]
pub fn row_keys(row: &Row, prefs: &OptionsPrefs) -> Option<Vec<StringKey>> {
    let (pref, inverted, items) = match *row {
        // An optional feature's box: its module's `Description()` where
        // GWToolbox has one, else its switch's hint; then the default.
        Row::Check {
            name: super::MODULE_BOX,
            pref: PrefId::Eden(pref),
            ..
        } => {
            let tip = super::registry::MODULES
                .iter()
                .find(|m| m.pref == pref)
                .and_then(|m| m.tip)
                .or(hint(pref))?;
            let mut keys = vec![eden(tip), StringKey::Id(LINE_BREAK)];
            keys.extend(default_keys(prefs, pref, false, None));
            return Some(keys);
        }
        Row::Check {
            pref: PrefId::Eden(pref),
            inverted,
            ..
        } => (pref, inverted, None),
        Row::Slider {
            pref: PrefId::Eden(pref),
            ..
        }
        | Row::Number {
            pref: PrefId::Eden(pref),
            ..
        } => (pref, false, None),
        Row::Drop {
            pref: PrefId::Eden(pref),
            items,
            ..
        } => (pref, false, Some(items)),
        Row::Button { action, .. } => return action_hint(action).map(|t| vec![eden(t)]),
        // The list's hint (its defaults are GWToolbox's
        // list, named in the hint where it has one).
        Row::List { list, .. } => return Some(vec![eden(list.spec().hint)]),
        // A colour's default is named, not printed.
        Row::Colour {
            pref: PrefId::Eden(pref),
            ..
        } => {
            return Some(vec![
                eden(hint(pref)?),
                StringKey::Id(LINE_BREAK),
                eden(T::HintDefaultColour),
            ]);
        }
        // The title list edits both words; its hint has no single default.
        // Built, the list is one box per title.
        Row::Titles
        | Row::Check {
            pref: PrefId::TitleShown(_),
            ..
        } => return hint(EdenPref::TitleShowLow).map(|t| vec![eden(t)]),
        // A refrain's box carries GWToolbox's
        // `refrain_help_text`; the others the boxes' line.
        Row::Check {
            pref: PrefId::BondEnabled(b),
            ..
        } => {
            let text = if eden_client::qol::bonds::is_refrain(usize::from(b)) {
                T::HintBondRefrain
            } else {
                T::HintBondsEnabled
            };
            return Some(vec![eden(text)]);
        }
        Row::Bonds => return Some(vec![eden(T::HintBondsEnabled)]),
        Row::Modules => return Some(vec![eden(T::OptionsModulesNote)]),
        // GWToolbox's line under the heading.
        Row::SettingCommands { .. } => return Some(vec![eden(T::HintTbSettingHelp)]),
        // A toolbox window's layout rows: a box names its default; a place
        // or a size starts at the window's own, so has none to name.
        Row::Check {
            pref: PrefId::ToolboxWindow(_, field),
            ..
        } => {
            let on = eden_client::options::toolbox_window::default(field)? != 0;
            return Some(vec![
                eden(toolbox_window_hint(field)?),
                StringKey::Id(LINE_BREAK),
                on_off_line(on),
            ]);
        }
        Row::Slider {
            pref: PrefId::ToolboxWindow(_, field),
            ..
        }
        | Row::Drop {
            pref: PrefId::ToolboxWindow(_, field),
            ..
        } => return toolbox_window_hint(field).map(|t| vec![eden(t)]),
        Row::ToolboxWindow { .. } => return Some(vec![eden(T::HintTbShowTitlebar)]),
        // A widget's snap rows.
        Row::Drop {
            pref: PrefId::WidgetSnap(..),
            ..
        } => return Some(vec![eden(T::HintTbSnapToFrame)]),
        // Its place and locks.
        Row::Slider {
            pref: PrefId::WidgetSnap(_, field),
            ..
        }
        | Row::Check {
            pref: PrefId::WidgetSnap(_, field),
            ..
        } => {
            use eden_client::options::widget_snap as ws;
            let text = match field {
                ws::X | ws::Y => T::HintTbSnapOffset,
                ws::LOCK_MOVE => T::HintTbWidgetLockPosition,
                ws::LOCK_SIZE => T::HintTbWidgetLockSize,
                _ => T::HintTbWidgetGeometry,
            };
            return Some(vec![eden(text)]);
        }
        // An element's lock and position.
        Row::Check {
            pref: PrefId::Breakout(_, field),
            ..
        }
        | Row::Slider {
            pref: PrefId::Breakout(_, field),
            ..
        } => {
            use eden_client::options::breakout as f;
            let text = if field == f::LOCK {
                T::HintBreakoutLock
            } else {
                T::HintBreakoutPos
            };
            return Some(vec![eden(text)]);
        }
        _ => return None,
    };
    let mut keys = vec![eden(hint(pref)?), StringKey::Id(LINE_BREAK)];
    keys.extend(default_keys(prefs, pref, inverted, items));
    Some(keys)
}

/// A toolbox window's layout row's hint, by its
/// field (`eden_client::options::toolbox_window`); the two of a size share
/// GWToolbox's one help.
const fn toolbox_window_hint(field: u8) -> Option<T> {
    use eden_client::options::toolbox_window as f;
    Some(match field {
        f::TITLEBAR => T::HintTbShowTitlebar,
        f::CLOSE => T::HintTbShowClose,
        f::AUTO_SIZE => T::HintTbAutoSize,
        f::COLLAPSE_RESIZE => T::HintTbCollapseResize,
        f::COLLAPSED_W | f::COLLAPSED_H => T::HintTbCollapsedSize,
        f::EXPANDED_W | f::EXPANDED_H => T::HintTbExpandedSize,
        f::POS_X | f::POS_Y | f::SIZE_W | f::SIZE_H => T::HintTbGeometry,
        f::LOCK_MOVE => T::HintTbLockPosition,
        f::LOCK_SIZE => T::HintTbLockSize,
        f::SNAP_FRAME => T::HintTbSnapToFrame,
        f::SNAP_X | f::SNAP_Y => T::HintTbSnapOffset,
        _ => return None,
    })
}

/// The overlay frame that draws the hovered row's hint.
#[derive(Debug, Default)]
pub struct HintTip {
    owner: Option<Rect>,
    keys: Vec<StringKey>,
    generation: u32,
}

impl HintTip {
    /// Opens the overlay over the whole of `tree`'s root, mouse off.
    pub fn open(tree: &mut Tree) -> FrameId {
        let root = tree.root();
        let screen = tree.rect(root).unwrap_or_default();
        let id = tree.add(root, FrameSpec::new(screen, Box::new(Self::default())));
        tree.set_mouse_enabled(id, false);
        tree.set_identity(id, None, Some("EdenHint"));
        id
    }

    /// Shows `keys` for the row at `owner` (absolute), or nothing.
    pub fn set(tree: &mut Tree, id: FrameId, shown: Option<(Rect, Vec<StringKey>)>) {
        let screen = tree.rect(tree.root()).unwrap_or_default();
        if let Some(c) = tree.control_mut::<Self>(id) {
            let (owner, keys) = shown.map_or((None, Vec::new()), |(r, k)| (Some(r), k));
            if c.keys != keys {
                c.generation = c.generation.wrapping_add(1);
            }
            c.owner = owner;
            c.keys = keys;
        }
        tree.set_rect(id, screen);
    }

    /// The hint shown (a probe for tests).
    #[must_use]
    pub fn keys(&self) -> &[StringKey] {
        &self.keys
    }

    /// The rect the tip is placed on (a probe for tests).
    #[must_use]
    pub const fn owner(&self) -> Option<Rect> {
        self.owner
    }

    /// The keys' landed texts one after another; `None` until all landed.
    fn text(&self, res: &mut Resources) -> Option<(RichText, u32)> {
        let mut runs = Vec::new();
        let mut generation = self.generation;
        for &key in &self.keys {
            let StringState::Ready(landed) = res.strings().get(key) else {
                return None;
            };
            generation = generation.wrapping_add(res.strings().version(key));
            runs.extend(landed.rich().runs.iter().cloned());
        }
        (!runs.is_empty()).then(|| {
            let rich = RichText {
                runs,
                anchors: Vec::new(),
            };
            (rich, generation)
        })
    }
}

impl Control for HintTip {
    fn kind(&self) -> &'static str {
        "eden_hint"
    }

    fn draw(&self, view: &FrameView<'_>, out: &mut DrawList, res: &mut Resources) {
        let Some(owner) = self.owner else {
            return;
        };
        let Some((rich, generation)) = self.text(res) else {
            return;
        };
        tooltip::draw_text_tip(
            out,
            res,
            view.scale,
            owner,
            &TipPlacement::default(),
            &rich,
            &[],
            HINT_FRAME,
            generation,
        );
    }
}

#[cfg(test)]
mod tests;
