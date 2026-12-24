<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { DeviceInfo, PairingOffer } from '../api';

const emit = defineEmits<{ close: []; paired: [device: DeviceInfo]; error: [message: string] }>();

const offer = ref<PairingOffer | null>(null);
const code = ref('');
const busy = ref(false);
let timer: ReturnType<typeof setTimeout> | undefined;
let unlisten: UnlistenFn | undefined;
let closed = false;

async function renew() {
  clearTimeout(timer);
  offer.value = null;
  try {
    const next = await invoke<PairingOffer>('start_pairing');
    if (closed) return;
    offer.value = next;
    timer = setTimeout(renew, next.expires_in_secs * 1000);
  } catch (e) {
    emit('error', String(e));
  }
}

async function pair() {
  if (busy.value || code.value.length !== 6) return;
  busy.value = true;
  try {
    emit('paired', await invoke<DeviceInfo>('pair_by_code', { code: code.value }));
  } catch (e) {
    emit('error', String(e));
  } finally {
    busy.value = false;
  }
}

onMounted(async () => {
  renew();
  const stop = await listen('pairing-locked', () => {
    emit('error', 'Códigos errados demais; gerei outro');
    renew();
  });
  if (closed) stop();
  else unlisten = stop;
});

onUnmounted(() => {
  closed = true;
  clearTimeout(timer);
  unlisten?.();
  invoke('cancel_pairing').catch(() => {});
});
</script>

<template>
  <div class="scrim" @click="emit('close')"></div>
  <section class="drawer" role="dialog" aria-modal="true" aria-label="Parear dispositivo" @keydown.esc="emit('close')">
    <header>
      <h2>parear</h2>
      <button class="link" @click="emit('close')">fechar</button>
    </header>
    <div class="body">
      <div v-if="offer" class="qr" v-html="offer.qr_svg"></div>
      <div v-else class="qr empty"></div>
      <form @submit.prevent="pair">
        <p class="mono">leia o qr no telefone ou digite lá este código</p>
        <p class="code">{{ offer?.code ?? '······' }}</p>
        <label class="mono" for="codigo">ou digite aqui o código do outro dispositivo</label>
        <div class="entry">
          <input id="codigo" v-model="code" class="mono" inputmode="numeric" maxlength="6" autocomplete="off" autofocus>
          <button class="primary" :disabled="code.length !== 6 || busy">{{ busy ? 'procurando' : 'parear' }}</button>
        </div>
        <p class="mono faint">os dois precisam estar na mesma rede</p>
      </form>
    </div>
  </section>
</template>

<style scoped>
.scrim { position: fixed; inset: 0; background: var(--scrim); z-index: 10; }
.drawer {
  position: fixed; left: 50%; bottom: 0; z-index: 11; width: min(680px, 100%); max-height: 100%; overflow-y: auto;
  transform: translateX(-50%); padding: 20px 28px 32px;
  background: var(--surface); border: 1px solid var(--line); border-bottom: 0; border-radius: 24px 24px 0 0;
}
header { display: flex; align-items: center; justify-content: space-between; }
h2 { font-size: 44px; font-weight: 200; letter-spacing: -0.04em; line-height: 1.2; }
.body { display: flex; flex-wrap: wrap; gap: 28px; margin-top: 16px; }
.qr { width: 208px; height: 208px; padding: 8px; border-radius: 12px; background: var(--qr); }
.qr.empty { background: var(--raised); }
/* Desfaz o traço dos ícones, que borraria o QR. */
.qr :deep(svg) { width: 100%; height: 100%; stroke: none; }
form { flex: 1 1 280px; display: flex; flex-direction: column; gap: 10px; color: var(--secondary); }
.code { font-family: var(--font-mono); font-size: 34px; letter-spacing: 0.2em; color: var(--fg); user-select: text; }
.entry { display: flex; gap: 8px; }
.entry input {
  flex: 1; min-width: 0; height: 44px; padding: 0 14px; font-size: 16px; letter-spacing: 0.2em; color: var(--fg);
  background: var(--surface); border: 1px solid var(--line); border-radius: 12px;
}
</style>
