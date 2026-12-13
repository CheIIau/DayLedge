<script setup lang="ts">
import { useI18n } from "../i18n";
import Icons from "./Icons.vue";

defineProps<{
  done: number;
  total: number;
}>();

const emit = defineEmits<{ expand: [] }>();
const { t } = useI18n();
</script>

<template>
  <div class="compact-pill" data-tauri-drag-region>
    <span class="pill-mark" aria-hidden="true">
      <Icons name="check" :size="11" :stroke-width="2.6" />
    </span>
    <span class="pill-progress tabular" data-tauri-drag-region>
      {{ t("compact.progress", { done, total }) }}
    </span>
    <span class="pill-label" data-tauri-drag-region>{{ t("compact.done") }}</span>
    <button
      type="button"
      class="icon-btn small expand"
      :aria-label="t('compact.expand')"
      :title="t('compact.expand')"
      @click="emit('expand')"
    >
      <Icons name="expand" :size="14" />
    </button>
  </div>
</template>

<style scoped>
.compact-pill {
  display: flex;
  align-items: center;
  gap: 5px;
  height: 100%;
  padding: 0 4px 0 8px;
  border: 1px solid var(--border-subtle);
  border-radius: 8px;
  background: var(--bg-app);
  user-select: none;
}

.pill-mark {
  display: inline-flex;
  align-items: center;
  justify-content: center;
  width: 18px;
  height: 18px;
  border-radius: 5px;
  background: var(--accent);
  color: var(--accent-text);
  flex: 0 0 auto;
}

.pill-progress {
  font-size: 12px;
  font-weight: 600;
  color: var(--text-primary);
  white-space: nowrap;
}

.pill-label {
  font-size: 10.5px;
  color: var(--text-tertiary);
  white-space: nowrap;
}

.expand {
  margin-left: auto;
}
</style>
