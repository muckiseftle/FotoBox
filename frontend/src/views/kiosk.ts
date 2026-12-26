import { followPrint } from '../print-status';
import {
  api,
  COLLAGE_SHOTS,
  linkHost,
  onBoothDevice,
  setPublicHost,
  type AirdropStatus,
  type HotspotInfo,
  type Look,
  type Options,
  type Photo,
} from '../api';
import { openAirdrop } from '../airdrop-sheet';
import { getLang, resetLang, setLang, t } from '../i18n';
import { every, leave, onLeave, reload } from '../lifecycle';
import { LOOKS, lookFilter } from '../looks';
import { options } from '../options';
import { sharePanel } from '../share-panel';
import { openSheet } from '../sheet';
import { beep, shutterSound } from '../sounds';
import { eventTitle, theme } from '../theme';
import { h, clear, cls, icon, label, sleep, spinner, statusLine, type IconName } from '../ui';
import { eventGate } from './event-gate';

const FALLBACK: Partial<Options> = { countdown_seconds: 3, preview_mode: 'live', kiosk_result_seconds: 30, kiosk_show_gallery: true, kiosk_show_qr: true };

/** Nobody touched the screen for this long: forget the choices of the last
 *  guest (timer, look, language). */
const GUEST_GONE = 60;

/** Percent. A Nikon refuses the live view at about 1. */
const LOW_BATTERY = 20;

/** Fullscreen guest screen: live view, countdown, photo, result. */
export function renderKiosk(app: HTMLElement): void {
  leave();
  clear(app);
  const o = (options() ?? FALLBACK) as Options;
  const th = theme();
  let gone = false; // this screen has been left
  onLeave(() => (gone = true));

  // Choices of the guest in front of the box.
  let timer = o.countdown_seconds;
  let look: Look = o.photo_filter ?? 'none';

  // ---- Camera ---------------------------------------------------------------
  const preview = h('img', { class: 'absolute inset-0 size-full object-cover', alt: '' });
  const still = h('img', { class: 'absolute inset-0 size-full object-cover', alt: '' });
  still.hidden = true;
  const missing = h(
    'div',
    { class: 'absolute inset-0 grid place-items-center text-center p-6', role: 'status' },
    h(
      'div',
      { class: 'space-y-2 text-ink' },
      icon('camera', 48, 'mx-auto opacity-70'),
      h('p', { class: 'font-display text-2xl font-bold' }, t('cameraMissing')),
      h('p', { class: 'text-ink/80' }, t('cameraMissingText')),
    ),
  );
  missing.hidden = true;
  let live = false;
  let retry: number | undefined;
  const setLive = (on: boolean) => {
    live = on;
    clearTimeout(retry);
    missing.hidden = true;
    preview.hidden = !on;
    still.hidden = on || !th.kiosk_bg_url;
    if (on) preview.src = `${api.previewStream()}?t=${Date.now()}`;
    else preview.removeAttribute('src');
  };
  if (th.kiosk_bg_url) still.src = th.kiosk_bg_url;
  preview.addEventListener('error', () => {
    if (!live || gone) return;
    preview.hidden = true;
    missing.hidden = false;
    retry = window.setTimeout(() => live && setLive(true), 3000);
  });
  onLeave(() => {
    live = false;
    clearTimeout(retry);
    preview.removeAttribute('src'); // ends the stream
  });
  if (o.mirror_preview) preview.style.transform = 'scaleX(-1)';
  const applyLook = () => (preview.style.filter = lookFilter(look));
  applyLook();

  // ---- The panel under the camera: event, shutter, choices ------------------
  const shutter = h(
    'button',
    {
      type: 'button',
      class:
        'group relative grid place-items-center size-28 shrink-0 rounded-full bg-white ' +
        'shadow-[0_0_0_6px_var(--color-bg),0_14px_40px_rgb(0_0_0/0.35)] ' +
        'transition-[scale] duration-150 ease-out active:scale-[0.96]',
      'aria-label': t('shutter'),
    },
    h(
      'span',
      { class: 'grid place-items-center size-[5.75rem] rounded-full bg-brand text-on-brand transition-[scale] duration-150 ease-out group-active:scale-[0.94]' },
      icon('camera', 38),
    ),
  );

  const chip = (iconName: IconName, text: string, attrs: Record<string, unknown> = {}) =>
    h(
      'button',
      { type: 'button', class: cls.ghost + ' px-4!', ...attrs },
      icon(iconName, 20),
      h('span', {}, text),
    );

  // Timer and look open a row of choices above the panel.
  const picker = h('div', {
    class: 'absolute inset-x-0 bottom-full mb-20 flex justify-center px-4 animate-enter',
  });
  picker.hidden = true;
  const openPicker = (opener: HTMLElement, name: string, items: { text: string; on: boolean; pick: () => void }[]) => {
    const wasOpen = opener.getAttribute('aria-expanded') === 'true';
    closePicker();
    if (wasOpen) return;
    opener.setAttribute('aria-expanded', 'true');
    picker.hidden = false;
    picker.replaceChildren(
      h(
        'div',
        { class: 'flex flex-wrap justify-center gap-2 rounded-[1.25rem] bg-bg p-2.5 shadow-2xl', role: 'group', 'aria-label': name },
        ...items.map((it) =>
          h(
            'button',
            {
              type: 'button',
              'aria-pressed': String(it.on),
              class: (it.on ? cls.button : cls.ghost) + ' min-w-16',
              onclick: () => {
                it.pick();
                closePicker();
              },
            },
            it.text,
          ),
        ),
      ),
    );
  };
  const closePicker = () => {
    picker.hidden = true;
    for (const b of [timerBtn, lookBtn]) b.setAttribute('aria-expanded', 'false');
  };
  const secs = (n: number) => t('seconds').replace('{n}', String(n));
  const timerBtn = chip('clock', secs(timer), { 'aria-expanded': 'false', 'aria-label': `${t('timer')}: ${secs(timer)}` });
  timerBtn.addEventListener('click', () =>
    openPicker(
      timerBtn,
      t('timer'),
      [3, 5, 10].map((n) => ({
        text: secs(n),
        on: n === timer,
        pick: () => {
          timer = n;
          timerBtn.lastElementChild!.textContent = secs(n);
          timerBtn.setAttribute('aria-label', `${t('timer')}: ${secs(n)}`);
        },
      })),
    ),
  );
  const lookBtn = chip('palette', t(`look_${look}`), { 'aria-expanded': 'false', 'aria-label': `${t('look')}: ${t(`look_${look}`)}` });
  lookBtn.addEventListener('click', () =>
    openPicker(
      lookBtn,
      t('look'),
      LOOKS.map((l) => ({
        text: t(`look_${l}`),
        on: l === look,
        pick: () => {
          look = l;
          applyLook();
          lookBtn.lastElementChild!.textContent = t(`look_${l}`);
          lookBtn.setAttribute('aria-label', `${t('look')}: ${t(`look_${l}`)}`);
        },
      })),
    ),
  );
  const collageBtn = chip('grid', t('collage'));
  const galleryBtn = h('a', { href: '#/gallery', class: cls.ghost + ' px-4!' }, ...label(t('gallery'), 'images'));

  const choices = [
    o.kiosk_show_gallery ? galleryBtn : null,
    o.collage_enabled ? collageBtn : null,
    o.timer_choice ? timerBtn : null,
    o.filter_choice ? lookBtn : null,
  ].filter((x): x is HTMLButtonElement | HTMLAnchorElement => !!x);

  const title = eventTitle();
  const bar = h(
    'div',
    {
      class:
        'relative bg-bg text-ink shrink-0 grid grid-cols-1 landscape:grid-cols-[1fr_auto_1fr] items-center gap-x-8 gap-y-4 ' +
        'px-[max(1.5rem,env(safe-area-inset-left))] pb-[max(1.25rem,env(safe-area-inset-bottom))] landscape:pt-5',
    },
    picker,
    h(
      'div',
      { class: 'order-2 landscape:order-none flex items-center gap-4 min-w-0 justify-center landscape:justify-start text-center landscape:text-left' },
      th.logo_url ? h('img', { src: th.logo_url, alt: '', class: 'h-16 max-w-40 object-contain shrink-0' }) : '',
      h(
        'div',
        { class: 'min-w-0' },
        title ? h('p', { class: 'font-display text-2xl xl:text-3xl font-bold leading-tight line-clamp-2' }, title) : '',
        th.subtitle ? h('p', { class: 'text-ink/80 line-clamp-1' }, th.subtitle) : '',
      ),
    ),
    h(
      'div',
      { class: 'order-1 landscape:order-none flex flex-col items-center gap-2.5 -mt-16 landscape:-mt-20' },
      shutter,
      h('p', { class: 'font-medium text-center text-balance' }, o.start_text || t('startText')),
    ),
    h('div', { class: 'order-3 landscape:order-none flex flex-wrap justify-center landscape:justify-end gap-2' }, ...choices),
  );

  const langBtn = h(
    'button',
    {
      type: 'button',
      class: cls.glass + ' min-w-12 px-3! font-semibold',
      'aria-label': t('language'),
      onclick: () => {
        setLang(getLang() === 'de' ? 'en' : 'de');
        document.documentElement.lang = getLang();
        renderKiosk(app);
      },
    },
    getLang() === 'de' ? 'EN' : 'DE',
  );
  const gear = h('a', { href: '#/admin', class: cls.glass + ' px-3!', 'aria-label': 'Admin' }, icon('settings', 22));
  // For the host: the camera switches itself off without further notice.
  const battery = h('p', { class: cls.glass + ' gap-2 px-3! tabular-nums', role: 'status' });
  battery.hidden = true;
  const corner = h(
    'div',
    { class: 'absolute top-[max(0.75rem,env(safe-area-inset-top))] right-[max(0.75rem,env(safe-area-inset-right))] flex gap-2' },
    battery,
    langBtn,
    gear,
  );

  const overlay = h('div', { class: 'absolute inset-0 pointer-events-none' });
  const camera = h('div', { class: 'relative flex-1 min-h-0 overflow-hidden bg-bg' }, still, preview, missing);
  const stage = h('div', { class: 'relative w-full h-dvh flex flex-col bg-bg text-ink overflow-hidden' }, camera, bar, corner, overlay);
  app.append(stage);
  setLive(o.preview_mode === 'live');

  const controls = (on: boolean) => {
    bar.style.visibility = corner.style.visibility = on ? '' : 'hidden';
    closePicker();
  };

  // On the booth itself, back in the kiosk means the admin session ends –
  // guests tapping the gear get the login, not the settings. After a restart
  // the admin first confirms (or switches) the event.
  let gate = false;
  void (async () => {
    if (onBoothDevice()) await api.logout().catch(() => {});
    if (gone) return;
    gate = await eventGate(stage, reload);
  })();

  // ---- What is around: network, AirDrop, printer -----------------------------
  let hotspot: HotspotInfo | null = null;
  let airdrop: AirdropStatus | null = null; // only on the SnapStation-OS
  let printers = 0;
  const lookAround = async () => {
    const [hs, ad, net, st] = await Promise.all([
      api.getHotspot().catch(() => null),
      api.getAirdrop().catch(() => null),
      api.getNetwork().catch(() => null),
      api.status().catch(() => null),
    ]);
    if (gone) return;
    hotspot = hs;
    airdrop = ad;
    if (st) {
      printers = st.printer_count;
      const level = st.camera.info.battery;
      battery.hidden = level === null || level > LOW_BATTERY;
      if (!battery.hidden) battery.replaceChildren(...label(`${t('cameraBattery')} ${level} %`, 'alert'));
      // The stream just stands still when the camera is unplugged.
      const lost = live && !busy && ['error', 'disconnected'].includes(st.camera.state.state);
      if (lost !== !missing.hidden) {
        if (lost) {
          missing.hidden = false;
          preview.hidden = true;
        } else if (live) setLive(true);
      }
    }
    setPublicHost(hs?.host || linkHost(net));
  };
  void lookAround();
  every(20_000, () => void lookAround());

  // Another event or other settings (changed from a phone, say): show them at
  // once, but never in the middle of a photo.
  let signature = '';
  const checkChanges = async () => {
    try {
      const [ev, th2, o2] = await Promise.all([api.currentEvent(), api.getTheme(), api.getOptions()]);
      const now = JSON.stringify([ev.event.ulid, ev.confirm_needed, th2, o2]);
      const changed = signature !== '' && signature !== now;
      if (!changed || !busy) signature = now;
      // An open event choice stays, unless it was answered somewhere else.
      if (changed && !busy && !gone && !(gate && ev.confirm_needed)) reload();
    } catch {
      /* next round */
    }
  };
  void checkChanges();
  every(4000, () => void checkChanges());

  // ---- Countdown ------------------------------------------------------------
  let busy = false;

  /** The countdown as a photo strip: one frame per second lights up. The
   *  number sits at the top so everybody looks towards the camera. */
  const countDown = async (from: number, shot = '') => {
    for (let left = from; left >= 1; left--) {
      if (gone) return;
      overlay.replaceChildren(
        h(
          'div',
          { class: 'absolute inset-x-0 top-0 flex flex-col items-center pt-[4dvh] text-white [text-shadow:0_4px_30px_rgb(0_0_0/0.6)]' },
          shot ? h('p', { class: 'font-display text-3xl font-bold tabular-nums' }, shot) : '',
          h(
            'p',
            { class: 'font-display font-extrabold text-[34dvh] leading-[0.95] tabular-nums animate-count-pop', role: 'timer', 'aria-live': 'assertive' },
            String(left),
          ),
        ),
        h(
          'div',
          { class: 'absolute inset-x-0 bottom-[max(2.5rem,env(safe-area-inset-bottom))] flex justify-center', 'aria-hidden': 'true' },
          h(
            'div',
            { class: 'flex gap-2 bg-white p-2.5 rounded-[4px] shadow-2xl' },
            ...Array.from({ length: from }, (_, i) =>
              h('span', { class: 'block h-[7dvh] aspect-[3/4] ' + (i < from - left + 1 ? 'bg-brand' : 'bg-slate-950/15') }),
            ),
          ),
        ),
      );
      if (o.countdown_sound) beep(left === 1);
      await sleep(1000);
    }
  };

  /** Light the screen up (if wanted), click, take the photo. */
  const takePhoto = async (collage: boolean): Promise<Photo> => {
    const lit = o.screen_flash;
    overlay.replaceChildren(
      h(
        'div',
        { class: 'absolute inset-0 grid place-items-center ' + (lit ? 'bg-white text-slate-950' : 'text-white [text-shadow:0_4px_30px_rgb(0_0_0/0.6)]') },
        h('p', { class: 'font-display text-7xl font-extrabold', 'aria-live': 'assertive' }, t('smile')),
      ),
    );
    await sleep(lit ? 300 : 150); // the light has to reach the faces first
    if (o.shutter_sound) shutterSound();
    return api.capture(collage ? { look, collage: true } : { look });
  };

  const showError = (e: unknown) => {
    overlay.replaceChildren(
      h(
        'div',
        { class: 'absolute inset-0 grid place-items-center p-6' },
        h(
          'div',
          { class: 'rounded-[1.25rem] bg-bg text-ink px-8 py-7 text-center shadow-2xl animate-dialog-in space-y-2', role: 'alert' },
          icon('alert', 32, 'mx-auto text-red-400'),
          h('p', { class: 'font-display text-2xl font-bold' }, t('captureFailed')),
          h('p', { class: 'text-ink/80 text-pretty max-w-md' }, e instanceof Error ? e.message : t('unknownError')),
        ),
      ),
    );
    window.setTimeout(() => !gone && backToLive(), 3500);
  };

  const begin = (): boolean => {
    if (busy || gone || stage.querySelector('[role="dialog"]')) return false;
    busy = true;
    controls(false);
    if (o.preview_mode === 'on_demand') setLive(true);
    return true;
  };

  const shoot = async () => {
    if (!begin()) return;
    try {
      await countDown(timer);
      if (gone) return;
      const photo = await takePhoto(false);
      if (!gone) showResult(photo, false);
    } catch (e) {
      if (!gone) showError(e);
    }
  };

  const collageShoot = async () => {
    if (!begin()) return;
    const total = COLLAGE_SHOTS[o.collage_layout] ?? 4;
    const tokens: string[] = [];
    try {
      for (let i = 1; i <= total; i++) {
        const shot = `${t('shot')} ${i}/${total}`;
        await countDown(o.collage_countdown, shot);
        if (gone) return;
        const photo = await takePhoto(true);
        tokens.push(photo.token);
        if (o.collage_review > 0 && !gone) {
          overlay.replaceChildren(
            h(
              'div',
              { class: 'absolute inset-0 grid place-items-center bg-bg p-6 animate-fade-in' },
              h(
                'div',
                { class: 'flex flex-col items-center gap-4 text-ink' },
                h('img', { class: 'photo-paper max-h-[70dvh] max-w-full animate-dialog-in', src: api.photoUrl(photo.token), alt: '' }),
                h('p', { class: 'font-display text-2xl font-bold tabular-nums' }, shot),
              ),
            ),
          );
          await sleep(o.collage_review * 1000);
        }
      }
      if (gone) return;
      overlay.replaceChildren(
        h(
          'div',
          { class: 'absolute inset-0 grid place-items-center bg-bg text-ink' },
          h('p', { class: 'flex items-center gap-4 font-display text-2xl font-bold', role: 'status' }, spinner(28), t('composing')),
        ),
      );
      const collage = await api.composeCollage(tokens, o.collage_layout);
      if (!gone) showResult(collage, true);
    } catch (e) {
      if (!gone) showError(e);
    }
  };

  // ---- Result ----------------------------------------------------------------
  let deadline = 0; // 0 = stays until somebody taps
  let paused = false; // a sheet is open: nobody gets thrown out
  const left = h('p', { class: 'text-sm text-ink/80 tabular-nums' });
  const leftBar = h('div', { class: 'h-full rounded-full bg-brand origin-left' });
  const armResult = () => {
    paused = false;
    deadline = o.kiosk_result_seconds > 0 ? Date.now() + o.kiosk_result_seconds * 1000 : 0;
    tickResult();
  };
  const tickResult = () => {
    if (!deadline || paused) return;
    const ms = Math.max(0, deadline - Date.now());
    left.textContent = t('backIn').replace('{n}', String(Math.ceil(ms / 1000)));
    leftBar.style.scale = `${ms / (o.kiosk_result_seconds * 1000)} 1`;
    if (ms <= 0) backToLive();
  };
  every(200, tickResult);

  const showResult = (photo: Photo, isCollage: boolean) => {
    if (o.preview_mode !== 'off') setLive(false); // the camera may rest
    const status = statusLine();
    const canPrint = o.kiosk_show_print && printers > 0;

    // Print, with the number of copies where the event allows more than one.
    let copies = 1;
    const count = h('output', { class: 'min-w-8 text-center font-display text-xl font-bold tabular-nums', 'aria-live': 'polite', 'aria-label': t('copies') }, '1');
    const less = h('button', { type: 'button', class: cls.ghost + ' size-12 px-0! py-0!', 'aria-label': t('fewer') }, icon('minus', 20)) as HTMLButtonElement;
    const more = h('button', { type: 'button', class: cls.ghost + ' size-12 px-0! py-0!', 'aria-label': t('more') }, icon('plus', 20)) as HTMLButtonElement;
    const setCopies = (n: number) => {
      copies = n;
      count.textContent = String(n);
      less.disabled = n <= 1;
      more.disabled = n >= o.print_max_copies;
    };
    less.addEventListener('click', () => setCopies(copies - 1));
    more.addEventListener('click', () => setCopies(copies + 1));
    setCopies(1);
    const print = h('button', { type: 'button', class: cls.button + ' flex-1' }, ...label(t('print'), 'printer')) as HTMLButtonElement;
    print.addEventListener('click', async () => {
      print.disabled = true;
      status.show(t('printSending'));
      try {
        const r = await api.print(photo.token, o.print_max_copies > 1 ? copies : undefined);
        await followPrint(r, status);
      } catch (e) {
        status.show(e instanceof Error ? e.message : t('printError'), 'error');
      } finally {
        print.disabled = false;
      }
    });

    const wide = cls.ghost + ' flex-1 basis-40';
    const sheetHost = overlay;
    const pause = () => {
      paused = true;
      left.textContent = '';
    };
    const buttons: (Node | string)[] = [
      airdrop?.state === 'ready'
        ? h(
            'button',
            {
              type: 'button',
              class: wide,
              onclick: () => {
                pause();
                openAirdrop(sheetHost, photo, o.airdrop_seconds, () => !gone && busy && armResult());
              },
            },
            ...label(t('airdrop'), 'airdrop'),
          )
        : '',
      o.email_ready
        ? h(
            'button',
            {
              type: 'button',
              class: wide,
              onclick: () => {
                pause();
                openMail(sheetHost, photo, o.airdrop_seconds, () => !gone && busy && armResult());
              },
            },
            ...label(t('email'), 'mail'),
          )
        : '',
    ];
    let sure = false;
    const del = h('button', { type: 'button', class: wide }, ...label(t('delete'), 'trash')) as HTMLButtonElement;
    del.addEventListener('click', async () => {
      if (!sure) {
        sure = true;
        del.className = cls.danger + ' flex-1 basis-40';
        del.replaceChildren(...label(t('deleteAsk'), 'trash'));
        return;
      }
      try {
        await api.deletePhoto(photo.token);
        backToLive();
      } catch {
        status.show(t('deleteFailed'), 'error');
      }
    });

    const again = h(
      'button',
      { type: 'button', class: (canPrint ? cls.ghost : cls.button) + ' w-full', onclick: () => backToLive() },
      ...label(t('again'), 'camera'),
    );

    overlay.replaceChildren(
      h(
        'div',
        {
          class:
            'pointer-events-auto fixed inset-0 bg-bg text-ink overflow-y-auto overscroll-contain animate-fade-in ' +
            'px-[max(1.5rem,env(safe-area-inset-left))] py-[max(1.5rem,env(safe-area-inset-top))]',
          onpointerdown: () => {
            if (!paused) armResult();
          },
        },
        h(
          'div',
          {
            class:
              'min-h-full mx-auto max-w-7xl flex flex-col landscape:flex-row items-center justify-center gap-8 landscape:gap-12',
          },
          h(
            'div',
            { class: 'min-w-0 landscape:flex-1 flex justify-center' },
            h('img', {
              class: 'photo-paper max-w-full max-h-[50dvh] landscape:max-h-[calc(100dvh-4rem)] object-contain animate-dialog-in',
              src: api.photoUrl(photo.token),
              alt: t(isCollage ? 'yourCollage' : 'yourPhoto'),
              ...(photo.width && photo.height ? { width: photo.width, height: photo.height } : {}),
            }),
          ),
          h(
            'div',
            { class: 'w-full max-w-md shrink-0 space-y-6 landscape:w-[26rem]' },
            h('h1', { class: 'font-display text-4xl font-extrabold' }, t(isCollage ? 'yourCollage' : 'yourPhoto')),
            o.kiosk_show_qr ? sharePanel(photo, hotspot, true) : '',
            h(
              'div',
              { class: 'space-y-2.5' },
              canPrint
                ? h('div', { class: 'flex items-center gap-2' }, print, ...(o.print_max_copies > 1 ? [less, count, more] : []))
                : '',
              h('div', { class: 'flex flex-wrap gap-2.5 empty:hidden' }, ...buttons.filter((b) => b !== ''), ...(o.allow_delete_after_capture ? [del] : [])),
              again,
              status,
            ),
            o.kiosk_result_seconds > 0
              ? h('div', { class: 'space-y-2', 'aria-hidden': 'true' }, h('div', { class: 'h-1.5 rounded-full bg-ink/15 overflow-hidden' }, leftBar), left)
              : '',
          ),
        ),
      ),
    );
    armResult();
  };

  const backToLive = () => {
    deadline = 0;
    paused = false;
    overlay.replaceChildren();
    busy = false;
    controls(true);
    setLive(o.preview_mode === 'live');
    touched();
  };

  shutter.addEventListener('click', () => void shoot());
  collageBtn.addEventListener('click', () => void collageShoot());

  // ---- Nobody there: forget the guest, then the slideshow ---------------------
  let show: { stop: () => void } | null = null;
  let lastTouch = Date.now();
  const touched = () => {
    lastTouch = Date.now();
    show?.stop();
  };
  every(1000, () => {
    if (busy || show || gone) {
      if (busy) lastTouch = Date.now();
      return;
    }
    if (stage.querySelector('[role="dialog"]')) return;
    const idle = (Date.now() - lastTouch) / 1000;
    const changed = timer !== o.countdown_seconds || look !== (o.photo_filter ?? 'none');
    if (idle >= GUEST_GONE && (resetLang() || changed)) return reload();
    if (o.slideshow_enabled && idle >= o.slideshow_idle) {
      lastTouch = Date.now(); // try again later if there are no photos yet
      void slideshow();
    }
  });

  const slideshow = async () => {
    const load = async () => {
      const all = await api.photos(200, 0).catch(() => [] as Photo[]);
      if (o.slideshow_random) {
        for (let i = all.length - 1; i > 0; i--) {
          const j = Math.floor(Math.random() * (i + 1));
          [all[i], all[j]] = [all[j]!, all[i]!];
        }
      }
      return all;
    };
    let photos = await load();
    if (!photos.length || busy || gone || show) return;
    const layer = () =>
      h('img', { class: 'absolute inset-0 m-auto photo-paper max-w-[92%] max-h-[92%] opacity-0 transition-opacity duration-700 ease-in-out', alt: '' });
    let front = layer();
    let back = layer();
    const el = h(
      'div',
      { class: 'fixed inset-0 z-30 flex flex-col bg-bg text-ink animate-fade-in' },
      h('div', { class: 'relative flex-1 min-h-0' }, back, front),
      h(
        'div',
        { class: 'shrink-0 flex flex-wrap items-center justify-between gap-x-6 gap-y-1 px-8 pb-6' },
        h('p', { class: 'font-display text-2xl font-bold' }, o.slideshow_title ? title : ''),
        h('p', { class: 'inline-flex items-center gap-2 font-medium' }, icon('camera', 20), t('slideHint')),
      ),
    );
    stage.append(el);
    let i = -1;
    const next = async () => {
      if (++i >= photos.length) {
        i = 0;
        photos = await load(); // pick up new photos every round
      }
      const p = photos[i];
      if (!p) return show?.stop();
      back.src = api.photoUrl(p.token);
      try {
        await back.decode(); // never fade to a half-loaded image
      } catch {
        return;
      }
      back.style.opacity = '1';
      front.style.opacity = '0';
      [front, back] = [back, front];
    };
    void next();
    // Nobody sees the live view now: the camera cools down, its battery lasts.
    if (o.preview_mode === 'live') setLive(false);
    const id = window.setInterval(() => void next(), Math.max(2, o.slideshow_interval) * 1000);
    const stop = () => {
      clearInterval(id);
      el.remove();
      show = null;
      if (!gone) setLive(o.preview_mode === 'live');
    };
    show = { stop };
    onLeave(stop);
  };
  stage.addEventListener('pointerdown', (e) => {
    if (show) e.preventDefault();
    touched();
  });

  // Keyboard or a hardware button: ends the slideshow, else takes a photo.
  const onKey = (e: KeyboardEvent) => {
    if (show) {
      e.preventDefault();
      touched();
      return;
    }
    touched();
    if (stage.querySelector('[role="dialog"]') || e.repeat) return;
    if (e.key === 'Escape') return closePicker();
    if (e.key !== ' ' && e.key !== 'Enter') return;
    // A focused button keeps its own meaning.
    const target = e.target as HTMLElement;
    if (target.closest('button, a, input') && target !== shutter) return;
    e.preventDefault();
    if (!busy) void shoot();
  };
  window.addEventListener('keydown', onKey);
  onLeave(() => window.removeEventListener('keydown', onKey));
}

/** Send the photo by e-mail, typed right at the booth. */
function openMail(host: HTMLElement, photo: Photo, idle: number, onClose: () => void): void {
  const to = h('input', {
    type: 'email',
    class: cls.guestInput,
    required: true,
    autocomplete: 'off',
    placeholder: t('emailPlaceholder'),
    'aria-label': t('emailTitle'),
  }) as HTMLInputElement;
  const send = h('button', { type: 'submit', class: cls.button + ' w-full' }, ...label(t('emailSend'), 'mail')) as HTMLButtonElement;
  const status = statusLine('p');
  const sheet = openSheet(
    host,
    { title: t('emailTitle'), icon: 'mail', idle, onClose },
    h('p', { class: 'text-ink/85 text-pretty' }, t('emailHint')),
    h(
      'form',
      {
        class: 'space-y-4',
        onsubmit: async (e: Event) => {
          e.preventDefault();
          send.disabled = true;
          status.show(t('emailSending'));
          try {
            await api.shareEmail(photo.token, to.value.trim());
            to.value = '';
            to.blur();
            status.show(t('emailSent'), 'success');
            sheet.keep(4);
          } catch (err) {
            status.show(err instanceof Error ? err.message : t('emailFailed'), 'error');
          } finally {
            send.disabled = false;
          }
        },
      },
      to,
      send,
      status,
    ),
  );
  to.focus();
}
