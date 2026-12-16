import { api, type Comfort } from '../api';
import { h, clear, cls, adminPage, statusLine, busy, label } from '../ui';
import { setLang } from '../i18n';

function field(text: string, input: HTMLElement): HTMLElement {
  return h('label', { class: 'block' }, h('span', { class: 'block text-sm text-slate-300 mb-1' }, text), input);
}

/** „Allgemein": booth language and the admin password (change, not reset). */
export async function renderGeneral(app: HTMLElement): Promise<void> {
  clear(app);
  let c: Comfort;
  try {
    c = await api.getComfort();
  } catch (e) {
    app.append(adminPage('general', h('p', { class: 'text-red-400' }, String(e))));
    return;
  }

  // ---- Language ----
  const language = h(
    'select',
    { class: cls.input },
    h('option', { value: 'de' }, 'Deutsch'),
    h('option', { value: 'en' }, 'English'),
  ) as HTMLSelectElement;
  language.value = c.language === 'en' ? 'en' : 'de';
  const langMsg = statusLine('span');
  language.addEventListener('change', async () => {
    try {
      await api.setComfort({ ...c, language: language.value });
      c.language = language.value;
      setLang(language.value === 'en' ? 'en' : 'de');
      langMsg.show('Gespeichert', 'success', 2500);
    } catch (e) {
      langMsg.show(e instanceof Error ? e.message : 'Fehler', 'error');
    }
  });

  // ---- Password ----
  const current = h('input', {
    type: 'password',
    class: cls.input,
    autocomplete: 'current-password',
    required: true,
  }) as HTMLInputElement;
  const next = h('input', {
    type: 'password',
    class: cls.input,
    autocomplete: 'new-password',
    minlength: 6,
    placeholder: 'Mindestens 6 Zeichen',
    required: true,
  }) as HTMLInputElement;
  const repeat = h('input', {
    type: 'password',
    class: cls.input,
    autocomplete: 'new-password',
    minlength: 6,
    required: true,
  }) as HTMLInputElement;
  const pwMsg = statusLine();
  const pwBtn = h('button', { type: 'submit', class: cls.button }, ...label('Passwort ändern', 'lock')) as HTMLButtonElement;
  const pwForm = h(
    'form',
    {
      class: cls.card + ' space-y-3',
      onsubmit: (e: Event) => {
        e.preventDefault();
        pwMsg.show('');
        if (next.value !== repeat.value) {
          repeat.setAttribute('aria-invalid', 'true');
          pwMsg.show('Die beiden neuen Passwörter sind nicht gleich.', 'error');
          return;
        }
        repeat.removeAttribute('aria-invalid');
        void busy(pwBtn, async () => {
          try {
            await api.changePassword(current.value, next.value);
            pwForm.reset();
            pwMsg.show('Passwort geändert.', 'success');
          } catch (err) {
            pwMsg.show(err instanceof Error ? err.message : 'Fehler', 'error');
          }
        });
      },
    },
    h('h2', { class: 'font-semibold' }, 'Admin-Passwort ändern'),
    field('Aktuelles Passwort', current),
    field('Neues Passwort', next),
    field('Neues Passwort wiederholen', repeat),
    h('div', { class: 'flex flex-wrap items-center gap-3' }, pwBtn, pwMsg),
  );

  app.append(
    adminPage(
      'general',
      h('h1', { class: 'text-xl font-bold mb-4' }, 'Allgemein'),
      h(
        'section',
        { class: cls.card + ' space-y-3 mb-6' },
        h('h2', { class: 'font-semibold' }, 'Sprache der Kiosk-Ansicht'),
        field('Standardsprache', language),
        langMsg,
      ),
      pwForm,
    ),
  );
}
