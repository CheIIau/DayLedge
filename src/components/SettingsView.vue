<script setup lang="ts">
import { computed, ref, watch } from "vue";
import type {
  Backdrop,
  Language,
  Settings,
  SettingsPatch,
  Tag,
  TagPatch,
  ThemeSetting,
  WindowMode,
} from "../types/domain";
import { useI18n } from "../i18n";
import Icons from "./Icons.vue";
import ToggleSwitch from "./ToggleSwitch.vue";

const props = defineProps<{
  settings: Settings;
  warnings: string[];
  dataFolder: string;
  tags?: Tag[];
}>();

const emit = defineEmits<{
  back: [];
  patch: [patch: SettingsPatch];
  openFolder: [];
  createTag: [name: string, icon: string, color: string];
  updateTag: [patch: TagPatch];
  deleteTag: [id: string];
}>();

const { t } = useI18n();

const hours = [0, 1, 2, 3, 4, 5, 6];

const TAG_ICON_OPTIONS = [
  { value: "home", key: "tagIcon.home" },
  { value: "heart", key: "tagIcon.heart" },
  { value: "briefcase", key: "tagIcon.briefcase" },
  { value: "tag", key: "tagIcon.tag" },
  { value: "star", key: "tagIcon.star" },
  { value: "book", key: "tagIcon.book" },
  { value: "cart", key: "tagIcon.cart" },
  { value: "dumbbell", key: "tagIcon.dumbbell" },
  { value: "plane", key: "tagIcon.plane" },
  { value: "code", key: "tagIcon.code" },
  { value: "music", key: "tagIcon.music" },
  { value: "coffee", key: "tagIcon.coffee" },
] as const;

const TAG_COLOR_OPTIONS = [
  { value: "blue", key: "tagColor.blue" },
  { value: "green", key: "tagColor.green" },
  { value: "amber", key: "tagColor.amber" },
  { value: "rose", key: "tagColor.rose" },
  { value: "violet", key: "tagColor.violet" },
  { value: "teal", key: "tagColor.teal" },
  { value: "orange", key: "tagColor.orange" },
  { value: "gray", key: "tagColor.gray" },
] as const;

const newTagName = ref("");
const newTagIcon = ref("tag");
const newTagColor = ref("gray");
const pendingTagDelete = ref<string | null>(null);
const nameDrafts = ref<Record<string, string>>({});
const tagList = computed(() => props.tags ?? []);

watch(
  () => props.tags,
  () => {
    nameDrafts.value = {};
  },
  { deep: true },
);

function addTag(): void {
  const name = newTagName.value.trim();
  if (!name || tagList.value.length >= 24) return;
  emit("createTag", name, newTagIcon.value, newTagColor.value);
}

watch(
  tagList,
  (tags) => {
    const name = newTagName.value.trim().toLowerCase();
    if (name && tags.some((tag) => tag.name.toLowerCase() === name)) {
      newTagName.value = "";
    }
  },
  { deep: true },
);

function confirmDeleteTag(id: string): void {
  pendingTagDelete.value = null;
  emit("deleteTag", id);
}

function renameTag(tag: Tag, event: Event): void {
  const input = event.target as HTMLInputElement;
  const name = input.value.trim();
  if (!name) {
    delete nameDrafts.value[tag.id];
    input.value = tag.name;
    return;
  }
  if (name === tag.name) {
    delete nameDrafts.value[tag.id];
    input.value = tag.name;
    return;
  }
  emit("updateTag", { id: tag.id, name });
}

function changeTagIcon(tag: Tag, event: Event): void {
  const icon = (event.target as HTMLSelectElement).value;
  if (icon === tag.icon) return;
  emit("updateTag", { id: tag.id, icon });
}

function changeTagColor(tag: Tag, event: Event): void {
  const color = (event.target as HTMLSelectElement).value;
  if (color === tag.color) return;
  emit("updateTag", { id: tag.id, color });
}

function patch(partial: SettingsPatch): void {
  emit("patch", partial);
}

function setLanguage(language: Language): void {
  patch({ language });
}

function setTheme(theme: ThemeSetting): void {
  patch({ theme });
}

function setBackdrop(backdrop: Backdrop): void {
  patch({ backdrop });
}

function setWindowMode(windowMode: WindowMode): void {
  patch({ window_mode: windowMode });
}

function setDayStart(event: Event): void {
  const value = Number((event.target as HTMLSelectElement).value);
  patch({ day_start_hour: Number.isFinite(value) ? value : 0 });
}

function hourLabel(hour: number): string {
  return t("settings.hour", { hour: String(hour).padStart(2, "0") });
}
</script>

<template>
  <section class="settings-view">
    <header class="settings-head">
      <button
        type="button"
        class="icon-btn"
        :aria-label="t('common.back')"
        :title="t('common.back')"
        @click="emit('back')"
      >
        <Icons name="arrowLeft" :size="14" />
      </button>
      <h2>{{ t("settings.title") }}</h2>
    </header>

    <div class="settings-scroll">
      <div class="settings-group">
        <div class="setting-row">
          <span class="setting-label">{{ t("settings.language") }}</span>
          <div class="segmented" role="group" :aria-label="t('settings.language')">
            <button
              type="button"
              class="segment"
              :class="{ 'is-active': settings.language === 'en' }"
              :aria-pressed="settings.language === 'en'"
              @click="setLanguage('en')"
            >
              English
            </button>
            <button
              type="button"
              class="segment"
              :class="{ 'is-active': settings.language === 'ru' }"
              :aria-pressed="settings.language === 'ru'"
              @click="setLanguage('ru')"
            >
              Русский
            </button>
          </div>
        </div>

        <div class="setting-row">
          <span class="setting-label">{{ t("settings.theme") }}</span>
          <div class="segmented" role="group" :aria-label="t('settings.theme')">
            <button
              type="button"
              class="segment"
              :class="{ 'is-active': settings.theme === 'system' }"
              :aria-pressed="settings.theme === 'system'"
              @click="setTheme('system')"
            >
              {{ t("settings.themeSystem") }}
            </button>
            <button
              type="button"
              class="segment"
              :class="{ 'is-active': settings.theme === 'dark' }"
              :aria-pressed="settings.theme === 'dark'"
              @click="setTheme('dark')"
            >
              {{ t("settings.themeDark") }}
            </button>
            <button
              type="button"
              class="segment"
              :class="{ 'is-active': settings.theme === 'light' }"
              :aria-pressed="settings.theme === 'light'"
              @click="setTheme('light')"
            >
              {{ t("settings.themeLight") }}
            </button>
          </div>
        </div>

        <div class="setting-row">
          <span class="setting-label">{{ t("settings.material") }}</span>
          <div class="segmented" role="group" :aria-label="t('settings.material')">
            <button
              type="button"
              class="segment"
              :class="{ 'is-active': settings.backdrop === 'mica' }"
              :aria-pressed="settings.backdrop === 'mica'"
              @click="setBackdrop('mica')"
            >
              {{ t("settings.mica") }}
            </button>
            <button
              type="button"
              class="segment"
              :class="{ 'is-active': settings.backdrop === 'solid' }"
              :aria-pressed="settings.backdrop === 'solid'"
              @click="setBackdrop('solid')"
            >
              {{ t("settings.solid") }}
            </button>
          </div>
        </div>

        <div class="setting-row">
          <span class="setting-label">{{ t("settings.windowMode") }}</span>
          <div class="segmented" role="group" :aria-label="t('settings.windowMode')">
            <button
              type="button"
              class="segment"
              :class="{ 'is-active': settings.window_mode === 'widget' }"
              :aria-pressed="settings.window_mode === 'widget'"
              @click="setWindowMode('widget')"
            >
              {{ t("settings.widget") }}
            </button>
            <button
              type="button"
              class="segment"
              :class="{ 'is-active': settings.window_mode === 'standard' }"
              :aria-pressed="settings.window_mode === 'standard'"
              @click="setWindowMode('standard')"
            >
              {{ t("settings.standard") }}
            </button>
          </div>
        </div>
      </div>

      <div class="settings-group">
        <div class="setting-row">
          <span class="setting-label">{{ t("settings.alwaysOnTop") }}</span>
          <ToggleSwitch
            :checked="settings.always_on_top"
            :label="t('settings.alwaysOnTop')"
            @toggle="patch({ always_on_top: !settings.always_on_top })"
          />
        </div>

        <div class="setting-row">
          <span class="setting-label">{{ t("settings.hideTaskbar") }}</span>
          <ToggleSwitch
            :checked="settings.skip_taskbar_in_widget"
            :label="t('settings.hideTaskbar')"
            :disabled="settings.window_mode !== 'widget'"
            @toggle="patch({ skip_taskbar_in_widget: !settings.skip_taskbar_in_widget })"
          />
        </div>

        <div class="setting-row">
          <span class="setting-label">{{ t("settings.dayStart") }}</span>
          <select
            class="select-input compact-select tabular"
            :value="settings.day_start_hour"
            :aria-label="t('settings.dayStart')"
            @change="setDayStart"
          >
            <option v-for="hour in hours" :key="hour" :value="hour">
              {{ hourLabel(hour) }}
            </option>
          </select>
        </div>

        <div class="setting-row">
          <span class="setting-label">{{ t("settings.autostart") }}</span>
          <ToggleSwitch
            :checked="settings.autostart"
            :label="t('settings.autostart')"
            @toggle="patch({ autostart: !settings.autostart })"
          />
        </div>
      </div>

      <div class="settings-group">
        <div class="setting-row">
          <span class="setting-label">{{ t("settings.notifications") }}</span>
          <ToggleSwitch
            :checked="settings.notifications_enabled"
            :label="t('settings.notifications')"
            @toggle="patch({ notifications_enabled: !settings.notifications_enabled })"
          />
        </div>
      </div>

      <div class="settings-group">
        <div class="setting-label">{{ t("settings.tags") }}</div>
        <p class="setting-hint tags-hint">{{ t("settings.tagsHint") }}</p>

        <div v-if="tagList.length > 0" class="tag-list">
          <div
            v-for="tag in tagList"
            :key="tag.id"
            class="tag-row"
            :style="{ '--tag-color': `var(--tag-${tag.color})` }"
          >
            <div class="tag-main">
              <span class="tag-preview">
                <Icons :name="tag.icon" :size="14" />
              </span>
              <input
                class="text-input tag-name"
                :value="nameDrafts[tag.id] ?? tag.name"
                maxlength="32"
                :aria-label="t('settings.tagName')"
                @input="nameDrafts[tag.id] = ($event.target as HTMLInputElement).value"
                @change="renameTag(tag, $event)"
              />
              <template v-if="pendingTagDelete === tag.id">
                <button
                  type="button"
                  class="icon-btn small is-danger"
                  :aria-label="t('settings.confirmDeleteTag')"
                  :title="t('settings.confirmDeleteTag')"
                  @click="confirmDeleteTag(tag.id)"
                >
                  <Icons name="check" :size="12" />
                </button>
                <button
                  type="button"
                  class="icon-btn small"
                  :aria-label="t('common.cancel')"
                  :title="t('common.cancel')"
                  @click="pendingTagDelete = null"
                >
                  <Icons name="close" :size="12" />
                </button>
              </template>
              <button
                v-else
                type="button"
                class="icon-btn small is-danger"
                :aria-label="t('settings.deleteTag')"
                :title="t('settings.deleteTag')"
                @click="pendingTagDelete = tag.id"
              >
                <Icons name="trash" :size="12" />
              </button>
            </div>
            <div class="tag-controls">
              <select
                class="tag-select"
                :value="tag.icon"
                :aria-label="t('settings.tagIcon')"
                @change="changeTagIcon(tag, $event)"
              >
                <option v-for="option in TAG_ICON_OPTIONS" :key="option.value" :value="option.value">
                  {{ t(option.key) }}
                </option>
              </select>
              <select
                class="tag-select"
                :value="tag.color"
                :aria-label="t('settings.tagColor')"
                @change="changeTagColor(tag, $event)"
              >
                <option v-for="option in TAG_COLOR_OPTIONS" :key="option.value" :value="option.value">
                  {{ t(option.key) }}
                </option>
              </select>
            </div>
          </div>
        </div>

        <div class="tag-add">
          <input
            v-model="newTagName"
            class="text-input tag-name"
            maxlength="32"
            :placeholder="t('settings.newTagPlaceholder')"
            :aria-label="t('settings.newTagPlaceholder')"
            @keydown.enter.prevent="addTag"
          />
          <select v-model="newTagIcon" class="tag-select" :aria-label="t('settings.tagIcon')">
            <option v-for="option in TAG_ICON_OPTIONS" :key="option.value" :value="option.value">
              {{ t(option.key) }}
            </option>
          </select>
          <select v-model="newTagColor" class="tag-select" :aria-label="t('settings.tagColor')">
            <option v-for="option in TAG_COLOR_OPTIONS" :key="option.value" :value="option.value">
              {{ t(option.key) }}
            </option>
          </select>
          <button
            type="button"
            class="btn subtle tag-add-btn"
            :disabled="!newTagName.trim() || tagList.length >= 24"
            @click="addTag"
          >
            <Icons name="plus" :size="12" />
            {{ t("settings.addTag") }}
          </button>
        </div>
      </div>

      <div class="settings-group">
        <div class="setting-label folder-label">{{ t("settings.dataFolder") }}</div>
        <div class="folder-row">
          <code class="folder-path" :title="dataFolder">{{ dataFolder }}</code>
          <button type="button" class="btn subtle folder-btn" @click="emit('openFolder')">
            <Icons name="folder" :size="13" />
            {{ t("settings.openFolder") }}
          </button>
        </div>
      </div>

      <div v-if="warnings.length > 0" class="settings-group warnings">
        <div class="setting-label warning-title">
          <Icons name="warning" :size="13" />
          {{ t("settings.warnings") }}
        </div>
        <p v-for="warning in warnings" :key="warning" class="warning-line">
          {{ warning }}
        </p>
      </div>
    </div>
  </section>
</template>

<style scoped>
.settings-view {
  display: flex;
  flex-direction: column;
  height: 100%;
  min-height: 0;
}

.settings-head {
  display: flex;
  align-items: center;
  gap: 6px;
  flex: 0 0 auto;
  padding: 6px 8px 6px 6px;
  border-bottom: 1px solid var(--border-subtle);
}

.settings-head h2 {
  margin: 0;
  font-size: 13px;
  font-weight: 600;
}

.settings-scroll {
  flex: 1 1 auto;
  min-height: 0;
  overflow-y: auto;
  padding: 8px 12px 12px;
}

.settings-group {
  display: flex;
  flex-direction: column;
  gap: 7px;
  padding: 8px 0;
  border-bottom: 1px solid var(--border-subtle);
}

.settings-group:last-child {
  border-bottom: 0;
}

.setting-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  min-height: 26px;
}

.setting-label {
  font-size: 12px;
  font-weight: 500;
  color: var(--text-primary);
}

.setting-hint {
  font-size: 10.5px;
  line-height: 1.4;
  color: var(--text-tertiary);
  max-width: 180px;
}

.tags-hint {
  max-width: none;
  margin: 0;
}

.tag-list {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.tag-row {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 5px 6px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-control);
  background: color-mix(in srgb, var(--tag-color) 6%, var(--bg-card));
}

.tag-main {
  display: flex;
  align-items: center;
  gap: 6px;
}

.tag-preview {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 24px;
  height: 24px;
  flex: 0 0 auto;
  border-radius: var(--radius-control);
  background: color-mix(in srgb, var(--tag-color) 15%, transparent);
  color: var(--tag-color);
}

.tag-name {
  flex: 1 1 auto;
  min-width: 0;
  min-height: 26px;
  padding: 0 7px;
  font-size: 11.5px;
}

.tag-controls {
  display: flex;
  gap: 4px;
  padding-left: 30px;
}

.tag-select {
  flex: 1 1 0;
  min-width: 0;
  min-height: 24px;
  padding: 0 4px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-control);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-size: 10.5px;
}

.tag-add {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding-top: 2px;
}

.tag-add .tag-name {
  flex: 1 1 100%;
}

.tag-add-btn {
  min-height: 24px;
  padding: 0 7px;
  font-size: 10.5px;
}

.segmented {
  flex: 0 0 auto;
}

.segment {
  padding: 0 7px;
  font-size: 10.5px;
}

.compact-select {
  width: 78px;
  min-height: 28px;
  padding: 4px 22px 4px 8px;
  font-size: 11.5px;
  background-position: calc(100% - 12px) 12px, calc(100% - 8px) 12px;
}

.folder-label {
  margin-bottom: 1px;
}

.folder-row {
  display: flex;
  align-items: center;
  gap: 6px;
}

.folder-path {
  flex: 1 1 auto;
  min-width: 0;
  padding: 4px 6px;
  border-radius: var(--radius-control);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-family: "Cascadia Mono", "Consolas", monospace;
  font-size: 9.5px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.folder-btn {
  min-height: 26px;
  padding: 0 7px;
  font-size: 10.5px;
  flex: 0 0 auto;
}

.warnings {
  color: var(--danger);
}

.warning-title {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--danger);
}

.warning-line {
  margin: 0;
  font-size: 10.5px;
  line-height: 1.45;
  color: var(--text-secondary);
}
</style>
