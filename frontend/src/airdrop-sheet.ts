// AirDrop (SnapStation-OS, only the kiosk on the box): devices nearby, tap one
// to send the photo.

import { api, type AirdropSend, type AirdropStatus, type Photo } from './api';
import { t } from './i18n';
import { openSheet, steps } from './sheet';
import { h, cls, icon, spinner, statusLine } from './ui';

const BUSY = ['asking', 'sending', 'finishing'];

function sendText(s: AirdropSend): [string, 'info' | 'success' | 'warning' | 'error'] {
  switch (s.state) {
    case 'asking':
      return [t('airdropAsking').replace('{name}', s.peerName), 'info'];
    case 'sending':
    case 'finishing':
      return [t('airdropSending').replace('{p}', String(s.total > 0 ? Math.min(100, Math.round((s.done / s.total) * 100)) : 0)), 'info'];
    case 'sent':
      return [t('airdropSent'), 'success'];
    case 'declined':
      return [t('airdropDeclined'), 'warning'];
    case 'cancelled':
      return [t('airdropCancelled'), 'info'];
    default:
      return failText(s.reason);
  }
}

/** What the guest can do about it (reasons of the engine). */
function failText(reason: string): [string, 'warning' | 'error'] {
  switch (reason) {
    case 'unconfirmed':
      return [t('airdropUnsure'), 'warning'];
    case 'no_answer':
      return [t('airdropNoAnswer'), 'error'];
    case 'broken':
    case 'stalled':
    case 'unreachable':
      return [t('airdropLost'), 'error'];
    case 'gone':
    case 'receiver_changed':
      return [t('airdropGone'), 'error'];
    default:
      return [t('airdropFailed'), 'error'];
  }
}

export function openAirdrop(host: HTMLElement, photo: Photo, idle: number, onClose: () => void): void {
  const list = h('ul', { class: 'grid gap-2 empty:hidden', 'aria-label': t('airdropDevices') });
  const searching = h('p', { class: 'flex items-center gap-3 min-h-11' }, spinner(20), t('airdropSearching'));
  const tip = h('p', { class: 'text-sm text-ink/80 text-pretty' });
  tip.hidden = true;
  const status = statusLine('p');
  const cancel = h('button', { type: 'button', class: cls.ghost, onclick: () => void api.airdropCancel().catch(() => {}) }, t('airdropCancel'));
  cancel.style.display = 'none';

  let last: AirdropStatus | null = null;
  let mine = ''; // id of the send started here
  let sending = false;
  let empties = 0;
  let open = true;
  let waiting = false; // a "not ready" message is showing

  const sheet = openSheet(
    host,
    {
      title: t('airdropTitle'),
      icon: 'airdrop',
      idle,
      onClose: () => {
        open = false;
        void api.airdropLook(false).catch(() => {});
        onClose();
      },
    },
    steps(t('airdrop1'), t('airdrop2'), t('airdrop3')),
    list,
    searching,
    tip,
    h('div', { class: 'flex flex-wrap items-center gap-3' }, status, cancel),
  );

  const sendTo = async (peer: string) => {
    if (sending) return;
    sending = true;
    render(last);
    try {
      mine = (await api.airdropSend(photo.token, peer)).id;
    } catch (e) {
      sending = false;
      status.show(e instanceof Error ? e.message : t('airdropFailed'), 'error');
      render(last);
    }
  };

  const render = (a: AirdropStatus | null) => {
    const peers = a?.state === 'ready' ? a.peers : [];
    const known = new Set(peers.map((p) => p.id));
    for (const li of [...list.children] as HTMLElement[]) if (!known.has(li.dataset.id ?? '')) li.remove();
    for (const p of peers) {
      let li = [...list.children].find((c) => (c as HTMLElement).dataset.id === p.id) as HTMLElement | undefined;
      if (!li) {
        sheet.keep(idle); // somebody is here
        li = h(
          'li',
          { 'data-id': p.id, class: 'animate-enter' },
          h(
            'button',
            { type: 'button', class: cls.ghost.replace('justify-center', 'justify-start') + ' w-full text-lg', onclick: () => void sendTo(p.id) },
            icon(p.kind === 'computer' ? 'laptop' : 'phone', 22),
            h('span', { class: 'truncate' }, p.name || '?'),
          ),
        );
        list.append(li);
      }
      (li.firstElementChild as HTMLButtonElement).disabled = sending;
    }
    searching.style.display = peers.length ? 'none' : '';
    empties = peers.length ? 0 : empties + 1;
    // After ~10 s without anybody: the iPhone's own share sheet wakes AirDrop up.
    const contactsOnly = !peers.length && (a?.unwilling ?? 0) > 0;
    const tipText = t(contactsOnly ? 'airdropContactsOnly' : peers.length ? 'airdropWhich' : 'airdropTip');
    if (tip.textContent !== tipText) tip.textContent = tipText;
    tip.hidden = peers.length ? peers.length < 2 || sending : !contactsOnly && empties < 10 && a?.bluetooth !== false;

    const s = a?.send;
    if (mine && s && s.id === mine) {
      const [text, tone] = sendText(s);
      if (status.textContent !== text) status.show(text, tone);
      const running = BUSY.includes(s.state);
      cancel.style.display = running ? '' : 'none';
      if (running) sheet.keep(idle);
      else if (sending) {
        sending = false;
        for (const b of list.querySelectorAll('button')) b.disabled = false;
        // Done: make room for the next guest soon.
        if (s.state === 'sent') sheet.keep(Math.min(idle, 8));
      }
    }
    if (a && a.state !== 'ready') {
      waiting = true;
      status.show(a.message || t('airdropFailed'), a.state === 'starting' ? 'info' : 'warning');
    } else if (waiting) {
      waiting = false;
      if (!sending) status.replaceChildren();
    }
  };

  // Search while the sheet is open; the server stops on its own if we vanish.
  let ticks = 0;
  const poll = async () => {
    if (!open) return;
    try {
      if (ticks++ % 15 === 0) await api.airdropLook(true);
      last = await api.getAirdrop();
      if (open) render(last);
    } catch {
      /* keep the last list */
    }
    if (open) window.setTimeout(poll, 1000);
  };
  void poll();
}
