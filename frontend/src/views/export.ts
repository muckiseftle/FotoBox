import { api, onBoothDevice, type Drive, type EventSummary, type ExportJob, type ExportLink } from '../api';
import { choice, confirmButton, field, section } from '../form';
import { every, onLeave } from '../lifecycle';
import { phoneCode } from '../phone-code';
import { h, clear, cls, adminPage, busy, emptyState, icon, label, statusLine, toast } from '../ui';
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

function networkCard(ulid: string, link: ExportLink): HTMLElement {
  const stage = h('div', {});
  let hours = 24;

  const code = phoneCode({
    path: () => link.path,
    alt: 'QR-Code zu allen Fotos des Events',
    title: 'Scannen und alle Fotos holen',
    text: 'Der Code öffnet alle Fotos des Events: ansehen, einzelne auswählen oder alles als ZIP laden.',
    next: 'Danach kommt hier von selbst der Code zu den Fotos.',
  });

  const closed = () => {
    const open = h('button', { type: 'button', class: cls.button }, ...label('QR-Code erzeugen', 'share')) as HTMLButtonElement;
    open.addEventListener('click', () =>
      void busy(open, async () => {
        try {
          link = await api.openExportLink(ulid, hours);
          await code.start();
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

  const draw = () => {
    if (!link.open || !link.path) {
      code.stop();
      stage.replaceChildren(closed());
      return;
    }
    const until = link.until
      ? `Gilt bis ${new Date(link.until * 1000).toLocaleString('de-DE', { weekday: 'long', day: 'numeric', month: 'long', hour: '2-digit', minute: '2-digit' })} Uhr.`
      : 'Gilt, bis du ihn schließt.';
    stage.replaceChildren(
      h(
        'div',
        { class: 'space-y-6' },
        code.el,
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

  onLeave(code.stop);
  if (link.open) void code.start().then(draw);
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

  const buttons = (busyNow: boolean) => {
    start.disabled = busyNow || drives.length === 0;
    eject.hidden = !drives.some((d) => d.managed);
    eject.disabled = busyNow;
  };
  let running = false;
  const find = async () => {
    const now = await api.drives().then((d) => d.drives).catch(() => drives);
    const key = (l: Drive[]) => l.map((d) => d.device + d.name + d.size + d.fstype).join('|');
    if (sel.options.length && key(now) === key(drives)) {
      drives = now;
      return;
    }
    const before = sel.value;
    drives = now;
    sel.replaceChildren(
      ...(drives.length
        ? drives.map((d) => h('option', { value: d.device }, [d.name, d.size ? size(d.size) : '', d.fstype.toUpperCase()].filter(Boolean).join(', ')))
        : [h('option', { value: '' }, 'Kein USB-Laufwerk angesteckt')]),
    );
    if (drives.some((d) => d.device === before)) sel.value = before;
    sel.disabled = !drives.length;
    buttons(running);
  };
  // Plugging in or pulling out shows by itself.
  every(2000, () => {
    if (!running) void find();
  });
  const show = (job: ExportJob | null) => {
    if (!job) return;
    running = job.running;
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
