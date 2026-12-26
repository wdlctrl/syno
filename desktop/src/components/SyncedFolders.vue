<script setup lang="ts">
import { invoke } from '@tauri-apps/api/core';
import { ago, type SyncedFolder } from '../api';

const props = defineProps<{ folders: SyncedFolder[]; online: boolean; now: number }>();
const emit = defineEmits<{ open: [path: string]; notify: [message: string, error?: boolean] }>();

function status(f: SyncedFolder): string {
  if (f.progress) return f.progress[1] ? `sincronizando, ${f.progress[0]} de ${f.progress[1]}` : 'sincronizando…';
  if (!f.last_sync) return props.online ? 'ainda não sincronizada' : 'começa quando o telefone se conectar';
  return `${f.files === 1 ? '1 arquivo' : `${f.files} arquivos`} · ${ago(f.last_sync, props.now)}`;
}

async function run(command: string, id: string, done = '') {
  try {
    await invoke(command, { id });
    if (done) emit('notify', done);
  } catch (e) {
    emit('notify', String(e), true);
  }
}
</script>

<template>
  <section aria-label="Pastas sincronizadas">
    <h2 class="mono soft">pastas sincronizadas</h2>
    <ul>
      <li v-for="f in folders" :key="f.id">
        <div>
          <p class="path"><button :title="`Abrir ${f.remote}`" @click="emit('open', f.remote)">{{ f.remote }}</button> <span class="faint" aria-label="para">→</span> <span class="local">{{ f.local }}</span></p>
          <p class="mono soft">{{ status(f) }}</p>
          <p v-if="f.problem && !f.progress" class="problem">{{ f.problem }}</p>
        </div>
        <button class="link" :disabled="!online || !!f.progress" :aria-label="`Sincronizar ${f.remote}`" @click="run('sync_folder', f.id)">sincronizar</button>
        <button class="link" :aria-label="`Parar de sincronizar ${f.remote}`" @click="run('remove_synced_folder', f.id, 'Sincronização desfeita. Os arquivos ficaram no PC')">parar</button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
section { padding: 14px 0 22px; }
ul { list-style: none; }
li { display: flex; align-items: center; gap: 16px; min-height: 60px; padding: 8px 0; border-bottom: 1px solid var(--raised); }
li > div { flex: 1; min-width: 0; }
.path { overflow-wrap: anywhere; }
.path button { text-align: left; }
.path button:hover { color: var(--fg); text-decoration: underline; }
.local { color: var(--secondary); }
.problem { font-size: 13px; color: var(--danger); }
</style>
