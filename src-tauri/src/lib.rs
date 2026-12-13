//! DayLedge — lightweight Windows 11 daily task widget.
//!
//! Rust owns the domain rules, persistence, scheduling and Windows shell
//! integration; the Vue frontend is a thin renderer on top of the IPC commands.

pub mod commands;
pub mod domain;
pub mod notifications;
pub mod scheduler;
pub mod storage;
pub mod tray;
pub mod win_aumid;
pub mod win_dwm;

use crate::domain::engine;
use crate::domain::engine::logical_date;
use crate::domain::models::{default_tags, AppData};
use crate::storage::{LoadSource, StoragePaths};
use chrono::{Local, NaiveDate};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard};
use tauri::{Manager, WindowEvent};
use tauri_plugin_global_shortcut::ShortcutState;

/// Process-wide application state shared by commands, scheduler and tray.
pub struct AppState {
    pub(crate) data: Mutex<AppData>,
    pub(crate) paths: StoragePaths,
    /// Serializes candidate writes so two snapshots can never race on data.json.tmp.
    pub(crate) save_lock: Mutex<()>,
    pub(crate) last_logical_date: Mutex<NaiveDate>,
    pub(crate) mica_active: AtomicBool,
    pub(crate) warnings: Mutex<Vec<String>>,
    /// Set when data.json was written by a newer schema; all writes are disabled.
    pub(crate) read_only: AtomicBool,
    pub(crate) read_only_reason: Mutex<String>,
}

impl AppState {
    /// Locks the persisted document, recovering from a poisoned mutex.
    pub fn lock_data(&self) -> MutexGuard<'_, AppData> {
        self.data.lock().unwrap_or_else(|error| error.into_inner())
    }

    /// Applies a mutation transactionally: save the candidate first, then publish it to memory.
    ///
    /// Serialized by `save_lock`, so commands and the scheduler cannot overwrite a newer
    /// document with an older snapshot or race on the temporary file.
    pub fn mutate<T>(
        &self,
        change: impl FnOnce(&mut AppData) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.read_only.load(Ordering::SeqCst) {
            let reason = self
                .read_only_reason
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone();
            return Err(format!("changes are disabled: {reason}"));
        }
        let _save_guard = self
            .save_lock
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        let mut candidate = self.lock_data().clone();
        let result = change(&mut candidate)?;
        storage::save(&self.paths, &candidate)?;
        *self.lock_data() = candidate;
        Ok(result)
    }

    /// Whether writes are disabled because the document uses a newer schema.
    pub fn is_read_only(&self) -> bool {
        self.read_only.load(Ordering::SeqCst)
    }

    /// Non-fatal warnings collected during startup.
    pub fn warnings_snapshot(&self) -> Vec<String> {
        self.warnings
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .clone()
    }

    /// Adds a warning surfaced in Settings.
    pub fn push_warning(&self, warning: String) {
        eprintln!("[dayledge] {warning}");
        if let Ok(mut warnings) = self.warnings.lock() {
            if !warnings.contains(&warning) {
                warnings.push(warning);
            }
        }
    }
}

/// Starts the Tauri application.
pub fn run() {
    let builder = tauri::Builder::default()
        // Single instance must be the first plugin: a second launch would otherwise
        // run the rest of the setup before being asked to exit.
        .plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            win_dwm::focus_window(app);
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--autostart"])
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        win_dwm::toggle_window(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let handle = app.handle().clone();
            run_setup(&handle).map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_snapshot,
            commands::get_day,
            commands::get_month,
            commands::get_all_tasks,
            commands::create_task,
            commands::update_task,
            commands::delete_task,
            commands::reorder_tasks,
            commands::set_task_completed,
            commands::set_tasks_completed,
            commands::set_task_skipped,
            commands::create_tag,
            commands::update_tag,
            commands::delete_tag,
            commands::update_settings,
            commands::set_window_mode,
            commands::set_always_on_top,
            commands::toggle_compact,
            commands::set_window_anchor,
            commands::open_data_folder,
            commands::get_data_folder,
            commands::quit_app,
        ])
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                // Closing never kills the process: the tray owns real exit.
                api.prevent_close();
                let _ = window.hide();
            }
            WindowEvent::Moved(_)
            | WindowEvent::Resized(_)
            | WindowEvent::ScaleFactorChanged { .. } => {
                if window.label() == "main" {
                    win_dwm::schedule_bounds_persist(window.app_handle());
                }
            }
            WindowEvent::ThemeChanged(_) => win_dwm::refresh_theme(window.app_handle()),
            _ => {}
        });

    if let Err(error) = builder.run(tauri::generate_context!()) {
        eprintln!("[dayledge] fatal: {error}");
        std::process::exit(1);
    }
}

fn run_setup(app: &tauri::AppHandle) -> Result<(), String> {
    win_aumid::init();

    let paths = StoragePaths::discover();
    let mut loaded = storage::load(&paths);
    let fresh = loaded.source == LoadSource::Fresh;
    let read_only = matches!(
        loaded.source,
        LoadSource::Unsupported | LoadSource::ReadError
    );
    let mut startup_warnings = std::mem::take(&mut loaded.warnings);

    let startup_today = logical_date(Local::now(), loaded.data.settings.day_start_hour);
    engine::prune_history(&mut loaded.data, startup_today);

    if fresh {
        let language = win_dwm::detect_language();
        loaded.data.settings.language = language;
        loaded.data.tags = default_tags(language);
        loaded.data.settings.sanitize();
        if let Err(error) = storage::save(&paths, &loaded.data) {
            startup_warnings.push(error);
        }
    }

    let data = loaded.data;
    let settings = data.settings.clone();
    let today = logical_date(Local::now(), settings.day_start_hour);
    let read_only_reason = match loaded.source {
        LoadSource::Unsupported => "data.json was written by a newer DayLedge version".to_string(),
        LoadSource::ReadError => {
            "data.json could not be read; running from a backup or defaults".to_string()
        }
        _ => String::new(),
    };
    app.manage(AppState {
        data: Mutex::new(data),
        paths,
        save_lock: Mutex::new(()),
        last_logical_date: Mutex::new(today),
        mica_active: AtomicBool::new(false),
        warnings: Mutex::new(startup_warnings),
        read_only: AtomicBool::new(read_only),
        read_only_reason: Mutex::new(read_only_reason),
    });

    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window was not created".to_string())?;

    win_dwm::apply_window_mode(&window, &settings)?;
    let mica_active = win_dwm::apply_effects(&window, &settings);
    app.state::<AppState>()
        .mica_active
        .store(mica_active, Ordering::SeqCst);
    win_dwm::apply_position(&window, &settings)?;
    if settings.window_bounds.compact {
        win_dwm::apply_compact(&window, &settings)?;
    }
    window
        .show()
        .map_err(|error| format!("could not show window: {error}"))?;
    let _ = window.set_focus();
    if !read_only {
        if let Err(error) = commands::persist_bounds(app) {
            app.state::<AppState>().push_warning(error);
        }

        if let Err(error) = commands::sync_autostart(app, settings.autostart) {
            app.state::<AppState>().push_warning(error);
        }
        if let Err(error) = commands::register_shortcut(app, &settings.global_shortcut, None) {
            app.state::<AppState>().push_warning(error);
        }
    }
    if let Err(error) = tray::setup(app, &settings) {
        app.state::<AppState>().push_warning(error);
    }

    scheduler::start(app.clone());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::{AppData, Language};
    use chrono::NaiveDate;
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;

    fn blocked_state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().expect("tempdir");
        let blocker = dir.path().join("not-a-directory");
        std::fs::write(&blocker, b"blocked").expect("blocker");
        let state = AppState {
            data: Mutex::new(AppData::default()),
            paths: StoragePaths::in_dir(blocker),
            save_lock: Mutex::new(()),
            last_logical_date: Mutex::new(NaiveDate::from_ymd_opt(2026, 12, 13).expect("date")),
            mica_active: AtomicBool::new(false),
            warnings: Mutex::new(Vec::new()),
            read_only: AtomicBool::new(false),
            read_only_reason: Mutex::new(String::new()),
        };
        (dir, state)
    }

    #[test]
    fn failed_mutation_does_not_publish_in_memory_state() {
        let (_dir, state) = blocked_state();
        let result = state.mutate(|data| {
            data.settings.language = Language::Ru;
            Ok(())
        });
        assert!(result.is_err());
        assert_eq!(state.lock_data().settings.language, Language::En);
    }

    #[test]
    fn rejected_mutation_keeps_previous_state() {
        let (_dir, state) = blocked_state();
        let result = state.mutate(|data| {
            data.settings.language = Language::Ru;
            Err::<(), _>("rejected".to_string())
        });
        assert!(result.is_err());
        assert_eq!(state.lock_data().settings.language, Language::En);
    }
}

#[cfg(test)]
mod read_only_tests {
    use super::*;
    use crate::domain::models::{AppData, Language};
    use chrono::NaiveDate;
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;

    #[test]
    fn read_only_state_rejects_mutations_before_touching_disk() {
        let dir = tempfile::tempdir().expect("tempdir");
        let state = AppState {
            data: Mutex::new(AppData::default()),
            paths: StoragePaths::in_dir(dir.path().join("DayLedge")),
            save_lock: Mutex::new(()),
            last_logical_date: Mutex::new(NaiveDate::from_ymd_opt(2026, 12, 13).expect("date")),
            mica_active: AtomicBool::new(false),
            warnings: Mutex::new(Vec::new()),
            read_only: AtomicBool::new(true),
            read_only_reason: Mutex::new(
                "data.json was written by a newer DayLedge version".to_string(),
            ),
        };
        let result = state.mutate(|data| {
            data.settings.language = Language::Ru;
            Ok(())
        });
        assert!(result.unwrap_err().contains("newer DayLedge version"));
        assert_eq!(state.lock_data().settings.language, Language::En);
        assert!(!state.paths.data_file().exists());
    }
}
