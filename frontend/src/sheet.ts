// A dialog over a guest screen (AirDrop, e-mail): closes with Escape, the
// close button or a tap beside it, and by itself when nobody touches it.

import { h, cls, icon, type IconName } from './ui';
import { t } from './i18n';

export interface Sheet {
  el: HTMLElement;
  close: () => void;
  /** Close in `s` seconds unless something happens (0 = stay open). */
  keep: (s: number) => void;
}

let count = 0;

export function openSheet(
  host: HTMLElement,
  opts: { title: string; icon: IconName; idle: number; wide?: boolean; onClose: () => void },
  ...content: (Node | string)[]
): Sheet {
  const id = `sheet-${++count}`;
  const before = document.activeElement as HTMLElement | null;
  let timer: number | undefined;
  let closed = false;

  const keep = (s: number) => {
    clearTimeout(timer);
    if (s > 0) timer = window.setTimeout(close, s * 1000);
  };
  const close = () => {
    if (closed) return;
    closed = true;
    clearTimeout(timer);
    document.removeEventListener('keydown', onKey, true);
    window.removeEventListener('hashchange', close);
    el.remove();
    if (before?.isConnected) before.focus({ preventScroll: true });
    opts.onClose();
  };
  const onKey = (e: KeyboardEvent) => {
    keep(opts.idle);
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
    } else if (e.key === 'Tab') {
      // Stay inside the dialog.
      const all = [...el.querySelectorAll<HTMLElement>('button, input, a[href]')].filter((x) => !(x as HTMLButtonElement).disabled && x.offsetParent);
      const first = all[0];
      const last = all[all.length - 1];
      if (e.shiftKey && document.activeElement === first) {
        e.preventDefault();
        last?.focus();
      } else if (!e.shiftKey && document.activeElement === last) {
        e.preventDefault();
        first?.focus();
      }
    }
  };

  const closeBtn = h(
    'button',
    { type: 'button', class: cls.ghost + ' px-3!', 'aria-label': t('close'), onclick: () => close() },
    icon('close', 20),
  );
  const el = h(
    'div',
    {
      role: 'dialog',
      'aria-modal': 'true',
      'aria-labelledby': id,
      class:
        'pointer-events-auto fixed inset-0 z-40 bg-black/70 grid place-items-center px-4 pt-4 ' +
        'pb-[calc(max(1rem,env(safe-area-inset-bottom))+var(--osk-h))] overflow-y-auto overscroll-contain animate-fade-in',
      onclick: (e: Event) => {
        if (e.target === e.currentTarget) close();
      },
      onpointerdown: () => keep(opts.idle),
      oninput: () => keep(opts.idle),
    },
    h(
      'div',
      { class: `w-full ${opts.wide ? 'max-w-3xl self-start sm:mt-[5dvh]' : 'max-w-lg'} space-y-5 rounded-[1.25rem] bg-bg text-ink p-6 shadow-2xl animate-dialog-in` },
      h(
        'div',
        { class: 'flex items-start justify-between gap-3' },
        h('h2', { id, class: 'flex items-center gap-3 font-display text-2xl font-bold' }, icon(opts.icon, 26), opts.title),
        closeBtn,
      ),
      ...content,
    ),
  );
  host.append(el);
  document.addEventListener('keydown', onKey, true);
  window.addEventListener('hashchange', close);
  closeBtn.focus({ preventScroll: true });
  keep(opts.idle);
  return { el, close, keep };
}

/** Numbered steps (1, 2, 3) in the accent colour. */
export function steps(...texts: string[]): HTMLElement {
  return h(
    'ol',
    { class: 'space-y-2.5' },
    ...texts.map((text, i) =>
      h(
        'li',
        { class: 'flex gap-3' },
        h(
          'span',
          { class: 'grid place-items-center size-7 shrink-0 rounded-full bg-brand text-on-brand text-sm font-bold tabular-nums' },
          String(i + 1),
        ),
        h('span', { class: 'text-pretty pt-0.5' }, text),
      ),
    ),
  );
}
