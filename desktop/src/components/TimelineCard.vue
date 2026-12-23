<script setup lang="ts">
import { computed, ref } from 'vue';
import { clock, dayLabel, describeEntry, type TimelineEntry } from '../api';

const PAGE = 15;

const props = defineProps<{ entries: TimelineEntry[]; nameOf: (id: string) => string; now: number }>();
const emit = defineEmits<{ clear: [] }>();

const shown = ref(PAGE);
const confirming = ref(false);

const days = computed(() => {
  const groups: { label: string; rows: { time: string; what: string; info: string }[] }[] = [];
  for (const e of props.entries.slice(0, shown.value)) {
    const label = dayLabel(e.time, props.now);
    if (groups[groups.length - 1]?.label !== label) groups.push({ label, rows: [] });
    groups[groups.length - 1].rows.push({ time: clock(e.time), ...describeEntry(e, props.nameOf(e.device_id)) });
  }
  return groups;
});

function clear() {
  if (confirming.value) {
    emit('clear');
    shown.value = PAGE;
  }
  confirming.value = !confirming.value;
}
</script>

<template>
  <section class="card" aria-label="Linha do tempo">
    <div class="title">
      <h2 class="mono soft">linha do tempo</h2>
      <button v-if="entries.length" class="link" :class="{ danger: confirming }" @click="clear" @blur="confirming = false">{{ confirming ? 'confirmar' : 'limpar' }}</button>
    </div>
    <template v-for="day in days" :key="day.label">
      <h3 class="mono soft">{{ day.label }}</h3>
      <ol>
        <li v-for="(row, i) in day.rows" :key="i"><time class="mono">{{ row.time }}</time><div><p>{{ row.what }}</p><p class="info">{{ row.info }}</p></div></li>
      </ol>
    </template>
    <button v-if="entries.length > shown" class="link" @click="shown += PAGE">ver mais</button>
    <p v-if="!entries.length" class="none">nada por enquanto</p>
  </section>
</template>

<style scoped>
.card { padding: 16px 20px; border-radius: 16px; background: var(--surface); }
.title { margin: -12px 0; display: flex; align-items: center; justify-content: space-between; gap: 12px; }
h3 { margin-top: 20px; font-weight: 400; }
ol { list-style: none; }
li { display: flex; gap: 14px; padding: 10px 0; }
time { flex: none; width: 40px; padding-top: 2px; color: var(--soft-text); }
li p { overflow-wrap: anywhere; }
.info { font-size: 13px; color: var(--secondary); }
.none { margin-top: 20px; font-size: 20px; font-weight: 300; letter-spacing: -0.02em; color: var(--muted); }
</style>
