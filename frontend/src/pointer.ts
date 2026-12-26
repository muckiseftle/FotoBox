// The mouse pointer on the box: guests use the touch screen, so it stays out
// of the picture until someone really moves the mouse or the touchpad
// (Admin → Bedienung & Schutz).

import { onBoothDevice } from './api';
import { options } from './options';

const FALLBACK = 3; // seconds, until the settings are loaded

let timer: number | undefined;
let x: number | undefined;
let y: number | undefined;

const seconds = () => options()?.pointer_hide_seconds ?? FALLBACK;
const root = document.documentElement;

function hide(): void {
  clearTimeout(timer);
  root.dataset.pointer = seconds() > 0 ? 'hidden' : 'shown';
}

function show(): void {
  clearTimeout(timer);
  root.dataset.pointer = 'shown';
  if (seconds() > 0) timer = window.setTimeout(hide, seconds() * 1000);
}

/** Apply a changed setting right away. */
export function refreshPointer(): void {
  if (!onBoothDevice()) return;
  if (root.dataset.pointer === 'hidden') hide();
  else show();
}

export function initPointer(): void {
  if (!onBoothDevice()) return;
  hide();
  const listen = { passive: true, capture: true };
  window.addEventListener(
    'pointermove',
    (e) => {
      if (e.pointerType !== 'mouse') return;
      // The browser also reports a "move" when only the page below a resting
      // pointer changed. Only a new position counts.
      const moved = x !== undefined && (e.screenX !== x || e.screenY !== y);
      x = e.screenX;
      y = e.screenY;
      if (moved) show();
    },
    listen,
  );
  window.addEventListener('pointerdown', (e) => (e.pointerType === 'mouse' ? show() : hide()), listen);
  window.addEventListener('wheel', show, listen);
}
