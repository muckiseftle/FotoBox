import { api, type SystemInfo } from '../api';
import { confirmButton, section } from '../form';
import { h, clear, cls, adminPage, busy, label, statusLine } from '../ui';

const gb = (n: number) => (n / 1e9).toFixed(n < 1e10 ? 1 : 0).replace('.', ',') + ' GB';

export async function renderSystem(app: HTMLElement): Promise<void> {
  clear(app);
  let s: SystemInfo;
  try {
    s = await api.system();
  } catch (e) {
    app.append(adminPage('system', 'System', '', h('p', { class: 'text-red-400' }, String(e))));
    return;
  }
  app.append(
    adminPage(
      'system',
      'System',
      '',
      section('Software', `Installiert ist Version ${s.version}.`, updateBox()),
      s.disk_total && s.disk_free !== null ? section('Speicherplatz', '', diskBox(s)) : '',
      s.can_power ? section('Fotobox', '', powerBox()) : '',
    ),
  );
}

function diskBox(s: SystemInfo): HTMLElement {
  const used = 1 - s.disk_free! / s.disk_total!;
  const line = statusLine('p');
  // A photo with its thumbnail takes about 3 MB.
  const left = Math.floor(s.disk_free! / 3e6 / 100) * 100;
  line.show(
    s.disk_low
      ? `Nur noch ${gb(s.disk_free!)} frei. Bitte alte Events exportieren und löschen.`
      : `${gb(s.disk_free!)} von ${gb(s.disk_total!)} frei – reicht für rund ${left.toLocaleString('de-DE')} Fotos.`,
    s.disk_low ? 'warning' : 'success',
  );
  return h(
    'div',
    { class: 'space-y-3' },
    h(
      'div',
      { class: 'h-3 rounded-full bg-slate-700 overflow-hidden', 'aria-hidden': 'true' },
      h('div', { class: 'h-full rounded-full ' + (s.disk_low ? 'bg-amber-400' : 'bg-emerald-400'), style: `width:${Math.max(2, Math.round(used * 100))}%` }),
    ),
    line,
    h('a', { href: '#/events', class: 'inline-block text-sm text-slate-300 underline underline-offset-4 py-2' }, 'Zu den Events'),
  );
}

function powerBox(): HTMLElement {
  const msg = statusLine('p');
  const act = (action: 'reboot' | 'poweroff', text: string) => async () => {
    try {
      await api.power(action);
      msg.show(text, 'success');
    } catch (e) {
      msg.show(e instanceof Error ? e.message : 'Das hat nicht geklappt.', 'error');
    }
  };
  return h(
    'div',
    { class: 'space-y-3' },
    h(
      'div',
      { class: 'flex flex-wrap gap-2' },
      confirmButton('Neu starten', 'Die Fotobox ist dann etwa eine Minute weg.', 'refresh', act('reboot', 'Startet neu …')),
      confirmButton('Ausschalten', 'Zum Einschalten musst du die Taste am Gerät drücken.', 'power', act('poweroff', 'Schaltet aus …')),
    ),
    msg,
  );
}

/** On the SnapStation OS the system installs the update and restarts the
 *  service: wait until another version answers (max. ~5 minutes). */
async function waitForVersion(oldVersion: string): Promise<void> {
  const deadline = Date.now() + 5 * 60_000;
  while (Date.now() < deadline) {
    await new Promise((r) => setTimeout(r, 3000));
    try {
      const res = await fetch('/api/health', { cache: 'no-store' });
      if (res.ok && ((await res.json()) as { version: string }).version !== oldVersion) return;
    } catch {
      /* restarting */
    }
  }
  throw new Error('Das Update dauert ungewöhnlich lange. Bitte später noch einmal nachsehen.');
}

function updateBox(): HTMLElement {
  const msg = statusLine();
  const actions = h('div', { class: 'flex flex-wrap items-center gap-3' });
  const check = h('button', { type: 'button', class: cls.ghost }, ...label('Nach Updates suchen', 'refresh')) as HTMLButtonElement;
  check.addEventListener('click', () =>
    void busy(check, async () => {
      actions.replaceChildren(check);
      msg.show('Suche …');
      try {
        const r = await api.updateCheck();
        if (!r.update_available) return msg.show('Du hast die neueste Version.', 'success');
        msg.show(`Version ${r.latest} ist da.`, 'warning');
        if (!r.can_self_update) {
          actions.append(
            h('a', { class: cls.button, href: r.release_url, target: '_blank', rel: 'noopener' }, ...label('Zum Download', 'download')),
          );
          return;
        }
        const apply = h('button', { type: 'button', class: cls.button }, ...label('Jetzt installieren', 'download')) as HTMLButtonElement;
        apply.addEventListener('click', () =>
          void busy(apply, async () => {
            msg.show('Wird geladen und installiert …');
            try {
              const a = await api.updateApply();
              if (!a.managed) return msg.show(`Version ${a.updated_to} ist installiert. Bitte SnapStation neu starten.`, 'success');
              msg.show('Wird installiert, SnapStation startet gleich neu …');
              await waitForVersion(r.current);
              location.reload();
            } catch (e) {
              msg.show(e instanceof Error ? e.message : 'Das Update hat nicht geklappt.', 'error');
            }
          }),
        );
        actions.append(apply);
      } catch (e) {
        msg.show(e instanceof Error ? e.message : 'Keine Verbindung zum Update-Server.', 'error');
      }
    }),
  );
  actions.append(check);
  return h('div', { class: 'space-y-3' }, actions, msg);
}
