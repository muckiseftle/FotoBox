import { choice, linkRow, optToggle, rows, seconds, section } from '../form';
import { options, saveOptions } from '../options';
import { h, clear, cls, adminPage } from '../ui';

/** What guests see and may do on the screen of the box. */
export function renderDisplay(app: HTMLElement): void {
  clear(app);
  const o = options();
  if (!o) return;

  const start = h('input', {
    type: 'text',
    class: cls.input + ' sm:max-w-xs',
    maxlength: 60,
    value: o.start_text,
    placeholder: o.language === 'en' ? 'Tap for your photo' : 'Tippen für dein Foto',
    'aria-label': 'Text unter dem Auslöser',
    onchange: () => void saveOptions({ start_text: start.value }),
  }) as HTMLInputElement;

  const show = h(
    'div',
    {},
    rows(
      optToggle('slideshow_random', 'Gemischte Reihenfolge', 'Sonst die neuesten zuerst.'),
      optToggle('slideshow_title', 'Titel des Events einblenden'),
      linkRow('Start und Tempo', `nach ${seconds('')(o.slideshow_idle)}`, '#/times'),
    ),
  );
  const showWrap = h('div', { class: 'pt-3 mt-3 border-t border-slate-700/70' }, show);
  showWrap.hidden = !o.slideshow_enabled;

  app.append(
    adminPage(
      'display',
      'Gäste-Bildschirm',
      '',
      section(
        'Begrüßung',
        '',
        rows(
          h(
            'div',
            { class: 'py-4 flex flex-wrap items-center justify-between gap-3' },
            h(
              'div',
              {},
              h('span', { class: 'block font-medium' }, 'Text unter dem Auslöser'),
              h('span', { class: 'block ' + cls.muted }, 'Leer lassen für den Standardtext.'),
            ),
            start,
          ),
          choice(
            'Sprache',
            'Gäste können jederzeit umschalten; danach gilt wieder diese.',
            o.language,
            [
              { value: 'de', label: 'Deutsch' },
              { value: 'en', label: 'English' },
            ],
            (v) => saveOptions({ language: v }),
            'grid-cols-2 max-w-sm',
          ),
        ),
      ),
      section(
        'Das dürfen Gäste',
        '',
        rows(
          optToggle('kiosk_show_gallery', 'Galerie ansehen', 'Alle Fotos dieses Events.'),
          optToggle('allow_delete_after_capture', 'Eigenes Foto gleich verwerfen'),
          optToggle('allow_delete_gallery', 'Fotos in der Galerie löschen', 'Jeder kann dann jedes Foto löschen.'),
          linkRow('Drucken', o.kiosk_show_print ? 'an' : 'aus', '#/print'),
          linkRow('QR-Code', o.kiosk_show_qr ? 'an' : 'aus', '#/share'),
        ),
      ),
      section(
        'Diashow',
        'Zeigt die Fotos des Abends, solange niemand vor der Box steht.',
        rows(
          optToggle('slideshow_enabled', 'Diashow zeigen', '', (on) => {
            showWrap.hidden = !on;
          }),
        ),
        showWrap,
      ),
    ),
  );
}
