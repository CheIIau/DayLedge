use crate::domain::engine::{self, day_view_at, logical_date};
use crate::domain::models::{
    AppData, Backdrop, DayView, Language, RecurrenceRule, Settings, Tag, Task, TaskInput,
    ThemeSetting, WindowMode, normalize_accent_color,
};
use crate::storage::{self, LoadSource, StoragePaths};
use chrono::{Local, NaiveDate};
#[cfg(test)]
use std::fs;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use uuid::Uuid;

pub struct Store {
    pub data: AppData,
    pub paths: StoragePaths,
    pub read_only: bool,
    pub warnings: Vec<String>,
    pub today: NaiveDate,
}

/// Thread-safe handle shared by the UI thread, scheduler and toast callbacks.
#[derive(Clone)]
pub struct SharedStore {
    inner: Arc<Mutex<Store>>,
    revision: Arc<AtomicU64>,
}

impl SharedStore {
    pub fn new(store: Store) -> Self {
        Self {
            inner: Arc::new(Mutex::new(store)),
            revision: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, Store> {
        self.inner.lock().unwrap_or_else(|error| error.into_inner())
    }

    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::SeqCst)
    }

    pub fn bump(&self) {
        self.revision.fetch_add(1, Ordering::SeqCst);
    }
}

impl Store {
    pub fn load() -> Self {
        let paths = StoragePaths::discover();
        let mut warnings = Vec::new();
        if let Err(error) = storage::ensure_data_dir(&paths) {
            warnings.push(error);
        }
        let mut loaded = storage::load(&paths);
        let read_only = matches!(
            loaded.source,
            LoadSource::Unsupported | LoadSource::ReadError
        );
        warnings.extend(std::mem::take(&mut loaded.warnings));
        if loaded.source == LoadSource::Backup {
            warnings.push("data.json was restored from backup".to_string());
        }
        if matches!(loaded.source, LoadSource::Unsupported) {
            warnings.push("data.json is read-only: it uses a newer schema".to_string());
        }
        if matches!(loaded.source, LoadSource::ReadError) {
            warnings.push("data.json could not be read; writes are disabled".to_string());
        }

        let today = logical_date(Local::now(), loaded.data.settings.day_start_hour);
        engine::prune_history(&mut loaded.data, today);

        if loaded.source == LoadSource::Fresh {
            let language = crate::win32::detect_language();
            loaded.data.settings.language = language;
            loaded.data.tags = crate::domain::models::default_tags(language);
            loaded.data.settings.sanitize();
            if let Err(error) = storage::save(&paths, &loaded.data) {
                warnings.push(error);
            }
        }

        Self {
            data: loaded.data,
            paths,
            read_only,
            warnings,
            today,
        }
    }

    pub fn refresh_today(&mut self) -> bool {
        let today = logical_date(Local::now(), self.data.settings.day_start_hour);
        if today == self.today {
            return false;
        }
        if self.read_only {
            self.today = today;
            engine::prune_history(&mut self.data, today);
            return true;
        }
        let mut candidate = self.data.clone();
        engine::prune_history(&mut candidate, today);
        if let Err(error) = storage::save(&self.paths, &candidate) {
            if self.warnings.last().map(String::as_str) != Some(error.as_str()) {
                self.warnings.push(error);
            }
            return false;
        }
        self.data = candidate;
        self.today = today;
        true
    }

    pub fn day(&self, date: NaiveDate) -> DayView {
        day_view_at(&self.data, date, self.today)
    }

    pub fn today_view(&self) -> DayView {
        self.day(self.today)
    }

    pub fn tomorrow(&self) -> NaiveDate {
        self.today.succ_opt().unwrap_or(self.today)
    }

    pub fn all_tasks(&self) -> Vec<Task> {
        let mut tasks = self.data.tasks.clone();
        engine::sort_tasks(&mut tasks, self.data.settings.sort_mode);
        tasks
    }

    pub fn settings(&self) -> &Settings {
        &self.data.settings
    }

    pub fn mutate<T>(
        &mut self,
        change: impl FnOnce(&mut AppData) -> Result<T, String>,
    ) -> Result<T, String> {
        if self.read_only {
            return Err("data is read-only".to_string());
        }
        let mut candidate = self.data.clone();
        let today_before = logical_date(Local::now(), candidate.settings.day_start_hour);
        if today_before != self.today {
            engine::prune_history(&mut candidate, today_before);
        }
        let result = change(&mut candidate)?;
        let today_after = logical_date(Local::now(), candidate.settings.day_start_hour);
        if today_after != today_before {
            engine::prune_history(&mut candidate, today_after);
        }
        storage::save(&self.paths, &candidate)?;
        self.data = candidate;
        self.today = today_after;
        Ok(result)
    }

    /// Applies a settings change in one atomic save.
    pub fn update_settings(&mut self, change: impl FnOnce(&mut Settings)) -> Result<(), String> {
        self.mutate(|data| {
            change(&mut data.settings);
            data.settings.sanitize();
            Ok(())
        })
    }

    pub fn duplicate_task(&mut self, id: Uuid) -> Result<Task, String> {
        self.mutate(|data| {
            let source = data
                .task(id)
                .cloned()
                .ok_or_else(|| "task not found".to_string())?;
            let order = data
                .tasks
                .iter()
                .map(|task| task.order)
                .max()
                .map(|max| max.saturating_add(1))
                .unwrap_or(0);
            let mut copy = source;
            copy.id = Uuid::new_v4();
            copy.created_at = chrono::Utc::now();
            copy.order = order;
            copy.archived = false;
            copy.pinned = false;
            copy.validate()?;
            data.tasks.push(copy.clone());
            Ok(copy)
        })
    }

    /// Moves a one-off task to `target`, or for a recurring task skips the
    /// occurrence on `occurrence_date` and moves it to `target`. If the series
    /// already occurs on `target`, the regular occurrence is used instead of
    /// creating a duplicate one-off copy.
    pub fn postpone_task(
        &mut self,
        id: Uuid,
        occurrence_date: Option<NaiveDate>,
        target: NaiveDate,
    ) -> Result<(), String> {
        self.mutate(|data| {
            let today = logical_date(Local::now(), data.settings.day_start_hour);
            if target < today {
                return Err("target date must not be in the past".to_string());
            }
            let task = data
                .task(id)
                .cloned()
                .ok_or_else(|| "task not found".to_string())?;
            if matches!(task.recurrence, RecurrenceRule::Once { .. }) {
                if data.one_off_completions.contains_key(&id) {
                    return Err("completed tasks cannot be moved".to_string());
                }
                let mut updated = task;
                updated.recurrence = RecurrenceRule::Once { date: Some(target) };
                updated.start_date = target;
                updated.validate()?;
                let existing = data
                    .task_mut(id)
                    .ok_or_else(|| "task disappeared".to_string())?;
                *existing = updated.clone();
                prune_task_history(data, &updated);
                return Ok(());
            }
            let Some(occurrence_date) = occurrence_date else {
                return Err("task is not scheduled on this date".to_string());
            };
            if occurrence_date == target {
                return Err("choose a different date".to_string());
            }
            if !engine::scheduled_on(&task.recurrence, task.start_date, occurrence_date) {
                return Err("task is not scheduled on this date".to_string());
            }
            if data.is_completed_on(id, occurrence_date) {
                return Err("completed occurrences cannot be skipped".to_string());
            }
            let target_has_occurrence =
                engine::scheduled_on(&task.recurrence, task.start_date, target)
                    && !data.is_skipped_on(id, target)
                    && !data.is_completed_on(id, target);
            engine::set_recurring_skipped(data, id, occurrence_date, true);
            if target_has_occurrence {
                return Ok(());
            }
            let order = data
                .tasks
                .iter()
                .map(|task| task.order)
                .max()
                .map(|max| max.saturating_add(1))
                .unwrap_or(0);
            let mut moved = task;
            moved.id = Uuid::new_v4();
            moved.recurrence = RecurrenceRule::Once { date: Some(target) };
            moved.start_date = target;
            moved.created_at = chrono::Utc::now();
            moved.order = order;
            moved.pinned = false;
            moved.archived = false;
            moved.validate()?;
            data.tasks.push(moved);
            Ok(())
        })
    }

    /// Converts a task into a one-off scheduled on `target` without deleting
    /// its historical completion records.
    pub fn convert_to_once(&mut self, id: Uuid, target: NaiveDate) -> Result<(), String> {
        self.mutate(|data| {
            let task = data
                .task(id)
                .cloned()
                .ok_or_else(|| "task not found".to_string())?;
            let mut updated = task;
            updated.recurrence = RecurrenceRule::Once { date: Some(target) };
            updated.start_date = target;
            updated.validate()?;
            let existing = data
                .task_mut(id)
                .ok_or_else(|| "task disappeared".to_string())?;
            *existing = updated;
            Ok(())
        })
    }

    pub fn create_task(&mut self, input: TaskInput) -> Result<Task, String> {
        let title = input.title.trim().to_string();
        if title.is_empty() {
            return Err("title is required".to_string());
        }
        input.recurrence.validate()?;
        let notes = input.notes.trim().to_string();
        let recurrence = input.recurrence.clone().normalized();
        let start = input.start_date;
        let reminder = input.reminder_time;
        let tag_id = input.tag_id;
        let priority = input.priority;

        self.mutate(|data| {
            let today = logical_date(Local::now(), data.settings.day_start_hour);
            let order = data
                .tasks
                .iter()
                .map(|task| task.order)
                .max()
                .map(|max| max.saturating_add(1))
                .unwrap_or(0);
            let mut task = Task::new(title, recurrence, start.unwrap_or(today), reminder, order);
            task.notes = notes;
            if let Some(tag_id) = tag_id {
                if data.tag(tag_id).is_none() {
                    return Err("tag not found".to_string());
                }
                task.tag_id = Some(tag_id);
            }
            task.priority = priority;
            task.validate()?;
            data.tasks.push(task.clone());
            Ok(task)
        })
    }

    pub fn update_task(&mut self, task: Task) -> Result<Task, String> {
        self.mutate(|data| {
            let existing = data
                .task(task.id)
                .cloned()
                .ok_or_else(|| "task not found".to_string())?;
            let mut updated = task;
            updated.id = existing.id;
            updated.created_at = existing.created_at;
            updated.title = updated.title.trim().to_string();
            updated.notes = updated.notes.trim().to_string();
            updated.recurrence.validate()?;
            updated.recurrence = updated.recurrence.normalized();
            updated.order = existing.order;
            updated.archived = existing.archived;
            updated.validate()?;
            if let Some(tag_id) = updated.tag_id
                && data.tag(tag_id).is_none()
            {
                return Err("tag not found".to_string());
            }

            let completion_changed = completion_records_invalidated(&existing, &updated);
            let reminder_changed = fired_records_invalidated(&existing, &updated);

            *data
                .task_mut(updated.id)
                .ok_or_else(|| "task disappeared".to_string())? = updated.clone();

            if completion_changed {
                prune_task_history(data, &updated);
            }
            if reminder_changed {
                clear_task_fired(data, updated.id);
            }
            Ok(updated)
        })
    }

    pub fn delete_task(&mut self, id: Uuid) -> Result<(), String> {
        self.mutate(|data| {
            let before = data.tasks.len();
            data.tasks.retain(|task| task.id != id);
            if data.tasks.len() == before {
                return Err("task not found".to_string());
            }
            clear_task_completions(data, id);
            clear_task_skipped(data, id);
            Ok(())
        })
    }

    pub fn toggle_task(&mut self, id: Uuid, date: NaiveDate) -> Result<DayView, String> {
        self.mutate(|data| {
            let task = data
                .task(id)
                .cloned()
                .ok_or_else(|| "task not found".to_string())?;
            let today = logical_date(Local::now(), data.settings.day_start_hour);
            if date > today {
                return Err("future occurrences cannot be completed".to_string());
            }
            let view = engine::task_view_on_at(data, &task, date, today)
                .ok_or_else(|| "task is not scheduled on this date".to_string())?;
            let completed = view.completed;
            match task.recurrence {
                RecurrenceRule::Once { .. } => {
                    if date != today {
                        return Err("one-off tasks can only be completed today".to_string());
                    }
                    engine::set_one_off_completed(data, id, today, !completed);
                }
                _ => {
                    engine::set_recurring_completed(data, id, date, !completed);
                }
            }
            Ok(day_view_at(data, date, today))
        })
    }

    pub fn set_tasks_completed(
        &mut self,
        ids: &[Uuid],
        date: NaiveDate,
        completed: bool,
    ) -> Result<DayView, String> {
        self.mutate(|data| {
            let today = logical_date(Local::now(), data.settings.day_start_hour);
            if date > today {
                return Err("future occurrences cannot be completed".to_string());
            }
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
            Ok(day_view_at(data, date, today))
        })
    }

    pub fn set_skipped(
        &mut self,
        id: Uuid,
        date: NaiveDate,
        skipped: bool,
    ) -> Result<DayView, String> {
        self.mutate(|data| {
            let task = data
                .task(id)
                .cloned()
                .ok_or_else(|| "task not found".to_string())?;
            if matches!(task.recurrence, RecurrenceRule::Once { .. }) {
                return Err("one-off tasks cannot be skipped".to_string());
            }
            if task.archived {
                return Err("archived tasks cannot be skipped".to_string());
            }
            if skipped && data.is_completed_on(id, date) {
                return Err("completed occurrences cannot be skipped".to_string());
            }
            if !engine::scheduled_on(&task.recurrence, task.start_date, date) {
                return Err("task is not scheduled on this date".to_string());
            }
            let today = logical_date(Local::now(), data.settings.day_start_hour);
            if skipped {
                engine::set_recurring_completed(data, id, date, false);
            }
            engine::set_recurring_skipped(data, id, date, skipped);
            Ok(day_view_at(data, date, today))
        })
    }

    pub fn reorder(&mut self, ids: Vec<Uuid>) -> Result<(), String> {
        if ids.is_empty() {
            return Ok(());
        }
        self.mutate(|data| apply_order(data, &ids))
    }

    pub fn set_language(&mut self, language: Language) -> Result<(), String> {
        self.mutate(|data| {
            data.settings.language = language;
            Ok(())
        })
    }

    pub fn set_theme(&mut self, theme: ThemeSetting) -> Result<(), String> {
        self.mutate(|data| {
            data.settings.theme = theme;
            Ok(())
        })
    }

    pub fn set_backdrop(&mut self, backdrop: Backdrop) -> Result<(), String> {
        let backdrop = if backdrop == Backdrop::Acrylic {
            Backdrop::Solid
        } else {
            backdrop
        };
        self.mutate(|data| {
            data.settings.backdrop = backdrop;
            Ok(())
        })
    }

    pub fn set_day_start_hour(&mut self, hour: u8) -> Result<(), String> {
        let hour = hour.min(6);
        self.mutate(|data| {
            data.settings.day_start_hour = hour;
            Ok(())
        })
    }

    /// Changes the window mode and its default pin state in one transaction so
    /// a failed disk write cannot leave the two settings out of sync.
    pub fn set_window_mode_and_pin(
        &mut self,
        mode: WindowMode,
        pinned: bool,
    ) -> Result<(), String> {
        self.mutate(|data| {
            data.settings.window_mode = mode;
            data.settings.always_on_top = pinned;
            if mode == WindowMode::Standard {
                data.settings.window_bounds.compact = false;
            }
            Ok(())
        })
    }

    pub fn set_always_on_top(&mut self, enabled: bool) -> Result<(), String> {
        self.mutate(|data| {
            data.settings.always_on_top = enabled;
            Ok(())
        })
    }

    pub fn set_autostart(&mut self, enabled: bool) -> Result<(), String> {
        self.mutate(|data| {
            data.settings.autostart = enabled;
            Ok(())
        })
    }

    pub fn set_notifications_enabled(&mut self, enabled: bool) -> Result<(), String> {
        self.mutate(|data| {
            data.settings.notifications_enabled = enabled;
            Ok(())
        })
    }

    /// Sets the custom accent color (`#RRGGBB`) or resets it with an empty string.
    pub fn set_accent_color(&mut self, color: String) -> Result<(), String> {
        let raw = color.trim();
        if !raw.is_empty() && normalize_accent_color(raw).is_empty() {
            return Err("accent_color must be #RRGGBB or empty".to_string());
        }
        let color = normalize_accent_color(raw);
        self.mutate(|data| {
            data.settings.accent_color = color;
            Ok(())
        })
    }

    pub fn create_tag(&mut self, name: &str, icon: &str, color: &str) -> Result<Tag, String> {
        let mut tag = normalize_tag(Tag::new(name, icon, color, 0));
        tag.validate()?;
        self.mutate(|data| {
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
        })
    }

    pub fn update_tag(
        &mut self,
        id: Uuid,
        name: &str,
        icon: &str,
        color: &str,
    ) -> Result<Tag, String> {
        self.mutate(|data| {
            let mut tag = data
                .tags
                .iter()
                .find(|item| item.id == id)
                .cloned()
                .ok_or_else(|| "tag not found".to_string())?;
            tag.name = name.to_string();
            tag.icon = icon.to_string();
            tag.color = color.to_string();
            let tag = normalize_tag(tag);
            tag.validate()?;
            if tag_name_taken(&data.tags, &tag.name, Some(tag.id)) {
                return Err("tag name already exists".to_string());
            }
            let slot = data
                .tags
                .iter_mut()
                .find(|item| item.id == tag.id)
                .ok_or_else(|| "tag disappeared".to_string())?;
            *slot = tag.clone();
            Ok(tag)
        })
    }

    pub fn delete_tag(&mut self, id: Uuid) -> Result<(), String> {
        self.mutate(|data| {
            let before = data.tags.len();
            data.tags.retain(|tag| tag.id != id);
            if data.tags.len() == before {
                return Err("tag not found".to_string());
            }
            for task in &mut data.tasks {
                if task.tag_id == Some(id) {
                    task.tag_id = None;
                }
            }
            Ok(())
        })
    }

    pub fn set_global_shortcut(&mut self, shortcut: String) -> Result<(), String> {
        let shortcut = shortcut.trim().to_string();
        if shortcut.is_empty() {
            return Err("invalid global shortcut setting".to_string());
        }
        self.mutate(|data| {
            data.settings.global_shortcut = shortcut;
            Ok(())
        })
    }

    pub fn set_window_size(&mut self, width: u32, height: u32) -> Result<(), String> {
        let width = width.clamp(290, 4000);
        let height = height.clamp(300, 4000);
        let bounds = self.data.settings.window_bounds;
        if bounds.width == width && bounds.height == height {
            return Ok(());
        }
        self.mutate(|data| {
            let bounds = &mut data.settings.window_bounds;
            bounds.width = width;
            bounds.height = height;
            Ok(())
        })
    }

    pub fn set_window_compact(&mut self, compact: bool) -> Result<(), String> {
        if self.data.settings.window_bounds.compact == compact {
            return Ok(());
        }
        self.mutate(|data| {
            data.settings.window_bounds.compact = compact;
            Ok(())
        })
    }

    pub fn set_window_geometry(
        &mut self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> Result<(), String> {
        let width = width.clamp(290, 4000);
        let height = height.clamp(300, 4000);
        let bounds = self.data.settings.window_bounds;
        if bounds.x == Some(x)
            && bounds.y == Some(y)
            && bounds.width == width
            && bounds.height == height
        {
            return Ok(());
        }
        self.mutate(|data| {
            let bounds = &mut data.settings.window_bounds;
            bounds.x = Some(x);
            bounds.y = Some(y);
            bounds.width = width;
            bounds.height = height;
            Ok(())
        })
    }

    pub fn tag_color(&self, tag_id: Option<Uuid>) -> Option<String> {
        tag_id
            .and_then(|id| self.data.tag(id))
            .map(|tag| tag.color.clone())
    }

    pub fn tag_name(&self, tag_id: Option<Uuid>) -> Option<String> {
        tag_id
            .and_then(|id| self.data.tag(id))
            .map(|tag| tag.name.clone())
    }

    pub fn tag_icon(&self, tag_id: Option<Uuid>) -> Option<String> {
        tag_id
            .and_then(|id| self.data.tag(id))
            .map(|tag| tag.icon.clone())
    }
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

fn completion_records_invalidated(existing: &Task, updated: &Task) -> bool {
    existing.recurrence != updated.recurrence || existing.start_date != updated.start_date
}

fn fired_records_invalidated(existing: &Task, updated: &Task) -> bool {
    existing.reminder_time != updated.reminder_time
}

fn clear_task_completion_records(data: &mut AppData, id: Uuid) {
    data.completions.retain(|_, completions| {
        completions.retain(|completion| completion.task_id != id);
        !completions.is_empty()
    });
    data.one_off_completions.remove(&id);
}

fn prune_task_history(data: &mut AppData, task: &Task) {
    let is_once = matches!(task.recurrence, RecurrenceRule::Once { .. });
    data.completions.retain(|date, completions| {
        completions.retain(|completion| {
            completion.task_id != task.id
                || is_once
                || engine::scheduled_on(&task.recurrence, task.start_date, *date)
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
    data.one_off_completions.remove(&task.id);
}

fn clear_task_fired(data: &mut AppData, id: Uuid) {
    data.fired_reminders.retain(|_, fired| {
        fired.retain(|fired_id| *fired_id != id);
        !fired.is_empty()
    });
}

fn clear_task_skipped(data: &mut AppData, id: Uuid) {
    data.skipped.retain(|_, skipped| {
        skipped.retain(|skipped_id| *skipped_id != id);
        !skipped.is_empty()
    });
}

fn clear_task_completions(data: &mut AppData, id: Uuid) {
    clear_task_completion_records(data, id);
    clear_task_fired(data, id);
}

fn apply_order(data: &mut AppData, ids: &[Uuid]) -> Result<(), String> {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::models::{Completion, OneOffCompletion, Priority};
    use chrono::{NaiveTime, Utc};

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("date")
    }

    fn task(recurrence: RecurrenceRule) -> Task {
        Task::new("Task", recurrence, date(2026, 12, 1), None, 0)
    }

    fn store(data: AppData) -> (tempfile::TempDir, Store) {
        let dir = tempfile::tempdir().expect("tempdir");
        let paths = StoragePaths::in_dir(dir.path().join("data"));
        (
            dir,
            Store {
                data,
                paths,
                read_only: false,
                warnings: Vec::new(),
                today: date(2026, 12, 14),
            },
        )
    }

    #[test]
    fn recurrence_edit_prunes_history_on_unscheduled_dates() {
        let original = task(RecurrenceRule::Daily);
        let id = original.id;
        let mut data = AppData::default();
        data.tasks.push(original.clone());
        data.completions.insert(
            date(2026, 12, 10),
            vec![Completion {
                task_id: id,
                completed_at: Utc::now(),
            }],
        );
        data.skipped.insert(date(2026, 12, 10), vec![id]);
        data.fired_reminders.insert(date(2026, 12, 10), vec![id]);
        data.one_off_completions.insert(
            id,
            OneOffCompletion {
                logical_date: date(2026, 12, 10),
                completed_at: Utc::now(),
            },
        );
        let (_dir, mut store) = store(data);

        let mut updated = original;
        updated.recurrence = RecurrenceRule::Weekly { weekdays: vec![2] };
        store.update_task(updated).expect("update");

        assert!(!store.data.completions.contains_key(&date(2026, 12, 10)));
        assert!(!store.data.skipped.contains_key(&date(2026, 12, 10)));
        assert!(!store.data.fired_reminders.contains_key(&date(2026, 12, 10)));
        assert!(!store.data.one_off_completions.contains_key(&id));
    }

    #[test]
    fn reminder_edit_clears_only_fired_records() {
        let mut original = task(RecurrenceRule::Daily);
        original.reminder_time = Some(NaiveTime::from_hms_opt(9, 0, 0).expect("time"));
        let id = original.id;
        let mut data = AppData::default();
        data.tasks.push(original.clone());
        data.completions.insert(
            date(2026, 12, 10),
            vec![Completion {
                task_id: id,
                completed_at: Utc::now(),
            }],
        );
        data.fired_reminders.insert(date(2026, 12, 10), vec![id]);
        let (_dir, mut store) = store(data);

        let mut updated = original;
        updated.reminder_time = Some(NaiveTime::from_hms_opt(10, 0, 0).expect("time"));
        store.update_task(updated).expect("update");

        assert!(store.data.completions.contains_key(&date(2026, 12, 10)));
        assert!(!store.data.fired_reminders.contains_key(&date(2026, 12, 10)));
    }

    #[test]
    fn batch_completion_updates_only_scheduled_tasks() {
        let today = logical_date(Local::now(), 0);
        let first = Task::new("First", RecurrenceRule::Daily, today, None, 0);
        let second = Task::new("Second", RecurrenceRule::Daily, today, None, 1);
        let ids = [first.id, second.id];
        let mut data = AppData::default();
        data.tasks.extend([first, second]);
        let (_dir, mut store) = store(data);
        store.today = today;

        let view = store
            .set_tasks_completed(&ids, today, true)
            .expect("complete");

        assert_eq!(view.completed_count, 2);
        assert!(store.data.is_completed_on(ids[0], today));
        assert!(store.data.is_completed_on(ids[1], today));
    }

    #[test]
    fn skip_hides_occurrence_and_can_be_undone() {
        let today = logical_date(Local::now(), 0);
        let original = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let id = original.id;
        let mut data = AppData::default();
        data.tasks.push(original);
        let (_dir, mut store) = store(data);
        store.today = today;

        let view = store.set_skipped(id, today, true).expect("skip");
        assert_eq!(view.total_count, 0);
        assert!(
            store
                .data
                .skipped
                .get(&today)
                .is_some_and(|ids| ids.contains(&id))
        );

        let view = store.set_skipped(id, today, false).expect("unskip");
        assert_eq!(view.total_count, 1);
        assert!(
            !store
                .data
                .skipped
                .get(&today)
                .is_some_and(|ids| ids.contains(&id))
        );
    }

    #[test]
    fn read_only_rollover_does_not_write() {
        let today = logical_date(Local::now(), 0);
        let mut data = AppData::default();
        data.tasks
            .push(Task::new("Task", RecurrenceRule::Daily, today, None, 0));
        let (_dir, mut store) = store(data);
        store.read_only = true;
        store.today = today.pred_opt().unwrap_or(today);
        let data_file = store.paths.data_file();
        assert!(!data_file.exists());

        assert!(store.refresh_today());
        assert_eq!(store.today, today);
        assert!(!data_file.exists());
    }

    #[test]
    fn moving_completed_once_clears_one_off_completion() {
        let today = logical_date(Local::now(), 0);
        let tomorrow = today.succ_opt().expect("tomorrow");
        let original = Task::new(
            "Once",
            RecurrenceRule::Once { date: Some(today) },
            today,
            None,
            0,
        );
        let id = original.id;
        let mut data = AppData::default();
        data.tasks.push(original.clone());
        let (_dir, mut store) = store(data);
        store.today = today;

        store.toggle_task(id, today).expect("complete");
        assert!(store.data.one_off_completions.contains_key(&id));

        let mut moved = original;
        moved.recurrence = RecurrenceRule::Once {
            date: Some(tomorrow),
        };
        moved.start_date = tomorrow;
        store.update_task(moved).expect("move");

        assert!(!store.data.one_off_completions.contains_key(&id));
        let view = store.day(tomorrow);
        assert_eq!(view.tasks.len(), 1);
        assert!(!view.tasks[0].completed);
    }

    #[test]
    fn settings_updates_persist_autostart_and_shortcut() {
        let (_dir, mut store) = store(AppData::default());
        store.set_autostart(true).expect("autostart");
        assert!(store.data.settings.autostart);

        store
            .set_global_shortcut("  Ctrl+Alt+K  ".to_string())
            .expect("shortcut");
        assert_eq!(store.data.settings.global_shortcut, "Ctrl+Alt+K");
        assert!(store.set_global_shortcut("   ".to_string()).is_err());
        assert_eq!(store.data.settings.global_shortcut, "Ctrl+Alt+K");

        store.set_day_start_hour(4).expect("day start");
        assert_eq!(store.data.settings.day_start_hour, 4);
        store.set_day_start_hour(9).expect("clamped day start");
        assert_eq!(store.data.settings.day_start_hour, 6);

        store
            .set_notifications_enabled(false)
            .expect("notifications");
        assert!(!store.data.settings.notifications_enabled);
        store
            .set_accent_color(" #4CC2FF ".to_string())
            .expect("accent");
        assert_eq!(store.data.settings.accent_color, "#4cc2ff");
        assert_eq!(
            store
                .set_accent_color("not-a-color".to_string())
                .expect_err("invalid accent"),
            "accent_color must be #RRGGBB or empty"
        );
        assert_eq!(store.data.settings.accent_color, "#4cc2ff");
        store.set_accent_color(String::new()).expect("accent reset");
        assert_eq!(store.data.settings.accent_color, "");
    }

    #[test]
    fn tag_crud_validates_names_and_clears_deleted_tag() {
        let today = logical_date(Local::now(), 0);
        let mut data = AppData::default();
        data.tags.clear();
        data.tasks
            .push(Task::new("Task", RecurrenceRule::Daily, today, None, 0));
        let (_dir, mut store) = store(data);

        let tag = store
            .create_tag(" Health ", "Heart", "Green")
            .expect("create tag");
        assert_eq!(tag.name, "Health");
        assert_eq!(tag.icon, "heart");
        assert_eq!(tag.color, "green");
        assert!(store.create_tag("health", "tag", "gray").is_err());
        assert!(store.create_tag("  ", "tag", "gray").is_err());

        let updated = store
            .update_tag(tag.id, "Sport", "dumbbell", "orange")
            .expect("update tag");
        assert_eq!(updated.name, "Sport");
        assert_eq!(updated.icon, "dumbbell");
        assert_eq!(store.tag_icon(Some(tag.id)).as_deref(), Some("dumbbell"));

        store.data.tasks[0].tag_id = Some(tag.id);
        store.delete_tag(tag.id).expect("delete tag");
        assert!(store.data.tags.is_empty());
        assert!(store.data.tasks[0].tag_id.is_none());
        assert!(store.delete_tag(tag.id).is_err());
    }

    #[test]
    fn window_geometry_persists_position_and_clamps_size() {
        let (_dir, mut store) = store(AppData::default());
        store
            .set_window_geometry(-120, 48, 10, 10)
            .expect("save geometry");
        let bounds = store.data.settings.window_bounds;
        assert_eq!(bounds.x, Some(-120));
        assert_eq!(bounds.y, Some(48));
        assert_eq!(bounds.width, 290);
        assert_eq!(bounds.height, 300);

        store.set_window_size(5000, 5000).expect("clamp upper");
        let bounds = store.data.settings.window_bounds;
        assert_eq!((bounds.width, bounds.height), (4000, 4000));
    }

    #[test]
    fn unchanged_window_geometry_does_not_write() {
        let data = AppData::default();
        let bounds = data.settings.window_bounds;
        let (_dir, mut store) = store(data);
        store
            .set_window_size(bounds.width, bounds.height)
            .expect("same size");
        assert!(!store.paths.data_file().exists());
        store.set_window_geometry(10, 20, 336, 460).expect("save");
        assert!(store.paths.data_file().exists());
        let modified = fs::metadata(store.paths.data_file())
            .expect("meta")
            .modified()
            .ok();
        store
            .set_window_geometry(10, 20, 336, 460)
            .expect("same geometry");
        let after = fs::metadata(store.paths.data_file())
            .expect("meta")
            .modified()
            .ok();
        assert_eq!(modified, after);
    }

    #[test]
    fn refresh_today_failure_keeps_old_day_for_retry() {
        let today = logical_date(Local::now(), 0);
        let old_today = today.pred_opt().unwrap_or(today);
        let mut data = AppData::default();
        let task = Task::new("Daily", RecurrenceRule::Daily, old_today, None, 0);
        let id = task.id;
        data.tasks.push(task);
        data.completions.insert(
            old_today,
            vec![Completion {
                task_id: id,
                completed_at: Utc::now(),
            }],
        );
        let (_dir, mut store) = store(data);
        store.today = old_today;
        // Make the target data path unwritable by replacing data_dir with a file.
        let blocker = store.paths.data_dir.clone();
        fs::create_dir_all(blocker.parent().expect("parent")).expect("parent");
        fs::write(&blocker, b"not a directory").expect("blocker");
        assert!(!store.refresh_today());
        assert_eq!(store.today, old_today);
        assert!(store.data.completions.contains_key(&old_today));
        assert!(!store.warnings.is_empty());
    }

    #[test]
    fn update_task_rejects_empty_weekly_weekdays() {
        let today = logical_date(Local::now(), 0);
        let original = Task::new(
            "Weekly",
            RecurrenceRule::Weekly { weekdays: vec![1] },
            today,
            None,
            0,
        );
        let id = original.id;
        let mut data = AppData::default();
        data.tasks.push(original.clone());
        let (_dir, mut store) = store(data);
        let mut invalid = original;
        invalid.recurrence = RecurrenceRule::Weekly { weekdays: vec![] };
        let error = store.update_task(invalid).expect_err("invalid weekly");
        assert!(error.contains("weekly recurrence"));
        assert_eq!(
            store.data.task(id).expect("task").recurrence,
            RecurrenceRule::Weekly { weekdays: vec![1] }
        );
    }

    #[test]
    fn delete_task_clears_fired_reminders() {
        let original = task(RecurrenceRule::Daily);
        let id = original.id;
        let mut data = AppData::default();
        data.tasks.push(original);
        data.fired_reminders.insert(date(2026, 12, 10), vec![id]);
        let (_dir, mut store) = store(data);

        store.delete_task(id).expect("delete");

        assert!(store.data.tasks.is_empty());
        assert!(!store.data.fired_reminders.contains_key(&date(2026, 12, 10)));
    }

    #[test]
    fn shared_store_revision_and_clone_share_state() {
        let (_dir, store) = store(AppData::default());
        let shared = SharedStore::new(store);
        assert_eq!(shared.revision(), 0);
        shared.bump();
        assert_eq!(shared.revision(), 1);

        let clone = shared.clone();
        clone.bump();
        assert_eq!(shared.revision(), 2);
        assert_eq!(clone.revision(), 2);

        clone.lock().data.settings.language = Language::Ru;
        assert_eq!(shared.lock().data.settings.language, Language::Ru);
    }

    #[test]
    fn create_task_trims_validates_and_assigns_order() {
        let today = logical_date(Local::now(), 0);
        let data = AppData::default();
        let tag_id = data.tags[0].id;
        let (_dir, mut store) = store(data);

        let first = store
            .create_task(TaskInput {
                title: "  Write report  ".into(),
                notes: "  details  ".into(),
                recurrence: RecurrenceRule::Daily,
                start_date: Some(today),
                reminder_time: Some(NaiveTime::from_hms_opt(9, 0, 0).expect("time")),
                tag_id: Some(tag_id),
                priority: Priority::Important,
            })
            .expect("create");
        assert_eq!(first.title, "Write report");
        assert_eq!(first.notes, "details");
        assert_eq!(first.order, 0);
        assert_eq!(first.tag_id, Some(tag_id));
        assert_eq!(first.priority, Priority::Important);
        assert_eq!(first.start_date, today);
        assert!(store.paths.data_file().exists());
        assert_eq!(store.data.tasks.len(), 1);
        let view = store.day(today);
        assert_eq!(view.total_count, 1);
        assert!(view.tasks.iter().any(|view| view.task.id == first.id));

        let second = store
            .create_task(TaskInput {
                title: "Second".into(),
                notes: "   ".into(),
                recurrence: RecurrenceRule::Daily,
                start_date: Some(today),
                reminder_time: None,
                tag_id: None,
                priority: Priority::Normal,
            })
            .expect("second");
        assert_eq!(second.order, 1);
        assert_eq!(second.notes, "");
        assert_eq!(second.tag_id, None);
        assert_eq!(store.data.tasks.len(), 2);

        let before = store.data.tasks.len();
        assert_eq!(
            store
                .create_task(TaskInput {
                    title: "   ".into(),
                    notes: String::new(),
                    recurrence: RecurrenceRule::Daily,
                    start_date: Some(today),
                    reminder_time: None,
                    tag_id: None,
                    priority: Priority::Normal,
                })
                .expect_err("blank title"),
            "title is required"
        );
        let invalid = store
            .create_task(TaskInput {
                title: "Bad recurrence".into(),
                notes: String::new(),
                recurrence: RecurrenceRule::Weekly { weekdays: vec![] },
                start_date: Some(today),
                reminder_time: None,
                tag_id: None,
                priority: Priority::Normal,
            })
            .expect_err("invalid recurrence");
        assert!(invalid.contains("weekly recurrence"));
        assert_eq!(
            store
                .create_task(TaskInput {
                    title: "Unknown tag".into(),
                    notes: String::new(),
                    recurrence: RecurrenceRule::Daily,
                    start_date: Some(today),
                    reminder_time: None,
                    tag_id: Some(Uuid::new_v4()),
                    priority: Priority::Normal,
                })
                .expect_err("unknown tag"),
            "tag not found"
        );
        assert_eq!(store.data.tasks.len(), before);
    }

    #[test]
    fn update_task_preserves_identity_and_rejects_invalid_input() {
        let today = logical_date(Local::now(), 0);
        let mut original = Task::new("Original", RecurrenceRule::Daily, today, None, 5);
        original.archived = true;
        let id = original.id;
        let original_created = original.created_at;
        let mut data = AppData::default();
        data.tasks.push(original.clone());
        let (_dir, mut store) = store(data);

        let mut updated = original.clone();
        updated.title = "  Renamed  ".into();
        updated.notes = "  New notes  ".into();
        updated.order = 99;
        updated.archived = false;
        updated.created_at = original_created + chrono::Duration::seconds(60);
        let saved = store.update_task(updated).expect("update");
        assert_eq!(saved.id, id);
        assert_eq!(saved.created_at, original_created);
        assert_eq!(saved.title, "Renamed");
        assert_eq!(saved.notes, "New notes");
        assert_eq!(saved.order, 5);
        assert!(saved.archived);
        assert_eq!(store.data.task(id).expect("task").title, "Renamed");
        assert_eq!(store.data.tasks.len(), 1);

        let mut missing = original.clone();
        missing.id = Uuid::new_v4();
        assert_eq!(
            store.update_task(missing).expect_err("missing"),
            "task not found"
        );

        let mut blank = original.clone();
        blank.title = "   ".into();
        let blank_error = store.update_task(blank).expect_err("blank title");
        assert!(blank_error.contains("task title"));
        assert_eq!(store.data.task(id).expect("task").title, "Renamed");

        let mut unknown_tag = original.clone();
        unknown_tag.tag_id = Some(Uuid::new_v4());
        assert_eq!(
            store.update_task(unknown_tag).expect_err("unknown tag"),
            "tag not found"
        );
        assert_eq!(store.data.task(id).expect("task").tag_id, None);
    }

    #[test]
    fn updating_start_date_prunes_only_obsolete_history() {
        let today = logical_date(Local::now(), 0);
        let old_day = today - chrono::Duration::days(5);
        let new_start = today - chrono::Duration::days(2);
        let original = Task::new(
            "Daily",
            RecurrenceRule::Daily,
            today - chrono::Duration::days(10),
            None,
            0,
        );
        let id = original.id;
        let other_id = Uuid::new_v4();
        let mut data = AppData::default();
        data.tasks.push(original.clone());
        data.completions.insert(
            old_day,
            vec![
                Completion {
                    task_id: id,
                    completed_at: Utc::now(),
                },
                Completion {
                    task_id: other_id,
                    completed_at: Utc::now(),
                },
            ],
        );
        data.completions.insert(
            today,
            vec![Completion {
                task_id: id,
                completed_at: Utc::now(),
            }],
        );
        data.skipped.insert(old_day, vec![id]);
        data.fired_reminders.insert(old_day, vec![id]);
        data.fired_reminders.insert(today, vec![id]);
        let (_dir, mut store) = store(data);

        let mut updated = original;
        updated.start_date = new_start;
        store.update_task(updated).expect("update");

        assert_eq!(store.data.task(id).expect("task").start_date, new_start);
        assert_eq!(store.data.completion_at(id, old_day), None);
        assert!(store.data.completion_at(other_id, old_day).is_some());
        assert!(store.data.is_completed_on(id, today));
        assert!(!store.data.skipped.contains_key(&old_day));
        assert!(
            !store
                .data
                .fired_reminders
                .get(&old_day)
                .is_some_and(|ids| ids.contains(&id))
        );
        assert!(
            store
                .data
                .fired_reminders
                .get(&today)
                .is_some_and(|ids| ids.contains(&id))
        );
    }

    #[test]
    fn removing_reminder_clears_fired_records() {
        let today = logical_date(Local::now(), 0);
        let original = Task::new(
            "Timed",
            RecurrenceRule::Daily,
            today,
            Some(NaiveTime::from_hms_opt(9, 0, 0).expect("time")),
            0,
        );
        let id = original.id;
        let mut data = AppData::default();
        data.tasks.push(original.clone());
        data.fired_reminders.insert(today, vec![id]);
        let (_dir, mut store) = store(data);

        let mut updated = original;
        updated.reminder_time = None;
        let saved = store.update_task(updated).expect("update");

        assert_eq!(saved.reminder_time, None);
        assert!(!store.data.fired_reminders.contains_key(&today));
    }

    #[test]
    fn toggle_task_rejects_invalid_requests() {
        let today = logical_date(Local::now(), 0);
        let yesterday = today.pred_opt().expect("yesterday");
        let tomorrow = today.succ_opt().expect("tomorrow");
        let daily = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let daily_id = daily.id;
        let past_once = Task::new(
            "Once",
            RecurrenceRule::Once {
                date: Some(yesterday),
            },
            yesterday,
            None,
            1,
        );
        let past_once_id = past_once.id;
        let mut data = AppData::default();
        data.tasks.extend([daily, past_once]);
        let (_dir, mut store) = store(data);

        assert_eq!(
            store
                .toggle_task(Uuid::new_v4(), today)
                .expect_err("missing"),
            "task not found"
        );
        assert_eq!(
            store.toggle_task(daily_id, tomorrow).expect_err("future"),
            "future occurrences cannot be completed"
        );
        assert_eq!(
            store
                .toggle_task(daily_id, yesterday)
                .expect_err("unscheduled"),
            "task is not scheduled on this date"
        );
        assert_eq!(
            store
                .toggle_task(past_once_id, yesterday)
                .expect_err("one-off past"),
            "one-off tasks can only be completed today"
        );
        assert!(!store.data.is_completed_on(daily_id, today));
        assert!(!store.data.is_completed_on(daily_id, yesterday));
        assert!(!store.data.one_off_completions.contains_key(&past_once_id));
    }

    #[test]
    fn toggle_task_recurring_is_idempotent() {
        let today = logical_date(Local::now(), 0);
        let original = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let id = original.id;
        let mut data = AppData::default();
        data.tasks.push(original);
        let (_dir, mut store) = store(data);

        let view = store.toggle_task(id, today).expect("complete");
        assert_eq!(view.completed_count, 1);
        assert!(store.data.is_completed_on(id, today));

        let view = store
            .toggle_task(id, today)
            .expect("uncomplete from completed");
        assert_eq!(view.completed_count, 0);
        assert!(!store.data.is_completed_on(id, today));
    }

    #[test]
    fn set_tasks_completed_rejects_future_and_ignores_missing_or_unscheduled() {
        let today = logical_date(Local::now(), 0);
        let tomorrow = today.succ_opt().expect("tomorrow");
        let daily = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let daily_id = daily.id;
        let later = Task::new("Later", RecurrenceRule::Daily, tomorrow, None, 1);
        let later_id = later.id;
        let mut data = AppData::default();
        data.tasks.extend([daily, later]);
        let (_dir, mut store) = store(data);

        assert_eq!(
            store
                .set_tasks_completed(&[daily_id], tomorrow, true)
                .expect_err("future"),
            "future occurrences cannot be completed"
        );
        assert!(!store.data.is_completed_on(daily_id, tomorrow));

        let missing = Uuid::new_v4();
        store
            .set_tasks_completed(&[missing, later_id, daily_id], today, true)
            .expect("complete");
        assert!(store.data.is_completed_on(daily_id, today));
        assert!(
            !store
                .data
                .completions
                .values()
                .flatten()
                .any(|completion| completion.task_id == missing || completion.task_id == later_id)
        );

        let view = store
            .set_tasks_completed(&[daily_id], today, false)
            .expect("uncomplete");
        assert_eq!(view.completed_count, 0);
        assert!(!store.data.is_completed_on(daily_id, today));
    }

    #[test]
    fn set_tasks_completed_only_completes_one_offs_today() {
        let today = logical_date(Local::now(), 0);
        let yesterday = today.pred_opt().expect("yesterday");
        let once = Task::new(
            "Once yesterday",
            RecurrenceRule::Once {
                date: Some(yesterday),
            },
            yesterday,
            None,
            0,
        );
        let once_id = once.id;
        let daily = Task::new("Daily", RecurrenceRule::Daily, yesterday, None, 1);
        let daily_id = daily.id;
        let mut data = AppData::default();
        data.tasks.extend([once, daily]);
        let (_dir, mut store) = store(data);

        let view = store
            .set_tasks_completed(&[once_id, daily_id], yesterday, true)
            .expect("past batch");
        assert_eq!(view.completed_count, 1);
        assert!(!store.data.one_off_completions.contains_key(&once_id));
        assert!(store.data.is_completed_on(daily_id, yesterday));

        let view = store
            .set_tasks_completed(&[once_id], today, true)
            .expect("today batch");
        assert_eq!(view.completed_count, 1);
        assert_eq!(
            store
                .data
                .one_off_completions
                .get(&once_id)
                .expect("one-off completion")
                .logical_date,
            today
        );
    }

    #[test]
    fn set_skipped_validates_task_state_and_completion_guard() {
        let today = logical_date(Local::now(), 0);
        let yesterday = today.pred_opt().expect("yesterday");
        let once = Task::new(
            "Once",
            RecurrenceRule::Once { date: Some(today) },
            today,
            None,
            0,
        );
        let once_id = once.id;
        let archived = {
            let mut task = Task::new("Archived", RecurrenceRule::Daily, today, None, 1);
            task.archived = true;
            task
        };
        let archived_id = archived.id;
        let daily = Task::new("Daily", RecurrenceRule::Daily, today, None, 2);
        let daily_id = daily.id;
        let mut data = AppData::default();
        data.tasks.extend([once, archived, daily]);
        let (_dir, mut store) = store(data);

        assert_eq!(
            store
                .set_skipped(Uuid::new_v4(), today, true)
                .expect_err("missing"),
            "task not found"
        );
        assert_eq!(
            store.set_skipped(once_id, today, true).expect_err("once"),
            "one-off tasks cannot be skipped"
        );
        assert_eq!(
            store
                .set_skipped(archived_id, today, true)
                .expect_err("archived"),
            "archived tasks cannot be skipped"
        );
        assert_eq!(
            store
                .set_skipped(daily_id, yesterday, true)
                .expect_err("unscheduled"),
            "task is not scheduled on this date"
        );

        store.toggle_task(daily_id, today).expect("complete");
        assert_eq!(
            store
                .set_skipped(daily_id, today, true)
                .expect_err("completed"),
            "completed occurrences cannot be skipped"
        );
        assert!(!store.data.is_skipped_on(daily_id, today));
        assert!(store.data.is_completed_on(daily_id, today));

        let view = store.set_skipped(daily_id, today, false).expect("unskip");
        assert!(store.data.is_completed_on(daily_id, today));
        assert_eq!(view.completed_count, 1);
    }

    #[test]
    fn delete_task_clears_all_state_and_rejects_missing() {
        let today = logical_date(Local::now(), 0);
        let original = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let id = original.id;
        let other = Task::new("Other", RecurrenceRule::Daily, today, None, 1);
        let other_id = other.id;
        let mut data = AppData::default();
        data.tasks.extend([original, other]);
        data.completions.insert(
            today,
            vec![
                Completion {
                    task_id: id,
                    completed_at: Utc::now(),
                },
                Completion {
                    task_id: other_id,
                    completed_at: Utc::now(),
                },
            ],
        );
        data.skipped.insert(today, vec![id, other_id]);
        data.one_off_completions.insert(
            id,
            OneOffCompletion {
                logical_date: today,
                completed_at: Utc::now(),
            },
        );
        data.fired_reminders.insert(today, vec![id, other_id]);
        let (_dir, mut store) = store(data);

        assert_eq!(
            store.delete_task(Uuid::new_v4()).expect_err("missing"),
            "task not found"
        );
        store.delete_task(id).expect("delete");

        assert!(store.data.task(id).is_none());
        assert!(store.data.task(other_id).is_some());
        assert_eq!(store.data.completion_at(id, today), None);
        assert!(store.data.completion_at(other_id, today).is_some());
        assert!(!store.data.is_skipped_on(id, today));
        assert!(store.data.is_skipped_on(other_id, today));
        assert!(!store.data.one_off_completions.contains_key(&id));
        assert!(
            !store
                .data
                .fired_reminders
                .get(&today)
                .is_some_and(|ids| ids.contains(&id))
        );
        assert!(
            store
                .data
                .fired_reminders
                .get(&today)
                .is_some_and(|ids| ids.contains(&other_id))
        );
    }

    #[test]
    fn reorder_and_apply_order_handle_errors_and_slots() {
        let today = logical_date(Local::now(), 0);
        let a = Task::new("A", RecurrenceRule::Daily, today, None, 0);
        let b = Task::new("B", RecurrenceRule::Daily, today, None, 1);
        let c = Task::new("C", RecurrenceRule::Daily, today, None, 2);
        let d = Task::new("D", RecurrenceRule::Daily, today, None, 3);
        let (a_id, b_id, c_id, d_id) = (a.id, b.id, c.id, d.id);
        let mut data = AppData::default();
        data.tasks.extend([a, b, c, d]);
        let (_dir, mut store) = store(data);

        store.reorder(Vec::new()).expect("empty reorder");
        assert_eq!(
            store
                .data
                .tasks
                .iter()
                .map(|task| task.order)
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );

        assert_eq!(
            store.reorder(vec![a_id, a_id]).expect_err("duplicate"),
            "duplicate task id in order"
        );
        assert_eq!(
            store
                .reorder(vec![a_id, Uuid::new_v4()])
                .expect_err("unknown"),
            "task not found"
        );
        assert_eq!(
            store
                .data
                .tasks
                .iter()
                .map(|task| task.order)
                .collect::<Vec<_>>(),
            vec![0, 1, 2, 3]
        );

        store.reorder(vec![c_id, a_id]).expect("reorder");
        assert_eq!(store.data.task(c_id).expect("c").order, 0);
        assert_eq!(store.data.task(a_id).expect("a").order, 2);
        assert_eq!(store.data.task(b_id).expect("b").order, 1);
        assert_eq!(store.data.task(d_id).expect("d").order, 3);

        let before: Vec<(Uuid, i32)> = store
            .data
            .tasks
            .iter()
            .map(|task| (task.id, task.order))
            .collect();
        let mut candidate = store.data.clone();
        assert_eq!(
            apply_order(&mut candidate, &[a_id, a_id]).expect_err("duplicate"),
            "duplicate task id in order"
        );
        assert_eq!(
            apply_order(&mut candidate, &[Uuid::new_v4()]).expect_err("unknown"),
            "task not found"
        );
        assert_eq!(
            candidate
                .tasks
                .iter()
                .map(|task| (task.id, task.order))
                .collect::<Vec<_>>(),
            before
        );
    }

    #[test]
    fn settings_setters_apply_and_window_size_clamps() {
        let (_dir, mut store) = store(AppData::default());
        store.set_language(Language::Ru).expect("language");
        assert_eq!(store.data.settings.language, Language::Ru);
        store.set_theme(ThemeSetting::Dark).expect("theme");
        assert_eq!(store.data.settings.theme, ThemeSetting::Dark);
        store.set_backdrop(Backdrop::Mica).expect("mica");
        assert_eq!(store.data.settings.backdrop, Backdrop::Mica);
        store.set_backdrop(Backdrop::Solid).expect("backdrop");
        assert_eq!(store.data.settings.backdrop, Backdrop::Solid);
        store
            .set_backdrop(Backdrop::Acrylic)
            .expect("legacy acrylic");
        assert_eq!(store.data.settings.backdrop, Backdrop::Solid);
        store.set_always_on_top(false).expect("always on top");
        assert!(!store.data.settings.always_on_top);
        store
            .set_notifications_enabled(false)
            .expect("notifications");
        assert!(!store.data.settings.notifications_enabled);
        store
            .set_accent_color(" #ABCDEF ".to_string())
            .expect("accent");
        assert_eq!(store.data.settings.accent_color, "#abcdef");
        assert_eq!(
            store
                .set_accent_color("not-a-color".to_string())
                .expect_err("invalid accent"),
            "accent_color must be #RRGGBB or empty"
        );
        assert_eq!(store.data.settings.accent_color, "#abcdef");
        store.set_accent_color(String::new()).expect("reset accent");
        assert_eq!(store.data.settings.accent_color, "");
        store
            .set_global_shortcut("  Ctrl+Shift+A  ".to_string())
            .expect("shortcut");
        assert_eq!(store.data.settings.global_shortcut, "Ctrl+Shift+A");
        assert!(store.set_global_shortcut("   ".to_string()).is_err());
        assert_eq!(store.data.settings.global_shortcut, "Ctrl+Shift+A");
        store.set_day_start_hour(12).expect("day start clamp");
        assert_eq!(store.data.settings.day_start_hour, 6);
        store.set_window_size(10, 10).expect("clamp size");
        assert_eq!(store.data.settings.window_bounds.width, 290);
        assert_eq!(store.data.settings.window_bounds.height, 300);
        store.set_window_size(800, 600).expect("set size");
        assert_eq!(store.data.settings.window_bounds.width, 800);
        assert_eq!(store.data.settings.window_bounds.height, 600);
        store.set_window_compact(true).expect("compact on");
        assert!(store.data.settings.window_bounds.compact);
        assert_eq!(store.data.settings.window_bounds.width, 800);
        assert_eq!(store.data.settings.window_bounds.height, 600);
        store.set_window_compact(false).expect("compact off");
        assert!(!store.data.settings.window_bounds.compact);
        store.set_window_compact(true).expect("compact on");
        store
            .set_window_mode_and_pin(WindowMode::Standard, false)
            .expect("window mode");
        assert_eq!(store.data.settings.window_mode, WindowMode::Standard);
        assert!(!store.data.settings.always_on_top);
        assert!(!store.data.settings.window_bounds.compact);
        store
            .set_window_mode_and_pin(WindowMode::Widget, true)
            .expect("widget mode");
        assert_eq!(store.data.settings.window_mode, WindowMode::Widget);
        assert!(store.data.settings.always_on_top);
        assert!(store.paths.data_file().exists());
    }

    #[test]
    fn read_only_store_rejects_mutations_without_changing_data() {
        let today = logical_date(Local::now(), 0);
        let original = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        let id = original.id;
        let mut data = AppData::default();
        data.tasks.push(original.clone());
        let snapshot = data.clone();
        let (_dir, mut store) = store(data);
        store.read_only = true;

        assert_eq!(
            store.set_language(Language::Ru).expect_err("language"),
            "data is read-only"
        );
        assert_eq!(
            store.set_theme(ThemeSetting::Dark).expect_err("theme"),
            "data is read-only"
        );
        assert_eq!(
            store
                .create_task(TaskInput {
                    title: "New".into(),
                    notes: String::new(),
                    recurrence: RecurrenceRule::Daily,
                    start_date: Some(today),
                    reminder_time: None,
                    tag_id: None,
                    priority: Priority::Normal,
                })
                .expect_err("create"),
            "data is read-only"
        );
        assert_eq!(
            store.delete_task(id).expect_err("delete"),
            "data is read-only"
        );
        assert_eq!(
            store.toggle_task(id, today).expect_err("toggle"),
            "data is read-only"
        );
        assert_eq!(
            store.set_skipped(id, today, true).expect_err("skip"),
            "data is read-only"
        );
        assert_eq!(
            store.update_task(original).expect_err("update"),
            "data is read-only"
        );
        assert_eq!(store.data, snapshot);
        assert!(!store.paths.data_file().exists());

        store.reorder(Vec::new()).expect("empty reorder");
        assert_eq!(store.data, snapshot);
        assert!(!store.paths.data_file().exists());
    }

    #[test]
    fn all_tasks_sorts_by_priority_order_and_created_at() {
        let today = logical_date(Local::now(), 0);
        let base = Utc::now();
        let mut e = Task::new("E", RecurrenceRule::Daily, today, None, 2);
        e.priority = Priority::Important;
        e.created_at = base + chrono::Duration::seconds(1);
        let mut b = Task::new("B", RecurrenceRule::Daily, today, None, 2);
        b.priority = Priority::Important;
        b.created_at = base + chrono::Duration::seconds(2);
        let mut a = Task::new("A", RecurrenceRule::Daily, today, None, 5);
        a.priority = Priority::Important;
        a.created_at = base + chrono::Duration::seconds(3);
        let mut c = Task::new("C", RecurrenceRule::Daily, today, None, 1);
        c.created_at = base;
        let mut d = Task::new("D", RecurrenceRule::Daily, today, None, 1);
        d.created_at = base + chrono::Duration::seconds(1);

        let ids = [e.id, b.id, a.id, c.id, d.id];
        let mut data = AppData::default();
        data.tasks.extend([c, d, a, b, e]);
        let (_dir, store) = store(data);
        let sorted: Vec<Uuid> = store.all_tasks().into_iter().map(|task| task.id).collect();

        assert_eq!(sorted, ids);
    }

    #[test]
    fn tomorrow_rolls_over_month_and_year() {
        let (_dir, mut store) = store(AppData::default());
        store.today = date(2026, 12, 31);
        assert_eq!(store.tomorrow(), date(2027, 1, 1));
        store.today = date(2028, 2, 28);
        assert_eq!(store.tomorrow(), date(2028, 2, 29));
        store.today = date(2026, 12, 14);
        assert_eq!(store.tomorrow(), date(2026, 12, 15));
    }

    #[test]
    fn refresh_today_prunes_history_and_persists_on_rollover() {
        let today = logical_date(Local::now(), 0);
        let previous = today.pred_opt().expect("previous day");
        let old_date = today - chrono::Duration::days(400);
        let task = Task::new("Daily", RecurrenceRule::Daily, old_date, None, 0);
        let id = task.id;
        let mut data = AppData::default();
        data.tasks.push(task);
        data.fired_reminders.insert(old_date, vec![id]);
        data.completions.insert(
            old_date,
            vec![Completion {
                task_id: id,
                completed_at: Utc::now(),
            }],
        );
        data.skipped.insert(old_date, vec![id]);
        let (_dir, mut store) = store(data);
        store.today = previous;

        assert!(store.refresh_today());
        assert_eq!(store.today, today);
        assert!(!store.data.fired_reminders.contains_key(&old_date));
        assert!(!store.data.completions.contains_key(&old_date));
        assert!(!store.data.skipped.contains_key(&old_date));
        assert!(store.paths.data_file().exists());

        assert!(!store.refresh_today());
    }

    #[test]
    fn tag_helpers_resolve_colors_names_and_icons() {
        let (_dir, store) = store(AppData::default());
        let tag = store.data.tags[0].clone();
        assert_eq!(store.tag_color(Some(tag.id)), Some(tag.color.clone()));
        assert_eq!(store.tag_name(Some(tag.id)), Some(tag.name.clone()));
        assert_eq!(store.tag_icon(Some(tag.id)), Some(tag.icon.clone()));
        assert_eq!(store.tag_color(None), None);
        assert_eq!(store.tag_name(None), None);
        assert_eq!(store.tag_icon(None), None);
        let missing = Some(Uuid::new_v4());
        assert_eq!(store.tag_color(missing), None);
        assert_eq!(store.tag_name(missing), None);
        assert_eq!(store.tag_icon(missing), None);
    }

    #[test]
    fn duplicate_task_copies_content_with_fresh_identity_and_order() {
        let mut source = task(RecurrenceRule::Daily);
        source.title = "Stretch".to_string();
        source.notes = "Five minutes".to_string();
        source.priority = Priority::Important;
        source.pinned = true;
        let source_id = source.id;
        let mut data = AppData::default();
        data.tasks.push(source);
        let (_dir, mut store) = store(data);

        let copy = store.duplicate_task(source_id).expect("duplicate");
        assert_ne!(copy.id, source_id);
        assert_eq!(copy.title, "Stretch");
        assert_eq!(copy.notes, "Five minutes");
        assert_eq!(copy.priority, Priority::Important);
        assert_eq!(copy.recurrence, RecurrenceRule::Daily);
        assert!(!copy.pinned);
        assert_eq!(copy.order, 1);
        assert_eq!(store.data.tasks.len(), 2);
        assert!(store.duplicate_task(Uuid::new_v4()).is_err());
    }

    #[test]
    fn postpone_moves_one_off_and_splits_recurring_occurrence() {
        let today = chrono::Local::now().date_naive();
        let due = today + chrono::Duration::days(2);
        let once_target = today + chrono::Duration::days(6);
        let daily_target = today + chrono::Duration::days(3);
        let once = Task::new(
            "Once",
            RecurrenceRule::Once { date: Some(due) },
            due,
            None,
            0,
        );
        let once_id = once.id;
        let mut daily = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        daily.order = 1;
        let daily_id = daily.id;
        let mut data = AppData::default();
        data.tasks.extend([once, daily]);
        let (_dir, mut store) = store(data);

        store
            .postpone_task(once_id, None, once_target)
            .expect("postpone one-off");
        let moved = store.data.task(once_id).expect("moved once");
        assert_eq!(
            moved.recurrence,
            RecurrenceRule::Once {
                date: Some(once_target)
            }
        );
        assert_eq!(moved.start_date, once_target);

        // A daily series already occurs on the target day: skip today's
        // occurrence instead of creating a duplicate one-off copy.
        store
            .postpone_task(daily_id, Some(today), daily_target)
            .expect("postpone occurrence");
        assert!(store.data.is_skipped_on(daily_id, today));
        assert_eq!(store.data.tasks.len(), 2);

        // An unscheduled target day receives a one-off copy.
        let weekly = Task::new(
            "Weekly",
            RecurrenceRule::Weekly { weekdays: vec![1] },
            today,
            None,
            2,
        );
        let weekly_id = weekly.id;
        store
            .mutate(|data| {
                data.tasks.push(weekly);
                Ok(())
            })
            .expect("add weekly");
        use chrono::Datelike;
        let mut occurrence = today;
        while occurrence.weekday().number_from_monday() != 1 {
            occurrence += chrono::Duration::days(1);
        }
        let target = occurrence + chrono::Duration::days(1);
        store
            .postpone_task(weekly_id, Some(occurrence), target)
            .expect("postpone weekly");
        assert!(store.data.is_skipped_on(weekly_id, occurrence));
        let split = store
            .data
            .tasks
            .iter()
            .find(|task| task.id != once_id && task.id != daily_id && task.id != weekly_id)
            .expect("one-off copy");
        assert_eq!(
            split.recurrence,
            RecurrenceRule::Once { date: Some(target) }
        );
        assert_eq!(split.title, "Weekly");
        assert_eq!(store.data.tasks.len(), 4);
    }

    #[test]
    fn convert_to_once_preserves_history_and_postpone_validates() {
        use chrono::Datelike;
        let today = Local::now().date_naive();
        let mut daily = Task::new("Daily", RecurrenceRule::Daily, today, None, 0);
        daily.order = 0;
        let daily_id = daily.id;
        let completed_once = Task::new(
            "Done once",
            RecurrenceRule::Once { date: Some(today) },
            today,
            None,
            1,
        );
        let once_id = completed_once.id;
        let mut data = AppData::default();
        data.tasks.extend([daily, completed_once]);
        engine::set_recurring_completed(
            &mut data,
            daily_id,
            today - chrono::Duration::days(1),
            true,
        );
        engine::set_one_off_completed(&mut data, once_id, today, true);
        let (_dir, mut store) = store(data);

        let target = today + chrono::Duration::days(1);
        store
            .convert_to_once(daily_id, target)
            .expect("convert to once");
        let converted = store.data.task(daily_id).expect("converted");
        assert_eq!(
            converted.recurrence,
            RecurrenceRule::Once { date: Some(target) }
        );
        let yesterday = today - chrono::Duration::days(1);
        assert!(
            store
                .data
                .completions
                .get(&yesterday)
                .is_some_and(|list| list.iter().any(|c| c.task_id == daily_id)),
            "history must survive recurrence conversion"
        );

        assert_eq!(
            store
                .postpone_task(once_id, None, target)
                .expect_err("completed once"),
            "completed tasks cannot be moved"
        );
        assert_eq!(
            store
                .postpone_task(daily_id, None, yesterday)
                .expect_err("past target"),
            "target date must not be in the past"
        );
        let next_id = Task::new(
            "Weekly",
            RecurrenceRule::Weekly { weekdays: vec![1] },
            today,
            None,
            2,
        );
        let next_id_uuid = next_id.id;
        store
            .mutate(|data| {
                data.tasks.push(next_id);
                Ok(())
            })
            .expect("add weekly");
        let mut occurrence = today;
        while occurrence.weekday().number_from_monday() != 1 {
            occurrence += chrono::Duration::days(1);
        }
        assert_eq!(
            store
                .postpone_task(next_id_uuid, Some(occurrence), occurrence)
                .expect_err("same date"),
            "choose a different date"
        );
    }

    #[test]
    fn create_tag_enforces_limit_and_update_rejects_duplicate_names() {
        let mut data = AppData::default();
        data.tags.clear();
        let (_dir, mut store) = store(data);
        for index in 0..24 {
            let tag = store
                .create_tag(&format!("Tag {index}"), "tag", "gray")
                .expect("create tag");
            assert_eq!(tag.order, index);
        }
        assert_eq!(store.data.tags.len(), 24);
        assert_eq!(
            store
                .create_tag("Overflow", "tag", "gray")
                .expect_err("limit"),
            "at most 24 tags are supported"
        );

        let second_id = store.data.tags[1].id;
        assert_eq!(
            store
                .update_tag(second_id, "tag 0", "tag", "gray")
                .expect_err("duplicate name"),
            "tag name already exists"
        );
        assert_eq!(store.data.tag(second_id).expect("tag").name, "Tag 1");
        assert_eq!(
            store
                .update_tag(Uuid::new_v4(), "Other", "tag", "gray")
                .expect_err("missing tag"),
            "tag not found"
        );
    }
}
