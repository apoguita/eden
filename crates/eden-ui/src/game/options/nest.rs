//! The Eden tab's nested layout (**OURS**): the registered settings
//! ([`super::registry::SETTINGS`])
//! grouped by **feature**, the features by **section** — the section tabs on
//! top, a section's features as a list down the left of the page, the picked
//! feature's rows on the right.
//!
//! Display only: pref keys, `eden.toml`, `/config` names and the search's
//! results are the registry's, unchanged. A row's place is decided here, in
//! three small tables, so a reshuffle edits one line:
//!
//! 1. [`Feature::section`]: which section a feature is listed in;
//! 2. [`feature_of_file`]: a GWToolbox file's rows → one feature;
//! 3. [`feature_of_pref`]: the rows that need their own answer
//!    (`GameSettings.cpp`'s, Eden's own, a few split files).
//!
//! A window's "Show in main window" box follows its window's feature
//! (`eden_client::qol::main_window::WINDOWS`) and reads "Show in main
//! window" there (GWToolbox's `ToolboxUIElement.cpp` 545), or "`<window>` in
//! main window" where a feature has several windows (the Observer's): its
//! registry label is the window's name, which the window's own switch may
//! show too (the search still finds it by that name).
//!
//! **Rules**: no "quality of life" header; one feature lives in
//! one section; features with at most [`SMALL_FEATURE`] rows share the
//! section's first list entry, "General", each under its own name; inside a
//! feature the rows go: show the window, show in the main window, behaviour,
//! colours, list editors ([`rank`]), otherwise in the registry's order.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use eden_client::eden_text::EdenText as T;
use eden_client::options::{EdenPref as P, PrefId};
use eden_client::qol::lists::ListId;
use eden_client::qol::main_window::{Target as MainTarget, WIDGETS, WINDOWS, elements};

use super::pages::{Action, Row, Text};
use super::registry::{Control, Origin, SETTINGS, Setting, Target};

/// A feature with at most this many rows is listed under "General".
pub const SMALL_FEATURE: usize = 2;

/// A section: one tab of the Eden tab's second row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    /// The main window, widgets, the search, notifications, audio, hints.
    General,
    /// `GameSettings.cpp`'s rows by topic.
    Gameplay,
    /// The party window, hero panels, builds.
    Party,
    /// Skill bar, effects, health and the combat widgets.
    Combat,
    /// Chat, its filter, colours, the friend list, trade.
    Chat,
    /// Inventory, tooltips, drops, pcons.
    Items,
    /// Quests, travel, the maps.
    Maps,
    /// Timers and the tracking windows.
    Trackers,
    /// Weather, the renderer, game effects.
    Graphics,
    /// Sound and speech.
    Audio,
}

impl Section {
    /// Every one, in tab order.
    pub const ALL: [Self; 10] = [
        Self::General,
        Self::Gameplay,
        Self::Party,
        Self::Combat,
        Self::Chat,
        Self::Items,
        Self::Maps,
        Self::Trackers,
        Self::Graphics,
        Self::Audio,
    ];

    /// Its tab's text: the client's word where it has one in every language
    /// (as `Category::label` took them), else Eden's.
    #[must_use]
    pub const fn label(self) -> Text {
        match self {
            Self::General => Text::Eden(T::NestGeneral),
            Self::Gameplay => Text::Eden(T::NestGameplay),
            Self::Party => Text::Eden(T::NestParty),
            Self::Combat => Text::Client(0x9aee),
            Self::Chat => Text::Client(0x34d),
            Self::Items => Text::Client(0x9d0f),
            Self::Maps => Text::Eden(T::OptionsCategoryMaps),
            Self::Trackers => Text::Eden(T::NestTrackers),
            Self::Graphics => Text::Client(0x972c),
            Self::Audio => Text::Eden(T::NestAudio),
        }
    }

    /// Its tab starts a new line when the section
    /// tabs do not fit one line ("Trackers" opens the second, with
    /// "Graphics", not "Graphics" alone).
    #[must_use]
    pub const fn starts_line(self) -> bool {
        matches!(self, Self::Trackers)
    }
}

/// A feature: one entry of a section's list (or, when small, one heading on
/// its "General" page). Declared in list order within each section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[allow(missing_docs, reason = "each is named by its label, below")]
pub enum Feature {
    // General
    MainWindow,
    Widgets,
    /// The toolbox windows' look (GWToolbox's `ToolboxTheme`).
    Windows,
    Search,
    Notifications,
    Audio,
    Speech,
    Hints,
    HideNames,
    Hotkeys,
    /// GWToolbox's `PacketLoggerWindow`.
    PacketLogger,
    /// GWToolbox's `TargetInfoWindow`.
    TargetInfo,
    /// GWToolbox's `InfoWindow`.
    Info,
    /// GWToolbox's `StringDecoderWindow`.
    StringDecoder,
    /// GWToolbox's `PerformanceWindow`.
    Performance,
    /// GWToolbox's `SkillListingWindow`.
    SkillList,
    /// GWToolbox's `DoorMonitorWindow`.
    DoorMonitor,
    /// GWToolbox's `GuildWarsPreferencesWindow`.
    GamePreferences,
    /// GWToolbox's `BackupModule`.
    Backup,
    /// GWToolbox's `DownloadSpeedModule`.
    DownloadSpeed,
    /// GWToolbox's `DiscordModule` (not built).
    Discord,
    /// GWToolbox's Teamspeak 3 and 5 modules.
    Teamspeak,
    /// GWToolbox's `TwitchModule`.
    Twitch,
    /// Every toolbox window's layout
    /// rows on one page, the same rows (the same prefs) each window's own
    /// page shows (`settings_of`).
    ToolboxWindows,
    // Gameplay
    Camera,
    /// The health bars' size, and the pointer to the Agent Appearance rules
    /// ([`note_of`]).
    NameTags,
    Dialogs,
    AutoActions,
    Experience,
    WindowFocus,
    /// GWToolbox's `PlaystyleRestrictionsWindow`.
    Playstyle,
    // Party & Builds
    PartyWindow,
    HeroPanels,
    PartySearch,
    Builds,
    HeroBuilds,
    Reroll,
    // Combat
    Skillbar,
    /// GWToolbox's `SkillMonitorWidget`.
    SkillMonitor,
    Effects,
    Health,
    Distance,
    Enemies,
    Corpses,
    Bonds,
    Damage,
    PartyStats,
    Floaters,
    // Chat
    Chat,
    Commands,
    Transmo,
    Filter,
    Colours,
    TokenColours,
    FriendList,
    Trade,
    Market,
    PartyBroadcast,
    // Items
    Inventory,
    Tooltip,
    Drops,
    Pcons,
    Alcohol,
    AccountInv,
    /// GWToolbox's `ArmoryWindow`.
    Armory,
    PriceChecker,
    MaterialPrices,
    // Maps
    Quests,
    Pathfinding,
    Travel,
    Minimap,
    WorldRender,
    WorldMap,
    Cartographer,
    // Trackers
    Timer,
    Objectives,
    Clock,
    Latency,
    /// GWToolbox's `GoldWidget`.
    Gold,
    /// GWToolbox's `FpsWidget`.
    FpsWidget,
    /// GWToolbox's `ActiveQuestWidget`.
    ActiveQuest,
    ServerInfo,
    Titles,
    Daily,
    Completion,
    Favor,
    /// GWToolbox's Playbooks (the widget and the window).
    Playbooks,
    Vanquish,
    Notepad,
    Observer,
    /// GWToolbox's `BountyKillTrackerWidget`.
    BountyKills,
    /// GWToolbox's `FactionLeaderboardWindow`.
    FactionLeaderboard,
    /// GWToolbox's `DupingWindow` (the Domain of Anguish tormentor counts).
    Duping,
    // Graphics
    Weather,
    /// GWToolbox's `GwForeverWindow` ("Day and Night").
    DayNight,
    Renderer,
    GameEffects,
    /// GWToolbox's `AgentAppearanceWindow`.
    AgentAppearance,
    Fps,
    /// GWToolbox's `SkillRangeRingsModule`.
    SkillRings,
    /// GWToolbox's `DangerRingsModule`.
    DangerRings,
    /// GWToolbox's `LootBeaconsModule`.
    LootBeacons,
    /// The texture packs.
    Mods,
}

impl Feature {
    /// Every one, in list order.
    pub const ALL: [Self; 103] = {
        use Feature as F;
        [
            F::MainWindow,
            F::Widgets,
            F::Windows,
            F::Search,
            F::Notifications,
            F::Audio,
            F::Speech,
            F::Hints,
            F::HideNames,
            F::Hotkeys,
            F::PacketLogger,
            F::Info,
            F::StringDecoder,
            F::Performance,
            F::SkillList,
            F::DoorMonitor,
            F::GamePreferences,
            F::Backup,
            F::DownloadSpeed,
            F::ToolboxWindows,
            F::Camera,
            F::NameTags,
            F::Dialogs,
            F::AutoActions,
            F::Experience,
            F::WindowFocus,
            F::Playstyle,
            F::PartyWindow,
            F::HeroPanels,
            F::PartySearch,
            F::Builds,
            F::HeroBuilds,
            F::Reroll,
            F::Skillbar,
            F::SkillMonitor,
            F::Effects,
            F::Health,
            F::Distance,
            F::Enemies,
            F::Corpses,
            F::Bonds,
            F::Damage,
            F::PartyStats,
            F::Floaters,
            F::TargetInfo,
            F::Chat,
            F::Commands,
            F::Transmo,
            F::Filter,
            F::Colours,
            F::TokenColours,
            F::FriendList,
            F::Trade,
            F::Market,
            F::PartyBroadcast,
            F::Discord,
            F::Teamspeak,
            F::Twitch,
            F::Inventory,
            F::Tooltip,
            F::Drops,
            F::Pcons,
            F::Alcohol,
            F::AccountInv,
            F::Armory,
            F::PriceChecker,
            F::MaterialPrices,
            F::Quests,
            F::ActiveQuest,
            F::Pathfinding,
            F::Travel,
            F::Minimap,
            F::WorldRender,
            F::WorldMap,
            F::Cartographer,
            F::Timer,
            F::Objectives,
            F::Clock,
            F::Latency,
            F::Gold,
            F::FpsWidget,
            F::ServerInfo,
            F::Titles,
            F::Daily,
            F::Completion,
            F::Favor,
            F::Playbooks,
            F::Vanquish,
            F::Notepad,
            F::Observer,
            F::BountyKills,
            F::FactionLeaderboard,
            F::Duping,
            F::Weather,
            F::DayNight,
            F::Renderer,
            F::GameEffects,
            F::AgentAppearance,
            F::Fps,
            F::SkillRings,
            F::DangerRings,
            F::LootBeacons,
            F::Mods,
        ]
    };

    /// Table 1: the section it is listed in.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one match arm per feature")]
    pub const fn section(self) -> Section {
        use Feature as F;
        match self {
            F::MainWindow
            | F::Widgets
            | F::Windows
            | F::Search
            | F::Notifications
            | F::Hints
            | F::HideNames
            | F::Hotkeys
            | F::PacketLogger
            | F::Info
            | F::StringDecoder
            | F::SkillList
            | F::GamePreferences
            | F::Backup
            | F::DownloadSpeed
            | F::ToolboxWindows => Section::General,
            F::Camera
            | F::NameTags
            | F::Dialogs
            | F::AutoActions
            | F::Experience
            | F::WindowFocus
            | F::Playstyle => Section::Gameplay,
            F::PartyWindow
            | F::HeroPanels
            | F::PartySearch
            | F::Builds
            | F::HeroBuilds
            | F::Reroll => Section::Party,
            F::Skillbar
            | F::SkillMonitor
            | F::Effects
            | F::Health
            | F::Distance
            | F::Enemies
            | F::Corpses
            | F::Bonds
            | F::Damage
            | F::PartyStats
            | F::Floaters
            // Off General (at most 13 entries a section).
            | F::TargetInfo => Section::Combat,
            F::Chat
            | F::Commands
            | F::Transmo
            | F::Filter
            | F::Colours
            | F::TokenColours
            | F::FriendList
            | F::Trade
            | F::Market
            | F::PartyBroadcast
            // GWToolbox's "Third Party Integration" modules.
            | F::Discord
            | F::Teamspeak
            | F::Twitch => Section::Chat,
            F::Inventory
            | F::Tooltip
            | F::Drops
            | F::Pcons
            | F::Alcohol
            | F::AccountInv
            | F::Armory
            | F::PriceChecker
            | F::MaterialPrices
            // The Trackers section is full.
            | F::Gold => Section::Items,
            F::Quests
            | F::ActiveQuest
            | F::Pathfinding
            | F::Travel
            | F::Minimap
            | F::WorldRender
            | F::WorldMap
            | F::Cartographer
            | F::Playbooks
            | F::DoorMonitor => Section::Maps,
            F::Timer
            | F::Objectives
            | F::Clock
            | F::Latency
            | F::ServerInfo
            | F::Titles
            | F::Daily
            | F::Completion
            | F::Favor
            | F::Vanquish
            | F::Notepad
            | F::Observer
            | F::BountyKills
            | F::FactionLeaderboard
            | F::Duping => Section::Trackers,
            F::Audio | F::Speech => Section::Audio,
            F::Weather
            | F::DayNight
            | F::Renderer
            | F::GameEffects
            | F::AgentAppearance
            | F::Fps
            | F::FpsWidget
            | F::SkillRings
            | F::DangerRings
            | F::LootBeacons
            | F::Mods
            | F::Performance => Section::Graphics,
        }
    }

    /// Its name in the list (and its heading on a "General" page): the
    /// window's own title where Eden has one.
    #[must_use]
    #[allow(clippy::too_many_lines, reason = "one arm per entry")]
    pub const fn label(self) -> Text {
        use Feature as F;
        let text = match self {
            F::MainWindow => T::OptionsMainWindow,
            F::Widgets => T::NestWidgets,
            F::Windows => T::NestWindows,
            F::Playstyle => T::PlaystyleTitle,
            F::FactionLeaderboard => T::FactionTitle,
            F::Duping => T::OptionsDupingWindow,
            F::SkillMonitor => T::NestSkillMonitor,
            F::AgentAppearance => T::OptionsAgentAppearanceWindow,
            F::Search => T::TradeWindowSearch,
            F::Notifications => T::NestNotifications,
            F::Audio => T::AudioTitle,
            F::Speech => T::NestSpeech,
            F::Hints => T::NestHints,
            F::HideNames => T::NestHideNames,
            F::Hotkeys => T::HotkeysTitle,
            F::PacketLogger => T::OptionsPacketLoggerWindow,
            F::TargetInfo => T::OptionsTargetInfoWindow,
            F::Info => T::OptionsInfoWindow,
            F::StringDecoder => T::OptionsStringDecoderWindow,
            F::Performance => T::OptionsPerformanceWindow,
            F::SkillList => T::OptionsSkillListWindow,
            F::DoorMonitor => T::OptionsDoorMonitorWindow,
            F::GamePreferences => T::OptionsGamePreferencesWindow,
            F::Backup => T::NestBackup,
            F::DownloadSpeed => T::NestDownloadSpeed,
            F::Discord => T::NestDiscord,
            F::Teamspeak => T::NestTeamspeak,
            F::Twitch => T::NestTwitch,
            F::ToolboxWindows => T::NestToolboxWindows,
            F::Camera => T::OptionsCameraHeader,
            F::NameTags => T::NestNameTags,
            F::Dialogs => T::NestDialogs,
            F::AutoActions => T::NestAutoActions,
            F::Experience => T::OptionsExperienceHeader,
            F::WindowFocus => T::NestWindowFocus,
            F::PartyWindow => T::NestPartyWindow,
            F::HeroPanels => T::NestHeroPanels,
            F::PartySearch => T::PartySearchTitle,
            F::Builds => T::BuildsTitle,
            F::HeroBuilds => T::HeroBuildsTitle,
            F::Reroll => T::RerollTitle,
            F::Skillbar => T::NestSkillbar,
            F::Effects => T::NestEffects,
            F::Health => T::QolHealthHeader,
            F::Distance => T::QolDistanceHeader,
            F::Enemies => T::OptionsEnemyWindow,
            F::Corpses => T::OptionsCorpseWidget,
            F::Bonds => T::OptionsBonds,
            F::Damage => T::DamageTitle,
            F::PartyStats => T::SkillStatsTitle,
            F::Floaters => T::NestFloaters,
            F::Chat => return Text::Client(0x34d),
            F::Commands => T::NestCommands,
            F::Transmo => T::NestTransmo,
            F::Filter => T::NestFilter,
            F::Colours => T::OptionsChatColoursHeader,
            F::TokenColours => T::OptionsChatTokenColoursHeader,
            F::FriendList => T::NestFriendList,
            F::Trade => T::TradeWindowTitle,
            F::Market => T::MarketWindowTitle,
            F::PartyBroadcast => T::NestPartyBroadcast,
            F::Inventory => return Text::Client(0x351),
            F::Tooltip => T::NestTooltip,
            F::Drops => T::NestDrops,
            F::Pcons => T::PconsTitle,
            F::Alcohol => T::AlcoholTitle,
            F::AccountInv => T::AccountInvTitle,
            F::Armory => T::ArmoryTitle,
            F::PriceChecker => T::NestPriceChecker,
            F::MaterialPrices => T::MatPricesTitle,
            F::Quests => return Text::Client(0x10de7),
            F::Pathfinding => T::NestPathfinding,
            F::Travel => T::TravelTitle,
            F::Minimap => T::NestMinimap,
            F::WorldRender => T::NestWorldRender,
            F::WorldMap => T::NestWorldMap,
            F::Cartographer => T::OptionsCartoHeader,
            F::Timer => T::NestTimer,
            F::Objectives => T::MainObjectives,
            F::Clock => T::NestClock,
            F::Latency => T::NestLatency,
            F::Gold => T::NestGold,
            F::FpsWidget => T::NestFpsWidget,
            F::ActiveQuest => T::NestActiveQuest,
            F::ServerInfo => T::NestServerInfo,
            F::Titles => T::NestTitleTracker,
            F::Daily => T::DailyTitle,
            F::Completion => T::CompletionTitle,
            F::Favor => T::NestFavor,
            F::Playbooks => T::PlaybooksTitle,
            F::Vanquish => T::VanquishHeader,
            F::Notepad => T::QolNotepadTitle,
            F::Observer => T::NestObserver,
            F::BountyKills => T::NestBountyKills,
            F::Weather => T::NestWeather,
            F::DayNight => T::DayNightTitle,
            F::Renderer => T::NestRenderer,
            F::GameEffects => T::NestGameEffects,
            F::Fps => T::NestFps,
            F::SkillRings => T::OptionsSkillRingsHeader,
            F::DangerRings => T::OptionsDangerRingsHeader,
            F::LootBeacons => T::OptionsLootBeaconsHeader,
            F::Mods => T::NestMods,
        };
        Text::Eden(text)
    }
}

/// Table 2: the feature of every row of a GWToolbox file. `None`: the file's
/// rows are placed one by one ([`feature_of_pref`], then `fallback`).
#[must_use]
#[allow(clippy::too_many_lines, reason = "one match arm per GWToolbox file")]
pub fn feature_of_file(file: &str) -> Option<Feature> {
    use Feature as F;
    Some(match file {
        "MainWindow.cpp" => F::MainWindow,
        "ToolboxSettings.cpp" => F::Widgets,
        "ToolboxTheme.cpp" => F::Windows,
        "PlaystyleRestrictionsWindow.cpp" => F::Playstyle,
        "FactionLeaderboardWindow.cpp" => F::FactionLeaderboard,
        "AgentAppearanceWindow.cpp" => F::AgentAppearance,
        "SettingsWindow.cpp" => F::Search,
        "ToastNotifications.cpp" => F::Notifications,
        "AudioSettings.cpp" => F::Audio,
        "TextToSpeechModule.cpp" => F::Speech,
        "HintsModule.cpp" => F::Hints,
        "Obfuscator.cpp" => F::HideNames,
        "HotkeysWindow.cpp" => F::Hotkeys,
        "CameraUnlockModule.cpp" => F::Camera,
        "PartyWindowModule.cpp" => F::PartyWindow,
        "HeroPanelPositionModule.cpp" => F::HeroPanels,
        "PartySearchWindow.cpp" => F::PartySearch,
        "BuildsWindow.cpp" => F::Builds,
        "HeroBuildsWindow.cpp" => F::HeroBuilds,
        "RerollWindow.cpp" => F::Reroll,
        "SkillbarWidget.cpp" => F::Skillbar,
        "SkillMonitorWidget.cpp" => F::SkillMonitor,
        "DupingWindow.cpp" => F::Duping,
        "EffectsMonitorWidget.cpp" => F::Effects,
        "HealthWidget.cpp" => F::Health,
        "DistanceWidget.cpp" => F::Distance,
        "EnemyWindow.cpp" => F::Enemies,
        "ExploitableCorpseWidget.cpp" => F::Corpses,
        "BondsWidget.cpp" => F::Bonds,
        "PartyDamage.cpp" => F::Damage,
        "PartyStatisticsWindow.cpp" => F::PartyStats,
        "ChatSettings.cpp" | "Unused/ChatLog.cpp" | "ResignLogModule.cpp" => F::Chat,
        "ChatCommands.cpp" => F::Commands,
        "TransmoModule.cpp" => F::Transmo,
        "ChatFilter.cpp" => F::Filter,
        "FriendListWindow.cpp" => F::FriendList,
        "TradeWindow.cpp" => F::Trade,
        "GWMarketWindow.cpp" => F::Market,
        "PartyBroadcastModule.cpp" => F::PartyBroadcast,
        // The overlay's two boxes too.
        "InventoryManager.cpp" | "InventoryOverlayWidget.cpp" | "InventorySorting.cpp" => {
            F::Inventory
        }
        "ItemTooltipModule.cpp" => F::Tooltip,
        "ItemDrops.cpp" | "DropTrackerWindow.cpp" => F::Drops,
        "PconsWindow.cpp" => F::Pcons,
        "AlcoholWidget.cpp" => F::Alcohol,
        "AccountInventoryWindow.cpp" => F::AccountInv,
        "ArmoryWindow.cpp" => F::Armory,
        "PriceCheckerModule.cpp" => F::PriceChecker,
        "QuestModule.cpp" => F::Quests,
        "PathfindingWindow.cpp" => F::Pathfinding,
        "TravelWindow.cpp" => F::Travel,
        "Minimap.cpp"
        | "SymbolsRenderer.cpp"
        | "CustomRenderer.h"
        | "CustomRenderer.cpp"
        | "RangeRenderer.cpp" => F::Minimap,
        "MaterialsWindow.cpp" => F::MaterialPrices,
        "GameWorldRenderer.cpp" => F::WorldRender,
        "WorldMapWidget.cpp" => F::WorldMap,
        "CartographerWidget.cpp" => F::Cartographer,
        "TimerWidget.cpp" => F::Timer,
        "ObjectiveTimerWindow.cpp" => F::Objectives,
        "ClockWidget.cpp" => F::Clock,
        "LatencyWidget.cpp" => F::Latency,
        "GoldWidget.cpp" => F::Gold,
        "FpsWidget.cpp" => F::FpsWidget,
        "ActiveQuestWidget.cpp" => F::ActiveQuest,
        "ServerInfoWidget.cpp" => F::ServerInfo,
        "TitleTrackerWidget.cpp" => F::Titles,
        "DailyQuestsWindow.cpp" => F::Daily,
        "CompletionWindow.cpp" => F::Completion,
        "FavorTracker.cpp" => F::Favor,
        "PlaybookWidget.cpp" | "PlaybooksWindow.cpp" => F::Playbooks,
        "VanquishWidget.cpp" => F::Vanquish,
        "NotePadWindow.cpp" => F::Notepad,
        "ObserverModule.cpp"
        | "ObserverExportWindow.cpp"
        | "ObserverPartyWindow.cpp"
        | "ObserverPlayerWindow.cpp"
        | "ObserverTargetWindow.cpp" => F::Observer,
        "TargetInfoWindow.cpp" => F::TargetInfo,
        "InfoWindow.cpp" => F::Info,
        "BountyKillTrackerWidget.cpp" => F::BountyKills,
        "PacketLoggerWindow.cpp" => F::PacketLogger,
        "StringDecoderWindow.cpp" => F::StringDecoder,
        "PerformanceWindow.cpp" => F::Performance,
        "SkillListingWindow.cpp" => F::SkillList,
        "DoorMonitorWindow.cpp" => F::DoorMonitor,
        "GuildWarsPreferencesWindow.cpp" => F::GamePreferences,
        "BackupModule.cpp" => F::Backup,
        "DownloadSpeedModule.cpp" => F::DownloadSpeed,
        "DiscordModule.cpp" => F::Discord,
        "TeamspeakModule.cpp" | "Teamspeak5Module.cpp" => F::Teamspeak,
        "TwitchModule.cpp" => F::Twitch,
        "WeatherModule.cpp" => F::Weather,
        "GwForeverWindow.cpp" => F::DayNight,
        "SkillRangeRingsModule.cpp" => F::SkillRings,
        "DangerRingsModule.cpp" => F::DangerRings,
        "LootBeaconsModule.cpp" => F::LootBeacons,
        _ => return None,
    })
}

/// Table 3: the rows placed one by one — `GameSettings.cpp`'s by topic,
/// Eden's own, and the rows a file's feature does not fit.
#[must_use]
#[allow(clippy::too_many_lines, reason = "one line per placed row")]
pub const fn feature_of_pref(pref: P) -> Option<Feature> {
    use Feature as F;
    Some(match pref {
        // Gameplay.
        P::CameraSmoothing | P::StopScreenShake | P::CameraNoSmoothingPad => F::Camera,
        P::HideStorePromo
        | P::LockpickLine
        | P::HideKnownSkills
        | P::TickIsToggle
        | P::BlockEnterAreaMessage
        | P::BlockVanquishCompletePopup
        | P::HideDungeonChestPopup
        | P::ChangeSecondaryForTome
        | P::HideNonElitesOnCapture
        | P::SkipFactionDonateName
        | P::LimitSignetsOfCapture
        | P::EnterPrompt => F::Dialogs,
        P::AutoAcceptInvites
        | P::AutoAcceptJoinRequests
        | P::AutoSetAway
        | P::AutoSetAwayDelay
        | P::AutoSetOnline
        | P::RememberOnlineStatus
        | P::RetryMapTravel
        | P::ShotOnVanquish
        | P::ShotOnMission
        | P::ShotOnDungeon
        | P::ShotOnTitleMaxed
        | P::ShotOnBossKill
        | P::FactionWarn
        | P::FactionWarnPercent
        | P::AutoSkipCinematic
        | P::Py4Gw
        | P::AutoReturnOnDefeat
        | P::AutoAcceptFriends
        | P::AutoAcceptGuild
        | P::AutoAcceptAlliance => F::AutoActions,
        P::XpProgressLabel => F::Experience,
        P::HealthBarWidth | P::HealthBarHeight => F::NameTags,
        // Party.
        P::HeroPanelSnap | P::LockAlliesOnCall => F::HeroPanels,
        // Trackers.
        P::CompletionHomFetch => F::Completion,
        P::WindowTitle
        | P::FlashZoning
        | P::FlashCinematic
        | P::FlashTrade
        | P::FlashNamePing
        | P::FocusLaunch
        | P::FocusZoning
        | P::FocusTrade
        | P::LoginLogo
        // `MouseFix`'s cursor size: the OS cursor, beside the window's rows.
        | P::CursorSize => F::WindowFocus,
        // Combat.
        P::BlockFactionFloat
        | P::BlockXpFloat
        | P::BlockZeroXpFloat
        | P::BlockZeroFloat
        | P::BlockDamageReceivedFloat
        | P::BlockDamageDealtFloat
        | P::BlockHealReceivedFloat
        | P::BlockHealGivenFloat
        | P::CombineFloaters => F::Floaters,
        P::HideSkillDescExplorable
        | P::HideSkillDescOutpost
        | P::RemoveMinSkillWarmup
        | P::DropUaOnCast => F::Skillbar,
        // Chat.
        P::FriendLogin | P::FriendLogout | P::FriendJoinOutpost | P::FriendLeaveOutpost => {
            F::FriendList
        }
        P::PlayerJoinParty
        | P::PlayerLeaveParty
        | P::PlayerJoinOutpost
        | P::PlayerLeaveOutpost
        | P::SaveChat => F::Chat,
        P::AutoAge2OnAge | P::AutoAgeOnVanquish | P::CommandSuggest => F::Commands,
        // Items.
        P::HideItemDescExplorable | P::HideItemDescOutpost => F::Tooltip,
        P::StorageCtrlClick
        | P::StorageToCurrentPane
        | P::StorageMaterialsToCurrentPane
        | P::LazyChestLooting
        | P::SkipGoldSellConfirm
        | P::ShorthandItemPing
        | P::AutoChestKey
        | P::AutoChestLockpick => F::Inventory,
        P::MaterialPricesWindow => F::MaterialPrices,
        // Maps.
        // The compass rows; beside them the pathing map's and the Vanquish
        // overlay's.
        P::CompassFlagLayout
        | P::HeroFlagNumbers
        | P::PathingMapMissionMap
        | P::PathingMapWorldMap
        | P::PathingMapGradient
        | P::PathingMapContours
        | P::PathingMapDimBlocked
        | P::PathingMapOutlineColour
        | P::PathingMapContourStep
        | P::VanquishOverlay
        | P::VanquishMissionMap
        | P::VanquishCompass
        | P::VanquishWorldMap
        | P::VanquishColourInaccessible
        | P::VanquishColourBorder
        | P::VanquishColourFog
        | P::VanquishColourFrontier
        | P::VanquishColourCompass
        | P::VanquishColourAlive
        | P::VanquishColourStale
        | P::VanquishColourOutline
        | P::VanquishMarkerSize
        // The mission map's rows, beside the pathing
        // map's mission map row.
        | P::MissionMapWalkable
        | P::MissionMapWalkShade
        | P::MissionMapWalkBorder
        | P::MissionMapMinimap
        | P::MissionMapAgents
        | P::MissionMapClickTarget
        | P::MissionMapRanges
        | P::MissionMapPings
        | P::MissionMapSymbols
        | P::MinimapAllQuests
        | P::MinimapNorthColour
        | P::MinimapMarkerColour
        | P::MinimapSymbolModifier
        | P::MinimapCompassSymbols
        | P::MinimapHideQuestMarker
        | P::MinimapHideCompassAgents
        | P::MinimapAgentAppearance
        | P::MinimapHideCompassDrawings
        | P::MinimapDrawingsColour
        | P::MinimapPingsColour
        | P::MinimapHosColour
        | P::MinimapChainAggroColour
        | P::MinimapResAggroColour
        | P::MinimapShadowStepColour
        | P::MinimapShadowStepMarkColour
        | P::MinimapShadowStepLineColour
        | P::MinimapShadowStepLineMaxColour
        | P::MinimapMaxRangeBegin
        | P::MinimapMaxRangeEnd
        | P::MinimapHeroFlagColour
        | P::MinimapHeroFlagThickness
        | P::MinimapHeroControlsBackground
        | P::MinimapBackgroundColour
        | P::MinimapShowHiddenNpcs
        | P::MinimapReducePingSpam
        | P::MinimapDrawKey
        | P::MinimapTargetKey
        | P::MinimapMoveToKey
        | P::MinimapTargetGadgets
        | P::CompassRanges
        | P::MissionMapEffects
        | P::CompassAoe
        | P::AoeEnemyColour
        | P::AoeAllyColour => F::Minimap,
        // OURS, beside the world map's rows.
        P::WorldMapWheelZoom => F::WorldMap,
        // The breakout buttons.
        // The lock beside them.
        P::BreakoutSnap => F::MainWindow,
        // Graphics.
        P::Weather | P::WeatherVolumetric | P::SnowGlint => F::Weather,
        P::FrameCap => F::Fps,
        P::CollectorsEditionEmotes
        | P::BlockTonicFx
        | P::BlockSweetFx
        | P::BlockBottleRocketFx
        | P::BlockPartyPopperFx
        | P::BlockSnowmanFx
        | P::BlockFireworkFx
        | P::BlockDropSparkle
        | P::BlockAvatarForm
        | P::BlockWeaponSkin => F::GameEffects,
        // Eden's renderer switches.
        P::Shadows
        | P::ShadowSize
        | P::ShadowFarHalf
        | P::ShadowTransmit
        | P::ContactShadows
        | P::Oit
        | P::AmbientOcclusion
        | P::AoHalf
        | P::ScreenLight
        | P::WaterReflections
        | P::WaterDepth
        | P::ReflectionProbe
        | P::AgentShadowCut
        | P::HeatHaze
        | P::Particles
        | P::TerrainGloss
        | P::CloudSheet
        | P::ShoreFoam
        | P::StageClamp
        | P::RenderScale => F::Renderer,
        _ => return None,
    })
}

/// The registered setting of `pref`.
fn setting_of(pref: P) -> Option<&'static Setting> {
    SETTINGS.iter().find(|s| s.pref() == Some(pref))
}

/// The feature `s` is shown under; `None` for a row no table places (shown
/// nowhere: a test fails on it, so every row is placed on purpose).
#[must_use]
pub fn feature_of(s: &Setting) -> Option<Feature> {
    if let Some(pref) = s.pref() {
        // A "Show in main window" box and a breakout box follow their
        // window (or widget).
        if let Some(window) = elements().find(|w| w.in_main == pref || w.breakout == pref) {
            return match window.target {
                MainTarget::Settings => Some(Feature::Search),
                MainTarget::Window(shown) => setting_of(shown).and_then(feature_of),
            };
        }
        if let Some(feature) = feature_of_pref(pref) {
            return Some(feature);
        }
    }
    if s.target == Target::List(ListId::Mods) {
        return Some(Feature::Mods);
    }
    if s.target == Target::Action(Action::BindSearchKey) {
        return Some(Feature::Search);
    }
    // Eden's settings share: files of the settings, with the backup.
    if matches!(
        s.target,
        Target::Action(Action::ShareExport | Action::ShareImport | Action::ShareUndo)
    ) {
        return Some(Feature::Backup);
    }
    // Eden's test notification, with the notifications it tests.
    if matches!(
        s.target,
        Target::Action(Action::ToastTest) | Target::Status(super::pages::Status::ToastTest)
    ) {
        return Some(Feature::Notifications);
    }
    // Eden's own toolbox window (no GWToolbox file): its layout rows with
    // its switch.
    if let Target::Window(slot) = s.target
        && super::super::toolbox::WINDOWS
            .get(usize::from(slot))
            .is_some_and(|w| w.key == super::super::toolbox::key::MATERIAL_PRICES)
    {
        return Some(Feature::MaterialPrices);
    }
    // `ChatSettings.cpp`'s two colour trees are features of their own.
    if s.group.header == Text::Eden(T::OptionsChatColoursHeader) {
        return Some(Feature::Colours);
    }
    if s.group.header == Text::Eden(T::OptionsChatTokenColoursHeader) {
        return Some(Feature::TokenColours);
    }
    match s.origin {
        Origin::Gwtb { file } => feature_of_file(file),
        Origin::Eden => None,
    }
}

/// A row's place inside its feature: show the window, show in the main
/// window, behaviour, colours, list editors.
#[must_use]
pub fn rank(s: &Setting) -> u8 {
    if let Some(pref) = s.pref() {
        if elements().any(|w| w.target == MainTarget::Window(pref)) {
            return 0;
        }
        if elements().any(|w| w.in_main == pref || w.breakout == pref) {
            return 1;
        }
    }
    match s.control {
        Control::Colour => 3,
        Control::List => 4,
        _ => 2,
    }
}

/// One entry of a section's list: its text and the features on its page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The list row's text.
    pub label: Text,
    /// Its features: one, or the small ones under "General".
    pub features: Vec<Feature>,
}

/// `feature`'s settings that have a row, by [`rank`] then registry order.
/// A feature with no window switch (a widget: the timer) opens with its
/// first switch that other rows of it depend on. [`Feature::ToolboxWindows`]
/// is an index: every window's layout rows ([`Target::Window`]), in the
/// registry's order, each also on its window's own page.
fn settings_of(feature: Feature) -> &'static [&'static Setting] {
    FILED.get(&feature).map_or(&[], Vec::as_slice)
}

/// Every feature's [`settings_of`], filed once in one pass over the registry
/// (a pass for each feature was most of the Options window's build).
static FILED: LazyLock<BTreeMap<Feature, Vec<&'static Setting>>> = LazyLock::new(|| {
    let with_row = || SETTINGS.iter().filter(|s| s.row().is_some());
    let mut filed: BTreeMap<Feature, Vec<&'static Setting>> = BTreeMap::new();
    for s in with_row() {
        if let Some(feature) = feature_of(s) {
            filed.entry(feature).or_default().push(s);
        }
    }
    for settings in filed.values_mut() {
        in_page_order(settings);
    }
    let windows = with_row().filter(|s| matches!(s.target, Target::Window(_)));
    filed.insert(Feature::ToolboxWindows, windows.collect());
    filed
});

/// Puts a feature's settings in [`settings_of`]'s order.
fn in_page_order(out: &mut Vec<&'static Setting>) {
    out.sort_by_key(|s| rank(s));
    if out.first().is_some_and(|s| rank(s) != 0) {
        let gates = |s: &Setting| {
            let own = s.pref().map(PrefId::Eden);
            matches!(s.control, Control::Check { enabled_by: None })
                && out.iter().any(|o| {
                    matches!(o.control, Control::Check { enabled_by } if own.is_some() && enabled_by == own)
                })
        };
        if let Some(at) = out.iter().position(|s| gates(s)) {
            let switch = out.remove(at);
            out.insert(0, switch);
        }
    }
}

/// The sections with at least one row, in tab order.
#[must_use]
pub fn sections() -> Vec<Section> {
    Section::ALL
        .into_iter()
        .filter(|&section| !entries(section).is_empty())
        .collect()
}

/// `section`'s list: "General" first when it has small features (at most
/// [`SMALL_FEATURE`] rows each), then every other feature with a row, in
/// [`Feature::ALL`]'s order.
#[must_use]
pub fn entries(section: Section) -> Vec<Entry> {
    let mut small = Vec::new();
    let mut out = Vec::new();
    for feature in Feature::ALL {
        if feature.section() != section {
            continue;
        }
        match size_of(feature) {
            0 => {}
            // The texture packs are one row, a whole list: their own page.
            n if n <= SMALL_FEATURE && feature != Feature::Mods => small.push(feature),
            _ => out.push(Entry {
                label: feature.label(),
                features: vec![feature],
            }),
        }
    }
    if !small.is_empty() {
        out.insert(
            0,
            Entry {
                label: Text::Eden(T::NestGeneral),
                features: small,
            },
        );
    }
    out
}

/// `feature`'s size against [`SMALL_FEATURE`]: its rows, a widget's "Show
/// in main window" box not counted (it rides with the widget's switch, and
/// a small widget stays under "General").
fn size_of(feature: Feature) -> usize {
    settings_of(feature)
        .iter()
        .filter(|s| {
            !s.pref()
                .is_some_and(|p| WIDGETS.iter().any(|w| w.in_main == p))
        })
        .count()
        .saturating_add(usize::from(note_of(feature).is_some()))
}

/// A feature's own note, first on its page: GWToolbox's pointer where the
/// name tag colours were ("Agent and name tag colours: Minimap > Custom
/// Agents", `GameSettings.cpp`), naming Eden's page.
const fn note_of(feature: Feature) -> Option<T> {
    match feature {
        Feature::NameTags => Some(T::OptionsNameTagColoursPointer),
        _ => None,
    }
}

/// `s`'s pref when `s` is a window's "Show in main
/// window" box and that window's own switch has a row (the two then share
/// a page: [`feature_of`]), or the Settings button's box, which has no
/// switch (settings are relabelled too).
fn main_box(s: &Setting) -> Option<P> {
    let pref = s.pref()?;
    let window = elements().find(|w| w.in_main == pref || w.breakout == pref)?;
    match window.target {
        MainTarget::Window(shown) => setting_of(shown)
            .is_some_and(|switch| switch.row().is_some())
            .then_some(pref),
        MainTarget::Settings => Some(pref),
    }
}

/// What a page shows on box `pref` in place of its
/// registry label, the window's name (which its switch's row may show too,
/// word for word): GWToolbox's "Show in main window"
/// (`ToolboxUIElement.cpp` 545) in a feature with one box, the window named
/// in a feature with `boxes` of them. `None` keeps the registry's label (a
/// window with no text of its own yet).
fn main_box_label(pref: P, boxes: usize) -> Option<T> {
    // A breakout box keeps its registry label ("Show
    // breakout button") unless its feature has several windows.
    let breakout = elements().any(|w| w.breakout == pref);
    if boxes <= 1 {
        return (!breakout).then_some(T::OptionsShowInMainWindow);
    }
    Some(match pref {
        P::BreakoutObserverExport => T::BreakoutObserverExport,
        P::BreakoutObserverParties => T::BreakoutObserverParties,
        P::BreakoutObserverPlayer => T::BreakoutObserverPlayer,
        P::BreakoutObserverTarget => T::BreakoutObserverTarget,
        P::MainShowObserverExport => T::MainBoxObserverExport,
        P::MainShowObserverParties => T::MainBoxObserverParties,
        P::MainShowObserverPlayer => T::MainBoxObserverPlayer,
        P::MainShowObserverTarget => T::MainBoxObserverTarget,
        _ => return None,
    })
}

/// An entry's page: each feature's rows (`settings_of`); on a "General"
/// page a heading names each feature; a feature whose rows sit in two or
/// more named groups keeps those groups' headings (the notifications'
/// "Flash the taskbar on"); a group's note opens its rows; the environment
/// note comes last when a row's pref has an environment variable.
#[must_use]
pub fn rows(entry: &Entry) -> Vec<Row> {
    let qol = Text::Eden(T::OptionsQolHeader);
    let mut out = Vec::new();
    let mut env = false;
    for &feature in &entry.features {
        let settings = settings_of(feature);
        // How many windows' boxes the feature has (on
        // "General" each feature stands under its own name).
        let boxes = settings
            .iter()
            .filter_map(|s| main_box(s))
            .filter(|&pref| WINDOWS.iter().any(|w| w.in_main == pref))
            .count();
        // A "General" page names each of its features.
        let own = entry.label == feature.label();
        if !own {
            out.push(Row::Header(feature.label()));
        }
        if let Some(note) = note_of(feature) {
            out.push(Row::Note(Text::Eden(note)));
        }
        let mut named: Vec<Text> = settings
            .iter()
            .filter(|s| main_box(s).is_none())
            .map(|s| s.group.header)
            .filter(|&h| h != qol)
            .collect();
        named.dedup();
        let grouped = named.len() > 1 && own;
        let mut header = None;
        for (i, s) in settings.iter().enumerate() {
            let Some(mut row) = s.row() else {
                continue;
            };
            if let Some(pref) = main_box(s) {
                // The box says what it does, under no heading of its own.
                if let (Row::Check { text, .. }, Some(label)) =
                    (&mut row, main_box_label(pref, boxes))
                {
                    *text = Text::Eden(label);
                }
            } else if header != Some(s.group.header) {
                header = Some(s.group.header);
                if grouped && s.group.header != qol {
                    out.push(Row::Header(s.group.header));
                }
                // A group's note is about the group; on "General" the
                // feature's one or two rows stand without it.
                if let Some(note) = s.group.note.filter(|_| own) {
                    out.push(Row::Note(note));
                }
            }
            out.push(row);
            env |= s.pref().is_some_and(|p| p.env().is_some());
            // "Clear weather: x %" closes a climate's
            // chances (`WeatherModule.cpp` 1586-1588).
            let next = settings.get(i.saturating_add(1)).map(|n| n.group.header);
            if next != Some(s.group.header)
                && let Some(&(_, prefs)) = super::registry::WEATHER_REMAINDERS
                    .iter()
                    .find(|r| r.0 == s.group.header)
            {
                out.push(Row::Remainder { prefs });
            }
        }
    }
    if env {
        out.push(Row::Note(Text::Eden(T::OptionsEnvNote)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use eden_client::eden_text;
    use eden_client::ui_strings::Language;

    /// Every row is placed on purpose by a table (its pref, its file, its
    /// target), none by its old category: a row no table places is shown
    /// nowhere. Fails when a renderer switch's line is removed.
    #[test]
    fn every_row_is_placed_by_a_table() {
        let unplaced: Vec<_> = SETTINGS
            .iter()
            .filter(|s| feature_of(s).is_none())
            .map(|s| (s.pref(), s.target, s.origin))
            .collect();
        assert!(unplaced.is_empty(), "{unplaced:#?}");
    }

    /// Every registered row is on exactly one page; no
    /// page shows the "quality of life" header; a "Show in main window" box
    /// sits with its window, after the window's own switch; the files that
    /// were split over two categories (Travel, the friend list, the
    /// objective timer, the chat commands) are one feature each; a feature
    /// of one or two rows is on its section's "General" page; nine sections;
    /// no two rows under one heading read the same.
    /// The Weather page closes each climate's chances
    /// with its "Clear weather" line, which reads 100 % less their sum
    /// (Temperate's defaults: 1.0 + 0.5 + 0.2 → 98.3 %). Fails when the line is
    /// pushed before the climate's last chance.
    #[test]
    fn each_climate_ends_with_its_clear_weather_line() {
        use eden_client::options::OptionsPrefs;
        let entry = Section::ALL
            .into_iter()
            .flat_map(entries)
            .find(|e| e.features.contains(&Feature::Weather))
            .expect("the Weather entry");
        let page = rows(&entry);
        let lines: Vec<usize> = page
            .iter()
            .enumerate()
            .filter(|(_, r)| matches!(r, Row::Remainder { .. }))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(lines.len(), 6);
        for &i in &lines {
            let (Some(Row::Remainder { prefs }), Some(Row::Slider { pref, .. })) =
                (page.get(i), i.checked_sub(1).and_then(|p| page.get(p)))
            else {
                panic!("a chance before line {i}");
            };
            assert_eq!(prefs.last(), Some(pref));
        }
        let first = lines.first().and_then(|&i| page.get(i)).copied();
        let left = first.and_then(|r| super::super::values::stored(r, &OptionsPrefs::new()));
        assert_eq!(left, Some(983));
    }

    /// One General page lists every
    /// toolbox window, each under its own title, with the same layout rows
    /// (the same slot, so the same prefs) its window's own page shows; those
    /// pages keep theirs. Catches a window missing from the page, a copy with
    /// other prefs, or the rows moved off their windows' pages.
    #[test]
    fn the_toolbox_windows_page_lists_every_window_s_layout_rows() {
        let windows: Vec<&Setting> = SETTINGS
            .iter()
            .filter(|s| matches!(s.target, Target::Window(_)))
            .collect();
        let entry = entries(Section::General)
            .into_iter()
            .find(|e| e.features == [Feature::ToolboxWindows])
            .expect("its own entry");
        assert_eq!(entry.label, Text::Eden(T::NestToolboxWindows));
        let page = rows(&entry);
        let slots: Vec<u8> = page
            .iter()
            .filter_map(|r| match r {
                Row::ToolboxWindow { slot } => Some(*slot),
                _ => None,
            })
            .collect();
        let want: Vec<u8> = windows
            .iter()
            .filter_map(|s| match s.target {
                Target::Window(slot) => Some(slot),
                _ => None,
            })
            .collect();
        assert_eq!(slots, want);
        for s in &windows {
            let header = Row::Header(s.group.header);
            let at = page.iter().position(|r| *r == header).expect("a title");
            assert_eq!(page.get(at.saturating_add(1)), s.row().as_ref());
            let own = feature_of(s).expect("placed");
            assert_ne!(own, Feature::ToolboxWindows);
            assert!(
                settings_of(own).iter().any(|o| o.target == s.target),
                "{own:?}"
            );
        }
    }

    #[test]
    fn every_row_has_one_page_and_features_are_whole() {
        let shown: usize = SETTINGS.iter().filter(|s| s.row().is_some()).count();
        let mut on_pages = 0;
        let qol = Row::Header(Text::Eden(T::OptionsQolHeader));
        assert_eq!(sections(), Section::ALL);
        for section in Section::ALL {
            let list = entries(section);
            // General holds 14 with the Toolbox windows page.
            assert!(list.len() <= 14, "{section:?}: {} entries", list.len());
            for entry in &list {
                let page = rows(entry);
                assert!(!page.contains(&qol), "{section:?}");
                // The Toolbox windows page is an index of rows shown on
                // their windows' pages too.
                if entry.features != [Feature::ToolboxWindows] {
                    on_pages += page
                        .iter()
                        .filter(|r| {
                            !matches!(r, Row::Header(_) | Row::Note(_) | Row::Remainder { .. })
                        })
                        .count();
                }
                for &feature in &entry.features {
                    assert_eq!(feature.section(), section);
                    let n = size_of(feature);
                    assert_eq!(
                        n <= SMALL_FEATURE && feature != Feature::Mods,
                        entry.features.len() > 1 || entry.label == Text::Eden(T::NestGeneral),
                        "{feature:?}: {n} rows"
                    );
                }
            }
        }
        assert_eq!(on_pages, shown);
        // No page shows one text on two rows under one
        // heading (a window's "Show in main window" box read as its
        // window's switch).
        let mut twice = Vec::new();
        for entry in Section::ALL.into_iter().flat_map(entries) {
            let mut seen = Vec::new();
            for row in rows(&entry) {
                if matches!(row, Row::Header(_)) {
                    seen.clear();
                }
                let (Row::Check { text, .. }
                | Row::Drop { text, .. }
                | Row::Slider { text, .. }
                | Row::Number { text, .. }
                | Row::Colour { text, .. }
                | Row::List { text, .. }
                | Row::Button { text, .. }) = row
                else {
                    continue;
                };
                let shown = match text {
                    Text::Eden(t) => eden_text::template(t, Language::ENGLISH).to_owned(),
                    Text::Client(id) => format!("client {id:#x}"),
                };
                if seen.contains(&shown) {
                    twice.push((entry.label, shown.clone()));
                }
                seen.push(shown);
            }
        }
        assert!(twice.is_empty(), "{twice:#?}");
        let of = |pref| setting_of(pref).and_then(feature_of);
        assert_eq!(of(P::MainShowTravel), Some(Feature::Travel));
        assert_eq!(of(P::MainShowSettings), Some(Feature::Search));
        assert_eq!(of(P::MainShowPcons), of(P::PconsWindow));
        let pcons = settings_of(Feature::Pcons);
        assert_eq!(pcons.first().and_then(|s| s.pref()), Some(P::PconsWindow));
        assert_eq!(pcons.get(1).and_then(|s| s.pref()), Some(P::MainShowPcons));
        for file in [
            "TravelWindow.cpp",
            "FriendListWindow.cpp",
            "ObjectiveTimerWindow.cpp",
            "ChatCommands.cpp",
        ] {
            let mut features: Vec<Feature> = SETTINGS
                .iter()
                .filter(|s| s.origin == Origin::Gwtb { file } && s.row().is_some())
                .filter(|s| s.pref().and_then(feature_of_pref).is_none())
                .filter_map(feature_of)
                .collect();
            features.dedup();
            assert_eq!(features.len(), 1, "{file}: {features:?}");
        }
    }
}
