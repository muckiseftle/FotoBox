// How the photos of a camera on USB turn out: what the last one was taken
// with, why it is noisy, and how the booth should set the camera.

import { api, type CameraInfo, type Exposure, type LightMode, type Options, type TestPhoto } from '../api';
import { choice, optStepper, optToggle, rows, section } from '../form';
import { options, saveOptions } from '../options';
import { h, cls, busy, label, statusLine } from '../ui';

/** From here on noise is visible on a postcard. */
const NOISY = 3200;
const VERY_NOISY = 6400;

const number = (n: number, digits = 1) => n.toLocaleString('de-DE', { maximumFractionDigits: digits });
const time = (s: number) => (s < 0.4 ? `1/${Math.round(1 / s)} s` : `${number(s)} s`);

function values(e: Exposure): string {
  return [
    e.iso ? `ISO ${number(e.iso)}` : '',
    e.seconds ? time(e.seconds) : '',
    e.aperture ? `Blende ${number(e.aperture)}` : '',
    e.bias ? `Korrektur ${e.bias > 0 ? '+' : '−'}${number(Math.abs(e.bias))}` : '',
    e.flash ? 'mit Blitz' : '',
  ]
    .filter(Boolean)
    .join(' · ');
}

/** The ISO value the same picture would need with 1/100 s. */
function calmIso(e: Exposure): number | null {
  if (!e.iso || !e.seconds || e.flash) return null;
  return Math.max(100, e.iso * (e.seconds / (1 / 100)));
}

function verdict(e: Exposure): { text: string; tone: 'success' | 'warning' } {
  if (!e.iso || e.iso < NOISY) return { text: 'Wenig Rauschen.', tone: 'success' };
  const how = e.iso >= VERY_NOISY ? 'Das Foto rauscht stark' : 'Das Foto rauscht sichtbar';
  const calm = calmIso(e);
  if (calm && calm < e.iso / 1.5) {
    return {
      text: `${how}, weil ${time(e.seconds!)} zu wenig Licht hereinlässt. Mit 1/100 s käme die Kamera mit etwa ISO ${number(Math.round(calm / 50) * 50)} aus.`,
      tone: 'warning',
    };
  }
  return { text: `${how}: Es ist zu dunkel. Mehr Licht direkt auf die Gäste richten oder den Blitz benutzen.`, tone: 'warning' };
}

/** The section, hidden until a camera on USB is there. `update` keeps it current. */
export function photoQuality(): { el: HTMLElement; update: (cam: CameraInfo) => void } {
  const last = h('p', { class: 'font-medium tabular-nums' });
  const opinion = statusLine('p');
  const hint = statusLine('p');
  const pictures = h('div', { class: 'grid gap-3 sm:grid-cols-2 empty:hidden' });
  let brightness: HTMLElement | null = null;
  let aperture: HTMLElement | null = null;
  let shot: Exposure | null = null;

  const mode = () => options()?.camera_light ?? 'auto';
  const paintShot = () => {
    last.textContent = shot ? `Letztes Foto: ${values(shot)}` : 'Noch kein Foto seit dem Anstecken der Kamera.';
    const v = shot ? verdict(shot) : null;
    opinion.show(v?.text ?? '', v?.tone);
  };
  const paintBrightness = () => {
    brightness?.remove();
    aperture?.remove();
    if (mode() === 'camera') return;
    aperture = choice<Options['camera_aperture']>(
      'Blende',
      'Je weiter offen, desto mehr Licht, aber desto schmaler der Bereich, der scharf ist.',
      options()?.camera_aperture ?? '28',
      [
        { value: 'open', label: 'Ganz offen', hint: 'Am wenigsten Rauschen. Für einzelne Gäste, die stillhalten.' },
        { value: '28', label: 'Blende 2,8', hint: 'Empfohlen. Scharf auch, wenn Gäste vor und zurück schwanken.' },
        { value: '40', label: 'Blende 4', hint: 'Für Gruppen in zwei Reihen. Braucht mehr Licht.' },
      ],
      (v) => saveOptions({ camera_aperture: v }),
      'sm:grid-cols-3',
    );
    settings.append(aperture);
    brightness = optStepper(
      'camera_brightness',
      'Helligkeit',
      'Heller, wenn Gäste vor einem hellen Hintergrund zu dunkel werden.',
      [-3, -2, -1, 0, 1, 2, 3, 4, 5, 6],
      (n) => (n === 0 ? 'normal' : `${n > 0 ? '+' : '−'}${number(Math.abs(n) / 3)}`),
    );
    settings.append(brightness);
  };

  const test = h('button', { type: 'button', class: cls.ghost }, ...label('Probefoto machen', 'camera')) as HTMLButtonElement;
  const found = h('p', { class: cls.muted + ' empty:hidden', role: 'status' });
  const failed = statusLine('p');
  failed.hidden = true;
  test.addEventListener('click', () =>
    void busy(test, async () => {
      failed.hidden = true;
      try {
        const photo = await api.testPhoto();
        shot = photo.shot;
        paintShot();
        pictures.replaceChildren(...figures(photo));
        found.textContent = finding(photo);
      } catch (e) {
        failed.hidden = false;
        failed.show(e instanceof Error ? e.message : 'Kein Foto', 'error');
      }
    }),
  );

  const modes = choice<LightMode>(
    'Belichtung',
    'Zeit und Blende stehen fest, nur die ISO passt sich an. Am besten steht das Moduswahlrad der Kamera auf M.',
    mode(),
    [
      { value: 'auto', label: 'Automatisch', hint: 'Empfohlen. 1/200 s, solange das Licht reicht: scharf, auch wenn Gäste sich bewegen.' },
      { value: 'quiet', label: 'Wenig Rauschen', hint: 'Immer 1/50 s. Für dunkle Räume, Gäste müssen stillhalten.' },
      { value: 'motion', label: 'Viel Bewegung', hint: 'Immer 1/400 s. Für Tanzende und Sprünge, braucht viel Licht.' },
      { value: 'camera', label: 'Wie an der Kamera', hint: 'Die Fotobox stellt an der Kamera nichts ein. Richtig bei Blitzanlagen.' },
    ],
    async (v) => {
      const ok = await saveOptions({ camera_light: v });
      if (ok) {
        paintShot();
        paintBrightness();
      }
      return ok;
    },
    'sm:grid-cols-2 xl:grid-cols-4',
  );
  const settings = rows(
    modes,
    optToggle(
      'bright_faces',
      'Dunkle Gesichter aufhellen',
      'Sucht die Gesichter im fertigen Foto, hellt es passend auf und merkt sich das für das nächste. Alles bleibt auf der Box.',
    ),
  );
  paintBrightness();

  const el = section(
    'Bildqualität',
    '',
    h('div', { class: 'space-y-2' }, last, opinion, hint),
    h('div', { class: 'mt-3 border-y border-slate-700/70 py-3' }, settings),
    h('div', { class: 'mt-4 space-y-4' }, test, failed, found, pictures),
  );
  el.hidden = true;

  return {
    el,
    update: (cam) => {
      el.hidden = cam.info.backend !== 'gphoto2';
      if (JSON.stringify(cam.shot) !== JSON.stringify(shot)) {
        shot = cam.shot;
        paintShot();
      } else if (!last.textContent) paintShot();
      const text = cam.info.hint ?? '';
      if (hint.textContent !== text) hint.show(text, 'warning');
      hint.hidden = !text;
    },
  };
}

function finding(photo: TestPhoto): string {
  if (photo.faces === null) return '';
  const who = photo.faces === 0 ? 'Kein Gesicht gefunden' : photo.faces === 1 ? '1 Gesicht gefunden' : `${photo.faces} Gesichter gefunden`;
  const what = photo.brighter > 0 ? `Foto um ${number(photo.brighter)} Stufen aufgehellt` : 'die Helligkeit passt';
  return `${who}, ${what}.`;
}

function figures(photo: TestPhoto): HTMLElement[] {
  return (
    [
      [photo.whole, 'Das ganze Foto'],
      [photo.detail, 'Die Mitte in voller Größe: Hier zeigt sich das Rauschen.'],
    ] as const
  ).map(([src, text]) =>
    h(
      'figure',
      {},
      h('img', { src, alt: text, class: 'w-full aspect-3/2 rounded-xl object-cover' }),
      h('figcaption', { class: cls.muted + ' mt-1.5 text-pretty' }, text),
    ),
  );
}
