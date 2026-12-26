// Typed client for the SnapStation backend.

export interface CameraState {
  state: 'disconnected' | 'idle' | 'previewing' | 'capturing' | 'error';
  message?: string;
}

export interface CameraModel {
  model: string;
  port: string;
  /** gphoto2 (camera on USB) | webcam | mock (test picture) | none */
  backend: string;
  /** Why a connected camera is not in use, in plain words. */
  problem: string | null;
  /** What to change on the camera for better pictures. */
  hint: string | null;
  /** Charge of the camera's battery in percent, if it tells. */
  battery: number | null;
  /** The autofocus is switched off, on the body or the lens. */
  manual_focus: boolean;
  /** The mode dial stands on M: the booth changes nothing. */
  manual: boolean;
  /** On M, but with automatic ISO. */
  auto_iso: boolean;
}

export interface Status {
  version: string;
  setup_complete: boolean;
  event_name: string;
  camera: {
    info: CameraModel;
    state: CameraState;
  };
  photo_count: number;
  printer_count: number;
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
  /** False when known to be unplugged or switched off. */
  connected: boolean;
  /** Announced on the network, but not set up on this box. */
  discovered: boolean;
}

export interface PrinterList {
  printers: PrinterInfo[];
  /** What kept the system from setting up a connected printer. */
  problem: string | null;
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
  /** Transparent PNG laid over the photos (empty = none). */
  frame_url: string;
}

export type Look = 'none' | 'bw' | 'sepia' | 'warm' | 'cool';

/** All simple settings (backend: options.rs). Most belong to the active event. */
export interface Options {
  camera_light: LightMode;
  /** Thirds of a stop. */
  camera_brightness: number;
  /** Brighten photos with dark faces. */
  bright_faces: boolean;
  countdown_seconds: number;
  countdown_sound: boolean;
  shutter_sound: boolean;
  screen_flash: boolean;
  timer_choice: boolean;
  filter_choice: boolean;
  photo_filter: Look;
  frame_enabled: boolean;
  start_text: string;
  mirror_preview: boolean;
  preview_mode: 'live' | 'on_demand' | 'off';
  collage_enabled: boolean;
  collage_layout: string;
  collage_countdown: number;
  collage_review: number;
  collage_paper: 'white' | 'black' | 'brand';
  language: 'de' | 'en';
  kiosk_show_gallery: boolean;
  kiosk_show_print: boolean;
  kiosk_show_qr: boolean;
  qr_logo: boolean;
  allow_delete_gallery: boolean;
  allow_delete_after_capture: boolean;
  kiosk_result_seconds: number;
  gallery_idle_seconds: number;
  airdrop_seconds: number;
  slideshow_enabled: boolean;
  slideshow_idle: number;
  slideshow_interval: number;
  slideshow_random: boolean;
  slideshow_title: boolean;
  auto_print: boolean;
  print_copies: number;
  print_limit: number;
  print_max_copies: number;
  email_enabled: boolean;
  /** Mail is switched on and an account is set up (read only). */
  email_ready: boolean;
  /** Only for a logged-in admin. */
  printer?: string;
  print_media?: string;
  /** Thirds of a stop, on paper only. */
  print_brightness: number;
  /** Steps against the blue tint of photo printers. */
  print_warmth: number;
  keyboard_mode: 'auto' | 'on' | 'off';
  ui_scale: 'normal' | 'large' | 'xlarge';
  pointer_hide_seconds: number;
  admin_lock_minutes: number;
}

export interface ProofField {
  brightness: number;
  warmth: number;
}

export interface SystemInfo {
  version: string;
  disk_total: number | null;
  disk_free: number | null;
  disk_low: boolean;
  can_power: boolean;
}

/** Network export link of an event. */
export interface ExportLink {
  open: boolean;
  path?: string;
  /** Unix seconds; 0 = until closed. */
  until?: number;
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
  host: string;
  port: number;
  user: string;
  from: string;
  has_password: boolean;
}

export interface CameraInfo {
  info: CameraModel;
  state: CameraState;
  /** The webcam chosen by hand, or null for "automatic". */
  camera_index: number | null;
  available: { index: number; name: string }[];
  /** Whether cameras can be driven over USB on this system. */
  tethering: boolean;
  /** Values of the last photo; null without one (or for webcams). */
  shot: Exposure | null;
}

export interface Exposure {
  iso: number | null;
  seconds: number | null;
  aperture: number | null;
  /** Exposure compensation in stops. */
  bias: number | null;
  flash: boolean;
  manual: boolean;
}

/** What the booth sets on a camera on USB (backend: exposure.rs). */
export type LightMode = 'auto' | 'camera' | 'quiet' | 'motion';

/** A photo to judge the picture by; both images are data URLs. */
export interface TestPhoto {
  shot: Exposure | null;
  /** How many faces were found; null when nobody looked. */
  faces: number | null;
  /** The photo was made brighter afterwards, by so many stops. */
  brighter: number;
  whole: string;
  detail: string;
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

/** A picture coming in from a phone (only while the window for it is open). */
export interface AirdropReceive {
  state: 'waiting' | 'incoming' | 'received';
  /** The booth shows up on phones nearby. */
  listening: boolean;
  from: string;
  done: number;
  total: number;
  problem: string;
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
  receive: AirdropReceive | null;
}

export interface EventInfo {
  ulid: string;
  name: string;
  created_at: string;
}

export interface EventSummary extends EventInfo {
  photo_count: number;
  last_photo_at: string | null;
  primary: string;
  background: string;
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

/** Images that belong to the design of an event. */
export type DesignSlot = 'logo' | 'kiosk-bg' | 'frame';
/** Where a picture from a phone or a drive goes. */
export type ImageTarget = DesignSlot | 'background';

/** A USB stick or hard drive, for picking pictures. */
export interface MediaDrive extends Drive {
  state: 'ready' | 'opening' | 'error';
  message: string;
}
export interface MediaEntry {
  name: string;
  folder: boolean;
  size: number;
  changed: number;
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
/** Origin of this server at another of its addresses. */
export function originAt(host: string): string {
  return `${location.protocol}//${host}${location.port ? `:${location.port}` : ''}`;
}
function publicBase(): string {
  if (publicHost) return originAt(publicHost);
  return onBoothDevice() ? '' : location.origin;
}
/** Whether a photo QR code would work for a guest's phone right now. */
export function shareReachable(): boolean {
  return publicBase() !== '';
}

/** The event an admin page was opened for: the server refuses changes once
 *  another event is active, so nothing lands in the wrong one. */
let guardEvent = '';
export function setGuardEvent(ulid: string): void {
  guardEvent = ulid;
}

async function request<T>(url: string, init?: RequestInit): Promise<T> {
  // CSRF defense: the backend requires this custom header on every
  // state-changing admin request (a cross-site request cannot set it).
  const method = (init?.method ?? 'GET').toUpperCase();
  if (method !== 'GET' && method !== 'HEAD') {
    init = {
      ...init,
      headers: {
        ...(init?.headers ?? {}),
        'X-Requested-With': 'SnapStation',
        ...(guardEvent && !url.startsWith('/api/events') ? { 'X-Event': guardEvent } : {}),
      },
    };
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
    throw Object.assign(new Error(message), { status: res.status });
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
  setCamera: (camera_index: number | null) => request<{ ok: boolean }>('/api/camera', json('POST', { camera_index })),
  detectCamera: () =>
    request<{ info: CameraModel }>('/api/camera/detect', {
      method: 'POST',
    }),

  testPhoto: () => request<TestPhoto>('/api/camera/test', { method: 'POST' }),
  capture: (opts: { look?: Look; collage?: boolean } = {}) => request<Photo>('/api/capture', json('POST', opts)),
  deletePhoto: (token: string) =>
    request<{ ok: boolean }>(`/api/photos/${token}`, { method: 'DELETE' }),
  photos: (limit = 60, offset = 0) =>
    request<Photo[]>(`/api/photos?limit=${limit}&offset=${offset}`),

  // Collage / multi-shot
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
      headers: { 'Content-Type': 'application/json', 'X-Requested-With': 'SnapStation' },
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
  printers: () => request<PrinterList>('/api/printers'),
  /** Search and set up new printers; takes some seconds. */
  searchPrinters: () => request<PrinterList>('/api/printers/search', { method: 'POST' }),
  print: (token: string, copies?: number) =>
    request<{ ok: boolean; job_id: number; printer: string; status: string }>('/api/print', json('POST', { token, copies })),
  /** What the numbered fields of the proof sheet stand for. */
  proofFields: () => request<{ fields: ProofField[] }>('/api/print/proof'),
  /** Print the event's latest photo in all these versions on one sheet. */
  printProof: () => request<{ ok: boolean; printer: string }>('/api/print/proof', { method: 'POST' }),
  printJob: (id: number) => request<{ status: string; message: string | null }>(`/api/print/jobs/${id}`),
  /** Throw away everything that waits. */
  clearPrints: () => request<{ ok: boolean }>('/api/print/clear', { method: 'POST' }),
  printJobs: () => request<{ jobs: PrintJobView[] }>('/api/print/jobs'),

  // Sharing
  /** QR code of any address. */
  qrFor: (data: string) => `/api/qr?data=${encodeURIComponent(data)}`,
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
  /** Wait for a picture from a phone (renew while waiting), or stop and drop it. */
  airdropReceive: (on: boolean) => request<{ ok: boolean }>('/api/airdrop/receive', json('POST', { on })),
  airdropImageUrl: () => `/api/airdrop/receive/image?t=${Date.now()}`,
  airdropTake: (target: ImageTarget) => request<{ ok: boolean }>('/api/airdrop/receive/take', json('POST', { target })),

  // Pictures from a phone (link behind a QR code) or a USB drive
  openIntake: (target: ImageTarget) => request<{ token: string; path: string }>('/api/intake', json('POST', { target })),
  intake: (token: string) => request<{ opened: boolean; received: number }>(`/api/intake/${token}`),
  closeIntake: (token: string) => request<{ ok: boolean }>(`/api/intake/${token}`, { method: 'DELETE' }),
  mediaDrives: () => request<{ drives: MediaDrive[] }>('/api/media'),
  mediaFolder: (device: string, path: string) =>
    request<{ entries: MediaEntry[]; more: boolean }>(`/api/media/folder?${new URLSearchParams({ device, path })}`),
  mediaThumb: (device: string, path: string, changed: number) =>
    `/api/media/thumb?${new URLSearchParams({ device, path, v: String(changed) })}`,
  mediaTake: (device: string, path: string, target: ImageTarget) =>
    request<{ ok: boolean }>('/api/media/take', json('POST', { device, path, target })),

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

  // Branding
  getTheme: () => request<Theme>('/api/theme'),
  putTheme: (t: Pick<Theme, 'primary' | 'background' | 'title' | 'subtitle'>) =>
    request<Theme>('/api/theme', json('PUT', t)),
  uploadDesign: (slot: DesignSlot, bytes: Blob) =>
    request<Theme>(`/api/branding/${slot}`, {
      method: 'POST',
      headers: { 'Content-Type': bytes.type || 'application/octet-stream' },
      body: bytes,
    }),
  removeDesign: (slot: DesignSlot) => request<Theme>(`/api/branding/${slot}`, { method: 'DELETE' }),

  // Simple settings
  getOptions: () => request<Options>('/api/options'),
  setOptions: (patch: Partial<Options>) => request<Options>('/api/options', json('PUT', patch)),

  // The box
  system: () => request<SystemInfo>('/api/system'),
  power: (action: 'reboot' | 'poweroff') => request<{ ok: boolean }>('/api/system/power', json('POST', { action })),

  // Events
  currentEvent: () => request<CurrentEvent>('/api/events/current'),
  events: () => request<EventList>('/api/events'),
  createEvent: (name: string, copy_from = '') =>
    request<{ ok: boolean; ulid: string }>('/api/events', json('POST', { name, copy_from })),
  activateEvent: (ulid: string) =>
    request<{ ok: boolean }>(`/api/events/${ulid}/activate`, { method: 'POST' }),
  confirmEvent: () => request<{ ok: boolean }>('/api/events/confirm', { method: 'POST' }),
  renameEvent: (ulid: string, name: string) =>
    request<{ ok: boolean }>(`/api/events/${ulid}`, json('PUT', { name })),
  deleteEvent: (ulid: string) =>
    request<{ ok: boolean; photos: number }>(`/api/events/${ulid}`, { method: 'DELETE' }),
  setEventPrompt: (prompt: boolean) =>
    request<{ ok: boolean }>('/api/events/prompt', json('POST', { prompt })),
  exportLink: (ulid: string) => request<ExportLink>(`/api/events/${ulid}/link`),
  openExportLink: (ulid: string, hours: number) =>
    request<ExportLink>(`/api/events/${ulid}/link`, json('POST', { hours })),
  closeExportLink: (ulid: string) => request<ExportLink>(`/api/events/${ulid}/link`, { method: 'DELETE' }),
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
