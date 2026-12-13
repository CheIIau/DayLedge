<script setup lang="ts">
const props = withDefaults(
  defineProps<{
    checked: boolean;
    label: string;
    disabled?: boolean;
  }>(),
  { disabled: false },
);

const emit = defineEmits<{ toggle: [] }>();

function toggle(): void {
  if (!props.disabled) emit("toggle");
}
</script>

<template>
  <button
    type="button"
    role="switch"
    class="switch"
    :class="{ 'is-on': checked }"
    :aria-checked="checked"
    :aria-label="label"
    :disabled="disabled"
    @click="toggle"
  >
    <span class="knob" />
  </button>
</template>

<style scoped>
.switch {
  position: relative;
  width: 36px;
  height: 20px;
  flex: 0 0 auto;
  border-radius: 999px;
  border: 1px solid var(--border-strong);
  background: var(--bg-card-active);
  transition: background-color 150ms var(--ease-fluent),
    border-color 150ms var(--ease-fluent);
}

.switch:hover {
  border-color: var(--text-tertiary);
}

.switch.is-on {
  background: var(--accent);
  border-color: transparent;
}

.knob {
  position: absolute;
  top: 3px;
  left: 3px;
  width: 12px;
  height: 12px;
  border-radius: 50%;
  background: var(--text-secondary);
  transition: transform 150ms var(--ease-fluent), background-color 150ms var(--ease-fluent);
}

.switch.is-on .knob {
  transform: translateX(16px);
  background: var(--accent-text);
}

.switch:disabled {
  opacity: 0.45;
}
</style>
