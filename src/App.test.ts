import { beforeEach, describe, expect, it, vi } from "vitest";
import { flushPromises, mount } from "@vue/test-utils";
import { nextTick } from "vue";
import App from "./App.vue";
import type { SettingsApplied } from "./types/domain";
import { makeDayView, makeSettings, makeTag, makeTask, makeTaskView } from "./test/fixtures";

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => undefined),
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({ hide: vi.fn().mockResolvedValue(undefined) }),
}));

vi.mock("./api/commands", () => ({
  getSnapshot: vi.fn(),
  getDay: vi.fn(),
  getMonth: vi.fn(),
  getAllTasks: vi.fn(),
  getDataFolder: vi.fn(),
  createTask: vi.fn(),
  updateTask: vi.fn(),
  deleteTask: vi.fn(),
  reorderTasks: vi.fn(),
  setTaskCompleted: vi.fn(),
  setTasksCompleted: vi.fn(),
  setTaskSkipped: vi.fn(),
  createTag: vi.fn(),
  updateTag: vi.fn(),
  deleteTag: vi.fn(),
  updateSettings: vi.fn(),
  setAlwaysOnTop: vi.fn(),
  setWindowAnchor: vi.fn(),
  toggleCompact: vi.fn(),
  openDataFolder: vi.fn(),
  quitApp: vi.fn(),
}));

import * as api from "./api/commands";
import { currentLocale } from "./i18n";

const settings = makeSettings();
const day = makeDayView({
  tasks: [
    makeTaskView({
      task: makeTask({ title: "Тестовая задача", recurrence: { type: "daily" } }),
    }),
  ],
  total_count: 1,
});

const apiMock = vi.mocked(api);

beforeEach(() => {
  vi.clearAllMocks();
  apiMock.getSnapshot.mockImplementation(async () => ({
    settings: { ...settings, window_bounds: { ...settings.window_bounds } },
    tags: [],
    today: "2026-12-13",
    theme: "dark",
    backdrop_active: true,
    warnings: [],
  }));
  apiMock.getDay.mockImplementation(async (date) =>
    date === "2026-12-14" ? { ...day, date, tasks: [] } : day,
  );
  apiMock.getDataFolder.mockResolvedValue("C:\\data");
  apiMock.getMonth.mockResolvedValue({
    year: 2026,
    month: 12,
    days_with_tasks: ["2026-12-13"],
  });
  apiMock.getAllTasks.mockResolvedValue([]);
  apiMock.updateSettings.mockImplementation(async (patch) => ({
    settings: { ...settings, ...patch },
    theme: "dark",
    backdrop_active: true,
    warnings: [],
  }));
  apiMock.setTasksCompleted.mockImplementation(async () => day);
});

describe("App", () => {
  it("bootstraps settings-only snapshot and renders today", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    expect(wrapper.text()).toContain("DayLedge");
    expect(wrapper.text()).toContain("Тестовая задача");
    expect(apiMock.getSnapshot).toHaveBeenCalled();
    expect(apiMock.getDay).toHaveBeenCalledWith("2026-12-13");
    expect(apiMock.getDay).toHaveBeenCalledWith("2026-12-14");
  });

  it("sends a partial settings patch from the settings view", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    await wrapper.get('[aria-label="Настройки"]').trigger("click");
    const english = wrapper.findAll("button").find((item) => item.text() === "English");
    expect(english).toBeDefined();
    await english!.trigger("click");
    await flushPromises();

    expect(apiMock.updateSettings).toHaveBeenCalledWith({ language: "en" });
  });

  it("applies a stored custom accent to the document tokens", async () => {
    apiMock.getSnapshot.mockImplementation(async () => ({
      settings: {
        ...settings,
        accent_color: "#c42b1c",
        window_bounds: { ...settings.window_bounds },
      },
      tags: [],
      today: "2026-12-13",
      theme: "dark",
      backdrop_active: true,
      warnings: [],
    }));
    const wrapper = mount(App);
    await flushPromises();

    expect(document.documentElement.style.getPropertyValue("--accent")).toBe(
      "#c42b1c",
    );
    expect(
      document.documentElement.style.getPropertyValue("--accent-text"),
    ).toBe("#ffffff");

    wrapper.unmount();
    document.documentElement.style.removeProperty("--accent");
    document.documentElement.style.removeProperty("--accent-hover");
    document.documentElement.style.removeProperty("--accent-text");
  });

  it("quick-adds a task for the logical today", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    const input = wrapper.get(".quick-input");
    await input.setValue("Быстрая задача");
    await wrapper.get(".quick-add").trigger("submit");
    await flushPromises();

    expect(apiMock.createTask).toHaveBeenCalledWith({
      title: "Быстрая задача",
      notes: "",
      recurrence: { type: "once", date: "2026-12-13" },
      start_date: "2026-12-13",
      reminder_time: null,
      tag_id: null,
      priority: "normal",
    });
    expect((input.element as HTMLInputElement).value).toBe("");
  });

  it("carries the quick draft into the full editor and clears it after save", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    const input = wrapper.get(".quick-input");
    await input.setValue("Купить хлеб");
    await wrapper.get('[aria-label="Открыть редактор задачи"]').trigger("click");

    const title = wrapper.get("#task-title");
    expect((title.element as HTMLInputElement).value).toBe("Купить хлеб");

    await wrapper.get(".modal-form").trigger("submit");
    await flushPromises();

    expect(apiMock.createTask).toHaveBeenCalledWith({
      title: "Купить хлеб",
      notes: "",
      recurrence: { type: "once", date: "2026-12-13" },
      start_date: "2026-12-13",
      reminder_time: null,
      tag_id: null,
      priority: "normal",
    });
    expect((input.element as HTMLInputElement).value).toBe("");
  });

  it("undoes a pending delete before it is committed", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    expect(wrapper.text()).toContain("Тестовая задача");
    await wrapper.get('[aria-label="Удалить задачу"]').trigger("click");

    expect(wrapper.find(".task-row").exists()).toBe(false);
    expect(wrapper.text()).toContain("Задача удалена");
    expect(apiMock.deleteTask).not.toHaveBeenCalled();

    await wrapper.get(".undo-action").trigger("click");
    await flushPromises();

    expect(wrapper.text()).toContain("Тестовая задача");
    expect(apiMock.deleteTask).not.toHaveBeenCalled();
  });

  it("persists a dragged task order", async () => {
    const first = makeTask({
      id: "11111111-1111-4111-8111-111111111111",
      title: "Первая",
    });
    const second = makeTask({
      id: "22222222-2222-4222-8222-222222222222",
      title: "Вторая",
    });
    apiMock.getDay.mockImplementation(async (date) =>
      date === "2026-12-13"
        ? {
            ...day,
            tasks: [makeTaskView({ task: first }), makeTaskView({ task: second })],
            total_count: 2,
          }
        : { ...day, date, tasks: [] },
    );

    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    const rows = wrapper.findAll(".task-drag");
    await rows[0].get(".drag-handle").trigger("dragstart");
    await rows[1].trigger("dragover");
    await rows[1].trigger("drop");
    await flushPromises();

    expect(apiMock.reorderTasks).toHaveBeenCalledWith([second.id, first.id]);
  });

  it("moves a one-off task to tomorrow from the context menu", async () => {
    const task = makeTask({
      id: "33333333-3333-4333-8333-333333333333",
      title: "Позвонить",
      recurrence: { type: "once", date: "2026-12-13" },
      start_date: "2026-12-13",
    });
    apiMock.getDay.mockImplementation(async (date) =>
      date === "2026-12-13"
        ? { ...day, tasks: [makeTaskView({ task })], total_count: 1 }
        : { ...day, date, tasks: [] },
    );

    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    await wrapper.get(".task-row").trigger("contextmenu");
    expect(wrapper.text()).toContain("Перенести на завтра");
    const move = wrapper
      .findAll(".context-item")
      .find((item) => item.text().includes("Перенести на завтра"));
    await move!.trigger("click");
    await flushPromises();

    expect(apiMock.updateTask).toHaveBeenCalledWith(
      expect.objectContaining({
        id: task.id,
        recurrence: { type: "once", date: "2026-12-14" },
        start_date: "2026-12-14",
      }),
    );
  });

  it("keeps undo for two quick deletes", async () => {
    const first = makeTask({
      id: "11111111-1111-4111-8111-111111111111",
      title: "Первая",
    });
    const second = makeTask({
      id: "22222222-2222-4222-8222-222222222222",
      title: "Вторая",
    });
    apiMock.getDay.mockImplementation(async (date) =>
      date === "2026-12-13"
        ? {
            ...day,
            tasks: [makeTaskView({ task: first }), makeTaskView({ task: second })],
            total_count: 2,
          }
        : { ...day, date, tasks: [] },
    );

    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    await wrapper.findAll('[aria-label="Удалить задачу"]')[0].trigger("click");
    await wrapper.findAll('[aria-label="Удалить задачу"]')[0].trigger("click");
    expect(wrapper.findAll(".undo-toast")).toHaveLength(2);

    const firstToast = wrapper
      .findAll(".undo-toast")
      .find((toast) => toast.text().includes("Первая"));
    await firstToast!.get(".undo-action").trigger("click");
    await flushPromises();

    expect(wrapper.findAll(".task-title").map((item) => item.text())).toEqual([
      "Первая",
    ]);
  });

  it("ctrl-selects several tasks and completes them in one batch", async () => {
    const first = makeTask({
      id: "11111111-1111-4111-8111-111111111111",
      title: "Первая",
    });
    const second = makeTask({
      id: "22222222-2222-4222-8222-222222222222",
      title: "Вторая",
    });
    apiMock.getDay.mockImplementation(async (date) =>
      date === "2026-12-13"
        ? {
            ...day,
            tasks: [makeTaskView({ task: first }), makeTaskView({ task: second })],
            total_count: 2,
          }
        : { ...day, date, tasks: [] },
    );

    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    const rows = wrapper.findAll(".task-drag");
    await rows[0].get(".task-row").trigger("click", { ctrlKey: true });
    await rows[1].get(".task-row").trigger("click", { ctrlKey: true });
    expect(wrapper.text()).toContain("Выбрано: 2");
    expect(wrapper.findAll(".task-row.is-selected")).toHaveLength(2);

    await wrapper.get(".selection-action.primary").trigger("click");
    await flushPromises();
    expect(apiMock.setTasksCompleted).toHaveBeenCalledWith(
      [first.id, second.id],
      "2026-12-13",
      true,
    );
    expect(wrapper.find(".selection-bar").exists()).toBe(false);
  });

  it("ctrl-deletes several tasks through the undo queue", async () => {
    const first = makeTask({
      id: "11111111-1111-4111-8111-111111111111",
      title: "Первая",
    });
    const second = makeTask({
      id: "22222222-2222-4222-8222-222222222222",
      title: "Вторая",
    });
    apiMock.getDay.mockImplementation(async (date) =>
      date === "2026-12-13"
        ? {
            ...day,
            tasks: [makeTaskView({ task: first }), makeTaskView({ task: second })],
            total_count: 2,
          }
        : { ...day, date, tasks: [] },
    );

    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    const rows = wrapper.findAll(".task-drag");
    await rows[0].get(".task-row").trigger("click", { ctrlKey: true });
    await rows[1].get(".task-row").trigger("click", { ctrlKey: true });
    await wrapper.get(".selection-action.danger").trigger("click");

    expect(wrapper.findAll(".undo-toast")).toHaveLength(2);
    expect(wrapper.find(".selection-bar").exists()).toBe(false);
    expect(wrapper.find(".task-row").exists()).toBe(false);
    expect(apiMock.deleteTask).not.toHaveBeenCalled();
  });

  it("opens the task context menu and edits from it", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    await wrapper.get(".task-row").trigger("contextmenu", {
      clientX: 24,
      clientY: 24,
    });
    expect(wrapper.find(".context-menu").exists()).toBe(true);
    expect(wrapper.text()).not.toContain("Перенести на завтра");
    const edit = wrapper
      .findAll(".context-item")
      .find((item) => item.text().includes("Изменить"));
    expect(edit).toBeDefined();
    await edit!.trigger("click");
    expect(wrapper.find("#task-title").exists()).toBe(true);
  });

  it("skips a recurring task with an undo toast", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    apiMock.setTaskSkipped.mockResolvedValueOnce({
      ...day,
      tasks: [],
      total_count: 0,
      completed_count: 0,
    });
    await wrapper.get(".task-row").trigger("contextmenu");
    const skip = wrapper
      .findAll(".context-item")
      .find((item) => item.text().includes("Пропустить сегодня"));
    expect(skip).toBeDefined();
    await skip!.trigger("click");
    await flushPromises();

    expect(wrapper.find(".task-row").exists()).toBe(false);
    expect(wrapper.text()).toContain("Задача пропущена");

    apiMock.setTaskSkipped.mockResolvedValueOnce(day);
    await wrapper.get(".undo-action").trigger("click");
    await flushPromises();
    expect(wrapper.text()).toContain("Тестовая задача");
  });

  it("toggles priority from the context menu", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    await wrapper.get(".task-row").trigger("contextmenu");
    const important = wrapper
      .findAll(".context-item")
      .find((item) => item.text().includes("Сделать важной"));
    expect(important).toBeDefined();
    await important!.trigger("click");
    await flushPromises();

    expect(apiMock.updateTask).toHaveBeenCalledWith(
      expect.objectContaining({ priority: "important" }),
    );
  });

  it("opens tomorrow in its own tab and quick-adds for tomorrow", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    const tomorrow = wrapper
      .findAll('[role="tab"]')
      .find((tab) => tab.text() === "Завтра");
    expect(tomorrow).toBeDefined();
    await tomorrow!.trigger("click");

    expect(wrapper.text()).toContain("14 декабря, Пн");
    expect(wrapper.text()).toContain("На завтра пусто");

    const input = wrapper.get(".quick-input");
    await input.setValue("Завтрашняя задача");
    await wrapper.get(".quick-add").trigger("submit");
    await flushPromises();

    expect(apiMock.createTask).toHaveBeenCalledWith({
      title: "Завтрашняя задача",
      notes: "",
      recurrence: { type: "once", date: "2026-12-14" },
      start_date: "2026-12-14",
      reminder_time: null,
      tag_id: null,
      priority: "normal",
    });
  });

  it("moves the window from the settings position presets", async () => {
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    await wrapper.get('[aria-label="Настройки"]').trigger("click");
    await wrapper
      .findAll('[role="tab"]')
      .find((tab) => tab.text() === "Окно")!
      .trigger("click");
    await wrapper.get('[aria-label="Слева сверху"]').trigger("click");
    await flushPromises();

    expect(apiMock.setWindowAnchor).toHaveBeenCalledWith("top_left");
  });

  it("creates a tag from settings", async () => {    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    await wrapper.get('[aria-label="Настройки"]').trigger("click");
    await wrapper.findAll('[role="tab"]').find((tab) => tab.text() === "Теги")!.trigger("click");
    await wrapper.get(".tag-add .tag-name").setValue("Семья");
    const add = wrapper
      .findAll("button")
      .find((button) => button.text() === "Добавить");
    expect(add).toBeDefined();
    await add!.trigger("click");
    await flushPromises();

    expect(apiMock.createTag).toHaveBeenCalledWith("Семья", "tag", "gray");
  });

  it("saves a tag and priority from the task editor", async () => {
    const tag = makeTag();
    apiMock.getSnapshot.mockImplementation(async () => ({
      settings: { ...settings, window_bounds: { ...settings.window_bounds } },
      tags: [tag],
      today: "2026-12-13",
      theme: "dark",
      backdrop_active: true,
      warnings: [],
    }));

    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    await wrapper.get(".add-full").trigger("click");
    await wrapper.get("#task-title").setValue("Отчёт");
    await wrapper
      .findAll(".tag-option")
      .find((item) => item.text() === "Дом")!
      .trigger("click");
    await wrapper
      .findAll("button")
      .find((item) => item.text() === "Важная")!
      .trigger("click");
    await wrapper.get(".modal-form").trigger("submit");
    await flushPromises();

    expect(apiMock.createTask).toHaveBeenCalledWith(
      expect.objectContaining({
        title: "Отчёт",
        tag_id: tag.id,
        priority: "important",
      }),
    );
  });

  it("keeps later optimistic patches while an earlier patch is in flight", async () => {
    const resolvers: Array<(value: SettingsApplied) => void> = [];
    apiMock.updateSettings.mockImplementation(
      () => new Promise((resolve) => resolvers.push(resolve)),
    );

    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();
    await wrapper.get('[aria-label="Настройки"]').trigger("click");

    const english = wrapper.findAll("button").find((item) => item.text() === "English");
    await english!.trigger("click");
    await nextTick();
    const dark = wrapper.findAll("button").find((item) => item.text() === "Dark");
    await dark!.trigger("click");
    await nextTick();
    expect(resolvers).toHaveLength(1);

    resolvers[0]({
      settings: { ...settings, language: "en" },
      theme: "dark",
      backdrop_active: true,
      warnings: [],
    });
    await flushPromises();
    await nextTick();
    expect(resolvers).toHaveLength(2);

    expect(currentLocale()).toBe("en");
    const darkAfterFirst = wrapper
      .findAll("button")
      .find((item) => item.text() === "Dark");
    expect(darkAfterFirst?.classes()).toContain("is-active");

    resolvers[1]({
      settings: { ...settings, language: "en", theme: "dark" },
      theme: "dark",
      backdrop_active: true,
      warnings: [],
    });
    await flushPromises();
    expect(apiMock.updateSettings).toHaveBeenCalledTimes(2);
  });

  it("rolls back an optimistic settings patch when the backend rejects it", async () => {
    apiMock.updateSettings.mockRejectedValueOnce("autostart denied");
    const wrapper = mount(App);
    await flushPromises();
    await flushPromises();

    await wrapper.get('[aria-label="Настройки"]').trigger("click");
    const english = wrapper.findAll("button").find((item) => item.text() === "English");
    await english!.trigger("click");
    await flushPromises();
    await flushPromises();
    await nextTick();

    expect(currentLocale()).toBe("ru");
    expect(wrapper.text()).toContain("Настройки");
    expect(wrapper.text()).toContain("autostart denied");
  });
});
