//! Domain models and persistence schema.
//!
//! The JSON shape here is the on-disk schema (`%APPDATA%\DayLedge\data.json`).

use chrono::{DateTime, NaiveDate, NaiveTime, Timelike, Utc};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

/// Current on-disk schema version.
pub const SCHEMA_VERSION: u32 = 4;

/// Palette keys accepted for tags. The UI maps these to theme-aware colors.
pub const TAG_COLORS: [&str; 8] = [
    "blue", "green", "amber", "rose", "violet", "teal", "orange", "gray",
];

/// Icon keys accepted for tags. The UI maps these to built-in icons.
pub const TAG_ICONS: [&str; 12] = [
    "home",
    "heart",
    "briefcase",
    "tag",
    "star",
    "book",
    "cart",
    "dumbbell",
    "plane",
    "code",
    "music",
    "coffee",
];

/// UI language.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    En,
    Ru,
}

impl Language {
    /// Two-letter language tag (`en` / `ru`).
    pub fn tag(self) -> &'static str {
        match self {
            Language::En => "en",
            Language::Ru => "ru",
        }
    }
}

/// Theme preference.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeSetting {
    #[default]
    System,
    Dark,
    Light,
}

/// Window chrome mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowMode {
    #[default]
    Widget,
    Standard,
}

/// Window backdrop material.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Backdrop {
    #[default]
    Mica,
    /// Legacy 0.4.0 acrylic material; normalized to [`Backdrop::Solid`] on load.
    Acrylic,
    Solid,
}

/// Display format for times.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeFormat {
    #[default]
    H24,
    H12,
}

/// First day shown in calendars and weekday pickers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FirstDayOfWeek {
    #[default]
    Monday,
    Sunday,
}

/// Display format for dates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DateFormat {
    /// Formats dates using the interface language.
    #[default]
    Locale,
    Dmy,
    Mdy,
    Ymd,
}

/// Default ordering mode for task lists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortMode {
    /// Overdue first, then timed tasks, then manual order.
    #[default]
    Smart,
    Manual,
    Priority,
    Time,
}

/// What the compact pill displays.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PillContent {
    #[default]
    Progress,
    NextTask,
    Both,
}

/// Preset widths for the compact pill window.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PillSize {
    #[default]
    Small,
    Medium,
    Large,
}

impl PillSize {
    /// Logical client width of the compact pill in pixels.
    pub const fn width(self) -> u32 {
        match self {
            PillSize::Small => 150,
            PillSize::Medium => 200,
            PillSize::Large => 260,
        }
    }
}

/// Action performed when clicking the pill content area.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PillClickAction {
    #[default]
    Expand,
    CompleteNext,
    None,
}

/// Built-in surface color presets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePreset {
    #[default]
    Default,
    Nord,
    Warm,
    Contrast,
}

/// One-click window placement presets inside the primary work area.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WindowAnchor {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Persisted window geometry: outer `x`/`y` in physical desktop pixels and
/// client `width`/`height` in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowBounds {
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub width: u32,
    pub height: u32,
    pub compact: bool,
}

impl Default for WindowBounds {
    fn default() -> Self {
        Self {
            x: None,
            y: None,
            width: 336,
            height: 460,
            compact: false,
        }
    }
}

/// Task priority. Only two levels are intentionally supported.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Priority {
    #[default]
    Normal,
    Important,
}

/// A user-defined task category with an icon and palette color.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub id: Uuid,
    pub name: String,
    pub icon: String,
    /// One of [`TAG_COLORS`].
    pub color: String,
    #[serde(default)]
    pub order: i32,
}

impl Tag {
    /// Creates a normalized tag with a fresh id.
    pub fn new(
        name: impl Into<String>,
        icon: impl Into<String>,
        color: impl Into<String>,
        order: i32,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            name: name.into().trim().to_string(),
            icon: icon.into(),
            color: color.into(),
            order,
        }
    }

    /// Creates a built-in tag with a stable id so defaults survive round-trips.
    pub fn seeded(
        id: u128,
        name: impl Into<String>,
        icon: impl Into<String>,
        color: impl Into<String>,
        order: i32,
    ) -> Self {
        Self {
            id: Uuid::from_u128(id),
            name: name.into().trim().to_string(),
            icon: icon.into(),
            color: color.into(),
            order,
        }
    }

    /// Validates name, icon and palette color.
    pub fn validate(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.is_empty() {
            return Err("tag name must not be empty".into());
        }
        if name.chars().count() > 32 {
            return Err("tag name must be at most 32 characters".into());
        }
        if !TAG_ICONS.contains(&self.icon.as_str()) {
            return Err(format!("unknown tag icon '{}'", self.icon));
        }
        if !TAG_COLORS.contains(&self.color.as_str()) {
            return Err(format!("unknown tag color '{}'", self.color));
        }
        Ok(())
    }
}

/// Default categories seeded once for new or migrated documents.
pub fn default_tags(language: Language) -> Vec<Tag> {
    let (home, health, work, other) = match language {
        Language::En => ("Home", "Health", "Work", "Other"),
        Language::Ru => ("Дом", "Здоровье", "Работа", "Другое"),
    };
    vec![
        Tag::seeded(1, home, "home", "blue", 0),
        Tag::seeded(2, health, "heart", "green", 1),
        Tag::seeded(3, work, "briefcase", "violet", 2),
        Tag::seeded(4, other, "tag", "gray", 3),
    ]
}

/// User settings. Every field is defaulted so older files keep loading after upgrades.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: Language,
    pub theme: ThemeSetting,
    pub window_mode: WindowMode,
    pub always_on_top: bool,
    pub skip_taskbar_in_widget: bool,
    pub backdrop: Backdrop,
    pub day_start_hour: u8,
    pub autostart: bool,
    pub global_shortcut: String,
    pub notifications_enabled: bool,
    /// Optional custom accent color in `#RRGGBB`; empty means the Fluent default.
    pub accent_color: String,
    pub window_bounds: WindowBounds,
    pub time_format: TimeFormat,
    pub first_day_of_week: FirstDayOfWeek,
    pub date_format: DateFormat,
    pub sort_mode: SortMode,
    pub hide_completed: bool,
    pub hide_notes: bool,
    pub pill_content: PillContent,
    pub pill_size: PillSize,
    pub pill_click_action: PillClickAction,
    pub close_to_tray: bool,
    pub notification_sound: bool,
    pub quiet_hours_enabled: bool,
    pub quiet_hours_start: u8,
    pub quiet_hours_end: u8,
    pub reminder_repeat_minutes: u16,
    pub remind_before_minutes: u16,
    pub theme_preset: ThemePreset,
    pub check_updates: bool,
    /// Legacy 0.4.0 separate-accent fields, read only to migrate older files.
    #[doc(hidden)]
    #[serde(rename = "separate_accents", default, skip_serializing)]
    pub legacy_separate_accents: bool,
    #[doc(hidden)]
    #[serde(rename = "accent_color_light", default, skip_serializing)]
    pub legacy_accent_color_light: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Language::En,
            theme: ThemeSetting::System,
            window_mode: WindowMode::Widget,
            always_on_top: true,
            skip_taskbar_in_widget: true,
            backdrop: Backdrop::Mica,
            day_start_hour: 0,
            autostart: false,
            global_shortcut: "Ctrl+Alt+T".to_string(),
            notifications_enabled: true,
            accent_color: String::new(),
            window_bounds: WindowBounds::default(),
            time_format: TimeFormat::H24,
            first_day_of_week: FirstDayOfWeek::Monday,
            date_format: DateFormat::Locale,
            sort_mode: SortMode::Smart,
            hide_completed: false,
            hide_notes: false,
            pill_content: PillContent::Progress,
            pill_size: PillSize::Small,
            pill_click_action: PillClickAction::Expand,
            close_to_tray: true,
            notification_sound: true,
            quiet_hours_enabled: false,
            quiet_hours_start: 22,
            quiet_hours_end: 8,
            reminder_repeat_minutes: 0,
            remind_before_minutes: 0,
            theme_preset: ThemePreset::Default,
            check_updates: true,
            legacy_separate_accents: false,
            legacy_accent_color_light: String::new(),
        }
    }
}

impl Settings {
    /// Clamps values to their supported ranges.
    pub fn sanitize(&mut self) {
        self.day_start_hour = self.day_start_hour.min(6);
        self.window_bounds.width = self.window_bounds.width.clamp(290, 4000);
        self.window_bounds.height = self.window_bounds.height.clamp(300, 4000);
        if self.global_shortcut.trim().is_empty() {
            self.global_shortcut = "Ctrl+Alt+T".to_string();
        }
        self.accent_color = normalize_accent_color(&self.accent_color);
        let legacy_light = normalize_accent_color(&self.legacy_accent_color_light);
        let migrate_light = self.legacy_separate_accents
            && !legacy_light.is_empty()
            && (self.accent_color.is_empty() || self.theme == ThemeSetting::Light);
        self.legacy_separate_accents = false;
        self.legacy_accent_color_light.clear();
        if migrate_light {
            self.accent_color = legacy_light;
        }
        self.quiet_hours_start = self.quiet_hours_start.min(23);
        self.quiet_hours_end = self.quiet_hours_end.min(23);
        self.reminder_repeat_minutes = self.reminder_repeat_minutes.min(240);
        self.remind_before_minutes = self.remind_before_minutes.min(120);
        if self.backdrop == Backdrop::Acrylic {
            self.backdrop = Backdrop::Solid;
        }
        // Compact mode exists only for the widget; never persist an impossible combination.
        if self.window_mode == WindowMode::Standard {
            self.window_bounds.compact = false;
        }
    }

    /// Whether `hour` falls inside the enabled quiet-hours window.
    pub fn is_quiet_hour(&self, hour: u32) -> bool {
        if !self.quiet_hours_enabled {
            return false;
        }
        let start = u32::from(self.quiet_hours_start.min(23));
        let end = u32::from(self.quiet_hours_end.min(23));
        if start == end {
            false
        } else if start < end {
            hour >= start && hour < end
        } else {
            hour >= start || hour < end
        }
    }

    /// Moment when the quiet window containing `time` ends, if it is quiet.
    pub fn quiet_end_after(&self, time: chrono::NaiveDateTime) -> Option<chrono::NaiveDateTime> {
        if !self.is_quiet_hour(time.hour()) {
            return None;
        }
        let start = u32::from(self.quiet_hours_start.min(23));
        let end = u32::from(self.quiet_hours_end.min(23));
        let hour = time.hour();
        let date = if start < end || hour < end {
            time.date()
        } else {
            time.date() + chrono::Duration::days(1)
        };
        date.and_hms_opt(end, 0, 0)
    }
}

/// Partial settings update from the UI. Backend-owned fields (`window_bounds`) are never patched.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SettingsPatch {
    pub language: Option<Language>,
    pub theme: Option<ThemeSetting>,
    pub window_mode: Option<WindowMode>,
    pub always_on_top: Option<bool>,
    pub skip_taskbar_in_widget: Option<bool>,
    pub backdrop: Option<Backdrop>,
    pub day_start_hour: Option<u8>,
    pub autostart: Option<bool>,
    pub global_shortcut: Option<String>,
    pub notifications_enabled: Option<bool>,
    /// Empty string resets to the Fluent default accent.
    pub accent_color: Option<String>,
    pub time_format: Option<TimeFormat>,
    pub first_day_of_week: Option<FirstDayOfWeek>,
    pub date_format: Option<DateFormat>,
    pub sort_mode: Option<SortMode>,
    pub hide_completed: Option<bool>,
    pub hide_notes: Option<bool>,
    pub pill_content: Option<PillContent>,
    pub pill_size: Option<PillSize>,
    pub pill_click_action: Option<PillClickAction>,
    pub close_to_tray: Option<bool>,
    pub notification_sound: Option<bool>,
    pub quiet_hours_enabled: Option<bool>,
    pub quiet_hours_start: Option<u8>,
    pub quiet_hours_end: Option<u8>,
    pub reminder_repeat_minutes: Option<u16>,
    pub remind_before_minutes: Option<u16>,
    pub theme_preset: Option<ThemePreset>,
    pub check_updates: Option<bool>,
}

impl SettingsPatch {
    /// Applies every present field to `settings`, leaving absent fields untouched.
    pub fn apply_to(&self, settings: &mut Settings) {
        if let Some(value) = self.language {
            settings.language = value;
        }
        if let Some(value) = self.theme {
            settings.theme = value;
        }
        if let Some(value) = self.window_mode {
            settings.window_mode = value;
        }
        if let Some(value) = self.always_on_top {
            settings.always_on_top = value;
        }
        if let Some(value) = self.skip_taskbar_in_widget {
            settings.skip_taskbar_in_widget = value;
        }
        if let Some(value) = self.backdrop {
            settings.backdrop = if value == Backdrop::Acrylic {
                Backdrop::Solid
            } else {
                value
            };
        }
        if let Some(value) = self.day_start_hour {
            settings.day_start_hour = value;
        }
        if let Some(value) = self.autostart {
            settings.autostart = value;
        }
        if let Some(value) = &self.global_shortcut {
            settings.global_shortcut = value.clone();
        }
        if let Some(value) = self.notifications_enabled {
            settings.notifications_enabled = value;
        }
        if let Some(value) = &self.accent_color {
            settings.accent_color = value.clone();
        }
        if let Some(value) = self.time_format {
            settings.time_format = value;
        }
        if let Some(value) = self.first_day_of_week {
            settings.first_day_of_week = value;
        }
        if let Some(value) = self.date_format {
            settings.date_format = value;
        }
        if let Some(value) = self.sort_mode {
            settings.sort_mode = value;
        }
        if let Some(value) = self.hide_completed {
            settings.hide_completed = value;
        }
        if let Some(value) = self.hide_notes {
            settings.hide_notes = value;
        }
        if let Some(value) = self.pill_content {
            settings.pill_content = value;
        }
        if let Some(value) = self.pill_size {
            settings.pill_size = value;
        }
        if let Some(value) = self.pill_click_action {
            settings.pill_click_action = value;
        }
        if let Some(value) = self.close_to_tray {
            settings.close_to_tray = value;
        }
        if let Some(value) = self.notification_sound {
            settings.notification_sound = value;
        }
        if let Some(value) = self.quiet_hours_enabled {
            settings.quiet_hours_enabled = value;
        }
        if let Some(value) = self.quiet_hours_start {
            settings.quiet_hours_start = value;
        }
        if let Some(value) = self.quiet_hours_end {
            settings.quiet_hours_end = value;
        }
        if let Some(value) = self.reminder_repeat_minutes {
            settings.reminder_repeat_minutes = value;
        }
        if let Some(value) = self.remind_before_minutes {
            settings.remind_before_minutes = value;
        }
        if let Some(value) = self.theme_preset {
            settings.theme_preset = value;
        }
        if let Some(value) = self.check_updates {
            settings.check_updates = value;
        }
    }
}

/// Normalizes a user accent color; invalid or empty values fall back to the theme default.
pub fn normalize_accent_color(value: &str) -> String {
    let color = value.trim().to_ascii_lowercase();
    let bytes = color.as_bytes();
    if bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(u8::is_ascii_hexdigit) {
        color
    } else {
        String::new()
    }
}

/// Recurrence rule, serialized as a tagged enum (`{"type": "daily"}`, ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RecurrenceRule {
    /// One-off task. `date == None` means "unscheduled, show every day until done".
    Once {
        #[serde(default)]
        date: Option<NaiveDate>,
    },
    Daily,
    /// ISO weekdays: `1 = Monday ... 7 = Sunday`.
    Weekly {
        weekdays: Vec<u8>,
    },
    /// Day of month in `1..=31`; clamped to the last day of short months.
    Monthly {
        day: u32,
    },
    /// Month `1..=12`, day `1..=31`; day is clamped for short months.
    Yearly {
        month: u32,
        day: u32,
    },
    /// Fixed interval in days, anchored to `start_date` (1..=3650).
    EveryNDays {
        days: u32,
    },
}

impl RecurrenceRule {
    /// Validates user-provided rule data.
    pub fn validate(&self) -> Result<(), String> {
        match self {
            RecurrenceRule::Weekly { weekdays } => {
                if weekdays.is_empty() {
                    return Err("weekly recurrence needs at least one weekday".into());
                }
                if weekdays.iter().any(|d| !(1..=7).contains(d)) {
                    return Err("weekdays must be within 1..=7".into());
                }
            }
            RecurrenceRule::Monthly { day } => {
                if !(1..=31).contains(day) {
                    return Err("monthly day must be within 1..=31".into());
                }
            }
            RecurrenceRule::Yearly { month, day } => {
                if !(1..=12).contains(month) {
                    return Err("yearly month must be within 1..=12".into());
                }
                if !(1..=31).contains(day) {
                    return Err("yearly day must be within 1..=31".into());
                }
            }
            RecurrenceRule::EveryNDays { days } => {
                if !(1..=3650).contains(days) {
                    return Err("interval days must be within 1..=3650".into());
                }
            }
            RecurrenceRule::Once { .. } | RecurrenceRule::Daily => {}
        }
        Ok(())
    }

    /// Sorts/deduplicates weekdays and clamps repairable rule fields.
    pub fn normalized(mut self) -> Self {
        match &mut self {
            RecurrenceRule::Weekly { weekdays } => {
                weekdays.retain(|d| (1..=7).contains(d));
                weekdays.sort_unstable();
                weekdays.dedup();
            }
            RecurrenceRule::Monthly { day } => {
                *day = (*day).clamp(1, 31);
            }
            RecurrenceRule::Yearly { month, day } => {
                *month = (*month).clamp(1, 12);
                *day = (*day).clamp(1, 31);
            }
            RecurrenceRule::EveryNDays { days } => {
                *days = (*days).clamp(1, 3650);
            }
            RecurrenceRule::Once { .. } | RecurrenceRule::Daily => {}
        }
        if matches!(&self, RecurrenceRule::Weekly { weekdays } if weekdays.is_empty()) {
            self = RecurrenceRule::Daily;
        }
        self
    }

    /// Discriminator, useful for logs and lightweight summaries.
    pub fn kind(&self) -> &'static str {
        match self {
            RecurrenceRule::Once { .. } => "once",
            RecurrenceRule::Daily => "daily",
            RecurrenceRule::Weekly { .. } => "weekly",
            RecurrenceRule::Monthly { .. } => "monthly",
            RecurrenceRule::Yearly { .. } => "yearly",
            RecurrenceRule::EveryNDays { .. } => "every_n_days",
        }
    }
}

/// A task template (recurring or one-off).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Task {
    pub id: Uuid,
    pub title: String,
    #[serde(default)]
    pub notes: String,
    pub recurrence: RecurrenceRule,
    /// First logical day on which the task is active.
    pub start_date: NaiveDate,
    /// Local reminder time in `HH:MM`.
    #[serde(default, with = "hhmm::option")]
    pub reminder_time: Option<NaiveTime>,
    pub created_at: DateTime<Utc>,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub order: i32,
    #[serde(default)]
    pub tag_id: Option<Uuid>,
    #[serde(default)]
    pub priority: Priority,
    /// Pinned tasks stay at the top of day lists.
    #[serde(default)]
    pub pinned: bool,
}

impl Task {
    /// Creates a normalized task with a fresh id.
    pub fn new(
        title: impl Into<String>,
        recurrence: RecurrenceRule,
        start_date: NaiveDate,
        reminder_time: Option<NaiveTime>,
        order: i32,
    ) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            notes: String::new(),
            recurrence: recurrence.normalized(),
            start_date,
            reminder_time,
            created_at: Utc::now(),
            archived: false,
            order,
            tag_id: None,
            priority: Priority::Normal,
            pinned: false,
        }
    }

    /// Validates title and recurrence, returning a user-facing error message.
    pub fn validate(&self) -> Result<(), String> {
        if self.title.trim().is_empty() {
            return Err("task title must not be empty".into());
        }
        self.recurrence.validate()
    }
}

/// One completion of a recurring task on a logical day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Completion {
    pub task_id: Uuid,
    pub completed_at: DateTime<Utc>,
}

/// Completion record for a one-off task; ties it to the logical day it was checked on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OneOffCompletion {
    pub logical_date: NaiveDate,
    pub completed_at: DateTime<Utc>,
}

/// The full persisted application document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppData {
    pub schema_version: u32,
    pub settings: Settings,
    pub tasks: Vec<Task>,
    /// User-defined categories; one tag per task.
    #[serde(default)]
    pub tags: Vec<Tag>,
    /// `task_id`s completed on each logical day.
    pub completions: HashMap<NaiveDate, Vec<Completion>>,
    /// Recurring occurrences skipped on each logical day.
    #[serde(default)]
    pub skipped: HashMap<NaiveDate, Vec<Uuid>>,
    /// Completion state (and hiding rule) for one-off tasks.
    pub one_off_completions: HashMap<Uuid, OneOffCompletion>,
    /// Reminder ids already fired per logical day (deduplication).
    pub fired_reminders: HashMap<NaiveDate, Vec<Uuid>>,
}

impl Default for AppData {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            settings: Settings::default(),
            tasks: Vec::new(),
            tags: default_tags(Language::En),
            completions: HashMap::new(),
            skipped: HashMap::new(),
            one_off_completions: HashMap::new(),
            fired_reminders: HashMap::new(),
        }
    }
}

impl AppData {
    /// Finds a task by id.
    pub fn task(&self, id: Uuid) -> Option<&Task> {
        self.tasks.iter().find(|t| t.id == id)
    }

    /// Mutable lookup.
    pub fn task_mut(&mut self, id: Uuid) -> Option<&mut Task> {
        self.tasks.iter_mut().find(|t| t.id == id)
    }

    /// Finds a tag by id.
    pub fn tag(&self, id: Uuid) -> Option<&Tag> {
        self.tags.iter().find(|tag| tag.id == id)
    }

    /// Whether a recurring task is skipped on `date`.
    pub fn is_skipped_on(&self, task_id: Uuid, date: NaiveDate) -> bool {
        self.skipped
            .get(&date)
            .is_some_and(|list| list.contains(&task_id))
    }

    /// Whether a recurring task is completed on `date`.
    pub fn is_completed_on(&self, task_id: Uuid, date: NaiveDate) -> bool {
        self.completions
            .get(&date)
            .is_some_and(|list| list.iter().any(|c| c.task_id == task_id))
    }

    /// Completion timestamp for `task_id` on `date`.
    pub fn completion_at(&self, task_id: Uuid, date: NaiveDate) -> Option<DateTime<Utc>> {
        self.completions
            .get(&date)
            .and_then(|list| list.iter().find(|c| c.task_id == task_id))
            .map(|c| c.completed_at)
    }

    /// Clamps settings and drops tasks that violate invariants.
    pub fn sanitize(&mut self) {
        let _ = self.sanitize_with_warnings();
    }

    /// Like [`Self::sanitize`], but reports dropped invalid/duplicate tasks for the UI.
    pub fn sanitize_with_warnings(&mut self) -> Vec<String> {
        let mut warnings = Vec::new();
        self.settings.sanitize();

        let previous_schema = self.schema_version;
        if previous_schema < SCHEMA_VERSION {
            self.schema_version = SCHEMA_VERSION;
        }
        // v1 had no tag palette; v2+ must never be reset by a future schema bump.
        if previous_schema < 2 {
            self.tags = default_tags(self.settings.language);
        }

        let mut tag_ids = std::collections::HashSet::new();
        let mut tag_names = std::collections::HashSet::new();
        let mut tags = std::mem::take(&mut self.tags);
        tags.sort_by_key(|tag| tag.order);
        let mut kept_tags = Vec::with_capacity(tags.len());
        for mut tag in tags {
            tag.name = tag.name.trim().to_string();
            tag.icon = tag.icon.to_lowercase();
            tag.color = tag.color.to_lowercase();
            if let Err(error) = tag.validate() {
                warnings.push(format!("dropped invalid tag '{}': {error}", tag.name));
                continue;
            }
            if tag_ids.contains(&tag.id) {
                warnings.push(format!("dropped duplicate tag id {}", tag.id));
                continue;
            }
            let name_key = tag.name.to_lowercase();
            if tag_names.contains(&name_key) {
                warnings.push(format!("dropped duplicate tag name '{}'", tag.name));
                continue;
            }
            tag_ids.insert(tag.id);
            tag_names.insert(name_key);
            kept_tags.push(tag);
        }
        self.tags = kept_tags;

        let mut seen = std::collections::HashSet::new();
        let mut kept = Vec::with_capacity(self.tasks.len());
        for mut task in self.tasks.drain(..) {
            // Repair repairable recurrence values before validation so a single
            // out-of-range field cannot delete the whole task from the document.
            task.recurrence = task.recurrence.normalized();
            if let Err(error) = task.validate() {
                warnings.push(format!(
                    "dropped invalid task '{}': {error}",
                    task.title.trim()
                ));
                continue;
            }
            if !seen.insert(task.id) {
                warnings.push(format!("dropped duplicate task id {}", task.id));
                continue;
            }
            if task.tag_id.is_some_and(|tag_id| !tag_ids.contains(&tag_id)) {
                task.tag_id = None;
            }
            kept.push(task);
        }
        self.tasks = kept;

        self.completions.retain(|_, completions| {
            completions.retain(|completion| seen.contains(&completion.task_id));
            !completions.is_empty()
        });
        self.skipped.retain(|_, ids| {
            ids.retain(|task_id| seen.contains(task_id));
            !ids.is_empty()
        });
        self.one_off_completions
            .retain(|task_id, _| seen.contains(task_id));
        self.fired_reminders.retain(|_, fired| {
            fired.retain(|task_id| seen.contains(task_id));
            !fired.is_empty()
        });
        warnings
    }
}

/// Input payload for creating or updating a task.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskInput {
    pub title: String,
    #[serde(default)]
    pub notes: String,
    pub recurrence: RecurrenceRule,
    #[serde(default)]
    pub start_date: Option<NaiveDate>,
    #[serde(default, with = "hhmm::option")]
    pub reminder_time: Option<NaiveTime>,
    #[serde(default)]
    pub tag_id: Option<Uuid>,
    #[serde(default)]
    pub priority: Priority,
}

/// A task as rendered on a specific day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TaskView {
    pub task: Task,
    pub completed: bool,
    pub completed_at: Option<DateTime<Utc>>,
    pub is_overdue: bool,
}

/// Tasks and progress for one logical day.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayView {
    pub date: NaiveDate,
    pub tasks: Vec<TaskView>,
    pub completed_count: u32,
    pub total_count: u32,
}

/// Days of a month that contain at least one scheduled occurrence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonthView {
    pub year: i32,
    pub month: u32,
    pub days_with_tasks: Vec<NaiveDate>,
}

/// Full task snapshot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppSnapshot {
    /// Settings and tags are needed for bootstrap; tasks arrive through day/month/all commands.
    pub settings: Settings,
    pub tags: Vec<Tag>,
    pub today: NaiveDate,
    /// Resolved palette, `"dark"` or `"light"`.
    pub theme: String,
    /// Whether the Mica backdrop is actually active right now.
    pub backdrop_active: bool,
    /// Non-fatal startup/persistence warnings worth surfacing in Settings.
    pub warnings: Vec<String>,
}

/// Serializes `NaiveTime` as `HH:MM` (and accepts `HH:MM:SS` on read).
pub mod hhmm {
    use chrono::NaiveTime;
    use serde::{Deserialize, Deserializer, Serializer};

    const FORMATS: [&str; 2] = ["%H:%M", "%H:%M:%S"];

    /// Serializes a required time as `HH:MM`.
    pub fn serialize<S: Serializer>(time: &NaiveTime, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&time.format("%H:%M").to_string())
    }

    /// Deserializes a required time from `HH:MM` (or legacy `HH:MM:SS`).
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<NaiveTime, D::Error> {
        let raw = String::deserialize(deserializer)?;
        parse_time(&raw)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid HH:MM time: {raw}")))
    }

    /// Serde adapter for `Option<NaiveTime>` fields.
    pub mod option {
        use chrono::NaiveTime;
        use serde::{Deserialize, Deserializer, Serializer};

        /// Serializes `Some(HH:MM)` or `null`.
        pub fn serialize<S: Serializer>(
            time: &Option<NaiveTime>,
            serializer: S,
        ) -> Result<S::Ok, S::Error> {
            match time {
                Some(time) => serializer.serialize_some(&time.format("%H:%M").to_string()),
                None => serializer.serialize_none(),
            }
        }

        /// Deserializes `HH:MM`, `HH:MM:SS` or `null`.
        pub fn deserialize<'de, D: Deserializer<'de>>(
            deserializer: D,
        ) -> Result<Option<NaiveTime>, D::Error> {
            let raw = Option::<String>::deserialize(deserializer)?;
            match raw.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                Some(value) => super::parse_time(value).map(Some).ok_or_else(|| {
                    serde::de::Error::custom(format!("invalid HH:MM time: {value}"))
                }),
                None => Ok(None),
            }
        }
    }

    fn parse_time(raw: &str) -> Option<NaiveTime> {
        FORMATS
            .iter()
            .find_map(|format| NaiveTime::parse_from_str(raw.trim(), format).ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn date(year: i32, month: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(year, month, day).expect("date")
    }

    #[test]
    fn settings_patch_only_touches_present_fields() {
        let mut settings = Settings {
            language: Language::Ru,
            theme: ThemeSetting::Dark,
            ..Settings::default()
        };

        SettingsPatch {
            language: Some(Language::En),
            ..SettingsPatch::default()
        }
        .apply_to(&mut settings);

        assert_eq!(settings.language, Language::En);
        assert_eq!(settings.theme, ThemeSetting::Dark);
        assert_eq!(settings.day_start_hour, 0);
        assert_eq!(settings.global_shortcut, "Ctrl+Alt+T");
    }

    #[test]
    fn settings_sanitize_keeps_only_valid_accent_hex() {
        let mut settings = Settings {
            accent_color: " #4CC2FF ".into(),
            ..Settings::default()
        };
        settings.sanitize();
        assert_eq!(settings.accent_color, "#4cc2ff");

        settings.accent_color = "red".into();
        settings.sanitize();
        assert_eq!(settings.accent_color, "");
    }

    #[test]
    fn settings_patch_can_reset_the_accent_color() {
        let mut settings = Settings {
            accent_color: "#ff0000".into(),
            ..Settings::default()
        };
        SettingsPatch {
            accent_color: Some(String::new()),
            ..SettingsPatch::default()
        }
        .apply_to(&mut settings);
        settings.sanitize();
        assert_eq!(settings.accent_color, "");
    }

    #[test]
    fn settings_sanitize_normalizes_legacy_acrylic_backdrop_to_solid() {
        let mut settings: Settings = serde_json::from_str(
            r##"{ "backdrop": "acrylic", "background_opacity": 70, "separate_accents": true, "accent_color_light": "#112233" }"##,
        )
        .expect("legacy settings");
        settings.sanitize();
        assert_eq!(settings.backdrop, Backdrop::Solid);
        assert_eq!(settings.accent_color, "#112233");
        let reserialized = serde_json::to_value(&settings).expect("serialize");
        assert!(reserialized.get("background_opacity").is_none());
        assert!(reserialized.get("separate_accents").is_none());
        assert!(reserialized.get("accent_color_light").is_none());
    }

    #[test]
    fn legacy_light_accent_migrates_only_when_shared_accent_is_empty() {
        let mut light_only: Settings = serde_json::from_str(
            r##"{ "separate_accents": true, "accent_color": "", "accent_color_light": " #4CC2FF " }"##,
        )
        .expect("light-only settings");
        light_only.sanitize();
        assert_eq!(light_only.accent_color, "#4cc2ff");
        assert!(!light_only.legacy_separate_accents);
        assert!(light_only.legacy_accent_color_light.is_empty());
        let json = serde_json::to_value(&light_only).expect("serialize");
        assert_eq!(
            json.get("accent_color").and_then(serde_json::Value::as_str),
            Some("#4cc2ff")
        );
        assert!(json.get("separate_accents").is_none());
        assert!(json.get("accent_color_light").is_none());

        let mut both: Settings = serde_json::from_str(
            r##"{ "separate_accents": true, "accent_color": "#AABBCC", "accent_color_light": "#112233" }"##,
        )
        .expect("both accents");
        both.sanitize();
        assert_eq!(both.accent_color, "#aabbcc");

        let mut light_theme: Settings = serde_json::from_str(
            r##"{ "theme": "light", "separate_accents": true, "accent_color": "#AABBCC", "accent_color_light": "#112233" }"##,
        )
        .expect("both accents in light theme");
        light_theme.sanitize();
        assert_eq!(light_theme.accent_color, "#112233");

        let mut disabled: Settings = serde_json::from_str(
            r##"{ "separate_accents": false, "accent_color": "", "accent_color_light": "#112233" }"##,
        )
        .expect("disabled separate accents");
        disabled.sanitize();
        assert_eq!(disabled.accent_color, "");

        let mut invalid: Settings = serde_json::from_str(
            r##"{ "separate_accents": true, "accent_color": "", "accent_color_light": "red" }"##,
        )
        .expect("invalid light accent");
        invalid.sanitize();
        assert_eq!(invalid.accent_color, "");
    }

    #[test]
    fn legacy_light_accent_migration_is_idempotent_and_handles_invalid_dark() {
        let mut settings: Settings = serde_json::from_str(
            r##"{ "separate_accents": true, "accent_color": "not-a-color", "accent_color_light": "#4CC2FF" }"##,
        )
        .expect("legacy accents");
        settings.sanitize();
        assert_eq!(settings.accent_color, "#4cc2ff");
        settings.sanitize();
        assert_eq!(settings.accent_color, "#4cc2ff");
        assert!(!settings.legacy_separate_accents);
        assert!(settings.legacy_accent_color_light.is_empty());
        let json = serde_json::to_value(&settings).expect("serialize");
        assert_eq!(
            json.get("accent_color").and_then(serde_json::Value::as_str),
            Some("#4cc2ff")
        );
        assert!(json.get("separate_accents").is_none());
        assert!(json.get("accent_color_light").is_none());
    }

    #[test]
    fn settings_patch_normalizes_legacy_acrylic_backdrop() {
        let mut settings = Settings::default();
        SettingsPatch {
            backdrop: Some(Backdrop::Acrylic),
            ..SettingsPatch::default()
        }
        .apply_to(&mut settings);
        assert_eq!(settings.backdrop, Backdrop::Solid);
    }

    #[test]
    fn v2_documents_keep_custom_tags_after_schema_upgrade() {
        let mut data = AppData {
            schema_version: 2,
            tags: vec![Tag::new("Custom", "star", "violet", 0)],
            ..AppData::default()
        };
        data.sanitize();
        assert_eq!(data.schema_version, SCHEMA_VERSION);
        assert_eq!(data.tags.len(), 1);
        assert_eq!(data.tags[0].name, "Custom");
    }

    #[test]
    fn every_n_days_recurrence_validates_its_range() {
        assert!(RecurrenceRule::EveryNDays { days: 14 }.validate().is_ok());
        assert!(RecurrenceRule::EveryNDays { days: 0 }.validate().is_err());
        assert!(
            RecurrenceRule::EveryNDays { days: 3651 }
                .validate()
                .is_err()
        );
    }

    #[test]
    fn standard_mode_forces_compact_off() {
        let mut settings = Settings {
            window_mode: WindowMode::Standard,
            window_bounds: WindowBounds {
                compact: true,
                ..WindowBounds::default()
            },
            ..Settings::default()
        };
        settings.sanitize();
        assert!(!settings.window_bounds.compact);
    }

    #[test]
    fn sanitize_reports_invalid_and_duplicate_tasks() {
        let valid = Task::new("Valid", RecurrenceRule::Daily, date(2026, 12, 1), None, 0);
        let mut invalid = Task::new(
            "Invalid",
            RecurrenceRule::Weekly { weekdays: vec![1] },
            date(2026, 12, 1),
            None,
            1,
        );
        invalid.title = "   ".to_string();
        let duplicate = Task {
            id: valid.id,
            title: "Duplicate".to_string(),
            ..valid.clone()
        };
        let mut data = AppData {
            tasks: vec![valid.clone(), invalid, duplicate],
            ..AppData::default()
        };

        let warnings = data.sanitize_with_warnings();
        assert_eq!(data.tasks.len(), 1);
        assert_eq!(data.tasks[0].id, valid.id);
        assert_eq!(warnings.len(), 2);
        assert!(warnings.iter().any(|warning| warning.contains("duplicate")));
        assert!(warnings.iter().any(|warning| warning.contains("invalid")));
    }

    #[test]
    fn sanitize_repairs_out_of_range_recurrence_instead_of_dropping_the_task() {
        let mut task = Task::new(
            "Repairable",
            RecurrenceRule::Weekly {
                weekdays: vec![1, 9, 2],
            },
            date(2026, 12, 1),
            None,
            0,
        );
        task.recurrence = RecurrenceRule::Weekly {
            weekdays: vec![1, 9, 2],
        };
        let mut data = AppData {
            tasks: vec![task.clone()],
            ..AppData::default()
        };
        let warnings = data.sanitize_with_warnings();
        assert!(warnings.is_empty());
        assert_eq!(data.tasks.len(), 1);
        assert_eq!(
            data.tasks[0].recurrence,
            RecurrenceRule::Weekly {
                weekdays: vec![1, 2]
            }
        );
    }

    #[test]
    fn legacy_schema_seeds_localized_default_tags() {
        let mut data: AppData = serde_json::from_str(
            r#"{ "schema_version": 1, "settings": { "language": "ru" }, "tasks": [] }"#,
        )
        .expect("legacy document");
        data.sanitize();
        assert_eq!(data.schema_version, SCHEMA_VERSION);
        assert!(data.tags.iter().any(|tag| tag.name == "Дом"));
        assert!(data.tags.iter().any(|tag| tag.name == "Работа"));
    }

    #[test]
    fn deleting_all_tags_stays_deleted_on_current_schema() {
        let mut data = AppData {
            tags: Vec::new(),
            ..AppData::default()
        };
        data.sanitize();
        assert!(data.tags.is_empty());
    }

    #[test]
    fn sanitize_drops_invalid_and_duplicate_tags() {
        let valid = Tag::new("Home", "home", "blue", 0);
        let duplicate = Tag::new("home", "heart", "green", 1);
        let invalid = Tag::new("Bad", "not-an-icon", "blue", 2);
        let mut data = AppData {
            tags: vec![valid.clone(), duplicate, invalid],
            ..AppData::default()
        };

        let warnings = data.sanitize_with_warnings();
        assert_eq!(data.tags.len(), 1);
        assert_eq!(data.tags[0].id, valid.id);
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("duplicate tag"))
        );
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("invalid tag"))
        );
    }

    #[test]
    fn task_referencing_dropped_duplicate_tag_becomes_untagged() {
        let kept = Tag::seeded(1, "Home", "home", "blue", 0);
        let duplicate_name = Tag::seeded(2, "home", "home", "blue", 1);
        let mut task = Task::new("Task", RecurrenceRule::Daily, date(2026, 12, 12), None, 0);
        task.tag_id = Some(duplicate_name.id);
        let mut data = AppData {
            tags: vec![kept, duplicate_name],
            tasks: vec![task],
            ..AppData::default()
        };
        let warnings = data.sanitize_with_warnings();
        assert!(
            warnings
                .iter()
                .any(|warning| warning.contains("dropped duplicate tag name"))
        );
        assert_eq!(data.tasks[0].tag_id, None);
        assert_eq!(data.tags.len(), 1);
    }

    #[test]
    fn task_with_missing_tag_is_untagged() {
        let mut task = Task::new("Tagged", RecurrenceRule::Daily, date(2026, 12, 1), None, 0);
        task.tag_id = Some(Uuid::new_v4());
        let mut data = AppData {
            tasks: vec![task],
            tags: Vec::new(),
            ..AppData::default()
        };
        data.sanitize();
        assert_eq!(data.tasks[0].tag_id, None);
    }

    #[test]
    fn invalid_optional_time_is_rejected() {
        let json = r#"{
          "id": "550e8400-e29b-41d4-a716-446655440000",
          "title": "Task",
          "recurrence": { "type": "daily" },
          "start_date": "2026-12-01",
          "reminder_time": "25:00",
          "created_at": "2026-12-01T10:00:00Z"
        }"#;
        assert!(serde_json::from_str::<Task>(json).is_err());
    }

    #[test]
    fn once_without_date_deserializes_from_minimal_json() {
        let rule: RecurrenceRule =
            serde_json::from_str(r#"{ "type": "once" }"#).expect("once rule");
        assert_eq!(rule, RecurrenceRule::Once { date: None });
    }
}
