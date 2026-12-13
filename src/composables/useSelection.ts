import { computed, ref, type Ref } from "vue";
import type { DayView } from "../types/domain";
import type { MainView } from "../types/ui";

interface SelectionOptions {
  view: Ref<MainView>;
  today: Ref<string>;
  selectedDate: Ref<string>;
  todayView: Ref<DayView | null>;
  tomorrowView: Ref<DayView | null>;
  activeDay: Ref<DayView | null>;
}

/**
 * Multi-selection for the visible day. Selection is day-scoped: changing the
 * view or calendar date clears it.
 */
export function useSelection(options: SelectionOptions) {
  const selectedTaskIds = ref<string[]>([]);
  const selectedIdSet = computed(() => new Set(selectedTaskIds.value));
  const selectedCount = computed(() => selectedTaskIds.value.length);
  const selectionDay = computed<DayView | null>(() => {
    if (options.view.value === "today") return options.todayView.value;
    if (options.view.value === "tomorrow") return options.tomorrowView.value;
    if (
      options.view.value === "calendar" &&
      options.activeDay.value &&
      options.activeDay.value.date === options.selectedDate.value
    ) {
      return options.activeDay.value;
    }
    return null;
  });
  const selectedViews = computed(() =>
    (selectionDay.value?.tasks ?? []).filter((item) =>
      selectedIdSet.value.has(item.task.id),
    ),
  );
  const actionableViews = computed(() =>
    selectedViews.value.filter(
      (item) =>
        options.view.value === "today" ||
        item.task.recurrence.type !== "once",
    ),
  );
  const selectionCanComplete = computed(
    () =>
      actionableViews.value.length > 0 &&
      (options.view.value === "today" ||
        (options.view.value === "calendar" &&
          options.selectedDate.value <= options.today.value)),
  );
  const selectionAllCompleted = computed(
    () =>
      actionableViews.value.length > 0 &&
      actionableViews.value.every((item) => item.completed),
  );

  function clearSelection(): void {
    if (selectedTaskIds.value.length > 0) selectedTaskIds.value = [];
  }

  function toggleTaskSelection(id: string, ctrlKey: boolean): void {
    if (!ctrlKey) return;
    const next = new Set(selectedTaskIds.value);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    selectedTaskIds.value = [...next];
  }

  function removeFromSelection(id: string): void {
    selectedTaskIds.value = selectedTaskIds.value.filter(
      (selected) => selected !== id,
    );
  }

  function pruneToAvailable(available: Set<string>): void {
    const next = selectedTaskIds.value.filter((id) => available.has(id));
    if (next.length !== selectedTaskIds.value.length) {
      selectedTaskIds.value = next;
    }
  }

  return {
    selectedTaskIds,
    selectedCount,
    selectedViews,
    actionableViews,
    selectionCanComplete,
    selectionAllCompleted,
    clearSelection,
    toggleTaskSelection,
    removeFromSelection,
    pruneToAvailable,
  };
}
