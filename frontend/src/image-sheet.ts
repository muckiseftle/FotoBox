// Picking a picture for the design. A laptop or phone that has the admin page
// open simply uses its own file dialog. The booth itself has no files, so there
// a window offers the ways a picture can get in: a USB drive (shown the moment
// it is plugged in), AirDrop, or a phone over the network.

import { api, onBoothDevice, type AirdropStatus, type HotspotSettings, type ImageTarget, type MediaDrive, type MediaEntry } from './api';
import { onLeave } from './lifecycle';
import { phoneCode, type ExtraWay, type PhoneCode } from './phone-code';
import { openSheet, steps } from './sheet';
import { h, cls, busy, emptyState, fadeImg, icon, label, skeleton, spinner, statusLine, toast } from './ui';

type Way = 'usb' | 'airdrop' | 'computer';

interface PickerOptions {
  target: ImageTarget;
  title: string;
  /** Send a file of this device. */
  upload: (file: File) => Promise<void>;
  /** The picture got in another way: show it. */
  arrived: () => Promise<unknown>;
}

const problem = (e: unknown) => toast(e instanceof Error ? e.message : 'Das hat nicht geklappt.', 'error');

export function imagePicker(opts: PickerOptions): { input: HTMLInputElement; open: () => void } {
  const input = h('input', { type: 'file', accept: 'image/png,image/jpeg,image/webp', class: 'hidden' }) as HTMLInputElement;
  let close: (() => void) | null = null;
  input.addEventListener('change', () => {
    const file = input.files?.[0];
    input.value = '';
    if (!file) return;
    void opts.upload(file).then(() => close?.(), problem);
  });
  onLeave(() => close?.());
  return {
    input,
    open: () => {
      if (!onBoothDevice()) input.click();
      else if (!close) close = openPicker(opts, () => input.click(), () => (close = null));
    },
  };
}

function openPicker(opts: PickerOptions, fromComputer: () => void, onClose: () => void): () => void {
  let open = true;
  let code: PhoneCode<Way> | null = null;
  const stage = h('div', { class: 'space-y-5' }, skeleton('h-24'), skeleton('h-40'));

  const usb = usbPanel(opts, () => sheet.close());
  const airdrop = airdropPanel(opts, () => sheet.close());
  const link = phoneLink(opts, () => code?.draw());

  const sheet = openSheet(
    document.querySelector<HTMLElement>('.house') ?? document.body,
    {
      title: opts.title,
      icon: 'images',
      idle: 0,
      wide: true,
      onClose: () => {
        open = false;
        clearInterval(timer);
        code?.stop();
        airdrop.stop();
        link.stop();
        onClose();
      },
    },
    stage,
  );

  let looking = false;
  const tick = async () => {
    if (looking || !open) return;
    looking = true;
    const way = code?.way();
    const [fresh] = await Promise.all([
      usb.look(),
      way === 'airdrop' ? airdrop.look() : null,
      way === 'wifi' || way === 'lan' ? link.look() : null,
    ]);
    looking = false;
    // Plugged in just now: that is what the person wants to use.
    if (open && fresh && way && way !== 'usb' && !airdrop.busy()) code?.go('usb');
  };
  const timer = window.setInterval(() => void tick(), 1000);

  void (async () => {
    const [hs, air] = await Promise.all([
      api.getHotspotSettings().catch((): HotspotSettings | null => null),
      api.getAirdrop().catch((): AirdropStatus | null => null),
      usb.look(),
      link.open(),
    ]);
    if (!open) return;
    const extra: ExtraWay<Way>[] = [
      { value: 'usb', label: 'USB-Laufwerk', icon: 'drive', hint: 'Stick oder Festplatte an der Fotobox', panel: () => usb.el },
    ];
    if (air?.available)
      extra.push({ value: 'airdrop', label: 'AirDrop', icon: 'airdrop', hint: 'Direkt vom iPhone, ohne WLAN', panel: () => airdrop.el });
    // SnapStation-OS has no files of its own; a normal computer does.
    if (!hs?.managed)
      extra.push({
        value: 'computer',
        label: 'Dieser Computer',
        icon: 'laptop',
        hint: 'Aus einem Ordner auswählen',
        panel: () => h('button', { type: 'button', class: cls.button, onclick: fromComputer }, ...label('Bild auswählen', 'images')),
      });
    code = phoneCode<Way>({
      path: link.path,
      alt: 'QR-Code zum Senden eines Bildes',
      title: 'Scannen und Bild auswählen',
      text: 'Auf dem Handy öffnet sich eine Seite. Dort das Bild aussuchen, es landet sofort hier.',
      next: 'Danach kommt hier von selbst der Code zum Senden.',
      extra,
      onWay: (way) => {
        link.el.hidden = way !== 'wifi' && way !== 'lan';
        if (way !== 'airdrop') airdrop.stop();
        void tick();
      },
    });
    const first = usb.found() || !hs?.managed ? (usb.found() ? 'usb' : 'computer') : air?.available && air.enabled ? 'airdrop' : hs?.state === 'active' ? 'wifi' : 'usb';
    await code.start(first);
    if (!open) return code.stop();
    airdrop.knows(hs, code.cards());
    stage.replaceChildren(code.el, link.el);
  })();

  return () => sheet.close();
}

// ---- A phone over the network --------------------------------------------------

function phoneLink(opts: PickerOptions, redraw: () => void) {
  const el = h('div', {});
  el.hidden = true;
  const status = statusLine('p');
  el.append(status);
  let token = '';
  let path = '';
  let seen = '';
  let received = 0;
  let stopped = false;

  const open = async () => {
    const l = await api.openIntake(opts.target).catch(() => null);
    if (!l) return;
    if (stopped) return void api.closeIntake(l.token).catch(() => {});
    ({ token, path } = l);
    received = 0;
    seen = '';
  };
  const look = async () => {
    if (!token) {
      await open();
      if (token) redraw();
      return;
    }
    const s = await api.intake(token).catch((e: unknown) => (e as { status?: number }).status ?? 0);
    if (stopped) return;
    if (typeof s === 'number') {
      if (s === 410) token = ''; // the box restarted: a new code next time
      return;
    }
    if (s.received > received) {
      received = s.received;
      await opts.arrived().catch(problem);
    }
    const text = received
      ? 'Das Bild ist da. Vom Handy kannst du noch ein anderes schicken.'
      : s.opened
        ? 'Das Handy ist verbunden. Wähl dort ein Bild aus.'
        : '';
    if (text !== seen) status.show(text, received ? 'success' : 'info');
    seen = text;
  };
  return {
    el,
    open,
    look,
    path: () => path,
    stop: () => {
      stopped = true;
      if (token) void api.closeIntake(token).catch(() => {});
    },
  };
}

// ---- AirDrop ---------------------------------------------------------------------

function airdropPanel(opts: PickerOptions, done: () => void) {
  const el = h('div', { class: 'space-y-5' });
  let hs: HotspotSettings | null = null;
  let cards = 0;
  let shown = '';
  let on = false;
  let state = '';

  const switchOn = () => {
    const b = h('button', { type: 'button', class: cls.button }, ...label('AirDrop einschalten', 'airdrop')) as HTMLButtonElement;
    b.addEventListener('click', () =>
      void busy(b, async () => {
        try {
          const now = await api.getHotspotSettings().catch(() => hs);
          await api.setHotspot({
            // One card can only do one of the two.
            enabled: cards >= 2 && !!now?.enabled,
            ssid: now?.ssid || 'Fotobox',
            password: now?.password ?? '',
            airdrop: true,
          });
          await look();
        } catch (e) {
          problem(e);
        }
      }),
    );
    return b;
  };

  const received = (from: string) => {
    const use = h('button', { type: 'button', class: cls.button }, ...label('Verwenden', 'check')) as HTMLButtonElement;
    use.addEventListener('click', () =>
      void busy(use, async () => {
        try {
          await api.airdropTake(opts.target);
          on = false;
          await opts.arrived();
          done();
        } catch (e) {
          problem(e);
        }
      }),
    );
    const other = h('button', { type: 'button', class: cls.ghost }, 'Anderes Bild senden') as HTMLButtonElement;
    other.addEventListener('click', () => void busy(other, () => api.airdropReceive(false).catch(() => undefined).then(look)));
    return h(
      'div',
      { class: 'space-y-4 animate-fade-in' },
      h('p', { class: 'font-medium' }, from ? `Bild von „${from}“` : 'Bild angekommen'),
      h('img', { class: 'max-h-72 max-w-full rounded-2xl bg-slate-700 object-contain', src: api.airdropImageUrl(), alt: 'Das angekommene Bild' }),
      h('div', { class: 'flex flex-wrap gap-3' }, use, other),
    );
  };

  const line = statusLine('p');
  const bar = h('div', { class: 'h-full w-0 bg-brand transition-[width] duration-200 ease-out' });
  const track = h('div', { class: 'h-2.5 rounded-full bg-slate-700 overflow-hidden', role: 'progressbar', 'aria-label': 'Übertragung', 'aria-valuemin': 0, 'aria-valuemax': 100 }, bar);

  const show = (key: string, content: () => (Node | string)[]) => {
    if (shown === key) return;
    shown = key;
    el.replaceChildren(...content());
  };
  const say = (text: string, tone: 'info' | 'warning' = 'info') => {
    if (line.textContent !== text) line.show(text, tone);
  };

  const look = async () => {
    const a = await api.getAirdrop().catch(() => null);
    if (!a) return;
    if (!a.enabled) {
      state = '';
      show('off', () => [
        h(
          'p',
          { class: 'text-slate-300 text-pretty' },
          'AirDrop ist aus.' + (cards < 2 ? ' Solange es läuft, sind Gäste-WLAN und Internet per WLAN unterbrochen.' : ''),
        ),
        switchOn(),
      ]);
      return;
    }
    // Renews the window on the box; it closes by itself if this page vanishes.
    on = true;
    await api.airdropReceive(true).catch(() => {});
    const r = a.receive;
    state = r?.state ?? '';
    if (r?.state === 'received') {
      show('received', () => [received(r.from)]);
      return;
    }
    if (a.state !== 'ready') {
      show('start' + a.state, () => [h('div', { class: 'flex items-center gap-3 min-h-11' }, a.state === 'starting' ? spinner(20) : '', line)]);
      say(a.message || 'AirDrop startet …', a.state === 'starting' ? 'info' : 'warning');
      return;
    }
    show('wait' + a.name, () => [
      steps('Am iPhone das Bild öffnen und auf „Teilen“ tippen.', '„AirDrop“ wählen.', `„${a.name}“ antippen.`),
      track,
      h('div', { class: 'flex items-center gap-3 min-h-11' }, line),
      h('p', { class: cls.muted + ' text-pretty' }, 'Die Fotobox nimmt nur an, solange dieses Fenster offen ist.'),
    ]);
    track.hidden = r?.state !== 'incoming';
    if (r?.state === 'incoming') {
      const p = r.total > 0 ? Math.min(100, Math.round((r.done / r.total) * 100)) : 0;
      bar.style.width = `${p}%`;
      track.setAttribute('aria-valuenow', String(p));
      say(`${r.from || 'Das Handy'} sendet …`);
    } else if (r?.problem) say(r.problem, 'warning');
    else say(r?.listening ? 'Bereit. Warte auf ein Bild …' : 'Gleich bereit …');
  };

  return {
    el,
    look,
    busy: () => state === 'incoming' || state === 'received',
    knows: (h2: HotspotSettings | null, n: number) => {
      hs = h2;
      cards = n;
      shown = '';
    },
    stop: () => {
      if (on) void api.airdropReceive(false).catch(() => {});
      on = false;
      state = '';
      shown = '';
    },
  };
}

// ---- USB sticks and hard drives ---------------------------------------------------

const PAGE = 60;

function size(bytes: number): string {
  if (bytes >= 1e12) return `${(bytes / 1e12).toLocaleString('de-DE', { maximumFractionDigits: 1 })} TB`;
  return bytes >= 1e9 ? `${Math.round(bytes / 1e9)} GB` : `${Math.max(1, Math.round(bytes / 1e6))} MB`;
}

function usbPanel(opts: PickerOptions, done: () => void) {
  const el = h('div', { class: 'space-y-4' });
  const tabs = h('div', { class: 'flex flex-wrap gap-2', role: 'group', 'aria-label': 'Laufwerke' });
  const crumbs = h('nav', { class: 'flex flex-wrap items-center gap-1', 'aria-label': 'Ordner' });
  const list = h('div', { class: 'grid grid-cols-2 sm:grid-cols-4 gap-3' });
  let drives: MediaDrive[] | null = null;
  let current = '';
  let path: string[] = [];
  let shown = '';
  let taking = false;
  let turn = 0;

  const take = async (tile: HTMLButtonElement, file: string) => {
    if (taking) return;
    taking = true;
    const veil = h('span', { class: 'absolute inset-0 grid place-items-center rounded-xl bg-slate-950/70 text-white' }, spinner(28));
    tile.append(veil);
    tile.setAttribute('aria-busy', 'true');
    try {
      await api.mediaTake(current, file, opts.target);
      await opts.arrived();
      done();
    } catch (e) {
      problem(e);
    } finally {
      taking = false;
      veil.remove();
      tile.removeAttribute('aria-busy');
    }
  };

  const tileCls =
    'relative block w-full rounded-xl text-left focus-visible:outline-3 focus-visible:outline-brand focus-visible:outline-offset-2 ' +
    'transition-[scale] duration-150 active:scale-[0.97]';
  const tile = (e: MediaEntry): HTMLElement => {
    const full = [...path, e.name].join('/');
    const name = h('span', { class: 'block truncate px-1 pt-1.5 text-sm text-slate-300', title: e.name }, e.name);
    if (e.folder)
      return h(
        'button',
        { type: 'button', class: tileCls, onclick: () => go([...path, e.name]) },
        h('span', { class: 'grid place-items-center aspect-[4/3] rounded-xl bg-slate-800 text-slate-300 hover:bg-slate-700' }, icon('folder', 40)),
        name,
      );
    const img = fadeImg({ class: 'size-full object-contain', loading: 'lazy', alt: '', src: api.mediaThumb(current, full, e.changed) });
    // Damaged, or something else under this name.
    img.addEventListener('error', () => img.replaceWith(h('span', { class: 'grid place-items-center size-full text-slate-400' }, icon('alert', 28))), { once: true });
    const b: HTMLButtonElement = h(
      'button',
      { type: 'button', class: tileCls, onclick: () => void take(b, full) },
      h(
        'span',
        { class: 'skeleton block aspect-[4/3] rounded-xl overflow-hidden bg-slate-800' },
        img,
      ),
      name,
    ) as HTMLButtonElement;
    return b;
  };

  const go = (to: string[]) => {
    path = to;
    void folder();
  };
  const folder = async () => {
    const mine = ++turn;
    const drive = drives?.find((d) => d.device === current);
    const crumb = (text: string, depth: number) =>
      depth === path.length
        ? h('span', { class: 'px-2 min-h-11 inline-flex items-center font-medium text-slate-100', 'aria-current': 'page' }, text)
        : h(
            'button',
            { type: 'button', class: 'px-2 min-h-11 inline-flex items-center rounded-lg text-slate-300 underline underline-offset-4 hover:text-slate-100', onclick: () => go(path.slice(0, depth)) },
            text,
          );
    crumbs.replaceChildren(
      crumb(drive?.name ?? 'Laufwerk', 0),
      ...path.flatMap((p, i) => [icon('chevron', 16, 'text-slate-500'), crumb(p, i + 1)]),
    );
    list.replaceChildren(...Array.from({ length: 8 }, () => skeleton('aspect-[4/3] rounded-xl')));
    const data = await api.mediaFolder(current, path.join('/')).catch((e: unknown) => (e instanceof Error ? e.message : 'Dieser Ordner lässt sich nicht öffnen.'));
    if (mine !== turn) return;
    if (typeof data === 'string') {
      list.replaceChildren(emptyState('alert', 'Nicht lesbar', data));
      return;
    }
    list.replaceChildren();
    if (!data.entries.length) {
      list.append(emptyState('images', 'Keine Bilder', 'Hier liegen keine Bilder im Format JPEG, PNG oder WebP.'));
      return;
    }
    const more = (from: number) => {
      list.append(...data.entries.slice(from, from + PAGE).map(tile));
      const rest = data.entries.length - from - PAGE;
      if (rest <= 0) {
        if (data.more) list.append(h('p', { class: 'col-span-full ' + cls.muted }, 'Der Ordner ist sehr voll. Es sind nicht alle Bilder zu sehen.'));
        return;
      }
      const b = h('button', { type: 'button', class: cls.ghost + ' col-span-full' }, `Weitere ${Math.min(PAGE, rest)} von ${rest} zeigen`);
      b.addEventListener('click', () => {
        b.remove();
        more(from + PAGE);
      });
      list.append(b);
    };
    more(0);
  };

  const drawTabs = () => {
    const all = drives ?? [];
    tabs.hidden = all.length < 2;
    tabs.style.display = tabs.hidden ? 'none' : '';
    tabs.replaceChildren(
      ...all.map((d) =>
        h(
          'button',
          {
            type: 'button',
            'aria-pressed': String(d.device === current),
            class:
              'inline-flex items-center gap-2 max-w-full min-h-11 rounded-xl border-2 border-slate-700 px-3 text-[0.9375rem] font-medium ' +
              'hover:border-slate-500 aria-pressed:border-brand',
            onclick: () => {
              if (d.device === current) return;
              current = d.device;
              path = [];
              choose();
            },
          },
          icon('drive', 18),
          h('span', { class: 'truncate' }, d.name),
          d.size ? h('span', { class: 'text-slate-400 shrink-0' }, size(d.size)) : '',
        ),
      ),
    );
  };

  const draw = () => {
    const all = drives ?? [];
    const now = all.find((d) => d.device === current);
    if (!now || now.state === 'error') {
      const next = (all.find((d) => d.state === 'ready') ?? all.find((d) => d.state === 'opening') ?? now ?? all[0])?.device ?? '';
      if (next !== current) path = [];
      current = next;
    }
    choose();
  };

  /** Show the drive in `current`, even one that cannot be opened. */
  const choose = () => {
    drawTabs();
    const drive = drives?.find((d) => d.device === current);
    turn++; // whatever is still loading belongs to the old view
    if (!drive)
      el.replaceChildren(emptyState('drive', 'Jetzt anstecken', 'USB-Stick oder Festplatte in die Fotobox stecken. Die Bilder erscheinen hier von selbst.'));
    else if (drive.state === 'ready') {
      el.replaceChildren(tabs, crumbs, list);
      void folder();
    } else if (drive.state === 'error') el.replaceChildren(tabs, emptyState('alert', drive.name, drive.message));
    else el.replaceChildren(tabs, h('p', { class: 'flex items-center gap-3 min-h-24', role: 'status' }, spinner(20), `„${drive.name}“ wird geöffnet …`));
  };

  return {
    el,
    found: () => !!drives?.length,
    /** Look for drives; true if one was plugged in since the last look. */
    look: async (): Promise<boolean> => {
      const now = await api.mediaDrives().then((r) => r.drives).catch(() => null);
      if (!now) {
        drives ??= [];
        if (!shown) draw();
        return false;
      }
      const fresh = drives !== null && now.some((d) => !drives!.some((o) => o.device === d.device));
      const key = JSON.stringify(now);
      const before = drives ?? [];
      drives = now;
      if (key !== shown && !taking) {
        const as = (l: MediaDrive[]) => JSON.stringify(l.find((d) => d.device === current && d.state === 'ready'));
        const same = as(now) !== undefined && as(now) === as(before);
        shown = key;
        // Another drive coming or going leaves the open folder alone.
        if (same) drawTabs();
        else draw();
      }
      return fresh;
    },
  };
}
