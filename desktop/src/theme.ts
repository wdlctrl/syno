import { watch } from 'vue';
import { storedChoice } from './stored';

export const themes = { escuro: 'escuro', claro: 'claro', sistema: 'do sistema' };
export const theme = storedChoice('theme', themes, 'escuro');

const systemLight = matchMedia('(prefers-color-scheme: light)');

function apply() {
  const light = theme.value === 'claro' || (theme.value === 'sistema' && systemLight.matches);
  document.documentElement.dataset.theme = light ? 'claro' : 'escuro';
}

watch(theme, apply, { immediate: true });
systemLight.addEventListener('change', apply);
