<script setup lang="ts">
import { computed, ref } from "vue";
import type { DayView, Tag, Task, TaskView } from "../types/domain";
import { formatLongDate, useI18n } from "../i18n";
import Icons from "./Icons.vue";
import TaskRow from "./TaskRow.vue";

const props = defineProps<{
  day: DayView;
  busy?: boolean;
  quickTitle: string;
  addQuickTask: (title: string) => Promise<boolean>;
  quickPlaceholder?: string;
  emptyTitle?: string;
  emptyBody?: string;
  allDoneText?: string;
  future?: boolean;
  tags?: Tag[];
  selectedIds?: string[];
}>();

const emit = defineEmits<{
  addFull: [title: string];
  "update:quickTitle": [value: string];
  toggle: [view: TaskView];
  edit: [task: Task];
  delete: [task: Task];
  select: [id: string, shiftKey: boolean];
  reorder: [ids: string[]];
}>();

const { t } = useI18n();
const quickDraft = computed({
  get: () => props.quickTitle,
  set: (value: string) => emit("update:quickTitle", value),
});

const draggingId = ref<string | null>(null);
const draggingPriority = ref<Task["priority"] | null>(null);
const dragOverId = ref<string | null>(null);
const tagsById = computed(
  () => new Map((props.tags ?? []).map((tag) => [tag.id, tag])),
);

function tagFor(id: string | null): Tag | undefined {
  return id ? tagsById.value.get(id) : undefined;
}

function isSelected(id: string): boolean {
  return props.selectedIds?.includes(id) ?? false;
}

function onRowClick(event: MouseEvent, id: string): void {
  const target = event.target as HTMLElement | null;
  if (target?.closest("button, input, textarea, select, a")) return;
  emit("select", id, event.shiftKey);
}

function canSort(item: TaskView): boolean {
  return (
    !props.future &&
    !props.busy &&
    !item.completed &&
    !item.is_overdue &&
    !item.task.reminder_time
  );
}

function onDragStart(event: DragEvent, item: TaskView): void {
  if (!canSort(item)) {
    event.preventDefault();
    return;
  }
  draggingId.value = item.task.id;
  draggingPriority.value = item.task.priority;
  event.dataTransfer?.setData("text/plain", item.task.id);
  if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
}

function onDragOver(event: DragEvent, item: TaskView): void {
  if (
    !draggingId.value ||
    !canSort(item) ||
    item.task.priority !== draggingPriority.value
  ) {
    return;
  }
  event.preventDefault();
  dragOverId.value = item.task.id;
}

function onDrop(event: DragEvent, item: TaskView): void {
  event.preventDefault();
  const source = draggingId.value;
  const priority = draggingPriority.value;
  draggingId.value = null;
  draggingPriority.value = null;
  dragOverId.value = null;
  if (
    !source ||
    source === item.task.id ||
    !priority ||
    item.task.priority !== priority ||
    !canSort(item)
  ) {
    return;
  }

  const sortable = props.day.tasks.filter(
    (entry) => canSort(entry) && entry.task.priority === priority,
  );
  const from = sortable.findIndex((entry) => entry.task.id === source);
  const to = sortable.findIndex((entry) => entry.task.id === item.task.id);
  if (from < 0 || to < 0) return;

  const next = [...sortable];
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  emit(
    "reorder",
    next.map((entry) => entry.task.id),
  );
}

function onDragEnd(): void {
  draggingId.value = null;
  draggingPriority.value = null;
  dragOverId.value = null;
}

const allDone = computed(
  () => props.day.total_count > 0 && props.day.completed_count === props.day.total_count,
);

async function submitQuickAdd(): Promise<void> {
  const title = props.quickTitle.trim();
  if (!title || props.busy) return;
  await props.addQuickTask(title);
}
</script>

<template>
  <section class="today-view">
    <div class="day-head">
      <div class="day-text">
        <h2 class="day-date">{{ formatLongDate(day.date) }}</h2>
        <p class="day-progress tabular">
          {{ t("today.progress", { done: day.completed_count, total: day.total_count }) }}
        </p>
      </div>
    </div>

    <form class="quick-add" @submit.prevent="submitQuickAdd">
      <input
        v-model="quickDraft"
        class="text-input quick-input"
        type="text"
        :placeholder="quickPlaceholder ?? t('today.quickAdd')"
        :aria-label="quickPlaceholder ?? t('today.quickAdd')"
        :disabled="busy"
        autocomplete="off"
        spellcheck="false"
      />
      <button
        type="button"
        class="icon-btn add-full"
        :aria-label="t('today.addFull')"
        :title="t('today.addFull')"
        :disabled="busy"
        @click="emit('addFull', quickTitle.trim())"
      >
        <Icons name="plus" :size="15" />
      </button>
    </form>

    <div class="task-scroll">
      <div v-if="allDone" class="done-banner">
        <span class="done-icon"><Icons name="check" :size="12" :stroke-width="2.4" /></span>
        <span>{{ allDoneText ?? t("today.allDone") }}</span>
      </div>

      <div v-if="day.tasks.length > 0" class="task-list">
        <div
          v-for="item in day.tasks"
          :key="item.task.id"
          class="task-drag"
          :title="canSort(item) ? t('today.reorder') : undefined"
          :class="{
            'is-dragging': draggingId === item.task.id,
            'is-drag-over': dragOverId === item.task.id,
          }"
          :draggable="canSort(item)"
          @click="onRowClick($event, item.task.id)"
          @dragstart="onDragStart($event, item)"
          @dragover="onDragOver($event, item)"
          @drop="onDrop($event, item)"
          @dragend="onDragEnd"
        >
          <TaskRow
            :view="item"
            :busy="busy"
            :tag="tagFor(item.task.tag_id)"
            :selected="isSelected(item.task.id)"
            :toggleable="!future"
            :toggle-label="future ? t('task.futureOnly') : undefined"
            @toggle="emit('toggle', $event)"
            @edit="emit('edit', $event)"
            @delete="emit('delete', $event)"
          />
        </div>
      </div>

      <div v-else class="empty-state">
        <span class="empty-icon"><Icons name="task" :size="17" /></span>
        <span class="empty-title">{{ emptyTitle ?? t("today.emptyTitle") }}</span>
        <span class="empty-body">{{ emptyBody ?? t("today.emptyBody") }}</span>
      </div>
    </div>
  </section>
</template>

<style scoped>
.today-view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  padding: 8px 12px 10px;
}

.day-head {
  display: flex;
  align-items: flex-end;
  justify-content: space-between;
  gap: 8px;
  padding: 0 1px 7px;
}

.day-date {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
  line-height: 1.25;
  color: var(--text-primary);
}

.day-progress {
  margin: 2px 0 0;
  font-size: 11.5px;
  color: var(--text-tertiary);
}

.quick-add {
  display: flex;
  align-items: stretch;
  gap: 5px;
  margin-bottom: 8px;
}

.quick-input {
  flex: 1 1 auto;
  min-width: 0;
  min-height: 32px;
  background: var(--bg-card);
}

.add-full {
  width: 32px;
  height: auto;
  flex: 0 0 32px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-control);
  background: var(--bg-card);
}

.add-full:hover {
  border-color: var(--border-strong);
}

.task-scroll {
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

.task-drag {
  border-radius: var(--radius-card);
}

.task-drag[draggable="true"] {
  cursor: grab;
}

.task-drag.is-dragging {
  opacity: 0.45;
}

.task-drag.is-drag-over {
  outline: 1px dashed var(--accent);
  outline-offset: 2px;
}

.done-banner {
  display: flex;
  align-items: center;
  gap: 7px;
  margin-bottom: 7px;
  padding: 6px 9px;
  border-radius: var(--radius-control);
  background: color-mix(in srgb, var(--accent) 10%, transparent);
  color: var(--text-secondary);
  font-size: 11.5px;
}

.done-icon {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 5px;
  background: var(--accent);
  color: var(--accent-text);
}
</style>
