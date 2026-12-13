import { ref, type Ref } from "vue";
import { getDay, getMonth } from "../api/commands";
import type { DayView, MonthView } from "../types/domain";
import { parseIso, toIso, useI18n } from "../i18n";
import { errorMessage } from "../utils/errors";

interface CalendarOptions {
  today: Ref<string>;
  selectedDate: Ref<string>;
  activeDay: Ref<DayView | null>;
  filterDay: (day: DayView | null) => DayView | null;
  clearSelection: () => void;
}

/** Month grid state, selected date and the day projection shown under it. */
export function useCalendarState(options: CalendarOptions) {
  const { t } = useI18n();
  const calendarYear = ref(new Date().getFullYear());
  const calendarMonth = ref(new Date().getMonth() + 1);
  const selectedDate = options.selectedDate;
  const activeDay = options.activeDay;
  const monthView = ref<MonthView | null>(null);
  const monthLoading = ref(false);
  const calendarError = ref<string | null>(null);
  let calendarSeq = 0;

  async function loadCalendar(showLoading = true): Promise<void> {
    if (!options.today.value) {
      calendarError.value = t("error.load");
      return;
    }
    if (!selectedDate.value) selectedDate.value = options.today.value;
    const token = ++calendarSeq;
    if (showLoading) monthLoading.value = true;
    try {
      const [month, selected] = await Promise.all([
        getMonth(calendarYear.value, calendarMonth.value),
        getDay(selectedDate.value),
      ]);
      if (token !== calendarSeq) return;
      monthView.value = month;
      activeDay.value = options.filterDay(selected);
      calendarError.value = null;
    } catch (value) {
      if (token === calendarSeq) {
        calendarError.value = errorMessage(value, t("error.load"));
      }
    } finally {
      if (token === calendarSeq) monthLoading.value = false;
    }
  }

  async function ensureCalendar(): Promise<void> {
    if (!options.today.value) {
      calendarError.value = t("error.load");
      return;
    }
    const base = selectedDate.value || options.today.value;
    const date = parseIso(base);
    calendarYear.value = date.getFullYear();
    calendarMonth.value = date.getMonth() + 1;
    selectedDate.value = base;
    await loadCalendar();
  }

  function changeMonth(delta: number): void {
    if (!options.today.value) return;
    options.clearSelection();
    const next = new Date(calendarYear.value, calendarMonth.value - 1 + delta, 1);
    calendarYear.value = next.getFullYear();
    calendarMonth.value = next.getMonth() + 1;
    const prefix = `${calendarYear.value}-${String(calendarMonth.value).padStart(2, "0")}`;
    selectedDate.value = options.today.value.startsWith(prefix)
      ? options.today.value
      : toIso(next);
    void loadCalendar();
  }

  function jumpToToday(): void {
    if (!options.today.value) return;
    options.clearSelection();
    syncDate(options.today.value);
    void loadCalendar();
  }

  function selectDate(iso: string): void {
    if (!iso) return;
    clearCalendarSelection();
    selectedDate.value = iso;
    const date = parseIso(iso);
    if (
      date.getFullYear() !== calendarYear.value ||
      date.getMonth() + 1 !== calendarMonth.value
    ) {
      calendarYear.value = date.getFullYear();
      calendarMonth.value = date.getMonth() + 1;
    }
    void loadCalendar(true);
  }

  function syncDate(iso: string): void {
    options.clearSelection();
    selectedDate.value = iso;
    const date = parseIso(iso);
    calendarYear.value = date.getFullYear();
    calendarMonth.value = date.getMonth() + 1;
  }

  function clearCalendarSelection(): void {
    options.clearSelection();
  }

  return {
    calendarYear,
    calendarMonth,
    monthView,
    monthLoading,
    calendarError,
    loadCalendar,
    ensureCalendar,
    changeMonth,
    jumpToToday,
    selectDate,
    syncDate,
    clearCalendarSelection,
  };
}
