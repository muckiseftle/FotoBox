import { api, type Theme } from './api';

let current: Theme = {
  primary: '#0ea5e9',
  background: '#0b0f17',
  logo_url: '',
  title: '',
  subtitle: '',
  kiosk_bg_url: '',
};

const ON_DARK = '#020617';
const ON_LIGHT = '#ffffff';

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
  const value = hex || '#0ea5e9';
  const root = document.documentElement.style;
  root.setProperty('--color-brand', value);
  root.setProperty('--color-on-brand', onColor(value));
}

/** Set the app background colour live (for the design preview). The browser /
 *  status bar colour follows it so the installed PWA has no mismatched strip. */
export function setBackgroundColor(hex: string): void {
  const value = hex || '#0b0f17';
  document.documentElement.style.setProperty('--color-bg', value);
  document.querySelector('meta[name="theme-color"]')?.setAttribute('content', value);
}

/** Fetch the saved theme and apply it (brand + background colours via CSS variables). */
export async function applyTheme(): Promise<void> {
  try {
    current = await api.getTheme();
    setBrandColor(current.primary);
    setBackgroundColor(current.background);
  } catch {
    /* keep defaults if backend unreachable */
  }
}
