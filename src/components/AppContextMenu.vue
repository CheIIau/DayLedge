<script setup lang="ts">
import { nextTick, onMounted, ref, watch } from "vue";
import type { ContextMenuState } from "../types/ui";
import { useI18n } from "../i18n";
import Icons from "./Icons.vue";

const props = defineProps<{
  menu: ContextMenuState;
  busy?: boolean;
  canMoveToTomorrow: boolean;
  canMoveToToday: boolean;
  canSkipToday: boolean;
  canTogglePriority: boolean;
}>();

const emit = defineEmits<{
  close: [];
  edit: [];
  moveToday: [];
  moveTomorrow: [];
  skip: [];
  togglePriority: [];
  delete: [];
}>();

const { t } = useI18n();
const menuEl = ref<HTMLElement | null>(null);

function focusFirst(): void {
  void nextTick(() => {
    const first = menuEl.value?.querySelector<HTMLButtonElement>(
      ".context-item:not(:disabled)",
    );
    (first ?? menuEl.value)?.focus();
  });
}

function onKeydown(event: KeyboardEvent): void {
  const items = Array.from(
    menuEl.value?.querySelectorAll<HTMLButtonElement>(
      ".context-item:not(:disabled)",
    ) ?? [],
  );
  if (items.length === 0) {
    if (event.key === "Tab") event.preventDefault();
    return;
  }
  const current = items.indexOf(document.activeElement as HTMLButtonElement);
  if (event.key === "ArrowDown") {
    event.preventDefault();
    items[(current + 1) % items.length].focus();
  } else if (event.key === "ArrowUp") {
    event.preventDefault();
    const next =
      current < 0 ? items.length - 1 : (current - 1 + items.length) % items.length;
    items[next].focus();
  } else if (event.key === "Home") {
    event.preventDefault();
    items[0].focus();
  } else if (event.key === "End") {
    event.preventDefault();
    items[items.length - 1].focus();
  } else if (event.key === "Tab") {
    event.preventDefault();
    if (event.shiftKey) {
      items[(current - 1 + items.length) % items.length].focus();
    } else {
      items[(current + 1) % items.length].focus();
    }
  }
}

onMounted(focusFirst);
watch(() => props.menu, focusFirst, { flush: "post" });
</script>

<template>
  <div class="context-layer">
    <div
      class="context-backdrop"
      @click="emit('close')"
      @contextmenu.prevent="emit('close')"
    ></div>
    <div
      ref="menuEl"
      class="context-menu"
      role="menu"
      tabindex="-1"
      :style="{ left: `${menu.x}px`, top: `${menu.y}px` }"
      @keydown="onKeydown"
    >
      <button
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="emit('edit')"
      >
        <Icons name="edit" :size="13" />
        {{ t("task.edit") }}
      </button>
      <button
        v-if="canMoveToTomorrow"
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="emit('moveTomorrow')"
      >
        <Icons name="chevronRight" :size="13" />
        {{ t("context.moveTomorrow") }}
      </button>
      <button
        v-if="canMoveToToday"
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="emit('moveToday')"
      >
        <Icons name="arrowLeft" :size="13" />
        {{ t("context.moveToday") }}
      </button>
      <button
        v-if="canSkipToday"
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="emit('skip')"
      >
        <Icons name="skip" :size="13" />
        {{ t("context.skipToday") }}
      </button>
      <button
        v-if="canTogglePriority"
        type="button"
        role="menuitem"
        class="context-item"
        :disabled="busy"
        @click="emit('togglePriority')"
      >
        <Icons name="flag" :size="13" />
        {{
          menu.task.priority === "important"
            ? t("context.markNormal")
            : t("context.markImportant")
        }}
      </button>
      <div class="context-sep"></div>
      <button
        type="button"
        role="menuitem"
        class="context-item is-danger"
        :disabled="busy"
        @click="emit('delete')"
      >
        <Icons name="trash" :size="13" />
        {{ t("task.delete") }}
      </button>
    </div>
  </div>
</template>

<style scoped>
.context-layer {
  display: contents;
}

.context-backdrop {
  position: fixed;
  inset: 0;
  z-index: 89;
}

.context-menu {
  position: fixed;
  z-index: 90;
  display: flex;
  flex-direction: column;
  gap: 1px;
  width: 188px;
  padding: 4px;
  border: 1px solid var(--border-strong);
  border-radius: var(--radius-control);
  background: var(--bg-card);
  box-shadow: 0 10px 28px rgb(0 0 0 / 32%);
  animation: context-in 120ms var(--ease-fluent);
}

.context-item {
  display: flex;
  align-items: center;
  gap: 8px;
  min-height: 28px;
  padding: 0 8px;
  border-radius: calc(var(--radius-control) - 1px);
  color: var(--text-primary);
  font-size: 12px;
  text-align: left;
}

.context-item:hover {
  background: var(--bg-card-hover);
}

.context-item:focus-visible {
  outline: 1px solid var(--accent);
  outline-offset: -1px;
  background: var(--bg-card-hover);
}

.context-item:disabled {
  opacity: 0.45;
  cursor: default;
}

.context-item:disabled:hover {
  background: transparent;
}

.context-item.is-danger {
  color: var(--danger);
}

.context-sep {
  height: 1px;
  margin: 3px 4px;
  background: var(--border-subtle);
}

@keyframes context-in {
  from {
    opacity: 0;
    transform: translateY(-2px) scale(0.98);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}
</style>
