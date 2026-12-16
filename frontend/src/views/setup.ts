import { api } from '../api';
import { h, clear, cls, busy, icon } from '../ui';

export async function renderSetup(app: HTMLElement): Promise<void> {
  clear(app);
  const status = await api.setupStatus().catch(() => null);

  const password = h('input', {
    type: 'password',
    class: cls.input,
    placeholder: 'Mindestens 6 Zeichen',
    autocomplete: 'new-password',
    minlength: 6,
    required: true,
  }) as HTMLInputElement;

  const eventName = h('input', {
    type: 'text',
    class: cls.input,
    placeholder: 'Event-Name (z. B. Hochzeit Anna & Tom)',
    value: status?.event_name && status.event_name !== 'Mein Event' ? status.event_name : '',
  }) as HTMLInputElement;

  const language = h(
    'select',
    { class: cls.input },
    h('option', { value: 'de' }, 'Deutsch'),
    h('option', { value: 'en' }, 'English'),
  ) as HTMLSelectElement;
  language.value = status?.language ?? 'de';

  const error = h('p', {
    class: 'flex items-center gap-1.5 text-sm text-red-400 min-h-[1.25rem] mb-2',
    role: 'alert',
  });

  const submit = h('button', { type: 'submit', class: cls.button + ' w-full' }, 'Einrichten & loslegen') as HTMLButtonElement;

  const onSubmit = (e: Event) => {
    e.preventDefault();
    error.replaceChildren();
    void busy(submit, async () => {
        try {
          await api.submitSetup({
            admin_password: password.value,
            event_name: eventName.value,
            language: language.value,
          });
          // Log the operator in immediately so the admin area is reachable.
          await api.login(password.value).catch(() => {});
          location.hash = '#/';
        } catch (err) {
          error.replaceChildren(icon('alert', 16), err instanceof Error ? err.message : 'Fehler beim Einrichten.');
        }
    });
  };

  app.append(
    h(
      'div',
      { class: 'min-h-dvh grid place-items-center px-4 py-8' },
      h(
        'form',
        { class: cls.card + ' w-full max-w-md animate-dialog-in', onsubmit: onSubmit },
        h('h1', { class: 'text-2xl font-bold mb-1 text-balance animate-enter' }, 'Willkommen bei SnapStation'),
        h(
          'p',
          { class: 'text-slate-400 mb-6 text-sm animate-enter [animation-delay:100ms]' },
          'Ersteinrichtung — dauert nur einen Moment.',
        ),
        h(
          'div',
          { class: 'animate-enter [animation-delay:200ms]' },
          field('Admin-Passwort', password),
          field('Event-Name', eventName),
          field('Sprache', language),
        ),
        error,
        submit,
      ),
    ),
  );
  password.focus();
}

function field(label: string, input: HTMLElement): HTMLElement {
  return h(
    'label',
    { class: 'block mb-4' },
    h('span', { class: 'block text-sm text-slate-300 mb-1' }, label),
    input,
  );
}
