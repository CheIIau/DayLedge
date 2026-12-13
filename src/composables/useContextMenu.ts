import { computed, ref, type Ref } from "vue";
import type { DayView, Task } from "../types/domain";
import type { ContextMenuState, MainView } from "../types/ui";

interface ContextMenuOptions {
  view: Ref<MainView>;
  today: Ref<string>;
  tomorrowDate: Ref<string>;
  selectedDate: Ref<string>;
  todayView: Ref<DayView | null>;
  tomorrowView: Ref<DayView | null>;
  activeDay: Ref<DayView | null>;
  findTaskById: (id: string) => Task | null;
}

/** Positioned task context menu plus its row/focus handling. */
export function useContextMenu(options: ContextMenuOptions) {
  const contextMenu = ref<ContextMenuState | null>(null);
  let trigger: HTMLElement | null = null;
  const contextTask = computed(() => contextMenu.value?.task ?? null);
  const contextCanMoveToTomorrow = computed(() => {
    const task = contextTask.value;
    return (
      options.view.value === "today" &&
      task?.recurrence.type === "once" &&
      Boolean(options.tomorrowDate.value) &&
      task.recurrence.date !== options.tomorrowDate.value
    );
  });
  const contextCanMoveToToday = computed(() => {
    const task = contextTask.value;
    return (
      options.view.value === "tomorrow" &&
      task?.recurrence.type === "once" &&
      Boolean(options.today.value) &&
      task.recurrence.date !== options.today.value
    );
  });
  const contextCompleted = computed(() => {
    const task = contextTask.value;
    if (!task) return false;
    if (options.view.value === "today") {
      return (
        options.todayView.value?.tasks.find((item) => item.task.id === task.id)
          ?.completed ?? false
      );
    }
    if (options.view.value === "tomorrow") {
      return (
        options.tomorrowView.value?.tasks.find(
          (item) => item.task.id === task.id,
        )?.completed ?? false
      );
    }
    if (options.view.value === "calendar") {
      if (options.activeDay.value?.date !== options.selectedDate.value) {
        return false;
      }
      return (
        options.activeDay.value?.tasks.find(
          (item) => item.task.id === task.id,
        )?.completed ?? false
      );
    }
    return false;
  });
  const contextCanSkipToday = computed(
    () =>
      options.view.value === "today" &&
      contextTask.value?.recurrence.type !== "once" &&
      Boolean(contextTask.value) &&
      !contextCompleted.value,
  );
  const contextCanTogglePriority = computed(
    () => Boolean(contextTask.value) && !contextCompleted.value,
  );

  function openForTask(
    taskId: string,
    x: number,
    y: number,
    triggerEl?: HTMLElement | null,
  ): void {
    const task = options.findTaskById(taskId);
    if (!task) return;
    trigger = triggerEl ?? null;
    const width = 196;
    const height = 200;
    contextMenu.value = {
      task,
      x: Math.max(8, Math.min(x, window.innerWidth - width)),
      y: Math.max(8, Math.min(y, window.innerHeight - height)),
    };
  }

  function onContextMenu(event: MouseEvent): void {
    const target = event.target as HTMLElement | null;
    if (target?.closest("input, textarea, [contenteditable='true']")) return;
    event.preventDefault();
    contextMenu.value = null;
    trigger = null;
    const row = target?.closest<HTMLElement>("[data-task-id]");
    if (row?.dataset.taskId) {
      openForTask(row.dataset.taskId, event.clientX, event.clientY, row);
    }
  }

  function openForActiveRow(event: KeyboardEvent): void {
    const active = document.activeElement as HTMLElement | null;
    const row = active?.closest<HTMLElement>("[data-task-id]");
    if (!row?.dataset.taskId) return;
    event.preventDefault();
    const rect = row.getBoundingClientRect();
    openForTask(row.dataset.taskId, rect.left + 8, rect.top + 8, active ?? row);
  }

  function close(): void {
    contextMenu.value = null;
    if (trigger?.isConnected) trigger.focus();
    trigger = null;
  }

  function dismiss(): void {
    contextMenu.value = null;
    trigger = null;
  }

  return {
    contextMenu,
    contextTask,
    contextCanMoveToTomorrow,
    contextCanMoveToToday,
    contextCanSkipToday,
    contextCanTogglePriority,
    openForTask,
    onContextMenu,
    openForActiveRow,
    close,
    dismiss,
  };
}
