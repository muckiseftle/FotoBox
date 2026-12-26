import { linkRow, optStepper, rows, seconds, section } from '../form';
import { options } from '../options';
import { clear, adminPage } from '../ui';

const range = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);

/** Every timer of the event, in the order guests meet them. */
export function renderTimes(app: HTMLElement): void {
  clear(app);
  const o = options();
  if (!o) return;
  app.append(
    adminPage(
      'times',
      'Zeiten',
      'Alle Timer in der Reihenfolge, in der Gäste sie erleben.',
      section(
        'Vor dem Foto',
        '',
        rows(
          optStepper('countdown_seconds', 'Countdown', 'Zeit zum Aufstellen.', range(0, 10), seconds('ohne')),
          optStepper('collage_countdown', 'Countdown bei Collagen', 'Vor jedem einzelnen Foto.', range(1, 10), seconds('ohne')),
          optStepper('collage_review', 'Collage: Foto kurz zeigen', 'Bevor das nächste dran ist.', range(0, 10), seconds('nicht')),
        ),
      ),
      section(
        'Nach dem Foto',
        '',
        rows(
          optStepper(
            'kiosk_result_seconds',
            'Foto und QR-Code zeigen',
            'Danach zurück zur Kamera. Jede Berührung startet die Zeit neu.',
            [0, 10, 15, 20, 25, 30, 40, 50, 60, 90, 120],
            seconds('bis getippt'),
          ),
          optStepper(
            'airdrop_seconds',
            'AirDrop-Fenster',
            'Schließt sich, wenn so lange nichts passiert.',
            [20, 30, 45, 60, 90, 120, 180, 240, 300],
            seconds(''),
          ),
          optStepper(
            'gallery_idle_seconds',
            'Galerie verlassen',
            'Zurück zur Kamera, wenn niemand mehr tippt.',
            [0, 15, 30, 45, 60, 90, 120, 180, 300, 600],
            seconds('nie'),
          ),
        ),
      ),
      section(
        'Wenn niemand da ist',
        '',
        rows(
          ...(o.slideshow_enabled
            ? [
                optStepper(
                  'slideshow_idle',
                  'Diashow startet nach',
                  '',
                  [10, 20, 30, 45, 60, 90, 120, 180, 300, 600, 900, 1800],
                  seconds(''),
                ),
                optStepper('slideshow_interval', 'Zeit pro Foto', '', [2, 3, 4, 5, 6, 8, 10, 15, 20, 30, 60], seconds('')),
              ]
            : [linkRow('Diashow', 'aus', '#/display')]),
          linkRow(
            'Einstellungen sperren',
            o.admin_lock_minutes ? `nach ${o.admin_lock_minutes} min` : 'nie',
            '#/security',
            'Gilt für die ganze Fotobox.',
          ),
        ),
      ),
    ),
  );
}
