// On-screen keyboard for the booth itself. A folded convertible has no
// keyboard any more, and the kiosk session has no system one – so the app
// brings its own. It only ever appears on the box (localhost): phones and
// laptops that open the admin over the network have their own keyboards.
//
// Modes (Admin → Bedienung & Schutz):
//   auto  shows up when a field is touched, hides when a real key is pressed
//   on    shows up with every field
//   off   never

import { onBoothDevice } from './api';
import { options } from './options';
import { h, icon, type IconName } from './ui';

type Field = HTMLInputElement | HTMLTextAreaElement;

const LETTERS = ['1234567890ß', 'qwertzuiopü', 'asdfghjklöä', 'yxcvbnm,.-'];
const SYMBOLS = ['1234567890\\', '!"§$%&/()=?', '@€#*+~\'<>|^', '_;:[]{}´°'];

const TEXT_TYPES = ['text', 'password', 'email', 'search', 'url', 'tel', 'number'];

let field: Field | null = null;
let panel: HTMLElement | null = null;
let shift = false;
let symbols = false;
/** Fingers are in use (true) – until somebody types on a real keyboard. */
let touch = navigator.maxTouchPoints > 0;
let dirty = false;
/** Small button to bring the keyboard back while a field has the focus. */
let opener: HTMLElement | null = null;

const mode = () => (onBoothDevice() ? (options()?.keyboard_mode ?? 'auto') : 'off');

function editable(el: EventTarget | null): el is Field {
  return (
    (el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && TEXT_TYPES.includes(el.type))) &&
    !el.disabled &&
    !el.readOnly
  );
}

/** Listen for fields being focused; call once at start-up. */
export function initKeyboard(): void {
  if (!onBoothDevice()) return;
  document.addEventListener(
    'pointerdown',
    (e) => {
      // Some systems report the touchscreen as a mouse, so a "mouse" proves
      // nothing on a device that can be touched.
      if (e.pointerType !== 'mouse') touch = true;
      // Touching a field that already has the focus brings the keyboard back.
      if (editable(e.target) && e.target === document.activeElement) maybeOpen(e.target);
    },
    true,
  );
  document.addEventListener('focusin', (e) => {
    if (editable(e.target)) maybeOpen(e.target);
  });
  document.addEventListener('focusout', (e) => {
    setTimeout(() => {
      if (!editable(document.activeElement)) hideOpener();
    }, 80);
    if (e.target !== field) return;
    commit();
    // Focus often just moves on to the next field: decide after that.
    setTimeout(() => {
      if (!editable(document.activeElement)) close();
    }, 80);
  });
  document.addEventListener(
    'keydown',
    (e) => {
      if (!e.isTrusted || ['Shift', 'Control', 'Alt', 'Meta'].includes(e.key)) return;
      touch = false;
      if (mode() === 'auto' && panel) {
        close();
        if (editable(document.activeElement)) showOpener();
      }
    },
    true,
  );
  // A field that vanishes with its page never reports focusout.
  window.addEventListener('hashchange', () => {
    if (!field?.isConnected) close();
    if (!editable(document.activeElement)) hideOpener();
  });
}

function maybeOpen(el: Field): void {
  const m = mode();
  if (m === 'off') return;
  if (m === 'auto' && !touch) return showOpener();
  open(el);
}

function showOpener(): void {
  if (opener?.isConnected || mode() === 'off') return;
  opener = h(
    'button',
    {
      type: 'button',
      tabindex: '-1',
      class:
        'fixed z-[65] left-[max(1rem,env(safe-area-inset-left))] bottom-[max(1rem,env(safe-area-inset-bottom))] ' +
        'inline-flex items-center gap-2 rounded-full bg-slate-700 text-slate-100 px-5 min-h-12 font-medium ' +
        'shadow-[0_8px_30px_rgb(0_0_0/0.45)]',
    },
    icon('keyboard', 22),
    'Tastatur',
  );
  opener.addEventListener('pointerdown', (e) => e.preventDefault()); // keep the focus in the field
  opener.addEventListener('click', () => {
    touch = true;
    openKeyboard();
  });
  document.body.append(opener);
}

function hideOpener(): void {
  opener?.remove();
  opener = null;
}

/** Open for the focused (or first) field – for the „Tastatur“ button. */
export function openKeyboard(): void {
  const el = editable(document.activeElement)
    ? document.activeElement
    : [...document.querySelectorAll<Field>('input, textarea')].find((f) => editable(f) && f.offsetParent);
  if (!el) return;
  el.focus();
  open(el);
}

export function keyboardAvailable(): boolean {
  return onBoothDevice() && mode() !== 'off';
}

function open(el: Field): void {
  hideOpener();
  if (field && field !== el) commit();
  field = el;
  shift = el.type === 'text' && el.value === '' && el.autocapitalize !== 'none' && el.spellcheck;
  symbols = false;
  if (!panel) {
    panel = h('div', {
      role: 'group',
      'aria-label': 'Bildschirmtastatur',
      class:
        'house fixed inset-x-0 bottom-0 z-[70] bg-slate-950 border-t border-slate-700 select-none touch-manipulation ' +
        'px-[max(0.5rem,env(safe-area-inset-left))] pt-2 pb-[max(0.5rem,env(safe-area-inset-bottom))] animate-sheet-in',
      'data-osk': true,
    });
    // Never take the focus away from the field.
    panel.addEventListener('pointerdown', (e) => e.preventDefault());
    panel.addEventListener('mousedown', (e) => e.preventDefault());
    document.body.append(panel);
  }
  draw();
  document.documentElement.style.setProperty('--osk-h', `${panel.offsetHeight}px`);
  requestAnimationFrame(() => el.scrollIntoView({ block: 'center' }));
}

function close(): void {
  commit();
  field = null;
  panel?.remove();
  panel = null;
  document.documentElement.style.removeProperty('--osk-h');
}

/** The browser only fires `change` for real typing. */
function commit(): void {
  if (!dirty || !field) return;
  dirty = false;
  field.dispatchEvent(new Event('change', { bubbles: true }));
}

function edit(text: string, back = false): void {
  const el = field;
  if (!el) return;
  const start = el.selectionStart;
  const end = el.selectionEnd;
  let next: string;
  let caret: number | null = null;
  if (start === null || end === null) {
    // number / email inputs do not expose a caret: work at the end.
    next = back ? el.value.slice(0, -1) : el.value + text;
  } else {
    const from = back && start === end ? Math.max(0, start - 1) : start;
    next = el.value.slice(0, from) + text + el.value.slice(end);
    caret = from + text.length;
  }
  if (el.maxLength >= 0 && next.length > el.maxLength && !back) return;
  el.value = next;
  if (caret !== null) el.setSelectionRange(caret, caret);
  dirty = true;
  el.dispatchEvent(new InputEvent('input', { bubbles: true, data: text, inputType: back ? 'deleteContentBackward' : 'insertText' }));
}

function move(dir: 1 | -1): void {
  const el = field;
  if (!el || el.selectionStart === null) return;
  const p = Math.min(el.value.length, Math.max(0, el.selectionStart + dir));
  el.setSelectionRange(p, p);
}

function enter(): void {
  const el = field;
  if (!el) return;
  if (el instanceof HTMLTextAreaElement) return edit('\n');
  commit();
  if (el.form) {
    el.form.requestSubmit();
    // Wrong password: stay open for the next try. Otherwise the page changes.
  } else el.blur();
}

function key(
  content: string | IconName,
  opts: { icon?: boolean; name?: string; grow?: number; strong?: boolean; on?: boolean; repeat?: boolean },
  act: () => void,
): HTMLElement {
  const b = h(
    'button',
    {
      type: 'button',
      tabindex: '-1',
      'aria-label': opts.name ?? false,
      'aria-pressed': opts.on === undefined ? false : String(opts.on),
      style: `flex:${opts.grow ?? 1} 1 0`,
      class:
        'grid place-items-center min-w-0 h-[clamp(2.75rem,7.2dvh,3.75rem)] rounded-xl text-xl font-medium ' +
        'active:bg-brand active:text-on-brand ' +
        (opts.strong ? 'bg-brand text-on-brand' : opts.on ? 'bg-slate-100 text-slate-950' : opts.icon || content.length > 1 ? 'bg-slate-700' : 'bg-slate-800'),
    },
    opts.icon ? icon(content as IconName, 22) : content,
  );
  // React on touch-down: feels immediate and never misses a quick tap.
  let hold: number | undefined;
  const stop = () => {
    clearTimeout(hold);
    clearInterval(hold);
  };
  b.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    act();
    if (opts.repeat) {
      hold = window.setTimeout(() => {
        hold = window.setInterval(act, 60);
      }, 400);
    }
  });
  for (const ev of ['pointerup', 'pointerleave', 'pointercancel']) b.addEventListener(ev, stop);
  // Assistive tech clicks without a pointer.
  b.addEventListener('click', (e) => {
    if (e.detail === 0) act();
  });
  return b;
}

function draw(): void {
  if (!panel) return;
  const redraw = (f: () => void) => () => {
    f();
    draw();
  };
  const char = (c: string) => {
    const shown = shift && !symbols ? (c === 'ß' ? 'ẞ' : c.toLocaleUpperCase('de')) : c;
    return key(shown, {}, () => {
      edit(shown);
      if (shift) {
        shift = false;
        draw();
      }
    });
  };
  const line = (...keys: HTMLElement[]) => h('div', { class: 'flex gap-1.5' }, ...keys);
  const set = symbols ? SYMBOLS : LETTERS;
  const email = field?.type === 'email';
  panel.replaceChildren(
    h(
      'div',
      { class: 'mx-auto max-w-5xl flex flex-col gap-1.5' },
      line(...[...set[0]!].map(char), key('backspace', { icon: true, name: 'Löschen', grow: 1.6, repeat: true }, () => edit('', true))),
      line(...[...set[1]!].map(char)),
      line(...[...set[2]!].map(char)),
      line(
        key('shift', { icon: true, name: 'Umschalten', grow: 1.6, on: shift }, redraw(() => (shift = !shift))),
        ...[...set[3]!].map(char),
        key('enter', { icon: true, name: 'Fertig', grow: 1.8, strong: true }, enter),
      ),
      line(
        key(symbols ? 'ABC' : '?123', { grow: 1.6, name: symbols ? 'Buchstaben' : 'Zeichen' }, redraw(() => (symbols = !symbols))),
        key('@', {}, () => edit('@')),
        key(email ? '.de' : 'Leerzeichen', { grow: email ? 1.4 : 6 }, () => edit(email ? '.de' : ' ')),
        ...(email ? [key('.com', { grow: 1.4 }, () => edit('.com'))] : []),
        key('back', { icon: true, name: 'Nach links', repeat: true }, () => move(-1)),
        key('chevron', { icon: true, name: 'Nach rechts', repeat: true }, () => move(1)),
        key('keyboardHide', { icon: true, name: 'Tastatur ausblenden', grow: 1.6 }, () => {
          touch = false;
          close();
          showOpener();
        }),
      ),
    ),
  );
}
