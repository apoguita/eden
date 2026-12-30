//! Mission id → name string id, for character select's location line.
//!
//! The client draws string `0x1c7` with the character's mission name nested in
//! it, string `0x1ff` when the character is in a guild hall, and nothing for
//! mission 0. `eden-ui` draws the same through `StringKey::nested(0x1c7,
//! &[name_id])`; this module only supplies the id.
//!
//! # What is read
//!
//! - The rows are [`STRIDE`] bytes. The row count differs between builds and is read
//!   from the executable at runtime; the stride is checked on every open.
//! - `name_id` is the row's `u32` at [`NAME_ID_OFFSET`], agreeing with GWCA's
//!   `AreaInfo` layout; the ids resolve in the archive to map names.
//! - Assumed: a character's `last_outpost` (`eden_account` summary) is the mission id
//!   this table is indexed by.
//! - A mission id is a row of **this** exe's table: counts differ by build, so
//!   look it up in the table of the exe the character data came with.
//!
//! Only ids are kept: no text crosses this seam, and nothing here logs.
//!
//! The mission table is located through `eden-exedata` (never by address). Source: the `name_id`
//! (`+0x74`) name from GWCA `Map.h` `AreaInfo`; GWCA names are labels only.

use std::path::Path;
use std::sync::Arc;

/// The table's name, as `eden-exedata` looks it up.
const TABLE: &str = "s_missionClientData";

/// Bytes per row.
pub const STRIDE: usize = 0x7c;

/// `name_id`'s offset in a row.
pub const NAME_ID_OFFSET: usize = 0x74;

/// The region's offset in a row: the loading screen's selector. The name is
/// GWCA's `AreaInfo.region` (assumed); the client only indexes the screen table
/// with it.
pub const REGION_OFFSET: usize = 8;

/// The party size's offset in a row: the party window's title reads it.
pub const PARTY_SIZE_OFFSET: usize = 0x1c;
/// The offset of the most players a party may have, heroes and henchmen not
/// counted.
pub const PLAYER_LIMIT_OFFSET: usize = 0x24;
/// The map type's offset.
pub const TYPE_OFFSET: usize = 0xc;
/// The flags' offset.
pub const FLAGS_OFFSET: usize = 0x10;
/// The offset of the description's string id, shown in the world map's info
/// panel.
pub const DESC_ID_OFFSET: usize = 0x78;
/// The guild-capture column (non-zero → the capture and alliance text).
pub const CAPTURE_OFFSET: usize = 0x28;
/// The column the observer window's game icon reads
/// (0, 1–6 or above; GWCA's `AreaInfo::ha_map_chronology`, assumed name).
pub const CHRONOLOGY_OFFSET: usize = 0x70;
/// GWCA's `AreaInfo::min_level`, the area's level requirement.
pub const MIN_LEVEL_OFFSET: usize = 0x30;
/// GWCA's `AreaInfo::mission_maps_to`, read with flag `0x8000000`.
pub const MAPS_TO_OFFSET: usize = 0x3c;
/// GWCA's `AreaInfo::mission_chronology`, a mission's place in its campaign's
/// story.
pub const MISSION_CHRONOLOGY_OFFSET: usize = 0x6c;
/// GWCA's `AreaInfo::continent` (assumed name; GWToolbox's `GetTitlesForMap`
/// reads it; `title_track::retail` checks it against named maps).
pub const CONTINENT_OFFSET: usize = 4;
/// The row's chapter (GWCA's `AreaInfo::campaign`; GWToolbox's `IsAreaComplete`
/// reads it; `client_ids` and `timers::enter_prompt`'s retail test check it
/// against named maps).
pub const CHAPTER_OFFSET: usize = 0;

/// One row's kept columns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Row {
    /// [`MIN_LEVEL_OFFSET`], [`MAPS_TO_OFFSET`],
    /// [`MISSION_CHRONOLOGY_OFFSET`].
    story: [u32; 3],
    chapter: u32,
    continent: u32,
    name_id: u32,
    desc_id: u32,
    capture: u32,
    region: u32,
    party_size: u32,
    player_limit: u32,
    kind: u32,
    flags: u32,
    chronology: u32,
    /// GWCA `thumbnail_id`.
    thumbnail: u32,
    /// GWCA `x`, `y`: the world map icon.
    pos: [u32; 2],
    /// GWCA `icon_start_x` .. `icon_end_y` and their `_dupe`s.
    icons: [[u32; 4]; 2],
}

/// The thumbnail's column (GWCA `AreaInfo::thumbnail_id`,
/// assumed name; `completion::AreaRow::thumbnail` reads the same).
pub const THUMBNAIL_OFFSET: usize = 0x14;
/// The world map position's column (GWCA `AreaInfo::x`).
pub const POS_OFFSET: usize = 0x40;
/// The icon rects' column (GWCA `AreaInfo::icon_start_x`).
pub const ICONS_OFFSET: usize = 0x48;

/// Per `EMission`, its name string id (0 = no name) and its region.
#[derive(Clone, Debug, Default)]
pub struct MissionNames(Arc<[Row]>);

/// Why [`MissionNames::open`] could not decode the table. The messages are
/// Eden's; none carries data from the exe.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum UiMissionsError {
    /// The game executable would not read or parse.
    #[error("Gw.exe: {0}")]
    Exe(String),
    /// The table was not found by its anchor, or is not shaped like it.
    #[error("Gw.exe: s_missionClientData not found by anchor, or not shaped like it")]
    Shape,
}

/// The mission data table's bytes, [`STRIDE`] a row.
pub(crate) fn raw_rows(game_exe: &Path) -> Result<Vec<u8>, UiMissionsError> {
    let program =
        eden_exedata::program::open(game_exe).map_err(|e| UiMissionsError::Exe(e.to_string()))?;
    let table = program.find(TABLE).map_err(|_| UiMissionsError::Shape)?;
    let rows = table.bytes.chunks(STRIDE).len();
    if usize::try_from(table.stride).ok() != Some(STRIDE)
        || u32::try_from(rows).ok() != Some(table.count)
    {
        return Err(UiMissionsError::Shape);
    }
    Ok(table.bytes.to_vec())
}

impl MissionNames {
    /// Locates the mission data table in `game_exe` by anchor and keeps each
    /// row's `name_id`.
    ///
    /// # Errors
    ///
    /// [`UiMissionsError::Exe`] if the file will not read or parse;
    /// [`UiMissionsError::Shape`] if the table is not found or its stride is
    /// not [`STRIDE`]. A caller that gets one uses [`MissionNames::empty`].
    pub fn open(game_exe: &Path) -> Result<Self, UiMissionsError> {
        Self::from_rows(&raw_rows(game_exe)?)
    }

    /// The `name_id` of each [`STRIDE`]-byte row of `bytes`.
    ///
    /// # Errors
    ///
    /// [`UiMissionsError::Shape`] if `bytes` is not a whole number of rows.
    pub fn from_rows(bytes: &[u8]) -> Result<Self, UiMissionsError> {
        if !bytes.len().is_multiple_of(STRIDE) {
            return Err(UiMissionsError::Shape);
        }
        let word = |row: &[u8], at: usize| {
            row.get(at..)
                .and_then(|at| at.first_chunk::<4>())
                .map(|b| u32::from_le_bytes(*b))
                .ok_or(UiMissionsError::Shape)
        };
        let rows = bytes
            .as_chunks::<STRIDE>()
            .0
            .iter()
            .map(|row| {
                Ok(Row {
                    story: [
                        word(row, MIN_LEVEL_OFFSET)?,
                        word(row, MAPS_TO_OFFSET)?,
                        word(row, MISSION_CHRONOLOGY_OFFSET)?,
                    ],
                    chapter: word(row, CHAPTER_OFFSET)?,
                    continent: word(row, CONTINENT_OFFSET)?,
                    name_id: word(row, NAME_ID_OFFSET)?,
                    desc_id: word(row, DESC_ID_OFFSET)?,
                    capture: word(row, CAPTURE_OFFSET)?,
                    region: word(row, REGION_OFFSET)?,
                    party_size: word(row, PARTY_SIZE_OFFSET)?,
                    player_limit: word(row, PLAYER_LIMIT_OFFSET)?,
                    kind: word(row, TYPE_OFFSET)?,
                    flags: word(row, FLAGS_OFFSET)?,
                    chronology: word(row, CHRONOLOGY_OFFSET)?,
                    thumbnail: word(row, THUMBNAIL_OFFSET)?,
                    pos: [word(row, POS_OFFSET)?, word(row, POS_OFFSET + 4)?],
                    icons: [
                        [
                            word(row, ICONS_OFFSET)?,
                            word(row, ICONS_OFFSET + 4)?,
                            word(row, ICONS_OFFSET + 8)?,
                            word(row, ICONS_OFFSET + 12)?,
                        ],
                        [
                            word(row, ICONS_OFFSET + 16)?,
                            word(row, ICONS_OFFSET + 20)?,
                            word(row, ICONS_OFFSET + 24)?,
                            word(row, ICONS_OFFSET + 28)?,
                        ],
                    ],
                })
            })
            .collect::<Result<Vec<Row>, _>>()?;
        Ok(Self(Arc::from(rows)))
    }

    /// No exe: every lookup is `None`.
    pub fn empty() -> Self {
        Self::default()
    }

    /// The name string id of `mission`; `None` past the table's end or when
    /// the row has none (`name_id == 0`).
    pub fn name_id(&self, mission: u16) -> Option<u32> {
        self.0
            .get(usize::from(mission))
            .map(|row| row.name_id)
            .filter(|&id| id != 0)
    }

    /// The description string id of `mission` (the row's `u32` at
    /// [`DESC_ID_OFFSET`]), shown alone only when the row's guild-capture
    /// column is 0; `None` past the table's end, when it is 0, or for a
    /// capturable row (whose text the client composes with the capture state;
    /// not built).
    pub fn desc_id(&self, mission: u16) -> Option<u32> {
        self.0
            .get(usize::from(mission))
            .filter(|row| row.capture == 0)
            .map(|row| row.desc_id)
            .filter(|&id| id != 0)
    }

    /// The description string id of a capturable `mission`, which the client
    /// appends after the capture text; `None` otherwise, past the table's end,
    /// or when it is 0.
    pub fn capture_desc_id(&self, mission: u16) -> Option<u32> {
        self.0
            .get(usize::from(mission))
            .filter(|row| row.capture != 0)
            .map(|row| row.desc_id)
            .filter(|&id| id != 0)
    }

    /// The region of `mission` (the row's `u32` at [`REGION_OFFSET`], 0
    /// included); `None` past the table's end or with no table.
    pub fn region(&self, mission: u16) -> Option<u32> {
        self.0.get(usize::from(mission)).map(|row| row.region)
    }

    /// The continent of `mission` (the row's `u32` at
    /// [`CONTINENT_OFFSET`]); `None` past the table's end or with no table.
    pub fn continent(&self, mission: u16) -> Option<u32> {
        self.0.get(usize::from(mission)).map(|row| row.continent)
    }

    /// The chapter of `mission` (the row's `u32` at [`CHAPTER_OFFSET`]; GWCA
    /// calls it the campaign); `None` past the table's end or with no table.
    pub fn chapter(&self, mission: u16) -> Option<u32> {
        self.0.get(usize::from(mission)).map(|row| row.chapter)
    }

    /// The party size of `mission` (the row's `u32` at
    /// [`PARTY_SIZE_OFFSET`]); `None` past the table's end or with no table.
    pub fn party_size(&self, mission: u16) -> Option<u32> {
        self.0.get(usize::from(mission)).map(|row| row.party_size)
    }

    /// The most players a party may have in `mission` (the row's `u32` at
    /// [`PLAYER_LIMIT_OFFSET`]); `None` past the table's end or with no table.
    pub fn player_limit(&self, mission: u16) -> Option<u32> {
        self.0.get(usize::from(mission)).map(|row| row.player_limit)
    }

    /// `mission`'s `(type, flags)`.
    pub fn kind_flags(&self, mission: u16) -> Option<(u32, u32)> {
        self.0
            .get(usize::from(mission))
            .map(|row| (row.kind, row.flags))
    }

    /// `mission`'s [`CHRONOLOGY_OFFSET`] column; `None` past the table's end or
    /// with no table.
    pub fn chronology(&self, mission: u16) -> Option<u32> {
        self.0.get(usize::from(mission)).map(|row| row.chronology)
    }

    /// `mission`'s `(min_level, mission_maps_to,
    /// mission_chronology)`; `None` past the table's end or with no table.
    pub fn story(&self, mission: u16) -> Option<[u32; 3]> {
        self.0.get(usize::from(mission)).map(|row| row.story)
    }

    /// `mission`'s thumbnail id (0 = none).
    pub fn thumbnail(&self, mission: u16) -> Option<u32> {
        self.0.get(usize::from(mission)).map(|row| row.thumbnail)
    }

    /// `mission`'s world map position and its two icon rects `[start_x,
    /// start_y, end_x, end_y]`.
    pub fn world_map(&self, mission: u16) -> Option<([u32; 2], [[u32; 4]; 2])> {
        self.0
            .get(usize::from(mission))
            .map(|row| (row.pos, row.icons))
    }

    /// Rows in the table (its row count in this exe).
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are no rows ([`MissionNames::empty`]).
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    #![allow(
        clippy::expect_used,
        clippy::unwrap_used,
        clippy::indexing_slicing,
        clippy::arithmetic_side_effects,
        reason = "test fixtures"
    )]

    use super::*;

    /// Rows with the given `name_id`s and junk everywhere else.
    fn rows(ids: &[u32]) -> Vec<u8> {
        let mut out = Vec::new();
        for &id in ids {
            let mut row = vec![0xAB; STRIDE];
            // The literal offset, so a wrong constant fails here.
            row[0x74..0x78].copy_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&row);
        }
        out
    }

    #[test]
    fn name_id_is_the_row_s_u32_at_0x74_within_bounds() {
        let names = MissionNames::from_rows(&rows(&[0, 0x0b68, 0x0b6a])).unwrap();
        assert_eq!(names.len(), 3);
        assert_eq!(names.name_id(0), None, "0 is no name");
        assert_eq!(names.name_id(1), Some(0x0b68));
        assert_eq!(names.name_id(2), Some(0x0b6a));
        assert_eq!(names.name_id(3), None, "past the end");
        assert_eq!(names.name_id(u16::MAX), None);
    }

    /// The region is kept with 0, and `None` only past the end.
    #[test]
    fn region_is_the_row_s_u32_at_8() {
        let mut bytes = rows(&[1, 2, 3]);
        for (i, region) in [0_u32, 26, 28].into_iter().enumerate() {
            // The literal offset, so a wrong constant fails here.
            let at = i * STRIDE + 8;
            bytes[at..at + 4].copy_from_slice(&region.to_le_bytes());
        }
        let names = MissionNames::from_rows(&bytes).unwrap();
        assert_eq!(names.region(0), Some(0));
        assert_eq!(names.region(1), Some(26));
        assert_eq!(names.region(2), Some(28));
        assert_eq!(names.region(3), None);
        assert_eq!(MissionNames::empty().region(0), None);
        assert_eq!(names.name_id(1), Some(2), "name ids unchanged");
    }

    #[test]
    fn a_partial_row_is_refused_and_empty_finds_nothing() {
        let mut bytes = rows(&[7]);
        bytes.pop();
        assert_eq!(
            MissionNames::from_rows(&bytes).unwrap_err(),
            UiMissionsError::Shape
        );
        let empty = MissionNames::empty();
        assert!(empty.is_empty());
        assert_eq!(empty.name_id(0), None);
        assert!(matches!(
            MissionNames::open(Path::new("no/such/Gw.exe")),
            Err(UiMissionsError::Exe(_))
        ));
    }

    /// The fewest rows a retail mission table has.
    const OLDEST_ROWS: usize = 888;

    /// A real game executable: `EDEN_GAME_EXE`, else the game executable beside `EDEN_GAME_DAT`.
    /// The row count is a plausible one, from [`OLDEST_ROWS`] up; every row has
    /// a name.
    #[test]
    #[ignore = "requires a real Gw.exe; set EDEN_REQUIRE_GAME_DAT=1 to make a skip a failure"]
    fn the_retail_exe_decodes_one_name_per_row() {
        let exe = std::env::var_os("EDEN_GAME_EXE")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("EDEN_GAME_DAT")
                    .map(|d| std::path::PathBuf::from(d).with_file_name("Gw.exe"))
            });
        let required = std::env::var("EDEN_REQUIRE_GAME_DAT").is_ok_and(|v| v == "1");
        let Some(exe) = exe.filter(|p| p.exists()) else {
            assert!(!required, "EDEN_REQUIRE_GAME_DAT=1 but no Gw.exe");
            println!("SKIPPED -- NOT A PASS: no Gw.exe (EDEN_GAME_EXE / EDEN_GAME_DAT)");
            return;
        };
        let names = MissionNames::open(&exe).expect("decodes");
        println!("{}: {} rows", exe.display(), names.len());
        assert!(
            (OLDEST_ROWS..OLDEST_ROWS + 200).contains(&names.len()),
            "{} rows",
            names.len()
        );
        // Worked ids (numbers, no text): row 1's name, and row 449's (the
        // fixture roster's outpost).
        assert_eq!(names.name_id(1), Some(0x0bc0));
        assert_eq!(names.name_id(449), Some(0x6083));
        // With [`OLDEST_ROWS`] rows, mission 855 is region 3; 374 and 887 are the two regions with
        // no screen of their own, 28 and 27.
        if names.len() == OLDEST_ROWS {
            assert_eq!(names.region(855), Some(3));
            assert_eq!(names.region(374), Some(28));
            assert_eq!(names.region(887), Some(27));
        }
        let with_name = (0..names.len())
            .filter(|&m| names.name_id(u16::try_from(m).unwrap()).is_some())
            .count();
        assert_eq!(with_name, names.len(), "every row has a name_id");
    }
}
