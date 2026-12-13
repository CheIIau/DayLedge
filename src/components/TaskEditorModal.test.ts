import { describe, expect, it } from "vitest";
import { mount } from "@vue/test-utils";
import TaskEditorModal from "./TaskEditorModal.vue";
import type { TaskInput } from "../types/domain";
import { makeTag, makeTask } from "../test/fixtures";

function mountEditor(props: Record<string, unknown> = {}) {
  return mount(TaskEditorModal, {
    props: { logicalDate: "2026-12-13", ...props },
  });
}

function buttonByText(wrapper: ReturnType<typeof mountEditor>, text: string) {
  const button = wrapper.findAll("button").find((item) => item.text() === text);
  if (!button) throw new Error(`button ${text} not found`);
  return button;
}

describe("TaskEditorModal", () => {
  it("creates an undated-once task on the logical day", async () => {
    const wrapper = mountEditor();
    expect(
      (wrapper.get("#once-date").element as HTMLInputElement).value,
    ).toBe("2026-12-13");

    await wrapper.get("#task-title").setValue("  Новая задача  ");
    await wrapper.get("form").trigger("submit");

    expect(wrapper.emitted("save")?.[0]).toEqual([
      {
        title: "Новая задача",
        notes: "",
        recurrence: { type: "once", date: "2026-12-13" },
        start_date: "2026-12-13",
        reminder_time: null,
        tag_id: null,
        priority: "normal",
      },
    ]);
  });

  it("prefills the title from the quick-add draft", () => {
    const wrapper = mountEditor({ initialTitle: "Купить хлеб" });
    expect((wrapper.get("#task-title").element as HTMLInputElement).value).toBe(
      "Купить хлеб",
    );
  });

  it("saves a tag and an important priority", async () => {
    const tag = makeTag();
    const wrapper = mountEditor({ tags: [tag] });
    await wrapper.get("#task-title").setValue("Отчёт");
    await wrapper
      .findAll(".tag-option")
      .find((item) => item.text() === "Дом")!
      .trigger("click");
    await buttonByText(wrapper, "Важная").trigger("click");
    await wrapper.get("form").trigger("submit");

    const input = wrapper.emitted("save")?.[0][0] as TaskInput | undefined;
    expect(input?.tag_id).toBe(tag.id);
    expect(input?.priority).toBe("important");
  });

  it("uses logical today for the quick date buttons", async () => {
    const wrapper = mountEditor({ initialDate: "2026-12-18" });
    await buttonByText(wrapper, "Сегодня").trigger("click");
    expect((wrapper.get("#once-date").element as HTMLInputElement).value).toBe(
      "2026-12-13",
    );
    await buttonByText(wrapper, "Завтра").trigger("click");
    expect((wrapper.get("#once-date").element as HTMLInputElement).value).toBe(
      "2026-12-14",
    );
    await buttonByText(wrapper, "Без даты").trigger("click");
    expect((wrapper.get("#once-date").element as HTMLInputElement).value).toBe("");
  });

  it("starts a new recurring task on the anchor date", async () => {
    const wrapper = mountEditor({ initialDate: "2026-12-18" });
    await wrapper.get("#task-title").setValue("Полить цветы");
    await buttonByText(wrapper, "Еженедельно").trigger("click");
    await wrapper.get("form").trigger("submit");

    const input = wrapper.emitted("save")?.[0][0] as TaskInput | undefined;
    expect(input).toBeDefined();
    expect(input!.start_date).toBe("2026-12-18");
    expect(input!.recurrence.type).toBe("weekly");
    if (input!.recurrence.type === "weekly") {
      expect(input!.recurrence.weekdays).toContain(5);
    }
  });

  it("saves a custom every-N-days interval anchored to the start date", async () => {
    const wrapper = mountEditor({ initialDate: "2026-12-18" });
    await wrapper.get("#task-title").setValue("Проверка");
    await buttonByText(wrapper, "Каждые N дней").trigger("click");
    await wrapper.get("#interval-days").setValue("14");
    await wrapper.get("form").trigger("submit");

    const input = wrapper.emitted("save")?.[0][0] as TaskInput | undefined;
    expect(input!.recurrence).toEqual({ type: "every_n_days", days: 14 });
    expect(input!.start_date).toBe("2026-12-18");
  });

  it("rejects an invalid custom interval", async () => {
    const wrapper = mountEditor();
    await wrapper.get("#task-title").setValue("Проверка");
    await buttonByText(wrapper, "Каждые N дней").trigger("click");
    await wrapper.get("#interval-days").setValue("0");
    await wrapper.get("form").trigger("submit");
    expect(wrapper.text()).toContain("Введите интервал от 1 до 3650 дней.");
    expect(wrapper.emitted("save")).toBeUndefined();
  });

  it("clamps a once task start date to the chosen day", async () => {
    const wrapper = mountEditor({ initialDate: "2026-12-18" });
    await wrapper.get("#task-title").setValue("Раньше якоря");
    await buttonByText(wrapper, "Сегодня").trigger("click");
    await wrapper.get("form").trigger("submit");

    const input = wrapper.emitted("save")?.[0][0] as TaskInput | undefined;
    expect(input!.start_date).toBe("2026-12-13");
    expect(input!.recurrence).toEqual({ type: "once", date: "2026-12-13" });
  });

  it("starts an undated once task on logical today even from a future anchor", async () => {
    const wrapper = mountEditor({ initialDate: "2026-12-18" });
    await wrapper.get("#task-title").setValue("Без даты");
    await buttonByText(wrapper, "Без даты").trigger("click");
    await wrapper.get("form").trigger("submit");

    const input = wrapper.emitted("save")?.[0][0] as TaskInput | undefined;
    expect(input!.start_date).toBe("2026-12-13");
    expect(input!.recurrence).toEqual({ type: "once", date: null });
  });

  it("moves an existing once task start date back with its new date", async () => {
    const task = makeTask({
      recurrence: { type: "once", date: "2026-12-18" },
      start_date: "2026-12-18",
    });
    const wrapper = mountEditor({ task });
    await buttonByText(wrapper, "Сегодня").trigger("click");
    await wrapper.get("form").trigger("submit");

    const input = wrapper.emitted("save")?.[0][0] as TaskInput | undefined;
    expect(input!.start_date).toBe("2026-12-13");
    expect(input!.recurrence).toEqual({ type: "once", date: "2026-12-13" });
  });

  it("preserves the start date when editing the same recurrence", async () => {
    const task = makeTask({ title: "Старая", start_date: "2026-11-01" });
    const wrapper = mountEditor({ task });
    await wrapper.get("#task-title").setValue("Новая");
    await wrapper.get("form").trigger("submit");
    expect(wrapper.emitted("save")?.[0][0].start_date).toBe("2026-11-01");
  });

  it("saves a reminder and rejects an empty title", async () => {
    const wrapper = mountEditor();
    await wrapper.get('[role="switch"]').trigger("click");
    await wrapper.get("#reminder-time").setValue("08:30");
    await wrapper.get("#task-title").setValue("Задача");
    await wrapper.get("form").trigger("submit");
    expect(wrapper.emitted("save")?.[0][0].reminder_time).toBe("08:30");

    const empty = mountEditor();
    await empty.get("form").trigger("submit");
    expect(empty.text()).toContain("Введите название задачи.");
    expect(empty.emitted("save")).toBeUndefined();
  });

  it("emits delete for an existing task and close for the header button", async () => {
    const task = makeTask();
    const wrapper = mountEditor({ task });
    await buttonByText(wrapper, "Удалить").trigger("click");
    expect(wrapper.emitted("delete")?.[0]).toEqual([task]);

    await wrapper.get('[aria-label="Закрыть"]').trigger("click");
    expect(wrapper.emitted("close")).toHaveLength(1);
  });

  it("disables mutating controls while busy", () => {
    const wrapper = mountEditor({ task: makeTask(), busy: true });
    expect(wrapper.get('[aria-label="Закрыть"]').attributes("disabled")).toBeDefined();
    expect(buttonByText(wrapper, "Удалить").attributes("disabled")).toBeDefined();
    expect(buttonByText(wrapper, "Отмена").attributes("disabled")).toBeDefined();
  });
});
