// How a print is going, told to the guest who waits for it.

import { api } from './api';
import { t } from './i18n';
import { statusLine } from './ui';

/** Shows the progress until the photo is printed, the printer gives up or the page is gone. */
export async function followPrint(job: { job_id: number; status: string }, line: ReturnType<typeof statusLine>): Promise<void> {
  let { status } = job;
  let message: string | null = null;
  if (status !== 'done') line.show(t('printing'), 'success');
  while (status === 'printing' || status === 'queued') {
    await new Promise((r) => setTimeout(r, 2000));
    if (!line.isConnected) return;
    try {
      ({ status, message } = await api.printJob(job.job_id));
    } catch {
      /* the next round tries again */
    }
  }
  if (status === 'error') line.show(message ? `${t('printError')}: ${message}` : t('printError'), 'error');
  else line.show(t('printed'), 'success');
}
