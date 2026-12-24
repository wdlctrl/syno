<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { type CapabilityStatus, type MediaPlayer, trackTime } from '../api';

const props = defineProps<{
  deviceId: string;
  online: boolean;
  player: MediaPlayer | null;
  /** O telefone respondeu que o recurso está desligado lá. */
  refused: boolean;
  capability?: CapabilityStatus;
}>();

const emit = defineEmits<{ toggle: [key: string, enabled: boolean]; error: [message: string] }>();

const media = computed(() => (props.online && props.capability?.enabled && !props.refused ? props.player?.media ?? null : null));

const message = computed(() => {
  if (!props.capability) return '';
  if (!props.capability.available) return 'Atualize o syno no telefone para controlar a música daqui.';
  if (!props.capability.enabled) return 'Controle daqui o que toca no telefone.';
  if (!props.online) return 'O que estiver tocando aparece quando o telefone se conectar.';
  if (props.refused) return 'Os controles de mídia estão desligados no telefone. Ligue em recursos, no app do telefone.';
  if (!props.player) return 'Aguardando o telefone.';
  if (!props.player.granted) return 'Falta dar o acesso às notificações: no app do telefone, abra ajustes e toque em dar acesso.';
  return props.player.media ? '' : 'Nada tocando no telefone.';
});

/** Posição já descontado o tempo que passou desde o aviso do telefone. */
const position = ref(0);
const volume = ref(0);
/** Enquanto a pessoa arrasta, o valor é dela, não do telefone. */
const seeking = ref(false);
let volumeHeldUntil = 0;
let base = { position: 0, at: 0 };

function tick() {
  const m = media.value;
  if (!m || seeking.value) return;
  const ahead = m.playing ? (performance.now() - base.at) * m.speed : 0;
  position.value = Math.min(base.position + ahead, m.duration ?? Infinity);
}

watch(media, (m) => {
  if (!m) return;
  base = { position: m.position, at: performance.now() };
  if (performance.now() > volumeHeldUntil) volume.value = m.volume ?? 0;
  tick();
}, { immediate: true });

let ticker: ReturnType<typeof setInterval> | undefined;
let volumeTimer: ReturnType<typeof setTimeout> | undefined;
onMounted(() => { ticker = setInterval(tick, 500); });
onUnmounted(() => {
  clearInterval(ticker);
  clearTimeout(volumeTimer);
});

async function control(command: string | Record<string, number>) {
  try {
    await invoke('control_media', { deviceId: props.deviceId, command });
  } catch (e) {
    emit('error', String(e));
  }
}

function seek() {
  base = { position: position.value, at: performance.now() };
  seeking.value = false;
  control({ Seek: Math.round(position.value) });
}

function changeVolume() {
  // O telefone responde a cada passo; sem isto o controle pularia sob o dedo.
  volumeHeldUntil = performance.now() + 1000;
  if (volumeTimer) return;
  volumeTimer = setTimeout(() => {
    volumeTimer = undefined;
    control({ Volume: volume.value });
  }, 120);
}

const filled = (value: number, max: number) => ({ '--filled': `${max ? Math.min(100, (value / max) * 100) : 0}%` });
</script>

<template>
  <section class="player" aria-label="Mídia do telefone">
    <template v-if="message">
      <h2 class="mono soft">controles de mídia</h2>
      <p class="soft message">{{ message }}</p>
      <button v-if="capability?.available && !capability.enabled" class="link now" @click="emit('toggle', 'MediaControls', true)">ligar</button>
    </template>
    <template v-else-if="media">
      <div class="track">
        <img v-if="media.artwork" :src="media.artwork" alt="" />
        <div v-else class="cover" aria-hidden="true"><svg viewBox="0 0 24 24"><path d="M9 18V6l10-2v12M9 18a2.5 2.5 0 11-5 0 2.5 2.5 0 015 0zM19 16a2.5 2.5 0 11-5 0 2.5 2.5 0 015 0z" /></svg></div>
        <div class="names">
          <p class="mono faint">{{ media.app }}</p>
          <p class="title" :title="media.title">{{ media.title }}</p>
          <p v-if="media.artist" class="soft artist" :title="media.artist">{{ media.artist }}</p>
        </div>
      </div>

      <div v-if="media.duration" class="progress">
        <input v-model.number="position" type="range" min="0" :max="media.duration" step="1000" :disabled="!media.can_seek" :style="filled(position, media.duration)" aria-label="Posição" :aria-valuetext="`${trackTime(position)} de ${trackTime(media.duration)}`" @input="seeking = true" @change="seek" />
        <p class="mono faint split"><span>{{ trackTime(position) }}</span><span>{{ trackTime(media.duration) }}</span></p>
      </div>

      <div class="controls">
        <button aria-label="Anterior" :disabled="!media.can_previous" @click="control('Previous')"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M18 6v12l-9-6zM6 6v12" /></svg></button>
        <button class="main" :aria-label="media.playing ? 'Pausar' : 'Tocar'" @click="control(media.playing ? 'Pause' : 'Play')">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="media.playing ? 'M7 5h3v14H7zM14 5h3v14h-3z' : 'M8 5l11 7-11 7z'" /></svg>
        </button>
        <button aria-label="Próxima" :disabled="!media.can_next" @click="control('Next')"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6v12l9-6zM18 6v12" /></svg></button>
        <label v-if="media.volume !== null" class="volume">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 9.5h4l5-4v13l-5-4H4zM16.5 9a4 4 0 010 6" /></svg>
          <input v-model.number="volume" type="range" min="0" max="100" :style="filled(volume, 100)" aria-label="Volume do telefone" :aria-valuetext="`${volume}%`" @input="changeVolume" />
        </label>
      </div>
    </template>
  </section>
</template>

<style scoped>
.player { flex: 1 1 280px; min-width: 0; align-self: center; }
.message { margin-top: 10px; }
.split { display: flex; justify-content: space-between; }
.track { display: flex; align-items: center; gap: 14px; }
img, .cover { flex: none; width: 76px; height: 76px; border-radius: 12px; object-fit: cover; }
.cover { display: grid; place-items: center; background: var(--raised); color: var(--label); }
.names { min-width: 0; }
.names p { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.title { font-size: 18px; font-weight: 500; }
.artist { font-size: 14px; }
.progress { margin-top: 8px; }

.controls { display: flex; align-items: center; gap: 4px; margin-top: 6px; }
.controls button { flex: none; width: 44px; height: 44px; display: grid; place-items: center; border-radius: 50%; color: var(--fg); }
.controls button:first-child { margin-left: -11px; }
.controls button:not(:disabled):hover { background: var(--raised); }
.controls button:disabled { color: var(--faint); }
.controls button svg { fill: currentColor; stroke-linejoin: round; }
.controls .main { background: var(--fg); color: var(--bg); }
.controls .main:not(:disabled):hover { background: var(--text); }
.volume { flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; margin-left: 12px; color: var(--label); }
.volume svg { flex: none; width: 18px; height: 18px; }

/* A área de toque é bem mais alta que a linha. */
input[type='range'] { appearance: none; display: block; width: 100%; min-width: 0; height: 24px; background: none; cursor: pointer; }
input[type='range']:disabled { cursor: default; }
input[type='range']::-webkit-slider-runnable-track { height: 3px; border-radius: 2px; background: linear-gradient(to right, var(--fg) var(--filled), var(--line) var(--filled)); }
input[type='range']::-webkit-slider-thumb { appearance: none; width: 12px; height: 12px; margin-top: -4.5px; border-radius: 50%; background: var(--fg); }
input[type='range']:disabled::-webkit-slider-thumb { visibility: hidden; }
</style>
