import { api } from '../api';
import { choice, field, passwordInput } from '../form';
import { h, clear, cls, brandMark, busy, icon } from '../ui';

export async function renderSetup(app: HTMLElement): Promise<void> {
  clear(app);
  const status = await api.setupStatus().catch(() => null);
  let language: 'de' | 'en' = status?.language === 'en' ? 'en' : 'de';
  const pw = passwordInput({ placeholder: 'mindestens 6 Zeichen', autocomplete: 'new-password', minlength: 6, required: true });
  const event = h('input', {
    type: 'text',
    class: cls.input,
    maxlength: 80,
    placeholder: 'z. B. Hochzeit Anna & Tom',
    value: status?.event_name && status.event_name !== 'Mein Event' ? status.event_name : '',
  }) as HTMLInputElement;
  const error = h('p', { class: 'flex items-center gap-1.5 text-sm text-red-400 empty:hidden', role: 'alert' });
  const submit = h('button', { type: 'submit', class: cls.button + ' w-full' }, 'Los geht’s') as HTMLButtonElement;

  app.append(
    h(
      'div',
      { class: 'house min-h-dvh grid place-items-center px-4 pt-8 pb-[calc(2rem+var(--osk-h))]' },
      h(
        'form',
        {
          class: 'w-full max-w-md space-y-6 animate-enter',
          onsubmit: (e: Event) => {
            e.preventDefault();
            error.replaceChildren();
            void busy(submit, async () => {
              try {
                await api.submitSetup({ admin_password: pw.input.value, event_name: event.value, language });
                // Log the operator in and start with the look of the event.
                await api.login(pw.input.value).catch(() => {});
                await api.confirmEvent().catch(() => {});
                location.hash = '#/design';
              } catch (err) {
                error.replaceChildren(icon('alert', 16), err instanceof Error ? err.message : 'Das hat nicht geklappt.');
              }
            });
          },
        },
        brandMark(56),
        h(
          'div',
          { class: 'space-y-1.5' },
          h('h1', { class: 'font-display text-4xl font-extrabold' }, 'Willkommen bei SnapStation'),
          h('p', { class: 'text-slate-300' }, 'Drei Angaben, dann ist deine Fotobox startklar.'),
        ),
        field('Wie heißt dein erstes Event?', event),
        field('Admin-Passwort', pw.el, 'Schützt die Einstellungen vor den Gästen.'),
        h(
          'div',
          {},
          h('p', { class: 'text-sm font-medium text-slate-300 mb-1.5' }, 'Sprache für die Gäste'),
          choice(
            '',
            '',
            language,
            [
              { value: 'de', label: 'Deutsch' },
              { value: 'en', label: 'English' },
            ],
            (v) => {
              language = v;
            },
            'grid-cols-2',
          ),
        ),
        error,
        submit,
      ),
    ),
  );
}
