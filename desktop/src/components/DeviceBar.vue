<script setup lang="ts">
import { ago, type DeviceInfo } from '../api';

defineProps<{ devices: DeviceInfo[]; selected: string | null; connected: Set<string>; now: number }>();
const emit = defineEmits<{ select: [id: string] }>();
</script>

<template>
  <div class="devices" role="group" aria-label="Aparelho">
    <button v-for="d in devices" :key="d.id" :aria-pressed="d.id === selected" :title="d.id === selected ? undefined : `Trocar para ${d.name}`" @click="emit('select', d.id)">
      <i :class="{ lit: connected.has(d.id) }" aria-hidden="true"></i>
      <b>{{ d.name }}</b>
      <span v-if="connected.has(d.id)">conectado</span>
      <span v-else-if="d.id === selected">visto {{ ago(d.last_seen, now) }}</span>
    </button>
  </div>
</template>

<style scoped>
.devices { flex: 1; min-width: 0; display: flex; gap: 24px; overflow-x: auto; scrollbar-width: none; white-space: nowrap; pointer-events: none; }
button { pointer-events: auto; flex: none; min-height: 40px; display: flex; align-items: center; gap: var(--space-2); font: 12px/18px var(--font-mono); color: var(--label); }
button:hover b, [aria-pressed='true'] b { color: var(--text); }
b { font-weight: 400; }
[aria-pressed='true'] b { font-weight: 500; }
i { width: 6px; height: 6px; border-radius: 50%; background: var(--line-strong); }
i.lit { background: var(--accent); }
</style>
