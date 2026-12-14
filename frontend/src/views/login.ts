import { api } from '../api';
import { h, clear, cls, busy, icon } from '../ui';

/** Render the admin login form; calls `onSuccess` once authenticated. */
export function renderLogin(app: HTMLElement, onSuccess: () => void): void {
  clear(app);

  const password = h('input', {
    type: 'password',
    name: 'password',
    class: cls.input,
    placeholder: 'Admin-Passwort',
    autocomplete: 'current-password',
    required: true,
    'aria-describedby': 'login-error',
  }) as HTMLInputElement;
  const error = h('p', {
    id: 'login-error',
    class: 'flex items-center gap-1.5 text-sm text-red-400 min-h-[1.25rem]',
    role: 'alert',
  });
  const submitBtn = h('button', { type: 'submit', class: cls.button + ' w-full' }, 'Anmelden') as HTMLButtonElement;

  const form = h(
    'form',
    {
      class: cls.card + ' w-full max-w-sm animate-dialog-in',
      onsubmit: (e: Event) => {
        e.preventDefault();
        error.replaceChildren();
        password.removeAttribute('aria-invalid');
        void busy(submitBtn, async () => {
          try {
            await api.login(password.value);
            onSuccess();
          } catch (err) {
            password.setAttribute('aria-invalid', 'true');
            error.replaceChildren(icon('alert', 16), err instanceof Error ? err.message : 'Anmeldung fehlgeschlagen');
            password.select();
          }
        });
      },
    },
    h('h1', { class: 'text-xl font-bold mb-1 animate-enter' }, 'Admin-Anmeldung'),
    h('p', { class: 'text-slate-400 text-sm mb-4 animate-enter [animation-delay:100ms]' }, 'Bitte mit dem Admin-Passwort anmelden.'),
    h('label', { class: 'block mb-2 animate-enter [animation-delay:200ms]' }, h('span', { class: 'sr-only' }, 'Admin-Passwort'), password),
    error,
    submitBtn,
    h('a', { class: 'block text-center text-sm text-slate-400 hover:text-slate-200 mt-4 py-1', href: '#/' }, 'Zur Kiosk-Ansicht'),
  );

  app.append(h('div', { class: 'min-h-dvh grid place-items-center px-4' }, form));
  password.focus();
}
