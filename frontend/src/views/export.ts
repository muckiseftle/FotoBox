import {
  api,
  linkHost,
  onBoothDevice,
  originAt,
  type Drive,
  type EventSummary,
  type ExportJob,
  type ExportLink,
  type HotspotSettings,
  type NetworkInfo,
} from '../api';
import { choice, confirmButton, field, section } from '../form';
import { every, onLeave } from '../lifecycle';
import { h, clear, cls, adminPage, busy, emptyState, icon, label, spinner, statusLine, toast } from '../ui';
import { eventSwatch, photoCount } from './events';

function size(bytes: number): string {
  if (bytes >= 1e9) return (bytes / 1e9).toFixed(1).replace('.', ',') + ' GB';
  if (bytes >= 1e6) return Math.round(bytes / 1e6) + ' MB';
  return Math.max(1, Math.round(bytes / 1e3)) + ' KB';
}

/** All photos of one event: over the network, onto a USB drive, as a file. */
export async function renderExport(app: HTMLElement, ulid: string): Promise<void> {
  clear(app);
  let ev: EventSummary | undefined;
  let link: ExportLink;
  try {
    [ev, link] = await Promise.all([
      api.events().then((l) => l.events.find((e) => e.ulid === ulid)),
      api.exportLink(ulid),
    ]);
    if (!ev) throw new Error('Dieses Event gibt es nicht mehr.');
  } catch (e) {
    app.append(
      adminPage(
        'events',
        'Fotos exportieren',
        '',
        emptyState('alert', 'Export nicht möglich', e instanceof Error ? e.message : '', h('a', { href: '#/events', class: cls.button }, 'Zu den Events')),
      ),
    );
    return;
  }

  const head = h(
    'div',
    { class: 'flex items-center gap-4' },
    eventSwatch(ev),
    h(
      'div',
      { class: 'min-w-0' },
      h('p', { class: 'font-display text-xl font-semibold break-words' }, ev.name),
      h('p', { class: 'text-slate-300 tabular-nums' }, photoCount(ev.photo_count)),
    ),
  );
  if (!ev.photo_count) {
    app.append(
      adminPage(
        'events',
        'Fotos exportieren',
        '',
        head,
        emptyState('images', 'Noch keine Fotos', 'Sobald das erste Foto gemacht ist, kannst du hier alles exportieren.', h('a', { href: '#/events', class: cls.button }, 'Zu den Events')),
      ),
    );
    return;
  }

  app.append(
    adminPage(
      'events',
      'Fotos exportieren',
      '',
      head,
      networkCard(ulid, link),
      usbCard(ulid),
      onBoothDevice()
        ? ''
        : section(
            'Auf dieses Gerät',
            'Lädt alle Fotos als eine ZIP-Datei herunter.',
            h('a', { href: api.eventZipUrl(ulid), class: cls.ghost, download: '' }, ...label('ZIP herunterladen', 'download')),
          ),
    ),
  );
}

// ---------------------------------------------------------------------------
// Network: a QR code that opens the whole library of the event
// ---------------------------------------------------------------------------

type Way = 'wifi' | 'lan';

function networkCard(ulid: string, link: ExportLink): HTMLElement {
  const stage = h('div', {});
  let hours = 24;
  let way: Way | null = null;
  let step: 1 | 2 = 1;
  let hs: HotspotSettings | null = null;
  let net: NetworkInfo | null = null;
  let cards = 0;
  /** Phones that were in the guest WiFi before the code was shown. */
  let known: number | null = null;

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

  const closed = () => {
    const open = h('button', { type: 'button', class: cls.button }, ...label('QR-Code erzeugen', 'share')) as HTMLButtonElement;
    open.addEventListener('click', () =>
      void busy(open, async () => {
        try {
          link = await api.openExportLink(ulid, hours);
          await load();
          way = null;
          draw();
        } catch (e) {
          toast(e instanceof Error ? e.message : 'Das hat nicht geklappt.', 'error');
        }
      }),
    );
    return h(
      'div',
      { class: 'space-y-4' },
      choice(
        'Wie lange soll der Link gelten?',
        '',
        '24',
        [
          { value: '1', label: '1 Stunde' },
          { value: '24', label: '1 Tag' },
          { value: '168', label: '1 Woche' },
          { value: '0', label: 'Bis ich ihn schließe' },
        ],
        (v) => {
          hours = Number(v);
        },
        'grid-cols-2 sm:grid-cols-4',
      ),
      open,
    );
  };

  const qr = (src: string, alt: string) =>
    h('img', { class: 'w-56 max-w-full rounded-2xl bg-white shrink-0', src, alt, width: 224, height: 224 });
  const panel = (img: HTMLElement | '', ...text: (Node | string)[]) =>
    h('div', { class: 'flex flex-wrap items-center gap-6 animate-fade-in' }, img, h('div', { class: 'min-w-0 flex-1 basis-60 space-y-3' }, ...text));
  const stepTitle = (text: string) => h('h3', { class: 'font-display text-xl font-semibold text-balance' }, text);

  const linkCode = (host: string, back: boolean) => {
    const url = originAt(host) + link.path!;
    return panel(
      qr(api.qrFor(url), 'QR-Code zu allen Fotos des Events'),
      back ? h('p', { class: 'text-sm text-slate-400' }, 'Schritt 2 von 2') : '',
      stepTitle('Scannen und alle Fotos holen'),
      h('p', { class: 'text-slate-300 text-pretty' }, 'Der Code öffnet alle Fotos des Events: ansehen, einzelne auswählen oder alles als ZIP laden.'),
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
      h('p', { class: 'text-slate-300 text-pretty' }, 'Mit der Handy-Kamera scannen und beitreten. Danach kommt hier von selbst der Code zu den Fotos.'),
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

  const draw = () => {
    if (!link.open || !link.path) {
      stage.replaceChildren(closed());
      return;
    }
    way ??= hs?.state === 'active' || !lan() ? 'wifi' : 'lan';
    const until = link.until
      ? `Gilt bis ${new Date(link.until * 1000).toLocaleString('de-DE', { weekday: 'long', day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })} Uhr.`
      : 'Gilt, bis du ihn schließt.';
    stage.replaceChildren(
      h(
        'div',
        { class: 'space-y-6' },
        choice<Way>(
          '',
          '',
          way,
          [
            { value: 'wifi', label: 'Gäste-WLAN', icon: 'wifi', hint: 'Direkt von der Fotobox, ohne Internet' },
            { value: 'lan', label: 'WLAN vor Ort', icon: 'globe', hint: 'Handy und Fotobox im selben Netz' },
          ],
          (v) => {
            way = v;
            step = 1;
            known = null;
            draw();
          },
          'sm:grid-cols-2',
        ),
        way === 'wifi' ? wifiPanel() : lanPanel(),
        h(
          'div',
          { class: 'flex flex-wrap items-center justify-between gap-3 border-t border-slate-700/70 pt-4' },
          h('p', { class: 'text-sm text-slate-300 text-pretty' }, until + ' Wer ihn hat, sieht alle Fotos dieses Events.'),
          confirmButton('Link schließen', 'Der QR-Code funktioniert danach nicht mehr.', 'lock', async () => {
            link = await api.closeExportLink(ulid).catch(() => link);
            draw();
          }),
        ),
      ),
    );
  };

  // Follow the guest WiFi: starting up, and phones that join while the first
  // code is on screen.
  every(2000, () => {
    if (!link.open || way !== 'wifi') return;
    void (async () => {
      if (!wifiUp()) {
        const before = hs?.state;
        hs = await api.getHotspotSettings().catch(() => hs);
        if (hs?.state !== before) draw();
        return;
      }
      if (step !== 1 || hs?.state !== 'active') return;
      const n = await api.hotspotArrivals().then((a) => a.arrivals.length).catch(() => null);
      if (n === null) return;
      if (known !== null && n > known) {
        step = 2;
        draw();
      }
      known = n;
    })();
  });

  if (link.open) void load().then(draw);
  else draw();
  return section('Übers Netzwerk', 'Aufs Handy oder den Laptop, ganz ohne Kabel.', stage);
}

// ---------------------------------------------------------------------------
// USB drive
// ---------------------------------------------------------------------------

function usbCard(ulid: string): HTMLElement {
  const sel = h('select', { class: cls.input }) as HTMLSelectElement;
  let drives: Drive[] = [];
  const refresh = h('button', { type: 'button', class: cls.ghost + ' px-3! shrink-0', 'aria-label': 'Datenträger neu suchen' }, icon('refresh', 20)) as HTMLButtonElement;
  const start = h('button', { type: 'button', class: cls.ghost }, ...label('Auf den Stick schreiben', 'drive')) as HTMLButtonElement;
  const eject = h('button', { type: 'button', class: cls.ghost }, ...label('Sicher entfernen', 'eject')) as HTMLButtonElement;
  const msg = statusLine();
  const bar = h('div', { class: 'h-full bg-brand rounded-full transition-[width] duration-300 ease-out', style: 'width:0%' });
  const text = h('p', { class: cls.muted + ' tabular-nums' });
  const progress = h('div', { class: 'space-y-2' }, h('div', { class: 'h-3 rounded-full bg-slate-700 overflow-hidden' }, bar), text);
  progress.hidden = true;

  const buttons = (running: boolean) => {
    start.disabled = running || drives.length === 0;
    eject.hidden = !drives.some((d) => d.managed);
    eject.disabled = running;
  };
  const find = async () => {
    drives = await api.drives().then((d) => d.drives).catch(() => []);
    sel.replaceChildren(
      ...(drives.length
        ? drives.map((d) => h('option', { value: d.device }, [d.name, d.size ? size(d.size) : '', d.fstype.toUpperCase()].filter(Boolean).join(', ')))
        : [h('option', { value: '' }, 'Kein USB-Stick gefunden – bitte einstecken')]),
    );
    sel.disabled = !drives.length;
    buttons(false);
  };
  const show = (job: ExportJob | null) => {
    if (!job) return;
    progress.hidden = false;
    bar.style.width = `${job.total ? Math.round((job.done / job.total) * 100) : 0}%`;
    text.textContent = `${job.event}: ${job.done} von ${job.total} Fotos, ${size(job.bytes)}`;
    buttons(job.running);
    if (job.running) msg.show(`Schreibt auf „${job.drive}“ …`);
    else if (job.error) msg.show(job.error, 'error');
    else msg.show(`Fertig, im Ordner „SnapStation“${job.skipped ? ` (${job.skipped} Fotos fehlten)` : ''}. Jetzt sicher entfernen.`, 'success');
  };
  let poll: number | undefined;
  const watch = () => {
    clearInterval(poll);
    poll = window.setInterval(async () => {
      try {
        const { job } = await api.exportStatus();
        show(job);
        if (!job?.running) clearInterval(poll);
      } catch {
        /* keep polling */
      }
    }, 700);
  };
  onLeave(() => clearInterval(poll));

  refresh.addEventListener('click', () => void busy(refresh, find));
  start.addEventListener('click', () =>
    void (async () => {
      start.disabled = true;
      try {
        await api.exportEvent(ulid, sel.value);
        watch();
      } catch (e) {
        msg.show(e instanceof Error ? e.message : 'Das hat nicht geklappt.', 'error');
        buttons(false);
      }
    })(),
  );
  eject.addEventListener('click', () =>
    void busy(eject, async () => {
      try {
        await api.ejectDrive(sel.value);
        progress.hidden = true;
        msg.show('Du kannst den Stick jetzt abziehen.', 'success');
        await find();
      } catch (e) {
        msg.show(e instanceof Error ? e.message : 'Das hat nicht geklappt.', 'error');
      }
    }),
  );

  void find();
  void api
    .exportStatus()
    .then(({ job }) => {
      if (job?.running) {
        show(job);
        watch();
      }
    })
    .catch(() => {});

  return section(
    'Auf einen USB-Stick',
    'Alle Fotos in einer ZIP-Datei, in voller Qualität.',
    h(
      'div',
      { class: 'space-y-4' },
      h('div', { class: 'flex items-end gap-2' }, h('div', { class: 'flex-1 min-w-0' }, field('Datenträger', sel)), refresh),
      h('div', { class: 'flex flex-wrap gap-2' }, start, eject),
      progress,
      msg,
    ),
  );
}
