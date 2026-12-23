<script setup lang="ts">
import { ref, onMounted, onUnmounted, computed } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { readText } from '@tauri-apps/plugin-clipboard-manager';
import { open } from '@tauri-apps/plugin-dialog';

interface DeviceInfo {
  id: string;
  name: string;
  platform: string;
  os_version: string;
  app_version: string;
  capabilities: string[];
  public_key: number[];
  added_at: string;
  last_seen: string;
  is_trusted: boolean;
}

interface CapabilityStatus {
  enabled: boolean;
  available: boolean;
  allowed: boolean;
  mutual: boolean;
  requiresElevated: boolean;
  requiresAdb: boolean;
}

const currentTab = ref(0);
const searchQuery = ref('');
const devices = ref<DeviceInfo[]>([]);
const selectedDevice = ref<DeviceInfo | null>(null);
const capabilityStatus = ref<Record<string, CapabilityStatus>>({});
const connected = ref<Set<string>>(new Set());
const pairingOffer = ref<{ code: string; qr_svg: string; expires_in_secs: number } | null>(null);
const pairingBusy = ref(false);
let pairingTimer: ReturnType<typeof setTimeout> | undefined;
const pairingCode = ref('');
const showDrawer = ref(false);
const drawerType = ref<'pair' | 'features' | 'files' | 'messages'>('pair');
const toast = ref<{ message: string; type: 'success' | 'error' | 'warning' } | null>(null);
const batchMode = ref(false);
const selectedItems = ref<Set<string>>(new Set());

const tabs = [
  { id: 0, name: 'dispositivos', icon: '📱' },
  { id: 1, name: 'recursos', icon: '⚡' },
  { id: 2, name: 'arquivos', icon: '📁' },
  { id: 3, name: 'ajustes', icon: '⚙️' },
];

const panoramaOffsets = [0, -160, -320, -480];

const filteredDevices = computed(() => {
  const q = searchQuery.value.toLowerCase();
  if (!q) return devices.value;
  return devices.value.filter(d =>
    d.name.toLowerCase().includes(q) ||
    d.platform.toLowerCase().includes(q) ||
    d.os_version.toLowerCase().includes(q)
  );
});

const contextInfo = computed(() => {
  if (currentTab.value === 0) return `${devices.value.length} dispositivo${devices.value.length !== 1 ? 's' : ''}`;
  if (currentTab.value === 1 && selectedDevice.value) return `${Object.keys(capabilityStatus.value).length} recursos`;
  if (currentTab.value === 2) return 'armazenamento do telefone';
  return 'configurações';
});

async function loadDevices() {
  try {
    const result = await invoke<DeviceInfo[]>('get_paired_devices');
    devices.value = result;
    if (result.length > 0 && !selectedDevice.value) {
      selectDevice(result[0]);
    }
  } catch (e) {
    console.error('Failed to load devices:', e);
  }
}

async function selectDevice(device: DeviceInfo) {
  selectedDevice.value = device;
  await loadCapabilityStatus(device.id);
}

async function loadCapabilityStatus(deviceId: string) {
  try {
    const result = await invoke<Record<string, CapabilityStatus>>('get_capability_status', { deviceId });
    capabilityStatus.value = result;
  } catch (e) {
    console.error('Failed to load capability status:', e);
  }
}

function upsertDevice(device: DeviceInfo) {
  devices.value = [...devices.value.filter(d => d.id !== device.id), device];
}

async function openPairing() {
  openDrawer('pair');
  pairingCode.value = '';
  await newPairingOffer();
}

async function newPairingOffer() {
  clearTimeout(pairingTimer);
  pairingOffer.value = null;
  try {
    pairingOffer.value = await invoke('start_pairing');
    pairingTimer = setTimeout(newPairingOffer, pairingOffer.value!.expires_in_secs * 1000);
  } catch (e) {
    showToast(String(e), 'error');
  }
}

async function pairByCode() {
  if (pairingBusy.value) return;
  pairingBusy.value = true;
  try {
    const device = await invoke<DeviceInfo>('pair_by_code', { code: pairingCode.value });
    devicePaired(device);
  } catch (e) {
    showToast(String(e), 'error');
  } finally {
    pairingBusy.value = false;
  }
}

function devicePaired(device: DeviceInfo) {
  upsertDevice(device);
  selectDevice(device);
  closeDrawer();
  showToast(`Pareado com ${device.name}`, 'success');
}

async function removeDevice(deviceId: string) {
  try {
    await invoke('remove_device', { deviceId });
    devices.value = devices.value.filter(d => d.id !== deviceId);
    if (selectedDevice.value?.id === deviceId) {
      selectedDevice.value = devices.value[0] || null;
      if (selectedDevice.value) await loadCapabilityStatus(selectedDevice.value.id);
    }
    showToast('Dispositivo removido', 'success');
  } catch (e) {
    showToast('Erro ao remover dispositivo', 'error');
  }
}

async function toggleCapability(capability: string, enabled: boolean) {
  if (!selectedDevice.value) return;
  try {
    await invoke('toggle_feature', { deviceId: selectedDevice.value.id, capability, enabled });
    showToast(enabled ? 'Recurso ativado' : 'Recurso desativado', 'success');
    await loadCapabilityStatus(selectedDevice.value.id);
  } catch (e) {
    showToast('Erro ao alterar recurso', 'error');
  }
}

async function sendClipboardText() {
  if (!selectedDevice.value) return;
  try {
    const text = await readText();
    if (text) {
      await invoke('send_clipboard_text', { deviceId: selectedDevice.value.id, content: text });
      showToast('Texto enviado', 'success');
    }
  } catch (e) {
    showToast(`Não foi possível enviar: ${e}`, 'error');
  }
}

async function openFiles() {
  if (!selectedDevice.value) return;
  try {
    const files = await open({ multiple: true, directory: false });
    if (files) {
      // TODO: chamar upload_file quando houver sessão com o dispositivo
      showToast('Envio de arquivos ainda não implementado', 'warning');
    }
  } catch (e) {
    showToast('Erro ao enviar arquivos', 'error');
  }
}

function showToast(message: string, type: 'success' | 'error' | 'warning' = 'success') {
  toast.value = { message, type };
  setTimeout(() => { toast.value = null; }, 3000);
}

function switchTab(tabId: number) {
  currentTab.value = tabId;
  batchMode.value = false;
  selectedItems.value.clear();
}

function handleTrackTouchStart(e: TouchEvent, _itemId: string) {
  if (batchMode.value) return;
  (e.target as HTMLElement).dataset.startX = e.touches[0].clientX.toString();
}

function handleTrackTouchMove(e: TouchEvent, _itemId: string) {
  if (batchMode.value) return;
  const el = e.target as HTMLElement;
  const startX = parseFloat(el.dataset.startX || '0');
  const deltaX = e.touches[0].clientX - startX;
  if (deltaX > 10 && deltaX < 140) {
    el.style.transform = `translateX(${deltaX}px)`;
    const swipeBg = el.previousElementSibling as HTMLElement;
    if (swipeBg) swipeBg.style.opacity = Math.min(deltaX / 80, 1).toString();
  }
}

function handleTrackTouchEnd(e: TouchEvent, itemId: string) {
  if (batchMode.value) return;
  const el = e.target as HTMLElement;
  el.style.transition = 'transform 0.25s cubic-bezier(0.2, 0.8, 0.2, 1)';
  el.style.transform = 'translateX(0px)';
  const swipeBg = el.previousElementSibling as HTMLElement;
  if (swipeBg) swipeBg.style.opacity = '0';
  const startX = parseFloat(el.dataset.startX || '0');
  const deltaX = (e.changedTouches[0] as Touch).clientX - startX;
  if (deltaX > 75) {
    openDrawer('features', itemId);
  }
}

function handleItemClick(itemId: string) {
  if (batchMode.value) {
    if (selectedItems.value.has(itemId)) {
      selectedItems.value.delete(itemId);
    } else {
      selectedItems.value.add(itemId);
    }
  }
}

function toggleBatchMode() {
  batchMode.value = !batchMode.value;
  if (!batchMode.value) selectedItems.value.clear();
}

function openDrawer(type: 'pair' | 'features' | 'files' | 'messages', _itemId?: string) {
  drawerType.value = type;
  showDrawer.value = true;
}

function closeDrawer() {
  showDrawer.value = false;
  clearTimeout(pairingTimer);
  if (pairingOffer.value) {
    pairingOffer.value = null;
    invoke('cancel_pairing').catch(() => {});
  }
}

function getCapabilityLabel(cap: string): string {
  const labels: Record<string, string> = {
    ClipboardText: 'Clipboard (texto)',
    ClipboardImage: 'Clipboard (imagem)',
    ClipboardHistory: 'Histórico do clipboard',
    FileTransfer: 'Transferência de arquivos',
    FileManager: 'Gerenciador de arquivos',
    SyncedFolders: 'Pastas sincronizadas',
    Notifications: 'Notificações',
    NotificationReply: 'Responder notificações',
    NotificationActions: 'Ações de notificação',
    Calls: 'Chamadas',
    CallHistory: 'Histórico de chamadas',
    Messages: 'Mensagens (SMS/RCS)',
    MessagesSend: 'Enviar mensagens',
    MessagesMms: 'MMS',
    ScreenMirroring: 'Espelhamento de tela',
    ScreenRecording: 'Gravação de tela',
    PhoneApps: 'Apps do telefone no PC',
    KeyboardInput: 'Teclado do PC no telefone',
    TouchInput: 'Toque real no telefone',
    PhoneControls: 'Controles do telefone',
    Touchpad: 'Touchpad',
    AirMouse: 'Air Mouse',
    Keyboard: 'Teclado',
    VoiceTyping: 'Ditado de voz',
    PresentationRemote: 'Controle de apresentação',
    Deck: 'Deck (Stream Deck)',
    PcFileBrowser: 'Navegador de arquivos do PC',
    PcLock: 'Bloquear PC',
    PcSleep: 'Suspender PC',
    PcWake: 'Acordar PC (WoL)',
    Webcam: 'Webcam do telefone',
    PhotoScan: 'Foto e escaneamento',
    PhoneSpeaker: 'Telefone como caixa de som',
    PhoneMic: 'Telefone como microfone',
    PcAudioToPhone: 'Áudio do PC no telefone',
    MediaControls: 'Controles de mídia',
    Battery: 'Bateria',
    FindDevice: 'Encontrar dispositivo',
    Timeline: 'Linha do tempo',
    CommandPalette: 'Paleta de comandos',
    Shelf: 'Prateleira (clipboard)',
    ConnectionDoctor: 'Diagnóstico de conexão',
  };
  return labels[cap] || cap;
}

onMounted(async () => {
  listen<DeviceInfo>('device-paired', (event) => devicePaired(event.payload));
  listen('pairing-locked', () => {
    showToast('Códigos errados demais; gerei outro', 'warning');
    newPairingOffer();
  });
  listen('open-pairing', openPairing);
  listen<string>('device-connected', (event) => { connected.value.add(event.payload); });
  listen<string>('device-disconnected', (event) => { connected.value.delete(event.payload); });
  listen<{ capability: string }>('capability-changed', (event) => {
    showToast(`${getCapabilityLabel(event.payload.capability)} está desligado no outro dispositivo`, 'warning');
  });
  
  listen('device-removed', (event: any) => {
    devices.value = devices.value.filter(d => d.id !== event.payload);
  });
  
  listen('notification-received', (event: any) => {
    showToast(`Notificação: ${event.payload.notification.title}`, 'success');
  });
  
  listen('clipboard-received', () => {
    showToast('Clipboard recebido', 'success');
  });

  await loadDevices();
  connected.value = new Set(await invoke<string[]>('get_connected_devices'));
});

onUnmounted(() => clearTimeout(pairingTimer));
</script>

<template>
  <div class="phone-shell" style="
    width: 100%; max-width: 400px; height: 100vh; max-height: 92vh;
    background: #000; border-radius: 44px; border: 2px solid #222;
    box-shadow: 0 30px 90px rgba(0,0,0,0.9), 0 0 0 1px #111;
    display: flex; flex-direction: column; overflow: hidden;
    margin: 0 auto;
  ">
    <!-- Status Bar -->
    <div class="flex items-center justify-between px-6 pt-4 pb-2 text-[11px] font-mono text-zinc-500 shrink-0">
      <div class="flex items-center gap-2">
        <span class="w-1.5 h-1.5 rounded-full" :class="connected.size ? 'bg-emerald-500' : 'bg-zinc-600'"></span>
        <span>{{ devices.length }} dispositivo{{ devices.length !== 1 ? 's' : '' }} pareado{{ devices.length !== 1 ? 's' : '' }}</span>
      </div>
      <div class="font-mono">{{ new Date().toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' }) }}</div>
    </div>

    <!-- Search Bar -->
    <div class="px-5 pt-1 pb-3 shrink-0">
      <div class="flex items-center bg-[#0d0d0f] border border-zinc-800/90 focus-within:border-emerald-500 rounded-xl px-3.5 py-2.5 transition-colors">
        <span class="font-mono text-emerald-400 text-sm mr-2 font-medium">&gt;</span>
        <input
          type="text"
          v-model="searchQuery"
          placeholder="filtrar dispositivos, recursos..."
          autocomplete="off"
          spellcheck="false"
          class="input-console bg-transparent border-none outline-none text-sm text-white placeholder-zinc-600 font-mono w-full"
        >
        <button v-if="searchQuery" @click="searchQuery = ''" class="text-xs font-mono text-zinc-500 hover:text-white px-1.5 py-0.5">[ESC]</button>
      </div>
    </div>

    <!-- Panorama Navigation -->
    <div class="px-5 pt-1 pb-3 overflow-hidden shrink-0">
      <div class="panorama-track" :style="{ transform: `translateX(${panoramaOffsets[currentTab]}px)` }">
        <div
          v-for="tab in tabs"
          :key="tab.id"
          class="panorama-tab"
          :class="currentTab === tab.id ? 'active' : 'inactive'"
          @click="switchTab(tab.id)"
        >
          {{ tab.name }}
        </div>
      </div>
      <div class="flex items-center justify-between mt-3 pt-2 border-t border-zinc-900">
        <span class="font-mono text-[11px] text-zinc-500 uppercase tracking-wider">
          {{ contextInfo }}
        </span>
        <button
          v-if="currentTab === 1 && selectedDevice"
          @click="toggleBatchMode"
          class="font-mono text-[11px] text-zinc-400 hover:text-white px-2.5 py-1 rounded-md bg-zinc-900/90 border border-zinc-800 transition-colors"
          :class="batchMode ? 'text-emerald-400 border-emerald-500/40' : ''"
        >
          {{ batchMode ? '[concluir]' : '[selecionar várias]' }}
        </button>
      </div>
    </div>

    <!-- Main Viewport -->
    <div class="flex-1 overflow-hidden relative">
      <!-- Tab 0: Dispositivos -->
      <div v-show="currentTab === 0" class="h-full overflow-y-auto no-scrollbar pb-28 px-2">
        <div class="divide-y divide-zinc-900/60">
          <div v-for="device in filteredDevices" :key="device.id" class="track-row-wrapper">
            <div class="track-swipe-bg">+ RECURSOS</div>
            <div
              class="track-row-content flex items-center justify-between px-3 py-3 cursor-pointer"
              @click="selectDevice(device)"
              @touchstart="handleTrackTouchStart($event, device.id)"
              @touchmove="handleTrackTouchMove($event, device.id)"
              @touchend="handleTrackTouchEnd($event, device.id)"
            >
              <div class="flex items-center gap-3 min-w-0 flex-1">
                <div class="min-w-0 flex-1">
                  <div class="flex items-center gap-2">
                    <span class="text-[15px] truncate" :class="selectedDevice?.id === device.id ? 'text-emerald-400 font-medium' : 'text-zinc-100 font-normal'">
                      {{ device.name }}
                    </span>
                    <span class="badge" :class="device.is_trusted ? 'active' : ''">{{ device.platform }}</span>
                  </div>
                  <div class="flex items-center gap-2 mt-0.5 text-xs text-zinc-500 truncate">
                    <span :class="connected.has(device.id) ? 'text-emerald-400' : ''">{{ connected.has(device.id) ? 'conectado' : 'fora de alcance' }}</span>
                    <span>•</span>
                    <span class="truncate">{{ device.os_version }}</span>
                    <span>•</span>
                    <span class="font-mono text-[10px] text-zinc-600">{{ device.app_version }}</span>
                  </div>
                </div>
              </div>
              <div class="flex items-center gap-2 shrink-0 ml-2">
                <button
                  @click.stop="removeDevice(device.id)"
                  class="w-8 h-8 rounded-lg flex items-center justify-center text-zinc-500 hover:text-red-400 hover:bg-zinc-900 active:scale-90 transition-all"
                >
                  <svg class="w-4 h-4" fill="none" stroke="currentColor" stroke-width="2" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" d="M19 7l-.867 12.142A2 2 0 0116.138 21H7.862a2 2 0 01-1.995-1.858L5 7m5 4v12m-6 0h12m-12 0h.01M6 7h12"/></svg>
                </button>
              </div>
            </div>
          </div>

          <div v-if="filteredDevices.length === 0" class="py-16 text-center font-mono">
            <p class="text-sm text-zinc-500">nenhum dispositivo pareado</p>
            <button @click="openPairing" class="mt-3 btn-primary">parear novo dispositivo</button>
          </div>
        </div>
      </div>

      <!-- Tab 1: Recursos -->
      <div v-show="currentTab === 1" class="h-full overflow-y-auto no-scrollbar pb-28 px-2" :class="{ hidden: currentTab !== 1 }">
        <div v-if="selectedDevice" class="space-y-3 pt-2">
          <div class="flex items-center justify-between px-3">
            <span class="font-mono text-xs text-zinc-500">{{ selectedDevice.name }}</span>
            <span class="font-mono text-[11px] text-zinc-500">{{ Object.keys(capabilityStatus).length }} recursos</span>
          </div>
          <div class="divide-y divide-zinc-900/60">
            <div
              v-for="(status, cap) in capabilityStatus"
              :key="cap"
              class="track-row-wrapper"
            >
              <div class="track-swipe-bg">{{ status.enabled ? 'DESATIVAR' : 'ATIVAR' }}</div>
              <div
                class="track-row-content flex items-center justify-between px-3 py-3 cursor-pointer"
                @click="batchMode ? handleItemClick(cap) : toggleCapability(cap, !status.enabled)"
                @touchstart="handleTrackTouchStart($event, cap)"
                @touchmove="handleTrackTouchMove($event, cap)"
                @touchend="handleTrackTouchEnd($event, cap)"
              >
                <div class="flex items-center gap-3 min-w-0 flex-1">
                  <div v-if="batchMode" class="w-5 h-5 rounded-md border flex items-center justify-center shrink-0 transition-colors"
                    :class="selectedItems.has(cap) ? 'bg-emerald-500 border-emerald-500 text-black' : 'border-zinc-700'">
                    <svg v-if="selectedItems.has(cap)" class="w-3.5 h-3.5" fill="none" stroke="currentColor" stroke-width="3" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" d="M5 13l4 4L19 7"/></svg>
                  </div>
                  <div class="min-w-0 flex-1">
                    <div class="flex items-center gap-2">
                      <span class="text-[15px] truncate" :class="status.enabled ? 'text-emerald-400 font-medium' : 'text-zinc-100 font-normal'">
                        {{ getCapabilityLabel(cap) }}
                      </span>
                      <span v-if="status.requiresElevated" class="badge warning">elevado</span>
                      <span v-if="status.requiresAdb" class="badge warning">adb</span>
                    </div>
                    <div class="flex items-center gap-2 mt-0.5 text-xs text-zinc-500 truncate">
                      <span :class="status.mutual ? 'text-emerald-400' : 'text-zinc-600'" class="font-mono">
                        {{ status.mutual ? 'disponível' : 'não suportado pelo outro dispositivo' }}
                      </span>
                    </div>
                  </div>
                </div>
                <div v-if="!batchMode" class="flex items-center gap-2 shrink-0 ml-2">
                  <label class="relative inline-flex items-center cursor-pointer">
                    <input type="checkbox" :checked="status.enabled" @change="toggleCapability(cap, !status.enabled)" class="sr-only peer">
                    <div class="w-11 h-6 bg-zinc-700 peer-focus:outline-none peer-focus:ring-4 peer-focus:ring-emerald-500/30 rounded-full peer peer-checked:after:translate-x-full peer-checked:after:border-white after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:bg-white after:border-zinc-300 after:border after:rounded-full after:h-5 after:w-5 after:transition-all peer-checked:bg-emerald-500"></div>
                  </label>
                </div>
              </div>
            </div>
          </div>
        </div>
        <div v-else class="py-16 text-center font-mono">
          <p class="text-sm text-zinc-500">selecione um dispositivo</p>
        </div>
      </div>

      <!-- Tab 2: Arquivos -->
      <div v-show="currentTab === 2" class="h-full overflow-y-auto no-scrollbar pb-28 px-5" :class="{ hidden: currentTab !== 2 }">
        <div class="mb-4 flex items-center justify-between">
          <span class="font-mono text-xs text-zinc-500">armazenamento do telefone</span>
          <button @click="openFiles" class="btn-primary text-xs">+ enviar arquivos</button>
        </div>
        <div class="space-y-2.5 text-center py-8 font-mono text-zinc-500">
          <p>navegação de arquivos será implementada</p>
          <p class="text-xs mt-2">toque em "enviar arquivos" para transferir</p>
        </div>
      </div>

      <!-- Tab 3: Ajustes -->
      <div v-show="currentTab === 3" class="h-full overflow-y-auto no-scrollbar pb-28 px-5" :class="{ hidden: currentTab !== 3 }">
        <div class="space-y-4 pt-2">
          <div class="card">
            <h3 class="text-sm font-medium text-white mb-3">geral</h3>
            <div class="space-y-3">
              <label class="flex items-center justify-between cursor-pointer">
                <span class="text-sm text-white">iniciar minimizado na bandeja</span>
                <input type="checkbox" class="w-11 h-6 bg-zinc-700 rounded-full appearance-none checked:bg-emerald-500 checked:border-emerald-500 border border-zinc-600 relative after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:w-5 after:h-5 after:bg-white after:rounded-full after:border after:border-zinc-300 after:transition-all checked:after:translate-x-full">
              </label>
              <label class="flex items-center justify-between cursor-pointer">
                <span class="text-sm text-white">verificar atualizações automaticamente</span>
                <input type="checkbox" checked class="w-11 h-6 bg-zinc-700 rounded-full appearance-none checked:bg-emerald-500 checked:border-emerald-500 border border-zinc-600 relative after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:w-5 after:h-5 after:bg-white after:rounded-full after:border after:border-zinc-300 after:transition-all checked:after:translate-x-full">
              </label>
              <label class="flex items-center justify-between cursor-pointer">
                <span class="text-sm text-white">enviar relatórios de erro anônimos</span>
                <input type="checkbox" class="w-11 h-6 bg-zinc-700 rounded-full appearance-none checked:bg-emerald-500 checked:border-emerald-500 border border-zinc-600 relative after:content-[''] after:absolute after:top-[2px] after:left-[2px] after:w-5 after:h-5 after:bg-white after:rounded-full after:border after:border-zinc-300 after:transition-all checked:after:translate-x-full">
              </label>
            </div>
          </div>

          <div class="card">
            <h3 class="text-sm font-medium text-white mb-3">privacidade</h3>
            <div class="space-y-3">
              <p class="text-xs text-zinc-500 font-mono">conexões apenas na rede local</p>
              <p class="text-xs text-zinc-500 font-mono">criptografia de ponta a ponta (TLS 1.3)</p>
              <p class="text-xs text-zinc-500 font-mono">nenhuma conta ou nuvem necessária</p>
              <p class="text-xs text-zinc-500 font-mono">chave guardada neste computador, sem cofre do sistema</p>
            </div>
          </div>

          <div class="card">
            <h3 class="text-sm font-medium text-white mb-3">sobre</h3>
            <div class="space-y-2 text-xs text-zinc-500 font-mono">
              <div class="flex justify-between"><span>versão</span><span>0.1.0</span></div>
              <div class="flex justify-between"><span>core</span><span>rust + iroh</span></div>
              <div class="flex justify-between"><span>protocolo</span><span>QUIC + CBOR</span></div>
              <div class="flex justify-between"><span>licença</span><span>MPL-2.0 / GPL-3.0</span></div>
            </div>
          </div>
        </div>
      </div>
    </div>

    <!-- Batch Action Bar -->
    <div v-if="batchMode" class="absolute bottom-20 left-4 right-4 bg-zinc-900 border border-zinc-700 rounded-2xl p-3.5 z-30 shadow-2xl flex items-center justify-between">
      <div>
        <div class="text-xs font-medium text-white">{{ selectedItems.size }} item{{ selectedItems.size !== 1 ? 's' : '' }} selecionado{{ selectedItems.size !== 1 ? 's' : '' }}</div>
        <div class="text-[11px] font-mono text-zinc-400">ações em lote</div>
      </div>
      <div class="flex items-center gap-2">
        <button @click="toggleBatchMode" class="px-3 py-2 text-xs text-zinc-400 hover:text-white font-mono">cancelar</button>
        <button class="px-4 py-2 bg-emerald-500 text-black font-medium text-xs rounded-xl disabled:opacity-40 active:scale-95 transition-all" :disabled="selectedItems.size === 0">aplicar</button>
      </div>
    </div>

    <!-- Mini Status Bar (Persistent) -->
    <div class="bg-[#0b0b0d]/95 backdrop-blur-md border-t border-zinc-900 px-5 py-3.5 shrink-0 z-20">
      <div class="flex items-center justify-between gap-3">
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2">
            <span class="font-mono text-[11px] text-zinc-500">{{ selectedDevice && connected.has(selectedDevice.id) ? 'conectado' : 'desconectado' }}</span>
            <span v-if="selectedDevice && connected.has(selectedDevice.id)" class="w-1.5 h-1.5 rounded-full bg-emerald-500"></span>
            <span v-else class="w-1.5 h-1.5 rounded-full bg-zinc-600"></span>
          </div>
        </div>
        <div class="flex items-center gap-2 shrink-0">
          <button @click="openPairing" class="w-8 h-8 rounded-full flex items-center justify-center text-zinc-400 hover:text-emerald-400 hover:bg-zinc-900 active:scale-90 transition-all" title="Parear novo dispositivo">
            <svg class="w-5 h-5" fill="none" stroke="currentColor" stroke-width="1.8" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" d="M12 4.5v15m7.5-7.5h-15"/></svg>
          </button>
          <button @click="sendClipboardText" class="w-8 h-8 rounded-full flex items-center justify-center text-zinc-400 hover:text-emerald-400 hover:bg-zinc-900 active:scale-90 transition-all" title="Enviar clipboard">
            <svg class="w-5 h-5" fill="none" stroke="currentColor" stroke-width="1.8" viewBox="0 0 24 24"><path stroke-linecap="round" stroke-linejoin="round" d="M8 5H6a2 2 0 00-2 2v12a2 2 0 002 2h10a2 2 0 002-2v-1M8 5a2 2 0 002 2h2a2 2 0 002-2M8 5a2 2 0 012-2h2a2 2 0 012 2m0 0h2a2 2 0 012 2v3m2 4H10m0 0l3-3m-3 3l3 3"/></svg>
          </button>
        </div>
      </div>
    </div>
  </div>

  <!-- Pairing Drawer -->
  <div v-if="showDrawer && drawerType === 'pair'" class="drawer-backdrop open" @click="closeDrawer"></div>
  <div v-if="showDrawer && drawerType === 'pair'" class="drawer open">
    <div class="w-10 h-1 bg-zinc-700 rounded-full mx-auto mb-4"></div>
    <div class="flex items-center justify-between mb-4">
      <div>
        <h3 class="text-sm font-medium text-white">parear dispositivo</h3>
        <p class="text-xs font-mono text-zinc-400 truncate max-w-[260px] mt-0.5">digite este código no outro dispositivo, ou o dele aqui</p>
      </div>
      <button @click="closeDrawer" class="text-xs font-mono text-zinc-500 hover:text-white p-1">[fechar]</button>
    </div>

    <div class="space-y-4">
      <div class="text-center py-4">
        <div v-if="pairingOffer" class="w-48 h-48 mx-auto bg-white rounded-xl p-2 [&>svg]:w-full [&>svg]:h-full" v-html="pairingOffer.qr_svg"></div>
        <div v-else class="w-48 h-48 mx-auto bg-zinc-900 rounded-xl border border-zinc-800"></div>
        <p class="text-3xl font-mono text-white tracking-[0.3em] mt-4 select-text">{{ pairingOffer?.code ?? '······' }}</p>
        <p class="text-xs font-mono text-zinc-500 mt-2">os dois precisam estar na mesma rede</p>
      </div>

      <div class="flex items-center gap-2">
        <input
          type="text"
          v-model="pairingCode"
          placeholder="código do outro dispositivo"
          class="input-console flex-1 text-center text-lg letter-wider font-mono"
          maxlength="6"
        >
        <button @click="pairByCode" class="btn-primary px-4" :disabled="pairingCode.length !== 6 || pairingBusy">{{ pairingBusy ? 'procurando…' : 'parear' }}</button>
      </div>
    </div>
  </div>

  <!-- Toast -->
  <div v-if="toast" class="toast" :class="[toast.type, { show: true }]">
    <span class="dot"></span>
    <span>{{ toast.message }}</span>
  </div>
</template>

<style>
@media (max-width: 440px) {
  .phone-shell { max-width: 100vw !important; height: 100vh !important; max-height: 100vh !important; border-radius: 0 !important; border: none !important; }
}
</style>
