import { computed, nextTick, ref, type Ref } from "vue";
import { createTask, updateTask } from "../api/commands";
import type { Task, TaskInput } from "../types/domain";
import { useI18n } from "../i18n";
import { errorMessage } from "../utils/errors";

interface EditorOptions {
  busy: Ref<boolean>;
  today: Ref<string>;
  error: Ref<string | null>;
  markDataChanged: () => void;
  refreshVisible: () => Promise<void>;
  clearSelection: () => void;
  clearQuickDraft: (source: "today" | "tomorrow") => void;
}

/** Owns the task editor open/close state and the create/update submit flow. */
export function useTaskEditor(options: EditorOptions) {
  const { t } = useI18n();
  const editorOpen = ref(false);
  const editorTask = ref<Task | null>(null);
  const editorDate = ref<string | undefined>(undefined);
  const editorInitialTitle = ref("");
  const editorQuickSource = ref<"today" | "tomorrow" | null>(null);
  const editorError = computed(() =>
    editorOpen.value ? options.error.value : null,
  );
  let editorTrigger: HTMLElement | null = null;

  function rememberTrigger(): void {
    editorTrigger = document.activeElement as HTMLElement | null;
  }

  function restoreTrigger(): void {
    const trigger = editorTrigger;
    editorTrigger = null;
    if (trigger?.isConnected) {
      void nextTick(() => trigger.focus());
    }
  }

  function openNewTask(
    date?: string,
    title?: string,
    source: "today" | "tomorrow" | null = null,
  ): void {
    rememberTrigger();
    editorTask.value = null;
    editorDate.value = date ?? options.today.value;
    editorInitialTitle.value = title?.trim() ?? "";
    editorQuickSource.value = source;
    editorOpen.value = true;
    options.error.value = null;
  }

  function openEditTask(task: Task): void {
    rememberTrigger();
    editorTask.value = task;
    editorDate.value = undefined;
    editorInitialTitle.value = "";
    editorQuickSource.value = null;
    editorOpen.value = true;
    options.error.value = null;
    options.clearSelection();
  }

  function closeEditor(): void {
    if (options.busy.value) return;
    editorOpen.value = false;
    editorTask.value = null;
    editorDate.value = undefined;
    editorInitialTitle.value = "";
    editorQuickSource.value = null;
    options.error.value = null;
    restoreTrigger();
  }

  async function saveEditor(input: TaskInput): Promise<void> {
    if (options.busy.value) return;
    options.busy.value = true;
    options.error.value = null;
    options.markDataChanged();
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
        if (editorQuickSource.value) {
          options.clearQuickDraft(editorQuickSource.value);
        }
      }
      editorOpen.value = false;
      editorTask.value = null;
      editorDate.value = undefined;
      editorInitialTitle.value = "";
      editorQuickSource.value = null;
      restoreTrigger();
      await options.refreshVisible();
    } catch (value) {
      options.error.value = errorMessage(value, t("error.save"));
    } finally {
      options.busy.value = false;
    }
  }

  return {
    editorOpen,
    editorTask,
    editorDate,
    editorInitialTitle,
    editorError,
    openNewTask,
    openEditTask,
    closeEditor,
    saveEditor,
  };
}
