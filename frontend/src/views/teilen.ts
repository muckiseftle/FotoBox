import { api, type AirdropStatus, type EmailSettings, type HotspotSettings, type NetworkInfo } from '../api';
import { h, clear, cls, adminPage, statusLine, busy, icon, label } from '../ui';

function field(label: string, input: HTMLElement): HTMLElement {
  return h(
    'label',
    { class: 'block' },
    h('span', { class: 'block text-sm text-slate-300 mb-1' }, label),
    input,
  );
}

type PhoneMode = 'off' | 'wifi' | 'airdrop' | 'both';
const QR_ONLY = 'Gäste bekommen ihr Foto über den QR-Code.';

/** One choice in the "Fotos aufs Handy" radio group. */
function modeOption(
  name: string,
  value: PhoneMode,
  title: (Node | string)[],
  text: string,
  disabled = false,
): { el: HTMLElement; input: HTMLInputElement } {
  const input = h('input', {
    type: 'radio',
    name,
    value,
    class: 'mt-1 w-5 h-5 accent-brand shrink-0',
  }) as HTMLInputElement;
  input.disabled = disabled;
  const el = h(
    'label',
    {
      class:
        'flex gap-3 rounded-xl border border-slate-700 p-3 min-h-11 cursor-pointer transition-[border-color,background-color] duration-150 ' +
        'has-[:checked]:border-brand has-[:checked]:bg-brand/10 has-[:disabled]:cursor-not-allowed has-[:disabled]:opacity-60',
    },
    input,
    h(
      'span',
      { class: 'block' },
      h('span', { class: 'flex items-center gap-2 font-medium' }, ...title),
      h('span', { class: 'block ' + cls.muted + ' text-pretty' }, text),
    ),
  );
  return { el, input };
}

/** How guests get their photo onto the phone: QR only, the booth's own
 *  guest WiFi (captive portal) or AirDrop. One WiFi card does one at a time;
 *  with two cards guest WiFi and AirDrop run side by side. */
function phoneCard(hs: HotspotSettings, ad: AirdropStatus, cards: number): HTMLElement {
  const mode: PhoneMode = ad.enabled && hs.enabled ? 'both' : ad.enabled ? 'airdrop' : hs.enabled ? 'wifi' : 'off';
  const off = modeOption('phone-mode', 'off', ['Nur QR-Code'], 'Gäste laden das Foto über das WLAN oder Internet, in dem die Fotobox hängt (QR-Code-Adresse unten).');
  const wifi = modeOption(
    'phone-mode',
    'wifi',
    [icon('wifi', 16), hs.managed ? 'Gäste-WLAN' : 'WLAN-QR-Code im Kiosk'],
    hs.managed
      ? 'Für alle Handys. Die Fotobox öffnet ein eigenes WLAN; Gäste scannen einen QR-Code und das Foto öffnet sich von selbst – ohne Internet, ohne App.'
      : 'Trage das WLAN ein, in dem die Fotobox läuft (z. B. ein Reise-Router). Der Kiosk zeigt dann zusätzlich einen QR-Code zum Verbinden.',
  );
  const air = modeOption(
    'phone-mode',
    'airdrop',
    [icon('airdrop', 16), 'AirDrop', h('span', { class: 'rounded-full bg-slate-700 px-2 py-0.5 text-xs font-medium text-slate-200' }, 'Beta')],
    ad.available
      ? 'Für iPhone, iPad und Mac. Gäste tippen am Kiosk auf ihr iPhone und das Foto landet direkt in ihren Fotos – ohne WLAN-Wechsel, ohne QR-Code.'
      : 'Gibt es nur auf dem SnapStation-OS (mit dem Paket snapstation-airdrop).',
    !ad.available,
  );
  const both = modeOption(
    'phone-mode',
    'both',
    [icon('wifi', 16), icon('airdrop', 16), 'Gäste-WLAN + AirDrop'],
    cards >= 2 && ad.available
      ? 'iPhones bekommen das Foto per AirDrop, alle anderen Handys über das Gäste-WLAN. Braucht zwei WLAN-Karten – die Zuordnung steht unter Netzwerk.'
      : 'Braucht zwei WLAN-Karten (z. B. einen USB-WLAN-Stick dazu) und das SnapStation-OS mit AirDrop.',
    !(cards >= 2 && ad.available),
  );
  const radios = [off.input, wifi.input, air.input, both.input];
  for (const r of radios) r.checked = r.value === mode;
  const selected = (): PhoneMode => (radios.find((r) => r.checked)?.value as PhoneMode) ?? 'off';

  // ---- Gäste-WLAN fields ----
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
  // Timing of the last phones that joined: where does the time go?
  const secs = (v: number | null) => (v == null ? '?' : v.toFixed(1).replace('.', ',') + ' s');
  const arrivalList = h('div', { class: 'space-y-1' });
  const arrivalBtn = h('button', { type: 'button', class: cls.ghost }, ...label('Letzte Handys anzeigen', 'phone')) as HTMLButtonElement;
  arrivalBtn.addEventListener('click', () =>
    void busy(arrivalBtn, async () => {
      try {
        const { arrivals } = await api.hotspotArrivals();
        arrivalList.replaceChildren(
          ...(arrivals.length
            ? arrivals.map((a) =>
                h(
                  'p',
                  { class: 'text-sm text-slate-300 tabular-nums' },
                  h('span', { class: 'font-medium' }, a.at),
                  ` · WLAN beigetreten → erste Anfrage ${secs(a.lease_to_request)}` +
                    ` · → Foto-Seite ${a.request_to_page == null ? 'noch nicht' : secs(a.request_to_page)}` +
                    (a.paired ? ' · mit Foto verbunden' : ''),
                  h('span', { class: 'block text-xs text-slate-400 break-all' }, `${a.ip} · ${a.first}`),
                ),
              )
            : [h('p', { class: cls.muted }, 'Noch kein Handy im Gäste-WLAN seit dem letzten Start.')]),
        );
      } catch (e) {
        arrivalList.replaceChildren(h('p', { class: 'text-sm text-red-400' }, e instanceof Error ? e.message : 'Fehler'));
      }
    }),
  );
  const arrivalBox = h(
    'div',
    { class: 'space-y-2' },
    h(
      'p',
      { class: cls.muted + ' text-pretty' },
      'Zeitmessung: Wie lange dauert es vom WLAN-Beitritt bis zur ersten Anfrage des Handys und bis die Foto-Seite da ist?',
    ),
    arrivalBtn,
    arrivalList,
  );

  const wifiFields = h(
    'div',
    { class: 'space-y-3' },
    hs.managed
      ? h(
          'p',
          { class: 'flex gap-2 text-sm text-amber-300 text-pretty' },
          icon('alert', 16, 'mt-0.5'),
          'Mit nur einer WLAN-Karte kann sich die Fotobox nicht gleichzeitig selbst mit einem WLAN verbinden. Mit einem zusätzlichen USB-WLAN-Stick geht beides (Admin → Netzwerk). Wer diese Seite über WLAN geöffnet hat, verliert beim Speichern kurz die Verbindung.',
        )
      : '',
    field('WLAN-Name', ssid),
    field('Passwort', pass),
    hs.managed ? arrivalBox : '',
  );

  // ---- AirDrop fields ----
  const airName = h('input', {
    type: 'text',
    value: ad.name,
    maxlength: 63,
    autocomplete: 'off',
    class: cls.input,
  }) as HTMLInputElement;
  // Test: search for real (both channels take ~20 s), then say in plain words
  // what works and what does not; the full report is there to pass on.
  const TEST_SECONDS = 30;
  const diagOut = h('div', { class: 'space-y-3' });
  const testState = statusLine('p');
  const diagBtn = h('button', { type: 'button', class: cls.ghost }, ...label('AirDrop testen', 'airdrop')) as HTMLButtonElement;
  diagBtn.addEventListener('click', () =>
    void busy(diagBtn, async () => {
      diagOut.replaceChildren();
      try {
        await api.airdropLook(true);
        for (let left = TEST_SECONDS; left > 0 && diagBtn.isConnected; left--) {
          const a = await api.getAirdrop();
          if (!a.enabled || a.state === 'error' || a.state === 'off') break;
          if (a.peers.length > 0) {
            testState.show(`Gefunden: ${a.peers.map((p) => p.name || '?').join(', ')}`, 'success');
            break;
          }
          testState.show(`Suche läuft, noch ${left} s – iPhone entsperrt daneben halten …`);
          await new Promise((r) => window.setTimeout(r, 1000));
        }
        const d = await api.airdropDiagnose();
        testState.show('');
        const text = JSON.stringify(d, null, 2);
        const blob = new Blob([text], { type: 'application/json' });
        diagOut.replaceChildren(
          h(
            'ul',
            { class: 'space-y-1.5' },
            ...d.findings.map((f) => {
              const line = statusLine('span');
              line.removeAttribute('role');
              line.show(f.text, f.tone);
              return h('li', { class: 'text-pretty' }, line);
            }),
          ),
          h(
            'details',
            { class: 'text-sm' },
            h('summary', { class: 'min-h-11 content-center cursor-pointer text-slate-300' }, 'Technischer Bericht'),
            h('pre', { class: 'max-h-72 overflow-auto rounded-xl bg-black/40 p-3 text-xs text-slate-300 whitespace-pre-wrap break-all' }, text),
          ),
          h(
            'a',
            { class: cls.ghost, href: URL.createObjectURL(blob), download: `airdrop-diagnose-${new Date().toISOString().slice(0, 16)}.json` },
            ...label('Bericht speichern', 'download'),
          ),
        );
      } catch (e) {
        testState.show(e instanceof Error ? e.message : 'Fehler', 'error');
      } finally {
        void api.airdropLook(false).catch(() => {});
      }
    }),
  );

  const airFields = h(
    'div',
    { class: 'space-y-3' },
    field('Name, den die iPhones als Absender sehen', airName),
    h(
      'ul',
      { class: 'space-y-1 ' + cls.muted + ' text-pretty list-disc pl-5' },
      h('li', {}, 'Gäste stellen am iPhone einmal AirDrop auf „Für alle (10 Minuten)“ (Einstellungen → Allgemein → AirDrop). Der Kiosk erklärt das auch.'),
      h('li', {}, 'Die Fotobox nimmt nie etwas an – sie sendet nur ihre eigenen Fotos.'),
      h('li', {}, 'Beta: hängt von WLAN-Karte und Bluetooth ab. Geprüfte Chips: Intel (iwlwifi) und USB-Sticks mit AR9170 (carl9170). Welcher Chip in der Box steckt, zeigt Admin → Netzwerk. Vor der Feier mit einem iPhone ausprobieren.'),
    ),
    h(
      'div',
      { class: 'space-y-2' },
      h('p', { class: cls.muted + ' text-pretty' }, 'Vor der Feier ausprobieren: iPhone entsperren, AirDrop auf „Für alle (10 Minuten)“ stellen und neben die Box halten. Der Test sucht bis zu 30 Sekunden auf beiden AirDrop-Kanälen.'),
      h('div', { class: 'flex flex-wrap items-center gap-3' }, diagBtn, testState),
      diagOut,
    ),
    h(
      'p',
      { class: 'flex gap-2 text-sm text-amber-300 text-pretty' },
      icon('alert', 16, 'mt-0.5'),
      'Die WLAN-Karte, die AirDrop macht, kann nichts anderes. Mit nur einer Karte: kein Gäste-WLAN und keine eigene WLAN-Verbindung – dafür einen USB-WLAN-Stick dazustecken (Admin → Netzwerk) oder ein LAN-Kabel verwenden.',
    ),
  );

  const showFields = () => {
    wifiFields.hidden = selected() !== 'wifi' && selected() !== 'both';
    airFields.hidden = selected() !== 'airdrop' && selected() !== 'both';
  };
  for (const r of radios) r.addEventListener('change', showFields);
  showFields();

  const state = statusLine('p');
  const qrBox = h('div', { class: 'hidden flex items-center gap-4' });
  let poll: number | undefined;

  const showWifi = (s: HotspotSettings): boolean => {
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
    return s.state === 'pending';
  };

  const showAir = (a: AirdropStatus): boolean => {
    switch (a.state) {
      case 'ready':
        if (a.bluetooth === false)
          state.show('Bereit, aber ohne Bluetooth: iPhones finden die Fotobox nur, solange dort „Teilen“ offen ist.', 'warning');
        else state.show(`Bereit – iPhones sehen „${a.name}“.`, 'success');
        break;
      case 'starting':
        state.show(a.message || 'AirDrop wird eingeschaltet …');
        break;
      case 'error':
        state.show(a.message || 'AirDrop konnte nicht gestartet werden.', 'error');
        break;
      default:
        state.show(a.message || 'Aus');
    }
    return a.state === 'starting';
  };

  /** Show the state of what is switched on; true while it is still starting. */
  const refresh = async (): Promise<boolean> => {
    qrBox.classList.add('hidden');
    const m = selected();
    if (m === 'both') {
      const [w, a] = await Promise.all([api.getHotspotSettings(), api.getAirdrop()]);
      const wPending = showWifi(w);
      const wText = state.textContent ?? '';
      const aPending = showAir(a);
      const aText = state.textContent ?? '';
      const bad = w.state === 'error' || a.state === 'error';
      state.show(`WLAN: ${wText} · AirDrop: ${aText}`, bad ? 'error' : wPending || aPending ? 'info' : 'success');
      return wPending || aPending;
    }
    if (m === 'airdrop') return showAir(await api.getAirdrop());
    if (m === 'wifi') return showWifi(await api.getHotspotSettings());
    state.show(QR_ONLY);
    return false;
  };

  // On the OS the helper needs a few seconds (the hotspot up to ~45 s, the
  // AirDrop radio ~10 s); follow its status until it settles.
  const follow = () => {
    clearTimeout(poll);
    let tries = 0;
    const tick = async () => {
      if (!qrBox.isConnected) return;
      try {
        const pending = await refresh();
        if (pending && ++tries < 40) poll = window.setTimeout(tick, 2000);
        else if (pending) state.show('Keine Rückmeldung vom System. Bitte die Fotobox neu starten.', 'warning');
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
            const m = selected();
            await api.setHotspot({
              enabled: m === 'wifi' || m === 'both',
              ssid: ssid.value.trim(),
              password: pass.value,
              airdrop: m === 'airdrop' || m === 'both',
              airdropName: ad.available ? airName.value.trim() : undefined,
            });
            if (await refresh()) follow();
          } catch (e) {
            state.show(e instanceof Error ? e.message : 'Fehler', 'error');
          }
        }),
    },
    'Speichern',
  ) as HTMLButtonElement;

  if (mode === 'off') state.show(QR_ONLY);
  else if (mode === 'both') void refresh().then((p) => p && follow());
  else if (mode === 'airdrop' ? showAir(ad) : showWifi(hs)) follow();

  return h(
    'div',
    { class: cls.card + ' mb-6 space-y-4' },
    h('h2', { class: 'flex items-center gap-2 font-semibold' }, icon('phone', 18), 'Fotos aufs Handy'),
    h(
      'fieldset',
      { class: 'space-y-2' },
      h('legend', { class: cls.muted + ' mb-2 text-pretty' }, 'Wie kommt das Foto zum Gast? Eine WLAN-Karte kann nur eines davon gleichzeitig.'),
      off.el,
      wifi.el,
      air.el,
      both.el,
    ),
    wifiFields,
    airFields,
    h('div', { class: 'flex flex-wrap items-center gap-3' }, save, state),
    qrBox,
  );
}

export async function renderShare(app: HTMLElement): Promise<void> {
  clear(app);
  let email: EmailSettings;
  let net: NetworkInfo;
  let hs: HotspotSettings;
  let ad: AirdropStatus;
  try {
    [email, net, hs, ad] = await Promise.all([
      api.getEmailSettings(),
      api.getNetwork(),
      api.getHotspotSettings(),
      api.getAirdrop().catch(
        (): AirdropStatus => ({
          available: false,
          enabled: false,
          name: '',
          state: 'unavailable',
          message: '',
          bluetooth: null,
          looking: false,
          unwilling: 0,
          peers: [],
          send: null,
        }),
      ),
    ]);
  } catch (e) {
    app.append(adminPage('share', h('p', { class: 'text-red-400' }, String(e))));
    return;
  }
  const cards = await api
    .wifi()
    .then((w) => w.cards.length)
    .catch(() => 0);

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
      phoneCard(hs, ad, cards),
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
