import { invoke } from '@tauri-apps/api/core';

const LIMIT = 600;
/** O telefone decodifica uma foto inteira para cada uma. */
const AT_ONCE = 4;

const media = /\.(jpe?g|png|webp|gif|bmp|hei[cf]|avif|mp4|m4v|mkv|webm|mov|3gp)$/i;
export const hasThumbnail = (name: string) => media.test(name);

/** Só na memória: nada do telefone fica gravado no PC. */
const cache = new Map<string, string | null>();
const queue: (() => Promise<void>)[] = [];
let running = 0;

async function next() {
  const job = running < AT_ONCE ? queue.shift() : undefined;
  if (!job) return;
  running++;
  await job();
  running--;
  next();
}

/** Devolve como desistir, para o que saiu da tela não atrasar o que entrou. */
export function loadThumbnail(deviceId: string, path: string, version: string, done: (url: string | null) => void): () => void {
  const key = JSON.stringify([deviceId, path, version]);
  const known = cache.get(key);
  if (known !== undefined) {
    done(known);
    return () => {};
  }
  let wanted = true;
  const job = async () => {
    try {
      const url = await invoke<string | null>('file_thumbnail', { deviceId, path });
      cache.set(key, url);
      if (cache.size > LIMIT) cache.delete(cache.keys().next().value!);
      if (wanted) done(url);
    } catch {
      // Sem conexão: fica o ícone, e a próxima visita tenta de novo.
    }
  };
  queue.push(job);
  next();
  return () => {
    wanted = false;
    const index = queue.indexOf(job);
    if (index >= 0) queue.splice(index, 1);
  };
}
