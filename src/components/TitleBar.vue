<script setup lang="ts">
import { useI18n } from "../i18n";
import Icons from "./Icons.vue";

defineProps<{
  done: number;
  total: number;
  pinned: boolean;
}>();

const emit = defineEmits<{
  togglePin: [];
  collapse: [];
  settings: [];
  close: [];
}>();

const { t } = useI18n();
</script>

<template>
  <header class="titlebar" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region>
      <span class="mark" aria-hidden="true">
        <Icons name="check" :size="10" :stroke-width="2.6" />
      </span>
      <span class="app-name" data-tauri-drag-region>{{ t("app.name") }}</span>
      <span class="progress-pill tabular" data-tauri-drag-region>
        {{ t("titlebar.progress", { done, total }) }}
      </span>
    </div>

    <div class="actions">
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
        :aria-label="t('titlebar.collapse')"
        :title="t('titlebar.collapse')"
        @click="emit('collapse')"
      >
        <Icons name="collapse" :size="14" />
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
      <button
        type="button"
        class="icon-btn is-danger"
        :aria-label="t('titlebar.close')"
        :title="t('titlebar.close')"
        @click="emit('close')"
      >
        <Icons name="close" :size="14" />
      </button>
    </div>
  </header>
</template>

<style scoped>
.titlebar {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
  height: var(--titlebar-height);
  flex: 0 0 var(--titlebar-height);
  padding: 0 5px 0 10px;
  user-select: none;
  border-bottom: 1px solid transparent;
}

.brand {
  display: flex;
  align-items: center;
  gap: 6px;
  min-width: 0;
}

.mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 16px;
  height: 16px;
  border-radius: 4px;
  background: var(--accent);
  color: var(--accent-text);
  flex: 0 0 auto;
}

.app-name {
  font-size: 12px;
  font-weight: 600;
  letter-spacing: 0.01em;
  color: var(--text-primary);
  white-space: nowrap;
}

.progress-pill {
  min-height: 17px;
  padding: 0 6px;
  border-radius: var(--radius-pill);
  background: var(--bg-card);
  color: var(--text-secondary);
  font-size: 10.5px;
  line-height: 17px;
  white-space: nowrap;
}

.actions {
  display: flex;
  align-items: center;
  gap: 1px;
}
</style>
