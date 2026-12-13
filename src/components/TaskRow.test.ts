import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import TaskRow from "./TaskRow.vue";
import { makeTask, makeTag, makeTaskView } from "../test/fixtures";

function mountRow(overrides: Parameters<typeof makeTaskView>[0] = {}, props = {}) {
  const view = makeTaskView(overrides);
  return { view, wrapper: mount(TaskRow, { props: { view, ...props } }) };
}

describe("TaskRow", () => {
  it("renders title, reminder, recurrence and notes", () => {
    const { wrapper } = mountRow({
      task: makeTask({
        title: "Выпить таблетки",
        notes: "после завтрака",
        reminder_time: "09:00",
        recurrence: { type: "weekly", weekdays: [1, 3] },
      }),
    });

    expect(wrapper.text()).toContain("Выпить таблетки");
    expect(wrapper.text()).toContain("09:00");
    expect(wrapper.text()).toContain("Пн, Ср");
    expect(wrapper.text()).toContain("после завтрака");
  });

  it("toggles completion via an accessible checkbox", async () => {
    const { wrapper, view } = mountRow();
    const checkbox = wrapper.get('[role="checkbox"]');
    expect(checkbox.attributes("aria-checked")).toBe("false");
    await checkbox.trigger("click");
    expect(wrapper.emitted("toggle")?.[0]).toEqual([view]);
  });

  it("toggles completion when the row is clicked", async () => {
    const { wrapper, view } = mountRow();
    await wrapper.get(".task-row").trigger("click");
    expect(wrapper.emitted("toggle")?.[0]).toEqual([view]);
  });

  it("selects with Ctrl+click instead of toggling", async () => {
    const { wrapper, view } = mountRow();
    await wrapper.get(".task-row").trigger("click", { ctrlKey: true });
    expect(wrapper.emitted("select")?.[0]).toEqual([view.task.id]);
    expect(wrapper.emitted("toggle")).toBeUndefined();
  });

  it("selects with Ctrl+click on the checkbox", async () => {
    const { wrapper, view } = mountRow();
    await wrapper.get('[role="checkbox"]').trigger("click", { ctrlKey: true });
    expect(wrapper.emitted("select")?.[0]).toEqual([view.task.id]);
    expect(wrapper.emitted("toggle")).toBeUndefined();
  });

  it("does not toggle when the occurrence is locked", async () => {
    const { wrapper } = mountRow({}, { toggleable: false });
    await wrapper.get(".task-row").trigger("click");
    expect(wrapper.emitted("toggle")).toBeUndefined();
  });

  it("marks completed rows and shows the overdue pill", () => {
    const { wrapper } = mountRow({
      completed: true,
      completed_at: "2026-12-13T09:00:00Z",
      is_overdue: true,
    });
    expect(wrapper.classes()).toContain("is-done");
    expect(wrapper.text()).toContain("Просрочено");
    expect(wrapper.get('[role="checkbox"]').attributes("aria-checked")).toBe("true");
  });

  it("emits edit and delete with the task", async () => {
    const { wrapper, view } = mountRow();
    await wrapper.get('[aria-label="Изменить задачу"]').trigger("click");
    await wrapper.get('[aria-label="Удалить задачу"]').trigger("click");
    expect(wrapper.emitted("edit")?.[0]).toEqual([view.task]);
    expect(wrapper.emitted("delete")?.[0]).toEqual([view.task]);
    expect(wrapper.emitted("toggle")).toBeUndefined();
  });

  it("shows the tag and important marker", () => {
    const { wrapper } = mountRow(
      {
        task: makeTask({
          title: "Отчёт",
          priority: "important",
          tag_id: "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa",
        }),
      },
      { tag: makeTag() },
    );
    expect(wrapper.text()).toContain("Дом");
    expect(wrapper.get('[aria-label="Важная задача"]')).toBeDefined();
    expect(wrapper.classes()).toContain("has-tag");
  });

  it("shows a drag handle only for sortable rows", async () => {
    const plain = mountRow().wrapper;
    expect(plain.find(".drag-handle").exists()).toBe(false);
    expect(plain.find(".drag-spacer").exists()).toBe(true);

    const sortable = mountRow({}, { sortable: true }).wrapper;
    const handle = sortable.get(".drag-handle");
    expect(handle.attributes("draggable")).toBe("true");
    await handle.trigger("click");
    expect(sortable.emitted("toggle")).toBeUndefined();
  });

  it("disables the drag handle while busy", () => {
    const { wrapper } = mountRow({}, { sortable: true, busy: true });
    expect(wrapper.get(".drag-handle").attributes("draggable")).toBe("false");
  });

  it("disables actions while busy or when the occurrence cannot be toggled", () => {
    const busy = mountRow({}, { busy: true }).wrapper;
    expect(busy.get('[role="checkbox"]').attributes("disabled")).toBeDefined();
    expect(busy.get('[aria-label="Изменить задачу"]').attributes("disabled")).toBeDefined();

    const locked = mountRow({}, { toggleable: false }).wrapper;
    expect(locked.get('[role="checkbox"]').attributes("disabled")).toBeDefined();
  });
});
