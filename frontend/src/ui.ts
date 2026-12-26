// Tiny DOM helpers and shared style tokens — no framework, minimal payload.

import { api, type CurrentEvent } from './api';

type Attrs = Record<string, unknown>;

export function h<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  attrs: Attrs = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const el = document.createElement(tag);
  for (const [key, value] of Object.entries(attrs)) {
    if (value == null || value === false) continue;
    if (key === 'class') el.className = String(value);
    // NOTE: deliberately no `innerHTML` sink here — all text goes through
    // `textContent`/child nodes to keep the DOM builder XSS-safe.
    else if (key.startsWith('on') && typeof value === 'function') {
      el.addEventListener(key.slice(2).toLowerCase(), value as EventListener);
    } else if (value === true) el.setAttribute(key, '');
    else el.setAttribute(key, String(value));
  }
  el.append(...children);
  return el;
}

export function clear(node: HTMLElement): void {
  node.replaceChildren();
}

export function sleep(ms: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// ---------------------------------------------------------------------------
// Icons — one outline set (Lucide geometry, ISC), drawn with currentColor so
// hover/disabled states come from CSS. Stroke 2px matches the medium/semibold
// labels they sit next to.
// ---------------------------------------------------------------------------
const ICONS = {
  settings: [
    'M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z',
    'M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z',
  ],
  images: [
    'M3 5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z',
    'M11 9a2 2 0 1 1-4 0 2 2 0 0 1 4 0z',
    'm21 15-3.09-3.09a2 2 0 0 0-2.82 0L6 21',
  ],
  grid: ['M3 3h7v7H3z', 'M14 3h7v7h-7z', 'M14 14h7v7h-7z', 'M3 14h7v7H3z'],
  camera: [
    'M14.5 4h-5L7 7H4a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-3z',
    'M15 13a3 3 0 1 1-6 0 3 3 0 0 1 6 0z',
  ],
  download: ['M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4', 'm7 10 5 5 5-5', 'M12 15V3'],
  trash: [
    'M3 6h18',
    'M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6',
    'M8 6V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2',
  ],
  printer: [
    'M6 9V2h12v7',
    'M6 18H4a2 2 0 0 1-2-2v-5a2 2 0 0 1 2-2h16a2 2 0 0 1 2 2v5a2 2 0 0 1-2 2h-2',
    'M6 14h12v8H6z',
  ],
  retake: ['M3 12a9 9 0 1 0 9-9 9.75 9.75 0 0 0-6.74 2.74L3 8', 'M3 3v5h5'],
  close: ['M18 6 6 18', 'm6 6 12 12'],
  back: ['m12 19-7-7 7-7', 'M19 12H5'],
  logout: ['M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4', 'm16 17 5-5-5-5', 'M21 12H9'],
  monitor: ['M4 3h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z', 'M8 21h8', 'M12 17v4'],
  check: ['M20 6 9 17l-5-5'],
  wifi: ['M12 20h.01', 'M2 8.82a15 15 0 0 1 20 0', 'M5 12.86a10 10 0 0 1 14 0', 'M8.5 16.43a5 5 0 0 1 7 0'],
  alert: ['M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0z', 'M12 8v4', 'M12 16h.01'],
  airdrop: [
    'M4.9 19.1C1 15.2 1 8.8 4.9 4.9',
    'M7.8 16.2c-2.3-2.3-2.3-6.1 0-8.5',
    'M14 12a2 2 0 1 1-4 0 2 2 0 0 1 4 0z',
    'M16.2 7.8c2.3 2.3 2.3 6.1 0 8.5',
    'M19.1 4.9C23 8.8 23 15.1 19.1 19',
  ],
  phone: ['M7 2h10a2 2 0 0 1 2 2v16a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2z', 'M12 18h.01'],
  laptop: [
    'M20 16V7a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v9m16 0H4m16 0 1.28 2.55a1 1 0 0 1-.9 1.45H3.62a1 1 0 0 1-.9-1.45L4 16',
  ],
  plus: ['M5 12h14', 'M12 5v14'],
  pencil: [
    'M21.17 6.81a1 1 0 0 0-3.99-3.99L3.84 16.17a2 2 0 0 0-.5.83l-1.32 4.35a.5.5 0 0 0 .62.62l4.35-1.32a2 2 0 0 0 .83-.5z',
    'm15 5 4 4',
  ],
  drive: [
    'M22 12H2',
    'M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z',
    'M6 16h.01',
    'M10 16h.01',
  ],
  folder: ['M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.7-.9L9.6 3.9A2 2 0 0 0 7.9 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2z'],
  eject: ['M5 19h14', 'm12 5-7 9h14z'],
  calendar: ['M8 2v4', 'M16 2v4', 'M3 6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z', 'M3 10h18'],
  lock: ['M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2z', 'M7 11V7a5 5 0 0 1 10 0v4'],
  palette: [
    'M12 22a10 10 0 1 1 10-10c0 2.2-1.8 4-4 4h-1.5a1.8 1.8 0 0 0-1.4 2.9 1.9 1.9 0 0 1-1.5 3.1z',
    'M7.5 11.5h.01',
    'M10.5 7.5h.01',
    'M15 7.8h.01',
    'M17.6 11.7h.01',
  ],
  scissors: ['M9 6a3 3 0 1 1-6 0 3 3 0 0 1 6 0z', 'M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0z', 'M20 4 8.12 15.88', 'M14.47 14.48 20 20', 'M8.12 8.12 12 12'],
  clock: ['M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0z', 'M12 6v6l4 2'],
  globe: ['M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0z', 'M2 12h20', 'M12 2a15 15 0 0 1 4 10 15 15 0 0 1-4 10 15 15 0 0 1-4-10 15 15 0 0 1 4-10z'],
  mail: ['M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2z', 'm22 7-8.97 5.7a2 2 0 0 1-2.06 0L2 7'],
  home: ['M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-7H9v7H4a1 1 0 0 1-1-1z'],
  power: ['M12 2v10', 'M18.4 6.6a9 9 0 1 1-12.77.04'],
  share: ['M12 15V3', 'm8 7 4-4 4 4', 'M5 12v7a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-7'],
  menu: ['M4 6h16', 'M4 12h16', 'M4 18h16'],
  chevron: ['m9 18 6-6-6-6'],
  minus: ['M5 12h14'],
  keyboard: [
    'M4 5h16a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2z',
    'M6 9h.01',
    'M10 9h.01',
    'M14 9h.01',
    'M18 9h.01',
    'M8 13h.01',
    'M12 13h.01',
    'M16 13h.01',
    'M8 16h8',
  ],
  keyboardHide: ['M4 3h16a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2z', 'M6 7h.01', 'M10 7h.01', 'M14 7h.01', 'M18 7h.01', 'M8 11h8', 'm9 18 3 3 3-3'],
  backspace: ['M20 5H9l-7 7 7 7h11a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2z', 'm18 9-6 6', 'm12 9 6 6'],
  enter: ['M20 4v7a4 4 0 0 1-4 4H4', 'm9 10-5 5 5 5'],
  shift: ['M9 18v-6H5l7-8 7 8h-4v6z'],
  eye: ['M2 12s3.6-7 10-7 10 7 10 7-3.6 7-10 7S2 12 2 12z', 'M15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z'],
  frame: ['M3 3h18v18H3z', 'M7 7h10v8H7z'],
  refresh: [
    'M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8',
    'M21 3v5h-5',
    'M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16',
    'M8 16H3v5',
  ],
} as const;

export type IconName = keyof typeof ICONS;

const SVG_NS = 'http://www.w3.org/2000/svg';

/** Inline SVG icon (decorative: hidden from assistive tech; label the control). */
export function icon(name: IconName, size = 20, extraClass = ''): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, 'svg');
  svg.setAttribute('viewBox', '0 0 24 24');
  // In rem, so icons grow with the text („Größe der Bedienung“).
  svg.style.width = svg.style.height = `${size / 16}rem`;
  svg.setAttribute('fill', 'none');
  svg.setAttribute('stroke', 'currentColor');
  svg.setAttribute('stroke-width', '2');
  svg.setAttribute('stroke-linecap', 'round');
  svg.setAttribute('stroke-linejoin', 'round');
  svg.setAttribute('aria-hidden', 'true');
  svg.setAttribute('class', 'shrink-0 ' + extraClass);
  for (const d of ICONS[name]) {
    const p = document.createElementNS(SVG_NS, 'path');
    p.setAttribute('d', d);
    svg.append(p);
  }
  return svg;
}

// ---------------------------------------------------------------------------
// Shared Tailwind class tokens. Accent colour comes from the themeable
// `--color-brand` CSS variable; `on-brand` is its measured text colour.
// Press feedback scales to 0.96 over 150ms ease-out and never on disabled.
// ---------------------------------------------------------------------------
const press =
  'transition-[scale,filter,background-color,color] duration-150 ease-out ' +
  'not-disabled:active:scale-[0.96]';

const btnBase =
  'inline-flex items-center justify-center gap-2 rounded-[0.875rem] font-semibold px-5 py-3 min-h-12 ' +
  'disabled:opacity-40 disabled:cursor-not-allowed ' +
  press;

export const cls = {
  input:
    'w-full rounded-[0.875rem] bg-slate-950/60 border border-slate-500 px-4 py-3 min-h-12 text-base text-slate-100 ' +
    'placeholder:text-slate-500 outline-none transition-[border-color,box-shadow] duration-150 ' +
    'focus:border-brand focus:ring-2 focus:ring-brand/40 aria-invalid:border-red-400',
  /** Input on a guest screen (follows the event design). */
  guestInput:
    'w-full rounded-[0.875rem] bg-ink/8 border border-ink/50 px-4 py-3 min-h-12 text-base text-ink ' +
    'placeholder:text-ink/60 outline-none focus:border-ink aria-invalid:border-red-400',
  button: btnBase + ' bg-brand text-on-brand hover:brightness-110 not-disabled:active:brightness-95',
  /** Quiet button; follows the text colour, so it works on every event design. */
  ghost: btnBase + ' font-medium bg-ink/12 text-ink hover:bg-ink/20',
  danger: btnBase + ' font-medium bg-red-600 text-white hover:brightness-110',
  /** Control on top of the live camera image. */
  glass:
    'inline-flex items-center justify-center gap-2 rounded-[0.875rem] bg-slate-950/65 text-white font-medium ' +
    'px-4 py-3 min-h-12 whitespace-nowrap shrink-0 hover:bg-slate-950/80 ' +
    press,
  card: 'rounded-[1.25rem] bg-slate-900 p-5 sm:p-6',
  /** Muted helper text with enough contrast on the dark surfaces (≈ 7:1). */
  muted: 'text-sm text-slate-400',
  h1: 'font-display text-3xl font-bold',
  h2: 'font-display text-lg font-semibold',
};

/** Button content: optional leading icon + label. */
export function label(text: string, iconName?: IconName): (Node | string)[] {
  return iconName ? [icon(iconName, 18), h('span', {}, text)] : [text];
}

/** A small spinner for inline "working…" states (buttons, short waits). */
export function spinner(size = 16): HTMLElement {
  return h('span', {
    class: 'inline-block rounded-full border-2 border-current border-r-transparent animate-spin-slow',
    style: `width:${size}px;height:${size}px`,
    'aria-hidden': 'true',
  });
}

/** Put a button into a busy state while `work` runs: spinner, disabled, label
 *  kept for width; restores afterwards. Returns the work's result. */
export async function busy<T>(btn: HTMLButtonElement, work: () => Promise<T>): Promise<T> {
  const prev = [...btn.childNodes];
  const w = btn.offsetWidth;
  btn.disabled = true;
  btn.setAttribute('aria-busy', 'true');
  btn.style.minWidth = w + 'px';
  btn.replaceChildren(spinner(), h('span', {}, btn.textContent?.trim() ?? ''));
  try {
    return await work();
  } finally {
    btn.replaceChildren(...prev);
    btn.disabled = false;
    btn.removeAttribute('aria-busy');
    btn.style.minWidth = '';
  }
}

type Tone = 'info' | 'success' | 'error' | 'warning';
const toneCls: Record<Tone, string> = {
  info: 'text-ink/85',
  success: 'text-emerald-400',
  error: 'text-red-400',
  warning: 'text-amber-300',
};
const toneIcon: Partial<Record<Tone, IconName>> = { success: 'check', error: 'alert', warning: 'alert' };

/** A live status line ("Gespeichert", errors…). Screen readers announce
 *  changes; colour is never the only cue — success/error carry an icon. */
export function statusLine(tag: 'p' | 'span' = 'p'): HTMLElement & {
  show: (text: string, tone?: Tone, clearAfterMs?: number) => void;
} {
  const el = h(tag, {
    class: 'flex w-fit items-center gap-1.5 text-sm min-h-[1.25rem]',
    role: 'status',
    'aria-live': 'polite',
  }) as HTMLElement & { show: (text: string, tone?: Tone, clearAfterMs?: number) => void };
  let timer: number | undefined;
  el.show = (text, tone = 'info', clearAfterMs = 0) => {
    clearTimeout(timer);
    el.className = 'flex w-fit items-center gap-1.5 text-sm min-h-[1.25rem] ' + toneCls[tone];
    const ic = toneIcon[tone];
    el.replaceChildren(...(text && ic ? [icon(ic, 16)] : []), text);
    if (text) el.animate?.([{ opacity: 0 }, { opacity: 1 }], { duration: 150, easing: 'ease-out' });
    if (clearAfterMs > 0) timer = window.setTimeout(() => el.replaceChildren(), clearAfterMs);
  };
  return el;
}

/** Grey placeholder block with a calm shimmer, sized by the caller. */
export function skeleton(extraClass: string): HTMLElement {
  return h('div', { class: 'skeleton rounded-lg ' + extraClass, 'aria-hidden': 'true' });
}

/** Image that fades in once decoded (no line-by-line pop-in), sitting on a
 *  skeleton tile until then. */
export function fadeImg(attrs: Attrs): HTMLImageElement {
  const img = h('img', { decoding: 'async', ...attrs, 'data-fade': true }) as HTMLImageElement;
  const done = () => {
    img.setAttribute('data-loaded', '');
    // Stop the placeholder shimmer behind it (no endless animation per tile).
    img.parentElement?.classList.remove('skeleton');
  };
  if (img.complete && img.naturalWidth) done();
  else {
    img.addEventListener('load', done, { once: true });
    img.addEventListener('error', done, { once: true });
  }
  return img;
}

/** Friendly empty / error state with an icon, a line of text and an action. */
export function emptyState(
  iconName: IconName,
  title: string,
  text: string,
  action?: Node,
): HTMLElement {
  return h(
    'div',
    { class: 'col-span-full flex flex-col items-center text-center gap-3 py-16 px-4 animate-enter' },
    h('div', { class: 'grid place-items-center w-14 h-14 rounded-2xl bg-ink/10 text-ink/80' }, icon(iconName, 26)),
    h('h2', { class: cls.h2 }, title),
    h('p', { class: 'text-sm text-ink/75 max-w-sm text-pretty' }, text),
    action ?? '',
  );
}

/** Page frame of the gallery (guest side, in the design of the event). */
export function guestPage(...content: (Node | string)[]): HTMLElement {
  return h(
    'div',
    {
      class:
        'min-h-dvh max-w-6xl mx-auto px-4 pt-[max(1rem,env(safe-area-inset-top))] ' +
        'pb-[max(4rem,env(safe-area-inset-bottom))]',
    },
    h('main', { class: 'animate-fade-in' }, ...content),
  );
}

// ---------------------------------------------------------------------------
// Admin
// ---------------------------------------------------------------------------

export type AdminKey =
  | 'dashboard'
  | 'events'
  | 'capture'
  | 'design'
  | 'collage'
  | 'chroma'
  | 'share'
  | 'print'
  | 'display'
  | 'times'
  | 'network'
  | 'devices'
  | 'mail'
  | 'security'
  | 'system';

interface NavItem {
  key: AdminKey;
  href: string;
  label: string;
  icon: IconName;
  /** One line for the tiles on the event page. */
  hint?: string;
}

/** Belongs to the chosen event – hidden until one is chosen. */
export const EVENT_NAV: NavItem[] = [
  { key: 'capture', href: '#/capture', label: 'Aufnahme', icon: 'camera', hint: 'Vorschau, Töne, Looks' },
  { key: 'design', href: '#/design', label: 'Design', icon: 'palette', hint: 'Farben, Logo, Fotorahmen' },
  { key: 'collage', href: '#/collage', label: 'Collage', icon: 'grid', hint: 'Mehrere Fotos auf einem Bild' },
  { key: 'chroma', href: '#/chroma', label: 'Hintergrund', icon: 'scissors', hint: 'Greenscreen austauschen' },
  { key: 'share', href: '#/share', label: 'Foto aufs Handy', icon: 'phone', hint: 'QR-Code, Gäste-WLAN, AirDrop' },
  { key: 'print', href: '#/print', label: 'Drucken', icon: 'printer', hint: 'Anzahl, Limit, automatisch' },
  { key: 'display', href: '#/display', label: 'Gäste-Bildschirm', icon: 'monitor', hint: 'Knöpfe, Diashow, Sprache' },
  { key: 'times', href: '#/times', label: 'Zeiten', icon: 'clock', hint: 'Alle Timer auf einen Blick' },
];

/** Belongs to the box, whatever event is running. */
const BOX_NAV: NavItem[] = [
  { key: 'network', href: '#/network', label: 'Internet', icon: 'globe' },
  { key: 'devices', href: '#/devices', label: 'Kamera & Drucker', icon: 'printer' },
  { key: 'mail', href: '#/mail', label: 'E-Mail-Konto', icon: 'mail' },
  { key: 'security', href: '#/security', label: 'Bedienung & Schutz', icon: 'lock' },
  { key: 'system', href: '#/system', label: 'System', icon: 'power' },
];

/** The event the admin is working on (null = none chosen since the start). */
let chosen: CurrentEvent['event'] | null = null;
export function setAdminEvent(current: CurrentEvent | null): void {
  chosen = current && !current.confirm_needed ? current.event : null;
}
export function adminEvent(): CurrentEvent['event'] | null {
  return chosen;
}

/** The brand mark: two viewfinder corners around the lens, together an S. */
export function brandMark(size = 28): SVGSVGElement {
  const svg = document.createElementNS(SVG_NS, 'svg');
  svg.setAttribute('viewBox', '7 7 50 50');
  svg.style.height = `${size / 16}rem`;
  svg.style.width = 'auto';
  svg.setAttribute('aria-hidden', 'true');
  svg.setAttribute('class', 'shrink-0');
  const part = (tag: string, attrs: Record<string, string>) => {
    const el = document.createElementNS(SVG_NS, tag);
    for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
    svg.append(el);
  };
  part('path', {
    d: 'M7 30V24A17 17 0 0 1 24 7H57V18H24A6 6 0 0 0 18 24V30zM57 34V40A17 17 0 0 1 40 57H7V46H40A6 6 0 0 0 46 40V34z',
    fill: '#f4f1f8',
  });
  part('circle', { cx: '32', cy: '32', r: '9', fill: '#ffd447' });
  return svg;
}

const toastEl = (() => {
  let el: ReturnType<typeof statusLine> | null = null;
  return () => {
    if (!el || !el.isConnected) {
      el = statusLine();
      el.dataset.toast = '';
      document.body.append(el);
    }
    return el;
  };
})();

/** Short confirmation at the bottom of the admin ("Gespeichert"). */
export function toast(text: string, tone: Tone = 'success', ms = 2200): void {
  const el = toastEl();
  el.show(text, tone, tone === 'error' ? Math.max(ms, 6000) : ms);
  const base =
    'house fixed z-[60] left-1/2 -translate-x-1/2 bottom-[calc(max(1rem,env(safe-area-inset-bottom))+var(--osk-h))] ' +
    'max-md:mb-14 ' +
    'inline-flex items-center gap-2 rounded-full px-5 py-3 text-sm font-medium empty:hidden max-w-[calc(100vw-2rem)] ' +
    'shadow-[0_12px_40px_rgb(0_0_0/0.5)] ';
  el.className = base + toneCls[tone];
  el.style.background = 'var(--color-slate-700)';
}

function navLink(it: NavItem, active: AdminKey): HTMLElement {
  const on = it.key === active;
  return h(
    'a',
    {
      href: it.href,
      'aria-current': on ? 'page' : false,
      class:
        'flex items-center gap-3 px-3 min-h-11 scroll-mb-24 rounded-xl text-[0.9375rem] font-medium transition-colors duration-150 ' +
        (on ? 'bg-brand text-on-brand' : 'text-slate-300 hover:bg-slate-800 hover:text-slate-100'),
    },
    icon(it.icon, 18),
    h('span', { class: 'truncate' }, it.label),
  );
}

/**
 * Admin page: sidebar with what belongs to the chosen event and what belongs
 * to the box, the page itself, and the chosen event named above the settings
 * and at the bottom right.
 */
export function adminPage(active: AdminKey, title: string, intro: string, ...content: (Node | string)[]): HTMLElement {
  const isEventPage = EVENT_NAV.some((n) => n.key === active);
  const groupTitle = (...c: (Node | string)[]) =>
    h('p', { class: 'px-3 pt-5 pb-1.5 text-[0.8125rem] font-medium text-slate-400' }, ...c);

  const eventBlock = chosen
    ? [
        groupTitle(
          'Event ',
          h('span', { class: 'block font-display text-base font-semibold text-slate-100 break-words' }, chosen.name),
        ),
        ...EVENT_NAV.map((n) => navLink(n, active)),
      ]
    : [
        groupTitle('Event'),
        h(
          'a',
          {
            href: '#/events',
            class: 'mx-3 text-sm text-slate-300 underline underline-offset-4 decoration-slate-500 hover:text-slate-100',
          },
          'Erst ein Event auswählen, dann erscheinen hier seine Einstellungen.',
        ),
      ];

  const logout = h(
    'button',
    {
      type: 'button',
      class:
        'flex w-full items-center gap-3 px-3 min-h-12 rounded-xl text-[0.9375rem] font-medium bg-slate-800 text-slate-100 ' +
        'hover:bg-slate-700 transition-colors duration-150',
      onclick: async () => {
        await api.logout().catch(() => {});
        location.hash = '#/';
      },
    },
    icon('monitor', 18),
    'Zur Fotobox',
  );

  const nav = h(
    'nav',
    { 'aria-label': 'Einstellungen', class: 'flex flex-col' },
    navLink({ key: 'dashboard', href: '#/admin', label: 'Übersicht', icon: 'home' }, active),
    navLink({ key: 'events', href: '#/events', label: 'Events', icon: 'calendar' }, active),
    ...eventBlock,
    groupTitle('Diese Fotobox'),
    ...BOX_NAV.map((n) => navLink(n, active)),
    // Always in reach, also when the menu is longer than the screen.
    h('div', { class: 'sticky bottom-0 mt-4 py-3 bg-slate-950' }, logout),
  );

  // Small screens: the menu opens over the page instead of scrolling sideways.
  const side = h(
    'aside',
    {
      id: 'admin-menu',
      class:
        'hidden data-open:block fixed inset-0 z-40 bg-slate-950 overflow-y-auto overscroll-contain ' +
        'px-4 pt-[max(1rem,env(safe-area-inset-top))] ' +
        'lg:block lg:static lg:z-auto lg:w-64 lg:shrink-0 lg:h-dvh lg:sticky lg:top-0 lg:px-3',
    },
    h(
      'div',
      { class: 'flex items-center justify-between gap-2 px-3 pb-4' },
      h('span', { class: 'flex items-center gap-2.5 font-display text-xl font-bold' }, brandMark(28), 'SnapStation'),
      h(
        'button',
        { type: 'button', class: 'lg:hidden ' + cls.ghost + ' px-3', 'aria-label': 'Menü schließen', onclick: () => toggle(false) },
        icon('close', 20),
      ),
    ),
    nav,
  );
  // Entries further down would otherwise hide behind the pinned button.
  requestAnimationFrame(() => {
    const on = side.querySelector<HTMLElement>('[aria-current]');
    if (on && on.offsetTop + on.offsetHeight + 96 > side.clientHeight) side.scrollTop = on.offsetTop;
  });
  const menuBtn = h(
    'button',
    {
      type: 'button',
      class: 'lg:hidden ' + cls.ghost + ' px-3',
      'aria-label': 'Menü öffnen',
      'aria-controls': 'admin-menu',
      'aria-expanded': 'false',
      onclick: () => toggle(true),
    },
    icon('menu', 22),
  );
  const toggle = (open: boolean) => {
    if (open) side.setAttribute('data-open', '');
    else side.removeAttribute('data-open');
    menuBtn.setAttribute('aria-expanded', String(open));
    (open ? (side.querySelector('button') as HTMLElement) : menuBtn).focus();
  };

  // Which event am I changing? Always in view, bottom right.
  const badge = chosen
    ? h(
        'a',
        {
          href: '#/events',
          class:
            'fixed z-30 right-[max(1rem,env(safe-area-inset-right))] ' +
            'bottom-[calc(max(1rem,env(safe-area-inset-bottom))+var(--osk-h))] hidden sm:flex items-center gap-2 max-w-[min(20rem,calc(100vw-2rem))] lg:max-w-[11.5rem] 2xl:max-w-xs ' +
            'rounded-full bg-slate-700 text-slate-100 pl-3 pr-4 min-h-11 text-sm shadow-[0_8px_30px_rgb(0_0_0/0.45)] ' +
            'hover:bg-slate-600 transition-colors duration-150',
          'aria-label': `Gewähltes Event: ${chosen.name}. Event wechseln`,
        },
        icon('calendar', 16),
        h('span', { class: 'truncate font-medium' }, chosen.name),
      )
    : '';

  return h(
    'div',
    { class: 'house min-h-dvh lg:flex' },
    side,
    h(
      'main',
      {
        class:
          'flex-1 min-w-0 max-w-4xl lg:max-w-[52rem] 2xl:max-w-4xl px-4 sm:px-6 lg:px-10 pt-[max(1rem,env(safe-area-inset-top))] lg:pt-8 ' +
          'pb-[calc(7rem+var(--osk-h))] animate-fade-in',
      },
      h(
        'header',
        { class: 'mb-6 flex items-start gap-3' },
        menuBtn,
        h(
          'div',
          { class: 'min-w-0 flex-1' },
          isEventPage && chosen
            ? h(
                'p',
                { class: 'flex flex-wrap items-baseline gap-x-3 text-sm text-slate-400' },
                h('span', { class: 'break-words' }, `Nur für „${chosen.name}“`),
                h('a', { href: '#/events', class: 'underline underline-offset-4 hover:text-slate-100' }, 'Event wechseln'),
              )
            : '',
          h('h1', { class: cls.h1 }, title),
          intro ? h('p', { class: 'mt-1.5 text-slate-300 text-pretty max-w-2xl' }, intro) : '',
        ),
      ),
      h('div', { class: 'space-y-5' }, ...content),
    ),
    badge,
  );
}
