//! The settings tests (the keys and `[data]`). Every file
//! is in a temp folder.

use super::{
    DataSource, LauncherFlag, Loaded, MAX_SETTINGS_BYTES, PREFS_FILE, PathKey, PrefValue,
    SETTINGS_FILE, Settings, SettingsError, load_or_migrate, write_temp,
};
use crate::setup::test_dir::TempDir;
use std::path::{Path, PathBuf};

/// Each of the three sources survives a write and a read.
#[test]
fn each_data_source_round_trips() {
    for source in DataSource::ALL {
        let mut settings = Settings::new();
        settings.set_data_source(source);
        let text = settings.to_text();
        assert!(
            text.contains(&format!("source = \"{}\"", source.as_str())),
            "{text}"
        );
        let back = Settings::parse(&text).expect("parses");
        assert_eq!(back.data_source(), Some(source));
    }
}

/// Any other `[data] source` is refused at parse, a near miss included, and
/// a non-string is the wrong type.
#[test]
fn an_unknown_data_source_is_refused() {
    for value in ["gwdat", "Container", "container-then-gwdat", ""] {
        let text = format!("[data]\nsource = \"{value}\"\n");
        let error = Settings::parse(&text).expect_err(value);
        assert!(
            matches!(&error, SettingsError::UnknownDataSource { value: v } if v == value),
            "{value}: {error:?}"
        );
    }
    let error = Settings::parse("[data]\nsource = 1\n").expect_err("number");
    assert!(
        matches!(error, SettingsError::WrongType { .. }),
        "{error:?}"
    );
}

/// A rewrite keeps comments, unknown keys in a known table, and an unknown
/// table, byte for byte.
#[test]
fn a_rewrite_keeps_comments_and_keys_it_does_not_know() {
    let text = "\
# Written by a later Eden; keep this line.
[paths]
# the shared container
gw_dat = 'D:\\Guild Wars\\Gw_copy.dat'
future_path = \"/x\" # a key this Eden does not know

[future]
list = [1, 2, 3]
";
    let mut settings = Settings::parse(text).expect("parses");
    settings
        .set_path(PathKey::Container, Some(Path::new("../eden.container")))
        .expect("utf-8");
    settings.set_data_source(DataSource::ContainerThenGameDat);
    let out = settings.to_text();
    for line in [
        "# Written by a later Eden; keep this line.",
        "# the shared container",
        "gw_dat = 'D:\\Guild Wars\\Gw_copy.dat'",
        "future_path = \"/x\" # a key this Eden does not know",
        "[future]",
        "list = [1, 2, 3]",
    ] {
        assert!(out.contains(line), "lost {line:?}:\n{out}");
    }
    let back = Settings::parse(&out).expect("parses");
    assert_eq!(
        back.path(PathKey::Container),
        Some(PathBuf::from("../eden.container"))
    );
    assert_eq!(
        back.path(PathKey::GameDat),
        Some(PathBuf::from(r"D:\Guild Wars\Gw_copy.dat"))
    );
}

/// Every `[paths]` key round-trips, backslashes, spaces and quotes included,
/// and `None` removes one.
#[test]
fn every_path_key_round_trips() {
    let keys = [
        PathKey::Container,
        PathKey::GameDat,
        PathKey::GameExe,
        PathKey::Accounts,
        PathKey::Logs,
        PathKey::Captures,
    ];
    let mut settings = Settings::new();
    for (i, key) in keys.iter().enumerate() {
        let path = PathBuf::from(format!(r"C:\Program Files (x86)\Guild Wars {i}\it's"));
        settings.set_path(*key, Some(&path)).expect("utf-8");
    }
    settings.set_path(PathKey::Logs, None).expect("remove");
    let back = Settings::parse(&settings.to_text()).expect("parses");
    for (i, key) in keys.iter().enumerate() {
        let expected = (*key != PathKey::Logs)
            .then(|| PathBuf::from(format!(r"C:\Program Files (x86)\Guild Wars {i}\it's")));
        assert_eq!(back.path(*key), expected, "{key:?}");
    }
}

/// The other typed tables round-trip.
#[test]
fn launcher_prefs_and_import_round_trip() {
    let mut settings = Settings::new();
    settings.set_launcher_flag(LauncherFlag::SafeMode, true);
    settings.set_launcher_flag(LauncherFlag::Skip, false);
    settings.set_launcher_mode("explorer");
    settings.set_pref("ChatState", PrefValue::Int(2));
    settings.set_pref("@ab12 WeaponSet1", PrefValue::Text("x y".to_owned()));
    settings.record_import(&["eden-prefs.txt", "Templates"]);
    let back = Settings::parse(&settings.to_text()).expect("parses");
    assert_eq!(back.launcher_flag(LauncherFlag::SafeMode), Some(true));
    assert_eq!(back.launcher_flag(LauncherFlag::Skip), Some(false));
    assert_eq!(back.launcher_flag(LauncherFlag::VersionCheck), None);
    assert_eq!(back.launcher_mode(), Some("explorer"));
    assert_eq!(back.pref("ChatState"), Some(PrefValue::Int(2)));
    assert_eq!(
        back.pref("@ab12 WeaponSet1"),
        Some(PrefValue::Text("x y".to_owned()))
    );
    assert!(back.import_offered());
    assert_eq!(back.imported(), ["eden-prefs.txt", "Templates"]);
}

/// A known key or table of the wrong type is refused, naming it.
#[test]
fn a_wrong_typed_value_is_refused() {
    for (text, key) in [
        ("[paths]\ncontainer = 5\n", "paths.container"),
        ("paths = 3\n", "paths"),
        ("[launcher]\nskip = \"yes\"\n", "launcher.skip"),
        ("[launcher]\nmode = true\n", "launcher.mode"),
        ("[import]\noffered = 1\n", "import.offered"),
        ("[import]\nimported = [\"a\", 1]\n", "import.imported"),
        ("prefs = \"x\"\n", "prefs"),
        ("graphics = [1]\n", "graphics"),
    ] {
        let error = Settings::parse(text).expect_err(text);
        assert!(
            matches!(&error, SettingsError::WrongType { key: k, .. } if k == key),
            "{text:?}: {error:?}"
        );
    }
}

/// Not TOML is refused, with no partial settings.
#[test]
fn malformed_text_is_refused() {
    for text in [
        "[paths\n",
        "a = \n",
        "a = 1\na = 2\n",
        "[data]\nsource = \"container\n",
    ] {
        let error = Settings::parse(text).expect_err(text);
        assert!(
            matches!(error, SettingsError::Malformed { .. }),
            "{text:?}: {error:?}"
        );
    }
}

/// The error for a broken file names the line and quotes none of it: the
/// line can hold the login account.
#[test]
fn a_parse_error_names_the_line_and_quotes_nothing() {
    let text = "[prefs]\nVolMaster = 80\nEmail = \"o'name@example\n";
    let shown = Settings::parse(text).expect_err("broken").to_string();
    assert!(shown.contains("line 3"), "{shown}");
    assert!(!shown.contains("name@"), "{shown}");
}

/// The size cap is exact: a file of `MAX_SETTINGS_BYTES` loads, one byte
/// more is refused. A non-UTF-8 file is refused; a missing one is `None`.
#[test]
fn the_file_is_capped_utf8_and_optional() {
    let dir = TempDir::new("settings-cap");
    let path = dir.path().join(SETTINGS_FILE);
    let mut at_cap = String::from("#");
    at_cap.push_str(&"x".repeat(MAX_SETTINGS_BYTES - 2));
    at_cap.push('\n');
    assert_eq!(at_cap.len(), MAX_SETTINGS_BYTES);
    std::fs::write(&path, &at_cap).expect("write");
    assert!(Settings::load(&path).expect("at the cap").is_some());
    at_cap.insert(0, '#');
    std::fs::write(&path, &at_cap).expect("write");
    let error = Settings::load(&path).expect_err("over the cap");
    assert!(matches!(error, SettingsError::TooLarge { .. }), "{error:?}");
    std::fs::write(&path, [b'a', b'=', 0xff, 0xfe]).expect("write");
    let error = Settings::load(&path).expect_err("not utf-8");
    assert!(matches!(error, SettingsError::NotUtf8 { .. }), "{error:?}");
    std::fs::remove_file(&path).expect("remove");
    assert!(Settings::load(&path).expect("missing").is_none());
}

/// A write interrupted before its rename (the temp file left behind) leaves
/// the old `eden.toml` intact, and the next save still lands cleanly.
#[test]
fn an_interrupted_write_leaves_the_old_file() {
    let dir = TempDir::new("settings-atomic");
    let path = dir.path().join(SETTINGS_FILE);
    let mut old = Settings::new();
    old.set_data_source(DataSource::Container);
    old.save(&path).expect("save");
    let old_bytes = std::fs::read(&path).expect("read");

    let mut new = Settings::new();
    new.set_data_source(DataSource::GameDat);
    let temp = write_temp(&path, new.to_text().as_bytes()).expect("temp");
    assert_ne!(temp, path);
    assert_eq!(
        std::fs::read(&path).expect("read"),
        old_bytes,
        "old file intact"
    );
    let loaded = Settings::load(&path).expect("load").expect("present");
    assert_eq!(loaded.data_source(), Some(DataSource::Container));

    new.save(&path).expect("save");
    let loaded = Settings::load(&path).expect("load").expect("present");
    assert_eq!(loaded.data_source(), Some(DataSource::GameDat));
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .expect("read")
        .map(|e| e.expect("entry").file_name())
        .collect();
    assert_eq!(names, [SETTINGS_FILE], "no temp file left");
}

/// A write that fails after its temp file is made removes that file. Catches a
/// temp file left beside the target on every failed save.
#[test]
fn a_failed_write_leaves_no_temp_file() {
    let dir = TempDir::new("settings-failed-write");
    let path = dir.path().join(SETTINGS_FILE);
    super::FAIL_TEMP_WRITE.set(true);
    assert!(super::write_atomic(&path, b"data_source = 1\n").is_err());
    let names: Vec<_> = std::fs::read_dir(dir.path())
        .expect("read")
        .map(|e| e.expect("entry").file_name())
        .collect();
    assert!(names.is_empty(), "{names:?}");
}

/// The migration: every pref kind, an unknown key, a per-character line,
/// a malformed line. An integer stays an integer; anything else is text.
#[test]
fn the_prefs_file_migrates_line_by_line() {
    let text = "\
eden-prefs 1
ChatState 2
Offset -7
HiddenWindows 3,17,40

FuturePref hello world
@ab12cd WeaponSet1 1
@ab12cd WeaponSet2 0
@ef34 WeaponSet1 0
NoValue
@ab12cd Broken
@ab12cd  Later  two words
ChatState 3
";
    let mut settings = Settings::new();
    let migration = settings.migrate_prefs(text);
    assert_eq!(
        settings.pref("ChatState"),
        Some(PrefValue::Int(3)),
        "later line wins"
    );
    assert_eq!(settings.pref("Offset"), Some(PrefValue::Int(-7)));
    assert_eq!(
        settings.pref("HiddenWindows"),
        Some(PrefValue::Text("3,17,40".to_owned()))
    );
    assert_eq!(
        settings.pref("FuturePref"),
        Some(PrefValue::Text("hello world".to_owned()))
    );
    assert_eq!(settings.pref("@ab12cd WeaponSet1"), Some(PrefValue::Int(1)));
    assert_eq!(settings.pref("@ab12cd WeaponSet2"), Some(PrefValue::Int(0)));
    assert_eq!(settings.pref("@ef34 WeaponSet1"), Some(PrefValue::Int(0)));
    assert_eq!(
        settings.pref("@ab12cd Later"),
        Some(PrefValue::Text("two words".to_owned()))
    );
    assert_eq!(migration.migrated, 9);
    assert_eq!(migration.skipped, ["line 10", "line 11"]);
    let back = Settings::parse(&settings.to_text()).expect("parses");
    assert_eq!(back.pref("Offset"), Some(PrefValue::Int(-7)));
}

/// Without the header nothing is migrated (as `crate::options` reads it).
#[test]
fn a_prefs_file_without_its_header_migrates_nothing() {
    let mut settings = Settings::new();
    let migration = settings.migrate_prefs("ChatState 2\nOffset 1\n");
    assert_eq!(migration.migrated, 0);
    assert_eq!(settings.pref("ChatState"), None);
    assert_eq!(migration.skipped.len(), 1);
}

/// The migration runs once: `eden.toml` is written, `eden-prefs.txt` is
/// left byte-identical, and once `eden.toml` exists the old file is never
/// read again.
#[test]
fn the_migration_runs_once_and_leaves_the_old_file() {
    let dir = TempDir::new("settings-migrate");
    let prefs = dir.path().join(PREFS_FILE);
    std::fs::write(&prefs, "eden-prefs 1\nChatState 2\n").expect("write");
    let before = std::fs::read(&prefs).expect("read");

    let (settings, loaded) = load_or_migrate(dir.path()).expect("migrates");
    assert!(
        matches!(loaded, Loaded::Migrated(ref m) if m.migrated == 1),
        "{loaded:?}"
    );
    assert_eq!(settings.pref("ChatState"), Some(PrefValue::Int(2)));
    assert!(dir.path().join(SETTINGS_FILE).is_file());
    assert_eq!(
        std::fs::read(&prefs).expect("read"),
        before,
        "old file unchanged"
    );

    std::fs::write(&prefs, "eden-prefs 1\nChatState 4\nNewKey 1\n").expect("write");
    let (settings, loaded) = load_or_migrate(dir.path()).expect("loads");
    assert_eq!(loaded, Loaded::Existing);
    assert_eq!(settings.pref("ChatState"), Some(PrefValue::Int(2)));
    assert_eq!(settings.pref("NewKey"), None);
}

/// Neither file: defaults, and nothing is written.
#[test]
fn no_files_is_fresh_defaults_and_writes_nothing() {
    let dir = TempDir::new("settings-fresh");
    let (settings, loaded) = load_or_migrate(dir.path()).expect("fresh");
    assert_eq!(loaded, Loaded::Fresh);
    assert_eq!(settings.data_source(), None);
    assert_eq!(std::fs::read_dir(dir.path()).expect("read").count(), 0);
}

/// `[prefs]` as the old line text and back (the settings callers' bridge): every
/// integer and string key is a line, a character key keeps its `@` form,
/// a key the new text drops is removed, a comment and a non-pref key and
/// the other tables survive.
///
/// Fixture: a `[prefs]` with an int, a string, a character key, a bool (not
/// a pref line) and a comment, beside `[paths]`.
/// Fails when `set_prefs_text` skips the stale-key removal (`Gone` stays), or
/// when `prefs_text` writes a bool as a line.
#[test]
fn prefs_round_trip_through_the_line_text() {
    // The comment sits on a key the new text leaves unchanged, which is
    // therefore not rewritten.
    let text = "[paths]\ncontainer = \"c\"\n\n[prefs]\nVolMaster = 80\n# kept\n\
                Email = \"a@b.c\"\n\"@0a1b2c3d4e5f6a7b QuickChat\" = 1\nGone = 3\nFlagged = true\n";
    let mut settings = Settings::parse(text).expect("parses");
    assert_eq!(
        settings.prefs_text(),
        "eden-prefs 1\nVolMaster 80\nEmail a@b.c\n@0a1b2c3d4e5f6a7b QuickChat 1\nGone 3\n"
    );
    settings.set_prefs_text(
        "eden-prefs 1\nVolMaster 75\nEmail a@b.c\n@0a1b2c3d4e5f6a7b QuickChat 2\nNew word here\nBare\n",
    );
    assert_eq!(settings.pref("VolMaster"), Some(PrefValue::Int(75)));
    assert_eq!(
        settings.pref("@0a1b2c3d4e5f6a7b QuickChat"),
        Some(PrefValue::Int(2))
    );
    assert_eq!(
        settings.pref("New"),
        Some(PrefValue::Text("word here".to_owned()))
    );
    assert_eq!(settings.pref("Bare"), Some(PrefValue::Text(String::new())));
    assert_eq!(settings.pref("Gone"), None, "a dropped key is removed");
    let out = settings.to_text();
    assert!(out.contains("# kept"), "{out}");
    assert!(out.contains("Flagged = true"), "{out}");
    assert_eq!(settings.path(PathKey::Container), Some(PathBuf::from("c")));
    // No header: nothing changes.
    let before = settings.to_text();
    settings.set_prefs_text("VolMaster 1\n");
    assert_eq!(settings.to_text(), before);
}

/// A file where every key Eden knows, and one of each kind it does not, holds
/// a private word: none of it is in a backup, and a restore over the file
/// changes none of it. The keys come from the tables themselves, so a new one
/// is covered. **Fails if** any table, text value, comment or character's name
/// gets through.
#[test]
fn no_text_of_the_settings_gets_into_a_backup() {
    use crate::options::SPECS;
    use std::fmt::Write as _;
    let mut text = String::from("# privateword\nprivateword = 1\n[paths]\n");
    for key in PathKey::ALL {
        let _ = writeln!(text, "{} = \"C:/Users/privateword\"", key.as_str());
    }
    text.push_str("[data]\nsource = \"gw-dat\"\nother = \"privateword\"\n");
    text.push_str("[launcher]\nmode = \"privateword\"\n[graphics]\nx = \"privateword\"\n");
    text.push_str("[import]\nimported = [\"privateword\"]\n[later]\nx = \"privateword\"\n");
    text.push_str("[servers]\nfile = [\"privateword\"]\n");
    for key in super::SERVERS_STRINGS {
        let _ = writeln!(text, "{key} = \"privateword\"");
    }
    text.push_str("[prefs]\n# privateword\n");
    let own = |s: &&crate::options::PrefSpec| crate::options::save::is_char_pref(s.id);
    assert!(SPECS.iter().any(|s| own(&s)), "a per-character option");
    for spec in SPECS.iter().filter(own) {
        let _ = writeln!(text, "\"@privateword {}\" = 1", spec.key);
    }
    let others = ["Email", "EdenOsWindow", "Later", "HiddenWindows"];
    let known = SPECS.iter().map(|s| s.key).chain(super::BACKUP_KEYS);
    for key in known.chain(others) {
        let _ = writeln!(text, "{key} = \"privateword\"");
    }
    let private = Settings::parse(&text).expect("parses");
    assert_eq!(private.for_backup().to_text(), "[prefs]\n");
    // The model owns its keys, so its unreadable values go; the rest stays.
    let mut now = Settings::parse(&text).expect("parses");
    for key in SPECS.iter().map(|s| s.key).chain(["HiddenWindows"]) {
        now.table_mut("prefs").expect("prefs").remove(key);
    }
    let restored = private.restored_from(&Settings::new());
    assert_eq!(restored.to_text(), now.to_text());
}

/// Every option that is set comes back, a character's own too, and one that
/// was at its default when the backup was made is at its default again.
/// **Fails if** a key the Options model writes is not in the backup.
#[test]
fn every_option_comes_back_from_a_backup() {
    use crate::options::{OptionsPrefs, SPECS};
    let mut prefs = OptionsPrefs::new();
    prefs.set_character(Some("0123456789abcdef".to_owned()));
    for spec in SPECS {
        prefs.set(spec.id, spec.default ^ 1);
    }
    prefs.set(crate::options::PrefId::WindowVisible(7), 0);
    let mut set = Settings::new();
    set.set_prefs_text(&prefs.merge_into(""));
    set.set_pref("ChatState", PrefValue::Int(2));
    set.set_pref("HeroPanelSlot", PrefValue::Text("1:10.5,-20".to_owned()));
    let archive = Settings::parse(&set.for_backup().to_text()).expect("parses");
    assert_eq!(archive.prefs_text(), set.prefs_text());
    let back = Settings::new().restored_from(&archive);
    let model = |s: &Settings| OptionsPrefs::decode(&s.prefs_text());
    assert_eq!(model(&back), model(&set));
    assert_eq!(back.pref("HeroPanelSlot"), set.pref("HeroPanelSlot"));
    let reset = set.restored_from(&Settings::new());
    assert_eq!(model(&reset).0, OptionsPrefs::new());
}

/// OURS: `[python]` is off without its switch, and its keys have their types.
#[test]
fn the_python_script_is_off_by_default() {
    assert!(!Settings::new().python().enabled);
    let given = Settings::parse("[python]\nscript = 'a.py'\n").expect("parses");
    assert!(
        !given.python().enabled,
        "a script alone switches nothing on"
    );
    assert_eq!(given.python().script, Some(PathBuf::from("a.py")));
    let on = Settings::parse("[python]\nenabled = true\n").expect("parses");
    assert!(on.python().enabled && !on.python().no_widgets);
    assert!(!on.python().refused && !Settings::new().python().refused);
    for off in ["[python]\nenabled = false\n", "[prefs]\nEdenPy4Gw = 0\n"] {
        assert!(
            Settings::parse(off).expect("parses").python().refused,
            "{off}"
        );
    }
    let bare = Settings::parse("[python]\nwidgets = false\n").expect("parses");
    assert!(bare.python().no_widgets);
    for wrong in [
        "[python]\nenabled = 1\n",
        "[python]\nhome = 3\n",
        "python = 1\n",
    ] {
        assert!(Settings::parse(wrong).is_err(), "{wrong}");
    }
}
