<script setup lang="ts">
import { computed } from "vue";
import type { Tag, TaskView } from "../types/domain";
import { useI18n } from "../i18n";
import { recurrenceIcon, recurrenceLabel } from "../utils/task";
import Icons from "./Icons.vue";

const props = withDefaults(
  defineProps<{
    view: TaskView;
    busy?: boolean;
    toggleable?: boolean;
    toggleLabel?: string;
    tag?: Tag;
    selected?: boolean;
    sortable?: boolean;
  }>(),
  { busy: false, toggleable: true, sortable: false },
);

const emit = defineEmits<{
  toggle: [view: TaskView];
  select: [id: string];
  edit: [task: TaskView["task"]];
  delete: [task: TaskView["task"]];
  "drag-start": [event: DragEvent];
  "drag-end": [];
}>();

const { t } = useI18n();

const badge = computed(() => recurrenceLabel(props.view.task, t));
const badgeIcon = computed(() => recurrenceIcon(props.view.task));
const reminder = computed(() => props.view.task.reminder_time);
const important = computed(() => props.view.task.priority === "important");
const tagStyle = computed(() =>
  props.tag ? { "--tag-color": `var(--tag-${props.tag.color})` } : undefined,
);
const checkboxLabel = computed(() =>
  props.toggleable
    ? t(props.view.completed ? "task.markUndone" : "task.markDone")
    : (props.toggleLabel ?? t("task.onlyToday")),
);

function selectIfCtrl(event: MouseEvent): boolean {
  if (!event.ctrlKey) return false;
  emit("select", props.view.task.id);
  return true;
}

function onCheckClick(event: MouseEvent): void {
  if (selectIfCtrl(event)) return;
  emit("toggle", props.view);
}

function onRowClick(event: MouseEvent): void {
  const target = event.target as HTMLElement | null;
  if (target?.closest("button, input, textarea, select, a, .drag-handle")) {
    return;
  }
  if (window.getSelection()?.toString()) return;
  if (selectIfCtrl(event)) return;
  if (props.busy || !props.toggleable) return;
  emit("toggle", props.view);
}

function onDragStart(event: DragEvent): void {
  if (!props.sortable || props.busy) {
    event.preventDefault();
    return;
  }
  emit("drag-start", event);
}
</script>

<template>
  <div
    class="task-row"
    :data-task-id="view.task.id"
    tabindex="-1"
    :class="{
      'is-done': view.completed,
      'has-tag': Boolean(tag),
      'is-selected': selected,
      'is-clickable': toggleable && !busy,
    }"
    :style="tagStyle"
    @click="onRowClick"
  >
    <span
      v-if="sortable"
      class="drag-handle"
      :class="{ 'is-disabled': busy }"
      :draggable="!busy"
      :title="t('today.reorder')"
      aria-hidden="true"
      @click.stop
      @dragstart.stop="onDragStart"
      @dragend.stop="emit('drag-end')"
    >
      <span class="drag-dots" aria-hidden="true">
        <span v-for="dot in 6" :key="dot" />
      </span>
    </span>
    <span v-else class="drag-spacer" aria-hidden="true" />

    <button
      type="button"
      role="checkbox"
      class="check"
      :class="{ 'is-checked': view.completed }"
      :aria-checked="view.completed"
      :aria-label="checkboxLabel"
      :disabled="busy || !toggleable"
      :title="checkboxLabel"
      @click="onCheckClick"
    >
      <span class="check-mark" aria-hidden="true">
        <Icons name="check" :size="11" :stroke-width="2.6" />
      </span>
    </button>

    <div class="task-body">
      <div class="task-title-line">
        <span
          v-if="important"
          class="priority-flag"
          role="img"
          :title="t('task.important')"
          :aria-label="t('task.important')"
        >
          <Icons name="flag" :size="11" :stroke-width="2.2" />
        </span>
        <div class="task-title">{{ view.task.title }}</div>
      </div>

      <div
        v-if="view.is_overdue || reminder || badge || tag || view.task.notes"
        class="task-meta"
      >
        <span v-if="view.is_overdue" class="badge danger">
          {{ t("task.overdue") }}
        </span>
        <span v-if="reminder" class="meta-item tabular" :title="t('task.reminderAt', { time: reminder })">
          <Icons name="clock" :size="11" />
          {{ reminder }}
        </span>
        <span v-if="badge" class="meta-item">
          <Icons :name="badgeIcon" :size="11" />
          {{ badge }}
        </span>
        <span v-if="tag" class="tag-chip" :title="tag.name">
          <Icons :name="tag.icon" :size="10" />
          {{ tag.name }}
        </span>
      </div>

      <div v-if="view.task.notes" class="task-notes">{{ view.task.notes }}</div>
    </div>

    <div class="row-actions">
      <button
        type="button"
        class="icon-btn small"
        :aria-label="t('task.edit')"
        :title="t('task.edit')"
        :disabled="busy"
        @click="emit('edit', view.task)"
      >
        <Icons name="edit" :size="13" />
      </button>
      <button
        type="button"
        class="icon-btn small is-danger"
        :aria-label="t('task.delete')"
        :title="t('task.delete')"
        :disabled="busy"
        @click="emit('delete', view.task)"
      >
        <Icons name="trash" :size="13" />
      </button>
    </div>
  </div>
</template>

<style scoped>
.task-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  min-height: 40px;
  padding: 7px 8px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-card);
  background: var(--bg-card);
  transition: background-color 150ms var(--ease-fluent),
    border-color 150ms var(--ease-fluent);
}

.task-row.is-clickable {
  cursor: pointer;
}

.task-row:hover {
  background: var(--bg-card-hover);
  border-color: var(--border-strong);
}

.task-row:focus-within {
  border-color: var(--border-strong);
}

.task-row.is-done {
  opacity: 0.74;
}

.task-row.has-tag {
  background: color-mix(in srgb, var(--tag-color) 7%, var(--bg-card));
}

.task-row.has-tag:hover {
  background: color-mix(in srgb, var(--tag-color) 11%, var(--bg-card-hover));
}

.task-row.is-selected {
  border-color: var(--accent);
  box-shadow: inset 0 0 0 1px var(--accent);
  background: color-mix(in srgb, var(--accent) 10%, var(--bg-card));
}

.check {
  flex: 0 0 auto;
  display: flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  margin-top: 1px;
  border: 1.5px solid var(--border-strong);
  border-radius: 5px;
  color: var(--accent-text);
  transition: background-color 140ms var(--ease-fluent),
    border-color 140ms var(--ease-fluent);
}

.drag-handle,
.drag-spacer {
  flex: 0 0 14px;
  width: 14px;
  height: 18px;
  margin-top: 1px;
}

.drag-handle {
  display: flex;
  align-items: center;
  justify-content: center;
  border-radius: 4px;
  color: var(--text-tertiary);
  opacity: 0.5;
  cursor: grab;
  transition: opacity 120ms var(--ease-fluent),
    color 120ms var(--ease-fluent);
}

.drag-handle:hover {
  color: var(--text-secondary);
  opacity: 1;
}

.drag-handle:active {
  cursor: grabbing;
}

.drag-handle.is-disabled {
  opacity: 0.2;
  cursor: default;
}

.drag-dots {
  display: grid;
  grid-template-columns: repeat(2, 2px);
  gap: 2px;
}

.drag-dots > span {
  width: 2px;
  height: 2px;
  border-radius: 50%;
  background: currentColor;
}

.check:hover {
  border-color: var(--accent);
}

.check.is-checked {
  background: var(--accent);
  border-color: var(--accent);
}

.check:disabled {
  opacity: 0.45;
  cursor: default;
}

.check-mark {
  display: flex;
  opacity: 0;
  transform: scale(0.7);
  transition: opacity 140ms var(--ease-fluent), transform 140ms var(--ease-fluent);
}

.check.is-checked .check-mark {
  opacity: 1;
  transform: scale(1);
}

.task-body {
  flex: 1 1 auto;
  min-width: 0;
}

.task-title {
  flex: 1 1 auto;
  min-width: 0;
  font-size: 13.5px;
  font-weight: 450;
  line-height: 1.3;
  color: var(--text-primary);
  overflow-wrap: anywhere;
}

.task-title-line {
  display: flex;
  align-items: flex-start;
  gap: 4px;
}

.priority-flag {
  display: inline-flex;
  flex: 0 0 auto;
  margin-top: 2px;
  color: var(--danger);
}

.tag-chip {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 1px 5px;
  border-radius: var(--radius-pill);
  background: color-mix(in srgb, var(--tag-color) 13%, transparent);
  color: var(--tag-color);
  font-size: 10px;
  font-weight: 500;
  white-space: nowrap;
}

.task-row.is-done .task-title {
  color: var(--text-tertiary);
  text-decoration: line-through;
}

.task-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 3px;
  font-size: 11.5px;
  color: var(--text-secondary);
}

.meta-item {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  white-space: nowrap;
}

.task-notes {
  margin-top: 2px;
  font-size: 11.5px;
  color: var(--text-tertiary);
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.row-actions {
  display: flex;
  align-items: center;
  gap: 1px;
  flex: 0 0 auto;
  margin-top: -1px;
  opacity: 0;
  pointer-events: none;
  transition: opacity 120ms var(--ease-fluent);
}

.task-row:hover .row-actions,
.task-row:focus-within .row-actions {
  opacity: 1;
  pointer-events: auto;
}
</style>
