import { ref, watch, type Ref } from 'vue';

/** Escolha de aparência que continua valendo depois de fechar o app. */
export function storedChoice<T extends string>(key: string, options: Record<T, string>, initial: NoInfer<T>): Ref<T> {
  const saved = localStorage.getItem(key);
  const choice = ref(saved !== null && Object.keys(options).includes(saved) ? saved : initial) as Ref<T>;
  watch(choice, (value) => localStorage.setItem(key, value));
  return choice;
}
