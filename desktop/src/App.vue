<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import AppsView from './components/AppsView.vue';
import DeviceBar from './components/DeviceBar.vue';
import OptionPicker from './components/OptionPicker.vue';
import FilesView from './components/FilesView.vue';
import HomeView from './components/HomeView.vue';
import PairingDrawer from './components/PairingDrawer.vue';
import { theme, themes } from './theme';
import {
  ago, capabilityGroups, capabilityLabel, plain,
  type CapabilityStatus, type DeviceInfo, type DeviceStatus, type MediaPlayer, type PhoneApp, type ShelfItem, type SyncedFolder, type PhoneControls, type PhoneNotifications, type TimelineEntry, type Transfer,
} from './api';

const tabs = ['início', 'mensagens', 'recursos', 'arquivos', 'apps', 'ajustes'] as const;
type Tab = (typeof tabs)[number];

const tab = ref<Tab>('início');
const query = ref('');
const devices = ref<DeviceInfo[]>([]);
const selectedId = ref<string | null>(null);
const connected = ref(new Set<string>());
const capabilities = ref<Record<string, CapabilityStatus>>({});
const statuses = ref<Record<string, DeviceStatus>>({});
/** Recursos que o telefone respondeu estarem desligados lá, como `id:Battery`. */
const refused = ref(new Set<string>());
const notifications = ref<Record<string, PhoneNotifications>>({});
const players = ref<Record<string, MediaPlayer>>({});
const controls = ref<Record<string, PhoneControls>>({});
const ringing = ref(new Set<string>());
const timeline = ref<TimelineEntry[]>([]);
const transfers = ref<Transfer[]>([]);
/** Pasta aberta em cada telefone. */
const folders = ref<Record<string, string>>({});
const shelf = ref<ShelfItem[]>([]);
const synced = ref<SyncedFolder[]>([]);
const apps = ref<Record<string, PhoneApp[] | null>>({});
const pairing = ref(false);
/** `null`: não dá para ligar nesta versão. */
const autostart = ref<boolean | null>(null);
const removing = ref<string | null>(null);
const toast = ref<{ message: string; error: boolean } | null>(null);
const now = ref(Date.now());
const nav = ref<HTMLElement | null>(null);

const selected = computed(() => devices.value.find((d) => d.id === selectedId.value) ?? null);
const online = computed(() => !!selected.value && connected.value.has(selected.value.id));
const nameOf = (id: string) => devices.value.find((d) => d.id === id)?.name ?? 'dispositivo';

const refusedHere = computed(() =>
  Object.keys(capabilities.value).filter((key) => refused.value.has(`${selectedId.value}:${key}`)));

const filterLabel = computed(() => ({ arquivos: 'filtrar esta pasta', apps: 'filtrar apps' } as Partial<Record<Tab, string>>)[tab.value] ?? 'filtrar recursos');
const showList = computed(() => tab.value === 'recursos' || (tab.value === 'início' && !!plain(query.value)));

/** Os que já funcionam vêm juntos, como no telefone; o resto fica por categoria. */
const groups = computed(() => {
  const q = plain(query.value);
  const all = capabilityGroups.map((g) => ({
    name: g.name,
    rows: Object.entries(g.items)
      .filter(([, label]) => plain(label).includes(q))
      .map(([key, label]) => ({ key, label, ...describe(capabilities.value[key]) })),
  }));
  return [
    { name: 'disponíveis', wide: true, rows: all.flatMap((g) => g.rows.filter((r) => r.ready)) },
    ...all.map((g) => ({ name: g.name, wide: false, rows: g.rows.filter((r) => !r.ready) })),
  ].filter((g) => g.rows.length);
});

const enabledCount = computed(() => Object.values(capabilities.value).filter((c) => c.enabled).length);

function describe(status?: CapabilityStatus): { on: boolean; ready: boolean; state: string } {
  if (!status?.implemented) return { on: false, ready: false, state: 'em breve' };
  if (!status.available) return { on: false, ready: false, state: 'falta no telefone' };
  return { on: status.enabled, ready: true, state: status.enabled ? 'ligado' : 'desligado' };
}

let toastTimer: ReturnType<typeof setTimeout> | undefined;
function notify(message: string, error = false) {
  clearTimeout(toastTimer);
  toast.value = { message, error };
  toastTimer = setTimeout(() => { toast.value = null; }, 4000);
}

async function loadDevices() {
  try {
    devices.value = await invoke<DeviceInfo[]>('get_paired_devices');
    if (!selected.value && devices.value.some((d) => d.id === localStorage.getItem('device'))) selectedId.value = localStorage.getItem('device');
    if (!selected.value) {
      const first = devices.value.find((d) => connected.value.has(d.id)) ?? devices.value[0];
      selectedId.value = first?.id ?? null;
    }
    await loadSelected();
  } catch (e) {
    notify(String(e), true);
  }
}

async function loadSelected() {
  const deviceId = selectedId.value;
  if (!deviceId) {
    capabilities.value = {};
    return;
  }
  const [status, snapshot, list, player] = await Promise.all([
    invoke<Record<string, CapabilityStatus>>('get_capability_status', { deviceId }),
    invoke<DeviceStatus | null>('get_device_status', { deviceId }),
    invoke<PhoneNotifications | null>('get_notifications', { deviceId }),
    invoke<MediaPlayer | null>('get_media', { deviceId }),
  ]);
  if (selectedId.value !== deviceId) return;
  capabilities.value = status;
  if (snapshot) statuses.value[deviceId] = snapshot;
  if (list) notifications.value[deviceId] = list;
  if (player) players.value[deviceId] = player;
  // Estes o backend não guarda: valem só enquanto o telefone está por perto.
  if (status.PhoneControls?.enabled && connected.value.has(deviceId) && !controls.value[deviceId]) {
    await invoke('request_phone_controls', { deviceId });
  }
}

async function select(id: string) {
  if (id === selectedId.value) return;
  selectedId.value = id;
  localStorage.setItem('device', id);
  capabilities.value = {};
  await loadSelected().catch((e) => notify(String(e), true));
}

async function toggle(key: string, enabled: boolean) {
  const deviceId = selectedId.value;
  if (!deviceId) return;
  try {
    await invoke('toggle_feature', { deviceId, capability: key, enabled });
    refused.value.delete(`${deviceId}:${key}`);
    if (key === 'Battery') {
      if (!enabled) delete statuses.value[deviceId];
      else if (connected.value.has(deviceId)) await invoke('request_device_status', { deviceId });
    }
    if (key === 'Notifications') {
      if (!enabled) delete notifications.value[deviceId];
      else if (connected.value.has(deviceId)) await invoke('request_notifications', { deviceId });
    }
    if (key === 'PhoneControls' && !enabled) delete controls.value[deviceId];
    if (key === 'MediaControls') {
      if (!enabled) delete players.value[deviceId];
      else if (connected.value.has(deviceId)) await invoke('request_media', { deviceId });
    }
    notify(`${capabilityLabel(key)}: ${enabled ? 'ligado' : 'desligado'}`);
  } catch (e) {
    notify(String(e), true);
  }
  await loadSelected().catch(() => {});
}

async function ring(on: boolean) {
  try {
    await invoke('ring_phone', { deviceId: selectedId.value, ring: on });
  } catch (e) {
    notify(String(e), true);
  }
}

async function control(change: { Silent: boolean } | { Torch: boolean }) {
  try {
    await invoke('set_phone_control', { deviceId: selectedId.value, control: change });
  } catch (e) {
    notify(String(e), true);
  }
}

async function sendCopied() {
  const device = selected.value;
  if (!device) return;
  try {
    const kind = await invoke<'text' | 'image'>('send_clipboard', { deviceId: device.id });
    notify(kind === 'image' ? 'Imagem enviada' : 'Texto enviado');
  } catch (e) {
    notify(`Não foi possível enviar: ${e}`, true);
  }
}

async function sendFiles() {
  const device = selected.value;
  if (!device) return;
  try {
    const count = await invoke<number>('send_files', { deviceId: device.id });
    if (count) notify(count === 1 ? 'Arquivo enviado' : `${count} arquivos enviados`);
  } catch (e) {
    notify(String(e), true);
  }
}

const percent = (t: Transfer) => (t.size ? Math.floor((t.transferred / t.size) * 100) : 100);
const cancelTransfer = (id: string) => invoke('cancel_transfer', { id });

function transferChanged(t: Transfer) {
  const index = transfers.value.findIndex((x) => x.id === t.id);
  if (t.state === 'active' || t.state === 'waiting') {
    if (index < 0) transfers.value.push(t);
    else transfers.value[index] = t;
    return;
  }
  if (index >= 0) transfers.value.splice(index, 1);
  if (t.state === 'failed') {
    // Ao enviar, `sendFiles` já avisa.
    if (t.incoming && !t.requested) notify(`${t.name}: ${t.error}`, true);
  } else if (t.incoming && !t.requested) {
    notify(`${t.name} recebido`);
  }
}

async function remove(id: string) {
  if (removing.value !== id) {
    removing.value = id;
    return;
  }
  removing.value = null;
  try {
    await invoke('remove_device', { deviceId: id });
    delete statuses.value[id];
    delete notifications.value[id];
    delete players.value[id];
    delete apps.value[id];
    await loadDevices();
    notify('Dispositivo removido');
  } catch (e) {
    notify(String(e), true);
  }
}

async function clearTimeline() {
  try {
    await invoke('clear_timeline');
  } catch (e) {
    notify(String(e), true);
  }
}

async function toggleAutostart() {
  const enabled = !autostart.value;
  try {
    await invoke('set_autostart', { enabled });
    autostart.value = enabled;
  } catch (e) {
    notify(String(e), true);
  }
}

async function paired(device: DeviceInfo) {
  pairing.value = false;
  selectedId.value = device.id;
  tab.value = 'início';
  await loadDevices();
  notify(`Pareado com ${device.name}`);
}

function open(next: Tab) {
  tab.value = next;
  query.value = '';
  removing.value = null;
  // Em janela estreita os títulos não cabem todos.
  nextTick(() => nav.value?.querySelector('.active')?.scrollIntoView({ inline: 'start', block: 'nearest' }));
}

const minimize = () => getCurrentWindow().minimize();
const maximize = () => getCurrentWindow().toggleMaximize();
const close = () => getCurrentWindow().close();

const unlisten: UnlistenFn[] = [];
let ticker: ReturnType<typeof setInterval> | undefined;

onMounted(async () => {
  ticker = setInterval(() => { now.value = Date.now(); }, 30_000);
  unlisten.push(...await Promise.all([
    listen<DeviceInfo>('device-paired', (e) => paired(e.payload)),
    listen('open-pairing', () => { pairing.value = true; }),
    listen('open-settings', () => open('ajustes')),
    listen<string>('device-connected', async ({ payload: id }) => {
      connected.value.add(id);
      // Pode ter sido ligado lá enquanto estava fora.
      refused.value = new Set([...refused.value].filter((key) => !key.startsWith(id)));
      await loadDevices();
    }),
    listen<string>('device-disconnected', async ({ payload: id }) => {
      connected.value.delete(id);
      delete players.value[id];
      delete controls.value[id];
      ringing.value.delete(id);
      await loadDevices();
    }),
    listen<{ deviceId: string; snapshot: DeviceStatus }>('device-status', ({ payload }) => {
      statuses.value[payload.deviceId] = payload.snapshot;
      refused.value.delete(`${payload.deviceId}:Battery`);
    }),
    listen<{ deviceId: string; capability: string }>('capability-changed', ({ payload }) => {
      // O início já explica esse caso; o pedido é automático, não uma ação do usuário.
      if (payload.capability === 'Battery') {
        refused.value.add(`${payload.deviceId}:Battery`);
        delete statuses.value[payload.deviceId];
      } else if (payload.capability === 'Notifications') {
        refused.value.add(`${payload.deviceId}:Notifications`);
        delete notifications.value[payload.deviceId];
      } else if (payload.capability === 'MediaControls') {
        refused.value.add(`${payload.deviceId}:MediaControls`);
        delete players.value[payload.deviceId];
      } else if (payload.capability === 'PhoneControls') {
        refused.value.add(`${payload.deviceId}:PhoneControls`);
        delete controls.value[payload.deviceId];
      } else if (!['FileManager', 'PhoneApps', 'Shelf'].includes(payload.capability)) {
        // As abas de arquivos e de apps mostram a recusa no lugar da lista; a prateleira
        // se oferece sozinha a cada conexão e se junta quando o telefone a ligar.
        notify(`${capabilityLabel(payload.capability)} está desligado no outro dispositivo`, true);
      }
    }),
    listen<{ deviceId: string; list: PhoneNotifications }>('notifications', ({ payload }) => {
      notifications.value[payload.deviceId] = payload.list;
      refused.value.delete(`${payload.deviceId}:Notifications`);
    }),
    listen<{ deviceId: string; player: MediaPlayer }>('media', ({ payload }) => {
      players.value[payload.deviceId] = payload.player;
      refused.value.delete(`${payload.deviceId}:MediaControls`);
    }),
    listen<{ deviceId: string; controls: PhoneControls }>('phone-controls', ({ payload }) => {
      controls.value[payload.deviceId] = payload.controls;
      refused.value.delete(`${payload.deviceId}:PhoneControls`);
    }),
    listen<{ deviceId: string; ringing: boolean }>('phone-ringing', ({ payload }) => {
      if (payload.ringing) ringing.value.add(payload.deviceId);
      else ringing.value.delete(payload.deviceId);
    }),
    listen<ShelfItem[]>('shelf', (e) => { shelf.value = e.payload; }),
    listen<SyncedFolder[]>('synced-folders', (e) => { synced.value = e.payload; }),
    listen<Transfer>('file-transfer', (e) => transferChanged(e.payload)),
    listen<'text' | 'image'>('clipboard-received', ({ payload }) => notify(payload === 'image' ? 'Imagem recebida, pronta para colar' : 'Texto recebido')),
    listen<TimelineEntry[]>('timeline', (e) => { timeline.value = e.payload; }),
  ]));
  connected.value = new Set(await invoke<string[]>('get_connected_devices'));
  await loadDevices();
  shelf.value = await invoke<ShelfItem[]>('get_shelf').catch(() => []) ?? [];
  synced.value = await invoke<SyncedFolder[]>('get_synced_folders').catch(() => []) ?? [];
  timeline.value = await invoke<TimelineEntry[]>('get_timeline').catch(() => []);
  autostart.value = await invoke<boolean | null>('get_autostart').catch(() => null);
});

onUnmounted(() => {
  unlisten.forEach((stop) => stop());
  clearInterval(ticker);
  clearTimeout(toastTimer);
});
</script>

<template>
  <div class="shell">
    <header data-tauri-drag-region>
      <div class="status" data-tauri-drag-region>
        <DeviceBar :devices="devices" :selected="selectedId" :connected="connected" :now="now" @select="select" />
        <div class="window-buttons">
          <button aria-label="Minimizar" @click="minimize"><svg viewBox="0 0 24 24"><path d="M5 12h14" /></svg></button>
          <button aria-label="Maximizar" @click="maximize"><svg viewBox="0 0 24 24"><path d="M6 6h12v12H6z" /></svg></button>
          <button aria-label="Fechar para a bandeja" @click="close"><svg viewBox="0 0 24 24"><path d="M6 6l12 12M18 6L6 18" /></svg></button>
        </div>
      </div>
      <nav ref="nav" aria-label="Seções">
        <button v-for="t in tabs" :key="t" :class="{ active: t === tab }" :aria-current="t === tab ? 'page' : undefined" @click="open(t)">{{ t }}</button>
      </nav>
    </header>

    <div class="content">
      <div v-if="!selected && tab !== 'ajustes'" class="empty">
        <p>nenhum dispositivo pareado</p>
        <button class="primary" @click="pairing = true">parear dispositivo</button>
      </div>

      <main v-else-if="showList" class="list">
        <p class="context mono">{{ groups.length ? `${enabledCount} ligados em ${selected!.name}` : 'nada encontrado' }}</p>
        <div class="columns">
          <section v-for="g in groups" :key="g.name" :class="{ wide: g.wide }">
            <h2 class="mono soft">{{ g.name }}</h2>
            <button v-for="r in g.rows" :key="r.key" class="row" :class="{ on: r.on }" :disabled="!r.ready" :aria-pressed="r.ready ? r.on : undefined" @click="toggle(r.key, !r.on)">
              <span>{{ r.label }}</span><span class="mono">{{ r.state }}</span>
            </button>
          </section>
        </div>
      </main>

      <HomeView
        v-else-if="tab === 'início'"
        :device="selected!"
        :online="online"
        :seen="ago(selected!.last_seen, now)"
        :status="statuses[selected!.id] ?? null"
        :refused="refusedHere"
        :capabilities="capabilities"
        :timeline="timeline"
        :shelf="shelf"
        :name-of="nameOf"
        :notifications="notifications[selected!.id] ?? null"
        :now="now"
        :player="players[selected!.id] ?? null"
        :controls="controls[selected!.id] ?? null"
        :ringing="ringing.has(selected!.id)"
        @ring="ring"
        @control="control"
        @clear-timeline="clearTimeline"
        @send-copied="sendCopied"
        @send-files="sendFiles"
        @toggle="toggle"
        @notify="notify"
        @error="notify($event, true)"
      />

      <FilesView
        v-else-if="tab === 'arquivos'"
        :device="selected!"
        :online="online"
        :capability="capabilities.FileManager"
        :query="query"
        :synced="synced.filter((f) => f.device_id === selected!.id)"
        :now="now"
        :path="folders[selected!.id] ?? ''"
        @update:path="folders[selected!.id] = $event"
        @navigated="query = ''"
        @toggle="toggle"
        :notify="notify"
      />

      <AppsView
        v-else-if="tab === 'apps'"
        :key="selected!.id"
        :device="selected!"
        :online="online"
        :capability="capabilities.PhoneApps"
        :query="query"
        :apps="apps[selected!.id] ?? null"
        @update:apps="apps[selected!.id] = $event"
        @toggle="toggle"
      />

      <main v-else-if="tab === 'ajustes'" class="list">
        <div class="columns">
          <section>
            <h2 class="mono soft">dispositivos</h2>
            <div v-for="d in devices" :key="d.id" class="device">
              <button class="row" :class="{ on: d.id === selectedId }" :aria-pressed="d.id === selectedId" @click="select(d.id)">
                <span>{{ d.name }}</span><span class="mono">{{ connected.has(d.id) ? 'conectado' : `visto ${ago(d.last_seen, now)}` }}</span>
              </button>
              <button class="link" :class="{ danger: removing === d.id }" :aria-label="`Remover ${d.name}`" @click="remove(d.id)" @blur="removing = null">{{ removing === d.id ? 'confirmar' : 'remover' }}</button>
            </div>
            <button class="row" @click="pairing = true"><span>Parear dispositivo</span><span class="mono">código ou qr</span></button>
          </section>
          <section>
            <h2 class="mono soft">neste pc</h2>
            <button class="row" :class="{ on: autostart }" role="switch" :aria-checked="!!autostart" :disabled="autostart === null" @click="toggleAutostart">
              <span>Abrir com o computador</span><span class="mono">{{ autostart === null ? 'só no app instalado' : autostart ? 'ligado, na bandeja' : 'desligado' }}</span>
            </button>
          </section>
          <section>
            <h2 class="mono soft">tema</h2>
            <OptionPicker v-model="theme" class="theme" label="Tema" :options="themes" />
          </section>
          <section>
            <h2 class="mono soft">privacidade</h2>
            <dl>
              <div><dt>Conexões</dt><dd class="mono">só na rede local</dd></div>
              <div><dt>Criptografia</dt><dd class="mono">ponta a ponta, tls 1.3</dd></div>
              <div><dt>Conta ou nuvem</dt><dd class="mono">nenhuma</dd></div>
              <div><dt>Chave deste PC</dt><dd class="mono">em arquivo, sem cofre do sistema</dd></div>
              <div><dt>Versão</dt><dd class="mono">0.1.0</dd></div>
            </dl>
          </section>
        </div>
      </main>

      <div v-else class="empty"><p>{{ tab }} em breve</p></div>
    </div>

    <ul v-if="transfers.length" class="transfers" aria-label="Transferências">
      <li v-for="t in transfers" :key="t.id">
        <div class="progress" role="progressbar" :aria-label="t.name" :aria-valuenow="percent(t)"><div :style="{ width: `${percent(t)}%` }"></div></div>
        <span class="name">{{ t.incoming ? 'recebendo' : 'enviando' }} {{ t.name }}</span>
        <span>{{ t.state === 'waiting' ? 'aguardando conexão · ' : '' }}{{ percent(t) }}%</span>
        <button class="link" :aria-label="`Cancelar ${t.name}`" @click="cancelTransfer(t.id)">cancelar</button>
      </li>
    </ul>

    <footer>
      <label v-if="selected && (tab === 'início' || tab === 'recursos' || tab === 'arquivos' || tab === 'apps')">
        <span aria-hidden="true">&gt;</span>
        <input v-model="query" type="text" :aria-label="filterLabel" :placeholder="filterLabel" autocomplete="off" spellcheck="false" @keydown.esc="query = ''">
        <button v-if="query" class="link" @click="query = ''">esc</button>
      </label>
      <p class="mono" :class="{ danger: toast?.error }" aria-live="polite">{{ toast?.message }}</p>
    </footer>
  </div>

  <PairingDrawer v-if="pairing" @close="pairing = false" @paired="paired" @error="notify($event, true)" />
</template>

<style scoped>
.shell { height: 100%; padding: 14px clamp(16px, 2.5vw, 32px) 18px; display: flex; flex-direction: column; gap: 16px; }
header { display: flex; flex-direction: column; }
.status { display: flex; align-items: center; gap: 16px; }
nav { min-width: 0; display: flex; align-items: baseline; gap: 20px; overflow-x: auto; scrollbar-width: none; white-space: nowrap; pointer-events: none; }
nav button { pointer-events: auto; flex: none; font-size: 30px; font-weight: 200; letter-spacing: -0.9px; line-height: 36px; color: var(--faint); transition: color 0.2s ease; }
nav button:hover { color: var(--secondary); }
nav button.active { font-size: 53px; letter-spacing: -2.1px; line-height: 60px; color: var(--fg); }
.window-buttons { flex: none; display: flex; margin-right: -10px; }
.window-buttons button { width: 40px; height: 40px; display: grid; place-items: center; border-radius: 10px; color: var(--secondary); }
.window-buttons button:hover { background: var(--raised); color: var(--fg); }
.window-buttons svg { width: 16px; height: 16px; }

.content { flex: 1; min-height: 0; margin: 0 -12px; padding: 0 12px; overflow-y: auto; scrollbar-width: none; }
.empty { height: 100%; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 18px; font-size: 26px; font-weight: 300; letter-spacing: -0.03em; color: var(--secondary); }
.context { padding: 10px 0 8px; border-top: 1px solid var(--raised); color: var(--secondary); }
.columns { display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 14px 32px; margin: 0 -12px; }
.columns h2 { padding: 6px 12px; }
.wide { grid-column: 1 / -1; display: grid; grid-template-columns: repeat(auto-fit, minmax(300px, 1fr)); gap: 0 32px; margin-bottom: 10px; }
.wide h2 { grid-column: 1 / -1; }
.theme { padding: 6px 12px; }
.device { display: flex; align-items: center; }
.device .link { flex: none; padding: 0 12px; }
dl div { min-height: 44px; padding: 4px 12px; display: flex; align-items: center; justify-content: space-between; gap: 14px; }
dd { color: var(--secondary); text-align: right; }

.transfers { max-height: 150px; overflow-y: auto; list-style: none; font: 12px var(--font-mono); }
.transfers li { position: relative; min-height: 46px; display: flex; align-items: center; gap: 16px; }
.transfers .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; color: var(--secondary); }
.progress { position: absolute; inset: 0 0 auto; height: 2px; background: var(--line); }
.progress div { height: 100%; background: var(--fg); transition: width 0.15s linear; }

footer { min-height: 46px; display: flex; flex-wrap: wrap; align-items: center; gap: 8px 20px; }
footer label { flex: 1 1 320px; min-width: 0; display: flex; align-items: center; gap: 10px; padding: 0 14px; background: var(--surface); border: 1px solid var(--line); border-radius: 12px; font: 500 14px var(--font-mono); color: var(--accent-text); }
footer label:focus-within { border-color: var(--label); }
footer input { flex: 1; min-width: 0; height: 44px; font: 400 14px var(--font-mono); color: var(--fg); outline: none; }
footer input::placeholder { color: var(--label); opacity: 1; }
footer p { flex: 1 1 320px; color: var(--secondary); }
</style>
