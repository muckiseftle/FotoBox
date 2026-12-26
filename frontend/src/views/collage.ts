import { choice, linkRow, optToggle, rows, seconds, section } from '../form';
import { options, saveOptions } from '../options';
import { theme } from '../theme';
import { h, clear, adminPage } from '../ui';

const LAYOUTS: { value: string; label: string; cols: number; rows: number }[] = [
  { value: 'grid2x2', label: '4 Fotos', cols: 2, rows: 2 },
  { value: 'duo1x2', label: '2 Fotos', cols: 1, rows: 2 },
  { value: 'strip1x3', label: 'Streifen mit 3', cols: 1, rows: 3 },
  { value: 'strip1x4', label: 'Streifen mit 4', cols: 1, rows: 4 },
  { value: 'grid2x3', label: '6 Fotos', cols: 2, rows: 3 },
];

function layoutArt(cols: number, count: number): HTMLElement {
  return h(
    'span',
    { class: 'mb-1 flex h-24 items-center', 'aria-hidden': 'true' },
    h(
      'span',
      { class: 'grid gap-1 bg-white p-1.5 rounded-[3px]', style: `grid-template-columns: repeat(${cols}, auto)` },
      ...Array.from({ length: cols * count }, () =>
        h('span', { class: 'block bg-slate-400', style: `height:${count > 3 ? 0.9 : count > 2 ? 1.2 : 1.9}rem; aspect-ratio:3/2` }),
      ),
    ),
  );
}

const swatch = (colour: string) =>
  h('span', { class: 'block h-10 rounded-lg mb-1 photo-outline', style: `background:${colour}`, 'aria-hidden': 'true' });

export function renderCollage(app: HTMLElement): void {
  clear(app);
  const o = options();
  if (!o) return;
  const details = h(
    'div',
    { class: 'space-y-5' },
    section(
      'Aufteilung',
      '',
      choice(
        '',
        '',
        o.collage_layout,
        LAYOUTS.map((l) => ({ value: l.value, label: l.label, art: layoutArt(l.cols, l.rows) })),
        (v) => saveOptions({ collage_layout: v }),
        'grid-cols-2 sm:grid-cols-5',
      ),
    ),
    section(
      'Papier und Tempo',
      '',
      rows(
        choice(
          'Farbe zwischen den Fotos',
          '',
          o.collage_paper,
          [
            { value: 'white', label: 'Weiß', art: swatch('#ffffff') },
            { value: 'black', label: 'Schwarz', art: swatch('#111111') },
            { value: 'brand', label: 'Akzentfarbe', art: swatch(theme().primary) },
          ],
          (v) => saveOptions({ collage_paper: v }),
          'grid-cols-3',
        ),
        linkRow('Countdown vor jedem Foto', seconds('ohne')(o.collage_countdown), '#/times'),
        linkRow('Jedes Foto kurz zeigen', seconds('nicht')(o.collage_review), '#/times'),
      ),
    ),
  );
  details.hidden = !o.collage_enabled;

  app.append(
    adminPage(
      'collage',
      'Collage',
      'Mehrere Fotos hintereinander, fertig auf einem Bild.',
      section(
        '',
        '',
        rows(
          optToggle('collage_enabled', 'Collage anbieten', 'Eigener Knopf neben dem Auslöser.', (on) => {
            details.hidden = !on;
          }),
        ),
      ),
      details,
    ),
  );
}
