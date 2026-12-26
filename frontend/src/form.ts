// Building blocks for settings pages. Everything is made for fingers first:
// rows as wide as the page, switches and steppers instead of tiny inputs.

import type { Options } from './api';
import { options, saveOptions } from './options';
import { h, cls, icon, type IconName } from './ui';

type Content = (Node | string)[];

let uid = 0;
const nextId = (p: string) => `${p}-${++uid}`;

/** A titled group of settings. */
export function section(title: string, text: string, ...content: Content): HTMLElement {
  return h(
    'section',
    { class: cls.card },
    title ? h('h2', { class: cls.h2 }, title) : '',
    text ? h('p', { class: cls.muted + ' mt-1 text-pretty max-w-2xl' }, text) : '',
    content.length ? h('div', { class: title || text ? 'mt-4' : '' }, ...content) : '',
  );
}

/** Rows of a section, separated by hairlines. */
export function rows(...content: Content): HTMLElement {
  return h('div', { class: 'divide-y divide-slate-700/70 -my-3' }, ...content);
}

function row(id: string, title: string, hint: string, control: HTMLElement, stack = false): HTMLElement {
  return h(
    'div',
    {
      class:
        'py-4 flex gap-x-6 gap-y-3 ' + (stack ? 'flex-col' : 'items-center justify-between max-sm:has-[[data-wide]]:flex-col max-sm:has-[[data-wide]]:items-start'),
    },
    h(
      'div',
      { class: 'min-w-0' },
      h('span', { id, class: 'block font-medium' }, title),
      hint ? h('span', { id: id + '-h', class: 'block ' + cls.muted + ' text-pretty' }, hint) : '',
    ),
    control,
  );
}

/** A labelled text input / select. */
export function field(text: string, input: HTMLElement, hint = ''): HTMLElement {
  return h(
    'label',
    { class: 'block' },
    h('span', { class: 'block text-sm font-medium text-slate-300 mb-1.5' }, text),
    input,
    hint ? h('span', { class: 'block mt-1.5 ' + cls.muted + ' text-pretty' }, hint) : '',
  );
}

/** On/off switch; `onChange` may return false to refuse (it flips back). */
export function toggle(
  title: string,
  hint: string,
  value: boolean,
  onChange: (on: boolean) => Promise<boolean | void> | boolean | void,
): HTMLElement {
  const id = nextId('t');
  const knob = h('span', {
    class: 'block size-6 rounded-full transition-[translate,background-color] duration-150 ease-out',
  });
  const btn = h(
    'button',
    {
      type: 'button',
      role: 'switch',
      'aria-labelledby': id,
      'aria-describedby': hint ? id + '-h' : false,
      class: 'shrink-0 w-14 h-8 p-1 rounded-full transition-[background-color] duration-150 ease-out',
    },
    knob,
  );
  const paint = () => {
    btn.setAttribute('aria-checked', String(value));
    btn.classList.toggle('bg-brand', value);
    btn.classList.toggle('bg-slate-600', !value);
    knob.style.translate = value ? '1.5rem 0' : '0 0';
    knob.style.backgroundColor = value ? 'var(--color-on-brand)' : 'var(--color-slate-100)';
  };
  const flip = async () => {
    value = !value;
    paint();
    if ((await onChange(value)) === false) {
      value = !value;
      paint();
    }
  };
  btn.addEventListener('click', () => void flip());
  paint();
  const el = row(id, title, hint, btn);
  // The whole row is the target, not just the small switch.
  el.classList.add('cursor-pointer');
  el.addEventListener('click', (e) => {
    if (!btn.contains(e.target as Node)) btn.click();
  });
  return el;
}

/** Pick one of a few values by tapping – or by − and +. */
export function stepper(
  title: string,
  hint: string,
  value: number,
  steps: number[],
  format: (n: number) => string,
  onChange: (n: number) => Promise<boolean | void> | void,
): HTMLElement {
  const id = nextId('n');
  const out = h('output', {
    class: 'min-w-24 text-center font-display text-lg font-semibold tabular-nums',
    'aria-labelledby': id,
    'aria-live': 'polite',
  });
  const mk = (name: IconName, text: string, dir: 1 | -1) =>
    h(
      'button',
      {
        type: 'button',
        'aria-label': `${title}: ${text}`,
        class: cls.ghost + ' size-12 px-0! py-0!',
        onclick: () => step(dir),
      },
      icon(name, 20),
    ) as HTMLButtonElement;
  const less = mk('minus', 'weniger', -1);
  const more = mk('plus', 'mehr', 1);
  let timer: number | undefined;
  const paint = () => {
    out.textContent = format(value);
    less.disabled = value <= steps[0]!;
    more.disabled = value >= steps[steps.length - 1]!;
  };
  const step = (dir: 1 | -1) => {
    // Values set elsewhere may lie between two steps.
    const next = dir > 0 ? steps.find((s) => s > value) : [...steps].reverse().find((s) => s < value);
    if (next === undefined) return;
    value = next;
    paint();
    clearTimeout(timer);
    // Several quick taps are one change.
    timer = window.setTimeout(() => void onChange(value), 350);
  };
  paint();
  return row(id, title, hint, h('div', { class: 'flex items-center gap-1 shrink-0', 'data-wide': true }, less, out, more));
}

export interface Choice<T extends string> {
  value: T;
  label: string;
  hint?: string;
  icon?: IconName;
  disabled?: boolean;
  /** Something to look at instead of / above the label. */
  art?: Node;
}

/** One of several options as large tiles (radio group). */
export function choice<T extends string>(
  title: string,
  hint: string,
  value: T,
  all: Choice<T>[],
  onChange: (v: T) => Promise<boolean | void> | void,
  grid = 'sm:grid-cols-3',
): HTMLElement {
  const name = nextId('c');
  const group = h('div', { class: 'grid gap-2 w-full ' + grid, role: 'radiogroup', 'aria-labelledby': name });
  for (const c of all) {
    const input = h('input', { type: 'radio', name, value: c.value, class: 'sr-only' }) as HTMLInputElement;
    input.checked = c.value === value;
    input.disabled = !!c.disabled;
    input.addEventListener('change', () => {
      const before = value;
      value = c.value;
      void (async () => {
        if ((await onChange(value)) === false) {
          value = before;
          for (const i of group.querySelectorAll('input')) i.checked = i.value === before;
        }
      })();
    });
    group.append(
      h(
        'label',
        {
          class:
            'relative flex flex-col gap-1 rounded-2xl border-2 border-slate-700 p-4 cursor-pointer ' +
            'transition-[border-color,background-color] duration-150 hover:border-slate-500 ' +
            'has-[:checked]:border-brand has-[:checked]:bg-brand/8 has-[:focus-visible]:outline-3 has-[:focus-visible]:outline-brand ' +
            'has-[:focus-visible]:outline-offset-2 has-[:disabled]:cursor-not-allowed has-[:disabled]:opacity-55',
        },
        input,
        c.art ?? '',
        h(
          'span',
          { class: 'flex items-center gap-2 font-medium' },
          c.icon ? icon(c.icon, 18) : '',
          c.label,
        ),
        c.hint ? h('span', { class: cls.muted + ' text-pretty' }, c.hint) : '',
      ),
    );
  }
  if (!title) {
    group.removeAttribute('aria-labelledby');
    return group;
  }
  return row(name, title, hint, group, true);
}

// ---- The same controls, bound to a setting ---------------------------------

type KeysOf<V> = { [K in keyof Options]-?: Options[K] extends V ? K : never }[keyof Options];

function current(): Options {
  const o = options();
  if (!o) throw new Error('options not loaded');
  return o;
}

export function optToggle(key: KeysOf<boolean>, title: string, hint = '', after?: (on: boolean) => void): HTMLElement {
  return toggle(title, hint, current()[key], async (on) => {
    const ok = await saveOptions({ [key]: on } as Partial<Options>);
    if (ok) after?.(on);
    return ok;
  });
}

export function optStepper(
  key: KeysOf<number>,
  title: string,
  hint: string,
  steps: number[],
  format: (n: number) => string,
): HTMLElement {
  return stepper(title, hint, current()[key], steps, format, (n) => saveOptions({ [key]: n } as Partial<Options>));
}

/** Seconds in words people use: "aus", "45 s", "2 min". */
export function seconds(zero: string): (n: number) => string {
  return (n) => (n === 0 ? zero : n < 60 || n % 60 ? `${n} s` : `${n / 60} min`);
}

/** A button that asks once more before it acts (no `confirm()`: that blocks
 *  the kiosk browser and looks foreign). */
export function confirmButton(
  text: string,
  question: string,
  iconName: IconName,
  act: () => Promise<void>,
  style = cls.ghost,
): HTMLElement {
  const wrap = h('div', { class: 'flex flex-wrap items-center gap-2' });
  const first = h('button', { type: 'button', class: style }, icon(iconName, 18), text);
  const reset = () => wrap.replaceChildren(first);
  first.addEventListener('click', () => {
    const yes = h('button', { type: 'button', class: cls.danger }, icon(iconName, 18), text) as HTMLButtonElement;
    yes.addEventListener('click', async () => {
      yes.disabled = true;
      await act();
      if (wrap.isConnected) reset();
    });
    wrap.replaceChildren(
      h('p', { class: 'w-full text-sm text-amber-300 text-pretty', role: 'alert' }, question),
      yes,
      h('button', { type: 'button', class: cls.ghost, onclick: reset }, 'Abbrechen'),
    );
    yes.focus();
  });
  reset();
  return wrap;
}

/** Password input with a button to show what was typed (needed when typing
 *  on the on-screen keyboard). */
export function passwordInput(attrs: Record<string, unknown>): { el: HTMLElement; input: HTMLInputElement } {
  const input = h('input', { type: 'password', class: cls.input + ' pr-14', ...attrs }) as HTMLInputElement;
  const btn = h(
    'button',
    {
      type: 'button',
      'aria-label': 'Passwort anzeigen',
      'aria-pressed': 'false',
      class:
        'absolute right-0.5 top-1/2 -translate-y-1/2 grid place-items-center size-11 rounded-xl text-slate-400 ' +
        'hover:text-slate-100 aria-pressed:text-brand transition-colors duration-150',
    },
    icon('eye', 20),
  );
  btn.addEventListener('pointerdown', (e) => e.preventDefault()); // keep the focus in the field
  btn.addEventListener('click', () => {
    const show = input.type === 'password';
    input.type = show ? 'text' : 'password';
    btn.setAttribute('aria-pressed', String(show));
  });
  return { el: h('div', { class: 'relative' }, input, btn), input };
}

/** A row that leads to where a value is set, showing what it is now. */
export function linkRow(title: string, value: string, href: string, hint = ''): HTMLElement {
  return h(
    'a',
    {
      href,
      class: 'group py-4 flex items-center justify-between gap-4 min-h-12 hover:text-white transition-colors duration-150',
    },
    h(
      'span',
      { class: 'min-w-0' },
      h('span', { class: 'block font-medium' }, title),
      hint ? h('span', { class: 'block ' + cls.muted + ' text-pretty' }, hint) : '',
    ),
    h(
      'span',
      { class: 'flex items-center gap-1.5 shrink-0 text-slate-300 tabular-nums group-hover:text-slate-100' },
      value,
      icon('chevron', 18),
    ),
  );
}
