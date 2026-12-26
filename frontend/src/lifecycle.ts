// Clean-up when a view goes away: timers, listeners, open streams.
//
// The router calls `leave()` before every render, and a view that renders
// itself again calls it too – so nothing of the old screen keeps running.

let tasks: (() => void)[] = [];

/** Run `fn` once when the current view is left or rendered again. */
export function onLeave(fn: () => void): void {
  tasks.push(fn);
}

export function leave(): void {
  const list = tasks;
  tasks = [];
  for (const fn of list) {
    try {
      fn();
    } catch {
      /* one broken clean-up must not keep the others from running */
    }
  }
}

/** `setInterval` that ends with the view. */
export function every(ms: number, fn: () => void): number {
  const id = window.setInterval(fn, ms);
  onLeave(() => clearInterval(id));
  return id;
}

/** Render the current address again (after switching the event, …). */
export function reload(): void {
  window.dispatchEvent(new HashChangeEvent('hashchange'));
}
