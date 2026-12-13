import { beforeEach, describe, expect, it, vi } from "vitest";
import { invoke } from "@tauri-apps/api/core";
import * as api from "./commands";
import { makeTag, makeTask } from "../test/fixtures";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

const invokeMock = vi.mocked(invoke);

beforeEach(() => {
  invokeMock.mockReset();
  invokeMock.mockResolvedValue(undefined);
});

describe("typed command wrappers", () => {
  it("passes dates and ids with the expected command names", async () => {
    await api.getDay("2026-12-13");
    expect(invokeMock).toHaveBeenLastCalledWith("get_day", { date: "2026-12-13" });

    await api.getMonth(2026, 12);
    expect(invokeMock).toHaveBeenLastCalledWith("get_month", { year: 2026, month: 12 });

    await api.deleteTask("task-1");
    expect(invokeMock).toHaveBeenLastCalledWith("delete_task", { id: "task-1" });

    await api.setTaskCompleted("task-1", "2026-12-13", true);
    expect(invokeMock).toHaveBeenLastCalledWith("set_task_completed", {
      id: "task-1",
      date: "2026-12-13",
      completed: true,
    });

    await api.setTaskSkipped("task-1", "2026-12-13", true);
    expect(invokeMock).toHaveBeenLastCalledWith("set_task_skipped", {
      id: "task-1",
      date: "2026-12-13",
      skipped: true,
    });

    await api.setTasksCompleted(["task-1", "task-2"], "2026-12-13", true);
    expect(invokeMock).toHaveBeenLastCalledWith("set_tasks_completed", {
      ids: ["task-1", "task-2"],
      date: "2026-12-13",
      completed: true,
    });

    await api.setWindowAnchor("top_left");
    expect(invokeMock).toHaveBeenLastCalledWith("set_window_anchor", {
      anchor: "top_left",
    });

    await api.reorderTasks(["task-2", "task-1"]);
    expect(invokeMock).toHaveBeenLastCalledWith("reorder_tasks", {
      ids: ["task-2", "task-1"],
    });
  });

  it("sends settings as a partial patch", async () => {
    await api.updateSettings({ language: "en", notifications_enabled: false });
    expect(invokeMock).toHaveBeenLastCalledWith("update_settings", {
      patch: { language: "en", notifications_enabled: false },
    });
  });

  it("wraps tag commands", async () => {
    const tag = makeTag();
    await api.createTag("Home", "home", "blue");
    expect(invokeMock).toHaveBeenLastCalledWith("create_tag", {
      name: "Home",
      icon: "home",
      color: "blue",
    });

    await api.updateTag({ id: tag.id, name: "Home" });
    expect(invokeMock).toHaveBeenLastCalledWith("update_tag", {
      patch: { id: tag.id, name: "Home" },
    });

    await api.deleteTag(tag.id);
    expect(invokeMock).toHaveBeenLastCalledWith("delete_tag", { id: tag.id });
  });

  it("wraps task and window commands", async () => {
    const task = makeTask();
    await api.createTask({
      title: "New",
      notes: "",
      recurrence: { type: "once", date: "2026-12-13" },
      start_date: "2026-12-13",
      reminder_time: null,
      tag_id: null,
      priority: "normal",
    });
    expect(invokeMock).toHaveBeenLastCalledWith("create_task", {
      input: {
        title: "New",
        notes: "",
        recurrence: { type: "once", date: "2026-12-13" },
        start_date: "2026-12-13",
        reminder_time: null,
        tag_id: null,
        priority: "normal",
      },
    });

    await api.updateTask(task);
    expect(invokeMock).toHaveBeenLastCalledWith("update_task", { task });

    await api.setAlwaysOnTop(false);
    expect(invokeMock).toHaveBeenLastCalledWith("set_always_on_top", { enabled: false });

    await api.toggleCompact();
    expect(invokeMock).toHaveBeenLastCalledWith("toggle_compact");
  });
});
