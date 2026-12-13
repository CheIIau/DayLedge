import { beforeEach, describe, expect, it, vi } from "vitest";
import { nextTick, ref } from "vue";
import { useTaskEditor } from "./useTaskEditor";
import type { TaskInput } from "../types/domain";
import { makeTask } from "../test/fixtures";

vi.mock("../api/commands", () => ({
  createTask: vi.fn(),
  updateTask: vi.fn(),
}));

import { createTask, updateTask } from "../api/commands";

const apiMock = vi.mocked({ createTask, updateTask });
const input: TaskInput = {
  title: "Задача",
  notes: "",
  recurrence: { type: "daily" },
  start_date: "2026-12-13",
  reminder_time: null,
  tag_id: null,
  priority: "normal",
};

function setup() {
  const busy = ref(false);
  const today = ref("2026-12-13");
  const error = ref<string | null>(null);
  const refreshVisible = vi.fn().mockResolvedValue(undefined);
  const clearSelection = vi.fn();
  const clearQuickDraft = vi.fn();
  const editor = useTaskEditor({
    busy,
    today,
    error,
    markDataChanged: vi.fn(),
    refreshVisible,
    clearSelection,
    clearQuickDraft,
  });
  return {
    editor,
    busy,
    today,
    error,
    refreshVisible,
    clearSelection,
    clearQuickDraft,
  };
}

beforeEach(() => {
  apiMock.createTask.mockReset();
  apiMock.updateTask.mockReset();
});

describe("useTaskEditor", () => {
  it("opens the editor with the requested date, title and quick source", () => {
    const { editor } = setup();
    editor.openNewTask("2026-12-14", "  Заголовок  ", "tomorrow");
    expect(editor.editorOpen.value).toBe(true);
    expect(editor.editorDate.value).toBe("2026-12-14");
    expect(editor.editorInitialTitle.value).toBe("Заголовок");
    expect(editor.editorTask.value).toBeNull();
  });

  it("creates a task, clears the matching draft and refreshes", async () => {
    const { editor, clearQuickDraft, refreshVisible } = setup();
    editor.openNewTask(undefined, undefined, "today");
    await editor.saveEditor(input);

    expect(apiMock.createTask).toHaveBeenCalledWith(input);
    expect(clearQuickDraft).toHaveBeenCalledWith("today");
    expect(editor.editorOpen.value).toBe(false);
    expect(refreshVisible).toHaveBeenCalled();
  });

  it("updates an existing task while preserving immutable fields from the snapshot", async () => {
    const { editor } = setup();
    const task = makeTask({ order: 7, archived: true });
    editor.openEditTask(task);
    await editor.saveEditor({ ...input, title: "Новая" });

    expect(apiMock.updateTask).toHaveBeenCalledWith(
      expect.objectContaining({
        id: task.id,
        title: "Новая",
        order: 7,
        archived: true,
      }),
    );
  });

  it("clears task state when the editor is closed", () => {
    const { editor } = setup();
    editor.openEditTask(makeTask());
    editor.closeEditor();
    expect(editor.editorOpen.value).toBe(false);
    expect(editor.editorTask.value).toBeNull();
    expect(editor.editorDate.value).toBeUndefined();
  });

  it("restores focus to the element that opened the editor", async () => {
    const trigger = document.createElement("button");
    document.body.append(trigger);
    trigger.focus();
    const { editor } = setup();
    editor.openNewTask();
    editor.closeEditor();
    await nextTick();
    expect(document.activeElement).toBe(trigger);
    trigger.remove();
  });

  it("surfaces a save failure and keeps the editor open", async () => {
    apiMock.createTask.mockRejectedValue("disk full");
    const { editor, error } = setup();
    editor.openNewTask();
    await editor.saveEditor(input);
    expect(error.value).toBe("disk full");
    expect(editor.editorOpen.value).toBe(true);
  });
});
