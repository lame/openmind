import type { Api, Outcome, Schemas } from './client.ts';

type Media = Schemas['MediaInfo'];
type Started = Schemas['ClipStarted'];

export interface FileToSend {
  readonly title: string;
  readonly file: Blob;
}

/** How often a part is tried. A phone loses its connection now and then. */
const TRIES = 5;

const pauseFor = (milliseconds: number): Promise<void> =>
  new Promise((resolve) => {
    setTimeout(resolve, milliseconds);
  });

export interface Way {
  /** From 0 to 1. */
  readonly onProgress: (sent: number) => void;
  readonly pause?: (milliseconds: number) => Promise<void>;
}

/** Sends a picture at once, and a video in the parts that the server asks for. */
export function sendFile(api: Api, what: FileToSend, way: Way): Promise<Outcome<Media>> {
  return what.file.type.startsWith('video/')
    ? sendClip(api, what, way)
    : api.send('/api/v1/marketing/media/file', { title: what.title }, what.file);
}

async function sendClip(api: Api, { title, file }: FileToSend, way: Way): Promise<Outcome<Media>> {
  const start = { title, bytes: file.size };
  const started = await api.act('/api/v1/marketing/media/clips/start', start, crypto.randomUUID());
  if (started.type !== 'ok') {
    return started;
  }
  const upload = started.value;
  for (let number = 0; number < upload.parts; number += 1) {
    const sent = await sendPart(api, { upload, number, file }, way.pause ?? pauseFor);
    if (sent.type !== 'ok') {
      return sent;
    }
    way.onProgress((number + 1) / upload.parts);
  }
  const { upload_id } = upload;
  return api.send('/api/v1/marketing/media/clips/finish', { upload_id }, new Blob());
}

interface Part {
  readonly upload: Started;
  readonly number: number;
  readonly file: Blob;
}

async function sendPart(
  api: Api,
  { upload, number, file }: Part,
  pause: (milliseconds: number) => Promise<void>,
): Promise<Outcome<Schemas['Done']>> {
  const from = number * upload.part_bytes;
  const part = file.slice(from, from + upload.part_bytes);
  const about = { upload_id: upload.upload_id, number: String(number) };
  let sent = await api.send('/api/v1/marketing/media/clips/part', about, part);
  for (let tried = 1; tried < TRIES && isWorthAnotherTry(sent); tried += 1) {
    await pause(1000 * 2 ** tried);
    sent = await api.send('/api/v1/marketing/media/clips/part', about, part);
  }
  return sent;
}

/** `wrong_moment`: the server still works on the try whose answer was lost. */
const isWorthAnotherTry = (outcome: Outcome<unknown>): boolean =>
  outcome.type === 'offline' ||
  (outcome.type === 'problem' &&
    ['service_unavailable', 'unavailable', 'wrong_moment'].includes(outcome.problem.code));
