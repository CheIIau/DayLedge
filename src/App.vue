<script setup lang="ts">
import {
  computed,
  nextTick,
  onBeforeUnmount,
  onMounted,
  ref,
  toRaw,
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
  getAllTasks,
  getDataFolder,
  getDay,
  getMonth,
  getSnapshot,
  openDataFolder,
  reorderTasks,
  setAlwaysOnTop,
  setTaskCompleted,
  setTasksCompleted,
  setTaskSkipped,
  setWindowAnchor,
  toggleCompact,
  updateSettings as updateSettingsCommand,
  updateTag,
  updateTask,
} from "./api/commands";
import type {
  AppSnapshot,
  DayView,
  MonthView,
  Priority,
  ResolvedTheme,
  Settings,
  SettingsPatch,
  TagPatch,
  Task,
  TaskInput,
  TaskView,
  WindowAnchor,
} from "./types/domain";
import type { MainView } from "./types/ui";
import { addDaysIso, parseIso, setLocale, toIso, useI18n } from "./i18n";
import { accentForeground, accentHover } from "./utils/accent";
import TitleBar from "./components/TitleBar.vue";
import NavTabs from "./components/NavTabs.vue";
import TodayView from "./components/TodayView.vue";
import CalendarView from "./components/CalendarView.vue";
import AllTasksView from "./components/AllTasksView.vue";
import SettingsView from "./components/SettingsView.vue";
import TaskEditorModal from "./components/TaskEditorModal.vue";
import CompactPill from "./components/CompactPill.vue";
import Icons from "./components/Icons.vue";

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
const calendarError = ref<string | null>(null);
const allError = ref<string | null>(null);

const calendarYear = ref(new Date().getFullYear());
const calendarMonth = ref(new Date().getMonth() + 1);
const selectedDate = ref("");
const activeDay = ref<DayView | null>(null);
const monthView = ref<MonthView | null>(null);
const monthLoading = ref(false);
const allTasks = ref<Task[]>([]);
const allLoading = ref(false);

const editorOpen = ref(false);
const editorTask = ref<Task | null>(null);
const editorDate = ref<string | undefined>(undefined);
const editorInitialTitle = ref("");
const editorQuickSource = ref<"today" | "tomorrow" | null>(null);
const quickDraft = ref("");
const tomorrowDraft = ref("");

const pendingDeletes = ref<Array<{ task: Task; timer: number }>>([]);
const hiddenTaskIds = new Set<string>();
const skipToasts = ref<Array<{ task: Task; date: string; timer: number }>>([]);
const selectedTaskIds = ref<string[]>([]);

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

type ContextMenuState = { task: Task; x: number; y: number };
const contextMenu = ref<ContextMenuState | null>(null);
const contextMenuEl = ref<HTMLElement | null>(null);
let contextMenuTrigger: HTMLElement | null = null;
const contextTask = computed(() => contextMenu.value?.task ?? null);
const contextCanMoveToTomorrow = computed(() => {
  const task = contextTask.value;
  return (
    view.value === "today" &&
    task?.recurrence.type === "once" &&
    Boolean(tomorrowDate.value) &&
    task.recurrence.date !== tomorrowDate.value
  );
});
const contextCanMoveToToday = computed(() => {
  const task = contextTask.value;
  return (
    view.value === "tomorrow" &&
    task?.recurrence.type === "once" &&
    Boolean(today.value) &&
    task.recurrence.date !== today.value
  );
});
const contextCompleted = computed(() => {
  const task = contextTask.value;
  if (!task) return false;
  if (view.value === "today") {
    return (
      todayView.value?.tasks.find((item) => item.task.id === task.id)?.completed ??
      false
    );
  }
  if (view.value === "tomorrow") {
    return (
      tomorrowView.value?.tasks.find((item) => item.task.id === task.id)
        ?.completed ?? false
    );
  }
  if (view.value === "calendar") {
    if (activeDay.value?.date !== selectedDate.value) return false;
    return (
      activeDay.value?.tasks.find((item) => item.task.id === task.id)?.completed ??
      false
    );
  }
  return false;
});
const contextCanSkipToday = computed(
  () =>
    view.value === "today" &&
    contextTask.value?.recurrence.type !== "once" &&
    Boolean(contextTask.value) &&
    !contextCompleted.value,
);
const contextCanTogglePriority = computed(
  () => Boolean(contextTask.value) && !contextCompleted.value,
);
const editorError = computed(() => (editorOpen.value ? error.value : null));
const selectedIdSet = computed(() => new Set(selectedTaskIds.value));
const selectedCount = computed(() => selectedTaskIds.value.length);
const selectionDay = computed<DayView | null>(() => {
  if (view.value === "today") return todayView.value;
  if (view.value === "tomorrow") return tomorrowView.value;
  if (
    view.value === "calendar" &&
    activeDay.value &&
    activeDay.value.date === selectedDate.value
  ) {
    return activeDay.value;
  }
  return null;
});
const selectedViews = computed(() =>
  (selectionDay.value?.tasks ?? []).filter((item) =>
    selectedIdSet.value.has(item.task.id),
  ),
);
const selectionCanComplete = computed(
  () =>
    selectedViews.value.length > 0 &&
    (view.value === "today" ||
      (view.value === "calendar" && selectedDate.value <= today.value)),
);
const selectionAllCompleted = computed(
  () =>
    selectedViews.value.length > 0 &&
    selectedViews.value.every((item) => item.completed),
);
const activeViewError = computed(() => {
  if (view.value === "tomorrow") return tomorrowError.value;
  if (view.value === "calendar") return calendarError.value;
  if (view.value === "all") return allError.value;
  return todayError.value;
});
const bannerError = computed(
  () => error.value ?? refreshError.value ?? activeViewError.value,
);

let unlisteners: UnlistenFn[] = [];
let refreshRunning = false;
let refreshPending = false;
let dataEpoch = 0;
let calendarSeq = 0;
let allSeq = 0;
let themeGeneration = 0;
const pendingPatches = ref<SettingsPatch[]>([]);
const settingsBusy = computed(() => pendingPatches.value.length > 0);
const pinBusy = ref(false);
const collapseBusy = ref(false);
let settingsQueue: Promise<void> = Promise.resolve();

function errorMessage(value: unknown, fallback: string): string {
  if (typeof value === "string" && value.trim()) return value;
  if (value instanceof Error && value.message) return value.message;
  return fallback;
}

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
  options: { forceSettings?: boolean; themeGeneration?: number } = {},
): void {
  const keepOptimistic = settingsBusy.value && !options.forceSettings && snapshot.value;
  if (keepOptimistic && snapshot.value) {
    snapshot.value = { ...snap, settings: snapshot.value.settings };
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
  if (!settingsBusy.value || options.forceSettings) {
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
    contextMenu.value = null;
    contextMenuTrigger = null;
    clearSelection();
    error.value = null;
    refreshError.value = null;
  }
});

watch(view, (next) => {
  contextMenu.value = null;
  contextMenuTrigger = null;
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
    selectedDate.value = snap.today;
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
  try {
    const snap = await getSnapshot();
    if (epoch !== dataEpoch) {
      refreshPending = true;
      return;
    }
    applySnapshot(snap, { themeGeneration: themeGen });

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

async function loadCalendar(showLoading = true): Promise<void> {
  if (!today.value) {
    calendarError.value = t("error.load");
    return;
  }
  if (!selectedDate.value) selectedDate.value = today.value;
  const token = ++calendarSeq;
  if (showLoading) monthLoading.value = true;
  try {
    const [month, selected] = await Promise.all([
      getMonth(calendarYear.value, calendarMonth.value),
      getDay(selectedDate.value),
    ]);
    if (token !== calendarSeq) return;
    monthView.value = month;
    activeDay.value = filterHiddenDay(selected);
    calendarError.value = null;
  } catch (value) {
    if (token === calendarSeq) {
      calendarError.value = errorMessage(value, t("error.load"));
    }
  } finally {
    if (token === calendarSeq) monthLoading.value = false;
  }
}

async function ensureCalendar(): Promise<void> {
  if (!today.value) {
    calendarError.value = t("error.load");
    return;
  }
  const base = selectedDate.value || today.value;
  const date = parseIso(base);
  calendarYear.value = date.getFullYear();
  calendarMonth.value = date.getMonth() + 1;
  selectedDate.value = base;
  await loadCalendar();
}

async function loadAllTasks(showLoading = true): Promise<void> {
  const token = ++allSeq;
  if (showLoading) allLoading.value = true;
  try {
    const tasks = await getAllTasks();
    if (token !== allSeq) return;
    allTasks.value = hiddenTaskIds.size
      ? tasks.filter((task) => !hiddenTaskIds.has(task.id))
      : tasks;
    allError.value = null;
  } catch (value) {
    if (token === allSeq) {
      allError.value = errorMessage(value, t("error.load"));
    }
  } finally {
    if (token === allSeq) allLoading.value = false;
  }
}

function changeMonth(delta: number): void {
  if (!today.value) return;
  clearSelection();
  const next = new Date(calendarYear.value, calendarMonth.value - 1 + delta, 1);
  calendarYear.value = next.getFullYear();
  calendarMonth.value = next.getMonth() + 1;
  const prefix = `${calendarYear.value}-${String(calendarMonth.value).padStart(2, "0")}`;
  selectedDate.value = today.value.startsWith(prefix) ? today.value : toIso(next);
  void loadCalendar();
}

function jumpToToday(): void {
  if (!today.value) return;
  clearSelection();
  const date = parseIso(today.value);
  calendarYear.value = date.getFullYear();
  calendarMonth.value = date.getMonth() + 1;
  selectedDate.value = today.value;
  void loadCalendar();
}

function selectDate(iso: string): void {
  if (!iso) return;
  clearSelection();
  selectedDate.value = iso;
  const date = parseIso(iso);
  if (
    date.getFullYear() !== calendarYear.value ||
    date.getMonth() + 1 !== calendarMonth.value
  ) {
    calendarYear.value = date.getFullYear();
    calendarMonth.value = date.getMonth() + 1;
  }
  void loadCalendar(true);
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

function clearSelection(): void {
  if (selectedTaskIds.value.length > 0) selectedTaskIds.value = [];
}

function toggleTaskSelection(id: string, shiftKey: boolean): void {
  if (!shiftKey) return;
  const next = new Set(selectedTaskIds.value);
  if (next.has(id)) next.delete(id);
  else next.add(id);
  selectedTaskIds.value = [...next];
}

async function completeSelectedTasks(): Promise<void> {
  if (busy.value || !selectionCanComplete.value) return;
  const date =
    view.value === "calendar" ? selectedDate.value : today.value;
  if (!date || date > today.value) return;
  const ids = selectedViews.value
    .filter(
      (item) =>
        date === today.value || item.task.recurrence.type !== "once",
    )
    .map((item) => item.task.id);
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
  selectedTaskIds.value = selectedTaskIds.value.filter((id) => id !== task.id);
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

function openNewTask(
  date?: string,
  title?: string,
  source: "today" | "tomorrow" | null = null,
): void {
  editorTask.value = null;
  editorDate.value = date ?? today.value;
  editorInitialTitle.value = title?.trim() ?? "";
  editorQuickSource.value = source;
  editorOpen.value = true;
  error.value = null;
}

function openEditTask(task: Task): void {
  editorTask.value = task;
  editorDate.value = undefined;
  editorInitialTitle.value = "";
  editorQuickSource.value = null;
  editorOpen.value = true;
  error.value = null;
  clearSelection();
}

function findTaskById(id: string): Task | null {
  const fromDay =
    todayView.value?.tasks.find((item) => item.task.id === id)?.task ??
    tomorrowView.value?.tasks.find((item) => item.task.id === id)?.task ??
    activeDay.value?.tasks.find((item) => item.task.id === id)?.task;
  return fromDay ?? allTasks.value.find((task) => task.id === id) ?? null;
}

function openContextMenuForTask(
  taskId: string,
  x: number,
  y: number,
  trigger?: HTMLElement | null,
): void {
  const task = findTaskById(taskId);
  if (!task) return;
  contextMenuTrigger = trigger ?? null;
  const width = 196;
  const height = 200;
  contextMenu.value = {
    task,
    x: Math.max(8, Math.min(x, window.innerWidth - width)),
    y: Math.max(8, Math.min(y, window.innerHeight - height)),
  };
  void nextTick(() => {
    contextMenuEl.value
      ?.querySelector<HTMLButtonElement>(".context-item:not(:disabled)")
      ?.focus();
  });
}

function onContextMenu(event: MouseEvent): void {
  const target = event.target as HTMLElement | null;
  if (target?.closest("input, textarea, [contenteditable='true']")) return;
  event.preventDefault();
  contextMenu.value = null;
  const row = target?.closest<HTMLElement>("[data-task-id]");
  if (row?.dataset.taskId) {
    openContextMenuForTask(row.dataset.taskId, event.clientX, event.clientY, row);
  }
}

function closeContextMenu(): void {
  contextMenu.value = null;
  if (contextMenuTrigger?.isConnected) contextMenuTrigger.focus();
  contextMenuTrigger = null;
}

function onContextMenuKeydown(event: KeyboardEvent): void {
  const items = Array.from(
    contextMenuEl.value?.querySelectorAll<HTMLButtonElement>(
      ".context-item:not(:disabled)",
    ) ?? [],
  );
  if (items.length === 0) return;
  const current = items.indexOf(document.activeElement as HTMLButtonElement);
  if (event.key === "ArrowDown") {
    event.preventDefault();
    items[(current + 1) % items.length].focus();
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    const next =
      current < 0 ? items.length - 1 : (current - 1 + items.length) % items.length;
    items[next].focus();
  } else if (event.key === "Home") {
    event.preventDefault();
    items[0].focus();
  } else if (event.key === "End") {
    event.preventDefault();
    items[items.length - 1].focus();
  }
}

function editContextTask(): void {
  const task = contextMenu.value?.task;
  closeContextMenu();
  if (task) openEditTask(task);
}

function deleteContextTask(): void {
  const task = contextMenu.value?.task;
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
    await refreshVisible();
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
  } finally {
    busy.value = false;
  }
}

function moveContextTask(target: "today" | "tomorrow"): void {
  const task = contextMenu.value?.task;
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
  const task = contextMenu.value?.task;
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
    selectedTaskIds.value = selectedTaskIds.value.filter((id) => id !== task.id);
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
  const task = contextMenu.value?.task;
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
    } else {
      await refreshVisible();
    }
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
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

function closeEditor(): void {
  if (busy.value) return;
  editorOpen.value = false;
  editorInitialTitle.value = "";
  editorQuickSource.value = null;
  error.value = null;
}

async function saveEditor(input: TaskInput): Promise<void> {
  if (busy.value) return;
  busy.value = true;
  error.value = null;
  dataEpoch += 1;
  try {
    if (editorTask.value) {
      const payload: Task = {
        ...editorTask.value,
        title: input.title,
        notes: input.notes,
        recurrence: input.recurrence,
        start_date: input.start_date ?? editorTask.value.start_date,
        reminder_time: input.reminder_time,
        tag_id: input.tag_id,
        priority: input.priority,
      };
      await updateTask(payload);
    } else {
      await createTask(input);
      if (editorQuickSource.value === "today") quickDraft.value = "";
      else if (editorQuickSource.value === "tomorrow") tomorrowDraft.value = "";
    }
    editorOpen.value = false;
    editorInitialTitle.value = "";
    editorQuickSource.value = null;
    await refreshVisible();
  } catch (value) {
    error.value = errorMessage(value, t("error.save"));
  } finally {
    busy.value = false;
  }
}

function mergePatches(base: Settings, patches: SettingsPatch[]): Settings {
  let merged = { ...base };
  for (const patch of patches) {
    merged = { ...merged, ...patch };
  }
  return merged;
}

function refreshOptimisticSettings(): void {
  if (!confirmedSettings.value) return;
  const merged = mergePatches(confirmedSettings.value, pendingPatches.value);
  if (snapshot.value) snapshot.value.settings = merged;
  setLocale(merged.language);
}

function removePendingPatch(patch: SettingsPatch): void {
  const raw = toRaw(patch);
  pendingPatches.value = pendingPatches.value.filter(
    (item) => toRaw(item) !== raw,
  );
}

async function reloadAfterFailedSettingsPatch(): Promise<void> {
  try {
    const snap = await getSnapshot();
    applySnapshot(snap, { forceSettings: true });
    refreshOptimisticSettings();
    todayView.value = filterHiddenDay(await getDay(snap.today));
    tomorrowView.value = filterHiddenDay(await getDay(addDaysIso(snap.today, 1)));
    if (view.value === "calendar") await loadCalendar();
    else if (view.value === "all") await loadAllTasks(false);
  } catch (value) {
    refreshError.value = errorMessage(value, t("error.load"));
    if (confirmedSettings.value && snapshot.value) {
      snapshot.value.settings = mergePatches(
        confirmedSettings.value,
        pendingPatches.value,
      );
      setLocale(snapshot.value.settings.language);
    }
  }
}

function queueSettingsPatch(patch: SettingsPatch): void {
  pendingPatches.value.push(patch);
  dataEpoch += 1;
  refreshOptimisticSettings();

  settingsQueue = settingsQueue
    .then(async () => {
      const previousDayStart = confirmedSettings.value?.day_start_hour;
      const previousToday = today.value;
      try {
        const result = await updateSettingsCommand(patch);
        confirmedSettings.value = result.settings;
        removePendingPatch(patch);
        refreshOptimisticSettings();
        theme.value = result.theme;
        backdropActive.value = result.backdrop_active;
        if (result.warnings.length > 0) {
          warnings.value = [...new Set([...warnings.value, ...result.warnings])];
        }
        if (result.settings.day_start_hour !== previousDayStart) {
          try {
            const snap = await getSnapshot();
            applySnapshot(snap, { forceSettings: true });
            refreshOptimisticSettings();
            if (selectedDate.value === previousToday) {
              selectedDate.value = snap.today;
              const date = parseIso(snap.today);
              calendarYear.value = date.getFullYear();
              calendarMonth.value = date.getMonth() + 1;
            }
            todayView.value = filterHiddenDay(await getDay(snap.today));
            tomorrowView.value = filterHiddenDay(await getDay(addDaysIso(snap.today, 1)));
            if (view.value === "calendar") await loadCalendar();
            else if (view.value === "all") await loadAllTasks(false);
          } catch (value) {
            refreshError.value = errorMessage(value, t("error.load"));
          }
        }
      } catch (value) {
        error.value = errorMessage(value, t("error.save"));
        removePendingPatch(patch);
        await reloadAfterFailedSettingsPatch();
      }
    })
    .catch(() => {
      /* keep the settings queue alive */
    })
    .finally(() => {
      removePendingPatch(patch);
    });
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
  contextMenu.value = null;
  contextMenuTrigger = null;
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

async function togglePin(): Promise<void> {
  if (pinBusy.value) return;
  pinBusy.value = true;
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
  } catch (value) {
    error.value = errorMessage(value, t("error.generic"));
  } finally {
    pinBusy.value = false;
  }
}

async function toggleCollapsed(): Promise<void> {
  if (collapseBusy.value) return;
  collapseBusy.value = true;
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
    const active = document.activeElement as HTMLElement | null;
    const row = active?.closest<HTMLElement>("[data-task-id]");
    if (row?.dataset.taskId) {
      event.preventDefault();
      const rect = row.getBoundingClientRect();
      openContextMenuForTask(
        row.dataset.taskId,
        rect.left + 8,
        rect.top + 8,
        active ?? row,
      );
    }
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
          selectedDate.value = event.payload;
          const date = parseIso(event.payload);
          calendarYear.value = date.getFullYear();
          calendarMonth.value = date.getMonth() + 1;
        }
        void refreshVisible();
      }),
    );
    unlisteners = cleanups;
  } catch (value) {
    for (const unlisten of cleanups) unlisten();
    error.value = errorMessage(value, t("error.load"));
  }
}

onMounted(async () => {
  window.addEventListener("keydown", onKeydown);
  await bootstrap();
  await subscribe();
});

onBeforeUnmount(() => {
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
    @contextmenu="onContextMenu"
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

      <div
        v-if="selectedCount > 0"
        class="selection-bar"
        role="toolbar"
        :aria-label="t('selection.count', { count: selectedCount })"
      >
        <span class="selection-count">{{
          t("selection.count", { count: selectedCount })
        }}</span>
        <button
          v-if="selectionCanComplete"
          type="button"
          class="selection-action primary"
          :disabled="busy"
          @click="completeSelectedTasks"
        >
          {{ selectionAllCompleted ? t("selection.markUndone") : t("selection.markDone") }}
        </button>
        <button
          type="button"
          class="selection-action danger"
          :disabled="busy"
          @click="deleteSelectedTasks"
        >
          {{ t("selection.delete") }}
        </button>
        <button
          type="button"
          class="icon-btn small"
          :aria-label="t('selection.clear')"
          :title="t('selection.clear')"
          @click="clearSelection"
        >
          <Icons name="close" :size="11" />
        </button>
      </div>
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

    <div v-if="skipToasts.length > 0 || pendingDeletes.length > 0" class="toast-stack">
      <div
        v-for="entry in skipToasts"
        :key="`skip-${entry.task.id}`"
        class="undo-toast"
        role="status"
        aria-live="polite"
      >
        <span class="toast-text">{{ t("toast.skippedTask", { title: entry.task.title }) }}</span>
        <button type="button" class="undo-action" @click="undoSkip(entry.task.id)">
          {{ t("common.undo") }}
        </button>
      </div>
      <div
        v-for="entry in pendingDeletes"
        :key="`delete-${entry.task.id}`"
        class="undo-toast"
        role="status"
        aria-live="polite"
      >
        <span class="toast-text">{{ t("toast.deletedTask", { title: entry.task.title }) }}</span>
        <button type="button" class="undo-action" @click="undoDelete(entry.task.id)">
          {{ t("common.undo") }}
        </button>
      </div>
    </div>

    <div
      v-if="contextMenu"
      class="context-backdrop"
      @click="closeContextMenu"
      @contextmenu.prevent="closeContextMenu"
    ></div>
    <div
      v-if="contextMenu"
      ref="contextMenuEl"
      class="context-menu"
      role="menu"
      :style="{ left: `${contextMenu.x}px`, top: `${contextMenu.y}px` }"
      @keydown="onContextMenuKeydown"
    >
      <button
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="editContextTask"
      >
        <Icons name="edit" :size="13" />
        {{ t("task.edit") }}
      </button>
      <button
        v-if="contextCanMoveToTomorrow"
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="moveContextTask('tomorrow')"
      >
        <Icons name="chevronRight" :size="13" />
        {{ t("context.moveTomorrow") }}
      </button>
      <button
        v-if="contextCanMoveToToday"
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="moveContextTask('today')"
      >
        <Icons name="arrowLeft" :size="13" />
        {{ t("context.moveToday") }}
      </button>
      <button
        v-if="contextCanSkipToday"
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="skipContextTask"
      >
        <Icons name="skip" :size="13" />
        {{ t("context.skipToday") }}
      </button>
      <button
        v-if="contextCanTogglePriority"
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="toggleContextPriority"
      >
        <Icons name="flag" :size="13" />
        {{
          contextTask?.priority === "important"
            ? t("context.markNormal")
            : t("context.markImportant")
        }}
      </button>
      <div class="context-sep"></div>
      <button
        type="button"
        role="menuitem"
        class="context-item is-danger"
        :disabled="busy"
        @click="deleteContextTask"
      >
        <Icons name="trash" :size="13" />
        {{ t("task.delete") }}
      </button>
    </div>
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

.toast-stack {
  position: fixed;
  left: 50%;
  bottom: 14px;
  z-index: 30;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  max-width: calc(100vw - 28px);
  transform: translateX(-50%);
}

.selection-bar {
  position: fixed;
  left: 50%;
  bottom: 12px;
  z-index: 25;
  display: flex;
  align-items: center;
  gap: 5px;
  max-width: calc(100vw - 20px);
  padding: 5px 5px 5px 9px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-control);
  background: var(--bg-elevated);
  box-shadow: 0 10px 26px rgb(0 0 0 / 34%);
  transform: translateX(-50%);
}

.selection-count {
  min-width: 0;
  padding-right: 3px;
  color: var(--text-secondary);
  font-size: 11px;
  white-space: nowrap;
}

.selection-action {
  min-height: 25px;
  padding: 0 7px;
  border-radius: calc(var(--radius-control) - 1px);
  background: var(--bg-card);
  color: var(--text-primary);
  font-size: 10.5px;
  font-weight: 500;
  white-space: nowrap;
}

.selection-action:hover {
  background: var(--bg-card-hover);
}

.selection-action.primary {
  background: var(--accent);
  color: var(--accent-text);
}

.selection-action.primary:hover {
  background: var(--accent-hover);
}

.selection-action.danger {
  color: var(--danger);
}

.selection-action.danger:hover {
  background: var(--danger-bg);
}

.undo-toast {
  display: flex;
  align-items: center;
  gap: 10px;
  max-width: 100%;
  padding: 8px 10px 8px 12px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-control);
  background: var(--bg-card);
  color: var(--text-primary);
  box-shadow: 0 8px 24px rgb(0 0 0 / 28%);
  font-size: 12px;
  animation: undo-toast-in 150ms var(--ease-fluent);
}

.undo-action {
  min-height: 24px;
  padding: 0 8px;
  border-radius: var(--radius-control);
  color: var(--accent);
  font-size: 12px;
  font-weight: 600;
}

.toast-text {
  min-width: 0;
  max-width: 230px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.undo-action:hover {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
}

.context-backdrop {
  position: fixed;
  inset: 0;
  z-index: 89;
}

.context-menu {
  position: fixed;
  z-index: 90;
  display: flex;
  flex-direction: column;
  gap: 1px;
  width: 188px;
  padding: 4px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-control);
  background: var(--bg-card);
  box-shadow: 0 10px 28px rgb(0 0 0 / 32%);
  animation: context-in 120ms var(--ease-fluent);
}

.context-item {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 28px;
  padding: 0 8px;
  border-radius: calc(var(--radius-control) - 1px);
  color: var(--text-primary);
  font-size: 12px;
  text-align: left;
}

.context-item:hover {
  background: var(--bg-card-hover);
}

.context-item:focus-visible {
  outline: 1px solid var(--accent);
  outline-offset: -1px;
  background: var(--bg-card-hover);
}

.context-item:disabled {
  opacity: 0.45;
  cursor: default;
}

.context-item:disabled:hover {
  background: transparent;
}

.context-item.is-danger {
  color: var(--danger);
}

.context-sep {
  height: 1px;
  margin: 3px 4px;
  background: var(--border-subtle);
}

@keyframes context-in {
  from {
    opacity: 0;
    transform: translateY(-2px) scale(0.98);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}

@keyframes undo-toast-in {
  from {
    opacity: 0;
    transform: translateY(6px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}
</style>
