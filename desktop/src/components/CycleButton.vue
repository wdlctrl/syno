<script setup lang="ts" generic="T extends string">
/** Mostra a opção atual; cada clique passa para a próxima. */
const props = defineProps<{ label: string; options: Record<T, string> }>();
const choice = defineModel<T>({ required: true });

function next() {
  const keys = Object.keys(props.options) as T[];
  choice.value = keys[(keys.indexOf(choice.value) + 1) % keys.length];
}
</script>

<template>
  <button class="link" @click="next">{{ label }}: {{ options[choice] }}</button>
</template>
