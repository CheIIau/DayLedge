<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import type { Priority, RecurrenceRule, Tag, Task, TaskInput } from "../types/domain";
import {
  WEEKDAY_KEYS,
  addDaysIso,
  formatMonthName,
  parseIso,
  todayIso,
  useI18n,
  weekdayKey,
} from "../i18n";
import Icons from "./Icons.vue";
import ToggleSwitch from "./ToggleSwitch.vue";

type RecurrenceType = "once" | "daily" | "weekly" | "monthly" | "yearly" | "every_n_days";

const props = defineProps<{
  task?: Task | null;
  initialTitle?: string;
  initialDate?: string;
  logicalDate?: string;
  busy?: boolean;
  error?: string | null;
  tags?: Tag[];
}>();

const emit = defineEmits<{
  close: [];
  save: [input: TaskInput];
  delete: [task: Task];
}>();

const { t } = useI18n();

const seedIso = props.task?.start_date ?? props.initialDate ?? props.logicalDate ?? todayIso();
const fallbackDate = props.logicalDate ?? todayIso();
const seedDate = parseIso(seedIso);
const seedWeekday = seedDate.getDay() === 0 ? 7 : seedDate.getDay();

const title = ref(props.task?.title ?? props.initialTitle ?? "");
const notes = ref(props.task?.notes ?? "");
const tagId = ref<string | null>(props.task?.tag_id ?? null);
const priority = ref<Priority>(props.task?.priority ?? "normal");
const recurrenceType = ref<RecurrenceType>(props.task?.recurrence.type ?? "once");

const rule = props.task?.recurrence;
const onceDate = ref<string | null>(
  rule?.type === "once" ? rule.date : (props.initialDate ?? fallbackDate),
);
const weekdays = ref<number[]>(
  rule?.type === "weekly" ? [...rule.weekdays].sort((a, b) => a - b) : [seedWeekday],
);
const monthlyDay = ref(rule?.type === "monthly" ? rule.day : seedDate.getDate());
const yearlyMonth = ref(rule?.type === "yearly" ? rule.month : seedDate.getMonth() + 1);
const yearlyDay = ref(rule?.type === "yearly" ? rule.day : seedDate.getDate());
const intervalDays = ref(rule?.type === "every_n_days" ? rule.days : 14);
const intervalPresets = [7, 14, 30, 90, 180];

const reminderEnabled = ref(Boolean(props.task?.reminder_time));
const reminderTime = ref(props.task?.reminder_time ?? "09:00");

const localError = ref<string | null>(null);
const titleInput = ref<HTMLInputElement | null>(null);
const modalCard = ref<HTMLElement | null>(null);
const FOCUSABLE =
  'button:not([disabled]), input:not([disabled]), textarea:not([disabled]), select:not([disabled]), [tabindex]:not([tabindex="-1"])';

function onModalKeydown(event: KeyboardEvent): void {
  if (event.key !== "Tab") return;
  const items = Array.from(
    modalCard.value?.querySelectorAll<HTMLElement>(FOCUSABLE) ?? [],
  );
  if (items.length === 0) return;
  const first = items[0];
  const last = items[items.length - 1];
  if (event.shiftKey && document.activeElement === first) {
    event.preventDefault();
    last.focus();
  } else if (!event.shiftKey && document.activeElement === last) {
    event.preventDefault();
    first.focus();
  }
}

const recurrenceOptions = computed<
  Array<{ value: RecurrenceType; label: string }>
>(() => [
  { value: "once", label: t("recurrence.once") },
  { value: "daily", label: t("recurrence.daily") },
  { value: "weekly", label: t("recurrence.weekly") },
  { value: "monthly", label: t("recurrence.monthly") },
  { value: "yearly", label: t("recurrence.yearly") },
  { value: "every_n_days", label: t("recurrence.everyNDays") },
]);

const priorityOptions = computed<Array<{ value: Priority; label: string }>>(() => [
  { value: "normal", label: t("priority.normal") },
  { value: "important", label: t("priority.important") },
]);

const availableTags = computed(() => props.tags ?? []);

watch(
  availableTags,
  (tags) => {
    if (tagId.value && !tags.some((tag) => tag.id === tagId.value)) {
      tagId.value = null;
    }
  },
  { deep: true },
);

const dayOptions = computed(() => Array.from({ length: 31 }, (_, index) => index + 1));
const monthOptions = computed(() =>
  Array.from({ length: 12 }, (_, index) => ({
    value: index + 1,
    label: formatMonthName(index + 1),
  })),
);

const displayError = computed(() => localError.value ?? props.error ?? null);

function toggleWeekday(day: number): void {
  if (weekdays.value.includes(day)) {
    weekdays.value = weekdays.value.filter((value) => value !== day);
  } else {
    weekdays.value = [...weekdays.value, day].sort((a, b) => a - b);
  }
}

function setOnceDate(offset: number | null): void {
  onceDate.value = offset === null ? null : addDaysIso(fallbackDate, offset);
}

function onDateInput(event: Event): void {
  const value = (event.target as HTMLInputElement).value;
  onceDate.value = value || null;
}

function buildRecurrence(): RecurrenceRule {
  switch (recurrenceType.value) {
    case "once":
      return { type: "once", date: onceDate.value };
    case "daily":
      return { type: "daily" };
    case "weekly":
      return { type: "weekly", weekdays: [...weekdays.value].sort((a, b) => a - b) };
    case "monthly":
      return { type: "monthly", day: monthlyDay.value };
    case "yearly":
      return { type: "yearly", month: yearlyMonth.value, day: yearlyDay.value };
    case "every_n_days":
      return { type: "every_n_days", days: intervalDays.value };
  }
}

function submit(): void {
  if (props.busy) return;
  localError.value = null;
  const trimmed = title.value.trim();
  if (!trimmed) {
    localError.value = t("editor.titleRequired");
    return;
  }
  if (recurrenceType.value === "weekly" && weekdays.value.length === 0) {
    localError.value = t("editor.weekdayRequired");
    return;
  }
  if (
    recurrenceType.value === "every_n_days" &&
    (!Number.isFinite(intervalDays.value) ||
      !Number.isInteger(intervalDays.value) ||
      intervalDays.value < 1 ||
      intervalDays.value > 3650)
  ) {
    localError.value = t("editor.intervalInvalid");
    return;
  }
  if (reminderEnabled.value && !reminderTime.value) {
    reminderTime.value = "09:00";
  }

  const recurrence = buildRecurrence();
  const earlier = (left: string, right: string): string =>
    left <= right ? left : right;
  let startDate: string;
  if (recurrence.type === "once") {
    const base = props.task?.start_date ?? seedIso;
    if (recurrence.date) {
      startDate = earlier(base, recurrence.date);
    } else {
      startDate = props.task ? earlier(base, fallbackDate) : fallbackDate;
    }
  } else {
    startDate = props.task
      ? props.task.start_date
      : (props.initialDate ?? fallbackDate);
  }

  emit("save", {
    title: trimmed,
    notes: notes.value.trim(),
    recurrence,
    start_date: startDate,
    reminder_time: reminderEnabled.value ? reminderTime.value : null,
    tag_id: tagId.value,
    priority: priority.value,
  });
}

function requestClose(): void {
  if (!props.busy) emit("close");
}

function requestDelete(): void {
  if (!props.busy && props.task) emit("delete", props.task);
}

onMounted(() => {
  titleInput.value?.focus();
  titleInput.value?.select();
});
</script>

<template>
  <div class="modal-overlay" @click.self="requestClose">
    <div
      ref="modalCard"
      class="modal-card"
      role="dialog"
      aria-modal="true"
      :aria-label="task ? t('editor.editTitle') : t('editor.newTitle')"
      @keydown="onModalKeydown"
    >
      <header class="modal-head">
        <h2>{{ task ? t("editor.editTitle") : t("editor.newTitle") }}</h2>
        <button
          type="button"
          class="icon-btn"
          :aria-label="t('common.close')"
          :disabled="busy"
          @click="requestClose"
        >
          <Icons name="close" :size="14" />
        </button>
      </header>

      <form class="modal-form" @submit.prevent="submit">
        <div class="modal-scroll">
          <div class="field">
            <label for="task-title">{{ t("editor.titleLabel") }}</label>
            <input
              id="task-title"
              ref="titleInput"
              v-model="title"
              class="text-input"
              type="text"
              :placeholder="t('editor.titlePlaceholder')"
              autocomplete="off"
            />
          </div>

          <div class="field">
            <label for="task-notes">
              {{ t("editor.notesLabel") }}
              <span class="optional">· {{ t("common.optional") }}</span>
            </label>
            <textarea
              id="task-notes"
              v-model="notes"
              class="text-input"
              rows="2"
              :placeholder="t('editor.notesPlaceholder')"
            />
          </div>

          <div class="field">
            <span class="field-label">{{ t("editor.priority") }}</span>
            <div class="recurrence-options" role="group" :aria-label="t('editor.priority')">
              <button
                v-for="option in priorityOptions"
                :key="option.value"
                type="button"
                class="option-pill"
                :class="{ 'is-active': priority === option.value }"
                :aria-pressed="priority === option.value"
                @click="priority = option.value"
              >
                <Icons v-if="option.value === 'important'" name="flag" :size="11" />
                {{ option.label }}
              </button>
            </div>
          </div>

          <div class="field">
            <span class="field-label">{{ t("editor.tag") }}</span>
            <div v-if="availableTags.length > 0" class="tag-options" role="group" :aria-label="t('editor.tag')">
              <button
                type="button"
                class="tag-option"
                :class="{ 'is-active': tagId === null }"
                :aria-pressed="tagId === null"
                @click="tagId = null"
              >
                {{ t("editor.noTag") }}
              </button>
              <button
                v-for="tag in availableTags"
                :key="tag.id"
                type="button"
                class="tag-option"
                :class="{ 'is-active': tagId === tag.id }"
                :aria-pressed="tagId === tag.id"
                :style="{ '--tag-color': `var(--tag-${tag.color})` }"
                @click="tagId = tag.id"
              >
                <Icons :name="tag.icon" :size="11" />
                {{ tag.name }}
              </button>
            </div>
            <p v-else class="tag-empty">{{ t("editor.tagsEmpty") }}</p>
          </div>

          <div class="field">
            <span class="field-label">{{ t("editor.recurrence") }}</span>
            <div class="recurrence-options" role="group" :aria-label="t('editor.recurrence')">
              <button
                v-for="option in recurrenceOptions"
                :key="option.value"
                type="button"
                class="option-pill"
                :class="{ 'is-active': recurrenceType === option.value }"
                :aria-pressed="recurrenceType === option.value"
                @click="recurrenceType = option.value"
              >
                {{ option.label }}
              </button>
            </div>
          </div>

          <div v-if="recurrenceType === 'once'" class="field">
            <label for="once-date">{{ t("editor.recurrenceDate") }}</label>
            <input
              id="once-date"
              class="text-input"
              type="date"
              :value="onceDate ?? ''"
              @input="onDateInput"
            />
            <div class="quick-dates">
              <button type="button" class="mini-pill" @click="setOnceDate(0)">
                {{ t("editor.today") }}
              </button>
              <button type="button" class="mini-pill" @click="setOnceDate(1)">
                {{ t("editor.tomorrow") }}
              </button>
              <button type="button" class="mini-pill" @click="setOnceDate(null)">
                {{ t("editor.noDate") }}
              </button>
            </div>
          </div>

          <div v-else-if="recurrenceType === 'weekly'" class="field">
            <span class="field-label">{{ t("editor.weekdays") }}</span>
            <div class="weekday-row">
              <button
                v-for="(key, index) in WEEKDAY_KEYS"
                :key="key"
                type="button"
                class="weekday-pill"
                :class="{ 'is-active': weekdays.includes(index + 1) }"
                :aria-pressed="weekdays.includes(index + 1)"
                :aria-label="t(weekdayKey(index + 1))"
                @click="toggleWeekday(index + 1)"
              >
                {{ t(key) }}
              </button>
            </div>
          </div>

          <div v-else-if="recurrenceType === 'monthly'" class="field">
            <label for="monthly-day">{{ t("editor.monthDay") }}</label>
            <select id="monthly-day" v-model.number="monthlyDay" class="select-input">
              <option v-for="day in dayOptions" :key="day" :value="day">{{ day }}</option>
            </select>
          </div>

          <div v-else-if="recurrenceType === 'yearly'" class="inline-fields">
            <div class="field">
              <label for="yearly-month">{{ t("editor.month") }}</label>
              <select id="yearly-month" v-model.number="yearlyMonth" class="select-input">
                <option v-for="month in monthOptions" :key="month.value" :value="month.value">
                  {{ month.label }}
                </option>
              </select>
            </div>
            <div class="field">
              <label for="yearly-day">{{ t("editor.monthDay") }}</label>
              <select id="yearly-day" v-model.number="yearlyDay" class="select-input">
                <option v-for="day in dayOptions" :key="day" :value="day">{{ day }}</option>
              </select>
            </div>
          </div>

          <div v-else-if="recurrenceType === 'every_n_days'" class="field">
            <label for="interval-days">{{ t("editor.intervalDays") }}</label>
            <div class="interval-row">
              <input
                id="interval-days"
                v-model.number="intervalDays"
                class="text-input tabular interval-input"
                type="number"
                min="1"
                max="3650"
                step="1"
                :aria-describedby="'interval-range'"
              />
              <span id="interval-range" class="setting-hint">{{ t("editor.intervalRange") }}</span>
            </div>
            <div class="quick-dates">
              <button
                v-for="preset in intervalPresets"
                :key="preset"
                type="button"
                class="mini-pill"
                :class="{ 'is-active': intervalDays === preset }"
                :aria-pressed="intervalDays === preset"
                @click="intervalDays = preset"
              >
                {{ preset }}
              </button>
            </div>
          </div>

          <div class="reminder-block">
            <div class="reminder-row">
              <span class="field-label">{{ t("editor.reminder") }}</span>
              <ToggleSwitch
                :checked="reminderEnabled"
                :label="t('editor.reminder')"
                @toggle="reminderEnabled = !reminderEnabled"
              />
            </div>
            <div v-if="reminderEnabled" class="field reminder-time">
              <label for="reminder-time">{{ t("editor.reminderTime") }}</label>
              <input
                id="reminder-time"
                v-model="reminderTime"
                class="text-input tabular"
                type="time"
              />
            </div>
          </div>

          <div v-if="displayError" class="form-error" role="alert">
            <Icons name="warning" :size="13" />
            <span>{{ displayError }}</span>
          </div>
        </div>

        <footer class="modal-footer">
          <button
            v-if="task"
            type="button"
            class="btn subtle danger delete-btn"
            :disabled="busy"
            @click="requestDelete"
          >
            <Icons name="trash" :size="13" />
            {{ t("common.delete") }}
          </button>
          <span class="footer-spacer" />
          <button type="button" class="btn" :disabled="busy" @click="requestClose">
            {{ t("common.cancel") }}
          </button>
          <button type="submit" class="btn primary" :disabled="busy">
            {{ t("common.save") }}
          </button>
        </footer>
      </form>
    </div>
  </div>
</template>

<style scoped>
.modal-overlay {
  position: fixed;
  inset: 0;
  z-index: 40;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 10px;
  background: rgba(0, 0, 0, 0.42);
  backdrop-filter: blur(3px);
}

.modal-card {
  display: flex;
  flex-direction: column;
  width: 100%;
  max-height: 100%;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--bg-elevated);
  box-shadow: var(--shadow-flyout);
  overflow: hidden;
}

.modal-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  flex: 0 0 auto;
  padding: 6px 6px 6px 12px;
  border-bottom: 1px solid var(--border-subtle);
}

.modal-head h2 {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
}

.modal-form {
  display: flex;
  flex-direction: column;
  flex: 1 1 auto;
  min-height: 0;
  overflow: hidden;
}

.modal-scroll {
  display: flex;
  flex-direction: column;
  gap: 10px;
  flex: 1 1 auto;
  padding: 10px 12px;
  overflow-y: auto;
  min-height: 0;
}

.optional {
  font-weight: 400;
  color: var(--text-tertiary);
}

.recurrence-options {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.option-pill {
  min-height: 26px;
  padding: 0 8px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-pill);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 500;
  transition: background-color 130ms var(--ease-fluent),
    color 130ms var(--ease-fluent), border-color 130ms var(--ease-fluent);
}

.option-pill:hover {
  border-color: var(--border-strong);
  color: var(--text-primary);
}

.option-pill.is-active {
  background: var(--accent);
  border-color: transparent;
  color: var(--accent-text);
}

.tag-options {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.tag-option {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  min-height: 26px;
  padding: 0 8px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-pill);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-size: 11px;
  font-weight: 500;
}

.tag-option:hover {
  border-color: var(--border-strong);
  color: var(--text-primary);
}

.tag-option.is-active {
  border-color: color-mix(in srgb, var(--tag-color, var(--accent)) 55%, var(--border-subtle));
  background: color-mix(in srgb, var(--tag-color, var(--accent)) 14%, transparent);
  color: var(--tag-color, var(--accent));
}

.tag-empty {
  margin: 0;
  color: var(--text-tertiary);
  font-size: 11px;
}

.quick-dates {
  display: flex;
  gap: 4px;
  margin-top: 2px;
}

.mini-pill.is-active {
  border-color: var(--accent);
  background: color-mix(in srgb, var(--accent) 14%, transparent);
  color: var(--accent);
}

.interval-row {
  display: flex;
  align-items: center;
  gap: 8px;
}

.interval-input {
  width: 88px;
  flex: 0 0 88px;
}

.interval-row .setting-hint {
  margin: 0;
  max-width: none;
  font-size: 10.5px;
  color: var(--text-tertiary);
}

.mini-pill {
  min-height: 24px;
  padding: 0 8px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-pill);
  background: transparent;
  color: var(--text-secondary);
  font-size: 10.5px;
}

.mini-pill:hover {
  background: var(--bg-card-hover);
  color: var(--text-primary);
}

.weekday-row {
  display: flex;
  justify-content: space-between;
  gap: 3px;
}

.inline-fields {
  display: grid;
  grid-template-columns: 1fr 1fr;
  gap: 8px;
}

.reminder-block {
  padding-top: 2px;
  border-top: 1px solid var(--border-subtle);
}

.reminder-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 2px 0;
}

.reminder-time {
  margin-top: 6px;
}

.form-error {
  display: flex;
  align-items: flex-start;
  gap: 6px;
  padding: 6px 8px;
  border-radius: var(--radius-control);
  background: var(--danger-bg);
  color: var(--danger);
  font-size: 11.5px;
}

.modal-footer {
  display: flex;
  align-items: center;
  gap: 5px;
  flex: 0 0 auto;
  padding: 8px 12px;
  border-top: 1px solid var(--border-subtle);
  background: var(--bg-elevated);
}

.footer-spacer {
  flex: 1 1 auto;
}

.delete-btn {
  padding: 0 8px;
}
</style>
