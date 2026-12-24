<script setup lang="ts" generic="T extends string">
defineProps<{ label: string; options: Record<T, string> }>();
const choice = defineModel<T>({ required: true });
</script>

<template>
  <div role="group" :aria-label="label">
    <button v-for="(name, key) in options" :key="key" :aria-pressed="choice === key" @click="choice = key">{{ name }}</button>
  </div>
</template>

<style scoped>
div { display: flex; }
button { min-height: 44px; padding: 0 8px; font: 12px var(--font-mono); color: var(--soft-text); }
button:hover { color: var(--fg); }
button[aria-pressed='true'] { color: var(--fg); }
</style>
