// Typed client for the SnapStation backend.

export interface CameraState {
  state: 'disconnected' | 'idle' | 'previewing' | 'capturing' | 'error';
  message?: string;
}

export interface Status {
  version: string;
  setup_complete: boolean;
  event_name: string;
  camera: {
    info: { model: string; port: string; backend: string };
    state: CameraState;
  };
  photo_count: number;
  printers: unknown[];
}

export interface Photo {
  id: number;
  ulid: string;
  token: string;
  original_path: string;
  thumb_path: string | null;
  width: number | null;
  height: number | null;
  kind: string;
  created_at: string;
}

export interface SetupStatus {
  complete: boolean;
  event_name: string;
  language: string;
}

export interface ChromaKey {
  enabled: boolean;
  key_color: [number, number, number];
  tolerance: number;
  softness: number;
  despill: number;
}

export interface Calibration {
  key_color: [number, number, number];
  tolerance: number;
  softness: number;
  evenness: number;
  message: string;
}

export interface BackgroundItem {
  ulid: string;
  name: string;
  url: string;
  selected: boolean;
}

export interface Region {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface PrinterInfo {
  name: string;
  is_default: boolean;
  state: 'idle' | 'printing' | 'stopped' | 'unknown';
  message: string;
}

export interface PrintSettings {
  printer: string;
  copies: number;
  media: string;
  auto_print: boolean;
  limit: number;
}

export interface PrintJobView {
  id: number;
  printer: string;
  job_ref: string | null;
  status: string;
  message: string | null;
  created_at: string;
  token: string | null;
}

export interface Theme {
  primary: string;
  background: string;
  logo_url: string;
  title: string;
  subtitle: string;
  kiosk_bg_url: string;
}

export interface KioskSettings {
  show_gallery: boolean;
  show_print: boolean;
  show_qr: boolean;
  result_seconds: number;
  qr_logo: boolean;
  allow_delete_gallery: boolean;
  allow_delete_after_capture: boolean;
  gallery_idle_seconds: number;
}

export interface CollageSettings {
  enabled: boolean;
  /** grid2x2 | strip1x3 | strip1x4 | duo1x2 | grid2x3 */
  layout: string;
  countdown_seconds: number;
  review_seconds: number;
}

/** Shots per collage layout (kept in sync with the backend layout_dims). */
export const COLLAGE_SHOTS: Record<string, number> = {
  grid2x2: 4,
  strip1x3: 3,
  strip1x4: 4,
  duo1x2: 2,
  grid2x3: 6,
};

export interface EmailSettings {
  enabled: boolean;
  host: string;
  port: number;
  user: string;
  from: string;
  has_password: boolean;
}

export interface Comfort {
  language: string;
  slideshow_enabled: boolean;
  slideshow_idle: number;
  slideshow_interval: number;
}

export interface CameraSettings {
  countdown_seconds: number;
  countdown_sound: boolean;
  mirror_preview: boolean;
  camera_index: number;
  /** 'live' | 'on_demand' | 'off' */
  preview_mode: string;
}

export interface CameraInfo {
  info: { model: string; port: string; backend: string };
  state: { state: string; message?: string };
  settings: CameraSettings;
  available: { index: number; name: string }[];
}

/** Guest WiFi state: off | manual (QR only) | pending | active | error. */
export interface HotspotInfo {
  enabled: boolean;
  ssid: string;
  secured: boolean;
  /** The SnapStation OS creates the network itself (with captive portal). */
  managed: boolean;
  state: 'off' | 'manual' | 'pending' | 'active' | 'error';
  message: string;
  /** Address guests reach the booth at while the hotspot is active. */
  host: string;
}

export interface HotspotSettings extends HotspotInfo {
  password: string;
}

/** AirDrop (SnapStation-OS + package snapstation-airdrop). Only the kiosk on
 *  the box itself and logged-in admins may read this. */
export interface AirdropPeer {
  id: string;
  name: string;
  kind: 'phone' | 'tablet' | 'computer';
}

export interface AirdropSend {
  id: string;
  peer: string;
  peerName: string;
  /** asking → sending → finishing → sent | declined | refused | failed | cancelled */
  state: string;
  done: number;
  total: number;
  reason: string;
}

export interface AirdropFinding {
  tone: 'success' | 'warning' | 'error' | 'info';
  text: string;
}

export interface AirdropStatus {
  available: boolean;
  enabled: boolean;
  name: string;
  state: 'unavailable' | 'off' | 'starting' | 'ready' | 'error';
  message: string;
  /** Whether iPhones get woken up via Bluetooth; null = not known yet. */
  bluetooth: boolean | null;
  looking: boolean;
  /** Devices nearby that take AirDrop from contacts only. */
  unwilling: number;
  peers: AirdropPeer[];
  send: AirdropSend | null;
}

export interface EventInfo {
  ulid: string;
  name: string;
  created_at: string;
}

export interface EventSummary extends EventInfo {
  photo_count: number;
  last_photo_at: string | null;
}

export interface CurrentEvent {
  event: EventInfo;
  photo_count: number;
  /** The admin still has to confirm (or switch) the event after this start. */
  confirm_needed: boolean;
}

export interface EventList {
  active: string;
  prompt: boolean;
  events: EventSummary[];
}

export interface Drive {
  device: string;
  name: string;
  size: number;
  fstype: string;
  mountpoint: string | null;
  managed: boolean;
}

export interface ExportJob {
  running: boolean;
  event: string;
  drive: string;
  done: number;
  total: number;
  bytes: number;
  files: string[];
  error: string | null;
  skipped: number;
}

export interface WifiCard {
  device: string;
  driver: string;
  usb: boolean;
  state: string;
  connection: string;
  role: 'client' | 'hotspot' | 'airdrop' | 'free' | 'off';
  ap: boolean;
  airdrop_modes: boolean;
  modes_known: boolean;
  airdrop_support: 'verified' | 'unsupported' | 'unknown';
}

export interface WifiOverview {
  available: boolean;
  cards: WifiCard[];
  wired: { device: string; state: string; connection: string }[];
  hotspot_iface: string;
  airdrop_iface: string;
  hotspot_enabled: boolean;
  airdrop_enabled: boolean;
  addresses: string[];
}

export interface WifiNetwork {
  ssid: string;
  signal: number;
  secured: boolean;
  in_use: boolean;
}

export interface HotspotArrival {
  at: string;
  ip: string;
  first: string;
  lease_to_request: number | null;
  request_to_page: number | null;
  paired: boolean;
}

export interface NetworkInfo {
  ips: string[];
  /** Address chosen by the admin (empty = automatic). */
  selected: string;
  /** Automatic address (empty = the booth is in no network). */
  auto: string;
}

/** Whether this page runs on the booth itself (kiosk browser on localhost). */
export function onBoothDevice(): boolean {
  const host = location.hostname.replace(/^\[|\]$/g, '');
  return host === 'localhost' || host === '::1' || host.startsWith('127.') || host.endsWith('.localhost');
}

// Host phones reach the booth at, for QR/download links (empty = unknown).
let publicHost = '';
export function setPublicHost(host: string): void {
  publicHost = host || '';
}
/** Pick the link host from the network info (admin choice, else automatic). */
export function linkHost(n: NetworkInfo | null | undefined): string {
  return n ? n.selected || n.auto : '';
}
/**
 * Base origin used in QR/download links. Never `localhost`: a phone that
 * scans such a link would look for the photo on itself.
 */
function publicBase(): string {
  if (publicHost) {
    const port = location.port ? `:${location.port}` : '';
    return `${location.protocol}//${publicHost}${port}`;
  }
  return onBoothDevice() ? '' : location.origin;
}
/** Whether a photo QR code would work for a guest's phone right now. */
export function shareReachable(): boolean {
  return publicBase() !== '';
}

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  // CSRF defense: the backend requires this custom header on every
  // state-changing admin request (a cross-site request cannot set it).
  const method = (init?.method ?? 'GET').toUpperCase();
  if (method !== 'GET' && method !== 'HEAD') {
    init = { ...init, headers: { ...(init?.headers ?? {}), 'X-Requested-With': 'SnapStation' } };
  }
  const res = await fetch(url, init);
  if (!res.ok) {
    let message = res.statusText;
    try {
      const body = (await res.json()) as { error?: string };
      if (body.error) message = body.error;
    } catch {
      /* non-JSON error body */
    }
    throw new Error(message);
  }
  return (await res.json()) as T;
}

export const api = {
  status: () => request<Status>('/api/status'),
  setupStatus: () => request<SetupStatus>('/api/setup'),
  submitSetup: (body: { admin_password: string; event_name?: string; language?: string }) =>
    request<{ ok: boolean }>('/api/setup', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }),
  // Auth
  authStatus: () => request<{ authenticated: boolean }>('/api/auth'),
  login: (password: string) =>
    request<{ ok: boolean }>('/api/login', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ password }),
    }),
  logout: () => request<{ ok: boolean }>('/api/logout', { method: 'POST' }),

  // Software update (GitHub)
  updateCheck: () =>
    request<{
      current: string;
      latest: string;
      update_available: boolean;
      release_url: string;
      can_self_update: boolean;
      managed?: boolean;
    }>('/api/update/check'),
  updateApply: () =>
    request<{ ok: boolean; updated_to: string | null; restart_required: boolean; managed?: boolean }>('/api/update/apply', {
      method: 'POST',
    }),

  // Camera / capture settings
  getCamera: () => request<CameraInfo>('/api/camera'),
  setCamera: (s: CameraSettings) =>
    request<{ ok: boolean }>('/api/camera', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(s),
    }),
  detectCamera: () =>
    request<{ info: { model: string; port: string; backend: string } }>('/api/camera/detect', {
      method: 'POST',
    }),

  capture: () => request<Photo>('/api/capture', { method: 'POST' }),
  deletePhoto: (token: string) =>
    request<{ ok: boolean }>(`/api/photos/${token}`, { method: 'DELETE' }),
  photos: (limit = 60, offset = 0) =>
    request<Photo[]>(`/api/photos?limit=${limit}&offset=${offset}`),

  // Collage / multi-shot
  getCollage: () => request<CollageSettings>('/api/collage'),
  setCollage: (s: CollageSettings) =>
    request<{ ok: boolean }>('/api/collage', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(s),
    }),
  composeCollage: (tokens: string[], layout: string) =>
    request<Photo>('/api/collage/compose', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ tokens, layout }),
    }),
  photoUrl: (token: string) => `/p/${token}`,
  thumbUrl: (token: string) => `/p/${token}/thumb`,
  previewStream: () => '/api/preview/stream',

  // Chroma key
  getChroma: () => request<ChromaKey>('/api/chroma'),
  putChroma: (key: ChromaKey) =>
    request<{ ok: boolean }>('/api/chroma', {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(key),
    }),
  calibrate: (region: Region) =>
    request<Calibration>('/api/chroma/calibrate', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(region),
    }),
  /** POSTs the config and returns an object URL for the rendered JPEG (caller revokes it). */
  chromaPreviewBlob: async (key: ChromaKey, view: 'composite' | 'matte'): Promise<string> => {
    const res = await fetch('/api/chroma/preview', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ key, view }),
    });
    if (!res.ok) throw new Error('Vorschau fehlgeschlagen');
    return URL.createObjectURL(await res.blob());
  },

  // Backgrounds
  listBackgrounds: () =>
    request<{ backgrounds: BackgroundItem[]; selected: string }>('/api/backgrounds'),
  uploadBackground: (name: string, bytes: Blob) =>
    request<{ ulid: string }>(`/api/backgrounds?name=${encodeURIComponent(name)}`, {
      method: 'POST',
      headers: { 'Content-Type': bytes.type || 'application/octet-stream' },
      body: bytes,
    }),
  selectBackground: (ulid: string) =>
    request<{ ok: boolean }>('/api/chroma/background', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ ulid }),
    }),
  deleteBackground: (ulid: string) =>
    request<{ ok: boolean }>(`/api/backgrounds/${ulid}`, { method: 'DELETE' }),

  // Printing
  printers: () => request<{ printers: PrinterInfo[]; settings: PrintSettings }>('/api/printers'),
  print: (token: string) =>
    request<{ ok: boolean; job_id: number; printer: string; status: string }>('/api/print', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ token }),
    }),
  printJobs: () => request<{ jobs: PrintJobView[] }>('/api/print/jobs'),
  getPrintSettings: () => request<PrintSettings>('/api/print/settings'),
  setPrintSettings: (s: PrintSettings) =>
    request<{ ok: boolean }>('/api/print/settings', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(s),
    }),

  // Sharing
  qrUrl: (token: string) => `/api/qr?data=${encodeURIComponent(publicBase() + '/d/' + token)}`,
  downloadPageUrl: (token: string) => `${publicBase()}/d/${token}`,
  getNetwork: () => request<NetworkInfo>('/api/network'),
  getHotspot: () => request<HotspotInfo>('/api/hotspot'),
  getHotspotSettings: () => request<HotspotSettings>('/api/hotspot/settings'),
  setHotspot: (s: { enabled: boolean; ssid: string; password: string; airdrop?: boolean; airdropName?: string }) =>
    request<{ ok: boolean }>('/api/hotspot', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(s),
    }),
  getAirdrop: () => request<AirdropStatus>('/api/airdrop'),
  /** Open (and keep renewing) or close the search for devices nearby. */
  airdropLook: (on: boolean) =>
    request<{ ok: boolean }>('/api/airdrop/look', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ on }),
    }),
  airdropSend: (token: string, peer: string) =>
    request<{ id: string }>('/api/airdrop/send', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ token, peer }),
    }),
  airdropCancel: () => request<{ ok: boolean }>('/api/airdrop/cancel', { method: 'POST' }),
  /** How many phones have picked up this photo via the guest WiFi. */
  hotspotPairing: (token: string) =>
    request<{ devices: number }>(`/api/hotspot/pairing?token=${encodeURIComponent(token)}`),
  /** WiFi QR code; `v` busts the image cache after settings change. */
  hotspotQrUrl: (v = '') => `/api/hotspot/qr${v ? `?v=${encodeURIComponent(v)}` : ''}`,
  setNetwork: (host: string) =>
    request<{ ok: boolean }>('/api/network', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ host }),
    }),
  shareEmail: (token: string, to: string) =>
    request<{ ok: boolean }>('/api/share/email', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ token, to }),
    }),
  getEmailSettings: () => request<EmailSettings>('/api/email/settings'),
  setEmailSettings: (s: Omit<EmailSettings, 'has_password'> & { password?: string }) =>
    request<{ ok: boolean }>('/api/email/settings', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(s),
    }),

  // Kiosk behaviour
  getKiosk: () => request<KioskSettings>('/api/kiosk'),
  setKiosk: (s: KioskSettings) =>
    request<{ ok: boolean }>('/api/kiosk', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(s),
    }),

  // Branding
  getTheme: () => request<Theme>('/api/theme'),
  putTheme: (t: Theme) =>
    request<{ ok: boolean }>('/api/theme', {
      method: 'PUT',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(t),
    }),
  uploadLogo: (bytes: Blob) =>
    request<{ ok: boolean; logo_url: string }>('/api/branding/logo', {
      method: 'POST',
      headers: { 'Content-Type': bytes.type || 'application/octet-stream' },
      body: bytes,
    }),
  uploadKioskBg: (bytes: Blob) =>
    request<{ ok: boolean; kiosk_bg_url: string }>('/api/branding/kiosk-bg', {
      method: 'POST',
      headers: { 'Content-Type': bytes.type || 'application/octet-stream' },
      body: bytes,
    }),

  // Comfort
  getComfort: () => request<Comfort>('/api/comfort'),
  setComfort: (c: Comfort) =>
    request<{ ok: boolean }>('/api/comfort', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(c),
    }),

  // Events
  currentEvent: () => request<CurrentEvent>('/api/events/current'),
  events: () => request<EventList>('/api/events'),
  createEvent: (name: string) =>
    request<{ ok: boolean; ulid: string }>('/api/events', json('POST', { name })),
  activateEvent: (ulid: string) =>
    request<{ ok: boolean }>(`/api/events/${ulid}/activate`, { method: 'POST' }),
  confirmEvent: () => request<{ ok: boolean }>('/api/events/confirm', { method: 'POST' }),
  renameEvent: (ulid: string, name: string) =>
    request<{ ok: boolean }>(`/api/events/${ulid}`, json('PUT', { name })),
  deleteEvent: (ulid: string) =>
    request<{ ok: boolean; photos: number }>(`/api/events/${ulid}`, { method: 'DELETE' }),
  setEventPrompt: (prompt: boolean) =>
    request<{ ok: boolean }>('/api/events/prompt', json('POST', { prompt })),
  eventZipUrl: (ulid: string) => `/api/events/${ulid}/export.zip`,
  exportEvent: (ulid: string, device: string) =>
    request<{ ok: boolean }>(`/api/events/${ulid}/export`, json('POST', { device })),
  exportStatus: () => request<{ job: ExportJob | null }>('/api/events/export'),
  drives: () => request<{ drives: Drive[] }>('/api/drives'),
  ejectDrive: (device: string) => request<{ ok: boolean }>('/api/drives/eject', json('POST', { device })),

  hotspotArrivals: () => request<{ arrivals: HotspotArrival[] }>('/api/hotspot/arrivals'),
  airdropDiagnose: () => request<{ findings: AirdropFinding[] } & Record<string, unknown>>('/api/airdrop/diagnose'),

  // Network (WiFi cards)
  wifi: () => request<WifiOverview>('/api/network/wifi'),
  wifiScan: (device: string) =>
    request<{ networks: WifiNetwork[] }>(`/api/network/wifi/scan?device=${encodeURIComponent(device)}`),
  wifiConnect: (device: string, ssid: string, password: string) =>
    request<{ ok: boolean }>('/api/network/wifi/connect', json('POST', { device, ssid, password })),
  wifiDisconnect: (device: string) =>
    request<{ ok: boolean }>('/api/network/wifi/disconnect', json('POST', { device })),
  setWifiRoles: (hotspot_iface: string, airdrop_iface: string) =>
    request<{ ok: boolean }>('/api/network/roles', json('POST', { hotspot_iface, airdrop_iface })),

  changePassword: (current: string, next: string) =>
    request<{ ok: boolean }>('/api/admin/password', json('POST', { current, new: next })),
};

function json(method: string, body: unknown): RequestInit {
  return { method, headers: { 'Content-Type': 'application/json' }, body: JSON.stringify(body) };
}
