<script setup lang="ts">
import { computed } from 'vue';
import MediaPlayer from './MediaPlayer.vue';
import NotificationsCard from './NotificationsCard.vue';
import {
  celsius, memoryGb, storageGb, wifiLabel,
  type CapabilityStatus, type DeviceInfo, type DeviceStatus, type MediaPlayer as Player, type PhoneNotifications, type TimelineEntry,
} from '../api';

const props = defineProps<{
  device: DeviceInfo;
  online: boolean;
  seen: string;
  status: DeviceStatus | null;
  /** O telefone respondeu que o recurso está desligado lá. */
  refused: boolean;
  capabilities: Record<string, CapabilityStatus>;
  timeline: TimelineEntry[];
  notifications: PhoneNotifications | null;
  notificationsRefused: boolean;
  player: Player | null;
  playerRefused: boolean;
  now: number;
}>();

const emit = defineEmits<{ sendText: []; sendFiles: []; toggle: [key: string, enabled: boolean]; error: [message: string] }>();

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
  if (!props.online) return 'var(--border)';
  return props.status!.battery_level <= 20 && !props.status!.charging ? '#991b1b' : '#cc4400';
});

const battery = computed(() => props.capabilities.Battery);
const missing = computed(() => {
  if (!battery.value) return '';
  if (!battery.value.available) return 'Atualize o syno no telefone para ver bateria e armazenamento.';
  if (!battery.value.enabled) return 'O estado do telefone está desligado neste computador.';
  if (props.refused) return 'O estado do telefone está desligado lá. Ligue em recursos, no app do telefone.';
  return props.online ? 'Aguardando o telefone enviar o estado.' : 'O estado aparece quando o telefone se conectar.';
});

const canSend = computed(() => props.online && !!props.capabilities.ClipboardText?.enabled);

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
  { label: 'Tocar telefone', icon: 'M6 10a6 6 0 0112 0v5l2 2H4l2-2zM10 20h4' },
];

const controls = [
  { label: 'silêncio', icon: 'M20 14A8 8 0 1110 4a6.5 6.5 0 0010 10z' },
  { label: 'luz', icon: 'M7 3h10v4l-2 4v10H9V11L7 7zM7 7h10M12 13v2' },
  { label: 'wi-fi', icon: 'M3 9a13 13 0 0118 0M6 12.5a8.5 8.5 0 0112 0M9 16a4 4 0 016 0M12 19.5v.01' },
  { label: 'bt', icon: 'M7 7l10 10-5 4V3l5 4L7 17' },
  { label: 'hotspot', icon: 'M12 12v.01M8.5 15.5a5 5 0 117 0M5.5 18.5a9 9 0 1113 0' },
];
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
              <button v-if="battery?.available && !battery.enabled" class="link" @click="emit('toggle', 'Battery', true)">ligar</button>
            </div>
          </div>
        </div>
        <MediaPlayer
          :device-id="device.id"
          :online="online"
          :player="player"
          :refused="playerRefused"
          :capability="capabilities.MediaControls"
          @toggle="(key, enabled) => emit('toggle', key, enabled)"
          @error="emit('error', $event)"
        />
      </section>

      <div class="shortcuts" role="group" aria-label="Atalhos">
        <button class="shortcut send" :disabled="!canSend" @click="emit('sendText')">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M9 4h6v3H9zM15 5h3v16H6V5h3M12 17v-6M9.5 13.5L12 11l2.5 2.5" /></svg>
          Enviar texto copiado
        </button>
        <button class="shortcut" :disabled="!filesReady" @click="filesClicked">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14 3H6v18h12V7zM14 3v4h4M12 17v-6M9.5 13.5L12 11l2.5 2.5" /></svg>
          <span>Enviar arquivos<small v-if="filesHint" class="mono" :class="{ on: filesHint === 'ligar' }">{{ filesHint }}</small></span>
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
        :refused="notificationsRefused"
        :capabilities="capabilities"
        :now="now"
        @toggle="(key, enabled) => emit('toggle', key, enabled)"
        @error="emit('error', $event)"
      />
    </div>

    <div class="side-column">
      <section class="card">
        <h2 class="mono soft split"><span>controles do telefone</span><span>em breve</span></h2>
        <div class="controls">
          <button v-for="c in controls" :key="c.label" disabled><svg viewBox="0 0 24 24" aria-hidden="true"><path :d="c.icon" /></svg>{{ c.label }}</button>
        </div>
      </section>
      <section class="card grow">
        <h2 class="mono soft">linha do tempo</h2>
        <ol v-if="timeline.length">
          <li v-for="(e, i) in timeline" :key="i"><time class="mono">{{ e.time }}</time><div><p>{{ e.what }}</p><p class="info">{{ e.info }}</p></div></li>
        </ol>
        <p v-else class="soon">nada desde que o app abriu</p>
      </section>
    </div>
  </main>
</template>

<style scoped>
.home { display: flex; flex-wrap: wrap; gap: 16px; min-height: 100%; }
.main-column, .side-column { min-width: 0; display: flex; flex-direction: column; gap: 16px; }
.main-column { flex: 2 1 560px; }
.side-column { flex: 1 1 330px; }
.card { padding: 16px 20px; border-radius: 16px; background: var(--surface); }
.grow { flex: 1; }
.soon { margin-top: 10px; font-size: 20px; font-weight: 300; letter-spacing: -0.02em; color: var(--muted); }
.dim { opacity: 0.55; }
.split { display: flex; justify-content: space-between; gap: 12px; }

.phone-card { display: flex; flex-wrap: wrap; gap: 24px 32px; padding: 20px; }
.phone-side { flex: 1 1 320px; min-width: 0; display: flex; align-items: center; gap: 20px; }
.phone { position: relative; flex: none; width: 98px; height: 196px; border: 1px solid var(--border-strong); border-radius: 18px; background: #000; overflow: hidden; }
.charge { position: absolute; inset: auto 0 0; transition: height 0.4s ease; }
.reading { position: absolute; left: 12px; right: 4px; bottom: 14px; }
.reading b { display: block; font-size: 32px; font-weight: 200; letter-spacing: -0.04em; line-height: 1; }
.reading span { display: block; margin-top: 6px; font-size: 11px; }
.facts { flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 14px; }
h1 { font-size: 32px; font-weight: 200; letter-spacing: -0.04em; line-height: 1.1; overflow-wrap: anywhere; }
h1 + p { margin-top: 6px; }
.bar { height: 3px; margin-bottom: 10px; border-radius: 2px; background: var(--border); }
.bar div { height: 100%; border-radius: 2px; background: var(--fg); }
.lines span { display: block; line-height: 1.7; }

.shortcuts { display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 16px; }
.shortcut { min-height: 104px; padding: 14px 16px; border-radius: 16px; background: var(--fill); display: flex; flex-direction: column; align-items: flex-start; justify-content: space-between; text-align: left; font-weight: 500; }
.shortcut:disabled { color: var(--secondary); }
.shortcut.send { background: var(--fg); color: #000; }
.shortcut.send:disabled { opacity: 0.4; }

.shortcut small { display: block; margin-top: 2px; font-weight: 400; color: var(--soft-text); }
.shortcut small.on { color: var(--accent-text); }

.controls { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 8px; margin-top: 12px; }
.controls button { min-height: 68px; padding: 8px 2px; border-radius: 12px; background: var(--fill); color: var(--soft-text); display: flex; flex-direction: column; align-items: center; justify-content: space-between; font: 11px var(--font-mono); }

ol { list-style: none; }
li { display: flex; gap: 14px; padding: 10px 0; }
time { flex: none; width: 40px; padding-top: 2px; color: var(--soft-text); }
li p { overflow-wrap: anywhere; }
.info { font-size: 13px; color: var(--secondary); }
</style>
