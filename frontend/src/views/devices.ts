import { api, type CameraInfo, type PrinterInfo } from '../api';
import { field, section } from '../form';
import { options, saveOptions } from '../options';
import { h, clear, cls, adminPage, busy, icon, label, statusLine, toast } from '../ui';

const CAMERA_STATE: Record<string, [string, 'success' | 'warning' | 'error']> = {
  error: ['Störung', 'error'],
  disconnected: ['nicht verbunden', 'warning'],
};

export async function renderDevices(app: HTMLElement): Promise<void> {
  clear(app);
  const cameraBox = h('div', {}, h('p', { class: cls.muted }, 'Wird gesucht …'));
  const printerBox = h('div', {}, h('p', { class: cls.muted }, 'Wird gesucht …'));
  app.append(
    adminPage(
      'devices',
      'Kamera & Drucker',
      'Was an dieser Fotobox angeschlossen ist. Gilt für alle Events.',
      section('Kamera', '', cameraBox),
      section('Drucker', '', printerBox),
    ),
  );
  await Promise.all([loadCamera(cameraBox), loadPrinters(printerBox)]);
}

async function loadCamera(box: HTMLElement): Promise<void> {
  let cam: CameraInfo;
  try {
    cam = await api.getCamera();
  } catch (e) {
    box.replaceChildren(h('p', { class: 'text-red-400' }, e instanceof Error ? e.message : String(e)));
    return;
  }
  const state = statusLine('p');
  const [text, tone] = CAMERA_STATE[cam.state.state] ?? ['bereit', 'success' as const];
  state.show(`${cam.info.model} – ${text}`, tone);

  const detect = h('button', { type: 'button', class: cls.ghost + ' mt-4' }, ...label('Kamera neu suchen', 'refresh')) as HTMLButtonElement;
  detect.addEventListener('click', () =>
    void busy(detect, async () => {
      try {
        const r = await api.detectCamera();
        toast(`Gefunden: ${r.info.model}`);
        await loadCamera(box);
      } catch (e) {
        state.show(e instanceof Error ? e.message : 'Keine Kamera gefunden', 'error');
      }
    }),
  );
  const sel = h(
    'select',
    {
      class: cls.input,
      onchange: async () => {
        try {
          await api.setCamera(Number(sel.value) || 0);
          toast('Gespeichert');
          await loadCamera(box);
        } catch (e) {
          toast(e instanceof Error ? e.message : 'Nicht gespeichert', 'error');
        }
      },
    },
    ...cam.available.map((c) => h('option', { value: String(c.index) }, c.name)),
  ) as HTMLSelectElement;
  sel.value = String(cam.camera_index);
  box.replaceChildren(
    h(
      'div',
      { class: 'space-y-4' },
      state,
      cam.available.length > 1 ? field('Diese Kamera benutzen', sel) : '',
      detect,
    ),
  );
}

async function loadPrinters(box: HTMLElement): Promise<void> {
  const o = options();
  let list: PrinterInfo[] = [];
  let failed = '';
  try {
    list = (await api.printers()).printers;
  } catch (e) {
    failed = e instanceof Error ? e.message : String(e);
  }
  const again = h('button', { type: 'button', class: cls.ghost }, ...label('Drucker neu suchen', 'refresh')) as HTMLButtonElement;
  again.addEventListener('click', () => void busy(again, () => loadPrinters(box)));

  if (!list.length) {
    box.replaceChildren(
      h(
        'div',
        { class: 'space-y-4' },
        h(
          'p',
          { class: 'flex items-start gap-2 text-slate-300 text-pretty' },
          icon('printer', 20, 'mt-0.5 shrink-0'),
          failed || 'Kein Drucker gefunden. Einschalten, per USB anstecken und neu suchen.',
        ),
        again,
      ),
    );
    return;
  }
  const sel = h(
    'select',
    { class: cls.input, onchange: () => void saveOptions({ printer: sel.value }) },
    h('option', { value: '' }, 'Automatisch (Standarddrucker)'),
    ...list.map((p) => h('option', { value: p.name }, p.name)),
  ) as HTMLSelectElement;
  sel.value = list.some((p) => p.name === o?.printer) ? (o?.printer ?? '') : '';
  const media = h('input', {
    type: 'text',
    class: cls.input,
    value: o?.print_media ?? '',
    placeholder: 'wie im Drucker eingestellt',
    autocomplete: 'off',
    spellcheck: 'false',
    onchange: () => void saveOptions({ print_media: media.value }),
  }) as HTMLInputElement;
  box.replaceChildren(
    h(
      'div',
      { class: 'space-y-4' },
      h(
        'ul',
        { class: 'space-y-1' },
        ...list.map((p) => {
          const line = statusLine('span');
          const bad = p.state === 'stopped';
          line.show(`${p.name} – ${p.message}`, bad ? 'error' : p.state === 'unknown' ? 'warning' : 'success');
          return h('li', {}, line);
        }),
      ),
      field('Diesen Drucker benutzen', sel),
      field('Papierformat', media, 'CUPS-Name, zum Beispiel om_4x6_4x6in für 10 × 15 cm. Meistens reicht leer.'),
      again,
    ),
  );
}
