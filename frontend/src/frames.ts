// Photo frames drawn in the browser: a transparent PNG with the title of the
// event in its colours, laid over every photo by the server. The photo is
// cropped to the frame's format.
//
// Borderless printing swallows about 3 % at every edge, so lines and texts keep
// a distance of at least 5 %.

import { onColor } from './theme';

export type FrameStyle = 'band' | 'paper' | 'corner' | 'line';
export type FrameFormat = '3:2' | '4:3' | '16:9' | '1:1';

export interface FrameSpec {
  style: FrameStyle;
  format: FrameFormat;
  title: string;
  subtitle: string;
  primary: string;
  background: string;
}

const DISPLAY = '"Bricolage Grotesque", sans-serif';
const TEXT = '"Instrument Sans", sans-serif';
const WIDTH = 2400;

export function frameSize(format: FrameFormat): [number, number] {
  const [a, b] = format.split(':').map(Number) as [number, number];
  return [WIDTH, Math.round((WIDTH * b) / a)];
}

/** The largest size up to `max` at which `text` fits into `width`. */
function fit(c: CanvasRenderingContext2D, text: string, weight: number, family: string, max: number, width: number): number {
  let size = max;
  for (; size > 24; size -= 4) {
    c.font = `${weight} ${size}px ${family}`;
    if (c.measureText(text).width <= width) break;
  }
  return size;
}

export async function drawFrame(canvas: HTMLCanvasElement, f: FrameSpec): Promise<void> {
  // The canvas does not wait for web fonts by itself.
  await Promise.all([document.fonts.load(`800 100px ${DISPLAY}`), document.fonts.load(`500 60px ${TEXT}`)]).catch(() => {});
  const [w, ht] = frameSize(f.format);
  canvas.width = w;
  canvas.height = ht;
  const c = canvas.getContext('2d');
  if (!c) return;
  c.clearRect(0, 0, w, ht);
  c.textBaseline = 'alphabetic';
  const m = w * 0.055; // margin

  if (f.style === 'band') {
    const bh = ht * 0.2;
    c.fillStyle = f.background;
    c.fillRect(0, ht - bh, w, bh);
    c.fillStyle = f.primary;
    c.fillRect(0, ht - bh, w, ht * 0.012);
    // The middle of what printing leaves of the band.
    const mid = ht - bh / 2 - ht * 0.012;
    c.fillStyle = onColor(f.background);
    const subW = f.subtitle ? w * 0.3 : 0;
    const size = fit(c, f.title, 800, DISPLAY, bh * 0.42, w - 2 * m - subW);
    c.fillText(f.title, m, mid + size * 0.34);
    if (f.subtitle) {
      const s = fit(c, f.subtitle, 500, TEXT, bh * 0.24, subW - m / 2);
      c.textAlign = 'right';
      c.fillText(f.subtitle, w - m, mid + s * 0.34);
      c.textAlign = 'left';
    }
  } else if (f.style === 'paper') {
    // White photo paper with a wide lower edge, like an instant photo.
    const e = w * 0.05;
    const low = ht * 0.2;
    c.fillStyle = '#ffffff';
    c.fillRect(0, 0, w, e);
    c.fillRect(0, 0, e, ht);
    c.fillRect(w - e, 0, e, ht);
    c.fillRect(0, ht - low, w, low);
    c.fillStyle = '#17131f';
    c.textAlign = 'center';
    const two = !!f.subtitle;
    const size = fit(c, f.title, 800, DISPLAY, low * (two ? 0.36 : 0.44), w - 4 * m);
    c.fillText(f.title, w / 2, ht - low * (two ? 0.58 : 0.55) + size * (two ? 0.1 : 0.34));
    if (two) {
      fit(c, f.subtitle, 500, TEXT, low * 0.18, w - 4 * m);
      c.fillText(f.subtitle, w / 2, ht - low * 0.28);
    }
    c.textAlign = 'left';
  } else if (f.style === 'corner') {
    // A label in the lower left corner; leaves the most of the photo free.
    const size = fit(c, f.title, 800, DISPLAY, ht * 0.075, w * 0.6);
    const tw = c.measureText(f.title).width;
    let sw = 0;
    let s = 0;
    if (f.subtitle) {
      s = fit(c, f.subtitle, 500, TEXT, ht * 0.036, w * 0.6);
      sw = c.measureText(f.subtitle).width;
    }
    const pad = ht * 0.034;
    const bw = Math.max(tw, sw) + 2 * pad;
    const bh = size + (s ? s * 1.5 : 0) + 1.6 * pad;
    const x = m;
    const y = ht - m - bh;
    c.fillStyle = f.primary;
    c.beginPath();
    c.roundRect(x, y, bw, bh, ht * 0.018);
    c.fill();
    c.fillStyle = onColor(f.primary);
    c.font = `800 ${size}px ${DISPLAY}`;
    c.fillText(f.title, x + pad, y + 0.8 * pad + size * 0.82);
    if (s) {
      c.font = `500 ${s}px ${TEXT}`;
      c.fillText(f.subtitle, x + pad, y + bh - pad * 0.95);
    }
  } else {
    // A fine line all around, broken by the title at the bottom.
    const l = Math.round(w * 0.005);
    const i = w * 0.045;
    const size = fit(c, f.title, 700, DISPLAY, ht * 0.06, w * 0.55);
    const text = f.subtitle ? `${f.title}   ` : f.title;
    c.font = `700 ${size}px ${DISPLAY}`;
    const tw = c.measureText(text).width;
    c.font = `500 ${size * 0.6}px ${TEXT}`;
    const sw = f.subtitle ? c.measureText(f.subtitle).width : 0;
    const half = (tw + sw) / 2 + size * 0.6;
    c.shadowColor = 'rgba(0,0,0,0.45)';
    c.shadowBlur = size * 0.3;
    c.strokeStyle = f.primary;
    c.lineWidth = l;
    c.beginPath();
    c.moveTo(w / 2 - half, ht - i);
    c.lineTo(i, ht - i);
    c.lineTo(i, i);
    c.lineTo(w - i, i);
    c.lineTo(w - i, ht - i);
    c.lineTo(w / 2 + half, ht - i);
    c.stroke();
    c.fillStyle = '#ffffff';
    const x = w / 2 - (tw + sw) / 2;
    c.font = `700 ${size}px ${DISPLAY}`;
    c.fillText(text, x, ht - i + size * 0.12);
    if (sw) {
      c.font = `500 ${size * 0.6}px ${TEXT}`;
      c.fillText(f.subtitle, x + tw, ht - i + size * 0.12);
    }
    c.shadowBlur = 0;
    c.shadowColor = 'transparent';
  }
}

export function frameBlob(canvas: HTMLCanvasElement): Promise<Blob> {
  return new Promise((ok, no) => canvas.toBlob((b) => (b ? ok(b) : no(new Error('Rahmen konnte nicht erstellt werden'))), 'image/png'));
}
