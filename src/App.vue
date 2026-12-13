<script setup lang="ts">
import {
  computed,
  onBeforeUnmount,
  onMounted,
  ref,
  watch,
  watchEffect,
} from "vue";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  createTask,
  createTag,
  deleteTag,
  deleteTask,
  getDataFolder,
  getDay,
  getSnapshot,
  openDataFolder,
  reorderTasks,
  setAlwaysOnTop,
  setTaskCompleted,
  setTasksCompleted,
  setTaskSkipped,
  setWindowAnchor,
  toggleCompact,
  updateTag,
  updateTask,
} from "./api/commands";
import type {
  AppSnapshot,
  DayView,
  Priority,
  ResolvedTheme,
  Settings,
  TagPatch,
  Task,
  TaskView,
  WindowAnchor,
} from "./types/domain";
import type { MainView } from "./types/ui";
import { addDaysIso, setLocale, useI18n } from "./i18n";
import { accentForeground, accentHover } from "./utils/accent";
import { errorMessage } from "./utils/errors";
import { useAllTasks } from "./composables/useAllTasks";
import { useCalendarState } from "./composables/useCalendarState";
import { useContextMenu } from "./composables/useContextMenu";
import { useSelection } from "./composables/useSelection";
import { useSettingsManager } from "./composables/useSettingsManager";
import { useTaskEditor } from "./composables/useTaskEditor";
import TitleBar from "./components/TitleBar.vue";
import NavTabs from "./components/NavTabs.vue";
import TodayView from "./components/TodayView.vue";
import CalendarView from "./components/CalendarView.vue";
import AllTasksView from "./components/AllTasksView.vue";
import SettingsView from "./components/SettingsView.vue";
import TaskEditorModal from "./components/TaskEditorModal.vue";
import CompactPill from "./components/CompactPill.vue";
import Icons from "./components/Icons.vue";
import SelectionBar from "./components/SelectionBar.vue";
import UndoToastStack from "./components/UndoToastStack.vue";
import AppContextMenu from "./components/AppContextMenu.vue";

const { t } = useI18n();

const snapshot = ref<AppSnapshot | null>(null);
const confirmedSettings = ref<Settings | null>(null);
const today = ref("");
const theme = ref<ResolvedTheme>("dark");
const backdropActive = ref(false);
const warnings = ref<string[]>([]);
const dataFolder = ref("");

const view = ref<MainView>("today");
const settingsOpen = ref(false);
const todayView = ref<DayView | null>(null);
const tomorrowView = ref<DayView | null>(null);
const loading = ref(true);
const busy = ref(false);
const error = ref<string | null>(null);
const refreshError = ref<string | null>(null);
const todayError = ref<string | null>(null);
const tomorrowError = ref<string | null>(null);

const selectedDate = ref("");
const activeDay = ref<DayView | null>(null);
const quickDraft = ref("");
const tomorrowDraft = ref("");

const pendingDeletes = ref<Array<{ task: Task; timer: number }>>([]);
const hiddenTaskIds = new Set<string>();
const skipToasts = ref<Array<{ task: Task; date: string; timer: number }>>([]);

const settings = computed(() => snapshot.value?.settings ?? null);
const tags = computed(() => snapshot.value?.tags ?? []);
const compact = computed(() => settings.value?.window_bounds.compact ?? false);
const standard = computed(() => settings.value?.window_mode === "standard");
const pinned = computed(() => settings.value?.always_on_top ?? true);
const todayRemaining = computed(() => {
  const day = todayView.value;
  if (!day) return 0;
  return Math.max(0, day.total_count - day.completed_count);
});
const tomorrowDate = computed(() =>
  today.value ? addDaysIso(today.value, 1) : "",
);

let unlisteners: UnlistenFn[] = [];
let disposed = false;
let refreshRunning = false;
let refreshPending = false;
let dataEpoch = 0;
let settingsGeneration = 0;
let themeGeneration = 0;
const pinBusy = ref(false);
const collapseBusy = ref(false);

const {
  selectedTaskIds,
  selectedCount,
  actionableViews,
  selectionCanComplete,
  selectionAllCompleted,
  clearSelection,
  toggleTaskSelection,
  removeFromSelection,
  pruneToAvailable,
} = useSelection({
  view,
  today,
  selectedDate,
  todayView,
  tomorrowView,
  activeDay,
});

const {
  monthView,
  monthLoading,
  calendarError,
  loadCalendar,
  ensureCalendar,
  changeMonth,
  jumpToToday,
  selectDate,
  syncDate,
} = useCalendarState({
  today,
  selectedDate,
  activeDay,
  filterDay: filterHiddenDay,
  clearSelection,
});

const { allTasks, allLoading, allError, loadAllTasks } = useAllTasks(hiddenTaskIds);

const { settingsBusy, queueSettingsPatch, refreshOptimisticSettings } =
  useSettingsManager({
    snapshot,
    confirmedSettings,
    theme,
    backdropActive,
    warnings,
    error,
    refreshError,
    today,
    selectedDate,
    view,
    todayView,
    tomorrowView,
    applySnapshot,
    syncDate,
    filterDay: filterHiddenDay,
    loadCalendar,
    loadAllTasks,
    markDataChanged: () => {
      dataEpoch += 1;
    },
    markSettingsChanged: () => {
      settingsGeneration += 1;
    },
  });

const {
  editorOpen,
  editorTask,
  editorDate,
  editorInitialTitle,
  editorError,
  openNewTask,
  openEditTask,
  closeEditor,
  saveEditor,
} = useTaskEditor({
  busy,
  today,
  error,
  markDataChanged: () => {
    dataEpoch += 1;
  },
  refreshVisible,
  clearSelection,
  clearQuickDraft: (source) => {
    if (source === "today") quickDraft.value = "";
    else tomorrowDraft.value = "";
  },
});

const {
  contextMenu,
  contextCanMoveToTomorrow,
  contextCanMoveToToday,
  contextCanSkipToday,
  contextCanTogglePriority,
  openForActiveRow,
  onContextMenu,
  close: closeContextMenu,
  dismiss: dismissContextMenu,
} = useContextMenu({
  view,
  today,
  tomorrowDate,
  selectedDate,
  todayView,
  tomorrowView,
  activeDay,
  findTaskById,
});
const activeViewError = computed(() => {
  if (view.value === "tomorrow") return tomorrowError.value;
  if (view.value === "calendar") return calendarError.value;
  if (view.value === "all") return allError.value;
  return todayError.value;
});
const bannerError = computed(
  () => error.value ?? refreshError.value ?? activeViewError.value,
);

function filterHiddenDay(day: DayView | null): DayView | null {
  if (!day || hiddenTaskIds.size === 0) return day;
  const tasks = day.tasks.filter((item) => !hiddenTaskIds.has(item.task.id));
  if (tasks.length === day.tasks.length) return day;
  return {
    ...day,
    tasks,
    total_count: tasks.length,
    completed_count: tasks.filter((item) => item.completed).length,
  };
}

function applySnapshot(
  snap: AppSnapshot,
  options: {
    forceSettings?: boolean;
    themeGeneration?: number;
    settingsGeneration?: number;
  } = {},
): void {
  const freshSettings =
    options.settingsGeneration === undefined ||
    options.settingsGeneration === settingsGeneration;
  const keepOptimistic =
    freshSettings && settingsBusy.value && !options.forceSettings && snapshot.value;
  if (!freshSettings && snapshot.value) {
    snapshot.value = {
      ...snap,
      settings: {
        ...snapshot.value.settings,
        window_bounds: snap.settings.window_bounds,
      },
    };
  } else if (keepOptimistic && snapshot.value) {
    snapshot.value = {
      ...snap,
      settings: {
        ...snapshot.value.settings,
        window_bounds: snap.settings.window_bounds,
      },
    };
  } else {
    snapshot.value = snap;
    confirmedSettings.value = snap.settings;
  }

  today.value = snap.today;
  if ((options.themeGeneration ?? themeGeneration) === themeGeneration) {
    theme.value = snap.theme;
  }
  backdropActive.value = snap.backdrop_active;
  warnings.value = snap.warnings;
  if (freshSettings && (!settingsBusy.value || options.forceSettings)) {
    const language = snapshot.value?.settings.language ?? snap.settings.language;
    setLocale(language);
  }
  if (!selectedDate.value) selectedDate.value = snap.today;
}

watchEffect(() => {
  const root = document.documentElement;
  root.dataset.theme = theme.value;
  const mica = snapshot.value?.settings.backdrop === "mica" && backdropActive.value;
  root.dataset.backdrop = mica ? "mica" : "solid";
  root.dataset.mode = snapshot.value?.settings.window_mode ?? "widget";
  const accent = snapshot.value?.settings.accent_color?.trim() ?? "";
  if (accent) {
    root.style.setProperty("--accent", accent);
    root.style.setProperty("--accent-hover", accentHover(accent));
    root.style.setProperty("--accent-text", accentForeground(accent));
  } else {
    root.style.removeProperty("--accent");
    root.style.removeProperty("--accent-hover");
    root.style.removeProperty("--accent-text");
  }
});

watch(compact, (isCompact) => {
  if (isCompact) {
    editorOpen.value = false;
    settingsOpen.value = false;
    dismissContextMenu();
    clearSelection();
    error.value = null;
    refreshError.value = null;
  }
});

watch(view, (next) => {
  dismissContextMenu();
  clearSelection();
  if (loading.value || !today.value) return;
  if (next === "calendar") {
    void ensureCalendar();
  } else if (next === "all") {
    void loadAllTasks();
  }
});

async function bootstrap(): Promise<void> {
  loading.value = true;
  error.value = null;
  refreshError.value = null;
  todayError.value = null;
  tomorrowError.value = null;
  calendarError.value = null;
  allError.value = null;
  try {
    const snap = await getSnapshot();
    applySnapshot(snap, { forceSettings: true });
    syncDate(snap.today);
    try {
      todayView.value = filterHiddenDay(await getDay(snap.today));
    } catch (value) {
      todayError.value = errorMessage(value, t("error.load"));
    }
    try {
      tomorrowView.value = filterHiddenDay(await getDay(addDaysIso(snap.today, 1)));
    } catch (value) {
      tomorrowError.value = errorMessage(value, t("error.load"));
    }
    try {
      dataFolder.value = await getDataFolder();
    } catch {
      dataFolder.value = "";
    }
  } catch (value) {
    error.value = errorMessage(value, t("error.load"));
    todayError.value = error.value;
  } finally {
    loading.value = false;
  }
}

async function refreshVisible(): Promise<void> {
  if (refreshRunning) {
    refreshPending = true;
    return;
  }
  refreshRunning = true;
  const epoch = dataEpoch;
  const themeGen = themeGeneration;
  const settingsGen = settingsGeneration;
  try {
    const snap = await getSnapshot();
    if (epoch !== dataEpoch) {
      refreshPending = true;
      return;
    }
    applySnapshot(snap, {
      themeGeneration: themeGen,
      settingsGeneration: settingsGen,
    });

    const day = await getDay(snap.today);
    if (epoch !== dataEpoch) {
      refreshPending = true;
      return;
    }
    todayView.value = filterHiddenDay(day);
    todayError.value = null;

    try {
      tomorrowView.value = filterHiddenDay(await getDay(addDaysIso(snap.today, 1)));
      tomorrowError.value = null;
    } catch (value) {
      tomorrowError.value = errorMessage(value, t("error.load"));
    }
    if (epoch !== dataEpoch) {
      refreshPending = true;
      return;
    }

    if (view.value === "calendar") {
      await loadCalendar(false);
    } else if (view.value === "all") {
      await loadAllTasks(false);
    }
    pruneSelectionForView();
    if (contextMenu.value && !findTaskById(contextMenu.value.task.id)) {
      dismissContextMenu();
    }
    refreshError.value = null;
  } catch (value) {
    refreshError.value = errorMessage(value, t("error.load"));
  } finally {
    refreshRunning = false;
    if (refreshPending) {
      refreshPending = false;
      void refreshVisible();
    }
  }
}

/** Drops selected ids that no longer exist in the visible list. */
function pruneSelectionForView(): void {
  let available: Set<string> | null = null;
  if (view.value === "today") {
    available = new Set((todayView.value?.tasks ?? []).map((item) => item.task.id));
  } else if (view.value === "tomorrow") {
    available = new Set(
      (tomorrowView.value?.tasks ?? []).map((item) => item.task.id),
    );
  } else if (view.value === "calendar") {
    if (activeDay.value?.date === selectedDate.value) {
      available = new Set(
        (activeDay.value?.tasks ?? []).map((item) => item.task.id),
      );
    }
  } else {
    available = new Set(allTasks.value.map((task) => task.id));
  }
  if (available) pruneToAvailable(available);
}

type QuickDraftSource = "today" | "tomorrow";

async function quickAdd(
  title: string,
  date = today.value,
  source: QuickDraftSource = "today",
): Promise<boolean> {
  if (busy.value || !date) return false;
  busy.value = true;
  error.value = null;
  dataEpoch += 1;
  try {
    await createTask({
      title,
      notes: "",
      recurrence: { type: "once", date },
      start_date: date,
      reminder_time: null,
      tag_id: null,
      priority: "normal",
    });
    if (source === "today") quickDraft.value = "";
    else tomorrowDraft.value = "";
    void refreshVisible();
    return true;
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
    return false;
  } finally {
    busy.value = false;
  }
}

function quickAddTomorrow(title: string): Promise<boolean> {
  return quickAdd(title, tomorrowDate.value, "tomorrow");
}

async function toggleTask(item: TaskView): Promise<void> {
  if (busy.value || view.value === "tomorrow") return;
  const date =
    view.value === "calendar" ? selectedDate.value || today.value : today.value;
  if (!date) return;
  if (date > today.value) return;
  if (item.task.recurrence.type === "once" && date !== today.value) {
    return;
  }
  busy.value = true;
  error.value = null;
  dataEpoch += 1;
  try {
    const updated = await setTaskCompleted(item.task.id, date, !item.completed);
    if (view.value === "calendar" && date === selectedDate.value) {
      activeDay.value = filterHiddenDay(updated);
    }
    if (date === today.value) {
      todayView.value = filterHiddenDay(updated);
    } else {
      try {
        todayView.value = filterHiddenDay(await getDay(today.value));
      } catch (value) {
        refreshError.value = errorMessage(value, t("error.load"));
      }
    }
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
  } finally {
    busy.value = false;
  }
}

async function completeSelectedTasks(): Promise<void> {
  if (busy.value || !selectionCanComplete.value) return;
  const date =
    view.value === "calendar" ? selectedDate.value : today.value;
  if (!date || date > today.value) return;
  const ids = actionableViews.value.map((item) => item.task.id);
  if (ids.length === 0) {
    clearSelection();
    return;
  }
  const completed = !selectionAllCompleted.value;
  busy.value = true;
  error.value = null;
  dataEpoch += 1;
  try {
    const updated = await setTasksCompleted(ids, date, completed);
    if (date === today.value) todayView.value = filterHiddenDay(updated);
    if (view.value === "calendar" && date === selectedDate.value) {
      activeDay.value = filterHiddenDay(updated);
    }
    clearSelection();
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
  } finally {
    busy.value = false;
  }
}

function deleteSelectedTasks(): void {
  const tasks = selectedTaskIds.value
    .map((id) => findTaskById(id))
    .filter((task): task is Task => Boolean(task));
  clearSelection();
  for (const task of tasks) removeTask(task);
}

async function placeWindow(anchor: WindowAnchor): Promise<void> {
  try {
    await setWindowAnchor(anchor);
  } catch (value) {
    error.value = errorMessage(value, t("error.generic"));
  }
}

function removeTaskLocally(id: string): void {
  todayView.value = filterHiddenDay(todayView.value);
  tomorrowView.value = filterHiddenDay(tomorrowView.value);
  activeDay.value = filterHiddenDay(activeDay.value);
  allTasks.value = allTasks.value.filter((task) => task.id !== id);
  if (contextMenu.value?.task.id === id) dismissContextMenu();
  if (
    view.value === "calendar" &&
    activeDay.value &&
    activeDay.value.tasks.length === 0 &&
    monthView.value?.days_with_tasks.includes(activeDay.value.date)
  ) {
    const date = activeDay.value.date;
    monthView.value = {
      ...monthView.value,
      days_with_tasks: monthView.value.days_with_tasks.filter(
        (entry) => entry !== date,
      ),
    };
  }
}

async function commitPendingDelete(id: string): Promise<void> {
  const entry = pendingDeletes.value.find((item) => item.task.id === id);
  if (!entry) return;
  clearTimeout(entry.timer);
  pendingDeletes.value = pendingDeletes.value.filter(
    (item) => item.task.id !== id,
  );
  try {
    await deleteTask(id);
  } catch (value) {
    error.value = errorMessage(value, t("error.delete"));
  } finally {
    hiddenTaskIds.delete(id);
    await refreshVisible();
  }
}

function undoDelete(id: string): void {
  const entry = pendingDeletes.value.find((item) => item.task.id === id);
  if (!entry) return;
  clearTimeout(entry.timer);
  pendingDeletes.value = pendingDeletes.value.filter(
    (item) => item.task.id !== id,
  );
  hiddenTaskIds.delete(id);
  dataEpoch += 1;
  void refreshVisible();
}

function removeTask(task: Task): void {
  if (busy.value || pendingDeletes.value.some((item) => item.task.id === task.id)) {
    return;
  }
  editorOpen.value = false;
  error.value = null;
  dataEpoch += 1;
  removeFromSelection(task.id);
  for (const item of skipToasts.value) {
    if (item.task.id === task.id) clearTimeout(item.timer);
  }
  skipToasts.value = skipToasts.value.filter(
    (item) => item.task.id !== task.id,
  );
  hiddenTaskIds.add(task.id);
  const timer = window.setTimeout(() => {
    void commitPendingDelete(task.id);
  }, 5000);
  pendingDeletes.value = [...pendingDeletes.value, { task, timer }];
  removeTaskLocally(task.id);
}

function findTaskById(id: string): Task | null {
  const fromDay =
    todayView.value?.tasks.find((item) => item.task.id === id)?.task ??
    tomorrowView.value?.tasks.find((item) => item.task.id === id)?.task ??
    activeDay.value?.tasks.find((item) => item.task.id === id)?.task;
  return fromDay ?? allTasks.value.find((task) => task.id === id) ?? null;
}

function currentContextTask(): Task | null {
  const task = contextMenu.value?.task;
  if (!task) return null;
  return findTaskById(task.id);
}

function handleContextMenu(event: MouseEvent): void {
  if (busy.value) {
    event.preventDefault();
    return;
  }
  onContextMenu(event);
}

function editContextTask(): void {
  const task = currentContextTask();
  closeContextMenu();
  if (task) openEditTask(task);
}

function deleteContextTask(): void {
  const task = currentContextTask() ?? contextMenu.value?.task;
  closeContextMenu();
  if (task) removeTask(task);
}

async function moveTaskToDate(task: Task, date: string): Promise<void> {
  if (busy.value || !date) return;
  busy.value = true;
  error.value = null;
  dataEpoch += 1;
  try {
    await updateTask({
      ...task,
      recurrence: { type: "once", date },
      start_date: date,
    });
    removeFromSelection(task.id);
    await refreshVisible();
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
  } finally {
    busy.value = false;
  }
}

function moveContextTask(target: "today" | "tomorrow"): void {
  const task = currentContextTask();
  closeContextMenu();
  if (!task) return;
  const date = target === "today" ? today.value : tomorrowDate.value;
  void moveTaskToDate(task, date);
}

async function reorderVisibleTasks(ids: string[]): Promise<void> {
  if (busy.value || ids.length === 0) return;
  busy.value = true;
  error.value = null;
  dataEpoch += 1;
  try {
    await reorderTasks(ids);
    await refreshVisible();
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
  } finally {
    busy.value = false;
  }
}

async function setTaskPriority(task: Task, priority: Priority): Promise<void> {
  if (busy.value || task.priority === priority) return;
  busy.value = true;
  error.value = null;
  dataEpoch += 1;
  try {
    await updateTask({ ...task, priority });
    await refreshVisible();
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
  } finally {
    busy.value = false;
  }
}

function toggleContextPriority(): void {
  const task = currentContextTask();
  closeContextMenu();
  if (!task) return;
  void setTaskPriority(
    task,
    task.priority === "important" ? "normal" : "important",
  );
}

async function skipTask(task: Task): Promise<void> {
  if (busy.value || !today.value) return;
  const date = today.value;
  busy.value = true;
  error.value = null;
  dataEpoch += 1;
  try {
    const updated = await setTaskSkipped(task.id, date, true);
    todayView.value = filterHiddenDay(updated);
    if (view.value === "calendar" && selectedDate.value === date) {
      activeDay.value = filterHiddenDay(updated);
    }
    removeFromSelection(task.id);
    for (const item of skipToasts.value) {
      if (item.task.id === task.id) clearTimeout(item.timer);
    }
    const timer = window.setTimeout(() => {
      skipToasts.value = skipToasts.value.filter(
        (item) => item.task.id !== task.id,
      );
    }, 5000);
    skipToasts.value = [
      ...skipToasts.value.filter((item) => item.task.id !== task.id),
      { task, date, timer },
    ];
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
  } finally {
    busy.value = false;
  }
}

function skipContextTask(): void {
  const task = currentContextTask();
  closeContextMenu();
  if (task) void skipTask(task);
}

async function undoSkip(id: string): Promise<void> {
  const toast = skipToasts.value.find((item) => item.task.id === id);
  if (!toast) return;
  dataEpoch += 1;
  clearTimeout(toast.timer);
  skipToasts.value = skipToasts.value.filter(
    (item) => item.task.id !== id,
  );
  try {
    const updated = await setTaskSkipped(toast.task.id, toast.date, false);
    if (toast.date === today.value) {
      todayView.value = filterHiddenDay(updated);
    }
    const calendarShowsDate =
      view.value === "calendar" && selectedDate.value === toast.date;
    if (calendarShowsDate) {
      activeDay.value = filterHiddenDay(updated);
    }
    if (toast.date !== today.value && !calendarShowsDate) {
      await refreshVisible();
    }
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
    const timer = window.setTimeout(() => {
      skipToasts.value = skipToasts.value.filter(
        (item) => item.task.id !== id,
      );
    }, 5000);
    skipToasts.value = [
      ...skipToasts.value.filter((item) => item.task.id !== id),
      { ...toast, timer },
    ];
  }
}

async function createNewTag(
  name: string,
  icon: string,
  color: string,
): Promise<void> {
  error.value = null;
  dataEpoch += 1;
  try {
    await createTag(name, icon, color);
    await refreshVisible();
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
    await refreshVisible();
  }
}

async function saveTag(patch: TagPatch): Promise<void> {
  error.value = null;
  dataEpoch += 1;
  try {
    await updateTag(patch);
    await refreshVisible();
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
    await refreshVisible();
  }
}

async function removeTag(id: string): Promise<void> {
  error.value = null;
  dataEpoch += 1;
  try {
    await deleteTag(id);
    await refreshVisible();
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
    await refreshVisible();
  }
}

function retryActiveView(): void {
  error.value = null;
  if (!snapshot.value) {
    void bootstrap();
    return;
  }
  if (view.value === "calendar") {
    void ensureCalendar();
  } else if (view.value === "all") {
    void loadAllTasks();
  } else {
    void refreshVisible();
  }
}

function toggleSettings(): void {
  settingsOpen.value = !settingsOpen.value;
  editorOpen.value = false;
  dismissContextMenu();
  clearSelection();
  error.value = null;
}

async function hideWindow(): Promise<void> {
  try {
    await getCurrentWindow().hide();
  } catch (value) {
    error.value = errorMessage(value, t("error.generic"));
  }
}

async function reconcileSettingsSnapshot(): Promise<void> {
  try {
    const snap = await getSnapshot();
    applySnapshot(snap, { forceSettings: true });
    refreshOptimisticSettings();
  } catch (value) {
    refreshError.value = errorMessage(value, t("error.load"));
  }
}

async function togglePin(): Promise<void> {
  if (pinBusy.value) return;
  pinBusy.value = true;
  settingsGeneration += 1;
  const next = !pinned.value;
  dataEpoch += 1;
  try {
    const applied = await setAlwaysOnTop(next);
    if (confirmedSettings.value) {
      confirmedSettings.value = {
        ...confirmedSettings.value,
        always_on_top: applied,
      };
    }
    if (snapshot.value) snapshot.value.settings.always_on_top = applied;
    refreshOptimisticSettings();
    await reconcileSettingsSnapshot();
  } catch (value) {
    error.value = errorMessage(value, t("error.generic"));
  } finally {
    pinBusy.value = false;
  }
}

async function toggleCollapsed(): Promise<void> {
  if (collapseBusy.value) return;
  collapseBusy.value = true;
  settingsGeneration += 1;
  dataEpoch += 1;
  try {
    const compactNow = await toggleCompact();
    if (confirmedSettings.value) {
      confirmedSettings.value = {
        ...confirmedSettings.value,
        window_bounds: {
          ...confirmedSettings.value.window_bounds,
          compact: compactNow,
        },
      };
    }
    if (snapshot.value) {
      snapshot.value.settings.window_bounds.compact = compactNow;
    }
    refreshOptimisticSettings();
    await reconcileSettingsSnapshot();
  } catch (value) {
    error.value = errorMessage(value, t("error.generic"));
  } finally {
    collapseBusy.value = false;
  }
}

async function openFolder(): Promise<void> {
  try {
    await openDataFolder();
  } catch (value) {
    error.value = errorMessage(value, t("error.folder"));
  }
}

function onKeydown(event: KeyboardEvent): void {
  if (event.key === "ContextMenu" || (event.shiftKey && event.key === "F10")) {
    openForActiveRow(event);
    return;
  }
  if (event.key !== "Escape") return;
  if (contextMenu.value) {
    closeContextMenu();
  } else if (editorOpen.value) {
    closeEditor();
  } else if (settingsOpen.value) {
    settingsOpen.value = false;
  }
}

async function subscribe(): Promise<void> {
  const cleanups: UnlistenFn[] = [];
  try {
    cleanups.push(
      await listen("state-updated", () => {
        void refreshVisible();
      }),
    );
    cleanups.push(
      await listen<ResolvedTheme>("theme-changed", (event) => {
        themeGeneration += 1;
        theme.value = event.payload;
        if (snapshot.value) snapshot.value.theme = event.payload;
      }),
    );
    cleanups.push(
      await listen<string>("day-changed", (event) => {
        dataEpoch += 1;
        const previousToday = today.value;
        today.value = event.payload;
        if (!selectedDate.value || selectedDate.value === previousToday) {
          syncDate(event.payload);
        }
        void refreshVisible();
      }),
    );
    unlisteners = cleanups;
    if (disposed) {
      for (const unlisten of unlisteners) unlisten();
      unlisteners = [];
    }
  } catch (value) {
    for (const unlisten of cleanups) unlisten();
    error.value = errorMessage(value, t("error.load"));
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  await bootstrap();
  if (disposed) return;
  await subscribe();
});

onBeforeUnmount(() => {
  disposed = true;
  window.removeEventListener("keydown", onKeydown);
  for (const unlisten of unlisteners) unlisten();
  unlisteners = [];
  for (const entry of pendingDeletes.value) clearTimeout(entry.timer);
  for (const entry of skipToasts.value) clearTimeout(entry.timer);
});
</script>

<template>
  <div
    class="app-shell"
    :class="{ 'is-compact': compact, 'is-standard': standard }"
    @contextmenu="handleContextMenu"
  >
    <template v-if="compact && snapshot">
      <CompactPill
        :done="todayView?.completed_count ?? 0"
        :total="todayView?.total_count ?? 0"
        @expand="toggleCollapsed"
      />
    </template>

    <template v-else>
      <TitleBar
        v-if="!standard"
        :done="todayView?.completed_count ?? 0"
        :total="todayView?.total_count ?? 0"
        :pinned="pinned"
        @toggle-pin="togglePin"
        @collapse="toggleCollapsed"
        @settings="toggleSettings"
        @close="hideWindow"
      />

      <NavTabs
        v-if="!settingsOpen && !loading"
        :active="view"
        :today-remaining="todayRemaining"
        :show-window-actions="standard"
        :pinned="pinned"
        @change="view = $event"
        @toggle-pin="togglePin"
        @settings="toggleSettings"
      />

      <div v-if="bannerError && !editorOpen" class="error-banner" role="alert">
        <Icons name="warning" :size="13" />
        <span class="error-text">{{ bannerError }}</span>
        <button type="button" class="btn subtle banner-retry" @click="retryActiveView">
          {{ t("common.retry") }}
        </button>
        <button
          type="button"
          class="icon-btn small dismiss"
          :aria-label="t('common.dismiss')"
          @click="error = null; refreshError = null; calendarError = null; allError = null; todayError = null; tomorrowError = null"
        >
          <Icons name="close" :size="11" />
        </button>
      </div>

      <main class="content" :class="{ 'has-selection': selectedCount > 0 }">
        <div v-if="loading" class="empty-state full-state">
          <span class="empty-body">{{ t("common.loading") }}</span>
        </div>

        <div v-else-if="!snapshot" class="empty-state full-state">
          <span class="empty-icon"><Icons name="warning" :size="17" /></span>
          <span class="empty-title">{{ t("error.load") }}</span>
          <button type="button" class="btn" @click="bootstrap">
            {{ t("common.retry") }}
          </button>
        </div>

        <template v-else>
          <SettingsView
            v-if="settingsOpen"
            :settings="snapshot.settings"
            :warnings="warnings"
            :data-folder="dataFolder"
            :tags="tags"
            :resolved-theme="theme"
            @back="settingsOpen = false"
            @patch="queueSettingsPatch"
            @open-folder="openFolder"
            @place-window="placeWindow"
            @create-tag="createNewTag"
            @update-tag="saveTag"
            @delete-tag="removeTag"
          />

          <TodayView
            v-else-if="view === 'today' && todayView"
            :day="todayView"
            :busy="busy"
            :quick-title="quickDraft"
            :tags="tags"
            :selected-ids="selectedTaskIds"
            :add-quick-task="quickAdd"
            @update:quick-title="quickDraft = $event"
            @add-full="openNewTask(today, $event, 'today')"
            @toggle="toggleTask"
            @edit="openEditTask"
            @delete="removeTask"
            @select="toggleTaskSelection"
            @reorder="reorderVisibleTasks"
          />

          <div v-else-if="view === 'today'" class="empty-state full-state">
            <span class="empty-icon"><Icons name="warning" :size="17" /></span>
            <span class="empty-title">{{ todayError ?? t("error.load") }}</span>
            <button type="button" class="btn" @click="bootstrap">
              {{ t("common.retry") }}
            </button>
          </div>

          <TodayView
            v-else-if="view === 'tomorrow' && tomorrowView"
            :day="tomorrowView"
            :busy="busy"
            :quick-title="tomorrowDraft"
            :tags="tags"
            :quick-placeholder="t('tomorrow.quickAdd')"
            :empty-title="t('tomorrow.emptyTitle')"
            :empty-body="t('tomorrow.emptyBody')"
            :all-done-text="t('tomorrow.allDone')"
            future
            :selected-ids="selectedTaskIds"
            :add-quick-task="quickAddTomorrow"
            @update:quick-title="tomorrowDraft = $event"
            @add-full="openNewTask(tomorrowDate, $event, 'tomorrow')"
            @toggle="toggleTask"
            @edit="openEditTask"
            @delete="removeTask"
            @select="toggleTaskSelection"
            @reorder="reorderVisibleTasks"
          />

          <div v-else-if="view === 'tomorrow'" class="empty-state full-state">
            <span class="empty-icon"><Icons name="warning" :size="17" /></span>
            <span class="empty-title">{{ tomorrowError ?? t("error.load") }}</span>
            <button type="button" class="btn" @click="refreshVisible">
              {{ t("common.retry") }}
            </button>
          </div>

          <CalendarView
            v-else-if="view === 'calendar' && monthView"
            :month="monthView"
            :selected="selectedDate"
            :today="today"
            :day="activeDay"
            :loading="monthLoading"
            :busy="busy"
            :tags="tags"
            :selected-ids="selectedTaskIds"
            @previous="changeMonth(-1)"
            @next="changeMonth(1)"
            @jump-today="jumpToToday"
            @select="selectDate"
            @add-for="openNewTask($event)"
            @toggle="toggleTask"
            @edit="openEditTask"
            @delete="removeTask"
            @select-task="toggleTaskSelection"
          />

          <div v-else-if="view === 'calendar'" class="empty-state full-state">
            <span v-if="monthLoading" class="empty-body">{{ t("common.loading") }}</span>
            <template v-else>
              <span class="empty-icon"><Icons name="warning" :size="17" /></span>
              <span class="empty-title">{{ calendarError ?? t("error.load") }}</span>
              <button type="button" class="btn" @click="ensureCalendar">
                {{ t("common.retry") }}
              </button>
            </template>
          </div>

          <AllTasksView
            v-else-if="view === 'all' && !(allError && allTasks.length === 0)"
            :tasks="allTasks"
            :tags="tags"
            :loading="allLoading"
            :busy="busy"
            :selected-ids="selectedTaskIds"
            @add="openNewTask()"
            @edit="openEditTask"
            @delete="removeTask"
            @select="toggleTaskSelection"
          />

          <div v-else-if="view === 'all'" class="empty-state full-state">
            <span class="empty-icon"><Icons name="warning" :size="17" /></span>
            <span class="empty-title">{{ allError ?? t("error.load") }}</span>
            <button type="button" class="btn" @click="loadAllTasks()">
              {{ t("common.retry") }}
            </button>
          </div>

          <div v-else class="empty-state full-state">
            <span class="empty-body">{{ t("common.loading") }}</span>
          </div>
        </template>
      </main>

      <SelectionBar
        v-if="selectedCount > 0"
        :count="selectedCount"
        :can-complete="selectionCanComplete"
        :all-completed="selectionAllCompleted"
        :busy="busy"
        @complete="completeSelectedTasks"
        @delete="deleteSelectedTasks"
        @clear="clearSelection"
      />
    </template>

    <TaskEditorModal
      v-if="editorOpen"
      :task="editorTask"
      :initial-title="editorInitialTitle"
      :initial-date="editorDate"
      :logical-date="today"
      :tags="tags"
      :busy="busy"
      :error="editorError"
      @close="closeEditor"
      @save="saveEditor"
      @delete="removeTask"
    />

    <UndoToastStack
      v-if="!compact"
      :skip-toasts="skipToasts"
      :pending-deletes="pendingDeletes"
      :raised="selectedCount > 0"
      @undo-skip="undoSkip"
      @undo-delete="undoDelete"
    />

    <AppContextMenu
      v-if="contextMenu"
      :menu="contextMenu"
      :busy="busy"
      :can-move-to-tomorrow="contextCanMoveToTomorrow"
      :can-move-to-today="contextCanMoveToToday"
      :can-skip-today="contextCanSkipToday"
      :can-toggle-priority="contextCanTogglePriority"
      @close="closeContextMenu"
      @edit="editContextTask"
      @move-today="moveContextTask('today')"
      @move-tomorrow="moveContextTask('tomorrow')"
      @skip="skipContextTask"
      @toggle-priority="toggleContextPriority"
      @delete="deleteContextTask"
    />
  </div>
</template>

<style scoped>
.app-shell {
  display: flex;
  flex-direction: column;
  height: 100vh;
  overflow: hidden;
  background: var(--bg-app);
  border: 1px solid var(--window-border);
  border-radius: 8px;
}

.app-shell.is-standard {
  border: 0;
  border-radius: 0;
}

.app-shell.is-compact {
  border: 0;
  border-radius: 0;
  background: transparent;
}

.content {
  position: relative;
  flex: 1 1 auto;
  min-height: 0;
}

.content.has-selection {
  padding-bottom: 38px;
}

.full-state {
  height: 100%;
}

.error-banner {
  margin-bottom: 0;
}

.error-text {
  flex: 1 1 auto;
  overflow-wrap: anywhere;
}

.dismiss {
  margin-top: -2px;
}

.banner-retry {
  min-height: 22px;
  padding: 0 6px;
  font-size: 10.5px;
  flex: 0 0 auto;
}
</style>
