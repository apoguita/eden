//! The registry's rows, one setting each.

use eden_client::day_night::rows as day_rows;
use eden_client::eden_text::EdenText;
use eden_client::options::{Category, EdenPref, PrefId, quest_path, timer};
use eden_client::pcons;
use eden_client::qol::lists::ListId;
// `T`: the qol rows' labels, so each entry fits a line.
use eden_client::eden_text::EdenText as T;

use super::super::pages::{Action, BackupLine, Status, Text, Ts3Line, TtsLine};
#[allow(clippy::wildcard_imports, reason = "the rows use nearly all of it")]
use super::build::*;
use super::{Control, Origin, Setting, Target};

/// Every Eden setting, in page order within each category. The rows kept
/// today's text, prefs, bounds and order inside each block; only the tab
/// moved (it was `EDEN_GRAPHICS` and `EDEN_INTERFACE`).
#[rustfmt::skip]
pub const SETTINGS: &[Setting] = &[
    // Graphics: each applies at once or at the next map load
    // (`eden_render::switches`).
    Setting {
        keywords: &["shadow"],
        ..setting(
            EdenPref::Shadows,
            Category::Graphics,
            GRAPHICS,
            EdenText::OptionsShadows,
            Control::Drop {
                name: "EdenShadows",
                items: SHADOW_MODES,
            },
            Origin::Eden,
        )
    },
    // OURS, the dynamic shadow map's side.
    Setting {
        keywords: &["shadow", "shadow map", "resolution"],
        ..setting(
            EdenPref::ShadowSize,
            Category::Graphics,
            GRAPHICS,
            EdenText::OptionsShadowSize,
            Control::Drop {
                name: "EdenShadowSize",
                items: SHADOW_SIZE_ITEMS,
            },
            Origin::Eden,
        )
    },
    // OURS, the far cascades at half resolution.
    graphics(EdenPref::ShadowFarHalf, EdenText::OptionsShadowFarHalf, &["shadow", "shadow map", "cascade", "half", "resolution"]),
    // OURS, the tinted shadows of translucent casters.
    graphics(EdenPref::ShadowTransmit, EdenText::OptionsShadowTransmit, &["shadow", "translucent", "glass", "leaves", "tint"]),
    // OURS, the contact shadows.
    graphics(EdenPref::ContactShadows, EdenText::OptionsContactShadows, &["shadow", "contact"]),
    // GWToolbox's `/fps` cap (0 = the Frame Limiter's choice).
    Setting {
        keywords: &["fps", "frame limit", "frame cap"],
        ..setting(
            EdenPref::FrameCap,
            Category::Graphics,
            GRAPHICS,
            EdenText::OptionsFrameCap,
            slider(0, eden_client::options::FRAME_CAP_MAX),
            gwtb("ChatCommands.cpp"),
        )
    },
    // `eden_client::weather`; the master switch is
    // OURS, the rest GWToolbox's `WeatherModule` settings.
    Setting { keywords: &["weather", "rain", "snow"], ..setting(EdenPref::Weather, Category::Graphics, GRAPHICS, EdenText::OptionsWeather, CHECK, Origin::Eden) },
    setting(EdenPref::WeatherAuto, Category::Graphics, GRAPHICS, EdenText::OptionsWeatherAuto, sub(EdenPref::Weather), gwtb("WeatherModule.cpp")),
    setting(
        EdenPref::WeatherChangeMin,
        Category::Graphics,
        GRAPHICS,
        EdenText::OptionsWeatherChangeMin,
        slider(
            eden_client::weather::CHANGE_MINUTES_ROW.0,
            eden_client::weather::CHANGE_MINUTES_ROW.1,
        ),
        gwtb("WeatherModule.cpp"),
    ),
    setting(
        EdenPref::WeatherChangeMax,
        Category::Graphics,
        GRAPHICS,
        EdenText::OptionsWeatherChangeMax,
        slider(
            eden_client::weather::CHANGE_MINUTES_ROW.0,
            eden_client::weather::CHANGE_MINUTES_ROW.1,
        ),
        gwtb("WeatherModule.cpp"),
    ),
    setting(EdenPref::WeatherFog, Category::Graphics, GRAPHICS, EdenText::OptionsWeatherFog, sub(EdenPref::Weather), gwtb("WeatherModule.cpp")),
    setting(EdenPref::WeatherSandstorm, Category::Graphics, GRAPHICS, EdenText::OptionsWeatherSandstorm, sub(EdenPref::Weather), gwtb("WeatherModule.cpp")),
    setting(EdenPref::WeatherHideMapOwn, Category::Graphics, GRAPHICS, EdenText::OptionsWeatherHideMapOwn, sub(EdenPref::Weather), gwtb("WeatherModule.cpp")),
    // OURS, the fog as a froxel volume.
    setting(EdenPref::WeatherVolumetric, Category::Graphics, GRAPHICS, EdenText::OptionsWeatherVolumetric, sub(EdenPref::Weather), Origin::Eden),
    graphics(EdenPref::Oit, EdenText::OptionsOit, &["oit", "transparency"]),
    graphics(EdenPref::AmbientOcclusion, EdenText::OptionsAmbientOcclusion, &["ao", "ssao", "gtao", "screen-space"]),
    // OURS, the AO at half resolution.
    graphics(EdenPref::AoHalf, EdenText::OptionsAoHalf, &["ao", "ssao", "gtao", "screen-space", "half", "resolution"]),
    // OURS, the light of what glows in the picture.
    graphics(EdenPref::ScreenLight, EdenText::OptionsScreenLight, &["ssli", "ssgi", "light", "fire", "glow"]),
    graphics(EdenPref::WaterReflections, EdenText::OptionsWaterReflections, &["water"]),
    // OURS, the water that knows its depth, and the light it throws.
    graphics(EdenPref::WaterDepth, EdenText::OptionsWaterDepth, &["water", "depth", "shore", "caustics", "light"]),
    // OURS: the reflection probe's cube.
    graphics(EdenPref::ReflectionProbe, EdenText::OptionsReflectionProbe, &["reflection", "probe", "cubemap"]),
    // OURS, the far agents' shadow cut.
    graphics(EdenPref::AgentShadowCut, EdenText::OptionsAgentShadowCut, &["shadow", "agents", "distance", "far"]),
    graphics(EdenPref::HeatHaze, EdenText::OptionsHeatHaze, &[]),
    graphics(EdenPref::Particles, EdenText::OptionsParticles, &[]),
    graphics(EdenPref::TerrainGloss, EdenText::OptionsTerrainGloss, &[]),
    graphics(EdenPref::CloudSheet, EdenText::OptionsCloudSheet, &["clouds"]),
    graphics(EdenPref::ShoreFoam, EdenText::OptionsShoreFoam, &[]),
    graphics(EdenPref::StageClamp, EdenText::OptionsStageClamp, &["d3d9", "dx9"]),
    // Interface.
    setting(EdenPref::CameraSmoothing, Category::Interface, CAMERA, EdenText::OptionsCameraSmoothing, CHECK, Origin::Eden),
    // OURS: the client's compass buttons, Eden's row or arc.
    setting(
        EdenPref::CompassFlagLayout,
        Category::Interface,
        PARTY,
        EdenText::OptionsCompassFlagLayout,
        Control::Drop {
            name: "EdenCompassFlagLayout",
            items: COMPASS_FLAG_LAYOUTS,
        },
        Origin::Eden,
    ),
    // OURS: heroes 4–7's flags numbered.
    setting(EdenPref::HeroFlagNumbers, Category::Interface, PARTY, EdenText::OptionsHeroFlagNumbers, CHECK, Origin::Eden),
    // (OURS): the login screen's logo row;
    // a click on the logo cycles it too.
    setting(EdenPref::LoginLogo, Category::Interface, EDEN_INTERFACE, EdenText::OptionsLoginLogo, slider(0, 7), Origin::Eden),
    // GWToolbox's `PartyWindowModule` "Add custom sorting to party window".
    setting(EdenPref::PartySort, Category::Interface, PARTY, EdenText::OptionsPartySort, CHECK, gwtb("PartyWindowModule.cpp")),
    // GWToolbox's `HeroPanelPositionModule::position_key_mode`.
    setting(EdenPref::HeroPanelByHero, Category::Interface, PARTY, EdenText::OptionsHeroPanelByHero, CHECK, gwtb("HeroPanelPositionModule.cpp")),
    // OURS: the hero panels snap and join.
    setting(EdenPref::HeroPanelSnap, Category::Interface, PARTY, EdenText::OptionsHeroPanelSnap, CHECK, Origin::Eden),
    // GWToolbox's `GameSettings::useful_level_progress_label` (`df4d30ba3`).
    setting(EdenPref::XpProgressLabel, Category::Interface, EXPERIENCE, EdenText::OptionsXpProgress, CHECK, gwtb("GameSettings.cpp")),
    // Combat: GWToolbox's `SkillbarWidget` and `EffectsMonitorWidget` (OURS;
    // their settings that are not colours, `eden_ui::game::widgets::countdown`).
    setting(EdenPref::SkillRecharge, Category::Combat, SKILLBAR, EdenText::OptionsSkillRecharge, CHECK, gwtb(SKILLBAR_FILE)),
    setting(EdenPref::SkillRoundUp, Category::Combat, SKILLBAR, EdenText::OptionsRoundUp, sub(EdenPref::SkillRecharge), gwtb(SKILLBAR_FILE)),
    setting(EdenPref::SkillDecimals, Category::Combat, SKILLBAR, EdenText::OptionsDecimalThreshold, slider(0, timer::DECIMAL_MS_MAX), gwtb(SKILLBAR_FILE)),
    setting(EdenPref::SkillDurationPaint, Category::Combat, SKILLBAR, EdenText::OptionsDurationPaint, sub(EdenPref::SkillRecharge), gwtb(SKILLBAR_FILE)),
    setting(
        EdenPref::SkillMediumThreshold,
        Category::Combat,
        SKILLBAR,
        EdenText::OptionsMediumThreshold,
        slider(timer::THRESHOLD_MS_MIN, timer::THRESHOLD_MS_MAX),
        gwtb(SKILLBAR_FILE),
    ),
    setting(
        EdenPref::SkillShortThreshold,
        Category::Combat,
        SKILLBAR,
        EdenText::OptionsShortThreshold,
        slider(timer::THRESHOLD_MS_MIN, timer::THRESHOLD_MS_MAX),
        gwtb(SKILLBAR_FILE),
    ),
    // `SkillbarWidget::DrawSettingsInternal`'s "Text size".
    setting(EdenPref::SkillTextSize, Category::Combat, SKILLBAR, EdenText::OptionsTextSize, slider(timer::TEXT_PX_MIN, timer::TEXT_PX_MAX), gwtb(SKILLBAR_FILE)),
    setting(EdenPref::EffectDurations, Category::Combat, EFFECTS, EdenText::OptionsEffectDurations, CHECK, gwtb(EFFECTS_FILE)),
    setting(EdenPref::EffectRoundUp, Category::Combat, EFFECTS, EdenText::OptionsRoundUp, sub(EdenPref::EffectDurations), gwtb(EFFECTS_FILE)),
    setting(EdenPref::EffectDecimals, Category::Combat, EFFECTS, EdenText::OptionsDecimalThreshold, slider(0, timer::DECIMAL_MS_MAX), gwtb(EFFECTS_FILE)),
    setting(EdenPref::EffectMaxSeconds, Category::Combat, EFFECTS, EdenText::OptionsEffectMaxSeconds, slider(0, timer::MAX_SECONDS), gwtb(EFFECTS_FILE)),
    // `EffectsMonitorWidget.cpp` 411.
    setting(EdenPref::EffectVanquishCounter, Category::Combat, EFFECTS, EdenText::OptionsEffectVanquishCounter, sub(EdenPref::EffectDurations), gwtb(EFFECTS_FILE)),
    // `EffectsMonitorWidget.cpp` 412.
    setting(EdenPref::EffectTrackSpirits, Category::Combat, EFFECTS, EdenText::OptionsEffectTrackSpirits, sub(EdenPref::EffectDurations), gwtb(EFFECTS_FILE)),
    // Chat: GWToolbox's Chat Log.
    setting(EdenPref::KeepChat, Category::Chat, CHAT_LOG, EdenText::OptionsKeepChat, CHECK, gwtb("Unused/ChatLog.cpp")),
    setting(EdenPref::SaveChat, Category::Chat, CHAT_LOG, EdenText::OptionsSaveChat, CHECK, Origin::Eden),
    setting(EdenPref::CommandSuggest, Category::Chat, CHAT_LOG, EdenText::OptionsCommandSuggest, CHECK, Origin::Eden),
    // Items: GWToolbox's `InventoryManager`.
    setting(EdenPref::ItemHighlight, Category::Items, INVENTORY, EdenText::OptionsItemHighlight, CHECK, gwtb("InventoryManager.cpp")),
    setting(EdenPref::IdentifyAllMenu, Category::Items, INVENTORY, EdenText::OptionsIdentifyAllMenu, CHECK, gwtb("InventoryManager.cpp")),
    setting(EdenPref::SalvageAllMenu, Category::Items, INVENTORY, EdenText::OptionsSalvageAllMenu, CHECK, gwtb("InventoryManager.cpp")),
    setting(EdenPref::SortInventoryMenu, Category::Items, INVENTORY, EdenText::OptionsSortInventoryMenu, CHECK, gwtb("InventoryManager.cpp")),
    setting(EdenPref::SortEquipmentPack, Category::Items, INVENTORY, EdenText::OptionsSortEquipmentPack, sub(EdenPref::SortInventoryMenu), gwtb("InventorySorting.cpp")),
    // Items (consumables used from the inventory): GWToolbox's `AlcoholWidget`
    // and its one setting, then its Pcons window and delays. The pcons' enable
    // mask has no row: the window's icons set it.
    setting(EdenPref::AlcoholWidget, Category::Items, ALCOHOL, EdenText::OptionsAlcoholWidget, CHECK, gwtb(ALCOHOL_FILE)),
    setting(EdenPref::AlcoholOnlyDrunk, Category::Items, ALCOHOL, EdenText::OptionsAlcoholOnlyDrunk, sub(EdenPref::AlcoholWidget), gwtb(ALCOHOL_FILE)),
    setting(EdenPref::PconsWindow, Category::Items, PCONS, EdenText::OptionsPconsWindow, CHECK, gwtb(PCONS_FILE)),
    setting(EdenPref::PconsEnabled, Category::Items, PCONS, EdenText::PconsTitle, Control::NoRow, gwtb(PCONS_FILE)),
    setting(EdenPref::PconsDisableNotFound, Category::Items, PCONS, EdenText::OptionsPconsDisableNotFound, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsDelay, Category::Items, PCONS, EdenText::OptionsPconsDelay, slider(pcons::DELAY_MIN_MS, pcons::DEFAULT_DELAY_MS), gwtb(PCONS_FILE)),
    setting(EdenPref::LunarsDelay, Category::Items, PCONS, EdenText::OptionsLunarsDelay, slider(pcons::DELAY_MIN_MS, pcons::LUNAR_DELAY_MAX_MS), gwtb(PCONS_FILE)),
    // GWToolbox's "Auto Disable on Vanquish/Dungeon/Mission completion"
    // (`PconsWindow.cpp:962`-`:966`), under the window's switch as
    // "Disable when not found" is.
    setting(EdenPref::PconsOffVanquish, Category::Items, PCONS, EdenText::OptionsPconsOffVanquish, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsOffDungeon, Category::Items, PCONS, EdenText::OptionsPconsOffDungeon, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsOffMission, Category::Items, PCONS, EdenText::OptionsPconsOffMission, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    // "Auto Disable on cinematic" (`f45b4ccf0`).
    setting(EdenPref::PconsOffCinematic, Category::Items, PCONS, EdenText::OptionsPconsOffCinematic, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    // `PconsWindow.cpp` 860, 964, 866 (the rest of its
    // settings: not built).
    setting(EdenPref::PconsShowEnableButton, Category::Items, PCONS, EdenText::OptionsPconsShowEnableButton, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsOffMapChange, Category::Items, PCONS, EdenText::OptionsPconsOffMapChange, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsHideCityExplorable, Category::Items, PCONS, EdenText::OptionsPconsHideCity, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    // `PconsWindow.cpp` 868, 874, 878, 886, 984, 986, 795.
    setting(EdenPref::PconsTickWithPcons, Category::Items, PCONS, EdenText::OptionsPconsTickWithPcons, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsShowStorage, Category::Items, PCONS, EdenText::OptionsPconsShowStorage, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsShiftCategory, Category::Items, PCONS, EdenText::OptionsPconsShiftCategory, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsShowAutoOff, Category::Items, PCONS, EdenText::OptionsPconsShowAutoOff, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsOffFinalRoom, Category::Items, PCONS, EdenText::OptionsPconsOffFinalRoom, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsOffObjectives, Category::Items, PCONS, EdenText::OptionsPconsOffObjectives, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsHideLunarSkills, Category::Items, PCONS, EdenText::OptionsPconsHideLunarSkills, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    // `PconsWindow.cpp` 866.
    setting(EdenPref::PconsByCharacter, Category::Items, PCONS, EdenText::OptionsPconsByCharacter, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    // `PconsWindow.cpp` 872.
    setting(EdenPref::PconsRefill, Category::Items, PCONS, EdenText::OptionsPconsRefill, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    // `DrawSettingsInternal`'s "Enabled", then `kOptions` in its order, the
    // rows Eden's Cartographer reads (`maps_hud::carto`).
    setting(EdenPref::CartoEnabled, Category::Maps, CARTO, EdenText::OptionsCartoEnabled, CHECK, gwtb(CARTO_FILE)),
    setting(EdenPref::CartoShowFog, Category::Maps, CARTO, EdenText::OptionsCartoShowFog, sub(EdenPref::CartoEnabled), gwtb(CARTO_FILE)),
    setting(EdenPref::CartoShowStandCells, Category::Maps, CARTO, EdenText::OptionsCartoStandCells, sub(EdenPref::CartoEnabled), gwtb(CARTO_FILE)),
    setting(EdenPref::CartoWholeContinent, Category::Maps, CARTO, EdenText::OptionsCartoWholeContinent, sub(EdenPref::CartoEnabled), gwtb(CARTO_FILE)),
    setting(EdenPref::CartoShowGrid, Category::Maps, CARTO, EdenText::OptionsCartoGrid, sub(EdenPref::CartoEnabled), gwtb(CARTO_FILE)),
    setting(EdenPref::CartoShowUncoverable, Category::Maps, CARTO, EdenText::OptionsCartoUncoverable, sub(EdenPref::CartoEnabled), gwtb(CARTO_FILE)),
    setting(EdenPref::CartoGateGlitch, Category::Maps, CARTO, EdenText::OptionsCartoGateGlitch, sub(EdenPref::CartoEnabled), gwtb(CARTO_FILE)),
    setting(EdenPref::CartoShowUnexpected, Category::Maps, CARTO, EdenText::OptionsCartoUnexpected, sub(EdenPref::CartoEnabled), gwtb(CARTO_FILE)),
    setting(EdenPref::CartoBirdsEye, Category::Maps, CARTO, EdenText::OptionsCartoBirdsEye, sub(EdenPref::CartoEnabled), gwtb(CARTO_FILE)),
    setting(EdenPref::CartoSetQuestMarker, Category::Maps, CARTO, EdenText::OptionsCartoQuestMarker, sub(EdenPref::CartoEnabled), gwtb(CARTO_FILE)),
    // Maps: GWToolbox's quest path (`QuestModule`
    // surfaces, `PathfindingWindow` "Path recalc distance"), under an off
    // switch.
    setting(EdenPref::QuestPath, Category::Maps, MAP_MODS, EdenText::OptionsQuestPath, CHECK, gwtb(QUEST_FILE)),
    setting(EdenPref::QuestPathCompass, Category::Maps, MAP_MODS, EdenText::OptionsQuestPathCompass, sub(EdenPref::QuestPath), gwtb(QUEST_FILE)),
    setting(EdenPref::QuestPathMissionMap, Category::Maps, MAP_MODS, EdenText::OptionsQuestPathMissionMap, sub(EdenPref::QuestPath), gwtb(QUEST_FILE)),
    setting(EdenPref::QuestPathWorldMap, Category::Maps, MAP_MODS, EdenText::OptionsQuestPathWorldMap, sub(EdenPref::QuestPath), gwtb(QUEST_FILE)),
    // GWToolbox's "Terrain" (`draw_quest_path_on_terrain`).
    setting(EdenPref::QuestPathTerrain, Category::Maps, MAP_MODS, EdenText::OptionsQuestPathTerrain, sub(EdenPref::QuestPath), gwtb(QUEST_FILE)),
    // "Line thickness" (`line_width`, every surface), after "Terrain".
    setting(EdenPref::QuestPathWidth, Category::Maps, MAP_MODS, EdenText::OptionsQuestPathThickness, LINE_WIDTH_VALUE, gwtb(QUEST_FILE)),
    setting(EdenPref::QuestPathWidthPixels, Category::Maps, MAP_MODS, EdenText::OptionsQuestPathWidthUnit, LINE_WIDTH_UNIT, gwtb(QUEST_FILE)),
    setting(
        EdenPref::QuestPathRecalc,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsQuestPathRecalc,
        slider(quest_path::RECALC_MIN, quest_path::RECALC_MAX),
        gwtb("PathfindingWindow.cpp"),
    ),
    // `PathfindingWindow.cpp` 2563-2582: the navmesh overlay and, under
    // it, its spacing and colours.
    setting(EdenPref::NavmeshOverlay, Category::Maps, MAP_MODS, EdenText::OptionsNavmeshOverlay, CHECK, gwtb("PathfindingWindow.cpp")),
    setting(
        EdenPref::NavmeshSampleSpacing,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsNavmeshSampleSpacing,
        slider(
            eden_client::navmesh_overlay::SPACING_RANGE.0,
            eden_client::navmesh_overlay::SPACING_RANGE.1,
        ),
        gwtb("PathfindingWindow.cpp"),
    ),
    setting(EdenPref::NavmeshWallColour, Category::Maps, MAP_MODS, EdenText::OptionsNavmeshWallColour, Control::Colour, gwtb("PathfindingWindow.cpp")),
    setting(EdenPref::NavmeshWallColourHi, Category::Maps, MAP_MODS, EdenText::OptionsNavmeshWallColourHi, Control::Colour, gwtb("PathfindingWindow.cpp")),
    setting(EdenPref::NavmeshConnectionColour, Category::Maps, MAP_MODS, EdenText::OptionsNavmeshConnectionColour, Control::Colour, gwtb("PathfindingWindow.cpp")),
    setting(EdenPref::NavmeshConnectionColourHi, Category::Maps, MAP_MODS, EdenText::OptionsNavmeshConnectionColourHi, Control::Colour, gwtb("PathfindingWindow.cpp")),
    // "World map line width" (`navmesh_world_map_line_width`).
    setting(EdenPref::NavmeshWorldWidth, Category::Maps, MAP_MODS, EdenText::OptionsNavmeshWorldWidth, LINE_WIDTH_VALUE, gwtb("PathfindingWindow.cpp")),
    setting(EdenPref::NavmeshWorldWidthPixels, Category::Maps, MAP_MODS, EdenText::OptionsNavmeshWorldWidthUnit, LINE_WIDTH_UNIT, gwtb("PathfindingWindow.cpp")),
    // The quest marker: the map's context menu sets it; no Options row.
    setting(EdenPref::QuestMarker, Category::Maps, MAP_MODS, EdenText::MapPlaceMarker, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::QuestMarkerWorld, Category::Maps, MAP_MODS, EdenText::MapPlaceMarker, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::QuestMarkerX, Category::Maps, MAP_MODS, EdenText::MapPlaceMarker, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::QuestMarkerY, Category::Maps, MAP_MODS, EdenText::MapPlaceMarker, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    // `show_any_elite_capture_locations`; the two masks
    // have no row yet (theirs are toggle buttons per profession / campaign).
    // OURS: the wheel zooms the world map.
    setting(EdenPref::WorldMapWheelZoom, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapWheelZoom, CHECK, Origin::Eden),
    setting(EdenPref::WorldMapEliteLocations, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, CHECK, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapEliteProfessions, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapEliteCampaigns, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapEliteHideCaptured, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    // Set from the world map panel, as GWToolbox's.
    setting(EdenPref::WorldMapEliteProfColours, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapShowAllAreas, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    // The panel's three boxes; their colours as rows
    // (the panel holds check boxes only).
    setting(EdenPref::WorldMapHighlightLocked, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapAllQuests, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapToolboxLines, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapQuestColours, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapEliteLocations, Control::NoRow, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapLockedColour, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapLockedColour, Control::Colour, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapQuestOtherColour, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapQuestOtherColour, Control::Colour, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::WorldMapQuestActiveColour, Category::Maps, MAP_MODS, EdenText::OptionsWorldMapQuestActiveColour, Control::Colour, gwtb("WorldMapWidget.cpp")),
    // GWToolbox's `QuestModule` "Double click a quest … to travel", its
    // world-map quest menu, "Keep current quest when accepting a new
    // one" and its missing quest-info fetch.
    setting(EdenPref::QuestDoubleClickTravel, Category::Maps, QUESTS, EdenText::OptionsQuestDoubleClickTravel, CHECK, gwtb(QUEST_FILE)),
    setting(EdenPref::WorldMapQuestMenu, Category::Maps, QUESTS, EdenText::OptionsWorldMapQuestMenu, CHECK, gwtb("WorldMapWidget.cpp")),
    setting(EdenPref::QuestKeepCurrent, Category::Maps, QUESTS, EdenText::OptionsQuestKeepCurrent, CHECK, gwtb(QUEST_FILE)),
    setting(EdenPref::QuestFetchMissing, Category::Maps, QUESTS, EdenText::OptionsQuestFetchMissing, CHECK, gwtb(QUEST_FILE)),
    // GWToolbox's quality-of-life switches (`eden_client::qol`),
    // under its heading in each category (System, Combat, Chat, Items,
    // Interface).
    qol(EdenPref::WindowTitle, Category::System, T::OptionsWindowTitle, CHECK, GAME),
    // `SettingsWindow.cpp` 438 (Eden's settings window is
    // this dialog).
    qol(EdenPref::OptionsHideInExplorable, Category::System, T::OptionsHideInExplorable, CHECK, "SettingsWindow.cpp"),
    qol(EdenPref::FlashZoning, Category::System, T::OptionsFlashZoning, CHECK, GAME),
    qol(EdenPref::FlashCinematic, Category::System, T::OptionsFlashCinematic, CHECK, GAME),
    qol(EdenPref::FlashTrade, Category::System, T::OptionsFlashTrade, CHECK, GAME),
    qol(EdenPref::FlashNamePing, Category::System, T::OptionsFlashNamePing, CHECK, GAME),
    // "Show Guild Wars in foreground when:", after the
    // flashes as GWToolbox's settings order them (`GameSettings.cpp`
    // 816–830).
    qol(EdenPref::FocusLaunch, Category::System, T::OptionsFocusLaunch, CHECK, GAME),
    qol(EdenPref::FocusZoning, Category::System, T::OptionsFocusZoning, CHECK, GAME),
    qol(EdenPref::FocusTrade, Category::System, T::OptionsFocusTrade, CHECK, GAME),
    qol(EdenPref::HealthWidget, Category::Combat, T::OptionsHealthWidget, CHECK, HEALTH),
    qol(EdenPref::HealthHideOutpost, Category::Combat, T::OptionsHideInOutpost, sub(EdenPref::HealthWidget), HEALTH),
    // `HealthWidget.cpp` 109.
    qol(EdenPref::HealthClickPrint, Category::Combat, T::OptionsHealthClickPrint, sub(EdenPref::HealthWidget), HEALTH),
    qol(EdenPref::DistanceWidget, Category::Combat, T::OptionsDistanceWidget, CHECK, DISTANCE),
    qol(EdenPref::DistanceHideOutpost, Category::Combat, T::OptionsHideInOutpost, sub(EdenPref::DistanceWidget), DISTANCE),
    qol(EdenPref::BlockFactionFloat, Category::Combat, T::OptionsBlockFactionFloat, CHECK, GAME),
    qol(EdenPref::BlockXpFloat, Category::Combat, T::OptionsBlockXpFloat, CHECK, GAME),
    qol(EdenPref::BlockZeroXpFloat, Category::Combat, T::OptionsBlockZeroXpFloat, CHECK, GAME),
    qol(EdenPref::BlockZeroFloat, Category::Combat, T::OptionsBlockZeroFloat, CHECK, GAME),
    qol(EdenPref::BlockDamageReceivedFloat, Category::Combat, T::OptionsBlockDamageReceivedFloat, CHECK, GAME),
    qol(EdenPref::BlockDamageDealtFloat, Category::Combat, T::OptionsBlockDamageDealtFloat, CHECK, GAME),
    qol(EdenPref::BlockHealReceivedFloat, Category::Combat, T::OptionsBlockHealReceivedFloat, CHECK, GAME),
    qol(EdenPref::BlockHealGivenFloat, Category::Combat, T::OptionsBlockHealGivenFloat, CHECK, GAME),
    qol(EdenPref::FriendLogin, Category::Chat, T::OptionsFriendLogin, CHECK, GAME),
    qol(EdenPref::FriendLogout, Category::Chat, T::OptionsFriendLogout, CHECK, GAME),
    qol(EdenPref::FriendJoinOutpost, Category::Chat, T::OptionsFriendJoinOutpost, CHECK, GAME),
    qol(EdenPref::FriendLeaveOutpost, Category::Chat, T::OptionsFriendLeaveOutpost, CHECK, GAME),
    qol(EdenPref::PlayerJoinParty, Category::Chat, T::OptionsPlayerJoinParty, CHECK, GAME),
    qol(EdenPref::PlayerLeaveParty, Category::Chat, T::OptionsPlayerLeaveParty, CHECK, GAME),
    qol(EdenPref::PlayerJoinOutpost, Category::Chat, T::OptionsPlayerJoinOutpost, CHECK, GAME),
    qol(EdenPref::PlayerLeaveOutpost, Category::Chat, T::OptionsPlayerLeaveOutpost, CHECK, GAME),
    qol(EdenPref::HideSkillDescExplorable, Category::Combat, T::OptionsHideSkillDescExplorable, CHECK, GAME),
    qol(EdenPref::HideSkillDescOutpost, Category::Combat, T::OptionsHideSkillDescOutpost, CHECK, GAME),
    qol(EdenPref::HideItemDescExplorable, Category::Items, T::OptionsHideItemDescExplorable, CHECK, GAME),
    qol(EdenPref::HideItemDescOutpost, Category::Items, T::OptionsHideItemDescOutpost, CHECK, GAME),
    // `ChatSettings`: the format rows show under "Show chat messages
    // timestamp" (pref flag `0x56`).
    qol(EdenPref::ChatTimestamp24h, Category::Chat, T::OptionsChatTimestamp24h, CHAT_TIMESTAMPS, CHAT_SETTINGS),
    qol(EdenPref::ChatTimestampSeconds, Category::Chat, T::OptionsChatTimestampSeconds, CHAT_TIMESTAMPS, CHAT_SETTINGS),
    qol(EdenPref::ClockWidget, Category::Interface, T::OptionsClockWidget, CHECK, CLOCK),
    qol(EdenPref::ClockWidget24h, Category::Interface, T::OptionsClock24h, sub(EdenPref::ClockWidget), CLOCK),
    qol(EdenPref::ClockWidgetSeconds, Category::Interface, T::OptionsClockSeconds, sub(EdenPref::ClockWidget), CLOCK),
    qol(EdenPref::HideStorePromo, Category::Interface, T::OptionsHideStorePromo, CHECK, GAME),
    qol(EdenPref::LastToResign, Category::Chat, T::OptionsLastToResign, CHECK, "ResignLogModule.cpp"),
    qol(EdenPref::Notepad, Category::Interface, T::OptionsNotepad, CHECK, NOTEPAD),
    qol(EdenPref::LockpickLine, Category::Interface, T::OptionsLockpickLine, CHECK, GAME),
    // Combine floating numbers, hide known skills, the Enemy Window, Bonds.
    qol(EdenPref::CombineFloaters, Category::Combat, T::OptionsCombineFloaters, CHECK, GAME),
    qol(EdenPref::HideKnownSkills, Category::Interface, T::OptionsHideKnownSkills, CHECK, GAME),
    qol(EdenPref::EnemyWindow, Category::Combat, T::OptionsEnemyWindow, CHECK, ENEMY),
    qol(EdenPref::EnemyLevel, Category::Combat, T::OptionsEnemyLevel, sub(EdenPref::EnemyWindow), ENEMY),
    qol(EdenPref::EnemyLastSkill, Category::Combat, T::OptionsEnemyLastSkill, sub(EdenPref::EnemyWindow), ENEMY),
    qol(EdenPref::Bonds, Category::Combat, T::OptionsBonds, CHECK, BONDS),
    qol(EdenPref::BondsHideOutpost, Category::Combat, T::OptionsHideInOutpost, sub(EdenPref::Bonds), BONDS),
    // `BondsWidget.cpp` 500, before "Click to cancel bond".
    qol(EdenPref::BondsClickCast, Category::Combat, T::OptionsBondsClickCast, sub(EdenPref::Bonds), BONDS),
    qol(EdenPref::BondsClickDrop, Category::Combat, T::OptionsBondsClickDrop, sub(EdenPref::Bonds), BONDS),
    qol(EdenPref::BondsAllies, Category::Combat, T::OptionsBondsAllies, sub(EdenPref::Bonds), BONDS),
    // System: GWToolbox's `ToastNotifications` settings
    // (`ToastNotifications.cpp` 549–606), its three groups in its order.
    toast(EdenPref::ToastWhisper, TOASTS, T::OptionsToastWhisper),
    toast(EdenPref::ToastGuild, TOASTS, T::ToastGuildChat),
    toast(EdenPref::ToastAlliance, TOASTS, T::ToastAllianceChat),
    toast(EdenPref::ToastTeam, TOASTS, T::ToastTeamChat),
    toast(EdenPref::ToastInvite, TOASTS, T::ToastPartyInvite),
    toast(EdenPref::ToastLastToReady, TOASTS, T::OptionsToastLastToTick),
    toast(EdenPref::ToastEveryoneReady, TOASTS, T::OptionsToastEveryoneTicked),
    toast(EdenPref::ToastResurrected, TOASTS, T::OptionsToastResurrection),
    toast(EdenPref::FlashWhisper, FLASHES, T::OptionsToastWhisper),
    toast(EdenPref::FlashGuild, FLASHES, T::ToastGuildChat),
    toast(EdenPref::FlashAlliance, FLASHES, T::ToastAllianceChat),
    toast(EdenPref::FlashTeam, FLASHES, T::ToastTeamChat),
    toast(EdenPref::FlashInvite, FLASHES, T::ToastPartyInvite),
    toast(EdenPref::FlashLastToReady, FLASHES, T::OptionsToastLastToTick),
    toast(EdenPref::FlashEveryoneReady, FLASHES, T::OptionsToastEveryoneTicked),
    toast(EdenPref::FlashResurrected, FLASHES, T::OptionsToastResurrection),
    toast(EdenPref::ToastWhenMinimised, ALLOW, T::OptionsToastMinimised),
    toast(EdenPref::ToastWhenBackground, ALLOW, T::OptionsToastBackground),
    toast(EdenPref::ToastWhenFocused, ALLOW, T::OptionsToastFocus),
    toast(EdenPref::ToastInOutpost, ALLOW, T::OptionsToastOutpost),
    toast(EdenPref::ToastInExplorable, ALLOW, T::OptionsToastExplorable),
    toast(EdenPref::ToastChangeTitle, ALLOW, T::OptionsToastChangeTitle),
    // Eden's "Send test notification" and its outcome line (**OURS**).
    Setting {
        target: Target::Action(Action::ToastTest),
        category: Category::System,
        group: ALLOW,
        label: T::OptionsToastTest,
        description: None,
        keywords: &["notification", "toast", "test"],
        control: Control::Button,
        origin: Origin::Eden,
    },
    Setting {
        target: Target::Status(Status::ToastTest),
        category: Category::System,
        group: ALLOW,
        label: T::OptionsToastTestOutcome,
        description: None,
        keywords: &["notification", "toast", "test"],
        control: Control::NoRow,
        origin: Origin::Eden,
    },
    // System: the settings search's hotkey,
    // unbound by default; the button arms a key capture into the Control
    // page's binds (Eden's local binds file). Under the client's "Control".
    Setting {
        target: Target::Action(Action::BindSearchKey),
        category: Category::System,
        group: group(Text::Client(0x972b)),
        label: EdenText::OptionsSearchKey,
        description: None,
        keywords: &["hotkey", "key", "search"],
        control: Control::Button,
        origin: Origin::Eden,
    },
    // The merchant filters, Exploitable Corpses, the chat
    // filter's 31 categories (in `ChatFilter`'s settings order).
    qol(EdenPref::MerchantHideUnsellable, Category::Items, T::OptionsMerchantHideUnsellable, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::MerchantHideGolds, Category::Items, T::OptionsMerchantHideGolds, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::CorpseWidget, Category::Combat, T::OptionsCorpseWidget, CHECK, CORPSES),
    qol(EdenPref::CorpseOnlyWithSkill, Category::Combat, T::OptionsCorpseOnlyWithSkill, sub(EdenPref::CorpseWidget), CORPSES),
    chat_filter(EdenPref::ChatHideSelfDropRare, T::OptionsChatHideSelfDropRare),
    chat_filter(EdenPref::ChatHideSelfDropCommon, T::OptionsChatHideSelfDropCommon),
    chat_filter(EdenPref::ChatHideAllyDropRare, T::OptionsChatHideAllyDropRare),
    chat_filter(EdenPref::ChatHideAllyDropCommon, T::OptionsChatHideAllyDropCommon),
    chat_filter(EdenPref::ChatHideAllyPickupRare, T::OptionsChatHideAllyPickupRare),
    chat_filter(EdenPref::ChatHideAllyPickupCommon, T::OptionsChatHideAllyPickupCommon),
    chat_filter(EdenPref::ChatHidePlayerPickupRare, T::OptionsChatHidePlayerPickupRare),
    chat_filter(EdenPref::ChatHidePlayerPickupCommon, T::OptionsChatHidePlayerPickupCommon),
    chat_filter(EdenPref::ChatHideGuildAnnouncement, T::OptionsChatHideGuildAnnouncement),
    chat_filter(EdenPref::ChatHideHoh, T::OptionsChatHideHoh),
    chat_filter(EdenPref::ChatHideFavor, T::OptionsChatHideFavor),
    chat_filter(EdenPref::ChatHidePlayingFor, T::OptionsChatHidePlayingFor),
    chat_filter(EdenPref::ChatHideTitle, T::OptionsChatHideTitle),
    chat_filter(EdenPref::ChatHideFaction, T::OptionsChatHideFaction),
    chat_filter(EdenPref::ChatHideItemCannotBeUsed, T::OptionsChatHideItemCannotBeUsed),
    chat_filter(EdenPref::ChatHideInvalidTarget, T::OptionsChatHideInvalidTarget),
    chat_filter(EdenPref::ChatHideInventoryFull, T::OptionsChatHideInventoryFull),
    chat_filter(EdenPref::ChatHideOpeningChests, T::OptionsChatHideOpeningChests),
    chat_filter(EdenPref::ChatHideAlreadyIdentified, T::OptionsChatHideAlreadyIdentified),
    chat_filter(EdenPref::ChatHideNotEnoughEnergy, T::OptionsChatHideNotEnoughEnergy),
    chat_filter(EdenPref::ChatHideSkillPoints, T::OptionsChatHideSkillPoints),
    chat_filter(EdenPref::ChatHidePvp, T::OptionsChatHidePvp),
    chat_filter(EdenPref::ChatHideNineRings, T::OptionsChatHideNineRings),
    chat_filter(EdenPref::ChatHideLunars, T::OptionsChatHideLunars),
    chat_filter(EdenPref::ChatHideChallenge, T::OptionsChatHideChallenge),
    chat_filter(EdenPref::ChatHideNoOneHears, T::OptionsChatHideNoOneHears),
    chat_filter(EdenPref::ChatHideAway, T::OptionsChatHideAway),
    chat_filter(EdenPref::ChatHideSalvage, T::OptionsChatHideSalvage),
    chat_filter(EdenPref::ChatHideAshes, T::OptionsChatHideAshes),
    chat_filter(EdenPref::ChatHideTargetingMine, T::OptionsChatHideTargetingMine),
    chat_filter(EdenPref::ChatHideTargetingOthers, T::OptionsChatHideTargetingOthers),
    // `ChatFilter.cpp` 942 (off).
    chat_filter(EdenPref::ChatBlockInactiveChannels, T::OptionsChatBlockInactiveChannels),
    // The drop tracker, the Obfuscator.
    qol(EdenPref::DropTracking, Category::Items, T::OptionsDropTracking, CHECK, ITEM_DROPS),
    qol(EdenPref::DropTrackerWindow, Category::Items, T::OptionsDropTrackerWindow, CHECK, DROP_TRACKER),
    qol(EdenPref::DropTrackerIconSize, Category::Items, T::OptionsDropTrackerIconSize, slider(0, eden_client::qol::drops::ICON_SIZE_MAX), DROP_TRACKER),
    qol(EdenPref::HideNames, Category::Interface, T::OptionsHideNames, CHECK, OBFUSCATOR),
    // "Rename friends to their alias" (`Obfuscator.cpp` 975).
    qol(EdenPref::HideNamesFriends, Category::Interface, T::OptionsHideNamesFriends, sub(EdenPref::HideNames), OBFUSCATOR),
    qol(EdenPref::HideNamesOthers, Category::Interface, T::OptionsHideNamesOthers, sub(EdenPref::HideNames), OBFUSCATOR),
    qol(EdenPref::HideNamesSelf, Category::Interface, T::OptionsHideNamesSelf, sub(EdenPref::HideNames), OBFUSCATOR),
    // `Obfuscator.cpp` 988-997: "Set own character name".
    list(ListId::HideNamesOwn, Category::Interface, OBFUSCATOR),
    // Ctrl+click storage moves (`GameSettings.cpp` 1794–1804).
    qol(EdenPref::StorageCtrlClick, Category::Items, T::OptionsStorageCtrlClick, CHECK, GAME),
    qol(EdenPref::StorageToCurrentPane, Category::Items, T::OptionsStorageToPane, sub(EdenPref::StorageCtrlClick), GAME),
    qol(EdenPref::StorageMaterialsToCurrentPane, Category::Items, T::OptionsStorageMaterialsToPane, sub(EdenPref::StorageCtrlClick), GAME),
    // The merchant's weapon sets (`InventoryManager.cpp` 2014), lazy chest
    // looting (`GameSettings.cpp` 1819), the Builds windows shown (hidden by default).
    qol(EdenPref::MerchantHideWeaponSets, Category::Items, T::OptionsMerchantHideWeaponSets, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::LazyChestLooting, Category::Items, T::OptionsLazyChestLooting, CHECK, GAME),
    qol(EdenPref::BuildsWindow, Category::Interface, T::OptionsBuildsWindow, CHECK, "BuildsWindow.cpp"),
    qol(EdenPref::HeroBuildsWindow, Category::Interface, T::OptionsHeroBuildsWindow, CHECK, "HeroBuildsWindow.cpp"),
    // The Reroll window (hidden) and its two follow-ups (on).
    qol(EdenPref::RerollWindow, Category::Interface, T::OptionsRerollWindow, CHECK, "RerollWindow.cpp"),
    // `RerollWindow.cpp` 206-231 (the window's tree node) and 233-291
    // (its settings): Options lists here.
    list(ListId::RerollExcluded, Category::Interface, "RerollWindow.cpp"),
    list(ListId::RerollPreferred, Category::Interface, "RerollWindow.cpp"),
    // The Armory (GWToolbox's `ArmoryWindow`), hidden; its
    // main-window button shows it.
    qol(EdenPref::ArmoryWindow, Category::Interface, T::ArmoryTitle, CHECK, "ArmoryWindow.cpp"),
    // The window's own box (`Draw` 561-563), no
    // Options row (GWToolbox's settings panel has none).
    qol(EdenPref::RerollTravelBack, Category::Interface, T::OptionsRerollTravelBack, Control::NoRow, "RerollWindow.cpp"),
    // The window's own box (`Draw` 561-563), no
    // Options row (GWToolbox's settings panel has none).
    qol(EdenPref::RerollRejoinParty, Category::Interface, T::OptionsRerollRejoinParty, Control::NoRow, "RerollWindow.cpp"),
    // `GameSettings.cpp` 1836 (on).
    qol(EdenPref::CollectorsEditionEmotes, Category::Graphics, T::OptionsCollectorsEditionEmotes, CHECK, GAME),
    // `PartyWindowModule.cpp` 1056 (on).
    qol(EdenPref::PartySpecialNpcs, Category::Interface, T::OptionsPartySpecialNpcs, CHECK, "PartyWindowModule.cpp"),
    // `PartyWindowModule.cpp` 1035-1037 (each off).
    qol(EdenPref::PartyPlayerNumbers, Category::Interface, T::OptionsPartyPlayerNumbers, CHECK, "PartyWindowModule.cpp"),
    qol(EdenPref::PartyEliteSummons, Category::Interface, T::OptionsPartyEliteSummons, CHECK, "PartyWindowModule.cpp"),
    qol(EdenPref::PartyRemoveDeadImperials, Category::Interface, T::OptionsPartyRemoveDeadImperials, CHECK, "PartyWindowModule.cpp"),
    // `ObserverModule.cpp` 1571 (`DrawSettingsInternal`,
    // both off), `ObserverPartyWindow` hidden.
    qol(EdenPref::ObserverModule, Category::Interface, T::OptionsObserverModule, CHECK, "ObserverModule.cpp"),
    qol(EdenPref::ObserverExplorable, Category::Interface, T::OptionsObserverExplorable, CHECK, "ObserverModule.cpp"),
    qol(EdenPref::ObserverPartyWindow, Category::Interface, T::OptionsObserverPartyWindow, CHECK, "ObserverPartyWindow.cpp"),
    // `DrawSettingsInternal` 617-672, in its order.
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyKills, Category::Interface, T::OptionsObsPartyKills, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyDeaths, Category::Interface, T::OptionsObsPartyDeaths, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyKdr, Category::Interface, T::OptionsObsPartyKdr, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyCancels, Category::Interface, T::OptionsObsPartyCancels, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyInterrupts, Category::Interface, T::OptionsObsPartyInterrupts, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyKnockdowns, Category::Interface, T::OptionsObsPartyKnockdowns, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(
        OBS_PARTY,
        qol(
            EdenPref::ObsPartyAttacksReceived,
            Category::Interface,
            T::OptionsObsPartyAttacksReceived,
            sub(EdenPref::ObserverPartyWindow),
            "ObserverPartyWindow.cpp",
        ),
    ),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyAttacksDealt, Category::Interface, T::OptionsObsPartyAttacksDealt, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyCritsReceived, Category::Interface, T::OptionsObsPartyCritsReceived, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyCritsDealt, Category::Interface, T::OptionsObsPartyCritsDealt, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(
        OBS_PARTY,
        qol(
            EdenPref::ObsPartySkillsReceived,
            Category::Interface,
            T::OptionsObsPartySkillsReceived,
            sub(EdenPref::ObserverPartyWindow),
            "ObserverPartyWindow.cpp",
        ),
    ),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartySkillsDealt, Category::Interface, T::OptionsObsPartySkillsDealt, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartySkillsUsed, Category::Interface, T::OptionsObsPartySkillsUsed, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyDamageDealt, Category::Interface, T::OptionsObsPartyDamageDealt, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(
        OBS_PARTY,
        qol(
            EdenPref::ObsPartyDamageReceived,
            Category::Interface,
            T::OptionsObsPartyDamageReceived,
            sub(EdenPref::ObserverPartyWindow),
            "ObserverPartyWindow.cpp",
        ),
    ),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyHealingDealt, Category::Interface, T::OptionsObsPartyHealingDealt, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(
        OBS_PARTY,
        qol(
            EdenPref::ObsPartyHealingReceived,
            Category::Interface,
            T::OptionsObsPartyHealingReceived,
            sub(EdenPref::ObserverPartyWindow),
            "ObserverPartyWindow.cpp",
        ),
    ),
    // `ObserverPlayerWindow`, `ObserverTargetWindow` hidden.
    qol(EdenPref::ObserverPlayerWindow, Category::Interface, T::OptionsObserverPlayerWindow, CHECK, "ObserverPlayerWindow.cpp"),
    // `DrawSettingsInternal` 383–392, in its order.
    in_group(OBS_PLAYER, qol(EdenPref::ObsPlayerTracking, Category::Interface, T::OptionsObsPlayerTracking, sub(EdenPref::ObserverPlayerWindow), "ObserverPlayerWindow.cpp")),
    in_group(OBS_PLAYER, qol(EdenPref::ObsPlayerComparison, Category::Interface, T::OptionsObsPlayerComparison, sub(EdenPref::ObserverPlayerWindow), "ObserverPlayerWindow.cpp")),
    in_group(OBS_PLAYER, qol(EdenPref::ObsPlayerOnSelf, Category::Interface, T::OptionsObsPlayerOnSelf, sub(EdenPref::ObserverPlayerWindow), "ObserverPlayerWindow.cpp")),
    in_group(OBS_PLAYER, qol(EdenPref::ObsPlayerAttempts, Category::Interface, T::OptionsObsPlayerAttempts, sub(EdenPref::ObserverPlayerWindow), "ObserverPlayerWindow.cpp")),
    in_group(OBS_PLAYER, qol(EdenPref::ObsPlayerCancels, Category::Interface, T::OptionsObsPlayerCancels, sub(EdenPref::ObserverPlayerWindow), "ObserverPlayerWindow.cpp")),
    in_group(OBS_PLAYER, qol(EdenPref::ObsPlayerInterrupts, Category::Interface, T::OptionsObsPlayerInterrupts, sub(EdenPref::ObserverPlayerWindow), "ObserverPlayerWindow.cpp")),
    in_group(OBS_PLAYER, qol(EdenPref::ObsPlayerFinishes, Category::Interface, T::OptionsObsPlayerFinishes, sub(EdenPref::ObserverPlayerWindow), "ObserverPlayerWindow.cpp")),
    in_group(OBS_PLAYER, qol(EdenPref::ObsPlayerIntegrity, Category::Interface, T::OptionsObsPlayerIntegrity, sub(EdenPref::ObserverPlayerWindow), "ObserverPlayerWindow.cpp")),
    in_group(OBS_PLAYER, qol(EdenPref::ObsPlayerDamage, Category::Interface, T::OptionsObsPlayerDamage, sub(EdenPref::ObserverPlayerWindow), "ObserverPlayerWindow.cpp")),
    in_group(
        OBS_PLAYER,
        qol(
            EdenPref::ObsPlayerDamageDetails,
            Category::Interface,
            T::OptionsObsPlayerDamageDetails,
            sub(EdenPref::ObserverPlayerWindow),
            "ObserverPlayerWindow.cpp",
        ),
    ),
    qol(EdenPref::ObserverTargetWindow, Category::Interface, T::OptionsObserverTargetWindow, CHECK, "ObserverTargetWindow.cpp"),
    // `TargetInfoWindow` hidden; its `auto_hide`
    // (`DrawSettingsInternal`, 523).
    qol(EdenPref::TargetInfoWindow, Category::Interface, T::OptionsTargetInfoWindow, CHECK, "TargetInfoWindow.cpp"),
    qol(EdenPref::TargetInfoAutoHide, Category::Interface, T::OptionsTargetInfoAutoHide, CHECK, "TargetInfoWindow.cpp"),
    // `InfoWindow` hidden; its sections' switches
    // (`DrawSettingsInternal`, 1316-1328).
    qol(EdenPref::InfoWindow, Category::Interface, T::OptionsInfoWindow, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowPlayer, Category::Interface, T::OptionsInfoShowPlayer, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowTarget, Category::Interface, T::OptionsInfoShowTarget, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowMap, Category::Interface, T::OptionsInfoShowMap, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowDialog, Category::Interface, T::OptionsInfoShowDialog, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowMobcount, Category::Interface, T::OptionsInfoShowMobcount, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowItem, Category::Interface, T::OptionsInfoShowItem, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowQuest, Category::Interface, T::OptionsInfoShowQuest, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowResignlog, Category::Interface, T::OptionsInfoShowResignlog, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowWidgets, Category::Interface, T::OptionsInfoShowWidgets, CHECK, "InfoWindow.cpp"),
    qol(EdenPref::InfoShowOpenChest, Category::Interface, T::OptionsInfoShowOpenChest, CHECK, "InfoWindow.cpp"),
    // `ObserverExportWindow` hidden.
    qol(EdenPref::ObserverExportWindow, Category::Interface, T::OptionsObserverExportWindow, CHECK, "ObserverExportWindow.cpp"),
    // `PacketLoggerWindow` hidden; `DrawSettingsInternal`'s
    // timestamp rows, in its order.
    qol(EdenPref::PacketLoggerWindow, Category::Interface, T::OptionsPacketLoggerWindow, CHECK, PACKET_LOGGER),
    qol(
        EdenPref::PacketLoggerTimestamp,
        Category::Interface,
        T::OptionsPacketLoggerTimestamp,
        Control::Drop {
            name: "EdenPacketLoggerTimestamp",
            items: PACKET_LOGGER_TIMESTAMPS,
        },
        PACKET_LOGGER,
    ),
    qol(EdenPref::PacketLoggerShowHours, Category::Interface, T::OptionsPacketLoggerShowHours, CHECK, PACKET_LOGGER),
    qol(EdenPref::PacketLoggerShowMinutes, Category::Interface, T::OptionsPacketLoggerShowMinutes, CHECK, PACKET_LOGGER),
    qol(EdenPref::PacketLoggerShowSeconds, Category::Interface, T::OptionsPacketLoggerShowSeconds, CHECK, PACKET_LOGGER),
    qol(EdenPref::PacketLoggerShowMillis, Category::Interface, T::OptionsPacketLoggerShowMillis, CHECK, PACKET_LOGGER),
    // `PerformanceWindow` hidden; `DrawSettingsInternal`'s rows.
    qol(EdenPref::PerformanceWindow, Category::Interface, T::OptionsPerformanceWindow, CHECK, PERFORMANCE),
    qol(EdenPref::PerformanceSlowThreshold, Category::Interface, T::OptionsPerformanceSlowThreshold, slider(0, eden_client::qol::performance::SLOW_THRESHOLD_MAX_US), PERFORMANCE),
    qol(EdenPref::PerformanceStreamCsv, Category::Interface, T::OptionsPerformanceStreamCsv, CHECK, PERFORMANCE),
    // `GuildWarsPreferencesWindow` hidden (no settings).
    qol(EdenPref::GamePreferencesWindow, Category::Interface, T::OptionsGamePreferencesWindow, CHECK, "GuildWarsPreferencesWindow.cpp"),
    // `DoorMonitorWindow` hidden (no settings).
    qol(EdenPref::DoorMonitorWindow, Category::Interface, T::OptionsDoorMonitorWindow, CHECK, "DoorMonitorWindow.cpp"),
    // `SkillListingWindow` hidden (no settings).
    qol(EdenPref::SkillListWindow, Category::Interface, T::OptionsSkillListWindow, CHECK, "SkillListingWindow.cpp"),
    // `StringDecoderWindow` hidden (no settings).
    qol(EdenPref::StringDecoderWindow, Category::Interface, T::OptionsStringDecoderWindow, CHECK, "StringDecoderWindow.cpp"),
    // `show_salvage_info` (`ItemTooltipModule.cpp` 487).
    qol(EdenPref::ShowSalvageInfo, Category::Items, T::OptionsShowSalvageInfo, CHECK, "ItemTooltipModule.cpp"),
    // "Show account inventory in item tooltip" (`256b3846b`).
    qol(EdenPref::ShowAccountInventory, Category::Items, T::OptionsShowAccountInventory, CHECK, "ItemTooltipModule.cpp"),
    // `GameSettings.cpp` 1824–1829, 1846–1855, 1916 (+ the
    // three groups under the tick rule's boxes).
    qol(EdenPref::TickIsToggle, Category::Interface, T::OptionsTickIsToggle, CHECK, GAME),
    qol(EdenPref::AutoAcceptInvites, Category::Interface, T::OptionsAutoAcceptInvites, CHECK, GAME),
    qol(EdenPref::AutoAcceptJoinRequests, Category::Interface, T::OptionsAutoAcceptJoinRequests, CHECK, GAME),
    Setting { origin: Origin::Eden, ..qol(EdenPref::AutoAcceptFriends, Category::Interface, T::OptionsAutoAcceptFriends, CHECK, GAME) },
    Setting { origin: Origin::Eden, ..qol(EdenPref::AutoAcceptGuild, Category::Interface, T::OptionsAutoAcceptGuild, CHECK, GAME) },
    Setting { origin: Origin::Eden, ..qol(EdenPref::AutoAcceptAlliance, Category::Interface, T::OptionsAutoAcceptAlliance, CHECK, GAME) },
    qol(EdenPref::AutoSetAway, Category::Interface, T::OptionsAutoSetAway, CHECK, GAME),
    qol(
        EdenPref::AutoSetAwayDelay,
        Category::Interface,
        T::OptionsAutoSetAwayDelay,
        slider(
            eden_client::qol::social::AWAY_DELAY_MINUTES.0,
            eden_client::qol::social::AWAY_DELAY_MINUTES.1,
        ),
        GAME,
    ),
    qol(EdenPref::AutoSetOnline, Category::Interface, T::OptionsAutoSetOnline, CHECK, GAME),
    qol(EdenPref::RememberOnlineStatus, Category::Interface, T::OptionsRememberOnlineStatus, CHECK, GAME),
    // Skip the gold-selling confirmation, clear chat on hide (off).
    qol(EdenPref::SkipGoldSellConfirm, Category::Items, T::OptionsSkipGoldSellConfirm, CHECK, GAME),
    qol(EdenPref::ClearChatOnHide, Category::Chat, T::OptionsClearChatOnHide, CHECK, CHAT_SETTINGS),
    // `ChatSettings.cpp` 567-569 (Eden draws the NPC
    // bubbles; the player-bubble row still has nothing to hide).
    qol(EdenPref::NpcBubblesAsChat, Category::Chat, T::OptionsNpcBubblesAsChat, CHECK, CHAT_SETTINGS),
    qol(EdenPref::NpcDialogToEmote, Category::Chat, T::OptionsNpcDialogToEmote, CHECK, CHAT_SETTINGS),
    qol(EdenPref::WhisperEchoToWhisper, Category::Chat, T::OptionsWhisperEchoToWhisper, CHECK, CHAT_SETTINGS),
    // `ChatSettings.cpp` 594.
    qol(EdenPref::ChatOpenLinks, Category::Chat, T::OptionsChatOpenLinks, CHECK, CHAT_SETTINGS),
    // `ChatSettings.cpp` 589.
    qol(EdenPref::ChatHideFriendlyBubbles, Category::Chat, T::OptionsChatHideFriendlyBubbles, CHECK, CHAT_SETTINGS),
    // `ChatSettings.cpp` 588.
    qol(EdenPref::ChatHidePlayerBubbles, Category::Chat, T::OptionsChatHidePlayerBubbles, CHECK, CHAT_SETTINGS),
    // The Server Info widget (Interface); the foreground switch is beside
    // the flashes above. The name tag colours are Agent Appearance rules.
    qol(EdenPref::ServerInfoWidget, Category::Interface, T::OptionsServerInfoWidget, CHECK, "ServerInfoWidget.cpp"),
    // The Hotkeys window and the automatic triggers' master
    // switch (both off).
    qol(EdenPref::HotkeysWindow, Category::Interface, T::OptionsHotkeysWindow, CHECK, "HotkeysWindow.cpp"),
    qol(EdenPref::HotkeyAutoTriggers, Category::Interface, T::OptionsHotkeyAutoTriggers, CHECK, "HotkeysWindow.cpp"),
    // GWToolbox's "Unlock Move All".
    qol(EdenPref::WidgetsUnlocked, Category::Interface, T::OptionsWidgetsUnlocked, CHECK, "ToolboxSettings.cpp"),
    // The rest of GWToolbox's "Toolbox Settings" block, in its order.
    qol(EdenPref::ToolboxClampWindows, Category::Interface, T::OptionsToolboxClampWindows, CHECK, "ToolboxSettings.cpp"),
    qol(EdenPref::ToolboxHideOnLoading, Category::Interface, T::OptionsToolboxHideOnLoading, CHECK, "ToolboxSettings.cpp"),
    qol(EdenPref::ToolboxCloseOutpost, Category::Interface, T::OptionsToolboxCloseOutpost, CHECK, "ToolboxSettings.cpp"),
    qol(EdenPref::ToolboxCloseExplorable, Category::Interface, T::OptionsToolboxCloseExplorable, CHECK, "ToolboxSettings.cpp"),
    qol(EdenPref::ToolboxCogOutpost, Category::Interface, T::OptionsToolboxCogOutpost, CHECK, "ToolboxSettings.cpp"),
    qol(EdenPref::ToolboxCogExplorable, Category::Interface, T::OptionsToolboxCogExplorable, CHECK, "ToolboxSettings.cpp"),
    qol(EdenPref::ToolboxShotOutpost, Category::Interface, T::OptionsToolboxShotOutpost, CHECK, "ToolboxSettings.cpp"),
    qol(EdenPref::ToolboxShotExplorable, Category::Interface, T::OptionsToolboxShotExplorable, CHECK, "ToolboxSettings.cpp"),
    qol(EdenPref::SaveLocationData, Category::Interface, T::OptionsSaveLocationData, CHECK, "ToolboxSettings.cpp"),
    // "Enable the following features:" (357-389), after it.
    Setting {
        target: Target::Modules,
        category: Category::Interface,
        group: QOL,
        label: T::OptionsModulesHeader,
        description: None,
        keywords: &["module", "feature", "enable"],
        control: Control::NoRow,
        origin: gwtb("ToolboxSettings.cpp"),
    },
    // The Enemy window's and the corpse range (GWToolbox's numbers,
    // constants before).
    qol(EdenPref::EnemyRange, Category::Combat, T::OptionsEnemyRange, slider(0, eden_client::qol::enemies::RANGE_MAX), ENEMY),
    qol(EdenPref::EnemyHpPercent, Category::Combat, T::OptionsEnemyHpPercent, slider(0, eden_client::qol::enemies::HP_PERCENT_MAX), ENEMY),
    qol(EdenPref::EnemyLastSkillMs, Category::Combat, T::OptionsEnemyLastSkillMs, slider(0, eden_client::qol::enemies::LAST_SKILL_MS_MAX), ENEMY),
    qol(EdenPref::CorpseRange, Category::Combat, T::OptionsCorpseRange, slider(0, eden_client::qol::corpses::RANGE_MAX), CORPSES),
    // The item tip, bonds, pcons and damage meter numbers (GWToolbox's,
    // constants before).
    qol(
        EdenPref::HighPriceThreshold,
        Category::Items,
        T::OptionsHighPriceThreshold,
        slider(
            eden_client::qol::trader_quotes::HIGH_PRICE_RANGE[0],
            eden_client::qol::trader_quotes::HIGH_PRICE_RANGE[1],
        ),
        "ItemTooltipModule.cpp",
    ),
    qol(EdenPref::BondsOffset, Category::Combat, T::OptionsBondsOffset, slider(eden_client::qol::bonds::USER_OFFSET_ROW[1], eden_client::qol::bonds::USER_OFFSET_ROW[2]), BONDS),
    setting(
        EdenPref::PconsPerRow,
        Category::Items,
        PCONS,
        T::OptionsPconsPerRow,
        slider(
            eden_client::pcons::ITEMS_PER_ROW[1],
            eden_client::pcons::ITEMS_PER_ROW[2],
        ),
        gwtb(PCONS_FILE),
    ),
    setting(EdenPref::PconsSize, Category::Items, PCONS, T::OptionsPconsSize, slider(eden_client::pcons::CELL_SIZE_PX[1], eden_client::pcons::CELL_SIZE_PX[2]), gwtb(PCONS_FILE)),
    qol(
        EdenPref::DamageWidth,
        Category::Combat,
        T::OptionsDamageWidth,
        slider(
            eden_client::party_damage::WIDTH_PX_ROW[1],
            eden_client::party_damage::WIDTH_PX_ROW[2],
        ),
        "PartyDamage.cpp",
    ),
    qol(
        EdenPref::DamageTimeout,
        Category::Combat,
        T::OptionsDamageTimeout,
        slider(
            eden_client::party_damage::RECENT_MS_ROW[1],
            eden_client::party_damage::RECENT_MS_ROW[2],
        ),
        "PartyDamage.cpp",
    ),
    // `MouseFix.cpp` 517: "Guild Wars cursor size".
    qol(EdenPref::CursorSize, Category::System, T::OptionsCursorSize, slider(16, 64), "MouseFix.cpp"),
    // The widgets' text sizes (GWToolbox's `DragFloat`s,
    // Eden's drop lists of `FontLoader::FontSize`).
    text_size(EdenPref::HealthTextHeader, Category::Combat, T::OptionsHealthTextHeader, HEALTH),
    text_size(EdenPref::HealthTextPercent, Category::Combat, T::OptionsHealthTextPercent, HEALTH),
    text_size(EdenPref::HealthTextAbsolute, Category::Combat, T::OptionsHealthTextAbsolute, HEALTH),
    text_size(EdenPref::DistanceTextHeader, Category::Combat, T::OptionsDistanceTextHeader, DISTANCE),
    text_size(EdenPref::DistanceTextPercent, Category::Combat, T::OptionsDistanceTextPercent, DISTANCE),
    text_size(EdenPref::DistanceTextAbsolute, Category::Combat, T::OptionsDistanceTextAbsolute, DISTANCE),
    text_size(EdenPref::TimerTextSize, Category::Interface, T::OptionsTimerTextSize, TIMER),
    text_size(EdenPref::TimerExtraTextSize, Category::Interface, T::OptionsTimerExtraTextSize, TIMER),
    text_size(EdenPref::LatencyTextSize, Category::Interface, T::OptionsLatencyTextSize, LATENCY),
    text_size(EdenPref::CorpsesTextSize, Category::Combat, T::OptionsCorpsesTextSize, CORPSES),
    text_size(EdenPref::NotepadTextSize, Category::Interface, T::OptionsNotepadTextSize, NOTEPAD),
    text_size(EdenPref::EffectsTextSize, Category::Combat, T::OptionsEffectsTextSize, EFFECTS_FILE),
    // GWToolbox's main window and each window's "Show in
    // main window" box (`ToolboxUIElement.cpp` 552).
    main_window(EdenPref::MainWindow, T::OptionsMainWindowShown),
    main_window(EdenPref::MainWindowOnePanel, T::OptionsMainWindowOnePanel),
    main_window(EdenPref::MainWindowIcons, T::OptionsMainWindowIcons),
    main_window(EdenPref::MainWindowCentre, T::OptionsMainWindowCentre),
    // (OURS): the breakout buttons' snap step.
    setting(EdenPref::BreakoutSnap, Category::Interface, MAIN_WINDOW, T::OptionsBreakoutSnap, Control::Drop { name: "EdenBreakoutSnap", items: BREAKOUT_SNAPS }, Origin::Eden),
    in_main(EdenPref::MainShowPcons),
    in_main(EdenPref::MainShowHotkeys),
    in_main(EdenPref::MainShowBuilds),
    in_main(EdenPref::MainShowHeroBuilds),
    in_main(EdenPref::MainShowTravel),
    in_main(EdenPref::MainShowNotepad),
    in_main(EdenPref::MainShowObjectives),
    in_main(EdenPref::MainShowDailyQuests),
    in_main(EdenPref::MainShowAccountInv),
    in_main(EdenPref::MainShowCompletion),
    in_main(EdenPref::MainShowDropTracker),
    in_main(EdenPref::MainShowEnemies),
    in_main(EdenPref::MainShowObserverExport),
    in_main(EdenPref::MainShowObserverParties),
    in_main(EdenPref::MainShowObserverPlayer),
    in_main(EdenPref::MainShowObserverTarget),
    in_main(EdenPref::MainShowTargetInfo),
    in_main(EdenPref::MainShowInfo),
    in_main(EdenPref::MainShowPartySearch),
    in_main(EdenPref::MainShowPartyStats),
    in_main(EdenPref::MainShowReroll),
    in_main(EdenPref::MainShowArmory),
    in_main(EdenPref::MainShowTrade),
    in_main(EdenPref::MainShowDamage),
    in_main(EdenPref::MainShowSettings),
    in_main(EdenPref::MainShowMarket),
    in_main(EdenPref::MainShowMaterialPrices),
    in_main(EdenPref::MainShowPacketLogger),
    in_main(EdenPref::MainShowStringDecoder),
    in_main(EdenPref::MainShowPerformance),
    in_main(EdenPref::MainShowSkillList),
    in_main(EdenPref::MainShowDoorMonitor),
    in_main(EdenPref::MainShowGamePreferences),
    in_main(EdenPref::MainShowDayNight),
    breakout(EdenPref::BreakoutPcons),
    breakout(EdenPref::BreakoutHotkeys),
    breakout(EdenPref::BreakoutBuilds),
    breakout(EdenPref::BreakoutHeroBuilds),
    breakout(EdenPref::BreakoutTravel),
    breakout(EdenPref::BreakoutNotepad),
    breakout(EdenPref::BreakoutObjectives),
    breakout(EdenPref::BreakoutDailyQuests),
    breakout(EdenPref::BreakoutAccountInv),
    breakout(EdenPref::BreakoutCompletion),
    breakout(EdenPref::BreakoutDropTracker),
    breakout(EdenPref::BreakoutEnemies),
    breakout(EdenPref::BreakoutObserverExport),
    breakout(EdenPref::BreakoutObserverParties),
    breakout(EdenPref::BreakoutObserverPlayer),
    breakout(EdenPref::BreakoutObserverTarget),
    breakout(EdenPref::BreakoutTargetInfo),
    breakout(EdenPref::BreakoutInfo),
    breakout(EdenPref::BreakoutPartySearch),
    breakout(EdenPref::BreakoutPartyStats),
    breakout(EdenPref::BreakoutReroll),
    breakout(EdenPref::BreakoutArmory),
    breakout(EdenPref::BreakoutTrade),
    breakout(EdenPref::BreakoutDamage),
    breakout(EdenPref::BreakoutSettings),
    breakout(EdenPref::BreakoutMarket),
    breakout(EdenPref::BreakoutMaterialPrices),
    breakout(EdenPref::BreakoutPacketLogger),
    breakout(EdenPref::BreakoutStringDecoder),
    breakout(EdenPref::BreakoutPerformance),
    breakout(EdenPref::BreakoutSkillList),
    breakout(EdenPref::BreakoutDoorMonitor),
    breakout(EdenPref::BreakoutGamePreferences),
    breakout(EdenPref::BreakoutDayNight),
    // The widgets' boxes.
    in_main(EdenPref::MainShowActiveQuest),
    in_main(EdenPref::MainShowAlcohol),
    in_main(EdenPref::MainShowBonds),
    in_main(EdenPref::MainShowBountyKills),
    in_main(EdenPref::MainShowClock),
    in_main(EdenPref::MainShowDistance),
    in_main(EdenPref::MainShowCorpses),
    in_main(EdenPref::MainShowFps),
    in_main(EdenPref::MainShowFavor),
    in_main(EdenPref::MainShowGold),
    in_main(EdenPref::MainShowHealth),
    in_main(EdenPref::MainShowLatency),
    in_main(EdenPref::MainShowServerInfo),
    in_main(EdenPref::MainShowTimer),
    in_main(EdenPref::MainShowTitleTracker),
    in_main(EdenPref::MainShowVanquish),
    breakout(EdenPref::BreakoutHealth),
    breakout(EdenPref::BreakoutDistance),
    breakout(EdenPref::BreakoutCorpses),
    breakout(EdenPref::BreakoutServerInfo),
    breakout(EdenPref::BreakoutClock),
    breakout(EdenPref::BreakoutTimer),
    breakout(EdenPref::BreakoutLatency),
    breakout(EdenPref::BreakoutVanquish),
    breakout(EdenPref::BreakoutFavor),
    breakout(EdenPref::BreakoutTitleTracker),
    breakout(EdenPref::BreakoutAlcohol),
    breakout(EdenPref::BreakoutBonds),
    breakout(EdenPref::BreakoutBountyKills),
    breakout(EdenPref::BreakoutGold),
    breakout(EdenPref::BreakoutFps),
    breakout(EdenPref::BreakoutActiveQuest),
    // GWToolbox's colours (the Options colour control).
    colour(EdenPref::SkillColourLong, Category::Combat, T::OptionsSkillColourLong, SKILLBAR_FILE),
    colour(EdenPref::SkillColourMedium, Category::Combat, T::OptionsSkillColourMedium, SKILLBAR_FILE),
    colour(EdenPref::SkillColourShort, Category::Combat, T::OptionsSkillColourShort, SKILLBAR_FILE),
    colour(EdenPref::SkillColourText, Category::Combat, T::OptionsSkillColourText, SKILLBAR_FILE),
    colour(EdenPref::SkillColourOutline, Category::Combat, T::OptionsSkillColourOutline, SKILLBAR_FILE),
    colour(EdenPref::SkillColourBorder, Category::Combat, T::OptionsSkillColourBorder, SKILLBAR_FILE),
    setting(EdenPref::PconsEnabledColour, Category::Items, PCONS, T::OptionsPconsEnabledColour, Control::Colour, gwtb(PCONS_FILE)),
    colour(EdenPref::DistanceColourAdjacent, Category::Combat, T::OptionsDistanceColourAdjacent, DISTANCE),
    colour(EdenPref::DistanceColourNearby, Category::Combat, T::OptionsDistanceColourNearby, DISTANCE),
    colour(EdenPref::DistanceColourArea, Category::Combat, T::OptionsDistanceColourArea, DISTANCE),
    colour(EdenPref::DistanceColourEarshot, Category::Combat, T::OptionsDistanceColourEarshot, DISTANCE),
    colour(EdenPref::DistanceColourCast, Category::Combat, T::OptionsDistanceColourCast, DISTANCE),
    colour(EdenPref::DistanceColourSpirit, Category::Combat, T::OptionsDistanceColourSpirit, DISTANCE),
    colour(EdenPref::DistanceColourCompass, Category::Combat, T::OptionsDistanceColourCompass, DISTANCE),
    colour(EdenPref::TitleColourBackground, Category::Interface, T::OptionsTitleColourBackground, TITLE_TRACKER_FILE),
    colour(EdenPref::TitleColourLabel, Category::Interface, T::OptionsTitleColourLabel, TITLE_TRACKER_FILE),
    colour(EdenPref::TitleColourTier, Category::Interface, T::OptionsTitleColourTier, TITLE_TRACKER_FILE),
    colour(EdenPref::TitleColourBar, Category::Interface, T::OptionsTitleColourBar, TITLE_TRACKER_FILE),
    colour(EdenPref::TitleColourOverlay, Category::Interface, T::OptionsTitleColourOverlay, TITLE_TRACKER_FILE),
    colour(EdenPref::SalvageColour, Category::Items, T::OptionsSalvageColour, "ItemTooltipModule.cpp"),
    // The trader price section's colour (`ItemTooltipModule.cpp`
    // 552).
    colour(EdenPref::PriceColour, Category::Items, T::OptionsPriceColour, "ItemTooltipModule.cpp"),
    // The Nicholas line's colour (`ItemTooltipModule.cpp` 566).
    colour(EdenPref::NicholasColour, Category::Items, T::OptionsNicholasColour, "ItemTooltipModule.cpp"),
    // The timestamp colour (`ChatSettings.cpp` 558-560).
    setting(EdenPref::ChatTimestampColour, Category::Chat, CHAT_COLOURS, T::OptionsChatTimestampColour, Control::Colour, gwtb("ChatSettings.cpp")),
    // GWToolbox's chat colours (`ChatSettings.cpp` 497-540):
    // each channel's sender and message, then the token colours.
    setting(EdenPref::ChatSenderLocal, Category::Chat, CHAT_COLOURS, T::OptionsChatSenderLocal, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatMessageLocal, Category::Chat, CHAT_COLOURS, T::OptionsChatMessageLocal, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatSenderGuild, Category::Chat, CHAT_COLOURS, T::OptionsChatSenderGuild, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatMessageGuild, Category::Chat, CHAT_COLOURS, T::OptionsChatMessageGuild, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatSenderTeam, Category::Chat, CHAT_COLOURS, T::OptionsChatSenderTeam, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatMessageTeam, Category::Chat, CHAT_COLOURS, T::OptionsChatMessageTeam, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatSenderTrade, Category::Chat, CHAT_COLOURS, T::OptionsChatSenderTrade, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatMessageTrade, Category::Chat, CHAT_COLOURS, T::OptionsChatMessageTrade, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatSenderAlliance, Category::Chat, CHAT_COLOURS, T::OptionsChatSenderAlliance, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatMessageAlliance, Category::Chat, CHAT_COLOURS, T::OptionsChatMessageAlliance, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatSenderWhispers, Category::Chat, CHAT_COLOURS, T::OptionsChatSenderWhispers, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatMessageWhispers, Category::Chat, CHAT_COLOURS, T::OptionsChatMessageWhispers, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatSenderEmotes, Category::Chat, CHAT_COLOURS, T::OptionsChatSenderEmotes, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatMessageEmotes, Category::Chat, CHAT_COLOURS, T::OptionsChatMessageEmotes, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatSenderOther, Category::Chat, CHAT_COLOURS, T::OptionsChatSenderOther, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatMessageOther, Category::Chat, CHAT_COLOURS, T::OptionsChatMessageOther, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenCinName, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenCinName, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemCommon, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemCommon, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemEnhance, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemEnhance, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemUncommon, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemUncommon, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemRare, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemRare, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemUnique, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemUnique, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemUniquePvp, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemUniquePvp, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemDull, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemDull, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemBasic, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemBasic, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemBonus, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemBonus, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemAssign, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemAssign, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemCustom, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemCustom, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemRestrict, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemRestrict, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenItemSell, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenItemSell, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenLabel, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenLabel, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenQuest, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenQuest, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenSkillDull, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenSkillDull, Control::Colour, gwtb("ChatSettings.cpp")),
    setting(EdenPref::ChatTokenWarning, Category::Chat, CHAT_TOKEN_COLOURS, T::OptionsChatTokenWarning, Control::Colour, gwtb("ChatSettings.cpp")),
    colour(EdenPref::BondsBackground, Category::Combat, T::OptionsBondsBackground, BONDS),
    // `FriendListWindow.cpp` 1218-1243 on the client's
    // friends window (not built: "Temporarily add offline players you
    // whisper as friends").
    qol(EdenPref::FriendsShowMyStatus, Category::Interface, T::OptionsFriendsShowMyStatus, CHECK, "FriendListWindow.cpp"),
    qol(
        EdenPref::FriendsOutpostShowAs,
        Category::Interface,
        T::OptionsFriendsOutpostShowAs,
        Control::Drop {
            name: "EdenFriendsOutpostShowAs",
            items: FRIENDS_SHOW_AS,
        },
        "FriendListWindow.cpp",
    ),
    qol(
        EdenPref::FriendsExplorableShowAs,
        Category::Interface,
        T::OptionsFriendsExplorableShowAs,
        Control::Drop {
            name: "EdenFriendsExplorableShowAs",
            items: FRIENDS_SHOW_AS,
        },
        "FriendListWindow.cpp",
    ),
    qol(EdenPref::FriendsLockSize, Category::Interface, T::OptionsFriendsLockSize, CHECK, "FriendListWindow.cpp"),
    qol(EdenPref::FriendsLockMove, Category::Interface, T::OptionsFriendsLockMove, CHECK, "FriendListWindow.cpp"),
    qol(EdenPref::FriendsHoverColour, Category::Interface, T::OptionsFriendsHoverColour, Control::Colour, "FriendListWindow.cpp"),
    // `FriendListWindow.cpp` 1238.
    qol(EdenPref::FriendsAddOfflineWhispered, Category::Interface, T::OptionsFriendsAddOfflineWhispered, CHECK, "FriendListWindow.cpp"),
    // `BondsWidget.cpp` 504.
    colour(EdenPref::BondsLowAttributeOverlay, Category::Combat, T::OptionsBondsLowAttributeOverlay, BONDS),
    // GWToolbox's list settings (`eden_client::qol::lists`),
    // each under its feature's page, and the chat filter's content and
    // author switches (`ChatFilter.cpp` 1029–1077).
    list(ListId::TravelDestinations, Category::Maps, "TravelWindow.cpp"),
    list(ListId::TravelAliases, Category::Maps, "TravelWindow.cpp"),
    list(ListId::SpecialNpcs, Category::Interface, "PartyWindowModule.cpp"),
    list(ListId::PartySort, Category::Interface, "PartyWindowModule.cpp"),
    list(ListId::CommandAliases, Category::Chat, "ChatCommands.cpp"),
    // "Chat Commands for Toolbox Settings"
    // (`ChatCommands.cpp` 1703-1752), its filter (1711).
    Setting {
        target: Target::Help,
        category: Category::Chat,
        group: QOL,
        label: T::OptionsTbSettingHelp,
        description: None,
        keywords: &["tb_setting", "command", "filter"],
        control: Control::NoRow,
        origin: gwtb("ChatCommands.cpp"),
    },
    list(ListId::Transmo, Category::Chat, "TransmoModule.cpp"),
    MODS,
    list(ListId::HealthThresholds, Category::Combat, HEALTH),
    list(ListId::Pcons, Category::Items, PCONS_FILE),
    chat_filter(EdenPref::ChatFilterByContent, T::OptionsChatByContent),
    qol(EdenPref::ChatContentLocal, Category::Chat, T::OptionsChatContentLocal, sub(EdenPref::ChatFilterByContent), CHAT_FILTER),
    qol(EdenPref::ChatContentGuild, Category::Chat, T::OptionsChatContentGuild, sub(EdenPref::ChatFilterByContent), CHAT_FILTER),
    qol(EdenPref::ChatContentTeam, Category::Chat, T::OptionsChatContentTeam, sub(EdenPref::ChatFilterByContent), CHAT_FILTER),
    qol(EdenPref::ChatContentTrade, Category::Chat, T::OptionsChatContentTrade, sub(EdenPref::ChatFilterByContent), CHAT_FILTER),
    qol(EdenPref::ChatContentAlliance, Category::Chat, T::OptionsChatContentAlliance, sub(EdenPref::ChatFilterByContent), CHAT_FILTER),
    qol(EdenPref::ChatContentEmotes, Category::Chat, T::OptionsChatContentEmotes, sub(EdenPref::ChatFilterByContent), CHAT_FILTER),
    list(ListId::ChatWords, Category::Chat, CHAT_FILTER),
    // `ChatFilter.cpp` 1048 (under the words).
    list(ListId::ChatPatterns, Category::Chat, CHAT_FILTER),
    chat_filter(EdenPref::ChatFilterByAuthor, T::OptionsChatByAuthor),
    list(ListId::ChatAuthors, Category::Chat, CHAT_FILTER),
    // `GameSettings.cpp` 1878.
    qol(EdenPref::BlockEnterAreaMessage, Category::Interface, T::OptionsBlockEnterArea, CHECK, GAME),
    // `GameSettings.cpp` 1880, 1882.
    qol(EdenPref::BlockVanquishCompletePopup, Category::Interface, T::OptionsBlockVanquishPopup, CHECK, GAME),
    qol(EdenPref::HideDungeonChestPopup, Category::Interface, T::OptionsHideDungeonChestPopup, CHECK, GAME),
    // `HintsModule.cpp` 345.
    qol(EdenPref::OnlyShowHintsOnce, Category::Interface, T::OptionsOnlyShowHintsOnce, CHECK, "HintsModule.cpp"),
    // `InventoryManager.cpp` 2026.
    qol(EdenPref::ChangeSecondaryForTome, Category::Interface, T::OptionsChangeSecondaryForTome, CHECK, GAME),
    // `GameSettings.cpp` 1917.
    qol(EdenPref::HideNonElitesOnCapture, Category::Interface, T::OptionsHideNonElitesOnCapture, CHECK, GAME),
    // `GameSettings.cpp` 1955.
    qol(EdenPref::SkipFactionDonateName, Category::Interface, T::OptionsSkipFactionDonateName, CHECK, GAME),
    // `GameSettings.cpp` 1910.
    qol(EdenPref::LimitSignetsOfCapture, Category::Interface, T::OptionsLimitSignetsOfCapture, CHECK, GAME),
    // `GameSettings.cpp` 1933.
    qol(EdenPref::RemoveMinSkillWarmup, Category::Combat, T::OptionsRemoveMinSkillWarmup, CHECK, GAME),
    // `TravelWindow.cpp` 1065.
    qol(EdenPref::RetryMapTravel, Category::Interface, T::OptionsRetryMapTravel, CHECK, GAME),
    // `GameSettings.cpp` 1825 (beside lazy chest looting).
    qol(EdenPref::ShorthandItemPing, Category::Items, T::OptionsShorthandItemPing, CHECK, GAME),
    // The automatic Toggle hotkeys' switches (OURS, off) and
    // GWToolbox's "Autoclicker delay (ms)" (`HotkeysWindow.cpp` 486).
    qol(EdenPref::HotkeyClicker, Category::Interface, T::OptionsHotkeyClicker, CHECK, "HotkeysWindow.cpp"),
    qol(EdenPref::HotkeyCoinDrop, Category::Interface, T::OptionsHotkeyCoinDrop, CHECK, "HotkeysWindow.cpp"),
    qol(
        EdenPref::HotkeyClickerDelay,
        Category::Interface,
        T::OptionsHotkeyClickerDelay,
        slider(
            eden_client::qol::toggle_hotkey::CLICKER_DELAY_RANGE[0],
            eden_client::qol::toggle_hotkey::CLICKER_DELAY_RANGE[1],
        ),
        "HotkeysWindow.cpp",
    ),
    // GWToolbox's Travel window shown (hidden by default).
    qol(EdenPref::TravelWindow, Category::Interface, T::OptionsTravelWindow, CHECK, "TravelWindow.cpp"),
    // GWToolbox's Party Search window shown (hidden by
    // default).
    qol(EdenPref::PartySearchWindow, Category::Interface, T::OptionsPartySearchWindow, CHECK, "PartySearchWindow.cpp"),
    // `eden_client::drop_filter` and `walk::camera::shake`: the drop filter
    // (Items), screen shake and free camera height (Interface), under
    // GWToolbox's heading.
    qol(EdenPref::HideDropPurple, Category::Items, T::OptionsHideDropPurple, CHECK, ITEM_DROPS),
    qol(EdenPref::HideDropGold, Category::Items, T::OptionsHideDropGold, CHECK, ITEM_DROPS),
    qol(EdenPref::HideDropGreen, Category::Items, T::OptionsHideDropGreen, CHECK, ITEM_DROPS),
    qol(EdenPref::HideDropPartyPurple, Category::Items, T::OptionsHideDropPartyPurple, CHECK, ITEM_DROPS),
    qol(EdenPref::HideDropPartyGold, Category::Items, T::OptionsHideDropPartyGold, CHECK, ITEM_DROPS),
    qol(EdenPref::HideDropPartyGreen, Category::Items, T::OptionsHideDropPartyGreen, CHECK, ITEM_DROPS),
    qol(EdenPref::StopScreenShake, Category::Interface, T::OptionsStopScreenShake, CHECK, GAME),
    qol(EdenPref::FreeCamKeepHeight, Category::Interface, T::OptionsFreeCamKeepHeight, CHECK, CAMERA_UNLOCK),
    // The consumable effects (`eden_client::consumable_fx`): Graphics.
    qol(EdenPref::BlockTonicFx, Category::Graphics, T::OptionsBlockTonicFx, CHECK, GAME),
    qol(EdenPref::BlockSweetFx, Category::Graphics, T::OptionsBlockSweetFx, CHECK, GAME),
    qol(EdenPref::BlockBottleRocketFx, Category::Graphics, T::OptionsBlockBottleRocketFx, CHECK, GAME),
    qol(EdenPref::BlockPartyPopperFx, Category::Graphics, T::OptionsBlockPartyPopperFx, CHECK, GAME),
    qol(EdenPref::BlockSnowmanFx, Category::Graphics, T::OptionsBlockSnowmanFx, CHECK, GAME),
    qol(EdenPref::BlockFireworkFx, Category::Graphics, T::OptionsBlockFireworkFx, CHECK, GAME),
    // GWToolbox's Timer and Latency widgets (Interface) and its two `/age`
    // switches (Chat), under the qol heading.
    qol(EdenPref::TimerWidget, Category::Interface, T::OptionsTimerWidget, CHECK, TIMER),
    qol(EdenPref::TimerHideOutpost, Category::Interface, T::OptionsTimerHideOutpost, sub(EdenPref::TimerWidget), TIMER),
    // `TimerWidget.cpp` 497.
    qol(EdenPref::TimerClickPrint, Category::Interface, T::OptionsTimerClickPrint, sub(EdenPref::TimerWidget), TIMER),
    qol(EdenPref::TimerInstance, Category::Interface, T::OptionsTimerInstance, sub(EdenPref::TimerWidget), TIMER),
    qol(EdenPref::TimerNeverReset, Category::Interface, T::OptionsTimerNeverReset, sub(EdenPref::TimerWidget), TIMER),
    qol(EdenPref::TimerAlsoInstance, Category::Interface, T::OptionsTimerAlsoInstance, sub(EdenPref::TimerWidget), TIMER),
    qol(EdenPref::TimerDecimals, Category::Interface, T::OptionsTimerDecimals, slider(0, eden_client::timers::MAX_DECIMALS), TIMER),
    qol(EdenPref::TimerPrintZoning, Category::Interface, T::OptionsTimerPrintZoning, CHECK, TIMER),
    qol(EdenPref::TimerDeep, Category::Interface, T::OptionsTimerDeep, sub(EdenPref::TimerWidget), TIMER),
    qol(EdenPref::TimerUrgoz, Category::Interface, T::OptionsTimerUrgoz, sub(EdenPref::TimerWidget), TIMER),
    // "DoA cave" (`TimerWidget.cpp` 510).
    qol(EdenPref::TimerDoa, Category::Interface, T::OptionsTimerDoa, sub(EdenPref::TimerWidget), TIMER),
    qol(EdenPref::TimerTraps, Category::Interface, T::OptionsTimerTraps, sub(EdenPref::TimerWidget), TIMER),
    qol(EdenPref::TimerSpirits, Category::Interface, T::OptionsTimerSpirits, sub(EdenPref::TimerWidget), TIMER),
    qol(EdenPref::AutoAge2OnAge, Category::Chat, T::OptionsAutoAge2OnAge, CHECK, GAME),
    qol(EdenPref::AutoAgeOnVanquish, Category::Chat, T::OptionsAutoAgeOnVanquish, CHECK, GAME),
    qol(EdenPref::LatencyWidget, Category::Interface, T::OptionsLatencyWidget, CHECK, LATENCY),
    qol(EdenPref::LatencyAverage, Category::Interface, T::OptionsLatencyAverage, sub(EdenPref::LatencyWidget), LATENCY),
    qol(EdenPref::LatencyRedThreshold, Category::Interface, T::OptionsLatencyRedThreshold, slider(0, eden_client::timers::MAX_RED_THRESHOLD), LATENCY),
    // `GoldWidget::DrawSettingsInternal` and `FpsWidget`'s, with each
    // widget's switch.
    qol(EdenPref::GoldWidget, Category::Interface, T::OptionsGoldWidget, CHECK, GOLD_FILE),
    text_size(EdenPref::GoldTextSize, Category::Interface, T::OptionsGoldTextSize, GOLD_FILE),
    colour(EdenPref::GoldTextColour, Category::Interface, T::OptionsGoldTextColour, GOLD_FILE),
    qol(EdenPref::FpsWidget, Category::Interface, T::OptionsFpsWidget, CHECK, FPS_FILE),
    text_size(EdenPref::FpsTextSize, Category::Interface, T::OptionsFpsTextSize, FPS_FILE),
    colour(EdenPref::FpsTextColour, Category::Interface, T::OptionsFpsTextColour, FPS_FILE),
    // `ActiveQuestWidget`'s switch (it has no settings of its own).
    qol(EdenPref::ActiveQuestWidget, Category::Interface, T::OptionsActiveQuestWidget, CHECK, ACTIVE_QUEST_FILE),
    // The Timer's objective switches, the Vanquish widget, the
    // automatic screenshots, the Objective Timer.
    qol(EdenPref::TimerStopAtObjective, Category::Interface, T::OptionsTimerStopAtObjective, sub(EdenPref::TimerWidget), "TimerWidget.cpp"),
    qol(EdenPref::TimerPrintObjective, Category::Interface, T::OptionsTimerPrintObjective, CHECK, "TimerWidget.cpp"),
    qol(EdenPref::VanquishWidget, Category::Interface, T::OptionsVanquishWidget, CHECK, "VanquishWidget.cpp"),
    qol(EdenPref::ShotOnVanquish, Category::Interface, T::OptionsShotOnVanquish, CHECK, GAME),
    qol(EdenPref::ShotOnMission, Category::Interface, T::OptionsShotOnMission, CHECK, GAME),
    qol(EdenPref::ShotOnDungeon, Category::Interface, T::OptionsShotOnDungeon, CHECK, GAME),
    // `GameSettings.cpp` 1892 "Title maxed".
    qol(EdenPref::ShotOnTitleMaxed, Category::Interface, T::OptionsShotOnTitleMaxed, CHECK, GAME),
    // `GameSettings.cpp` 1889 "Boss kill".
    qol(EdenPref::ShotOnBossKill, Category::Interface, T::OptionsShotOnBossKill, CHECK, GAME),
    // `GameSettings.cpp` 1849.
    qol(EdenPref::LockAlliesOnCall, Category::Interface, T::OptionsLockAlliesOnCall, CHECK, GAME),
    // `DupingWindow.cpp` 337-356 (Combat).
    qol(EdenPref::DupingWindow, Category::Combat, T::OptionsDupingWindow, CHECK, DUPING),
    qol(EdenPref::DupingHideEmpty, Category::Combat, T::OptionsDupingHideEmpty, sub(EdenPref::DupingWindow), DUPING),
    qol(EdenPref::DupingRange, Category::Combat, T::OptionsDupingRange, slider(0, eden_client::qol::duping::RANGE_MAX), DUPING),
    qol(EdenPref::DupingShowSouls, Category::Combat, T::OptionsDupingShowSouls, sub(EdenPref::DupingWindow), DUPING),
    qol(EdenPref::DupingShowWaters, Category::Combat, T::OptionsDupingShowWaters, sub(EdenPref::DupingWindow), DUPING),
    qol(EdenPref::DupingShowMinds, Category::Combat, T::OptionsDupingShowMinds, sub(EdenPref::DupingWindow), DUPING),
    qol(EdenPref::DupingSoulsPercent, Category::Combat, T::OptionsDupingSoulsPercent, slider(0, 100), DUPING),
    qol(EdenPref::DupingWatersPercent, Category::Combat, T::OptionsDupingWatersPercent, slider(0, 100), DUPING),
    qol(EdenPref::DupingMindsPercent, Category::Combat, T::OptionsDupingMindsPercent, slider(0, 100), DUPING),
    // The window (Items).
    qol(EdenPref::MaterialsWindow, Category::Items, T::OptionsMaterialsWindow, CHECK, "MaterialsWindow.cpp"),
    // `MaterialsWindow.cpp` 813-814.
    qol(EdenPref::MaterialsManageGold, Category::Items, T::OptionsMaterialsManageGold, CHECK, "MaterialsWindow.cpp"),
    qol(EdenPref::MaterialsUseStock, Category::Items, T::OptionsMaterialsUseStock, CHECK, "MaterialsWindow.cpp"),
    // `ToolboxTheme.cpp` 420.
    qol(EdenPref::ToolboxAlpha, Category::Interface, T::OptionsToolboxAlpha, slider(20, 100), "ToolboxTheme.cpp"),
    qol(EdenPref::ObjectiveTimer, Category::Interface, T::OptionsObjectiveTimer, CHECK, "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::ObjectiveDecimal, Category::Interface, T::OptionsObjectiveDecimal, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::ObjectiveStartColumn, Category::Interface, T::OptionsObjectiveStartColumn, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::ObjectiveEndColumn, Category::Interface, T::OptionsObjectiveEndColumn, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::ObjectiveTimeColumn, Category::Interface, T::OptionsObjectiveTimeColumn, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::ObjectiveAutoAge, Category::Chat, T::OptionsObjectiveAutoAge, CHECK, "ObjectiveTimerWindow.cpp"),
    // Interface, under qol's heading: GWToolbox's faction warning (on, 75 %)
    // and Favor overlay (hidden).
    qol(EdenPref::FactionWarn, Category::Interface, T::OptionsFactionWarn, CHECK, GAME),
    qol(EdenPref::FactionWarnPercent, Category::Interface, T::OptionsFactionWarnPercent, slider(0, eden_client::faction_warn::MAX_PERCENT), GAME),
    qol(EdenPref::FavorWidget, Category::Interface, T::OptionsFavorWidget, CHECK, FAVOR_FILE),
    qol(EdenPref::FavorHideNone, Category::Interface, T::OptionsFavorHideNone, sub(EdenPref::FavorWidget), FAVOR_FILE),
    colour(EdenPref::FavorTextColour, Category::Interface, T::OptionsFavorTextColour, FAVOR_FILE),
    // `FavorTracker.cpp` 260-299.
    qol(EdenPref::FavorAutoCheck, Category::Interface, T::OptionsFavorAutoCheck, CHECK, FAVOR_FILE),
    qol(EdenPref::FavorSound, Category::Interface, T::OptionsFavorSound, CHECK, FAVOR_FILE),
    qol(
        EdenPref::FavorSoundFile,
        Category::Interface,
        T::OptionsFavorSoundFile,
        Control::Number {
            max: u32::MAX,
            enabled_by: Some(PrefId::Eden(EdenPref::FavorSound)),
        },
        FAVOR_FILE,
    ),
    favor_status(Status::FavorSoundFile, T::OptionsFavorSoundFileCheck),
    favor_button(Action::FavorSoundPlay, T::OptionsFavorSoundPlay, &["favor", "sound"]),
    favor_button(Action::FavorSoundReset, T::OptionsFavorSoundReset, &["favor", "sound"]),
    favor_status(Status::FavorMessage, T::OptionsFavorMessage),
    favor_button(Action::FavorCheckNow, T::OptionsFavorCheckNow, &["favor", "check"]),
    // `BackupModule::DrawSettingsInternal` (469-560), in its order.
    backup_line(BackupLine::Kinds, T::OptionsBackupKinds),
    qol(EdenPref::BackupTextFiles, Category::System, T::OptionsBackupTextFiles, CHECK, BACKUP_FILE),
    qol(EdenPref::BackupImageFiles, Category::System, T::OptionsBackupImageFiles, CHECK, BACKUP_FILE),
    qol(EdenPref::BackupAudioFiles, Category::System, T::OptionsBackupAudioFiles, CHECK, BACKUP_FILE),
    backup_button(Action::BackupCreate, T::OptionsBackupCreate),
    backup_line(BackupLine::Restore, T::OptionsBackupRestoreHeading),
    backup_button(Action::BackupBrowse, T::OptionsBackupBrowse),
    backup_line(BackupLine::Auto, T::OptionsBackupAuto),
    backup_line(BackupLine::Folder, T::OptionsBackupFolder),
    // Eden's settings share (`eden_client::share`): a file the user saves.
    Setting {
        target: Target::Action(Action::ShareExport),
        category: Category::System,
        group: QOL,
        label: T::OptionsShareExport,
        description: None,
        keywords: &["share", "export", "settings", "file"],
        control: Control::Button,
        origin: Origin::Eden,
    },
    Setting {
        target: Target::Action(Action::ShareImport),
        category: Category::System,
        group: QOL,
        label: T::OptionsShareImport,
        description: None,
        keywords: &["share", "import", "settings", "file"],
        control: Control::Button,
        origin: Origin::Eden,
    },
    Setting {
        target: Target::Action(Action::ShareUndo),
        category: Category::System,
        group: QOL,
        label: T::OptionsShareUndo,
        description: None,
        keywords: &["share", "import", "undo", "settings"],
        control: Control::Button,
        origin: Origin::Eden,
    },
    // `DownloadSpeedModule` (no setting of its own: the module's switch).
    Setting { keywords: &["download", "speed", "chunk", "file"], ..qol(EdenPref::DownloadSpeed, Category::System, T::OptionsDownloadSpeed, CHECK, "DownloadSpeedModule.cpp") },
    // `DiscordModule::DrawSettingsInternal` (749-773): not built, disabled
    // ([`NOT_BUILT`]).
    discord(EdenPref::DiscordEnabled, T::OptionsDiscordEnabled, CHECK),
    discord(EdenPref::DiscordHideOffline, T::OptionsDiscordHideOffline, DISCORD_SUB),
    discord(EdenPref::DiscordShowLocation, T::OptionsDiscordShowLocation, DISCORD_SUB),
    discord(EdenPref::DiscordShowCharacter, T::OptionsDiscordShowCharacter, DISCORD_SUB),
    discord(EdenPref::DiscordShowParty, T::OptionsDiscordShowParty, DISCORD_SUB),
    // `TeamspeakModule::DrawSettingsInternal` (492-546), in its order; the
    // rows under the switch show while it is on (the host).
    Setting { group: TS3_GROUP, keywords: TS3_KEYS, ..qol(EdenPref::Teamspeak3Enabled, Category::Chat, T::OptionsTeamspeak3Enabled, CHECK, TS3_FILE) },
    Setting {
        target: Target::Action(Action::Teamspeak3Status),
        category: Category::Chat,
        group: TS3_GROUP,
        label: T::Ts3Disconnected,
        description: None,
        keywords: TS3_KEYS,
        control: Control::Button,
        origin: gwtb(TS3_FILE),
    },
    ts3_line(Ts3Line::Server, T::OptionsTeamspeak3Server),
    ts3_line(Ts3Line::Host, T::OptionsTeamspeak3Host),
    ts3_line(Ts3Line::Users, T::OptionsTeamspeak3Users),
    Setting { group: TS3_GROUP, keywords: TS3_KEYS, ..list(ListId::Teamspeak3ApiKey, Category::Chat, TS3_FILE) },
    ts3_line(Ts3Line::Note, T::OptionsTeamspeak3Note),
    // `Teamspeak5Module::DrawSettingsInternal` (534-589), in its order.
    Setting { group: TS5_GROUP, keywords: TS5_KEYS, ..qol(EdenPref::Teamspeak5Enabled, Category::Chat, T::OptionsTeamspeak5Enabled, CHECK, TS5_FILE) },
    Setting {
        target: Target::Action(Action::Teamspeak5Status),
        category: Category::Chat,
        group: TS5_GROUP,
        label: T::Ts3Disconnected,
        description: None,
        keywords: TS5_KEYS,
        control: Control::Button,
        origin: gwtb(TS5_FILE),
    },
    ts5_line(Ts3Line::Server, T::OptionsTeamspeak3Server),
    ts5_line(Ts3Line::Host, T::OptionsTeamspeak3Host),
    ts5_line(Ts3Line::Users, T::OptionsTeamspeak3Users),
    ts5_line(Ts3Line::Note, T::OptionsTeamspeak5Note),
    // `TwitchModule::DrawSettingsInternal` (460-515), in its order; the
    // rows under the switch show while it is on (the host).
    twitch(EdenPref::TwitchEnabled, T::OptionsTwitchEnabled, CHECK),
    twitch_action(Action::TwitchStatus, T::Ts3Disconnected),
    twitch(EdenPref::TwitchShowMessages, T::OptionsTwitchShowMessages, CHECK),
    twitch(EdenPref::TwitchColour, T::OptionsTwitchColour, Control::Colour),
    twitch(EdenPref::TwitchNotifyLeave, T::OptionsTwitchNotifyLeave, CHECK),
    twitch(EdenPref::TwitchNotifyJoin, T::OptionsTwitchNotifyJoin, CHECK),
    Setting { keywords: TWITCH_KEYS, ..list(ListId::TwitchToken, Category::Chat, TWITCH_FILE) },
    twitch_action(Action::TwitchGetToken, T::OptionsTwitchGetToken),
    Setting { keywords: TWITCH_KEYS, ..list(ListId::TwitchChannel, Category::Chat, TWITCH_FILE) },
    Setting { target: Target::Status(Status::TwitchNote), control: Control::NoRow, ..twitch_action(Action::TwitchStatus, T::OptionsTwitchNote) },
    // Combat: GWToolbox's party damage meter (hidden).
    qol(EdenPref::DamageWindow, Category::Combat, T::OptionsDamageWindow, CHECK, "PartyDamage.cpp"),
    qol(EdenPref::DamageHideOutpost, Category::Combat, T::OptionsDamageHideOutpost, sub(EdenPref::DamageWindow), "PartyDamage.cpp"),
    // `PartyDamage.cpp` 881.
    qol(EdenPref::DamageClickPrint, Category::Combat, T::OptionsDamageClickPrint, sub(EdenPref::DamageWindow), "PartyDamage.cpp"),
    // `PartyDamage.cpp` 874–915 (Ctrl+click print, the
    // party-window overlay and offset, condition DPS: not built).
    qol(EdenPref::DamageBarsLeft, Category::Combat, T::OptionsDamageBarsLeft, sub(EdenPref::DamageWindow), "PartyDamage.cpp"),
    qol(EdenPref::DamageShowDamage, Category::Combat, T::OptionsDamageShowDamage, sub(EdenPref::DamageWindow), "PartyDamage.cpp"),
    qol(EdenPref::DamageShowHealing, Category::Combat, T::OptionsDamageShowHealing, sub(EdenPref::DamageWindow), "PartyDamage.cpp"),
    qol(EdenPref::DamageShowDps, Category::Combat, T::OptionsDamageShowDps, sub(EdenPref::DamageWindow), "PartyDamage.cpp"),
    qol(EdenPref::DamageColourBackground, Category::Combat, T::OptionsDamageColourBackground, Control::Colour, "PartyDamage.cpp"),
    qol(EdenPref::DamageColourDamage, Category::Combat, T::OptionsDamageColourDamage, Control::Colour, "PartyDamage.cpp"),
    qol(EdenPref::DamageColourRecent, Category::Combat, T::OptionsDamageColourRecent, Control::Colour, "PartyDamage.cpp"),
    qol(EdenPref::DamageColourHealing, Category::Combat, T::OptionsDamageColourHealing, Control::Colour, "PartyDamage.cpp"),
    qol(EdenPref::SkillStatsWindow, Category::Combat, T::OptionsSkillStatsWindow, CHECK, "PartyStatisticsWindow.cpp"),
    // `PartyStatisticsWindow.cpp` 625–627; 629
    // "Print skill statistics by Ctrl+LeftClick" (below).
    qol(EdenPref::SkillStatsAbsValues, Category::Combat, T::OptionsSkillStatsAbsValues, sub(EdenPref::SkillStatsWindow), "PartyStatisticsWindow.cpp"),
    qol(EdenPref::SkillStatsPercValues, Category::Combat, T::OptionsSkillStatsPercValues, sub(EdenPref::SkillStatsWindow), "PartyStatisticsWindow.cpp"),
    qol(EdenPref::SkillStatsClickPrint, Category::Combat, T::OptionsSkillStatsClickPrint, sub(EdenPref::SkillStatsWindow), "PartyStatisticsWindow.cpp"),
    // `SkillMonitorWidget.cpp` 325–369, its window's switch first.
    qol(EdenPref::SkillMonitorWidget, Category::Combat, T::OptionsSkillMonitorWidget, CHECK, "SkillMonitorWidget.cpp"),
    qol(EdenPref::SkillMonitorHideOutpost, Category::Combat, T::OptionsSkillMonitorHideOutpost, sub(EdenPref::SkillMonitorWidget), "SkillMonitorWidget.cpp"),
    qol(EdenPref::SkillMonitorAllies, Category::Combat, T::OptionsSkillMonitorAllies, sub(EdenPref::SkillMonitorWidget), "SkillMonitorWidget.cpp"),
    qol(EdenPref::SkillMonitorFlip, Category::Combat, T::OptionsSkillMonitorFlip, sub(EdenPref::SkillMonitorWidget), "SkillMonitorWidget.cpp"),
    qol(EdenPref::SkillMonitorOverlay, Category::Combat, T::OptionsSkillMonitorOverlay, sub(EdenPref::SkillMonitorWidget), "SkillMonitorWidget.cpp"),
    qol(
        EdenPref::SkillMonitorOffset,
        Category::Combat,
        T::OptionsSkillMonitorOffset,
        slider(
            eden_client::skill_history::OFFSET_ROW[1],
            eden_client::skill_history::OFFSET_ROW[2],
        ),
        "SkillMonitorWidget.cpp",
    ),
    qol(
        EdenPref::SkillMonitorThreshold,
        Category::Combat,
        T::OptionsSkillMonitorThreshold,
        slider(
            eden_client::skill_history::THRESHOLD_MS_ROW[1],
            eden_client::skill_history::THRESHOLD_MS_ROW[2],
        ),
        "SkillMonitorWidget.cpp",
    ),
    qol(
        EdenPref::SkillMonitorIndicatorHeight,
        Category::Combat,
        T::OptionsSkillMonitorIndicatorHeight,
        slider(
            eden_client::skill_history::HEIGHT_PX_ROW[1],
            eden_client::skill_history::HEIGHT_PX_ROW[2],
        ),
        "SkillMonitorWidget.cpp",
    ),
    qol(EdenPref::SkillMonitorIndicatorColour, Category::Combat, T::OptionsSkillMonitorIndicatorColour, Control::Colour, "SkillMonitorWidget.cpp"),
    qol(EdenPref::SkillMonitorBackground, Category::Combat, T::OptionsSkillMonitorBackground, Control::Colour, "SkillMonitorWidget.cpp"),
    qol(
        EdenPref::SkillMonitorBorder,
        Category::Combat,
        T::OptionsSkillMonitorBorder,
        slider(
            eden_client::skill_history::BORDER_PX_ROW[1],
            eden_client::skill_history::BORDER_PX_ROW[2],
        ),
        "SkillMonitorWidget.cpp",
    ),
    qol(EdenPref::SkillMonitorCompleted, Category::Combat, T::OptionsSkillMonitorCompleted, Control::Colour, "SkillMonitorWidget.cpp"),
    qol(EdenPref::SkillMonitorCasting, Category::Combat, T::OptionsSkillMonitorCasting, Control::Colour, "SkillMonitorWidget.cpp"),
    qol(EdenPref::SkillMonitorCancelled, Category::Combat, T::OptionsSkillMonitorCancelled, Control::Colour, "SkillMonitorWidget.cpp"),
    qol(EdenPref::SkillMonitorInterrupted, Category::Combat, T::OptionsSkillMonitorInterrupted, Control::Colour, "SkillMonitorWidget.cpp"),
    qol(
        EdenPref::SkillMonitorLength,
        Category::Combat,
        T::OptionsSkillMonitorLength,
        slider(
            eden_client::skill_history::LENGTH_ROW[1],
            eden_client::skill_history::LENGTH_ROW[2],
        ),
        "SkillMonitorWidget.cpp",
    ),
    qol(
        EdenPref::SkillMonitorTimeout,
        Category::Combat,
        T::OptionsSkillMonitorTimeout,
        slider(
            eden_client::skill_history::TIMEOUT_MS_ROW[1],
            eden_client::skill_history::TIMEOUT_MS_ROW[2],
        ),
        "SkillMonitorWidget.cpp",
    ),
    // `SkillbarWidget.cpp` 468–501, under the skill bar widget's switch.
    qol(EdenPref::SkillEffectMonitor, Category::Combat, T::OptionsSkillEffectMonitor, sub(EdenPref::SkillRecharge), "SkillbarWidget.cpp"),
    qol(
        EdenPref::SkillEffectSize,
        Category::Combat,
        T::OptionsSkillEffectSize,
        slider(
            eden_client::skillbar_effects::SIZE_PX_ROW[1],
            eden_client::skillbar_effects::SIZE_PX_ROW[2],
        ),
        "SkillbarWidget.cpp",
    ),
    qol(
        EdenPref::SkillEffectOffset,
        Category::Combat,
        T::OptionsSkillEffectOffset,
        slider(
            eden_client::skillbar_effects::OFFSET_ROW[1],
            eden_client::skillbar_effects::OFFSET_ROW[2],
        ),
        "SkillbarWidget.cpp",
    ),
    qol(EdenPref::SkillEffectSymmetric, Category::Combat, T::OptionsSkillEffectSymmetric, sub(EdenPref::SkillEffectMonitor), "SkillbarWidget.cpp"),
    qol(EdenPref::SkillEffectMultiple, Category::Combat, T::OptionsSkillEffectMultiple, sub(EdenPref::SkillEffectMonitor), "SkillbarWidget.cpp"),
    qol(EdenPref::SkillEffectFlipOrder, Category::Combat, T::OptionsSkillEffectFlipOrder, sub(EdenPref::SkillEffectMonitor), "SkillbarWidget.cpp"),
    qol(EdenPref::SkillEffectTextColour, Category::Combat, T::OptionsSkillEffectTextColour, sub(EdenPref::SkillEffectMonitor), "SkillbarWidget.cpp"),
    qol(EdenPref::SkillEffectBarColour, Category::Combat, T::OptionsSkillEffectBarColour, sub(EdenPref::SkillEffectMonitor), "SkillbarWidget.cpp"),
    qol(
        EdenPref::SkillEffectTextSize,
        Category::Combat,
        T::OptionsSkillEffectTextSize,
        slider(
            eden_client::skillbar_effects::TEXT_PX_ROW[1],
            eden_client::skillbar_effects::TEXT_PX_ROW[2],
        ),
        "SkillbarWidget.cpp",
    ),
    qol(EdenPref::SkillEffectColourText, Category::Combat, T::OptionsSkillEffectColourText, Control::Colour, "SkillbarWidget.cpp"),
    qol(EdenPref::SkillEffectColourBackground, Category::Combat, T::OptionsSkillEffectColourBackground, Control::Colour, "SkillbarWidget.cpp"),
    qol(EdenPref::SkillEffectColourProgress, Category::Combat, T::OptionsSkillEffectColourProgress, Control::Colour, "SkillbarWidget.cpp"),
    qol(EdenPref::SkillEffectColourBorder, Category::Combat, T::OptionsSkillEffectColourBorder, Control::Colour, "SkillbarWidget.cpp"),
    // Interface: GWToolbox's title tracker (hidden) and its
    // settings (`TitleTrackerWidget.cpp:480`–`:491`); the Hero window's
    // order and the progress kind apply with the tracker hidden too (as
    // GWToolbox's module).
    qol(EdenPref::TitleTracker, Category::Interface, T::OptionsTitleTracker, CHECK, TITLE_TRACKER_FILE),
    qol(EdenPref::TitleHideCompleted, Category::Interface, T::OptionsTitleHideCompleted, sub(EdenPref::TitleTracker), TITLE_TRACKER_FILE),
    qol(EdenPref::TitleAutoMap, Category::Interface, T::OptionsTitleAutoMap, sub(EdenPref::TitleTracker), TITLE_TRACKER_FILE),
    qol(EdenPref::TitleBarHeight, Category::Interface, T::OptionsTitleBarHeight, slider(eden_client::title_track::MIN_BAR_PX, eden_client::title_track::MAX_BAR_PX), TITLE_TRACKER_FILE),
    qol(EdenPref::TitleHeroSort, Category::Interface, T::OptionsTitleHeroSort, CHECK, TITLE_TRACKER_FILE),
    qol(EdenPref::TitleTierProgress, Category::Interface, T::OptionsTitleTierProgress, CHECK, TITLE_TRACKER_FILE),
    // The low mask's row is the whole "Show/Hide Titles" list
    // (both masks' bits, `PrefId::TitleShown`).
    qol(EdenPref::TitleShowLow, Category::Interface, T::OptionsTitleTracker, Control::Titles, TITLE_TRACKER_FILE),
    qol(EdenPref::TitleShowHigh, Category::Interface, T::OptionsTitleTracker, Control::NoRow, TITLE_TRACKER_FILE),
    // GWToolbox's Account Inventory (Items, hidden) and its
    // whisper alias setting (Chat, `FriendListWindow.cpp:1291`).
    qol(EdenPref::AccountInvWindow, Category::Items, T::OptionsAccountInvWindow, CHECK, "AccountInventoryWindow.cpp"),
    // `AccountInventoryWindow.cpp` 2361–2379, the filters
    // Eden applies (`eden_client::account_inv::RowFilter`; not built:
    // Detailed View).
    qol(EdenPref::AccountInvHideEquipment, Category::Items, T::OptionsAccountInvHideEquipment, sub(EdenPref::AccountInvWindow), "AccountInventoryWindow.cpp"),
    qol(EdenPref::AccountInvHideEquipmentPack, Category::Items, T::OptionsAccountInvHideEquipmentPack, sub(EdenPref::AccountInvWindow), "AccountInventoryWindow.cpp"),
    qol(EdenPref::AccountInvHideUnclaimed, Category::Items, T::OptionsAccountInvHideUnclaimed, sub(EdenPref::AccountInvWindow), "AccountInventoryWindow.cpp"),
    // `AccountInventoryWindow.cpp` 2149 / 2454.
    qol(EdenPref::AccountInvHideHeroArmor, Category::Items, T::OptionsAccountInvHideHeroArmor, sub(EdenPref::AccountInvWindow), "AccountInventoryWindow.cpp"),
    // `AccountInventoryWindow.cpp` 2137 / 2442, 2140 / 2445.
    qol(EdenPref::AccountInvMergeStacks, Category::Items, T::OptionsAccountInvMergeStacks, sub(EdenPref::AccountInvWindow), "AccountInventoryWindow.cpp"),
    qol(EdenPref::AccountInvHideOtherAccounts, Category::Items, T::OptionsAccountInvHideOtherAccounts, sub(EdenPref::AccountInvWindow), "AccountInventoryWindow.cpp"),
    // `AccountInventoryWindow.cpp` 2134 / 2439.
    qol(EdenPref::AccountInvDetailedView, Category::Items, T::OptionsAccountInvDetailedView, sub(EdenPref::AccountInvWindow), "AccountInventoryWindow.cpp"),
    qol(EdenPref::FriendAliasWhisper, Category::Chat, T::OptionsFriendAlias, Control::Drop { name: "EdenFriendAlias", items: FRIEND_ALIAS_MODES }, "FriendListWindow.cpp"),
    // GWToolbox's Daily Quests window (Interface, hidden) and
    // its settings (`DrawSettingsInternal` 1528–1559).
    qol(EdenPref::DailyQuestsWindow, Category::Interface, T::OptionsDailyQuests, CHECK, DAILY_FILE),
    qol(EdenPref::DailyMission, Category::Interface, T::DailyZaishenMission, sub(EdenPref::DailyQuestsWindow), DAILY_FILE),
    qol(EdenPref::DailyBounty, Category::Interface, T::DailyZaishenBounty, sub(EdenPref::DailyQuestsWindow), DAILY_FILE),
    qol(EdenPref::DailyCombat, Category::Interface, T::DailyZaishenCombat, sub(EdenPref::DailyQuestsWindow), DAILY_FILE),
    qol(EdenPref::DailyVanquish, Category::Interface, T::DailyZaishenVanquish, sub(EdenPref::DailyQuestsWindow), DAILY_FILE),
    qol(EdenPref::DailyWanted, Category::Interface, T::DailyWanted, sub(EdenPref::DailyQuestsWindow), DAILY_FILE),
    qol(EdenPref::DailyNicholas, Category::Interface, T::DailyNicholas, sub(EdenPref::DailyQuestsWindow), DAILY_FILE),
    qol(EdenPref::DailyWeeklyPve, Category::Interface, T::DailyWeeklyPve, sub(EdenPref::DailyQuestsWindow), DAILY_FILE),
    qol(EdenPref::DailyWeeklyPvp, Category::Interface, T::DailyWeeklyPvp, sub(EdenPref::DailyQuestsWindow), DAILY_FILE),
    qol(EdenPref::DailyOtherSearing, Category::Interface, T::OptionsDailyOther, sub(EdenPref::DailyQuestsWindow), DAILY_FILE),
    qol(EdenPref::DailyDays, Category::Interface, T::OptionsDailyDays, slider(eden_client::daily_quests::MIN_DAYS, eden_client::daily_quests::MAX_DAYS), DAILY_FILE),
    qol(
        EdenPref::DailyNicholasGotts,
        Category::Interface,
        T::OptionsDailyNicholasGotts,
        Control::Number {
            max: eden_client::daily_quests::MAX_GOTTS,
            enabled_by: None,
        },
        DAILY_FILE,
    ),
    qol(EdenPref::DailyZmAlert, Category::Interface, T::OptionsDailyZmAlert, CHECK, DAILY_FILE),
    // GWToolbox's completed-mission prompt (on;
    // `GameSettings.cpp` 1912).
    qol(EdenPref::EnterPrompt, Category::Interface, T::OptionsEnterPrompt, CHECK, GAME),
    // The white / blue drop filter (Items), the drop sparkle (Graphics),
    // under GWToolbox's
    // heading.
    qol(EdenPref::HideDropWhite, Category::Items, T::OptionsHideDropWhite, CHECK, ITEM_DROPS),
    qol(EdenPref::HideDropBlue, Category::Items, T::OptionsHideDropBlue, CHECK, ITEM_DROPS),
    qol(EdenPref::HideDropPartyWhite, Category::Items, T::OptionsHideDropPartyWhite, CHECK, ITEM_DROPS),
    qol(EdenPref::HideDropPartyBlue, Category::Items, T::OptionsHideDropPartyBlue, CHECK, ITEM_DROPS),
    qol(EdenPref::BlockDropSparkle, Category::Graphics, T::OptionsBlockDropSparkle, CHECK, GAME),
    qol(EdenPref::BlockAvatarForm, Category::Graphics, T::OptionsBlockAvatarForm, CHECK, GAME),
    qol(EdenPref::BlockWeaponSkin, Category::Graphics, T::OptionsBlockWeaponSkin, CHECK, GAME),
    // The Objective Timer's "Show detailed objectives".
    qol(EdenPref::ObjectiveDetailed, Category::Interface, T::OptionsObjectiveDetailed, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    // `ObjectiveTimerWindow.cpp` 1220 and 1217.
    qol(EdenPref::ObjectiveStartDate, Category::Interface, T::OptionsObjectiveStartDate, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::ObjectiveDebugEvents, Category::Interface, T::OptionsObjectiveDebugEvents, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    // `ObjectiveTimerWindow.cpp` 1222, 1224, 1230.
    qol(EdenPref::ObjectiveCurrentRunWindow, Category::Interface, T::OptionsObjectiveCurrentRunWindow, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::ObjectiveSaveRuns, Category::Interface, T::OptionsObjectiveSaveRuns, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::ObjectivePastRuns, Category::Interface, T::OptionsObjectivePastRuns, sub(EdenPref::ObjectiveTimer), "ObjectiveTimerWindow.cpp"),
    // `InventoryManager::DrawSettingsInternal` 2017–2050.
    qol(EdenPref::IdentifyAllCtrlClick, Category::Items, T::OptionsIdentifyAllCtrlClick, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::SalvageAllCtrlClick, Category::Items, T::OptionsSalvageAllCtrlClick, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::TradeOnDoubleClick, Category::Items, T::OptionsTradeOnDoubleClick, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::TradeOnAltClick, Category::Items, T::OptionsTradeOnAltClick, CHECK, INVENTORY_MANAGER),
    // `InventoryManager.cpp` 1979, 1992-2015.
    qol(EdenPref::InventoryWholeStacks, Category::Items, T::OptionsInventoryWholeStacks, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::InventoryMenuExplorable, Category::Items, T::OptionsInventoryMenuExplorable, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::InventoryMenuOutpost, Category::Items, T::OptionsInventoryMenuOutpost, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::SalvageFromBackpack, Category::Items, T::OptionsSalvageFromBackpack, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::SalvageFromBeltPouch, Category::Items, T::OptionsSalvageFromBeltPouch, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::SalvageFromBag1, Category::Items, T::OptionsSalvageFromBag1, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::SalvageFromBag2, Category::Items, T::OptionsSalvageFromBag2, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::ReuseSalvageKit, Category::Items, T::OptionsReuseSalvageKit, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::ReuseIdKit, Category::Items, T::OptionsReuseIdKit, CHECK, INVENTORY_MANAGER),
    // `InventoryManager.cpp` 1987.
    qol(EdenPref::InventoryWikiLink, Category::Items, T::OptionsInventoryWikiLink, CHECK, INVENTORY_MANAGER),
    // `InventoryManager.cpp` 1988.
    qol(EdenPref::InventoryMarketSearch, Category::Items, T::OptionsInventoryMarketSearch, CHECK, INVENTORY_MANAGER),
    // The Account Inventory's "Gather Inventories" button.
    qol(EdenPref::AccountInvGather, Category::Items, T::OptionsAccountInvGather, sub(EdenPref::AccountInvWindow), "AccountInventoryWindow.cpp"),
    // The trader quotes, off; Melandru's Accord under it.
    qol(EdenPref::TraderValueForMats, Category::Items, T::OptionsTraderValueForMats, CHECK, "ItemTooltipModule.cpp"),
    qol(EdenPref::MerchantPriceInAccord, Category::Items, T::OptionsMerchantPriceInAccord, sub(EdenPref::TraderValueForMats), "PriceCheckerModule.cpp"),
    // The tooltip's trader prices, on (GWToolbox's default).
    qol(EdenPref::TraderPrices, Category::Items, T::OptionsTraderPrices, CHECK, "ItemTooltipModule.cpp"),
    // The item tip's Nicholas line, on (`ItemTooltipModule.cpp` 560).
    qol(EdenPref::ShowNicholasInfo, Category::Items, T::OptionsShowNicholasInfo, CHECK, "ItemTooltipModule.cpp"),
    // GWToolbox's trade feed into the trade channel, off.
    qol(EdenPref::TradeFeedKamadan, Category::Chat, T::OptionsTradeFeedKamadan, CHECK, "TradeWindow.cpp"),
    qol(EdenPref::TradeFeedAscalon, Category::Chat, T::OptionsTradeFeedAscalon, CHECK, "TradeWindow.cpp"),
    // The Trade window, hidden.
    qol(EdenPref::TradeWindow, Category::Chat, T::OptionsTradeWindow, CHECK, "TradeWindow.cpp"),
    // LiveSplit (off), server location (off), Party
    // Broadcast (off: an automatic upload).
    qol(EdenPref::LiveSplit, Category::Interface, T::OptionsLiveSplit, CHECK, "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::LiveSplitPort, Category::Interface, T::OptionsLiveSplitPort, slider(1, 65_535), "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::LiveSplitFormat, Category::Interface, T::OptionsLiveSplitFormat, slider(0, 1), "ObjectiveTimerWindow.cpp"),
    qol(EdenPref::ServerLocation, Category::Interface, T::OptionsServerLocation, CHECK, "ServerInfoWidget.cpp"),
    qol(EdenPref::PartyBroadcast, Category::Chat, T::OptionsPartyBroadcast, CHECK, "PartyBroadcastModule.cpp"),
    // The GWMarket window, hidden.
    qol(EdenPref::MarketWindow, Category::Chat, T::OptionsMarketWindow, CHECK, "GWMarketWindow.cpp"),
    // `GWMarketWindow.cpp` 1810–1815.
    qol(EdenPref::MarketAutoRefresh, Category::Chat, T::OptionsMarketAutoRefresh, sub(EdenPref::MarketWindow), "GWMarketWindow.cpp"),
    qol(
        EdenPref::MarketRefreshInterval,
        Category::Chat,
        T::OptionsMarketRefreshInterval,
        slider(
            eden_client::web_feeds::market::REFRESH_SECONDS[1],
            eden_client::web_feeds::market::REFRESH_SECONDS[2],
        ),
        "GWMarketWindow.cpp",
    ),
    // OURS: the material price viewer (after the trade site), hidden.
    setting(EdenPref::MaterialPricesWindow, Category::Chat, QOL, T::OptionsMaterialPricesWindow, CHECK, Origin::Eden),
    // The Market's purchase report (off: an automatic upload).
    qol(EdenPref::MarketPurchaseReport, Category::Chat, T::OptionsMarketPurchaseReport, CHECK, "GWMarketWindow.cpp"),
    // The Completion window's hero portraits (off: another host).
    qol(EdenPref::CompletionHeroPortraits, Category::Interface, T::OptionsCompletionHeroPortraits, CHECK, "CompletionWindow.cpp"),
    // GWToolbox's automatic senders, off.
    qol(EdenPref::AutoChestKey, Category::Items, T::OptionsAutoChestKey, CHECK, GAME),
    qol(EdenPref::AutoChestLockpick, Category::Items, T::OptionsAutoChestLockpick, CHECK, GAME),
    qol(EdenPref::DropUaOnCast, Category::Combat, T::OptionsDropUaOnCast, CHECK, GAME),
    qol(EdenPref::AutoReturnOnDefeat, Category::Maps, T::OptionsAutoReturnOnDefeat, CHECK, GAME),
    qol(EdenPref::AutoSkipCinematic, Category::Interface, T::OptionsAutoSkipCinematic, CHECK, GAME),
    // OURS: `Py4GW` Reforged, when its folder is beside Eden.
    setting(EdenPref::Py4Gw, Category::Interface, QOL, T::OptionsPy4Gw, CHECK, Origin::Eden),
    // The Completion window (hidden) and its hide
    // setting; the Audio Settings window (hidden).
    qol(EdenPref::CompletionWindow, Category::Interface, T::OptionsCompletionWindow, CHECK, "CompletionWindow.cpp"),
    qol(EdenPref::CompletionHideDone, Category::Interface, T::OptionsCompletionHideDone, sub(EdenPref::CompletionWindow), "CompletionWindow.cpp"),
    // `CompletionWindow.cpp` 2268/2295, 2322, 2366 (the rest
    // not built: View as list, This Account, account-unlocked skills, hats,
    // achievements).
    qol(EdenPref::CompletionHideMissions, Category::Interface, T::OptionsCompletionHideMissions, sub(EdenPref::CompletionWindow), "CompletionWindow.cpp"),
    qol(EdenPref::CompletionHideVanquishes, Category::Interface, T::OptionsCompletionHideVanquishes, sub(EdenPref::CompletionWindow), "CompletionWindow.cpp"),
    qol(EdenPref::CompletionHideSkills, Category::Interface, T::OptionsCompletionHideSkills, sub(EdenPref::CompletionWindow), "CompletionWindow.cpp"),
    // `CompletionWindow.cpp` 2189 "This Account".
    qol(EdenPref::CompletionThisAccount, Category::Interface, T::OptionsCompletionThisAccount, sub(EdenPref::CompletionWindow), "CompletionWindow.cpp"),
    // `CompletionWindow.cpp` 2365 "Hide unlocked skills".
    qol(EdenPref::CompletionHideUnlocked, Category::Interface, T::OptionsCompletionHideUnlocked, sub(EdenPref::CompletionWindow), "CompletionWindow.cpp"),
    // `CompletionWindow.cpp` 2569, and the fetch.
    qol(EdenPref::CompletionHideAchievements, Category::Interface, T::OptionsCompletionHideAchievements, sub(EdenPref::CompletionWindow), "CompletionWindow.cpp"),
    qol(EdenPref::CompletionHomFetch, Category::Interface, T::OptionsCompletionHomFetch, sub(EdenPref::CompletionWindow), "HallOfMonumentsModule.cpp"),
    // `CompletionWindow.cpp` 2194 "View as list".
    qol(EdenPref::CompletionShowAsList, Category::Interface, T::OptionsCompletionShowAsList, sub(EdenPref::CompletionWindow), "CompletionWindow.cpp"),
    // `CompletionWindow.cpp` 2456.
    qol(EdenPref::CompletionHideHats, Category::Interface, T::OptionsCompletionHideHats, sub(EdenPref::CompletionWindow), "CompletionWindow.cpp"),
    qol(EdenPref::AudioWindow, Category::Interface, T::OptionsAudioWindow, CHECK, "AudioSettings.cpp"),
    // The Playstyle Restrictions window.
    qol(EdenPref::PlaystyleWindow, Category::Interface, T::OptionsPlaystyleWindow, CHECK, "PlaystyleRestrictionsWindow.cpp"),
    // Read NPC dialogs aloud (off), then GWToolbox's settings in its
    // `DrawSettingsInternal` order (1865-2043).
    qol(EdenPref::TtsDialogs, Category::Interface, T::OptionsTtsDialogs, CHECK, TTS_FILE),
    // "TTS Provider:" and the "TTS Service" combo (1869-1877).
    tts_line(TtsLine::ProviderHeading, T::OptionsTtsProviderHeading),
    qol(
        EdenPref::TtsProvider,
        Category::Interface,
        T::OptionsTtsProvider,
        Control::Drop {
            name: "EdenTtsProvider",
            items: &[
                (eden(T::OptionsTtsProviderGwDevHub), 0),
                (eden(T::OptionsTtsProviderElevenLabs), 1),
                (eden(T::OptionsTtsProviderOpenAi), 2),
                (eden(T::OptionsTtsProviderGoogle), 3),
                (eden(T::OptionsTtsProviderPlayHt), 4),
                (eden(T::OptionsTtsProviderKokoro), 5),
            ],
        },
        TTS_FILE,
    ),
    // "API Configuration:": the chosen provider's key (the host shows the
    // one list), its sign-up link and note (1880-1908).
    tts_line(TtsLine::ApiConfig, T::OptionsTtsApiConfig),
    tts_list(ListId::TtsKeyElevenLabs),
    tts_list(ListId::TtsKeyOpenAi),
    tts_list(ListId::TtsKeyGoogle),
    tts_list(ListId::TtsKeyPlayHt),
    tts_list(ListId::TtsKeyKokoro),
    Setting {
        target: Target::Action(Action::TtsSignup),
        category: Category::Interface,
        group: QOL,
        label: T::OptionsTtsSignup,
        description: None,
        keywords: &["tts", "api", "key"],
        control: Control::Button,
        origin: gwtb(TTS_FILE),
    },
    tts_line(TtsLine::Note, T::OptionsTtsNoteGwDevHub),
    qol(EdenPref::TtsFirstSentence, Category::Interface, T::OptionsTtsFirstSentence, sub(EdenPref::TtsDialogs), TTS_FILE),
    tts_line(TtsLine::FirstSentenceNote, T::OptionsTtsFirstSentenceNote),
    qol(EdenPref::TtsFirstDialog, Category::Interface, T::OptionsTtsFirstDialog, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsGoodbyes, Category::Interface, T::OptionsTtsGoodbyes, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsVendors, Category::Interface, T::OptionsTtsVendors, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsStopOnClose, Category::Interface, T::OptionsTtsStopOnClose, sub(EdenPref::TtsDialogs), TTS_FILE),
    // "Play speech in:" (1933-1939).
    qol(EdenPref::TtsExplorable, Category::Interface, T::OptionsTtsExplorable, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsOutposts, Category::Interface, T::OptionsTtsOutposts, sub(EdenPref::TtsDialogs), TTS_FILE),
    // "Play speech bubbles:" (1942-1960).
    qol(EdenPref::TtsBubblesOutpost, Category::Interface, T::OptionsTtsBubblesOutpost, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsBubblesExplorable, Category::Interface, T::OptionsTtsBubblesExplorable, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsBubblesParty, Category::Interface, T::OptionsTtsBubblesParty, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsNonFriendly, Category::Interface, T::OptionsTtsNonFriendly, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(
        EdenPref::TtsBubbleRange,
        Category::Interface,
        T::OptionsTtsBubbleRange,
        Control::Decimal {
            max: eden_client::npc_speech::MAX_BUBBLE_RANGE.to_bits(),
            enabled_by: Some(PrefId::Eden(EdenPref::TtsDialogs)),
        },
        TTS_FILE,
    ),
    tts_line(TtsLine::Warning, T::OptionsTtsWarning),
    // "Play speech from:", one box per race (1966-1973).
    qol(EdenPref::TtsRaceHuman, Category::Interface, T::OptionsTtsRaceHuman, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsRaceCharr, Category::Interface, T::OptionsTtsRaceCharr, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsRaceNorn, Category::Interface, T::OptionsTtsRaceNorn, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsRaceAsura, Category::Interface, T::OptionsTtsRaceAsura, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsRaceTengu, Category::Interface, T::OptionsTtsRaceTengu, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsRaceDwarf, Category::Interface, T::OptionsTtsRaceDwarf, sub(EdenPref::TtsDialogs), TTS_FILE),
    qol(EdenPref::TtsRaceCentaur, Category::Interface, T::OptionsTtsRaceCentaur, sub(EdenPref::TtsDialogs), TTS_FILE),
    // "Custom NPC Voice Assignment:" (1975-2026), not for the locked-down
    // provider: its lines, then the NPC ID / Voice ID list.
    tts_line(TtsLine::VoicesHeading, T::OptionsTtsVoicesHeading),
    tts_line(TtsLine::VoicesHelp1, T::OptionsTtsVoicesHelp1),
    tts_line(TtsLine::VoicesHelp2, T::OptionsTtsVoicesHelp2),
    tts_list(ListId::TtsNpcVoices),
    // "Recent Activity:" and the voice log (2029-2043).
    tts_status(0),
    tts_status(1),
    tts_status(2),
    tts_status(3),
    tts_status(4),
    tts_status(5),
    // The terrain line's dashes, under "Terrain".
    setting(EdenPref::QuestPathDotted, Category::Maps, MAP_MODS, EdenText::OptionsQuestPathDotted, sub(EdenPref::QuestPathTerrain), gwtb("CustomRenderer.h")),
    // "Hide GW compass pings" (`a23b7d85a`).
    setting(EdenPref::HideCompassPings, Category::Maps, MAP_MODS, EdenText::OptionsHideCompassPings, CHECK, gwtb("Minimap.cpp")),
    // The minimap's pathing map (`PmapRenderer`), on the compass (OURS: off,
    // over the terrain disc or instead of it).
    setting(
        EdenPref::PathingMapCompass,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsPathingMapCompass,
        Control::Drop {
            name: "EdenPathingMapCompass",
            items: PATHING_MAP_MODES,
        },
        gwtb("Minimap.cpp"),
    ),
    // `MissionMapWidget` "Pathing map (terrain)" (`draw_pmap`, off).
    setting(EdenPref::PathingMapMissionMap, Category::Maps, MAP_MODS, EdenText::OptionsPathingMapMissionMap, CHECK, gwtb("MissionMapWidget.cpp")),
    // OURS: the current zone's pathing map on the world map.
    setting(EdenPref::PathingMapWorldMap, Category::Maps, MAP_MODS, EdenText::OptionsPathingMapWorldMap, CHECK, Origin::Eden),
    // GWToolbox's Vanquish overlay (`VanquishMapOverlayWidget`, its own
    // settings section): the switch, the mission map surface, the colours
    // and the marker size.
    setting(EdenPref::VanquishOverlay, Category::Maps, MAP_MODS, EdenText::OptionsVanquishOverlay, CHECK, gwtb("VanquishMapOverlayWidget.cpp")),
    setting(EdenPref::VanquishMissionMap, Category::Maps, MAP_MODS, EdenText::OptionsVanquishMissionMap, sub(EdenPref::VanquishOverlay), gwtb("VanquishMapOverlayWidget.cpp")),
    // OURS: the compass and the world map, off.
    setting(EdenPref::VanquishCompass, Category::Maps, MAP_MODS, EdenText::OptionsVanquishCompass, sub(EdenPref::VanquishOverlay), Origin::Eden),
    setting(EdenPref::VanquishWorldMap, Category::Maps, MAP_MODS, EdenText::OptionsVanquishWorldMap, sub(EdenPref::VanquishOverlay), Origin::Eden),
    setting(EdenPref::VanquishColourInaccessible, Category::Maps, MAP_MODS, EdenText::OptionsVanquishColourInaccessible, Control::Colour, gwtb("VanquishMapOverlayWidget.cpp")),
    setting(EdenPref::VanquishColourBorder, Category::Maps, MAP_MODS, EdenText::OptionsVanquishColourBorder, Control::Colour, gwtb("VanquishMapOverlayWidget.cpp")),
    setting(EdenPref::VanquishColourFog, Category::Maps, MAP_MODS, EdenText::OptionsVanquishColourFog, Control::Colour, gwtb("VanquishMapOverlayWidget.cpp")),
    setting(EdenPref::VanquishColourFrontier, Category::Maps, MAP_MODS, EdenText::OptionsVanquishColourFrontier, Control::Colour, gwtb("VanquishMapOverlayWidget.cpp")),
    setting(EdenPref::VanquishColourCompass, Category::Maps, MAP_MODS, EdenText::OptionsVanquishColourCompass, Control::Colour, gwtb("VanquishMapOverlayWidget.cpp")),
    setting(EdenPref::VanquishColourAlive, Category::Maps, MAP_MODS, EdenText::OptionsVanquishColourAlive, Control::Colour, gwtb("VanquishMapOverlayWidget.cpp")),
    setting(EdenPref::VanquishColourStale, Category::Maps, MAP_MODS, EdenText::OptionsVanquishColourStale, Control::Colour, gwtb("VanquishMapOverlayWidget.cpp")),
    setting(EdenPref::VanquishColourOutline, Category::Maps, MAP_MODS, EdenText::OptionsVanquishColourOutline, Control::Colour, gwtb("VanquishMapOverlayWidget.cpp")),
    setting(EdenPref::VanquishMarkerSize, Category::Maps, MAP_MODS, EdenText::OptionsVanquishMarkerSize, slider(3, 20), gwtb("VanquishMapOverlayWidget.cpp")),
    // `MissionMapWidget::DrawSettingsInternal` 702–741,
    // the rows Eden draws (the toolbox lines and the other minimap layers:
    // not built, no row).
    setting(EdenPref::MissionMapWalkable, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapWalkable, CHECK, gwtb("MissionMapWidget.cpp")),
    setting(EdenPref::MissionMapWalkShade, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapWalkShade, Control::Colour, gwtb("MissionMapWidget.cpp")),
    setting(EdenPref::MissionMapWalkBorder, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapWalkBorder, Control::Colour, gwtb("MissionMapWidget.cpp")),
    setting(EdenPref::MissionMapMinimap, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapMinimap, CHECK, gwtb("MissionMapWidget.cpp")),
    setting(EdenPref::MissionMapAgents, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapAgents, sub(EdenPref::MissionMapMinimap), gwtb("MissionMapWidget.cpp")),
    setting(EdenPref::MissionMapClickTarget, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapClickTarget, sub(EdenPref::MissionMapMinimap), gwtb("MissionMapWidget.cpp")),
    // Two more of the minimap's layers.
    setting(EdenPref::MissionMapRanges, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapRanges, sub(EdenPref::MissionMapMinimap), gwtb("MissionMapWidget.cpp")),
    // The range circles' table (`RangeRenderer.cpp`
    // 118-200), with the range row.
    Setting { group: MAP_MODS, ..list(ListId::RangeCircles, Category::Maps, "RangeRenderer.cpp") },
    // The markers file's lines and markers
    // (`CustomRenderer.cpp` `DrawLineSettings` / `DrawMarkerSettings`).
    Setting { group: MAP_MODS, ..list(ListId::MinimapLines, Category::Maps, "CustomRenderer.cpp") },
    Setting { group: MAP_MODS, ..list(ListId::MinimapMarkers, Category::Maps, "CustomRenderer.cpp") },
    // The lines' and markers' "Color" (one shared `CustomRenderer::color`):
    // a marker's colour when its own has no alpha.
    setting(EdenPref::MinimapMarkerColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapMarkerColour, Control::Colour, gwtb("CustomRenderer.cpp")),
    // The markers file's polygons (`DrawPolygonSettings`).
    Setting { group: MAP_MODS, ..list(ListId::MinimapPolygons, Category::Maps, "CustomRenderer.cpp") },
    setting(EdenPref::MissionMapPings, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapPings, sub(EdenPref::MissionMapMinimap), gwtb("MissionMapWidget.cpp")),
    // The minimap's symbols on the mission map and
    // their settings (GWToolbox's Minimap / SymbolsRenderer).
    setting(EdenPref::MissionMapSymbols, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapSymbols, sub(EdenPref::MissionMapMinimap), gwtb("MissionMapWidget.cpp")),
    setting(EdenPref::MinimapAllQuests, Category::Maps, MAP_MODS, EdenText::OptionsMinimapAllQuests, CHECK, gwtb("Minimap.cpp")),
    setting(EdenPref::MinimapNorthColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapNorthColour, Control::Colour, gwtb("SymbolsRenderer.cpp")),
    setting(EdenPref::MinimapSymbolModifier, Category::Maps, MAP_MODS, EdenText::OptionsMinimapSymbolModifier, Control::Colour, gwtb("SymbolsRenderer.cpp")),
    // The symbols on the compass (OURS) and GWToolbox's
    // "Hide GW compass quest marker" (`Minimap.cpp` 1046).
    setting(EdenPref::MinimapCompassSymbols, Category::Maps, MAP_MODS, EdenText::OptionsMinimapCompassSymbols, CHECK, gwtb("Minimap.cpp")),
    setting(EdenPref::MinimapHideQuestMarker, Category::Maps, MAP_MODS, EdenText::OptionsMinimapHideQuestMarker, CHECK, gwtb("Minimap.cpp")),
    // `Minimap.cpp` 1045 and 1052.
    setting(EdenPref::MinimapHideCompassAgents, Category::Maps, MAP_MODS, EdenText::OptionsMinimapHideCompassAgents, CHECK, gwtb("Minimap.cpp")),
    // The Agent Appearance rules on the compass.
    setting(EdenPref::MinimapAgentAppearance, Category::Maps, MAP_MODS, EdenText::OptionsMinimapAgentAppearance, CHECK, gwtb("AgentAppearanceWindow.cpp")),
    setting(EdenPref::MinimapHideCompassDrawings, Category::Maps, MAP_MODS, EdenText::OptionsMinimapHideCompassDrawings, CHECK, gwtb("Minimap.cpp")),
    // `PingsLinesRenderer.cpp` 54-55.
    setting(EdenPref::MinimapDrawingsColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapDrawingsColour, Control::Colour, gwtb("PingsLinesRenderer.cpp")),
    setting(EdenPref::MinimapPingsColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapPingsColour, Control::Colour, gwtb("PingsLinesRenderer.cpp")),
    // The special circles' colours (drawn with
    // the mission map's range rings).
    setting(EdenPref::MinimapHosColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapHosColour, Control::Colour, gwtb("RangeRenderer.cpp")),
    setting(EdenPref::MinimapChainAggroColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapChainAggroColour, Control::Colour, gwtb("RangeRenderer.cpp")),
    setting(EdenPref::MinimapResAggroColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapResAggroColour, Control::Colour, gwtb("RangeRenderer.cpp")),
    // `RangeRenderer.cpp` 206; the compass's (OURS).
    setting(EdenPref::MinimapShadowStepColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapShadowStepColour, Control::Colour, gwtb("RangeRenderer.cpp")),
    setting(EdenPref::CompassRanges, Category::Maps, MAP_MODS, EdenText::OptionsCompassRanges, CHECK, gwtb("Minimap.cpp")),
    // The mission map's "Effects" (`MissionMapWidget.cpp`
    // 733), the compass's (OURS) and the two side colours (`AoeEffects.cpp`
    // `DrawColorSettings`).
    setting(EdenPref::MissionMapEffects, Category::Maps, MAP_MODS, EdenText::OptionsMissionMapEffects, CHECK, gwtb("MissionMapWidget.cpp")),
    setting(EdenPref::CompassAoe, Category::Maps, MAP_MODS, EdenText::OptionsCompassAoe, CHECK, gwtb("Minimap.cpp")),
    setting(EdenPref::AoeEnemyColour, Category::Maps, MAP_MODS, EdenText::OptionsAoeEnemyColour, Control::Colour, gwtb("AoeEffects.cpp")),
    setting(EdenPref::AoeAllyColour, Category::Maps, MAP_MODS, EdenText::OptionsAoeAllyColour, Control::Colour, gwtb("AoeEffects.cpp")),
    // OURS: the pathing map's look on every surface.
    setting(EdenPref::PathingMapGradient, Category::Maps, MAP_MODS, EdenText::OptionsPathingMapGradient, CHECK, Origin::Eden),
    setting(EdenPref::PathingMapContours, Category::Maps, MAP_MODS, EdenText::OptionsPathingMapContours, sub(EdenPref::PathingMapGradient), Origin::Eden),
    setting(EdenPref::PathingMapDimBlocked, Category::Maps, MAP_MODS, EdenText::OptionsPathingMapDimBlocked, CHECK, Origin::Eden),
    // GWToolbox's minimap hue rows "Map" and "Shadow" (`Minimap.cpp :1124-1125`).
    setting(EdenPref::PathingMapFillColour, Category::Maps, MAP_MODS, EdenText::OptionsPathingMapFillColour, Control::Colour, gwtb("Minimap.cpp")),
    setting(EdenPref::PathingMapShadowColour, Category::Maps, MAP_MODS, EdenText::OptionsPathingMapShadowColour, Control::Colour, gwtb("Minimap.cpp")),
    setting(EdenPref::PathingMapOutlineColour, Category::Maps, MAP_MODS, EdenText::OptionsPathingMapOutlineColour, Control::Colour, Origin::Eden),
    setting(
        EdenPref::PathingMapContourStep,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsPathingMapContourStep,
        slider(
            eden_client::options::PATHING_CONTOUR_STEP.1,
            eden_client::options::PATHING_CONTOUR_STEP.2,
        ),
        Origin::Eden,
    ),
    // The quest path's colour (the quest module's "Quest path color" hue
    // wheel, `quest_path_color`; it was `SymbolsRenderer`'s line colour),
    // the terrain line's distance and fog (`GameWorldRenderer.cpp` 589 / 593)
    // and occlusion (`:623`), under "Terrain".
    setting(EdenPref::QuestLineColour, Category::Maps, MAP_MODS, EdenText::OptionsQuestLineColour, Control::Colour, gwtb(QUEST_FILE)),
    setting(
        EdenPref::QuestLineDistance,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsQuestLineDistance,
        slider(
            eden_client::quest_path::drape::RENDER_DISTANCE_RANGE.0,
            eden_client::quest_path::drape::RENDER_DISTANCE_RANGE.1,
        ),
        gwtb("GameWorldRenderer.cpp"),
    ),
    setting(EdenPref::QuestLineFog, Category::Maps, MAP_MODS, EdenText::OptionsQuestLineFog, slider(0, 100), gwtb("GameWorldRenderer.cpp")),
    setting(EdenPref::QuestLineOcclude, Category::Maps, MAP_MODS, EdenText::OptionsQuestLineOcclude, sub(EdenPref::QuestPathTerrain), gwtb("GameWorldRenderer.cpp")),
    // `/title`'s fallback (`ChatCommands.cpp` 1833-1850); no row
    // yet (GWToolbox's list names every title).
    setting(EdenPref::TitleCommandDefault, Category::Chat, CHAT_LOG, EdenText::OptionsTitleCommandDefault, Control::NoRow, gwtb("ChatCommands.cpp")),
    // `z_lift` (`GameWorldRenderer.cpp` 595).
    setting(
        EdenPref::QuestLineLift,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsQuestLineLift,
        slider(
            eden_client::quest_path::drape::Z_LIFT_RANGE.0,
            eden_client::quest_path::drape::Z_LIFT_RANGE.1,
        ),
        gwtb("GameWorldRenderer.cpp"),
    ),
    // "Interpolation granularity" `lerp_steps_per_line`
    // (`GameWorldRenderer.cpp` 521).
    setting(
        EdenPref::QuestLineLerp,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsQuestLineLerp,
        slider(
            eden_client::quest_path::drape::LERP_STEPS_RANGE.0,
            eden_client::quest_path::drape::LERP_STEPS_RANGE.1,
        ),
        gwtb("GameWorldRenderer.cpp"),
    ),
    // `BountyKillTrackerWidget` (a widget, hidden) and its
    // "Text size" `DragFloat` (16..48); its three
    // `DrawSettingHueWheel` rows (`DrawSettingsInternal` 374-376).
    qol(EdenPref::BountyKillTracker, Category::Combat, T::OptionsBountyKillTracker, CHECK, BOUNTY_KILLS),
    qol(EdenPref::BountyKillTextSize, Category::Combat, T::OptionsTextSize, slider(eden_client::options::BOUNTY_TEXT_PX[1], eden_client::options::BOUNTY_TEXT_PX[2]), BOUNTY_KILLS),
    colour(EdenPref::BountyKillColourText, Category::Combat, T::OptionsBountyKillColourText, BOUNTY_KILLS),
    colour(EdenPref::BountyKillColourShadow, Category::Combat, T::OptionsBountyKillColourShadow, BOUNTY_KILLS),
    colour(EdenPref::BountyKillColourBackground, Category::Combat, T::OptionsBountyKillColourBackground, BOUNTY_KILLS),
    // The Clock widget's text size; its place has no row (it
    // is where the widget was left).
    qol(EdenPref::ClockWidgetTextSize, Category::Interface, T::OptionsClockTextSize, slider(eden_client::options::CLOCK_TEXT_PX.0, eden_client::options::CLOCK_TEXT_PX.1), CLOCK),
    qol(EdenPref::ClockWidgetX, Category::Interface, T::OptionsClockWidget, Control::NoRow, CLOCK),
    qol(EdenPref::ClockWidgetY, Category::Interface, T::OptionsClockWidget, Control::NoRow, CLOCK),
    qol(EdenPref::ClockWidgetW, Category::Interface, T::OptionsClockWidget, Control::NoRow, CLOCK),
    qol(EdenPref::ClockWidgetH, Category::Interface, T::OptionsClockWidget, Control::NoRow, CLOCK),
    // OURS, the world's render scale (SSAA).
    Setting {
        keywords: &["render scale", "resolution", "ssaa", "supersampling"],
        ..setting(
            EdenPref::RenderScale,
            Category::Graphics,
            GRAPHICS,
            T::OptionsRenderScale,
            Control::Drop {
                name: "EdenRenderScale",
                items: RENDER_SCALE_ITEMS,
            },
            Origin::Eden,
        )
    },
    // GWToolbox's per-window settings, a group per window.
    // `TravelWindow.cpp` 1063–1067 (the collapse row follows).
    window_check(EdenPref::TravelCloseOnTravel, Category::Interface, TRAVEL, T::OptionsTravelCloseOnTravel, "TravelWindow.cpp"),
    // `TravelWindow.cpp` 1046.
    window_check(EdenPref::TravelCollapseOnTravel, Category::Interface, TRAVEL, T::OptionsTravelCollapseOnTravel, "TravelWindow.cpp"),
    window_check(EdenPref::TravelSearchEnglish, Category::Interface, TRAVEL, T::OptionsTravelSearchEnglish, "TravelWindow.cpp"),
    window_check(EdenPref::TravelZaishenButtons, Category::Interface, TRAVEL, T::OptionsTravelZaishenButtons, "TravelWindow.cpp"),
    // `BuildsWindow.cpp` 757–771 (auto load / send pcons: not built).
    window_check(EdenPref::BuildsHideExplorable, Category::Interface, BUILDS, T::OptionsBuildsHideExplorable, "BuildsWindow.cpp"),
    window_check(EdenPref::BuildsOneTeam, Category::Interface, BUILDS, T::OptionsBuildsOneTeam, "BuildsWindow.cpp"),
    window_check(EdenPref::BuildsOrderByName, Category::Interface, BUILDS, T::OptionsBuildsOrderByName, "BuildsWindow.cpp"),
    // `BuildsWindow.cpp` 759.
    window_check(EdenPref::BuildsAutoLoadPcons, Category::Interface, BUILDS, T::OptionsBuildsAutoLoadPcons, "BuildsWindow.cpp"),
    // The Preferred Skill Orders' "Build code"
    // list (`BuildsWindow.cpp` 327-390), with the Builds window's rows.
    Setting { group: BUILDS, ..list(ListId::PreferredSkillOrders, Category::Interface, "BuildsWindow.cpp") },
    // `BuildsWindow.cpp` 760.
    window_check(EdenPref::BuildsSendPcons, Category::Interface, BUILDS, T::OptionsBuildsSendPcons, "BuildsWindow.cpp"),
    // `HeroBuildsWindow.cpp` 296 (the window's own box) and its settings.
    window_check(EdenPref::HeroBuildsHideExplorable, Category::Interface, HERO_BUILDS, T::OptionsHeroBuildsHideExplorable, "HeroBuildsWindow.cpp"),
    window_check(EdenPref::HeroBuildsOneTeam, Category::Interface, HERO_BUILDS, T::OptionsBuildsOneTeam, "HeroBuildsWindow.cpp"),
    window_check(EdenPref::HeroBuildsFilterProfession, Category::Interface, HERO_BUILDS, T::OptionsHeroBuildsFilterProfession, "HeroBuildsWindow.cpp"),
    // `HeroBuildsWindow.cpp` 654.
    window_check(EdenPref::HeroBuildsSortProfession, Category::Interface, HERO_BUILDS, T::OptionsHeroBuildsSortProfession, "HeroBuildsWindow.cpp"),
    // `TradeWindow.cpp` 667–684: the alert filter and its list.
    window_check(EdenPref::TradeFilterAlerts, Category::Chat, TRADE, T::OptionsTradeFilterAlerts, "TradeWindow.cpp"),
    Setting { group: TRADE, ..list(ListId::TradeAlerts, Category::Chat, "TradeWindow.cpp") },
    window_check(EdenPref::TradeFilterLocal, Category::Chat, TRADE, T::OptionsTradeFilterLocal, "TradeWindow.cpp"),
    // `ItemDrops.cpp` 711–827, under the drop
    // filter's boxes (Items).
    // `ItemDrops.cpp` 698–702, the button
    // between the boxes and the lists.
    Setting {
        target: Target::Action(Action::SpawnBlockedDrops),
        category: Category::Items,
        group: QOL,
        label: T::OptionsSpawnBlockedDrops,
        description: None,
        keywords: &["drop", "blocked", "spawn", "hidden"],
        control: Control::Button,
        origin: gwtb(ITEM_DROPS),
    },
    list(ListId::DropsKeepYours, Category::Items, ITEM_DROPS),
    list(ListId::DropsKeepParty, Category::Items, ITEM_DROPS),
    list(ListId::DropsHideYours, Category::Items, ITEM_DROPS),
    list(ListId::DropsHideParty, Category::Items, ITEM_DROPS),
    // GWToolbox's Agent Appearance window.
    qol(EdenPref::AgentAppearanceWindow, Category::Interface, T::OptionsAgentAppearanceWindow, CHECK, "AgentAppearanceWindow.cpp"),
    // OURS: the health bars over characters.
    setting(
        EdenPref::HealthBarWidth,
        Category::Interface,
        QOL,
        T::OptionsHealthBarWidth,
        slider(
            eden_client::char_bar::SIZE_PERCENT_ROW[1],
            eden_client::char_bar::SIZE_PERCENT_ROW[2],
        ),
        Origin::Eden,
    ),
    setting(
        EdenPref::HealthBarHeight,
        Category::Interface,
        QOL,
        T::OptionsHealthBarHeight,
        slider(
            eden_client::char_bar::SIZE_PERCENT_ROW[1],
            eden_client::char_bar::SIZE_PERCENT_ROW[2],
        ),
        Origin::Eden,
    ),
    // The Hotkeys window's two header switches.
    qol(EdenPref::HotkeysActiveInHeader, Category::Interface, T::OptionsHotkeysActiveInHeader, CHECK, "HotkeysWindow.cpp"),
    qol(EdenPref::HotkeysRunInHeader, Category::Interface, T::OptionsHotkeysRunInHeader, CHECK, "HotkeysWindow.cpp"),
    // The defaults block; its controls are in the
    // Agent Appearance window (`game/agent_appearance_window.rs`), no Options row.
    qol(EdenPref::AppearanceDefaultSize, Category::Interface, T::AppearanceDefaultSize, Control::NoRow, "AgentAppearanceWindow.cpp"),
    qol(EdenPref::AppearanceDefaultShape, Category::Interface, T::AppearanceDefaultShape, Control::NoRow, "AgentAppearanceWindow.cpp"),
    qol(EdenPref::AppearanceDefaultColour, Category::Interface, T::AppearanceDefaultColour, Control::NoRow, "AgentAppearanceWindow.cpp"),
    qol(EdenPref::AppearanceAgentBorder, Category::Interface, T::AppearanceAgentBorder, Control::NoRow, "AgentAppearanceWindow.cpp"),
    qol(EdenPref::AppearanceTargetBorder, Category::Interface, T::AppearanceTargetBorder, Control::NoRow, "AgentAppearanceWindow.cpp"),
    qol(EdenPref::AppearanceAgentModifier, Category::Interface, T::AppearanceAgentModifier, Control::NoRow, "AgentAppearanceWindow.cpp"),
    qol(EdenPref::AppearanceDamagedModifier, Category::Interface, T::AppearanceDamagedModifier, Control::NoRow, "AgentAppearanceWindow.cpp"),
    qol(EdenPref::AppearanceCircleFilled, Category::Interface, T::AppearanceCircleFilled, Control::NoRow, "AgentAppearanceWindow.cpp"),
    qol(EdenPref::AppearanceCircleLine, Category::Interface, T::AppearanceCircleLine, Control::NoRow, "AgentAppearanceWindow.cpp"),
    // "Enforce this profile". In
    // the window only, as GWToolbox draws it (its settings show no box).
    qol(EdenPref::PlaystyleEnforce, Category::Interface, T::OptionsPlaystyleEnforce, Control::NoRow, "PlaystyleRestrictionsWindow.cpp"),
    // `CameraUnlockModule.cpp` 294 and 301.
    qol(EdenPref::FreeCamSmoothing, Category::Interface, T::OptionsFreeCamSmoothing, CHECK, CAMERA_UNLOCK),
    qol(
        EdenPref::CameraRotationMultiplier,
        Category::Interface,
        T::OptionsCameraRotationMultiplier,
        slider(
            eden_client::walk::camera::ROTATION_MULTIPLIER_RANGE.0,
            eden_client::walk::camera::ROTATION_MULTIPLIER_RANGE.1,
        ),
        CAMERA_UNLOCK,
    ),
    // `CameraUnlockModule.cpp` 295 and 297.
    qol(
        EdenPref::FreeCamSpeed,
        Category::Interface,
        T::OptionsFreeCamSpeed,
        slider(
            eden_client::walk::camera::FREE_CAM_SPEED_RANGE.0,
            eden_client::walk::camera::FREE_CAM_SPEED_RANGE.1,
        ),
        CAMERA_UNLOCK,
    ),
    qol(
        EdenPref::CameraMaxDistance,
        Category::Interface,
        T::OptionsCameraMaxDistance,
        slider(
            eden_client::walk::camera::MAX_DISTANCE_RANGE.0,
            eden_client::walk::camera::MAX_DISTANCE_RANGE.1,
        ),
        CAMERA_UNLOCK,
    ),
    // `GameSettings.cpp` 1905, beside Eden's camera smoothing row.
    setting(EdenPref::CameraNoSmoothingPad, Category::Interface, CAMERA, EdenText::OptionsCameraNoSmoothingPad, CHECK, gwtb("GameSettings.cpp")),
    // GWToolbox's Faction Leaderboard window.
    qol(EdenPref::FactionLeaderboardWindow, Category::Interface, T::OptionsFactionLeaderboardWindow, CHECK, "FactionLeaderboardWindow.cpp"),
    // `SkillRangeRingsModule.cpp` 291-301, under
    // its own heading (the module's name), off as GWToolbox's module.
    setting(EdenPref::SkillRingsEnabled, Category::Graphics, SKILL_RINGS, T::OptionsSkillRingsEnabled, CHECK, gwtb(SKILL_RINGS_FILE)),
    setting(EdenPref::SkillRingsAtTarget, Category::Graphics, SKILL_RINGS, T::OptionsSkillRingsAtTarget, sub(EdenPref::SkillRingsEnabled), gwtb(SKILL_RINGS_FILE)),
    setting(
        EdenPref::SkillRingsDistance,
        Category::Graphics,
        SKILL_RINGS,
        T::OptionsSkillRingsDistance,
        slider(
            eden_client::skill_rings::DISTANCE_RANGE.0,
            eden_client::skill_rings::DISTANCE_RANGE.1,
        ),
        gwtb(SKILL_RINGS_FILE),
    ),
    setting(
        EdenPref::SkillRingsThickness,
        Category::Graphics,
        SKILL_RINGS,
        T::OptionsSkillRingsThickness,
        slider(
            eden_client::skill_rings::THICKNESS_RANGE.0,
            eden_client::skill_rings::THICKNESS_RANGE.1,
        ),
        gwtb(SKILL_RINGS_FILE),
    ),
    setting(EdenPref::SkillRingsOpacity, Category::Graphics, SKILL_RINGS, T::OptionsSkillRingsOpacity, slider(0, 100), gwtb(SKILL_RINGS_FILE)),
    setting(
        EdenPref::SkillRingsLift,
        Category::Graphics,
        SKILL_RINGS,
        T::OptionsSkillRingsLift,
        slider(
            eden_client::skill_rings::LIFT_RANGE.0,
            eden_client::skill_rings::LIFT_RANGE.1,
        ),
        gwtb(SKILL_RINGS_FILE),
    ),
    setting(EdenPref::SkillRingsAoeColour, Category::Graphics, SKILL_RINGS, T::OptionsSkillRingsAoeColour, Control::Colour, gwtb(SKILL_RINGS_FILE)),
    setting(EdenPref::SkillRingsEarshotColour, Category::Graphics, SKILL_RINGS, T::OptionsSkillRingsEarshotColour, Control::Colour, gwtb(SKILL_RINGS_FILE)),
    setting(EdenPref::SkillRingsEffectColour, Category::Graphics, SKILL_RINGS, T::OptionsSkillRingsEffectColour, Control::Colour, gwtb(SKILL_RINGS_FILE)),
    // `DangerRingsModule.cpp` 236-242, under its own
    // heading (the module's name), off as GWToolbox's module; its colours
    // are the AoE effects' (Maps).
    setting(EdenPref::DangerRingsEnabled, Category::Graphics, DANGER_RINGS, T::OptionsDangerRingsEnabled, CHECK, gwtb(DANGER_RINGS_FILE)),
    setting(
        EdenPref::DangerRingsDistance,
        Category::Graphics,
        DANGER_RINGS,
        T::OptionsDangerRingsDistance,
        slider(
            eden_client::danger_rings::DISTANCE_RANGE.0,
            eden_client::danger_rings::DISTANCE_RANGE.1,
        ),
        gwtb(DANGER_RINGS_FILE),
    ),
    setting(
        EdenPref::DangerRingsThickness,
        Category::Graphics,
        DANGER_RINGS,
        T::OptionsDangerRingsThickness,
        slider(
            eden_client::danger_rings::THICKNESS_RANGE.0,
            eden_client::danger_rings::THICKNESS_RANGE.1,
        ),
        gwtb(DANGER_RINGS_FILE),
    ),
    setting(EdenPref::DangerRingsRimOpacity, Category::Graphics, DANGER_RINGS, T::OptionsDangerRingsRimOpacity, slider(0, 100), gwtb(DANGER_RINGS_FILE)),
    setting(EdenPref::DangerRingsFillOpacity, Category::Graphics, DANGER_RINGS, T::OptionsDangerRingsFillOpacity, slider(0, 100), gwtb(DANGER_RINGS_FILE)),
    setting(
        EdenPref::DangerRingsLift,
        Category::Graphics,
        DANGER_RINGS,
        T::OptionsDangerRingsLift,
        slider(
            eden_client::danger_rings::LIFT_RANGE.0,
            eden_client::danger_rings::LIFT_RANGE.1,
        ),
        gwtb(DANGER_RINGS_FILE),
    ),
    setting(
        EdenPref::DangerRingsPulse,
        Category::Graphics,
        DANGER_RINGS,
        T::OptionsDangerRingsPulse,
        slider(
            eden_client::danger_rings::PULSE_RANGE.0,
            eden_client::danger_rings::PULSE_RANGE.1,
        ),
        gwtb(DANGER_RINGS_FILE),
    ),
    // `LootBeaconsModule.cpp` `DrawSettingsInternal`
    // 658-732 under its own heading (the module's name), off as GWToolbox's
    // module: the two gold-value tiers (on, threshold, colour each), the
    // name rules' table, then by rarity in its order (gold, green, purple,
    // blue, white), the reserved switch and the beam height.
    setting(EdenPref::LootBeaconsEnabled, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsEnabled, CHECK, gwtb(LOOT_BEACONS_FILE)),
    setting(EdenPref::LootBeaconsValueLow, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsValueLow, CHECK, gwtb(LOOT_BEACONS_FILE)),
    setting(
        EdenPref::LootBeaconsValueLowThreshold,
        Category::Graphics,
        LOOT_BEACONS,
        T::OptionsLootBeaconsValueLowThreshold,
        slider(
            eden_client::loot_beacons::VALUE_THRESHOLD_RANGE.0,
            eden_client::loot_beacons::VALUE_THRESHOLD_RANGE.1,
        ),
        gwtb(LOOT_BEACONS_FILE),
    ),
    setting(EdenPref::LootBeaconsValueLowColour, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsValueLowColour, Control::Colour, gwtb(LOOT_BEACONS_FILE)),
    setting(EdenPref::LootBeaconsValueHigh, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsValueHigh, CHECK, gwtb(LOOT_BEACONS_FILE)),
    setting(
        EdenPref::LootBeaconsValueHighThreshold,
        Category::Graphics,
        LOOT_BEACONS,
        T::OptionsLootBeaconsValueHighThreshold,
        slider(
            eden_client::loot_beacons::VALUE_THRESHOLD_RANGE.0,
            eden_client::loot_beacons::VALUE_THRESHOLD_RANGE.1,
        ),
        gwtb(LOOT_BEACONS_FILE),
    ),
    setting(EdenPref::LootBeaconsValueHighColour, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsValueHighColour, Control::Colour, gwtb(LOOT_BEACONS_FILE)),
    Setting { group: LOOT_BEACONS, ..list(ListId::LootBeacons, Category::Graphics, LOOT_BEACONS_FILE) },
    setting(EdenPref::LootBeaconsGold, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsGold, CHECK, gwtb(LOOT_BEACONS_FILE)),
    setting(EdenPref::LootBeaconsGreen, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsGreen, CHECK, gwtb(LOOT_BEACONS_FILE)),
    setting(EdenPref::LootBeaconsPurple, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsPurple, CHECK, gwtb(LOOT_BEACONS_FILE)),
    setting(EdenPref::LootBeaconsBlue, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsBlue, CHECK, gwtb(LOOT_BEACONS_FILE)),
    setting(EdenPref::LootBeaconsWhite, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsWhite, CHECK, gwtb(LOOT_BEACONS_FILE)),
    setting(EdenPref::LootBeaconsReserved, Category::Graphics, LOOT_BEACONS, T::OptionsLootBeaconsReserved, CHECK, gwtb(LOOT_BEACONS_FILE)),
    setting(
        EdenPref::LootBeaconsBeamHeight,
        Category::Graphics,
        LOOT_BEACONS,
        T::OptionsLootBeaconsBeamHeight,
        slider(
            eden_client::loot_beacons::BEAM_HEIGHT_RANGE.0,
            eden_client::loot_beacons::BEAM_HEIGHT_RANGE.1,
        ),
        gwtb(LOOT_BEACONS_FILE),
    ),
    // `InventoryManager.cpp` 1999, 2001, 2012.
    qol(EdenPref::SalvageRareMats, Category::Items, T::OptionsSalvageRareMats, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::SalvageNicholasItems, Category::Items, T::OptionsSalvageNicholasItems, CHECK, INVENTORY_MANAGER),
    qol(EdenPref::IdentifyGreens, Category::Items, T::OptionsIdentifyGreens, CHECK, INVENTORY_MANAGER),
    // `ChatSettings.cpp` 518, "Chat window font
    // size" (the first row of GWToolbox's Chat Settings).
    qol(EdenPref::ChatFontSize, Category::Chat, T::OptionsChatFontSize, Control::Drop { name: "EdenChatFontSize", items: CHAT_FONT_SIZES }, CHAT_SETTINGS),
    // `ChatSettings.cpp` 599, after "Open web links".
    qol(EdenPref::ChatAutoUrl, Category::Chat, T::OptionsChatAutoUrl, CHECK, CHAT_SETTINGS),
    // the per-bond boxes under the widget's switch.
    qol(EdenPref::BondsEnabled, Category::Combat, T::OptionsBondsEnabled, Control::Bonds, BONDS),
    // Each toolbox window's layout rows
    // (`ToolboxUIElement.cpp` 463-498), in its own group.
    window_layout(0),
    window_layout(1),
    window_layout(2),
    window_layout(3),
    window_layout(4),
    window_layout(5),
    window_layout(6),
    window_layout(7),
    window_layout(8),
    window_layout(9),
    // Slot 10 (Damage) retired: a snapped widget.
    window_layout(11),
    window_layout(12),
    window_layout(13),
    window_layout(14),
    window_layout(15),
    window_layout(16),
    window_layout(17),
    window_layout(18),
    window_layout(19),
    window_layout(20),
    window_layout(21),
    window_layout(22),
    window_layout(23),
    window_layout(24),
    window_layout(25),
    // Slots 27-36 (26 is the Observer Parties', below; 37-38 take no
    // layout rows: `toolbox::WINDOWS`).
    window_layout(27),
    window_layout(28),
    window_layout(29),
    window_layout(30),
    window_layout(31),
    window_layout(32),
    window_layout(33),
    window_layout(34),
    window_layout(35),
    window_layout(36),
    // Day and Night's; 39 and 40, the playbooks', take none.
    window_layout(41),
    // `PingsLinesRenderer.cpp` 57-64.
    setting(EdenPref::MinimapShadowStepMarkColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapShadowStepMarkColour, Control::Colour, gwtb("PingsLinesRenderer.cpp")),
    setting(EdenPref::MinimapShadowStepLineColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapShadowStepLineColour, Control::Colour, gwtb("PingsLinesRenderer.cpp")),
    setting(EdenPref::MinimapShadowStepLineMaxColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapShadowStepLineMaxColour, Control::Colour, gwtb("PingsLinesRenderer.cpp")),
    setting(
        EdenPref::MinimapMaxRangeBegin,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsMinimapMaxRangeBegin,
        slider(0, eden_client::maps::compass::shadow_step::INTERP_MAX),
        gwtb("PingsLinesRenderer.cpp"),
    ),
    setting(
        EdenPref::MinimapMaxRangeEnd,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsMinimapMaxRangeEnd,
        slider(0, eden_client::maps::compass::shadow_step::INTERP_MAX),
        gwtb("PingsLinesRenderer.cpp"),
    ),
    // `PartyDamage.cpp` 895-900.
    qol(EdenPref::DamageOverlayParty, Category::Combat, T::OptionsDamageOverlayParty, sub(EdenPref::DamageWindow), "PartyDamage.cpp"),
    qol(EdenPref::DamageOffset, Category::Combat, T::OptionsDamageOffset, slider(0, eden_client::party_damage::OFFSET_MAX), "PartyDamage.cpp"),
    // `PartyDamage.cpp` 891.
    qol(EdenPref::DamageShowConditionDps, Category::Combat, T::OptionsDamageShowConditionDps, sub(EdenPref::DamageWindow), "PartyDamage.cpp"),
    // `CustomRenderer.cpp` 704-710 (the hero
    // flag circles), `Minimap.cpp` 1119 (Terrain "Background") and 1126
    // (Hero flagging "Background").
    setting(EdenPref::MinimapHeroFlagColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapHeroFlagColour, Control::Colour, gwtb("CustomRenderer.cpp")),
    setting(
        EdenPref::MinimapHeroFlagThickness,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsMinimapHeroFlagThickness,
        slider(
            eden_client::maps::compass::flags::CIRCLE_THICKNESS[1],
            eden_client::maps::compass::flags::CIRCLE_THICKNESS[2],
        ),
        gwtb("CustomRenderer.cpp"),
    ),
    setting(EdenPref::MinimapHeroControlsBackground, Category::Maps, MAP_MODS, EdenText::OptionsMinimapHeroControlsBackground, Control::Colour, gwtb("Minimap.cpp")),
    setting(EdenPref::MinimapBackgroundColour, Category::Maps, MAP_MODS, EdenText::OptionsMinimapBackgroundColour, Control::Colour, gwtb("Minimap.cpp")),
    // `Minimap.cpp` 1131 and 1170.
    setting(EdenPref::MinimapShowHiddenNpcs, Category::Maps, MAP_MODS, EdenText::OptionsMinimapShowHiddenNpcs, CHECK, gwtb("Minimap.cpp")),
    setting(EdenPref::MinimapReducePingSpam, Category::Maps, MAP_MODS, EdenText::OptionsMinimapReducePingSpam, CHECK, gwtb("Minimap.cpp")),
    // `Minimap.cpp` 1151-1164.
    setting(
        EdenPref::MinimapDrawKey,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsMinimapDrawKey,
        Control::Drop {
            name: "EdenMinimapDrawKey",
            items: MINIMAP_CLICK_KEYS,
        },
        gwtb("Minimap.cpp"),
    ),
    setting(
        EdenPref::MinimapTargetKey,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsMinimapTargetKey,
        Control::Drop {
            name: "EdenMinimapTargetKey",
            items: MINIMAP_CLICK_KEYS,
        },
        gwtb("Minimap.cpp"),
    ),
    setting(
        EdenPref::MinimapMoveToKey,
        Category::Maps,
        MAP_MODS,
        EdenText::OptionsMinimapMoveToKey,
        Control::Drop {
            name: "EdenMinimapMoveToKey",
            items: MINIMAP_CLICK_KEYS,
        },
        gwtb("Minimap.cpp"),
    ),
    setting(EdenPref::MinimapTargetGadgets, Category::Maps, MAP_MODS, EdenText::OptionsMinimapTargetGadgets, CHECK, gwtb("Minimap.cpp")),
    // GWToolbox's rows Eden held at their
    // defaults (`ObserverModule.cpp` 1445, `QuestModule.cpp` 790,
    // `BondsWidget.cpp` 477, `EffectsMonitorWidget.cpp` 392-394,
    // `FavorTracker.cpp` 254, `InventoryOverlayWidget.cpp` 95-97,
    // `TimerWidget.cpp` 527, `PartySearchWindow.cpp` 710).
    qol(EdenPref::ObserverTrimHench, Category::Interface, EdenText::OptionsObserverTrimHench, CHECK, "ObserverModule.cpp"),
    // The Observer Export window's own combos (no Options row, as GWToolbox's).
    qol(EdenPref::ObserverMatchType, Category::Interface, EdenText::QolObserverExportMatchType, Control::NoRow, "ObserverExportWindow.cpp"),
    qol(EdenPref::ObserverMatRound, Category::Interface, EdenText::QolObserverExportMatRound, Control::NoRow, "ObserverExportWindow.cpp"),
    qol(EdenPref::ObserverMatchDate, Category::Interface, EdenText::QolObserverExportMatchDate, Control::NoRow, "ObserverExportWindow.cpp"),
    setting(EdenPref::QuestPathAllQuests, Category::Maps, QUESTS, EdenText::OptionsQuestPathAllQuests, CHECK, gwtb(QUEST_FILE)),
    qol(EdenPref::BondsOverlayParty, Category::Combat, EdenText::OptionsBondsOverlayParty, CHECK, BONDS),
    qol(EdenPref::BondsWeaponSpells, Category::Combat, EdenText::OptionsBondsWeaponSpells, CHECK, BONDS),
    // `PlaybookWidget::DrawSettingsInternal`, the Playbooks window.
    qol(EdenPref::PlaybookWidget, Category::Interface, EdenText::OptionsPlaybookWidget, CHECK, PLAYBOOK_FILE),
    qol(EdenPref::PlaybookShowEmpty, Category::Interface, EdenText::OptionsPlaybookShowEmpty, sub(EdenPref::PlaybookWidget), PLAYBOOK_FILE),
    qol(
        EdenPref::PlaybookTextSize,
        Category::Interface,
        EdenText::OptionsPlaybookTextSize,
        slider(
            eden_client::options::BOUNTY_TEXT_PX[1],
            eden_client::options::BOUNTY_TEXT_PX[2],
        ),
        PLAYBOOK_FILE,
    ),
    colour(EdenPref::PlaybookTextColour, Category::Interface, EdenText::OptionsPlaybookTextColour, PLAYBOOK_FILE),
    qol(EdenPref::PlaybookShowDistance, Category::Interface, EdenText::OptionsPlaybookShowDistance, sub(EdenPref::PlaybookWidget), PLAYBOOK_FILE),
    qol(EdenPref::PlaybookShowButton, Category::Interface, EdenText::OptionsPlaybookShowButton, sub(EdenPref::PlaybookWidget), PLAYBOOK_FILE),
    qol(EdenPref::PlaybooksWindow, Category::Interface, EdenText::OptionsPlaybooksWindow, CHECK, PLAYBOOKS_FILE),
    // `PlaybooksWindow::DrawSettingsInternal`: "Draw playbooks on:".
    qol(EdenPref::PlaybookDrawMinimap, Category::Interface, EdenText::OptionsPlaybookDrawMinimap, CHECK, PLAYBOOKS_FILE),
    qol(EdenPref::PlaybookDrawMissionMap, Category::Interface, EdenText::OptionsPlaybookDrawMissionMap, CHECK, PLAYBOOKS_FILE),
    qol(EdenPref::PlaybookDrawWorldMap, Category::Interface, EdenText::OptionsPlaybookDrawWorldMap, CHECK, PLAYBOOKS_FILE),
    qol(EdenPref::PlaybookDrawWorld, Category::Interface, EdenText::OptionsPlaybookDrawWorld, CHECK, PLAYBOOKS_FILE),
    colour(EdenPref::EffectsColourText, Category::Combat, EdenText::OptionsEffectsColourText, EFFECTS_FILE),
    colour(EdenPref::EffectsColourShadow, Category::Combat, EdenText::OptionsEffectsColourShadow, EFFECTS_FILE),
    colour(EdenPref::EffectsColourBackground, Category::Combat, EdenText::OptionsEffectsColourBackground, EFFECTS_FILE),
    text_size(EdenPref::FavorTextSize, Category::Interface, EdenText::OptionsFavorTextSize, FAVOR_FILE),
    setting(EdenPref::ItemOverlayOutpost, Category::Items, INVENTORY, EdenText::OptionsItemOverlayOutpost, CHECK, gwtb(INVENTORY_OVERLAY)),
    setting(EdenPref::ItemOverlayExplorable, Category::Items, INVENTORY, EdenText::OptionsItemOverlayExplorable, CHECK, gwtb(INVENTORY_OVERLAY)),
    qol(EdenPref::TimerSpiritEoe, Category::Interface, EdenText::OptionsTimerSpiritEoe, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritQz, Category::Interface, EdenText::OptionsTimerSpiritQz, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritFamine, Category::Interface, EdenText::OptionsTimerSpiritFamine, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritSymbiosis, Category::Interface, EdenText::OptionsTimerSpiritSymbiosis, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritWinnowing, Category::Interface, EdenText::OptionsTimerSpiritWinnowing, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritUnion, Category::Interface, EdenText::OptionsTimerSpiritUnion, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritShelter, Category::Interface, EdenText::OptionsTimerSpiritShelter, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritDisplacement, Category::Interface, EdenText::OptionsTimerSpiritDisplacement, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritLife, Category::Interface, EdenText::OptionsTimerSpiritLife, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritRecuperation, Category::Interface, EdenText::OptionsTimerSpiritRecuperation, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritWinds, Category::Interface, EdenText::OptionsTimerSpiritWinds, sub(EdenPref::TimerSpirits), TIMER),
    qol(EdenPref::TimerSpiritFrozenSoil, Category::Interface, EdenText::OptionsTimerSpiritFrozenSoil, sub(EdenPref::TimerSpirits), TIMER),
    // The window's own type boxes keep it (no Options row, as GWToolbox).
    qol(EdenPref::PartySearchShown, Category::Interface, EdenText::OptionsPartySearchShown, Control::NoRow, "PartySearchWindow.cpp"),
    // `RerollWindow.cpp` 563 (Eden's rows for
    // its boxes, beside the other two).
    // The window's own box, no Options row.
    qol(EdenPref::RerollReturnOnFail, Category::Interface, EdenText::OptionsRerollReturnOnFail, Control::NoRow, "RerollWindow.cpp"),
    // The Observer Parties table's layout rows.
    window_layout(26),
    // `ObserverPartyWindow.cpp` 602-605, 680.
    in_group(
        OBS_PARTY,
        qol(
            EdenPref::ObsPartyPlayerNumber,
            Category::Interface,
            EdenText::OptionsObsPartyPlayerNumber,
            sub(EdenPref::ObserverPartyWindow),
            "ObserverPartyWindow.cpp",
        ),
    ),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyProfession, Category::Interface, EdenText::OptionsObsPartyProfession, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    // `ObserverPartyWindow.cpp` 605-615.
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyGuildTag, Category::Interface, EdenText::OptionsObsPartyGuildTag, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(
        OBS_PARTY,
        qol(
            EdenPref::ObsPartyGuildRating,
            Category::Interface,
            EdenText::OptionsObsPartyGuildRating,
            sub(EdenPref::ObserverPartyWindow),
            "ObserverPartyWindow.cpp",
        ),
    ),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyGuildRank, Category::Interface, EdenText::OptionsObsPartyGuildRank, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    in_group(OBS_PARTY, qol(EdenPref::ObsPartyMaxHp, Category::Interface, EdenText::OptionsObsPartyMaxHp, sub(EdenPref::ObserverPartyWindow), "ObserverPartyWindow.cpp")),
    // the weather settings window (OURS).
    setting(EdenPref::WeatherWindow, Category::Graphics, WEATHER_CONDITIONS, EdenText::OptionsWeatherWindow, CHECK, gwtb(WEATHER_FILE)),
    // GWToolbox's per-condition `Enabled` (1411) and
    // the climate table's chances as percentages (1577), a group per climate.
    setting(EdenPref::WeatherHeavyRain, Category::Graphics, WEATHER_CONDITIONS, EdenText::OptionsWeatherHeavyRain, sub(EdenPref::Weather), gwtb(WEATHER_FILE)),
    setting(EdenPref::WeatherLightRain, Category::Graphics, WEATHER_CONDITIONS, EdenText::OptionsWeatherLightRain, sub(EdenPref::Weather), gwtb(WEATHER_FILE)),
    setting(EdenPref::WeatherSnow, Category::Graphics, WEATHER_CONDITIONS, EdenText::OptionsWeatherSnow, sub(EdenPref::Weather), gwtb(WEATHER_FILE)),
    setting(EdenPref::WeatherAshfall, Category::Graphics, WEATHER_CONDITIONS, EdenText::OptionsWeatherAshfall, sub(EdenPref::Weather), gwtb(WEATHER_FILE)),
    setting(EdenPref::WeatherBlizzard, Category::Graphics, WEATHER_CONDITIONS, EdenText::OptionsWeatherBlizzard, sub(EdenPref::Weather), gwtb(WEATHER_FILE)),
    // OURS, on the snow these conditions lay.
    Setting {
        keywords: &["snow", "glint", "glitter", "sparkle", "ice"],
        ..setting(
            EdenPref::SnowGlint,
            Category::Graphics,
            WEATHER_CONDITIONS,
            EdenText::OptionsSnowGlint,
            sub(EdenPref::Weather),
            Origin::Eden,
        )
    },
    // GWToolbox's per-climate tickbox (1553-1557) as
    // one drop list, before the climates' chances.
    setting(
        EdenPref::WeatherClimate,
        Category::Graphics,
        WEATHER_CLIMATES,
        EdenText::OptionsWeatherClimate,
        Control::Drop {
            name: "EdenWeatherClimate",
            items: &WEATHER_CLIMATE_ITEMS,
        },
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceTemperateLightRain,
        Category::Graphics,
        WEATHER_TEMPERATE,
        EdenText::OptionsWeatherChanceLightRain,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceTemperateHeavyRain,
        Category::Graphics,
        WEATHER_TEMPERATE,
        EdenText::OptionsWeatherChanceHeavyRain,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceTemperateFog,
        Category::Graphics,
        WEATHER_TEMPERATE,
        EdenText::OptionsWeatherChanceFog,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceTropicalHeavyRain,
        Category::Graphics,
        WEATHER_TROPICAL,
        EdenText::OptionsWeatherChanceHeavyRain,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceTropicalLightRain,
        Category::Graphics,
        WEATHER_TROPICAL,
        EdenText::OptionsWeatherChanceLightRain,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceTropicalFog,
        Category::Graphics,
        WEATHER_TROPICAL,
        EdenText::OptionsWeatherChanceFog,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceAridLightRain,
        Category::Graphics,
        WEATHER_ARID,
        EdenText::OptionsWeatherChanceLightRain,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceDesertousLightRain,
        Category::Graphics,
        WEATHER_DESERTOUS,
        EdenText::OptionsWeatherChanceLightRain,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceDesertousSandstorm,
        Category::Graphics,
        WEATHER_DESERTOUS,
        EdenText::OptionsWeatherChanceSandstorm,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceMountainousSnow,
        Category::Graphics,
        WEATHER_MOUNTAINOUS,
        EdenText::OptionsWeatherChanceSnow,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceMountainousBlizzard,
        Category::Graphics,
        WEATHER_MOUNTAINOUS,
        EdenText::OptionsWeatherChanceBlizzard,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceVolcanicAshfall,
        Category::Graphics,
        WEATHER_VOLCANIC,
        EdenText::OptionsWeatherChanceAshfall,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    setting(
        EdenPref::WeatherChanceVolcanicFog,
        Category::Graphics,
        WEATHER_VOLCANIC,
        EdenText::OptionsWeatherChanceFog,
        slider(0, eden_client::weather::CHANCE_MAX),
        gwtb(WEATHER_FILE),
    ),
    // `PconsWindow.cpp` 784-789 and 884.
    setting(EdenPref::PconsTitleStatus, Category::Items, PCONS, EdenText::OptionsPconsTitleStatus, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsHideDrunkEffect, Category::Items, PCONS, EdenText::OptionsPconsHideDrunkEffect, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsHideDrunkText, Category::Items, PCONS, EdenText::OptionsPconsHideDrunkText, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsHideAirText, Category::Items, PCONS, EdenText::OptionsPconsHideAirText, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    setting(EdenPref::PconsHideDrunkEmotes, Category::Items, PCONS, EdenText::OptionsPconsHideDrunkEmotes, sub(EdenPref::PconsWindow), gwtb(PCONS_FILE)),
    // The refill-only items' enables: set by the window's cells.
    setting(EdenPref::PconsRefillersEnabled, Category::Items, PCONS, EdenText::PconsTitle, Control::NoRow, gwtb(PCONS_FILE)),
    // The optional modules whose switch only "Enable the following
    // features:" shows ([`MODULES`]).
    module_switch(EdenPref::BackupModule, T::ModuleBackup),
    module_switch(EdenPref::CameraUnlockModule, T::ModuleCameraUnlock),
    module_switch(EdenPref::GamepadModule, T::ModuleGamepad),
    module_switch(EdenPref::LoginModule, T::ModuleLogin),
    module_switch(EdenPref::MouseFixModule, T::ModuleMouseSettings),
    module_switch(EdenPref::PriceCheckerModule, T::ModulePriceChecker),
    module_switch(EdenPref::ResignLogModule, T::ModuleResignLog),
    module_switch(EdenPref::ToastModule, T::ModuleNotifications),
    module_switch(EdenPref::ChatFilterModule, T::ModuleChatFilter),
    module_switch(EdenPref::ItemFilterModule, T::ModuleItemFilter),
    module_switch(EdenPref::ItemTooltipModule, T::ModuleItemTooltip),
    module_switch(EdenPref::HintsModule, T::ModuleHints),
    module_switch(EdenPref::QuestModule, T::ModuleQuest),
    module_switch(EdenPref::PartyWindowModule, T::ModulePartyWindow),
    module_switch(EdenPref::WorldRendererModule, T::ModuleInGameRendering),
    // `GwForeverWindow.cpp`: the switch and the clock.
    Setting { keywords: &["day", "night", "sky", "sun", "time"], ..day_night(EdenPref::DayNight, T::DayNightEffects, CHECK) },
    day_night(EdenPref::DayNightWindow, T::DayNightWindowShow, CHECK),
    day_night(EdenPref::DayNightChangeTime, T::DayNightChangeTime, sub(EdenPref::DayNight)),
    Setting {
        keywords: &["day", "night", "time", "hour"],
        ..day_night(
            EdenPref::DayNightClockMode,
            T::DayNightClock,
            Control::Drop {
                name: "EdenDayNightClock",
                items: DAY_NIGHT_CLOCKS,
            },
        )
    },
    day_night(EdenPref::DayNightCycleMinutes, T::DayNightCycleMinutes, slider(day_rows::CYCLE_MINUTES[1], day_rows::CYCLE_MINUTES[2])),
    day_night(EdenPref::DayNightFixedHour, T::DayNightFixedHour, slider(day_rows::FIXED_HOUR[1], day_rows::FIXED_HOUR[2])),
    day_night(EdenPref::DayNightPlaceSun, T::DayNightPlaceSun, sub(EdenPref::DayNight)),
    day_night(EdenPref::DayNightSunAzimuth, T::DayNightSunAzimuth, slider(day_rows::SUN_AZIMUTH[1], day_rows::SUN_AZIMUTH[2])),
    day_night(EdenPref::DayNightSunElevation, T::DayNightSunElevation, slider(day_rows::SUN_ELEVATION[1], day_rows::SUN_ELEVATION[2])),
    // Its settings that have no row here.
    day_night_unlisted(EdenPref::DayNightAdvanced, T::DayNightAdvanced),
    day_night_unlisted(EdenPref::DayNightReplaceSky, T::DayNightReplaceSky),
    day_night_unlisted(EdenPref::DayNightClouds, T::DayNightClouds),
    day_night_unlisted(EdenPref::DayNightSunAndMoon, T::DayNightSunAndMoon),
    day_night_unlisted(EdenPref::DayNightMapClouds, T::DayNightMapClouds),
    day_night_unlisted(EdenPref::DayNightMapCanopy, T::DayNightMapCanopy),
    day_night_unlisted(EdenPref::DayNightStars, T::DayNightStars),
    day_night_unlisted(EdenPref::DayNightMilkyWay, T::DayNightMilkyWay),
    day_night_unlisted(EdenPref::DayNightMoonlight, T::DayNightMoonlight),
    day_night_unlisted(EdenPref::DayNightHaze, T::DayNightHaze),
    day_night_unlisted(EdenPref::DayNightCycleOffset, T::DayNightFixedHour),
    day_night_unlisted(EdenPref::DayNightRegion, T::DayNightRegion),
    day_night_unlisted(EdenPref::DayNightCloudKind, T::DayNightCloudKind),
    day_night_unlisted(EdenPref::DayNightAuroraMode, T::DayNightAurora),
    day_night_unlisted(EdenPref::DayNightCloudSpeed, T::DayNightCloudSpeed),
    day_night_unlisted(EdenPref::DayNightSkyStyle, T::DayNightSkyStyle),
    day_night_unlisted(EdenPref::DayNightStyleStrength, T::DayNightStyleStrength),
    day_night_unlisted(EdenPref::DayNightAmbience, T::DayNightAmbience),
    day_night_unlisted(EdenPref::DayNightSunRays, T::DayNightSunRays),
    day_night_unlisted(EdenPref::DayNightSunGlow, T::DayNightSunGlow),
    day_night_unlisted(EdenPref::DayNightMoonRays, T::DayNightMoonRays),
    day_night_unlisted(EdenPref::DayNightMoonStrength, T::DayNightMoonStrength),
    day_night_unlisted(EdenPref::DayNightNightLight, T::DayNightNightLight),
    day_night_unlisted(EdenPref::DayNightGalaxyStrength, T::DayNightGalaxyStrength),
    day_night_unlisted(EdenPref::DayNightGalaxyAngle, T::DayNightGalaxyAngle),
    day_night_unlisted(EdenPref::DayNightAuroraStrength, T::DayNightAuroraStrength),
    day_night_unlisted(EdenPref::DayNightWater, T::DayNightWater),
    day_night_unlisted(EdenPref::DayNightWaterStrength, T::DayNightWaterStrength),
    day_night_unlisted(EdenPref::DayNightWaterRipples, T::DayNightWaterRipples),
    day_night_unlisted(EdenPref::DayNightWaterSpeed, T::DayNightWaterSpeed),
    day_night_unlisted(EdenPref::DayNightWaterSparkle, T::DayNightWaterSparkle),
    day_night_unlisted(EdenPref::DayNightWaterTint, T::DayNightWaterTint),
    day_night_unlisted(EdenPref::DayNightFireLights, T::DayNightFireLights),
    day_night_unlisted(EdenPref::DayNightFireStrength, T::DayNightFireStrength),
    day_night_unlisted(EdenPref::DayNightFireRadius, T::DayNightFireRadius),
    day_night_unlisted(EdenPref::DayNightFireFlicker, T::DayNightFireFlicker),
    day_night_unlisted(EdenPref::DayNightFireCount, T::DayNightFireCount),
    day_night_unlisted(EdenPref::DayNightFireShadows, T::DayNightFireShadows),
    day_night_unlisted(EdenPref::DayNightSpellLights, T::DayNightSpellLights),
    day_night_unlisted(EdenPref::DayNightGlowLights, T::DayNightGlowLights),
    day_night_unlisted(EdenPref::DayNightLightGlow, T::DayNightLightGlow),
    day_night_unlisted(EdenPref::DayNightHighlights, T::DayNightHighlights),
    day_night_unlisted(EdenPref::DayNightShadows, T::DayNightShadows),
    day_night_unlisted(EdenPref::DayNightShadowStrength, T::DayNightShadowStrength),
    day_night_unlisted(EdenPref::DayNightShadowHardening, T::DayNightShadowHardening),
    day_night_unlisted(EdenPref::DayNightShadowTint, T::DayNightShadowTint),
    day_night_unlisted(EdenPref::DayNightShadowDistance, T::DayNightShadowDistance),
    day_night_unlisted(EdenPref::DayNightCharacterShadows, T::DayNightCharacterShadows),
    day_night_unlisted(EdenPref::DayNightCharacterShadowDistance, T::DayNightCharacterShadowDistance),
    day_night_unlisted(EdenPref::DayNightReplaceShadows, T::DayNightReplaceShadows),
    day_night_unlisted(EdenPref::DayNightHighResShadows, T::DayNightHighResShadows),
    day_night_unlisted(EdenPref::DayNightSharpen, T::DayNightSharpen),
    day_night_unlisted(EdenPref::DayNightSharpenStrength, T::DayNightSharpenStrength),
    day_night_unlisted(EdenPref::DayNightGrade, T::DayNightGrade),
    day_night_unlisted(EdenPref::DayNightExposure, T::DayNightExposure),
    day_night_unlisted(EdenPref::DayNightContrast, T::DayNightContrast),
    day_night_unlisted(EdenPref::DayNightVibrance, T::DayNightVibrance),
    day_night_unlisted(EdenPref::DayNightWarmth, T::DayNightWarmth),
];
