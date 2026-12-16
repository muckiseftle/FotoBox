import { api, type WifiCard, type WifiOverview } from '../api';
import { h, clear, cls, adminPage, statusLine, busy, label, icon, emptyState, skeleton } from '../ui';

function cardName(c: WifiCard, i: number): string {
  const kind = c.usb ? 'USB-WLAN-Stick' : `WLAN-Karte ${i + 1} (eingebaut)`;
  return kind;
}

function roleText(c: WifiCard): { text: string; tone: string } {
  switch (c.role) {
    case 'client':
      return { text: `Verbunden mit „${c.connection}"`, tone: 'text-emerald-400' };
    case 'hotspot':
      return { text: 'Macht das Gäste-WLAN', tone: 'text-slate-100' };
    case 'airdrop':
      return { text: 'Macht AirDrop', tone: 'text-slate-100' };
    case 'off':
      return { text: 'Ausgeschaltet (Flugmodus oder Schalter?)', tone: 'text-amber-300' };
    default:
      return { text: 'Frei – mit keinem WLAN verbunden', tone: 'text-slate-300' };
  }
}

function bars(signal: number): string {
  return signal >= 70 ? 'stark' : signal >= 40 ? 'mittel' : 'schwach';
}

export async function renderNetwork(app: HTMLElement): Promise<void> {
  clear(app);
  const body = h('div', { class: 'space-y-4' }, skeleton('h-28'), skeleton('h-28'));
  const msg = statusLine();
  app.append(
    adminPage(
      'network',
      h('h1', { class: 'text-xl font-bold mb-1' }, 'Netzwerk'),
      h(
        'p',
        { class: cls.muted + ' mb-4 text-pretty' },
        'Mit einem WLAN verbinden (z. B. für Updates und E-Mail) und festlegen, welche WLAN-Karte das Gäste-WLAN ' +
          'oder AirDrop macht. Mit zwei Karten – etwa einem zusätzlichen USB-WLAN-Stick – geht beides gleichzeitig.',
      ),
      h('div', { class: 'mb-3' }, msg),
      body,
    ),
  );

  async function load(): Promise<void> {
    let o: WifiOverview;
    try {
      o = await api.wifi();
    } catch (e) {
      body.replaceChildren(emptyState('alert', 'Netzwerk nicht lesbar', e instanceof Error ? e.message : String(e)));
      return;
    }
    const addr = h(
      'section',
      { class: cls.card + ' space-y-1' },
      h('h2', { class: 'font-semibold' }, 'Adressen der Box'),
      h(
        'p',
        { class: cls.muted + ' tabular-nums' },
        o.addresses.length ? o.addresses.join(' · ') : 'Noch keine – die Box ist mit keinem Netz verbunden.',
      ),
      ...o.wired
        .filter((w) => w.state === 'connected')
        .map((w) => h('p', { class: 'text-sm text-emerald-400 flex items-center gap-1.5' }, icon('check', 16), `Kabel (${w.device}): ${w.connection}`)),
    );

    if (!o.available) {
      body.replaceChildren(
        emptyState(
          'wifi',
          'WLAN steuert hier das Betriebssystem',
          'Auf dem SnapStation-OS verbindet und verteilt die Box ihre WLAN-Karten selbst. ' +
            'Auf diesem Computer bitte das WLAN in den Systemeinstellungen verbinden.',
        ),
        addr,
      );
      return;
    }
    if (!o.cards.length) {
      body.replaceChildren(
        emptyState('wifi', 'Keine WLAN-Karte gefunden', 'Ist das WLAN per Schalter oder Flugmodus aus? Ein USB-WLAN-Stick geht auch.'),
        addr,
      );
      return;
    }
    body.replaceChildren(...o.cards.map((c, i) => wifiCard(c, i)), rolesCard(o), addr);
  }

  function wifiCard(c: WifiCard, i: number): HTMLElement {
    const role = roleText(c);
    const facts = [
      c.driver ? `Treiber ${c.driver}` : '',
      c.modes_known ? (c.ap ? 'kann Gäste-WLAN' : 'kein Gäste-WLAN möglich') : '',
      c.airdrop_support === 'verified'
        ? 'AirDrop: geprüfter Chip'
        : c.airdrop_support === 'unsupported'
          ? 'AirDrop: Chip nicht geeignet'
          : !c.modes_known
            ? ''
            : c.airdrop_modes
              ? 'AirDrop: möglich, nicht geprüft'
              : 'AirDrop: nicht möglich',
    ].filter(Boolean);
    const area = h('div', { class: 'space-y-2' });
    const actions = h('div', { class: 'flex flex-wrap gap-2' });

    if (c.role === 'client' || c.role === 'free') {
      const scanBtn = h('button', { type: 'button', class: cls.ghost }, ...label(c.role === 'client' ? 'Anderes WLAN' : 'WLAN suchen', 'wifi')) as HTMLButtonElement;
      scanBtn.addEventListener('click', () => void busy(scanBtn, () => scan(c, area)));
      actions.append(scanBtn);
    }
    if (c.role === 'client') {
      const off = h('button', { type: 'button', class: cls.ghost }, 'Trennen') as HTMLButtonElement;
      off.addEventListener('click', () =>
        void busy(off, async () => {
          try {
            await api.wifiDisconnect(c.device);
            msg.show('Getrennt.', 'success', 3000);
            await load();
          } catch (e) {
            msg.show(e instanceof Error ? e.message : 'Fehler', 'error');
          }
        }),
      );
      actions.append(off);
    }
    if (c.role === 'hotspot' || c.role === 'airdrop') {
      actions.append(
        h('a', { href: '#/share', class: cls.ghost }, ...label('Teilen-Einstellungen', 'settings')),
      );
    }

    return h(
      'section',
      { class: cls.card + ' space-y-3' },
      h(
        'div',
        { class: 'flex items-start gap-3' },
        h('div', { class: 'grid place-items-center w-10 h-10 rounded-xl bg-slate-800 text-slate-300 shrink-0' }, icon('wifi', 20)),
        h(
          'div',
          { class: 'min-w-0' },
          h('h2', { class: 'font-semibold' }, cardName(c, i), h('span', { class: 'text-slate-400 font-normal' }, ` · ${c.device}`)),
          h('p', { class: 'text-sm ' + role.tone }, role.text),
          facts.length ? h('p', { class: cls.muted }, facts.join(' · ')) : '',
        ),
      ),
      actions,
      area,
    );
  }

  async function scan(c: WifiCard, area: HTMLElement): Promise<void> {
    area.replaceChildren(skeleton('h-11'), skeleton('h-11'));
    let nets;
    try {
      nets = (await api.wifiScan(c.device)).networks;
    } catch (e) {
      area.replaceChildren();
      msg.show(e instanceof Error ? e.message : 'Fehler', 'error');
      return;
    }
    if (!nets.length) {
      area.replaceChildren(h('p', { class: cls.muted }, 'Kein WLAN in Reichweite gefunden.'));
      return;
    }
    area.replaceChildren(
      h('h3', { class: 'text-sm font-semibold text-slate-300' }, 'WLAN wählen'),
      ...nets.slice(0, 15).map((n) => {
        const b = h(
          'button',
          { type: 'button', class: cls.ghost.replace('justify-center', 'justify-between') + ' w-full text-left' },
          h('span', { class: 'flex items-center gap-2 min-w-0' }, n.secured ? icon('lock', 16) : icon('wifi', 16), h('span', { class: 'truncate' }, n.ssid)),
          h('span', { class: 'text-xs text-slate-400 shrink-0' }, (n.in_use ? 'verbunden · ' : '') + `Empfang ${bars(n.signal)}`),
        );
        b.addEventListener('click', () => join(c, n.ssid, n.secured, area));
        return b;
      }),
    );
  }

  function join(c: WifiCard, ssid: string, secured: boolean, area: HTMLElement): void {
    const pw = h('input', {
      type: 'password',
      class: cls.input,
      placeholder: 'WLAN-Passwort',
      autocomplete: 'off',
      'aria-label': `Passwort für ${ssid}`,
    }) as HTMLInputElement;
    const go = h('button', { type: 'submit', class: cls.button }, 'Verbinden') as HTMLButtonElement;
    const form = h(
      'form',
      {
        class: 'space-y-2',
        onsubmit: (e: Event) => {
          e.preventDefault();
          void busy(go, async () => {
            msg.show(`Verbinde mit „${ssid}" …`, 'info');
            try {
              await api.wifiConnect(c.device, ssid, secured ? pw.value : '');
              msg.show(`Mit „${ssid}" verbunden.`, 'success', 5000);
              await load();
            } catch (err) {
              msg.show(err instanceof Error ? err.message : 'Fehler', 'error');
            }
          });
        },
      },
      h('h3', { class: 'text-sm font-semibold text-slate-300' }, `Mit „${ssid}" verbinden`),
      secured ? pw : h('p', { class: cls.muted }, 'Offenes WLAN – ohne Passwort.'),
      h('div', { class: 'flex gap-2' }, go, h('button', { type: 'button', class: cls.ghost, onclick: () => void scan(c, area) }, 'Zurück')),
    );
    area.replaceChildren(form);
    if (secured) pw.focus();
  }

  function rolesCard(o: WifiOverview): HTMLElement {
    const options = (sel: string) => [
      h('option', { value: '' }, 'Automatisch'),
      ...o.cards.map((c, i) => h('option', { value: c.device, selected: c.device === sel }, `${cardName(c, i)} · ${c.device}`)),
    ];
    const hs = h('select', { class: cls.input }, ...options(o.hotspot_iface)) as HTMLSelectElement;
    const ad = h('select', { class: cls.input }, ...options(o.airdrop_iface)) as HTMLSelectElement;
    hs.value = o.hotspot_iface;
    ad.value = o.airdrop_iface;
    const save = h('button', { type: 'button', class: cls.button }, 'Speichern') as HTMLButtonElement;
    const rolesMsg = statusLine('span');
    save.addEventListener('click', () =>
      void busy(save, async () => {
        try {
          await api.setWifiRoles(hs.value, ad.value);
          rolesMsg.show('Gespeichert – die Karten werden umgestellt.', 'success', 4000);
          setTimeout(() => void load(), 4000);
        } catch (e) {
          rolesMsg.show(e instanceof Error ? e.message : 'Fehler', 'error');
        }
      }),
    );
    const single = o.cards.length < 2;
    return h(
      'section',
      { class: cls.card + ' space-y-3' },
      h('h2', { class: 'font-semibold' }, 'Welche Karte macht was?'),
      h(
        'p',
        { class: cls.muted + ' text-pretty' },
        single
          ? 'Mit einer WLAN-Karte macht die Box entweder Gäste-WLAN bzw. AirDrop oder ist mit einem WLAN verbunden. ' +
              'Steck einen USB-WLAN-Stick dazu, dann geht beides gleichzeitig.'
          : '„Automatisch" nimmt eine Karte, die gerade mit keinem WLAN verbunden ist. Gäste-WLAN und AirDrop ' +
              'laufen gleichzeitig, wenn sie verschiedene Karten haben.',
      ),
      h('label', { class: 'block' }, h('span', { class: 'block text-sm text-slate-300 mb-1' }, 'Gäste-WLAN über'), hs),
      h('label', { class: 'block' }, h('span', { class: 'block text-sm text-slate-300 mb-1' }, 'AirDrop über'), ad),
      h(
        'p',
        { class: cls.muted },
        `Gäste-WLAN ist ${o.hotspot_enabled ? 'an' : 'aus'}, AirDrop ist ${o.airdrop_enabled ? 'an' : 'aus'} – ein- und ausschalten unter `,
        h('a', { href: '#/share', class: 'underline hover:text-slate-200' }, 'Teilen'),
        '.',
      ),
      h('div', { class: 'flex flex-wrap items-center gap-3' }, save, rolesMsg),
    );
  }

  await load();
}
