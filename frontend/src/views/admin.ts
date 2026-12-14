import { api } from '../api';
import { h, clear, cls, adminPage, busy, statusLine, label, emptyState } from '../ui';

type Row = { label: string; value: HTMLElement };

function row(text: string, placeholder: string): Row {
  return { label: text, value: h('span', { class: 'font-medium tabular-nums truncate' }, placeholder) };
}

export async function renderAdmin(app: HTMLElement): Promise<void> {
  clear(app);

  // The cards render at once with placeholder values of realistic length, so
  // the skeleton maps the real layout and nothing shifts when data arrives.
  const camModel = row('Modell', 'Webcam Platzhalter');
  const camBackend = row('Backend', 'mock');
  const camState = row('Status', 'connected');
  const evName = row('Name', 'Event-Name Platzhalter');
  const evPhotos = row('Fotos', '000');
  const sysVersion = row('Version', '0.0.0');
  const sysPrinters = row('Drucker erkannt', '0');

  const grid = h(
    'div',
    { class: 'grid gap-4 sm:grid-cols-2 lg:grid-cols-3', 'data-crosshair': 'loading' },
    statCard('Kamera', [camModel, camBackend, camState]),
    statCard('Event', [evName, evPhotos]),
    statCard('System', [sysVersion, sysPrinters]),
  );
  const updateSlot = h('div');

  app.append(
    adminPage(
      'dashboard',
      h('h1', { class: 'text-xl font-bold mb-4' }, 'Übersicht'),
      grid,
      updateSlot,
      h(
        'p',
        { class: 'mt-6 ' + cls.muted },
        'Wähle links einen Bereich, um Kamera, Chroma-Key, Druck, Design oder Komfort einzustellen.',
      ),
    ),
  );

  // One crosshair skeleton on the block that matters (loaded on demand so the
  // guest kiosk never pays for it). Loads under 150ms never show it.
  const skel = await import('../lib/crosshair-skeleton.js')
    .then((m) => m.crosshair(grid, { cursors: 2, readout: false }))
    .catch(() => null);

  try {
    const status = await api.status();
    const cam = status.camera;
    const state = cam.state.state;
    const tone =
      state === 'error' ? 'bg-red-400' : state === 'disconnected' ? 'bg-amber-400' : 'bg-emerald-400';
    camModel.value.textContent = cam.info.model;
    camBackend.value.textContent = cam.info.backend;
    // Colour plus the state word: colour is never the only signal.
    camState.value.replaceChildren(
      h('span', { class: 'inline-flex items-center gap-2' }, h('span', { class: `w-2 h-2 rounded-full ${tone}` }), state),
    );
    evName.value.textContent = status.event_name || '—';
    evPhotos.value.textContent = String(status.photo_count);
    sysVersion.value.textContent = status.version;
    sysPrinters.value.textContent = String(status.printers.length);
    // The declared state wins over the JS API: flip it, then hand over (the
    // runtime keeps its own data-cs-hide until each block has revealed).
    grid.dataset.crosshair = 'done';
    await skel?.done();
    updateSlot.replaceChildren(buildUpdateCard(status.version));
  } catch (e) {
    grid.dataset.crosshair = 'done';
    skel?.cancel();
    grid.replaceChildren(
      emptyState(
        'alert',
        'Status konnte nicht geladen werden',
        e instanceof Error ? e.message : 'Die SnapStation antwortet nicht.',
        h('button', { class: cls.button, onclick: () => void renderAdmin(app) }, ...label('Erneut versuchen', 'refresh')),
      ),
    );
  }
}

/**
 * On the SnapStation OS the system installs the update and restarts the
 * service. Wait until the server answers with a different version
 * (max. ~5 minutes), tolerating the restart gap.
 */
async function waitForVersion(oldVersion: string): Promise<void> {
  const deadline = Date.now() + 5 * 60_000;
  while (Date.now() < deadline) {
    await new Promise((r) => setTimeout(r, 3000));
    try {
      const res = await fetch('/api/health', { cache: 'no-store' });
      if (res.ok) {
        const { version } = (await res.json()) as { version: string };
        if (version !== oldVersion) return;
      }
    } catch {
      /* server is restarting */
    }
  }
  throw new Error('Das Update dauert ungewöhnlich lange. Bitte später erneut prüfen.');
}

/** A "Software update" card: check GitHub for a newer release and apply it. */
function buildUpdateCard(currentVersion: string): HTMLElement {
  const msg = statusLine();
  const actions = h('div', { class: 'flex flex-wrap items-center gap-3 mt-3' });

  const checkBtn = h('button', { class: cls.ghost }, ...label('Nach Updates suchen', 'refresh')) as HTMLButtonElement;
  checkBtn.addEventListener('click', () =>
    busy(checkBtn, async () => {
      msg.show('Suche nach Updates …');
      actions.replaceChildren(checkBtn);
      try {
        const r = await api.updateCheck();
        if (!r.update_available) {
          msg.show(`Aktuell: v${r.current} — keine Updates verfügbar.`, 'success');
          return;
        }
        msg.show(`Update verfügbar: v${r.current} → v${r.latest}`, 'warning');
        if (r.can_self_update) {
          const applyBtn = h('button', { class: cls.button }, ...label('Jetzt aktualisieren', 'download')) as HTMLButtonElement;
          applyBtn.addEventListener('click', () =>
            busy(applyBtn, async () => {
              msg.show('Lade & installiere Update … (einen Moment)');
              try {
                const a = await api.updateApply();
                if (a.managed) {
                  msg.show(`Update auf v${r.latest} wird installiert – SnapStation startet gleich neu …`);
                  await waitForVersion(r.current);
                  msg.show('Update installiert. Seite wird neu geladen …', 'success');
                  setTimeout(() => location.reload(), 1200);
                } else {
                  msg.show(`Aktualisiert auf v${a.updated_to}. Bitte SnapStation neu starten.`, 'success');
                }
              } catch (e) {
                msg.show(e instanceof Error ? e.message : 'Update fehlgeschlagen', 'error');
              }
            }),
          );
          actions.replaceChildren(checkBtn, applyBtn);
        } else {
          actions.replaceChildren(
            checkBtn,
            h(
              'a',
              { class: cls.button, href: r.release_url, target: '_blank', rel: 'noopener' },
              ...label('Zum Download', 'download'),
            ),
          );
        }
      } catch (e) {
        msg.show(e instanceof Error ? e.message : 'Update-Prüfung fehlgeschlagen', 'error');
      }
    }),
  );
  actions.append(checkBtn);

  return h(
    'div',
    { class: cls.card + ' mt-6 animate-enter' },
    h('h2', { class: 'font-semibold mb-1' }, 'Software-Update'),
    h('p', { class: cls.muted + ' mb-2' }, `Installierte Version: v${currentVersion}`),
    msg,
    actions,
  );
}

function statCard(title: string, rows: Row[]): HTMLElement {
  return h(
    'div',
    { class: cls.card },
    h('h2', { class: 'text-xs font-semibold uppercase tracking-wider text-slate-400 mb-3' }, title),
    h(
      'div',
      { class: 'space-y-2' },
      ...rows.map((r) =>
        h(
          'div',
          { class: 'flex justify-between gap-4 text-sm' },
          h('span', { class: 'text-slate-400 shrink-0' }, r.label),
          r.value,
        ),
      ),
    ),
  );
}
