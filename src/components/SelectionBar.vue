<script setup lang="ts">
import { useI18n } from "../i18n";
import Icons from "./Icons.vue";

defineProps<{
  count: number;
  canComplete: boolean;
  allCompleted: boolean;
  busy?: boolean;
}>();

const emit = defineEmits<{
  complete: [];
  delete: [];
  clear: [];
}>();

const { t } = useI18n();
</script>

<template>
  <div
    class="selection-bar"
    role="toolbar"
    :aria-label="t('selection.count', { count })"
  >
    <span class="selection-count" aria-live="polite">{{
      t("selection.count", { count })
    }}</span>
    <button
      v-if="canComplete"
      type="button"
      class="selection-action primary"
      :disabled="busy"
      @click="emit('complete')"
    >
      {{ allCompleted ? t("selection.markUndone") : t("selection.markDone") }}
    </button>
    <button
      type="button"
      class="selection-action danger"
      :disabled="busy"
      @click="emit('delete')"
    >
      {{ t("selection.delete") }}
    </button>
    <button
      type="button"
      class="icon-btn small"
      :aria-label="t('selection.clear')"
      :title="t('selection.clear')"
      @click="emit('clear')"
    >
      <Icons name="close" :size="11" />
    </button>
  </div>
</template>

<style scoped>
.selection-bar {
  position: fixed;
  left: 50%;
  bottom: 12px;
  z-index: 25;
  display: flex;
  align-items: center;
  gap: 5px;
  max-width: calc(100vw - 20px);
  padding: 5px 5px 5px 9px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-control);
  background: var(--bg-elevated);
  box-shadow: 0 10px 26px rgb(0 0 0 / 34%);
  transform: translateX(-50%);
}

.selection-count {
  min-width: 0;
  padding-right: 3px;
  color: var(--text-secondary);
  font-size: 11px;
  white-space: nowrap;
}

.selection-action {
  min-height: 25px;
  padding: 0 7px;
  border-radius: calc(var(--radius-control) - 1px);
  background: var(--bg-card);
  color: var(--text-primary);
  font-size: 10.5px;
  font-weight: 500;
  white-space: nowrap;
}

.selection-action:hover {
  background: var(--bg-card-hover);
}

.selection-action.primary {
  background: var(--accent);
  color: var(--accent-text);
}

.selection-action.primary:hover {
  background: var(--accent-hover);
}

.selection-action.danger {
  color: var(--danger);
}

.selection-action.danger:hover {
  background: var(--danger-bg);
}
</style>
