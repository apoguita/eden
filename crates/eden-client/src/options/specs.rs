//! Every pref's spec: `SPECS` (key, default, domain) and the helpers its
//! rows are written with. `super::spec` looks a row up.

use super::{
    CLOCK_TEXT_PX, Domain, EdenPref, FRAME_CAP_MAX, INTERFACE_SMALL, PERCENT_MAX, PLACE_MAX_PX,
    PrefId, PrefSpec, QUEST_LINE_DISTANCE_DEFAULT, QUEST_LINE_FOG_DEFAULT, QUEST_LINE_LIFT_DEFAULT,
    RENDER_SCALE_OFF, RENDER_SCALES, SHADOW_SIZE_4096, SHADOW_SIZES, enum_pref, flag, quest_path,
    timer, value,
};
use crate::qol::agent_appearance::defaults as d;

const fn f(index: u8, key: &'static str, default: bool) -> PrefSpec {
    PrefSpec {
        id: PrefId::Flag(index),
        key,
        default: if default { 1 } else { 0 },
        domain: Domain::Bool,
    }
}

const fn v(index: u8, key: &'static str, default: u32, min: u32, max: u32) -> PrefSpec {
    PrefSpec {
        id: PrefId::Value(index),
        key,
        default,
        domain: Domain::Range(min, max),
    }
}

const fn e(index: u8, key: &'static str, default: u32, set: &'static [u32]) -> PrefSpec {
    PrefSpec {
        id: PrefId::Enum(index),
        key,
        default,
        domain: Domain::Set(set),
    }
}

const fn eden(pref: EdenPref, key: &'static str, default: u32, domain: Domain) -> PrefSpec {
    PrefSpec {
        id: PrefId::Eden(pref),
        key,
        default,
        domain,
    }
}

/// An Eden `Range` row from `[default, min, max]`.
/// `BountyKillTrackerWidget`'s `font_size` default (18)
/// and the `DragFloat("Text size", …, 16, 48)` range, device px.
pub const BOUNTY_TEXT_PX: [u32; 3] = [18, 16, 48];

const fn row(pref: EdenPref, key: &'static str, [default, min, max]: [u32; 3]) -> PrefSpec {
    eden(pref, key, default, Domain::Range(min, max))
}

/// An Eden check box that starts ticked.
const fn on(pref: EdenPref, key: &'static str) -> PrefSpec {
    eden(pref, key, 1, Domain::Bool)
}

/// A text size row from `crate::qol::text_size::PREFS[at]`
/// (its default; "not drawn" offered or not).
#[allow(
    clippy::indexing_slicing,
    reason = "a const table row: an out-of-range row fails the build"
)]
const fn size(pref: EdenPref, key: &'static str, at: usize) -> PrefSpec {
    let (_, default, off) = crate::qol::text_size::PREFS[at];
    let set: &'static [u32] = if off {
        &crate::qol::text_size::SIZES_OR_NOT_DRAWN
    } else {
        &crate::qol::text_size::SIZES
    };
    eden(pref, key, default, Domain::Set(set))
}

/// A colour row (`0xAARRGGBB`, any word), its default from
/// `crate::qol::colour::PREFS`.
/// `EdenPref::PathingMapContourStep`: (default, min, max), world units
/// (`crate::maps::pathing_overlay::ramp::CONTOUR_STEP`).
pub const PATHING_CONTOUR_STEP: (u32, u32, u32) = (200, 50, 2000);

const fn colour(pref: EdenPref, key: &'static str) -> PrefSpec {
    eden(
        pref,
        key,
        crate::qol::colour::default_of(pref),
        crate::qol::colour::DOMAIN,
    )
}

/// A window's "Show in main window" box, its default from
/// `crate::qol::main_window::WINDOWS`.
const fn shown_in_main(pref: EdenPref, key: &'static str) -> PrefSpec {
    let default = crate::qol::main_window::shown_by_default(pref);
    eden(pref, key, if default { 1 } else { 0 }, Domain::Bool)
}

/// Value 4's domain as the client stores it: 0..=6 and −2 (international,
/// `0xfffffffe`). Value 3's is the territory's outpost language's
/// (`world_map::district::EUROPE_LANGUAGES`; 0 outside Europe).
pub const DISTRICT_TERRITORIES: [u32; 8] = [0, 1, 2, 3, 4, 5, 6, 0xffff_fffe];

/// Interface sizes, in the drop list's order.
pub const INTERFACE_SIZES: [u32; 6] = [INTERFACE_SMALL, 0, 1, 2, 3, 4];
/// The mobile interface's sizes, in the drop list's order.
const MOBILE_UI_SCALES: [u32; 4] = [INTERFACE_SMALL, 0, 1, 2];

/// Keys Eden once wrote and no longer reads; a write drops them. The name
/// tag colours and the friend tag colour, now Agent Appearance rules:
/// GWToolbox erases its old keys (`nametag_color_*`, `friend_name_tag_*`)
/// without converting them. The last one, on by default, replaced the sky of
/// Day and Night, which now keeps the map's unless a new switch is on.
pub(crate) const ERASED_KEYS: [&str; 10] = [
    "EdenNametagNpc",
    "EdenNametagSelf",
    "EdenNametagOther",
    "EdenNametagParty",
    "EdenNametagGadget",
    "EdenNametagEnemy",
    "EdenNametagItem",
    "EdenFriendNameTag",
    "EdenFriendNameTagColour",
    "EdenDayNightSky",
];

/// The client's quality level sets.
const LEVELS_0_TO_3: &[u32] = &[0, 1, 2, 3];
const LEVELS_0_TO_4: &[u32] = &[0, 1, 2, 3, 4];

/// Keys Eden once wrote, read as the client's key that replaced them:
/// `(old, current)`. Only the current key is written.
pub const KEY_ALIASES: &[(&str, &str)] = &[
    ("FrameLimiter", "FpsLimit"),
    ("AskBeforeUrl", "WarnOnUrlLaunchGeneric"),
    ("AskBeforeWikiUrl", "WarnOnUrlLaunchWiki"),
    ("GamepadModifierToggle", "EnableGamepad"),
];

/// A line width's value as its float's bits, `LineWidthInput`'s 0.1..1000
/// (a positive float's bits order as the float).
pub(crate) const LINE_WIDTH_DOMAIN: Domain = Domain::Range(
    crate::maps::line_width::VALUE_RANGE.0.to_bits(),
    crate::maps::line_width::VALUE_RANGE.1.to_bits(),
);

/// Eden's earlier quest path width key: whole pixels, read as
/// `{value, pixels}` into [`EdenPref::QuestPathWidth`] and
/// [`EdenPref::QuestPathWidthPixels`], never written again.
pub(crate) const OLD_QUEST_THICKNESS_KEY: &str = "EdenQuestPathThickness";

/// `key`, or the current key when `key` is an old one ([`KEY_ALIASES`]).
#[must_use]
pub fn current_key(key: &str) -> &str {
    KEY_ALIASES
        .iter()
        .find(|&&(old, _)| old == key)
        .map_or(key, |&(_, current)| current)
}

/// Every pref the model owns. `OURS` marks a default the client computes from
/// the device (Eden takes the highest row).
#[rustfmt::skip]
pub const SPECS: &[PrefSpec] = &[
    // General.
    PrefSpec { id: PrefId::ChatFilter, key: "ChatFilterLevel", default: 2, domain: Domain::Range(0, 2) },
    // The slots with text; anything else is English.
    PrefSpec { id: PrefId::Value(value::LANGUAGE), key: "Language", default: 0, domain: Domain::Set(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 17]) },
    v(value::CLOCK_MODE, "ClockMode", 0, 0, 2),
    PrefSpec { id: PrefId::Value(value::DISTRICT_LAST_TERRITORY), key: "DistrictLastTerritory", default: 0, domain: Domain::Set(&DISTRICT_TERRITORIES) },
    PrefSpec {
        id: PrefId::Value(value::DISTRICT_LAST_LANGUAGE),
        key: "DistrictLastLanguage",
        default: 0,
        domain: Domain::Set(&crate::maps::world_map::district::EUROPE_LANGUAGES),
    },
    // Eden's own bound: the drop list has four rows.
    v(value::PREGAME_SCENE, "PregameScene", 3, 0, 3),
    v(value::FLOATER_SCALE, "FloaterScale", 50, 0, 100),
    // The docked bag, kept across sessions.
    v(value::INVENTORY_BAG, "InventoryBag", 0, 0, 5),
    v(value::SEALED_SEED, "SealedSeed", 0, 0, u32::MAX),
    v(value::CAMERA_FOV, "CameraFov", 75, 50, 100),
    v(value::CAMERA_ROTATION_SPEED, "CameraRotationSpeed", 100, 25, 175),
    f(flag::HIDE_ACCOUNT_NAME, "HideAccountName", false),
    // The login check boxes. Assumed: off.
    f(flag::EMAIL_ADDRESS, "EmailAddress", false),
    f(flag::SAVE_PASSWORD, "SavePassword", false),
    f(flag::LOCK_COMPASS, "LockCompassRotation", false),
    // The world map's inset (not on the dialog): on, as the account defaults
    // set it.
    f(flag::MISSION_MAP_INSET, "MissionMapInset", true),
    // The "open your browser?" box's two flags (assumed on by default: the box
    // shows while set and only its tick clears them). Eden's earlier keys still
    // load ([`KEY_ALIASES`]).
    f(flag::ASK_URL, "WarnOnUrlLaunchGeneric", true),
    f(flag::ASK_WIKI_URL, "WarnOnUrlLaunchWiki", true),
    f(flag::MOUSE_WALKING, "MouseWalking", true),
    f(flag::INVERT_CAMERA, "InvertMouseControlOfCamera", false),
    f(flag::DOUBLE_TAP_WALK, "DoubleTapWalk", false),
    f(flag::DOUBLE_CLICK_DISABLED, "DoubleClickDisabled", true),
    f(flag::NEARBY_NAMES_PVP, "AlwaysShowNearbyNamesPvP", true),
    f(flag::KEEP_WINDOWS_ON_ESCAPE, "DoNotCloseWindowsOnEscape", false),
    f(flag::NO_SKILLBAR_TIPS, "DoNotShowSkillTipsOnSkillBars", false),
    f(flag::NO_EFFECT_TIPS, "DoNotShowSkillTipsOnEffectMonitor", false),
    f(flag::SKILL_FLOATER_TEXT, "ShowTextInSkillFloaters", false),
    f(flag::AUTO_TARGET_FOES, "AutoTargetFoes", true),
    f(flag::AUTO_TARGET_OTHERS, "AutoTargetNPCs", true),
    f(flag::NO_NAME_FADE, "NoNameTagFade", false),
    f(flag::CONCISE_SKILL_TEXT, "ConciseSkillDescriptions", true),
    f(flag::WHISPERS_FRIENDS_ONLY, "WhispersFromFriendsEtcOnly", false),
    f(flag::CHAT_TIMESTAMPS, "ShowChatTimestamps", false),
    f(flag::COLLAPSED_BAGS, "ShowCollapsedBags", false),
    f(flag::ITEM_RARITY_BORDER, "ItemRarityBorder", false),
    f(flag::ALLY_NAMES, "AlwaysShowAllyNames", false),
    f(flag::FOE_NAMES, "AlwaysShowFoeNames", false),
    f(flag::LEGACY_MISSION_BUTTON, "LegacyMissionStartButton", false),
    f(flag::SHOW_KRGB, "ShowKRGBRatingsInGame", true),
    f(flag::DIALOG_PINNING, "DialogPinning", true),
    f(flag::START_MENU_DRAGGING, "StartMenuDragging", false),
    f(flag::MOBILE_HUD, "MobileHud", false),
    // Graphics.
    // Eden's own bound: the client does not bound it tightly; its drop list
    // has three rows.
    v(value::SCREEN_BORDERLESS, "ScreenBorderless", 2, 0, 2),
    PrefSpec { id: PrefId::AntiAlias, key: "AntiAliasRow", default: 0, domain: Domain::Range(0, 5) },
    e(enum_pref::INTERFACE_SIZE, "InterfaceSize", 0, &INTERFACE_SIZES),
    PrefSpec { id: PrefId::Value(value::MOBILE_UI_SCALE), key: "MobileUiScale", default: 2, domain: Domain::Set(&MOBILE_UI_SCALES) },
    f(flag::DPI_SCALING, "DpiScaling", true),
    // The highest rows on a current device. The drop lists offer fewer rows than
    // the level sets and show the nearest one.
    e(enum_pref::TERRAIN_QUALITY, "TerrainQuality", 3, LEVELS_0_TO_4),
    e(enum_pref::REFLECTIONS, "Reflections", 3, LEVELS_0_TO_3),
    v(value::TEXTURE_LOD, "TextureLod", 0, 0, 2),
    // The first run picks at most 2, not the highest row (4).
    e(enum_pref::SHADOW_QUALITY, "ShadowQuality", 2, LEVELS_0_TO_4),
    e(enum_pref::SHADER_QUALITY, "ShaderQuality", 3, LEVELS_0_TO_3),
    e(enum_pref::FRAME_LIMITER, "FpsLimit", 0, LEVELS_0_TO_3),
    v(value::FULLSCREEN_GAMMA, "FullscreenGamma", 0, 0, 0x38000),
    // The client's first-run value: off.
    // Eden's own bound: the client does not bound it tightly; it is a check box.
    v(value::TEX_FILTER_MODE, "TexFilterMode", 0, 0, 1),
    f(flag::POST_PROCESS, "PostProcess", true),
    f(flag::BLOOM_HD, "PostProcBloomHD", true),
    f(flag::SSAO, "PostProcSSAO", true),
    f(flag::CRT_EFFECT, "CrtEffect", false),
    f(flag::VERTICAL_SYNC, "VerticalSync", true),
    f(flag::HD_UI, "HdUi", true),
    f(flag::PLAYER_RESOLUTION, "PlayerResolution", false),
    // On by default on a PC (`crate::map_content::detail`).
    f(flag::NO_LOD, "NoLod", true),
    f(flag::DISABLE_IMPOSTORS, "DisableImpostors", false),
    // Sound.
    // Eden's own bound on the master volume.
    v(value::VOL_MASTER, "VolMaster", 100, 0, 100),
    v(value::VOL_MUSIC, "VolMusic", 75, 0, 100),
    v(value::VOL_BACKGROUND, "VolBackground", 75, 0, 100),
    v(value::VOL_EFFECT, "VolEffect", 75, 0, 100),
    v(value::VOL_DIALOG, "VolDialog", 75, 0, 100),
    v(value::VOL_UI, "VolUi", 75, 0, 100),
    f(flag::SOUND_GLOBAL_FOCUS, "SoundGlobalFocus", false),
    v(value::SOUND_QUALITY, "SoundQuality", 2, 0, 4),
    f(flag::SOUND_SOFTWARE_3D, "SoundSoftware3d", true),
    f(flag::SOUND_OPTIMIZE_STEREO, "SoundOptimizeStereo", false),
    // Gamepad. The modifier mode's key is the client's ini name for that pref.
    f(flag::GAMEPAD_MODIFIER_TOGGLE, "EnableGamepad", false),
    f(flag::GAMEPAD_DYNAMIC_TARGETING, "GamepadAdvancedTargetingDynamicMode", false),
    // Eden: a render feature the client lacks starts off; the sun shadow
    // starts baked, as the client's.
    eden(EdenPref::Shadows, "EdenShadows", 1, Domain::Range(0, 2)),
    // OURS, 4096 (today's size).
    eden(EdenPref::ShadowSize, "EdenShadowSize", SHADOW_SIZE_4096, Domain::Set(&SHADOW_SIZES)),
    // OURS, no cap (GWToolbox's `/fps`).
    eden(EdenPref::FrameCap, "EdenFrameCap", 0, Domain::Range(0, FRAME_CAP_MAX)),
    // GWToolbox's `WeatherModule` defaults, the
    // master switch off.
    eden(EdenPref::Weather, "EdenWeather", 0, Domain::Bool),
    eden(EdenPref::WeatherAuto, "EdenWeatherAuto", 0, Domain::Bool),
    eden(
        EdenPref::WeatherChangeMin,
        "EdenWeatherChangeMin",
        crate::weather::CHANGE_MINUTES_ROW_DEFAULT.0,
        Domain::Range(
            crate::weather::CHANGE_MINUTES_ROW.0,
            crate::weather::CHANGE_MINUTES_ROW.1,
        ),
    ),
    eden(
        EdenPref::WeatherChangeMax,
        "EdenWeatherChangeMax",
        crate::weather::CHANGE_MINUTES_ROW_DEFAULT.1,
        Domain::Range(
            crate::weather::CHANGE_MINUTES_ROW.0,
            crate::weather::CHANGE_MINUTES_ROW.1,
        ),
    ),
    eden(EdenPref::WeatherFog, "EdenWeatherFog", 0, Domain::Bool),
    eden(EdenPref::WeatherSandstorm, "EdenWeatherSandstorm", 0, Domain::Bool),
    eden(EdenPref::WeatherVolumetric, "EdenWeatherVolumetric", 0, Domain::Bool),
    eden(EdenPref::WeatherHideMapOwn, "EdenWeatherHideMapOwn", 1, Domain::Bool),
    // OURS, on: the client sorts its blended parts, which shows its blending
    // order errors; Eden's OIT starts on.
    eden(EdenPref::Oit, "EdenOit", 1, Domain::Bool),
    eden(EdenPref::AmbientOcclusion, "EdenAmbientOcclusion", 1, Domain::Bool),
    // OURS, on: half-res AO by default at every Shader Quality (0 = full resolution).
    eden(EdenPref::AoHalf, "EdenAoHalf", 1, Domain::Bool),
    // OURS, off. The name is from when it was one of Day and Night's.
    eden(EdenPref::ScreenLight, "EdenDayNightScreenLight", 0, Domain::Bool),
    // The environment probe: OURS, off.
    eden(EdenPref::ReflectionProbe, "EdenReflectionProbe", 0, Domain::Bool),
    // OURS, on.
    eden(EdenPref::AgentShadowCut, "EdenAgentShadowCut", 1, Domain::Bool),
    eden(EdenPref::WaterReflections, "EdenWaterReflections", 1, Domain::Bool),
    eden(EdenPref::HeatHaze, "EdenHeatHaze", 1, Domain::Bool),
    eden(EdenPref::Particles, "EdenParticles", 1, Domain::Bool),
    eden(EdenPref::TerrainGloss, "EdenTerrainGloss", 1, Domain::Bool),
    eden(EdenPref::CloudSheet, "EdenCloudSheet", 1, Domain::Bool),
    eden(EdenPref::ShoreFoam, "EdenShoreFoam", 1, Domain::Bool),
    eden(EdenPref::StageClamp, "EdenStageClamp", 0, Domain::Bool),
    eden(EdenPref::CameraSmoothing, "EdenCameraSmoothing", 1, Domain::Bool),
    // Off by default: the client draws no outline; its item colour is the
    // slot background's rarity tint.
    eden(EdenPref::ItemHighlight, "EdenItemHighlight", 0, Domain::Bool),
    // On by default.
    eden(EdenPref::KeepChat, "EdenKeepChat", 1, Domain::Bool),
    // Off by default: an on-disk chat log is opt-in.
    eden(EdenPref::SaveChat, "EdenSaveChat", 0, Domain::Bool),
    // OURS, on by default.
    eden(EdenPref::CommandSuggest, "EdenCommandSuggest", 1, Domain::Bool),
    eden(EdenPref::IdentifyAllMenu, "EdenIdentifyAllMenu", 1, Domain::Bool),
    eden(EdenPref::SalvageAllMenu, "EdenSalvageAllMenu", 1, Domain::Bool),
    eden(EdenPref::SortInventoryMenu, "EdenSortInventoryMenu", 1, Domain::Bool),
    // `InventorySorting.h` 28 (off).
    eden(EdenPref::SortEquipmentPack, "EdenSortEquipmentPack", 0, Domain::Bool),
    // `ToolboxSettings.h` 49-67: GWToolbox's defaults.
    eden(EdenPref::ToolboxClampWindows, "EdenToolboxClampWindows", 0, Domain::Bool),
    eden(EdenPref::ToolboxHideOnLoading, "EdenToolboxHideOnLoading", 0, Domain::Bool),
    eden(EdenPref::ToolboxCloseOutpost, "EdenToolboxCloseOutpost", 1, Domain::Bool),
    eden(EdenPref::ToolboxCloseExplorable, "EdenToolboxCloseExplorable", 1, Domain::Bool),
    eden(EdenPref::ToolboxCogOutpost, "EdenToolboxCogOutpost", 0, Domain::Bool),
    eden(EdenPref::ToolboxCogExplorable, "EdenToolboxCogExplorable", 0, Domain::Bool),
    eden(EdenPref::ToolboxShotOutpost, "EdenToolboxShotOutpost", 0, Domain::Bool),
    eden(EdenPref::ToolboxShotExplorable, "EdenToolboxShotExplorable", 0, Domain::Bool),
    eden(EdenPref::SaveLocationData, "EdenSaveLocationData", 0, Domain::Bool),
    // `lerp_steps_per_line` (`GameWorldRenderer.cpp` 27 / 521).
    eden(
        EdenPref::QuestLineLerp,
        "EdenQuestLineLerp",
        crate::quest_path::drape::LERP_STEPS,
        Domain::Range(
            crate::quest_path::drape::LERP_STEPS_RANGE.0,
            crate::quest_path::drape::LERP_STEPS_RANGE.1,
        ),
    ),
    // GWToolbox's timers: GWToolbox's defaults (`timer`).
    eden(EdenPref::SkillRecharge, "EdenSkillRecharge", 0, Domain::Bool),
    eden(EdenPref::SkillRoundUp, "EdenSkillRoundUp", 1, Domain::Bool),
    eden(EdenPref::SkillDecimals, "EdenSkillDecimalMs", timer::DECIMAL_MS, Domain::Range(0, timer::DECIMAL_MS_MAX)),
    eden(EdenPref::SkillDurationPaint, "EdenSkillDurationPaint", 1, Domain::Bool),
    eden(EdenPref::SkillMediumThreshold, "EdenSkillMediumMs", timer::MEDIUM_MS, Domain::Range(timer::THRESHOLD_MS_MIN, timer::THRESHOLD_MS_MAX)),
    eden(EdenPref::SkillShortThreshold, "EdenSkillShortMs", timer::SHORT_MS, Domain::Range(timer::THRESHOLD_MS_MIN, timer::THRESHOLD_MS_MAX)),
    eden(EdenPref::SkillTextSize, "EdenSkillTextPx", timer::TEXT_PX, Domain::Range(timer::TEXT_PX_MIN, timer::TEXT_PX_MAX)),
    eden(EdenPref::EffectDurations, "EdenEffectDurations", 0, Domain::Bool),
    eden(EdenPref::EffectRoundUp, "EdenEffectRoundUp", 1, Domain::Bool),
    eden(EdenPref::EffectDecimals, "EdenEffectDecimalMs", timer::DECIMAL_MS, Domain::Range(0, timer::DECIMAL_MS_MAX)),
    eden(EdenPref::EffectMaxSeconds, "EdenEffectMaxSeconds", timer::MAX_SECONDS, Domain::Range(0, timer::MAX_SECONDS)),
    // `show_vanquish_counter = true`.
    eden(EdenPref::EffectVanquishCounter, "EdenEffectVanquishCounter", 1, Domain::Bool),
    // `track_spirit_effects = false`.
    eden(EdenPref::EffectTrackSpirits, "EdenEffectTrackSpirits", 0, Domain::Bool),
    // GWToolbox's default (`GameSettings.h` `useful_level_progress_label =
    // true`).
    eden(EdenPref::XpProgressLabel, "EdenXpProgressLabel", 1, Domain::Bool),
    // OURS: by hero. GWToolbox's default is by party
    // slot (`position_key_mode = ByHeroIndex`).
    eden(EdenPref::HeroPanelByHero, "EdenHeroPanelByHero", 1, Domain::Bool),
    // OURS: off.
    eden(EdenPref::HeroPanelSnap, "EdenHeroPanelSnap", 0, Domain::Bool),
    // OURS: 0 the client's buttons,
    // 1 Eden's row, 2 Eden's arc (`maps::compass::flags::FlagLayout`). The key is
    // an earlier on / off switch's, so a saved 0 / 1 keeps its meaning.
    eden(
        EdenPref::CompassFlagLayout,
        "EdenCompassFlagRow",
        1,
        // 3 hidden.
        Domain::Range(0, 3),
    ),
    // OURS: on.
    eden(EdenPref::HeroFlagNumbers, "EdenHeroFlagNumbers", 1, Domain::Bool),
    // GWToolbox's default (`hide_compass_pings = false`).
    eden(EdenPref::HideCompassPings, "EdenHideCompassPings", 0, Domain::Bool),
    // The pathing map on the compass: off.
    eden(EdenPref::PathingMapCompass, "EdenPathingMapCompass", 0, Domain::Range(0, 2)),
    // GWToolbox's `MissionMapWidget` `draw_pmap = false`.
    eden(EdenPref::PathingMapMissionMap, "EdenPathingMapMissionMap", 0, Domain::Bool),
    // OURS: off.
    eden(EdenPref::PathingMapWorldMap, "EdenPathingMapWorldMap", 0, Domain::Bool),
    // OURS: all off.
    eden(EdenPref::PathingMapGradient, "EdenPathingMapGradient", 0, Domain::Bool),
    eden(EdenPref::PathingMapContours, "EdenPathingMapContours", 0, Domain::Bool),
    eden(EdenPref::PathingMapDimBlocked, "EdenPathingMapDimBlocked", 0, Domain::Bool),
    // GWToolbox's minimap `color_map` / `color_mapshadow`, and ours.
    colour(EdenPref::PathingMapFillColour, "EdenPathingMapFillColour"),
    colour(EdenPref::PathingMapShadowColour, "EdenPathingMapShadowColour"),
    colour(EdenPref::PathingMapOutlineColour, "EdenPathingMapOutlineColour"),
    eden(EdenPref::PathingMapContourStep, "EdenPathingMapContourStep", PATHING_CONTOUR_STEP.0, Domain::Range(PATHING_CONTOUR_STEP.1, PATHING_CONTOUR_STEP.2)),
    // GWToolbox's Vanquish overlay (`VanquishMapOverlayWidget`): off; its
    // mission map surface on under it; its colours and marker size.
    eden(EdenPref::VanquishOverlay, "EdenVanquishOverlay", 0, Domain::Bool),
    eden(EdenPref::VanquishMissionMap, "EdenVanquishMissionMap", 1, Domain::Bool),
    // OURS: the other surfaces, off.
    eden(EdenPref::VanquishCompass, "EdenVanquishCompass", 0, Domain::Bool),
    eden(EdenPref::VanquishWorldMap, "EdenVanquishWorldMap", 0, Domain::Bool),
    colour(EdenPref::VanquishColourInaccessible, "EdenVanquishColourInaccessible"),
    colour(EdenPref::VanquishColourBorder, "EdenVanquishColourBorder"),
    colour(EdenPref::VanquishColourFog, "EdenVanquishColourFog"),
    colour(EdenPref::VanquishColourFrontier, "EdenVanquishColourFrontier"),
    colour(EdenPref::VanquishColourCompass, "EdenVanquishColourCompass"),
    colour(EdenPref::VanquishColourAlive, "EdenVanquishColourAlive"),
    colour(EdenPref::VanquishColourStale, "EdenVanquishColourStale"),
    colour(EdenPref::VanquishColourOutline, "EdenVanquishColourOutline"),
    eden(EdenPref::VanquishMarkerSize, "EdenVanquishMarkerSize", 9, Domain::Range(3, 20)),
    // `MissionMapWidget.h` `Settings`' defaults.
    eden(EdenPref::MissionMapWalkable, "EdenMissionMapWalkable", 0, Domain::Bool),
    colour(EdenPref::MissionMapWalkShade, "EdenMissionMapWalkShade"),
    colour(EdenPref::MissionMapWalkBorder, "EdenMissionMapWalkBorder"),
    eden(EdenPref::MissionMapMinimap, "EdenMissionMapMinimap", 0, Domain::Bool),
    eden(EdenPref::MissionMapAgents, "EdenMissionMapAgents", 1, Domain::Bool),
    eden(EdenPref::MissionMapClickTarget, "EdenMissionMapClickTarget", 1, Domain::Bool),
    // `draw_ranges = true`, `draw_pings = false`.
    eden(EdenPref::MissionMapRanges, "EdenMissionMapRanges", 1, Domain::Bool),
    eden(EdenPref::MissionMapPings, "EdenMissionMapPings", 0, Domain::Bool),
    // `draw_symbols = false`, `render_all_quests =
    // false`; the colours `crate::qol::colour`.
    eden(EdenPref::MissionMapSymbols, "EdenMissionMapSymbols", 0, Domain::Bool),
    eden(EdenPref::MinimapAllQuests, "EdenMinimapAllQuests", 0, Domain::Bool),
    colour(EdenPref::MinimapNorthColour, "EdenMinimapNorthColour"),
    colour(EdenPref::MinimapMarkerColour, "EdenMinimapMarkerColour"),
    colour(EdenPref::MinimapSymbolModifier, "EdenMinimapSymbolModifier"),
    // OURS off; `hide_compass_quest_marker = false`.
    eden(EdenPref::MinimapCompassSymbols, "EdenMinimapCompassSymbols", 0, Domain::Bool),
    eden(EdenPref::MinimapHideQuestMarker, "EdenMinimapHideQuestMarker", 0, Domain::Bool),
    // `Minimap.cpp` `hide_compass_agents` /
    // `hide_compass_drawings` (both false).
    eden(EdenPref::MinimapHideCompassAgents, "EdenMinimapHideCompassAgents", 0, Domain::Bool),
    // (off).
    eden(EdenPref::MinimapAgentAppearance, "EdenMinimapAgentAppearance", 0, Domain::Bool),
    eden(EdenPref::MinimapHideCompassDrawings, "EdenMinimapHideCompassDrawings", 0, Domain::Bool),
    // The colours `crate::qol::colour`.
    colour(EdenPref::MinimapDrawingsColour, "EdenMinimapDrawingsColour"),
    colour(EdenPref::MinimapPingsColour, "EdenMinimapPingsColour"),
    // The colours `crate::qol::colour`.
    colour(EdenPref::MinimapHosColour, "EdenMinimapHosColour"),
    colour(EdenPref::MinimapChainAggroColour, "EdenMinimapChainAggroColour"),
    colour(EdenPref::MinimapResAggroColour, "EdenMinimapResAggroColour"),
    // `RangeRenderer.cpp` 206; the compass's (OURS, off).
    colour(EdenPref::MinimapShadowStepColour, "EdenMinimapShadowStepColour"),
    eden(EdenPref::CompassRanges, "EdenCompassRanges", 0, Domain::Bool),
    // `MissionMapWidget.cpp` 733 `draw_effects` (off); the
    // compass's (OURS, off); `AoeEffects.cpp` 289-290's colours.
    eden(EdenPref::MissionMapEffects, "EdenMissionMapEffects", 0, Domain::Bool),
    eden(EdenPref::CompassAoe, "EdenCompassAoe", 0, Domain::Bool),
    colour(EdenPref::AoeEnemyColour, "EdenAoeEnemyColour"),
    colour(EdenPref::AoeAllyColour, "EdenAoeAllyColour"),
    // GWToolbox's default (`custom_sort_party_window = false`); OURS here.
    eden(EdenPref::PartySort, "EdenPartySort", 0, Domain::Bool),
    // The quest-path mod: off; under it GWToolbox's
    // surface defaults (compass and mission map on, world map off) and its
    // recalc distance.
    eden(EdenPref::QuestPath, "EdenQuestPath", 0, Domain::Bool),
    eden(EdenPref::QuestPathCompass, "EdenQuestPathCompass", 1, Domain::Bool),
    eden(EdenPref::QuestPathMissionMap, "EdenQuestPathMissionMap", 1, Domain::Bool),
    eden(EdenPref::QuestPathWorldMap, "EdenQuestPathWorldMap", 0, Domain::Bool),
    // GWToolbox's `draw_quest_path_on_terrain = false`.
    eden(EdenPref::QuestPathTerrain, "EdenQuestPathTerrain", 0, Domain::Bool),
    eden(EdenPref::QuestPathRecalc, "EdenQuestPathRecalc", quest_path::RECALC_DEFAULT, Domain::Range(quest_path::RECALC_MIN, quest_path::RECALC_MAX)),
    // The custom map marker (GWToolbox's saved `custom_quest_marker_world_pos`):
    // none until placed.
    eden(EdenPref::QuestMarker, "EdenQuestMarker", 0, Domain::Bool),
    eden(EdenPref::QuestMarkerWorld, "EdenQuestMarkerWorld", 0, Domain::Range(0, quest_path::MARKER_WORLD_MAX)),
    eden(EdenPref::QuestMarkerX, "EdenQuestMarkerX", 0, Domain::Range(0, u32::MAX)),
    eden(EdenPref::QuestMarkerY, "EdenQuestMarkerY", 0, Domain::Range(0, u32::MAX)),
    // GWToolbox's defaults: `double_click_to_travel_to_quest = true`; the
    // world-map quest menu has no setting there (always on).
    eden(EdenPref::QuestDoubleClickTravel, "EdenQuestDoubleClickTravel", 1, Domain::Bool),
    eden(EdenPref::WorldMapQuestMenu, "EdenWorldMapQuestMenu", 1, Domain::Bool),
    eden(EdenPref::WorldMapEliteLocations, "EdenWorldMapEliteLocations", 0, Domain::Bool),
    eden(
        EdenPref::WorldMapEliteProfessions,
        "EdenWorldMapEliteProfessions",
        crate::maps::world_map::elites::PROFESSIONS_ALL,
        Domain::Range(0, crate::maps::world_map::elites::PROFESSIONS_ALL),
    ),
    eden(
        EdenPref::WorldMapEliteCampaigns,
        "EdenWorldMapEliteCampaigns",
        crate::maps::world_map::elites::CAMPAIGNS_ALL,
        Domain::Range(0, crate::maps::world_map::elites::CAMPAIGNS_ALL),
    ),
    eden(EdenPref::WorldMapEliteHideCaptured, "EdenWorldMapEliteHideCaptured", 0, Domain::Bool),
    // `color_elite_icons_by_profession = true`,
    // `showing_all_outposts = false` (`WorldMapWidget.h`).
    eden(EdenPref::WorldMapEliteProfColours, "EdenWorldMapEliteProfColours", 1, Domain::Bool),
    eden(EdenPref::WorldMapShowAllAreas, "EdenWorldMapShowAllAreas", 0, Domain::Bool),
    // `highlight_locked_areas = false`,
    // `showing_all_quests = true`, `apply_quest_colors = false`
    // (`WorldMapWidget.cpp` `Settings`); the colours `crate::qol::colour`.
    eden(EdenPref::WorldMapHighlightLocked, "EdenWorldMapHighlightLocked", 0, Domain::Bool),
    colour(EdenPref::WorldMapLockedColour, "EdenWorldMapLockedColour"),
    eden(EdenPref::WorldMapAllQuests, "EdenWorldMapAllQuests", 1, Domain::Bool),
    eden(EdenPref::WorldMapToolboxLines, "EdenWorldMapToolboxLines", 0, Domain::Bool),
    eden(EdenPref::WorldMapQuestColours, "EdenWorldMapQuestColours", 0, Domain::Bool),
    colour(EdenPref::WorldMapQuestOtherColour, "EdenWorldMapQuestOtherColour"),
    colour(EdenPref::WorldMapQuestActiveColour, "EdenWorldMapQuestActiveColour"),
    // GWToolbox's `keep_current_quest_when_new_quest_added = false`; its
    // missing-info fetch has no setting (always).
    eden(EdenPref::QuestKeepCurrent, "EdenQuestKeepCurrent", 0, Domain::Bool),
    eden(EdenPref::QuestFetchMissing, "EdenQuestFetchMissing", 1, Domain::Bool),
    // GWToolbox's Alcohol widget, hidden by default
    // (`ToolboxUIElement::visible = false`), and its one setting.
    eden(EdenPref::AlcoholWidget, "EdenAlcoholWidget", 0, Domain::Bool),
    eden(EdenPref::AlcoholOnlyDrunk, "EdenAlcoholOnlyDrunk", 0, Domain::Bool),
    // GWToolbox's Pcons window (`crate::pcons`): hidden, every
    // pcon off, its delays' defaults and sliders, "Disable when not found" on.
    eden(EdenPref::PconsWindow, "EdenPconsWindow", 0, Domain::Bool),
    eden(EdenPref::PconsEnabled, "EdenPconsEnabled", 0, Domain::Range(0, crate::pcons::ALL_BITS)),
    eden(EdenPref::PconsDelay, "EdenPconsDelay", crate::pcons::DEFAULT_DELAY_MS, Domain::Range(crate::pcons::DELAY_MIN_MS, crate::pcons::DEFAULT_DELAY_MS)),
    eden(EdenPref::LunarsDelay, "EdenLunarsDelay", crate::pcons::DEFAULT_LUNAR_DELAY_MS, Domain::Range(crate::pcons::DELAY_MIN_MS, crate::pcons::LUNAR_DELAY_MAX_MS)),
    eden(EdenPref::PconsDisableNotFound, "EdenPconsDisableNotFound", 1, Domain::Bool),
    // The completion auto-disables, on as GWToolbox's.
    eden(EdenPref::PconsOffVanquish, "EdenPconsOffVanquish", 1, Domain::Bool),
    eden(EdenPref::PconsOffDungeon, "EdenPconsOffDungeon", 1, Domain::Bool),
    eden(EdenPref::PconsOffMission, "EdenPconsOffMission", 1, Domain::Bool),
    // GWToolbox's default, off.
    eden(EdenPref::PconsOffCinematic, "EdenPconsOffCinematic", 0, Domain::Bool),
    // The level-up button (the bar sets and clears it).
    f(flag::SHOW_SPEND_ATTRIBUTES, "ShowSpendAttributesButton", false),
    // The Weapon Sets dialog's four checks (`flag::WEAPON_SET_1`). The keys
    // are Eden's; CHAR, so per character once the character is known (the
    // `@` lines), a global line before that.
    f(flag::WEAPON_SET_1, "WeaponSet1", true),
    f(flag::WEAPON_SET_1 + 1, "WeaponSet2", true),
    f(flag::WEAPON_SET_1 + 2, "WeaponSet3", true),
    f(flag::WEAPON_SET_1 + 3, "WeaponSet4", true),
    // The Party Search window's shut groups and its languages' box; the keys
    // are Eden's, the defaults the client's.
    f(flag::PARTY_SEARCH_SHUT[0], "PartySearchShutHunting", false),
    f(flag::PARTY_SEARCH_SHUT[1], "PartySearchShutMission", false),
    f(flag::PARTY_SEARCH_SHUT[2], "PartySearchShutQuest", false),
    f(flag::PARTY_SEARCH_SHUT[3], "PartySearchShutTrade", false),
    f(flag::PARTY_SEARCH_SHUT[4], "PartySearchShutGuild", false),
    f(flag::PARTY_SEARCH_ALL_LANGUAGES, "PartySearchAllLanguages", false),
    // The merchant's bag selector (`flag::VENDOR_BAGS`); the keys are Eden's,
    // the defaults the client's.
    f(flag::VENDOR_BAGS[0], "VendorBag0", true),
    f(flag::VENDOR_BAGS[1], "VendorBag1", true),
    f(flag::VENDOR_BAGS[2], "VendorBag2", true),
    f(flag::VENDOR_BAGS[3], "VendorBag3", true),
    f(flag::VENDOR_BAGS[4], "VendorBag4", true),
    // GWToolbox's defaults (`GameSettings.h`; a widget's `visible`
    // is `ToolboxUIElement`'s `false`).
    eden(EdenPref::WindowTitle, "EdenWindowTitle", 1, Domain::Bool),
    eden(EdenPref::FlashZoning, "EdenFlashZoning", 0, Domain::Bool),
    eden(EdenPref::FlashCinematic, "EdenFlashCinematic", 1, Domain::Bool),
    eden(EdenPref::FlashTrade, "EdenFlashTrade", 1, Domain::Bool),
    eden(EdenPref::FlashNamePing, "EdenFlashNamePing", 1, Domain::Bool),
    eden(EdenPref::HealthWidget, "EdenHealthWidget", 0, Domain::Bool),
    eden(EdenPref::HealthHideOutpost, "EdenHealthHideOutpost", 0, Domain::Bool),
    eden(EdenPref::DistanceWidget, "EdenDistanceWidget", 0, Domain::Bool),
    eden(EdenPref::DistanceHideOutpost, "EdenDistanceHideOutpost", 0, Domain::Bool),
    eden(EdenPref::BlockFactionFloat, "EdenBlockFactionFloat", 0, Domain::Bool),
    eden(EdenPref::BlockXpFloat, "EdenBlockXpFloat", 0, Domain::Bool),
    eden(EdenPref::BlockZeroXpFloat, "EdenBlockZeroXpFloat", 1, Domain::Bool),
    eden(EdenPref::BlockZeroFloat, "EdenBlockZeroFloat", 0, Domain::Bool),
    eden(EdenPref::BlockDamageReceivedFloat, "EdenBlockDamageReceivedFloat", 0, Domain::Bool),
    eden(EdenPref::BlockDamageDealtFloat, "EdenBlockDamageDealtFloat", 0, Domain::Bool),
    eden(EdenPref::BlockHealReceivedFloat, "EdenBlockHealReceivedFloat", 0, Domain::Bool),
    eden(EdenPref::BlockHealGivenFloat, "EdenBlockHealGivenFloat", 0, Domain::Bool),
    eden(EdenPref::FriendLogin, "EdenFriendLogin", 1, Domain::Bool),
    eden(EdenPref::FriendLogout, "EdenFriendLogout", 0, Domain::Bool),
    eden(EdenPref::FriendJoinOutpost, "EdenFriendJoinOutpost", 1, Domain::Bool),
    eden(EdenPref::FriendLeaveOutpost, "EdenFriendLeaveOutpost", 0, Domain::Bool),
    eden(EdenPref::PlayerJoinParty, "EdenPlayerJoinParty", 0, Domain::Bool),
    eden(EdenPref::PlayerLeaveParty, "EdenPlayerLeaveParty", 0, Domain::Bool),
    eden(EdenPref::PlayerJoinOutpost, "EdenPlayerJoinOutpost", 0, Domain::Bool),
    eden(EdenPref::PlayerLeaveOutpost, "EdenPlayerLeaveOutpost", 0, Domain::Bool),
    eden(EdenPref::HideSkillDescExplorable, "EdenHideSkillDescExplorable", 0, Domain::Bool),
    eden(EdenPref::HideSkillDescOutpost, "EdenHideSkillDescOutpost", 0, Domain::Bool),
    // `ItemTooltipModule.h`, `ChatSettings.h`, `ClockWidget.h`,
    // `ResignLogModule.h`; the Notepad window hidden.
    eden(EdenPref::HideItemDescExplorable, "EdenHideItemDescExplorable", 0, Domain::Bool),
    eden(EdenPref::HideItemDescOutpost, "EdenHideItemDescOutpost", 0, Domain::Bool),
    eden(EdenPref::ChatTimestamp24h, "EdenChatTimestamp24h", 0, Domain::Bool),
    eden(EdenPref::ChatTimestampSeconds, "EdenChatTimestampSeconds", 0, Domain::Bool),
    eden(EdenPref::ClockWidget, "EdenClockWidget", 0, Domain::Bool),
    eden(EdenPref::ClockWidget24h, "EdenClockWidget24h", 1, Domain::Bool),
    eden(EdenPref::ClockWidgetSeconds, "EdenClockWidgetSeconds", 0, Domain::Bool),
    eden(EdenPref::HideStorePromo, "EdenHideStorePromo", 0, Domain::Bool),
    eden(EdenPref::LastToResign, "EdenLastToResign", 0, Domain::Bool),
    eden(EdenPref::Notepad, "EdenNotepad", 0, Domain::Bool),
    // `GameSettings.h` `show_amount_of_lockpicks_under_locked_chest_nametag`.
    eden(EdenPref::LockpickLine, "EdenLockpickLine", 0, Domain::Bool),
    // GWToolbox's defaults (`GameSettings.h`, `EnemyWindow.h`,
    // `BondsWidget.h`; windows and widgets start hidden).
    eden(EdenPref::CombineFloaters, "EdenCombineFloaters", 0, Domain::Bool),
    eden(EdenPref::HideKnownSkills, "EdenHideKnownSkills", 0, Domain::Bool),
    eden(EdenPref::EnemyWindow, "EdenEnemyWindow", 0, Domain::Bool),
    eden(EdenPref::EnemyLevel, "EdenEnemyLevel", 1, Domain::Bool),
    eden(EdenPref::EnemyLastSkill, "EdenEnemyLastSkill", 1, Domain::Bool),
    eden(EdenPref::Bonds, "EdenBonds", 0, Domain::Bool),
    eden(EdenPref::BondsClickDrop, "EdenBondsClickDrop", 1, Domain::Bool),
    eden(EdenPref::BondsAllies, "EdenBondsAllies", 1, Domain::Bool),
    eden(EdenPref::BondsHideOutpost, "EdenBondsHideOutpost", 0, Domain::Bool),
    // `InventoryManager.h`, `ExploitableCorpseWidget.h`,
    // `ChatFilter.h` defaults.
    eden(EdenPref::MerchantHideUnsellable, "EdenMerchantHideUnsellable", 0, Domain::Bool),
    eden(EdenPref::MerchantHideGolds, "EdenMerchantHideGolds", 0, Domain::Bool),
    eden(EdenPref::CorpseWidget, "EdenCorpseWidget", 0, Domain::Bool),
    eden(EdenPref::CorpseOnlyWithSkill, "EdenCorpseOnlyWithSkill", 1, Domain::Bool),
    eden(EdenPref::ChatHideSelfDropRare, "EdenChatHideSelfDropRare", 0, Domain::Bool),
    eden(EdenPref::ChatHideSelfDropCommon, "EdenChatHideSelfDropCommon", 0, Domain::Bool),
    eden(EdenPref::ChatHideAllyDropRare, "EdenChatHideAllyDropRare", 0, Domain::Bool),
    eden(EdenPref::ChatHideAllyDropCommon, "EdenChatHideAllyDropCommon", 0, Domain::Bool),
    eden(EdenPref::ChatHideAllyPickupRare, "EdenChatHideAllyPickupRare", 0, Domain::Bool),
    eden(EdenPref::ChatHideAllyPickupCommon, "EdenChatHideAllyPickupCommon", 0, Domain::Bool),
    eden(EdenPref::ChatHidePlayerPickupRare, "EdenChatHidePlayerPickupRare", 0, Domain::Bool),
    eden(EdenPref::ChatHidePlayerPickupCommon, "EdenChatHidePlayerPickupCommon", 0, Domain::Bool),
    eden(EdenPref::ChatHideGuildAnnouncement, "EdenChatHideGuildAnnouncement", 0, Domain::Bool),
    eden(EdenPref::ChatHideHoh, "EdenChatHideHoh", 0, Domain::Bool),
    eden(EdenPref::ChatHideFavor, "EdenChatHideFavor", 0, Domain::Bool),
    eden(EdenPref::ChatHidePlayingFor, "EdenChatHidePlayingFor", 0, Domain::Bool),
    eden(EdenPref::ChatHideTitle, "EdenChatHideTitle", 0, Domain::Bool),
    eden(EdenPref::ChatHideFaction, "EdenChatHideFaction", 0, Domain::Bool),
    eden(EdenPref::ChatHideItemCannotBeUsed, "EdenChatHideItemCannotBeUsed", 0, Domain::Bool),
    eden(EdenPref::ChatHideInvalidTarget, "EdenChatHideInvalidTarget", 0, Domain::Bool),
    eden(EdenPref::ChatHideInventoryFull, "EdenChatHideInventoryFull", 0, Domain::Bool),
    eden(EdenPref::ChatHideOpeningChests, "EdenChatHideOpeningChests", 0, Domain::Bool),
    eden(EdenPref::ChatHideAlreadyIdentified, "EdenChatHideAlreadyIdentified", 0, Domain::Bool),
    eden(EdenPref::ChatHideNotEnoughEnergy, "EdenChatHideNotEnoughEnergy", 0, Domain::Bool),
    eden(EdenPref::ChatHideSkillPoints, "EdenChatHideSkillPoints", 0, Domain::Bool),
    eden(EdenPref::ChatHidePvp, "EdenChatHidePvp", 1, Domain::Bool),
    eden(EdenPref::ChatHideNineRings, "EdenChatHideNineRings", 1, Domain::Bool),
    eden(EdenPref::ChatHideLunars, "EdenChatHideLunars", 1, Domain::Bool),
    eden(EdenPref::ChatHideChallenge, "EdenChatHideChallenge", 0, Domain::Bool),
    eden(EdenPref::ChatHideNoOneHears, "EdenChatHideNoOneHears", 1, Domain::Bool),
    eden(EdenPref::ChatHideAway, "EdenChatHideAway", 0, Domain::Bool),
    eden(EdenPref::ChatHideSalvage, "EdenChatHideSalvage", 0, Domain::Bool),
    eden(EdenPref::ChatHideAshes, "EdenChatHideAshes", 0, Domain::Bool),
    eden(EdenPref::ChatHideTargetingMine, "EdenChatHideTargetingMine", 0, Domain::Bool),
    eden(EdenPref::ChatHideTargetingOthers, "EdenChatHideTargetingOthers", 0, Domain::Bool),
    // `ChatFilter.h` 46.
    eden(EdenPref::ChatBlockInactiveChannels, "EdenChatBlockInactiveChannels", 0, Domain::Bool),
    // The Ctrl+click prints (`HealthWidget.h` 33, `TimerWidget.h`
    // 37, `PartyDamage.h` 59 off; `PartyStatisticsWindow.h` 19 on).
    eden(EdenPref::HealthClickPrint, "EdenHealthClickPrint", 0, Domain::Bool),
    eden(EdenPref::TimerClickPrint, "EdenTimerClickPrint", 0, Domain::Bool),
    eden(EdenPref::DamageClickPrint, "EdenDamageClickPrint", 0, Domain::Bool),
    eden(EdenPref::SkillStatsClickPrint, "EdenSkillStatsClickPrint", 1, Domain::Bool),
    // `ItemDrops.h` (`track_drops`), the Drop Tracker window
    // hidden (`ToolboxUIElement::visible`), `Obfuscator.h`.
    eden(EdenPref::DropTracking, "EdenDropTracking", 0, Domain::Bool),
    eden(EdenPref::DropTrackerWindow, "EdenDropTrackerWindow", 0, Domain::Bool),
    eden(EdenPref::HideNames, "EdenHideNames", 0, Domain::Bool),
    // GWToolbox's default (`rename_friends_to_alias = true`).
    eden(EdenPref::HideNamesFriends, "EdenHideNamesFriends", 1, Domain::Bool),
    eden(EdenPref::HideNamesOthers, "EdenHideNamesOthers", 0, Domain::Bool),
    eden(EdenPref::HideNamesSelf, "EdenHideNamesSelf", 0, Domain::Bool),
    // `GameSettings.h` 93–95.
    eden(EdenPref::StorageCtrlClick, "EdenStorageCtrlClick", 0, Domain::Bool),
    eden(EdenPref::StorageToCurrentPane, "EdenStorageToCurrentPane", 1, Domain::Bool),
    eden(EdenPref::StorageMaterialsToCurrentPane, "EdenStorageMaterialsToCurrentPane", 0, Domain::Bool),
    // `InventoryManager.h` 73, `GameSettings.h` 66, the Builds
    // windows hidden (`ToolboxUIElement::visible`).
    eden(EdenPref::MerchantHideWeaponSets, "EdenMerchantHideWeaponSets", 0, Domain::Bool),
    eden(EdenPref::LazyChestLooting, "EdenLazyChestLooting", 0, Domain::Bool),
    eden(EdenPref::BuildsWindow, "EdenBuildsWindow", 0, Domain::Bool),
    eden(EdenPref::HeroBuildsWindow, "EdenHeroBuildsWindow", 0, Domain::Bool),
    // `RerollWindow` hidden, `RerollWindow::Settings`' two
    // follow-ups on (`RerollWindow.h`).
    eden(EdenPref::RerollWindow, "EdenRerollWindow", 0, Domain::Bool),
    // The Armory, hidden.
    eden(EdenPref::ArmoryWindow, "EdenArmoryWindow", 0, Domain::Bool),
    eden(EdenPref::RerollTravelBack, "EdenRerollTravelBack", 1, Domain::Bool),
    eden(EdenPref::RerollRejoinParty, "EdenRerollRejoinParty", 1, Domain::Bool),
    // `GameSettings.h` 124.
    eden(EdenPref::CollectorsEditionEmotes, "EdenCollectorsEditionEmotes", 1, Domain::Bool),
    // `PartyWindowModule.h` 21.
    eden(EdenPref::PartySpecialNpcs, "EdenPartySpecialNpcs", 1, Domain::Bool),
    // `PartyWindowModule.h` 22-24 (each off).
    eden(EdenPref::PartyPlayerNumbers, "EdenPartyPlayerNumbers", 0, Domain::Bool),
    eden(EdenPref::PartyEliteSummons, "EdenPartyEliteSummons", 0, Domain::Bool),
    eden(EdenPref::PartyRemoveDeadImperials, "EdenPartyRemoveDeadImperials", 0, Domain::Bool),
    // `ObserverModule.h` `Settings`, the window hidden
    // (`ToolboxUIElement::visible`).
    eden(EdenPref::ObserverModule, "EdenObserverModule", 0, Domain::Bool),
    eden(EdenPref::ObserverExplorable, "EdenObserverExplorable", 0, Domain::Bool),
    eden(EdenPref::ObserverPartyWindow, "EdenObserverPartyWindow", 0, Domain::Bool),
    // `ObserverPlayerWindow`, `ObserverTargetWindow` hidden
    // (`ToolboxUIElement::visible`).
    eden(EdenPref::ObserverPlayerWindow, "EdenObserverPlayerWindow", 0, Domain::Bool),
    eden(EdenPref::ObserverTargetWindow, "EdenObserverTargetWindow", 0, Domain::Bool),
    // `ObserverExportWindow` hidden (`ToolboxUIElement::visible`).
    eden(EdenPref::ObserverExportWindow, "EdenObserverExportWindow", 0, Domain::Bool),
    // `TargetInfoWindow` hidden; `auto_hide` on.
    eden(EdenPref::TargetInfoWindow, "EdenTargetInfoWindow", 0, Domain::Bool),
    eden(EdenPref::TargetInfoAutoHide, "EdenTargetInfoAutoHide", 1, Domain::Bool),
    // `InfoWindow` hidden; its `Settings` (all on).
    eden(EdenPref::InfoWindow, "EdenInfoWindow", 0, Domain::Bool),
    eden(EdenPref::InfoShowPlayer, "EdenInfoShowPlayer", 1, Domain::Bool),
    eden(EdenPref::InfoShowTarget, "EdenInfoShowTarget", 1, Domain::Bool),
    eden(EdenPref::InfoShowMap, "EdenInfoShowMap", 1, Domain::Bool),
    eden(EdenPref::InfoShowDialog, "EdenInfoShowDialog", 1, Domain::Bool),
    eden(EdenPref::InfoShowMobcount, "EdenInfoShowMobcount", 1, Domain::Bool),
    eden(EdenPref::InfoShowItem, "EdenInfoShowItem", 1, Domain::Bool),
    eden(EdenPref::InfoShowQuest, "EdenInfoShowQuest", 1, Domain::Bool),
    eden(EdenPref::InfoShowResignlog, "EdenInfoShowResignlog", 1, Domain::Bool),
    // `show_widgets`, `show_open_chest` (both on).
    eden(EdenPref::InfoShowWidgets, "EdenInfoShowWidgets", 1, Domain::Bool),
    eden(EdenPref::InfoShowOpenChest, "EdenInfoShowOpenChest", 1, Domain::Bool),
    // `show_salvage_info = true` (`ItemTooltipModule.cpp` 49).
    eden(EdenPref::ShowSalvageInfo, "EdenShowSalvageInfo", 1, Domain::Bool),
    // `show_account_inventory = false` (`ItemTooltipModule.cpp`).
    eden(EdenPref::ShowAccountInventory, "EdenShowAccountInventory", 0, Domain::Bool),
    // `GameSettings.h` 88, 108–113 (all off; delay 10);
    // `remember_online_status` off by Eden's rule (GWToolbox's on).
    eden(EdenPref::TickIsToggle, "EdenTickIsToggle", 0, Domain::Bool),
    eden(EdenPref::AutoAcceptInvites, "EdenAutoAcceptInvites", 0, Domain::Bool),
    eden(EdenPref::AutoAcceptJoinRequests, "EdenAutoAcceptJoinRequests", 0, Domain::Bool),
    eden(EdenPref::AutoAcceptFriends, "EdenAutoAcceptFriends", 0, Domain::Bool),
    eden(EdenPref::AutoAcceptGuild, "EdenAutoAcceptGuild", 0, Domain::Bool),
    eden(EdenPref::AutoAcceptAlliance, "EdenAutoAcceptAlliance", 0, Domain::Bool),
    eden(EdenPref::AutoSetAway, "EdenAutoSetAway", 0, Domain::Bool),
    eden(
        EdenPref::AutoSetAwayDelay,
        "EdenAutoSetAwayDelay",
        crate::qol::social::AWAY_DELAY_DEFAULT_MINUTES,
        Domain::Range(
            crate::qol::social::AWAY_DELAY_MINUTES.0,
            crate::qol::social::AWAY_DELAY_MINUTES.1,
        ),
    ),
    eden(EdenPref::AutoSetOnline, "EdenAutoSetOnline", 0, Domain::Bool),
    eden(EdenPref::RememberOnlineStatus, "EdenRememberOnlineStatus", 0, Domain::Bool),
    eden(EdenPref::SkipGoldSellConfirm, "EdenSkipGoldSellConfirm", 0, Domain::Bool),
    eden(EdenPref::ClearChatOnHide, "EdenClearChatOnHide", 0, Domain::Bool),
    // `ChatSettings.h` default off.
    eden(EdenPref::NpcBubblesAsChat, "EdenNpcBubblesAsChat", 0, Domain::Bool),
    // `ChatSettings.h` default off.
    eden(EdenPref::NpcDialogToEmote, "EdenNpcDialogToEmote", 0, Domain::Bool),
    // `ChatSettings.h` default off.
    eden(EdenPref::WhisperEchoToWhisper, "EdenWhisperEchoToWhisper", 0, Domain::Bool),
    // Off as the client opens the template (`ChatSettings.h` `openlinks`: on).
    eden(EdenPref::ChatOpenLinks, "EdenChatOpenLinks", 0, Domain::Bool),
    eden(EdenPref::FocusLaunch, "EdenFocusLaunch", 1, Domain::Bool),
    eden(EdenPref::FocusZoning, "EdenFocusZoning", 0, Domain::Bool),
    eden(EdenPref::FocusTrade, "EdenFocusTrade", 0, Domain::Bool),
    eden(EdenPref::ServerInfoWidget, "EdenServerInfoWidget", 0, Domain::Bool),
    eden(EdenPref::HotkeysWindow, "EdenHotkeysWindow", 0, Domain::Bool),
    eden(EdenPref::HotkeyAutoTriggers, "EdenHotkeyAutoTriggers", 0, Domain::Bool),
    eden(EdenPref::WidgetsUnlocked, "EdenWidgetsUnlocked", 0, Domain::Bool),
    eden(EdenPref::EnemyRange, "EdenEnemyRange", crate::qol::enemies::RANGE_DEFAULT, Domain::Range(0, crate::qol::enemies::RANGE_MAX)),
    eden(EdenPref::EnemyHpPercent, "EdenEnemyHpPercent", crate::qol::enemies::HP_PERCENT_DEFAULT, Domain::Range(0, crate::qol::enemies::HP_PERCENT_MAX)),
    eden(EdenPref::EnemyLastSkillMs, "EdenEnemyLastSkillMs", crate::qol::enemies::LAST_SKILL_MS_DEFAULT, Domain::Range(0, crate::qol::enemies::LAST_SKILL_MS_MAX)),
    eden(EdenPref::CorpseRange, "EdenCorpseRange", crate::qol::corpses::RANGE_DEFAULT, Domain::Range(0, crate::qol::corpses::RANGE_MAX)),
    eden(
        EdenPref::HighPriceThreshold,
        "EdenHighPriceThreshold",
        crate::qol::trader_quotes::HIGH_PRICE_THRESHOLD,
        Domain::Range(
            crate::qol::trader_quotes::HIGH_PRICE_RANGE[0],
            crate::qol::trader_quotes::HIGH_PRICE_RANGE[1],
        ),
    ),
    row(EdenPref::BondsOffset, "EdenBondsOffset", crate::qol::bonds::USER_OFFSET_ROW),
    row(EdenPref::PconsPerRow, "EdenPconsPerRow", crate::pcons::ITEMS_PER_ROW),
    row(EdenPref::PconsSize, "EdenPconsSize", crate::pcons::CELL_SIZE_PX),
    row(EdenPref::DamageWidth, "EdenDamageWidth", crate::party_damage::WIDTH_PX_ROW),
    row(EdenPref::DamageTimeout, "EdenDamageTimeout", crate::party_damage::RECENT_MS_ROW),
    // `MouseFix.h` `cursor_size` 32, `SliderInt` 16–64 (`MouseFix.cpp` 517).
    row(EdenPref::CursorSize, "EdenCursorSize", [32, 16, 64]),
    // The widgets' text sizes (`crate::qol::text_size`).
    size(EdenPref::HealthTextHeader, "EdenHealthTextHeader", 0),
    size(EdenPref::HealthTextPercent, "EdenHealthTextPercent", 1),
    size(EdenPref::HealthTextAbsolute, "EdenHealthTextAbsolute", 2),
    size(EdenPref::DistanceTextHeader, "EdenDistanceTextHeader", 3),
    size(EdenPref::DistanceTextPercent, "EdenDistanceTextPercent", 4),
    size(EdenPref::DistanceTextAbsolute, "EdenDistanceTextAbsolute", 5),
    size(EdenPref::TimerTextSize, "EdenTimerTextSize", 6),
    size(EdenPref::TimerExtraTextSize, "EdenTimerExtraTextSize", 7),
    size(EdenPref::LatencyTextSize, "EdenLatencyTextSize", 8),
    size(EdenPref::CorpsesTextSize, "EdenCorpsesTextSize", 9),
    size(EdenPref::NotepadTextSize, "EdenNotepadTextSize", 10),
    size(EdenPref::EffectsTextSize, "EdenEffectsTextSize", 11),
    // GWToolbox's main window (`MainWindow.h` 8, 25–29) and
    // each window's `show_menubutton` (`crate::qol::main_window::WINDOWS`).
    // Closed by default (GWToolbox opens it); a saved value wins.
    eden(EdenPref::MainWindow, "EdenMainWindow", 0, Domain::Bool),
    eden(EdenPref::MainWindowOnePanel, "EdenMainWindowOnePanel", 0, Domain::Bool),
    eden(EdenPref::MainWindowIcons, "EdenMainWindowIcons", 1, Domain::Bool),
    eden(EdenPref::MainWindowCentre, "EdenMainWindowCentre", 0, Domain::Bool),
    // (OURS): half the button.
    eden(EdenPref::BreakoutSnap, "EdenBreakoutSnap", 2, Domain::Range(2, 4)),
    // `lock_breakout_button` (off).
    shown_in_main(EdenPref::MainShowPcons, "EdenMainShowPcons"),
    shown_in_main(EdenPref::MainShowHotkeys, "EdenMainShowHotkeys"),
    shown_in_main(EdenPref::MainShowBuilds, "EdenMainShowBuilds"),
    shown_in_main(EdenPref::MainShowHeroBuilds, "EdenMainShowHeroBuilds"),
    shown_in_main(EdenPref::MainShowTravel, "EdenMainShowTravel"),
    shown_in_main(EdenPref::MainShowNotepad, "EdenMainShowNotepad"),
    shown_in_main(EdenPref::MainShowObjectives, "EdenMainShowObjectives"),
    shown_in_main(EdenPref::MainShowDailyQuests, "EdenMainShowDailyQuests"),
    shown_in_main(EdenPref::MainShowAccountInv, "EdenMainShowAccountInv"),
    shown_in_main(EdenPref::MainShowCompletion, "EdenMainShowCompletion"),
    shown_in_main(EdenPref::MainShowDropTracker, "EdenMainShowDropTracker"),
    shown_in_main(EdenPref::MainShowEnemies, "EdenMainShowEnemies"),
    shown_in_main(EdenPref::MainShowObserverExport, "EdenMainShowObserverExport"),
    shown_in_main(EdenPref::MainShowObserverParties, "EdenMainShowObserverParties"),
    shown_in_main(EdenPref::MainShowObserverPlayer, "EdenMainShowObserverPlayer"),
    shown_in_main(EdenPref::MainShowObserverTarget, "EdenMainShowObserverTarget"),
    shown_in_main(EdenPref::MainShowTargetInfo, "EdenMainShowTargetInfo"),
    shown_in_main(EdenPref::MainShowInfo, "EdenMainShowInfo"),
    shown_in_main(EdenPref::MainShowPartySearch, "EdenMainShowPartySearch"),
    shown_in_main(EdenPref::MainShowPartyStats, "EdenMainShowPartyStats"),
    shown_in_main(EdenPref::MainShowReroll, "EdenMainShowReroll"),
    shown_in_main(EdenPref::MainShowArmory, "EdenMainShowArmory"),
    shown_in_main(EdenPref::MainShowTrade, "EdenMainShowTrade"),
    shown_in_main(EdenPref::MainShowDamage, "EdenMainShowDamage"),
    shown_in_main(EdenPref::MainShowSettings, "EdenMainShowSettings"),
    shown_in_main(EdenPref::MainShowMarket, "EdenMainShowMarket"),
    shown_in_main(EdenPref::MainShowMaterialPrices, "EdenMainShowMaterialPrices"),
    // Each window's "Show breakout button", off.
    eden(EdenPref::BreakoutPcons, "EdenBreakoutPcons", 0, Domain::Bool),
    eden(EdenPref::BreakoutHotkeys, "EdenBreakoutHotkeys", 0, Domain::Bool),
    eden(EdenPref::BreakoutBuilds, "EdenBreakoutBuilds", 0, Domain::Bool),
    eden(EdenPref::BreakoutHeroBuilds, "EdenBreakoutHeroBuilds", 0, Domain::Bool),
    eden(EdenPref::BreakoutTravel, "EdenBreakoutTravel", 0, Domain::Bool),
    eden(EdenPref::BreakoutNotepad, "EdenBreakoutNotepad", 0, Domain::Bool),
    eden(EdenPref::BreakoutObjectives, "EdenBreakoutObjectives", 0, Domain::Bool),
    eden(EdenPref::BreakoutDailyQuests, "EdenBreakoutDailyQuests", 0, Domain::Bool),
    eden(EdenPref::BreakoutAccountInv, "EdenBreakoutAccountInv", 0, Domain::Bool),
    eden(EdenPref::BreakoutCompletion, "EdenBreakoutCompletion", 0, Domain::Bool),
    eden(EdenPref::BreakoutDropTracker, "EdenBreakoutDropTracker", 0, Domain::Bool),
    eden(EdenPref::BreakoutEnemies, "EdenBreakoutEnemies", 0, Domain::Bool),
    eden(EdenPref::BreakoutObserverExport, "EdenBreakoutObserverExport", 0, Domain::Bool),
    eden(EdenPref::BreakoutObserverParties, "EdenBreakoutObserverParties", 0, Domain::Bool),
    eden(EdenPref::BreakoutObserverPlayer, "EdenBreakoutObserverPlayer", 0, Domain::Bool),
    eden(EdenPref::BreakoutObserverTarget, "EdenBreakoutObserverTarget", 0, Domain::Bool),
    eden(EdenPref::BreakoutTargetInfo, "EdenBreakoutTargetInfo", 0, Domain::Bool),
    eden(EdenPref::BreakoutInfo, "EdenBreakoutInfo", 0, Domain::Bool),
    eden(EdenPref::BreakoutPartySearch, "EdenBreakoutPartySearch", 0, Domain::Bool),
    eden(EdenPref::BreakoutPartyStats, "EdenBreakoutPartyStats", 0, Domain::Bool),
    eden(EdenPref::BreakoutReroll, "EdenBreakoutReroll", 0, Domain::Bool),
    eden(EdenPref::BreakoutArmory, "EdenBreakoutArmory", 0, Domain::Bool),
    eden(EdenPref::BreakoutTrade, "EdenBreakoutTrade", 0, Domain::Bool),
    eden(EdenPref::BreakoutDamage, "EdenBreakoutDamage", 0, Domain::Bool),
    eden(EdenPref::BreakoutSettings, "EdenBreakoutSettings", 0, Domain::Bool),
    eden(EdenPref::BreakoutMarket, "EdenBreakoutMarket", 0, Domain::Bool),
    eden(EdenPref::BreakoutMaterialPrices, "EdenBreakoutMaterialPrices", 0, Domain::Bool),
    eden(EdenPref::BreakoutHealth, "EdenBreakoutHealth", 0, Domain::Bool),
    eden(EdenPref::BreakoutDistance, "EdenBreakoutDistance", 0, Domain::Bool),
    eden(EdenPref::BreakoutCorpses, "EdenBreakoutCorpses", 0, Domain::Bool),
    eden(EdenPref::BreakoutServerInfo, "EdenBreakoutServerInfo", 0, Domain::Bool),
    eden(EdenPref::BreakoutClock, "EdenBreakoutClock", 0, Domain::Bool),
    eden(EdenPref::BreakoutTimer, "EdenBreakoutTimer", 0, Domain::Bool),
    eden(EdenPref::BreakoutLatency, "EdenBreakoutLatency", 0, Domain::Bool),
    eden(EdenPref::BreakoutVanquish, "EdenBreakoutVanquish", 0, Domain::Bool),
    eden(EdenPref::BreakoutFavor, "EdenBreakoutFavor", 0, Domain::Bool),
    eden(EdenPref::BreakoutTitleTracker, "EdenBreakoutTitleTracker", 0, Domain::Bool),
    eden(EdenPref::BreakoutAlcohol, "EdenBreakoutAlcohol", 0, Domain::Bool),
    eden(EdenPref::BreakoutBonds, "EdenBreakoutBonds", 0, Domain::Bool),
    // `BountyKillTrackerWidget.h` (a widget, hidden).
    eden(EdenPref::BountyKillTracker, "EdenBountyKillTracker", 0, Domain::Bool),
    row(EdenPref::BountyKillTextSize, "EdenBountyKillTextSize", BOUNTY_TEXT_PX),
    eden(EdenPref::BreakoutBountyKills, "EdenBreakoutBountyKills", 0, Domain::Bool),
    // `BountyKillTrackerWidget.h` 27-29.
    colour(EdenPref::BountyKillColourText, "EdenBountyKillColourText"),
    colour(EdenPref::BountyKillColourShadow, "EdenBountyKillColourShadow"),
    colour(EdenPref::BountyKillColourBackground, "EdenBountyKillColourBackground"),
    // `PacketLoggerWindow.h` (a window, hidden; `Settings` 27-33).
    eden(EdenPref::PacketLoggerWindow, "EdenPacketLoggerWindow", 0, Domain::Bool),
    shown_in_main(EdenPref::MainShowPacketLogger, "EdenMainShowPacketLogger"),
    eden(EdenPref::BreakoutPacketLogger, "EdenBreakoutPacketLogger", 0, Domain::Bool),
    eden(EdenPref::PacketLoggerTimestamp, "EdenPacketLoggerTimestamp", 0, Domain::Set(&[0, 1, 2])),
    eden(EdenPref::PacketLoggerShowHours, "EdenPacketLoggerShowHours", 1, Domain::Bool),
    eden(EdenPref::PacketLoggerShowMinutes, "EdenPacketLoggerShowMinutes", 1, Domain::Bool),
    eden(EdenPref::PacketLoggerShowSeconds, "EdenPacketLoggerShowSeconds", 1, Domain::Bool),
    eden(EdenPref::PacketLoggerShowMillis, "EdenPacketLoggerShowMillis", 1, Domain::Bool),
    // `StringDecoderWindow.h` (a window, hidden; no settings).
    eden(EdenPref::StringDecoderWindow, "EdenStringDecoderWindow", 0, Domain::Bool),
    shown_in_main(EdenPref::MainShowStringDecoder, "EdenMainShowStringDecoder"),
    eden(EdenPref::BreakoutStringDecoder, "EdenBreakoutStringDecoder", 0, Domain::Bool),
    // `PerformanceWindow.h` (a window, hidden; `Settings` 14-17).
    eden(EdenPref::PerformanceWindow, "EdenPerformanceWindow", 0, Domain::Bool),
    shown_in_main(EdenPref::MainShowPerformance, "EdenMainShowPerformance"),
    eden(EdenPref::BreakoutPerformance, "EdenBreakoutPerformance", 0, Domain::Bool),
    eden(
        EdenPref::PerformanceSlowThreshold,
        "EdenPerformanceSlowThreshold",
        crate::qol::performance::SLOW_THRESHOLD_US,
        Domain::Range(0, crate::qol::performance::SLOW_THRESHOLD_MAX_US),
    ),
    eden(EdenPref::PerformanceStreamCsv, "EdenPerformanceStreamCsv", 0, Domain::Bool),
    // `SkillListingWindow.h` (a window, hidden; no settings).
    eden(EdenPref::SkillListWindow, "EdenSkillListWindow", 0, Domain::Bool),
    shown_in_main(EdenPref::MainShowSkillList, "EdenMainShowSkillList"),
    eden(EdenPref::BreakoutSkillList, "EdenBreakoutSkillList", 0, Domain::Bool),
    // `DoorMonitorWindow.h` (a window, hidden; no settings).
    eden(EdenPref::DoorMonitorWindow, "EdenDoorMonitorWindow", 0, Domain::Bool),
    shown_in_main(EdenPref::MainShowDoorMonitor, "EdenMainShowDoorMonitor"),
    eden(EdenPref::BreakoutDoorMonitor, "EdenBreakoutDoorMonitor", 0, Domain::Bool),
    // `GuildWarsPreferencesWindow.h` (a window, hidden; no settings).
    eden(EdenPref::GamePreferencesWindow, "EdenGwPreferencesWindow", 0, Domain::Bool),
    shown_in_main(EdenPref::MainShowGamePreferences, "EdenMainShowGwPreferences"),
    eden(EdenPref::BreakoutGamePreferences, "EdenBreakoutGwPreferences", 0, Domain::Bool),
    // OURS, on.
    eden(EdenPref::WorldMapWheelZoom, "EdenWorldMapWheelZoom", 1, Domain::Bool),
    // OURS, off (full resolution, today's picture).
    eden(EdenPref::ShadowFarHalf, "EdenShadowFarHalf", 0, Domain::Bool),
    // OURS, off: the client has neither.
    eden(EdenPref::ShadowTransmit, "EdenShadowTransmit", 0, Domain::Bool),
    eden(EdenPref::ContactShadows, "EdenContactShadows", 0, Domain::Bool),
    // OURS, on: the client's water has neither.
    eden(EdenPref::WaterDepth, "EdenWaterDepth", 1, Domain::Bool),
    // OURS, off: the client has no weather that lays snow.
    eden(EdenPref::SnowGlint, "EdenSnowGlint", 0, Domain::Bool),
    // Off, as GWToolbox's windows start.
    eden(EdenPref::AgentAppearanceWindow, "EdenAgentAppearanceWindow", 0, Domain::Bool),
    row(EdenPref::HealthBarWidth, "EdenHealthBarWidth", crate::char_bar::SIZE_PERCENT_ROW),
    row(EdenPref::HealthBarHeight, "EdenHealthBarHeight", crate::char_bar::SIZE_PERCENT_ROW),
    // Off, as GWToolbox's settings start.
    eden(EdenPref::HotkeysActiveInHeader, "EdenHotkeysActiveInHeader", 0, Domain::Bool),
    eden(EdenPref::HotkeysRunInHeader, "EdenHotkeysRunInHeader", 0, Domain::Bool),
    // The Agent Appearance defaults block, GWToolbox's
    // defaults (`crate::qol::agent_appearance::defaults`, `d` below).
    eden(EdenPref::AppearanceDefaultSize, "EdenAppearanceDefaultSize", d::SIZE, Domain::Range(d::SIZE_RANGE.0, d::SIZE_RANGE.1)),
    eden(EdenPref::AppearanceDefaultShape, "EdenAppearanceDefaultShape", d::SHAPE, Domain::Range(0, 4)),
    eden(EdenPref::AppearanceDefaultColour, "EdenAppearanceDefaultColour", d::COLOR, Domain::Range(0, u32::MAX)),
    eden(EdenPref::AppearanceAgentBorder, "EdenAppearanceAgentBorder", d::AGENT_BORDER, Domain::Range(0, d::BORDER_MAX)),
    eden(EdenPref::AppearanceTargetBorder, "EdenAppearanceTargetBorder", d::TARGET_BORDER, Domain::Range(0, d::BORDER_MAX)),
    eden(EdenPref::AppearanceAgentModifier, "EdenAppearanceAgentModifier", d::AGENT_MODIFIER, Domain::Range(0, u32::MAX)),
    eden(EdenPref::AppearanceDamagedModifier, "EdenAppearanceDamagedModifier", d::DAMAGED_MODIFIER, Domain::Range(0, u32::MAX)),
    eden(EdenPref::AppearanceCircleFilled, "EdenAppearanceCircleFilled", d::CIRCLE_FILLED, Domain::Bool),
    eden(EdenPref::AppearanceCircleLine, "EdenAppearanceCircleLine", d::CIRCLE_LINE, Domain::Range(0, d::BORDER_MAX)),
    // GWToolbox's `enforce` starts on, but its
    // window module starts off (`ToolboxSettings.cpp` 261); Eden has no
    // module switch, so the box carries the opt-in: off.
    eden(EdenPref::PlaystyleEnforce, "EdenPlaystyleEnforce", 0, Domain::Bool),
    // GWToolbox's `CameraUnlockModule` defaults.
    eden(EdenPref::FreeCamSmoothing, "EdenFreeCamSmoothing", 0, Domain::Bool),
    eden(
        EdenPref::CameraRotationMultiplier,
        "EdenCameraRotationMultiplier",
        crate::walk::camera::ROTATION_MULTIPLIER_PERCENT,
        Domain::Range(
            crate::walk::camera::ROTATION_MULTIPLIER_RANGE.0,
            crate::walk::camera::ROTATION_MULTIPLIER_RANGE.1,
        ),
    ),
    eden(EdenPref::FreeCamSpeed, "EdenFreeCamSpeed", 1000, Domain::Range(crate::walk::camera::FREE_CAM_SPEED_RANGE.0, crate::walk::camera::FREE_CAM_SPEED_RANGE.1)),
    eden(EdenPref::CameraMaxDistance, "EdenCameraMaxDistance", 900, Domain::Range(crate::walk::camera::MAX_DISTANCE_RANGE.0, crate::walk::camera::MAX_DISTANCE_RANGE.1)),
    // `PathfindingWindow`'s navmesh overlay, off as GWToolbox's.
    eden(EdenPref::NavmeshOverlay, "EdenNavmeshOverlay", 0, Domain::Bool),
    eden(
        EdenPref::NavmeshSampleSpacing,
        "EdenNavmeshSampleSpacing",
        crate::navmesh_overlay::SPACING_DEFAULT,
        Domain::Range(
            crate::navmesh_overlay::SPACING_RANGE.0,
            crate::navmesh_overlay::SPACING_RANGE.1,
        ),
    ),
    colour(EdenPref::NavmeshWallColour, "EdenNavmeshWallColour"),
    colour(EdenPref::NavmeshWallColourHi, "EdenNavmeshWallColourHi"),
    colour(EdenPref::NavmeshConnectionColour, "EdenNavmeshConnectionColour"),
    colour(EdenPref::NavmeshConnectionColourHi, "EdenNavmeshConnectionColourHi"),
    // `navmesh_world_map_line_width` (`LineWidth{}`: 1 pixel).
    eden(EdenPref::NavmeshWorldWidth, "EdenNavmeshWorldWidth", 1.0_f32.to_bits(), LINE_WIDTH_DOMAIN),
    eden(EdenPref::NavmeshWorldWidthPixels, "EdenNavmeshWorldWidthPixels", 1, Domain::Bool),
    // Off, as GWToolbox's.
    eden(EdenPref::CameraNoSmoothingPad, "EdenCameraNoSmoothingPad", 0, Domain::Bool),
    // Off, as GWToolbox's windows start.
    eden(EdenPref::FactionLeaderboardWindow, "EdenFactionLeaderboardWindow", 0, Domain::Bool),
    // `SkillRangeRingsModule.cpp` 32-40; the module
    // is off (`ToolboxSettings.cpp` 211).
    eden(EdenPref::SkillRingsEnabled, "EdenSkillRingsEnabled", 0, Domain::Bool),
    eden(EdenPref::SkillRingsAtTarget, "EdenSkillRingsAtTarget", 1, Domain::Bool),
    eden(
        EdenPref::SkillRingsDistance,
        "EdenSkillRingsDistance",
        crate::skill_rings::DISTANCE_DEFAULT,
        Domain::Range(
            crate::skill_rings::DISTANCE_RANGE.0,
            crate::skill_rings::DISTANCE_RANGE.1,
        ),
    ),
    eden(
        EdenPref::SkillRingsThickness,
        "EdenSkillRingsThickness",
        crate::skill_rings::THICKNESS_DEFAULT,
        Domain::Range(
            crate::skill_rings::THICKNESS_RANGE.0,
            crate::skill_rings::THICKNESS_RANGE.1,
        ),
    ),
    eden(EdenPref::SkillRingsOpacity, "EdenSkillRingsOpacity", crate::skill_rings::OPACITY_DEFAULT, Domain::Range(0, 100)),
    eden(EdenPref::SkillRingsLift, "EdenSkillRingsLift", crate::skill_rings::LIFT_DEFAULT, Domain::Range(crate::skill_rings::LIFT_RANGE.0, crate::skill_rings::LIFT_RANGE.1)),
    colour(EdenPref::SkillRingsAoeColour, "EdenSkillRingsAoeColour"),
    colour(EdenPref::SkillRingsEarshotColour, "EdenSkillRingsEarshotColour"),
    colour(EdenPref::SkillRingsEffectColour, "EdenSkillRingsEffectColour"),
    // `DangerRingsModule.cpp` 25-31; the module is
    // optional (off).
    eden(EdenPref::DangerRingsEnabled, "EdenDangerRingsEnabled", 0, Domain::Bool),
    eden(
        EdenPref::DangerRingsDistance,
        "EdenDangerRingsDistance",
        crate::danger_rings::DISTANCE_DEFAULT,
        Domain::Range(
            crate::danger_rings::DISTANCE_RANGE.0,
            crate::danger_rings::DISTANCE_RANGE.1,
        ),
    ),
    eden(
        EdenPref::DangerRingsThickness,
        "EdenDangerRingsThickness",
        crate::danger_rings::THICKNESS_DEFAULT,
        Domain::Range(
            crate::danger_rings::THICKNESS_RANGE.0,
            crate::danger_rings::THICKNESS_RANGE.1,
        ),
    ),
    eden(EdenPref::DangerRingsRimOpacity, "EdenDangerRingsRimOpacity", crate::danger_rings::RIM_DEFAULT, Domain::Range(0, 100)),
    eden(EdenPref::DangerRingsFillOpacity, "EdenDangerRingsFillOpacity", crate::danger_rings::FILL_DEFAULT, Domain::Range(0, 100)),
    eden(EdenPref::DangerRingsLift, "EdenDangerRingsLift", crate::danger_rings::LIFT_DEFAULT, Domain::Range(crate::danger_rings::LIFT_RANGE.0, crate::danger_rings::LIFT_RANGE.1)),
    eden(
        EdenPref::DangerRingsPulse,
        "EdenDangerRingsPulse",
        crate::danger_rings::PULSE_DEFAULT,
        Domain::Range(
            crate::danger_rings::PULSE_RANGE.0,
            crate::danger_rings::PULSE_RANGE.1,
        ),
    ),
    // `LootBeaconsModule.cpp` 57-73; the module is
    // optional (off).
    eden(EdenPref::LootBeaconsEnabled, "EdenLootBeaconsEnabled", 0, Domain::Bool),
    eden(EdenPref::LootBeaconsWhite, "EdenLootBeaconsWhite", 0, Domain::Bool),
    eden(EdenPref::LootBeaconsBlue, "EdenLootBeaconsBlue", 0, Domain::Bool),
    eden(EdenPref::LootBeaconsPurple, "EdenLootBeaconsPurple", 1, Domain::Bool),
    eden(EdenPref::LootBeaconsGold, "EdenLootBeaconsGold", 1, Domain::Bool),
    eden(EdenPref::LootBeaconsGreen, "EdenLootBeaconsGreen", 1, Domain::Bool),
    eden(EdenPref::LootBeaconsReserved, "EdenLootBeaconsReserved", 0, Domain::Bool),
    eden(
        EdenPref::LootBeaconsBeamHeight,
        "EdenLootBeaconsBeamHeight",
        crate::loot_beacons::BEAM_HEIGHT_DEFAULT,
        Domain::Range(
            crate::loot_beacons::BEAM_HEIGHT_RANGE.0,
            crate::loot_beacons::BEAM_HEIGHT_RANGE.1,
        ),
    ),
    eden(EdenPref::LootBeaconsValueLow, "EdenLootBeaconsValueLow", 1, Domain::Bool),
    eden(
        EdenPref::LootBeaconsValueLowThreshold,
        "EdenLootBeaconsValueLowThreshold",
        crate::loot_beacons::VALUE_LOW.threshold,
        Domain::Range(
            crate::loot_beacons::VALUE_THRESHOLD_RANGE.0,
            crate::loot_beacons::VALUE_THRESHOLD_RANGE.1,
        ),
    ),
    colour(EdenPref::LootBeaconsValueLowColour, "EdenLootBeaconsValueLowColour"),
    eden(EdenPref::LootBeaconsValueHigh, "EdenLootBeaconsValueHigh", 1, Domain::Bool),
    eden(
        EdenPref::LootBeaconsValueHighThreshold,
        "EdenLootBeaconsValueHighThreshold",
        crate::loot_beacons::VALUE_HIGH.threshold,
        Domain::Range(
            crate::loot_beacons::VALUE_THRESHOLD_RANGE.0,
            crate::loot_beacons::VALUE_THRESHOLD_RANGE.1,
        ),
    ),
    colour(EdenPref::LootBeaconsValueHighColour, "EdenLootBeaconsValueHighColour"),
    // `InventoryManager.h` 65-67.
    eden(EdenPref::SalvageRareMats, "EdenSalvageRareMats", 0, Domain::Bool),
    eden(EdenPref::SalvageNicholasItems, "EdenSalvageNicholasItems", 1, Domain::Bool),
    eden(EdenPref::IdentifyGreens, "EdenIdentifyGreens", 1, Domain::Bool),
    // `ChatSettings.h` `auto_url` default on.
    eden(EdenPref::ChatAutoUrl, "EdenChatAutoUrl", 1, Domain::Bool),
    // …`chat_window_font_id_index` default 0 (Default).
    eden(EdenPref::ChatFontSize, "EdenChatFontSize", 0, Domain::Range(0, 3)),
    // append new rows above this line
    // `available_bonds`' `enabled` (all but Watchful
    // Intervention and Aggressive Refrain).
    eden(EdenPref::BondsEnabled, "EdenBondsEnabled", crate::qol::bonds::ENABLED_DEFAULT, Domain::Range(0, crate::qol::bonds::ALL_MASK)),
    // `BondsWidget.h` `click_to_cast = true`.
    eden(EdenPref::BondsClickCast, "EdenBondsClickCast", 1, Domain::Bool),
    // `PingsLinesRenderer.cpp` 32-36 (the
    // header's defaults, `PingsLinesRenderer.h` 195-198).
    colour(EdenPref::MinimapShadowStepMarkColour, "EdenMinimapShadowStepMarkColour"),
    colour(EdenPref::MinimapShadowStepLineColour, "EdenMinimapShadowStepLineColour"),
    colour(EdenPref::MinimapShadowStepLineMaxColour, "EdenMinimapShadowStepLineMaxColour"),
    eden(EdenPref::MinimapMaxRangeBegin, "EdenMinimapMaxRangeBegin", 850, Domain::Range(0, crate::maps::compass::shadow_step::INTERP_MAX)),
    eden(EdenPref::MinimapMaxRangeEnd, "EdenMinimapMaxRangeEnd", 950, Domain::Range(0, crate::maps::compass::shadow_step::INTERP_MAX)),
    // `PartyDamage.cpp` 895-899 (`PartyDamage.h`
    // 60, 66).
    eden(EdenPref::DamageOverlayParty, "EdenDamageOverlayParty", 0, Domain::Bool),
    eden(EdenPref::DamageOffset, "EdenDamageOffset", crate::party_damage::OFFSET_BIAS, Domain::Range(0, crate::party_damage::OFFSET_MAX)),
    // `PartyDamage.cpp` 891 (`.h` 64).
    eden(EdenPref::DamageShowConditionDps, "EdenDamageShowConditionDps", 0, Domain::Bool),
    // `CustomRenderer.cpp` 72-73 / `.h` 201-202,
    // `Minimap.cpp` 793 / 815 (`.h` 105, 119).
    colour(EdenPref::MinimapHeroFlagColour, "EdenMinimapHeroFlagColour"),
    eden(
        EdenPref::MinimapHeroFlagThickness,
        "EdenMinimapHeroFlagThickness",
        crate::maps::compass::flags::CIRCLE_THICKNESS[0],
        Domain::Range(
            crate::maps::compass::flags::CIRCLE_THICKNESS[1],
            crate::maps::compass::flags::CIRCLE_THICKNESS[2],
        ),
    ),
    colour(EdenPref::MinimapHeroControlsBackground, "EdenMinimapHeroControlsBackground"),
    colour(EdenPref::MinimapBackgroundColour, "EdenMinimapBackgroundColour"),
    // `Minimap.cpp` 1131, 1170 (`AgentAppearanceWindow.h`
    // 89, `PingsLinesRenderer.h` 199: off).
    eden(EdenPref::MinimapShowHiddenNpcs, "EdenMinimapShowHiddenNpcs", 0, Domain::Bool),
    eden(EdenPref::MinimapReducePingSpam, "EdenMinimapReducePingSpam", 0, Domain::Bool),
    // `Minimap.cpp` 68 (the keys' defaults), 796-800,
    // 1151-1164 (`crate::maps::compass::click_keys`).
    eden(EdenPref::MinimapDrawKey, "EdenMinimapDrawKey", crate::maps::compass::click_keys::DEFAULT_DRAW, Domain::Range(0, crate::maps::compass::click_keys::DISABLED)),
    eden(EdenPref::MinimapTargetKey, "EdenMinimapTargetKey", crate::maps::compass::click_keys::DEFAULT_TARGET, Domain::Range(0, crate::maps::compass::click_keys::DISABLED)),
    eden(EdenPref::MinimapMoveToKey, "EdenMinimapMoveToKey", crate::maps::compass::click_keys::DEFAULT_MOVE_TO, Domain::Range(0, crate::maps::compass::click_keys::DISABLED)),
    eden(EdenPref::MinimapTargetGadgets, "EdenMinimapTargetGadgets", 0, Domain::Bool),
    // `ObserverModule.cpp` 1445, `QuestModule.cpp`
    // 790, `BondsWidget.cpp` 477, `EffectsMonitorWidget.cpp` 392-394,
    // `FavorTracker.cpp` 254, `InventoryOverlayWidget.cpp` 95-97,
    // `TimerWidget.cpp` 78-81 / 527, `PartySearchWindow.cpp` 202.
    eden(EdenPref::ObserverTrimHench, "EdenObserverTrimHench", 0, Domain::Bool),
    // `ObserverExportWindow.cpp` 755, 782.
    eden(EdenPref::ObserverMatchType, "EdenObserverMatchType", 0, Domain::Range(0, 6)),
    eden(EdenPref::ObserverMatRound, "EdenObserverMatRound", 0, Domain::Range(0, 5)),
    eden(EdenPref::ObserverMatchDate, "EdenObserverMatchDate", 0, Domain::Range(0, 99_991_231)),
    eden(EdenPref::QuestPathAllQuests, "EdenQuestPathAllQuests", 0, Domain::Bool),
    eden(EdenPref::BondsOverlayParty, "EdenBondsOverlayParty", 0, Domain::Bool),
    eden(EdenPref::BondsWeaponSpells, "EdenBondsWeaponSpells", 0, Domain::Bool),
    // `PlaybookWidget.h` `Settings`, `PlaybooksWindow`'s visibility.
    eden(EdenPref::PlaybookWidget, "EdenPlaybookWidget", 0, Domain::Bool),
    eden(EdenPref::PlaybookShowEmpty, "EdenPlaybookShowEmpty", 0, Domain::Bool),
    eden(EdenPref::PlaybookTextSize, "EdenPlaybookTextSize", BOUNTY_TEXT_PX[0], Domain::Range(BOUNTY_TEXT_PX[1], BOUNTY_TEXT_PX[2])),
    colour(EdenPref::PlaybookTextColour, "EdenPlaybookTextColour"),
    eden(EdenPref::PlaybookShowDistance, "EdenPlaybookShowDistance", 0, Domain::Bool),
    eden(EdenPref::PlaybookShowButton, "EdenPlaybookShowButton", 0, Domain::Bool),
    eden(EdenPref::PlaybooksWindow, "EdenPlaybooksWindow", 0, Domain::Bool),
    // `PlaybooksWindow.h` 23-26.
    eden(EdenPref::PlaybookDrawMinimap, "EdenPlaybookDrawMinimap", 1, Domain::Bool),
    eden(EdenPref::PlaybookDrawMissionMap, "EdenPlaybookDrawMissionMap", 0, Domain::Bool),
    eden(EdenPref::PlaybookDrawWorldMap, "EdenPlaybookDrawWorldMap", 0, Domain::Bool),
    eden(EdenPref::PlaybookDrawWorld, "EdenPlaybookDrawWorld", 1, Domain::Bool),
    colour(EdenPref::EffectsColourText, "EdenEffectsColourText"),
    colour(EdenPref::EffectsColourShadow, "EdenEffectsColourShadow"),
    colour(EdenPref::EffectsColourBackground, "EdenEffectsColourBackground"),
    size(EdenPref::FavorTextSize, "EdenFavorTextSize", 12),
    eden(EdenPref::ItemOverlayOutpost, "EdenItemOverlayOutpost", 1, Domain::Bool),
    eden(EdenPref::ItemOverlayExplorable, "EdenItemOverlayExplorable", 1, Domain::Bool),
    eden(EdenPref::TimerSpiritEoe, "EdenTimerSpiritEoe", 1, Domain::Bool),
    eden(EdenPref::TimerSpiritQz, "EdenTimerSpiritQz", 1, Domain::Bool),
    eden(EdenPref::TimerSpiritFamine, "EdenTimerSpiritFamine", 0, Domain::Bool),
    eden(EdenPref::TimerSpiritSymbiosis, "EdenTimerSpiritSymbiosis", 0, Domain::Bool),
    eden(EdenPref::TimerSpiritWinnowing, "EdenTimerSpiritWinnowing", 0, Domain::Bool),
    eden(EdenPref::TimerSpiritUnion, "EdenTimerSpiritUnion", 0, Domain::Bool),
    eden(EdenPref::TimerSpiritShelter, "EdenTimerSpiritShelter", 0, Domain::Bool),
    eden(EdenPref::TimerSpiritDisplacement, "EdenTimerSpiritDisplacement", 0, Domain::Bool),
    eden(EdenPref::TimerSpiritLife, "EdenTimerSpiritLife", 0, Domain::Bool),
    eden(EdenPref::TimerSpiritRecuperation, "EdenTimerSpiritRecuperation", 0, Domain::Bool),
    eden(EdenPref::TimerSpiritWinds, "EdenTimerSpiritWinds", 0, Domain::Bool),
    eden(EdenPref::TimerSpiritFrozenSoil, "EdenTimerSpiritFrozenSoil", 0, Domain::Bool),
    eden(EdenPref::PartySearchShown, "EdenPartySearchShown", crate::qol::party_search::SHOWN_DEFAULT, Domain::Range(0, crate::qol::party_search::SHOWN_ALL)),
    // `RerollWindow.h` `return_on_fail` (off).
    eden(EdenPref::RerollReturnOnFail, "EdenRerollReturnOnFail", 0, Domain::Bool),
    // `ObserverPartyWindow.h` 32-33, 54.
    eden(EdenPref::ObsPartyPlayerNumber, "EdenObsPartyPlayerNumber", 1, Domain::Bool),
    eden(EdenPref::ObsPartyProfession, "EdenObsPartyProfession", 1, Domain::Bool),
    eden(EdenPref::ObsPartyMaxHp, "EdenObsPartyMaxHp", 0, Domain::Bool),
    // `ObserverPartyWindow.h` 34-36.
    eden(EdenPref::ObsPartyGuildTag, "EdenObsPartyGuildTag", 1, Domain::Bool),
    eden(EdenPref::ObsPartyGuildRating, "EdenObsPartyGuildRating", 0, Domain::Bool),
    eden(EdenPref::ObsPartyGuildRank, "EdenObsPartyGuildRank", 0, Domain::Bool),
    // append new rows above this line
    // GWToolbox's `enabled` (on) and the climate
    // table's chances (`crate::weather::CHANCE_ROWS`).
    eden(EdenPref::WeatherHeavyRain, "EdenWeatherHeavyRain", 1, Domain::Bool),
    eden(EdenPref::WeatherLightRain, "EdenWeatherLightRain", 1, Domain::Bool),
    eden(EdenPref::WeatherSnow, "EdenWeatherSnow", 1, Domain::Bool),
    eden(EdenPref::WeatherAshfall, "EdenWeatherAshfall", 1, Domain::Bool),
    eden(EdenPref::WeatherBlizzard, "EdenWeatherBlizzard", 1, Domain::Bool),
    eden(EdenPref::WeatherChanceTemperateLightRain, "EdenWeatherChanceTemperateLightRain", crate::weather::CHANCE_ROWS[0].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceTemperateHeavyRain, "EdenWeatherChanceTemperateHeavyRain", crate::weather::CHANCE_ROWS[1].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceTemperateFog, "EdenWeatherChanceTemperateFog", crate::weather::CHANCE_ROWS[2].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceTropicalHeavyRain, "EdenWeatherChanceTropicalHeavyRain", crate::weather::CHANCE_ROWS[3].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceTropicalLightRain, "EdenWeatherChanceTropicalLightRain", crate::weather::CHANCE_ROWS[4].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceTropicalFog, "EdenWeatherChanceTropicalFog", crate::weather::CHANCE_ROWS[5].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceAridLightRain, "EdenWeatherChanceAridLightRain", crate::weather::CHANCE_ROWS[6].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceDesertousLightRain, "EdenWeatherChanceDesertousLightRain", crate::weather::CHANCE_ROWS[7].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceDesertousSandstorm, "EdenWeatherChanceDesertousSandstorm", crate::weather::CHANCE_ROWS[8].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceMountainousSnow, "EdenWeatherChanceMountainousSnow", crate::weather::CHANCE_ROWS[9].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceMountainousBlizzard, "EdenWeatherChanceMountainousBlizzard", crate::weather::CHANCE_ROWS[10].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceVolcanicAshfall, "EdenWeatherChanceVolcanicAshfall", crate::weather::CHANCE_ROWS[11].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherChanceVolcanicFog, "EdenWeatherChanceVolcanicFog", crate::weather::CHANCE_ROWS[12].2, Domain::Range(0, crate::weather::CHANCE_MAX)),
    eden(EdenPref::WeatherClimate, "EdenWeatherClimate", 0, Domain::Range(0, 6)),
    eden(EdenPref::WeatherWindow, "EdenWeatherWindow", 0, Domain::Bool),
    // `PconsWindow.cpp` 784-789, 884.
    eden(EdenPref::PconsTitleStatus, "EdenPconsTitleStatus", 1, Domain::Bool),
    eden(EdenPref::PconsHideDrunkText, "EdenPconsHideDrunkText", 0, Domain::Bool),
    eden(EdenPref::PconsHideAirText, "EdenPconsHideAirText", 0, Domain::Bool),
    eden(EdenPref::PconsHideDrunkEmotes, "EdenPconsHideDrunkEmotes", 0, Domain::Bool),
    eden(EdenPref::PconsHideDrunkEffect, "EdenPconsHideDrunkEffect", 0, Domain::Bool),
    // `PconRefiller`s: every one off.
    eden(EdenPref::PconsRefillersEnabled, "EdenPconsRefillersEnabled", 0, Domain::Range(0, crate::pcons::refiller::ALL_BITS)),
    // append new rows above this line
    // GWToolbox's colours (`crate::qol::colour::PREFS`).
    colour(EdenPref::SkillColourLong, "EdenSkillColourLong"),
    colour(EdenPref::SkillColourMedium, "EdenSkillColourMedium"),
    colour(EdenPref::SkillColourShort, "EdenSkillColourShort"),
    colour(EdenPref::SkillColourText, "EdenSkillColourText"),
    colour(EdenPref::SkillColourOutline, "EdenSkillColourOutline"),
    colour(EdenPref::SkillColourBorder, "EdenSkillColourBorder"),
    colour(EdenPref::PconsEnabledColour, "EdenPconsEnabledColour"),
    colour(EdenPref::DistanceColourAdjacent, "EdenDistanceColourAdjacent"),
    colour(EdenPref::DistanceColourNearby, "EdenDistanceColourNearby"),
    colour(EdenPref::DistanceColourArea, "EdenDistanceColourArea"),
    colour(EdenPref::DistanceColourEarshot, "EdenDistanceColourEarshot"),
    colour(EdenPref::DistanceColourCast, "EdenDistanceColourCast"),
    colour(EdenPref::DistanceColourSpirit, "EdenDistanceColourSpirit"),
    colour(EdenPref::DistanceColourCompass, "EdenDistanceColourCompass"),
    colour(EdenPref::TitleColourBackground, "EdenTitleColourBackground"),
    colour(EdenPref::TitleColourLabel, "EdenTitleColourLabel"),
    colour(EdenPref::TitleColourTier, "EdenTitleColourTier"),
    colour(EdenPref::TitleColourBar, "EdenTitleColourBar"),
    colour(EdenPref::TitleColourOverlay, "EdenTitleColourOverlay"),
    colour(EdenPref::SalvageColour, "EdenSalvageColour"),
    colour(EdenPref::BondsBackground, "EdenBondsBackground"),
    // `ChatFilter.h` 59–67.
    eden(EdenPref::ChatFilterByContent, "EdenChatFilterByContent", 0, Domain::Bool),
    eden(EdenPref::ChatContentLocal, "EdenChatContentLocal", 1, Domain::Bool),
    eden(EdenPref::ChatContentGuild, "EdenChatContentGuild", 0, Domain::Bool),
    eden(EdenPref::ChatContentTeam, "EdenChatContentTeam", 0, Domain::Bool),
    eden(EdenPref::ChatContentTrade, "EdenChatContentTrade", 1, Domain::Bool),
    eden(EdenPref::ChatContentAlliance, "EdenChatContentAlliance", 0, Domain::Bool),
    eden(EdenPref::ChatContentEmotes, "EdenChatContentEmotes", 0, Domain::Bool),
    eden(EdenPref::ChatFilterByAuthor, "EdenChatFilterByAuthor", 0, Domain::Bool),
    // `GameSettings.h` 86.
    eden(EdenPref::BlockEnterAreaMessage, "EdenBlockEnterAreaMessage", 0, Domain::Bool),
    // `GameSettings.h` 144, 146.
    eden(EdenPref::BlockVanquishCompletePopup, "EdenBlockVanquishCompletePopup", 0, Domain::Bool),
    eden(EdenPref::HideDungeonChestPopup, "EdenHideDungeonChestPopup", 0, Domain::Bool),
    // `HintsModule.h` `only_show_hints_once`.
    eden(EdenPref::OnlyShowHintsOnce, "EdenOnlyShowHintsOnce", 0, Domain::Bool),
    // `InventoryManager.h` 74, on.
    eden(EdenPref::ChangeSecondaryForTome, "EdenChangeSecondaryForTome", 1, Domain::Bool),
    // `GameSettings.h` 121, off.
    eden(EdenPref::HideNonElitesOnCapture, "EdenHideNonElitesOnCapture", 0, Domain::Bool),
    // `GameSettings.h` 152, off.
    eden(EdenPref::SkipFactionDonateName, "EdenSkipFactionDonateName", 0, Domain::Bool),
    // `GameSettings.h` 94, on.
    eden(EdenPref::LimitSignetsOfCapture, "EdenLimitSignetsOfCapture", 1, Domain::Bool),
    // `GameSettings.h` 122, off.
    eden(EdenPref::RemoveMinSkillWarmup, "EdenRemoveMinSkillWarmup", 0, Domain::Bool),
    // `TravelWindow.h` 37, off.
    eden(EdenPref::RetryMapTravel, "EdenRetryMapTravel", 0, Domain::Bool),
    // `GameSettings.h` 96, on.
    eden(EdenPref::ShorthandItemPing, "EdenShorthandItemPing", 1, Domain::Bool),
    // OURS (off) and `HotkeysWindow.h` 28 (20 ms).
    eden(EdenPref::HotkeyClicker, "EdenHotkeyClicker", 0, Domain::Bool),
    eden(EdenPref::HotkeyCoinDrop, "EdenHotkeyCoinDrop", 0, Domain::Bool),
    row(
        EdenPref::HotkeyClickerDelay,
        "EdenHotkeyClickerDelay",
        [
            crate::qol::toggle_hotkey::CLICKER_DELAY_DEFAULT,
            crate::qol::toggle_hotkey::CLICKER_DELAY_RANGE[0],
            crate::qol::toggle_hotkey::CLICKER_DELAY_RANGE[1],
        ],
    ),
    // Append above this line
    // `TravelWindow` hidden (`ToolboxUIElement::visible = false`).
    eden(EdenPref::TravelWindow, "EdenTravelWindow", 0, Domain::Bool),
    // `PartySearchWindow` hidden (`ToolboxUIElement::visible = false`).
    eden(EdenPref::PartySearchWindow, "EdenPartySearchWindow", 0, Domain::Bool),
    // Append above this line
    // GWToolbox's defaults (`GameSettings.h:131`, `:149`;
    // `ItemDrops.h:21-30`; `CameraUnlockModule.h:29`).
    eden(EdenPref::HideDropPurple, "EdenHideDropPurple", 0, Domain::Bool),
    eden(EdenPref::HideDropGold, "EdenHideDropGold", 0, Domain::Bool),
    eden(EdenPref::HideDropGreen, "EdenHideDropGreen", 0, Domain::Bool),
    eden(EdenPref::HideDropPartyPurple, "EdenHideDropPartyPurple", 0, Domain::Bool),
    eden(EdenPref::HideDropPartyGold, "EdenHideDropPartyGold", 0, Domain::Bool),
    eden(EdenPref::HideDropPartyGreen, "EdenHideDropPartyGreen", 0, Domain::Bool),
    eden(EdenPref::StopScreenShake, "EdenStopScreenShake", 0, Domain::Bool),
    eden(EdenPref::FreeCamKeepHeight, "EdenFreeCamKeepHeight", 1, Domain::Bool),
    // `GameSettings.h:125-130`, all off.
    eden(EdenPref::BlockTonicFx, "EdenBlockTonicFx", 0, Domain::Bool),
    eden(EdenPref::BlockSweetFx, "EdenBlockSweetFx", 0, Domain::Bool),
    eden(EdenPref::BlockBottleRocketFx, "EdenBlockBottleRocketFx", 0, Domain::Bool),
    eden(EdenPref::BlockPartyPopperFx, "EdenBlockPartyPopperFx", 0, Domain::Bool),
    eden(EdenPref::BlockSnowmanFx, "EdenBlockSnowmanFx", 0, Domain::Bool),
    eden(EdenPref::BlockFireworkFx, "EdenBlockFireworkFx", 0, Domain::Bool),
    // Append above this line
    // `TimerWidget.h`, `GameSettings.h`, `LatencyWidget.h`.
    eden(EdenPref::TimerWidget, "EdenTimerWidget", 0, Domain::Bool),
    eden(EdenPref::TimerHideOutpost, "EdenTimerHideOutpost", 0, Domain::Bool),
    eden(EdenPref::TimerInstance, "EdenTimerInstance", 0, Domain::Bool),
    eden(EdenPref::TimerNeverReset, "EdenTimerNeverReset", 0, Domain::Bool),
    eden(EdenPref::TimerAlsoInstance, "EdenTimerAlsoInstance", 0, Domain::Bool),
    eden(EdenPref::TimerDecimals, "EdenTimerDecimals", crate::timers::DEFAULT_DECIMALS, Domain::Range(0, crate::timers::MAX_DECIMALS)),
    eden(EdenPref::TimerPrintZoning, "EdenTimerPrintZoning", 0, Domain::Bool),
    eden(EdenPref::TimerDeep, "EdenTimerDeep", 1, Domain::Bool),
    eden(EdenPref::TimerUrgoz, "EdenTimerUrgoz", 1, Domain::Bool),
    // `show_doa_timer = true`.
    eden(EdenPref::TimerDoa, "EdenTimerDoa", 1, Domain::Bool),
    eden(EdenPref::TimerTraps, "EdenTimerTraps", 1, Domain::Bool),
    eden(EdenPref::TimerSpirits, "EdenTimerSpirits", 1, Domain::Bool),
    eden(EdenPref::AutoAge2OnAge, "EdenAutoAge2OnAge", 1, Domain::Bool),
    eden(EdenPref::AutoAgeOnVanquish, "EdenAutoAgeOnVanquish", 0, Domain::Bool),
    eden(EdenPref::LatencyWidget, "EdenLatencyWidget", 0, Domain::Bool),
    eden(EdenPref::LatencyAverage, "EdenLatencyAverage", 0, Domain::Bool),
    eden(EdenPref::LatencyRedThreshold, "EdenLatencyRedThreshold", crate::timers::DEFAULT_RED_THRESHOLD, Domain::Range(0, crate::timers::MAX_RED_THRESHOLD)),
    // `TimerWidget.h`, `GameSettings.h` 135–137,
    // `ObjectiveTimerWindow.h` 48–53.
    eden(EdenPref::TimerStopAtObjective, "EdenTimerStopAtObjective", 1, Domain::Bool),
    eden(EdenPref::TimerPrintObjective, "EdenTimerPrintObjective", 1, Domain::Bool),
    eden(EdenPref::VanquishWidget, "EdenVanquishWidget", 0, Domain::Bool),
    eden(EdenPref::ShotOnVanquish, "EdenShotOnVanquish", 0, Domain::Bool),
    eden(EdenPref::ShotOnMission, "EdenShotOnMission", 0, Domain::Bool),
    eden(EdenPref::ShotOnDungeon, "EdenShotOnDungeon", 0, Domain::Bool),
    // `GameSettings.h` `auto_screenshot_on_title_maxed` (off).
    eden(EdenPref::ShotOnTitleMaxed, "EdenShotOnTitleMaxed", 0, Domain::Bool),
    // `GameSettings.h` `auto_screenshot_on_boss_kill` (off).
    eden(EdenPref::ShotOnBossKill, "EdenShotOnBossKill", 0, Domain::Bool),
    // `GameSettings.h` `automatically_flag_pet_to_fight_called_target`
    // (GWToolbox on; on here too).
    eden(EdenPref::LockAlliesOnCall, "EdenLockAlliesOnCall", 1, Domain::Bool),
    // `DupingWindow.h` 21-28.
    eden(EdenPref::DupingWindow, "EdenDupingWindow", 0, Domain::Bool),
    eden(EdenPref::DupingHideEmpty, "EdenDupingHideEmpty", 1, Domain::Bool),
    eden(EdenPref::DupingRange, "EdenDupingRange", crate::qol::duping::RANGE_DEFAULT, Domain::Range(0, crate::qol::duping::RANGE_MAX)),
    eden(EdenPref::DupingShowSouls, "EdenDupingShowSouls", 1, Domain::Bool),
    eden(EdenPref::DupingShowWaters, "EdenDupingShowWaters", 1, Domain::Bool),
    eden(EdenPref::DupingShowMinds, "EdenDupingShowMinds", 1, Domain::Bool),
    eden(EdenPref::DupingSoulsPercent, "EdenDupingSoulsPercent", crate::qol::duping::THRESHOLD_DEFAULTS[0], Domain::Range(0, 100)),
    eden(EdenPref::DupingWatersPercent, "EdenDupingWatersPercent", crate::qol::duping::THRESHOLD_DEFAULTS[1], Domain::Range(0, 100)),
    eden(EdenPref::DupingMindsPercent, "EdenDupingMindsPercent", crate::qol::duping::THRESHOLD_DEFAULTS[2], Domain::Range(0, 100)),
    // `MaterialsWindow` shown (off).
    eden(EdenPref::MaterialsWindow, "EdenMaterialsWindow", 0, Domain::Bool),
    // `MaterialsWindow.h` settings (both false).
    eden(EdenPref::MaterialsManageGold, "EdenMaterialsManageGold", 0, Domain::Bool),
    eden(EdenPref::MaterialsUseStock, "EdenMaterialsUseStock", 0, Domain::Bool),
    // `ToolboxTheme.cpp` 420 "Global Alpha" (`ImGuiStyle`'s
    // 1.0), percent of 20..=100.
    eden(EdenPref::ToolboxAlpha, "EdenToolboxAlpha", 100, Domain::Range(20, 100)),
    // `ChatSettings.h` `hide_all_friendly_speech_bubbles` (off).
    eden(EdenPref::ChatHideFriendlyBubbles, "EdenChatHideFriendlyBubbles", 0, Domain::Bool),
    // `ChatSettings.h` 79 `hide_player_speech_bubbles` (off).
    eden(EdenPref::ChatHidePlayerBubbles, "EdenChatHidePlayerBubbles", 0, Domain::Bool),
    eden(EdenPref::ObjectiveTimer, "EdenObjectiveTimer", 0, Domain::Bool),
    eden(EdenPref::ObjectiveDecimal, "EdenObjectiveDecimal", 0, Domain::Bool),
    eden(EdenPref::ObjectiveStartColumn, "EdenObjectiveStartColumn", 1, Domain::Bool),
    eden(EdenPref::ObjectiveEndColumn, "EdenObjectiveEndColumn", 1, Domain::Bool),
    eden(EdenPref::ObjectiveTimeColumn, "EdenObjectiveTimeColumn", 1, Domain::Bool),
    eden(EdenPref::ObjectiveAutoAge, "EdenObjectiveAutoAge", 0, Domain::Bool),
    // Append above this line
    // `GameSettings.h:120`-`:121`, `FavorTracker.h`.
    eden(EdenPref::FactionWarn, "EdenFactionWarn", 1, Domain::Bool),
    eden(EdenPref::FactionWarnPercent, "EdenFactionWarnPercent", crate::faction_warn::DEFAULT_PERCENT, Domain::Range(0, crate::faction_warn::MAX_PERCENT)),
    eden(EdenPref::FavorWidget, "EdenFavorWidget", 0, Domain::Bool),
    eden(EdenPref::FavorHideNone, "EdenFavorHideNone", 0, Domain::Bool),
    colour(EdenPref::FavorTextColour, "EdenFavorTextColour"),
    eden(EdenPref::FavorAutoCheck, "EdenFavorAutoCheck", 1, Domain::Bool),
    eden(EdenPref::FavorSound, "EdenFavorSound", 0, Domain::Bool),
    eden(EdenPref::FavorSoundFile, "EdenFavorSoundFile", crate::favor::DEFAULT_SOUND_FILE, Domain::Range(0, u32::MAX)),
    // `DropTrackerWindow.h` 21, `DropTrackerWindow.cpp` 486.
    eden(EdenPref::DropTrackerIconSize, "EdenDropTrackerIconSize", crate::qol::drops::ICON_SIZE_DEFAULT, Domain::Range(0, crate::qol::drops::ICON_SIZE_MAX)),
    // `DailyQuestsWindow.h` 36, `DailyQuestsWindow.cpp` 1577.
    eden(EdenPref::DailyNicholasGotts, "EdenDailyNicholasGotts", crate::daily_quests::DEFAULT_GOTTS, Domain::Range(0, crate::daily_quests::MAX_GOTTS)),
    // `PartyDamage.h` (a widget, hidden; `hide_in_outpost = false`).
    eden(EdenPref::DamageWindow, "EdenDamageWindow", 0, Domain::Bool),
    eden(EdenPref::DamageHideOutpost, "EdenDamageHideOutpost", 0, Domain::Bool),
    // `PartyStatisticsWindow` (a window, hidden).
    eden(EdenPref::SkillStatsWindow, "EdenSkillStatsWindow", 0, Domain::Bool),
    // `TitleTrackerWidget.h` `Settings` (a widget, hidden).
    eden(EdenPref::TitleTracker, "EdenTitleTracker", 0, Domain::Bool),
    eden(EdenPref::TitleHideCompleted, "EdenTitleHideCompleted", 1, Domain::Bool),
    eden(EdenPref::TitleAutoMap, "EdenTitleAutoMap", 1, Domain::Bool),
    eden(EdenPref::TitleHeroSort, "EdenTitleHeroSort", 1, Domain::Bool),
    eden(EdenPref::TitleTierProgress, "EdenTitleTierProgress", 0, Domain::Bool),
    eden(EdenPref::TitleBarHeight, "EdenTitleBarHeight", crate::title_track::DEFAULT_BAR_PX, Domain::Range(crate::title_track::MIN_BAR_PX, crate::title_track::MAX_BAR_PX)),
    eden(EdenPref::TitleShowLow, "EdenTitleShowLow", 0, Domain::Range(0, u32::MAX)),
    eden(EdenPref::TitleShowHigh, "EdenTitleShowHigh", 0, Domain::Range(0, crate::title_track::HIGH_ALL)),
    // `AccountInventoryWindow` (a window, hidden);
    // `FriendListWindow.h:144` `show_alias_on_whisper = NONE`.
    eden(EdenPref::AccountInvWindow, "EdenAccountInvWindow", 0, Domain::Bool),
    eden(
        EdenPref::FriendAliasWhisper,
        "EdenFriendAliasWhisper",
        crate::friend_alias::mode::NONE,
        Domain::Range(
            crate::friend_alias::mode::NONE,
            crate::friend_alias::mode::REPLACE,
        ),
    ),
    // `DailyQuestsWindow.h` `Settings` (a window, hidden; the eight
    // columns on; the other Searing off; the outpost alert on; 90 days).
    eden(EdenPref::DailyQuestsWindow, "EdenDailyQuestsWindow", 0, Domain::Bool),
    eden(EdenPref::DailyMission, "EdenDailyMission", 1, Domain::Bool),
    eden(EdenPref::DailyBounty, "EdenDailyBounty", 1, Domain::Bool),
    eden(EdenPref::DailyCombat, "EdenDailyCombat", 1, Domain::Bool),
    eden(EdenPref::DailyVanquish, "EdenDailyVanquish", 1, Domain::Bool),
    eden(EdenPref::DailyWanted, "EdenDailyWanted", 1, Domain::Bool),
    eden(EdenPref::DailyNicholas, "EdenDailyNicholas", 1, Domain::Bool),
    eden(EdenPref::DailyWeeklyPve, "EdenDailyWeeklyPve", 1, Domain::Bool),
    eden(EdenPref::DailyWeeklyPvp, "EdenDailyWeeklyPvp", 1, Domain::Bool),
    eden(EdenPref::DailyOtherSearing, "EdenDailyOtherSearing", 0, Domain::Bool),
    eden(EdenPref::DailyZmAlert, "EdenDailyZmAlert", 1, Domain::Bool),
    eden(EdenPref::DailyDays, "EdenDailyDays", crate::daily_quests::DEFAULT_DAYS, Domain::Range(crate::daily_quests::MIN_DAYS, crate::daily_quests::MAX_DAYS)),
    // `GameSettings.h:70` (on).
    eden(EdenPref::EnterPrompt, "EdenEnterPrompt", 1, Domain::Bool),
    // `ItemDrops.h:21-30`, `GameSettings.h:131`, all off.
    eden(EdenPref::HideDropWhite, "EdenHideDropWhite", 0, Domain::Bool),
    eden(EdenPref::HideDropBlue, "EdenHideDropBlue", 0, Domain::Bool),
    eden(EdenPref::HideDropPartyWhite, "EdenHideDropPartyWhite", 0, Domain::Bool),
    eden(EdenPref::HideDropPartyBlue, "EdenHideDropPartyBlue", 0, Domain::Bool),
    eden(EdenPref::BlockDropSparkle, "EdenBlockDropSparkle", 0, Domain::Bool),
    // `GameSettings.h:143` (off).
    eden(EdenPref::BlockAvatarForm, "EdenBlockAvatarForm", 0, Domain::Bool),
    // `GameSettings.h:142` (off).
    eden(EdenPref::BlockWeaponSkin, "EdenBlockWeaponSkin", 0, Domain::Bool),
    // `ObjectiveTimerWindow.h:57` (on).
    eden(EdenPref::ObjectiveDetailed, "EdenObjectiveDetailed", 1, Domain::Bool),
    // `ObjectiveTimerWindow.h` `show_start_date_time` (off) and the
    // window's `show_debug_events` (off).
    eden(EdenPref::ObjectiveStartDate, "EdenObjectiveStartDate", 0, Domain::Bool),
    eden(EdenPref::ObjectiveDebugEvents, "EdenObjectiveDebugEvents", 0, Domain::Bool),
    // `ObjectiveTimerWindow.h` `save_to_disk` (on), `show_past_runs`,
    // `show_current_run_window` (off).
    eden(EdenPref::ObjectiveSaveRuns, "EdenObjectiveSaveRuns", 1, Domain::Bool),
    eden(EdenPref::ObjectivePastRuns, "EdenObjectivePastRuns", 0, Domain::Bool),
    eden(EdenPref::ObjectiveCurrentRunWindow, "EdenObjectiveCurrentRunWindow", 0, Domain::Bool),
    // `InventoryManager.h` 77–80.
    eden(EdenPref::IdentifyAllCtrlClick, "EdenIdentifyAllCtrlClick", 0, Domain::Bool),
    eden(EdenPref::SalvageAllCtrlClick, "EdenSalvageAllCtrlClick", 0, Domain::Bool),
    eden(EdenPref::TradeOnDoubleClick, "EdenTradeOnDoubleClick", 1, Domain::Bool),
    eden(EdenPref::TradeOnAltClick, "EdenTradeOnAltClick", 0, Domain::Bool),
    // `InventoryManager.h` `Settings` (whole stacks, the menu's
    // two instance boxes and the four salvage bags on, the re-uses off).
    eden(EdenPref::InventoryWholeStacks, "EdenInventoryWholeStacks", 0, Domain::Bool),
    eden(EdenPref::InventoryMenuExplorable, "EdenInventoryMenuExplorable", 1, Domain::Bool),
    eden(EdenPref::InventoryMenuOutpost, "EdenInventoryMenuOutpost", 1, Domain::Bool),
    eden(EdenPref::SalvageFromBackpack, "EdenSalvageFromBackpack", 1, Domain::Bool),
    eden(EdenPref::SalvageFromBeltPouch, "EdenSalvageFromBeltPouch", 1, Domain::Bool),
    eden(EdenPref::SalvageFromBag1, "EdenSalvageFromBag1", 1, Domain::Bool),
    eden(EdenPref::SalvageFromBag2, "EdenSalvageFromBag2", 1, Domain::Bool),
    eden(EdenPref::ReuseSalvageKit, "EdenReuseSalvageKit", 0, Domain::Bool),
    eden(EdenPref::ReuseIdKit, "EdenReuseIdKit", 0, Domain::Bool),
    // `wiki_link_on_context_menu` (off).
    eden(EdenPref::InventoryWikiLink, "EdenInventoryWikiLink", 0, Domain::Bool),
    // `market_search_on_context_menu` (off).
    eden(EdenPref::InventoryMarketSearch, "EdenInventoryMarketSearch", 0, Domain::Bool),
    eden(EdenPref::AccountInvGather, "EdenAccountInvGather", 0, Domain::Bool),
    eden(EdenPref::TraderValueForMats, "EdenTraderValueForMats", 0, Domain::Bool),
    eden(EdenPref::MerchantPriceInAccord, "EdenMerchantPriceInAccord", 1, Domain::Bool),
    // `show_trader_prices`, on (`ItemTooltipModule.cpp` 55).
    eden(EdenPref::TraderPrices, "EdenTraderPrices", 1, Domain::Bool),
    // `ItemTooltipModule.cpp` 53 `show_nicholas_info` (on).
    eden(EdenPref::ShowNicholasInfo, "EdenShowNicholasInfo", 1, Domain::Bool),
    // The login logo row (OURS), 0..=7, 0.
    eden(EdenPref::LoginLogo, "EdenLoginLogo", 0, Domain::Range(0, 7)),
    // GWToolbox's trade feed switches, off (`TradeWindow.h` 25-26).
    eden(EdenPref::TradeFeedKamadan, "EdenTradeFeedKamadan", 0, Domain::Bool),
    eden(EdenPref::TradeFeedAscalon, "EdenTradeFeedAscalon", 0, Domain::Bool),
    // The Trade window, hidden (GWToolbox's windows start hidden).
    eden(EdenPref::TradeWindow, "EdenTradeWindow", 0, Domain::Bool),
    eden(EdenPref::LiveSplit, "EdenLiveSplit", 0, Domain::Bool),
    eden(EdenPref::LiveSplitPort, "EdenLiveSplitPort", 9001, Domain::Range(1, 65535)),
    eden(EdenPref::LiveSplitFormat, "EdenLiveSplitFormat", 0, Domain::Range(0, 1)),
    eden(EdenPref::ServerLocation, "EdenServerLocation", 0, Domain::Bool),
    eden(EdenPref::PartyBroadcast, "EdenPartyBroadcast", 1, Domain::Bool),
    eden(EdenPref::MarketWindow, "EdenMarketWindow", 0, Domain::Bool),
    eden(EdenPref::MaterialPricesWindow, "EdenMaterialPricesWindow", 0, Domain::Bool),
    eden(EdenPref::TravelCloseOnTravel, "EdenTravelCloseOnTravel", 0, Domain::Bool),
    // `TravelWindow.h` `collapse_on_travel` (off).
    eden(EdenPref::TravelCollapseOnTravel, "EdenTravelCollapseOnTravel", 0, Domain::Bool),
    eden(EdenPref::TravelSearchEnglish, "EdenTravelSearchEnglish", 1, Domain::Bool),
    eden(EdenPref::TravelZaishenButtons, "EdenTravelZaishenButtons", 1, Domain::Bool),
    eden(EdenPref::BuildsHideExplorable, "EdenBuildsHideExplorable", 0, Domain::Bool),
    eden(EdenPref::BuildsOneTeam, "EdenBuildsOneTeam", 0, Domain::Bool),
    eden(EdenPref::BuildsOrderByName, "EdenBuildsOrderByName", 0, Domain::Bool),
    // `BuildsWindow.h` 25 `auto_load_pcons` (on).
    eden(EdenPref::BuildsAutoLoadPcons, "EdenBuildsAutoLoadPcons", 1, Domain::Bool),
    // `BuildsWindow.h` 26 `auto_send_pcons` (GWToolbox
    // on; Eden off).
    eden(EdenPref::BuildsSendPcons, "EdenBuildsSendPcons", 0, Domain::Bool),
    eden(EdenPref::HeroBuildsHideExplorable, "EdenHeroBuildsHideExplorable", 0, Domain::Bool),
    eden(EdenPref::HeroBuildsOneTeam, "EdenHeroBuildsOneTeam", 0, Domain::Bool),
    eden(EdenPref::HeroBuildsFilterProfession, "EdenHeroBuildsFilterProfession", 0, Domain::Bool),
    // `HeroBuildsWindow.h` `sort_by_profession` (false).
    eden(EdenPref::HeroBuildsSortProfession, "EdenHeroBuildsSortProfession", 0, Domain::Bool),
    eden(EdenPref::TradeFilterAlerts, "EdenTradeFilterAlerts", 0, Domain::Bool),
    eden(EdenPref::TradeFilterLocal, "EdenTradeFilterLocal", 0, Domain::Bool),
    eden(EdenPref::DamageBarsLeft, "EdenDamageBarsLeft", 1, Domain::Bool),
    eden(EdenPref::DamageShowDamage, "EdenDamageShowDamage", 1, Domain::Bool),
    eden(EdenPref::DamageShowHealing, "EdenDamageShowHealing", 0, Domain::Bool),
    eden(EdenPref::DamageShowDps, "EdenDamageShowDps", 0, Domain::Bool),
    colour(EdenPref::DamageColourBackground, "EdenDamageColourBackground"),
    colour(EdenPref::DamageColourDamage, "EdenDamageColourDamage"),
    colour(EdenPref::DamageColourRecent, "EdenDamageColourRecent"),
    colour(EdenPref::DamageColourHealing, "EdenDamageColourHealing"),
    eden(EdenPref::PconsShowEnableButton, "EdenPconsShowEnableButton", 1, Domain::Bool),
    eden(EdenPref::PconsOffMapChange, "EdenPconsOffMapChange", 0, Domain::Bool),
    eden(EdenPref::PconsHideCityExplorable, "EdenPconsHideCityExplorable", 0, Domain::Bool),
    eden(EdenPref::PconsTickWithPcons, "EdenPconsTickWithPcons", 0, Domain::Bool),
    eden(EdenPref::PconsShowStorage, "EdenPconsShowStorage", 0, Domain::Bool),
    eden(EdenPref::PconsShiftCategory, "EdenPconsShiftCategory", 0, Domain::Bool),
    eden(EdenPref::PconsShowAutoOff, "EdenPconsShowAutoOff", 0, Domain::Bool),
    eden(EdenPref::PconsOffFinalRoom, "EdenPconsOffFinalRoom", 0, Domain::Bool),
    eden(EdenPref::PconsOffObjectives, "EdenPconsOffObjectives", 0, Domain::Bool),
    eden(EdenPref::PconsHideLunarSkills, "EdenPconsHideLunarSkills", 0, Domain::Bool),
    // `Pcons.cpp` 47 `pcons_by_character` (on).
    eden(EdenPref::PconsByCharacter, "EdenPconsByCharacter", 1, Domain::Bool),
    // `Pcons.cpp` 38 `refill_if_below_threshold` (off).
    eden(EdenPref::PconsRefill, "EdenPconsRefill", 0, Domain::Bool),
    eden(EdenPref::CartoEnabled, "EdenCartoEnabled", 0, Domain::Bool),
    eden(EdenPref::CartoShowFog, "EdenCartoShowFog", 1, Domain::Bool),
    eden(EdenPref::CartoWholeContinent, "EdenCartoWholeContinent", 1, Domain::Bool),
    eden(EdenPref::CartoShowUncoverable, "EdenCartoShowUncoverable", 1, Domain::Bool),
    eden(EdenPref::CartoGateGlitch, "EdenCartoGateGlitch", 0, Domain::Bool),
    eden(EdenPref::CartoShowUnexpected, "EdenCartoShowUnexpected", 0, Domain::Bool),
    eden(EdenPref::CartoBirdsEye, "EdenCartoBirdsEye", 0, Domain::Bool),
    // `CartographerWidget.cpp` 85, 86, 88.
    eden(EdenPref::CartoShowStandCells, "EdenCartoShowStandCells", 1, Domain::Bool),
    eden(EdenPref::CartoShowGrid, "EdenCartoShowGrid", 0, Domain::Bool),
    eden(EdenPref::CartoSetQuestMarker, "EdenCartoSetQuestMarker", 1, Domain::Bool),
    // `GWMarketWindow.h` 24–25, `AccountInventoryWindow.h` 23–26.
    eden(EdenPref::MarketAutoRefresh, "EdenMarketAutoRefresh", 1, Domain::Bool),
    row(EdenPref::MarketRefreshInterval, "EdenMarketRefreshInterval", crate::web_feeds::market::REFRESH_SECONDS),
    eden(EdenPref::AccountInvHideEquipment, "EdenAccountInvHideEquipment", 0, Domain::Bool),
    eden(EdenPref::AccountInvHideEquipmentPack, "EdenAccountInvHideEquipmentPack", 0, Domain::Bool),
    eden(EdenPref::AccountInvHideUnclaimed, "EdenAccountInvHideUnclaimed", 0, Domain::Bool),
    // `AccountInventoryWindow.h` `hide_hero_armor` (off).
    eden(EdenPref::AccountInvHideHeroArmor, "EdenAccountInvHideHeroArmor", 0, Domain::Bool),
    // `AccountInventoryWindow.h` `hide_other_accounts`, `merge_stacks`
    // (off).
    eden(EdenPref::AccountInvHideOtherAccounts, "EdenAccountInvHideOtherAccounts", 0, Domain::Bool),
    eden(EdenPref::AccountInvMergeStacks, "EdenAccountInvMergeStacks", 0, Domain::Bool),
    // `AccountInventoryWindow.h` `detailed_view` (off).
    eden(EdenPref::AccountInvDetailedView, "EdenAccountInvDetailedView", 0, Domain::Bool),
    // `CompletionWindow.h` 262–269, `EnemyWindow.h` 26,
    // `PartyStatisticsWindow.h` 17–18, `SettingsWindow.h` 48.
    eden(EdenPref::CompletionHideMissions, "EdenCompletionHideMissions", 0, Domain::Bool),
    eden(EdenPref::CompletionHideVanquishes, "EdenCompletionHideVanquishes", 0, Domain::Bool),
    eden(EdenPref::CompletionHideSkills, "EdenCompletionHideSkills", 0, Domain::Bool),
    // `CompletionWindow.h` `only_show_account_chars` (on).
    eden(EdenPref::CompletionThisAccount, "EdenCompletionThisAccount", 1, Domain::Bool),
    // `CompletionWindow.h` `hide_account_unlocked_skills` (off).
    eden(EdenPref::CompletionHideUnlocked, "EdenCompletionHideUnlocked", 0, Domain::Bool),
    // `hide_unlocked_achievements` (off) and the fetch
    // switch (OURS, off).
    eden(EdenPref::CompletionHideAchievements, "EdenCompletionHideAchievements", 0, Domain::Bool),
    eden(EdenPref::CompletionHomFetch, "EdenCompletionHomFetch", 0, Domain::Bool),
    // `CompletionWindow.h` `show_as_list` (on).
    eden(EdenPref::CompletionShowAsList, "EdenCompletionShowAsList", 1, Domain::Bool),
    // `CompletionWindow.h` `hide_collected_hats` (off).
    eden(EdenPref::CompletionHideHats, "EdenCompletionHideHats", 0, Domain::Bool),
    eden(EdenPref::SkillStatsAbsValues, "EdenSkillStatsAbsValues", 1, Domain::Bool),
    eden(EdenPref::SkillStatsPercValues, "EdenSkillStatsPercValues", 1, Domain::Bool),
    // `SkillMonitorWidget.h` Settings defaults (`crate::skill_history`).
    eden(EdenPref::SkillMonitorWidget, "EdenSkillMonitorWidget", 0, Domain::Bool),
    eden(EdenPref::SkillMonitorHideOutpost, "EdenSkillMonitorHideOutpost", 0, Domain::Bool),
    eden(EdenPref::SkillMonitorAllies, "EdenSkillMonitorAllies", 0, Domain::Bool),
    eden(EdenPref::SkillMonitorFlip, "EdenSkillMonitorFlip", 0, Domain::Bool),
    eden(EdenPref::SkillMonitorOverlay, "EdenSkillMonitorOverlay", 0, Domain::Bool),
    row(EdenPref::SkillMonitorOffset, "EdenSkillMonitorOffset", crate::skill_history::OFFSET_ROW),
    row(EdenPref::SkillMonitorThreshold, "EdenSkillMonitorThreshold", crate::skill_history::THRESHOLD_MS_ROW),
    row(EdenPref::SkillMonitorIndicatorHeight, "EdenSkillMonitorIndicatorHeight", crate::skill_history::HEIGHT_PX_ROW),
    colour(EdenPref::SkillMonitorIndicatorColour, "EdenSkillMonitorIndicatorColour"),
    colour(EdenPref::SkillMonitorBackground, "EdenSkillMonitorBackground"),
    row(EdenPref::SkillMonitorBorder, "EdenSkillMonitorBorder", crate::skill_history::BORDER_PX_ROW),
    colour(EdenPref::SkillMonitorCompleted, "EdenSkillMonitorCompleted"),
    colour(EdenPref::SkillMonitorCasting, "EdenSkillMonitorCasting"),
    colour(EdenPref::SkillMonitorCancelled, "EdenSkillMonitorCancelled"),
    colour(EdenPref::SkillMonitorInterrupted, "EdenSkillMonitorInterrupted"),
    row(EdenPref::SkillMonitorLength, "EdenSkillMonitorLength", crate::skill_history::LENGTH_ROW),
    row(EdenPref::SkillMonitorTimeout, "EdenSkillMonitorTimeout", crate::skill_history::TIMEOUT_MS_ROW),
    // `SkillbarWidget.h` Settings defaults (`crate::skillbar_effects`).
    eden(EdenPref::SkillEffectMonitor, "EdenSkillEffectMonitor", 0, Domain::Bool),
    row(EdenPref::SkillEffectSize, "EdenSkillEffectSize", crate::skillbar_effects::SIZE_PX_ROW),
    row(EdenPref::SkillEffectOffset, "EdenSkillEffectOffset", crate::skillbar_effects::OFFSET_ROW),
    eden(EdenPref::SkillEffectSymmetric, "EdenSkillEffectSymmetric", 1, Domain::Bool),
    eden(EdenPref::SkillEffectMultiple, "EdenSkillEffectMultiple", 0, Domain::Bool),
    eden(EdenPref::SkillEffectFlipOrder, "EdenSkillEffectFlipOrder", 0, Domain::Bool),
    eden(EdenPref::SkillEffectTextColour, "EdenSkillEffectTextColour", 0, Domain::Bool),
    eden(EdenPref::SkillEffectBarColour, "EdenSkillEffectBarColour", 0, Domain::Bool),
    row(EdenPref::SkillEffectTextSize, "EdenSkillEffectTextSize", crate::skillbar_effects::TEXT_PX_ROW),
    colour(EdenPref::SkillEffectColourText, "EdenSkillEffectColourText"),
    colour(EdenPref::SkillEffectColourBackground, "EdenSkillEffectColourBackground"),
    colour(EdenPref::SkillEffectColourProgress, "EdenSkillEffectColourProgress"),
    colour(EdenPref::SkillEffectColourBorder, "EdenSkillEffectColourBorder"),
    eden(EdenPref::OptionsHideInExplorable, "EdenOptionsHideInExplorable", 0, Domain::Bool),
    // `ObserverPlayerWindow.h` 38–50.
    eden(EdenPref::ObsPlayerTracking, "EdenObsPlayerTracking", 1, Domain::Bool),
    eden(EdenPref::ObsPlayerComparison, "EdenObsPlayerComparison", 1, Domain::Bool),
    eden(EdenPref::ObsPlayerOnSelf, "EdenObsPlayerOnSelf", 1, Domain::Bool),
    eden(EdenPref::ObsPlayerAttempts, "EdenObsPlayerAttempts", 0, Domain::Bool),
    eden(EdenPref::ObsPlayerCancels, "EdenObsPlayerCancels", 1, Domain::Bool),
    eden(EdenPref::ObsPlayerInterrupts, "EdenObsPlayerInterrupts", 1, Domain::Bool),
    eden(EdenPref::ObsPlayerFinishes, "EdenObsPlayerFinishes", 1, Domain::Bool),
    eden(EdenPref::ObsPlayerIntegrity, "EdenObsPlayerIntegrity", 0, Domain::Bool),
    eden(EdenPref::ObsPlayerDamage, "EdenObsPlayerDamage", 1, Domain::Bool),
    eden(EdenPref::ObsPlayerDamageDetails, "EdenObsPlayerDamageDetails", 1, Domain::Bool),
    // `ObserverPartyWindow.h` 37-53 (all on).
    eden(EdenPref::ObsPartyKills, "EdenObsPartyKills", 1, Domain::Bool),
    eden(EdenPref::ObsPartyDeaths, "EdenObsPartyDeaths", 1, Domain::Bool),
    eden(EdenPref::ObsPartyKdr, "EdenObsPartyKdr", 1, Domain::Bool),
    eden(EdenPref::ObsPartyCancels, "EdenObsPartyCancels", 1, Domain::Bool),
    eden(EdenPref::ObsPartyInterrupts, "EdenObsPartyInterrupts", 1, Domain::Bool),
    eden(EdenPref::ObsPartyKnockdowns, "EdenObsPartyKnockdowns", 1, Domain::Bool),
    eden(EdenPref::ObsPartyAttacksReceived, "EdenObsPartyAttacksReceived", 1, Domain::Bool),
    eden(EdenPref::ObsPartyAttacksDealt, "EdenObsPartyAttacksDealt", 1, Domain::Bool),
    eden(EdenPref::ObsPartyCritsReceived, "EdenObsPartyCritsReceived", 1, Domain::Bool),
    eden(EdenPref::ObsPartyCritsDealt, "EdenObsPartyCritsDealt", 1, Domain::Bool),
    eden(EdenPref::ObsPartySkillsReceived, "EdenObsPartySkillsReceived", 1, Domain::Bool),
    eden(EdenPref::ObsPartySkillsDealt, "EdenObsPartySkillsDealt", 1, Domain::Bool),
    eden(EdenPref::ObsPartySkillsUsed, "EdenObsPartySkillsUsed", 1, Domain::Bool),
    eden(EdenPref::ObsPartyDamageDealt, "EdenObsPartyDamageDealt", 1, Domain::Bool),
    eden(EdenPref::ObsPartyDamageReceived, "EdenObsPartyDamageReceived", 1, Domain::Bool),
    eden(EdenPref::ObsPartyHealingDealt, "EdenObsPartyHealingDealt", 1, Domain::Bool),
    eden(EdenPref::ObsPartyHealingReceived, "EdenObsPartyHealingReceived", 1, Domain::Bool),
    // "TTS Service": `web_feeds::tts::Provider::ALL`'s index.
    eden(EdenPref::TtsProvider, "EdenTtsProvider", 0, Domain::Range(0, 5)),
    eden(EdenPref::MarketPurchaseReport, "EdenMarketPurchaseReport", 1, Domain::Bool),
    eden(EdenPref::CompletionHeroPortraits, "EdenCompletionHeroPortraits", 0, Domain::Bool),
    // GWToolbox's automatic senders, all off (`GameSettings.h`
    // 96, 107, 115, 139–140).
    eden(EdenPref::AutoChestKey, "EdenAutoChestKey", 0, Domain::Bool),
    eden(EdenPref::AutoChestLockpick, "EdenAutoChestLockpick", 0, Domain::Bool),
    eden(EdenPref::DropUaOnCast, "EdenDropUaOnCast", 0, Domain::Bool),
    eden(EdenPref::AutoReturnOnDefeat, "EdenAutoReturnOnDefeat", 0, Domain::Bool),
    eden(EdenPref::AutoSkipCinematic, "EdenAutoSkipCinematic", 0, Domain::Bool),
    // OURS: it does nothing without `Py4GW_Reforged` beside Eden.
    eden(EdenPref::Py4Gw, crate::setup::settings::PY4GW_PREF, 1, Domain::Bool),
    // `CompletionWindow` (a window, hidden), `Settings`'
    // `hide_completed_missions = false`; `AudioSettings` (a module's window,
    // hidden here).
    eden(EdenPref::CompletionWindow, "EdenCompletionWindow", 0, Domain::Bool),
    eden(EdenPref::CompletionHideDone, "EdenCompletionHideDone", 0, Domain::Bool),
    eden(EdenPref::AudioWindow, "EdenAudioWindow", 0, Domain::Bool),
    // `PlaystyleRestrictionsWindow` (a window, hidden).
    eden(EdenPref::PlaystyleWindow, "EdenPlaystyleWindow", 0, Domain::Bool),
    // Eden's master switch off; `TextToSpeechModule.h` 20–32 the rest.
    eden(EdenPref::TtsDialogs, "EdenTtsDialogs", 0, Domain::Bool),
    eden(EdenPref::TtsFirstSentence, "EdenTtsFirstSentence", 1, Domain::Bool),
    eden(EdenPref::TtsFirstDialog, "EdenTtsFirstDialog", 0, Domain::Bool),
    eden(EdenPref::TtsStopOnClose, "EdenTtsStopOnClose", 0, Domain::Bool),
    eden(EdenPref::TtsOutposts, "EdenTtsOutposts", 1, Domain::Bool),
    eden(EdenPref::TtsExplorable, "EdenTtsExplorable", 1, Domain::Bool),
    eden(EdenPref::TtsGoodbyes, "EdenTtsGoodbyes", 1, Domain::Bool),
    eden(EdenPref::TtsBubblesOutpost, "EdenTtsBubblesOutpost", 1, Domain::Bool),
    eden(EdenPref::TtsBubblesExplorable, "EdenTtsBubblesExplorable", 0, Domain::Bool),
    eden(EdenPref::TtsBubblesParty, "EdenTtsBubblesParty", 0, Domain::Bool),
    eden(EdenPref::TtsNonFriendly, "EdenTtsNonFriendly", 1, Domain::Bool),
    eden(
        EdenPref::TtsBubbleRange,
        // The float's bits (`npc_speech::range_word`); a new key, so a
        // whole-number value saved before is not read as bits.
        "EdenTtsBubbleRangeFloat",
        crate::npc_speech::range_word(crate::npc_speech::EARSHOT),
        Domain::Range(
            0,
            crate::npc_speech::range_word(crate::npc_speech::MAX_BUBBLE_RANGE),
        ),
    ),
    // `play_speech_from_race_<name>` (`TextToSpeechModule.cpp` 1832-1838).
    eden(EdenPref::TtsRaceHuman, "EdenTtsRaceHuman", 1, Domain::Bool),
    eden(EdenPref::TtsRaceCharr, "EdenTtsRaceCharr", 1, Domain::Bool),
    eden(EdenPref::TtsRaceNorn, "EdenTtsRaceNorn", 1, Domain::Bool),
    eden(EdenPref::TtsRaceAsura, "EdenTtsRaceAsura", 1, Domain::Bool),
    eden(EdenPref::TtsRaceTengu, "EdenTtsRaceTengu", 1, Domain::Bool),
    eden(EdenPref::TtsRaceDwarf, "EdenTtsRaceDwarf", 1, Domain::Bool),
    eden(EdenPref::TtsRaceCentaur, "EdenTtsRaceCentaur", 1, Domain::Bool),
    // `play_speech_from_vendors` (`TextToSpeechModule.h`'s default, on).
    eden(EdenPref::TtsVendors, "EdenTtsVendors", 1, Domain::Bool),
    eden(EdenPref::QuestPathDotted, "EdenQuestPathDotted", 1, Domain::Bool),
    // `QuestModule`'s `line_width{1.f, true}`: 1 gwinch. A new key (the
    // float's bits); a saved `EdenQuestPathThickness` (whole pixels) reads
    // as that many pixels (`OLD_QUEST_THICKNESS_KEY`).
    eden(EdenPref::QuestPathWidth, "EdenQuestPathWidth", 1.0_f32.to_bits(), LINE_WIDTH_DOMAIN),
    eden(EdenPref::QuestPathWidthPixels, "EdenQuestPathWidthPixels", 0, Domain::Bool),
    // `GameWorldRenderer.cpp` 28-38 / 566-572.
    colour(EdenPref::QuestLineColour, "EdenQuestLineColour"),
    eden(
        EdenPref::QuestLineDistance,
        "EdenQuestLineDistance",
        QUEST_LINE_DISTANCE_DEFAULT,
        Domain::Range(
            crate::quest_path::drape::RENDER_DISTANCE_RANGE.0,
            crate::quest_path::drape::RENDER_DISTANCE_RANGE.1,
        ),
    ),
    eden(EdenPref::QuestLineFog, "EdenQuestLineFog", QUEST_LINE_FOG_DEFAULT, Domain::Range(0, PERCENT_MAX)),
    eden(EdenPref::QuestLineOcclude, "EdenQuestLineOcclude", 0, Domain::Bool),
    // `ItemTooltipModule.cpp` 37 / 55.
    colour(EdenPref::PriceColour, "EdenPriceColour"),
    colour(EdenPref::NicholasColour, "EdenNicholasColour"),
    colour(EdenPref::ChatTimestampColour, "EdenChatTimestampColour"),
    colour(EdenPref::BondsLowAttributeOverlay, "EdenBondsLowAttributeOverlay"),
    // `FriendListWindow.h` `Settings` (the show-as modes:
    // OURS default Window, the client's own window).
    eden(EdenPref::FriendsShowMyStatus, "EdenFriendsShowMyStatus", 1, Domain::Bool),
    eden(EdenPref::FriendsOutpostShowAs, "EdenFriendsOutpostShowAs", 0, Domain::Range(0, 2)),
    eden(EdenPref::FriendsExplorableShowAs, "EdenFriendsExplorableShowAs", 0, Domain::Range(0, 2)),
    eden(EdenPref::FriendsLockSize, "EdenFriendsLockSize", 1, Domain::Bool),
    eden(EdenPref::FriendsLockMove, "EdenFriendsLockMove", 0, Domain::Bool),
    colour(EdenPref::FriendsHoverColour, "EdenFriendsHoverColour"),
    // `FriendListWindow.h` 149 (GWToolbox on; on here too).
    eden(EdenPref::FriendsAddOfflineWhispered, "EdenFriendsAddOfflineWhispered", 1, Domain::Bool),
    // `ChatCommands.h` 31.
    eden(EdenPref::TitleCommandDefault, "EdenTitleCommandDefault", crate::qol::title_cmd::title::LIGHTBRINGER, Domain::Range(0, crate::qol::title_cmd::REMOVE_CURRENT)),
    // `GameWorldRenderer.cpp` 38 / 595.
    eden(EdenPref::QuestLineLift, "EdenQuestLineLift", QUEST_LINE_LIFT_DEFAULT, Domain::Range(crate::quest_path::drape::Z_LIFT_RANGE.0, crate::quest_path::drape::Z_LIFT_RANGE.1)),
    // `ChatSettings` / `GameSettings` channel colours, token colours.
    colour(EdenPref::ChatSenderLocal, "EdenChatSenderLocal"),
    colour(EdenPref::ChatMessageLocal, "EdenChatMessageLocal"),
    colour(EdenPref::ChatSenderGuild, "EdenChatSenderGuild"),
    colour(EdenPref::ChatMessageGuild, "EdenChatMessageGuild"),
    colour(EdenPref::ChatSenderTeam, "EdenChatSenderTeam"),
    colour(EdenPref::ChatMessageTeam, "EdenChatMessageTeam"),
    colour(EdenPref::ChatSenderTrade, "EdenChatSenderTrade"),
    colour(EdenPref::ChatMessageTrade, "EdenChatMessageTrade"),
    colour(EdenPref::ChatSenderAlliance, "EdenChatSenderAlliance"),
    colour(EdenPref::ChatMessageAlliance, "EdenChatMessageAlliance"),
    colour(EdenPref::ChatSenderWhispers, "EdenChatSenderWhispers"),
    colour(EdenPref::ChatMessageWhispers, "EdenChatMessageWhispers"),
    colour(EdenPref::ChatSenderEmotes, "EdenChatSenderEmotes"),
    colour(EdenPref::ChatMessageEmotes, "EdenChatMessageEmotes"),
    colour(EdenPref::ChatSenderOther, "EdenChatSenderOther"),
    colour(EdenPref::ChatMessageOther, "EdenChatMessageOther"),
    colour(EdenPref::ChatTokenCinName, "EdenChatTokenCinName"),
    colour(EdenPref::ChatTokenItemCommon, "EdenChatTokenItemCommon"),
    colour(EdenPref::ChatTokenItemEnhance, "EdenChatTokenItemEnhance"),
    colour(EdenPref::ChatTokenItemUncommon, "EdenChatTokenItemUncommon"),
    colour(EdenPref::ChatTokenItemRare, "EdenChatTokenItemRare"),
    colour(EdenPref::ChatTokenItemUnique, "EdenChatTokenItemUnique"),
    colour(EdenPref::ChatTokenItemUniquePvp, "EdenChatTokenItemUniquePvp"),
    colour(EdenPref::ChatTokenItemDull, "EdenChatTokenItemDull"),
    colour(EdenPref::ChatTokenItemBasic, "EdenChatTokenItemBasic"),
    colour(EdenPref::ChatTokenItemBonus, "EdenChatTokenItemBonus"),
    colour(EdenPref::ChatTokenItemAssign, "EdenChatTokenItemAssign"),
    colour(EdenPref::ChatTokenItemCustom, "EdenChatTokenItemCustom"),
    colour(EdenPref::ChatTokenItemRestrict, "EdenChatTokenItemRestrict"),
    colour(EdenPref::ChatTokenItemSell, "EdenChatTokenItemSell"),
    colour(EdenPref::ChatTokenLabel, "EdenChatTokenLabel"),
    colour(EdenPref::ChatTokenQuest, "EdenChatTokenQuest"),
    colour(EdenPref::ChatTokenSkillDull, "EdenChatTokenSkillDull"),
    colour(EdenPref::ChatTokenWarning, "EdenChatTokenWarning"),
    eden(EdenPref::ClockWidgetTextSize, "EdenClockWidgetTextSize", CLOCK_TEXT_PX.1, Domain::Range(CLOCK_TEXT_PX.0, CLOCK_TEXT_PX.1)),
    eden(EdenPref::ClockWidgetX, "EdenClockWidgetX", 0, Domain::Range(0, PLACE_MAX_PX)),
    eden(EdenPref::ClockWidgetY, "EdenClockWidgetY", 0, Domain::Range(0, PLACE_MAX_PX)),
    eden(EdenPref::ClockWidgetW, "EdenClockWidgetW", 0, Domain::Range(0, PLACE_MAX_PX)),
    eden(EdenPref::ClockWidgetH, "EdenClockWidgetH", 0, Domain::Range(0, PLACE_MAX_PX)),
    // OURS, 100 % (off).
    eden(EdenPref::RenderScale, "EdenRenderScale", RENDER_SCALE_OFF, Domain::Set(&RENDER_SCALES)),
    // Append above this line
    // `ToastNotifications::Settings`' defaults
    // (`ToastNotifications.h` 23–48).
    eden(EdenPref::ToastWhenFocused, "EdenToastWhenFocused", 0, Domain::Bool),
    eden(EdenPref::ToastWhenBackground, "EdenToastWhenBackground", 1, Domain::Bool),
    eden(EdenPref::ToastWhenMinimised, "EdenToastWhenMinimised", 1, Domain::Bool),
    eden(EdenPref::ToastInOutpost, "EdenToastInOutpost", 1, Domain::Bool),
    eden(EdenPref::ToastInExplorable, "EdenToastInExplorable", 1, Domain::Bool),
    eden(EdenPref::ToastWhisper, "EdenToastWhisper", 1, Domain::Bool),
    eden(EdenPref::ToastGuild, "EdenToastGuild", 0, Domain::Bool),
    eden(EdenPref::ToastAlliance, "EdenToastAlliance", 0, Domain::Bool),
    eden(EdenPref::ToastTeam, "EdenToastTeam", 0, Domain::Bool),
    eden(EdenPref::ToastLastToReady, "EdenToastLastToReady", 0, Domain::Bool),
    eden(EdenPref::ToastInvite, "EdenToastInvite", 0, Domain::Bool),
    eden(EdenPref::ToastEveryoneReady, "EdenToastEveryoneReady", 0, Domain::Bool),
    eden(EdenPref::ToastResurrected, "EdenToastResurrected", 0, Domain::Bool),
    eden(EdenPref::FlashWhisper, "EdenFlashWhisper", 1, Domain::Bool),
    eden(EdenPref::FlashGuild, "EdenFlashGuild", 0, Domain::Bool),
    eden(EdenPref::FlashAlliance, "EdenFlashAlliance", 0, Domain::Bool),
    eden(EdenPref::FlashTeam, "EdenFlashTeam", 0, Domain::Bool),
    eden(EdenPref::FlashLastToReady, "EdenFlashLastToReady", 0, Domain::Bool),
    eden(EdenPref::FlashInvite, "EdenFlashInvite", 0, Domain::Bool),
    eden(EdenPref::FlashEveryoneReady, "EdenFlashEveryoneReady", 0, Domain::Bool),
    eden(EdenPref::FlashResurrected, "EdenFlashResurrected", 0, Domain::Bool),
    eden(EdenPref::ToastChangeTitle, "EdenToastChangeTitle", 0, Domain::Bool),
    eden(EdenPref::BackupTextFiles, "EdenBackupTextFiles", 1, Domain::Bool),
    eden(EdenPref::BackupImageFiles, "EdenBackupImageFiles", 0, Domain::Bool),
    eden(EdenPref::BackupAudioFiles, "EdenBackupAudioFiles", 0, Domain::Bool),
    eden(EdenPref::DiscordEnabled, "EdenDiscordEnabled", 0, Domain::Bool),
    eden(EdenPref::DiscordHideOffline, "EdenDiscordHideOffline", 1, Domain::Bool),
    eden(EdenPref::DiscordShowLocation, "EdenDiscordShowLocation", 1, Domain::Bool),
    eden(EdenPref::DiscordShowCharacter, "EdenDiscordShowCharacter", 1, Domain::Bool),
    eden(EdenPref::DiscordShowParty, "EdenDiscordShowParty", 1, Domain::Bool),
    eden(EdenPref::Teamspeak3Enabled, "EdenTeamspeak3Enabled", 0, Domain::Bool),
    eden(EdenPref::Teamspeak5Enabled, "EdenTeamspeak5Enabled", 0, Domain::Bool),
    eden(EdenPref::TwitchEnabled, "EdenTwitchEnabled", 0, Domain::Bool),
    eden(EdenPref::TwitchShowMessages, "EdenTwitchShowMessages", 1, Domain::Bool),
    eden(EdenPref::TwitchNotifyLeave, "EdenTwitchNotifyLeave", 1, Domain::Bool),
    eden(EdenPref::TwitchNotifyJoin, "EdenTwitchNotifyJoin", 1, Domain::Bool),
    // `Colors::RGB(0xAD, 0x83, 0xFA)`.
    eden(EdenPref::TwitchColour, "EdenTwitchColour", 0xffad_83fa, crate::qol::colour::DOMAIN),
    // `DownloadSpeedModule.h` (on: the module is enabled once installed).
    eden(EdenPref::DownloadSpeed, "EdenDownloadSpeed", 1, Domain::Bool),
    // `GoldWidget.h`, `FpsWidget.h`: hidden until shown, as every widget.
    eden(EdenPref::GoldWidget, "EdenGoldWidget", 0, Domain::Bool),
    size(EdenPref::GoldTextSize, "EdenGoldTextSize", 13),
    colour(EdenPref::GoldTextColour, "EdenGoldTextColour"),
    eden(EdenPref::FpsWidget, "EdenFpsWidget", 0, Domain::Bool),
    size(EdenPref::FpsTextSize, "EdenFpsTextSize", 14),
    colour(EdenPref::FpsTextColour, "EdenFpsTextColour"),
    eden(EdenPref::BreakoutGold, "EdenBreakoutGold", 0, Domain::Bool),
    eden(EdenPref::BreakoutFps, "EdenBreakoutFps", 0, Domain::Bool),
    // The widgets' "Show in main window", off.
    shown_in_main(EdenPref::MainShowAlcohol, "EdenMainShowAlcohol"),
    shown_in_main(EdenPref::MainShowBonds, "EdenMainShowBonds"),
    shown_in_main(EdenPref::MainShowBountyKills, "EdenMainShowBountyKills"),
    shown_in_main(EdenPref::MainShowClock, "EdenMainShowClock"),
    shown_in_main(EdenPref::MainShowDistance, "EdenMainShowDistance"),
    shown_in_main(EdenPref::MainShowCorpses, "EdenMainShowCorpses"),
    shown_in_main(EdenPref::MainShowFps, "EdenMainShowFps"),
    shown_in_main(EdenPref::MainShowFavor, "EdenMainShowFavor"),
    shown_in_main(EdenPref::MainShowGold, "EdenMainShowGold"),
    shown_in_main(EdenPref::MainShowHealth, "EdenMainShowHealth"),
    shown_in_main(EdenPref::MainShowLatency, "EdenMainShowLatency"),
    shown_in_main(EdenPref::MainShowServerInfo, "EdenMainShowServerInfo"),
    shown_in_main(EdenPref::MainShowTimer, "EdenMainShowTimer"),
    shown_in_main(EdenPref::MainShowTitleTracker, "EdenMainShowTitleTracker"),
    shown_in_main(EdenPref::MainShowVanquish, "EdenMainShowVanquish"),
    // `ToolboxSettings.cpp` `optional_modules`: each of these modules is
    // enabled by default.
    eden(EdenPref::BackupModule, "EdenBackupModule", 1, Domain::Bool),
    eden(EdenPref::CameraUnlockModule, "EdenCameraUnlockModule", 1, Domain::Bool),
    eden(EdenPref::GamepadModule, "EdenGamepadModule", 1, Domain::Bool),
    eden(EdenPref::LoginModule, "EdenLoginModule", 1, Domain::Bool),
    eden(EdenPref::MouseFixModule, "EdenMouseFixModule", 1, Domain::Bool),
    eden(EdenPref::PriceCheckerModule, "EdenPriceCheckerModule", 1, Domain::Bool),
    eden(EdenPref::ResignLogModule, "EdenResignLogModule", 1, Domain::Bool),
    eden(EdenPref::ToastModule, "EdenToastModule", 1, Domain::Bool),
    eden(EdenPref::ChatFilterModule, "EdenChatFilterModule", 1, Domain::Bool),
    eden(EdenPref::ItemFilterModule, "EdenItemFilterModule", 1, Domain::Bool),
    eden(EdenPref::ItemTooltipModule, "EdenItemTooltipModule", 1, Domain::Bool),
    eden(EdenPref::HintsModule, "EdenHintsModule", 1, Domain::Bool),
    eden(EdenPref::QuestModule, "EdenQuestModule", 1, Domain::Bool),
    eden(EdenPref::PartyWindowModule, "EdenPartyWindowModule", 1, Domain::Bool),
    eden(EdenPref::WorldRendererModule, "EdenWorldRendererModule", 1, Domain::Bool),
    // `ActiveQuestWidget.h`: hidden until shown, as every widget.
    eden(EdenPref::ActiveQuestWidget, "EdenActiveQuestWidget", 0, Domain::Bool),
    eden(EdenPref::BreakoutActiveQuest, "EdenBreakoutActiveQuest", 0, Domain::Bool),
    shown_in_main(EdenPref::MainShowActiveQuest, "EdenMainShowActiveQuest"),
    // Day and Night: `GwForeverWindow.cpp` and its settings' structs
    // (`Windows/GwForever/{Environment,SceneRenderer,WaterMaterial,
    // Lights,SunShadows}.h`). The switch over it all is off, the rest as
    // there; how each is stored: `crate::day_night::rows`.
    eden(EdenPref::DayNight, "EdenDayNight", 0, Domain::Bool),
    eden(EdenPref::DayNightAdvanced, "EdenDayNightAdvanced", 0, Domain::Bool),
    eden(EdenPref::DayNightReplaceSky, "EdenDayNightReplaceSky", 0, Domain::Bool),
    on(EdenPref::DayNightClouds, "EdenDayNightClouds"),
    on(EdenPref::DayNightSunAndMoon, "EdenDayNightSunAndMoon"),
    on(EdenPref::DayNightMapClouds, "EdenDayNightMapClouds"),
    on(EdenPref::DayNightMapCanopy, "EdenDayNightMapCanopy"),
    on(EdenPref::DayNightStars, "EdenDayNightStars"),
    on(EdenPref::DayNightMilkyWay, "EdenDayNightMilkyWay"),
    on(EdenPref::DayNightMoonlight, "EdenDayNightMoonlight"),
    on(EdenPref::DayNightHaze, "EdenDayNightHaze"),
    on(EdenPref::DayNightChangeTime, "EdenDayNightChangeTime"),
    row(EdenPref::DayNightClockMode, "EdenDayNightClockMode", [1, 0, 3]),
    row(EdenPref::DayNightCycleMinutes, "EdenDayNightCycleMinutes", crate::day_night::rows::CYCLE_MINUTES),
    row(EdenPref::DayNightCycleOffset, "EdenDayNightCycleOffset", [0, 0, 2399]),
    row(EdenPref::DayNightFixedHour, "EdenDayNightFixedHour", crate::day_night::rows::FIXED_HOUR),
    eden(EdenPref::DayNightPlaceSun, "EdenDayNightPlaceSun", 0, Domain::Bool),
    row(EdenPref::DayNightSunAzimuth, "EdenDayNightSunAzimuth", crate::day_night::rows::SUN_AZIMUTH),
    row(EdenPref::DayNightSunElevation, "EdenDayNightSunElevation", crate::day_night::rows::SUN_ELEVATION),
    row(EdenPref::DayNightRegion, "EdenDayNightRegion", [0, 0, 9]),
    row(EdenPref::DayNightCloudKind, "EdenDayNightCloudKind", [0, 0, 7]),
    row(EdenPref::DayNightAuroraMode, "EdenDayNightAuroraMode", [0, 0, 2]),
    row(EdenPref::DayNightCloudSpeed, "EdenDayNightCloudSpeed", [100, 0, 300]),
    row(EdenPref::DayNightSkyStyle, "EdenDayNightSkyStyle", [88, 0, 100]),
    row(EdenPref::DayNightStyleStrength, "EdenDayNightStyleStrength", [85, 0, 100]),
    row(EdenPref::DayNightAmbience, "EdenDayNightAmbience", [30, 0, 100]),
    row(EdenPref::DayNightSunRays, "EdenDayNightSunRays", [75, 0, 150]),
    row(EdenPref::DayNightSunGlow, "EdenDayNightSunGlow", [30, 0, 100]),
    row(EdenPref::DayNightMoonRays, "EdenDayNightMoonRays", [70, 0, 150]),
    row(EdenPref::DayNightMoonStrength, "EdenDayNightMoonStrength", [55, 0, 100]),
    row(EdenPref::DayNightNightLight, "EdenDayNightNightLight", [12, 0, 100]),
    row(EdenPref::DayNightGalaxyStrength, "EdenDayNightGalaxyStrength", [59, 0, 100]),
    row(EdenPref::DayNightGalaxyAngle, "EdenDayNightGalaxyAngle", [147, 0, 360]),
    row(EdenPref::DayNightAuroraStrength, "EdenDayNightAuroraStrength", [100, 0, 200]),
    on(EdenPref::DayNightWater, "EdenDayNightWater"),
    row(EdenPref::DayNightWaterStrength, "EdenDayNightWaterStrength", [76, 0, 100]),
    row(EdenPref::DayNightWaterRipples, "EdenDayNightWaterRipples", [88, 0, 200]),
    row(EdenPref::DayNightWaterSpeed, "EdenDayNightWaterSpeed", [100, 0, 300]),
    row(EdenPref::DayNightWaterSparkle, "EdenDayNightWaterSparkle", [46, 0, 100]),
    row(EdenPref::DayNightWaterTint, "EdenDayNightWaterTint", [48, 0, 100]),
    on(EdenPref::DayNightFireLights, "EdenDayNightFireLights"),
    row(EdenPref::DayNightFireStrength, "EdenDayNightFireStrength", [250, 0, 500]),
    row(EdenPref::DayNightFireRadius, "EdenDayNightFireRadius", [360, 150, 800]),
    on(EdenPref::DayNightFireFlicker, "EdenDayNightFireFlicker"),
    row(EdenPref::DayNightFireCount, "EdenDayNightFireCount", [16, 1, 32]),
    eden(EdenPref::DayNightFireShadows, "EdenDayNightFireShadows", 0, Domain::Bool),
    on(EdenPref::DayNightSpellLights, "EdenDayNightSpellLights"),
    on(EdenPref::DayNightGlowLights, "EdenDayNightGlowLights"),
    row(EdenPref::DayNightLightGlow, "EdenDayNightLightGlow", [80, 0, 100]),
    row(EdenPref::DayNightHighlights, "EdenDayNightHighlights", [100, 0, 200]),
    on(EdenPref::DayNightShadows, "EdenDayNightShadows"),
    row(EdenPref::DayNightShadowStrength, "EdenDayNightShadowStrength", [60, 0, 100]),
    row(EdenPref::DayNightShadowHardening, "EdenDayNightShadowHardening", [100, 0, 200]),
    row(EdenPref::DayNightShadowTint, "EdenDayNightShadowTint", [100, 0, 100]),
    row(EdenPref::DayNightShadowDistance, "EdenDayNightShadowDistance", [2400, 1200, 4800]),
    on(EdenPref::DayNightCharacterShadows, "EdenDayNightCharacterShadows"),
    row(EdenPref::DayNightCharacterShadowDistance, "EdenDayNightCharacterShadowDistance", [900, 400, 3000]),
    on(EdenPref::DayNightReplaceShadows, "EdenDayNightReplaceShadows"),
    on(EdenPref::DayNightHighResShadows, "EdenDayNightHighResShadows"),
    on(EdenPref::DayNightSharpen, "EdenDayNightSharpen"),
    row(EdenPref::DayNightSharpenStrength, "EdenDayNightSharpenStrength", [30, 0, 100]),
    on(EdenPref::DayNightGrade, "EdenDayNightGrade"),
    row(EdenPref::DayNightExposure, "EdenDayNightExposure", [100, 50, 150]),
    row(EdenPref::DayNightContrast, "EdenDayNightContrast", [100, 0, 500]),
    row(EdenPref::DayNightVibrance, "EdenDayNightVibrance", [100, 0, 1000]),
    row(EdenPref::DayNightWarmth, "EdenDayNightWarmth", [100, 0, 1000]),
    eden(EdenPref::DayNightWindow, "EdenDayNightWindow", 0, Domain::Bool),
    shown_in_main(EdenPref::MainShowDayNight, "EdenMainShowDayNight"),
    eden(EdenPref::BreakoutDayNight, "EdenBreakoutDayNight", 0, Domain::Bool),
    // Append above this line
    // append new rows above this line
];
