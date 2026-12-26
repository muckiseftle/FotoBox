import { api, type ChromaKey, type Region } from '../api';
import { section, toggle } from '../form';
import { onLeave } from '../lifecycle';
import { h, clear, cls, adminPage, busy, icon, label, statusLine, toast } from '../ui';

function hex(c: [number, number, number]): string {
  return '#' + c.map((v) => v.toString(16).padStart(2, '0')).join('');
}
function rgb(hexStr: string): [number, number, number] {
  return [
    parseInt(hexStr.slice(1, 3), 16),
    parseInt(hexStr.slice(3, 5), 16),
    parseInt(hexStr.slice(5, 7), 16),
  ];
}
function debounce(fn: () => void, ms: number): () => void {
  let t: number | undefined;
  return () => {
    clearTimeout(t);
    t = setTimeout(fn, ms) as unknown as number;
  };
}

export async function renderChroma(app: HTMLElement): Promise<void> {
  clear(app);
  let key: ChromaKey;
  try {
    key = await api.getChroma();
  } catch (e) {
    app.append(adminPage('chroma', 'Hintergrund', '', h('p', { class: 'text-red-400' }, String(e))));
    return;
  }

  let region: Region = { x: 0.3, y: 0.3, w: 0.4, h: 0.4 };
  let view: 'composite' | 'matte' = 'composite';
  let lastUrl: string | null = null;
  let stopped = false;

  // ---- Live view with a drag-to-pick region ----
  const live = h('img', {
    class: 'block w-full select-none pointer-events-none',
    src: api.previewStream(),
    alt: 'Live-Vorschau',
  });
  const selBox = h('div', {
    class: 'absolute border-2 border-brand bg-brand/20 pointer-events-none',
  });
  const liveWrap = h(
    'div',
    { class: 'relative overflow-hidden rounded-xl bg-black cursor-crosshair touch-none aspect-[4/3]' },
    live,
    selBox,
  );
  const syncSelBox = () => {
    selBox.style.left = `${region.x * 100}%`;
    selBox.style.top = `${region.y * 100}%`;
    selBox.style.width = `${region.w * 100}%`;
    selBox.style.height = `${region.h * 100}%`;
  };
  syncSelBox();

  let dragStart: { x: number; y: number } | null = null;
  const relPos = (ev: PointerEvent) => {
    const r = liveWrap.getBoundingClientRect();
    return {
      x: Math.min(1, Math.max(0, (ev.clientX - r.left) / r.width)),
      y: Math.min(1, Math.max(0, (ev.clientY - r.top) / r.height)),
    };
  };
  liveWrap.addEventListener('pointerdown', (ev) => {
    dragStart = relPos(ev);
    liveWrap.setPointerCapture(ev.pointerId);
  });
  liveWrap.addEventListener('pointermove', (ev) => {
    if (!dragStart) return;
    const p = relPos(ev);
    region = {
      x: Math.min(dragStart.x, p.x),
      y: Math.min(dragStart.y, p.y),
      w: Math.abs(p.x - dragStart.x),
      h: Math.abs(p.y - dragStart.y),
    };
    syncSelBox();
  });
  const endDrag = () => {
    dragStart = null;
  };
  liveWrap.addEventListener('pointerup', endDrag);
  liveWrap.addEventListener('pointercancel', endDrag);

  // ---- WYSIWYG preview (polled so subject motion stays live) ----
  const result = h('img', { class: 'block w-full rounded-xl bg-black aspect-[4/3] object-cover', alt: 'Ergebnis-Vorschau' });
  const refreshPreview = async () => {
    if (stopped) return;
    try {
      const url = await api.chromaPreviewBlob(key, view);
      if (lastUrl) URL.revokeObjectURL(lastUrl);
      lastUrl = url;
      result.src = url;
    } catch {
      /* transient (e.g. no frame yet) */
    }
  };
  const debouncedPreview = debounce(() => void refreshPreview(), 120);
  const timer = setInterval(() => void refreshPreview(), 800);
  onLeave(() => {
    stopped = true;
    clearInterval(timer);
    if (saving !== undefined) void store();
    if (lastUrl) URL.revokeObjectURL(lastUrl);
    // Close the open MJPEG stream so the connection isn't held after leaving.
    live.removeAttribute('src');
  });
  void refreshPreview();

  // ---- Controls: saved a moment after the last change ----
  let saving: number | undefined;
  const store = async () => {
    clearTimeout(saving);
    saving = undefined;
    try {
      await api.putChroma(key);
      toast('Gespeichert');
      return true;
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Nicht gespeichert', 'error');
      return false;
    }
  };
  const save = () => {
    clearTimeout(saving);
    saving = window.setTimeout(() => void store(), 700);
  };
  const colorInput = h('input', { type: 'color', value: hex(key.key_color), class: 'size-12 rounded-xl bg-transparent cursor-pointer' }) as HTMLInputElement;
  colorInput.addEventListener('input', () => {
    key.key_color = rgb(colorInput.value);
    debouncedPreview();
    save();
  });

  const sliders: Array<{ set: (v: number) => void }> = [];
  const makeSlider = (
    text: string,
    min: number,
    max: number,
    step: number,
    get: () => number,
    set: (v: number) => void,
  ) => {
    const valueLabel = h('span', { class: 'text-slate-400 tabular-nums' }, get().toFixed(step < 1 ? 2 : 0));
    const input = h('input', {
      type: 'range',
      min,
      max,
      step,
      value: get(),
      class: 'w-full h-11 accent-brand',
    }) as HTMLInputElement;
    input.addEventListener('input', () => {
      const v = parseFloat(input.value);
      set(v);
      valueLabel.textContent = v.toFixed(step < 1 ? 2 : 0);
      debouncedPreview();
      save();
    });
    sliders.push({
      set: (v) => {
        input.value = String(v);
        valueLabel.textContent = v.toFixed(step < 1 ? 2 : 0);
      },
    });
    return h(
      'label',
      { class: 'block' },
      h('div', { class: 'flex justify-between' }, h('span', { class: 'font-medium' }, text), valueLabel),
      input,
    );
  };

  const tolSlider = makeSlider('Toleranz', 0, 150, 1, () => key.tolerance, (v) => (key.tolerance = v));
  const softSlider = makeSlider('Weiche Kanten', 1, 90, 1, () => key.softness, (v) => (key.softness = v));
  const despillSlider = makeSlider('Farbstich entfernen', 0, 1, 0.01, () => key.despill, (v) => (key.despill = v));

  const syncControls = () => {
    colorInput.value = hex(key.key_color);
    sliders[0]?.set(key.tolerance);
    sliders[1]?.set(key.softness);
    sliders[2]?.set(key.despill);
  };

  // Lighting feedback
  const evenBar = h('div', { class: 'h-2 rounded-full bg-slate-700 overflow-hidden' }, h('div', { class: 'h-full w-0 bg-emerald-400 transition-[width,background-color] duration-300 ease-out' }));
  const evenMsg = statusLine('p');
  const showEvenness = (score: number, message: string) => {
    const bar = evenBar.firstElementChild as HTMLElement;
    bar.style.width = `${Math.round(score * 100)}%`;
    bar.className =
      'h-full transition-[width,background-color] duration-300 ease-out ' +
      (score > 0.8 ? 'bg-emerald-400' : score > 0.55 ? 'bg-amber-400' : 'bg-red-400');
    evenMsg.show(message, score > 0.8 ? 'success' : score > 0.55 ? 'warning' : 'error');
  };

  const calibrateBtn = h('button', { type: 'button', class: cls.button + ' w-full' }, ...label('Farbe automatisch erkennen', 'scissors')) as HTMLButtonElement;
  calibrateBtn.addEventListener('click', () =>
    void busy(calibrateBtn, async () => {
      try {
        const cal = await api.calibrate(region);
        key.key_color = cal.key_color;
        key.tolerance = cal.tolerance;
        key.softness = cal.softness;
        syncControls();
        showEvenness(cal.evenness, cal.message);
        void refreshPreview();
        save();
      } catch (e) {
        evenMsg.show(e instanceof Error ? e.message : 'Das hat nicht geklappt.', 'error');
      }
    }),
  );

  const viewToggle = h(
    'button',
    {
      type: 'button',
      class: cls.ghost + ' w-full',
      onclick: () => {
        view = view === 'composite' ? 'matte' : 'composite';
        viewToggle.textContent = view === 'composite' ? 'Maske zeigen' : 'Ergebnis zeigen';
        void refreshPreview();
      },
    },
    'Maske zeigen',
  );

  // ---- Backgrounds ----
  const bgGrid = h('div', { class: 'grid grid-cols-2 sm:grid-cols-4 gap-3' });
  const fileInput = h('input', { type: 'file', accept: 'image/*', class: 'hidden' }) as HTMLInputElement;
  fileInput.addEventListener('change', async () => {
    const file = fileInput.files?.[0];
    if (!file) return;
    try {
      const { ulid } = await api.uploadBackground(file.name, file);
      await api.selectBackground(ulid);
      await loadBackgrounds();
      void refreshPreview();
    } catch (e) {
      toast(e instanceof Error ? e.message : 'Hochladen hat nicht geklappt.', 'error');
    }
    fileInput.value = '';
  });

  const loadBackgrounds = async () => {
    const data = await api.listBackgrounds();
    bgGrid.replaceChildren();
    for (const bg of data.backgrounds) {
      bgGrid.append(
        h(
          'div',
          { class: 'relative' },
          h(
            'button',
            {
              type: 'button',
              'aria-pressed': String(bg.selected),
              'aria-label': bg.name,
              class:
                'block w-full aspect-[3/2] rounded-xl overflow-hidden border-3 border-transparent aria-pressed:border-brand ' +
                'transition-[scale] duration-150 active:scale-[0.97]',
              onclick: async () => {
                await api.selectBackground(bg.ulid);
                await loadBackgrounds();
                void refreshPreview();
              },
            },
            h('img', { class: 'size-full object-cover', src: bg.url, alt: '' }),
          ),
          h(
            'button',
            {
              type: 'button',
              class: 'absolute top-1.5 right-1.5 grid place-items-center size-11 rounded-full bg-slate-950/75 text-white',
              'aria-label': `${bg.name} löschen`,
              onclick: async () => {
                await api.deleteBackground(bg.ulid);
                await loadBackgrounds();
                void refreshPreview();
              },
            },
            icon('trash', 18),
          ),
        ),
      );
    }
    bgGrid.append(
      h(
        'button',
        {
          type: 'button',
          class:
            'aspect-[3/2] rounded-xl border-2 border-dashed border-slate-500 text-slate-300 hover:border-slate-300 ' +
            'grid place-content-center justify-items-center gap-1 font-medium',
          onclick: () => fileInput.click(),
        },
        icon('plus', 24),
        'Bild hochladen',
      ),
    );
  };
  await loadBackgrounds();

  // ---- Layout ----
  const details = h(
    'div',
    { class: 'space-y-5' },
    section('Neuer Hintergrund', '', bgGrid, fileInput),
    section(
      'Wand oder Tuch erkennen',
      'Ziehe im Live-Bild ein Rechteck über den leeren Hintergrund. Am besten steht gerade niemand davor.',
      h(
        'div',
        { class: 'grid gap-6 md:grid-cols-2' },
        h('div', { class: 'space-y-4' }, liveWrap, calibrateBtn, h('div', { class: 'space-y-2' }, h('p', { class: 'font-medium' }, 'Ausleuchtung'), evenBar, evenMsg)),
        h('div', { class: 'space-y-4' }, result, viewToggle),
      ),
    ),
    section(
      'Feinabstimmung',
      '',
      h(
        'div',
        { class: 'space-y-4' },
        h('label', { class: 'flex items-center gap-3 font-medium cursor-pointer' }, colorInput, 'Farbe, die ersetzt wird'),
        tolSlider,
        softSlider,
        despillSlider,
      ),
    ),
  );
  details.hidden = !key.enabled;
  app.append(
    adminPage(
      'chroma',
      'Hintergrund',
      'Ersetzt eine einfarbige Wand oder ein grünes Tuch durch ein Bild.',
      section(
        '',
        '',
        h(
          'div',
          { class: '-my-3' },
          toggle('Hintergrund austauschen', 'Braucht eine gleichmäßig beleuchtete, einfarbige Fläche.', key.enabled, async (on) => {
            key.enabled = on;
            const ok = await store();
            if (ok) details.hidden = !on;
            else key.enabled = !on;
            return ok;
          }),
        ),
      ),
      details,
    ),
  );
}
