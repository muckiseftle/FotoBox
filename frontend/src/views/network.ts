import { api, type NetworkInfo, type WifiCard, type WifiOverview } from '../api';
import { field, passwordInput, section } from '../form';
import { h, clear, cls, adminPage, busy, emptyState, icon, label, skeleton, statusLine, toast } from '../ui';

const fail = (e: unknown) => toast(e instanceof Error ? e.message : 'Das hat nicht geklappt.', 'error');

const cardName = (c: WifiCard, i: number) => (c.usb ? 'USB-WLAN-Stick' : i ? `Eingebautes WLAN ${i + 1}` : 'Eingebautes WLAN');

function roleText(c: WifiCard): [string, 'success' | 'info' | 'warning'] {
  switch (c.role) {
    case 'client':
      return [`verbunden mit „${c.connection}“`, 'success'];
    case 'hotspot':
      return ['macht das Gäste-WLAN', 'success'];
    case 'airdrop':
      return ['macht AirDrop', 'success'];
    case 'off':
      return ['ausgeschaltet (Flugmodus oder Schalter?)', 'warning'];
    default:
      return ['nicht verbunden', 'info'];
  }
}

const strength = (signal: number) => (signal >= 70 ? 'stark' : signal >= 40 ? 'mittel' : 'schwach');

/** How the box itself gets online. Guest WiFi and AirDrop are a matter of the
 *  event („Foto aufs Handy“). */
export async function renderNetwork(app: HTMLElement): Promise<void> {
  clear(app);
  const body = h('div', { class: 'space-y-5' }, skeleton('h-32 rounded-[1.25rem]'), skeleton('h-32 rounded-[1.25rem]'));
  app.append(
    adminPage(
      'network',
      'Internet',
      'Womit die Fotobox selbst verbunden ist: für Updates, E-Mail und Gäste im WLAN vor Ort.',
      body,
    ),
  );

  async function load(): Promise<void> {
    let o: WifiOverview;
    let net: NetworkInfo;
    try {
      [o, net] = await Promise.all([api.wifi(), api.getNetwork()]);
    } catch (e) {
      body.replaceChildren(emptyState('alert', 'Netzwerk nicht lesbar', e instanceof Error ? e.message : String(e)));
      return;
    }
    const wired = o.wired.filter((w) => w.state === 'connected');
    body.replaceChildren(
      ...(wired.length
        ? [
            section(
              'Netzwerkkabel',
              '',
              ...wired.map((w) => {
                const s = statusLine('p');
                s.show(`Verbunden (${w.device})`, 'success');
                return s;
              }),
            ),
          ]
        : []),
      ...(!o.available
        ? [section('WLAN', 'Auf diesem Computer verbindest du das WLAN in den Systemeinstellungen. Auf dem SnapStation-OS geht es direkt hier.')]
        : !o.cards.length
          ? [section('WLAN', 'Keine WLAN-Karte gefunden. Ist sie per Schalter oder Flugmodus aus? Ein USB-WLAN-Stick geht auch.')]
          : o.cards.map((c, i) => wifiCard(c, i))),
      addressCard(o, net),
      ...(o.available && o.cards.length > 1 ? [rolesCard(o)] : []),
    );
  }

  function wifiCard(c: WifiCard, i: number): HTMLElement {
    const [text, tone] = roleText(c);
    const state = statusLine('p');
    state.show(text.charAt(0).toUpperCase() + text.slice(1), tone);
    const area = h('div', { class: 'space-y-2' });
    const actions = h('div', { class: 'flex flex-wrap gap-2' });
    if (c.role === 'client' || c.role === 'free') {
      const scan = h(
        'button',
        { type: 'button', class: c.role === 'free' ? cls.button : cls.ghost },
        ...label(c.role === 'client' ? 'Anderes WLAN' : 'Mit WLAN verbinden', 'wifi'),
      ) as HTMLButtonElement;
      scan.addEventListener('click', () => void busy(scan, () => showNetworks(c, area)));
      actions.append(scan);
    }
    if (c.role === 'client') {
      const off = h('button', { type: 'button', class: cls.ghost }, 'Trennen') as HTMLButtonElement;
      off.addEventListener('click', () =>
        void busy(off, async () => {
          try {
            await api.wifiDisconnect(c.device);
            toast('Getrennt');
            await load();
          } catch (e) {
            fail(e);
          }
        }),
      );
      actions.append(off);
    }
    if (c.role === 'hotspot' || c.role === 'airdrop') {
      actions.append(h('a', { href: '#/share', class: cls.ghost }, ...label('Foto aufs Handy', 'phone')));
    }
    const facts = [
      c.device,
      c.driver && `Treiber ${c.driver}`,
      c.modes_known && (c.ap ? 'kann Gäste-WLAN' : 'kein Gäste-WLAN möglich'),
      c.airdrop_support === 'verified'
        ? 'AirDrop geprüft'
        : c.airdrop_support === 'unsupported'
          ? 'AirDrop nicht möglich'
          : c.modes_known && (c.airdrop_modes ? 'AirDrop ungeprüft' : 'AirDrop nicht möglich'),
    ].filter(Boolean);
    return section(
      cardName(c, i),
      '',
      h('div', { class: 'space-y-4 -mt-2' }, h('div', {}, state, h('p', { class: cls.muted }, facts.join(', '))), actions, area),
    );
  }

  async function showNetworks(c: WifiCard, area: HTMLElement): Promise<void> {
    area.replaceChildren(skeleton('h-12 rounded-xl'), skeleton('h-12 rounded-xl'));
    try {
      const nets = (await api.wifiScan(c.device)).networks;
      if (!nets.length) {
        area.replaceChildren(h('p', { class: cls.muted }, 'Kein WLAN in Reichweite.'));
        return;
      }
      area.replaceChildren(
        ...nets.slice(0, 15).map((n) =>
          h(
            'button',
            {
              type: 'button',
              class: cls.ghost.replace('justify-center', 'justify-between') + ' w-full text-left',
              onclick: () => join(c, n.ssid, n.secured, area),
            },
            h('span', { class: 'flex items-center gap-3 min-w-0' }, icon(n.secured ? 'lock' : 'wifi', 18), h('span', { class: 'truncate' }, n.ssid)),
            h('span', { class: 'text-sm font-normal text-slate-300 shrink-0' }, n.in_use ? 'verbunden' : `Empfang ${strength(n.signal)}`),
          ),
        ),
      );
    } catch (e) {
      area.replaceChildren();
      fail(e);
    }
  }

  function join(c: WifiCard, ssid: string, secured: boolean, area: HTMLElement): void {
    const pw = passwordInput({ autocomplete: 'off', required: secured, minlength: secured ? 8 : 0 });
    const go = h('button', { type: 'submit', class: cls.button }, 'Verbinden') as HTMLButtonElement;
    area.replaceChildren(
      h(
        'form',
        {
          class: 'space-y-4',
          onsubmit: (e: Event) => {
            e.preventDefault();
            void busy(go, async () => {
              try {
                await api.wifiConnect(c.device, ssid, secured ? pw.input.value : '');
                toast(`Mit „${ssid}“ verbunden`);
                await load();
              } catch (err) {
                fail(err);
              }
            });
          },
        },
        secured ? field(`Passwort für „${ssid}“`, pw.el) : h('p', {}, `„${ssid}“ ist ein offenes WLAN ohne Passwort.`),
        h('div', { class: 'flex gap-2' }, go, h('button', { type: 'button', class: cls.ghost, onclick: () => void showNetworks(c, area) }, 'Zurück')),
      ),
    );
    if (secured) pw.input.focus();
  }

  function addressCard(o: WifiOverview, net: NetworkInfo): HTMLElement {
    const all = [...new Set([...o.addresses, ...net.ips])];
    const sel = h(
      'select',
      {
        class: cls.input,
        onchange: async () => {
          try {
            await api.setNetwork(sel.value);
            toast('Gespeichert');
          } catch (e) {
            fail(e);
          }
        },
      },
      h('option', { value: '' }, net.auto ? `Automatisch (${net.auto})` : 'Automatisch'),
      ...net.ips.map((ip) => h('option', { value: ip }, ip)),
    ) as HTMLSelectElement;
    sel.value = net.selected;
    return section(
      'Adresse der Fotobox',
      all.length
        ? `Im selben Netz öffnest du die Einstellungen auch am Handy oder Laptop: http://${net.selected || net.auto || all[0]}${location.port ? ':' + location.port : ''}/#/admin`
        : 'Die Fotobox ist mit keinem Netz verbunden.',
      net.ips.length > 1 ? field('Adresse in den QR-Codes', sel, 'Nur ändern, wenn Handys den QR-Code nicht öffnen können.') : '',
    );
  }

  function rolesCard(o: WifiOverview): HTMLElement {
    const pick = (value: string) => {
      const s = h(
        'select',
        { class: cls.input },
        h('option', { value: '' }, 'Automatisch'),
        ...o.cards.map((c, i) => h('option', { value: c.device }, `${cardName(c, i)} (${c.device})`)),
      ) as HTMLSelectElement;
      s.value = value;
      return s;
    };
    const hs = pick(o.hotspot_iface);
    const ad = pick(o.airdrop_iface);
    const save = async () => {
      try {
        await api.setWifiRoles(hs.value, ad.value);
        toast('Gespeichert, die Karten werden umgestellt');
      } catch (e) {
        fail(e);
      }
    };
    hs.addEventListener('change', () => void save());
    ad.addEventListener('change', () => void save());
    return section(
      'Welche Karte macht was?',
      '„Automatisch“ nimmt eine Karte, die gerade mit keinem WLAN verbunden ist.',
      h('div', { class: 'grid gap-4 sm:grid-cols-2' }, field('Gäste-WLAN', hs), field('AirDrop', ad)),
    );
  }

  await load();
}
