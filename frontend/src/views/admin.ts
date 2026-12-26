import { api, type Status, type SystemInfo } from '../api';
import { h, clear, cls, adminEvent, adminPage, emptyState, icon, label, EVENT_NAV, statusLine, type IconName } from '../ui';

type Tone = 'success' | 'warning' | 'error' | 'info';

/** One line of the check list before a party: what it is, whether it is fine. */
function check(iconName: IconName, name: string, text: string, tone: Tone, href: string): HTMLElement {
  const state = statusLine('span');
  state.removeAttribute('role');
  state.show(text, tone);
  return h(
    'a',
    { href, class: 'group flex items-center gap-4 py-4 min-h-14 hover:text-white transition-colors duration-150' },
    h('span', { class: 'text-slate-400' }, icon(iconName, 22)),
    h('span', { class: 'min-w-0 flex-1' }, h('span', { class: 'block font-medium' }, name), state),
    h('span', { class: 'text-slate-500 group-hover:text-slate-200' }, icon('chevron', 18)),
  );
}

export function settingTiles(): HTMLElement {
  return h(
    'div',
    { class: 'grid gap-2 sm:grid-cols-2' },
    ...EVENT_NAV.map((n) =>
      h(
        'a',
        {
          href: n.href,
          class:
            'flex items-center gap-4 rounded-2xl bg-slate-800 px-4 py-3.5 min-h-16 hover:bg-slate-700 ' +
            'transition-[background-color,scale] duration-150 ease-out active:scale-[0.98]',
        },
        h('span', { class: 'text-brand' }, icon(n.icon, 22)),
        h(
          'span',
          { class: 'min-w-0' },
          h('span', { class: 'block font-medium' }, n.label),
          h('span', { class: 'block text-sm text-slate-400' }, n.hint ?? ''),
        ),
      ),
    ),
  );
}

export async function renderAdmin(app: HTMLElement): Promise<void> {
  clear(app);
  let s: Status;
  let sys: SystemInfo | null;
  let online: boolean;
  try {
    [s, sys, online] = await Promise.all([
      api.status(),
      api.system().catch(() => null),
      api.wifi().then((w) => w.addresses.length > 0).catch(() => false),
    ]);
  } catch (e) {
    app.append(
      adminPage(
        'dashboard',
        'Übersicht',
        '',
        emptyState(
          'alert',
          'Die Fotobox antwortet nicht',
          e instanceof Error ? e.message : '',
          h('button', { class: cls.button, onclick: () => void renderAdmin(app) }, ...label('Erneut versuchen', 'refresh')),
        ),
      ),
    );
    return;
  }

  const ev = adminEvent();
  const cam = s.camera.state.state;
  const event = ev
    ? h(
        'section',
        { class: cls.card + ' space-y-5' },
        h(
          'div',
          { class: 'flex flex-wrap items-end justify-between gap-x-6 gap-y-4' },
          h(
            'div',
            { class: 'min-w-0' },
            h('p', { class: 'text-sm text-slate-400' }, 'Gerade läuft'),
            h('h2', { class: 'font-display text-2xl font-bold break-words' }, ev.name),
            h('p', { class: 'text-slate-300 tabular-nums' }, s.photo_count === 1 ? '1 Foto' : `${s.photo_count} Fotos`),
          ),
          h(
            'div',
            { class: 'flex flex-wrap gap-2' },
            h('a', { href: '#/events', class: cls.ghost }, ...label('Event wechseln', 'calendar')),
            s.photo_count ? h('a', { href: `#/export/${ev.ulid}`, class: cls.button }, ...label('Fotos exportieren', 'share')) : '',
          ),
        ),
        settingTiles(),
      )
    : h(
        'section',
        { class: cls.card },
        emptyState(
          'calendar',
          'Welches Event läuft?',
          'Wähle zuerst ein Event. Danach erscheinen sein Design und alle seine Einstellungen.',
          h('a', { href: '#/events', class: cls.button }, ...label('Event auswählen', 'calendar')),
        ),
      );

  app.append(
    adminPage(
      'dashboard',
      'Übersicht',
      '',
      event,
      h(
        'section',
        { class: cls.card },
        h('h2', { class: cls.h2 }, 'Alles bereit?'),
        h(
          'div',
          { class: 'divide-y divide-slate-700/70 mt-1 -mb-3' },
          check(
            'camera',
            'Kamera',
            cam === 'error' ? 'Störung – neu anstecken' : cam === 'disconnected' ? 'nicht verbunden' : s.camera.info.model,
            cam === 'error' ? 'error' : cam === 'disconnected' || s.camera.info.backend === 'mock' || s.camera.info.problem ? 'warning' : 'success',
            '#/devices',
          ),
          check(
            'printer',
            'Drucker',
            s.printer_count ? (s.printer_count === 1 ? '1 gefunden' : `${s.printer_count} gefunden`) : 'keiner gefunden',
            s.printer_count ? 'success' : 'info',
            '#/devices',
          ),
          check('globe', 'Netzwerk', online ? 'verbunden' : 'nicht verbunden', online ? 'success' : 'info', '#/network'),
          sys?.disk_free != null
            ? check(
                'drive',
                'Speicherplatz',
                sys.disk_low ? 'fast voll' : `${Math.round(sys.disk_free / 1e9)} GB frei`,
                sys.disk_low ? 'warning' : 'success',
                '#/system',
              )
            : '',
        ),
      ),
    ),
  );
}
