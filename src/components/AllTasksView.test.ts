import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import AllTasksView from "./AllTasksView.vue";
import { makeTag, makeTask } from "../test/fixtures";

describe("AllTasksView", () => {
  it("shows the empty state and emits add", async () => {
    const wrapper = mount(AllTasksView, { props: { tasks: [] } });
    expect(wrapper.text()).toContain("Задач пока нет");
    await wrapper.get(".new-task").trigger("click");
    expect(wrapper.emitted("add")).toHaveLength(1);
  });

  it("renders templates with recurrence and actions", async () => {
    const tasks = [
      makeTask({
        title: "Тренировка",
        recurrence: { type: "weekly", weekdays: [1, 3, 5] },
        reminder_time: "07:30",
      }),
    ];
    const wrapper = mount(AllTasksView, { props: { tasks } });
    expect(wrapper.text()).toContain("Тренировка");
    expect(wrapper.text()).toContain("Пн, Ср, Пт");
    expect(wrapper.text()).toContain("07:30");

    await wrapper.get('[aria-label="Изменить задачу"]').trigger("click");
    await wrapper.get('[aria-label="Удалить задачу"]').trigger("click");
    expect(wrapper.emitted("edit")?.[0]).toEqual([tasks[0]]);
    expect(wrapper.emitted("delete")?.[0]).toEqual([tasks[0]]);
  });

  it("filters by search text and archive state", async () => {
    const tasks = [
      makeTask({ id: "11111111-1111-4111-8111-111111111111", title: "Купить хлеб" }),
      makeTask({
        id: "22222222-2222-4222-8222-222222222222",
        title: "Отчёт",
        notes: "до пятницы",
        archived: true,
      }),
    ];
    const wrapper = mount(AllTasksView, { props: { tasks } });

    const search = wrapper.get(".all-search");
    await search.setValue("пятницы");
    expect(wrapper.text()).toContain("Отчёт");
    expect(wrapper.text()).not.toContain("Купить хлеб");

    await wrapper
      .findAll(".filter-pill")
      .find((item) => item.text() === "Активные")!
      .trigger("click");
    expect(wrapper.text()).toContain("Ничего не найдено");

    await wrapper.get(".clear-filters").trigger("click");
    expect(wrapper.text()).toContain("Купить хлеб");
    expect(wrapper.text()).toContain("Отчёт");
  });

  it("filters by tag and shows the important marker", async () => {
    const tag = makeTag();
    const tasks = [
      makeTask({
        id: "11111111-1111-4111-8111-111111111111",
        title: "Домашняя",
        tag_id: tag.id,
        priority: "important",
      }),
      makeTask({
        id: "22222222-2222-4222-8222-222222222222",
        title: "Без тега",
        tag_id: null,
      }),
    ];
    const wrapper = mount(AllTasksView, { props: { tasks, tags: [tag] } });

    expect(wrapper.text()).toContain("Дом");
    expect(wrapper.get('[aria-label="Важная задача"]')).toBeDefined();

    await wrapper.get(".tag-filter").setValue(tag.id);
    expect(wrapper.text()).toContain("Домашняя");
    expect(wrapper.findAll(".template-row")).toHaveLength(1);
  });

  it("shift-clicks a template row for multi-selection", async () => {
    const wrapper = mount(AllTasksView, { props: { tasks: [makeTask()] } });
    await wrapper.get(".template-row").trigger("click", { shiftKey: true });
    expect(wrapper.emitted("select")?.[0]).toEqual([
      "11111111-1111-4111-8111-111111111111",
      true,
    ]);
  });
});
