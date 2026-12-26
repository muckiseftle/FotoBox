import { api, onBoothDevice, type CurrentEvent, type EventSummary } from '../api';
import { field, passwordInput } from '../form';
import { h, cls, brandMark, busy, icon, label, statusLine } from '../ui';
import { eventDate, eventSwatch, photoCount } from './events';

/**
 * After a (re)start the admin decides which event the booth is shooting for:
 * continue the last one, pick another or start a new one. The choice needs
 * the admin password. Resolves to whether the question is on screen.
 */
export async function eventGate(stage: HTMLElement, onDone: () => void): Promise<boolean> {
  let info: CurrentEvent;
  try {
    info = await api.currentEvent();
  } catch {
    return false;
  }
  if (!info.confirm_needed || !stage.isConnected) return false;

  const body = h('div', { class: 'space-y-6' });
  const layer = h(
    'div',
    {
      class:
        'house fixed inset-0 z-30 overflow-y-auto overscroll-contain animate-fade-in ' +
        'px-4 pt-[max(1.5rem,env(safe-area-inset-top))] pb-[calc(max(1.5rem,env(safe-area-inset-bottom))+var(--osk-h))]',
      role: 'dialog',
      'aria-modal': 'true',
      'aria-labelledby': 'gate-title',
    },
    h(
      'div',
      { class: 'min-h-full mx-auto max-w-xl flex flex-col justify-center gap-6' },
      h('div', { class: 'flex items-center gap-3 font-display text-xl font-bold' }, brandMark(32), 'SnapStation'),
      h('h1', { id: 'gate-title', class: 'font-display text-4xl font-extrabold' }, 'Welches Event läuft?'),
      body,
    ),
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
  if (authed) void showChoices();
  else showLogin();
  return true;

  function showLogin() {
    const pw = passwordInput({ autocomplete: 'current-password', required: true });
    const err = statusLine();
    const btn = h('button', { type: 'submit', class: cls.button + ' w-full' }, ...label('Weiter', 'lock')) as HTMLButtonElement;
    body.replaceChildren(
      h(
        'p',
        { class: 'text-slate-300 text-pretty' },
        'Zuletzt lief ',
        h('strong', { class: 'text-slate-100' }, info.event.name),
        ` (${photoCount(info.photo_count)}).`,
      ),
      h(
        'form',
        {
          class: 'space-y-4',
          onsubmit: (e: Event) => {
            e.preventDefault();
            void busy(btn, async () => {
              try {
                await api.login(pw.input.value);
                await showChoices();
              } catch (e2) {
                pw.input.setAttribute('aria-invalid', 'true');
                err.show(e2 instanceof Error ? e2.message : 'Anmeldung fehlgeschlagen', 'error');
                pw.input.select();
              }
            });
          },
        },
        field('Admin-Passwort', pw.el),
        btn,
        err,
      ),
    );
    pw.input.focus();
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

    const go = (btn: HTMLButtonElement, work: () => Promise<unknown>) =>
      void busy(btn, async () => {
        try {
          await work();
          await finish();
        } catch (e) {
          msg.show(e instanceof Error ? e.message : 'Fehler', 'error');
        }
      });

    const pick = (ev: EventSummary, first: boolean) => {
      const b = h(
        'button',
        {
          type: 'button',
          class:
            'w-full flex items-center gap-4 rounded-[1.25rem] bg-slate-900 p-4 text-left hover:bg-slate-800 ' +
            'transition-[background-color,scale] duration-150 ease-out active:scale-[0.98]' +
            (first ? ' ring-2 ring-brand' : ''),
        },
        eventSwatch(ev),
        h(
          'span',
          { class: 'min-w-0 flex-1' },
          h('span', { class: 'block font-medium truncate' }, first ? `Weiter mit „${ev.name}“` : ev.name),
          h('span', { class: 'block text-sm text-slate-400 tabular-nums' }, `${photoCount(ev.photo_count)}, ${eventDate(ev.created_at)}`),
        ),
        icon('chevron', 20),
      ) as HTMLButtonElement;
      b.addEventListener('click', () =>
        go(b, async () => {
          if (!first) await api.activateEvent(ev.ulid);
          await api.confirmEvent();
        }),
      );
      return b;
    };
    const current = events.find((e) => e.ulid === active);
    const others = events.filter((e) => e.ulid !== active).slice(0, 8);

    const name = h('input', { type: 'text', class: cls.input, maxlength: 80, placeholder: 'z. B. Sommerfest', required: true }) as HTMLInputElement;
    const create = h('button', { type: 'submit', class: cls.ghost + ' shrink-0' }, ...label('Anlegen', 'plus')) as HTMLButtonElement;

    body.replaceChildren(
      h('div', { class: 'space-y-2' }, ...(current ? [pick(current, true)] : []), ...others.map((ev) => pick(ev, false))),
      h(
        'form',
        {
          class: 'flex items-end gap-2',
          onsubmit: (e: Event) => {
            e.preventDefault();
            go(create, () => api.createEvent(name.value));
          },
        },
        h('div', { class: 'flex-1 min-w-0' }, field('Oder ein neues Event', name)),
        create,
      ),
      msg,
    );
    body.querySelector('button')?.focus();
  }
}
