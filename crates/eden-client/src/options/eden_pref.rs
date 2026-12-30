//! [`EdenPref`], Eden's own settings: one variant per setting.

/// One of Eden's own settings (the Eden tab's categories).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EdenPref {
    /// `EDEN_SHADOWS`: 0 dynamic, 1 baked, 2 off.
    Shadows,
    /// `EDEN_OIT`: weighted blended order-independent transparency.
    Oit,
    /// `EDEN_AO`: ambient occlusion (GTAO).
    AmbientOcclusion,
    /// `EDEN_WATER_REFLECT`.
    WaterReflections,
    /// `EDEN_HEAT_HAZE`.
    HeatHaze,
    /// `EDEN_PARTICLES`.
    Particles,
    /// `EDEN_TERRAIN_SHINY`: the terrain's cube gloss.
    TerrainGloss,
    /// `EDEN_CLOUD_SHEET`.
    CloudSheet,
    /// `EDEN_SHORE`: shore foam.
    ShoreFoam,
    /// `EDEN_STAGE_CLAMP`: clamp each texture stage (D3D9's MODULATE2X).
    StageClamp,
    /// The follow camera's smoothing (dev menu; on = retail).
    CameraSmoothing,
    /// GWToolbox's inventory outline on usable items.
    ItemHighlight,
    /// GWToolbox's Chat Log: the chat's rows, sent log and unsent text kept
    /// across a character change (the client drops them).
    KeepChat,
    /// The chat saved to disk per account (`eden-cli` `chat_feed::disk`):
    /// opt-in, off.
    SaveChat,
    /// The chat box lists the commands that match a typed `/` line
    /// (`crate::qol::command_list`; OURS).
    CommandSuggest,
    /// GWToolbox's Identify All menu rows.
    IdentifyAllMenu,
    /// GWToolbox's Salvage All menu rows.
    SalvageAllMenu,
    /// GWToolbox's Sort Inventory row.
    SortInventoryMenu,
    /// GWToolbox's `SkillbarWidget` shown: the recharge countdown (and its
    /// border and duration paint) on the skill bar.
    SkillRecharge,
    /// `SkillbarWidget::Settings::round_up`.
    SkillRoundUp,
    /// `SkillbarWidget::Settings::decimal_threshold`, ms.
    SkillDecimals,
    /// `SkillbarWidget::Settings::display_skill_overlay`.
    SkillDurationPaint,
    /// `SkillbarWidget::Settings::medium_treshold`, ms.
    SkillMediumThreshold,
    /// `SkillbarWidget::Settings::short_treshold`, ms.
    SkillShortThreshold,
    /// `SkillbarWidget::Settings::font_recharge`, device px.
    SkillTextSize,
    /// GWToolbox's `EffectsMonitorWidget` shown: the duration countdown on
    /// the effect monitor.
    EffectDurations,
    /// `EffectsMonitorWidget::Settings::round_up`.
    EffectRoundUp,
    /// `EffectsMonitorWidget::Settings::decimal_threshold`, ms.
    EffectDecimals,
    /// `EffectsMonitorWidget::Settings::only_under_seconds`.
    EffectMaxSeconds,
    /// `EffectsMonitorWidget::Settings::
    /// show_vanquish_counter` (default on): "killed/total" on the hard-mode
    /// icon while foes are left to kill.
    EffectVanquishCounter,
    /// `EffectsMonitorWidget::Settings::
    /// track_spirit_effects` (default off): a summoned spirit's time left
    /// on the effect monitor (`crate::spirit_track`).
    EffectTrackSpirits,
    /// GWToolbox's experience-progress label on the XP bar
    /// (`GameSettings::useful_level_progress_label`, default on).
    XpProgressLabel,
    /// GWToolbox's `HeroPanelPositionModule::position_key_mode`: the hero
    /// command panels remember their place by hero (1, Eden's default), not
    /// by party slot (0, GWToolbox's default).
    HeroPanelByHero,
    /// (OURS, off): the hero command panels snap to each other's top and
    /// bottom edges; flush ones join into one frame and move as a stack
    /// (`eden_ui::game::tree::snap`).
    HeroPanelSnap,
    /// The compass's hero-command buttons (OURS,
    /// `maps::compass::flags::FlagLayout`): the client's own (party, heroes 1–3,
    /// cancel), Eden's row under it (default) or Eden's arc around its rim.
    CompassFlagLayout,
    /// (OURS, on): heroes 4–7's flags on the compass,
    /// the mission map and the placement cursor wear their own numbers
    /// (`eden_ui::game::flag_numbers`); off, the client's look (hero 1's art on
    /// the compass and the cursor, none on the mission map).
    HeroFlagNumbers,
    /// GWToolbox's `Minimap` `hide_compass_pings` (off): others'
    /// location pings not drawn on the compass (`crate::qol::compass_pings`).
    HideCompassPings,
    /// The pathing map on the compass (`crate::maps::compass::pathing`; GWToolbox's
    /// minimap `PmapRenderer`, OURS on the compass): 0 off (default), 1 over
    /// the terrain disc, 2 instead of it.
    PathingMapCompass,
    /// The pathing map on the mission map (GWToolbox's `MissionMapWidget`
    /// `draw_pmap`, default off).
    PathingMapMissionMap,
    /// The pathing map on the world map, the current zone only (OURS:
    /// GWToolbox's world map has none; default off).
    PathingMapWorldMap,
    /// The pathing map's height gradient (`crate::maps::pathing_overlay::ramp`;
    /// OURS, off: GWToolbox's flat grey).
    PathingMapGradient,
    /// …its contour lines (OURS, off).
    PathingMapContours,
    /// The pathing map's closed planes dimmed, else drawn as open (OURS,
    /// off).
    PathingMapDimBlocked,
    /// The pathing map's fill (GWToolbox's minimap "Map" colour,
    /// `Minimap::color_map`, `0xFF999999`).
    PathingMapFillColour,
    /// …its shadow ("Shadow", `Minimap::color_mapshadow`, `0xFF120808`).
    PathingMapShadowColour,
    /// …the upper planes' borders (OURS, `0xFF404040`).
    PathingMapOutlineColour,
    /// …the contour interval, world units (OURS, 200).
    PathingMapContourStep,
    /// GWToolbox's Vanquish overlay (`crate::maps::vanquish_overlay`; OURS, off):
    /// foes, explored area and frontier on the map surfaces.
    VanquishOverlay,
    /// …on the mission map (GWToolbox's surface; on under the switch).
    VanquishMissionMap,
    /// …on the compass (OURS, off).
    VanquishCompass,
    /// …on the world map, the current zone (OURS, off).
    VanquishWorldMap,
    /// The Vanquish overlay's `Inaccessible area` colour
    /// (`VanquishMapOverlayWidget::vq_color_inaccessible`, GWToolbox's default).
    VanquishColourInaccessible,
    /// The Vanquish overlay's `Map border` colour
    /// (`VanquishMapOverlayWidget::vq_color_border`, GWToolbox's default).
    VanquishColourBorder,
    /// The Vanquish overlay's `Unexplored fog` colour
    /// (`VanquishMapOverlayWidget::vq_color_fog_unexplored`, GWToolbox's default).
    VanquishColourFog,
    /// The Vanquish overlay's `Frontier edge` colour
    /// (`VanquishMapOverlayWidget::vq_color_frontier`, GWToolbox's default).
    VanquishColourFrontier,
    /// The Vanquish overlay's `Compass range` colour
    /// (`VanquishMapOverlayWidget::vq_color_compass`, GWToolbox's default).
    VanquishColourCompass,
    /// The Vanquish overlay's `Enemy (alive)` colour
    /// (`VanquishMapOverlayWidget::vq_color_enemy_alive`, GWToolbox's default).
    VanquishColourAlive,
    /// The Vanquish overlay's `Enemy (last known position)` colour
    /// (`VanquishMapOverlayWidget::vq_color_enemy_stale`, GWToolbox's default).
    VanquishColourStale,
    /// The Vanquish overlay's `Enemy outline` colour
    /// (`VanquishMapOverlayWidget::vq_color_enemy_outline`, GWToolbox's default).
    VanquishColourOutline,
    /// The Vanquish overlay's enemy marker size, frame units (3-20, 9;
    /// `VanquishMapOverlayWidget::vq_enemy_marker_size`).
    VanquishMarkerSize,
    /// `MissionMapWidget::show_walkable_terrain`
    /// (off): the mission map's non-walkable ground shaded and the walkable
    /// ground outlined (the Vanquish overlay's grid, without its foes or fog).
    MissionMapWalkable,
    /// …its "Non-walkable shading" (`MissionMapWidget::terrain_shade_color`,
    /// `IM_COL32(90, 90, 90, 80)`).
    MissionMapWalkShade,
    /// …its "Walkable border" (`MissionMapWidget::terrain_border_color`,
    /// `IM_COL32(220, 220, 220, 100)`).
    MissionMapWalkBorder,
    /// `MissionMapWidget::draw_minimap` (off): the
    /// minimap's layers on the mission map (Eden: the agents layer).
    MissionMapMinimap,
    /// …its "Agents" (`MissionMapWidget::draw_agents`, on): every agent a dot
    /// (the client's agent-dot layer art, as observer mode draws them).
    MissionMapAgents,
    /// …its "Click to target" (`MissionMapWidget::click_to_target`, on): a
    /// left click without a drag targets the nearest agent.
    MissionMapClickTarget,
    /// Its "Range rings" (`MissionMapWidget::draw_ranges`,
    /// on): the minimap's range circles around the player (`RangeRenderer`'s
    /// five default circles).
    MissionMapRanges,
    /// …its "Pings & drawings" (`MissionMapWidget::draw_pings`, off): the
    /// compass's pings and strokes on the mission map.
    MissionMapPings,
    /// Its "Symbols" (`MissionMapWidget::draw_symbols`,
    /// off): the minimap's quest stars, edge arrows and north arrow
    /// (`crate::maps::compass::symbols`).
    MissionMapSymbols,
    /// GWToolbox's `Minimap::render_all_quests` (off): the symbols' star on
    /// every quest of the log, not only the active one.
    MinimapAllQuests,
    /// `SymbolsRenderer::color_north` (`0xFFFF8000`): the north arrow.
    MinimapNorthColour,
    /// `SymbolsRenderer::color_modifier` (`0x001E1E1E`): the north arrow's
    /// inner shading (`Colors::Add`).
    MinimapSymbolModifier,
    /// GWToolbox's minimap symbols (`crate::maps::compass::
    /// symbols`) on the compass (**OURS**, off: GWToolbox draws them on its
    /// own minimap widget, hidden by default).
    MinimapCompassSymbols,
    /// GWToolbox's `Minimap::hide_compass_quest_marker` (off): the client
    /// compass's quest locator is not drawn.
    MinimapHideQuestMarker,
    /// GWToolbox's `Minimap::hide_compass_agents`
    /// (off): the client compass draws no agent dots.
    MinimapHideCompassAgents,
    /// GWToolbox's Agent Appearance rules colour
    /// the compass dots (off; `qol::agent_appearance`, the seeded rules):
    /// layer 0's colour replaces the client's consider colour.
    MinimapAgentAppearance,
    /// GWToolbox's `Minimap::hide_compass_drawings`
    /// (off): other players' compass drawings (`StoC 145` strokes, not the
    /// lone-point pings) are not drawn.
    MinimapHideCompassDrawings,
    /// `PingsLinesRenderer::color_drawings`
    /// (`0xFFFFFFFF`): the minimap layer's drawings (on the mission map); the
    /// alpha is the fade's ceiling.
    MinimapDrawingsColour,
    /// `PingsLinesRenderer::color_pings`
    /// (`ARGB(104, 255, 0, 0)`): a ping of no colour takes it; a coloured
    /// one takes its alpha.
    MinimapPingsColour,
    /// `RangeRenderer::color_range_hos`
    /// (`0xFF881188`): the Heart of Shadow circle and line
    /// (`crate::maps::compass::ranges`), drawn with the mission map's range rings.
    MinimapHosColour,
    /// `RangeRenderer::color_range_chain_aggro` (alpha 0:
    /// hidden): the chain-aggro circle on an enemy target.
    MinimapChainAggroColour,
    /// `RangeRenderer::color_range_res_aggro` (`0x64D6D6D6`): the res-aggro
    /// circle on a dead ally in an explorable.
    MinimapResAggroColour,
    /// `RangeRenderer::color_range_shadowstep_aggro`
    /// (`ARGB(200, 128, 0, 128)`): the aggro circle around the shadow-step
    /// mark.
    MinimapShadowStepColour,
    /// (**OURS**, off): the minimap's range circles
    /// on the compass (GWToolbox draws them on its own minimap).
    CompassRanges,
    /// GWToolbox's mission map "Effects"
    /// (`MissionMapWidget::draw_effects`, off): the AoE circles on it.
    MissionMapEffects,
    /// (**OURS**, off): the AoE circles on the compass
    /// (GWToolbox draws them on its own minimap).
    CompassAoe,
    /// `AoeEffects::color_enemy` (`ARGB(51, 235, 40, 40)`).
    AoeEnemyColour,
    /// …`color_ally` (`ARGB(0, 40, 210, 70)`: hidden).
    AoeAllyColour,
    /// GWToolbox's `PartyWindowModule::Settings::custom_sort_party_window`:
    /// the party window's players sorted by profession
    /// (`crate::party::sort`; OURS, local only, default off).
    PartySort,
    /// The quest-path mod's master switch (`mod.quest_path`; GWToolbox's
    /// Pathfinding module): off by default,
    /// and off means no planner exists.
    QuestPath,
    /// Draw it on the compass (`QuestModule::Settings::draw_quest_path_on_minimap`,
    /// default on).
    QuestPathCompass,
    /// …on the mission map (`draw_quest_path_on_mission_map`, default on).
    QuestPathMissionMap,
    /// …on the world map (`WorldMapWidget::Settings::show_lines_on_world_map`,
    /// default off).
    QuestPathWorldMap,
    /// …on the ground in the world, as a ribbon (
    /// `QuestModule::Settings::draw_quest_path_on_terrain`, default off;
    /// `crate::quest_path::drape`).
    QuestPathTerrain,
    /// Game units of movement before a re-plan
    /// (`PathfindingWindow::Settings::path_recalc_distance`, 5, slider 1–1000).
    QuestPathRecalc,
    /// The custom map marker is placed (`maps::marker`; GWToolbox's
    /// `custom_quest_marker_world_pos` non-zero). No Options row: the map's
    /// context menu sets it.
    QuestMarker,
    /// …its world.
    QuestMarkerWorld,
    /// …its world-map `x`, in `maps::marker::FIXED_POINT` steps.
    QuestMarkerX,
    /// …its `y`.
    QuestMarkerY,
    /// GWToolbox's `QuestModule::Settings::double_click_to_travel_to_quest`
    /// (default on): a quest row's double click travels to the nearest
    /// outpost of its `mapTo` (`CtoS 177`, the player's click only).
    QuestDoubleClickTravel,
    /// GWToolbox's world-map quest menu (`HoveredQuestContextMenu`; it
    /// has no setting, so on): Set active quest (`CtoS 20`) and Travel to
    /// nearest outpost, on the player's pick only.
    WorldMapQuestMenu,
    /// GWToolbox's `show_any_elite_capture_locations`
    /// (`WorldMapWidget`, default off): the elite bosses' markers on the
    /// world map (`world_map::elites`).
    WorldMapEliteLocations,
    /// …its `show_elite_capture_locations_val`: a bit per profession
    /// (default all). No row yet.
    WorldMapEliteProfessions,
    /// …its `show_elite_capture_locations_campaign_val`: a bit per campaign,
    /// core first (default all). No row yet.
    WorldMapEliteCampaigns,
    /// …its `hide_captured_elites` (default off): a marker whose skill the
    /// character has learnt hides. No row yet.
    WorldMapEliteHideCaptured,
    /// `WorldMapWidget::color_elite_icons_by_profession`
    /// (default on): each elite marker framed in its profession's colour
    /// (`world_map::elites::profession_colour`). The world map panel's box.
    WorldMapEliteProfColours,
    /// `WorldMapWidget::showing_all_outposts` (default
    /// off): "Show all areas", every location tag drawn as unlocked. The world
    /// map panel's box.
    WorldMapShowAllAreas,
    /// `WorldMapWidget::highlight_locked_areas` (default
    /// off; its row only under "Show all areas"): a disc on each outpost,
    /// city and mission tag this character has not unlocked. The world map
    /// panel's box.
    WorldMapHighlightLocked,
    /// …its colour (`WorldMapWidget::locked_area_highlight_color`,
    /// `IM_COL32(255, 160, 0, 96)`): the disc's fill; its rim the same at
    /// full alpha.
    WorldMapLockedColour,
    /// `WorldMapWidget::showing_all_quests` (default on):
    /// a marker for every quest of the log, not only the active one. The
    /// world map panel's box.
    WorldMapAllQuests,
    /// `WorldMapWidget::show_lines_on_world_map` (default off): the markers
    /// file's lines of the map on the world map, each its own width. The
    /// world map panel's box.
    WorldMapToolboxLines,
    /// `WorldMapWidget::apply_quest_colors` (default
    /// off): the markers tinted by the two colours below. The world map
    /// panel's box.
    WorldMapQuestColours,
    /// …the other quests' tint (GWToolbox's "Other Quests" button: the
    /// minimap symbols' other-quests colour, `0x00006400`; alpha 0 draws
    /// white). Also the symbols' "Other quest
    /// markers" (`SymbolsRenderer::color_other_quests`; alpha 0 skips the
    /// star) on the mission map.
    WorldMapQuestOtherColour,
    /// …the active quest's tint (GWToolbox's "Active Quest" button: the
    /// minimap symbols' quest colour, `0xFF22EF22`), and
    /// also the symbols' "Active quest marker" (`SymbolsRenderer::color_quest`)
    /// on the mission map.
    WorldMapQuestActiveColour,
    /// GWToolbox's `keep_current_quest_when_new_quest_added` (default
    /// off): an accepted quest gives the active quest back to the one active
    /// before (`CtoS 20`, the one automatic send).
    QuestKeepCurrent,
    /// GWToolbox's `FetchMissingQuestInfo` after a map load (it has no
    /// setting there, so on): `CtoS 18` for every quest without details.
    QuestFetchMissing,
    /// GWToolbox's `AlcoholWidget` shown (`crate::alcohol`; a widget's
    /// `visible` defaults to false, `ToolboxUIElement.h`).
    AlcoholWidget,
    /// `AlcoholWidget::Settings::only_show_when_drunk` (default off).
    AlcoholOnlyDrunk,
    /// GWToolbox's Pcons window shown (`crate::pcons`; a window's `visible`
    /// defaults to false).
    PconsWindow,
    /// The pcons enabled, a [`crate::pcons::Pcon::bit`] mask (no row: the
    /// window's icons set it; GWToolbox's default off each).
    PconsEnabled,
    /// `Pcon::pcons_delay`, ms.
    PconsDelay,
    /// `Pcon::lunar_delay`, ms.
    LunarsDelay,
    /// `Pcon::disable_when_not_found` (default on).
    PconsDisableNotFound,
    // GWToolbox's quality-of-life switches (`crate::qol`), each at
    // GWToolbox's default (`GameSettings.h`, the widgets' `visible = false`).
    /// `GameSettings::set_window_title_as_charname` (on).
    WindowTitle,
    /// `flash_window_on_zoning` (off).
    FlashZoning,
    /// `flash_window_on_cinematic` (on).
    FlashCinematic,
    /// `flash_window_on_trade` (on).
    FlashTrade,
    /// `flash_window_on_name_ping` (on).
    FlashNamePing,
    /// `HealthWidget` shown (off).
    HealthWidget,
    /// `HealthWidget::Settings::hide_in_outpost` (off).
    HealthHideOutpost,
    /// `HealthWidget`'s `click_to_print_health` (off): Ctrl+click
    /// sends the target's health to team chat.
    HealthClickPrint,
    /// `DistanceWidget` shown (off).
    DistanceWidget,
    /// `DistanceWidget::Settings::hide_in_outpost` (off).
    DistanceHideOutpost,
    /// `block_faction_gain` (off).
    BlockFactionFloat,
    /// `block_experience_gain` (off).
    BlockXpFloat,
    /// `block_zero_experience_gain` (on).
    BlockZeroXpFloat,
    /// `block_zero_damage_or_energy` (off).
    BlockZeroFloat,
    /// `block_receiving_damage` (off).
    BlockDamageReceivedFloat,
    /// `block_dealing_damage` (off).
    BlockDamageDealtFloat,
    /// `block_receiving_heals` (off).
    BlockHealReceivedFloat,
    /// `block_giving_heals` (off).
    BlockHealGivenFloat,
    /// `notify_when_friends_online` (on).
    FriendLogin,
    /// `notify_when_friends_offline` (off).
    FriendLogout,
    /// `notify_when_friends_join_outpost` (on).
    FriendJoinOutpost,
    /// `notify_when_friends_leave_outpost` (off).
    FriendLeaveOutpost,
    /// `notify_when_party_member_joins` (off).
    PlayerJoinParty,
    /// `notify_when_party_member_leaves` (off).
    PlayerLeaveParty,
    /// `notify_when_players_join_outpost` (off).
    PlayerJoinOutpost,
    /// `notify_when_players_leave_outpost` (off).
    PlayerLeaveOutpost,
    /// `disable_skill_descriptions_in_explorable` (off).
    HideSkillDescExplorable,
    /// `disable_skill_descriptions_in_outpost` (off).
    HideSkillDescOutpost,
    /// `ItemTooltipModule::disable_item_descriptions_in_explorable` (off).
    HideItemDescExplorable,
    /// `…_in_outpost` (off).
    HideItemDescOutpost,
    /// `ChatSettings::show_timestamp_24h` (off).
    ChatTimestamp24h,
    /// `ChatSettings::show_timestamp_seconds` (off).
    ChatTimestampSeconds,
    /// `ClockWidget` shown (off).
    ClockWidget,
    /// `ClockWidget::Settings::use_24h_clock` (on).
    ClockWidget24h,
    /// `ClockWidget::Settings::show_seconds` (off).
    ClockWidgetSeconds,
    /// `hide_store_page_on_char_select` (off).
    HideStorePromo,
    /// `ResignLogModule::show_last_to_resign_message` (off).
    LastToResign,
    /// `NotePadWindow` shown (off).
    Notepad,
    /// `PconsWindow::Settings::disable_cons_on_vanquish_completion` (default
    /// on; no row yet).
    PconsOffVanquish,
    /// `…disable_cons_on_dungeon_completion` (default on).
    PconsOffDungeon,
    /// `…disable_cons_on_mission_completion` (default on).
    PconsOffMission,
    /// `…disable_cons_on_cinematic` (default **off**, `f45b4ccf0`).
    PconsOffCinematic,
    /// `show_amount_of_lockpicks_under_locked_chest_nametag` (off).
    LockpickLine,
    /// `combine_overhead_numbers` (off).
    CombineFloaters,
    /// `hide_known_skills` (off).
    HideKnownSkills,
    /// `EnemyWindow` shown (off).
    EnemyWindow,
    /// `EnemyWindow::show_enemy_level` (on).
    EnemyLevel,
    /// `EnemyWindow::show_enemy_last_skill` (on).
    EnemyLastSkill,
    /// `BondsWidget` shown (off).
    Bonds,
    /// `BondsWidget::click_to_drop` (on).
    BondsClickDrop,
    /// `BondsWidget::show_allies` (on).
    BondsAllies,
    /// `BondsWidget::hide_in_outpost` (off).
    BondsHideOutpost,
    /// `InventoryManager::hide_unsellable_items` (off).
    MerchantHideUnsellable,
    /// `InventoryManager::hide_golds_from_merchant` (off).
    MerchantHideGolds,
    /// `ExploitableCorpseWidget` shown (off).
    CorpseWidget,
    /// `only_show_if_player_has_exploitable_skill` (on).
    CorpseOnlyWithSkill,
    /// `ChatFilter::self_drop_rare` (off); the 31 `ChatHide*` are its
    /// categories in its settings' order (`crate::qol::chat_filter`).
    ChatHideSelfDropRare,
    /// `self_drop_common` (off).
    ChatHideSelfDropCommon,
    /// `ally_drop_rare` (off).
    ChatHideAllyDropRare,
    /// `ally_drop_common` (off).
    ChatHideAllyDropCommon,
    /// `ally_pickup_rare` (off).
    ChatHideAllyPickupRare,
    /// `ally_pickup_common` (off).
    ChatHideAllyPickupCommon,
    /// `player_pickup_rare` (off).
    ChatHidePlayerPickupRare,
    /// `player_pickup_common` (off).
    ChatHidePlayerPickupCommon,
    /// `guild_announcement` (off).
    ChatHideGuildAnnouncement,
    /// `hoh_messages` (off).
    ChatHideHoh,
    /// `favor` (off).
    ChatHideFavor,
    /// `you_have_been_playing_for` (off).
    ChatHidePlayingFor,
    /// `player_has_achieved_title` (off).
    ChatHideTitle,
    /// `faction_gain` (off).
    ChatHideFaction,
    /// `item_cannot_be_used` (off).
    ChatHideItemCannotBeUsed,
    /// `invalid_target` (off).
    ChatHideInvalidTarget,
    /// `inventory_is_full` (off).
    ChatHideInventoryFull,
    /// `opening_chest_messages` (off).
    ChatHideOpeningChests,
    /// `item_already_identified` (off).
    ChatHideAlreadyIdentified,
    /// `not_enough_energy` (off).
    ChatHideNotEnoughEnergy,
    /// `skill_points` (off).
    ChatHideSkillPoints,
    /// `pvp_messages` (on).
    ChatHidePvp,
    /// `ninerings` (on).
    ChatHideNineRings,
    /// `lunars` (on).
    ChatHideLunars,
    /// `challenge_mission_messages` (off).
    ChatHideChallenge,
    /// `noonehearsyou` (on).
    ChatHideNoOneHears,
    /// `away` (off).
    ChatHideAway,
    /// `salvage_messages` (off).
    ChatHideSalvage,
    /// `ashes_dropped` (off).
    ChatHideAshes,
    /// `targetting_messages_from_me` (off).
    ChatHideTargetingMine,
    /// `targetting_messages_from_others` (off).
    ChatHideTargetingOthers,
    /// `ChatFilter`'s `block_messages_from_inactive_channels`
    /// (off): a line on a channel whose chat filter box is off is not kept.
    ChatBlockInactiveChannels,
    /// `ItemDrops::Settings::track_drops` (off).
    DropTracking,
    /// GWToolbox's Drop Tracker window shown (off).
    DropTrackerWindow,
    /// The Obfuscator's `obfuscate` (off).
    HideNames,
    /// `rename_friends_to_alias` (**on**).
    HideNamesFriends,
    /// `rename_other_players` (off).
    HideNamesOthers,
    /// `rename_self` (off).
    HideNamesSelf,
    /// `move_item_on_ctrl_click` (off).
    StorageCtrlClick,
    /// `move_item_to_current_storage_pane` (on).
    StorageToCurrentPane,
    /// `move_materials_to_current_storage_pane` (off).
    StorageMaterialsToCurrentPane,
    /// `InventoryManager::hide_weapon_sets_and_customized_items` (off).
    MerchantHideWeaponSets,
    /// `GameSettings::lazy_chest_looting` (off).
    LazyChestLooting,
    /// GWToolbox's `BuildsWindow` shown (off: `ToolboxUIElement::visible`).
    BuildsWindow,
    /// GWToolbox's `HeroBuildsWindow` shown (off).
    HeroBuildsWindow,
    /// GWToolbox's `RerollWindow` shown (off: `ToolboxUIElement::visible`).
    RerollWindow,
    /// The Armory shown (off; GWToolbox's `ArmoryWindow`, opened from its
    /// main-window button).
    ArmoryWindow,
    /// `travel_to_same_location_after_rerolling` (on).
    RerollTravelBack,
    /// `rejoin_party_after_rerolling` (on).
    RerollRejoinParty,
    /// `GameSettings::collectors_edition_emotes` (on).
    CollectorsEditionEmotes,
    /// `PartyWindowModule`'s `add_npcs_to_party_window` (on).
    PartySpecialNpcs,
    /// `PartyWindowModule`'s `add_player_numbers_to_party_window`
    /// (off): a player's bar reads "Name (N)" in an explorable area.
    PartyPlayerNumbers,
    /// `add_elite_skill_to_summons` (off): a Tengu or Imperial
    /// Guard summon's bar reads its elite skill's name.
    PartyEliteSummons,
    /// `remove_dead_imperials` (off): a dead Imperial Guard
    /// summon's bar goes when its agent leaves.
    PartyRemoveDeadImperials,
    /// `ObserverModule`'s `is_enabled` (off).
    ObserverModule,
    /// `enable_in_explorable_areas` (off).
    ObserverExplorable,
    /// The Observer Parties window shown (off).
    ObserverPartyWindow,
    /// The Observer Player window shown (off).
    ObserverPlayerWindow,
    /// The Observer Target window shown (off).
    ObserverTargetWindow,
    /// The Observer Export window shown (off).
    ObserverExportWindow,
    /// GWToolbox's Target Info window shown (off).
    TargetInfoWindow,
    /// `TargetInfoWindow::Settings::auto_hide`
    /// ("Automatically hide when not targeting anything", on).
    TargetInfoAutoHide,
    /// GWToolbox's Info window shown (off).
    InfoWindow,
    /// `InfoWindow::Settings::show_player` (on).
    InfoShowPlayer,
    /// `show_target` (on).
    InfoShowTarget,
    /// `show_map` (on).
    InfoShowMap,
    /// `show_dialog` (on).
    InfoShowDialog,
    /// `show_mobcount` (on).
    InfoShowMobcount,
    /// `show_item` (on).
    InfoShowItem,
    /// `show_quest` (on).
    InfoShowQuest,
    /// `show_resignlog` (on).
    InfoShowResignlog,
    /// `show_widgets` (on): the widget toggles.
    InfoShowWidgets,
    /// `show_open_chest` (on): "Open Xunlai Chest".
    InfoShowOpenChest,
    /// `ItemTooltipModule`'s `show_salvage_info` (on).
    ShowSalvageInfo,
    /// `ItemTooltipModule`'s `show_account_inventory` (off): the
    /// account-inventory recap in the item tooltip
    /// (`crate::qol::account_recap`).
    ShowAccountInventory,
    /// `GameSettings::tick_is_toggle` (off).
    TickIsToggle,
    /// `auto_accept_invites` (off).
    AutoAcceptInvites,
    /// `auto_accept_join_requests` (off).
    AutoAcceptJoinRequests,
    /// Eden extension: accept a friend's party whatever the tick (off).
    AutoAcceptFriends,
    /// … a guildmate's (off).
    AutoAcceptGuild,
    /// … an alliance member's (off).
    AutoAcceptAlliance,
    /// `auto_set_away` (off).
    AutoSetAway,
    /// `auto_set_away_delay`, minutes (10).
    AutoSetAwayDelay,
    /// `auto_set_online` (off).
    AutoSetOnline,
    /// `remember_online_status` (off, Eden's rule).
    RememberOnlineStatus,
    /// `disable_gold_selling_confirmation` (off).
    SkipGoldSellConfirm,
    /// `clear_chat_message_when_hiding_chat` (off).
    ClearChatOnHide,
    /// `ChatSettings`' `npc_speech_bubbles_as_chat` (off).
    NpcBubblesAsChat,
    /// `redirect_npc_messages_to_emote_chat` (off).
    NpcDialogToEmote,
    /// `redirect_outgoing_whisper_to_whisper_channel` (off).
    WhisperEchoToWhisper,
    /// `ChatSettings`' `openlinks` (**OURS**: off, GWToolbox's is on): a
    /// template link whose name is a web address opens it in the browser
    /// (`ChatSettings.cpp` 594-596), not the template.
    ChatOpenLinks,
    /// `focus_window_on_launch` (on). Read when the
    /// window opens.
    FocusLaunch,
    /// `focus_window_on_zoning` (off).
    FocusZoning,
    /// `focus_window_on_trade` (off).
    FocusTrade,
    /// GWToolbox's `ServerInfoWidget` shown (off: `ToolboxUIElement::visible`;
    /// the region only).
    ServerInfoWidget,
    /// GWToolbox's `HotkeysWindow` shown (off).
    HotkeysWindow,
    /// Eden's master switch over the hotkeys' automatic triggers (map
    /// change, focus; off, OURS: Eden's automatic-send rule).
    HotkeyAutoTriggers,
    /// GWToolbox's "Unlock Move All" (`ToolboxSettings::
    /// move_all`, `ToolboxSettings.cpp` 307; off): every Eden widget moves
    /// by its body and sizes by its corner (`qol::widget_layout`).
    WidgetsUnlocked,
    /// `EnemyWindow`'s `range`, game units
    /// (`EnemyWindow.cpp` 287: 0–5000; Spellcast 1248).
    EnemyRange,
    /// `enemies_threshhold` as a percent (297: 0–1; 1.0 = 100).
    EnemyHpPercent,
    /// `last_skill_threshold`, ms (300: 0–60000; 3000).
    EnemyLastSkillMs,
    /// `ExploitableCorpseWidget`'s `range`, game units
    /// (`ExploitableCorpseWidget.cpp` 95: 0–Compass 5000; Spellcast 1248).
    CorpseRange,
    /// `ItemTooltipSettings::high_price_threshold`
    /// (`ItemTooltipModule.cpp` 56 / 534: 1000, 100–50000).
    HighPriceThreshold,
    /// `BondsWidget`'s `user_offset`, px (`BondsWidget.cpp` 460: 64).
    BondsOffset,
    /// `PconsWindow`'s `items_per_row` (884: 3, 1–18).
    PconsPerRow,
    /// `Pcon::size`, px (885: 46, from 10).
    PconsSize,
    /// `PartyDamage`'s `width`, px (920: 100, from 50).
    DamageWidth,
    /// `PartyDamage`'s `recent_max_time`, ms (924: 7000, 1000–10000).
    DamageTimeout,
    /// `MouseFix`'s `cursor_size`, px (517: 32, 16–64): the client's
    /// cursor stretched to it (`eden_ui::game::cursor::scale_cursor`).
    CursorSize,
    // The widgets' text sizes, px of `FontLoader::FontSize`
    // (`crate::qol::text_size`).
    /// `HealthWidget`'s `font_size_header` (20).
    HealthTextHeader,
    /// `font_size_perc_value` (40).
    HealthTextPercent,
    /// `font_size_abs_value` (24).
    HealthTextAbsolute,
    /// `DistanceWidget`'s `font_size_header` (20).
    DistanceTextHeader,
    /// `font_size_perc_value` (40).
    DistanceTextPercent,
    /// `font_size_abs_value` (24).
    DistanceTextAbsolute,
    /// `TimerWidget`'s `font_size` (48).
    TimerTextSize,
    /// `font_size_extra_timers` (24).
    TimerExtraTextSize,
    /// `LatencyWidget`'s `text_size` (40).
    LatencyTextSize,
    /// `ExploitableCorpseWidget`'s `font_size` (24).
    CorpsesTextSize,
    /// `NotePadWindow`'s `font_size` (16).
    NotepadTextSize,
    /// `EffectsMonitorWidget`'s `font_effects` (18).
    EffectsTextSize,
    // GWToolbox's main window (`Windows/MainWindow.cpp`,
    // `crate::qol::main_window`).
    /// The main window shown (`MainWindow`: `visible = true`; Eden:
    /// off).
    MainWindow,
    /// `one_panel_at_time_only` (off).
    MainWindowOnePanel,
    /// `show_icons` (on).
    MainWindowIcons,
    /// `center_align_text` (off).
    MainWindowCentre,
    /// (OURS): a dragged breakout button's
    /// snap distance and Shift grid, the button's side over this (2, 3 or
    /// 4; default 2; `eden_ui::game::main_window::snap_step`).
    BreakoutSnap,
    /// Each window's `show_menubutton` (`ToolboxUIElement.h` 51: off;
    /// on where its constructor sets `show_menubutton =
    /// can_show_in_main_window`).
    MainShowPcons,
    /// Hotkeys.
    MainShowHotkeys,
    /// Builds (on, `BuildsWindow.h` 11).
    MainShowBuilds,
    /// Hero Builds (on, `HeroBuildsWindow.cpp` 496).
    MainShowHeroBuilds,
    /// Travel (on, `TravelWindow.h` 21).
    MainShowTravel,
    /// Notepad.
    MainShowNotepad,
    /// Objectives.
    MainShowObjectives,
    /// Daily Quests (on, `DailyQuestsWindow.h` 16).
    MainShowDailyQuests,
    /// Account Inventory (on, `AccountInventoryWindow.h` 7).
    MainShowAccountInv,
    /// Completion (on, `CompletionWindow.h` 255).
    MainShowCompletion,
    /// Drop Tracker.
    MainShowDropTracker,
    /// Enemy Window.
    MainShowEnemies,
    /// Observer Export.
    MainShowObserverExport,
    /// Observer Parties.
    MainShowObserverParties,
    /// Observer Player.
    MainShowObserverPlayer,
    /// Observer Target.
    MainShowObserverTarget,
    /// Target Info.
    MainShowTargetInfo,
    /// Info.
    MainShowInfo,
    /// Party Search.
    MainShowPartySearch,
    /// Party Statistics.
    MainShowPartyStats,
    /// Reroll.
    MainShowReroll,
    /// The Armory (on).
    MainShowArmory,
    /// Trade (on, `TradeWindow.h` 10).
    MainShowTrade,
    /// The damage meter (GWToolbox's `Damage` widget).
    MainShowDamage,
    /// Settings (on, `SettingsWindow.h` 8): Eden's Options.
    MainShowSettings,
    /// Market (`Market Browser`).
    MainShowMarket,
    /// The material price viewer (**OURS**).
    MainShowMaterialPrices,
    // GWToolbox's colours, `0xAARRGGBB`
    // (`crate::qol::colour::PREFS` has each default).
    /// `SkillbarWidget`'s `color_long`.
    SkillColourLong,
    /// `color_medium`.
    SkillColourMedium,
    /// `color_short`.
    SkillColourShort,
    /// `color_text_recharge`.
    SkillColourText,
    /// `color_text_outline`.
    SkillColourOutline,
    /// `color_border`.
    SkillColourBorder,
    /// `Pcon::enabled_bg_color`.
    PconsEnabledColour,
    /// `DistanceWidget`'s `color_adjacent`.
    DistanceColourAdjacent,
    /// `color_nearby`.
    DistanceColourNearby,
    /// `color_area`.
    DistanceColourArea,
    /// `color_earshot`.
    DistanceColourEarshot,
    /// `color_cast`.
    DistanceColourCast,
    /// `color_spirit`.
    DistanceColourSpirit,
    /// `color_compass`.
    DistanceColourCompass,
    /// `TitleTrackerWidget`'s `progress_bar_background_color`.
    TitleColourBackground,
    /// `title_label_color`.
    TitleColourLabel,
    /// `tier_label_color`.
    TitleColourTier,
    /// `progress_bar_foreground_color`.
    TitleColourBar,
    /// `progress_overlay_label_color`.
    TitleColourOverlay,
    /// `ItemTooltipModule`'s `salvage_color`.
    SalvageColour,
    /// `BondsWidget`'s `background`.
    BondsBackground,
    // `ChatFilter.h` 59–67, the content and author filters'
    // switches (their lists are `crate::qol::lists`').
    /// `messagebycontent` (off).
    ChatFilterByContent,
    /// `filter_channel_local` (on).
    ChatContentLocal,
    /// `filter_channel_guild` (off).
    ChatContentGuild,
    /// `filter_channel_team` (off).
    ChatContentTeam,
    /// `filter_channel_trade` (on).
    ChatContentTrade,
    /// `filter_channel_alliance` (off).
    ChatContentAlliance,
    /// `filter_channel_emotes` (off).
    ChatContentEmotes,
    /// `messagebyauthor` (off).
    ChatFilterByAuthor,
    /// `GameSettings::block_enter_area_message` (off).
    BlockEnterAreaMessage,
    /// `GameSettings::block_vanquish_complete_popup` (off).
    BlockVanquishCompletePopup,
    /// `GameSettings::hide_dungeon_chest_popup` (off).
    HideDungeonChestPopup,
    /// `HintsModule::Settings::only_show_hints_once` (off).
    OnlyShowHintsOnce,
    /// `InventoryManager::Settings::change_secondary_for_tome` (on).
    ChangeSecondaryForTome,
    /// `GameSettings::hide_nonelites_on_capture` (off).
    HideNonElitesOnCapture,
    /// `GameSettings::skip_entering_name_for_faction_donate` (off).
    SkipFactionDonateName,
    /// `GameSettings::limit_signets_of_capture` (on).
    LimitSignetsOfCapture,
    /// `GameSettings::remove_min_skill_warmup_duration` (off).
    RemoveMinSkillWarmup,
    /// `TravelWindow::Settings::retry_map_travel` (off).
    RetryMapTravel,
    /// `GameSettings::shorthand_item_ping` (on).
    ShorthandItemPing,
    /// The `Toggle` Clicker hotkeys may click (off, OURS: the
    /// Eden's automatic-input rule; `qol::toggle_hotkey`).
    HotkeyClicker,
    /// … the `Toggle` `CoinDrop` hotkeys may drop gold (off, OURS).
    HotkeyCoinDrop,
    /// `HotkeysWindow::settings.clicker_delay_ms` (20, 1..=1000).
    HotkeyClickerDelay,
    // Append above this line
    /// GWToolbox's `TravelWindow` shown (off: `ToolboxUIElement::visible`).
    TravelWindow,
    /// GWToolbox's `PartySearchWindow` shown (off: `ToolboxUIElement::visible`).
    PartySearchWindow,
    // Append above this line
    // Drop, camera and effect switches (`eden_client::drop_filter`,
    // `walk::camera::shake`).
    /// `ItemDrops` `hide_player_purple` (off): your purple drops.
    HideDropPurple,
    /// `hide_player_gold` (off).
    HideDropGold,
    /// `hide_player_green` (off).
    HideDropGreen,
    /// `hide_party_purple` (off): drops reserved for a party member.
    HideDropPartyPurple,
    /// `hide_party_gold` (off).
    HideDropPartyGold,
    /// `hide_party_green` (off).
    HideDropPartyGreen,
    /// `stop_screen_shake` (off).
    StopScreenShake,
    /// `CameraUnlockModule` `forward_fix_z` (on).
    FreeCamKeepHeight,
    /// The consumable effects (`crate::consumable_fx`): `block_transmogrify_effect` (off).
    BlockTonicFx,
    /// `block_sugar_rush_effect` (off).
    BlockSweetFx,
    /// `block_bottle_rockets` (off).
    BlockBottleRocketFx,
    /// `block_party_poppers` (off).
    BlockPartyPopperFx,
    /// `block_snowman_summoner` (off).
    BlockSnowmanFx,
    /// `block_fireworks` (off).
    BlockFireworkFx,
    // Append above this line
    // GWToolbox's timers (`crate::timers`), each at GWToolbox's
    // default (`TimerWidget.h`, `LatencyWidget.h`, `GameSettings.h`; a
    // widget's `visible = false`).
    /// `TimerWidget` shown (off).
    TimerWidget,
    /// `TimerWidget::Settings::hide_in_outpost` (off).
    TimerHideOutpost,
    /// `TimerWidget`'s `click_to_print_time` (off): Ctrl+click
    /// prints the time and sends `/age`.
    TimerClickPrint,
    /// `use_instance_timer` (off: the real-time timer).
    TimerInstance,
    /// `never_reset` (off).
    TimerNeverReset,
    /// `also_show_instance_timer` (off).
    TimerAlsoInstance,
    /// `show_decimals`, 0–3 (1).
    TimerDecimals,
    /// `print_time_zoning` (off).
    TimerPrintZoning,
    /// `show_deep_timer` (on).
    TimerDeep,
    /// `show_urgoz_timer` (on).
    TimerUrgoz,
    /// `TimerWidget::Settings::show_doa_timer` (on):
    /// the Domain of Anguish cave's wave timer (`crate::timers::doa`).
    TimerDoa,
    /// `show_dungeon_traps_timer` (on).
    TimerTraps,
    /// `show_spirit_timers` (on).
    TimerSpirits,
    /// `GameSettings::auto_age2_on_age` (on; prints locally, sends nothing).
    AutoAge2OnAge,
    /// `GameSettings::auto_age_on_vanquish` (off): **sends** `/age`.
    AutoAgeOnVanquish,
    /// `LatencyWidget` shown (off).
    LatencyWidget,
    /// `LatencyWidget::Settings::show_avg_ping` (off).
    LatencyAverage,
    /// `red_threshold`, ms (250).
    LatencyRedThreshold,
    /// `TimerWidget::Settings::stop_at_objective_completion` (on).
    TimerStopAtObjective,
    /// `print_time_objective` (on).
    TimerPrintObjective,
    /// `VanquishWidget` shown (off).
    VanquishWidget,
    /// `GameSettings::auto_screenshot_on_vanquish` (off).
    ShotOnVanquish,
    /// `auto_screenshot_on_mission_complete` (off).
    ShotOnMission,
    /// `auto_screenshot_on_dungeon_complete` (off).
    ShotOnDungeon,
    /// `auto_screenshot_on_title_maxed` (off).
    ShotOnTitleMaxed,
    /// `auto_screenshot_on_boss_kill` (off): a glowing
    /// agent's alive → dead status takes a screenshot.
    ShotOnBossKill,
    /// `GameSettings::automatically_flag_pet_to_fight_called_target`
    /// (on, GWToolbox's default; it
    /// sends hero and pet commands by itself): calling a target locks my heroes on it and sets my pet to
    /// Fight.
    LockAlliesOnCall,
    /// GWToolbox's `DupingWindow` shown (off).
    DupingWindow,
    /// …`DupingWindow::Settings::hide_when_nothing` (on).
    DupingHideEmpty,
    /// …`range`, game units (1600, 0..=5000).
    DupingRange,
    /// …`show_souls_counter` (on).
    DupingShowSouls,
    /// …`show_waters_counter` (on).
    DupingShowWaters,
    /// …`show_minds_counter` (on).
    DupingShowMinds,
    /// …`souls_threshhold`, percent (60).
    DupingSoulsPercent,
    /// …`waters_threshhold`, percent (50).
    DupingWatersPercent,
    /// …`minds_threshhold`, percent (0).
    DupingMindsPercent,
    /// GWToolbox's `MaterialsWindow` shown (off).
    MaterialsWindow,
    /// `MaterialsWindow::manage_gold` (off): a buy
    /// short of gold withdraws from storage.
    MaterialsManageGold,
    /// `MaterialsWindow::use_stock` (off): a bundle
    /// buy counts the bags' and storage's materials.
    MaterialsUseStock,
    /// `ToolboxTheme::Alpha` ("Global Alpha",
    /// `ImGuiStyle::Alpha`, 0.20-1.00): the toolbox windows' opacity,
    /// percent (100).
    ToolboxAlpha,
    /// `ChatSettings::hide_all_friendly_speech_bubbles`
    /// (off): a living non-enemy's speech bubble is not shown.
    ChatHideFriendlyBubbles,
    /// `ChatSettings::hide_player_speech_bubbles`
    /// (off): a player's chat line raises no speech bubble.
    ChatHidePlayerBubbles,
    /// `ObjectiveTimerWindow` shown (off).
    ObjectiveTimer,
    /// `ObjectiveTimerWindow::Settings::show_decimal` (off).
    ObjectiveDecimal,
    /// `show_start_column` (on).
    ObjectiveStartColumn,
    /// `show_end_column` (on).
    ObjectiveEndColumn,
    /// `show_time_column` (on).
    ObjectiveTimeColumn,
    /// `auto_send_age` (off): **sends** `/age` when a run completes.
    ObjectiveAutoAge,
    // Append above this line
    /// GWToolbox's `faction_warn_percent` (default on;
    /// `crate::faction_warn`).
    FactionWarn,
    /// `faction_warn_percent_amount`, 0..=100 (default 75).
    FactionWarnPercent,
    /// GWToolbox's Favor overlay shown (`crate::favor`; hidden by
    /// default as a widget).
    FavorWidget,
    /// `FavorTracker::Settings::hide_if_no_favor` (default off).
    FavorHideNone,
    /// GWToolbox's party damage meter shown (`crate::party_damage`;
    /// hidden by default as a widget).
    DamageWindow,
    /// `PartyDamage::Settings::hide_in_outpost` (default off).
    DamageHideOutpost,
    /// `PartyDamage`'s `print_by_click` (off): Ctrl+click on a
    /// row sends that member's damage to team chat.
    DamageClickPrint,
    /// GWToolbox's Party Statistics window shown (`crate::skill_stats`;
    /// hidden by default as a window).
    SkillStatsWindow,
    // GWToolbox's `TitleTrackerWidget::Settings` (`crate::title_track`).
    /// The title tracker shown (hidden by default as a widget).
    TitleTracker,
    /// `hide_completed_titles` (on).
    TitleHideCompleted,
    /// `automatically_show_title_progress_for_current_map` (on).
    TitleAutoMap,
    /// `override_title_sort_order` (on): the Hero window's Titles order.
    TitleHeroSort,
    /// `show_overall_title_progress` (off): progress by the current tier.
    TitleTierProgress,
    /// `progress_bar_height`, px (24).
    TitleBarHeight,
    /// The picked titles 0..32, a bit each (no row; GWToolbox's
    /// `show_title_progress_widgets_str`, empty).
    TitleShowLow,
    /// The picked titles 32..47.
    TitleShowHigh,
    // GWToolbox's Account Inventory window (`crate::account_inv`;
    // hidden as a window) and friend aliases (`crate::friend_alias`).
    /// The Account Inventory window shown.
    AccountInvWindow,
    /// `show_alias_on_whisper` (`friend_alias::mode`, none).
    FriendAliasWhisper,
    // GWToolbox's Daily Quests window (`crate::daily_quests`;
    // `DailyQuestsWindow.h` `Settings`).
    /// The window shown (hidden as a window).
    DailyQuestsWindow,
    /// `show_zaishen_missions_in_window` (on).
    DailyMission,
    /// `show_zaishen_bounty_in_window` (on).
    DailyBounty,
    /// `show_zaishen_combat_in_window` (on).
    DailyCombat,
    /// `show_zaishen_vanquishes_in_window` (on).
    DailyVanquish,
    /// `show_wanted_quests_in_window` (on).
    DailyWanted,
    /// `show_nicholas_in_window` (on).
    DailyNicholas,
    /// `show_weekly_bonus_pve_in_window` (on).
    DailyWeeklyPve,
    /// `show_weekly_bonus_pvp_in_window` (on).
    DailyWeeklyPvp,
    /// `show_other_searing_dailies` (off).
    DailyOtherSearing,
    /// `notify_zaishen_mission_outpost` (on).
    DailyZmAlert,
    /// `daily_quest_window_count` (90).
    DailyDays,
    // GWToolbox's completed-mission prompt
    // (`crate::timers::enter_prompt`).
    /// `check_and_prompt_if_mission_already_completed` (on).
    EnterPrompt,
    // The drop filter and sparkle (`crate::drop_filter`, `crate::drop_sparkle`).
    /// `ItemDrops` `hide_player_white` (off).
    HideDropWhite,
    /// `hide_player_blue` (off).
    HideDropBlue,
    /// `hide_party_white` (off).
    HideDropPartyWhite,
    /// `hide_party_blue` (off).
    HideDropPartyBlue,
    /// `GameSettings` `block_sparkly_drops_effect` (off).
    BlockDropSparkle,
    /// `GameSettings` `block_dervish_avatar_form` (off;
    /// `crate::agent_model::class_override`).
    BlockAvatarForm,
    /// `GameSettings`
    /// `prevent_weapon_spell_animation_on_player` (off;
    /// `crate::agent_model::weapon_skin`).
    BlockWeaponSkin,
    /// `ObjectiveTimerWindow::Settings::show_detailed_objectives`
    /// (on; the Domain of Anguish's rooms).
    ObjectiveDetailed,
    /// `ObjectiveTimerWindow::Settings::show_start_date_time` (off): the
    /// run's start before its time.
    ObjectiveStartDate,
    /// `ObjectiveTimerWindow`'s `show_debug_events` (off, not saved in
    /// GWToolbox): the current run's events as chat lines.
    ObjectiveDebugEvents,
    /// `ObjectiveTimerWindow::Settings::save_to_disk` (on): stopped runs
    /// saved to their day's file, past runs read back.
    ObjectiveSaveRuns,
    /// `ObjectiveTimerWindow::Settings::show_past_runs` (off).
    ObjectivePastRuns,
    /// `ObjectiveTimerWindow::Settings::show_current_run_window` (off).
    ObjectiveCurrentRunWindow,
    /// `InventoryManager::identify_all_on_ctrl_click` (off;
    /// `crate::qol::storage_move::on_click`).
    IdentifyAllCtrlClick,
    /// `salvage_all_on_ctrl_click` (off).
    SalvageAllCtrlClick,
    /// `move_to_trade_on_double_click` (on).
    TradeOnDoubleClick,
    /// `move_to_trade_on_alt_click` (off).
    TradeOnAltClick,
    /// `InventoryManager`'s `trade_whole_stacks` (off): a stack
    /// offered to a trade goes whole, Shift asks how many.
    InventoryWholeStacks,
    /// `right_click_context_menu_in_explorable` (on): the
    /// slot menu in an explorable area.
    InventoryMenuExplorable,
    /// `right_click_context_menu_in_outpost` (on).
    InventoryMenuOutpost,
    /// `salvage_from_backpack` (on): Salvage All takes from
    /// the backpack.
    SalvageFromBackpack,
    /// `salvage_from_belt_pouch` (on).
    SalvageFromBeltPouch,
    /// `salvage_from_bag_1` (on).
    SalvageFromBag1,
    /// `salvage_from_bag_2` (on).
    SalvageFromBag2,
    /// `auto_reuse_salvage_kit` (off): a salvage kit applied by
    /// its tool drag is held again once its uses change.
    ReuseSalvageKit,
    /// `auto_reuse_id_kit` (off): the same for an
    /// identification kit.
    ReuseIdKit,
    /// `wiki_link_on_context_menu` (off): the item menu's
    /// "Guild Wars Wiki" row (the item's English wiki name searched).
    InventoryWikiLink,
    /// `market_search_on_context_menu` (off): the item menu's "Search on
    /// GWMarket" row for a tradable item (the GWMarket window opened on the
    /// item's English name, `InventoryManager.cpp` 2452-2455).
    InventoryMarketSearch,
    /// The Account Inventory's "Gather Inventories" button
    /// (off, **OURS**: GWToolbox always draws it; it plays every character;
    /// `crate::account_inv::gather`).
    AccountInvGather,
    /// `ItemTooltipSettings::show_trader_value_for_mats`
    /// (off; every trader quote lookup and fetch,
    /// `crate::qol::trader_quotes`).
    TraderValueForMats,
    /// `PriceCheckerModule::Settings::
    /// show_merchant_price_for_melandrus_accord_instead` (on).
    MerchantPriceInAccord,
    /// `ItemTooltipSettings::show_trader_prices` (on; the tooltip's rune /
    /// insignia / mod prices,
    /// `crate::qol::trader_quotes::TraderQuotes::price_by_item`).
    TraderPrices,
    /// `ItemTooltipSettings::show_nicholas_info` (on): the item tip's
    /// Nicholas line (`crate::qol::nicholas_tip`).
    ShowNicholasInfo,
    /// (**OURS**): the login screen's logo
    /// row, 0..=7 (`eden_ui::game::screens::login::LOGOS`); a click on the
    /// logo cycles it. 0 on a fresh profile; out of range is 0.
    LoginLogo,
    /// `TradeWindow::Settings::print_game_chat` (off): Kamadan AE1's trade chat
    /// from `kamadan.gwtoolbox.com` into the trade channel
    /// (`crate::web_feeds::trade`).
    TradeFeedKamadan,
    /// `print_game_chat_asc` (off): pre-Searing Ascalon AE1's, from
    /// `ascalon.gwtoolbox.com`.
    TradeFeedAscalon,
    /// GWToolbox's Trade window shown (off): while shown, the trade feed stays
    /// connected (`maintain_socket`).
    TradeWindow,
    /// `websocket_mode != None` (off;
    /// `ObjectiveTimerWindow::enable_websocket_server`): the `LiveSplit` server on 127.0.0.1
    /// (`crate::web_feeds::livesplit`).
    LiveSplit,
    /// `websocket_server_port` (9001).
    LiveSplitPort,
    /// 0 `LiveSplit` One JSON (GWToolbox's when turned on), 1 Server commands.
    LiveSplitFormat,
    /// The server's city and country from `api.ipgeolocation.io` (off).
    ServerLocation,
    /// Party Broadcast's automatic upload (on, as GWToolbox's
    /// `send_anonymous_gameplay_info`).
    PartyBroadcast,
    /// The GWMarket window (hidden: GWToolbox's windows
    /// start hidden; shown, it connects to `gwmarket.net`).
    MarketWindow,
    /// **OURS**: the material price viewer
    /// shown (off); its quotes are fetched only while it is
    /// (`crate::qol::material_prices`).
    MaterialPricesWindow,
    /// `TravelWindow::Settings::close_on_travel` (off).
    TravelCloseOnTravel,
    /// `TravelWindow::collapse_on_travel` (off): the
    /// Travel window collapses to its title bar on a travel.
    TravelCollapseOnTravel,
    /// `TravelWindow::Settings::search_in_english` (on).
    TravelSearchEnglish,
    /// `TravelWindow::Settings::show_zaishen_buttons` (on).
    TravelZaishenButtons,
    /// `BuildsWindow::Settings::hide_when_entering_explorable` (off).
    BuildsHideExplorable,
    /// `BuildsWindow::Settings::one_teambuild_at_a_time` (off).
    BuildsOneTeam,
    /// `BuildsWindow::Settings::order_by_name` (off: by index).
    BuildsOrderByName,
    /// `BuildsWindow::Settings::auto_load_pcons` (on): a loaded player
    /// build enables its pcons (`crate::qol::builds::Build::pcons_mask`).
    BuildsAutoLoadPcons,
    /// `BuildsWindow::Settings::auto_send_pcons`
    /// ("Send pcons when pinging a build"; GWToolbox on, Eden **off**: an
    /// automatic send): Send sends the build line and its pcons.
    BuildsSendPcons,
    /// `HeroBuildsWindow::Settings::hide_when_entering_explorable` (off).
    HeroBuildsHideExplorable,
    /// `HeroBuildsWindow::Settings::one_teambuild_at_a_time` (off).
    HeroBuildsOneTeam,
    /// `HeroBuildsWindow::Settings::filter_by_profession` (off).
    HeroBuildsFilterProfession,
    /// `HeroBuildsWindow::Settings::sort_by_profession`
    /// (off): the team editor's hero list by profession, then name.
    HeroBuildsSortProfession,
    /// `TradeWindow::Settings::filter_alerts` (off).
    TradeFilterAlerts,
    /// `TradeWindow::Settings::filter_local_trade` (off).
    TradeFilterLocal,
    /// `PartyDamage::Settings::bars_left` (on).
    DamageBarsLeft,
    /// `PartyDamage::Settings::show_damage` (on).
    DamageShowDamage,
    /// `PartyDamage::Settings::show_healing` (off).
    DamageShowHealing,
    /// `PartyDamage::Settings::show_dps` (off).
    DamageShowDps,
    /// `PartyDamage::Settings::color_background`.
    DamageColourBackground,
    /// `PartyDamage::Settings::color_damage`.
    DamageColourDamage,
    /// `PartyDamage::Settings::color_recent`.
    DamageColourRecent,
    /// `PartyDamage::Settings::color_healing`.
    DamageColourHealing,
    /// `PconsWindow::Settings::show_enable_button` (on).
    PconsShowEnableButton,
    /// `PconsWindow::Settings::disable_pcons_on_map_change`
    /// (off): the master switch off on leaving an explorable area.
    PconsOffMapChange,
    /// `Pcon::hide_city_pcons_in_explorable_areas` (off).
    PconsHideCityExplorable,
    /// `PconsWindow::Settings::tick_with_pcons` (off): in
    /// an outpost, the master switch also ticks or unticks the party list
    /// (`CtoS` party ready signal, on the click).
    PconsTickWithPcons,
    /// `PconsWindow::Settings::show_storage_quantity`
    /// (off): in an outpost, each cell's storage count at its bottom.
    PconsShowStorage,
    /// `PconsWindow::Settings::shift_click_toggles_category`
    /// (off): Shift+click sets the cell's whole category (`pcons::category`).
    PconsShiftCategory,
    /// `PconsWindow::Settings::show_auto_disable_pcons_tickbox`
    /// (off): the window's "Off @ end" / "Off @ boss" boxes in an elite area.
    PconsShowAutoOff,
    /// `PconsWindow::Settings::disable_cons_in_final_room`
    /// (off): the master switch off at Urgoz's / Kanaxai's room
    /// (`pcons::EliteArea`).
    PconsOffFinalRoom,
    /// `PconsWindow::Settings::disable_cons_on_objective_completion`
    /// (off): the master switch off when the map's final objectives are done.
    PconsOffObjectives,
    /// `Pcon::suppress_lunar_skills` (off): Spiritual
    /// Possession and Lucky Aura kept off the effect monitor.
    PconsHideLunarSkills,
    /// `Pcon::pcons_by_character` (on): the enabled pcons
    /// remembered per character (`crate::pcons::by_character`).
    PconsByCharacter,
    /// `Pcon::refill_if_below_threshold` (off): in an
    /// outpost, enabled pcons short of their threshold are moved in from
    /// storage (**sends** item moves).
    PconsRefill,
    /// GWToolbox `CartographerWidget`'s `enabled` (off): the Cartographer is on. Read at a map load (the continent bake starts there).
    /// Also the world map panel's "Cartographer" box (`WorldMapWidget::carto_enabled`).
    CartoEnabled,
    /// GWToolbox `CartographerWidget`'s `show_fog` (on): draw the remaining fog.
    CartoShowFog,
    /// GWToolbox `CartographerWidget`'s `show_whole_continent` (on): the fog over the whole continent while the world map is open.
    CartoWholeContinent,
    /// GWToolbox `CartographerWidget`'s `show_uncoverable` (on): mark the fog nothing can credit.
    CartoShowUncoverable,
    /// GWToolbox `CartographerWidget`'s `allow_gate_glitch` (off): count the ground only a gate glitch reaches.
    CartoGateGlitch,
    /// GWToolbox `CartographerWidget`'s `show_unexpected` (off): mark explored squares no ground explains.
    CartoShowUnexpected,
    /// GWToolbox `CartographerWidget`'s `using_bec` (off): a Bird's Eye Compass, reveal radius 3.
    CartoBirdsEye,
    /// GWToolbox `CartographerWidget`'s `show_stand_cells` (on): the squares worth standing in.
    CartoShowStandCells,
    /// GWToolbox `CartographerWidget`'s `show_grid` (off): the 32 × 32 square boundaries.
    CartoShowGrid,
    /// GWToolbox `CartographerWidget`'s `set_quest_marker` (on): the custom marker on a fog
    /// point's stand square.
    CartoSetQuestMarker,
    /// GWToolbox `GWMarketWindow`'s `auto_refresh` (on): refresh the listings every interval.
    MarketAutoRefresh,
    /// `GWMarketWindow`'s `refresh_interval`, seconds (60, 30..=300).
    MarketRefreshInterval,
    /// `AccountInventoryWindow`'s `hide_equipment` (off): no equipped items.
    AccountInvHideEquipment,
    /// `AccountInventoryWindow`'s `hide_equipment_pack` (off).
    AccountInvHideEquipmentPack,
    /// `AccountInventoryWindow`'s `hide_unclaimed_items` (off).
    AccountInvHideUnclaimed,
    /// `AccountInventoryWindow`'s `hide_hero_armor` (off).
    AccountInvHideHeroArmor,
    /// `AccountInventoryWindow`'s `hide_other_accounts` (off): the other
    /// accounts' snapshots are listed too.
    AccountInvHideOtherAccounts,
    /// `AccountInventoryWindow`'s `merge_stacks` (off).
    AccountInvMergeStacks,
    /// `AccountInventoryWindow`'s `detailed_view` (off:
    /// the items as an icon grid; on: the rows).
    AccountInvDetailedView,
    /// GWToolbox `CompletionWindow`'s `hide_completed_missions` (off): done outposts and missions left out.
    CompletionHideMissions,
    /// `CompletionWindow`'s `hide_completed_vanquishes` (off).
    CompletionHideVanquishes,
    /// `CompletionWindow`'s `hide_unlocked_skills` ("Hide learnt skills", off).
    CompletionHideSkills,
    /// `CompletionWindow`'s `only_show_account_chars` ("This Account",
    /// on): off, the other accounts' characters are listed too.
    CompletionThisAccount,
    /// `CompletionWindow`'s `hide_account_unlocked_skills` ("Hide
    /// unlocked skills", off): the account's unlocked skills left out.
    CompletionHideUnlocked,
    /// `CompletionWindow`'s `hide_unlocked_achievements`
    /// ("Hide unlocked achievements", off).
    CompletionHideAchievements,
    /// (**OURS**, off): the Hall of Monuments fetch from
    /// `hom.guildwars2.com` (GWToolbox fetches always; an automatic fetch
    /// from another host gets its own switch, default off).
    CompletionHomFetch,
    /// `CompletionWindow`'s `show_as_list` ("View as
    /// list", on): off, the entries as an icon grid.
    CompletionShowAsList,
    /// `CompletionWindow`'s `hide_collected_hats`
    /// ("Hide collected hats", off).
    CompletionHideHats,
    /// `PartyStatisticsWindow`'s `show_abs_values` (on).
    SkillStatsAbsValues,
    /// `PartyStatisticsWindow`'s `show_perc_values` (on).
    SkillStatsPercValues,
    /// `PartyStatisticsWindow`'s `print_by_click` (on):
    /// Ctrl+click on a member sends its skill counts to team chat.
    SkillStatsClickPrint,
    /// GWToolbox `SkillMonitorWidget::Settings` the widget's switch (GWToolbox's `visible`, off)
    /// (`SkillMonitorWidget.cpp`).
    SkillMonitorWidget,
    /// GWToolbox `SkillMonitorWidget::Settings` `hide_in_outpost` (off) (`SkillMonitorWidget.cpp`
    /// 325).
    SkillMonitorHideOutpost,
    /// GWToolbox `SkillMonitorWidget::Settings` `show_non_party_members` (off)
    /// (`SkillMonitorWidget.cpp` 327).
    SkillMonitorAllies,
    /// GWToolbox `SkillMonitorWidget::Settings` `history_flip_direction` (off)
    /// (`SkillMonitorWidget.cpp` 329).
    SkillMonitorFlip,
    /// GWToolbox `SkillMonitorWidget::Settings` `overlay_party_window` (off)
    /// (`SkillMonitorWidget.cpp` 332).
    SkillMonitorOverlay,
    /// GWToolbox `SkillMonitorWidget::Settings` `user_offset` (-1), stored + 500
    /// (`SkillMonitorWidget.cpp` 335).
    SkillMonitorOffset,
    /// GWToolbox `SkillMonitorWidget::Settings` `cast_indicator_threshold` (1000 ms)
    /// (`SkillMonitorWidget.cpp` 340).
    SkillMonitorThreshold,
    /// GWToolbox `SkillMonitorWidget::Settings` `cast_indicator_height` (3 px)
    /// (`SkillMonitorWidget.cpp` 343).
    SkillMonitorIndicatorHeight,
    /// GWToolbox `SkillMonitorWidget::Settings` `cast_indicator_color` (`SkillMonitorWidget.cpp`
    /// 344).
    SkillMonitorIndicatorColour,
    /// GWToolbox `SkillMonitorWidget::Settings` `background` (`SkillMonitorWidget.cpp` 346).
    SkillMonitorBackground,
    /// GWToolbox `SkillMonitorWidget::Settings` `status_border_thickness` (2 px)
    /// (`SkillMonitorWidget.cpp` 349).
    SkillMonitorBorder,
    /// GWToolbox `SkillMonitorWidget::Settings` `status_color_completed` (`SkillMonitorWidget.cpp`
    /// 356).
    SkillMonitorCompleted,
    /// GWToolbox `SkillMonitorWidget::Settings` `status_color_casting` (`SkillMonitorWidget.cpp`
    /// 357).
    SkillMonitorCasting,
    /// GWToolbox `SkillMonitorWidget::Settings` `status_color_cancelled` (`SkillMonitorWidget.cpp`
    /// 358).
    SkillMonitorCancelled,
    /// GWToolbox `SkillMonitorWidget::Settings` `status_color_interrupted`
    /// (`SkillMonitorWidget.cpp` 359).
    SkillMonitorInterrupted,
    /// GWToolbox `SkillMonitorWidget::Settings` `history_length` (5) (`SkillMonitorWidget.cpp`
    /// 365).
    SkillMonitorLength,
    /// GWToolbox `SkillMonitorWidget::Settings` `history_timeout` (5000 ms)
    /// (`SkillMonitorWidget.cpp` 369).
    SkillMonitorTimeout,
    /// GWToolbox `SkillbarWidget::Settings` `display_effect_monitor` (off) (`SkillbarWidget.cpp`
    /// 468).
    SkillEffectMonitor,
    /// GWToolbox `SkillbarWidget::Settings` `effect_monitor_size` (20 px) (`SkillbarWidget.cpp`
    /// 470).
    SkillEffectSize,
    /// GWToolbox `SkillbarWidget::Settings` `effect_monitor_offset` (-100), stored + 200
    /// (`SkillbarWidget.cpp` 472).
    SkillEffectOffset,
    /// GWToolbox `SkillbarWidget::Settings` `effects_symmetric` (on; "above and below" for rows)
    /// (`SkillbarWidget.cpp` 475, 478).
    SkillEffectSymmetric,
    /// GWToolbox `SkillbarWidget::Settings` `display_multiple_effects` (off) (`SkillbarWidget.cpp`
    /// 480).
    SkillEffectMultiple,
    /// GWToolbox `SkillbarWidget::Settings` `effects_flip_order` (off) (`SkillbarWidget.cpp` 483).
    SkillEffectFlipOrder,
    /// GWToolbox `SkillbarWidget::Settings` `effect_text_color` (off) (`SkillbarWidget.cpp` 488).
    SkillEffectTextColour,
    /// GWToolbox `SkillbarWidget::Settings` `effect_progress_bar_color` (off) (`SkillbarWidget.cpp`
    /// 489).
    SkillEffectBarColour,
    /// GWToolbox `SkillbarWidget::Settings` `font_effects` (16 px) (`SkillbarWidget.cpp` 493).
    SkillEffectTextSize,
    /// GWToolbox `SkillbarWidget::Settings` `color_text_effects` (`SkillbarWidget.cpp` 495).
    SkillEffectColourText,
    /// GWToolbox `SkillbarWidget::Settings` `color_effect_background` (`SkillbarWidget.cpp` 497).
    SkillEffectColourBackground,
    /// GWToolbox `SkillbarWidget::Settings` `color_effect_progress` (`SkillbarWidget.cpp` 499).
    SkillEffectColourProgress,
    /// GWToolbox `SkillbarWidget::Settings` `color_effect_border` (`SkillbarWidget.cpp` 501).
    SkillEffectColourBorder,
    /// `SettingsWindow`'s `hide_when_entering_explorable` (off): the Options dialog closes on entering an explorable area.
    OptionsHideInExplorable,
    /// GWToolbox `ObserverPlayerWindow`'s `show_tracking` (on).
    ObsPlayerTracking,
    /// GWToolbox `ObserverPlayerWindow`'s `show_comparison` (on).
    ObsPlayerComparison,
    /// GWToolbox `ObserverPlayerWindow`'s `show_skills_used_on_self` (on).
    ObsPlayerOnSelf,
    /// GWToolbox `ObserverPlayerWindow`'s `show_attempts` (off).
    ObsPlayerAttempts,
    /// GWToolbox `ObserverPlayerWindow`'s `show_cancels` (on).
    ObsPlayerCancels,
    /// GWToolbox `ObserverPlayerWindow`'s `show_interrupts` (on).
    ObsPlayerInterrupts,
    /// GWToolbox `ObserverPlayerWindow`'s `show_finishes` (on).
    ObsPlayerFinishes,
    /// GWToolbox `ObserverPlayerWindow`'s `show_integrity` (off).
    ObsPlayerIntegrity,
    /// GWToolbox `ObserverPlayerWindow`'s `show_damage` (on).
    ObsPlayerDamage,
    /// GWToolbox `ObserverPlayerWindow`'s `show_damage_details` (on).
    ObsPlayerDamageDetails,
    /// GWToolbox `ObserverPartyWindow`'s `show_kills` (on, `ObserverPartyWindow.cpp` 617).
    ObsPartyKills,
    /// GWToolbox `ObserverPartyWindow`'s `show_deaths` (on, `ObserverPartyWindow.cpp` 621).
    ObsPartyDeaths,
    /// GWToolbox `ObserverPartyWindow`'s `show_kdr` (on, `ObserverPartyWindow.cpp` 625).
    ObsPartyKdr,
    /// GWToolbox `ObserverPartyWindow`'s `show_cancels` (on, `ObserverPartyWindow.cpp` 629).
    ObsPartyCancels,
    /// GWToolbox `ObserverPartyWindow`'s `show_interrupts` (on, `ObserverPartyWindow.cpp` 633).
    ObsPartyInterrupts,
    /// GWToolbox `ObserverPartyWindow`'s `show_knockdowns` (on, `ObserverPartyWindow.cpp` 637).
    ObsPartyKnockdowns,
    /// GWToolbox `ObserverPartyWindow`'s `show_received_party_attacks` (on, `ObserverPartyWindow.cpp` 640).
    ObsPartyAttacksReceived,
    /// GWToolbox `ObserverPartyWindow`'s `show_dealt_party_attacks` (on, `ObserverPartyWindow.cpp` 644).
    ObsPartyAttacksDealt,
    /// GWToolbox `ObserverPartyWindow`'s `show_received_party_crits` (on, `ObserverPartyWindow.cpp` 648).
    ObsPartyCritsReceived,
    /// GWToolbox `ObserverPartyWindow`'s `show_dealt_party_crits` (on, `ObserverPartyWindow.cpp` 652).
    ObsPartyCritsDealt,
    /// GWToolbox `ObserverPartyWindow`'s `show_received_party_skills` (on, `ObserverPartyWindow.cpp` 656).
    ObsPartySkillsReceived,
    /// GWToolbox `ObserverPartyWindow`'s `show_dealt_party_skills` (on, `ObserverPartyWindow.cpp` 661).
    ObsPartySkillsDealt,
    /// GWToolbox `ObserverPartyWindow`'s `show_skills_used` (on, `ObserverPartyWindow.cpp` 665).
    ObsPartySkillsUsed,
    /// GWToolbox `ObserverPartyWindow`'s `show_damage_dealt` (on, `ObserverPartyWindow.cpp` 669).
    ObsPartyDamageDealt,
    /// GWToolbox `ObserverPartyWindow`'s `show_damage_received` (on, `ObserverPartyWindow.cpp` 670).
    ObsPartyDamageReceived,
    /// GWToolbox `ObserverPartyWindow`'s `show_healing_dealt` (on, `ObserverPartyWindow.cpp` 671).
    ObsPartyHealingDealt,
    /// GWToolbox `ObserverPartyWindow`'s `show_healing_received` (on, `ObserverPartyWindow.cpp` 672).
    ObsPartyHealingReceived,
    /// GWToolbox's `current_tts_provider` ("TTS Service",
    /// `TextToSpeechModule.cpp` 1877): `web_feeds::tts::Provider`'s index,
    /// "`GWDevHub` TTS" (0) by default. Nothing is sent while NPC speech
    /// (`TtsDialogs`, off) is off.
    TtsProvider,
    /// The Market's purchase report after a "Whisper"
    /// (GWToolbox's `send_anonymous_gameplay_info`; on, as there).
    MarketPurchaseReport,
    /// The Completion window's hero portraits from
    /// GWToolbox's repository on GitHub (off: other hosts).
    CompletionHeroPortraits,
    /// `GameSettings::auto_open_locked_chest_with_key`
    /// (off; `crate::qol::auto_sends::chest_option`).
    AutoChestKey,
    /// `auto_open_locked_chest` (off): the lockpick.
    AutoChestLockpick,
    /// `drop_ua_on_cast` (off).
    DropUaOnCast,
    /// `auto_return_on_defeat` (off).
    AutoReturnOnDefeat,
    /// `auto_skip_cinematic` (off).
    AutoSkipCinematic,
    /// OURS: `Py4GW` Reforged runs when its folder is beside Eden (on; read at
    /// the start of a session, `eden-cli`'s `python`).
    Py4Gw,
    /// The Completion window shown (`crate::completion`;
    /// hidden as a window).
    CompletionWindow,
    /// `hide_completed_missions` and its siblings (off).
    CompletionHideDone,
    /// The Audio Settings window shown (hidden).
    AudioWindow,
    /// The Playstyle Restrictions window shown
    /// (`PlaystyleRestrictionsWindow`, hidden).
    PlaystyleWindow,
    /// Read NPC dialogs aloud (`crate::npc_speech`; Eden's
    /// master switch, off).
    TtsDialogs,
    /// `only_use_first_sentence` (on).
    TtsFirstSentence,
    /// `only_use_first_dialog` (off).
    TtsFirstDialog,
    /// `stop_speech_when_dialog_closed` (off).
    TtsStopOnClose,
    /// `play_tts_in_outposts` (on).
    TtsOutposts,
    /// `play_tts_in_explorable_areas` (on).
    TtsExplorable,
    /// `play_goodbye_messages` (on).
    TtsGoodbyes,
    /// `play_speech_bubbles_in_outpost` (on).
    TtsBubblesOutpost,
    /// `play_speech_bubbles_in_explorable` (off).
    TtsBubblesExplorable,
    /// `play_speech_bubbles_from_party_members` (off).
    TtsBubblesParty,
    /// `play_speech_from_non_friendly_npcs` (on).
    TtsNonFriendly,
    /// `npc_speech_bubble_range` (`Earshot`, 0..=2500 game units, a float
    /// held as its bits: `npc_speech::range_word`).
    TtsBubbleRange,
    /// `play_speech_from_race[Human]` (on), "Play speech from:".
    TtsRaceHuman,
    /// `play_speech_from_race[Charr]` (on).
    TtsRaceCharr,
    /// `play_speech_from_race[Norn]` (on).
    TtsRaceNorn,
    /// `play_speech_from_race[Asura]` (on).
    TtsRaceAsura,
    /// `play_speech_from_race[Tengu]` (on).
    TtsRaceTengu,
    /// `play_speech_from_race[Dwarf]` (on).
    TtsRaceDwarf,
    /// `play_speech_from_race[Centaur]` (on).
    TtsRaceCentaur,
    /// `play_speech_from_vendors` (on), "Play greetings from merchants and
    /// traders".
    TtsVendors,
    /// The quest path's terrain line is dashed (GWToolbox's
    /// `CustomLine::dotted`, `true` for toolbox lines; on).
    QuestPathDotted,
    /// The quest path's width, the float's bits (`QuestModule`'s
    /// `line_width`, 1 gwinch; `crate::maps::line_width`).
    QuestPathWidth,
    /// Its unit: on, pixels; off, gwinches (the default).
    QuestPathWidthPixels,
    /// The line's colour (`QuestModule::GetQuestLineColor` →
    /// `SymbolsRenderer::color_quest_line`, `0xFF22EF22`).
    QuestLineColour,
    /// `GameWorldRenderer`'s `render_max_distance`, game units
    /// (10..10000, 5000).
    QuestLineDistance,
    /// Its `fog_factor`, percent (0..100, 50).
    QuestLineFog,
    /// `occlude_behind_terrain` (off: the line draws over the
    /// world, `D3DRS_ZENABLE FALSE`).
    QuestLineOcclude,
    /// `ItemTooltipSettings::price_color`, the item tip's trader
    /// price section (`ColorItemBasic`).
    PriceColour,
    /// `ItemTooltipSettings::nicholas_color`, the item tip's Nicholas
    /// line (`ColorItemUnique`).
    NicholasColour,
    /// `GameWorldRenderer`'s `z_lift`, game units (0..200, 2).
    QuestLineLift,
    /// `FriendListWindow::show_my_status` (on): the friends
    /// window's status row ("You are: Online").
    FriendsShowMyStatus,
    /// `FriendListWindow::outpost_show_as` in an outpost: 0
    /// Window, 1 Widget (no title bar or background), 2 Hidden (**OURS**
    /// default 0: the client's window; GWToolbox's own list defaults to its
    /// widget).
    FriendsOutpostShowAs,
    /// …`FriendListWindow::explorable_show_as` in an explorable area.
    FriendsExplorableShowAs,
    /// `FriendListWindow::lock_size_as_widget` (on): no
    /// resize while a widget.
    FriendsLockSize,
    /// …`FriendListWindow::lock_move_as_widget` (off): no move while a widget.
    FriendsLockMove,
    /// …`FriendListWindow::hover_background_color` (`0x33999999`): the row
    /// under the pointer's backing while a widget.
    FriendsHoverColour,
    /// `FriendListWindow`'s
    /// `add_offline_players_to_friends` ("Temporarily add offline players you
    /// whisper as friends", on, GWToolbox's default; it adds and removes
    /// friends on the account server by
    /// itself).
    FriendsAddOfflineWhispered,
    /// `BondsWidget::Settings::low_attribute_overlay`
    /// (`BondsWidget.h` 27, `ARGB(76, 0, 0, 0)`).
    BondsLowAttributeOverlay,
    /// `ChatSettings::timestamps_color` (`ChatSettings.cpp`
    /// 558-560 → GWCA `SetTimestampsColor`); default the client's timestamp
    /// colour (`0xC8FFFFFF`).
    ChatTimestampColour,
    /// `ChatCommands::Settings::default_title_id`, `/title`'s
    /// fallback (`Lightbringer`; `0xfffe` keep, `0xffff` remove).
    TitleCommandDefault,
    /// `ChatSettings`' chat colours (`ChatSettings.cpp` 506-513 via GWCA `SetSenderColor` /
    /// `SetMessageColor`), each channel's sender and message colour; default the client's.
    ChatSenderLocal,
    /// The Local (`CHANNEL_ALL`) row's message colour.
    ChatMessageLocal,
    /// The Guild row's sender colour.
    ChatSenderGuild,
    /// The Guild row's message colour.
    ChatMessageGuild,
    /// The Team (`CHANNEL_GROUP`) row's sender colour.
    ChatSenderTeam,
    /// The Team (`CHANNEL_GROUP`) row's message colour.
    ChatMessageTeam,
    /// The Trade row's sender colour.
    ChatSenderTrade,
    /// The Trade row's message colour.
    ChatMessageTrade,
    /// The Alliance row's sender colour.
    ChatSenderAlliance,
    /// The Alliance row's message colour.
    ChatMessageAlliance,
    /// The Whispers row's sender colour.
    ChatSenderWhispers,
    /// The Whispers row's message colour.
    ChatMessageWhispers,
    /// The Emotes row's sender colour.
    ChatSenderEmotes,
    /// The Emotes row's message colour.
    ChatMessageEmotes,
    /// The Other (`CHANNEL_GLOBAL`) row's sender colour.
    ChatSenderOther,
    /// The Other (`CHANNEL_GLOBAL`) row's message colour.
    ChatMessageOther,
    /// The chat token colours (`ChatSettings.cpp` 33-52, the `@Name` colours); default the client's
    /// (`eden_text::markup::NAMED_COLOURS`).
    ChatTokenCinName,
    /// The `@ItemCommon` token's colour.
    ChatTokenItemCommon,
    /// The `@ItemEnhance` token's colour.
    ChatTokenItemEnhance,
    /// The `@ItemUncommon` token's colour.
    ChatTokenItemUncommon,
    /// The `@ItemRare` token's colour.
    ChatTokenItemRare,
    /// The `@ItemUnique` token's colour.
    ChatTokenItemUnique,
    /// The `@ItemUniquePvp` token's colour.
    ChatTokenItemUniquePvp,
    /// The `@ItemDull` token's colour.
    ChatTokenItemDull,
    /// The `@ItemBasic` token's colour.
    ChatTokenItemBasic,
    /// The `@ItemBonus` token's colour.
    ChatTokenItemBonus,
    /// The `@ItemAssign` token's colour.
    ChatTokenItemAssign,
    /// The `@ItemCustom` token's colour.
    ChatTokenItemCustom,
    /// The `@ItemRestrict` token's colour.
    ChatTokenItemRestrict,
    /// The `@ItemSell` token's colour.
    ChatTokenItemSell,
    /// The `@Label` token's colour.
    ChatTokenLabel,
    /// The `@Quest` token's colour.
    ChatTokenQuest,
    /// The `@SkillDull` token's colour.
    ChatTokenSkillDull,
    /// The `@Warning` token's colour.
    ChatTokenWarning,
    /// `ClockWidget::Settings::font_size`, px (48).
    ClockWidgetTextSize,
    /// The Clock widget's place, device px (GWToolbox's layout
    /// file); a width or height of 0 is the first use.
    ClockWidgetX,
    /// See [`Self::ClockWidgetX`].
    ClockWidgetY,
    /// See [`Self::ClockWidgetX`].
    ClockWidgetW,
    /// See [`Self::ClockWidgetX`].
    ClockWidgetH,
    /// OURS, beyond the client: the world's render scale in
    /// percent of the window, [`RENDER_SCALES`](super::RENDER_SCALES) (`eden_render::render_scale`;
    /// 100, off).
    RenderScale,
    // Append above this line
    // GWToolbox's `ToastNotifications::Settings`
    // (`ToastNotifications.h` 23–48; `crate::qol::toast`).
    /// `show_notifications_when_focussed` (off).
    ToastWhenFocused,
    /// `show_notifications_when_in_background` (on).
    ToastWhenBackground,
    /// `show_notifications_when_minimised` (on).
    ToastWhenMinimised,
    /// `show_notifications_when_in_outpost` (on).
    ToastInOutpost,
    /// `show_notifications_when_in_explorable` (on).
    ToastInExplorable,
    /// `show_notifications_on_whisper` (on).
    ToastWhisper,
    /// `show_notifications_on_guild_chat` (off).
    ToastGuild,
    /// `show_notifications_on_ally_chat` (off).
    ToastAlliance,
    /// `show_notifications_on_team_chat` (off).
    ToastTeam,
    /// `show_notifications_on_last_to_ready` (off).
    ToastLastToReady,
    /// `show_notifications_on_invite` (off).
    ToastInvite,
    /// `show_notifications_on_everyone_ready` (off).
    ToastEveryoneReady,
    /// `show_notifications_on_self_resurrected` (off).
    ToastResurrected,
    /// `flash_window_on_whisper` (on).
    FlashWhisper,
    /// `flash_window_on_guild_chat` (off).
    FlashGuild,
    /// `flash_window_on_ally_chat` (off).
    FlashAlliance,
    /// `flash_window_on_team_chat` (off).
    FlashTeam,
    /// `flash_window_on_last_to_ready` (off).
    FlashLastToReady,
    /// `flash_window_on_invite` (off).
    FlashInvite,
    /// `flash_window_on_everyone_ready` (off).
    FlashEveryoneReady,
    /// `flash_window_on_self_resurrected` (off).
    FlashResurrected,
    /// `change_title_on_notification` (off).
    ToastChangeTitle,
    // Append above this line
    // append new rows above this line
    /// `EDEN_SHADOW_SIZE`, each dynamic shadow cascade's side in
    /// texels: [`SHADOW_SIZE_4096`](super::SHADOW_SIZE_4096) (default) or [`SHADOW_SIZE_2048`](super::SHADOW_SIZE_2048) (OURS).
    ShadowSize,
    /// GWToolbox's `/fps` cap (`CmdFps`): `0` none, else 15-400
    /// frames a second, replacing the Frame Limiter while set
    /// (`eden_platform::set_frame_cap`).
    FrameCap,
    // Append above this line
    // `crate::weather::WeatherRows`.
    /// The weather's master switch (OURS, off).
    Weather,
    /// `WeatherModule`'s automatic weather (`auto_weather`, off).
    WeatherAuto,
    /// The shortest gap between automatic rolls, minutes (GWToolbox 2).
    WeatherChangeMin,
    /// The longest gap, minutes (GWToolbox 5).
    WeatherChangeMax,
    /// The Fog condition offered (GWToolbox: disabled).
    WeatherFog,
    /// The Sandstorm condition offered (GWToolbox: disabled).
    WeatherSandstorm,
    /// The air's fog as a froxel volume (OURS, default off;
    /// unsupported or off: the analytic fog pass).
    WeatherVolumetric,
    /// While a condition shows, the map's own rain and snow stop
    /// (GWToolbox's `hide_game_weather`: on).
    WeatherHideMapOwn,
    /// `EDEN_AO_HALF`, the AO at half resolution (OURS, default on).
    AoHalf,
    /// `EDEN_PROBE`, the reflection probe's cube (OURS,
    /// default off).
    ReflectionProbe,
    /// `EDEN_SHADOW_AGENT_CUT`, the far agents' sun-shadow cut
    /// (on).
    AgentShadowCut,
    /// `Pcons`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutPcons,
    /// `Hotkeys`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutHotkeys,
    /// `Builds`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutBuilds,
    /// `HeroBuilds`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutHeroBuilds,
    /// `Travel`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutTravel,
    /// `Notepad`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutNotepad,
    /// `Objectives`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutObjectives,
    /// `DailyQuests`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutDailyQuests,
    /// `AccountInv`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutAccountInv,
    /// `Completion`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutCompletion,
    /// `DropTracker`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutDropTracker,
    /// `Enemies`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutEnemies,
    /// `ObserverExport`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutObserverExport,
    /// `ObserverParties`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutObserverParties,
    /// `ObserverPlayer`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutObserverPlayer,
    /// `ObserverTarget`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutObserverTarget,
    /// `TargetInfo`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutTargetInfo,
    /// `Info`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutInfo,
    /// `PartySearch`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutPartySearch,
    /// `PartyStats`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutPartyStats,
    /// `Reroll`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutReroll,
    /// The Armory's "Show breakout button" (off).
    BreakoutArmory,
    /// `Trade`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutTrade,
    /// `Damage`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutDamage,
    /// `Settings`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutSettings,
    /// `Market`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutMarket,
    /// `MaterialPrices`'s "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutMaterialPrices,
    /// The Health widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutHealth,
    /// The Distance widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutDistance,
    /// The Corpses widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutCorpses,
    /// The `ServerInfo` widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutServerInfo,
    /// The Clock widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutClock,
    /// The Timer widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutTimer,
    /// The Latency widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutLatency,
    /// The Vanquish widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutVanquish,
    /// The Favor widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutFavor,
    /// The `TitleTracker` widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutTitleTracker,
    /// The Alcohol widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutAlcohol,
    /// The Bonds widget's "Show breakout button"
    /// (GWToolbox's `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutBonds,
    /// GWToolbox's `BountyKillTrackerWidget` shown
    /// (`ToolboxUIElement::visible`: off).
    BountyKillTracker,
    /// Its "Text size" (`BountyKillTrackerWidget::Settings::font_size`, 18;
    /// the load clamps it to 16..=48), device px ([`BOUNTY_TEXT_PX`](super::BOUNTY_TEXT_PX)).
    BountyKillTextSize,
    /// Its "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutBountyKills,
    /// Its "Text color" (`Settings::color_text`, white),
    /// `0xAARRGGBB` (`crate::qol::colour`).
    BountyKillColourText,
    /// Its "Text shadow" (`BountyKillTrackerWidget::color_text_shadow`, black;
    /// alpha 0: none).
    BountyKillColourShadow,
    /// Its "Background" (`BountyKillTrackerWidget::color_background`,
    /// `ARGB(128, 0, 0, 0)`; alpha 0: none).
    BountyKillColourBackground,
    /// GWToolbox's `PacketLoggerWindow` shown
    /// (`ToolboxUIElement::visible`: off).
    PacketLoggerWindow,
    /// Its "Show in main window" (`show_menubutton`: off).
    MainShowPacketLogger,
    /// Its "Show breakout button" (`show_breakout_button`: off).
    BreakoutPacketLogger,
    /// `Settings::timestamp_type` (0 none, 1 local, 2 instance;
    /// none).
    PacketLoggerTimestamp,
    /// `Settings::timestamp_show_hours` (on).
    PacketLoggerShowHours,
    /// `Settings::timestamp_show_minutes` (on).
    PacketLoggerShowMinutes,
    /// `Settings::timestamp_show_seconds` (on).
    PacketLoggerShowSeconds,
    /// `Settings::timestamp_show_milliseconds` (on).
    PacketLoggerShowMillis,
    /// GWToolbox's `StringDecoderWindow` shown
    /// (`ToolboxUIElement::visible`: off).
    StringDecoderWindow,
    /// Its "Show in main window" (`show_menubutton`: off).
    MainShowStringDecoder,
    /// Its "Show breakout button" (`show_breakout_button`: off).
    BreakoutStringDecoder,
    /// GWToolbox's `PerformanceWindow` shown
    /// (`ToolboxUIElement::visible`: off).
    PerformanceWindow,
    /// Its "Show in main window" (`show_menubutton`: off).
    MainShowPerformance,
    /// Its "Show breakout button" (`show_breakout_button`: off).
    BreakoutPerformance,
    /// `Settings::slow_threshold_us` (1000; at least 0).
    PerformanceSlowThreshold,
    /// `Settings::stream_to_csv` (off).
    PerformanceStreamCsv,
    /// GWToolbox's `SkillListingWindow` shown
    /// (`ToolboxUIElement::visible`: off).
    SkillListWindow,
    /// Its "Show in main window" (`show_menubutton`: off).
    MainShowSkillList,
    /// Its "Show breakout button" (`show_breakout_button`: off).
    BreakoutSkillList,
    /// GWToolbox's `DoorMonitorWindow` shown
    /// (`ToolboxUIElement::visible`: off).
    DoorMonitorWindow,
    /// Its "Show in main window" (`show_menubutton`: off).
    MainShowDoorMonitor,
    /// Its "Show breakout button" (`show_breakout_button`: off).
    BreakoutDoorMonitor,
    /// GWToolbox's `GuildWarsPreferencesWindow` shown
    /// (`ToolboxUIElement::visible`: off).
    GamePreferencesWindow,
    /// Its "Show in main window" (`show_menubutton`: off).
    MainShowGamePreferences,
    /// Its "Show breakout button" (`show_breakout_button`: off).
    BreakoutGamePreferences,
    /// (**OURS**): the wheel zooms the world
    /// map between the client's two states (on); off, it pans as the
    /// client's.
    WorldMapWheelZoom,
    /// (**OURS**): `EDEN_SHADOW_FAR_HALF`,
    /// the dynamic shadow's cascades after the first at half resolution
    /// (off; `eden_render::shadow::settings::ShadowSettings::far_half`).
    ShadowFarHalf,
    /// (**OURS**): `EDEN_SHADOW_TRANSMIT`, translucent
    /// casters tint the dynamic sun shadow (off: a plain one, cut at
    /// their texels; the client gives them none).
    ShadowTransmit,
    /// (**OURS**): `EDEN_CONTACT`, the dynamic sun shadow's
    /// screen-space contact shadows.
    ContactShadows,
    /// (**OURS**, on): `EDEN_WATER_DEPTH`, the water covers its bed by depth,
    /// begins softly at the shore, and throws light patterns on the ground
    /// under it.
    WaterDepth,
    /// (**OURS**, off): `EDEN_SNOW_GLINT`, ice crystals flash in the sun on
    /// the weather's snow.
    SnowGlint,
    /// GWToolbox's Agent Appearance window
    /// (`AgentAppearanceWindow.cpp`, off): the rules the compass colours by.
    AgentAppearanceWindow,
    /// The health bars over characters, percent of the client's width
    /// ([`crate::char_bar::BarSize`]; **OURS**, 100).
    HealthBarWidth,
    /// And of its height.
    HealthBarHeight,
    /// GWToolbox's "Show 'Active' checkbox in
    /// header" (`show_active_in_header`, `HotkeysWindow.cpp` 484, off).
    HotkeysActiveInHeader,
    /// "Show 'Run' button in header" (`show_run_in_header`,
    /// `HotkeysWindow.cpp` 485, off).
    HotkeysRunInHeader,
    /// The Agent Appearance window's defaults
    /// block (`AgentAppearanceWindow.cpp` 714-731; GWToolbox's defaults in
    /// `qol::agent_appearance::defaults`): "Default Size" (`size_default`).
    AppearanceDefaultSize,
    /// "Default Shape" (`default_shape`, `Shape_e`'s number).
    AppearanceDefaultShape,
    /// "Default Color" (`color_default`, ARGB).
    AppearanceDefaultColour,
    /// "Agent Border thickness" (`agent_border_thickness`).
    AppearanceAgentBorder,
    /// "Target Border thickness" (`target_border_thickness`).
    AppearanceTargetBorder,
    /// "Agent modifier" (`color_agent_modifier`, ARGB).
    AppearanceAgentModifier,
    /// "Agent damaged modifier" (`color_agent_damaged_modifier`, ARGB).
    AppearanceDamagedModifier,
    /// The default circle's "Filled" (`default_circle_filled`, f286acaf6).
    AppearanceCircleFilled,
    /// The default circle's "Line thickness" (`default_circle_line_thickness`).
    AppearanceCircleLine,
    /// The Playstyle Restrictions window's
    /// "Enforce this profile" (`Settings::enforce`; off, see `specs.rs`).
    PlaystyleEnforce,
    /// GWToolbox's "Camera movement smoothing"
    /// (`CameraUnlockModule` `camera_smoothing`, off) on the free camera.
    FreeCamSmoothing,
    /// GWToolbox's "Camera speed multiplier" (`rotation_speed_multiplier`,
    /// 1.00x), a percent: the mouse drag's turn speed times it.
    CameraRotationMultiplier,
    /// GWToolbox's "Disable camera smoothing with controller"
    /// (`GameSettings.cpp` 1905, off): no follow-camera smoothing while the
    /// client's gamepad mode is on.
    CameraNoSmoothingPad,
    /// GWToolbox's Faction Leaderboard window
    /// (`FactionLeaderboardWindow.cpp`, off).
    FactionLeaderboardWindow,
    /// GWToolbox's Skill Range Rings module on
    /// (an optional module, off by default; `crate::skill_rings`).
    SkillRingsEnabled,
    /// …"Show AoE ring at your current target" (`aoe_at_target`, on).
    SkillRingsAtTarget,
    /// …"Maximum render distance" (`render_max_distance`, 7000).
    SkillRingsDistance,
    /// …"Ring thickness" (`ring_thickness`, 24).
    SkillRingsThickness,
    /// …"Opacity" (`opacity`, 0.7), a percent.
    SkillRingsOpacity,
    /// …"Height lift" (`z_lift`, 5).
    SkillRingsLift,
    /// …"AoE radius" (`color_aoe`).
    SkillRingsAoeColour,
    /// …"Earshot (shouts, chants)" (`color_earshot`).
    SkillRingsEarshotColour,
    /// …"Constant effect (spirit range)" (`color_effect`).
    SkillRingsEffectColour,
    /// GWToolbox's Danger Rings module on (an optional
    /// module, off by default; `crate::danger_rings`).
    DangerRingsEnabled,
    /// …"Maximum render distance" (`render_max_distance`, 5000).
    DangerRingsDistance,
    /// …"Ring thickness" (`ring_thickness`, 40).
    DangerRingsThickness,
    /// …"Rim opacity" (`rim_opacity`, 0.9), a percent.
    DangerRingsRimOpacity,
    /// …"Fill opacity" (`fill_opacity`, 0.15), a percent.
    DangerRingsFillOpacity,
    /// …"Height lift" (`z_lift`, 5).
    DangerRingsLift,
    /// …"Pulse speed" (`pulse_speed`, 1.2 Hz), hundredths of a hertz.
    DangerRingsPulse,
    /// GWToolbox's Loot Beacons module on (an optional
    /// module, off by default; `crate::loot_beacons`).
    LootBeaconsEnabled,
    /// …"White items" (`rarity_white`, off).
    LootBeaconsWhite,
    /// …"Blue items" (`rarity_blue`, off).
    LootBeaconsBlue,
    /// …"Purple items" (`rarity_purple`, on).
    LootBeaconsPurple,
    /// …"Gold items" (`rarity_gold`, on).
    LootBeaconsGold,
    /// …"Green items" (`rarity_green`, on).
    LootBeaconsGreen,
    /// …"Show beacons on items reserved for other party members"
    /// (`show_reserved_for_others`, off).
    LootBeaconsReserved,
    /// …"Beam height" (`beam_height`, 225).
    LootBeaconsBeamHeight,
    /// …"Beacon by gold value", the low tier on (`value_low`, on).
    LootBeaconsValueLow,
    /// …its threshold (1000 gold).
    LootBeaconsValueLowThreshold,
    /// …its colour (orange, alpha 50).
    LootBeaconsValueLowColour,
    /// …the high tier on (`value_high`, on).
    LootBeaconsValueHigh,
    /// …its threshold (15000 gold).
    LootBeaconsValueHighThreshold,
    /// …its colour (orange, alpha 170).
    LootBeaconsValueHighColour,
    /// `salvage_rare_mats` (off): Salvage All
    /// takes rare materials.
    SalvageRareMats,
    /// …`salvage_nicholas_items` (on): Salvage All takes the items Nicholas
    /// the Traveler collects.
    SalvageNicholasItems,
    /// …`identify_greens` (on): Identify All takes green items.
    IdentifyGreens,
    /// `auto_url` (on): outgoing URLs become
    /// template links (`qol::auto_url`).
    ChatAutoUrl,
    /// …`chat_window_font_id_index` (0 Default, 1 Large, 2 Larger, 3
    /// Largest): the chat log's font (the `eden-ui` chat log's `FONT_STYLES`).
    ChatFontSize,
    // append new rows above this line
    /// `BondsWidget`'s per-bond `enabled`
    /// (`bond_enabled_<id>`), one bit per `qol::bonds::BONDS` row.
    BondsEnabled,
    /// `BondsWidget`'s `click_to_cast` (on): a click on an empty bond
    /// cell casts that bond on that member.
    BondsClickCast,
    /// `PingsLinesRenderer`'s
    /// `color_shadowstep_mark` (`Marker::color`, `ARGB(200, 128, 0, 128)`):
    /// the marker on the shadow-step spot.
    MinimapShadowStepMarkColour,
    /// …`color_shadowstep_line` (`ARGB(155, 128, 0, 128)`): the mark to
    /// the player, and the Recall line.
    MinimapShadowStepLineColour,
    /// …`color_shadowstep_line_maxrange` (`ARGB(255, 255, 0, 128)`): the
    /// Recall line near compass range.
    MinimapShadowStepLineMaxColour,
    /// …`maxrange_interp_begin` (0.85), permille of compass range.
    MinimapMaxRangeBegin,
    /// …`maxrange_interp_end` (0.95), permille.
    MinimapMaxRangeEnd,
    /// `PartyDamage`'s "Show on top of health
    /// bars" (`overlay_party_window`, off).
    DamageOverlayParty,
    /// …"Party window offset" (`user_offset`, 0), stored biased
    /// (`crate::party_damage::OFFSET_BIAS`).
    DamageOffset,
    /// "Show Condition DPS"
    /// (`show_condition_dps`, off).
    DamageShowConditionDps,
    /// GWToolbox's "Hero Flag Circles" colour
    /// (`CustomRenderer::color_hero_flags_`, `0xFF666677`).
    MinimapHeroFlagColour,
    /// …their thickness, tenths of a px (`hero_flag_line_thickness_`, 1.0).
    MinimapHeroFlagThickness,
    /// …"Hero flagging" "Background" (`hero_flag_controls_background`, 0):
    /// behind the compass's hero-command row.
    MinimapHeroControlsBackground,
    /// …"Terrain" "Background" (`color_mapbackground`, 0): the disc behind
    /// the pathing map when it replaces the terrain.
    MinimapBackgroundColour,
    /// `Minimap`'s "Show hidden NPCs"
    /// (`AgentAppearanceWindow::show_hidden_npcs`, off).
    MinimapShowHiddenNpcs,
    /// …"Reduce agent ping spam" (`PingsLinesRenderer::reduce_ping_spam`,
    /// off).
    MinimapReducePingSpam,
    /// The compass's "Draw" key
    /// (`crate::maps::compass::click_keys`, None).
    MinimapDrawKey,
    /// …"Target" (Ctrl).
    MinimapTargetKey,
    /// …"`MoveTo`" (Alt).
    MinimapMoveToKey,
    /// …"Target gadgets" (`target_gadgets_on_ctrl_click`, off).
    MinimapTargetGadgets,
    /// `ObserverModule`'s "Trim henchman names"
    /// (`trim_hench_names`, off).
    ObserverTrimHench,
    /// `ObserverExportWindow`'s "Match Type" (`Settings::match_type`): 0
    /// none, else `qol::observer_export::MATCH_TYPES[n - 1]`.
    ObserverMatchType,
    /// …its "MAT Round" (`Settings::mat_round`): 0 none, else
    /// `qol::observer_export::MAT_ROUNDS[n - 1]`.
    ObserverMatRound,
    /// …its "Match Date" (`Settings::match_date`): `YYYYMMDD`, 0 today
    /// (`LoadSettings`).
    ObserverMatchDate,
    /// `QuestModule`'s "Show paths to all quests" (`show_paths_to_all_quests`,
    /// off).
    QuestPathAllQuests,
    /// `BondsWidget`'s "Show on top of health bars" (`overlay_party_window`,
    /// off).
    BondsOverlayParty,
    /// `BondsWidget`'s "Show weapon spells" (`show_weapon_spells`, off).
    BondsWeaponSpells,
    /// The Current Playbook widget shown (`PlaybookWidget`, a widget: off).
    PlaybookWidget,
    /// …"Show widget even if no playbook is enabled" (`show_when_no_playbook`, off).
    PlaybookShowEmpty,
    /// …"Text size" (`text_size`, 18), device px ([`BOUNTY_TEXT_PX`](super::BOUNTY_TEXT_PX)'s range).
    PlaybookTextSize,
    /// …"Text color" (`text_color`, white), `0xAARRGGBB`.
    PlaybookTextColour,
    /// …"Show distance" (`show_distance`, off).
    PlaybookShowDistance,
    /// …"Show playbooks button" (`show_playbooks_button`, off).
    PlaybookShowButton,
    /// The Playbooks window shown (`PlaybooksWindow`, off).
    PlaybooksWindow,
    /// "Draw playbooks on": "Minimap" (`draw_on_minimap`, on), the compass.
    PlaybookDrawMinimap,
    /// …"Mission Map" (`draw_on_mission_map`, off).
    PlaybookDrawMissionMap,
    /// …"World Map" (`draw_on_world_map`, off; also the world map panel's
    /// "Show playbooks").
    PlaybookDrawWorldMap,
    /// …"Game World" (`draw_in_world`, on), on the ground.
    PlaybookDrawWorld,
    /// `EffectsMonitorWidget`'s "Text color" (`color_text_effects`, white),
    /// `0xAARRGGBB`.
    EffectsColourText,
    /// …"Text shadow" (`color_text_shadow`, black; alpha 0: none).
    EffectsColourShadow,
    /// …"Effect duration background" (`color_background`, `ARGB(128, 0, 0,
    /// 0)`; alpha 0: none).
    EffectsColourBackground,
    /// `FavorTracker`'s "Text size" (`text_size`, 24 px).
    FavorTextSize,
    /// `InventoryOverlayWidget`'s "Show overlay in outpost" (on).
    ItemOverlayOutpost,
    /// …"Show overlay explorable" (on).
    ItemOverlayExplorable,
    /// `TimerWidget`'s spirit timers (`spirit_effects_enabled`): Edge of
    /// Extinction (on).
    TimerSpiritEoe,
    /// …Quickening Zephyr (on).
    TimerSpiritQz,
    /// …Famine (off).
    TimerSpiritFamine,
    /// …Symbiosis (off).
    TimerSpiritSymbiosis,
    /// …Winnowing (off).
    TimerSpiritWinnowing,
    /// …Union (off).
    TimerSpiritUnion,
    /// …Shelter (off).
    TimerSpiritShelter,
    /// …Displacement (off).
    TimerSpiritDisplacement,
    /// …Life (off).
    TimerSpiritLife,
    /// …Recuperation (off).
    TimerSpiritRecuperation,
    /// …Winds (off).
    TimerSpiritWinds,
    /// …Frozen Soil (off).
    TimerSpiritFrozenSoil,
    /// `PartySearchWindow`'s in-window type boxes (`display_party_types`,
    /// `{true, true, true, false, true, true}`): bit `i` the type `i`.
    PartySearchShown,
    /// `RerollWindow`'s "Return to original
    /// character on fail" (`return_on_fail`, off).
    RerollReturnOnFail,
    /// `ObserverPartyWindow`'s "Show player
    /// number (#)" (`show_player_number`, on).
    ObsPartyPlayerNumber,
    /// …"Show professions (Prf)" (`show_profession`, on).
    ObsPartyProfession,
    /// …"Show max HP" (`show_max_hp`, off).
    ObsPartyMaxHp,
    /// …"Show Player Guild Tags"
    /// (`show_player_guild_tag`, on).
    ObsPartyGuildTag,
    /// …"Show Player Guild Rating" (`show_player_guild_rating`, off).
    ObsPartyGuildRating,
    /// …"Show Player Guild Rank" (`show_player_guild_rank`, off).
    ObsPartyGuildRank,
    // append new rows above this line
    // `crate::weather::WeatherRows::others` and
    // `chances` (GWToolbox `WeatherModule.cpp` 1411, 1577).
    /// The Heavy Rain condition offered (`enabled`, on).
    WeatherHeavyRain,
    /// The Light Rain condition offered (`enabled`, on).
    WeatherLightRain,
    /// The Snow condition offered (`enabled`, on).
    WeatherSnow,
    /// The Ashfall condition offered (`enabled`, on).
    WeatherAshfall,
    /// The Blizzard condition offered (`enabled`, on).
    WeatherBlizzard,
    /// Temperate's Light Rain chance per automatic roll, tenths of a percent
    /// (1.0 %).
    WeatherChanceTemperateLightRain,
    /// Temperate's Heavy Rain chance per automatic roll, tenths of a percent
    /// (0.5 %).
    WeatherChanceTemperateHeavyRain,
    /// Temperate's Fog chance per automatic roll, tenths of a percent
    /// (0.2 %).
    WeatherChanceTemperateFog,
    /// Tropical's Heavy Rain chance per automatic roll, tenths of a percent
    /// (2.0 %).
    WeatherChanceTropicalHeavyRain,
    /// Tropical's Light Rain chance per automatic roll, tenths of a percent
    /// (1.0 %).
    WeatherChanceTropicalLightRain,
    /// Tropical's Fog chance per automatic roll, tenths of a percent
    /// (0.5 %).
    WeatherChanceTropicalFog,
    /// Arid's Light Rain chance per automatic roll, tenths of a percent
    /// (1.0 %).
    WeatherChanceAridLightRain,
    /// Desertous's Light Rain chance per automatic roll, tenths of a percent
    /// (0.5 %).
    WeatherChanceDesertousLightRain,
    /// Desertous's Sandstorm chance per automatic roll, tenths of a percent
    /// (1.5 %).
    WeatherChanceDesertousSandstorm,
    /// Mountainous's Snow chance per automatic roll, tenths of a percent
    /// (4.0 %).
    WeatherChanceMountainousSnow,
    /// Mountainous's Blizzard chance per automatic roll, tenths of a percent
    /// (1.5 %).
    WeatherChanceMountainousBlizzard,
    /// Volcanic's Ashfall chance per automatic roll, tenths of a percent
    /// (4.0 %).
    WeatherChanceVolcanicAshfall,
    /// Volcanic's Fog chance per automatic roll, tenths of a percent
    /// (0.5 %).
    WeatherChanceVolcanicFog,
    /// The forced climate (GWToolbox's per-climate
    /// tickbox): 0 none, else `crate::weather::climate_row`'s.
    WeatherClimate,
    /// GWToolbox's weather settings as a window
    /// (OURS: GWToolbox draws them in its settings window), hidden.
    WeatherWindow,
    /// `PconsWindow::Settings::show_enabled_status_in_title`
    /// (on): a tick or cross on the collapsed Pcons window's caption.
    PconsTitleStatus,
    /// `PconAlcohol::suppress_drunk_text` (off): the drunk and
    /// lunar speech bubbles not shown (`crate::pcons::suppress`).
    PconsHideDrunkText,
    /// `PconAlcohol::suppress_air_of_superiority_text` (off).
    PconsHideAirText,
    /// `PconAlcohol::suppress_drunk_emotes` (off): your drunk
    /// emotes not played.
    PconsHideDrunkEmotes,
    /// `PconAlcohol::suppress_drunk_effect` (off): a drink's message
    /// reaches the post-process override as sober (amount 0: the override
    /// reverts), so no drunk blur, tint or distortion.
    PconsHideDrunkEffect,
    /// The refill-only items enabled, a [`crate::pcons::Refiller::bit`]
    /// mask (no row: the Pcons window's icons set it; off each).
    PconsRefillersEnabled,
    /// `CustomRenderer::color` (`color_custom_markers`, white): a custom
    /// marker's colour when its own has no alpha, on the compass and on the
    /// ground.
    MinimapMarkerColour,
    /// GWToolbox's `cam_speed` (1000, world units a second): the free
    /// camera's speed rule scales by it over 1000.
    FreeCamSpeed,
    /// GWToolbox's `cam_max_distance` (900, 25-5000): the camera's
    /// farthest distance.
    CameraMaxDistance,
    /// GWToolbox's `draw_navmesh_overlay` (off): the navmesh's edges on
    /// the ground near the player (`crate::navmesh_overlay`).
    NavmeshOverlay,
    /// `navmesh_sample_spacing` (5, 1..100 game units).
    NavmeshSampleSpacing,
    /// `navmesh_wall_color` (`0xC0FF3030`).
    NavmeshWallColour,
    /// `navmesh_wall_color_hi` (`0xC0FF30FF`).
    NavmeshWallColourHi,
    /// `navmesh_connection_color` (`0x6030FF30`).
    NavmeshConnectionColour,
    /// `navmesh_connection_color_hi` (`0x6030C0FF`).
    NavmeshConnectionColourHi,
    /// `navmesh_world_map_line_width`'s value, the float's bits (1 pixel).
    NavmeshWorldWidth,
    /// Its unit: on, pixels (the default); off, gwinches.
    NavmeshWorldWidthPixels,
    /// `FavorTracker::Settings::text_color` (white): the overlay's text.
    FavorTextColour,
    /// `FavorTracker::Settings::enabled` (on): `/favor` sent every 30 s,
    /// its answer hidden (`crate::favor::Poll`).
    FavorAutoCheck,
    /// `play_sound_on_favor` (off): a sound when favor starts.
    FavorSound,
    /// `favor_sound_file_id` (`crate::favor::DEFAULT_SOUND_FILE`).
    FavorSoundFile,
    /// `DropTrackerWindow::Settings::icon_size` (48, 0..=64 units; 0: no
    /// icons): the drop table's item icons.
    DropTrackerIconSize,
    /// `DailyQuests::Settings::nicholas_withdraw_gott_count` (5): the
    /// Nicholas menu's withdraw.
    DailyNicholasGotts,
    /// `InventorySorting::Settings::sort_equipment_pack` (off): Sort
    /// Inventory takes the equipment pack too.
    SortEquipmentPack,
    /// `ToolboxSettings::clamp_windows_to_screen` (off): each frame every
    /// open toolbox window is kept on the screen, back at its own place once
    /// that fits again.
    ToolboxClampWindows,
    /// `hide_on_loading_screen` (off): the toolbox windows stay under the
    /// loading screen; off, they are drawn over it.
    ToolboxHideOnLoading,
    /// `show_close_in_outpost` (on): the toolbox windows' close boxes in
    /// an outpost.
    ToolboxCloseOutpost,
    /// `show_close_in_explorable` (on): the same in an explorable area.
    ToolboxCloseExplorable,
    /// `show_cog_in_outpost` (off): a cog on each toolbox window's title
    /// bar opens its settings, in an outpost.
    ToolboxCogOutpost,
    /// `show_cog_in_explorable` (off): the same in an explorable area.
    ToolboxCogExplorable,
    /// `show_screenshot_button_in_outpost` (off): a camera on each toolbox
    /// window's title bar saves an image of that window, in an outpost.
    ToolboxShotOutpost,
    /// `show_screenshot_button_in_explorable` (off): the same in an
    /// explorable area.
    ToolboxShotExplorable,
    /// `save_location_data` (off): in an explorable area the player's
    /// place is written to a log file once a second
    /// ([`crate::qol::location_log`]).
    SaveLocationData,
    /// `GameWorldRenderer`'s `lerp_steps_per_line` ("Interpolation
    /// granularity", 0..100, 10): the fewest pieces an in-world line's
    /// segment and a filled marker's edge are cut in.
    QuestLineLerp,
    /// `BackupModule`'s `backup_text_files` (on): a backup takes the text
    /// files (`.ini`, `.json`, `.txt`, `.tsv`, `.csv`, `.xml`).
    BackupTextFiles,
    /// …`backup_image_files` (off): the images (`.png`, `.jpg`, `.jpeg`,
    /// `.bmp`, `.dds`).
    BackupImageFiles,
    /// …`backup_audio_files` (off): the sounds (`.mp3`, `.wav`, `.ogg`).
    BackupAudioFiles,
    /// `DiscordModule`'s `discord_enabled` (off here: it sends; GWToolbox's
    /// is on). Not built (the Discord Game SDK): the row is disabled.
    DiscordEnabled,
    /// …`hide_activity_when_offline` (on). Not built.
    DiscordHideOffline,
    /// …`show_location_info` (on). Not built.
    DiscordShowLocation,
    /// …`show_character_info` (on). Not built.
    DiscordShowCharacter,
    /// …`show_party_info` (on). Not built.
    DiscordShowParty,
    /// `TeamspeakModule`'s `enabled` (off): the `ClientQuery` socket to this
    /// machine's Teamspeak 3, and `/ts`'s party lines and invite POST.
    Teamspeak3Enabled,
    /// `Teamspeak5Module`'s `enabled` (off here: it sends; GWToolbox's is
    /// on): the websocket to this machine's Teamspeak 5, and `/ts5`'s party
    /// lines and invite POST.
    Teamspeak5Enabled,
    /// `TwitchModule`'s `twitch_enabled` (off here: it sends; GWToolbox's
    /// is on): the chat socket to Twitch, whispers to "Twitch" sent there.
    TwitchEnabled,
    /// `show_messages`: the channel's lines in chat.
    TwitchShowMessages,
    /// `notify_on_user_leave`.
    TwitchNotifyLeave,
    /// `notify_on_user_join`.
    TwitchNotifyJoin,
    /// `irc_chat_color`: the lines' sender colour.
    TwitchColour,
    /// `DownloadSpeedModule` (on): each new file connection holds its
    /// transfer window at the largest, 32 KiB (`eden_store::set_max_window`;
    /// `EDEN_FILE_MAX_WINDOW` overrides it).
    DownloadSpeed,
    /// `GoldWidget` shown (off): the platinum and gold carried and in
    /// storage ([`crate::qol::gold_fps`]).
    GoldWidget,
    /// `GoldWidget::Settings::text_size` (24 px).
    GoldTextSize,
    /// `GoldWidget::Settings::text_color` (white).
    GoldTextColour,
    /// `FpsWidget` shown (off): the frame rate ([`crate::qol::gold_fps`]).
    FpsWidget,
    /// `FpsWidget::Settings::text_size` (24 px).
    FpsTextSize,
    /// `FpsWidget::Settings::text_color` (white).
    FpsTextColour,
    /// The Gold widget's "Show breakout button" (GWToolbox's
    /// `show_breakout_button`, `ToolboxUIElement.h` 53: off).
    BreakoutGold,
    /// The FPS widget's.
    BreakoutFps,
    /// The widgets' "Show in main window" (GWToolbox's `show_menubutton`,
    /// `ToolboxUIElement.h` 50: off), by `Name`: Alcohol.
    MainShowAlcohol,
    /// Bonds.
    MainShowBonds,
    /// Bounty Kill Tracker.
    MainShowBountyKills,
    /// Clock.
    MainShowClock,
    /// Distance.
    MainShowDistance,
    /// Exploitable Corpses.
    MainShowCorpses,
    /// FPS.
    MainShowFps,
    /// Favor Tracker.
    MainShowFavor,
    /// Gold.
    MainShowGold,
    /// Health.
    MainShowHealth,
    /// Latency.
    MainShowLatency,
    /// Server Info.
    MainShowServerInfo,
    /// Timer.
    MainShowTimer,
    /// Title Tracker.
    MainShowTitleTracker,
    /// Vanquish.
    MainShowVanquish,
    // GWToolbox's optional modules with no switch of their own before
    // ("Enable the following features:", `ToolboxSettings.cpp`
    // `optional_modules`): off, the feature does nothing. All on.
    /// `BackupModule`: the Options' Backup buttons.
    BackupModule,
    /// `CameraUnlockModule`: `/cam`, `/camera`.
    CameraUnlockModule,
    /// `GamepadModule`: no pad reads while the window is not focused, and cursor
    /// mode's A held still right-clicks.
    GamepadModule,
    /// `LoginModule`: `-character` selects its card.
    LoginModule,
    /// `MouseFix`: the cursor size.
    MouseFixModule,
    /// `PriceCheckerModule`: the trader quotes and every price read from them.
    PriceCheckerModule,
    /// `ResignLogModule`: the party's resign states and the last-to-resign line.
    ResignLogModule,
    /// `ToastNotifications`: the desktop notifications, flashes and title tags.
    ToastModule,
    /// `ChatFilter`: the category, content and author filters and the
    /// inactive channels' block.
    ChatFilterModule,
    /// `ItemDrops` ("Item Filter"): the drop filter and the drop tracking.
    ItemFilterModule,
    /// `ItemTooltipModule`: every line it adds to an item's tooltip and the
    /// description hiding.
    ItemTooltipModule,
    /// `HintsModule`: the seen hints kept, and "Only show hints once".
    HintsModule,
    /// `QuestModule`: the quest path on the compass, the maps and the
    /// terrain, every quest's path, and the quest log's behaviours.
    QuestModule,
    /// `PartyWindowModule`: the extra NPCs, player numbers, elite summons,
    /// dead imperials' removal and the party sort.
    PartyWindowModule,
    /// `GameWorldRenderer` ("In-game rendering"): the quest line, the
    /// markers' shapes and the navmesh overlay drawn in the game world.
    WorldRendererModule,
    /// `ActiveQuestWidget` shown (off): the active quest's name and steps.
    ActiveQuestWidget,
    /// Its "Show breakout button" (off).
    BreakoutActiveQuest,
    /// Its "Show in main window" (off).
    MainShowActiveQuest,
    // Day and Night (`crate::day_night::rows`), GWToolbox's
    // `GwForeverWindow.cpp`: `DayNight` is first and `DayNightWarmth` last
    // ([`Self::is_day_night`]). A percent row holds the percent, a row in
    // hours their hundredths.
    /// "Mod effects" (off): the switch over all of it.
    DayNight,
    /// The window shows its "Advanced" pages (off).
    DayNightAdvanced,
    /// "Replace the sky" (off) with one of the region's colours; without it
    /// the hour tints the map's own.
    DayNightReplaceSky,
    /// "Custom clouds" (on), in the place of the map's.
    DayNightClouds,
    /// "Sun and moon" (on), in the place of the map's sun.
    DayNightSunAndMoon,
    /// "Map's clouds" (on), where there are no custom ones.
    DayNightMapClouds,
    /// "Map's canopy" (on): the branches across the sky of some maps.
    DayNightMapCanopy,
    /// "Stars" (on).
    DayNightStars,
    /// "Milky Way" (on).
    DayNightMilkyWay,
    /// "Moonlight" (on).
    DayNightMoonlight,
    /// "Distance haze" (on).
    DayNightHaze,
    /// "Change the time of day" (on): without it every map keeps its own time.
    DayNightChangeTime,
    /// "Clock": 0 the system's time, 1 the accelerated cycle, 2 a fixed time,
    /// 3 the map's own time.
    DayNightClockMode,
    /// "Length of a day", minutes.
    DayNightCycleMinutes,
    /// Hours added to the cycle, hundredths; no row, written with the hour.
    DayNightCycleOffset,
    /// "Time of day", hundredths of an hour.
    DayNightFixedHour,
    /// "Place the sun yourself" (off).
    DayNightPlaceSun,
    /// Its "Direction", degrees.
    DayNightSunAzimuth,
    /// Its "Height", degrees + 5.
    DayNightSunElevation,
    /// "Climate": 0 the map's own, else `day_night::climate::Region::CHOICES`.
    DayNightRegion,
    /// "Cloud type": 0 the forecast's, else `CloudKind::ALL` from 1.
    DayNightCloudKind,
    /// "Northern lights": 0 in the far north, 1 every night, 2 never.
    DayNightAuroraMode,
    /// "Cloud speed", percent.
    DayNightCloudSpeed,
    /// "Regional sky colours", percent, of a replaced sky.
    DayNightSkyStyle,
    /// "Painted light", percent.
    DayNightStyleStrength,
    /// "Regional ambience", percent.
    DayNightAmbience,
    /// "Sun rays", percent.
    DayNightSunRays,
    /// "Sun glow", percent.
    DayNightSunGlow,
    /// "Moon rays", percent.
    DayNightMoonRays,
    /// "Moon strength", percent.
    DayNightMoonStrength,
    /// "Night brightness", percent.
    DayNightNightLight,
    /// "Milky Way brightness", percent.
    DayNightGalaxyStrength,
    /// "Milky Way angle", degrees + 180.
    DayNightGalaxyAngle,
    /// "Northern lights brightness", percent.
    DayNightAuroraStrength,
    /// "Improved rivers and lakes" (on).
    DayNightWater,
    /// Their "Strength", percent.
    DayNightWaterStrength,
    /// Their "Ripples", percent.
    DayNightWaterRipples,
    /// Their "Flow speed", percent.
    DayNightWaterSpeed,
    /// Their "Sun and moon glitter", percent.
    DayNightWaterSparkle,
    /// Their "Colour", percent.
    DayNightWaterTint,
    /// "Light from fires and glows" (on).
    DayNightFireLights,
    /// Its "Brightness", percent.
    DayNightFireStrength,
    /// "Light reach", game units.
    DayNightFireRadius,
    /// "Firelight flicker" (on).
    DayNightFireFlicker,
    /// "Lights at once".
    DayNightFireCount,
    /// "Lights cast shadows" (off; on by default on a discrete GPU).
    DayNightFireShadows,
    /// "Light from glowing effects" (on).
    DayNightSpellLights,
    /// "Light from glowing equipment and objects" (on).
    DayNightGlowLights,
    /// "Glow around flames and spells", percent.
    DayNightLightGlow,
    /// "Highlights on shiny equipment", percent.
    DayNightHighlights,
    /// "Sun and moon shadows" (on).
    DayNightShadows,
    /// Their "Darkness", percent.
    DayNightShadowStrength,
    /// "Softer with height", percent.
    DayNightShadowHardening,
    /// "Sky colour in shade", percent.
    DayNightShadowTint,
    /// Their "Distance", game units.
    DayNightShadowDistance,
    /// "Detailed character shadows" (on).
    DayNightCharacterShadows,
    /// "Character shadow distance", game units.
    DayNightCharacterShadowDistance,
    /// "Replace the game's own shadows" (on).
    DayNightReplaceShadows,
    /// "High-resolution shadows" (on).
    DayNightHighResShadows,
    /// "Sharpening" (on).
    DayNightSharpen,
    /// Its strength, percent.
    DayNightSharpenStrength,
    /// "Colour grade" (on).
    DayNightGrade,
    /// Its "Exposure", percent.
    DayNightExposure,
    /// Its "Contrast", percent.
    DayNightContrast,
    /// Its "Vibrance", percent.
    DayNightVibrance,
    /// Its "Warmth", percent.
    DayNightWarmth,
    /// Day and Night's window, hidden; none of its settings
    /// ([`Self::is_day_night`]).
    DayNightWindow,
    /// Its "Show in main window" (`show_menubutton`: off).
    MainShowDayNight,
    /// Its "Show breakout button" (`show_breakout_button`: off).
    BreakoutDayNight,
    /// "Screen-space light" (off; on by default on a discrete GPU): what glows
    /// in the picture lights the surfaces around it, with Day and Night or
    /// without.
    ScreenLight,
    // append new rows above this line
}
