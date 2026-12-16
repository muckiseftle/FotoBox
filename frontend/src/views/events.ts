import { api, type Drive, type EventList, type EventSummary, type ExportJob } from '../api';
import { h, clear, cls, adminPage, statusLine, busy, label, icon, emptyState, skeleton } from '../ui';

/** "2026-12-16 18:04:00" (UTC, from SQLite) → local, readable. */
export function eventDate(utc: string): string {
  const d = new Date(utc.replace(' ', 'T') + 'Z');
  if (Number.isNaN(d.getTime())) return utc;
  return d.toLocaleString('de-DE', { dateStyle: 'medium', timeStyle: 'short' });
}

function size(bytes: number): string {
  if (bytes >= 1e9) return (bytes / 1e9).toFixed(1).replace('.', ',') + ' GB';
  if (bytes >= 1e6) return Math.round(bytes / 1e6) + ' MB';
  return Math.max(1, Math.round(bytes / 1e3)) + ' KB';
}

function photos(n: number): string {
  return n === 1 ? '1 Foto' : `${n} Fotos`;
}

export async function renderEvents(app: HTMLElement): Promise<void> {
  clear(app);
  const list = h('div', { class: 'space-y-3' }, skeleton('h-24'), skeleton('h-24'));
  const msg = statusLine();

  // ---- New event --------------------------------------------------------------
  const nameInput = h('input', {
    type: 'text',
    class: cls.input,
    maxlength: 80,
    placeholder: 'z. B. Hochzeit Anna & Tom',
    'aria-label': 'Name des neuen Events',
    required: true,
  }) as HTMLInputElement;
  const createBtn = h('button', { type: 'submit', class: cls.button + ' shrink-0' }, ...label('Anlegen & starten', 'plus')) as HTMLButtonElement;
  const createForm = h(
    'form',
    {
      class: 'flex flex-col sm:flex-row gap-2',
      onsubmit: (e: Event) => {
        e.preventDefault();
        void busy(createBtn, async () => {
          try {
            await api.createEvent(nameInput.value);
            nameInput.value = '';
            msg.show('Neues Event ist aktiv – neue Fotos landen dort.', 'success', 4000);
            await load();
          } catch (err) {
            msg.show(err instanceof Error ? err.message : 'Fehler', 'error');
          }
        });
      },
    },
    nameInput,
    createBtn,
  );

  // ---- Start prompt -----------------------------------------------------------
  const promptBox = h('input', { type: 'checkbox', class: 'w-5 h-5 accent-brand shrink-0' }) as HTMLInputElement;
  promptBox.addEventListener('change', async () => {
    try {
      await api.setEventPrompt(promptBox.checked);
      msg.show('Gespeichert', 'success', 2500);
    } catch (err) {
      promptBox.checked = !promptBox.checked;
      msg.show(err instanceof Error ? err.message : 'Fehler', 'error');
    }
  });

  // ---- USB export ---------------------------------------------------------------
  const exportEvent = h('select', { class: cls.input, 'aria-label': 'Event für den Export' }) as HTMLSelectElement;
  const driveSel = h('select', { class: cls.input, 'aria-label': 'Datenträger' }) as HTMLSelectElement;
  let drives: Drive[] = [];
  const refreshBtn = h(
    'button',
    { type: 'button', class: cls.ghost + ' shrink-0', 'aria-label': 'Datenträger neu suchen' },
    icon('refresh', 18),
  ) as HTMLButtonElement;
  const startBtn = h('button', { type: 'button', class: cls.button }, ...label('Exportieren', 'drive')) as HTMLButtonElement;
  const ejectBtn = h('button', { type: 'button', class: cls.ghost }, ...label('Sicher entfernen', 'eject')) as HTMLButtonElement;
  const exportMsg = statusLine();
  const bar = h('div', { class: 'h-full bg-brand rounded-full transition-[width] duration-300 ease-out', style: 'width:0%' });
  const progress = h(
    'div',
    { class: 'hidden space-y-1' },
    h('div', { class: 'h-2 rounded-full bg-slate-800 overflow-hidden', role: 'presentation' }, bar),
    h('p', { class: cls.muted + ' tabular-nums' }),
  );
  const progressText = progress.lastElementChild as HTMLElement;

  const fillDrives = async () => {
    driveSel.replaceChildren(h('option', { value: '' }, 'Suche Datenträger …'));
    try {
      drives = (await api.drives()).drives;
    } catch {
      drives = [];
    }
    driveSel.replaceChildren(
      ...(drives.length
        ? drives.map((d) =>
            h(
              'option',
              { value: d.device },
              [d.name, d.size ? size(d.size) : '', d.fstype ? d.fstype.toUpperCase() : ''].filter(Boolean).join(' · '),
            ),
          )
        : [h('option', { value: '' }, 'Kein USB-Datenträger gefunden – bitte einstecken')]),
    );
    startBtn.disabled = drives.length === 0;
    ejectBtn.disabled = !drives.some((d) => d.managed);
  };
  refreshBtn.addEventListener('click', () => void busy(refreshBtn, fillDrives));

  let poll: number | undefined;
  const showJob = (job: ExportJob | null) => {
    if (!job) return;
    progress.classList.remove('hidden');
    const pct = job.total ? Math.round((job.done / job.total) * 100) : 0;
    bar.style.width = pct + '%';
    progressText.textContent = `${job.event}: ${job.done} von ${job.total} Fotos · ${size(job.bytes)}`;
    if (job.running) {
      exportMsg.show(`Export auf „${job.drive}" läuft …`, 'info');
      startBtn.disabled = true;
      ejectBtn.disabled = true;
    } else if (job.error) {
      exportMsg.show(job.error, 'error');
      startBtn.disabled = drives.length === 0;
      ejectBtn.disabled = !drives.some((d) => d.managed);
    } else {
      const skipped = job.skipped ? ` (${job.skipped} Fotos fehlten)` : '';
      exportMsg.show(`Fertig: ${job.files.join(', ')} im Ordner „SnapStation"${skipped}. Jetzt sicher entfernen.`, 'success');
      startBtn.disabled = drives.length === 0;
      ejectBtn.disabled = !drives.some((d) => d.managed);
    }
  };
  const watch = () => {
    clearInterval(poll);
    poll = window.setInterval(async () => {
      if (!document.body.contains(startBtn)) return clearInterval(poll);
      try {
        const { job } = await api.exportStatus();
        showJob(job);
        if (!job?.running) clearInterval(poll);
      } catch {
        /* keep polling */
      }
    }, 700);
  };

  startBtn.addEventListener('click', () =>
    void busy(startBtn, async () => {
      exportMsg.show('');
      try {
        await api.exportEvent(exportEvent.value, driveSel.value);
        watch();
      } catch (err) {
        exportMsg.show(err instanceof Error ? err.message : 'Fehler', 'error');
      }
    }),
  );
  ejectBtn.addEventListener('click', () =>
    void busy(ejectBtn, async () => {
      try {
        await api.ejectDrive(driveSel.value);
        exportMsg.show('Der Datenträger kann jetzt abgezogen werden.', 'success');
        progress.classList.add('hidden');
        await fillDrives();
      } catch (err) {
        exportMsg.show(err instanceof Error ? err.message : 'Fehler', 'error');
      }
    }),
  );

  const exportCard = h(
    'section',
    { class: cls.card + ' space-y-3', id: 'usb-export', 'aria-labelledby': 'usb-export-title' },
    h('h2', { class: 'font-semibold', id: 'usb-export-title' }, 'Auf USB-Stick / Festplatte exportieren'),
    h(
      'p',
      { class: cls.muted + ' text-pretty' },
      'Schreibt alle Fotos des Events als eine ZIP-Datei in den Ordner „SnapStation" auf dem Datenträger. ' +
        'Die Fotos werden ohne erneute Kompression gespeichert – so schnell, wie der Stick schreiben kann.',
    ),
    h('label', { class: 'block' }, h('span', { class: 'block text-sm text-slate-300 mb-1' }, 'Event'), exportEvent),
    h(
      'div',
      {},
      h('span', { class: 'block text-sm text-slate-300 mb-1' }, 'Datenträger'),
      h('div', { class: 'flex gap-2' }, driveSel, refreshBtn),
    ),
    h('div', { class: 'flex flex-wrap items-center gap-2' }, startBtn, ejectBtn),
    progress,
    exportMsg,
  );

  // ---- Event list -------------------------------------------------------------
  const eventCard = (ev: EventSummary, active: boolean): HTMLElement => {
    const title = h('h3', { class: 'font-semibold text-lg text-balance break-words' }, ev.name);
    const meta = h(
      'p',
      { class: cls.muted + ' tabular-nums' },
      `${photos(ev.photo_count)} · angelegt ${eventDate(ev.created_at)}` +
        (ev.last_photo_at ? ` · letztes Foto ${eventDate(ev.last_photo_at)}` : ''),
    );
    const head = h(
      'div',
      { class: 'flex items-start gap-3' },
      h('div', { class: 'grid place-items-center w-10 h-10 rounded-xl bg-slate-800 text-slate-300 shrink-0' }, icon('calendar', 20)),
      h('div', { class: 'min-w-0 flex-1' }, title, meta),
      active
        ? h(
            'span',
            { class: 'inline-flex items-center gap-1 rounded-full bg-brand text-on-brand text-xs font-semibold px-2.5 py-1 shrink-0' },
            icon('check', 14),
            'Aktiv',
          )
        : '',
    );
    const actions = h('div', { class: 'flex flex-wrap gap-2' });
    const card = h('article', { class: cls.card + ' space-y-3' + (active ? ' border-brand/60' : '') }, head, actions);

    const showActions = () => {
      actions.replaceChildren(
        active
          ? ''
          : (() => {
              const b = h('button', { type: 'button', class: cls.ghost }, ...label('Aktivieren', 'check')) as HTMLButtonElement;
              b.addEventListener('click', () =>
                void busy(b, async () => {
                  try {
                    await api.activateEvent(ev.ulid);
                    msg.show(`„${ev.name}" ist jetzt aktiv.`, 'success', 4000);
                    await load();
                  } catch (err) {
                    msg.show(err instanceof Error ? err.message : 'Fehler', 'error');
                  }
                }),
              );
              return b;
            })(),
        h('button', { type: 'button', class: cls.ghost, onclick: rename }, ...label('Umbenennen', 'pencil')),
        ev.photo_count
          ? h('a', { href: api.eventZipUrl(ev.ulid), class: cls.ghost, download: '' }, ...label('ZIP laden', 'download'))
          : '',
        ev.photo_count
          ? h(
              'button',
              {
                type: 'button',
                class: cls.ghost,
                onclick: () => {
                  exportEvent.value = ev.ulid;
                  exportCard.scrollIntoView({ block: 'start' });
                  driveSel.focus();
                },
              },
              ...label('Auf USB', 'drive'),
            )
          : '',
        active ? '' : h('button', { type: 'button', class: cls.danger, onclick: askDelete }, ...label('Löschen', 'trash')),
      );
    };

    function rename() {
      const input = h('input', { type: 'text', class: cls.input, value: ev.name, maxlength: 80, 'aria-label': 'Neuer Name' }) as HTMLInputElement;
      const save = h('button', { type: 'submit', class: cls.button }, 'Speichern') as HTMLButtonElement;
      const form = h(
        'form',
        {
          class: 'flex flex-col sm:flex-row gap-2 w-full',
          onsubmit: (e: Event) => {
            e.preventDefault();
            void busy(save, async () => {
              try {
                await api.renameEvent(ev.ulid, input.value);
                await load();
              } catch (err) {
                msg.show(err instanceof Error ? err.message : 'Fehler', 'error');
              }
            });
          },
        },
        input,
        save,
        h('button', { type: 'button', class: cls.ghost, onclick: showActions }, 'Abbrechen'),
      );
      actions.replaceChildren(form);
      input.select();
    }

    function askDelete() {
      const yes = h('button', { type: 'button', class: cls.danger }, ...label('Endgültig löschen', 'trash')) as HTMLButtonElement;
      yes.addEventListener('click', () =>
        void busy(yes, async () => {
          try {
            const r = await api.deleteEvent(ev.ulid);
            msg.show(`„${ev.name}" mit ${photos(r.photos)} gelöscht.`, 'success', 4000);
            await load();
          } catch (err) {
            msg.show(err instanceof Error ? err.message : 'Fehler', 'error');
          }
        }),
      );
      actions.replaceChildren(
        h(
          'p',
          { class: 'w-full text-sm text-amber-300 flex items-center gap-1.5', role: 'alert' },
          icon('alert', 16),
          ev.photo_count
            ? `${photos(ev.photo_count)} werden unwiderruflich gelöscht. Vorher exportieren?`
            : 'Das leere Event wird gelöscht.',
        ),
        yes,
        h('button', { type: 'button', class: cls.ghost, onclick: showActions }, 'Abbrechen'),
      );
      yes.focus();
    }

    showActions();
    return card;
  };

  async function load(): Promise<void> {
    let data: EventList;
    try {
      data = await api.events();
    } catch (err) {
      list.replaceChildren(emptyState('alert', 'Events konnten nicht geladen werden', err instanceof Error ? err.message : String(err)));
      return;
    }
    promptBox.checked = data.prompt;
    const prev = exportEvent.value;
    exportEvent.replaceChildren(
      ...data.events.map((ev) => h('option', { value: ev.ulid }, `${ev.name} (${photos(ev.photo_count)})`)),
    );
    exportEvent.value = data.events.some((e) => e.ulid === prev) ? prev : data.active;
    const sorted = [...data.events].sort((a, b) => Number(b.ulid === data.active) - Number(a.ulid === data.active));
    list.replaceChildren(...sorted.map((ev) => eventCard(ev, ev.ulid === data.active)));
  }

  app.append(
    adminPage(
      'events',
      h('h1', { class: 'text-xl font-bold mb-1' }, 'Events & Export'),
      h(
        'p',
        { class: cls.muted + ' mb-4 text-pretty' },
        'Jedes Event hat seine eigenen Fotos. Die Kiosk-Ansicht, Galerie und das Gäste-WLAN zeigen nur das aktive Event.',
      ),
      h(
        'section',
        { class: cls.card + ' space-y-3 mb-4' },
        h('h2', { class: 'font-semibold' }, 'Neues Event'),
        createForm,
        h(
          'label',
          { class: 'flex items-start gap-3 pt-1' },
          promptBox,
          h(
            'span',
            {},
            h('span', { class: 'block text-sm font-medium' }, 'Beim Start der SnapStation nach dem Event fragen'),
            h('span', { class: cls.muted }, 'Nach jedem Neustart muss der Admin das Event bestätigen, wechseln oder neu anlegen.'),
          ),
        ),
        msg,
      ),
      h('div', { class: 'mb-6' }, list),
      exportCard,
    ),
  );

  await Promise.all([load(), fillDrives()]);
  try {
    const { job } = await api.exportStatus();
    showJob(job);
    if (job?.running) watch();
  } catch {
    /* ignore */
  }
}
