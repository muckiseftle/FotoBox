import { followPrint } from '../print-status';
import { api, linkHost, onBoothDevice, setPublicHost, type HotspotInfo, type Photo } from '../api';
import { t } from '../i18n';
import { onLeave } from '../lifecycle';
import { options } from '../options';
import { sharePanel } from '../share-panel';
import { h, clear, cls, emptyState, fadeImg, guestPage, icon, label, skeleton, statusLine } from '../ui';

const GRID = 'grid grid-cols-2 sm:grid-cols-3 lg:grid-cols-4 xl:grid-cols-5 gap-3';
const PAGE = 60;

export async function renderGallery(app: HTMLElement): Promise<void> {
  clear(app);
  const o = options();
  const body = h('div', { class: GRID, 'aria-busy': 'true' }, ...Array.from({ length: 10 }, () => skeleton('aspect-[3/2]')));
  const more = h('div', { class: 'h-px' });
  app.append(
    guestPage(
      h(
        'div',
        {
          class:
            'sticky top-0 z-10 -mx-4 px-4 py-3 mb-3 bg-bg flex items-center justify-between gap-3',
        },
        h('h1', { class: 'font-display text-3xl font-extrabold' }, t('gallery')),
        h('a', { class: cls.button, href: '#/' }, ...label(t('home'), 'camera')),
      ),
      body,
      more,
    ),
  );

  const photos: Photo[] = [];
  let hotspot: HotspotInfo | null = null;
  let printers = 0;
  let done = false;
  let loading = false;
  const tile = (i: number) =>
    h(
      'button',
      {
        type: 'button',
        class: 'relative aspect-[3/2] overflow-hidden rounded-[4px] bg-ink/10 transition-[scale] duration-150 ease-out active:scale-[0.97]',
        'aria-label': t('openPhoto').replace('{n}', String(i + 1)),
        onclick: () => openLightbox(i),
      },
      fadeImg({ class: 'size-full object-cover transition-opacity duration-200', loading: 'lazy', src: api.thumbUrl(photos[i]!.token), alt: '' }),
    );
  const loadMore = async () => {
    if (done || loading) return;
    loading = true;
    try {
      const next = await api.photos(PAGE, photos.length);
      const from = photos.length;
      photos.push(...next);
      done = next.length < PAGE;
      if (from === 0) {
        body.removeAttribute('aria-busy');
        body.replaceChildren();
      }
      body.append(...next.map((_, i) => tile(from + i)));
    } finally {
      loading = false;
    }
  };

  try {
    await loadMore();
  } catch {
    body.removeAttribute('aria-busy');
    body.className = '';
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
  if (!photos.length) {
    body.className = '';
    body.replaceChildren(
      emptyState('images', t('noPhotos'), t('noPhotosText'), h('a', { class: cls.button, href: '#/' }, ...label(t('takeFirst'), 'camera'))),
    );
  }
  const seen = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && void loadMore().catch(() => {}), { rootMargin: '800px' });
  seen.observe(more);
  onLeave(() => seen.disconnect());

  void Promise.all([
    api.getNetwork().catch(() => null),
    api.getHotspot().catch(() => null),
    onBoothDevice() ? api.status().catch(() => null) : null,
  ]).then(([net, hs, st]) => {
    hotspot = hs;
    printers = st?.printer_count ?? 0;
    setPublicHost((hs?.state === 'active' && hs.host) || linkHost(net));
  });

  // Nobody there any more: back to the camera (0 = off). Phones of guests stay.
  const idle = onBoothDevice() ? (o?.gallery_idle_seconds ?? 0) : 0;
  if (idle > 0) {
    let timer: number | undefined;
    const reset = () => {
      clearTimeout(timer);
      timer = window.setTimeout(() => (location.hash = '#/'), idle * 1000);
    };
    const events = ['pointerdown', 'keydown', 'pointermove', 'wheel', 'scroll'];
    for (const e of events) window.addEventListener(e, reset, { passive: true });
    reset();
    onLeave(() => {
      clearTimeout(timer);
      for (const e of events) window.removeEventListener(e, reset);
    });
  }

  /** One photo large, with previous/next; focus returns to its tile. */
  function openLightbox(start: number): void {
    let i = start;
    const overflow = document.documentElement.style.overflow;
    document.documentElement.style.overflow = 'hidden';
    const round = (name: 'back' | 'chevron' | 'close', text: string, act: () => void) =>
      h('button', { type: 'button', class: cls.ghost + ' size-14 px-0! rounded-full!', 'aria-label': text, onclick: act }, icon(name, 24)) as HTMLButtonElement;
    const prev = round('back', t('previous'), () => go(-1));
    const next = round('chevron', t('next'), () => go(1));
    const closeBtn = round('close', t('close'), () => close());
    const picture = h('div', { class: 'min-w-0 flex-1 flex items-center justify-center' });
    const side = h('div', { class: 'w-full max-w-md landscape:w-[24rem] shrink-0 space-y-5' });

    const box = h(
      'div',
      {
        class:
          'fixed inset-0 z-50 bg-bg text-ink overflow-y-auto overscroll-contain animate-fade-in ' +
          'px-[max(1.25rem,env(safe-area-inset-left))] py-[max(1.25rem,env(safe-area-inset-top))]',
        role: 'dialog',
        'aria-modal': 'true',
        'aria-label': t('yourPhoto'),
      },
      h(
        'div',
        { class: 'min-h-full flex flex-col gap-5' },
        h('div', { class: 'flex justify-end gap-2' }, prev, next, closeBtn),
        h('div', { class: 'flex-1 flex flex-col landscape:flex-row items-center justify-center gap-8' }, picture, side),
      ),
    );

    const close = () => {
      window.removeEventListener('keydown', onKey);
      document.documentElement.style.overflow = overflow;
      box.remove();
      (body.children[i] as HTMLElement | undefined)?.focus();
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') close();
      else if (e.key === 'ArrowLeft') go(-1);
      else if (e.key === 'ArrowRight') go(1);
      else return;
      e.preventDefault();
    };
    const go = (dir: 1 | -1) => {
      if (!photos[i + dir]) return;
      i += dir;
      draw();
      if (i > photos.length - 8) void loadMore().then(() => (next.disabled = !photos[i + 1])).catch(() => {});
    };

    const draw = () => {
      const photo = photos[i]!;
      prev.disabled = i === 0;
      next.disabled = !photos[i + 1];
      picture.replaceChildren(
        h('img', {
          class: 'photo-paper max-w-full max-h-[60dvh] landscape:max-h-[calc(100dvh-8rem)] object-contain',
          src: api.photoUrl(photo.token),
          alt: t('yourPhoto'),
          ...(photo.width && photo.height ? { width: photo.width, height: photo.height } : {}),
        }),
      );
      side.replaceChildren(...actions(photo));
    };

    // On the booth guests take the photo along with their phone; on a phone
    // it is saved right here.
    const actions = (photo: Photo): (Node | string)[] => {
      const out: (Node | string)[] = [];
      const status = statusLine();
      if (onBoothDevice()) {
        if (o?.kiosk_show_qr) out.push(sharePanel(photo, hotspot, false));
        if (o?.kiosk_show_print && printers > 0) {
          const print = h('button', { type: 'button', class: cls.button + ' w-full' }, ...label(t('print'), 'printer')) as HTMLButtonElement;
          print.addEventListener('click', async () => {
            print.disabled = true;
            status.show(t('printSending'));
            try {
              await followPrint(await api.print(photo.token), status);
            } catch (e) {
              status.show(e instanceof Error ? e.message : t('printError'), 'error');
            } finally {
              print.disabled = false;
            }
          });
          out.push(print);
        }
      } else {
        // Prepare the file now: iOS only opens the share sheet ("Save Image" →
        // straight into Photos) when it is called right in the tap.
        let file: File | null = null;
        void fetch(api.photoUrl(photo.token))
          .then((r) => r.blob())
          .then((b) => (file = new File([b], `${photo.ulid}.jpg`, { type: b.type || 'image/jpeg' })))
          .catch(() => {});
        out.push(
          h(
            'a',
            {
              class: cls.button + ' w-full',
              href: api.photoUrl(photo.token),
              download: `${photo.ulid}.jpg`,
              onclick: (e: Event) => {
                if (file && navigator.canShare?.({ files: [file] })) {
                  e.preventDefault();
                  navigator.share({ files: [file] }).catch(() => {});
                }
              },
            },
            ...label(t('savePhoto'), 'download'),
          ),
        );
      }
      if (o?.allow_delete_gallery) {
        let sure = false;
        const del = h('button', { type: 'button', class: cls.ghost + ' w-full' }, ...label(t('delete'), 'trash')) as HTMLButtonElement;
        del.addEventListener('click', async () => {
          if (!sure) {
            sure = true;
            del.className = cls.danger + ' w-full';
            del.replaceChildren(...label(t('deleteAsk'), 'trash'));
            return;
          }
          try {
            await api.deletePhoto(photo.token);
            close();
            void renderGallery(app);
          } catch {
            status.show(t('deleteFailed'), 'error');
          }
        });
        out.push(del);
      }
      out.push(status);
      return out;
    };

    draw();
    app.append(box);
    window.addEventListener('keydown', onKey);
    onLeave(() => {
      window.removeEventListener('keydown', onKey);
      document.documentElement.style.overflow = overflow;
    });
    closeBtn.focus({ preventScroll: true });
  }
}
