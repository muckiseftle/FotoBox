import { api, type AirdropStatus, type HotspotSettings } from '../api';
import { choice, field, linkRow, optToggle, passwordInput, rows, seconds, section, type Choice } from '../form';
import { onLeave } from '../lifecycle';
import { options } from '../options';
import { h, clear, cls, adminPage, busy, icon, label, statusLine } from '../ui';

const NO_AIRDROP: AirdropStatus = {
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
  receive: null,
};

type Mode = 'off' | 'wifi' | 'airdrop' | 'both';

const TEXT = { type: 'text', autocomplete: 'off', autocapitalize: 'none', spellcheck: 'false', class: cls.input };

/** How a photo gets from the box onto the phone of a guest. */
export async function renderShare(app: HTMLElement): Promise<void> {
  clear(app);
  const o = options();
  if (!o) return;
  let hs: HotspotSettings;
  let ad: AirdropStatus;
  let cards: number;
  let mailReady: boolean;
  try {
    [hs, ad, cards, mailReady] = await Promise.all([
      api.getHotspotSettings(),
      api.getAirdrop().catch(() => NO_AIRDROP),
      api.wifi().then((w) => w.cards.length).catch(() => 0),
      api.getEmailSettings().then((s) => !!s.host && !!s.from),
    ]);
  } catch (e) {
    app.append(adminPage('share', 'Foto aufs Handy', '', h('p', { class: 'text-red-400' }, String(e))));
    return;
  }

  app.append(
    adminPage(
      'share',
      'Foto aufs Handy',
      'Wie kommt das Foto zum Gast?',
      wayCard(hs, ad, cards),
      section(
        'QR-Code',
        '',
        rows(
          optToggle('kiosk_show_qr', 'Nach dem Foto zeigen'),
          optToggle('qr_logo', 'Logo in die Mitte setzen', 'Das Logo lädst du unter „Design“ hoch.'),
          linkRow('Wie lange', seconds('bis getippt')(o.kiosk_result_seconds), '#/times'),
        ),
      ),
      section(
        'E-Mail',
        '',
        rows(
          optToggle('email_enabled', 'Foto per E-Mail anbieten', 'Gäste tippen ihre Adresse am Bildschirm oder am Handy ein. Braucht Internet.'),
          linkRow('E-Mail-Konto', mailReady ? 'eingerichtet' : 'fehlt noch', '#/mail'),
        ),
      ),
    ),
  );
}

function wayCard(hs: HotspotSettings, ad: AirdropStatus, cards: number): HTMLElement {
  let mode: Mode = ad.enabled && hs.enabled ? 'both' : ad.enabled ? 'airdrop' : hs.enabled ? 'wifi' : 'off';

  const ways: Choice<Mode>[] = [
    { value: 'off', label: 'Netz vor Ort', icon: 'globe', hint: 'Gäste sind im selben WLAN wie die Fotobox und scannen den QR-Code.' },
    {
      value: 'wifi',
      label: hs.managed ? 'Gäste-WLAN' : 'WLAN-Code zeigen',
      icon: 'wifi',
      hint: hs.managed
        ? 'Die Box macht ein eigenes WLAN. Geht mit jedem Handy, ohne Internet.'
        : 'Zeigt zusätzlich einen Code zum Verbinden mit dem WLAN, das du hier einträgst.',
    },
    {
      value: 'airdrop',
      label: 'AirDrop (Beta)',
      icon: 'airdrop',
      hint: ad.available ? 'Nur für iPhone, iPad und Mac. Antippen, annehmen, fertig.' : 'Gibt es nur auf dem SnapStation-OS.',
      disabled: !ad.available,
    },
    {
      value: 'both',
      label: 'Gäste-WLAN und AirDrop',
      icon: 'phone',
      hint: cards >= 2 && ad.available ? 'iPhones per AirDrop, alle anderen per WLAN.' : 'Braucht eine zweite WLAN-Karte, etwa einen USB-Stick.',
      disabled: !(cards >= 2 && ad.available),
    },
  ];

  const state = statusLine('p');
  const ssid = h('input', { ...TEXT, value: hs.ssid, maxlength: 32, required: true }) as HTMLInputElement;
  const pass = passwordInput({ value: hs.password, maxlength: 63, autocomplete: 'off', placeholder: 'leer lassen für offenes WLAN' });
  pass.input.type = 'text';
  pass.el.querySelector('button')?.remove();
  const airName = h('input', { ...TEXT, value: ad.name, maxlength: 63 }) as HTMLInputElement;

  const note = (text: string) =>
    h('p', { class: 'flex gap-2 text-sm text-amber-300 text-pretty' }, icon('alert', 16, 'mt-0.5 shrink-0'), text);

  const wifiFields = h(
    'div',
    { class: 'space-y-4' },
    h('div', { class: 'grid gap-4 sm:grid-cols-2' }, field('Name des WLANs', ssid), field('Passwort', pass.el)),
    hs.managed && cards < 2
      ? note('Mit einer WLAN-Karte ist die Box dabei nicht im Internet. Mit einem zusätzlichen USB-WLAN-Stick geht beides.')
      : '',
  );
  const airFields = h(
    'div',
    { class: 'space-y-4' },
    field('So heißt die Fotobox auf dem iPhone', airName),
    h(
      'p',
      { class: cls.muted + ' text-pretty' },
      'Gäste stellen AirDrop einmal auf „10 Minuten für alle“; der Bildschirm erklärt es ihnen. Hängt von WLAN-Karte und Bluetooth ab, deshalb vor der Feier mit einem iPhone ausprobieren.',
    ),
  );
  const showFields = () => {
    wifiFields.hidden = mode !== 'wifi' && mode !== 'both';
    airFields.hidden = mode !== 'airdrop' && mode !== 'both';
  };
  showFields();

  // The OS needs a moment (WiFi up to ~45 s, AirDrop ~10 s): follow it.
  let poll: number | undefined;
  onLeave(() => clearTimeout(poll));
  const wifiText = (s: HotspotSettings): [string, 'info' | 'success' | 'error'] =>
    s.state === 'active'
      ? ['Das Gäste-WLAN läuft.', 'success']
      : s.state === 'manual'
        ? ['Der WLAN-Code wird nach jedem Foto gezeigt.', 'success']
        : s.state === 'error'
          ? [s.message || 'Das WLAN konnte nicht starten.', 'error']
          : ['Das WLAN startet …', 'info'];
  const airText = (a: AirdropStatus): [string, 'info' | 'success' | 'error'] =>
    a.state === 'ready'
      ? [a.bluetooth === false ? 'AirDrop läuft, aber ohne Bluetooth: iPhones tauchen nur auf, solange dort „Teilen“ offen ist.' : 'AirDrop ist bereit.', 'success']
      : a.state === 'error'
        ? [a.message || 'AirDrop konnte nicht starten.', 'error']
        : [a.message || 'AirDrop startet …', 'info'];
  const refresh = async (left = 40): Promise<void> => {
    clearTimeout(poll);
    if (mode === 'off') return state.show('');
    try {
      const parts = await Promise.all([
        ...(mode === 'wifi' || mode === 'both' ? [api.getHotspotSettings().then(wifiText)] : []),
        ...(mode === 'airdrop' || mode === 'both' ? [api.getAirdrop().then(airText)] : []),
      ]);
      const tone = parts.some((p) => p[1] === 'error') ? 'error' : parts.some((p) => p[1] === 'info') ? 'info' : 'success';
      state.show(parts.map((p) => p[0]).join(' '), tone);
      if (tone !== 'info') return;
      if (left <= 0) return state.show('Keine Rückmeldung vom System. Bitte die Fotobox neu starten.', 'warning');
    } catch {
      /* the connection drops for a moment while the WiFi is switched */
    }
    poll = window.setTimeout(() => void refresh(left - 1), 2000);
  };

  const save = h('button', { type: 'submit', class: cls.button }, 'Übernehmen') as HTMLButtonElement;
  const form = h(
    'form',
    {
      class: 'space-y-5',
      onsubmit: (e: Event) => {
        e.preventDefault();
        void busy(save, async () => {
          try {
            await api.setHotspot({
              enabled: mode === 'wifi' || mode === 'both',
              ssid: ssid.value.trim(),
              password: pass.input.value,
              airdrop: mode === 'airdrop' || mode === 'both',
              airdropName: ad.available ? airName.value.trim() : undefined,
            });
            if (mode === 'off') state.show('Übernommen.', 'success', 2500);
            else await refresh();
          } catch (err) {
            state.show(err instanceof Error ? err.message : 'Das hat nicht geklappt.', 'error');
          }
        });
      },
    },
    choice('', '', mode, ways, (v) => {
      mode = v;
      showFields();
      state.show('');
    }, 'sm:grid-cols-2'),
    wifiFields,
    airFields,
    h('div', { class: 'flex flex-wrap items-center gap-3' }, save, state),
  );
  if (mode !== 'off') void refresh();

  const checks = h(
    'details',
    { class: 'group' },
    h(
      'summary',
      { class: 'min-h-11 flex items-center gap-2 cursor-pointer text-slate-300 hover:text-slate-100 list-none [&::-webkit-details-marker]:hidden' },
      icon('chevron', 18, 'transition-[rotate] duration-150 group-open:rotate-90'),
      'Vor der Feier testen',
    ),
    h('div', { class: 'pt-3 space-y-6' }, ad.available ? airdropTest() : '', hs.managed ? arrivals() : ''),
  );
  return section('', '', form, ad.available || hs.managed ? h('div', { class: 'mt-4 pt-2 border-t border-slate-700/70' }, checks) : '');
}

/** Search for real (both channels take ~20 s), then say in plain words what
 *  works and what does not; the full report is there to pass on. */
function airdropTest(): HTMLElement {
  const out = h('div', { class: 'space-y-3' });
  const state = statusLine('p');
  const btn = h('button', { type: 'button', class: cls.ghost }, ...label('AirDrop testen', 'airdrop')) as HTMLButtonElement;
  btn.addEventListener('click', () =>
    void busy(btn, async () => {
      out.replaceChildren();
      try {
        await api.airdropLook(true);
        for (let left = 30; left > 0 && btn.isConnected; left--) {
          const a = await api.getAirdrop();
          if (!a.enabled || a.state === 'error' || a.state === 'off') break;
          if (a.peers.length > 0) {
            state.show(`Gefunden: ${a.peers.map((p) => p.name || '?').join(', ')}`, 'success');
            break;
          }
          state.show(`Sucht noch ${left} s …`);
          await new Promise((r) => window.setTimeout(r, 1000));
        }
        const d = await api.airdropDiagnose();
        state.show('');
        const text = JSON.stringify(d, null, 2);
        const url = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
        out.replaceChildren(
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
            h('pre', { class: 'max-h-72 overflow-auto rounded-xl bg-slate-950 p-3 text-xs text-slate-300 whitespace-pre-wrap break-all' }, text),
          ),
          h(
            'a',
            { class: cls.ghost, href: url, download: `airdrop-diagnose-${new Date().toISOString().slice(0, 16)}.json` },
            ...label('Bericht speichern', 'download'),
          ),
        );
      } catch (e) {
        state.show(e instanceof Error ? e.message : 'Fehler', 'error');
      } finally {
        void api.airdropLook(false).catch(() => {});
      }
    }),
  );
  return h(
    'div',
    { class: 'space-y-3' },
    h('p', { class: cls.muted + ' text-pretty' }, 'iPhone entsperren, AirDrop auf „10 Minuten für alle“ stellen und neben die Box halten. Die Suche dauert bis zu 30 Sekunden.'),
    h('div', { class: 'flex flex-wrap items-center gap-3' }, btn, state),
    out,
  );
}

/** Timing of the last phones that joined the guest WiFi. */
function arrivals(): HTMLElement {
  const secs = (v: number | null) => (v == null ? '?' : v.toFixed(1).replace('.', ',') + ' s');
  const list = h('div', { class: 'space-y-2' });
  const btn = h('button', { type: 'button', class: cls.ghost }, ...label('Letzte Handys anzeigen', 'phone')) as HTMLButtonElement;
  btn.addEventListener('click', () =>
    void busy(btn, async () => {
      try {
        const { arrivals: all } = await api.hotspotArrivals();
        list.replaceChildren(
          ...(all.length
            ? all.map((a) =>
                h(
                  'p',
                  { class: 'text-sm text-slate-300 tabular-nums' },
                  `${a.at}: erste Anfrage nach ${secs(a.lease_to_request)}, ` +
                    (a.request_to_page == null ? 'Foto-Seite noch nicht geöffnet' : `Foto-Seite nach weiteren ${secs(a.request_to_page)}`),
                  h('span', { class: 'block text-slate-400 break-all' }, `${a.ip} ${a.first}`),
                ),
              )
            : [h('p', { class: cls.muted }, 'Seit dem letzten Start war noch kein Handy im Gäste-WLAN.')]),
        );
      } catch (e) {
        list.replaceChildren(h('p', { class: 'text-sm text-red-400' }, e instanceof Error ? e.message : 'Fehler'));
      }
    }),
  );
  return h(
    'div',
    { class: 'space-y-3' },
    h('p', { class: cls.muted + ' text-pretty' }, 'Zeigt, wie lange Handys vom WLAN-Beitritt bis zum Foto brauchen.'),
    btn,
    list,
  );
}
