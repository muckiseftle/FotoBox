// Simple settings on the client: one cached copy, saved the moment a control
// changes ("Gespeichert" at the bottom) – no save buttons to forget.

import { api, type Options } from './api';
import { refreshPointer } from './pointer';
import { toast } from './ui';

let cache: Options | null = null;

export async function loadOptions(): Promise<Options> {
  cache = await api.getOptions();
  applyScale(cache);
  refreshPointer();
  return cache;
}

/** The last loaded values (null before the first load). */
export function options(): Options | null {
  return cache;
}

/** Size of texts and buttons on the box itself; everything is laid out in rem. */
function applyScale(o: Options): void {
  const local = /^(localhost|127\.|\[?::1)/.test(location.hostname);
  const factor = { normal: 1, large: 1.15, xlarge: 1.3 }[o.ui_scale] ?? 1;
  document.documentElement.style.fontSize = local && factor !== 1 ? `${factor * 100}%` : '';
}

/** Save some values. Resolves to false (after showing why) when it failed. */
export async function saveOptions(patch: Partial<Options>, note = 'Gespeichert'): Promise<boolean> {
  try {
    cache = await api.setOptions(patch);
    applyScale(cache);
    refreshPointer();
    if (note) toast(note);
    return true;
  } catch (e) {
    toast(e instanceof Error ? e.message : 'Nicht gespeichert', 'error');
    return false;
  }
}
