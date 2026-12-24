<script setup lang="ts">
import { computed, ref } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { ago, fileSize, type CapabilityStatus, type ShelfItem } from '../api';

const PAGE = 5;

const props = defineProps<{ items: ShelfItem[]; capability?: CapabilityStatus; now: number }>();
const emit = defineEmits<{ toggle: [key: string, enabled: boolean]; notify: [message: string, error?: boolean] }>();

const shown = ref(PAGE);
const busy = ref(false);

const message = computed(() => {
  if (!props.capability) return '';
  if (!props.capability.available) return 'Atualize o syno no telefone para usar a prateleira.';
  if (!props.capability.enabled) return 'Deixe textos e arquivos aqui e pegue depois, no PC ou no telefone.';
  return '';
});

const info = (item: ShelfItem) =>
  [item.from, ago(item.added, props.now), item.name && fileSize(item.size), item.name && !item.ready && 'chegando…'].filter(Boolean).join(' · ');

async function run(command: string, done: string, args: Record<string, unknown> = {}) {
  busy.value = true;
  try {
    // Só o seletor de arquivos devolve algo: quantos foram escolhidos.
    if (await invoke(command, args) !== 0 && done) emit('notify', done);
  } catch (e) {
    emit('notify', String(e), true);
  }
  busy.value = false;
}
</script>

<template>
  <section class="card" aria-label="Prateleira">
    <h2 class="mono soft">prateleira</h2>
    <template v-if="message">
      <p class="soft message">{{ message }}</p>
      <button v-if="capability?.available" class="link" @click="emit('toggle', 'Shelf', true)">ligar</button>
    </template>
    <template v-else>
      <div class="put">
        <button :disabled="busy" @click="run('shelve_copied', 'Guardado na prateleira')">deixar o que copiei</button>
        <button :disabled="busy" @click="run('shelve_files', 'Guardado na prateleira')">deixar arquivos</button>
      </div>
      <ul v-if="items.length">
        <li v-for="item in items.slice(0, shown)" :key="item.id">
          <p class="what" :title="item.name ?? undefined">{{ item.name ?? item.text }}</p>
          <p class="mono faint">{{ info(item) }}</p>
          <div>
            <button v-if="!item.name || item.image" class="link" :disabled="busy || !item.ready" @click="run('copy_from_shelf', 'Copiado, pronto para colar', { id: item.id })">copiar</button>
            <button v-if="item.name" class="link" :disabled="busy || !item.ready" @click="run('save_from_shelf', 'Salvo em Downloads/syno', { id: item.id })">salvar</button>
            <button class="link remove" :aria-label="`Tirar ${item.name ?? 'texto'} da prateleira`" @click="run('unshelve', '', { id: item.id })">tirar</button>
          </div>
        </li>
      </ul>
      <p v-else class="none">vazia</p>
      <button v-if="items.length > shown" class="link" @click="shown += PAGE">ver mais {{ items.length - shown }}</button>
    </template>
  </section>
</template>

<style scoped>
.card { padding: 16px 20px; border-radius: 16px; background: var(--surface); }
ul { list-style: none; margin-top: 6px; }
li { padding: 10px 0 0; }
li + li { border-top: 1px solid var(--fill); }
.what { display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; overflow: hidden; overflow-wrap: anywhere; }
li div { display: flex; gap: 12px; margin-left: -4px; }
.link:disabled { color: var(--soft-text); }
.remove { margin-left: auto; color: var(--soft-text); }
.message { margin-top: 10px; }
.none { margin: 14px 0; font-size: 20px; font-weight: 300; letter-spacing: -0.02em; color: var(--muted); }
.put { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 8px; margin-top: 12px; }
.put button { min-height: 44px; padding: 6px 10px; border-radius: 12px; background: var(--fill); font: 12px var(--font-mono); }
.put button:disabled { color: var(--soft-text); }
</style>
