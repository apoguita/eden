//! The client's state and logic, from the command line and sign-in to the
//! world: sessions, the world model, maps, inventory, skills, quests, the
//! toolbox features and the values every surface is handed. It has no
//! rendering dependency and no surface; `eden-cli` composes it with the
//! renderer and the UI.
//!
//! # Two state machines, not one
//!
//! A **bootstrap** machine — *do I have the right executable, tables and
//! files?*, which runs once and terminates ([`image`], the `-image` mode) —
//! and a **session** machine (`portal → account link → pregame → game →
//! pregame`, [`session`]), which is cyclic and long-lived, with a process
//! restart the only path from the second back into the first. [`args`]
//! parses the command line into an [`args::Mode`], the choice between them.
//!
//! # Values, not types, across the seams
//!
//! [`pregame`], [`geometry`] and [`scene`] are owned, renderer-neutral values:
//! [`CharacterGeometry`] is owned bytes plus a bounding box, which the
//! composition root forwards into `eden-render` without naming an
//! `eden-assets` type. [`labels`] puts the client's localized text **inside**
//! the [`pregame`] snapshot, so `eden-ui`, which may not name `eden-locale`,
//! never asks anyone for a string.

pub mod account_inv;
pub mod agent_dialogue;
pub mod agent_ground;
pub mod agent_model;
pub mod agent_shadow;
pub mod agent_stats;
pub mod agent_text;
pub mod alcohol;
pub mod args;
pub mod armory;
pub mod auto_tourn;
pub mod book;
pub mod buffs;
pub mod casting;
pub mod char_bar;
pub mod chat;
#[cfg(test)]
mod client_ids;
pub mod feat_board;
#[cfg(test)]
mod retail_dat;
#[cfg(test)]
mod retail_exes;
// The client's account choice dialog's texts and rules.
pub mod choose_account;
pub mod cinematic;
// The client's URL table (and its page builder).
pub mod client_urls;
pub mod completion;
pub mod consumable_fx;
pub mod cull_mode;
pub mod daily_quests;
pub mod damage_monitor;
// GWToolbox's Day and Night.
pub mod day_night;
// GWToolbox's Danger Rings.
pub mod danger_rings;
// GWToolbox's navmesh overlay.
pub mod navmesh_overlay;
// The player's death and resurrection sounds.
pub mod death_sound;
pub mod drop_filter;
pub mod drop_sparkle;
pub mod dx9s_material;
pub mod dye_dialog;
pub mod eden_text;
pub mod effect_index;
pub mod effects;
pub mod elapsed_time;
// When the login opens the EULA dialog.
pub mod eula;
pub mod faction_warn;
pub mod favor;
pub mod floaters;
// The client's floating-dialog table (frame names and window styles).
pub mod floating_dialogs;
pub mod footprint_style;
pub mod footprints;
pub mod footstep_sound;
pub mod friend_alias;
pub mod friends;
pub mod game_order;
pub mod geometry;
pub mod guild_window;
mod hex_units;
// The Help window's rows and their pages.
pub mod help_guide;
pub mod help_recent;
pub mod image;
pub mod instance;
pub mod inventory;
pub mod item_drop;
pub mod item_name;
pub mod join;
pub mod keybinds;
pub mod labels;
pub mod layered_ps;
pub mod lerp;
pub mod load_progress;
pub mod loading_art;
// GWToolbox's Loot Beacons.
pub mod loot_beacons;
pub mod map_content;
pub mod pickup_sound;
// What the login screen's message of the day lists.
pub mod login_motd;
pub mod maps;
pub mod mission_hud;
pub mod npc_speech;
// The texture-pack list the settings menu edits.
pub mod mods;
pub mod music_cues;
pub mod net_error;
pub mod npc_bang;
pub mod npc_dialog;
pub mod observed_parties;
pub mod observer;
pub mod options;
pub mod part_stages;
pub mod party;
pub mod party_damage;
pub mod party_listings;
pub mod pcons;
pub mod pick;
pub mod player_stats;
pub mod post_override;
pub mod prefs;
pub mod pregame;
pub mod props;
pub mod proximity;
pub mod pvp_catalogue;
pub mod qol;
pub mod quest_log;
pub mod quest_path;
// The client's report of a player.
pub mod report;
pub mod salvage;
pub mod scene;
pub mod score_keeper;
// Sharing settings through a file: the marks and the export.
pub mod share;
// The client's second-factor dialog's texts and rules.
pub mod script_files;
pub mod second_factor;
// `[servers]` and `-authsrv`, checked.
pub mod servers;
pub mod session;
pub mod setup;
pub mod skill;
pub mod skill_history;
// GWToolbox's Skill Range Rings.
pub mod skill_rings;
pub mod skill_stats;
// The client's cast bar (`L"SkillWarmup"`) and the switch that drops its minimum.
pub mod skill_warmup;
pub mod skillbar;
pub mod skillbar_effects;
pub mod skills_window;
pub mod sound_files;
// GWToolbox's spirit timers.
pub mod spirit_track;
pub mod start_menu;
pub mod tabard;
pub mod target_bar;
pub mod target_cycle;
pub mod template;
pub mod texmod_hook;
pub mod texmod_scan;
pub mod text_styles;
// GWToolbox's Timer and Latency widgets, `/age2`, auto `/age`.
pub mod timers;
pub mod title_track;
pub mod titles;
pub mod ui_art;
pub mod ui_card_mesh;
pub mod ui_creation;
pub mod ui_forms;
pub mod ui_missions;
pub mod ui_strings;
pub mod upgrade;
pub mod uv_clock;
pub mod vendor;
pub mod wading;
pub mod walk;
pub mod weapon_bar;
pub mod weather;
pub mod web_feeds;
pub mod world;
pub mod world_action;

pub use args::{Args, ArgsError, AutoLogin, CharacterName, Mode, parse};
/// A made-up dye palette for tests in crates that do not name `eden-assets`.
#[doc(hidden)]
pub use eden_assets::composite::use_test_item_colours;
pub use eden_assets::composite::{PieceDye, WornPiece};
/// The texture packs' picture reader, for a picture Eden brings itself.
pub use eden_assets::texmod::image::decode as decode_image;
pub use geometry::{
    CharacterAtlas, CharacterGeometry, CharacterPart, GeometryError, PREGAME_APPEARANCE_WORD,
    PREGAME_CTOR_FLAGS, appearance_of, load_character,
};
pub use image::{
    Cancel, FillChain, FillStatus, ImageError, ImageOutcome, ImageReport, Phase, Progress, Updates,
};
pub use labels::{PROFESSION_COUNT, PregameButton, PregameLabels, profession_string_id};
pub use pregame::{ChapterMasks, CharacterCard, PregameCharacters, campaign_name};
pub use scene::camera::{DirectorTrack, DirectorView, director_track};
pub use scene::geometry::{
    PregameLoader, PregameSubjects, SceneGeometry, SceneModelOutcome, ScenePart, ScenePolicy,
    SceneTexture, load_scene,
};
pub use scene::placement::{CHARACTER_POINT, CharacterPlacement, character_placement};
pub use scene::{
    CHAPTER_PREFS, DEFAULT_CHAPTER_PREF, PregameCharacterZone, pregame_backdrop_light,
    pregame_character_zone, pregame_fog, pregame_post_grey, pregame_scene, pregame_time_scale,
};
pub use session::transcript::{Transcript, TranscriptError, replay_login};
pub use session::{
    DeleteOutcome, Directive, LinkConfig, LinkConfigError, Session, SessionError, SessionEvent,
    SessionState,
};
