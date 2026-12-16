// Tiny DOM helpers and shared style tokens — no framework, minimal payload.

import { t } from './i18n';
import { api } from './api';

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
  eject: ['M5 19h14', 'm12 5-7 9h14z'],
  calendar: ['M8 2v4', 'M16 2v4', 'M3 6a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z', 'M3 10h18'],
  lock: ['M5 11h14a2 2 0 0 1 2 2v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-7a2 2 0 0 1 2-2z', 'M7 11V7a5 5 0 0 1 10 0v4'],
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
  svg.setAttribute('width', String(size));
  svg.setAttribute('height', String(size));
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
  'inline-flex items-center justify-center gap-2 rounded-xl font-semibold px-5 py-3 min-h-11 ' +
  'disabled:opacity-40 disabled:cursor-not-allowed ' +
  press;

export const cls = {
  input:
    'w-full rounded-xl bg-slate-800/80 border border-slate-600 px-4 py-3 text-base text-slate-100 ' +
    'placeholder:text-slate-500 outline-none transition-[border-color,box-shadow] duration-150 ' +
    'focus:border-brand focus:ring-2 focus:ring-brand/40 aria-invalid:border-red-400',
  button: btnBase + ' bg-brand text-on-brand hover:brightness-110 not-disabled:active:brightness-95',
  ghost: btnBase + ' font-medium bg-slate-800 text-slate-100 hover:bg-slate-700',
  danger: btnBase + ' font-medium bg-red-600/90 text-white hover:bg-red-600',
  /** Glassy control on top of the live camera image. */
  glass:
    'inline-flex items-center justify-center gap-2 rounded-xl bg-black/45 text-white text-sm font-medium ' +
    'px-4 py-3 min-h-11 backdrop-blur-md whitespace-nowrap shrink-0 hover:bg-black/60 ' +
    press,
  card: 'rounded-2xl bg-slate-900/70 border border-slate-800 p-5 shadow-[0_1px_2px_rgb(0_0_0/0.3)]',
  /** Muted helper text with enough contrast on the dark surfaces (slate-400 ≈ 7:1). */
  muted: 'text-sm text-slate-400',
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
  info: 'text-slate-300',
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
    class: 'inline-flex items-center gap-1.5 text-sm min-h-[1.25rem]',
    role: 'status',
    'aria-live': 'polite',
  }) as HTMLElement & { show: (text: string, tone?: Tone, clearAfterMs?: number) => void };
  let timer: number | undefined;
  el.show = (text, tone = 'info', clearAfterMs = 0) => {
    clearTimeout(timer);
    el.className = 'inline-flex items-center gap-1.5 text-sm min-h-[1.25rem] ' + toneCls[tone];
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
    h('div', { class: 'grid place-items-center w-14 h-14 rounded-2xl bg-slate-800 text-slate-300' }, icon(iconName, 26)),
    h('h2', { class: 'text-lg font-semibold text-balance' }, title),
    h('p', { class: cls.muted + ' max-w-sm text-pretty' }, text),
    action ?? '',
  );
}

/** Page chrome (top nav) used by the gallery and admin views. */
export function page(active: 'gallery' | 'admin', ...content: (Node | string)[]): HTMLElement {
  const link = (href: string, text: string, key: string) =>
    h(
      'a',
      {
        href,
        'aria-current': active === key ? 'page' : false,
        class:
          'px-4 py-2 rounded-lg text-sm font-medium transition-colors duration-150 ' +
          (active === key ? 'bg-brand text-on-brand' : 'text-slate-300 hover:bg-slate-800'),
      },
      text,
    );

  return h(
    'div',
    { class: 'min-h-dvh max-w-6xl mx-auto px-4 pb-[max(4rem,env(safe-area-inset-bottom))]' },
    h(
      'header',
      {
        class:
          'flex items-center gap-2 pb-4 pt-[max(1rem,env(safe-area-inset-top))] sticky top-0 ' +
          'bg-bg/85 backdrop-blur-md z-10',
      },
      h('a', { href: '#/', class: 'mr-auto text-lg font-bold tracking-tight' }, 'SnapStation'),
      link('#/gallery', t('gallery'), 'gallery'),
      link('#/admin', t('admin'), 'admin'),
    ),
    h('main', { class: 'animate-fade-in' }, ...content),
  );
}

/** Admin section identifiers for the sidebar. */
export type AdminKey =
  | 'dashboard'
  | 'events'
  | 'general'
  | 'network'
  | 'camera'
  | 'capture'
  | 'collage'
  | 'chroma'
  | 'print'
  | 'share'
  | 'design'
  | 'kiosk'
  | 'comfort';

/** Admin layout with a left sidebar menu (responsive: sidebar on desktop,
 *  horizontal scroll row on mobile). */
export function adminPage(active: AdminKey, ...content: (Node | string)[]): HTMLElement {
  const groups: { title: string; items: { key: AdminKey; href: string; label: string }[] }[] = [
    {
      title: 'Allgemein',
      items: [
        { key: 'dashboard', href: '#/admin', label: 'Übersicht' },
        { key: 'events', href: '#/events', label: 'Events & Export' },
        { key: 'general', href: '#/general', label: 'Allgemein' },
        { key: 'network', href: '#/network', label: 'Netzwerk' },
      ],
    },
    {
      title: 'Aufnahme',
      items: [
        { key: 'camera', href: '#/camera', label: 'Kamera' },
        { key: 'capture', href: '#/capture', label: 'Aufnahme' },
        { key: 'collage', href: '#/collage', label: 'Collage' },
        { key: 'chroma', href: '#/chroma', label: 'Chroma-Key' },
      ],
    },
    {
      title: 'Teilen & Druck',
      items: [
        { key: 'print', href: '#/print', label: 'Drucken' },
        { key: 'share', href: '#/share', label: 'Teilen' },
      ],
    },
    {
      title: 'Anzeige & Komfort',
      items: [
        { key: 'design', href: '#/design', label: 'Design' },
        { key: 'kiosk', href: '#/kiosk-settings', label: 'Kiosk' },
        { key: 'comfort', href: '#/settings', label: 'Diashow' },
      ],
    },
  ];
  // Nav items change instantly (frequent interaction): colour only, ≤150ms.
  const itemCls = (on: boolean) =>
    'block px-3 py-2 rounded-lg text-sm font-medium whitespace-nowrap transition-colors duration-150 ' +
    (on ? 'bg-brand text-on-brand' : 'text-slate-300 hover:bg-slate-800 hover:text-slate-100');
  const groupTitleCls =
    'px-3 pt-3 pb-1 text-[11px] font-semibold uppercase tracking-wider text-slate-400 shrink-0';
  const footerItem =
    'inline-flex items-center gap-2 text-left px-3 py-2 rounded-lg text-sm text-slate-400 ' +
    'hover:bg-slate-800 hover:text-slate-200 transition-colors duration-150 whitespace-nowrap';

  const sidebar = h(
    'aside',
    {
      class:
        cls.card +
        ' md:w-60 shrink-0 md:sticky md:top-4 md:h-[calc(100dvh-2rem)] flex md:flex-col gap-2 ' +
        'overflow-x-auto md:overflow-y-auto md:overflow-x-visible overscroll-contain',
    },
    h('a', { href: '#/', class: 'text-lg font-bold tracking-tight px-2 py-1 mb-1 shrink-0' }, 'SnapStation'),
    h(
      'nav',
      { class: 'flex md:flex-col gap-1', 'aria-label': 'Admin-Bereiche' },
      ...groups.flatMap((g) => [
        h('div', { class: groupTitleCls }, g.title),
        ...g.items.map((it) =>
          h(
            'a',
            { href: it.href, class: itemCls(active === it.key), 'aria-current': active === it.key ? 'page' : false },
            it.label,
          ),
        ),
      ]),
    ),
    h(
      'div',
      { class: 'flex md:flex-col gap-1 md:mt-auto shrink-0 md:border-t md:border-slate-800 md:pt-2' },
      h('a', { href: '#/', class: footerItem }, icon('monitor', 16), 'Zur Kiosk-Ansicht'),
      h(
        'button',
        {
          class: footerItem,
          onclick: async () => {
            await api.logout().catch(() => {});
            location.hash = '#/';
          },
        },
        icon('logout', 16),
        'Abmelden',
      ),
    ),
  );

  return h(
    'div',
    {
      class:
        'min-h-dvh max-w-6xl mx-auto px-4 pb-4 pt-[max(1rem,env(safe-area-inset-top))] ' +
        'flex flex-col md:flex-row gap-4',
    },
    sidebar,
    // Route change inside the admin: a short fade, no travel (frequent).
    h('main', { class: 'flex-1 min-w-0 pb-12 animate-fade-in' }, ...content),
  );
}
