import { api } from '../api';
import { field, passwordInput } from '../form';
import { h, clear, cls, brandMark, busy, icon, label } from '../ui';

/** Render the admin login form; calls `onSuccess` once authenticated. */
export function renderLogin(app: HTMLElement, onSuccess: () => void): void {
  clear(app);
  const pw = passwordInput({ name: 'password', autocomplete: 'current-password', required: true, 'aria-describedby': 'login-error' });
  const error = h('p', { id: 'login-error', class: 'flex items-center gap-1.5 text-sm text-red-400 empty:hidden', role: 'alert' });
  const submit = h('button', { type: 'submit', class: cls.button + ' w-full' }, 'Anmelden') as HTMLButtonElement;

  app.append(
    h(
      'div',
      { class: 'house min-h-dvh grid place-items-center px-4 pt-6 pb-[calc(1.5rem+var(--osk-h))]' },
      h(
        'form',
        {
          class: 'w-full max-w-sm space-y-5 animate-enter',
          onsubmit: (e: Event) => {
            e.preventDefault();
            error.replaceChildren();
            pw.input.removeAttribute('aria-invalid');
            void busy(submit, async () => {
              try {
                await api.login(pw.input.value);
                onSuccess();
              } catch (err) {
                pw.input.setAttribute('aria-invalid', 'true');
                error.replaceChildren(icon('alert', 16), err instanceof Error ? err.message : 'Anmeldung fehlgeschlagen');
                pw.input.select();
              }
            });
          },
        },
        brandMark(56),
        h('h1', { class: 'font-display text-4xl font-extrabold' }, 'Einstellungen'),
        field('Admin-Passwort', pw.el),
        error,
        submit,
        h('a', { class: cls.ghost + ' w-full', href: '#/' }, ...label('Zurück zur Fotobox', 'camera')),
      ),
    ),
  );
  pw.input.focus();
}
