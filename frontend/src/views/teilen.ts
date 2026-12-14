import { api, type EmailSettings, type HotspotSettings, type NetworkInfo } from '../api';
import { h, clear, cls, adminPage, statusLine, busy, icon } from '../ui';

function field(label: string, input: HTMLElement): HTMLElement {
  return h(
    'label',
    { class: 'block' },
    h('span', { class: 'block text-sm text-slate-300 mb-1' }, label),
    input,
  );
}

/** Guest WiFi: the booth's own network + WiFi QR code + captive portal. */
function hotspotCard(hs: HotspotSettings): HTMLElement {
  const enabled = h('input', { type: 'checkbox', class: 'w-5 h-5 accent-brand' }) as HTMLInputElement;
  enabled.checked = hs.enabled;
  const ssid = h('input', {
    type: 'text',
    value: hs.ssid,
    maxlength: 32,
    autocomplete: 'off',
    spellcheck: 'false',
    class: cls.input,
  }) as HTMLInputElement;
  const pass = h('input', {
    type: 'text',
    value: hs.password,
    maxlength: 63,
    autocomplete: 'off',
    spellcheck: 'false',
    placeholder: 'leer = offenes WLAN ohne Passwort',
    class: cls.input + ' font-mono',
  }) as HTMLInputElement;
  const state = statusLine('p');
  const qrBox = h('div', { class: 'hidden flex items-center gap-4' });
  let poll: number | undefined;

  const showState = (s: HotspotSettings) => {
    qrBox.classList.add('hidden');
    switch (s.state) {
      case 'off':
        state.show('Aus');
        break;
      case 'manual':
        state.show('Der Kiosk zeigt nach jeder Aufnahme den WLAN-QR-Code.', 'success');
        break;
      case 'pending':
        state.show('WLAN wird eingerichtet …');
        break;
      case 'active':
        state.show(`Aktiv – Gäste erreichen die Fotobox unter http://${s.host}/`, 'success');
        break;
      case 'error':
        state.show(s.message || 'Das WLAN konnte nicht gestartet werden.', 'error');
        break;
    }
    if (s.state === 'active' || s.state === 'manual') {
      qrBox.replaceChildren(
        h('img', {
          class: 'w-28 h-28 rounded-lg bg-white p-1',
          src: api.hotspotQrUrl(String(Date.now())),
          alt: `WLAN-QR-Code für ${s.ssid}`,
        }),
        h('p', { class: cls.muted + ' max-w-xs text-pretty' }, 'So sieht der QR-Code im Kiosk aus. Zum Testen mit der Handy-Kamera scannen.'),
      );
      qrBox.classList.remove('hidden');
    }
  };

  // On the OS the helper needs a few seconds (up to ~45 s) to bring the
  // access point up; follow its status until it settles.
  const follow = () => {
    clearTimeout(poll);
    let tries = 0;
    const tick = async () => {
      if (!qrBox.isConnected) return;
      try {
        const s = await api.getHotspotSettings();
        showState(s);
        if (s.state === 'pending' && ++tries < 40) poll = window.setTimeout(tick, 2000);
        else if (s.state === 'pending') state.show('Keine Rückmeldung vom System. Bitte die Fotobox neu starten.', 'warning');
      } catch {
        /* keep the last state */
      }
    };
    poll = window.setTimeout(tick, 1500);
  };

  const save = h(
    'button',
    {
      class: cls.button,
      onclick: () =>
        busy(save, async () => {
          try {
            await api.setHotspot({ enabled: enabled.checked, ssid: ssid.value.trim(), password: pass.value });
            const s = await api.getHotspotSettings();
            showState(s);
            if (s.state === 'pending') follow();
          } catch (e) {
            state.show(e instanceof Error ? e.message : 'Fehler', 'error');
          }
        }),
    },
    'Speichern',
  ) as HTMLButtonElement;

  showState(hs);
  if (hs.state === 'pending') follow();

  return h(
    'div',
    { class: cls.card + ' mb-6 space-y-3' },
    h('h2', { class: 'flex items-center gap-2 font-semibold' }, icon('wifi', 18), 'Gäste-WLAN'),
    h(
      'p',
      { class: cls.muted + ' text-pretty' },
      hs.managed
        ? 'Die Fotobox öffnet ein eigenes WLAN. Gäste scannen nach der Aufnahme einen QR-Code, ihr Handy verbindet sich und zeigt das Foto sofort an – ohne Internet und ohne App.'
        : 'Trage das WLAN ein, in dem die Fotobox läuft (z. B. ein Reise-Router). Der Kiosk zeigt dann zusätzlich einen QR-Code zum Verbinden. Dass sich das Foto nach dem Verbinden von selbst öffnet, gibt es nur mit SnapStation-OS.',
    ),
    hs.managed
      ? h(
          'p',
          { class: 'flex gap-2 text-sm text-amber-300 text-pretty' },
          icon('alert', 16, 'mt-0.5'),
          'Solange das Gäste-WLAN an ist, kann sich die Fotobox nicht selbst mit einem WLAN verbinden. Für Internet und Updates ein LAN-Kabel oder USB-Tethering verwenden. Wer diese Seite über WLAN geöffnet hat, verliert beim Speichern kurz die Verbindung.',
        )
      : '',
    h('label', { class: 'flex items-center gap-3 min-h-11' }, enabled, hs.managed ? 'Gäste-WLAN einschalten' : 'WLAN-QR-Code im Kiosk anzeigen'),
    field('WLAN-Name', ssid),
    field('Passwort', pass),
    h('div', { class: 'flex flex-wrap items-center gap-3' }, save, state),
    qrBox,
  );
}

export async function renderShare(app: HTMLElement): Promise<void> {
  clear(app);
  let email: EmailSettings;
  let net: NetworkInfo;
  let hs: HotspotSettings;
  try {
    [email, net, hs] = await Promise.all([api.getEmailSettings(), api.getNetwork(), api.getHotspotSettings()]);
  } catch (e) {
    app.append(adminPage('share', h('p', { class: 'text-red-400' }, String(e))));
    return;
  }

  // ---- QR address (which IP the QR / download links point to) ----
  const ipSel = h(
    'select',
    { class: cls.input },
    h('option', { value: '' }, 'Automatisch (Adresse des Kiosk-Geräts)'),
    ...net.ips.map((ip) => h('option', { value: ip }, ip)),
  ) as HTMLSelectElement;
  ipSel.value = net.selected || '';
  const netMsg = statusLine('span');
  const saveNet = h(
    'button',
    {
      class: cls.button,
      onclick: async () => {
        try {
          await api.setNetwork(ipSel.value);
          netMsg.show('Gespeichert', 'success');
          setTimeout(() => netMsg.show(''), 2500);
        } catch (e) {
          netMsg.show(e instanceof Error ? e.message : 'Fehler', 'error');
        }
      },
    },
    'Speichern',
  );

  const enabled = h('input', { type: 'checkbox', class: 'w-5 h-5 accent-brand' }) as HTMLInputElement;
  enabled.checked = email.enabled;
  const host = h('input', { type: 'text', value: email.host, placeholder: 'smtp.example.com', class: cls.input }) as HTMLInputElement;
  const port = h('input', { type: 'number', value: email.port, min: 1, max: 65535, class: cls.input }) as HTMLInputElement;
  const user = h('input', { type: 'text', value: email.user, placeholder: 'Benutzername', class: cls.input }) as HTMLInputElement;
  const from = h('input', { type: 'text', value: email.from, placeholder: 'foto@example.com', class: cls.input }) as HTMLInputElement;
  const pass = h('input', {
    type: 'password',
    placeholder: email.has_password ? '•••••• (gespeichert — leer = beibehalten)' : 'Passwort',
    class: cls.input,
  }) as HTMLInputElement;
  const emailMsg = statusLine('span');
  const saveEmail = h(
    'button',
    {
      class: cls.button,
      onclick: async () => {
        try {
          await api.setEmailSettings({
            enabled: enabled.checked,
            host: host.value,
            port: Number(port.value) || 587,
            user: user.value,
            from: from.value,
            password: pass.value || undefined,
          });
          emailMsg.show('Gespeichert', 'success');
          pass.value = '';
          setTimeout(() => emailMsg.show(''), 2500);
        } catch (e) {
          emailMsg.show(e instanceof Error ? e.message : 'Fehler', 'error');
        }
      },
    },
    'E-Mail-Einstellungen speichern',
  );

  app.append(
    adminPage(
      'share',
      h('h1', { class: 'text-xl font-bold mb-4' }, 'Teilen'),
      hotspotCard(hs),
      h(
        'div',
        { class: cls.card + ' mb-6 space-y-3' },
        h('h2', { class: 'font-semibold' }, 'QR-Code-Adresse'),
        h(
          'p',
          { class: 'text-sm text-slate-400' },
          'Welche Geräte-Adresse der QR-Code und die Download-Links verwenden. Wähle die WLAN/LAN-Adresse, damit Handys den Link erreichen.',
        ),
        h(
          'label',
          { class: 'block' },
          h('span', { class: 'block text-sm text-slate-300 mb-1' }, 'Adresse'),
          ipSel,
        ),
        net.ips.length === 0
          ? h('p', { class: 'text-xs text-amber-400' }, 'Keine Netzwerk-Adresse erkannt.')
          : '',
        h('div', { class: 'flex items-center gap-3' }, saveNet, netMsg),
      ),
      h(
        'div',
        { class: cls.card + ' space-y-3' },
        h('h2', { class: 'font-semibold' }, 'E-Mail-Versand (SMTP)'),
        h('p', { class: 'text-sm text-slate-400' }, 'Gäste können Fotos per E-Mail erhalten. QR-Code-Download steht immer zur Verfügung (im Kiosk ein-/ausblendbar).'),
        h('label', { class: 'flex items-center gap-3' }, enabled, 'E-Mail-Versand aktivieren'),
        field('SMTP-Server', host),
        field('Port', port),
        field('Benutzer', user),
        field('Absender (From)', from),
        field('Passwort', pass),
        h('div', { class: 'flex items-center gap-3' }, saveEmail, emailMsg),
      ),
      h('a', { href: '#/admin', class: 'inline-block mt-6 ' + cls.ghost }, 'Zurück zum Admin'),
    ),
  );
}
