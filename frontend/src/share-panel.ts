// Photo to the phone: always exactly ONE code on screen.
//
// With the booth's guest WiFi the WiFi code comes first; once a phone has
// joined (or the guest says it already has), the same spot fades to the photo
// code. Without the guest WiFi it is the photo code alone.

import { api, shareReachable, type HotspotInfo, type Photo } from './api';
import { t } from './i18n';
import { onLeave } from './lifecycle';
import { steps } from './sheet';
import { h, icon, statusLine } from './ui';

export function wifiReady(hs: HotspotInfo | null): boolean {
  return !!hs && hs.enabled && (hs.state === 'active' || hs.state === 'manual');
}

/** `follow`: watch for the phone joining (only right after the photo). */
export function sharePanel(photo: Photo, hs: HotspotInfo | null, follow: boolean): HTMLElement {
  const box = h('div', { class: 'flex flex-wrap items-center gap-5', 'aria-live': 'polite' });
  const show = (...children: (Node | string)[]) => {
    box.replaceChildren(...children);
    for (const el of Array.from(box.children)) el.classList.add('animate-fade-in');
  };
  const qr = (src: string, alt: string) =>
    h('img', { class: 'size-44 shrink-0 rounded-2xl bg-white', src, alt, width: 176, height: 176 });
  const text = (...children: (Node | string)[]) => h('div', { class: 'flex flex-col gap-2.5 min-w-0 flex-1 basis-52' }, ...children);
  const title = (s: string) => h('p', { class: 'font-display text-xl font-bold text-balance' }, s);
  const link = (s: string, onclick: () => void) =>
    h('button', { type: 'button', class: 'self-start min-h-11 text-left underline underline-offset-4 text-ink/85 hover:text-ink', onclick }, s);

  if (!wifiReady(hs) && !shareReachable()) {
    // No network the phone could use: say so instead of a dead code.
    show(
      icon('alert', 24, 'text-amber-300'),
      text(h('p', { class: 'font-semibold' }, t('shareOffline')), h('p', { class: 'text-sm text-ink/80 text-pretty' }, t('shareOfflineHint'))),
    );
    return box;
  }

  const photoStep = (paired: boolean, back: boolean) =>
    show(
      qr(api.qrUrl(photo.token), t('photoCodeAlt')),
      text(
        title(paired ? t('paired') : t('photoCodeTitle')),
        h('p', { class: 'text-ink/85 text-pretty' }, paired ? t('notOpened') : t('photoCodeHint')),
        back ? link(t('showWifiCode'), () => wifiStep()) : '',
      ),
    );
  if (!wifiReady(hs)) {
    photoStep(false, false);
    return box;
  }

  const auto = follow && hs!.state === 'active';
  const status = statusLine('p');
  const wifiStep = () => {
    if (auto) status.show(t('waitingPhone'));
    show(
      qr(api.hotspotQrUrl(hs!.ssid), `WLAN-QR-Code für ${hs!.ssid}`),
      text(
        title(t('wifiTitle')),
        steps(t('wifi1'), t('wifi2'), auto ? t('wifi3') : t('wifi3Manual')),
        auto ? status : '',
        link(auto ? t('alreadyIn') : t('nextPhotoCode'), () => photoStep(false, true)),
      ),
    );
  };
  wifiStep();

  // The booth sees phones join its own WiFi: switch to "connected" by itself.
  if (auto) {
    let seen = 0;
    let gone = false;
    onLeave(() => (gone = true));
    const watch = async () => {
      if (gone || !box.isConnected) return;
      try {
        const { devices } = await api.hotspotPairing(photo.token);
        if (devices > seen) {
          seen = devices;
          photoStep(true, true);
        }
      } catch {
        /* keep polling */
      }
      window.setTimeout(watch, 1000);
    };
    window.setTimeout(watch, 1000);
  }
  return box;
}
