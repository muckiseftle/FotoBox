import { api, type EmailSettings } from '../api';
import { field, linkRow, passwordInput, rows, section } from '../form';
import { options } from '../options';
import { h, clear, cls, adminPage, busy, toast } from '../ui';

/** The mail account of the box; each event decides whether guests may use it. */
export async function renderMail(app: HTMLElement): Promise<void> {
  clear(app);
  let s: EmailSettings;
  try {
    s = await api.getEmailSettings();
  } catch (e) {
    app.append(adminPage('mail', 'E-Mail-Konto', '', h('p', { class: 'text-red-400' }, String(e))));
    return;
  }
  const text = (value: string, placeholder: string, extra: Record<string, unknown> = {}) =>
    h('input', {
      type: 'text',
      class: cls.input,
      value,
      placeholder,
      autocomplete: 'off',
      autocapitalize: 'none',
      spellcheck: 'false',
      ...extra,
    }) as HTMLInputElement;
  const from = text(s.from, 'foto@example.com', { type: 'email', required: true });
  const host = text(s.host, 'smtp.example.com', { required: true });
  const port = text(String(s.port), '587', { inputmode: 'numeric', pattern: '[0-9]{1,5}', required: true });
  const user = text(s.user, 'meist die E-Mail-Adresse');
  const pass = passwordInput({
    placeholder: s.has_password ? 'gespeichert – leer lassen zum Behalten' : '',
    autocomplete: 'off',
  });
  const save = h('button', { type: 'submit', class: cls.button }, 'Speichern') as HTMLButtonElement;
  const form = h(
    'form',
    {
      class: 'space-y-4',
      onsubmit: (e: Event) => {
        e.preventDefault();
        void busy(save, async () => {
          try {
            await api.setEmailSettings({
              host: host.value.trim(),
              port: Number(port.value) || 587,
              user: user.value.trim(),
              from: from.value.trim(),
              password: pass.input.value || undefined,
            });
            pass.input.value = '';
            toast('Gespeichert');
          } catch (err) {
            toast(err instanceof Error ? err.message : 'Nicht gespeichert', 'error');
          }
        });
      },
    },
    field('Absender', from),
    h('div', { class: 'grid gap-4 sm:grid-cols-[1fr_8rem]' }, field('Postausgangsserver (SMTP)', host), field('Port', port)),
    field('Benutzername', user),
    field('Passwort', pass.el),
    save,
  );
  app.append(
    adminPage(
      'mail',
      'E-Mail-Konto',
      'Darüber verschickt die Fotobox Bilder an Gäste. Die Angaben stehen bei deinem E-Mail-Anbieter unter „SMTP“.',
      section('', '', form),
      section(
        'Für Gäste',
        '',
        rows(linkRow('Versand in diesem Event', options()?.email_enabled ? 'an' : 'aus', '#/share')),
      ),
    ),
  );
}
