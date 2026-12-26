import type { Look } from '../api';
import { choice, linkRow, optToggle, rows, seconds, section } from '../form';
import { LOOKS, lookFilter } from '../looks';
import { options, saveOptions } from '../options';
import { theme } from '../theme';
import { h, clear, adminPage } from '../ui';

const LOOK_NAMES: Record<Look, string> = { none: 'Farbe', bw: 'Schwarz-Weiß', sepia: 'Sepia', warm: 'Warm', cool: 'Kühl' };

/** A small colour scene that shows what a look does. */
function lookArt(look: Look): HTMLElement {
  const el = h(
    'span',
    { class: 'block h-16 rounded-lg overflow-hidden mb-1', 'aria-hidden': 'true' },
    h('span', {
      class: 'block size-full',
      style:
        'background: radial-gradient(circle at 30% 60%, #f3c9a5 0 16%, transparent 17%),' +
        'radial-gradient(circle at 64% 56%, #c98f68 0 18%, transparent 19%),' +
        'linear-gradient(#5aa9d6 0 55%, #4f9d5d 55%)',
    }),
  );
  el.style.filter = lookFilter(look);
  return el;
}

export function renderCapture(app: HTMLElement): void {
  clear(app);
  const o = options();
  if (!o) return;
  const cd = seconds('ohne')(o.countdown_seconds);

  app.append(
    adminPage(
      'capture',
      'Aufnahme',
      '',
      section(
        'Vor dem Foto',
        '',
        rows(
          choice(
            'Live-Bild auf dem Bildschirm',
            '',
            o.preview_mode,
            [
              { value: 'live', label: 'Immer', hint: 'Gäste sehen sich die ganze Zeit' },
              { value: 'on_demand', label: 'Beim Auslösen', hint: 'Vorher steht das Hintergrundbild' },
              { value: 'off', label: 'Nie', hint: 'Nur das Hintergrundbild' },
            ],
            (v) => saveOptions({ preview_mode: v }),
          ),
          optToggle('mirror_preview', 'Live-Bild spiegeln', 'Wie im Spiegel. Das fertige Foto ist nie gespiegelt.'),
          linkRow('Countdown', cd, '#/times'),
          optToggle('timer_choice', 'Gäste wählen den Countdown', 'Knopf mit 3, 5 oder 10 Sekunden neben dem Auslöser.'),
        ),
      ),
      section(
        'Beim Auslösen',
        '',
        rows(
          optToggle('countdown_sound', 'Ton beim Herunterzählen'),
          optToggle('shutter_sound', 'Kamerageräusch'),
          optToggle('screen_flash', 'Bildschirm als Blitz', 'Leuchtet beim Foto weiß auf und hellt Gesichter auf.'),
        ),
      ),
      section(
        'Look der Fotos',
        '',
        rows(
          choice(
            'Voreinstellung',
            'Wird fest ins Foto übernommen.',
            o.photo_filter,
            LOOKS.map((value) => ({ value, label: LOOK_NAMES[value], art: lookArt(value) })),
            (v) => saveOptions({ photo_filter: v }),
            'grid-cols-2 sm:grid-cols-5',
          ),
          optToggle('filter_choice', 'Gäste wählen den Look', 'Die Vorschau zeigt ihn sofort.'),
          linkRow('Fotorahmen', o.frame_enabled && theme().frame_url ? 'an' : 'aus', '#/design'),
        ),
      ),
    ),
  );
}
