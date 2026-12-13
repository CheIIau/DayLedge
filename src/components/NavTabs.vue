<script setup lang="ts">
import { useI18n } from "../i18n";
import type { MainView } from "../types/ui";
import Icons from "./Icons.vue";

defineProps<{
  active: MainView;
  todayRemaining: number;
  showWindowActions?: boolean;
  pinned?: boolean;
}>();

const emit = defineEmits<{
  change: [view: MainView];
  togglePin: [];
  settings: [];
}>();

const { t } = useI18n();
</script>

<template>
  <nav class="nav">
    <div class="tabs" role="tablist" :aria-label="t('app.name')">
      <button
        type="button"
        role="tab"
        class="tab"
        :class="{ 'is-active': active === 'today' }"
        :aria-selected="active === 'today'"
        @click="emit('change', 'today')"
      >
        <span>{{ t("nav.today") }}</span>
        <span v-if="todayRemaining > 0" class="tab-badge tabular">{{ todayRemaining }}</span>
      </button>
      <button
        type="button"
        role="tab"
        class="tab"
        :class="{ 'is-active': active === 'tomorrow' }"
        :aria-selected="active === 'tomorrow'"
        @click="emit('change', 'tomorrow')"
      >
        {{ t("nav.tomorrow") }}
      </button>
      <button
        type="button"
        role="tab"
        class="tab"
        :class="{ 'is-active': active === 'calendar' }"
        :aria-selected="active === 'calendar'"
        @click="emit('change', 'calendar')"
      >
        {{ t("nav.calendar") }}
      </button>
      <button
        type="button"
        role="tab"
        class="tab"
        :class="{ 'is-active': active === 'all' }"
        :aria-selected="active === 'all'"
        @click="emit('change', 'all')"
      >
        {{ t("nav.all") }}
      </button>
    </div>

    <div v-if="showWindowActions" class="window-actions">
      <button
        type="button"
        class="icon-btn"
        :class="{ 'is-active': pinned }"
        :aria-label="t('titlebar.pin')"
        :aria-pressed="pinned"
        :title="t('titlebar.pin')"
        @click="emit('togglePin')"
      >
        <Icons name="pin" :size="14" />
      </button>
      <button
        type="button"
        class="icon-btn"
        :aria-label="t('titlebar.settings')"
        :title="t('titlebar.settings')"
        @click="emit('settings')"
      >
        <Icons name="settings" :size="14" />
      </button>
    </div>
  </nav>
</template>

<style scoped>
.nav {
  display: flex;
  align-items: stretch;
  justify-content: space-between;
  gap: 4px;
  height: var(--nav-height);
  flex: 0 0 var(--nav-height);
  padding: 0 6px;
  border-bottom: 1px solid var(--border-subtle);
}

.tabs {
  display: flex;
  align-items: stretch;
  gap: 2px;
  min-width: 0;
}

.tab {
  position: relative;
  display: inline-flex;
  align-items: center;
  gap: 5px;
  padding: 0 9px;
  font-size: 12.5px;
  font-weight: 500;
  color: var(--text-secondary);
  white-space: nowrap;
  transition: color 150ms var(--ease-fluent);
}

.tab:hover {
  color: var(--text-primary);
}

.tab.is-active {
  color: var(--text-primary);
}

.tab::after {
  content: "";
  position: absolute;
  left: 9px;
  right: 9px;
  bottom: 0;
  height: 2px;
  border-radius: 3px;
  background: var(--accent);
  opacity: 0;
  transform: scaleX(0.4);
  transition: opacity 150ms var(--ease-fluent), transform 150ms var(--ease-fluent);
}

.tab.is-active::after {
  opacity: 1;
  transform: scaleX(1);
}

.tab-badge {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  min-width: 16px;
  height: 16px;
  padding: 0 4px;
  border-radius: var(--radius-pill);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-size: 10px;
  font-weight: 600;
}

.tab.is-active .tab-badge {
  background: color-mix(in srgb, var(--accent) 18%, transparent);
  color: var(--accent);
}

.window-actions {
  display: flex;
  align-items: center;
  gap: 1px;
  flex: 0 0 auto;
}
</style>
