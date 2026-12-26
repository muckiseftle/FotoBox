import { api, type DesignSlot, type Theme } from '../api';
import { imagePicker } from '../image-sheet';
import { choice, field, section, toggle } from '../form';
import { drawFrame, frameBlob, type FrameFormat, type FrameSpec, type FrameStyle } from '../frames';
import { onLeave } from '../lifecycle';
import { options, saveOptions } from '../options';
import { contrastOf, eventTitle, onColor, theme } from '../theme';
import { h, clear, cls, adminEvent, adminPage, busy, icon, label, statusLine, toast } from '../ui';

const PRESETS: { name: string; primary: string; background: string }[] = [
  { name: 'SnapStation', primary: '#ffd447', background: '#17131f' },
  { name: 'Hochzeit', primary: '#8c3b52', background: '#f3eff2' },
  { name: 'Sommerfest', primary: '#ffb238', background: '#0e3b43' },
  { name: 'Geburtstag', primary: '#ffb3a0', background: '#5b1538' },
  { name: 'Firmenfeier', primary: '#8ecbff', background: '#10243e' },
  { name: 'Neon', primary: '#ff5fd2', background: '#16062e' },
  { name: 'Garten', primary: '#d8e86b', background: '#1b3324' },
  { name: 'Winter', primary: '#14507a', background: '#e8f0f6' },
];

const fail = (e: unknown) => toast(e instanceof Error ? e.message : 'Nicht gespeichert', 'error');

export function renderDesign(app: HTMLElement): void {
  clear(app);
  let th: Theme = { ...theme() };
  const name = adminEvent()?.name ?? '';

  // ---- Preview: the guest screen in small --------------------------------
  const pTitle = h('span', { class: 'block font-display font-bold text-[clamp(0.9rem,3cqw,1.4rem)] leading-tight line-clamp-2' });
  const pSub = h('span', { class: 'block text-[clamp(0.7rem,1.9cqw,0.95rem)] opacity-80 line-clamp-1' });
  const pLogo = h('img', { class: 'h-[8cqw] max-h-12 max-w-[20cqw] object-contain', alt: '' });
  const pPhoto = h('div', { class: 'absolute inset-0 bg-cover bg-center' });
  const preview = h(
    'div',
    { class: '@container rounded-2xl overflow-hidden border border-slate-700 aspect-[16/10] flex flex-col', 'aria-hidden': 'true' },
    h('div', { class: 'relative flex-1' }, pPhoto),
    h(
      'div',
      { class: 'relative bg-bg text-ink grid grid-cols-[1fr_auto_1fr] items-center gap-3 px-[3cqw] pb-[2cqw] pt-[1.5cqw]' },
      h('div', { class: 'flex items-center gap-2 min-w-0' }, pLogo, h('div', { class: 'min-w-0' }, pTitle, pSub)),
      h(
        'span',
        { class: 'grid place-items-center size-[12cqw] -mt-[8cqw] rounded-full bg-white', style: 'box-shadow:0 0 0 0.8cqw var(--color-bg)' },
        h('span', { class: 'grid place-items-center size-[9.6cqw] rounded-full bg-brand text-on-brand' }, icon('camera', 22)),
      ),
      h('span', { class: 'justify-self-end rounded-lg bg-ink/12 px-[2cqw] py-[1cqw] text-[clamp(0.65rem,1.7cqw,0.9rem)]' }, 'Galerie'),
    ),
  );
  // Drawn, not the latest photo: that one already wears a frame.
  const SCENE =
    'radial-gradient(circle at 36% 62%, #e8b894 0 11%, transparent 11.5%), radial-gradient(circle at 60% 58%, #9b6a4c 0 12%, transparent 12.5%),' +
    'radial-gradient(ellipse at 36% 112%, #c94f6d 0 26%, transparent 26.5%), radial-gradient(ellipse at 60% 112%, #35618e 0 29%, transparent 29.5%),' +
    'linear-gradient(160deg, #7d6f93, #4b415e)';
  const paint = () => {
    preview.style.setProperty('--color-bg', th.background);
    preview.style.setProperty('--color-brand', th.primary);
    preview.style.setProperty('--color-on-brand', onColor(th.primary));
    preview.style.setProperty('--color-ink', onColor(th.background) === '#ffffff' ? '#f4f1f8' : '#17131f');
    pTitle.textContent = th.title || name;
    pSub.textContent = th.subtitle;
    pLogo.hidden = !th.logo_url;
    if (th.logo_url) pLogo.src = th.logo_url;
    pPhoto.style.background = SCENE;
    const c = contrastOf(th.primary, th.background);
    hint.hidden = c >= 2;
    if (c < 2) hint.show('Die beiden Farben liegen zu nah beieinander. Knöpfe sind dann schlecht zu sehen.', 'warning');
    void paintFrame();
  };

  // ---- Colours and texts: saved a moment after the last change ------------
  let saving: number | undefined;
  const save = () => {
    clearTimeout(saving);
    saving = window.setTimeout(() => void store(), 600);
  };
  const store = async () => {
    clearTimeout(saving);
    saving = undefined;
    try {
      const { primary, background, title, subtitle } = th;
      const saved = await api.putTheme({ primary, background, title, subtitle });
      Object.assign(theme(), saved);
      toast('Gespeichert');
    } catch (e) {
      fail(e);
    }
  };
  onLeave(() => saving !== undefined && void store());

  const hint = statusLine('p');
  const colour = (key: 'primary' | 'background', text: string) => {
    const input = h('input', {
      type: 'color',
      value: th[key],
      class: 'size-12 rounded-xl bg-transparent cursor-pointer shrink-0',
      oninput: () => {
        th[key] = input.value;
        mark();
        paint();
        save();
      },
    }) as HTMLInputElement;
    return { input, el: h('label', { class: 'flex items-center gap-3 min-h-12 cursor-pointer font-medium' }, input, text) };
  };
  const primary = colour('primary', 'Akzent');
  const background = colour('background', 'Hintergrund');

  const tiles = PRESETS.map((p) =>
    h(
      'button',
      {
        type: 'button',
        class:
          'flex items-center gap-2 rounded-2xl border-2 border-slate-700 p-2 text-left text-[0.9375rem] font-medium hover:border-slate-500 ' +
          'aria-pressed:border-brand transition-[border-color,scale] duration-150 active:scale-[0.97]',
        onclick: () => {
          th = { ...th, primary: p.primary, background: p.background };
          primary.input.value = p.primary;
          background.input.value = p.background;
          mark();
          paint();
          save();
        },
      },
      h(
        'span',
        { class: 'grid place-items-center size-9 rounded-xl shrink-0 photo-outline', style: `background:${p.background}` },
        h('span', { class: 'block size-4.5 rounded-full', style: `background:${p.primary}` }),
      ),
      h('span', { class: 'min-w-0 leading-tight hyphens-auto' }, p.name),
    ),
  );
  const mark = () =>
    tiles.forEach((el, i) => el.setAttribute('aria-pressed', String(PRESETS[i]!.primary === th.primary && PRESETS[i]!.background === th.background)));

  const text = (key: 'title' | 'subtitle', placeholder: string) => {
    const input = h('input', {
      type: 'text',
      class: cls.input,
      value: th[key],
      maxlength: 120,
      placeholder,
      oninput: () => {
        th[key] = input.value;
        paint();
        save();
      },
    }) as HTMLInputElement;
    return input;
  };

  // ---- Images ---------------------------------------------------------------
  const image = (slot: DesignSlot, url: () => string, title: string, note: string, tall: boolean) => {
    const img = h('img', { class: 'rounded-lg bg-slate-700 object-contain ' + (tall ? 'h-20' : 'h-14 max-w-40 p-1.5'), alt: '' });
    const pick = h('button', { type: 'button', class: cls.ghost, }) as HTMLButtonElement;
    const remove = h('button', { type: 'button', class: cls.ghost + ' px-3!', 'aria-label': `${title} entfernen` }, icon('trash', 20)) as HTMLButtonElement;
    const draw = () => {
      img.hidden = remove.hidden = !url();
      remove.style.display = url() ? '' : 'none';
      if (url()) img.src = url();
      pick.replaceChildren(...label(url() ? 'Austauschen' : 'Hochladen', 'images'));
    };
    const take = (next: Theme) => {
      const { primary: p, background: b, title: ti, subtitle: su } = th;
      th = { ...next, primary: p, background: b, title: ti, subtitle: su };
      Object.assign(theme(), { logo_url: next.logo_url, kiosk_bg_url: next.kiosk_bg_url, frame_url: next.frame_url });
      draw();
      paint();
      toast('Gespeichert');
    };
    const picker = imagePicker({
      target: slot,
      title,
      upload: (f) => busy(pick, () => api.uploadDesign(slot, f).then(take)).finally(draw),
      arrived: () => api.getTheme().then(take),
    });
    pick.addEventListener('click', picker.open);
    remove.addEventListener('click', () => void busy(remove, () => api.removeDesign(slot).then(take, fail)));
    draw();
    return {
      take,
      el: h(
        'div',
        { class: 'py-4 flex flex-wrap items-center justify-between gap-4' },
        h('div', { class: 'min-w-0 flex-1 basis-56' }, h('span', { class: 'block font-medium' }, title), h('span', { class: 'block text-pretty ' + cls.muted }, note)),
        h('div', { class: 'flex flex-wrap items-center gap-2' }, img, pick, remove, picker.input),
      ),
    };
  };
  const logo = image('logo', () => th.logo_url, 'Logo', 'Am besten ein PNG mit durchsichtigem Grund.', false);
  const still = image('kiosk-bg', () => th.kiosk_bg_url, 'Hintergrundbild', 'Steht anstelle des Live-Bilds, wenn es unter „Aufnahme“ nicht immer läuft.', true);
  const ownFrame = image('frame', () => th.frame_url, 'Eigener Rahmen', 'PNG mit durchsichtiger Mitte, etwa aus Canva. Das Foto wird auf sein Format zugeschnitten. Texte mit etwas Abstand zum Rand setzen, der randlose Druck schneidet rundum etwa 3 % ab.', true);

  // ---- Frame builder ----------------------------------------------------------
  const spec: Omit<FrameSpec, 'primary' | 'background'> = { style: 'band', format: '3:2', title: eventTitle() || name, subtitle: th.subtitle };
  const canvas = h('canvas', { class: 'relative block w-full', role: 'img', 'aria-label': 'Vorschau des Fotorahmens' });
  const frameBox = h('div', { class: 'relative overflow-hidden rounded-lg bg-cover bg-center' }, canvas);
  const paintFrame = async () => {
    frameBox.style.background = SCENE;
    await drawFrame(canvas, { ...spec, primary: th.primary, background: th.background });
  };
  const frameText = (key: 'title' | 'subtitle', placeholder: string) => {
    const input = h('input', {
      type: 'text',
      class: cls.input,
      value: spec[key],
      maxlength: 60,
      placeholder,
      oninput: () => {
        spec[key] = input.value;
        void paintFrame();
      },
    }) as HTMLInputElement;
    return input;
  };
  const use = h('button', { type: 'button', class: cls.button }, ...label('Diesen Rahmen verwenden', 'check')) as HTMLButtonElement;
  use.addEventListener('click', () =>
    void busy(use, async () => {
      try {
        await paintFrame();
        ownFrame.take(await api.uploadDesign('frame', await frameBlob(canvas)));
        await setFrame(true, '');
      } catch (e) {
        fail(e);
      }
    }),
  );
  const frameParts = h(
    'div',
    { class: 'grid gap-6 md:grid-cols-2 pt-5' },
    h('div', { class: 'space-y-4' }, frameBox, use),
    h(
      'div',
      { class: 'space-y-4' },
      choice<FrameStyle>(
        '',
        '',
        spec.style,
        [
          { value: 'band', label: 'Balken' },
          { value: 'paper', label: 'Fotopapier' },
          { value: 'corner', label: 'Schild' },
          { value: 'line', label: 'Linie' },
        ],
        (v) => {
          spec.style = v;
          void paintFrame();
        },
        'grid-cols-2',
      ),
      field('Text', frameText('title', name)),
      field('Zweite Zeile', frameText('subtitle', 'z. B. das Datum')),
      field(
        'Format',
        (() => {
          const s = h(
            'select',
            {
              class: cls.input,
              onchange: () => {
                spec.format = s.value as FrameFormat;
                void paintFrame();
              },
            },
            h('option', { value: '3:2' }, '3:2 – passt auf Fotopapier 10 × 15'),
            h('option', { value: '4:3' }, '4:3'),
            h('option', { value: '16:9' }, '16:9 – Breitbild'),
            h('option', { value: '1:1' }, '1:1 – Quadrat'),
          ) as HTMLSelectElement;
          return s;
        })(),
      ),
    ),
  );
  const frameRow = h('div', {});
  const setFrame = async (on: boolean, note = 'Gespeichert') => {
    if (on && !th.frame_url) {
      toast('Erst unten einen Rahmen wählen oder hochladen.', 'warning');
      return false;
    }
    const ok = await saveOptions({ frame_enabled: on }, note);
    drawToggle();
    return ok;
  };
  const drawToggle = () =>
    frameRow.replaceChildren(
      toggle('Rahmen auf jedes Foto legen', 'Collagen bleiben ohne Rahmen.', !!options()?.frame_enabled && !!th.frame_url, (on) => setFrame(on)),
    );
  drawToggle();

  app.append(
    adminPage(
      'design',
      'Design',
      '',
      preview,
      section(
        'Farben',
        '',
        h(
          'div',
          { class: 'space-y-5' },
          h('div', { class: 'grid gap-2 grid-cols-2 sm:grid-cols-4' }, ...tiles),
          h('div', { class: 'flex flex-wrap gap-x-8 gap-y-2' }, primary.el, background.el),
          hint,
        ),
      ),
      section(
        'Text und Bilder',
        '',
        h(
          'div',
          { class: 'grid gap-4 sm:grid-cols-2 mb-2' },
          field('Titel', text('title', name), 'Leer lassen, dann steht hier der Name des Events.'),
          field('Zweite Zeile', text('subtitle', 'z. B. 14. Juni')),
        ),
        h('div', { class: 'divide-y divide-slate-700/70 -mb-3' }, logo.el, still.el),
      ),
      section(
        'Fotorahmen',
        '',
        h('div', { class: '-my-3' }, frameRow),
        h('div', { class: 'mt-3 border-t border-slate-700/70' }, frameParts),
        h('div', { class: 'mt-5 -mb-3 border-t border-slate-700/70' }, ownFrame.el),
      ),
    ),
  );
  mark();
  paint();
}
