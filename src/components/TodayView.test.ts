import { describe, expect, it, vi } from "vitest";
import { mount } from "@vue/test-utils";
import TodayView from "./TodayView.vue";
import { makeDayView, makeTask, makeTaskView } from "../test/fixtures";

function mountToday(quickTitle = "", addQuickTask = vi.fn()) {
  return mount(TodayView, {
    props: { day: makeDayView(), quickTitle, addQuickTask },
  });
}

describe("TodayView", () => {
  it("renders the empty state", () => {
    const wrapper = mountToday();
    expect(wrapper.text()).toContain("13 декабря, Вс");
    expect(wrapper.text()).toContain("На сегодня пусто");
  });

  it("renders tasks and the all-done banner", () => {
    const day = makeDayView({
      tasks: [
        makeTaskView({ completed: true, task: makeTask({ title: "Зарядка" }) }),
      ],
      completed_count: 1,
      total_count: 1,
    });
    const wrapper = mount(TodayView, {
      props: { day, quickTitle: "", addQuickTask: vi.fn() },
    });
    expect(wrapper.text()).toContain("Всё на сегодня сделано");
    expect(wrapper.text()).toContain("Зарядка");
  });

  it("emits quick-title updates as the user types", async () => {
    const wrapper = mountToday();
    await wrapper.get("input").setValue("Купить хлеб");
    expect(wrapper.emitted("update:quickTitle")?.[0]).toEqual(["Купить хлеб"]);
  });

  it("submits the trimmed quick-add title", async () => {
    const addQuickTask = vi.fn();
    const wrapper = mountToday("  Купить хлеб  ", addQuickTask);
    await wrapper.get("form").trigger("submit");

    expect(addQuickTask).toHaveBeenCalledWith("Купить хлеб");
  });

  it("ignores a blank quick-add title", async () => {
    const addQuickTask = vi.fn();
    const wrapper = mountToday("   ", addQuickTask);
    await wrapper.get("form").trigger("submit");

    expect(addQuickTask).not.toHaveBeenCalled();
  });

  it("passes the current draft to the full editor", async () => {
    const wrapper = mountToday("Купить хлеб");
    await wrapper.get('[aria-label="Открыть редактор задачи"]').trigger("click");
    expect(wrapper.emitted("addFull")).toEqual([["Купить хлеб"]]);
  });

  it("emits a new order when a plain task is dragged", async () => {
    const first = makeTask({
      id: "11111111-1111-4111-8111-111111111111",
      title: "Первая",
    });
    const second = makeTask({
      id: "22222222-2222-4222-8222-222222222222",
      title: "Вторая",
    });
    const day = makeDayView({
      tasks: [makeTaskView({ task: first }), makeTaskView({ task: second })],
      total_count: 2,
    });
    const wrapper = mount(TodayView, {
      props: { day, quickTitle: "", addQuickTask: vi.fn() },
    });
    const rows = wrapper.findAll(".task-drag");
    await rows[0].trigger("dragstart");
    await rows[1].trigger("dragover");
    await rows[1].trigger("drop");

    expect(wrapper.emitted("reorder")?.[0]).toEqual([[second.id, first.id]]);
  });

  it("does not reorder across priority groups", async () => {
    const important = makeTask({
      id: "11111111-1111-4111-8111-111111111111",
      title: "Важная",
      priority: "important",
    });
    const normal = makeTask({
      id: "22222222-2222-4222-8222-222222222222",
      title: "Обычная",
      priority: "normal",
    });
    const day = makeDayView({
      tasks: [makeTaskView({ task: important }), makeTaskView({ task: normal })],
      total_count: 2,
    });
    const wrapper = mount(TodayView, {
      props: { day, quickTitle: "", addQuickTask: vi.fn() },
    });
    const rows = wrapper.findAll(".task-drag");
    await rows[1].trigger("dragstart");
    await rows[0].trigger("dragover");
    await rows[0].trigger("drop");

    expect(wrapper.emitted("reorder")).toBeUndefined();
  });

  it("disables completion in a future view", () => {
    const day = makeDayView({
      tasks: [makeTaskView({ task: makeTask({ title: "Завтра" }) })],
      total_count: 1,
    });
    const wrapper = mount(TodayView, {
      props: {
        day,
        quickTitle: "",
        addQuickTask: vi.fn(),
        future: true,
        quickPlaceholder: "Добавить задачу на завтра",
      },
    });
    expect(wrapper.get('[role="checkbox"]').attributes("disabled")).toBeDefined();
    expect(wrapper.get(".task-drag").attributes("draggable")).toBe("false");
    expect(wrapper.get("input").attributes("placeholder")).toBe(
      "Добавить задачу на завтра",
    );
  });
});
