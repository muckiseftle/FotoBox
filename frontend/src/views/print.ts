import { api, type PrinterInfo, type PrintJobView } from '../api';
import { linkRow, optStepper, optToggle, rows, section } from '../form';
import { every } from '../lifecycle';
import { options } from '../options';
import { h, clear, cls, adminPage, busy, icon, label, toast } from '../ui';

const JOB: Record<string, [string, string]> = {
  done: ['Gedruckt', 'text-emerald-400'],
  error: ['Fehler', 'text-red-400'],
  printing: ['Druckt', 'text-amber-300'],
  queued: ['Wartet', 'text-slate-300'],
};

function jobRow(j: PrintJobView): HTMLElement {
  const [text, tone] = JOB[j.status] ?? [j.status, 'text-slate-300'];
  return h(
    'div',
    { class: 'flex items-center gap-4 py-3' },
    j.token
      ? h('img', { class: 'size-12 rounded-md object-cover bg-slate-800', src: api.thumbUrl(j.token), alt: '' })
      : h('div', { class: 'size-12 rounded-md bg-slate-800' }),
    h(
      'div',
      { class: 'min-w-0 flex-1' },
      h('p', { class: 'font-medium ' + tone }, text),
      h('p', { class: cls.muted + ' truncate' }, j.message || j.printer || 'Standarddrucker'),
    ),
  );
}

/** The printer that will be used, in one line. */
export function printerState(list: PrinterInfo[], chosen: string): string {
  if (!list.length) return 'keiner gefunden';
  const p = list.find((x) => x.name === chosen) ?? list.find((x) => x.is_default) ?? list[0]!;
  return p.state === 'stopped' ? `${p.name}: gestört` : p.name;
}

export async function renderPrint(app: HTMLElement): Promise<void> {
  clear(app);
  const o = options();
  if (!o) return;
  const times = (n: number) => `${n} ×`;
  const printer = h('div', {}, rows(linkRow('Drucker', '…', '#/devices', 'Gilt für alle Events.')));
  const jobs = h('div', { class: 'divide-y divide-slate-700/70 -my-3' }, h('p', { class: 'py-3 ' + cls.muted }, 'Wird geladen …'));

  const empty = h('button', { type: 'button', class: cls.ghost }, ...label('Warteschlange leeren', 'trash')) as HTMLButtonElement;
  empty.addEventListener('click', () =>
    void busy(empty, async () => {
      try {
        await api.clearPrints();
        await load();
        toast('Es wartet kein Auftrag mehr');
      } catch (e) {
        toast(e instanceof Error ? e.message : String(e), 'error');
      }
    }),
  );

  app.append(
    adminPage(
      'print',
      'Drucken',
      '',
      section(
        'Gäste',
        '',
        rows(
          optToggle('kiosk_show_print', 'Drucken anbieten', 'Knopf unter dem fertigen Foto.'),
          optStepper('print_max_copies', 'Höchstens auf einmal', 'Ab 2 wählen Gäste die Anzahl selbst.', [1, 2, 3, 4, 5], times),
          optStepper(
            'print_limit',
            'Limit pro Foto',
            'Spart Papier: so oft darf dasselbe Foto gedruckt werden.',
            [0, 1, 2, 3, 4, 5, 6, 8, 10, 15, 20, 30, 50],
            (n) => (n ? times(n) : 'ohne'),
          ),
        ),
      ),
      section(
        'Automatik',
        '',
        rows(
          optToggle('auto_print', 'Jedes Foto sofort drucken', 'Collagen kommen als fertiges Bild, nicht einzeln.'),
          optStepper('print_copies', 'Abzüge pro Auftrag', '', [1, 2, 3, 4, 5, 6, 8, 10], times),
        ),
      ),
      section('Drucker', '', printer),
      section('Letzte Aufträge', '', jobs, h('div', { class: 'mt-6' }, empty)),
    ),
  );

  void api
    .printers()
    .then((r) =>
      printer.replaceChildren(
        rows(linkRow('Drucker', printerState(r.printers, o.printer ?? ''), '#/devices', 'Gilt für alle Events.')),
      ),
    )
    .catch(() => {});
  const load = async () => {
    try {
      const r = await api.printJobs();
      jobs.replaceChildren(
        ...(r.jobs.length
          ? r.jobs.slice(0, 12).map(jobRow)
          : [h('p', { class: 'py-3 flex items-center gap-2 ' + cls.muted }, icon('printer', 18), 'Noch nichts gedruckt.')]),
      );
    } catch {
      /* the next round tries again */
    }
  };
  every(5000, () => void load());
  await load();
}
