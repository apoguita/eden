//! OURS: the game's files as a Python script reads them (`eden-cli`'s
//! `python`): any file by its id, and which files hold the game's texts.

use std::path::Path;
use std::sync::Arc;

use eden_core::AssetId;
use eden_store::{AssetSource, FetchRequest, block_on};

use crate::ui_strings::{ArchiveFiles, FileIdTable, Language, file_id_rows_of};

/// The stream a file is read from unless another is named: the file itself.
const WHOLE: u16 = 1;

/// The game's files.
#[derive(Debug)]
pub struct ScriptFiles {
    source: Arc<dyn AssetSource>,
    texts: Vec<Vec<u32>>,
    texts_in_a_file: u32,
    maps: Vec<u8>,
    windows: Vec<GameWindow>,
}

/// How many windows the game's own table has.
const WINDOWS: usize = 58;
/// A row's words.
const WINDOW_WORDS: usize = 9;

/// A row of the game's own windows, which the DLL calls dialogs: its words as
/// they are in the program. The addresses are the program's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameWindow {
    /// The address of what handles it.
    pub handler: u32,
    /// The address of its name.
    pub name: u32,
    /// Bit 0: in use.
    pub flags: u32,
    /// The DLL's `content_id`.
    pub content: u32,
    /// The DLL's `property_id`.
    pub property: u32,
    /// The text of its title.
    pub title: u32,
}

impl GameWindow {
    /// The title as the game codes it.
    #[must_use]
    pub fn title_units(&self) -> Vec<u16> {
        eden_text::encode_u32(self.title)
    }
}

/// The windows' table in `words`, by the DLL's rule (`ResolveFlagsBase` of its
/// `dialog_patterns.cpp`): rows of small flags, some in use, whose handler is
/// none or in the program's code.
fn find_windows(words: &[u32], code: std::ops::Range<u32>) -> Vec<GameWindow> {
    let fits = |row: &[u32; WINDOW_WORDS]| {
        let [handler, _, flags, ..] = *row;
        flags <= 0xffff && (handler == 0 || code.contains(&handler))
    };
    (0..words.len())
        .find_map(|at| {
            let (rows, _) = words.get(at..)?.as_chunks::<WINDOW_WORDS>();
            let rows = rows.get(..WINDOWS)?;
            let found = rows.iter().all(fits) && rows.iter().any(|row| row[2] & 1 != 0);
            found.then(|| {
                rows.iter()
                    .map(
                        |&[handler, name, flags, content, property, title, ..]| GameWindow {
                            handler,
                            name,
                            flags,
                            content,
                            property,
                            title,
                        },
                    )
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// The windows' table of the program at `path`; empty when it is not found.
fn windows_of(path: &Path) -> Vec<GameWindow> {
    let read = || {
        let bytes = eden_exedata::file::read_exe(path).ok()?;
        let image = eden_exedata::pe::PeImage::parse(&bytes).ok()?;
        let base = u32::try_from(image.image_base()).ok()?;
        let section = |name| image.sections().find(|s| s.name_str() == Some(name));
        let (code, data) = (section(".text")?, section(".rdata")?);
        let start = base.checked_add(code.virtual_address)?;
        let code = start..start.checked_add(code.virtual_size)?;
        let at = base.checked_add(data.virtual_address)?;
        let raw = image
            .read_va(u64::from(at), data.raw_size.min(data.virtual_size))
            .ok()?;
        let (words, _) = raw.as_chunks::<4>();
        let words: Vec<u32> = words.iter().map(|word| u32::from_le_bytes(*word)).collect();
        Some(find_windows(&words, code))
    };
    read().unwrap_or_default()
}

impl ScriptFiles {
    /// Opens the archive `game_dat`; the texts' files are named in `game_exe`.
    /// `None` when either does not read.
    #[must_use]
    pub fn open(game_dat: &Path, game_exe: &Path) -> Option<Self> {
        let source = crate::setup::profile::game_source(None, Some(game_dat)).ok()?;
        let FileIdTable { rows, .. } = file_id_rows_of(game_exe).ok()?;
        let texts = rows
            .iter()
            .map(|row| row.clone().unwrap_or_default())
            .collect();
        let texts_in_a_file = ArchiveFiles::new(Arc::clone(&source), rows)
            .strings_per_file(Language(0))
            .ok()?;
        Some(Self {
            source,
            texts,
            texts_in_a_file,
            maps: crate::ui_missions::raw_rows(game_exe).unwrap_or_default(),
            windows: windows_of(game_exe),
        })
    }

    /// Each language's text files, in order.
    #[must_use]
    pub fn texts(&self) -> &[Vec<u32>] {
        &self.texts
    }

    /// How many texts one of them holds.
    #[must_use]
    pub const fn texts_in_a_file(&self) -> u32 {
        self.texts_in_a_file
    }

    /// The game's own windows, in the order of their ids.
    #[must_use]
    pub fn windows(&self) -> &[GameWindow] {
        &self.windows
    }

    /// The row of map `id` in the client's own table, as it is.
    #[must_use]
    pub fn map(&self, id: u32) -> Option<&[u8]> {
        let (rows, _) = self.maps.as_chunks::<{ crate::ui_missions::STRIDE }>();
        rows.get(usize::try_from(id).ok()?).map(<[u8; _]>::as_slice)
    }

    /// File `id`, unpacked; `None` when there is none.
    #[must_use]
    pub fn read(&self, id: u32, stream: u16) -> Option<Arc<[u8]>> {
        let id = AssetId::from_raw(u64::from(id));
        let asset = if stream == WHOLE {
            block_on(self.source.fetch(FetchRequest::one_off(id)))
        } else {
            block_on(self.source.fetch_stream(id, stream))
        };
        asset.ok().map(|asset| asset.bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::{WINDOW_WORDS, WINDOWS, find_windows};

    /// The table among other words, and none where one row does not fit.
    #[test]
    fn the_windows_are_found_by_their_form() {
        const CODE: std::ops::Range<u32> = 0x1000..0x2000;
        let mut words = vec![0xffff_ffff; 5];
        for row in 0..58 {
            words.extend([0x1500, 0x9000, 0x159, 0x20, 1, row, 0, 0, 0]);
        }
        words.extend([0xffff_ffff; 40]);
        let found = find_windows(&words, CODE);
        assert_eq!(found.len(), WINDOWS);
        let titles: Vec<u32> = found.iter().map(|window| window.title).collect();
        assert_eq!(titles, (0..58).collect::<Vec<u32>>());
        if let Some(handler) = words.get_mut(5 + 7 * WINDOW_WORDS) {
            *handler = 0x2000;
        }
        assert_eq!(find_windows(&words, CODE), []);
    }
}
