<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import CycleButton from './CycleButton.vue';
import { storedChoice } from '../stored';
import { plain, shortDate, type CapabilityStatus, type DeviceInfo, type PhoneApp } from '../api';

const props = defineProps<{ device: DeviceInfo; online: boolean; capability?: CapabilityStatus; query: string }>();
const emit = defineEmits<{ toggle: [key: string, enabled: boolean] }>();
/** A última lista deste telefone, para não esperar ao voltar à aba. */
const apps = defineModel<PhoneApp[] | null>('apps', { required: true });

const loading = ref(false);
const error = ref('');
const orders = { name: 'nome', installed: 'instalados', updated: 'atualizados' };
const order = storedChoice('apps-order', orders, 'name');
let request = 0;

const ready = computed(() => props.online && !!props.capability?.enabled);
const names = new Intl.Collator('pt-BR', { numeric: true, sensitivity: 'base' });
const rows = computed(() => {
  const q = plain(props.query);
  return (apps.value ?? [])
    .filter((a) => plain(a.name).includes(q))
    .sort((a, b) => when(b) - when(a) || names.compare(a.name, b.name));
});

/** Data que vale para a ordem escolhida; os mais novos vêm primeiro. */
function when(app: PhoneApp): number {
  const date = dateOf(app);
  return date ? Date.parse(date) : 0;
}
const dateOf = (app: PhoneApp) => (order.value === 'installed' ? app.installed : order.value === 'updated' ? app.updated : null);

const message = computed(() => {
  if (!props.capability) return '';
  if (!props.capability.available) return 'Atualize o syno no telefone para ver os apps dele aqui.';
  if (!props.capability.enabled) return 'Veja os apps instalados no telefone.';
  return props.online || apps.value ? '' : 'Os apps aparecem quando o telefone se conectar.';
});

async function load() {
  const current = ++request;
  loading.value = false;
  error.value = '';
  if (!ready.value) return;
  loading.value = true;
  try {
    const list = await invoke<PhoneApp[]>('list_apps', { deviceId: props.device.id });
    if (current !== request) return;
    apps.value = list;
  } catch (e) {
    if (current !== request) return;
    error.value = String(e);
  }
  loading.value = false;
}

watch([ready, () => props.device.id], load);
onMounted(load);
onUnmounted(() => { request++; });
</script>

<template>
  <main class="apps">
    <div v-if="message || error" class="notice">
      <p>{{ message || error }}</p>
      <button v-if="message && capability?.available && !capability.enabled" class="primary" @click="emit('toggle', 'PhoneApps', true)">ligar</button>
      <button v-else-if="error" class="primary" @click="load">tentar de novo</button>
    </div>
    <template v-else>
      <div class="bar">
        <p class="mono soft">{{ apps ? `${apps.length} apps em ${device.name}` : '' }}</p>
        <div class="tools">
          <CycleButton v-model="order" label="ordem" :options="orders" />
          <button class="link" :disabled="loading || !online" @click="load">{{ loading && apps ? 'atualizando…' : 'atualizar' }}</button>
        </div>
      </div>
      <p v-if="!rows.length" class="notice">{{ !apps ? 'abrindo…' : 'nada encontrado' }}</p>
      <ul v-else>
        <li v-for="a in rows" :key="a.package">
          <img v-if="a.icon" :src="a.icon" alt="" width="44" height="44" loading="lazy">
          <span v-else class="blank" aria-hidden="true"></span>
          <div>
            <p>{{ a.name }}</p>
            <p class="mono faint">{{ order === 'name' ? a.version : dateOf(a) ? shortDate(dateOf(a)!) : 'sem data' }}</p>
          </div>
        </li>
      </ul>
    </template>
  </main>
</template>

<style scoped>
.apps { min-height: 100%; display: flex; flex-direction: column; border-top: 1px solid var(--fill); }
.bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0 24px; min-height: 44px; }
.tools { display: flex; flex-wrap: wrap; gap: 0 16px; }
.link:disabled { color: var(--soft-text); }
ul { list-style: none; display: grid; grid-template-columns: repeat(auto-fill, minmax(230px, 1fr)); gap: 12px; padding: 6px 0 12px; }
li { min-width: 0; display: flex; align-items: center; gap: 14px; padding: 12px 14px; border-radius: 16px; background: var(--surface); }
img, .blank { flex: none; width: 44px; height: 44px; border-radius: 10px; }
.blank { background: var(--fill); }
li div { min-width: 0; }
li p { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.notice { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 18px; padding: 40px 0; text-align: center; font-size: 20px; font-weight: 300; letter-spacing: -0.02em; color: var(--secondary); }
.notice p { max-width: 560px; }
</style>
