<script setup lang="ts">
import type { Task } from "../types/domain";
import { useI18n } from "../i18n";

defineProps<{
  skipToasts: Array<{ task: Task; date: string; timer: number }>;
  pendingDeletes: Array<{ task: Task; timer: number }>;
  raised?: boolean;
}>();

const emit = defineEmits<{
  undoSkip: [id: string];
  undoDelete: [id: string];
}>();

const { t } = useI18n();
</script>

<template>
  <div
    v-if="skipToasts.length > 0 || pendingDeletes.length > 0"
    class="toast-stack"
    :class="{ 'is-raised': raised }"
  >
    <div
      v-for="entry in skipToasts"
      :key="`skip-${entry.task.id}`"
      class="undo-toast"
      role="status"
      aria-live="polite"
    >
      <span class="toast-text">{{
        t("toast.skippedTask", { title: entry.task.title })
      }}</span>
      <button
        type="button"
        class="undo-action"
        @click="emit('undoSkip', entry.task.id)"
      >
        {{ t("common.undo") }}
      </button>
    </div>
    <div
      v-for="entry in pendingDeletes"
      :key="`delete-${entry.task.id}`"
      class="undo-toast"
      role="status"
      aria-live="polite"
    >
      <span class="toast-text">{{
        t("toast.deletedTask", { title: entry.task.title })
      }}</span>
      <button
        type="button"
        class="undo-action"
        @click="emit('undoDelete', entry.task.id)"
      >
        {{ t("common.undo") }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.toast-stack {
  position: fixed;
  left: 50%;
  bottom: 14px;
  z-index: 30;
  display: flex;
  flex-direction: column;
  align-items: center;
  gap: 6px;
  max-width: calc(100vw - 28px);
  transform: translateX(-50%);
}

.toast-stack.is-raised {
  bottom: 58px;
}

.undo-toast {
  display: flex;
  align-items: center;
  gap: 10px;
  max-width: 100%;
  padding: 8px 10px 8px 12px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-control);
  background: var(--bg-card);
  color: var(--text-primary);
  box-shadow: 0 8px 24px rgb(0 0 0 / 28%);
  font-size: 12px;
  animation: undo-toast-in 150ms var(--ease-fluent);
}

.undo-action {
  min-height: 24px;
  padding: 0 8px;
  border-radius: var(--radius-control);
  color: var(--accent);
  font-size: 12px;
  font-weight: 600;
}

.toast-text {
  min-width: 0;
  max-width: 230px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.undo-action:hover {
  background: color-mix(in srgb, var(--accent) 12%, transparent);
}

@keyframes undo-toast-in {
  from {
    opacity: 0;
    transform: translateY(6px);
  }
  to {
    opacity: 1;
    transform: translateY(0);
  }
}
</style>
