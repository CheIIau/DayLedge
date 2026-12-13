import type { DayView, Settings, Tag, Task, TaskView } from "../types/domain";

export function makeSettings(overrides: Partial<Settings> = {}): Settings {
  return {
    language: "ru",
    theme: "system",
    window_mode: "widget",
    always_on_top: true,
    skip_taskbar_in_widget: true,
    backdrop: "mica",
    day_start_hour: 0,
    autostart: false,
    global_shortcut: "Ctrl+Alt+T",
    notifications_enabled: true,
    accent_color: "",
    window_bounds: { x: null, y: null, width: 336, height: 460, compact: false },
    ...overrides,
  };
}

export function makeTask(overrides: Partial<Task> = {}): Task {
  return {
    id: "11111111-1111-4111-8111-111111111111",
    title: "Task",
    notes: "",
    recurrence: { type: "daily" },
    start_date: "2026-12-01",
    reminder_time: null,
    created_at: "2026-12-01T10:00:00Z",
    archived: false,
    order: 0,
    tag_id: null,
    priority: "normal",
    ...overrides,
  };
}

export function makeTag(overrides: Partial<Tag> = {}): Tag {
  return {
    id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
    name: "Дом",
    icon: "home",
    color: "blue",
    order: 0,
    ...overrides,
  };
}

export function makeTaskView(overrides: Partial<TaskView> = {}): TaskView {
  return {
    task: makeTask(),
    completed: false,
    completed_at: null,
    is_overdue: false,
    ...overrides,
  };
}

export function makeDayView(overrides: Partial<DayView> = {}): DayView {
  return {
    date: "2026-12-13",
    tasks: [],
    completed_count: 0,
    total_count: 0,
    ...overrides,
  };
}
