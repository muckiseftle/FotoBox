import { api, type Photo, type HotspotInfo, type AirdropStatus, type AirdropSend, COLLAGE_SHOTS, setPublicHost } from '../api';
import { h, clear, cls, sleep, icon, label, spinner, statusLine } from '../ui';
import { theme } from '../theme';
import { t, getLang, setLang } from '../i18n';

// Fullscreen guest experience: live view, countdown, capture, result.
export function renderKiosk(app: HTMLElement): void {
  clear(app);

  // Background image (shown when the live preview is off / on-demand).
  const bgImg = h('img', {
    class: 'absolute inset-0 w-full h-full object-cover hidden',
    alt: '',
  }) as HTMLImageElement;

  const preview = h('img', {
    class: 'absolute inset-0 w-full h-full object-cover',
    alt: 'Live-Vorschau',
    src: api.previewStream(),
  }) as HTMLImageElement;

  // Live-preview mode: 'live' (always), 'on_demand' (only while shooting), 'off'.
  let mode: 'live' | 'on_demand' | 'off' = 'live';
  const kioskBg = theme().kiosk_bg_url;
  const setLive = (on: boolean) => {
    if (on) {
      if (!preview.src.includes('/preview/stream')) preview.src = api.previewStream();
      preview.classList.remove('hidden');
      bgImg.classList.add('hidden');
    } else {
      preview.src = '';
      preview.classList.add('hidden');
      if (kioskBg) {
        bgImg.src = kioskBg;
        bgImg.classList.remove('hidden');
      } else {
        bgImg.classList.add('hidden');
      }
    }
  };
  const applyMode = () => setLive(mode === 'live');

  const overlay = h('div', { class: 'absolute inset-0 grid place-items-center pointer-events-none' });

  const shutter = h(
    'button',
    {
      class:
        'group grid place-items-center w-24 h-24 rounded-full bg-white/90 shrink-0 ' +
        'shadow-[0_10px_40px_rgb(0_0_0/0.45)] ring-4 ring-brand/60 ' +
        'transition-[scale,box-shadow] duration-150 ease-out active:scale-[0.96] hover:ring-brand/90',
      'aria-label': t('shutter'),
    },
    h('span', {
      class:
        'block w-16 h-16 rounded-full bg-brand transition-[scale] duration-150 ease-out ' +
        'group-active:scale-[0.92]',
    }),
  );

  // Branding overlay (logo + event title), driven by the saved theme.
  const th = theme();
  const brand = h(
    'div',
    {
      class:
        'absolute top-[max(1rem,env(safe-area-inset-top))] left-[max(1rem,env(safe-area-inset-left))] ' +
        'flex items-center gap-3 text-white drop-shadow-lg animate-fade-in',
    },
    th.logo_url ? h('img', { src: th.logo_url, alt: '', class: 'h-12 w-auto' }) : '',
    h(
      'div',
      {},
      h('div', { class: 'font-bold leading-tight' }, th.title || ''),
      h('div', { class: 'text-sm opacity-80 leading-tight' }, th.subtitle || ''),
    ),
  );

  const gear = h(
    'a',
    {
      href: '#/admin',
      class:
        'grid place-items-center w-11 h-11 rounded-full text-white/75 hover:text-white hover:bg-white/10 ' +
        'transition-colors duration-150',
      'aria-label': 'Admin',
    },
    icon('settings', 22),
  );

  const galleryBtn = h(
    'a',
    { href: '#/gallery', class: cls.glass },
    ...label(t('gallery'), 'images'),
  );

  // Optional collage button (revealed when collage capture is enabled).
  const collageBtn = h(
    'button',
    { class: cls.glass + ' hidden' },
    ...label('Collage', 'grid'),
  );

  const langToggle = h(
    'button',
    {
      class:
        'grid place-items-center min-w-11 h-11 px-2 rounded-full text-white/75 hover:text-white ' +
        'hover:bg-white/10 text-sm font-semibold tracking-wide transition-colors duration-150',
      'aria-label': t('language'),
    },
    getLang().toUpperCase(),
  );
  langToggle.addEventListener('click', () => {
    setLang(getLang() === 'de' ? 'en' : 'de');
    renderKiosk(app);
  });

  const topRight = h(
    'div',
    {
      class:
        'absolute top-[max(0.5rem,env(safe-area-inset-top))] right-[max(0.5rem,env(safe-area-inset-right))] ' +
        'flex items-center gap-1',
    },
    langToggle,
    gear,
  );

  // Bottom bar: gallery + collage buttons flank the (centred) shutter.
  const bottomBar = h(
    'div',
    {
      class:
        'absolute bottom-[max(2rem,calc(env(safe-area-inset-bottom)+1rem))] left-1/2 -translate-x-1/2 ' +
        'flex items-center gap-6 animate-enter',
    },
    galleryBtn,
    shutter,
    collageBtn,
  );

  const stage = h(
    'div',
    { class: 'kiosk relative w-full h-dvh bg-black overflow-hidden' },
    bgImg,
    preview,
    overlay,
    brand,
    bottomBar,
    topRight,
  );
  app.append(stage);

  let busy = false;
  let resultTimer: number | undefined;

  // Kiosk behaviour (which controls to show, auto-return). Loaded from the admin.
  let kcfg = {
    show_gallery: true,
    show_print: true,
    show_qr: true,
    result_seconds: 0,
    qr_logo: false,
    allow_delete_gallery: false,
    allow_delete_after_capture: false,
    gallery_idle_seconds: 0,
  };
  api
    .getKiosk()
    .then((k) => {
      kcfg = k;
      galleryBtn.classList.toggle('hidden', !k.show_gallery);
    })
    .catch(() => {});

  // Which host the QR/download links should use (selected LAN IP). While the
  // booth's own guest WiFi is up, guests reach it at the hotspot address.
  let hotspot: HotspotInfo | null = null;
  // AirDrop answers only the kiosk on the box itself (SnapStation-OS).
  let airdrop: AirdropStatus | null = null;
  let lanHost = '';
  const refreshHotspot = () =>
    Promise.all([
      api
        .getHotspot()
        .then((hs) => {
          hotspot = hs;
          setPublicHost(hs.host || lanHost);
        })
        .catch(() => {}),
      api
        .getAirdrop()
        .then((a) => {
          airdrop = a;
        })
        .catch(() => {
          airdrop = null;
        }),
    ]);
  api
    .getNetwork()
    .then((n) => {
      lanHost = n.selected;
      setPublicHost(hotspot?.host || lanHost);
    })
    .catch(() => {})
    .finally(() => void refreshHotspot());
  const hotspotPoll = window.setInterval(() => {
    if (!app.isConnected) {
      clearInterval(hotspotPoll);
      return;
    }
    void refreshHotspot();
  }, 30_000);

  // Collage capture (multi-shot). Revealed when enabled in the admin.
  let collageCfg = { enabled: false, layout: 'grid2x2', countdown_seconds: 3, review_seconds: 2 };
  api
    .getCollage()
    .then((c) => {
      collageCfg = c;
      collageBtn.classList.toggle('hidden', !c.enabled);
    })
    .catch(() => {});

  // Capture settings (countdown length, beep, selfie mirror) from the admin.
  let capture = { countdown: 3, sound: true, mirror: false };
  let audioCtx: AudioContext | null = null;
  const beep = () => {
    if (!capture.sound) return;
    try {
      audioCtx = audioCtx ?? new AudioContext();
      const osc = audioCtx.createOscillator();
      const gain = audioCtx.createGain();
      osc.type = 'sine';
      osc.frequency.value = 880;
      gain.gain.value = 0.15;
      osc.connect(gain);
      gain.connect(audioCtx.destination);
      osc.start();
      osc.stop(audioCtx.currentTime + 0.12);
    } catch {
      /* audio unavailable */
    }
  };
  api
    .getCamera()
    .then((c) => {
      capture = {
        countdown: c.settings.countdown_seconds,
        sound: c.settings.countdown_sound,
        mirror: c.settings.mirror_preview,
      };
      preview.style.transform = capture.mirror ? 'scaleX(-1)' : '';
      mode = (c.settings.preview_mode as 'live' | 'on_demand' | 'off') || 'live';
      applyMode();
    })
    .catch(() => {});

  const showCountdown = (text: string, sub?: string) => {
    overlay.replaceChildren(
      h(
        'div',
        { class: 'flex flex-col items-center gap-2' },
        sub
          ? h('div', { class: 'text-white/90 font-semibold text-3xl drop-shadow-lg tabular-nums' }, sub)
          : '',
        h(
          'div',
          {
            class:
              'text-white font-black drop-shadow-2xl text-[28vh] leading-none tabular-nums animate-count-pop',
            role: 'timer',
            'aria-live': 'assertive',
          },
          text,
        ),
      ),
    );
  };

  // Last beat before the shutter fires: icon + "Smile!".
  const showSmile = (sub?: string) => {
    overlay.replaceChildren(
      h(
        'div',
        { class: 'flex flex-col items-center gap-4 text-white drop-shadow-2xl animate-count-pop' },
        sub ? h('div', { class: 'text-white/90 font-semibold text-3xl tabular-nums' }, sub) : '',
        icon('camera', 120, 'drop-shadow-2xl'),
        h('div', { class: 'font-black text-6xl tracking-tight', 'aria-live': 'assertive' }, t('smile')),
      ),
    );
  };

  // Camera-flash cue at the moment of capture (opacity only; the element is
  // invisible at rest, so reduced motion simply skips the flash).
  const flash = () => {
    const f = h('div', {
      class: 'absolute inset-0 z-20 bg-white pointer-events-none opacity-0 animate-flash',
      'aria-hidden': 'true',
    });
    stage.append(f);
    f.addEventListener('animationend', () => f.remove(), { once: true });
    setTimeout(() => f.remove(), 800);
  };

  // Honest wait state while the collage is composed on the server.
  const showWorking = (text: string) => {
    overlay.replaceChildren(
      h(
        'div',
        {
          class:
            'flex items-center gap-3 rounded-2xl bg-black/60 backdrop-blur-md px-6 py-4 text-white ' +
            'text-xl font-semibold animate-fade-in',
          role: 'status',
        },
        spinner(22),
        text,
      ),
    );
  };

  // Briefly show a just-taken collage shot with progress.
  const showShotReview = (photo: Photo, idx: number, total: number) => {
    overlay.replaceChildren(
      h(
        'div',
        { class: 'absolute inset-0 bg-black/70 grid place-items-center p-6 animate-fade-in' },
        h(
          'div',
          { class: 'flex flex-col items-center gap-3 animate-dialog-in' },
          h('div', { class: 'text-white/90 font-semibold text-2xl tabular-nums' }, `${t('shot')} ${idx}/${total}`),
          h('img', {
            class: 'max-h-[60vh] rounded-2xl shadow-2xl photo-outline',
            src: api.photoUrl(photo.token),
            alt: '',
          }),
        ),
      ),
    );
  };

  const showResult = (photo: Photo) => {
    const printStatus = statusLine();
    const printBtn = h(
      'button',
      {
        class: cls.button,
        onclick: async () => {
          printStatus.show(t('printSending'));
          printBtn.disabled = true;
          try {
            const r = await api.print(photo.token);
            printStatus.show(r.status === 'done' ? t('printed') : t('printing'), 'success');
          } catch (e) {
            printStatus.show(e instanceof Error ? e.message : t('printError'), 'error');
          } finally {
            printBtn.disabled = false;
          }
        },
      },
      ...label(t('print'), 'printer'),
    ) as HTMLButtonElement;

    overlay.replaceChildren(
      h(
        'div',
        {
          class:
            'pointer-events-auto absolute inset-0 bg-black/80 backdrop-blur-sm grid place-items-center p-6 ' +
            'overflow-y-auto overscroll-contain animate-fade-in',
        },
        h(
          'div',
          { class: 'max-w-3xl w-full flex flex-col items-center gap-4' },
          h('img', {
            class: 'max-h-[64vh] rounded-2xl shadow-2xl photo-outline animate-enter',
            src: api.photoUrl(photo.token),
            alt: 'Aufnahme',
          }),
          h(
            'div',
            { class: 'flex gap-3 flex-wrap justify-center animate-enter [animation-delay:100ms]' },
            kcfg.show_print ? printBtn : '',
            airdropReady()
              ? h(
                  'button',
                  {
                    class: cls.ghost,
                    onclick: (ev: Event) => openAirdrop(photo, ev.currentTarget as HTMLButtonElement),
                  },
                  ...label(t('airdrop'), 'airdrop'),
                )
              : '',
            h('button', { class: cls.ghost, onclick: () => backToLive() }, ...label(t('retake'), 'retake')),
            kcfg.allow_delete_after_capture
              ? h(
                  'button',
                  {
                    class: cls.danger,
                    onclick: async () => {
                      try {
                        await api.deletePhoto(photo.token);
                      } catch {
                        /* ignore */
                      }
                      backToLive();
                    },
                  },
                  ...label(t('delete'), 'trash'),
                )
              : '',
            kcfg.show_gallery
              ? h('a', { class: cls.ghost, href: '#/gallery' }, ...label(t('toGallery'), 'images'))
              : '',
          ),
          printStatus,
          kcfg.show_qr && wifiReady()
            ? wifiQr(photo)
            : kcfg.show_qr
            ? h(
                'div',
                {
                  class:
                    'flex items-center gap-4 rounded-2xl bg-white/5 px-4 py-3 text-slate-200 text-sm ' +
                    'animate-enter [animation-delay:200ms]',
                },
                h('img', {
                  class: 'w-24 h-24 rounded-lg bg-white p-1',
                  src: api.qrUrl(photo.token),
                  alt: 'QR-Code',
                }),
                h('span', { class: 'max-w-48 text-pretty' }, t('scanHint')),
              )
            : '',
        ),
      ),
    );

    // Auto-return to the live view after the configured delay (0 = manual).
    if (kcfg.result_seconds > 0) {
      clearTimeout(resultTimer);
      resultTimer = window.setTimeout(() => backToLive(), kcfg.result_seconds * 1000);
    }
  };

  // Guest WiFi (see wifiQr below).
  const wifiReady = () =>
    !!hotspot && hotspot.enabled && (hotspot.state === 'active' || hotspot.state === 'manual');

  const qrStep = (n: number, title: string, hint: string, img: HTMLElement, sub?: string) =>
    h(
      'div',
      { class: 'flex items-center gap-4 rounded-2xl bg-white/5 px-4 py-3 text-left text-slate-200 text-sm' },
      img,
      h(
        'div',
        { class: 'max-w-52 space-y-1' },
        h(
          'p',
          { class: 'flex items-center gap-2 font-semibold text-white text-base' },
          h(
            'span',
            { class: 'grid place-items-center size-6 rounded-full bg-brand text-on-brand text-xs tabular-nums' },
            String(n),
          ),
          title,
        ),
        sub ? h('p', { class: 'font-medium text-slate-100 break-all' }, sub) : '',
        h('p', { class: 'text-slate-300 text-pretty' }, hint),
      ),
    );

  // Manual mode (no SnapStation OS): two codes, the booth cannot see phones.
  const twoStepQr = (photo: Photo) =>
    h(
      'div',
      { class: 'flex flex-wrap justify-center gap-3 animate-enter [animation-delay:200ms]' },
      qrStep(
        1,
        t('wifiStep'),
        t('wifiHintManual'),
        h('img', {
          class: 'w-32 h-32 rounded-lg bg-white p-1',
          src: api.hotspotQrUrl(hotspot?.ssid),
          alt: `WLAN-QR-Code für ${hotspot?.ssid ?? ''}`,
        }),
        hotspot?.ssid,
      ),
      qrStep(
        2,
        t('photoStep'),
        t('photoHint'),
        h('img', {
          class: 'w-24 h-24 rounded-lg bg-white p-1',
          src: api.qrUrl(photo.token),
          alt: 'QR-Code zum Foto',
        }),
      ),
    );

  // SnapStation OS: ONE code. Joining the booth's WiFi opens the photo on the
  // phone by itself; the booth notices the phone and confirms on screen. The
  // photo QR only appears as a fallback once a phone is connected (or on
  // request for phones that already are).
  const wifiQr = (photo: Photo) => {
    if (hotspot?.state !== 'active') return twoStepQr(photo);

    const badges: HTMLElement[] = [];
    const step = (n: number, text: string) => {
      const badge = h(
        'span',
        {
          class:
            'grid place-items-center size-6 shrink-0 rounded-full bg-brand text-on-brand text-xs font-semibold ' +
            'tabular-nums transition-[background-color,color] duration-200',
        },
        String(n),
      );
      badges.push(badge);
      return h('li', { class: 'flex items-center gap-2.5' }, badge, h('span', {}, text));
    };
    const status = statusLine('p');
    status.show(t('waitingPhone'));
    const fallback = h(
      'div',
      { class: 'hidden flex items-center gap-3 pt-1' },
      h('img', { class: 'w-20 h-20 rounded-lg bg-white p-1', src: api.qrUrl(photo.token), alt: 'QR-Code zum Foto' }),
      h('p', { class: 'text-slate-300 text-pretty max-w-44' }, t('notOpened')),
    );
    const revealFallback = () => {
      if (!fallback.classList.contains('hidden')) return;
      fallback.classList.remove('hidden');
      fallback.classList.add('animate-enter');
      alreadyBtn.remove();
    };
    const alreadyBtn = h(
      'button',
      {
        type: 'button',
        class: 'self-start text-sm text-slate-300 underline underline-offset-4 decoration-slate-500 min-h-11 hover:text-white',
        onclick: revealFallback,
      },
      t('alreadyIn'),
    );

    const panel = h(
      'div',
      {
        class:
          'flex flex-wrap items-center justify-center gap-5 rounded-2xl bg-white/5 p-4 text-left text-slate-200 ' +
          'animate-enter [animation-delay:200ms]',
      },
      h('img', {
        class: 'w-40 h-40 rounded-xl bg-white p-1.5',
        src: api.hotspotQrUrl(hotspot.ssid),
        alt: `WLAN-QR-Code für ${hotspot.ssid}`,
      }),
      h(
        'div',
        { class: 'flex flex-col gap-2 max-w-72' },
        h('p', { class: 'flex items-center gap-2 text-lg font-semibold text-white' }, icon('wifi', 20), t('wifiTitle')),
        h('ol', { class: 'space-y-1.5 text-sm' }, step(1, t('wifi1')), step(2, t('wifi2')), step(3, t('wifi3'))),
        status,
        fallback,
        alreadyBtn,
      ),
    );

    // Watch for phones picking up this photo.
    let seen = 0;
    const watch = async () => {
      if (!panel.isConnected) return;
      try {
        const { devices } = await api.hotspotPairing(photo.token);
        if (devices > seen) {
          seen = devices;
          status.show(devices > 1 ? t('pairedMany').replace('{n}', String(devices)) : t('paired'), 'success');
          for (const b of badges) b.replaceChildren(icon('check', 14));
          revealFallback();
        }
      } catch {
        /* keep polling */
      }
      window.setTimeout(watch, 1500);
    };
    window.setTimeout(watch, 1500);
    return panel;
  };

  // ---- AirDrop (SnapStation-OS, only the kiosk on the box) ----
  const airdropReady = () => airdrop?.state === 'ready';

  const sendText = (s: AirdropSend): [string, 'info' | 'success' | 'warning' | 'error'] => {
    switch (s.state) {
      case 'asking':
        return [t('airdropAsking').replace('{name}', s.peerName), 'info'];
      case 'sending':
      case 'finishing': {
        const p = s.total > 0 ? Math.min(100, Math.round((s.done / s.total) * 100)) : 0;
        return [t('airdropSending').replace('{p}', String(p)), 'info'];
      }
      case 'sent':
        return [t('airdropSent'), 'success'];
      case 'declined':
        return [t('airdropDeclined'), 'warning'];
      case 'cancelled':
        return [t('airdropCancelled'), 'info'];
      default:
        return [t('airdropFailed'), 'error'];
    }
  };

  /** Sheet over the result: devices nearby, tap one to send the photo. */
  const openAirdrop = (photo: Photo, opener: HTMLButtonElement) => {
    clearTimeout(resultTimer); // nobody gets thrown out mid-send
    const titleId = 'airdrop-title';
    const list = h('ul', { class: 'grid gap-2', 'aria-label': t('airdropDevices') });
    const searching = h(
      'p',
      { class: 'flex items-center gap-2 text-slate-300 min-h-11' },
      spinner(18),
      t('airdropSearching'),
    );
    const tip = h('p', { class: 'hidden text-sm text-slate-400 text-pretty' }, t('airdropTip'));
    const status = statusLine('p');
    const cancelBtn = h(
      'button',
      { type: 'button', class: cls.ghost, onclick: () => void api.airdropCancel().catch(() => {}) },
      t('airdropCancel'),
    ) as HTMLButtonElement;
    // Display utilities (flex, inline-flex) would beat a `hidden` class.
    const show = (el: HTMLElement, on: boolean) => {
      el.style.display = on ? '' : 'none';
    };
    show(cancelBtn, false);
    let mine = ''; // id of the send started here
    let sending = false;
    let empties = 0;

    const close = () => {
      sheet.remove();
      document.removeEventListener('keydown', onEsc, true);
      void api.airdropLook(false).catch(() => {});
      if (opener.isConnected) opener.focus();
      if (kcfg.result_seconds > 0 && overlay.childElementCount > 0) {
        resultTimer = window.setTimeout(() => backToLive(), kcfg.result_seconds * 1000);
      }
    };
    const onEsc = (ev: KeyboardEvent) => {
      if (ev.key !== 'Escape') return;
      ev.preventDefault();
      ev.stopPropagation();
      close();
    };

    const sendTo = async (peer: string) => {
      if (sending) return;
      sending = true;
      render(airdrop);
      try {
        mine = (await api.airdropSend(photo.token, peer)).id;
      } catch (e) {
        sending = false;
        status.show(e instanceof Error ? e.message : t('airdropFailed'), 'error');
        render(airdrop);
      }
    };

    const render = (a: AirdropStatus | null) => {
      const peers = a?.state === 'ready' ? a.peers : [];
      const known = new Set(peers.map((p) => p.id));
      for (const li of [...list.children] as HTMLElement[]) if (!known.has(li.dataset.id ?? '')) li.remove();
      for (const p of peers) {
        let li = [...list.children].find((c) => (c as HTMLElement).dataset.id === p.id) as HTMLElement | undefined;
        if (!li) {
          li = h(
            'li',
            { 'data-id': p.id, class: 'animate-enter' },
            h(
              'button',
              {
                type: 'button',
                class:
                  'w-full flex items-center gap-3 rounded-xl bg-white/10 px-4 py-3 min-h-14 text-left text-white text-lg font-medium ' +
                  'transition-[scale,background-color] duration-150 ease-out hover:bg-white/15 not-disabled:active:scale-[0.96] ' +
                  'disabled:opacity-50',
                onclick: () => void sendTo(p.id),
              },
              icon(p.kind === 'computer' ? 'laptop' : 'phone', 22),
              h('span', { class: 'truncate' }, p.name || '?'),
            ),
          );
          list.append(li);
        }
        (li.firstElementChild as HTMLButtonElement).disabled = sending;
      }
      show(searching, peers.length === 0);
      empties = peers.length > 0 ? 0 : empties + 1;
      // After ~10 s without anybody: the iPhone's own share sheet wakes AirDrop up.
      tip.classList.toggle('hidden', empties < 10 && a?.bluetooth !== false);

      const s = a?.send;
      if (mine && s && s.id === mine) {
        const [text, tone] = sendText(s);
        status.show(text, tone);
        const busyNow = ['asking', 'sending', 'finishing'].includes(s.state);
        show(cancelBtn, busyNow);
        if (!busyNow && sending) {
          sending = false;
          for (const b of list.querySelectorAll('button')) (b as HTMLButtonElement).disabled = false;
        }
      }
      if (a && a.state !== 'ready') status.show(a.message || t('airdropFailed'), 'warning');
    };

    const sheet = h(
      'div',
      {
        role: 'dialog',
        'aria-modal': 'true',
        'aria-labelledby': titleId,
        class:
          'pointer-events-auto absolute inset-0 z-10 bg-black/70 grid place-items-center p-4 ' +
          'pb-[max(1rem,env(safe-area-inset-bottom))] overflow-y-auto overscroll-contain animate-fade-in',
        onclick: (ev: Event) => {
          if (ev.target === ev.currentTarget) close();
        },
      },
      h(
        'div',
        {
          class:
            'w-full max-w-md space-y-4 rounded-2xl border border-slate-700 bg-slate-900 p-5 text-slate-100 ' +
            'shadow-2xl animate-dialog-in',
        },
        h(
          'div',
          { class: 'flex items-start justify-between gap-3' },
          h('h2', { id: titleId, class: 'flex items-center gap-2 text-xl font-semibold' }, icon('airdrop', 22), t('airdropTitle')),
          h(
            'button',
            { type: 'button', class: cls.ghost + ' px-3', 'aria-label': t('close'), onclick: close },
            icon('close', 20),
          ),
        ),
        h(
          'ol',
          { class: 'space-y-2 text-sm text-slate-200' },
          ...[t('airdrop1'), t('airdrop2'), t('airdrop3')].map((text, i) =>
            h(
              'li',
              { class: 'flex gap-2.5' },
              h(
                'span',
                { class: 'grid place-items-center size-6 shrink-0 rounded-full bg-brand text-on-brand text-xs font-semibold tabular-nums' },
                String(i + 1),
              ),
              h('span', { class: 'text-pretty' }, text),
            ),
          ),
        ),
        list,
        searching,
        tip,
        h('div', { class: 'flex flex-wrap items-center gap-3' }, status, cancelBtn),
      ),
    );
    overlay.firstElementChild?.append(sheet);
    document.addEventListener('keydown', onEsc, true);
    (sheet.querySelector('button') as HTMLButtonElement | null)?.focus();

    // Search while the sheet is open; the server stops on its own if we vanish.
    let ticks = 0;
    const poll = async () => {
      if (!sheet.isConnected) {
        void api.airdropLook(false).catch(() => {});
        return;
      }
      try {
        if (ticks++ % 15 === 0) await api.airdropLook(true);
        airdrop = await api.getAirdrop();
        render(airdrop);
      } catch {
        /* keep the last list */
      }
      window.setTimeout(poll, 1000);
    };
    void poll();
  };

  const backToLive = () => {
    clearTimeout(resultTimer);
    overlay.replaceChildren();
    busy = false;
    bottomBar.classList.remove('hidden'); // restore shutter/gallery controls
    applyMode();
  };

  const shoot = async () => {
    if (busy) return;
    busy = true;
    // Hide the shutter/gallery bar so it never overlaps the countdown/result QR.
    bottomBar.classList.add('hidden');
    // On-demand mode: turn the live view on for the countdown.
    if (mode === 'on_demand') setLive(true);
    try {
      const secs = Math.max(0, Math.min(10, capture.countdown));
      for (let i = secs; i >= 1; i--) {
        showCountdown(String(i));
        beep();
        await sleep(800);
      }
      showSmile();
      flash();
      const photo = await api.capture();
      showResult(photo);
    } catch (e) {
      overlay.replaceChildren(
        h(
          'div',
          {
            class:
              'flex flex-col items-center text-center text-white bg-red-600/90 rounded-2xl px-6 py-5 ' +
              'pointer-events-auto shadow-2xl animate-dialog-in',
            role: 'alert',
          },
          icon('alert', 28, 'mb-2'),
          h('p', { class: 'font-semibold mb-1' }, t('captureFailed')),
          h('p', { class: 'text-sm opacity-90' }, e instanceof Error ? e.message : t('unknownError')),
        ),
      );
      setTimeout(backToLive, 2500);
    }
  };

  const collageShoot = async () => {
    if (busy) return;
    busy = true;
    bottomBar.classList.add('hidden');
    if (mode === 'on_demand') setLive(true);
    const n = COLLAGE_SHOTS[collageCfg.layout] ?? 4;
    const tokens: string[] = [];
    try {
      for (let s = 0; s < n; s++) {
        const cd = Math.max(0, Math.min(10, collageCfg.countdown_seconds));
        for (let i = cd; i >= 1; i--) {
          showCountdown(String(i), `${t('shot')} ${s + 1}/${n}`);
          beep();
          await sleep(800);
        }
        showSmile(`${t('shot')} ${s + 1}/${n}`);
        flash();
        const photo = await api.capture();
        tokens.push(photo.token);
        showShotReview(photo, s + 1, n);
        await sleep(Math.max(0, collageCfg.review_seconds) * 1000);
      }
      showWorking(t('composing'));
      const collage = await api.composeCollage(tokens, collageCfg.layout);
      showResult(collage);
    } catch (e) {
      overlay.replaceChildren(
        h(
          'div',
          {
            class:
              'flex flex-col items-center text-center text-white bg-red-600/90 rounded-2xl px-6 py-5 ' +
              'pointer-events-auto shadow-2xl animate-dialog-in',
            role: 'alert',
          },
          icon('alert', 28, 'mb-2'),
          h('p', { class: 'font-semibold mb-1' }, t('captureFailed')),
          h('p', { class: 'text-sm opacity-90' }, e instanceof Error ? e.message : t('unknownError')),
        ),
      );
      setTimeout(backToLive, 2500);
    }
  };

  shutter.addEventListener('click', shoot);
  collageBtn.addEventListener('click', collageShoot);

  // --- Idle slideshow / screensaver ---
  let idleTimer: number | undefined;
  let slideTimer: number | undefined;
  let slideshowEl: HTMLElement | null = null;
  let comfort = { enabled: false, idle: 60, interval: 5 };

  const resetIdle = () => {
    clearTimeout(idleTimer);
    if (slideshowEl) return;
    if (comfort.enabled && comfort.idle > 0) {
      idleTimer = window.setTimeout(() => void startSlideshow(), comfort.idle * 1000);
    }
  };
  const stopSlideshow = () => {
    if (!slideshowEl) return;
    clearInterval(slideTimer);
    slideshowEl.remove();
    slideshowEl = null;
    resetIdle();
  };
  async function startSlideshow(): Promise<void> {
    if (slideshowEl || busy) {
      resetIdle();
      return;
    }
    let photos: Photo[] = [];
    try {
      photos = await api.photos(50, 0);
    } catch {
      /* ignore */
    }
    if (!photos.length) {
      resetIdle();
      return;
    }
    let i = 0;
    const layer = () =>
      h('img', {
        class:
          'absolute inset-0 w-full h-full object-contain transition-opacity duration-700 ease-in-out opacity-0',
        alt: '',
      }) as HTMLImageElement;
    let front = layer();
    let back = layer();
    front.src = api.photoUrl(photos[0]!.token);
    front.style.opacity = '1';
    slideshowEl = h('div', { class: 'absolute inset-0 bg-black z-30 animate-fade-in' }, back, front);
    stage.append(slideshowEl);
    slideTimer = window.setInterval(async () => {
      i = (i + 1) % photos.length;
      back.src = api.photoUrl(photos[i]!.token);
      try {
        await back.decode(); // never fade to a half-loaded image
      } catch {
        return;
      }
      back.style.opacity = '1';
      front.style.opacity = '0';
      [front, back] = [back, front];
    }, Math.max(2, comfort.interval) * 1000);
  }

  const onActivity = () => (slideshowEl ? stopSlideshow() : resetIdle());
  stage.addEventListener('pointerdown', onActivity);

  api
    .getComfort()
    .then((c) => {
      comfort = {
        enabled: c.slideshow_enabled,
        idle: c.slideshow_idle,
        interval: c.slideshow_interval,
      };
      resetIdle();
    })
    .catch(() => {});

  // Keyboard / hardware trigger: a key dismisses the slideshow, else shoots.
  const onKey = (ev: KeyboardEvent) => {
    if (slideshowEl) {
      ev.preventDefault();
      stopSlideshow();
      return;
    }
    resetIdle();
    if (ev.key === ' ' || ev.key === 'Enter') {
      ev.preventDefault();
      void shoot();
    }
  };
  window.addEventListener('keydown', onKey);

  // Detach listeners / timers when navigating away.
  window.addEventListener(
    'hashchange',
    () => {
      window.removeEventListener('keydown', onKey);
      clearTimeout(idleTimer);
      clearTimeout(resultTimer);
      clearInterval(slideTimer);
    },
    { once: true },
  );
}
