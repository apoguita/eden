//! The profile's settings file, `<profile>/eden.toml`,
//! and the one-time migration of `eden-prefs.txt` into it.
//!
//! # Tables
//!
//! | Table | Keys this module types | Refused at parse |
//! |---|---|---|
//! | `[paths]` | `container`, `game_dat`, `game_exe`, `accounts`, `logs`, `captures`, `objective_runs` | a non-string |
//! | `[data]` | `source` = `"container"` / `"gw-dat"` / `"container-then-gw-dat"` | a non-string, any other value |
//! | `[launcher]` | `mode` (string); `skip`, `safe_mode`, `version_check` (bool) | the wrong type |
//! | `[graphics]` | none yet (no keys defined) | a non-table |
//! | `[prefs]` | any key: today's `eden-prefs.txt` lines, integer or string | a non-table |
//! | `[import]` | `offered` (bool), `imported` (array of strings) | the wrong type |
//! | `[servers]` | `auth`, `portal`, `key`, `key_file` (strings), `file` (array of strings): custom servers, checked by `crate::servers` | the wrong type |
//!
//! Each named table, when present, must be a table. **Keys and tables this
//! Eden does not know are kept, with their comments**: the file is edited in
//! place through `toml_edit`, which is what lets an older and a newer Eden
//! share a profile (`merge_into`'s rule). No `toml_edit` type is in
//! this module's public API.
//!
//! # Hostile input
//!
//! - **Minimum valid input:** the empty file (every table absent).
//! - **Maximum allocation:** [`MAX_SETTINGS_BYTES`] + 1 bytes read, then the
//!   document `toml_edit` builds from at most that much text; its nesting is
//!   bounded by `toml_edit`'s recursion limit (the `unbounded` feature is
//!   off).
//! - **Truncation / bad input:** a file over the cap, a non-UTF-8 file, a
//!   TOML syntax error and a wrong-typed known key are each a
//!   [`SettingsError`]; nothing is guessed.
//!
//! # Writes are atomic
//!
//! [`write_atomic`]: the bytes go to a temp file in the same folder, are
//! synced, and the temp file is renamed over the target. A write interrupted
//! before the rename leaves the old file as it was.
//!
//! `eden-prefs.txt`'s format is `crate::options`' (`HEADER`, `Key value` lines,
//! `@<character> <Key>
//! <value>` lines).

use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};

use toml_edit::{Array, DocumentMut, Item, Table, TableLike, Value};

use crate::options::OptionsPrefs;

/// The settings file's name in the profile root.
pub const SETTINGS_FILE: &str = "eden.toml";
/// The old prefs file's name.
pub const PREFS_FILE: &str = "eden-prefs.txt";
/// The largest settings file read, in bytes.
pub const MAX_SETTINGS_BYTES: usize = 1 << 20;

/// The `[prefs]` key of the remembered login account: the client's `Email`
/// preference.
pub const EMAIL_KEY: &str = "Email";
/// What stands for a private value in [`Settings::for_report`].
const HIDDEN: &str = "<hidden>";

/// Whether `value` is a path from a root (of any system), not one under the
/// profile or a plain word.
fn is_whole_path(value: &str) -> bool {
    value.starts_with(['/', '\\', '~']) || value.get(1..2) == Some(":")
}

/// The `[prefs]` keys outside the Options model that a backup holds: the chat
/// window's state and the hero panels' places by slot and by hero number.
const BACKUP_KEYS: [&str; 3] = ["ChatState", "HeroPanelSlot", "HeroPanelHero"];

/// Whether a prefs line is a character's (`@<key> ...`) whose key is not the
/// one-way digest Eden writes (`crate::options::save::character_key`), so it
/// could be a name.
fn names_character(line: &str) -> bool {
    line.strip_prefix(crate::options::CHARACTER_LINE)
        .is_some_and(|rest| {
            let key = rest.split_whitespace().next().unwrap_or("");
            key.len() != 16 || !key.bytes().all(|b| b.is_ascii_hexdigit())
        })
}

/// The tables a known key may live in; each must be a table when present.
const TABLES: [&str; 8] = [
    "paths", "data", "launcher", "graphics", "prefs", "import", "servers", "python",
];

/// OURS: the `[prefs]` key of "Run Py4GW" (`EdenPref::Py4Gw`).
pub const PY4GW_PREF: &str = "EdenPy4Gw";

/// `[python]`'s string keys.
const PYTHON_STRINGS: [&str; 4] = ["home", "adapter", "reforged", "script"];

/// OURS: `[python]`, the script Eden runs (`eden-python`). Paths as stored
/// (relative under the profile).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PythonSettings {
    /// `enabled`: the switch, off when absent.
    pub enabled: bool,
    /// "Run Py4GW" is unticked, or `enabled = false` is written.
    pub refused: bool,
    /// `home`: the folder of 64-bit Python 3.13.
    pub home: Option<PathBuf>,
    /// `adapter`: the folder of `eden_boot.py`.
    pub adapter: Option<PathBuf>,
    /// `reforged`: the `Py4GW` Reforged folder.
    pub reforged: Option<PathBuf>,
    /// `script`: the script to start with.
    pub script: Option<PathBuf>,
    /// `widgets`: `false` leaves `Py4GW`'s widget manager out.
    pub no_widgets: bool,
}

/// `[servers]`' string keys (`crate::servers`).
const SERVERS_STRINGS: [&str; 4] = ["auth", "portal", "key", "key_file"];

/// `[servers]` as written (`crate::servers::Servers::resolve` checks it).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServersSettings {
    /// `auth`: `host[:port]`.
    pub auth: Option<String>,
    /// `portal`: `host[:port]` or `http://host[:port]`.
    pub portal: Option<String>,
    /// `file`: each `host[:port]`.
    pub file: Vec<String>,
    /// `key`: `"exe"` or the blob's hex.
    pub key: Option<String>,
    /// `key_file`, as stored (relative under the profile).
    pub key_file: Option<PathBuf>,
}

/// Why a settings file was not read or written.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// Reading or writing the file failed.
    #[error("{}: {source}", path.display())]
    Io {
        /// The file.
        path: PathBuf,
        /// The error.
        source: std::io::Error,
    },
    /// The file is larger than [`MAX_SETTINGS_BYTES`].
    #[error("{}: larger than {MAX_SETTINGS_BYTES} bytes", path.display())]
    TooLarge {
        /// The file.
        path: PathBuf,
    },
    /// The file is not UTF-8.
    #[error("{}: not UTF-8", path.display())]
    NotUtf8 {
        /// The file.
        path: PathBuf,
    },
    /// The text is not TOML.
    #[error("not TOML: {message}")]
    Malformed {
        /// The line, and what was wrong there. Quotes nothing of the file:
        /// a line can hold the login account.
        message: String,
    },
    /// A known key or table holds a value of the wrong type.
    #[error("{key}: expected {expected}")]
    WrongType {
        /// `table.key`, or the table's name.
        key: String,
        /// What it must be.
        expected: &'static str,
    },
    /// `[data] source` is not one of the three sources.
    #[error(
        "[data] source = {value:?}: expected \"container\", \"gw-dat\" or \"container-then-gw-dat\""
    )]
    UnknownDataSource {
        /// The value found.
        value: String,
    },
    /// A path that TOML cannot hold (not UTF-8).
    #[error("{}: a settings path must be UTF-8", path.display())]
    NonUtf8Path {
        /// The path.
        path: PathBuf,
    },
}

/// Where Eden reads game data from (`[data] source`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataSource {
    /// Eden's container alone (`bootstrap_read_only*`).
    Container,
    /// The archive in place (`bootstrap_legacy_archive`).
    GameDat,
    /// The container, then the archive (`bootstrap_container_then_legacy`).
    ContainerThenGameDat,
}

impl DataSource {
    /// Every source, in the data-source screen's order.
    pub const ALL: [Self; 3] = [Self::Container, Self::GameDat, Self::ContainerThenGameDat];

    /// The value written in `eden.toml`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Container => "container",
            Self::GameDat => "gw-dat",
            Self::ContainerThenGameDat => "container-then-gw-dat",
        }
    }

    fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.as_str() == value)
    }
}

/// A `[paths]` key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKey {
    /// The container (game-data folder).
    Container,
    /// The archive.
    GameDat,
    /// The game executable.
    GameExe,
    /// The account-data root.
    Accounts,
    /// The logs folder.
    Logs,
    /// The captures folder.
    Captures,
    /// The Objective Timer's runs folder.
    ObjectiveRuns,
    /// The weather document
    /// (`crate::weather::doc::FILE`).
    Weather,
}

impl PathKey {
    const ALL: [Self; 8] = [
        Self::Container,
        Self::GameDat,
        Self::GameExe,
        Self::Accounts,
        Self::Logs,
        Self::Captures,
        Self::ObjectiveRuns,
        Self::Weather,
    ];

    /// The key in `[paths]`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Container => "container",
            Self::GameDat => "gw_dat",
            Self::GameExe => "gw_exe",
            Self::Accounts => "accounts",
            Self::Logs => "logs",
            Self::Captures => "captures",
            Self::ObjectiveRuns => "objective_runs",
            Self::Weather => "weather",
        }
    }
}

/// A `[launcher]` switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LauncherFlag {
    /// Skip the launcher.
    Skip,
    /// Safe mode armed.
    SafeMode,
    /// The outbound version check.
    VersionCheck,
}

impl LauncherFlag {
    const ALL: [Self; 3] = [Self::Skip, Self::SafeMode, Self::VersionCheck];

    /// The key in `[launcher]`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Skip => "skip",
            Self::SafeMode => "safe_mode",
            Self::VersionCheck => "version_check",
        }
    }
}

/// `[launcher] mode`'s key.
const LAUNCHER_MODE: &str = "mode";

/// A `[prefs]` value: an integer stays an integer, anything else is text
/// (the migration rule).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrefValue {
    /// A decimal integer.
    Int(i64),
    /// Anything else.
    Text(String),
}

impl PrefValue {
    /// Whether it holds numbers and their separators only.
    fn is_numbers(&self) -> bool {
        match self {
            Self::Int(_) => true,
            Self::Text(s) => s.chars().all(|c| c.is_ascii_digit() || " :,.-".contains(c)),
        }
    }
}

/// What [`Settings::migrate_prefs`] did with an `eden-prefs.txt` text.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Migration {
    /// Lines written into `[prefs]`.
    pub migrated: usize,
    /// Where each skipped line is (also logged at `warn`), never its text: a
    /// character's line can name the character.
    pub skipped: Vec<String>,
}

/// How [`load_or_migrate`] got its settings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loaded {
    /// `eden.toml` was there; `eden-prefs.txt` was not read.
    Existing,
    /// No `eden.toml`; `eden-prefs.txt` was migrated and `eden.toml` written.
    Migrated(Migration),
    /// Neither file: defaults, nothing written.
    Fresh,
}

/// One profile's `eden.toml`, as a document edited in place.
#[derive(Debug, Clone, Default)]
pub struct Settings {
    doc: DocumentMut,
}

impl Settings {
    /// Settings with every table absent (the defaults).
    pub fn new() -> Self {
        Self::default()
    }

    /// Parses and checks a settings text.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Malformed`], [`SettingsError::WrongType`],
    /// [`SettingsError::UnknownDataSource`].
    pub fn parse(text: &str) -> Result<Self, SettingsError> {
        let doc = text.parse::<DocumentMut>().map_err(|e| {
            let before = e.span().and_then(|span| text.get(..span.start));
            let line = before.map_or(0, |t| t.matches('\n').count());
            SettingsError::Malformed {
                message: format!("line {}: {}", line.saturating_add(1), e.message()),
            }
        })?;
        let settings = Self { doc };
        settings.check()?;
        Ok(settings)
    }

    /// Reads `path`: `Ok(None)` when it does not exist.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Io`], [`SettingsError::TooLarge`],
    /// [`SettingsError::NotUtf8`], and [`Settings::parse`]'s.
    pub fn load(path: &Path) -> Result<Option<Self>, SettingsError> {
        let Some(bytes) = read_capped(path)? else {
            return Ok(None);
        };
        let text = String::from_utf8(bytes).map_err(|_| SettingsError::NotUtf8 {
            path: path.to_path_buf(),
        })?;
        Self::parse(&text).map(Some)
    }

    /// The text this document writes: untouched parts byte for byte.
    pub fn to_text(&self) -> String {
        self.doc.to_string()
    }

    /// Writes the file atomically ([`write_atomic`]).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Io`].
    pub fn save(&self, path: &Path) -> Result<(), SettingsError> {
        write_atomic(path, self.to_text().as_bytes()).map_err(|source| SettingsError::Io {
            path: path.to_path_buf(),
            source,
        })
    }

    /// A `[paths]` entry, as stored (relative under a portable profile).
    pub fn path(&self, key: PathKey) -> Option<PathBuf> {
        self.get("paths", key.as_str())
            .and_then(Item::as_str)
            .map(PathBuf::from)
    }

    /// Sets (or, with `None`, removes) a `[paths]` entry.
    ///
    /// # Errors
    ///
    /// [`SettingsError::NonUtf8Path`].
    pub fn set_path(&mut self, key: PathKey, value: Option<&Path>) -> Result<(), SettingsError> {
        match value {
            Some(path) => {
                let text = path.to_str().ok_or_else(|| SettingsError::NonUtf8Path {
                    path: path.to_path_buf(),
                })?;
                self.set("paths", key.as_str(), Value::from(text));
            }
            None => {
                if let Some(table) = self.table_mut("paths") {
                    table.remove(key.as_str());
                }
            }
        }
        Ok(())
    }

    /// OURS: `[python]`, as written; off when the table is absent.
    pub fn python(&self) -> PythonSettings {
        let path = |key: &str| {
            self.get("python", key)
                .and_then(Item::as_str)
                .map(PathBuf::from)
        };
        let enabled = self.get("python", "enabled").and_then(Item::as_bool);
        PythonSettings {
            enabled: enabled == Some(true),
            refused: enabled == Some(false) || self.pref(PY4GW_PREF) == Some(PrefValue::Int(0)),
            home: path("home"),
            adapter: path("adapter"),
            reforged: path("reforged"),
            script: path("script"),
            no_widgets: self.get("python", "widgets").and_then(Item::as_bool) == Some(false),
        }
    }

    /// `[servers]`, as written; every field empty when the table is absent.
    pub fn servers(&self) -> ServersSettings {
        let text = |key: &str| {
            self.get("servers", key)
                .and_then(Item::as_str)
                .map(str::to_owned)
        };
        let file = self
            .get("servers", "file")
            .and_then(Item::as_array)
            .map_or_default(|hosts| {
                hosts
                    .iter()
                    .filter_map(|host| host.as_str().map(str::to_owned))
                    .collect()
            });
        ServersSettings {
            auth: text("auth"),
            portal: text("portal"),
            file,
            key: text("key"),
            key_file: text("key_file").map(PathBuf::from),
        }
    }

    /// Writes `[servers]` as `servers` has it: a field that is empty (or
    /// `None`) removes its key, so an all-empty value leaves retail.
    ///
    /// # Errors
    ///
    /// [`SettingsError::NonUtf8Path`] for `key_file`.
    pub fn set_servers(&mut self, servers: &ServersSettings) -> Result<(), SettingsError> {
        let key_file = match &servers.key_file {
            Some(path) => Some(
                path.to_str()
                    .ok_or_else(|| SettingsError::NonUtf8Path { path: path.clone() })?
                    .to_owned(),
            ),
            None => None,
        };
        let strings = [
            ("auth", servers.auth.clone()),
            ("portal", servers.portal.clone()),
            ("key", servers.key.clone()),
            ("key_file", key_file),
        ];
        for (key, value) in strings {
            match value.filter(|v| !v.is_empty()) {
                Some(value) => self.set("servers", key, Value::from(value)),
                None => {
                    if let Some(table) = self.table_mut("servers") {
                        table.remove(key);
                    }
                }
            }
        }
        if servers.file.is_empty() {
            if let Some(table) = self.table_mut("servers") {
                table.remove("file");
            }
        } else {
            let hosts: Array = servers.file.iter().map(String::as_str).collect();
            self.set("servers", "file", Value::from(hosts));
        }
        Ok(())
    }

    /// `[data] source`, when set.
    pub fn data_source(&self) -> Option<DataSource> {
        self.get("data", "source")
            .and_then(Item::as_str)
            .and_then(DataSource::parse)
    }

    /// Sets `[data] source`.
    pub fn set_data_source(&mut self, source: DataSource) {
        self.set("data", "source", Value::from(source.as_str()));
    }

    /// A `[launcher]` switch, when set.
    pub fn launcher_flag(&self, flag: LauncherFlag) -> Option<bool> {
        self.get("launcher", flag.as_str()).and_then(Item::as_bool)
    }

    /// Sets a `[launcher]` switch.
    pub fn set_launcher_flag(&mut self, flag: LauncherFlag, on: bool) {
        self.set("launcher", flag.as_str(), Value::from(on));
    }

    /// `[launcher] mode`, when set.
    pub fn launcher_mode(&self) -> Option<&str> {
        self.get("launcher", LAUNCHER_MODE).and_then(Item::as_str)
    }

    /// Sets `[launcher] mode`.
    pub fn set_launcher_mode(&mut self, mode: &str) {
        self.set("launcher", LAUNCHER_MODE, Value::from(mode));
    }

    /// A `[prefs]` value; `None` when unset or neither integer nor string.
    pub fn pref(&self, key: &str) -> Option<PrefValue> {
        let item = self.get("prefs", key)?;
        item.as_integer()
            .map(PrefValue::Int)
            .or_else(|| item.as_str().map(|s| PrefValue::Text(s.to_owned())))
    }

    /// Sets a `[prefs]` value.
    pub fn set_pref(&mut self, key: &str, value: PrefValue) {
        let value = match value {
            PrefValue::Int(n) => Value::from(n),
            PrefValue::Text(s) => Value::from(s),
        };
        self.set("prefs", key, value);
    }

    /// `[prefs]` as `eden-prefs.txt`'s text (the header, then one `Key
    /// value` line per integer or string key, `"@<character> <Key>"` keys
    /// as `@<character> <Key> <value>`), for the line codecs that read it
    /// (`crate::options::OptionsPrefs::decode` and `eden-cli`'s stores). A
    /// key of another type is not a pref line and is left out.
    pub fn prefs_text(&self) -> String {
        let mut text = format!("{}\n", crate::options::HEADER);
        if let Some(table) = self.doc.get("prefs").and_then(Item::as_table_like) {
            for (key, item) in table.iter() {
                let value = match (item.as_integer(), item.as_str()) {
                    (Some(n), _) => n.to_string(),
                    (None, Some(s)) => s.to_owned(),
                    (None, None) => continue,
                };
                text.push_str(key);
                text.push(' ');
                text.push_str(&value);
                text.push('\n');
            }
        }
        text
    }

    /// Makes `[prefs]` hold exactly `text`'s lines (the inverse of
    /// [`Settings::prefs_text`]): each `Key value` / `@<character> <Key>
    /// <value>` line is set by [`migrate_prefs`](Settings::migrate_prefs)'s
    /// rule (an integer stays an integer), a `Key` line with no value is
    /// the empty string, and an integer or string key the text no longer
    /// has is removed. Keys of other types, and the other tables, are kept.
    /// A text without the header sets nothing.
    pub fn set_prefs_text(&mut self, text: &str) {
        let mut lines = text.lines().map(str::trim);
        if lines.next() != Some(crate::options::HEADER) {
            return;
        }
        let mut wanted: Vec<(String, PrefValue)> = Vec::new();
        for line in lines.filter(|l| !l.is_empty()) {
            let (key, raw) = if line.starts_with(crate::options::CHARACTER_LINE) {
                let mut parts = line.splitn(3, char::is_whitespace);
                match (parts.next(), parts.next(), parts.next()) {
                    (Some(character), Some(key), raw) => {
                        (format!("{character} {key}"), raw.unwrap_or("").trim())
                    }
                    _ => continue,
                }
            } else {
                match line.split_once(' ') {
                    Some((key, raw)) => (key.to_owned(), raw.trim()),
                    None => (line.to_owned(), ""),
                }
            };
            let value = raw
                .parse::<i64>()
                .map_or_else(|_| PrefValue::Text(raw.to_owned()), PrefValue::Int);
            wanted.retain(|(k, _)| *k != key);
            wanted.push((key, value));
        }
        if let Some(table) = self.table_mut("prefs") {
            let stale: Vec<String> = table
                .iter()
                .filter(|(_, item)| item.is_integer() || item.is_str())
                .map(|(key, _)| key.to_owned())
                .filter(|key| !wanted.iter().any(|(k, _)| k == key))
                .collect();
            for key in stale {
                table.remove(&key);
            }
        }
        for (key, value) in wanted {
            if self.pref(&key) != Some(value.clone()) {
                self.set_pref(&key, value);
            }
        }
    }

    /// `[import] offered`: the import screen was shown and answered.
    pub fn import_offered(&self) -> bool {
        self.get("import", "offered")
            .and_then(Item::as_bool)
            .unwrap_or(false)
    }

    /// `[import] imported`: the legacy entries imported.
    pub fn imported(&self) -> Vec<String> {
        self.get("import", "imported")
            .and_then(Item::as_array)
            .map_or_default(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
    }

    /// Records the import screen's answer: `offered = true`, and the entries imported.
    pub fn record_import(&mut self, imported: &[&str]) {
        self.set("import", "offered", Value::from(true));
        self.set(
            "import",
            "imported",
            Value::Array(imported.iter().copied().collect::<Array>()),
        );
    }

    /// Writes an `eden-prefs.txt` text's lines into `[prefs]`: the
    /// header `eden-prefs 1` first, else nothing is migrated; `Key value`
    /// becomes `Key = value`, an integer staying an integer; a per-character
    /// line `@<character> <Key> <value>` becomes `"@<character> <Key>" =
    /// value`, so each character's prefs stay apart; a line with no value is
    /// skipped and logged. A later line for the same key wins, as in
    /// `crate::options`.
    pub fn migrate_prefs(&mut self, text: &str) -> Migration {
        let mut migration = Migration::default();
        let mut lines = (1_usize..).zip(text.lines().map(str::trim));
        if lines.next().map(|(_, line)| line) != Some(crate::options::HEADER) {
            migration
                .skipped
                .push(format!("not an `{}` file", crate::options::HEADER));
            tracing::warn!(file = PREFS_FILE, "no header; nothing migrated");
            return migration;
        }
        for (number, line) in lines.filter(|(_, l)| !l.is_empty()) {
            let parsed = if line.starts_with(crate::options::CHARACTER_LINE) {
                // The line is trimmed, so a value is never empty.
                line.split_once(char::is_whitespace)
                    .and_then(|(character, rest)| {
                        let (key, raw) = rest.trim_start().split_once(char::is_whitespace)?;
                        Some((format!("{character} {key}"), raw.trim_start()))
                    })
            } else {
                line.split_once(' ')
                    .map(|(key, raw)| (key.to_owned(), raw.trim()))
                    .filter(|(_, raw)| !raw.is_empty())
            };
            let Some((key, raw)) = parsed else {
                tracing::warn!(
                    file = PREFS_FILE,
                    number,
                    "a line that does not parse; skipped"
                );
                migration.skipped.push(format!("line {number}"));
                continue;
            };
            let value = raw
                .parse::<i64>()
                .map_or_else(|_| PrefValue::Text(raw.to_owned()), PrefValue::Int);
            self.set_pref(&key, value);
            migration.migrated = migration.migrated.saturating_add(1);
        }
        migration
    }

    /// The defaults with this file's `[paths]` and `[data]` tables carried
    /// over verbatim, unknown keys and comments in them included: the
    /// reset is of preferences, not of where things are. Every other table
    /// (`[launcher]`, `[graphics]`, `[prefs]`, `[import]`, unknown ones) is
    /// dropped.
    #[must_use]
    pub fn reset_keeping_locations(&self) -> Self {
        let mut doc = DocumentMut::new();
        for name in ["paths", "data"] {
            if let Some(item) = self.doc.get(name) {
                doc.insert(name, item.clone());
            }
        }
        Self { doc }
    }

    /// What a backup holds of this file: a new document with the options in
    /// `[prefs]` and nothing else. **An allow rule**: an option is a key the
    /// Options model knows and its value a number ([`OptionsPrefs`]), or one
    /// of [`BACKUP_KEYS`], also numbers. So no comment, no other table (folders,
    /// servers), no text and no key added later gets in by itself.
    #[must_use]
    pub fn for_backup(&self) -> Self {
        let mut out = Self::new();
        out.doc.insert("prefs", Item::Table(Table::new()));
        let text: String = self
            .prefs_text()
            .lines()
            .filter(|line| !names_character(line))
            .fold(String::new(), |text, line| text + line + "\n");
        out.set_prefs_text(&OptionsPrefs::decode(&text).0.merge_into(""));
        for key in BACKUP_KEYS {
            if let Some(value) = self.pref(key).filter(PrefValue::is_numbers) {
                out.set_pref(key, value);
            }
        }
        out
    }

    /// This file's text for a bug report: the login account ([`EMAIL_KEY`]),
    /// every `[servers]` value, and each whole path in `[paths]` and
    /// `[import]` that `in_home` does not know read [`HIDDEN`], by their
    /// keys; comment lines go, as one may keep an old value. Characters are
    /// the caller's.
    #[must_use]
    pub fn for_report(&self, in_home: impl Fn(&str) -> bool) -> String {
        let mut out = self.clone();
        if out.get("prefs", EMAIL_KEY).is_some() {
            out.set("prefs", EMAIL_KEY, Value::from(HIDDEN));
        }
        let hidden = |value: &str| is_whole_path(value) && !in_home(value);
        for (name, all) in [("servers", true), ("paths", false), ("import", false)] {
            let Some(table) = out.table_mut(name) else {
                continue;
            };
            for (_, item) in table.iter_mut() {
                if all || item.as_str().is_some_and(hidden) {
                    *item = Item::Value(Value::from(HIDDEN));
                } else if let Some(list) = item.as_array_mut() {
                    for value in list.iter_mut() {
                        if value.as_str().is_some_and(hidden) {
                            *value = Value::from(HIDDEN);
                        }
                    }
                }
            }
        }
        out.to_text()
            .split_inclusive('\n')
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect()
    }

    /// This file with a backup's options in place of its own (`archive`, of
    /// which only [`Self::for_backup`]'s part is taken); everything a backup
    /// does not hold stays as it is here.
    #[must_use]
    pub fn restored_from(&self, archive: &Self) -> Self {
        let archive = archive.for_backup();
        let now = self.prefs_text();
        let mut text = OptionsPrefs::decode(&archive.prefs_text())
            .0
            .merge_into(&now);
        for line in now.lines().filter(|line| names_character(line)) {
            text.push_str(line);
            text.push('\n');
        }
        let mut out = self.clone();
        out.set_prefs_text(&text);
        for key in BACKUP_KEYS {
            if let Some(value) = archive.pref(key) {
                out.set_pref(key, value);
            }
        }
        out
    }

    /// Each named table is a table, and each typed key has its type.
    fn check(&self) -> Result<(), SettingsError> {
        for name in TABLES {
            if self.doc.get(name).is_some_and(|item| !item.is_table_like()) {
                return Err(SettingsError::WrongType {
                    key: name.to_owned(),
                    expected: "a table",
                });
            }
        }
        for key in PathKey::ALL {
            self.expect("paths", key.as_str(), "a string", Item::is_str)?;
        }
        self.expect("data", "source", "a string", Item::is_str)?;
        if let Some(value) = self.get("data", "source").and_then(Item::as_str)
            && DataSource::parse(value).is_none()
        {
            return Err(SettingsError::UnknownDataSource {
                value: value.to_owned(),
            });
        }
        self.expect("launcher", LAUNCHER_MODE, "a string", Item::is_str)?;
        for flag in LauncherFlag::ALL {
            self.expect("launcher", flag.as_str(), "true or false", Item::is_bool)?;
        }
        for key in SERVERS_STRINGS {
            self.expect("servers", key, "a string", Item::is_str)?;
        }
        self.expect("servers", "file", "an array of strings", |item| {
            item.as_array()
                .is_some_and(|a| a.iter().all(|v| v.as_str().is_some()))
        })?;
        for key in ["enabled", "widgets"] {
            self.expect("python", key, "true or false", Item::is_bool)?;
        }
        for key in PYTHON_STRINGS {
            self.expect("python", key, "a string", Item::is_str)?;
        }
        self.expect("import", "offered", "true or false", Item::is_bool)?;
        self.expect("import", "imported", "an array of strings", |item| {
            item.as_array()
                .is_some_and(|a| a.iter().all(|v| v.as_str().is_some()))
        })?;
        Ok(())
    }

    /// `table.key`, when present, satisfies `ok`.
    fn expect(
        &self,
        table: &str,
        key: &str,
        expected: &'static str,
        ok: impl Fn(&Item) -> bool,
    ) -> Result<(), SettingsError> {
        match self.get(table, key) {
            Some(item) if !ok(item) => Err(SettingsError::WrongType {
                key: format!("{table}.{key}"),
                expected,
            }),
            _ => Ok(()),
        }
    }

    fn get(&self, table: &str, key: &str) -> Option<&Item> {
        self.doc.get(table)?.as_table_like()?.get(key)
    }

    fn table_mut(&mut self, table: &str) -> Option<&mut dyn TableLike> {
        self.doc.get_mut(table)?.as_table_like_mut()
    }

    /// Sets `table.key`, making the table when it is absent.
    fn set(&mut self, table: &str, key: &str, value: Value) {
        let item = self
            .doc
            .entry(table)
            .or_insert_with(|| Item::Table(Table::new()));
        if !item.is_table_like() {
            *item = Item::Table(Table::new());
        }
        if let Some(table) = item.as_table_like_mut() {
            table.insert(key, Item::Value(value));
        }
    }
}

/// The profile's settings: `eden.toml` when it exists (and then
/// `eden-prefs.txt` is never read); else `eden-prefs.txt` migrated once,
/// with `eden.toml` written so the migration does not repeat and the old
/// file left unchanged; else defaults, nothing written.
///
/// # Errors
///
/// [`Settings::load`]'s, for either file, and [`Settings::save`]'s.
pub fn load_or_migrate(profile_root: &Path) -> Result<(Settings, Loaded), SettingsError> {
    let path = profile_root.join(SETTINGS_FILE);
    if let Some(settings) = Settings::load(&path)? {
        return Ok((settings, Loaded::Existing));
    }
    let prefs_path = profile_root.join(PREFS_FILE);
    let Some(bytes) = read_capped(&prefs_path)? else {
        return Ok((Settings::new(), Loaded::Fresh));
    };
    let text = String::from_utf8(bytes).map_err(|_| SettingsError::NotUtf8 { path: prefs_path })?;
    let mut settings = Settings::new();
    let migration = settings.migrate_prefs(&text);
    settings.save(&path)?;
    Ok((settings, Loaded::Migrated(migration)))
}

/// Writes `bytes` to `path` atomically: a temp file beside it, synced, then
/// renamed over it. The folder is made when missing.
///
/// # Errors
///
/// The failing step's error; the temp file is removed on a failed write or
/// rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let temp = write_temp(path, bytes)?;
    std::fs::rename(&temp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temp);
    })
}

/// The first half of [`write_atomic`]: the synced temp file, not renamed.
fn write_temp(path: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(parent) = parent {
        std::fs::create_dir_all(parent)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".tmp-{}", std::process::id()));
    let temp = path.with_file_name(name);
    let mut file = std::fs::File::create(&temp)?;
    if let Err(error) = fill(&mut file, bytes) {
        // A failed write (a full disk) must not leave its temp file behind.
        drop(file);
        let _ = std::fs::remove_file(&temp);
        return Err(error);
    }
    Ok(temp)
}

#[cfg(test)]
thread_local! {
    /// Test seam: the next temp file's write fails once it is created.
    pub(crate) static FAIL_TEMP_WRITE: std::cell::Cell<bool> =
        const { std::cell::Cell::new(false) };
}

/// `bytes` into the new temp file, synced.
fn fill(file: &mut std::fs::File, bytes: &[u8]) -> std::io::Result<()> {
    #[cfg(test)]
    if FAIL_TEMP_WRITE.replace(false) {
        return Err(std::io::Error::other("a failed write"));
    }
    file.write_all(bytes)?;
    file.sync_all()
}

/// At most [`MAX_SETTINGS_BYTES`] of `path`; `Ok(None)` when missing.
pub(super) fn read_capped(path: &Path) -> Result<Option<Vec<u8>>, SettingsError> {
    let io = |source| SettingsError::Io {
        path: path.to_path_buf(),
        source,
    };
    let file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io(e)),
    };
    let mut bytes = Vec::new();
    let limit = u64::try_from(MAX_SETTINGS_BYTES)
        .unwrap_or(u64::MAX)
        .saturating_add(1);
    file.take(limit).read_to_end(&mut bytes).map_err(io)?;
    if bytes.len() > MAX_SETTINGS_BYTES {
        return Err(SettingsError::TooLarge {
            path: path.to_path_buf(),
        });
    }
    Ok(Some(bytes))
}

#[cfg(test)]
mod tests;
