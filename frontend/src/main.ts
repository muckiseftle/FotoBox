import './style.css';
import { registerSW } from 'virtual:pwa-register';
import { api, setGuardEvent } from './api';
import { leave } from './lifecycle';
import { watchAdminLock } from './lock';
import { loadOptions } from './options';
import { initKeyboard } from './osk';
import { initPointer } from './pointer';
import { applyTheme } from './theme';
import { setEventLang } from './i18n';
import { setAdminEvent } from './ui';
import { renderAdmin } from './views/admin';
import { renderCapture } from './views/capture';
import { renderChroma } from './views/chroma';
import { renderCollage } from './views/collage';
import { renderDesign } from './views/design';
import { renderDevices } from './views/devices';
import { renderDisplay } from './views/display';
import { renderEvents } from './views/events';
import { renderExport } from './views/export';
import { renderGallery } from './views/gallery';
import { renderKiosk } from './views/kiosk';
import { renderLogin } from './views/login';
import { renderMail } from './views/mail';
import { renderNetwork } from './views/network';
import { renderPrint } from './views/print';
import { renderSecurity } from './views/security';
import { renderSetup } from './views/setup';
import { renderShare } from './views/share';
import { renderSystem } from './views/system';
import { renderTimes } from './views/times';

registerSW({ immediate: true });

const app = document.getElementById('app');
if (!app) throw new Error('#app missing');

type View = (app: HTMLElement) => void | Promise<void>;

/** Settings of the chosen event: only reachable once an event is chosen. */
const eventRoutes: Record<string, View> = {
  '/capture': renderCapture,
  '/design': renderDesign,
  '/collage': renderCollage,
  '/chroma': renderChroma,
  '/share': renderShare,
  '/print': renderPrint,
  '/display': renderDisplay,
  '/times': renderTimes,
};

/** The box itself, whatever event is running. */
const boxRoutes: Record<string, View> = {
  '/admin': renderAdmin,
  '/events': renderEvents,
  '/network': renderNetwork,
  '/devices': renderDevices,
  '/mail': renderMail,
  '/security': renderSecurity,
  '/system': renderSystem,
};

/** Addresses from before the settings were regrouped. */
const moved: Record<string, string> = {
  '/camera': '/devices',
  '/general': '/security',
  '/settings': '/display',
  '/kiosk-settings': '/display',
};

let run = 0;

async function route(): Promise<void> {
  const mine = ++run;
  leave();
  const hash = location.hash.replace(/^#/, '') || '/';
  if (moved[hash]) {
    location.replace('#' + moved[hash]);
    return;
  }

  // Force first-run setup until it has been completed.
  try {
    const setup = await api.setupStatus();
    if (mine !== run) return;
    if (!setup.complete && hash !== '/setup') {
      location.hash = '#/setup';
      return;
    }
    // Setup runs exactly once; afterwards „Bedienung & Schutz“ changes the password.
    if (setup.complete && hash === '/setup') {
      location.hash = '#/security';
      return;
    }
  } catch {
    // Backend unreachable — fall through so the view can show an error.
  }

  const exportOf = /^\/export\/([0-9A-Z]{26})$/i.exec(hash)?.[1];
  const view = eventRoutes[hash] ?? boxRoutes[hash];
  await Promise.all([
    applyTheme(),
    loadOptions()
      .then((o) => setEventLang(o.language))
      .catch(() => {}),
  ]);
  if (mine !== run) return;

  if (view || exportOf) {
    const authed = await api
      .authStatus()
      .then((a) => a.authenticated)
      .catch(() => false);
    if (mine !== run) return;
    if (!authed) return renderLogin(app!, () => void route());

    const current = await api.currentEvent().catch(() => null);
    if (mine !== run) return;
    setAdminEvent(current);
    setGuardEvent(current?.event.ulid ?? '');
    watchAdminLock(() => void route());
    if (eventRoutes[hash] && current?.confirm_needed) {
      location.hash = '#/events';
      return;
    }
    if (exportOf) return void renderExport(app!, exportOf);
    // Admin sessions see the private options too; the first load may have been
    // before the login.
    await loadOptions().catch(() => {});
    if (mine !== run) return;
    window.scrollTo(0, 0);
    return void view!(app!);
  }

  setGuardEvent('');
  if (hash === '/gallery') return void renderGallery(app!);
  if (hash === '/setup') return void renderSetup(app!);
  return void renderKiosk(app!);
}

initPointer();
initKeyboard();
window.addEventListener('hashchange', () => void route());
void route();
