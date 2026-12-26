<script setup lang="ts">
import { computed } from 'vue';
import type { DeviceStatus, Peripheral } from '../api';

const props = defineProps<{ status: DeviceStatus | null; online: boolean }>();

const kinds: Record<string, string> = {
  headphones: 'fone', speaker: 'caixa de som', car: 'carro', audio: 'som', watch: 'relógio', keyboard: 'teclado', mouse: 'mouse',
  gamepad: 'controle', storage: 'armazenamento', camera: 'câmera', printer: 'impressora', hub: 'adaptador', computer: 'computador', phone: 'telefone',
};
const connections: Record<string, string> = { bluetooth: 'bluetooth', usb: 'usb', cable: 'com fio' };

const items = computed(() => (props.online && props.status?.peripherals?.items) || []);
const message = computed(() => {
  if (!props.online) return 'Aparecem quando o telefone se conectar.';
  if (!props.status) return 'Aguardando o telefone.';
  if (!props.status.peripherals) return 'Atualize o syno no telefone para ver fones, relógios e o que estiver no cabo.';
  if (!props.status.peripherals.bluetooth_granted) return 'Para ver o que está no Bluetooth, abra ajustes no app do telefone e dê o acesso.';
  return items.value.length ? '' : 'Nada conectado.';
});

const describe = (p: Peripheral) => [kinds[p.kind], connections[p.connection]].filter(Boolean).join(' · ');
</script>

<template>
  <section class="card" aria-label="Conectados ao telefone">
    <h2 class="mono soft">conectados ao telefone</h2>
    <ul v-if="items.length">
      <li v-for="(p, i) in items" :key="i">
        <div>
          <p class="name">{{ p.name }}</p>
          <p class="mono soft">{{ describe(p) }}</p>
        </div>
        <span v-if="p.battery !== null" class="mono" :class="{ low: p.battery <= 20 }" :aria-label="`Bateria em ${p.battery}%`">{{ p.battery }}%</span>
      </li>
    </ul>
    <p v-if="message" class="soft message">{{ message }}</p>
  </section>
</template>

<style scoped>
.card { padding: 16px 20px; border-radius: 16px; background: var(--surface); }
ul { list-style: none; margin-top: 4px; }
li { display: flex; align-items: center; gap: 16px; padding: 8px 0; }
li > div { flex: 1; min-width: 0; }
.name { overflow-wrap: anywhere; }
.low { color: var(--danger); }
.message { margin-top: 10px; }
</style>
