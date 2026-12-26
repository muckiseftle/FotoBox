import { api } from '../api';
import { choice, field, optStepper, passwordInput, rows, seconds, section } from '../form';
import { options, saveOptions } from '../options';
import { openKeyboard } from '../osk';
import { h, clear, cls, adminPage, busy, icon, label, statusLine } from '../ui';

/** How the box is operated: keyboard, size, lock, password. */
export function renderSecurity(app: HTMLElement): void {
  clear(app);
  const o = options();
  if (!o) return;

  const current = passwordInput({ autocomplete: 'current-password', required: true });
  const next = passwordInput({ autocomplete: 'new-password', minlength: 6, placeholder: 'mindestens 6 Zeichen', required: true });
  const repeat = passwordInput({ autocomplete: 'new-password', minlength: 6, required: true });
  const msg = statusLine();
  const btn = h('button', { type: 'submit', class: cls.button }, ...label('Passwort ändern', 'lock')) as HTMLButtonElement;
  const form = h(
    'form',
    {
      class: 'space-y-4',
      onsubmit: (e: Event) => {
        e.preventDefault();
        msg.show('');
        if (next.input.value !== repeat.input.value) {
          repeat.input.setAttribute('aria-invalid', 'true');
          msg.show('Die beiden neuen Passwörter sind nicht gleich.', 'error');
          return;
        }
        repeat.input.removeAttribute('aria-invalid');
        void busy(btn, async () => {
          try {
            await api.changePassword(current.input.value, next.input.value);
            form.reset();
            msg.show('Passwort geändert.', 'success');
          } catch (err) {
            msg.show(err instanceof Error ? err.message : 'Fehler', 'error');
          }
        });
      },
    },
    field('Aktuelles Passwort', current.el),
    field('Neues Passwort', next.el),
    field('Neues Passwort wiederholen', repeat.el),
    h('div', { class: 'flex flex-wrap items-center gap-3' }, btn, msg),
  ) as HTMLFormElement;

  const trial = h('input', { type: 'text', class: cls.input, placeholder: 'Hier tippen zum Ausprobieren', 'aria-label': 'Tastatur ausprobieren' });

  app.append(
    adminPage(
      'security',
      'Bedienung & Schutz',
      'Gilt für diese Fotobox, egal welches Event läuft.',
      section(
        'Bedienung am Gerät',
        '',
        rows(
          choice(
            'Bildschirmtastatur',
            'Damit du ohne Aufklappen in die Einstellungen kommst.',
            o.keyboard_mode,
            [
              { value: 'auto', label: 'Automatisch', hint: 'Erscheint beim Antippen, weicht der echten Tastatur', icon: 'keyboard' },
              { value: 'on', label: 'Immer', hint: 'Bei jedem Textfeld' },
              { value: 'off', label: 'Nie', hint: 'Nur mit angeschlossener Tastatur' },
            ],
            (v) => saveOptions({ keyboard_mode: v }),
          ),
          h(
            'div',
            { class: 'py-4 flex gap-2' },
            trial,
            h(
              'button',
              {
                type: 'button',
                class: cls.ghost,
                'aria-label': 'Tastatur einblenden',
                onclick: () => {
                  trial.focus();
                  openKeyboard();
                },
              },
              icon('keyboard', 22),
            ),
          ),
          choice(
            'Größe von Schrift und Knöpfen',
            'Am Bildschirm der Fotobox. Größer hilft, wenn Gäste weiter weg stehen.',
            o.ui_scale,
            [
              { value: 'normal', label: 'Normal' },
              { value: 'large', label: 'Groß' },
              { value: 'xlarge', label: 'Sehr groß' },
            ],
            (v) => saveOptions({ ui_scale: v }),
            'grid-cols-3',
          ),
          optStepper(
            'pointer_hide_seconds',
            'Mauszeiger ausblenden nach',
            'Bewegst du Maus oder Mauspad, ist er sofort wieder da.',
            [0, 1, 2, 3, 5, 10, 20, 30, 60],
            seconds('nie'),
          ),
        ),
      ),
      section(
        'Sperre',
        '',
        rows(
          optStepper(
            'admin_lock_minutes',
            'Einstellungen sperren nach',
            'Wenn so lange niemand tippt, ist wieder das Passwort nötig.',
            [0, 1, 2, 3, 5, 10, 15, 20, 30, 60, 120],
            (n) => (n ? `${n} min` : 'nie'),
          ),
        ),
      ),
      section('Admin-Passwort', '', form),
    ),
  );
}
