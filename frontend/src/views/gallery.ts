import { api, type Photo, type KioskSettings, setPublicHost, linkHost, onBoothDevice, shareReachable } from '../api';
import { h, clear, cls, page, icon, label, skeleton, fadeImg, emptyState } from '../ui';
import { t } from '../i18n';

const GRID = 'grid grid-cols-2 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6 gap-2';

export async function renderGallery(app: HTMLElement): Promise<void> {
  clear(app);

  // Paint the page shell at once with a skeleton grid; swap in real content
  // when the list arrives (same tile size, so nothing jumps).
  const heading = h('h1', { class: 'text-xl font-bold tabular-nums' }, t('gallery'));
  const body = h(
    'div',
    { class: GRID, 'aria-busy': 'true' },
    ...Array.from({ length: 12 }, () => skeleton('aspect-square rounded-xl')),
  );
  app.append(
    page(
      'gallery',
      h(
        'div',
        { class: 'flex items-center justify-between gap-3 mb-4' },
        heading,
        h('a', { class: cls.ghost, href: '#/' }, ...label(t('home'), 'back')),
      ),
      body,
    ),
  );

  let photos: Photo[] = [];
  let kcfg: KioskSettings | null = null;
  try {
    [photos, kcfg] = await Promise.all([api.photos(120, 0), api.getKiosk().catch(() => null)]);
    // Links for phones: the guest WiFi address while it is on, else the LAN.
    const [net, hs] = await Promise.all([
      api.getNetwork().catch(() => null),
      api.getHotspot().catch(() => null),
    ]);
    setPublicHost((hs?.state === 'active' && hs.host) || linkHost(net));
  } catch {
    body.removeAttribute('aria-busy');
    body.replaceChildren(
      emptyState(
        'alert',
        t('loadError'),
        t('loadErrorText'),
        h('button', { class: cls.button, onclick: () => void renderGallery(app) }, ...label(t('retry'), 'refresh')),
      ),
    );
    return;
  }

  const allowDelete = kcfg?.allow_delete_gallery ?? false;
  heading.textContent = `${t('gallery')} · ${photos.length} ${t('photos')}`;
  body.removeAttribute('aria-busy');

  if (photos.length === 0) {
    body.replaceChildren(
      emptyState(
        'images',
        t('noPhotos'),
        t('noPhotosText'),
        h('a', { class: cls.button, href: '#/' }, ...label(t('takeFirst'), 'camera')),
      ),
    );
  } else {
    body.replaceChildren(
      ...photos.map((photo, i) =>
        h(
          'button',
          {
            class:
              'group relative aspect-square overflow-hidden rounded-xl skeleton ' +
              'transition-[scale] duration-150 ease-out active:scale-[0.96]',
            'aria-label': `Foto ${i + 1} öffnen`,
            onclick: (e: Event) => openLightbox(app, photo, allowDelete, e.currentTarget as HTMLElement),
          },
          fadeImg({
            class:
              'w-full h-full object-cover photo-outline rounded-xl transition-[scale,opacity] duration-300 ' +
              'ease-out group-hover:scale-105',
            loading: 'lazy',
            src: api.thumbUrl(photo.token),
            alt: '',
          }),
        ),
      ),
    );
  }

  // Auto-return to the kiosk after a period of inactivity (0 = off).
  const idle = kcfg?.gallery_idle_seconds ?? 0;
  if (idle > 0) {
    let timer: number | undefined;
    const reset = () => {
      clearTimeout(timer);
      timer = window.setTimeout(() => {
        location.hash = '#/';
      }, idle * 1000);
    };
    const events = ['pointerdown', 'keydown', 'pointermove'];
    events.forEach((e) => window.addEventListener(e, reset, { passive: true }));
    reset();
    window.addEventListener(
      'hashchange',
      () => {
        clearTimeout(timer);
        events.forEach((e) => window.removeEventListener(e, reset));
      },
      { once: true },
    );
  }
}

/** Full-size view as a modal dialog: Escape / backdrop / close button close
 *  it, focus moves in and returns to the thumbnail, the page behind is locked. */
function openLightbox(app: HTMLElement, photo: Photo, allowDelete: boolean, trigger: HTMLElement): void {
  const prevOverflow = document.documentElement.style.overflow;
  document.documentElement.style.overflow = 'hidden';

  let closed = false;
  const close = () => {
    if (closed) return;
    closed = true;
    window.removeEventListener('keydown', onKey);
    document.documentElement.style.overflow = prevOverflow;
    // Exit: shorter and smaller than the enter.
    const anim = box.animate?.([{ opacity: 1 }, { opacity: 0 }], { duration: 150, easing: 'ease-out' });
    if (anim) anim.onfinish = () => box.remove();
    else box.remove();
    trigger.focus({ preventScroll: true });
  };
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
    }
  };
  window.addEventListener('keydown', onKey);
  window.addEventListener('hashchange', () => close(), { once: true });

  const stop = (e: Event) => e.stopPropagation();

  const closeBtn = h(
    'button',
    {
      class:
        'absolute top-[max(0.75rem,env(safe-area-inset-top))] right-3 grid place-items-center w-11 h-11 ' +
        'rounded-full bg-white/10 text-white hover:bg-white/20 transition-colors duration-150',
      'aria-label': t('close'),
      onclick: (e: Event) => {
        stop(e);
        close();
      },
    },
    icon('close', 22),
  );

  // On the booth itself a download makes no sense – guests take the photo
  // with them by scanning the code. On a phone it is the other way round.
  const booth = onBoothDevice();
  const actions: (Node | string)[] = [];
  if (!booth) {
    // Prepare the file now: iOS only opens the share sheet ("Save Image" →
    // straight into Photos) when it is called right in the tap.
    let file: File | null = null;
    void fetch(api.photoUrl(photo.token))
      .then((r) => r.blob())
      .then((b) => {
        file = new File([b], `${photo.ulid}.jpg`, { type: b.type || 'image/jpeg' });
      })
      .catch(() => {});
    actions.push(
      h(
        'a',
        {
          class: cls.button,
          href: api.photoUrl(photo.token),
          download: `${photo.ulid}.jpg`,
          onclick: (e: Event) => {
            stop(e);
            if (file && navigator.canShare?.({ files: [file] })) {
              e.preventDefault();
              navigator.share({ files: [file] }).catch(() => {});
            }
          },
        },
        ...label(t('savePhoto'), 'download'),
      ),
    );
  } else if (shareReachable()) {
    actions.push(
      h(
        'div',
        { class: 'flex items-center gap-3 text-sm text-slate-300', onclick: stop },
        h('img', {
          class: 'w-24 h-24 rounded-lg bg-white p-1',
          src: api.qrUrl(photo.token),
          alt: t('photoCodeAlt'),
        }),
        h('span', { class: 'max-w-40 text-pretty' }, t('photoCodeHint')),
      ),
    );
  }
  if (allowDelete) {
    actions.push(
      h(
        'button',
        {
          class: cls.danger,
          onclick: async (e: Event) => {
            stop(e);
            if (!confirm(t('confirmDelete'))) return;
            try {
              await api.deletePhoto(photo.token);
              close();
              void renderGallery(app); // refresh the grid
            } catch {
              /* ignore */
            }
          },
        },
        ...label(t('delete'), 'trash'),
      ),
    );
  }

  const box = h(
    'div',
    {
      class:
        'fixed inset-0 z-50 bg-black/90 backdrop-blur-sm grid place-items-center p-4 ' +
        'overflow-y-auto overscroll-contain animate-fade-in',
      role: 'dialog',
      'aria-modal': 'true',
      'aria-label': 'Foto',
      onclick: close,
    },
    closeBtn,
    h(
      'div',
      { class: 'flex flex-col items-center gap-4 animate-dialog-in' },
      h('img', {
        class: 'max-h-[78vh] max-w-full rounded-2xl shadow-2xl photo-outline',
        src: api.photoUrl(photo.token),
        alt: 'Foto',
        onclick: stop,
      }),
      h('div', { class: 'flex items-center gap-4 flex-wrap justify-center' }, ...actions),
    ),
  );
  app.append(box);
  closeBtn.focus({ preventScroll: true });
}
