<script setup lang="ts">
import { computed, nextTick, ref, watch } from 'vue';
import { invoke } from '@tauri-apps/api/core';
import { ago, type CapabilityStatus, type PhoneNotification, type PhoneNotifications } from '../api';

const props = defineProps<{
  deviceId: string;
  online: boolean;
  list: PhoneNotifications | null;
  /** O telefone respondeu que o recurso está desligado lá. */
  refused: boolean;
  capabilities: Record<string, CapabilityStatus>;
  now: number;
}>();

const emit = defineEmits<{ toggle: [key: string, enabled: boolean]; error: [message: string] }>();

const feature = computed(() => props.capabilities.Notifications);
const items = computed(() => (feature.value?.enabled && !props.refused && props.list?.granted ? props.list.items : []));
const dismissible = computed(() => items.value.filter((n) => n.dismissible));

const message = computed(() => {
  if (!feature.value) return '';
  if (!feature.value.available) return 'Atualize o syno no telefone para ver as notificações aqui.';
  if (!feature.value.enabled) return 'Veja e responda as notificações do telefone por aqui.';
  if (props.refused) return 'As notificações estão desligadas no telefone. Ligue em recursos, no app do telefone.';
  if (!props.list) return props.online ? 'Aguardando o telefone enviar as notificações.' : 'As notificações aparecem quando o telefone se conectar.';
  if (!props.list.granted) return 'Falta dar o acesso às notificações: no app do telefone, abra ajustes e toque em dar acesso.';
  return '';
});

/** Notificação com o campo de resposta aberto. */
const replying = ref<{ id: string; actionId: string } | null>(null);
const text = ref('');
const busy = ref<string | null>(null);
const field = ref<HTMLInputElement[]>([]);

// Sumiu do telefone: não há mais a quem responder.
watch(items, (now) => {
  if (replying.value && !now.some((n) => n.id === replying.value!.id)) replying.value = null;
});

const usable = (n: PhoneNotification) =>
  n.actions.filter((a) => props.capabilities[a.reply ? 'NotificationReply' : 'NotificationActions']?.enabled);

async function send(command: string, id: string, args: Record<string, unknown> = {}): Promise<boolean> {
  busy.value = id;
  try {
    await invoke(command, { deviceId: props.deviceId, id, ...args });
    return true;
  } catch (e) {
    emit('error', String(e));
    return false;
  } finally {
    busy.value = null;
  }
}

function act(n: PhoneNotification, action: PhoneNotification['actions'][number]) {
  if (!action.reply) return send('act_on_notification', n.id, { actionId: action.id, reply: null });
  text.value = '';
  replying.value = replying.value?.id === n.id ? null : { id: n.id, actionId: action.id };
  nextTick(() => field.value[0]?.focus());
}

async function reply() {
  const target = replying.value;
  const content = text.value.trim();
  if (!target || !content || busy.value) return;
  // Se falhar, o que foi escrito continua no campo.
  if (await send('act_on_notification', target.id, { actionId: target.actionId, reply: content })) replying.value = null;
}

async function dismissAll() {
  for (const n of dismissible.value) if (!(await send('dismiss_notification', n.id))) return;
}
</script>

<template>
  <section class="card grow">
    <h2 class="mono soft split">
      <span>notificações<template v-if="items.length">, {{ items.length }}</template></span>
      <button v-if="online && dismissible.length > 1" class="link" :disabled="!!busy" @click="dismissAll">limpar tudo</button>
    </h2>
    <template v-if="message">
      <p class="soft message">{{ message }}</p>
      <button v-if="feature?.available && !feature.enabled" class="link now" @click="emit('toggle', 'Notifications', true)">ligar</button>
    </template>
    <p v-else-if="!items.length" class="empty-list">nenhuma por enquanto</p>
    <ul v-else :class="{ dim: !online }">
      <li v-for="n in items" :key="n.id">
        <img v-if="n.icon" :src="n.icon" alt="" /><span v-else class="no-icon" aria-hidden="true"></span>
        <div class="body">
          <p class="mono faint">{{ n.app }} · {{ ago(n.timestamp, now) }}</p>
          <p v-if="n.title" class="title">{{ n.title }}</p>
          <p v-if="n.text" class="text">{{ n.text }}</p>
          <div v-if="online && usable(n).length" class="actions">
            <button v-for="a in usable(n)" :key="a.id" class="link" :disabled="busy === n.id" :aria-expanded="a.reply ? replying?.actionId === a.id && replying.id === n.id : undefined" @click="act(n, a)">{{ a.title }}</button>
          </div>
          <form v-if="online && replying?.id === n.id" @submit.prevent="reply">
            <input ref="field" v-model="text" :aria-label="`Resposta para ${n.title || n.app}`" placeholder="escreva a resposta" @keydown.esc="replying = null" />
            <button class="primary" :disabled="!text.trim() || !!busy">enviar</button>
          </form>
        </div>
        <button v-if="online && n.dismissible" class="dismiss" :aria-label="`Dispensar ${n.title || n.app}`" :disabled="busy === n.id" @click="send('dismiss_notification', n.id)">
          <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M7 7l10 10M17 7L7 17" /></svg>
        </button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.card { padding: 16px 20px; border-radius: 16px; background: var(--surface); }
.grow { flex: 1; }
.dim { opacity: 0.55; }
.split { display: flex; align-items: center; justify-content: space-between; gap: 12px; }
.split .link { min-height: 32px; margin: -8px 0; }
.message { margin-top: 10px; }
.empty-list { margin-top: 10px; font-size: 20px; font-weight: 300; letter-spacing: -0.02em; color: var(--label); }
ul { list-style: none; margin-top: 4px; }
li { display: flex; gap: 14px; padding: 14px 0; border-bottom: 1px solid var(--raised); }
li:last-child { border-bottom: 0; padding-bottom: 0; }
img, .no-icon { flex: none; width: 36px; height: 36px; border-radius: 10px; }
.no-icon { background: var(--raised); }
.body { flex: 1; min-width: 0; }
.title { margin-top: 2px; font-weight: 500; overflow-wrap: anywhere; }
.text { margin-top: 2px; color: var(--secondary); white-space: pre-line; overflow-wrap: anywhere; user-select: text; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 6; overflow: hidden; }
.actions { display: flex; flex-wrap: wrap; gap: 0 16px; margin: 2px 0 -10px; }
.actions .link { padding: 0; }
form { display: flex; gap: 8px; margin-top: 10px; }
form input { flex: 1; min-width: 0; min-height: 44px; padding: 0 14px; border: 1px solid var(--line); border-radius: 12px; background: var(--surface); color: var(--fg); }
form input::placeholder { color: var(--label); }
.dismiss { flex: none; width: 36px; height: 36px; margin: -4px -8px 0 0; display: grid; place-items: center; border-radius: 10px; color: var(--label); }
.dismiss:hover { background: var(--raised); color: var(--fg); }
.dismiss svg { width: 18px; height: 18px; }
</style>
