// The admin locks itself: whoever walks away from the box leaves no open
// settings behind for the guests (Admin → Bedienung & Schutz).

import { api, onBoothDevice } from './api';
import { onLeave } from './lifecycle';
import { options } from './options';
import { toast } from './ui';

const WARN = 20; // seconds

let last = Date.now();
for (const ev of ['pointerdown', 'keydown', 'wheel', 'input']) {
  window.addEventListener(ev, () => (last = Date.now()), { passive: true, capture: true });
}

/** Watch for inactivity while an admin page is open. */
export function watchAdminLock(onLocked: () => void): void {
  last = Date.now();
  let warned = false;
  const id = window.setInterval(() => {
    const minutes = options()?.admin_lock_minutes ?? 0;
    if (minutes <= 0) return;
    const left = minutes * 60 - (Date.now() - last) / 1000;
    if (left <= 0) {
      clearInterval(id);
      void api
        .logout()
        .catch(() => {})
        .finally(() => {
          toast('');
          if (onBoothDevice()) location.hash = '#/';
          else onLocked();
        });
    } else if (left <= WARN && !warned) {
      warned = true;
      toast(`Wird in ${WARN} Sekunden gesperrt – zum Weitermachen tippen.`, 'warning', WARN * 1000);
    } else if (left > WARN && warned) {
      warned = false;
      toast('Weiter geht’s.', 'info', 1200);
    }
  }, 1000);
  onLeave(() => clearInterval(id));
}
