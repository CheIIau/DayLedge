<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import type {
  Backdrop,
  Language,
  ResolvedTheme,
  Settings,
  SettingsPatch,
  Tag,
  TagPatch,
  ThemeSetting,
  WindowAnchor,
  WindowMode,
} from "../types/domain";
import { useI18n } from "../i18n";
import type { MessageKey } from "../i18n/en";
import { ACCENT_PRESETS, accentForeground, defaultAccent } from "../utils/accent";
import Icons from "./Icons.vue";
import ToggleSwitch from "./ToggleSwitch.vue";

const props = defineProps<{
  settings: Settings;
  warnings: string[];
  dataFolder: string;
  tags?: Tag[];
  resolvedTheme?: ResolvedTheme;
}>();

const emit = defineEmits<{
  back: [];
  patch: [patch: SettingsPatch];
  openFolder: [];
  placeWindow: [anchor: WindowAnchor];
  createTag: [name: string, icon: string, color: string];
  updateTag: [patch: TagPatch];
  deleteTag: [id: string];
}>();

const { t } = useI18n();

const hours = [0, 1, 2, 3, 4, 5, 6];

type SettingsTab = "general" | "window" | "tags" | "system";
const activeTab = ref<SettingsTab>("general");
const tabs = computed<Array<{ value: SettingsTab; label: string }>>(() => [
  { value: "general", label: t("settings.tabGeneral") },
  { value: "window", label: t("settings.tabWindow") },
  { value: "tags", label: t("settings.tabTags") },
  { value: "system", label: t("settings.tabSystem") },
]);

function selectTab(tab: SettingsTab): void {
  activeTab.value = tab;
}

function onTabKeydown(event: KeyboardEvent): void {
  const keys = ["ArrowLeft", "ArrowRight", "Home", "End"];
  if (!keys.includes(event.key)) return;
  event.preventDefault();
  const index = tabs.value.findIndex((tab) => tab.value === activeTab.value);
  let next = index;
  if (event.key === "ArrowLeft") next = (index - 1 + tabs.value.length) % tabs.value.length;
  if (event.key === "ArrowRight") next = (index + 1) % tabs.value.length;
  if (event.key === "Home") next = 0;
  if (event.key === "End") next = tabs.value.length - 1;
  activeTab.value = tabs.value[next].value;
  void nextTick(() => {
    document.getElementById(`settings-tab-${tabs.value[next].value}`)?.focus();
  });
}

const anchorOptions: ReadonlyArray<{ value: WindowAnchor; labelKey: MessageKey }> = [
  { value: "top_left", labelKey: "settings.positionTopLeft" },
  { value: "top_right", labelKey: "settings.positionTopRight" },
  { value: "bottom_left", labelKey: "settings.positionBottomLeft" },
  { value: "bottom_right", labelKey: "settings.positionBottomRight" },
];

const accentColor = computed(() => props.settings.accent_color);
const accentPreview = computed(
  () =>
    accentColor.value ||
    defaultAccent(
      props.resolvedTheme ??
        (props.settings.theme === "light" ? "light" : "dark"),
    ),
);

function setAccent(color: string): void {
  patch({ accent_color: color });
}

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
  // Let the backend value be the source of truth; a rejected rename reverts on refresh.
  delete nameDrafts.value[tag.id];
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

    <div class="settings-tabs" role="tablist" :aria-label="t('settings.title')" @keydown="onTabKeydown">
      <button
        v-for="tab in tabs"
        :id="`settings-tab-${tab.value}`"
        :key="tab.value"
        type="button"
        role="tab"
        class="settings-tab"
        :class="{ 'is-active': activeTab === tab.value }"
        :aria-selected="activeTab === tab.value"
        :tabindex="activeTab === tab.value ? 0 : -1"
        @click="selectTab(tab.value)"
      >
        {{ tab.label }}
      </button>
    </div>

    <div class="settings-scroll">
      <div
        v-if="activeTab === 'general'"
        id="settings-panel-general"
        class="tab-panel"
        role="tabpanel"
        aria-labelledby="settings-tab-general"
      >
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

          <div class="setting-block">
            <span class="setting-label">{{ t("settings.accent") }}</span>
            <div class="accent-row" role="group" :aria-label="t('settings.accent')">
              <button
                type="button"
                class="accent-swatch is-default"
                :class="{ 'is-active': accentColor === '' }"
                :aria-pressed="accentColor === ''"
                :aria-label="t('settings.accentDefault')"
                :title="t('settings.accentDefault')"
                @click="setAccent('')"
              >
                <Icons v-if="accentColor === ''" name="check" :size="11" :stroke-width="2.6" />
              </button>
              <button
                v-for="preset in ACCENT_PRESETS"
                :key="preset.value"
                type="button"
                class="accent-swatch"
                :class="{ 'is-active': accentColor === preset.value }"
                :style="{
                  '--swatch-color': preset.value,
                  '--swatch-text': accentForeground(preset.value),
                }"
                :aria-pressed="accentColor === preset.value"
                :aria-label="t('settings.accentPreset', { color: t(preset.label) })"
                :title="t(preset.label)"
                @click="setAccent(preset.value)"
              >
                <Icons
                  v-if="accentColor === preset.value"
                  name="check"
                  :size="11"
                  :stroke-width="2.6"
                />
              </button>
              <label
                class="accent-swatch is-custom"
                :title="t('settings.accentCustom')"
                :aria-label="t('settings.accentCustom')"
              >
                <Icons name="palette" :size="12" />
                <input
                  type="color"
                  :value="accentPreview"
                  :aria-label="t('settings.accentCustom')"
                  @change="setAccent(($event.target as HTMLInputElement).value)"
                />
              </label>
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
      </div>

      <div
        v-else-if="activeTab === 'window'"
        id="settings-panel-window"
        class="tab-panel"
        role="tabpanel"
        aria-labelledby="settings-tab-window"
      >
        <div class="settings-group">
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
        </div>

        <div class="settings-group">
          <div class="setting-label">{{ t("settings.windowPosition") }}</div>
          <div class="anchor-grid" role="group" :aria-label="t('settings.windowPosition')">
            <button
              v-for="option in anchorOptions"
              :key="option.value"
              type="button"
              class="anchor-btn"
              :aria-label="t(option.labelKey)"
              :title="t(option.labelKey)"
              @click="emit('placeWindow', option.value)"
            >
              <span class="anchor-box" aria-hidden="true">
                <span class="anchor-dot" :class="`is-${option.value}`"></span>
              </span>
            </button>
          </div>
          <p class="setting-hint">{{ t("settings.positionHint") }}</p>
        </div>
      </div>

      <div
        v-else-if="activeTab === 'tags'"
        id="settings-panel-tags"
        class="tab-panel"
        role="tabpanel"
        aria-labelledby="settings-tab-tags"
      >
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
      </div>

      <div
        v-else
        id="settings-panel-system"
        class="tab-panel"
        role="tabpanel"
        aria-labelledby="settings-tab-system"
      >
        <div class="settings-group">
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

.settings-tabs {
  display: flex;
  gap: 1px;
  flex: 0 0 auto;
  padding: 4px 8px 0;
  border-bottom: 1px solid var(--border-subtle);
}

.settings-tab {
  position: relative;
  flex: 1 1 0;
  min-width: 0;
  min-height: 27px;
  padding: 0 3px;
  color: var(--text-secondary);
  font-size: 10.5px;
  font-weight: 500;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.settings-tab:hover {
  color: var(--text-primary);
}

.settings-tab.is-active {
  color: var(--accent);
}

.settings-tab.is-active::after {
  content: "";
  position: absolute;
  left: 8px;
  right: 8px;
  bottom: -1px;
  height: 2px;
  border-radius: 2px 2px 0 0;
  background: var(--accent);
}

.tab-panel {
  display: flex;
  flex-direction: column;
}

.setting-block {
  display: flex;
  flex-direction: column;
  gap: 6px;
}

.accent-row {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 6px;
}

.accent-swatch {
  position: relative;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 25px;
  height: 25px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-control);
  background: var(--swatch-color, var(--bg-card));
  color: var(--swatch-text, var(--accent-text));
  transition: transform 120ms var(--ease-fluent), box-shadow 120ms var(--ease-fluent);
}

.accent-swatch:hover {
  transform: translateY(-1px);
}

.accent-swatch.is-active {
  box-shadow: 0 0 0 2px var(--bg-elevated), 0 0 0 3px var(--accent);
}

.accent-swatch.is-default {
  background: linear-gradient(135deg, #60cdff 50%, #0067c0 50%);
  color: #ffffff;
}

.accent-swatch.is-custom {
  overflow: hidden;
  background: conic-gradient(#f55 0 25%, #fd0 0 50%, #3c6 0 75%, #39f 0);
  color: #ffffff;
  cursor: pointer;
}

.accent-swatch.is-custom input[type="color"] {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  padding: 0;
  border: 0;
  opacity: 0;
  cursor: pointer;
}

.accent-swatch.is-custom:focus-within {
  outline: 2px solid var(--accent);
  outline-offset: 1px;
}

.anchor-grid {
  display: grid;
  grid-template-columns: repeat(4, 1fr);
  gap: 5px;
}

.anchor-btn {
  display: flex;
  align-items: center;
  justify-content: center;
  min-height: 38px;
  border: 1px solid var(--border-subtle);
  border-radius: var(--radius-control);
  background: var(--bg-card);
  transition: background-color 120ms var(--ease-fluent),
    border-color 120ms var(--ease-fluent);
}

.anchor-btn:hover {
  border-color: var(--accent);
  background: var(--bg-card-hover);
}

.anchor-box {
  position: relative;
  width: 34px;
  height: 22px;
  border: 1px solid var(--border-strong);
  border-radius: 3px;
  background: var(--bg-card-active);
}

.anchor-dot {
  position: absolute;
  width: 7px;
  height: 6px;
  border-radius: 2px;
  background: var(--accent);
}

.anchor-dot.is-top_left {
  top: 3px;
  left: 3px;
}

.anchor-dot.is-top_right {
  top: 3px;
  right: 3px;
}

.anchor-dot.is-bottom_left {
  bottom: 3px;
  left: 3px;
}

.anchor-dot.is-bottom_right {
  bottom: 3px;
  right: 3px;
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
