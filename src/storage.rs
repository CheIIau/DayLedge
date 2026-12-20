//! Atomic JSON persistence for `%APPDATA%\DayLedge\data.json`.
//!
//! Writes go to `data.json.tmp`, are fsynced, then atomically renamed over `data.json`.
//! The previous valid document is kept as `data.json.bak` for corruption recovery.

use crate::domain::models::{AppData, SCHEMA_VERSION};
use directories::BaseDirs;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::PathBuf;

pub const DATA_FILE: &str = "data.json";
pub const BACKUP_FILE: &str = "data.json.bak";
pub const BACKUP_TEMP_FILE: &str = "data.json.bak.tmp";
pub const TEMP_FILE: &str = "data.json.tmp";
pub const CORRUPT_FILE: &str = "data.json.corrupt";

/// Resolved storage locations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoragePaths {
    pub data_dir: PathBuf,
}

impl StoragePaths {
    /// `%APPDATA%\DayLedge` (Roaming AppData on Windows).
    pub fn discover() -> Self {
        let base = BaseDirs::new()
            .map(|dirs| dirs.data_dir().to_path_buf())
            .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            data_dir: base.join("DayLedge"),
        }
    }

    /// Explicit directory, used by tests and tooling.
    #[cfg(test)]
    pub fn in_dir(dir: impl Into<PathBuf>) -> Self {
        Self {
            data_dir: dir.into(),
        }
    }

    pub fn data_file(&self) -> PathBuf {
        self.data_dir.join(DATA_FILE)
    }

    pub fn backup_file(&self) -> PathBuf {
        self.data_dir.join(BACKUP_FILE)
    }

    pub fn backup_temp_file(&self) -> PathBuf {
        self.data_dir.join(BACKUP_TEMP_FILE)
    }

    pub fn temp_file(&self) -> PathBuf {
        self.data_dir.join(TEMP_FILE)
    }

    pub fn corrupt_file(&self) -> PathBuf {
        self.data_dir.join(CORRUPT_FILE)
    }
}

/// Where the loaded document came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadSource {
    /// Loaded from `data.json`.
    Primary,
    /// Primary was missing/corrupt; restored from `data.json.bak`.
    Backup,
    /// No usable data; defaults were created.
    Fresh,
    /// Written by a newer schema; the file is left untouched and writes are disabled.
    Unsupported,
    /// Primary could not be read (transient I/O/lock); fallback data is read-only.
    ReadError,
}

/// Result of a load attempt, including any non-fatal warnings to surface.
#[derive(Debug)]
pub struct Loaded {
    pub data: AppData,
    pub source: LoadSource,
    pub warnings: Vec<String>,
}

/// Loads the document, recovering from the rolling backup when needed.
pub fn load(paths: &StoragePaths) -> Loaded {
    load_inner(paths)
}

fn load_inner(paths: &StoragePaths) -> Loaded {
    let mut warnings = Vec::new();
    let primary = paths.data_file();
    let backup = paths.backup_file();

    match fs::read_to_string(&primary) {
        Ok(text) => {
            if let Some(version) = raw_schema_version(&text)
                && version > SCHEMA_VERSION as u64
            {
                return Loaded {
                    data: AppData::default(),
                    source: LoadSource::Unsupported,
                    warnings: vec![format!(
                        "data.json uses schema {version} (supported: {SCHEMA_VERSION}); writes are disabled"
                    )],
                };
            }
            match parse_document(&text) {
                Ok(mut data) => {
                    warnings.extend(data.sanitize_with_warnings());
                    Loaded {
                        data,
                        source: LoadSource::Primary,
                        warnings,
                    }
                }
                Err(error) => {
                    warnings.push(format!("data.json is unreadable ({error}); trying backup"));
                    // Keep the unreadable file for manual recovery before replacing it.
                    preserve_corrupt(paths, &mut warnings);
                    if let Some(version) = backup_newer_schema(paths) {
                        warnings.push(newer_backup_warning(version));
                        return Loaded {
                            data: AppData::default(),
                            source: LoadSource::Unsupported,
                            warnings,
                        };
                    }
                    match restore_backup(paths) {
                        Ok((data, sanitize_warnings, write_error)) => {
                            warnings.extend(sanitize_warnings);
                            let source = if write_error.is_some() {
                                LoadSource::ReadError
                            } else {
                                LoadSource::Backup
                            };
                            if let Some(warning) = write_error {
                                warnings.push(warning);
                            }
                            Loaded {
                                data,
                                source,
                                warnings,
                            }
                        }
                        Err(backup_error) => {
                            warnings.push(backup_error);
                            preserve_corrupt(paths, &mut warnings);
                            Loaded {
                                data: AppData::default(),
                                source: LoadSource::Fresh,
                                warnings,
                            }
                        }
                    }
                }
            }
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            if backup.exists() {
                if let Some(version) = backup_newer_schema(paths) {
                    warnings.push(newer_backup_warning(version));
                    return Loaded {
                        data: AppData::default(),
                        source: LoadSource::Unsupported,
                        warnings,
                    };
                }
                match restore_backup(paths) {
                    Ok((data, sanitize_warnings, write_error)) => {
                        warnings.extend(sanitize_warnings);
                        let source = if write_error.is_some() {
                            LoadSource::ReadError
                        } else {
                            LoadSource::Backup
                        };
                        if let Some(warning) = write_error {
                            warnings.push(warning);
                        }
                        Loaded {
                            data,
                            source,
                            warnings,
                        }
                    }
                    Err(backup_error) => {
                        warnings.push(backup_error);
                        Loaded {
                            data: AppData::default(),
                            source: LoadSource::Fresh,
                            warnings,
                        }
                    }
                }
            } else {
                Loaded {
                    data: AppData::default(),
                    source: LoadSource::Fresh,
                    warnings,
                }
            }
        }
        Err(error) => {
            warnings.push(format!("could not read data.json: {error}"));
            // Never rename or overwrite a file we merely failed to read; it may be valid
            // and temporarily locked by an AV/indexer. Fall back to the backup in memory.
            match read_backup_data(paths) {
                Ok((data, sanitize_warnings)) => {
                    warnings.extend(sanitize_warnings);
                    Loaded {
                        data,
                        source: LoadSource::ReadError,
                        warnings,
                    }
                }
                Err(backup_error) => {
                    warnings.push(backup_error);
                    Loaded {
                        data: AppData::default(),
                        source: LoadSource::ReadError,
                        warnings,
                    }
                }
            }
        }
    }
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn parse_document(text: &str) -> Result<AppData, String> {
    let data: AppData = serde_json::from_str(strip_bom(text)).map_err(|error| error.to_string())?;
    Ok(data)
}

fn raw_schema_version(text: &str) -> Option<u64> {
    serde_json::from_str::<serde_json::Value>(strip_bom(text))
        .ok()?
        .get("schema_version")?
        .as_u64()
}

fn backup_newer_schema(paths: &StoragePaths) -> Option<u64> {
    let text = fs::read_to_string(paths.backup_file()).ok()?;
    let version = raw_schema_version(&text)?;
    (version > SCHEMA_VERSION as u64).then_some(version)
}

fn newer_backup_warning(version: u64) -> String {
    format!(
        "backup uses schema {version} (supported: {SCHEMA_VERSION}); writes are disabled until the newer version opens it"
    )
}

fn read_backup_data(paths: &StoragePaths) -> Result<(AppData, Vec<String>), String> {
    let text = fs::read_to_string(paths.backup_file())
        .map_err(|error| format!("backup is unreadable: {error}"))?;
    if let Some(version) = raw_schema_version(&text)
        && version > SCHEMA_VERSION as u64
    {
        return Err(format!(
            "backup uses schema {version} (supported: {SCHEMA_VERSION}); writes are disabled"
        ));
    }
    let mut data = parse_document(&text).map_err(|error| format!("backup is invalid: {error}"))?;
    let warnings = data.sanitize_with_warnings();
    Ok((data, warnings))
}

fn restore_backup(paths: &StoragePaths) -> Result<(AppData, Vec<String>, Option<String>), String> {
    let (data, warnings) = read_backup_data(paths)?;
    let bytes = serialize(&data)?;
    match write_atomic(paths, &bytes, false) {
        Ok(()) => Ok((data, warnings, None)),
        Err(error) => Ok((
            data,
            warnings,
            Some(format!("could not restore data.json from backup: {error}")),
        )),
    }
}

fn preserve_corrupt(paths: &StoragePaths, warnings: &mut Vec<String>) {
    let source = paths.data_file();
    if !source.exists() {
        return;
    }
    let target = paths.corrupt_file();
    // Rename replaces an existing .corrupt atomically on Windows; remove the old copy
    // only after the rename has succeeded so a failure never loses both copies.
    if let Err(error) = fs::rename(&source, &target) {
        warnings.push(format!("could not preserve corrupt data.json: {error}"));
    }
}

/// Serializes and atomically persists the document.
pub fn save(paths: &StoragePaths, data: &AppData) -> Result<(), String> {
    if data.schema_version > SCHEMA_VERSION {
        return Err(format!(
            "refusing to overwrite data.json schema {} with schema {}",
            data.schema_version, SCHEMA_VERSION
        ));
    }
    let bytes = serialize(data)?;
    write_atomic(paths, &bytes, true)
}

fn serialize(data: &AppData) -> Result<Vec<u8>, String> {
    let mut bytes =
        serde_json::to_vec_pretty(data).map_err(|error| format!("serialize failed: {error}"))?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Copies the current live document into `data.json.bak.tmp` without replacing the
/// previous backup yet. The prepared temp is committed only after the new primary
/// document has been renamed into place.
fn prepare_backup_temp(paths: &StoragePaths) -> Result<Option<PathBuf>, String> {
    let data_file = paths.data_file();
    if !data_file.exists() {
        return Ok(None);
    }
    // Never overwrite a backup written by a newer schema version with an older one.
    if backup_newer_schema(paths).is_some() {
        return Ok(None);
    }
    let temp = paths.backup_temp_file();
    fs::copy(&data_file, &temp)
        .map_err(|error| format!("could not copy data.json to backup temp: {error}"))?;
    let sync_result = OpenOptions::new()
        .read(true)
        .write(true)
        .open(&temp)
        .and_then(|file| file.sync_all());
    if let Err(error) = sync_result {
        let _ = fs::remove_file(&temp);
        return Err(format!("could not sync backup temp: {error}"));
    }
    Ok(Some(temp))
}

fn backup_atomic(paths: &StoragePaths) -> Result<(), String> {
    let Some(temp) = prepare_backup_temp(paths)? else {
        return Ok(());
    };
    if let Err(error) = fs::rename(&temp, paths.backup_file()) {
        let _ = fs::remove_file(&temp);
        return Err(format!("could not replace data.json.bak: {error}"));
    }
    Ok(())
}

fn write_atomic(paths: &StoragePaths, bytes: &[u8], backup_existing: bool) -> Result<(), String> {
    fs::create_dir_all(&paths.data_dir)
        .map_err(|error| format!("could not create data folder: {error}"))?;

    let temp = paths.temp_file();
    let data_file = paths.data_file();

    let write_result = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&temp)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(error) = write_result {
        let _ = fs::remove_file(&temp);
        return Err(format!("could not write temporary data file: {error}"));
    }

    let prepared_backup = if backup_existing {
        match prepare_backup_temp(paths) {
            Ok(prepared) => prepared,
            Err(error) => {
                let _ = fs::remove_file(&temp);
                return Err(error);
            }
        }
    } else {
        None
    };

    if let Err(error) = fs::rename(&temp, &data_file) {
        let _ = fs::remove_file(&temp);
        if let Some(backup_temp) = prepared_backup {
            let _ = fs::remove_file(backup_temp);
        }
        return Err(format!("could not replace data.json: {error}"));
    }

    if let Some(backup_temp) = prepared_backup
        && let Err(error) = fs::rename(&backup_temp, paths.backup_file())
    {
        let _ = fs::remove_file(&backup_temp);
        eprintln!("[storage] backup rotation failed: {error}");
    }

    // First-ever save: seed the rolling backup so recovery works from day one.
    if !paths.backup_file().exists()
        && let Err(error) = backup_atomic(paths)
    {
        eprintln!("[storage] could not seed backup: {error}");
    }

    Ok(())
}

/// Ensures the data folder exists and returns it.
pub fn ensure_data_dir(paths: &StoragePaths) -> Result<PathBuf, String> {
    fs::create_dir_all(&paths.data_dir)
        .map_err(|error| format!("could not create data folder: {error}"))?;
    Ok(paths.data_dir.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::{
        AppData, Backdrop, Language, Priority, RecurrenceRule, Settings, Tag, Task, WindowMode,
    };
    use chrono::NaiveDate;
    use std::collections::HashMap;

    fn sample_data() -> AppData {
        let mut data = AppData::default();
        data.settings.language = Language::Ru;
        data.settings.window_mode = WindowMode::Standard;
        data.settings.day_start_hour = 4;
        let mut task = Task::new(
            "Выпить таблетки",
            RecurrenceRule::Daily,
            NaiveDate::from_ymd_opt(2026, 12, 12).expect("date"),
            chrono::NaiveTime::from_hms_opt(9, 0, 0),
            0,
        );
        task.notes = "after breakfast".to_string();
        data.tasks.push(task);
        data
    }

    fn temp_paths() -> (tempfile::TempDir, StoragePaths) {
        let dir = tempfile::tempdir().expect("tempdir");
        let paths = StoragePaths::in_dir(dir.path().join("DayLedge"));
        (dir, paths)
    }

    #[test]
    fn save_then_load_roundtrip() {
        let (_dir, paths) = temp_paths();
        let data = sample_data();
        save(&paths, &data).expect("save");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Primary);
        assert!(loaded.warnings.is_empty());
        assert_eq!(loaded.data, data);
        assert!(paths.data_file().exists());
        assert!(paths.backup_file().exists());
        assert!(!paths.temp_file().exists());
    }

    #[test]
    fn roundtrip_preserves_tags_priority_and_skips() {
        let (_dir, paths) = temp_paths();
        let mut data = AppData {
            tags: vec![Tag::new("Focus", "star", "amber", 0)],
            ..AppData::default()
        };
        let tag_id = data.tags[0].id;
        let mut task = Task::new(
            "Deep work",
            RecurrenceRule::Daily,
            NaiveDate::from_ymd_opt(2026, 12, 12).expect("date"),
            None,
            0,
        );
        task.tag_id = Some(tag_id);
        task.priority = Priority::Important;
        data.tasks.push(task.clone());
        data.skipped.insert(
            NaiveDate::from_ymd_opt(2026, 12, 13).expect("date"),
            vec![task.id],
        );

        save(&paths, &data).expect("save");
        let loaded = load(&paths);
        assert_eq!(loaded.data, data);
        assert_eq!(loaded.data.tasks[0].tag_id, Some(tag_id));
        assert_eq!(loaded.data.tasks[0].priority, Priority::Important);
        assert!(loaded.data.is_skipped_on(
            task.id,
            NaiveDate::from_ymd_opt(2026, 12, 13).expect("date")
        ));
    }

    #[test]
    fn legacy_schema_load_seeds_tags_and_upgrades_in_memory() {
        let (_dir, paths) = temp_paths();
        fs::create_dir_all(&paths.data_dir).expect("dir");
        fs::write(
            paths.data_file(),
            br#"{ "schema_version": 1, "settings": { "language": "ru" }, "tasks": [] }"#,
        )
        .expect("write legacy");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Primary);
        assert_eq!(loaded.data.schema_version, SCHEMA_VERSION);
        assert!(loaded.data.tags.iter().any(|tag| tag.name == "Дом"));
    }

    #[test]
    fn legacy_04_appearance_settings_migrate_on_load_and_save() {
        let (_dir, paths) = temp_paths();
        fs::create_dir_all(&paths.data_dir).expect("dir");
        fs::write(
            paths.data_file(),
            br##"{
                "schema_version": 4,
                "settings": {
                    "separate_accents": true,
                    "accent_color": "",
                    "accent_color_light": "#4CC2FF",
                    "background_opacity": 70,
                    "backdrop": "acrylic"
                },
                "tasks": []
            }"##,
        )
        .expect("write legacy 0.4.0");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Primary);
        assert!(loaded.warnings.is_empty());
        assert_eq!(loaded.data.settings.backdrop, Backdrop::Solid);
        assert_eq!(loaded.data.settings.accent_color, "#4cc2ff");
        assert!(!loaded.data.settings.legacy_separate_accents);
        assert!(loaded.data.settings.legacy_accent_color_light.is_empty());

        save(&paths, &loaded.data).expect("save migrated");
        let saved = fs::read_to_string(paths.data_file()).expect("saved json");
        assert!(saved.contains("\"accent_color\": \"#4cc2ff\""));
        assert!(saved.contains("\"backdrop\": \"solid\""));
        assert!(!saved.contains("separate_accents"));
        assert!(!saved.contains("accent_color_light"));
        assert!(!saved.contains("background_opacity"));
    }

    #[test]
    fn second_save_rotates_backup() {
        let (_dir, paths) = temp_paths();
        let mut data = sample_data();
        save(&paths, &data).expect("first save");

        data.settings.day_start_hour = 2;
        save(&paths, &data).expect("second save");

        let backup = fs::read_to_string(paths.backup_file()).expect("backup text");
        assert!(backup.contains("\"day_start_hour\": 4"));
        let current = fs::read_to_string(paths.data_file()).expect("current text");
        assert!(current.contains("\"day_start_hour\": 2"));
    }

    #[test]
    fn corrupt_primary_recovers_from_backup() {
        let (_dir, paths) = temp_paths();
        let data = sample_data();
        save(&paths, &data).expect("save");
        fs::write(paths.data_file(), b"{ definitely not json").expect("corrupt primary");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Backup);
        assert_eq!(loaded.data, data);
        assert!(loaded.warnings.iter().any(|w| w.contains("unreadable")));
        assert!(
            fs::read_to_string(paths.data_file())
                .expect("restored primary")
                .contains("Выпить таблетки")
        );
        // The newest, unreadable document must be preserved for manual recovery.
        assert!(paths.corrupt_file().exists());
    }

    #[test]
    fn corrupt_primary_and_backup_falls_back_to_defaults_and_preserves_corrupt_file() {
        let (_dir, paths) = temp_paths();
        fs::create_dir_all(&paths.data_dir).expect("dir");
        fs::write(paths.data_file(), b"not json").expect("primary");
        fs::write(paths.backup_file(), b"also not json").expect("backup");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Fresh);
        assert_eq!(loaded.data, AppData::default());
        assert!(paths.corrupt_file().exists());
        assert!(!paths.data_file().exists());
    }

    #[test]
    fn missing_primary_restores_backup() {
        let (_dir, paths) = temp_paths();
        let data = sample_data();
        save(&paths, &data).expect("save");
        fs::remove_file(paths.data_file()).expect("remove primary");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Backup);
        assert_eq!(loaded.data, data);
        assert!(paths.data_file().exists());
    }

    #[test]
    fn spec_json_fixture_deserializes() {
        let fixture = r#"{
          "schema_version": 1,
          "settings": {
            "language": "ru",
            "theme": "system",
            "window_mode": "widget",
            "always_on_top": true,
            "skip_taskbar_in_widget": true,
            "backdrop": "mica",
            "day_start_hour": 0,
            "autostart": false,
            "global_shortcut": "Ctrl+Alt+T",
            "notifications_enabled": true,
            "window_bounds": { "x": null, "y": null, "width": 336, "height": 460, "compact": false }
          },
          "tasks": [
            {
              "id": "550e8400-e29b-41d4-a716-446655440000",
              "title": "Выпить таблетки",
              "notes": "",
              "recurrence": { "type": "daily" },
              "start_date": "2026-12-12",
              "reminder_time": "09:00",
              "created_at": "2026-12-12T18:00:00Z",
              "archived": false,
              "order": 0
            }
          ],
          "completions": {
            "2026-12-12": [
              { "task_id": "550e8400-e29b-41d4-a716-446655440000", "completed_at": "2026-12-12T09:04:12Z" }
            ]
          },
          "one_off_completions": {
            "660e8400-e29b-41d4-a716-446655440001": {
              "logical_date": "2026-12-12",
              "completed_at": "2026-12-12T14:20:00Z"
            }
          },
          "fired_reminders": {
            "2026-12-12": ["550e8400-e29b-41d4-a716-446655440000"]
          }
        }"#;

        let data: AppData = serde_json::from_str(fixture).expect("spec fixture must parse");
        assert_eq!(data.schema_version, 1);
        assert_eq!(data.settings.language, Language::Ru);
        assert_eq!(data.tasks.len(), 1);
        assert_eq!(
            data.tasks[0].reminder_time,
            chrono::NaiveTime::from_hms_opt(9, 0, 0)
        );
        assert_eq!(data.completions.len(), 1);
        assert_eq!(data.one_off_completions.len(), 1);
        assert_eq!(data.fired_reminders.len(), 1);

        let settings_json = serde_json::to_string(&data.settings).expect("settings");
        assert!(settings_json.contains("\"language\":\"ru\""));
    }

    #[test]
    fn missing_optional_fields_fall_back_to_defaults() {
        let minimal = r#"{ "tasks": [] }"#;
        let data: AppData = serde_json::from_str(minimal).expect("minimal document");
        assert_eq!(data.schema_version, SCHEMA_VERSION);
        assert_eq!(data.settings, Settings::default());
        assert_eq!(data.completions, HashMap::new());
    }

    #[test]
    fn invalid_values_are_sanitized() {
        let (_dir, paths) = temp_paths();
        let mut data = sample_data();
        data.settings.day_start_hour = 42;
        data.settings.window_bounds.width = 10;
        save(&paths, &data).expect("save");

        let loaded = load(&paths);
        assert_eq!(loaded.data.settings.day_start_hour, 6);
        assert_eq!(loaded.data.settings.window_bounds.width, 290);
    }

    #[test]
    fn newer_schema_version_is_loaded_as_read_only() {
        let (_dir, paths) = temp_paths();
        fs::create_dir_all(&paths.data_dir).expect("dir");
        let original =
            br#"{ "schema_version": 99, "settings": { "language": "ru" }, "tasks": [] }"#;
        fs::write(paths.data_file(), original).expect("write");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Unsupported);
        assert!(
            loaded
                .warnings
                .iter()
                .any(|warning| warning.contains("writes are disabled"))
        );
        assert_eq!(
            fs::read(paths.data_file()).expect("untouched primary"),
            original
        );
    }

    #[test]
    fn once_rule_without_date_deserializes_as_undated() {
        let json = r#"{ "type": "once" }"#;
        let rule: RecurrenceRule = serde_json::from_str(json).expect("once without date");
        assert_eq!(rule, RecurrenceRule::Once { date: None });
    }

    #[test]
    fn ensure_data_dir_creates_the_folder() {
        let (_dir, paths) = temp_paths();
        let created = ensure_data_dir(&paths).expect("ensure");
        assert!(created.is_dir());
    }

    #[test]
    fn unreadable_primary_falls_back_to_backup_without_rewriting_it() {
        let (_dir, paths) = temp_paths();
        let data = sample_data();
        fs::create_dir_all(&paths.data_dir).expect("dir");
        fs::write(
            paths.backup_file(),
            serde_json::to_string_pretty(&data).expect("backup json"),
        )
        .expect("backup");
        // A directory cannot be read as a file, emulating a transient lock/IO failure.
        fs::create_dir_all(paths.data_file()).expect("primary as directory");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::ReadError);
        assert_eq!(loaded.data, data);
        assert!(paths.data_file().is_dir());
        assert!(!paths.corrupt_file().exists());
    }

    #[test]
    fn utf8_bom_in_primary_is_tolerated() {
        let (_dir, paths) = temp_paths();
        let data = sample_data();
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(&serialize(&data).expect("serialize"));
        fs::create_dir_all(&paths.data_dir).expect("dir");
        fs::write(paths.data_file(), bytes).expect("write bom");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Primary);
        assert!(!paths.corrupt_file().exists());
        assert_eq!(loaded.data, data);
    }

    #[test]
    fn newer_schema_backup_keeps_session_read_only_and_untouched() {
        let (_dir, paths) = temp_paths();
        fs::create_dir_all(&paths.data_dir).expect("dir");
        let newer_backup =
            br#"{ "schema_version": 99, "settings": { "language": "ru" }, "tasks": [] }"#;
        fs::write(paths.backup_file(), newer_backup).expect("newer backup");
        fs::write(paths.data_file(), b"definitely not json").expect("corrupt primary");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Unsupported);
        assert!(
            loaded
                .warnings
                .iter()
                .any(|warning| warning.contains("writes are disabled"))
        );
        assert_eq!(
            fs::read(paths.backup_file()).expect("backup untouched"),
            newer_backup
        );
        assert!(paths.corrupt_file().exists());
    }

    #[test]
    fn backup_rotation_never_overwrites_a_newer_schema_backup() {
        let (_dir, paths) = temp_paths();
        let mut data = sample_data();
        save(&paths, &data).expect("first save");
        let newer_backup = br#"{ "schema_version": 99, "tasks": [] }"#;
        fs::write(paths.backup_file(), newer_backup).expect("newer backup");
        data.settings.day_start_hour = 2;
        save(&paths, &data).expect("second save");

        assert_eq!(
            fs::read(paths.backup_file()).expect("backup untouched"),
            newer_backup
        );
        let current = fs::read_to_string(paths.data_file()).expect("primary");
        assert!(current.contains("\"day_start_hour\": 2"));
    }

    #[test]
    fn backup_restore_reports_sanitize_warnings() {
        let (_dir, paths) = temp_paths();
        fs::create_dir_all(&paths.data_dir).expect("dir");
        let backup = r#"{
            "schema_version": 3,
            "tags": [
                {"id":"00000000-0000-0000-0000-000000000001","name":"Home","icon":"home","color":"blue","order":0},
                {"id":"00000000-0000-0000-0000-000000000002","name":"home","icon":"home","color":"blue","order":1}
            ],
            "tasks": []
        }"#;
        fs::write(paths.backup_file(), backup).expect("backup");
        fs::write(paths.data_file(), b"not json").expect("corrupt primary");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Backup);
        assert!(
            loaded
                .warnings
                .iter()
                .any(|warning| warning.contains("dropped duplicate tag name"))
        );
    }

    #[test]
    fn corrupt_preservation_replaces_previous_corrupt_copy() {
        let (_dir, paths) = temp_paths();
        fs::create_dir_all(&paths.data_dir).expect("dir");
        fs::write(paths.corrupt_file(), b"older corrupt").expect("old corrupt");
        fs::write(paths.data_file(), b"newer corrupt").expect("new corrupt");

        let loaded = load(&paths);
        assert_eq!(loaded.source, LoadSource::Fresh);
        assert_eq!(
            fs::read(paths.corrupt_file()).expect("preserved"),
            b"newer corrupt"
        );
    }
}
