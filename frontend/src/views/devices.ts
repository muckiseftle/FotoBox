import { api, type CameraInfo, type PrinterInfo, type PrinterList, type ProofField } from '../api';
import { field, optStepper, section } from '../form';
import { every } from '../lifecycle';
import { options, saveOptions } from '../options';
import { photoQuality } from './photo-quality';
import { h, clear, cls, adminPage, busy, icon, label, statusLine, toast } from '../ui';

export async function renderDevices(app: HTMLElement): Promise<void> {
  clear(app);
  const quality = photoQuality();
  const cameraBox = h('div', {}, h('p', { class: cls.muted }, 'Wird gesucht …'));
  const printerBox = h('div', {}, h('p', { class: cls.muted }, 'Wird gesucht …'));
  app.append(
    adminPage(
      'devices',
      'Kamera & Drucker',
      'Was an dieser Fotobox angeschlossen ist. Gilt für alle Events. Neu Angestecktes erscheint hier von selbst.',
      section('Kamera', '', cameraBox),
      quality.el,
      section('Drucker', '', printerBox),
    ),
  );
  await Promise.all([watchCamera(cameraBox, quality.update), watchPrinters(printerBox)]);
}

/** Never redraw under the operator's fingers. */
const inUse = (box: HTMLElement) =>
  box.contains(document.activeElement) && document.activeElement?.matches('select, input, [aria-busy="true"]');

function notice(text: string, tone: 'warning' | 'error' = 'warning'): HTMLElement {
  const line = statusLine('p');
  line.show(text, tone);
  line.classList.add('text-pretty');
  return line;
}

// ---- Camera -----------------------------------------------------------------

/** What is worth a redraw: another camera, a problem, an error. */
const cameraKey = (c: Pick<CameraInfo, 'info' | 'state'>) =>
  JSON.stringify([c.info, ['error', 'disconnected'].includes(c.state.state) ? c.state : 'ok']);

async function watchCamera(box: HTMLElement, seen: (cam: CameraInfo) => void): Promise<void> {
  let shown = await loadCamera(box, seen);
  let asking = false;
  every(2_500, () => {
    if (asking || inUse(box)) return;
    asking = true;
    void api
      .status()
      .then(async (s) => {
        if (cameraKey(s.camera) !== shown) shown = await loadCamera(box, seen);
      })
      .catch(() => undefined)
      .finally(() => (asking = false));
  });
}

function cameraStatus(cam: CameraInfo): HTMLElement {
  const line = statusLine('p');
  if (cam.info.backend === 'mock') line.show('Keine Kamera gefunden. Die Fotobox zeigt nur ein Testbild.', 'warning');
  else if (cam.info.backend === 'none' || cam.state.state === 'disconnected') line.show('Keine Kamera angeschlossen.', 'warning');
  else if (cam.state.state === 'error') line.show(`${cam.info.model} – ${cam.state.message || 'Störung'}`, 'error');
  else line.show(`${cam.info.model} – bereit`, 'success');
  return line;
}

/** Battery and focus: what fails in the middle of a party. */
function cameraDetails(cam: CameraInfo): (HTMLElement | '')[] {
  if (cam.info.backend !== 'gphoto2') return [''];
  const { battery, manual_focus } = cam.info;
  return [
    battery === null
      ? ''
      : battery > 20
        ? h('p', { class: cls.muted }, `Akku der Kamera: ${battery} %`)
        : notice(`Akku der Kamera: nur noch ${battery} %. Bald laden oder tauschen, sonst fällt das Livebild aus.`),
    manual_focus
      ? h('p', { class: cls.muted + ' text-pretty' }, 'Der Autofokus ist aus: Die Schärfe bleibt so, wie sie am Objektiv eingestellt ist. Zum Einschalten die Schalter an Kamera und Objektiv auf AF stellen.')
      : '',
    h(
      'details',
      {},
      h('summary', { class: 'flex min-h-11 w-fit cursor-pointer items-center text-slate-300' }, 'Vor einer langen Feier'),
      h(
        'ul',
        { class: 'list-disc space-y-1.5 pl-5 pt-1 text-slate-300 text-pretty' },
        ...[
          'Das Livebild leert einen Akku in wenigen Stunden. Am besten ein Netzteil benutzen (bei der Nikon D7500: EH-5 mit Akkufacheinsatz EP-5B) oder einen vollen Ersatzakku bereitlegen.',
          'Nikon schaltet das Livebild nach 10 Minuten ab, die Fotobox startet es dann neu. Seltener passiert das, wenn im Kameramenü unter Individualfunktionen → c4 „Ausschaltzeit des Monitors“ → „Live-View“ die längste Zeit steht.',
          'Eine leere Speicherkarte einlegen oder im Systemmenü der Kamera die „Auslösesperre“ auf „Aus“ lassen. Sonst löst sie ohne Karte nicht aus.',
          'WLAN und Bluetooth (bei Nikon: SnapBridge) in der Kamera ausschalten.',
          'Unter „Gäste-Bildschirm“ die Diashow einschalten: Solange sie läuft, ruht die Kamera und bleibt kühl.',
        ].map((s) => h('li', {}, s)),
      ),
    ),
  ];
}

function cameraHelp(cam: CameraInfo): HTMLElement {
  const steps = cam.tethering
    ? [
        'Kamera einschalten und mit einem Datenkabel direkt an die Fotobox stecken. Reine Ladekabel gehen nicht.',
        'Moduswahlrad auf M (eigene Werte an der Kamera) oder S (die Fotobox stellt ein) drehen, nicht auf Automatik, Effekte oder Video.',
        'WLAN und Bluetooth (bei Nikon: SnapBridge) in der Kamera ausschalten.',
        'Akku laden oder ein Netzteil benutzen. Bei leerem Akku startet das Livebild nicht.',
      ]
    : [
        'Direkt per USB arbeiten Spiegelreflex- und Systemkameras nur mit SnapStation-OS oder Linux.',
        'Auf diesem Computer geht es über die Webcam-Software des Herstellers, zum Beispiel „Nikon Webcam Utility“. Die Kamera erscheint dann oben als Webcam.',
        'Oder über den HDMI-Ausgang der Kamera und einen HDMI-USB-Adapter.',
      ];
  return h(
    'details',
    { class: 'group' },
    h('summary', { class: 'flex min-h-11 w-fit cursor-pointer items-center text-slate-300' }, 'Spiegelreflexkamera wird nicht gefunden?'),
    h('ul', { class: 'list-disc space-y-1.5 pl-5 pt-1 text-slate-300 text-pretty' }, ...steps.map((s) => h('li', {}, s))),
  );
}

async function loadCamera(box: HTMLElement, seen: (cam: CameraInfo) => void): Promise<string> {
  let cam: CameraInfo;
  try {
    cam = await api.getCamera();
  } catch (e) {
    box.replaceChildren(notice(e instanceof Error ? e.message : String(e), 'error'));
    return '';
  }
  seen(cam);

  const detect = h('button', { type: 'button', class: cls.ghost }, ...label('Kamera neu suchen', 'refresh')) as HTMLButtonElement;
  detect.addEventListener('click', () =>
    void busy(detect, async () => {
      try {
        const { info } = await api.detectCamera();
        const found = !['mock', 'none'].includes(info.backend);
        toast(found ? `Gefunden: ${info.model}` : 'Keine Kamera gefunden', found ? undefined : 'error');
      } catch (e) {
        toast(e instanceof Error ? e.message : 'Keine Kamera gefunden', 'error');
      }
      await loadCamera(box, seen);
    }),
  );
  const sel = h(
    'select',
    {
      class: cls.input,
      onchange: async () => {
        try {
          await api.setCamera(sel.value === '' ? null : Number(sel.value));
          toast('Gespeichert');
        } catch (e) {
          toast(e instanceof Error ? e.message : 'Nicht gespeichert', 'error');
        }
        await loadCamera(box, seen);
      },
    },
    h('option', { value: '' }, cam.tethering ? 'Automatisch (Kamera per USB, sonst Webcam)' : 'Automatisch'),
    ...cam.available.map((c) => h('option', { value: String(c.index) }, `Webcam: ${c.name}`)),
  ) as HTMLSelectElement;
  sel.value = cam.camera_index === null ? '' : String(cam.camera_index);
  if (sel.selectedIndex < 0) sel.value = '';

  box.replaceChildren(
    h(
      'div',
      { class: 'space-y-4' },
      cameraStatus(cam),
      cam.info.problem ? notice(cam.info.problem) : '',
      ...cameraDetails(cam),
      cam.available.length ? field('Diese Kamera benutzen', sel) : '',
      detect,
      cam.info.backend === 'gphoto2' ? '' : cameraHelp(cam),
    ),
  );
  return cameraKey(cam);
}

// ---- Printer ----------------------------------------------------------------

const ready = (list: PrinterInfo[]) => list.some((p) => p.connected && !p.discovered);

/** Queue names have no spaces: "Canon_SELPHY_CP1300". */
const printerName = (p: PrinterInfo) => p.name.replace(/_+/g, ' ');

async function watchPrinters(box: HTMLElement): Promise<void> {
  let shown = '';
  let searching = false;
  let last: PrinterList | null = null;
  const show = (data: PrinterList | null, failed = '') => {
    const key = JSON.stringify([data, failed, searching]);
    if (key === shown) return;
    shown = key;
    last = data;
    drawPrinters(box, data, failed || (searching ? 'Drucker werden gesucht und eingerichtet …' : ''), search);
  };
  const ask = async (request: () => Promise<PrinterList>) => {
    try {
      show(await request());
    } catch (e) {
      show(null, e instanceof Error ? e.message : String(e));
    }
  };
  const search = async () => {
    if (searching) return;
    searching = true;
    show(last);
    await ask(async () => {
      try {
        return await api.searchPrinters();
      } finally {
        searching = false;
      }
    });
  };

  proofFields = await api.proofFields().then((r) => r.fields, () => []);
  await ask(api.printers);
  let asking = false;
  every(3_000, () => {
    if (asking || searching || inUse(box)) return;
    asking = true;
    void ask(api.printers).finally(() => (asking = false));
  });
  // Nothing usable yet: do not wait for the button.
  if (last && !ready((last as PrinterList).printers)) void search();
}

function drawPrinters(box: HTMLElement, data: PrinterList | null, failed: string, search: () => Promise<void>): void {
  const o = options();
  const list = data?.printers ?? [];
  const again = h('button', { type: 'button', class: cls.ghost }, ...label('Drucker neu suchen', 'refresh')) as HTMLButtonElement;
  again.addEventListener('click', () =>
    void busy(again, async () => {
      await search();
      toast('Suche beendet');
    }),
  );
  const problem = data?.problem ? notice(data.problem) : '';

  if (!list.length) {
    box.replaceChildren(
      h(
        'div',
        { class: 'space-y-4' },
        problem ||
          h(
            'p',
            { class: 'flex items-start gap-2 text-slate-300 text-pretty' },
            icon('printer', 20, 'mt-0.5 shrink-0'),
            failed || 'Kein Drucker gefunden. Einschalten und per USB anstecken, er wird dann von selbst eingerichtet.',
          ),
        again,
      ),
    );
    return;
  }
  const sel = h(
    'select',
    { class: cls.input, onchange: () => void saveOptions({ printer: sel.value }) },
    h('option', { value: '' }, 'Automatisch (der angesteckte Drucker)'),
    ...list.map((p) => h('option', { value: p.name }, printerName(p))),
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
          const tone = p.state === 'stopped' ? 'error' : p.state === 'unknown' ? 'warning' : p.discovered ? 'info' : 'success';
          line.show(`${printerName(p)} – ${p.message}`, tone);
          return h('li', {}, line);
        }),
      ),
      problem,
      field('Diesen Drucker benutzen', sel),
      paperLook(),
      field('Papierformat', media, 'Leer lassen: Fotodrucker werden passend zum Papier und randlos eingerichtet.'),
      again,
    ),
  );
}

let proofFields: ProofField[] = [];

/** How prints come out, with a proof sheet to find the right values in one go. */
function paperLook(): HTMLElement {
  const box = h('div', { class: 'space-y-4' });
  const draw = () => {
    const o = options();
    const pick = async (f: ProofField) => {
      if (await saveOptions({ print_brightness: f.brightness, print_warmth: f.warmth })) draw();
    };
    const proof = h('button', { type: 'button', class: cls.ghost }, ...label('Probeabzug drucken', 'printer')) as HTMLButtonElement;
    proof.addEventListener('click', () =>
      void busy(proof, async () => {
        try {
          await api.printProof();
          toast('Probeabzug wird gedruckt');
        } catch (e) {
          toast(e instanceof Error ? e.message : String(e), 'error');
        }
      }),
    );
    box.replaceChildren(
      optStepper(
        'print_brightness',
        'Helligkeit der Abzüge',
        'Fotodrucker drucken dunkler, als das Foto am Bildschirm aussieht. Ändert nur den Druck.',
        [-3, -2, -1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        (n) => (n === 0 ? 'wie das Foto' : n > 0 ? `+${n}` : `−${-n}`),
      ),
      optStepper(
        'print_warmth',
        'Wärme der Abzüge',
        'Gegen den Blaustich des Fotodruckers.',
        [0, 1, 2, 3, 4],
        (n) => (n === 0 ? 'wie das Foto' : `+${n}`),
      ),
      h(
        'div',
        { class: 'space-y-3' },
        h('p', { id: 'proof-title', class: 'font-medium' }, 'Passende Werte finden'),
        h(
          'p',
          { class: cls.muted + ' text-pretty' },
          'Druckt das letzte Foto des Events auf ein Blatt, in acht nummerierten Varianten. Danach hier die Nummer der schönsten antippen.',
        ),
        proof,
        h(
          'div',
          { class: 'grid grid-cols-4 gap-2 max-w-md', role: 'group', 'aria-labelledby': 'proof-title' },
          ...proofFields.map((f, i) => {
            const on = o?.print_brightness === f.brightness && o?.print_warmth === f.warmth;
            return h(
              'button',
              {
                type: 'button',
                'aria-pressed': String(on),
                'aria-label': `Feld ${i + 1}: Helligkeit +${f.brightness}, Wärme ${f.warmth ? '+' + f.warmth : 'wie das Foto'}`,
                class: cls.ghost + ' min-h-12 px-0! aria-pressed:bg-brand! aria-pressed:text-on-brand!',
                onclick: () => void pick(f),
              },
              ...(on ? label(String(i + 1), 'check') : [String(i + 1)]),
            );
          }),
        ),
      ),
    );
  };
  draw();
  return box;
}
