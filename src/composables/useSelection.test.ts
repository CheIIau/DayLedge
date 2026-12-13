import { describe, expect, it } from "vitest";
import { ref } from "vue";
import { useSelection } from "./useSelection";
import type { DayView } from "../types/domain";
import type { MainView } from "../types/ui";
import { makeDayView, makeTask, makeTaskView } from "../test/fixtures";

const FIRST = "11111111-1111-4111-8111-111111111111";
const SECOND = "22222222-2222-4222-8222-222222222222";

function dayWithTasks(completed = false): DayView {
  return makeDayView({
    tasks: [
      makeTaskView({
        task: makeTask({ id: FIRST, title: "Первая" }),
        completed,
      }),
      makeTaskView({
        task: makeTask({ id: SECOND }),
        completed,
      }),
    ],
    total_count: 2,
    completed_count: completed ? 2 : 0,
  });
}

function setup(initialView: MainView = "today", completed = false) {
  const view = ref<MainView>(initialView);
  const today = ref("2026-12-13");
  const selectedDate = ref("2026-12-13");
  const todayView = ref<DayView | null>(dayWithTasks(completed));
  const tomorrowView = ref<DayView | null>(dayWithTasks(completed));
  const activeDay = ref<DayView | null>(dayWithTasks(completed));
  const selection = useSelection({
    view,
    today,
    selectedDate,
    todayView,
    tomorrowView,
    activeDay,
  });
  return { view, selectedDate, activeDay, selection };
}

describe("useSelection", () => {
  it("requires Ctrl and toggles ids", () => {
    const { selection } = setup();
    selection.toggleTaskSelection("first", false);
    expect(selection.selectedCount.value).toBe(0);

    selection.toggleTaskSelection(FIRST, true);
    selection.toggleTaskSelection(SECOND, true);
    expect(selection.selectedTaskIds.value).toEqual([FIRST, SECOND]);
    expect(selection.selectedViews.value).toHaveLength(2);

    selection.toggleTaskSelection(FIRST, true);
    expect(selection.selectedTaskIds.value).toEqual([SECOND]);

    selection.removeFromSelection(SECOND);
    expect(selection.selectedCount.value).toBe(0);
  });

  it("allows completion only for actionable days", () => {
    const { view, selectedDate, activeDay, selection } = setup();
    selection.toggleTaskSelection(FIRST, true);
    expect(selection.selectionCanComplete.value).toBe(true);

    view.value = "tomorrow";
    expect(selection.selectionCanComplete.value).toBe(false);

    view.value = "calendar";
    selectedDate.value = "2026-12-14";
    expect(selection.selectionCanComplete.value).toBe(false);
    selectedDate.value = "2026-12-12";
    activeDay.value = { ...dayWithTasks(), date: "2026-12-12" };
    expect(selection.selectionCanComplete.value).toBe(true);
  });

  it("reports when every selected task is already completed", () => {
    const incomplete = setup();
    incomplete.selection.toggleTaskSelection(FIRST, true);
    incomplete.selection.toggleTaskSelection(SECOND, true);
    expect(incomplete.selection.selectionAllCompleted.value).toBe(false);

    const completed = setup("today", true);
    completed.selection.toggleTaskSelection(FIRST, true);
    completed.selection.toggleTaskSelection(SECOND, true);
    expect(completed.selection.selectionAllCompleted.value).toBe(true);
  });
});
