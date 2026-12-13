<script setup lang="ts">
import { computed } from "vue";
import type { DayView, MonthView, Tag, Task, TaskView } from "../types/domain";
import {
  WEEKDAY_KEYS,
  formatLongDate,
  formatMonthYear,
  formatShortDate,
  toIso,
  useI18n,
} from "../i18n";
import Icons from "./Icons.vue";
import TaskRow from "./TaskRow.vue";

const props = defineProps<{
  month: MonthView;
  selected: string;
  today: string;
  day: DayView | null;
  loading?: boolean;
  busy?: boolean;
  tags?: Tag[];
  selectedIds?: string[];
}>();

const emit = defineEmits<{
  previous: [];
  next: [];
  jumpToday: [];
  select: [date: string];
  addFor: [date: string];
  toggle: [view: TaskView];
  edit: [task: Task];
  delete: [task: Task];
  selectTask: [id: string, ctrlKey: boolean];
}>();

const { t } = useI18n();
const tagsById = computed(
  () => new Map((props.tags ?? []).map((tag) => [tag.id, tag])),
);

function tagFor(id: string | null): Tag | undefined {
  return id ? tagsById.value.get(id) : undefined;
}

function isSelected(id: string): boolean {
  return props.selectedIds?.includes(id) ?? false;
}

function toggleLabel(item: TaskView): string | undefined {
  if (props.selected > props.today) return t("task.futureOnly");
  if (item.task.recurrence.type === "once" && props.selected !== props.today) {
    return t("task.onlyToday");
  }
  return undefined;
}

function onRowClick(event: MouseEvent, id: string): void {
  const target = event.target as HTMLElement | null;
  if (target?.closest("button, input, textarea, select, a")) return;
  emit("selectTask", id, event.ctrlKey);
}

interface CalendarCell {
  iso: string;
  dayNumber: number;
  inMonth: boolean;
}

const cells = computed<CalendarCell[]>(() => {
  const { year, month } = props.month;
  const first = new Date(year, month - 1, 1);
  const offset = (first.getDay() + 6) % 7; // Monday-first
  const daysInMonth = new Date(year, month, 0).getDate();
  const totalCells = Math.ceil((offset + daysInMonth) / 7) * 7;
  const start = new Date(year, month - 1, 1 - offset);
  return Array.from({ length: totalCells }, (_, index) => {
    const date = new Date(
      start.getFullYear(),
      start.getMonth(),
      start.getDate() + index,
    );
    return {
      iso: toIso(date),
      dayNumber: date.getDate(),
      inMonth: date.getMonth() === month - 1 && date.getFullYear() === year,
    };
  });
});

const markedDays = computed(() => new Set(props.month.days_with_tasks));

const monthLabel = computed(() => formatMonthYear(props.month.year, props.month.month));
const selectedLabel = computed(() => formatLongDate(props.selected));
const addLabel = computed(() =>
  t("calendar.addFor", { date: formatShortDate(props.selected) }),
);

const selectedDay = computed(() =>
  props.day && props.day.date === props.selected ? props.day : null,
);

function cellLabel(cell: CalendarCell): string {
  return formatLongDate(cell.iso);
}

function select(cell: CalendarCell): void {
  emit("select", cell.iso);
}
</script>

<template>
  <section class="calendar-view">
    <div class="month-head">
      <button
        type="button"
        class="icon-btn"
        :aria-label="t('calendar.previousMonth')"
        @click="emit('previous')"
      >
        <Icons name="chevronLeft" :size="14" />
      </button>
      <span class="month-label tabular">{{ monthLabel }}</span>
      <button
        type="button"
        class="icon-btn"
        :aria-label="t('calendar.nextMonth')"
        @click="emit('next')"
      >
        <Icons name="chevronRight" :size="14" />
      </button>
      <button type="button" class="btn subtle today-jump" @click="emit('jumpToday')">
        {{ t("calendar.today") }}
      </button>
    </div>

    <div class="weekdays" aria-hidden="true">
      <span v-for="key in WEEKDAY_KEYS" :key="key">{{ t(key) }}</span>
    </div>

    <div class="month-grid" role="group" :aria-label="monthLabel">
      <button
        v-for="cell in cells"
        :key="cell.iso"
        type="button"
        class="day-cell"
        :class="{
          'is-outside': !cell.inMonth,
          'is-today': cell.iso === today,
          'is-selected': cell.iso === selected,
        }"
        :aria-label="cellLabel(cell)"
        :aria-pressed="cell.iso === selected"
        @click="select(cell)"
      >
        <span class="day-number tabular">{{ cell.dayNumber }}</span>
        <span
          v-if="cell.inMonth && markedDays.has(cell.iso)"
          class="day-dot"
          aria-hidden="true"
        />
      </button>
    </div>

    <div class="selected-head">
      <div class="selected-date">{{ selectedLabel }}</div>
      <button
        type="button"
        class="btn subtle add-for"
        :aria-label="addLabel"
        :title="addLabel"
        @click="emit('addFor', selected)"
      >
        <Icons name="plus" :size="13" />
        {{ t("common.add") }}
      </button>
    </div>

    <div class="selected-list">
      <div v-if="loading" class="empty-state compact-empty">
        <span class="empty-body">{{ t("common.loading") }}</span>
      </div>
      <div v-else-if="selectedDay && selectedDay.tasks.length > 0" class="task-list">
        <TaskRow
          v-for="item in selectedDay.tasks"
          :key="item.task.id"
          :view="item"
          :busy="busy"
          :tag="tagFor(item.task.tag_id)"
          :selected="isSelected(item.task.id)"
          :toggleable="(item.task.recurrence.type !== 'once' || selected === today) && selected <= today"
          :toggle-label="toggleLabel(item)"
          @click="onRowClick($event, item.task.id)"
          @toggle="emit('toggle', $event)"
          @edit="emit('edit', $event)"
          @delete="emit('delete', $event)"
        />
      </div>
      <div v-else class="empty-state compact-empty">
        <span class="empty-icon"><Icons name="calendar" :size="16" /></span>
        <span class="empty-body">{{ t("calendar.empty") }}</span>
      </div>
    </div>
  </section>
</template>

<style scoped>
.calendar-view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  padding: 4px 10px 8px;
}

.month-head {
  display: flex;
  align-items: center;
  gap: 2px;
  padding: 0 1px 2px;
}

.month-label {
  flex: 1 1 auto;
  text-align: center;
  font-size: 12.5px;
  font-weight: 600;
  color: var(--text-primary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.today-jump {
  min-height: 24px;
  padding: 0 7px;
  font-size: 10.5px;
  margin-left: 2px;
}

.weekdays {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  padding: 3px 0 2px;
  font-size: 10px;
  font-weight: 600;
  text-align: center;
  color: var(--text-tertiary);
}

.month-grid {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 1px;
}

.day-cell {
  position: relative;
  display: flex;
  align-items: center;
  justify-content: center;
  height: 29px;
  border-radius: 4px;
  color: var(--text-primary);
  font-size: 11.5px;
  transition: background-color 120ms var(--ease-fluent),
    color 120ms var(--ease-fluent);
}

.day-cell:hover {
  background: var(--bg-card-hover);
}

.day-cell.is-outside {
  color: var(--text-tertiary);
  opacity: 0.55;
}

.day-cell.is-today {
  box-shadow: inset 0 0 0 1.5px var(--accent);
}

.day-cell.is-selected {
  background: var(--accent);
  color: var(--accent-text);
  box-shadow: none;
}

.day-cell.is-selected:hover {
  background: var(--accent-hover);
}

.day-number {
  line-height: 1;
}

.day-dot {
  position: absolute;
  bottom: 3px;
  left: 50%;
  width: 4px;
  height: 4px;
  margin-left: -2px;
  border-radius: 50%;
  background: var(--accent);
}

.day-cell.is-selected .day-dot {
  background: var(--accent-text);
}

.selected-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  margin-top: 5px;
  padding: 4px 1px 3px;
  border-top: 1px solid var(--border-subtle);
}

.selected-date {
  font-size: 11.5px;
  font-weight: 600;
  color: var(--text-secondary);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.add-for {
  min-height: 24px;
  padding: 0 7px;
  font-size: 10.5px;
  flex: 0 0 auto;
}

.selected-list {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding-right: 1px;
}

.task-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.compact-empty {
  padding: 12px 10px;
}

.compact-empty .empty-icon {
  width: 28px;
  height: 28px;
}
</style>
