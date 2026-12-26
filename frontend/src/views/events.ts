import { api, type EventList, type EventSummary } from '../api';
import { confirmButton, field, rows, section, toggle } from '../form';
import { reload } from '../lifecycle';
import { h, clear, cls, adminEvent, adminPage, busy, label, icon, emptyState, skeleton, toast } from '../ui';
import { settingTiles } from './admin';

/** "2026-12-16 18:04:00" (UTC, from SQLite) → local, readable. */
export function eventDate(utc: string): string {
  const d = new Date(utc.replace(' ', 'T') + 'Z');
  if (Number.isNaN(d.getTime())) return utc;
  return d.toLocaleDateString('de-DE', { day: 'numeric', month: 'long', year: 'numeric' });
}

export function photoCount(n: number): string {
  return n === 1 ? '1 Foto' : `${n} Fotos`;
}

const fail = (e: unknown) => toast(e instanceof Error ? e.message : 'Das hat nicht geklappt.', 'error');

/** The design of an event at a glance: its background with its accent. */
export function eventSwatch(ev: Pick<EventSummary, 'primary' | 'background'>): HTMLElement {
  return h(
    'span',
    {
      class: 'grid place-items-center size-12 rounded-xl shrink-0 photo-outline',
      style: `background:${ev.background}`,
      'aria-hidden': 'true',
    },
    h('span', { class: 'block size-5 rounded-full', style: `background:${ev.primary}` }),
  );
}

export async function renderEvents(app: HTMLElement): Promise<void> {
  clear(app);
  const body = h('div', { class: 'space-y-5' }, skeleton('h-40 rounded-[1.25rem]'), skeleton('h-24 rounded-[1.25rem]'));
  const chosen = adminEvent();
  app.append(
    adminPage(
      'events',
      'Events',
      chosen
        ? 'Jedes Event hat eigene Fotos, ein eigenes Design und eigene Einstellungen. Beim Wechseln gilt sofort alles davon.'
        : 'Wähle, welches Event läuft. Danach erscheinen sein Design und seine Einstellungen.',
      body,
    ),
  );

  let data: EventList;
  try {
    data = await api.events();
  } catch (e) {
    body.replaceChildren(emptyState('alert', 'Events konnten nicht geladen werden', e instanceof Error ? e.message : ''));
    return;
  }

  const current = chosen ? data.events.find((e) => e.ulid === data.active) : undefined;
  const others = data.events
    .filter((e) => e !== current)
    .sort((a, b) => Number(b.ulid === data.active) - Number(a.ulid === data.active));

  body.replaceChildren(
    ...(current ? [currentCard(current)] : []),
    ...(others.length
      ? [
          h(
            'section',
            { class: 'space-y-2' },
            h('h2', { class: cls.h2 + (current ? ' pt-4' : '') }, current ? 'Zu einem anderen Event wechseln' : 'Event auswählen'),
            ...others.map((ev) => otherCard(ev, !current && ev.ulid === data.active)),
          ),
        ]
      : []),
    createCard(data),
    section(
      '',
      '',
      rows(
        toggle('Nach dem Einschalten nach dem Event fragen', 'So landet kein Foto im Event vom letzten Mal.', data.prompt, async (on) => {
          try {
            await api.setEventPrompt(on);
            toast('Gespeichert');
          } catch (e) {
            fail(e);
            return false;
          }
        }),
      ),
    ),
  );
}

function renameForm(ev: EventSummary, done: () => void): HTMLElement {
  const input = h('input', { type: 'text', class: cls.input, value: ev.name, maxlength: 80, required: true, 'aria-label': 'Neuer Name' }) as HTMLInputElement;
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
            reload();
          } catch (err) {
            fail(err);
          }
        });
      },
    },
    input,
    save,
    h('button', { type: 'button', class: cls.ghost, onclick: done }, 'Abbrechen'),
  );
  requestAnimationFrame(() => input.focus());
  return form;
}

/** The chosen event, with everything that can be set for it. */
function currentCard(ev: EventSummary): HTMLElement {
  const actions = h('div', { class: 'flex flex-wrap gap-2' });
  const show = () =>
    actions.replaceChildren(
      ev.photo_count ? h('a', { href: `#/export/${ev.ulid}`, class: cls.button }, ...label('Fotos exportieren', 'share')) : '',
      h('button', { type: 'button', class: cls.ghost, onclick: () => actions.replaceChildren(renameForm(ev, show)) }, ...label('Umbenennen', 'pencil')),
    );
  show();
  return h(
    'section',
    { class: cls.card + ' space-y-5' },
    h(
      'div',
      { class: 'flex items-start gap-4' },
      eventSwatch(ev),
      h(
        'div',
        { class: 'min-w-0' },
        h('p', { class: 'flex items-center gap-1.5 text-sm text-emerald-400' }, icon('check', 16), 'Ausgewählt'),
        h('h2', { class: 'font-display text-2xl font-bold break-words' }, ev.name),
        h('p', { class: 'text-slate-300 tabular-nums' }, `${photoCount(ev.photo_count)}, angelegt am ${eventDate(ev.created_at)}`),
      ),
    ),
    actions,
    settingTiles(),
  );
}

function otherCard(ev: EventSummary, last: boolean): HTMLElement {
  const more = h('div', { class: 'hidden pt-4' });
  const pick = h('button', { type: 'button', class: (last ? cls.button : cls.ghost) + ' shrink-0' }, 'Auswählen') as HTMLButtonElement;
  pick.addEventListener('click', () =>
    void busy(pick, async () => {
      try {
        await api.activateEvent(ev.ulid);
        await api.confirmEvent();
        toast(`„${ev.name}“ ist ausgewählt.`);
        reload();
      } catch (e) {
        fail(e);
      }
    }),
  );
  const menu = h(
    'button',
    {
      type: 'button',
      class: cls.ghost + ' px-3! shrink-0',
      'aria-label': `Mehr zu ${ev.name}`,
      'aria-expanded': 'false',
      onclick: () => {
        const open = more.classList.toggle('hidden');
        menu.setAttribute('aria-expanded', String(!open));
      },
    },
    icon('settings', 20),
  );
  const showActions = () =>
    more.replaceChildren(
      h(
        'div',
        { class: 'flex flex-wrap items-start gap-2' },
        ev.photo_count ? h('a', { href: `#/export/${ev.ulid}`, class: cls.ghost }, ...label('Fotos exportieren', 'share')) : '',
        h('button', { type: 'button', class: cls.ghost, onclick: () => more.replaceChildren(renameForm(ev, showActions)) }, ...label('Umbenennen', 'pencil')),
        confirmButton(
          'Löschen',
          ev.photo_count
            ? `${photoCount(ev.photo_count)}, Design und Einstellungen werden endgültig gelöscht. Vorher exportieren?`
            : 'Das Event hat noch keine Fotos. Design und Einstellungen werden gelöscht.',
          'trash',
          async () => {
            try {
              await api.deleteEvent(ev.ulid);
              toast(`„${ev.name}“ ist gelöscht.`);
              reload();
            } catch (e) {
              fail(e);
            }
          },
        ),
      ),
    );
  showActions();
  return h(
    'article',
    { class: 'rounded-[1.25rem] bg-slate-900 p-4' },
    h(
      'div',
      { class: 'flex flex-wrap items-center gap-x-4 gap-y-3' },
      eventSwatch(ev),
      h(
        'div',
        { class: 'min-w-0 flex-1 basis-40' },
        h('h3', { class: 'font-medium break-words' }, ev.name),
        h(
          'p',
          { class: cls.muted + ' tabular-nums' },
          (last ? 'zuletzt gelaufen, ' : '') + `${photoCount(ev.photo_count)}, ${eventDate(ev.created_at)}`,
        ),
      ),
      h('div', { class: 'flex gap-2' }, menu, pick),
    ),
    more,
  );
}

function createCard(data: EventList): HTMLElement {
  const name = h('input', { type: 'text', class: cls.input, maxlength: 80, placeholder: 'z. B. Hochzeit Anna & Tom', required: true }) as HTMLInputElement;
  const from = h(
    'select',
    { class: cls.input },
    h('option', { value: '' }, 'Neu beginnen (SnapStation-Design)'),
    ...data.events.map((e) => h('option', { value: e.ulid }, `Wie „${e.name}“`)),
  ) as HTMLSelectElement;
  const btn = h('button', { type: 'submit', class: adminEvent() ? cls.ghost : cls.button }, ...label('Anlegen und auswählen', 'plus')) as HTMLButtonElement;
  return section(
    'Neues Event',
    '',
    h(
      'form',
      {
        class: 'space-y-4',
        onsubmit: (e: Event) => {
          e.preventDefault();
          void busy(btn, async () => {
            try {
              await api.createEvent(name.value, from.value);
              toast('Angelegt. Jetzt das Design aussuchen.');
              location.hash = '#/design';
            } catch (err) {
              fail(err);
            }
          });
        },
      },
      h('div', { class: 'grid gap-4 sm:grid-cols-2' }, field('Name', name), field('Design und Einstellungen', from)),
      btn,
    ),
  );
}
