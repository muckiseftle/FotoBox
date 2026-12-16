import { api, onBoothDevice, type CurrentEvent, type EventSummary } from '../api';
import { h, cls, busy, icon, label, statusLine } from '../ui';
import { eventDate } from './events';

/**
 * After a (re)start the admin decides which event the booth is shooting for:
 * continue the last one, pick another or start a new one. Guests only see a
 * "please wait" card – the choice needs the admin password.
 */
export async function eventGate(stage: HTMLElement, onDone: () => void): Promise<void> {
  let info: CurrentEvent;
  try {
    info = await api.currentEvent();
  } catch {
    return;
  }
  if (!info.confirm_needed) return;

  const body = h('div', { class: 'space-y-4' });
  const dialog = h(
    'div',
    {
      class: cls.card + ' w-full max-w-lg max-h-[calc(100dvh-2rem)] overflow-y-auto animate-dialog-in',
      role: 'dialog',
      'aria-modal': 'true',
      'aria-labelledby': 'gate-title',
    },
    h(
      'div',
      { class: 'flex items-center gap-3 mb-4' },
      h('div', { class: 'grid place-items-center w-11 h-11 rounded-xl bg-slate-800 text-slate-200 shrink-0' }, icon('calendar', 22)),
      h(
        'div',
        {},
        h('h2', { id: 'gate-title', class: 'text-xl font-bold text-balance' }, 'Welches Event läuft?'),
        h('p', { class: cls.muted }, 'Wählt der Admin einmal nach jedem Start.'),
      ),
    ),
    body,
  );
  const layer = h(
    'div',
    {
      class:
        'absolute inset-0 z-50 grid place-items-center bg-black/80 backdrop-blur-sm animate-fade-in ' +
        'px-4 py-[max(1rem,env(safe-area-inset-top))]',
    },
    dialog,
  );
  stage.append(layer);

  const finish = async () => {
    // On the booth itself the admin session ends with the choice, so guests
    // cannot open the settings afterwards.
    if (onBoothDevice()) await api.logout().catch(() => {});
    layer.remove();
    onDone();
  };

  const authed = await api
    .authStatus()
    .then((a) => a.authenticated)
    .catch(() => false);
  if (authed) showChoices();
  else showLogin();

  function showLogin() {
    const pw = h('input', {
      type: 'password',
      class: cls.input,
      placeholder: 'Admin-Passwort',
      autocomplete: 'current-password',
      'aria-label': 'Admin-Passwort',
      required: true,
    }) as HTMLInputElement;
    const err = statusLine();
    const btn = h('button', { type: 'submit', class: cls.button + ' w-full' }, ...label('Anmelden', 'lock')) as HTMLButtonElement;
    body.replaceChildren(
      h(
        'p',
        { class: 'text-pretty' },
        'Zuletzt aktiv: ',
        h('strong', {}, info.event.name),
        ` (${info.photo_count === 1 ? '1 Foto' : info.photo_count + ' Fotos'}).`,
      ),
      h(
        'form',
        {
          class: 'space-y-3',
          onsubmit: (e: Event) => {
            e.preventDefault();
            void busy(btn, async () => {
              try {
                await api.login(pw.value);
                showChoices();
              } catch (e2) {
                pw.setAttribute('aria-invalid', 'true');
                err.show(e2 instanceof Error ? e2.message : 'Anmeldung fehlgeschlagen', 'error');
                pw.select();
              }
            });
          },
        },
        pw,
        btn,
        err,
      ),
    );
    pw.focus();
  }

  async function showChoices() {
    const msg = statusLine();
    let events: EventSummary[] = [];
    let active = info.event.ulid;
    try {
      const list = await api.events();
      events = list.events;
      active = list.active;
    } catch (e) {
      msg.show(e instanceof Error ? e.message : 'Fehler', 'error');
    }
    const current = events.find((e) => e.ulid === active);
    const others = events.filter((e) => e.ulid !== active).slice(0, 6);

    const go = (btn: HTMLButtonElement, work: () => Promise<unknown>) =>
      void busy(btn, async () => {
        try {
          await work();
          await finish();
        } catch (e) {
          msg.show(e instanceof Error ? e.message : 'Fehler', 'error');
        }
      });

    const keep = h(
      'button',
      { type: 'button', class: cls.button.replace('justify-center', 'justify-start') + ' w-full text-left' },
      icon('check', 18),
      h(
        'span',
        { class: 'min-w-0' },
        h('span', { class: 'block truncate' }, `Weiter mit „${info.event.name}"`),
        h(
          'span',
          { class: 'block text-xs font-normal opacity-80' },
          `${current?.photo_count ?? info.photo_count} Fotos bisher`,
        ),
      ),
    ) as HTMLButtonElement;
    keep.addEventListener('click', () => go(keep, () => api.confirmEvent()));

    const name = h('input', {
      type: 'text',
      class: cls.input,
      maxlength: 80,
      placeholder: 'Name, z. B. Sommerfest 2026',
      'aria-label': 'Name des neuen Events',
      required: true,
    }) as HTMLInputElement;
    const create = h('button', { type: 'submit', class: cls.ghost + ' shrink-0' }, ...label('Neu anlegen', 'plus')) as HTMLButtonElement;

    body.replaceChildren(
      keep,
      h(
        'form',
        {
          class: 'space-y-2',
          onsubmit: (e: Event) => {
            e.preventDefault();
            go(create, () => api.createEvent(name.value));
          },
        },
        h('h3', { class: 'text-sm font-semibold text-slate-300' }, 'Neues Event starten'),
        h('div', { class: 'flex flex-col sm:flex-row gap-2' }, name, create),
      ),
      others.length
        ? h(
            'div',
            { class: 'space-y-2' },
            h('h3', { class: 'text-sm font-semibold text-slate-300' }, 'Anderes Event fortsetzen'),
            ...others.map((ev) => {
              const b = h(
                'button',
                { type: 'button', class: cls.ghost.replace('justify-center', 'justify-between') + ' w-full text-left' },
                h('span', { class: 'truncate' }, ev.name),
                h('span', { class: 'text-xs text-slate-400 shrink-0 tabular-nums' }, `${ev.photo_count} Fotos · ${eventDate(ev.created_at)}`),
              ) as HTMLButtonElement;
              b.addEventListener('click', () =>
                go(b, async () => {
                  await api.activateEvent(ev.ulid);
                  await api.confirmEvent();
                }),
              );
              return b;
            }),
          )
        : '',
      msg,
    );
    keep.focus();
  }
}
