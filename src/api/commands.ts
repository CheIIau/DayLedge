// Typed wrappers around the Rust IPC surface. Views must use these instead of
// calling `invoke` directly, and must never recompute recurrence rules in JS.

import { invoke } from "@tauri-apps/api/core";
import type {
  AppSnapshot,
  DayView,
  MonthView,
  SettingsPatch,
  SettingsApplied,
  Tag,
  TagPatch,
  Task,
  TaskInput,
  WindowAnchor,
  WindowMode,
} from "../types/domain";

export const getSnapshot = (): Promise<AppSnapshot> => invoke("get_snapshot");

export const getDay = (date: string): Promise<DayView> =>
  invoke("get_day", { date });

export const getMonth = (year: number, month: number): Promise<MonthView> =>
  invoke("get_month", { year, month });

export const getAllTasks = (): Promise<Task[]> => invoke("get_all_tasks");

export const createTask = (input: TaskInput): Promise<Task> =>
  invoke("create_task", { input });

export const updateTask = (task: Task): Promise<Task> =>
  invoke("update_task", { task });

export const deleteTask = (id: string): Promise<void> =>
  invoke("delete_task", { id });

export const reorderTasks = (ids: string[]): Promise<void> =>
  invoke("reorder_tasks", { ids });

export const setTaskCompleted = (
  id: string,
  date: string,
  completed: boolean,
): Promise<DayView> =>
  invoke("set_task_completed", { id, date, completed });

export const setTaskSkipped = (
  id: string,
  date: string,
  skipped: boolean,
): Promise<DayView> => invoke("set_task_skipped", { id, date, skipped });

export const setTasksCompleted = (
  ids: string[],
  date: string,
  completed: boolean,
): Promise<DayView> => invoke("set_tasks_completed", { ids, date, completed });

export const createTag = (
  name: string,
  icon: string,
  color: string,
): Promise<Tag> => invoke("create_tag", { name, icon, color });

export const updateTag = (patch: TagPatch): Promise<Tag> =>
  invoke("update_tag", { patch });

export const deleteTag = (id: string): Promise<void> =>
  invoke("delete_tag", { id });

export const updateSettings = (
  patch: SettingsPatch,
): Promise<SettingsApplied> => invoke("update_settings", { patch });

export const setWindowMode = (mode: WindowMode): Promise<void> =>
  invoke("set_window_mode", { mode });

export const setAlwaysOnTop = (enabled: boolean): Promise<boolean> =>
  invoke("set_always_on_top", { enabled });

export const toggleCompact = (): Promise<boolean> => invoke("toggle_compact");

export const setWindowAnchor = (anchor: WindowAnchor): Promise<void> =>
  invoke("set_window_anchor", { anchor });

export const openDataFolder = (): Promise<void> => invoke("open_data_folder");

export const getDataFolder = (): Promise<string> => invoke("get_data_folder");

export const quitApp = (): Promise<void> => invoke("quit_app");
