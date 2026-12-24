<script setup lang="ts" generic="T extends string">
/** `Options` do merum: de dois a quatro valores curtos, todos à vista. */
defineProps<{ label: string; options: Record<T, string> }>();
const choice = defineModel<T>({ required: true });
</script>

<template>
  <div role="radiogroup" :aria-label="label">
    <button v-for="(name, key) in options" :key="key" role="radio" :aria-checked="choice === key" @click="choice = key">{{ name }}</button>
  </div>
</template>

<style scoped>
div { display: flex; gap: 6px; }
button { flex: 1; min-height: var(--touch); padding: 0 8px; border: 1px solid var(--line); border-radius: var(--radius); font-size: 14px; color: var(--secondary); }
button[aria-checked='true'] { background: var(--text); border-color: var(--text); color: var(--bg); font-weight: 500; }
</style>
