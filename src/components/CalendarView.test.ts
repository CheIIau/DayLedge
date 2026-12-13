import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import CalendarView from "./CalendarView.vue";
import { formatLongDate } from "../i18n";
import { makeDayView, makeTask, makeTaskView } from "../test/fixtures";

const month = {
  year: 2026,
  month: 12,
  days_with_tasks: ["2026-12-13"],
};

function mountCalendar(overrides: Record<string, unknown> = {}) {
  return mount(CalendarView, {
    props: {
      month,
      selected: "2026-12-13",
      today: "2026-12-13",
      day: makeDayView({
        tasks: [makeTaskView({ task: makeTask({ title: "Задача" }) })],
        total_count: 1,
      }),
      loading: false,
      busy: false,
      ...overrides,
    },
  });
}

describe("CalendarView", () => {
  it("renders Monday-first weekdays, dots and the selected day list", () => {
    const wrapper = mountCalendar();
    expect(wrapper.text()).toContain("Декабрь 2026");
    expect(wrapper.text()).toContain("Пн");
    expect(wrapper.text()).toContain("Вс");
    expect(wrapper.findAll(".day-dot")).toHaveLength(1);
    expect(wrapper.text()).toContain("Задача");
    expect(wrapper.get(".day-cell.is-selected").text()).toContain("13");
  });

  it("emits date selection and add-for actions", async () => {
    const wrapper = mountCalendar();
    const day14 = wrapper
      .findAll(".day-cell")
      .find((cell) => cell.text() === "14");
    expect(day14).toBeDefined();
    await day14!.trigger("click");
    expect(wrapper.emitted("select")?.[0]).toEqual(["2026-12-14"]);

    await wrapper.get('[aria-label="Добавить на 13 дек."]').trigger("click");
    expect(wrapper.emitted("addFor")?.[0]).toEqual(["2026-12-13"]);
  });

  it("disables one-off toggles on a non-today date", () => {
    const wrapper = mountCalendar({
      selected: "2026-12-14",
      day: makeDayView({
        date: "2026-12-14",
        tasks: [
          makeTaskView({
            task: makeTask({
              title: "Один раз",
              recurrence: { type: "once", date: "2026-12-14" },
            }),
          }),
        ],
        total_count: 1,
      }),
    });
    expect(wrapper.get('[role="checkbox"]').attributes("disabled")).toBeDefined();
    expect(formatLongDate("2026-12-14")).toContain("14");
  });

  it("disables future recurring toggles until their day", () => {
    const wrapper = mountCalendar({
      selected: "2026-12-14",
      day: makeDayView({
        date: "2026-12-14",
        tasks: [
          makeTaskView({
            task: makeTask({
              title: "Ежедневно",
              recurrence: { type: "daily" },
            }),
          }),
        ],
        total_count: 1,
      }),
    });
    expect(wrapper.get('[role="checkbox"]').attributes("disabled")).toBeDefined();
  });

  it("ctrl-clicks a task row for multi-selection", async () => {
    const wrapper = mountCalendar();
    await wrapper.get(".task-row").trigger("click", { ctrlKey: true });
    expect(wrapper.emitted("selectTask")?.[0]).toEqual([
      "11111111-1111-4111-8111-111111111111",
      true,
    ]);
  });

  it("toggles a task by clicking its row", async () => {
    const wrapper = mountCalendar();
    await wrapper.get(".task-row").trigger("click");
    expect(wrapper.emitted("toggle")).toHaveLength(1);
  });
});
