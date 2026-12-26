export interface DeviceInfo {
  id: string;
  name: string;
  platform: string;
  os_version: string;
  app_version: string;
  last_seen: string;
}

export interface CapabilityStatus {
  enabled: boolean;
  /** Os dois dispositivos têm o recurso. */
  available: boolean;
  /** Este app já tem o recurso. */
  implemented: boolean;
}

/** Espelha `StatusSnapshot` do backend. Tamanhos em bytes. */
export interface DeviceStatus {
  battery_level: number;
  charging: boolean;
  power_saver: boolean;
  temperature_celsius: number | null;
  storage_total: number;
  storage_free: number;
  memory_total: number;
  memory_free: number;
  wifi_dbm: number | null;
  received_at: string;
  /** `null` se o syno do telefone for antigo. */
  peripherals: { bluetooth_granted: boolean; items: Peripheral[] } | null;
}

/** Espelha `Peripheral` do protocolo. */
export interface Peripheral {
  name: string;
  kind: string;
  connection: string;
  /** De 0 a 100; `null` se o aparelho não informa. */
  battery: number | null;
}

/** Espelha `PhoneNotifications` do backend. */
export interface PhoneNotifications {
  /** `false` quando falta a permissão no Android. */
  granted: boolean;
  items: PhoneNotification[];
}

export interface PhoneNotification {
  id: string;
  app: string;
  title: string;
  text: string;
  icon: string | null;
  actions: { id: string; title: string; reply: boolean }[];
  timestamp: string;
  dismissible: boolean;
}

/** Espelha `Player` do backend. Tempos em milissegundos. */
export interface MediaPlayer {
  /** `false` quando falta a permissão no Android. */
  granted: boolean;
  media: Media | null;
}

export interface Media {
  app: string;
  title: string;
  artist: string;
  album: string;
  artwork: string | null;
  playing: boolean;
  position: number;
  /** `null` em transmissões ao vivo. */
  duration: number | null;
  speed: number;
  /** De 0 a 100; `null` quando não dá para mudar. */
  volume: number | null;
  can_next: boolean;
  can_previous: boolean;
  can_seek: boolean;
}

/** `silent` é `null` sem o acesso ao "não perturbe"; `torch`, sem lanterna livre. */
export interface PhoneControls {
  silent: boolean | null;
  torch: boolean | null;
}

export interface PairingOffer {
  code: string;
  qr_svg: string;
  expires_in_secs: number;
}

/** Espelha `emit_file_transfer` do backend. Tamanhos em bytes. */
export interface Transfer {
  id: string;
  deviceId: string;
  name: string;
  size: number;
  transferred: number;
  incoming: boolean;
  /** Baixado pela aba de arquivos, que já avisa como terminou. */
  requested: boolean;
  /** `waiting`: a conexão caiu e o envio continua sozinho se ela voltar. */
  state: 'active' | 'waiting' | 'done' | 'failed';
  /** Onde ficou, ao receber. */
  folder: string | null;
  error: string | null;
}

/** Espelha `FileEntry` do protocolo. */
export interface FileEntry {
  name: string;
  is_dir: boolean;
  /** Em bytes; 0 para pastas. */
  size: number;
  modified: string | null;
}

/** Espelha `PhoneApp` do backend. */
export interface PhoneApp {
  package: string;
  name: string;
  version: string;
  icon: string | null;
  updated: string;
  /** `null` se o syno do telefone for antigo. */
  installed: string | null;
}

/** Espelha `ShelfItem` do backend. */
export interface ShelfItem {
  id: string;
  added: string;
  from: string;
  text: string | null;
  /** Só em arquivos. */
  name: string | null;
  size: number;
  image: boolean;
  /** O conteúdo já está neste PC. */
  ready: boolean;
}

/** Espelha `SyncedFolder` do núcleo. */
export interface SyncedFolder {
  id: string;
  device_id: string;
  /** Pasta do telefone, relativa à raiz. */
  remote: string;
  local: string;
  last_sync: string | null;
  /** Por que a última rodada falhou, ou o que ficou de fora dela. */
  problem: string | null;
  files: number;
  /** Vistos e total; nulo se está parada. */
  progress: [number, number] | null;
}

/** Espelha `TimelineEntry` do núcleo. */
export type TimelineEntry = { device_id: string; time: string } & (
  | { kind: 'connected' | 'disconnected' | 'text_sent' | 'text_received' | 'image_sent' | 'image_received' }
  | { kind: 'file_sent'; name: string }
  | { kind: 'file_received'; name: string; folder: string | null }
  | { kind: 'file_failed'; name: string; incoming: boolean; error: string }
);

export function describeEntry(e: TimelineEntry, peer: string): { what: string; info: string } {
  switch (e.kind) {
    case 'connected': return { what: `${peer} conectado`, info: 'Pela rede local' };
    case 'disconnected': return { what: `${peer} desconectado`, info: 'Fora de alcance' };
    case 'text_sent': return { what: 'Texto copiado', info: `Enviado para ${peer}` };
    case 'text_received': return { what: 'Texto copiado', info: `Recebido de ${peer}` };
    case 'image_sent': return { what: 'Imagem copiada', info: `Enviada para ${peer}` };
    case 'image_received': return { what: 'Imagem copiada', info: `Recebida de ${peer}` };
    case 'file_sent': return { what: e.name, info: `Enviado para ${peer}` };
    case 'file_received': return { what: e.name, info: `Recebido de ${peer}${e.folder ? `, em ${e.folder}` : ''}` };
    case 'file_failed': return { what: e.name, info: `${e.incoming ? 'Não recebido' : 'Não enviado'}: ${e.error}` };
  }
}

export const capabilityGroups: { name: string; items: Record<string, string> }[] = [
  {
    name: 'copiar e enviar',
    items: {
      ClipboardText: 'Texto copiado',
      ClipboardImage: 'Imagens copiadas',
      ClipboardHistory: 'Histórico do clipboard',
      Shelf: 'Prateleira',
      FileTransfer: 'Enviar arquivos',
      FileManager: 'Arquivos do telefone',
      SyncedFolders: 'Pastas sincronizadas',
      PcFileBrowser: 'Arquivos do PC no telefone',
    },
  },
  {
    name: 'avisos e conversas',
    items: {
      Notifications: 'Notificações',
      NotificationReply: 'Responder notificações',
      NotificationActions: 'Ações de notificação',
      Calls: 'Chamadas',
      CallHistory: 'Histórico de chamadas',
      Messages: 'Mensagens',
      MessagesSend: 'Enviar mensagens',
      MessagesMms: 'MMS',
    },
  },
  {
    name: 'tela e apps',
    items: {
      ScreenMirroring: 'Espelhar tela',
      ScreenRecording: 'Gravar tela',
      PhoneApps: 'Apps do telefone no PC',
      TouchInput: 'Toque na tela espelhada',
      KeyboardInput: 'Teclado do PC no telefone',
      PhoneControls: 'Controles do telefone',
      Webcam: 'Telefone como webcam',
      PhotoScan: 'Foto e digitalização',
    },
  },
  {
    name: 'telefone como controle',
    items: {
      Touchpad: 'Touchpad',
      AirMouse: 'Mouse por movimento',
      Keyboard: 'Teclado',
      VoiceTyping: 'Ditado por voz',
      PresentationRemote: 'Controle de apresentação',
      Deck: 'Painel de botões',
      CommandPalette: 'Paleta de comandos',
    },
  },
  {
    name: 'som',
    items: {
      MediaControls: 'Controles de mídia',
      PhoneSpeaker: 'Telefone como caixa de som',
      PhoneMic: 'Telefone como microfone',
      PcAudioToPhone: 'Áudio do PC no telefone',
    },
  },
  {
    name: 'aparelhos',
    items: {
      Battery: 'Estado do telefone',
      FindDevice: 'Encontrar telefone',
      ConnectionDoctor: 'Diagnóstico de conexão',
      PcLock: 'Bloquear o PC',
      PcSleep: 'Suspender o PC',
      PcWake: 'Acordar o PC',
    },
  },
];

export function capabilityLabel(key: string): string {
  return capabilityGroups.find((g) => key in g.items)?.items[key] ?? key;
}

const number = new Intl.NumberFormat('pt-BR', { maximumFractionDigits: 1 });

/** Armazenamento é vendido em GB decimais; memória, em GB binários. */
export const storageGb = (bytes: number) => `${number.format(Math.round(bytes / 1e9))} GB`;
export const memoryGb = (bytes: number) => number.format(bytes / 2 ** 30);
export const celsius = (value: number) => `${number.format(value)} °C`;

export function fileSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  const units = ['kB', 'MB', 'GB', 'TB'];
  let value = bytes / 1000;
  let unit = 0;
  while (value >= 999.95 && unit < units.length - 1) {
    value /= 1000;
    unit++;
  }
  return `${number.format(value)} ${units[unit]}`;
}

export function shortDate(date: string): string {
  return new Date(date).toLocaleDateString('pt-BR', { day: '2-digit', month: '2-digit', year: 'numeric' });
}

export function wifiLabel(dbm: number | null): string {
  if (dbm === null) return 'wi-fi sem leitura';
  return `wi-fi, sinal ${dbm >= -60 ? 'forte' : dbm >= -72 ? 'médio' : 'fraco'}`;
}

export function trackTime(ms: number): string {
  const total = Math.floor(ms / 1000);
  const hours = Math.floor(total / 3600);
  const minutes = Math.floor(total / 60) % 60;
  const seconds = String(total % 60).padStart(2, '0');
  return hours ? `${hours}:${String(minutes).padStart(2, '0')}:${seconds}` : `${minutes}:${seconds}`;
}

export function clock(date: string | Date = new Date()): string {
  return new Date(date).toLocaleTimeString('pt-BR', { hour: '2-digit', minute: '2-digit' });
}

export function dayLabel(date: string, now: number): string {
  const day = new Date(date);
  const days = Math.round((new Date(now).setHours(0, 0, 0, 0) - new Date(date).setHours(0, 0, 0, 0)) / 86_400_000);
  if (days <= 0) return 'hoje';
  if (days === 1) return 'ontem';
  return day.toLocaleDateString('pt-BR', { day: 'numeric', month: 'long' });
}

export function ago(date: string, now: number): string {
  const minutes = Math.floor((now - new Date(date).getTime()) / 60000);
  if (minutes < 1) return 'agora há pouco';
  if (minutes < 60) return `há ${minutes} min`;
  if (minutes < 24 * 60) return `há ${Math.floor(minutes / 60)} h`;
  const days = Math.floor(minutes / (24 * 60));
  return days === 1 ? 'há 1 dia' : `há ${days} dias`;
}

/** Para filtrar sem depender de acento nem de maiúscula. */
export function plain(text: string): string {
  return text.trim().toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '');
}
