// Photo looks: the live view shows them with SVG colour matrices. The same
// matrices are applied to the real photo in crates/snap-imaging (`apply_look`)
// – keep both in step.

import type { Look } from './api';

const M: Record<Exclude<Look, 'none'>, number[][]> = {
  bw: [
    [0.33, 0.6, 0.12],
    [0.33, 0.6, 0.12],
    [0.33, 0.6, 0.12],
  ],
  sepia: [
    [0.393, 0.769, 0.189],
    [0.349, 0.686, 0.168],
    [0.272, 0.534, 0.131],
  ],
  warm: [
    [1.08, 0.04, 0],
    [0.02, 1, 0],
    [0, 0.04, 0.84],
  ],
  cool: [
    [0.88, 0.04, 0],
    [0, 1, 0.03],
    [0, 0.06, 1.06],
  ],
};

export const LOOKS: Look[] = ['none', 'bw', 'sepia', 'warm', 'cool'];

const NS = 'http://www.w3.org/2000/svg';

function ensureDefs(): void {
  if (document.getElementById('looks')) return;
  const svg = document.createElementNS(NS, 'svg');
  svg.id = 'looks';
  svg.setAttribute('width', '0');
  svg.setAttribute('height', '0');
  svg.setAttribute('aria-hidden', 'true');
  svg.style.position = 'absolute';
  for (const [name, rows] of Object.entries(M)) {
    const f = document.createElementNS(NS, 'filter');
    f.id = `look-${name}`;
    f.setAttribute('color-interpolation-filters', 'sRGB');
    const m = document.createElementNS(NS, 'feColorMatrix');
    m.setAttribute('values', rows.map((r) => `${r.join(' ')} 0 0`).join(' ') + ' 0 0 0 1 0');
    f.append(m);
    svg.append(f);
  }
  document.body.append(svg);
}

/** CSS `filter` value that shows a look. */
export function lookFilter(look: Look): string {
  if (look === 'none') return '';
  ensureDefs();
  return `url(#look-${look})`;
}
