// A QR code that brings a phone to a page of the booth: first into the guest
// WiFi, then to the page – or straight there when phone and booth share a
// network. Used for the event export and for pictures sent from a phone.

import { api, linkHost, onBoothDevice, originAt, type HotspotSettings, type NetworkInfo } from './api';
import { choice, type Choice } from './form';
import { h, cls, busy, label, spinner, toast } from './ui';

type Net = 'wifi' | 'lan';

/** Another way next to the two networks, with its own panel. */
export interface ExtraWay<W extends string> {
  value: W;
  label: string;
  icon: Choice<string>['icon'];
  hint: string;
  panel: () => HTMLElement;
}

export interface PhoneCode<W extends string> {
  el: HTMLElement;
  /** Look at the networks, show the code and follow the phones that join. */
  start: (way?: Net | W) => Promise<void>;
  stop: () => void;
  /** Draw again, e.g. when the panel of an extra way changed. */
  draw: () => void;
  way: () => Net | W | null;
  go: (way: Net | W) => void;
  /** One WiFi card or more, and what the guest WiFi is doing. */
  cards: () => number;
  hotspot: () => HotspotSettings | null;
}

export function phoneCode<W extends string = never>(opts: {
  /** Path of the page (`/e/…`), empty while there is none. */
  path: () => string | undefined;
  alt: string;
  title: string;
  text: string;
  /** What comes after joining the WiFi. */
  next: string;
  /** Shown before the networks. */
  extra?: ExtraWay<W>[];
  onWay?: (way: Net | W) => void;
}): PhoneCode<W> {
  const el = h('div', { class: 'space-y-6' });
  let way: Net | W | null = null;
  let step: 1 | 2 = 1;
  let hs: HotspotSettings | null = null;
  let net: NetworkInfo | null = null;
  let cards = 0;
  /** Phones that were in the guest WiFi before the code was shown. */
  let known: number | null = null;
  let timer: number | undefined;

  const load = async () => {
    [hs, net, cards] = await Promise.all([
      api.getHotspotSettings().catch(() => null),
      api.getNetwork().catch(() => null),
      api.wifi().then((w) => w.cards.length).catch(() => 0),
    ]);
  };
  const wifiUp = () => hs?.state === 'active' || hs?.state === 'manual';
  /** Where the venue's network reaches the box. */
  const lan = () => linkHost(net) || (onBoothDevice() ? '' : location.hostname);

  const qr = (src: string, alt: string) =>
    h('img', { class: 'w-56 max-w-full rounded-2xl bg-white shrink-0', src, alt, width: 224, height: 224 });
  const panel = (img: HTMLElement | '', ...text: (Node | string)[]) =>
    h('div', { class: 'flex flex-wrap items-center gap-6 animate-fade-in' }, img, h('div', { class: 'min-w-0 flex-1 basis-60 space-y-3' }, ...text));
  const stepTitle = (text: string) => h('h3', { class: 'font-display text-xl font-semibold text-balance' }, text);

  const linkCode = (host: string, back: boolean) => {
    const url = originAt(host) + (opts.path() ?? '');
    return panel(
      qr(api.qrFor(url), opts.alt),
      back ? h('p', { class: 'text-sm text-slate-400' }, 'Schritt 2 von 2') : '',
      stepTitle(opts.title),
      h('p', { class: 'text-slate-300 text-pretty' }, opts.text),
      h('p', { class: 'font-mono text-sm break-all text-slate-300 select-all' }, url),
      back
        ? h('button', { type: 'button', class: cls.ghost, onclick: () => ((step = 1), draw()) }, ...label('Zurück zum WLAN-Code', 'back'))
        : '',
    );
  };

  const wifiPanel = (): HTMLElement => {
    if (!wifiUp()) {
      if (hs?.state === 'pending')
        return panel('', h('p', { class: 'flex items-center gap-3' }, spinner(20), 'Das Gäste-WLAN startet …'));
      const on = h('button', { type: 'button', class: cls.button }, ...label('Gäste-WLAN einschalten', 'wifi')) as HTMLButtonElement;
      on.addEventListener('click', () =>
        void busy(on, async () => {
          try {
            await api.setHotspot({
              enabled: true,
              ssid: hs?.ssid || 'Fotobox',
              password: hs?.password ?? '',
              // One card can only do one of the two.
              airdrop: cards < 2 ? false : undefined,
            });
            await load();
            draw();
          } catch (e) {
            toast(e instanceof Error ? e.message : 'Das hat nicht geklappt.', 'error');
          }
        }),
      );
      return panel(
        '',
        hs?.state === 'error' ? h('p', { class: 'text-red-400' }, hs.message) : '',
        h(
          'p',
          { class: 'text-slate-300 text-pretty' },
          hs?.managed
            ? 'Das Gäste-WLAN ist aus.' + (cards < 2 ? ' Solange es läuft, sind Internet per WLAN und AirDrop unterbrochen.' : '')
            : 'Auf diesem Computer kann SnapStation kein eigenes WLAN öffnen. Nimm „WLAN vor Ort“.',
        ),
        hs?.managed ? on : '',
      );
    }
    if (step === 2) return linkCode(hs!.host || lan(), true);
    return panel(
      qr(api.hotspotQrUrl(hs!.ssid), `WLAN-QR-Code für ${hs!.ssid}`),
      h('p', { class: 'text-sm text-slate-400' }, 'Schritt 1 von 2'),
      stepTitle(`Mit „${hs!.ssid}“ verbinden`),
      h('p', { class: 'text-slate-300 text-pretty' }, 'Mit der Handy-Kamera scannen und beitreten. ' + opts.next),
      hs!.password ? h('p', { class: 'text-sm text-slate-300' }, 'Passwort: ', h('span', { class: 'font-mono select-all' }, hs!.password)) : '',
      h('button', { type: 'button', class: cls.ghost, onclick: () => ((step = 2), draw()) }, 'Schon verbunden? Weiter'),
    );
  };

  const lanPanel = (): HTMLElement =>
    lan()
      ? h(
          'div',
          { class: 'space-y-4' },
          linkCode(lan(), false),
          h('p', { class: cls.muted + ' text-pretty' }, 'Das Handy oder der Laptop muss im selben Netz sein wie die Fotobox.'),
        )
      : panel(
          '',
          h('p', { class: 'text-slate-300 text-pretty' }, 'Die Fotobox ist gerade in keinem Netz.'),
          h('a', { href: '#/network', class: cls.button }, ...label('Mit einem WLAN verbinden', 'wifi')),
        );

  const extra = opts.extra ?? [];
  const body = h('div', {});
  let ways: HTMLElement | null = null;
  const pick = (v: Net | W) => {
    way = v;
    step = 1;
    known = null;
    opts.onWay?.(v);
    draw();
  };
  const draw = () => {
    if (!way) return;
    if (!ways) {
      ways = choice<Net | W>(
        '',
        '',
        way,
        [
          ...extra,
          { value: 'wifi', label: 'Gäste-WLAN', icon: 'wifi', hint: 'Direkt von der Fotobox, ohne Internet' },
          { value: 'lan', label: 'WLAN vor Ort', icon: 'globe', hint: 'Handy und Fotobox im selben Netz' },
        ],
        pick,
        'sm:grid-cols-2',
      );
      el.replaceChildren(ways, body);
    }
    const own = extra.find((x) => x.value === way);
    body.replaceChildren(own ? own.panel() : way === 'wifi' ? wifiPanel() : lanPanel());
  };

  // Follow the guest WiFi: starting up, and phones that join while the first
  // code is on screen.
  const follow = async () => {
    if (way !== 'wifi') return;
    if (!wifiUp()) {
      const before = hs?.state;
      hs = await api.getHotspotSettings().catch(() => hs);
      if (hs?.state !== before && way === 'wifi') draw();
      return;
    }
    if (step !== 1 || hs?.state !== 'active') return;
    const n = await api.hotspotArrivals().then((a) => a.arrivals.length).catch(() => null);
    if (n === null || way !== 'wifi') return;
    if (known !== null && n > known) {
      step = 2;
      draw();
    }
    known = n;
  };

  const stop = () => clearInterval(timer);
  return {
    el,
    stop,
    draw,
    way: () => way,
    go: (v) => {
      ways = null;
      pick(v);
    },
    cards: () => cards,
    hotspot: () => hs,
    start: async (first) => {
      stop();
      await load();
      ways = null;
      pick(first ?? (hs?.state === 'active' || !lan() ? 'wifi' : 'lan'));
      timer = window.setInterval(() => void follow(), 2000);
    },
  };
}
