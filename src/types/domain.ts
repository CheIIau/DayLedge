// Mirrors the Rust DTOs in `src-tauri/src/domain/models.rs` 1:1.
// Dates are ISO `YYYY-MM-DD`, timestamps are RFC 3339 UTC, times are `HH:MM`.

export type Language = "en" | "ru";
export type ThemeSetting = "system" | "dark" | "light";
export type WindowMode = "widget" | "standard";
export type Backdrop = "mica" | "solid";
export type ResolvedTheme = "dark" | "light";
export type Priority = "normal" | "important";
export type WindowAnchor = "top_left" | "top_right" | "bottom_left" | "bottom_right";

export interface Tag {
  id: string;
  name: string;
  icon: string;
  color: string;
  order: number;
}

export interface TagPatch {
  id: string;
  name?: string;
  icon?: string;
  color?: string;
}

export interface WindowBounds {
  x: number | null;
  y: number | null;
  width: number;
  height: number;
  compact: boolean;
}

export interface Settings {
  language: Language;
  theme: ThemeSetting;
  window_mode: WindowMode;
  always_on_top: boolean;
  skip_taskbar_in_widget: boolean;
  backdrop: Backdrop;
  day_start_hour: number;
  autostart: boolean;
  global_shortcut: string;
  notifications_enabled: boolean;
  /** `#RRGGBB`, or empty for the theme default accent. */
  accent_color: string;
  window_bounds: WindowBounds;
}

export type RecurrenceRule =
  | { type: "once"; date: string | null }
  | { type: "daily" }
  | { type: "weekly"; weekdays: number[] }
  | { type: "monthly"; day: number }
  | { type: "yearly"; month: number; day: number }
  | { type: "every_n_days"; days: number };

export interface Task {
  id: string;
  title: string;
  notes: string;
  recurrence: RecurrenceRule;
  start_date: string;
  /** `HH:MM` or null. */
  reminder_time: string | null;
  created_at: string;
  archived: boolean;
  order: number;
  tag_id: string | null;
  priority: Priority;
}

export interface Completion {
  task_id: string;
  completed_at: string;
}

export interface OneOffCompletion {
  logical_date: string;
  completed_at: string;
}

export interface AppData {
  schema_version: number;
  settings: Settings;
  tasks: Task[];
  tags: Tag[];
  /** Keyed by logical date (`YYYY-MM-DD`). */
  completions: Record<string, Completion[]>;
  /** Keyed by logical date; recurring occurrences skipped that day. */
  skipped: Record<string, string[]>;
  /** Keyed by task id. */
  one_off_completions: Record<string, OneOffCompletion>;
  /** Keyed by logical date; values are task ids already notified. */
  fired_reminders: Record<string, string[]>;
}

export interface TaskView {
  task: Task;
  completed: boolean;
  completed_at: string | null;
  is_overdue: boolean;
}

export interface DayView {
  date: string;
  tasks: TaskView[];
  completed_count: number;
  total_count: number;
}

export interface MonthView {
  year: number;
  month: number;
  days_with_tasks: string[];
}

export interface AppSnapshot {
  /** Settings and tags only; task data is loaded through day/month/all commands. */
  settings: Settings;
  tags: Tag[];
  today: string;
  theme: ResolvedTheme;
  backdrop_active: boolean;
  warnings: string[];
}

export type SettingsPatch = Partial<
  Pick<
    Settings,
    | "language"
    | "theme"
    | "window_mode"
    | "always_on_top"
    | "skip_taskbar_in_widget"
    | "backdrop"
    | "day_start_hour"
    | "autostart"
    | "global_shortcut"
    | "notifications_enabled"
    | "accent_color"
  >
>;

export interface TaskInput {
  title: string;
  notes: string;
  recurrence: RecurrenceRule;
  start_date: string | null;
  reminder_time: string | null;
  tag_id: string | null;
  priority: Priority;
}

export interface SettingsApplied {
  settings: Settings;
  theme: ResolvedTheme;
  backdrop_active: boolean;
  warnings: string[];
}
