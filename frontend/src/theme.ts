import { api, type Theme } from './api';

export const DEFAULT_PRIMARY = '#ffd447';
export const DEFAULT_BACKGROUND = '#17131f';

let current: Theme = {
  primary: DEFAULT_PRIMARY,
  background: DEFAULT_BACKGROUND,
  logo_url: '',
  title: '',
  subtitle: '',
  kiosk_bg_url: '',
  frame_url: '',
};

const ON_DARK = '#17131f';
const ON_LIGHT = '#ffffff';

let eventName = '';
/** What guests read as the title: the one from the design, else the event's name. */
export function eventTitle(): string {
  return current.title || eventName;
}

/** The most recently applied theme (for views that show the logo/title). */
export function theme(): Theme {
  return current;
}

/** WCAG relative luminance of a #rrggbb colour (0 = black, 1 = white). */
function luminance(hex: string): number | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1]!, 16);
  const ch = [(n >> 16) & 255, (n >> 8) & 255, n & 255].map((v) => {
    const s = v / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * ch[0]! + 0.7152 * ch[1]! + 0.0722 * ch[2]!;
}

/** WCAG contrast ratio of two #rrggbb colours (1 when unreadable input). */
export function contrastOf(a: string, b: string): number {
  const la = luminance(a);
  const lb = luminance(b);
  return la == null || lb == null ? 1 : contrast(la, lb);
}

function contrast(a: number, b: number): number {
  const [hi, lo] = a > b ? [a, b] : [b, a];
  return (hi + 0.05) / (lo + 0.05);
}

/** Text colour for content on a filled brand surface: whichever of near-black
 *  or white measures the higher contrast against the chosen brand colour. */
export function onColor(hex: string): string {
  const l = luminance(hex);
  if (l == null) return ON_DARK;
  const dark = luminance(ON_DARK)!;
  return contrast(l, dark) >= contrast(l, 1) ? ON_DARK : ON_LIGHT;
}

/** Set the brand colour live without a round-trip (for the design preview). */
export function setBrandColor(hex: string): void {
  const value = hex || DEFAULT_PRIMARY;
  const root = document.documentElement.style;
  root.setProperty('--color-brand', value);
  root.setProperty('--color-on-brand', onColor(value));
}

/** Set the app background colour live (for the design preview). The browser /
 *  status bar colour follows it so the installed PWA has no mismatched strip. */
export function setBackgroundColor(hex: string): void {
  const value = hex || DEFAULT_BACKGROUND;
  const root = document.documentElement.style;
  root.setProperty('--color-bg', value);
  // Light event designs get dark text (and dark tints for the surfaces).
  const light = onColor(value) !== ON_LIGHT;
  root.setProperty('--color-ink', light ? ON_DARK : '#f4f1f8');
  // Signal colours that stay readable on a light background.
  for (const [name, dark] of [
    ['emerald-400', '#0b6048'],
    ['red-400', '#a81f38'],
    ['amber-300', '#6b4a00'],
  ]) {
    if (light) root.setProperty(`--color-${name}`, dark!);
    else root.removeProperty(`--color-${name}`);
  }
  document.querySelector('meta[name="theme-color"]')?.setAttribute('content', value);
}

/** Fetch the saved theme and apply it (brand + background colours via CSS variables). */
export async function applyTheme(): Promise<void> {
  try {
    const [next, ev] = await Promise.all([api.getTheme(), api.currentEvent().catch(() => null)]);
    eventName = ev?.event.name ?? eventName;
    current = next;
    setBrandColor(current.primary);
    setBackgroundColor(current.background);
  } catch {
    /* keep defaults if backend unreachable */
  }
}
