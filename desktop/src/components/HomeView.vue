<script setup lang="ts">
import { computed } from 'vue';
import MediaPlayer from './MediaPlayer.vue';
import NotificationsCard from './NotificationsCard.vue';
import PeripheralsCard from './PeripheralsCard.vue';
import ShelfCard from './ShelfCard.vue';
import TimelineCard from './TimelineCard.vue';
import {
  celsius, memoryGb, storageGb, wifiLabel,
  type CapabilityStatus, type DeviceInfo, type DeviceStatus, type MediaPlayer as Player, type PhoneControls, type PhoneNotifications, type ShelfItem, type TimelineEntry,
} from '../api';

const props = defineProps<{
  device: DeviceInfo;
  online: boolean;
  seen: string;
  status: DeviceStatus | null;
  /** Recursos que o telefone respondeu estarem desligados lá. */
  refused: string[];
  capabilities: Record<string, CapabilityStatus>;
  timeline: TimelineEntry[];
  shelf: ShelfItem[];
  nameOf: (id: string) => string;
  notifications: PhoneNotifications | null;
  player: Player | null;
  controls: PhoneControls | null;
  ringing: boolean;
  now: number;
}>();

const emit = defineEmits<{ clearTimeline: []; sendCopied: []; sendFiles: []; toggle: [key: string, enabled: boolean]; error: [message: string]; notify: [message: string, error?: boolean]; ring: [on: boolean]; control: [change: { Silent: boolean } | { Torch: boolean }] }>();

const usedPercent = computed(() => {
  const s = props.status;
  return s && s.storage_total ? Math.round((1 - s.storage_free / s.storage_total) * 100) : 0;
});

const batteryText = computed(() => {
  if (!props.online) return 'última leitura';
  if (props.status?.charging) return 'carregando';
  return props.status?.power_saver ? 'economia' : 'na bateria';
});

const batteryColor = computed(() => {
  if (!props.online) return 'var(--line)';
  return props.status!.battery_level <= 20 && !props.status!.charging ? 'var(--charge-low)' : 'var(--charge)';
});

const battery = computed(() => props.capabilities.Battery);
const missing = computed(() => {
  if (!battery.value) return '';
  if (!battery.value.available) return 'Atualize o syno no telefone para ver bateria e armazenamento.';
  if (!battery.value.enabled) return 'O estado do telefone está desligado neste computador.';
  if (props.refused.includes('Battery')) return 'O estado do telefone está desligado lá. Ligue em recursos, no app do telefone.';
  return props.online ? 'Aguardando o telefone enviar o estado.' : 'O estado aparece quando o telefone se conectar.';
});

const canSend = computed(() => props.online && (!!props.capabilities.ClipboardText?.enabled || !!props.capabilities.ClipboardImage?.enabled));

const files = computed(() => props.capabilities.FileTransfer);
const filesHint = computed(() => {
  if (!files.value) return '';
  if (!files.value.available) return 'atualize o telefone';
  return files.value.enabled ? '' : 'ligar';
});
const filesReady = computed(() => !!files.value?.available && (props.online || !files.value.enabled));

function filesClicked() {
  if (files.value?.enabled) emit('sendFiles');
  else emit('toggle', 'FileTransfer', true);
}

const shortcuts = [
  { label: 'Espelhar tela', icon: 'M3 5h18v11H3zM8 20h8M12 16v4' },
];

const find = computed(() => props.capabilities.FindDevice);
const findHint = computed(() => {
  if (!find.value) return '';
  if (!find.value.available) return 'atualize o telefone';
  if (!find.value.enabled) return 'ligar';
  return props.ringing ? 'tocando' : '';
});

function findClicked() {
  if (find.value?.enabled) emit('ring', !props.ringing);
  else emit('toggle', 'FindDevice', true);
}

const controlling = computed(() => props.capabilities.PhoneControls);
const controlsMessage = computed(() => {
  if (!controlling.value) return '';
  if (!controlling.value.available) return 'Atualize o syno no telefone para usar silêncio e lanterna daqui.';
  if (!controlling.value.enabled) return 'Silêncio e lanterna do telefone.';
  if (props.refused.includes('PhoneControls')) return 'Os controles estão desligados no telefone. Ligue em recursos, no app do telefone.';
  if (props.online && props.controls?.silent === null) return 'Para usar o silêncio, abra ajustes no app do telefone e dê o acesso.';
  return '';
});
</script>

<template>
  <main class="home">
    <div class="main-column">
      <section class="card phone-card" aria-label="Telefone">
        <div class="phone-side">
          <div v-if="status" class="phone" :class="{ dim: !online }" role="img" :aria-label="`Bateria em ${status.battery_level}%, ${batteryText}`">
            <div class="charge" :style="{ height: `${status.battery_level}%`, background: batteryColor }"></div>
            <div class="reading"><b>{{ status.battery_level }}%</b><span class="mono">{{ batteryText }}</span></div>
          </div>
          <div v-else class="phone" aria-hidden="true"></div>

          <div class="facts">
            <div>
              <h1>{{ device.name }}</h1>
              <p class="mono" :class="online ? 'on' : 'soft'">{{ online ? 'conectado' : `visto ${seen}` }}</p>
            </div>
            <template v-if="status">
              <div :class="{ dim: !online }">
                <div class="bar" role="img" :aria-label="`Armazenamento: ${usedPercent}% usado`"><div :style="{ width: `${usedPercent}%` }"></div></div>
                <p class="mono split"><span class="soft">{{ storageGb(status.storage_total - status.storage_free) }} usados</span><span>{{ storageGb(status.storage_free) }} livres</span></p>
              </div>
              <p class="mono soft lines" :class="{ dim: !online }">
                <span>{{ wifiLabel(status.wifi_dbm) }}</span>
                <span>memória {{ memoryGb(status.memory_total - status.memory_free) }} de {{ memoryGb(status.memory_total) }} GB</span>
                <span><template v-if="status.temperature_celsius !== null">{{ celsius(status.temperature_celsius) }}, </template>{{ device.os_version.toLowerCase() }}</span>
              </p>
            </template>
            <div v-else>
              <p class="soft">{{ missing }}</p>
              <button v-if="battery?.available && !battery.enabled" class="link now" @click="emit('toggle', 'Battery', true)">ligar</button>
            </div>
          </div>
        </div>
        <MediaPlayer
          :device-id="device.id"
          :online="online"
          :player="player"
          :refused="refused.includes('MediaControls')"
          :capability="capabilities.MediaControls"
          @toggle="(key, enabled) => emit('toggle', key, enabled)"
          @error="emit('error', $event)"
        />
      </section>

      <div class="shortcuts" role="group" aria-label="Atalhos">
        <button class="shortcut send" :disabled="!canSend" @click="emit('sendCopied')">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 4h6v3H9zM15 5h3v16H6V5h3M12 17v-6M9.5 13.5L12 11l2.5 2.5" /></svg>
          Enviar o que copiei
        </button>
        <button class="shortcut" :disabled="!filesReady" @click="filesClicked">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14 3H6v18h12V7zM14 3v4h4M12 17v-6M9.5 13.5L12 11l2.5 2.5" /></svg>
          <span>Enviar arquivos<small v-if="filesHint" class="mono" :class="{ on: filesHint === 'ligar' }">{{ filesHint }}</small></span>
        </button>
        <button class="shortcut" :class="{ ringing }" :disabled="!find?.available || (!online && find.enabled)" @click="findClicked">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 10a6 6 0 0112 0v5l2 2H4l2-2zM10 20h4" /></svg>
          <span>{{ ringing ? 'Parar de tocar' : 'Tocar telefone' }}<small v-if="findHint" class="mono" :class="{ on: findHint === 'ligar' }">{{ findHint }}</small></span>
        </button>
        <button v-for="s in shortcuts" :key="s.label" class="shortcut" disabled>
          <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="s.icon" /></svg>
          <span>{{ s.label }}<small class="mono">em breve</small></span>
        </button>
      </div>

      <NotificationsCard
        :key="device.id"
        :device-id="device.id"
        :online="online"
        :list="notifications"
        :refused="refused.includes('Notifications')"
        :capabilities="capabilities"
        :now="now"
        @toggle="(key, enabled) => emit('toggle', key, enabled)"
        @error="emit('error', $event)"
      />
    </div>

    <div class="side-column">
      <section class="card">
        <h2 class="mono soft">controles do telefone</h2>
        <div v-if="controlling?.enabled" class="controls">
          <button :disabled="!online || controls?.silent == null" :aria-pressed="!!controls?.silent" @click="emit('control', { Silent: !controls!.silent })">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M20 14A8 8 0 1110 4a6.5 6.5 0 0010 10z" /></svg>silêncio
          </button>
          <button :disabled="!online || controls?.torch == null" :aria-pressed="!!controls?.torch" @click="emit('control', { Torch: !controls!.torch })">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 3h10v4l-2 4v10H9V11L7 7zM7 7h10M12 13v2" /></svg>lanterna
          </button>
        </div>
        <p v-if="controlsMessage" class="soft controls-message">{{ controlsMessage }}</p>
        <button v-if="controlling?.available && !controlling.enabled" class="link now" @click="emit('toggle', 'PhoneControls', true)">ligar</button>
      </section>
      <PeripheralsCard v-if="battery?.enabled && !refused.includes('Battery')" :status="status" :online="online" />
      <ShelfCard :items="shelf" :capability="capabilities.Shelf" :now="now" @toggle="(key, enabled) => emit('toggle', key, enabled)" @notify="(message, error) => emit('notify', message, error)" />
      <TimelineCard class="grow" :entries="timeline" :name-of="nameOf" :now="now" @clear="emit('clearTimeline')" />
    </div>
  </main>
</template>

<style scoped>
/* Misturado ao fundo, para o texto em `fg` continuar legível por cima. */
.home { --charge: color-mix(in srgb, var(--accent) 80%, var(--bg)); --charge-low: color-mix(in srgb, var(--danger) 55%, var(--bg)); display: flex; flex-wrap: wrap; gap: 16px; min-height: 100%; }
.main-column, .side-column { min-width: 0; display: flex; flex-direction: column; gap: 16px; }
.main-column { flex: 2 1 560px; }
.side-column { flex: 1 1 330px; }
.card { padding: 16px 20px; border-radius: 16px; background: var(--surface); }
.grow { flex: 1; }
.dim { opacity: 0.55; }
.split { display: flex; justify-content: space-between; gap: 12px; }

.phone-card { display: flex; flex-wrap: wrap; gap: 24px 32px; padding: 20px; }
.phone-side { flex: 1 1 320px; min-width: 0; display: flex; align-items: center; gap: 20px; }
.phone { position: relative; flex: none; width: 98px; height: 196px; border: 1px solid var(--line-strong); border-radius: 18px; background: var(--bg); overflow: hidden; }
.charge { position: absolute; inset: auto 0 0; transition: height 0.4s ease; }
.reading { position: absolute; left: 12px; right: 4px; bottom: 14px; }
.reading b { display: block; font-size: 32px; font-weight: 200; letter-spacing: -0.04em; line-height: 1; }
.reading span { display: block; margin-top: 6px; font-size: 11px; }
.facts { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 14px; }
h1 { font-size: 32px; font-weight: 200; letter-spacing: -0.04em; line-height: 1.1; overflow-wrap: anywhere; }
h1 + p { margin-top: 6px; }
.bar { height: 3px; margin-bottom: 10px; border-radius: 2px; background: var(--line); }
.bar div { height: 100%; border-radius: 2px; background: var(--fg); }
.lines span { display: block; line-height: 1.7; }

.shortcuts { display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 16px; }
.shortcut { min-height: 104px; padding: 14px 16px; border-radius: 16px; background: var(--raised); display: flex; flex-direction: column; align-items: flex-start; justify-content: space-between; text-align: left; font-weight: 500; }
.shortcut:disabled { color: var(--secondary); }
.shortcut.send { background: var(--fg); color: var(--bg); }
.shortcut.send:disabled { background: var(--raised); color: var(--faint); }

.shortcut small { display: block; margin-top: 2px; font-weight: 400; color: var(--label); }
.shortcut small.on { color: var(--accent-text); }

.controls { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; margin-top: 12px; }
.controls button { min-height: 68px; padding: 10px 14px; border-radius: 12px; background: var(--raised); color: var(--text); display: flex; flex-direction: column; align-items: flex-start; justify-content: space-between; font: 12px var(--font-mono); }
.controls button:disabled { color: var(--label); }
.controls button[aria-pressed='true'], .shortcut.ringing { background: var(--accent); color: var(--on-accent); }
.shortcut.ringing small { color: var(--on-accent); }
.controls-message { margin-top: 10px; }
</style>
