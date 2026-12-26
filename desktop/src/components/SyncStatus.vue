<script setup lang="ts">
import { computed, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { ago, type SyncedFolder } from '../api';

const props = defineProps<{ folder: SyncedFolder; online: boolean; now: number }>();
const emit = defineEmits<{ notify: [message: string, error?: boolean] }>();
const stopping = ref(false);

const status = computed(() => {
  const f = props.folder;
  if (f.progress) return f.progress[1] ? `sincronizando, ${f.progress[0]} de ${f.progress[1]}` : 'sincronizando…';
  if (!f.last_sync) return props.online ? 'ainda não sincronizada' : 'começa quando o telefone se conectar';
  return `${f.files === 1 ? '1 arquivo' : `${f.files} arquivos`}, ${ago(f.last_sync, props.now)}`;
});

async function run(command: string, done = '') {
  try {
    await invoke(command, { id: props.folder.id });
    if (done) emit('notify', done);
  } catch (e) {
    emit('notify', String(e), true);
  }
}
</script>

<template>
  <section class="mono" aria-label="Sincronização">
    <p class="soft"><span class="local">→ {{ folder.local }}</span> · {{ status }}</p>
    <div class="tools">
      <button class="link" :disabled="!online || !!folder.progress" @click="run('sync_folder')">sincronizar agora</button>
      <button v-if="!stopping" class="link" @click="stopping = true">parar</button>
      <template v-else>
        <button class="link" title="Os arquivos ficam no PC" @click="run('remove_synced_folder', 'Sincronização desfeita. Os arquivos ficaram no PC')">parar mesmo</button>
        <button class="link" @click="stopping = false">voltar</button>
      </template>
    </div>
    <p v-if="folder.problem && !folder.progress" class="problem">{{ folder.problem }}</p>
  </section>
</template>

<style scoped>
section { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 0 24px; }
p { min-width: 0; overflow-wrap: anywhere; }
.local { color: var(--text); }
.tools { display: flex; flex-wrap: wrap; gap: 0 16px; }
.problem { flex-basis: 100%; padding-bottom: 8px; color: var(--danger); }
</style>
