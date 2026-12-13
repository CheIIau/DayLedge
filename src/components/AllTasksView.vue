<script setup lang="ts">
import { computed, ref } from "vue";
import type { Tag, Task } from "../types/domain";
import { useI18n } from "../i18n";
import { recurrenceIcon, recurrenceLabel } from "../utils/task";
import Icons from "./Icons.vue";

const props = defineProps<{
  tasks: Task[];
  loading?: boolean;
  busy?: boolean;
  tags?: Tag[];
  selectedIds?: string[];
}>();

const emit = defineEmits<{
  add: [];
  edit: [task: Task];
  delete: [task: Task];
  select: [id: string, ctrlKey: boolean];
}>();

const { t } = useI18n();

type Filter = "all" | "active";
const search = ref("");
const filter = ref<Filter>("all");
const tagFilter = ref("all");
const filterOptions: Array<{ value: Filter; label: "all.filterAll" | "all.filterActive" }> = [
  { value: "all", label: "all.filterAll" },
  { value: "active", label: "all.filterActive" },
];
const tagsById = computed(
  () => new Map((props.tags ?? []).map((tag) => [tag.id, tag])),
);

function tagFor(id: string | null): Tag | undefined {
  return id ? tagsById.value.get(id) : undefined;
}

function tagStyle(id: string | null): Record<string, string> | undefined {
  const tag = tagFor(id);
  return tag ? { "--tag-color": `var(--tag-${tag.color})` } : undefined;
}

const filteredTasks = computed(() => {
  const query = search.value.trim().toLocaleLowerCase();
  return props.tasks.filter((task) => {
    if (filter.value === "active" && task.archived) return false;
    if (tagFilter.value === "none" && task.tag_id) return false;
    if (
      tagFilter.value !== "all" &&
      tagFilter.value !== "none" &&
      task.tag_id !== tagFilter.value
    ) {
      return false;
    }
    if (!query) return true;
    return (
      task.title.toLocaleLowerCase().includes(query) ||
      task.notes.toLocaleLowerCase().includes(query)
    );
  });
});

function clearFilters(): void {
  search.value = "";
  filter.value = "all";
  tagFilter.value = "all";
}

function isSelected(id: string): boolean {
  return props.selectedIds?.includes(id) ?? false;
}

function onRowClick(event: MouseEvent, id: string): void {
  const target = event.target as HTMLElement | null;
  if (target?.closest("button, input, textarea, select, a")) return;
  emit("select", id, event.ctrlKey);
}
</script>

<template>
  <section class="all-view">
    <div class="all-head">
      <h2 class="all-title">{{ t("all.active") }}</h2>
      <button type="button" class="btn primary new-task" @click="emit('add')">
        <Icons name="plus" :size="13" />
        {{ t("all.newTask") }}
      </button>
    </div>

    <div class="all-tools">
      <label class="search-field">
        <Icons name="search" :size="13" />
        <input
          v-model="search"
          class="text-input all-search"
          type="search"
          :placeholder="t('all.search')"
          :aria-label="t('all.search')"
          autocomplete="off"
          spellcheck="false"
        />
      </label>
      <div class="filter-pills" role="group" :aria-label="t('all.filters')">
        <button
          v-for="option in filterOptions"
          :key="option.value"
          type="button"
          class="filter-pill"
          :class="{ 'is-active': filter === option.value }"
          :aria-pressed="filter === option.value"
          @click="filter = option.value"
        >
          {{ t(option.label) }}
        </button>
      </div>
      <select
        v-if="(tags ?? []).length > 0"
        v-model="tagFilter"
        class="tag-filter"
        :aria-label="t('all.tagFilter')"
      >
        <option value="all">{{ t("all.allTags") }}</option>
        <option value="none">{{ t("all.noTag") }}</option>
        <option v-for="tag in tags" :key="tag.id" :value="tag.id">
          {{ tag.name }}
        </option>
      </select>
    </div>

    <div class="all-scroll">
      <div v-if="loading" class="empty-state">
        <span class="empty-body">{{ t("common.loading") }}</span>
      </div>

      <div v-else-if="tasks.length === 0" class="empty-state">
        <span class="empty-icon"><Icons name="list" :size="17" /></span>
        <span class="empty-title">{{ t("all.emptyTitle") }}</span>
        <span class="empty-body">{{ t("all.emptyBody") }}</span>
      </div>

      <div v-else-if="filteredTasks.length === 0" class="empty-state">
        <span class="empty-icon"><Icons name="search" :size="17" /></span>
        <span class="empty-title">{{ t("all.noResults") }}</span>
        <button type="button" class="btn subtle clear-filters" @click="clearFilters">
          {{ t("all.clearFilters") }}
        </button>
      </div>

      <div v-else class="template-list">
        <div
          v-for="task in filteredTasks"
          :key="task.id"
          class="template-row"
          :data-task-id="task.id"
          tabindex="-1"
          :class="{ 'is-archived': task.archived, 'has-tag': Boolean(tagFor(task.tag_id)), 'is-selected': isSelected(task.id) }"
          :style="tagStyle(task.tag_id)"
          @click="onRowClick($event, task.id)"
        >
          <span class="template-mark" aria-hidden="true">
            <Icons :name="recurrenceIcon(task)" :size="14" />
          </span>

          <div class="template-body">
            <div class="template-title-line">
              <span
                v-if="task.priority === 'important'"
                class="priority-flag"
                role="img"
                :title="t('task.important')"
                :aria-label="t('task.important')"
              >
                <Icons name="flag" :size="11" :stroke-width="2.2" />
              </span>
              <div class="template-title">{{ task.title }}</div>
            </div>
            <div class="template-meta">
              <span class="meta-item">
                <Icons :name="recurrenceIcon(task)" :size="11" />
                {{ recurrenceLabel(task, t) || t("editor.noDate") }}
              </span>
              <span v-if="task.reminder_time" class="meta-item tabular">
                <Icons name="clock" :size="11" />
                {{ task.reminder_time }}
              </span>
              <span v-if="tagFor(task.tag_id)" class="tag-chip" :title="tagFor(task.tag_id)!.name">
                <Icons :name="tagFor(task.tag_id)!.icon" :size="10" />
                {{ tagFor(task.tag_id)!.name }}
              </span>
              <span v-if="task.archived" class="badge">{{ t("all.archived") }}</span>
            </div>
          </div>

          <div class="row-actions">
            <button
              type="button"
              class="icon-btn small"
              :aria-label="t('task.edit')"
              :title="t('task.edit')"
              :disabled="busy"
              @click="emit('edit', task)"
            >
              <Icons name="edit" :size="13" />
            </button>
            <button
              type="button"
              class="icon-btn small is-danger"
              :aria-label="t('task.delete')"
              :title="t('task.delete')"
              :disabled="busy"
              @click="emit('delete', task)"
            >
              <Icons name="trash" :size="13" />
            </button>
          </div>
        </div>
      </div>
    </div>
  </section>
</template>

<style scoped>
.all-view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
  padding: 8px 12px 10px;
}

.all-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 0 1px 7px;
}

.all-title {
  margin: 0;
  font-size: 14px;
  font-weight: 600;
}

.new-task {
  min-height: 26px;
  padding: 0 8px;
  font-size: 11px;
}

.all-tools {
  display: flex;
  flex-direction: column;
  gap: 6px;
  padding: 0 1px 8px;
}

.search-field {
  display: flex;
  align-items: center;
  gap: 6px;
  min-height: 30px;
  padding: 0 8px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-control);
  background: var(--bg-card);
  color: var(--text-tertiary);
}

.search-field:focus-within {
  border-color: var(--border-strong);
}

.all-search {
  flex: 1 1 auto;
  min-width: 0;
  min-height: 28px;
  padding: 0;
  border: 0;
  background: transparent;
  font-size: 12px;
}

.all-search:focus {
  outline: none;
}

.filter-pills {
  display: flex;
  gap: 4px;
}

.filter-pill {
  min-height: 24px;
  padding: 0 8px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-pill);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-size: 10.5px;
  font-weight: 500;
}

.filter-pill:hover {
  border-color: var(--border-strong);
  color: var(--text-primary);
}

.filter-pill.is-active {
  border-color: color-mix(in srgb, var(--accent) 45%, var(--border-subtle));
  background: color-mix(in srgb, var(--accent) 12%, transparent);
  color: var(--accent);
}

.tag-filter {
  min-height: 26px;
  padding: 0 6px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-control);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-size: 10.5px;
}

.clear-filters {
  min-height: 26px;
  padding: 0 9px;
  font-size: 11px;
}

.all-scroll {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
  padding-right: 1px;
}

.template-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.template-row {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 7px 8px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-card);
  background: var(--bg-card);
  transition: background-color 150ms var(--ease-fluent),
    border-color 150ms var(--ease-fluent);
}

.template-row:hover {
  background: var(--bg-card-hover);
  border-color: var(--border-strong);
}

.template-row.has-tag {
  background: color-mix(in srgb, var(--tag-color) 7%, var(--bg-card));
}

.template-row.has-tag:hover {
  background: color-mix(in srgb, var(--tag-color) 11%, var(--bg-card-hover));
}

.template-row.is-archived {
  opacity: 0.6;
}

.template-row.is-selected {
  border-color: var(--accent);
  box-shadow: inset 0 0 0 1px var(--accent);
  background: color-mix(in srgb, var(--accent) 10%, var(--bg-card));
}

.template-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  flex: 0 0 auto;
  border-radius: var(--radius-control);
  background: var(--bg-card-active);
  color: var(--text-secondary);
}

.template-body {
  flex: 1 1 auto;
  min-width: 0;
}

.template-title {
  flex: 1 1 auto;
  min-width: 0;
  font-size: 13px;
  font-weight: 500;
  line-height: 1.3;
  color: var(--text-primary);
  overflow-wrap: anywhere;
}

.template-title-line {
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

.template-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 2px;
  font-size: 11px;
  color: var(--text-secondary);
}

.meta-item {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  white-space: nowrap;
}

.row-actions {
  display: flex;
  align-items: center;
  gap: 1px;
  flex: 0 0 auto;
  opacity: 0;
  transition: opacity 120ms var(--ease-fluent);
}

.template-row:hover .row-actions,
.template-row:focus-within .row-actions {
  opacity: 1;
}
</style>
