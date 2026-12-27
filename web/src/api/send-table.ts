import type { Api, Outcome } from './client.ts';
import { often, pauseFor } from './send-file.ts';

export interface TableWay {
  /** From 0 to 1. */
  readonly onProgress: (sent: number) => void;
  readonly pause?: (milliseconds: number) => Promise<void>;
}

/**
 * Sends a file of an import in the parts that the server asks for. If it stops halfway, the rest
 * cannot follow later, because the file may have changed meanwhile. So what arrived is taken away.
 */
export async function sendTable(
  api: Api,
  importId: string,
  file: File,
  { onProgress, pause = pauseFor }: TableWay,
): Promise<Outcome<unknown>> {
  const about = { import_id: importId, name: file.name, bytes: file.size };
  const started = await api.act('/api/v1/imports/files/start', about, crypto.randomUUID());
  if (started.type !== 'ok') {
    return started;
  }
  const { file_id, part_bytes, parts } = started.value;
  for (let number = 0; number < parts; number += 1) {
    const from = number * part_bytes;
    const part = file.slice(from, from + part_bytes);
    const which = { file_id, number: String(number) };
    const sent = await often(() => api.send('/api/v1/imports/files/part', which, part), pause);
    if (sent.type !== 'ok') {
      await api.act('/api/v1/imports/files/set', { file_id, layout: null }, crypto.randomUUID());
      return sent;
    }
    onProgress((number + 1) / parts);
  }
  return { type: 'ok', value: null };
}
