<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue';
import { loadThumbnail } from '../thumbnails';

const props = defineProps<{ deviceId: string; path: string; version: string; selected: boolean }>();

const box = ref<HTMLElement>();
const url = ref<string | null>(null);
let cancel = () => {};
let observer: IntersectionObserver | undefined;

onMounted(() => {
  observer = new IntersectionObserver((seen) => {
    cancel();
    cancel = () => {};
    if (url.value || !seen[seen.length - 1].isIntersecting) return;
    cancel = loadThumbnail(props.deviceId, props.path, props.version, (u) => { url.value = u; });
  });
  observer.observe(box.value!);
});
onUnmounted(() => {
  observer?.disconnect();
  cancel();
});
</script>

<template>
  <span ref="box" class="thumb">
    <img v-if="url" :src="url" alt="">
    <svg v-else-if="!selected" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 5h18v14H3zM3 16l5-5 4 4 3-3 6 6M15 9h.01" /></svg>
    <span v-if="selected" class="check"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 12.5l4.5 4.5L19 7.5" /></svg></span>
  </span>
</template>

<style scoped>
.thumb { position: relative; flex: none; width: calc(100% + 32px); height: 112px; margin: -16px -16px 8px; display: grid; place-items: center; background: var(--raised); color: var(--label); }
img { position: absolute; inset: 0; width: 100%; height: 100%; object-fit: cover; }
svg { width: 28px; height: 28px; stroke-width: 1.2; }
.check { position: absolute; top: 8px; right: 8px; width: 28px; height: 28px; border-radius: 50%; display: grid; place-items: center; background: var(--accent); color: var(--on-accent); }
.check svg { width: 18px; height: 18px; stroke-width: 2; }
</style>
