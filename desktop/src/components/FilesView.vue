<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import CycleButton from './CycleButton.vue';
import FileThumb from './FileThumb.vue';
import { hasThumbnail } from '../thumbnails';
import { storedChoice } from '../stored';
import { ago, fileSize, plain, shortDate, type CapabilityStatus, type DeviceInfo, type FileEntry, type SyncedFolder } from '../api';

const PAGE = 200;
const SYNC_ICON = 'M20 11a8 8 0 00-14.5-3.5L4 9M4 4v5h5M4 13a8 8 0 0014.5 3.5L20 15M20 20v-5h-5';

const props = defineProps<{ device: DeviceInfo; online: boolean; capability?: CapabilityStatus; query: string; synced: SyncedFolder[]; now: number;
  /** Não é um evento: um envio longo termina depois de a aba fechar. */
  notify: (message: string, error?: boolean) => void;
}>();
const emit = defineEmits<{ toggle: [key: string, enabled: boolean]; navigated: [] }>();
/** Relativo à raiz do telefone, que é "". */
const path = defineModel<string>('path', { required: true });

const entries = ref<FileEntry[]>([]);
const truncated = ref(false);
/** O telefone sabe fazer miniaturas; versões antigas, não. */
const thumbnails = ref(false);
/** Idem, para criar pastas. */
const canCreate = ref(false);
/** Nome em edição; nulo quando não está criando. */
const newFolder = ref<string | null>(null);
const nameInput = ref<HTMLInputElement | null>(null);
const loading = ref(false);
const error = ref('');
const creating = ref(false);
const busy = ref<'download' | 'upload' | 'folder' | null>(null);
const selected = ref(new Set<string>());
const orders = { name: 'nome', recent: 'recentes' };
const order = storedChoice('files-order', orders, 'name');
const views = { list: 'lista', blocks: 'blocos' };
const view = storedChoice('files-view', views, 'list');
const hidden = ref(false);
const shown = ref(PAGE);
let request = 0;

const ready = computed(() => props.online && !!props.capability?.enabled);
const crumbs = computed(() => {
  const parts = path.value.split('/').filter(Boolean);
  return [{ name: 'telefone', path: '' }, ...parts.map((name, i) => ({ name, path: parts.slice(0, i + 1).join('/') }))];
});
const hiddenCount = computed(() => entries.value.filter((e) => e.name.startsWith('.')).length);
const names = new Intl.Collator('pt-BR', { numeric: true, sensitivity: 'base' });
const rows = computed(() => {
  const q = plain(props.query);
  return entries.value
    .filter((e) => (hidden.value || !e.name.startsWith('.')) && plain(e.name).includes(q))
    .sort((a, b) =>
      Number(b.is_dir) - Number(a.is_dir)
      || (order.value === 'recent' ? Date.parse(b.modified ?? '') - Date.parse(a.modified ?? '') || 0 : 0)
      || names.compare(a.name, b.name));
});
const selectedSize = computed(() => entries.value.reduce((sum, e) => sum + (selected.value.has(e.name) ? e.size : 0), 0));

const message = computed(() => {
  if (!props.capability) return '';
  if (!props.capability.available) return 'Atualize o syno no telefone para ver os arquivos dele aqui.';
  if (!props.capability.enabled) return 'Veja as pastas do telefone, baixe e envie arquivos.';
  return props.online ? '' : 'Os arquivos aparecem quando o telefone se conectar.';
});

const join = (name: string) => (path.value ? `${path.value}/${name}` : name);

async function load() {
  const current = ++request;
  if (!ready.value) {
    entries.value = [];
    loading.value = false;
    return;
  }
  loading.value = true;
  error.value = '';
  try {
    const listing = await invoke<{ entries: FileEntry[]; truncated: boolean; thumbnails: boolean; can_create: boolean }>('list_files', { deviceId: props.device.id, path: path.value });
    if (current !== request) return;
    entries.value = listing.entries;
    truncated.value = listing.truncated;
    thumbnails.value = listing.thumbnails;
    canCreate.value = listing.can_create;
    const there = new Set(listing.entries.map((e) => e.name));
    selected.value = new Set([...selected.value].filter((name) => there.has(name)));
  } catch (e) {
    if (current !== request) return;
    entries.value = [];
    error.value = String(e);
  }
  loading.value = false;
}

function go(to: string) {
  if (to === path.value) return load();
  path.value = to;
}

function clicked(entry: FileEntry) {
  if (entry.is_dir) return go(join(entry.name));
  if (!selected.value.delete(entry.name)) selected.value.add(entry.name);
}

async function download() {
  busy.value = 'download';
  const paths = rowsSelected().map(join);
  try {
    await invoke('download_files', { deviceId: props.device.id, paths });
    selected.value = new Set();
    props.notify(paths.length === 1 ? 'Arquivo baixado, em Downloads/syno' : `${paths.length} arquivos baixados, em Downloads/syno`);
  } catch (e) {
    props.notify(String(e), true);
  }
  busy.value = null;
}

async function startFolder() {
  show('main');
  newFolder.value = '';
  await nextTick();
  nameInput.value?.focus();
}

async function createFolder() {
  const name = newFolder.value?.trim();
  if (!name || creating.value) return;
  creating.value = true;
  try {
    await invoke('create_folder', { deviceId: props.device.id, path: path.value, name });
    newFolder.value = null;
    props.notify(`Pasta ${name} criada`);
    await load();
  } catch (e) {
    // O nome fica, para corrigir.
    props.notify(String(e), true);
  }
  creating.value = false;
}

/** O PC pergunta onde guardar. */
async function synchronize() {
  show('main');
  try {
    if (await invoke<boolean>('add_synced_folder', { deviceId: props.device.id, path: path.value })) props.notify('Sincronizando');
  } catch (e) {
    props.notify(String(e), true);
  }
}

/** A sincronização que cobre a pasta aberta, seja ela ou uma acima. */
const current = computed(() => props.synced.find((f) => path.value === f.remote || path.value.startsWith(`${f.remote}/`)));

/** O que a linha de cima mostra: os comandos de sempre, os menos usados ou os da sincronização. */
const panel = ref<'main' | 'more' | 'sync'>('main');
/** `parar` espera a confirmação. */
const stopping = ref(false);

function show(next: typeof panel.value) {
  panel.value = next;
  stopping.value = false;
}
watch(() => current.value?.id, () => show('main'));

const syncShort = computed(() => {
  const f = current.value;
  if (!f) return '';
  if (f.progress) return f.progress[1] ? `${f.progress[0]} de ${f.progress[1]}` : 'sincronizando…';
  // O resto da explicação aparece ao abrir.
  if (f.problem) return f.problem.split(';')[0];
  return f.last_sync ? ago(f.last_sync, props.now) : 'ainda não sincronizada';
});
const syncDetail = computed(() => {
  const f = current.value;
  if (!f) return '';
  // O começo já está no selo.
  const rest = f.problem && !f.progress ? f.problem.split(';').slice(1).join(';').trim() : '';
  return rest || `${f.local} · ${f.files === 1 ? '1 arquivo' : `${f.files} arquivos`}`;
});

async function syncNow() {
  try {
    await invoke('sync_folder', { id: current.value!.id });
  } catch (e) {
    props.notify(String(e), true);
  }
}

async function stopSync() {
  try {
    await invoke('remove_synced_folder', { id: current.value!.id });
    props.notify('Sincronização desfeita. Os arquivos ficaram no PC');
  } catch (e) {
    props.notify(String(e), true);
  }
}

/** O que o ícone da pasta diz; vazio se ela não tem a ver com sincronização. */
function syncMark(entry: FileEntry): { state: 'ok' | 'busy' | 'problem' | 'inside'; label: string } | null {
  if (!entry.is_dir) return null;
  const full = join(entry.name);
  const own = props.synced.find((f) => full === f.remote);
  if (own?.progress) return { state: 'busy', label: 'sincronizando' };
  if (own?.problem) return { state: 'problem', label: 'sincronizada, com problema' };
  if (own) return { state: 'ok', label: 'sincronizada' };
  return props.synced.some((f) => f.remote.startsWith(`${full}/`)) ? { state: 'inside', label: 'tem pasta sincronizada dentro' } : null;
}

const marks = computed(() => new Map(rows.value.slice(0, shown.value).map((e) => [e.name, syncMark(e)])));

const rowsSelected = () => entries.value.filter((e) => selected.value.has(e.name)).map((e) => e.name);

async function upload() {
  busy.value = 'upload';
  const folder = path.value;
  try {
    const count = await invoke<number>('send_files', { deviceId: props.device.id, folder });
    if (count) props.notify(count === 1 ? 'Arquivo enviado para o telefone' : `${count} arquivos enviados para o telefone`);
  } catch (e) {
    props.notify(String(e), true);
  }
  busy.value = null;
  if (path.value === folder) await load();
}

const files = (n: number) => (n === 1 ? '1 arquivo' : `${n} arquivos`);

async function uploadFolder() {
  busy.value = 'folder';
  const folder = path.value;
  try {
    const done = await invoke<{ name: string; sent: number; skipped: number; failed: string[] } | null>('send_folder', { deviceId: props.device.id, folder });
    if (done) {
      const parts = [`${done.name}: ${files(done.sent)} para o telefone`];
      if (done.skipped) parts.push(`${done.skipped} já ${done.skipped === 1 ? 'estava' : 'estavam'} lá`);
      if (done.failed.length) parts.push(`${done.failed.length} não ${done.failed.length === 1 ? 'foi' : 'foram'}, como ${done.failed[0]}`);
      props.notify(parts.join('; '), !!done.failed.length);
    }
  } catch (e) {
    props.notify(String(e), true);
  }
  busy.value = null;
  if (path.value === folder) await load();
}

// Trocar de pasta ou de telefone começa do zero.
watch([path, () => props.device.id], () => {
  entries.value = [];
  selected.value = new Set();
  shown.value = PAGE;
  newFolder.value = null;
  show('main');
  emit('navigated');
  load();
});
watch(ready, load);
onMounted(load);
onUnmounted(() => { request++; });
</script>

<template>
  <main class="files">
    <div v-if="message" class="notice">
      <p>{{ message }}</p>
      <button v-if="capability?.available && !capability.enabled" class="primary" @click="emit('toggle', 'FileManager', true)">ligar</button>
    </div>
    <template v-else>
      <div class="bar">
        <nav class="mono" aria-label="Pasta atual">
          <template v-for="(c, i) in crumbs" :key="c.path">
            <span v-if="i" class="faint" aria-hidden="true">/</span>
            <button :class="{ current: i === crumbs.length - 1 }" :aria-current="i === crumbs.length - 1 ? 'page' : undefined" @click="go(c.path)">{{ c.name }}</button>
          </template>
          <button v-if="current" class="chip" :class="{ on: panel === 'sync', problem: current.problem && !current.progress, busy: current.progress }" :aria-expanded="panel === 'sync'" :aria-label="`Sincronização: ${syncShort}`" @click="show(panel === 'sync' ? 'main' : 'sync')">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="SYNC_ICON" /></svg><span>{{ syncShort }}</span>
          </button>
          <span v-if="current && panel === 'sync'" class="detail">{{ syncDetail }}</span>
        </nav>
        <div class="tools">
          <template v-if="panel === 'sync' && current">
            <template v-if="stopping">
              <button class="link" title="Os arquivos ficam no PC" @click="stopSync">parar mesmo</button>
              <button class="link" @click="stopping = false">voltar</button>
            </template>
            <template v-else>
              <button class="link" :disabled="!online || !!current.progress" @click="syncNow">sincronizar agora</button>
              <button class="link" @click="stopping = true">parar</button>
              <button class="link now" @click="show('main')">menos</button>
            </template>
          </template>
          <template v-else-if="panel === 'more'">
            <button v-if="path && !error && !current" class="link" title="Trazer para uma pasta do PC" @click="synchronize">sincronizar esta pasta</button>
            <button v-if="canCreate && !error" class="link" @click="startFolder">nova pasta</button>
            <button v-if="hiddenCount" class="link" :aria-pressed="hidden" @click="hidden = !hidden">{{ hidden ? 'esconder ocultos' : `mostrar ocultos, ${hiddenCount}` }}</button>
            <button class="link" :disabled="loading" @click="load">atualizar</button>
            <button class="link now" @click="show('main')">menos</button>
          </template>
          <template v-else>
            <CycleButton v-model="view" label="ver" :options="views" />
            <CycleButton v-model="order" label="ordem" :options="orders" />
            <button class="link" @click="show('more')">mais</button>
          </template>
        </div>
      </div>

      <form v-if="newFolder !== null" class="new-folder" @submit.prevent="createFolder" @keydown.esc="newFolder = null">
        <input ref="nameInput" v-model="newFolder" maxlength="120" placeholder="nome da pasta" aria-label="Nome da nova pasta" />
        <button class="link" type="submit" :disabled="!newFolder.trim() || creating">{{ creating ? 'criando…' : 'criar' }}</button>
        <button class="link" type="button" @click="newFolder = null">cancelar</button>
      </form>
      <div v-if="error" class="notice">
        <p>{{ error }}</p>
        <button class="primary" @click="load">tentar de novo</button>
      </div>
      <p v-else-if="!rows.length" class="none">{{ loading ? 'abrindo…' : query ? 'nada encontrado' : hiddenCount ? 'só há itens ocultos' : 'pasta vazia' }}</p>
      <div v-else :class="view" :aria-busy="loading">
        <button
          v-for="e in rows.slice(0, shown)"
          :key="e.name"
          class="row entry"
          :class="{ on: selected.has(e.name) }"
          :aria-pressed="e.is_dir ? undefined : selected.has(e.name)"
          @click="clicked(e)"
        >
          <FileThumb v-if="view === 'blocks' && thumbnails && !e.is_dir && hasThumbnail(e.name)" :key="`${join(e.name)}|${e.modified}`" :device-id="device.id" :path="join(e.name)" :version="`${e.modified}|${e.size}`" :selected="selected.has(e.name)" />
          <svg v-else viewBox="0 0 24 24" aria-hidden="true"><path :d="e.is_dir ? 'M3 6h6l2 2h10v11H3z' : selected.has(e.name) ? 'M5 12.5l4.5 4.5L19 7.5' : 'M14 3H6v18h12V7zM14 3v4h4'" /></svg>
          <span class="name" :title="e.name">{{ e.name }}</span>
          <span v-if="marks.get(e.name)" class="sync" :class="marks.get(e.name)!.state" role="img" :aria-label="marks.get(e.name)!.label" :title="marks.get(e.name)!.label">
            <svg viewBox="0 0 24 24" aria-hidden="true"><path :d="SYNC_ICON" /></svg>
          </span>
          <span class="mono size">{{ e.is_dir ? '' : fileSize(e.size) }}</span>
          <span class="mono date">{{ e.modified ? shortDate(e.modified) : '' }}</span>
        </button>
        <button v-if="rows.length > shown" class="link" @click="shown += PAGE">ver mais {{ rows.length - shown }}</button>
        <p v-if="truncated" class="faint">Esta pasta tem itens demais; só os primeiros {{ entries.length }} aparecem.</p>
      </div>

      <div v-if="!error" class="actions">
        <button class="primary" :disabled="!selected.size || !!busy" @click="download">
          {{ busy === 'download' ? 'baixando…' : selected.size ? `baixar ${selected.size}, ${fileSize(selectedSize)}` : 'baixar' }}
        </button>
        <button class="secondary" :disabled="!!busy || loading" @click="upload">{{ busy === 'upload' ? 'enviando…' : 'enviar arquivos' }}</button>
        <button v-if="canCreate" class="secondary" :disabled="!!busy || loading" @click="uploadFolder">{{ busy === 'folder' ? 'enviando…' : 'enviar uma pasta' }}</button>
        <button v-if="selected.size && !busy" class="link" @click="selected = new Set()">limpar seleção</button>
      </div>
    </template>
  </main>
</template>

<style scoped>
.files { min-height: 100%; display: flex; flex-direction: column; border-top: 1px solid var(--raised); }
.bar { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0 24px; }
.bar nav { min-width: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 0 4px; font-size: 13px; }
.bar nav button { min-height: 44px; padding: 0 6px; color: var(--secondary); overflow-wrap: anywhere; }
.bar nav button:hover, .bar nav .current { color: var(--fg); }
.bar nav button:first-child { margin-left: -6px; }
.bar nav .chip { min-height: 30px; max-width: 100%; margin-left: 8px; padding: 0 12px; display: flex; align-items: center; gap: 8px; border-radius: 15px; background: var(--surface); font-size: 12px; }
.bar nav .chip:hover, .bar nav .chip.on { background: var(--raised); }
.chip span { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.chip svg { flex: none; width: 16px; height: 16px; stroke-width: 1.6; color: var(--accent-text); }
.bar nav .chip.problem, .chip.problem svg { color: var(--danger); }
.chip.busy svg { animation: turn 1.6s linear infinite; }
.detail { min-width: 0; margin-left: 8px; font-size: 12px; color: var(--secondary); overflow-wrap: anywhere; }
.tools { display: flex; flex-wrap: wrap; gap: 0 16px; }
.new-folder { display: flex; align-items: center; gap: 16px; padding: 4px 0 8px; }
.new-folder input { flex: 0 1 320px; min-width: 0; min-height: 44px; padding: 0 14px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); color: var(--fg); font: 13px var(--font-mono); }
.list { margin: 0 -12px; }
.entry svg { flex: none; width: 20px; height: 20px; color: var(--secondary); }
.entry.on { background: var(--surface); }
.entry.on svg { color: var(--accent-text); }
.name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.sync { flex: none; display: grid; }
.list .entry .name { flex: 0 1 auto; }
.list .entry .sync { margin-right: auto; }
.list .entry .name:not(:has(+ .sync)) { margin-right: auto; }
.entry .sync svg, .blocks .entry .sync svg { width: 16px; height: 16px; margin: 0; stroke-width: 1.6; color: var(--accent-text); }
.entry .sync.inside svg { color: var(--faint); }
.entry .sync.problem svg { color: var(--danger); }
.sync.busy svg { animation: turn 1.6s linear infinite; }
@keyframes turn { to { transform: rotate(360deg); } }
@media (prefers-reduced-motion: reduce) { .sync.busy svg, .chip.busy svg { animation: none; } }
.blocks .sync { position: absolute; top: 16px; right: 16px; }
.size { width: 76px; text-align: right; }
.date { width: 104px; text-align: right; }
.list .link, .list .faint { margin-left: 12px; }
.blocks { display: grid; grid-template-columns: repeat(auto-fill, minmax(148px, 1fr)); gap: 12px; padding: 6px 0 12px; }
.blocks .entry { position: relative; overflow: hidden; min-width: 0; min-height: 136px; padding: 16px; border-radius: 16px; flex-direction: column; align-items: flex-start; justify-content: flex-start; gap: 4px; background: var(--surface); }
.blocks .entry:hover, .blocks .entry.on { background: var(--raised); }
.blocks .entry svg { width: 32px; height: 32px; margin-bottom: 8px; stroke-width: 1.2; }
.blocks .name { flex: none; width: 100%; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; white-space: normal; overflow-wrap: anywhere; }
.blocks .size, .blocks .date { width: auto; text-align: left; }
.blocks .size:empty { display: none; }
.blocks .size { margin-top: auto; }
.blocks .link, .blocks .faint { grid-column: 1 / -1; justify-self: start; }
.none, .notice { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 18px; padding: 40px 0; text-align: center; font-size: 20px; font-weight: 300; letter-spacing: -0.02em; color: var(--secondary); }
.notice p { max-width: 560px; }
.actions { position: sticky; bottom: 0; margin-top: auto; padding: 12px 0 0; display: flex; flex-wrap: wrap; align-items: center; gap: 8px 16px; background: var(--bg); }
.secondary { min-height: 44px; padding: 0 18px; border-radius: 12px; background: var(--raised); font: 500 13px var(--font-mono); }
.secondary:disabled { color: var(--label); }
</style>
