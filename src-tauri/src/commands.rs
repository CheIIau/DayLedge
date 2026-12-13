//! Tauri IPC commands and shared state mutations.
//!
//! Commands are thin: validate input, delegate to the domain engine, persist transactionally,
//! emit change events. They never recalculate recurrence rules ad hoc.

use crate::domain::engine::{self, day_view_at, logical_date, month_view};
use crate::domain::models::{
    normalize_accent_color, AppData, AppSnapshot, DayView, MonthView, Priority, RecurrenceRule,
    Settings, SettingsPatch, Tag, Task, TaskInput, WindowAnchor, WindowMode,
};
use crate::{storage, tray, win_dwm, AppState};
use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;
use uuid::Uuid;

/// Result of applying settings, including non-fatal warnings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettingsApplied {
    pub settings: Settings,
    pub theme: String,
    pub backdrop_active: bool,
    pub warnings: Vec<String>,
}

/// Bootstrap payload: settings only; task data arrives through the day/month/all commands.
#[tauri::command]
pub fn get_snapshot(state: State<'_, AppState>) -> AppSnapshot {
    let (settings, tags) = {
        let data = state.lock_data();
        (data.settings.clone(), data.tags.clone())
    };
    AppSnapshot {
        today: logical_date(Local::now(), settings.day_start_hour),
        theme: win_dwm::theme_name(win_dwm::resolved_dark(settings.theme)).to_string(),
        backdrop_active: state.mica_active.load(Ordering::SeqCst),
        warnings: state.warnings_snapshot(),
        settings,
        tags,
    }
}

/// Tasks and progress for a logical day, with overdue based on the current logical day.
#[tauri::command]
pub fn get_day(state: State<'_, AppState>, date: NaiveDate) -> DayView {
    let data = state.lock_data();
    let today = logical_date(Local::now(), data.settings.day_start_hour);
    day_view_at(&data, date, today)
}

/// Calendar dots for a month.
#[tauri::command]
pub fn get_month(state: State<'_, AppState>, year: i32, month: u32) -> Result<MonthView, String> {
    if !(1..=12).contains(&month) {
        return Err("month must be within 1..=12".into());
    }
    if !(1..=9999).contains(&year) {
        return Err("year is out of range".into());
    }
    Ok(month_view(&state.lock_data(), year, month))
}

/// All task templates (active and archived), for the All Tasks view.
#[tauri::command]
pub fn get_all_tasks(state: State<'_, AppState>) -> Vec<Task> {
    let mut tasks = state.lock_data().tasks.clone();
    tasks.sort_by(|a, b| {
        priority_rank(a.priority)
            .cmp(&priority_rank(b.priority))
            .then_with(|| a.order.cmp(&b.order))
            .then_with(|| a.created_at.cmp(&b.created_at))
    });
    tasks
}

fn priority_rank(priority: Priority) -> u8 {
    match priority {
        Priority::Important => 0,
        Priority::Normal => 1,
    }
}

/// Creates a task and persists it.
#[tauri::command]
pub fn create_task(
    app: AppHandle,
    state: State<'_, AppState>,
    input: TaskInput,
) -> Result<Task, String> {
    let title = input.title.trim().to_string();
    if title.is_empty() {
        return Err("task title must not be empty".into());
    }
    input.recurrence.validate()?;

    let task = state.mutate(|data| {
        let today = logical_date(Local::now(), data.settings.day_start_hour);
        let order = data
            .tasks
            .iter()
            .map(|task| task.order)
            .max()
            .map(|max| max.saturating_add(1))
            .unwrap_or(0);

        let mut task = Task::new(
            title,
            input.recurrence.clone().normalized(),
            input.start_date.unwrap_or(today),
            input.reminder_time,
            order,
        );
        task.notes = input.notes.trim().to_string();
        if let Some(tag_id) = input.tag_id {
            if data.tag(tag_id).is_none() {
                return Err("tag not found".into());
            }
            task.tag_id = Some(tag_id);
        }
        task.priority = input.priority;
        task.validate()?;
        data.tasks.push(task.clone());
        Ok(task)
    })?;

    let _ = app.emit("state-updated", ());
    Ok(task)
}

/// Updates an existing task in place (id and creation timestamp are immutable).
#[tauri::command]
pub fn update_task(app: AppHandle, state: State<'_, AppState>, task: Task) -> Result<Task, String> {
    let updated = state.mutate(|data| {
        let existing = data
            .task(task.id)
            .cloned()
            .ok_or_else(|| "task not found".to_string())?;

        let mut updated = task;
        updated.id = existing.id;
        updated.created_at = existing.created_at;
        updated.title = updated.title.trim().to_string();
        updated.notes = updated.notes.trim().to_string();
        updated.recurrence = updated.recurrence.normalized();
        updated.order = existing.order;
        updated.archived = existing.archived;
        updated.validate()?;
        if let Some(tag_id) = updated.tag_id {
            if data.tag(tag_id).is_none() {
                return Err("tag not found".into());
            }
        }

        let reminder_changed = fired_records_invalidated(&existing, &updated);
        *data
            .task_mut(updated.id)
            .ok_or_else(|| "task disappeared".to_string())? = updated.clone();

        if completion_records_invalidated(&existing, &updated) {
            prune_task_history(data, &updated);
        }
        if reminder_changed {
            clear_task_fired(data, updated.id);
        }
        Ok(updated)
    })?;

    let _ = app.emit("state-updated", ());
    Ok(updated)
}

/// Deletes a task and all completion/reminder references to it.
#[tauri::command]
pub fn delete_task(app: AppHandle, state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state.mutate(|data| {
        let before = data.tasks.len();
        data.tasks.retain(|task| task.id != id);
        if data.tasks.len() == before {
            return Err("task not found".into());
        }
        clear_task_completions(data, id);
        clear_task_skipped(data, id);
        Ok(())
    })?;

    let _ = app.emit("state-updated", ());
    Ok(())
}

/// Persists a manual order for the given tasks (typically active, untimed tasks).
#[tauri::command]
pub fn reorder_tasks(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<Uuid>,
) -> Result<(), String> {
    if ids.is_empty() {
        return Ok(());
    }
    state.mutate(|data| apply_task_order(data, &ids))?;

    let _ = app.emit("state-updated", ());
    Ok(())
}

fn apply_task_order(data: &mut AppData, ids: &[Uuid]) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    let mut ordered = Vec::with_capacity(ids.len());
    for id in ids {
        if !seen.insert(*id) {
            return Err("duplicate task id in order".to_string());
        }
        if data.task(*id).is_none() {
            return Err("task not found".to_string());
        }
        ordered.push(*id);
    }

    // Keep the same set of order slots, but assign them in the requested sequence.
    // Unsubmitted tasks keep their exact order values, so a single-day reorder cannot
    // move unrelated tasks in other views.
    let mut slots: Vec<i32> = ordered
        .iter()
        .filter_map(|id| data.task(*id).map(|task| task.order))
        .collect();
    slots.sort_unstable();

    for (index, id) in ordered.iter().enumerate() {
        data.task_mut(*id)
            .ok_or_else(|| "task not found".to_string())?
            .order = slots[index];
    }
    Ok(())
}

/// Checks/unchecks a task occurrence.
///
/// One-off completions are pinned to the current logical day, so they can only be toggled
/// from that day; recurring completions are recorded for the viewed logical date.
#[tauri::command]
pub fn set_task_completed(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Uuid,
    date: NaiveDate,
    completed: bool,
) -> Result<DayView, String> {
    let view = state.mutate(|data| {
        let task = data
            .task(id)
            .cloned()
            .ok_or_else(|| "task not found".to_string())?;
        let today = logical_date(Local::now(), data.settings.day_start_hour);
        if date > today {
            return Err("future occurrences cannot be completed".into());
        }

        if engine::task_view_on_at(data, &task, date, today).is_none() {
            return Err("task is not scheduled on this date".into());
        }

        match task.recurrence {
            RecurrenceRule::Once { .. } => {
                if date != today {
                    return Err("one-off tasks can only be completed on the current day".into());
                }
                engine::set_one_off_completed(data, id, today, completed);
            }
            _ => {
                engine::set_recurring_completed(data, id, date, completed);
            }
        }

        Ok(day_view_at(data, date, today))
    })?;

    let _ = app.emit("state-updated", ());
    Ok(view)
}

/// Checks/unchecks several task occurrences atomically for one logical day.
///
/// Occurrences that are not visible or not completable on that date are skipped,
/// so a stale selection cannot fail the whole batch.
#[tauri::command]
pub fn set_tasks_completed(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<Uuid>,
    date: NaiveDate,
    completed: bool,
) -> Result<DayView, String> {
    let view = state.mutate(|data| {
        let today = logical_date(Local::now(), data.settings.day_start_hour);
        if date > today {
            return Err("future occurrences cannot be completed".into());
        }
        apply_task_completions(data, &ids, date, today, completed);
        Ok(day_view_at(data, date, today))
    })?;

    let _ = app.emit("state-updated", ());
    Ok(view)
}

fn apply_task_completions(
    data: &mut AppData,
    ids: &[Uuid],
    date: NaiveDate,
    today: NaiveDate,
    completed: bool,
) {
    for id in ids {
        let Some(task) = data.task(*id).cloned() else {
            continue;
        };
        if engine::task_view_on_at(data, &task, date, today).is_none() {
            continue;
        }
        match task.recurrence {
            RecurrenceRule::Once { .. } => {
                if date == today {
                    engine::set_one_off_completed(data, *id, today, completed);
                }
            }
            _ => engine::set_recurring_completed(data, *id, date, completed),
        }
    }
}

/// Skips or restores one recurring occurrence for a logical day.
#[tauri::command]
pub fn set_task_skipped(
    app: AppHandle,
    state: State<'_, AppState>,
    id: Uuid,
    date: NaiveDate,
    skipped: bool,
) -> Result<DayView, String> {
    let view = state.mutate(|data| {
        let task = data
            .task(id)
            .cloned()
            .ok_or_else(|| "task not found".to_string())?;
        if matches!(task.recurrence, RecurrenceRule::Once { .. }) {
            return Err("one-off tasks cannot be skipped".into());
        }
        if task.archived {
            return Err("archived tasks cannot be skipped".into());
        }
        if skipped && data.is_completed_on(id, date) {
            return Err("completed occurrences cannot be skipped".into());
        }
        if !engine::scheduled_on(&task.recurrence, task.start_date, date) {
            return Err("task is not scheduled on this date".into());
        }
        let today = logical_date(Local::now(), data.settings.day_start_hour);
        if skipped {
            engine::set_recurring_completed(data, id, date, false);
        }
        engine::set_recurring_skipped(data, id, date, skipped);
        Ok(day_view_at(data, date, today))
    })?;

    let _ = app.emit("state-updated", ());
    Ok(view)
}

/// Creates a tag with a fresh id.
#[tauri::command]
pub fn create_tag(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    icon: String,
    color: String,
) -> Result<Tag, String> {
    let mut tag = normalize_tag(Tag::new(name, icon, color, 0));
    tag.validate()?;
    let tag = state.mutate(|data| {
        if data.tags.len() >= 24 {
            return Err("at most 24 tags are supported".to_string());
        }
        if tag_name_taken(&data.tags, &tag.name, None) {
            return Err("tag name already exists".to_string());
        }
        tag.order = data
            .tags
            .iter()
            .map(|item| item.order)
            .max()
            .map(|max| max.saturating_add(1))
            .unwrap_or(0);
        data.tags.push(tag.clone());
        Ok(tag)
    })?;

    let _ = app.emit("state-updated", ());
    Ok(tag)
}

/// Partial tag edit used by the settings tag manager.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagPatch {
    pub id: Uuid,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
}

/// Updates an existing tag from a partial patch.
#[tauri::command]
pub fn update_tag(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: TagPatch,
) -> Result<Tag, String> {
    let tag = state.mutate(|data| apply_tag_patch(data, patch))?;

    let _ = app.emit("state-updated", ());
    Ok(tag)
}

fn apply_tag_patch(data: &mut AppData, patch: TagPatch) -> Result<Tag, String> {
    let mut tag = data
        .tags
        .iter()
        .find(|item| item.id == patch.id)
        .cloned()
        .ok_or_else(|| "tag not found".to_string())?;
    if let Some(name) = patch.name {
        tag.name = name;
    }
    if let Some(icon) = patch.icon {
        tag.icon = icon;
    }
    if let Some(color) = patch.color {
        tag.color = color;
    }
    let tag = normalize_tag(tag);
    tag.validate()?;
    if tag_name_taken(&data.tags, &tag.name, Some(tag.id)) {
        return Err("tag name already exists".to_string());
    }
    *data
        .tags
        .iter_mut()
        .find(|item| item.id == tag.id)
        .ok_or_else(|| "tag disappeared".to_string())? = tag.clone();
    Ok(tag)
}

/// Deletes a tag and clears it from every task that used it.
#[tauri::command]
pub fn delete_tag(app: AppHandle, state: State<'_, AppState>, id: Uuid) -> Result<(), String> {
    state.mutate(|data| apply_delete_tag(data, id))?;

    let _ = app.emit("state-updated", ());
    Ok(())
}

fn apply_delete_tag(data: &mut AppData, id: Uuid) -> Result<(), String> {
    let before = data.tags.len();
    data.tags.retain(|tag| tag.id != id);
    if data.tags.len() == before {
        return Err("tag not found".into());
    }
    for task in &mut data.tasks {
        if task.tag_id == Some(id) {
            task.tag_id = None;
        }
    }
    Ok(())
}

fn normalize_tag(mut tag: Tag) -> Tag {
    tag.name = tag.name.trim().to_string();
    tag.icon = tag.icon.trim().to_lowercase();
    tag.color = tag.color.trim().to_lowercase();
    tag
}

fn tag_name_taken(tags: &[Tag], name: &str, exclude: Option<Uuid>) -> bool {
    let name = name.to_lowercase();
    tags.iter()
        .any(|tag| Some(tag.id) != exclude && tag.name.to_lowercase() == name)
}

/// Applies a partial settings patch and its OS side effects.
#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<SettingsApplied, String> {
    apply_settings(&app, &state, patch)
}

/// Switches between widget and standard window modes.
#[tauri::command]
pub fn set_window_mode(app: AppHandle, mode: WindowMode) -> Result<(), String> {
    set_window_mode_value(&app, mode)
}

/// Sets always-on-top independently of the settings dialog.
#[tauri::command]
pub fn set_always_on_top(app: AppHandle, enabled: bool) -> Result<bool, String> {
    set_always_on_top_value(&app, enabled)
}

/// Collapses/expands the compact pill and returns the new compact state.
#[tauri::command]
pub fn toggle_compact(app: AppHandle) -> Result<bool, String> {
    toggle_compact_value(&app)
}

/// Moves the expanded window to a corner of the primary work area.
#[tauri::command]
pub fn set_window_anchor(
    app: AppHandle,
    state: State<'_, AppState>,
    anchor: WindowAnchor,
) -> Result<(), String> {
    let (compact, saved_width, saved_height, read_only) = {
        let data = state.lock_data();
        (
            data.settings.window_bounds.compact,
            data.settings.window_bounds.width,
            data.settings.window_bounds.height,
            state.is_read_only(),
        )
    };
    if compact {
        return Err("exit compact mode before moving the window".into());
    }
    let window = app
        .get_webview_window("main")
        .ok_or_else(|| "main window is unavailable".to_string())?;
    let live = win_dwm::capture_bounds(&app);
    let width = live.map(|bounds| bounds.width).unwrap_or(saved_width);
    let height = live.map(|bounds| bounds.height).unwrap_or(saved_height);
    let (x, y) = win_dwm::move_to_anchor(&window, anchor, width, height, win_dwm::SCREEN_MARGIN)?;
    // Read-only mode still allows a transient move, but geometry is not persisted.
    if !read_only {
        if let Err(error) = state.mutate(|data| {
            let bounds = &mut data.settings.window_bounds;
            bounds.x = Some(x);
            bounds.y = Some(y);
            bounds.width = width;
            bounds.height = height;
            Ok(())
        }) {
            state.push_warning(error);
        }
    }
    Ok(())
}

/// Opens `%APPDATA%\DayLedge` in Explorer.
#[tauri::command]
pub fn open_data_folder(state: State<'_, AppState>) -> Result<(), String> {
    let dir = storage::ensure_data_dir(&state.paths)?;
    let explorer = std::env::var_os("SystemRoot")
        .map(|root| std::path::PathBuf::from(root).join("explorer.exe"))
        .filter(|path| path.exists())
        .unwrap_or_else(|| std::path::PathBuf::from("explorer.exe"));
    std::process::Command::new(explorer)
        .arg(&dir)
        .spawn()
        .map(|_| ())
        .map_err(|error| format!("could not open data folder: {error}"))
}

/// Absolute data folder path (shown in Settings).
#[tauri::command]
pub fn get_data_folder(state: State<'_, AppState>) -> String {
    state.paths.data_dir.display().to_string()
}

/// Quits the application from the UI after flushing window geometry.
#[tauri::command]
pub fn quit_app(app: AppHandle) {
    let _ = persist_bounds(&app);
    app.exit(0);
}

// ---- shared mutation helpers (also used by the tray) -------------------------------

/// Persists window geometry captured by the debounced move/resize handler.
pub fn persist_bounds(app: &AppHandle) -> Result<(), String> {
    let Some(state) = app.try_state::<AppState>() else {
        return Ok(());
    };
    if state.is_read_only() {
        return Ok(());
    }
    if state.lock_data().settings.window_bounds.compact {
        return Ok(());
    }
    let Some(bounds) = win_dwm::capture_bounds(app) else {
        return Ok(());
    };
    if state.lock_data().settings.window_bounds == bounds {
        return Ok(());
    }
    state.mutate(|data| {
        if data.settings.window_bounds.compact {
            return Ok(());
        }
        data.settings.window_bounds = bounds;
        Ok(())
    })
}

/// Applies a settings patch and all dependent OS integrations.
pub fn apply_settings(
    app: &AppHandle,
    state: &AppState,
    patch: SettingsPatch,
) -> Result<SettingsApplied, String> {
    if state.is_read_only() {
        return Err(
            "data.json was written by a newer DayLedge version; changes are disabled".to_string(),
        );
    }
    if let Some(accent) = &patch.accent_color {
        if !accent.trim().is_empty() && normalize_accent_color(accent).is_empty() {
            return Err("accent_color must be #RRGGBB or empty".to_string());
        }
    }
    let old_settings = state.lock_data().settings.clone();
    let mut desired = old_settings.clone();
    patch.apply_to(&mut desired);
    desired.sanitize();

    // Autostart and shortcut are validated before persisting so a failed change cannot
    // leave an unreachable value in data.json.
    if old_settings.autostart != desired.autostart {
        sync_autostart(app, desired.autostart)?;
    }
    if old_settings.global_shortcut != desired.global_shortcut || patch.global_shortcut.is_some() {
        if let Err(error) = register_shortcut(
            app,
            &desired.global_shortcut,
            Some(&old_settings.global_shortcut),
        ) {
            if old_settings.autostart != desired.autostart {
                let _ = sync_autostart(app, old_settings.autostart);
            }
            return Err(error);
        }
    }

    let day_start_changed = old_settings.day_start_hour != desired.day_start_hour;
    let applied = state.mutate(|data| {
        patch.apply_to(&mut data.settings);
        data.settings.sanitize();
        if day_start_changed {
            engine::prune_history(
                data,
                logical_date(Local::now(), data.settings.day_start_hour),
            );
        }
        Ok(data.settings.clone())
    });

    let applied = match applied {
        Ok(settings) => settings,
        Err(error) => {
            if old_settings.autostart != desired.autostart {
                let _ = sync_autostart(app, old_settings.autostart);
            }
            if old_settings.global_shortcut != desired.global_shortcut {
                let _ = register_shortcut(
                    app,
                    &old_settings.global_shortcut,
                    Some(&desired.global_shortcut),
                );
            }
            return Err(error);
        }
    };

    let mut warnings = Vec::new();

    if let Some(window) = app.get_webview_window("main") {
        if let Err(error) = win_dwm::apply_window_mode(&window, &applied) {
            warnings.push(error);
        }

        let theme_changed =
            old_settings.theme != applied.theme || old_settings.backdrop != applied.backdrop;
        let effects_needed = theme_changed || old_settings.window_mode != applied.window_mode;
        if effects_needed {
            let mica = win_dwm::apply_effects(&window, &applied);
            state.mica_active.store(mica, Ordering::SeqCst);
            if theme_changed {
                let _ = app.emit(
                    "theme-changed",
                    win_dwm::theme_name(win_dwm::resolved_dark(applied.theme)),
                );
            }
        }

        let window_shape_changed = old_settings.window_mode != applied.window_mode
            || old_settings.window_bounds.compact != applied.window_bounds.compact;
        if window_shape_changed {
            if let Err(error) = win_dwm::apply_compact(&window, &applied) {
                warnings.push(error);
            }
        }
    }

    if let Err(error) = tray::refresh(app, &applied) {
        warnings.push(error);
    }

    // Only a day-start change can move the logical date; a normal settings write must
    // not swallow a scheduler rollover that is due in the same tick window.
    if old_settings.day_start_hour != applied.day_start_hour {
        let today = logical_date(Local::now(), applied.day_start_hour);
        *state
            .last_logical_date
            .lock()
            .unwrap_or_else(|error| error.into_inner()) = today;
    }

    for warning in &warnings {
        state.push_warning(warning.clone());
    }

    let _ = app.emit("state-updated", ());

    Ok(SettingsApplied {
        theme: win_dwm::theme_name(win_dwm::resolved_dark(applied.theme)).to_string(),
        backdrop_active: state.mica_active.load(Ordering::SeqCst),
        warnings,
        settings: applied,
    })
}

/// Sets the window mode, leaving compact mode when switching to a standard window.
pub fn set_window_mode_value(app: &AppHandle, mode: WindowMode) -> Result<(), String> {
    let state = app.state::<AppState>();
    let previous = state.lock_data().settings.clone();
    if previous.window_mode == mode
        && (mode != WindowMode::Standard || !previous.window_bounds.compact)
    {
        return Ok(());
    }
    let settings = state.mutate(|data| {
        data.settings.window_mode = mode;
        if mode == WindowMode::Standard {
            data.settings.window_bounds.compact = false;
        }
        Ok(data.settings.clone())
    })?;

    if let Some(window) = app.get_webview_window("main") {
        let applied = win_dwm::apply_window_mode(&window, &settings)
            .and_then(|_| win_dwm::apply_compact(&window, &settings));
        if let Err(error) = applied {
            let _ = state.mutate(|data| {
                data.settings.window_mode = previous.window_mode;
                data.settings.window_bounds.compact = previous.window_bounds.compact;
                Ok(())
            });
            let _ = win_dwm::apply_window_mode(&window, &previous);
            let _ = win_dwm::apply_compact(&window, &previous);
            return Err(error);
        }
        let mica = win_dwm::apply_effects(&window, &settings);
        state.mica_active.store(mica, Ordering::SeqCst);
    }

    let _ = tray::refresh(app, &settings);
    let _ = app.emit("state-updated", ());
    Ok(())
}

/// Sets always-on-top, persisting and refreshing the tray checkmark.
pub fn set_always_on_top_value(app: &AppHandle, enabled: bool) -> Result<bool, String> {
    let state = app.state::<AppState>();
    let previous = state.lock_data().settings.always_on_top;
    if previous == enabled {
        return Ok(enabled);
    }
    let settings = state.mutate(|data| {
        data.settings.always_on_top = enabled;
        Ok(data.settings.clone())
    })?;

    if let Some(window) = app.get_webview_window("main") {
        if let Err(error) = window.set_always_on_top(enabled) {
            let _ = state.mutate(|data| {
                data.settings.always_on_top = previous;
                Ok(())
            });
            return Err(format!("set_always_on_top failed: {error}"));
        }
    }

    let _ = tray::refresh(app, &settings);
    let _ = app.emit("state-updated", ());
    Ok(enabled)
}

/// Flips always-on-top (tray menu).
pub fn toggle_always_on_top(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    let enabled = !state.lock_data().settings.always_on_top;
    set_always_on_top_value(app, enabled).map(|_| ())
}

/// Collapses/expands the compact pill while preserving expanded dimensions and position.
pub fn toggle_compact_value(app: &AppHandle) -> Result<bool, String> {
    let state = app.state::<AppState>();
    let previous = state.lock_data().settings.window_bounds.compact;
    let captured = if previous {
        None
    } else {
        win_dwm::capture_bounds(app)
    };
    let settings = state.mutate(|data| {
        if data.settings.window_mode != WindowMode::Widget {
            return Err("compact mode is only available in widget mode".into());
        }
        if let Some(bounds) = captured {
            data.settings.window_bounds = bounds;
        }
        data.settings.window_bounds.compact = !data.settings.window_bounds.compact;
        Ok(data.settings.clone())
    })?;

    if let Some(window) = app.get_webview_window("main") {
        if let Err(error) = win_dwm::apply_compact(&window, &settings) {
            let _ = state.mutate(|data| {
                data.settings.window_bounds.compact = previous;
                Ok(())
            });
            let rollback = state.lock_data().settings.clone();
            let _ = win_dwm::apply_compact(&window, &rollback);
            return Err(error);
        }
    }

    let _ = app.emit("state-updated", ());
    Ok(settings.window_bounds.compact)
}

/// Enables/disables autostart through the official plugin.
pub fn sync_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let manager = app.autolaunch();
    let current = manager.is_enabled().unwrap_or(false);
    if enabled == current {
        return Ok(());
    }
    if enabled {
        manager
            .enable()
            .map_err(|error| format!("could not enable autostart: {error}"))
    } else {
        manager
            .disable()
            .map_err(|error| format!("could not disable autostart: {error}"))
    }
}

/// Flips autostart from the tray menu.
pub fn toggle_autostart(app: &AppHandle) -> Result<(), String> {
    let state = app.state::<AppState>();
    if state.is_read_only() {
        return Err(
            "data.json was written by a newer DayLedge version; changes are disabled".to_string(),
        );
    }
    let previous = state.lock_data().settings.autostart;
    let enabled = !previous;
    sync_autostart(app, enabled)?;
    let settings = match state.mutate(|data| {
        data.settings.autostart = enabled;
        Ok(data.settings.clone())
    }) {
        Ok(settings) => settings,
        Err(error) => {
            let _ = sync_autostart(app, previous);
            return Err(error);
        }
    };

    let _ = tray::refresh(app, &settings);
    let _ = app.emit("state-updated", ());
    Ok(())
}

/// Registers the configured global shortcut, keeping the previous one on failure.
pub fn register_shortcut(
    app: &AppHandle,
    shortcut: &str,
    previous: Option<&str>,
) -> Result<(), String> {
    let manager = app.global_shortcut();
    if previous == Some(shortcut) && manager.is_registered(shortcut) {
        return Ok(());
    }
    manager
        .register(shortcut)
        .map_err(|error| format!("could not register global shortcut {shortcut}: {error}"))?;
    if let Some(previous) = previous {
        if previous != shortcut {
            let _ = manager.unregister(previous);
        }
    }
    Ok(())
}

fn completion_records_invalidated(existing: &Task, updated: &Task) -> bool {
    existing.recurrence != updated.recurrence || existing.start_date != updated.start_date
}

fn fired_records_invalidated(existing: &Task, updated: &Task) -> bool {
    existing.reminder_time != updated.reminder_time
}

fn clear_task_completion_records(data: &mut crate::domain::models::AppData, id: Uuid) {
    data.completions.retain(|_, completions| {
        completions.retain(|completion| completion.task_id != id);
        !completions.is_empty()
    });
    data.one_off_completions.remove(&id);
}

/// Drops only history entries whose date is no longer scheduled after a recurrence edit.
fn prune_task_history(data: &mut crate::domain::models::AppData, task: &Task) {
    let is_once = matches!(task.recurrence, RecurrenceRule::Once { .. });
    data.completions.retain(|date, completions| {
        completions.retain(|completion| {
            completion.task_id != task.id
                || (!is_once && engine::scheduled_on(&task.recurrence, task.start_date, *date))
        });
        !completions.is_empty()
    });
    data.skipped.retain(|date, ids| {
        ids.retain(|id| {
            *id != task.id
                || (!is_once && engine::scheduled_on(&task.recurrence, task.start_date, *date))
        });
        !ids.is_empty()
    });
    data.fired_reminders.retain(|date, ids| {
        ids.retain(|id| {
            *id != task.id || engine::scheduled_on(&task.recurrence, task.start_date, *date)
        });
        !ids.is_empty()
    });
    if !is_once {
        data.one_off_completions.remove(&task.id);
    }
}

fn clear_task_fired(data: &mut crate::domain::models::AppData, id: Uuid) {
    data.fired_reminders.retain(|_, fired| {
        fired.retain(|fired_id| *fired_id != id);
        !fired.is_empty()
    });
}

fn clear_task_skipped(data: &mut crate::domain::models::AppData, id: Uuid) {
    data.skipped.retain(|_, skipped| {
        skipped.retain(|skipped_id| *skipped_id != id);
        !skipped.is_empty()
    });
}

fn clear_task_completions(data: &mut crate::domain::models::AppData, id: Uuid) {
    clear_task_completion_records(data, id);
    clear_task_fired(data, id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::{Completion, OneOffCompletion, Task};
    use chrono::{NaiveDate, NaiveTime};

    fn date(day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, day).expect("date")
    }

    fn base_task() -> Task {
        Task::new(
            "Task",
            RecurrenceRule::Daily,
            date(1),
            Some(NaiveTime::from_hms_opt(9, 0, 0).expect("time")),
            0,
        )
    }

    #[test]
    fn reorder_sets_sequential_orders_and_rejects_duplicates() {
        let first = Task::new("First", RecurrenceRule::Daily, date(1), None, 0);
        let second = Task::new("Second", RecurrenceRule::Daily, date(1), None, 1);
        let third = Task::new("Third", RecurrenceRule::Daily, date(1), None, 2);
        let mut data = AppData {
            tasks: vec![first.clone(), second.clone(), third.clone()],
            ..Default::default()
        };

        apply_task_order(&mut data, &[second.id, first.id]).expect("reorder");
        assert_eq!(data.task(first.id).expect("first").order, 1);
        assert_eq!(data.task(second.id).expect("second").order, 0);
        assert_eq!(data.task(third.id).expect("third").order, 2);

        assert!(apply_task_order(&mut data, &[first.id, first.id]).is_err());
    }

    #[test]
    fn batch_completion_skips_ineligible_occurrences() {
        let recurring = Task::new("Recurring", RecurrenceRule::Daily, date(1), None, 0);
        let one_off = Task::new(
            "One-off",
            RecurrenceRule::Once {
                date: Some(date(13)),
            },
            date(13),
            None,
            1,
        );
        let mut data = AppData {
            tasks: vec![recurring.clone(), one_off.clone()],
            ..AppData::default()
        };

        apply_task_completions(
            &mut data,
            &[recurring.id, one_off.id],
            date(13),
            date(13),
            true,
        );
        assert!(data.is_completed_on(recurring.id, date(13)));
        assert!(data.one_off_completions.contains_key(&one_off.id));

        apply_task_completions(
            &mut data,
            &[recurring.id, one_off.id],
            date(14),
            date(14),
            true,
        );
        assert!(data.is_completed_on(recurring.id, date(14)));
        // One-off tasks are pinned to the completion day and disappear afterwards.
        assert!(engine::task_view_on(&data, &one_off, date(14)).is_none());
    }

    #[test]
    fn clearing_task_skips_removes_empty_days() {
        let task = Task::new("Task", RecurrenceRule::Daily, date(1), None, 0);
        let mut data = AppData {
            tasks: vec![task.clone()],
            ..Default::default()
        };
        data.skipped.insert(date(1), vec![task.id]);
        data.skipped.insert(date(2), vec![task.id, Uuid::new_v4()]);
        clear_task_skipped(&mut data, task.id);
        assert!(!data.skipped.contains_key(&date(1)));
        assert_eq!(data.skipped.get(&date(2)).map(Vec::len), Some(1));
    }

    #[test]
    fn tag_names_are_unique_case_insensitively() {
        let tag = Tag::new("Home", "home", "blue", 0);
        assert!(tag_name_taken(std::slice::from_ref(&tag), "home", None));
        assert!(!tag_name_taken(
            std::slice::from_ref(&tag),
            "home",
            Some(tag.id)
        ));
        assert!(!tag_name_taken(std::slice::from_ref(&tag), "work", None));
    }

    #[test]
    fn moving_a_one_off_date_keeps_its_completion() {
        let existing = Task::new(
            "One-off",
            RecurrenceRule::Once {
                date: Some(date(1)),
            },
            date(1),
            None,
            0,
        );
        let mut updated = existing.clone();
        updated.recurrence = RecurrenceRule::Once {
            date: Some(date(2)),
        };
        updated.start_date = date(2);
        let mut data = AppData {
            tasks: vec![updated.clone()],
            one_off_completions: [(
                existing.id,
                OneOffCompletion {
                    logical_date: date(1),
                    completed_at: chrono::Utc::now(),
                },
            )]
            .into_iter()
            .collect(),
            ..AppData::default()
        };
        data.completions.insert(
            date(1),
            vec![Completion {
                task_id: existing.id,
                completed_at: chrono::Utc::now(),
            }],
        );

        prune_task_history(&mut data, &updated);
        assert!(data.one_off_completions.contains_key(&existing.id));
        assert!(!data.completions.contains_key(&date(1)));
    }

    #[test]
    fn recurrence_edit_keeps_history_on_still_scheduled_dates() {
        let existing = Task::new("Task", RecurrenceRule::Daily, date(1), None, 0);
        let mut updated = existing.clone();
        updated.recurrence = RecurrenceRule::Monthly { day: 1 };
        let mut data = AppData {
            tasks: vec![updated.clone()],
            ..AppData::default()
        };
        for day in [1, 2] {
            data.completions.insert(
                date(day),
                vec![Completion {
                    task_id: existing.id,
                    completed_at: chrono::Utc::now(),
                }],
            );
            data.skipped.insert(date(day), vec![existing.id]);
        }

        prune_task_history(&mut data, &updated);
        assert!(data.completions.contains_key(&date(1)));
        assert!(!data.completions.contains_key(&date(2)));
        assert!(data.skipped.contains_key(&date(1)));
        assert!(!data.skipped.contains_key(&date(2)));
    }

    #[test]
    fn deleting_tag_untags_tasks() {
        let tag = Tag::new("Home", "home", "blue", 0);
        let mut task = Task::new("Task", RecurrenceRule::Daily, date(1), None, 0);
        task.tag_id = Some(tag.id);
        let mut data = AppData {
            tags: vec![tag.clone()],
            tasks: vec![task],
            ..AppData::default()
        };

        apply_delete_tag(&mut data, tag.id).expect("delete tag");
        assert!(data.tags.is_empty());
        assert_eq!(data.tasks[0].tag_id, None);
        assert!(apply_delete_tag(&mut data, tag.id).is_err());
    }

    #[test]
    fn completion_records_are_invalidated_by_recurrence_but_not_start_date() {
        let base = base_task();
        let mut changed = base.clone();
        changed.recurrence = RecurrenceRule::Weekly { weekdays: vec![1] };
        assert!(completion_records_invalidated(&base, &changed));
        assert!(!fired_records_invalidated(&base, &changed));

        let mut moved = base.clone();
        moved.start_date = date(2);
        assert!(completion_records_invalidated(&base, &moved));
        assert!(!fired_records_invalidated(&base, &moved));
    }

    #[test]
    fn reminder_edits_invalidate_only_fired_records() {
        let base = base_task();
        let mut changed = base.clone();
        changed.reminder_time = Some(NaiveTime::from_hms_opt(10, 0, 0).expect("time"));
        assert!(!completion_records_invalidated(&base, &changed));
        assert!(fired_records_invalidated(&base, &changed));
    }
}
