import { type Api, isPassing, type Outcome, type Schemas } from './client.ts';

type Media = Schemas['MediaInfo'];
type Started = Schemas['ClipStarted'];

export interface FileToSend {
  readonly title: string;
  readonly file: Blob;
}

/** How often each step is tried. A phone loses its connection now and then. */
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

/** What came of each video so far, so that sending it once more goes on where it stopped. */
const begun = new WeakMap<Blob, { readonly upload: Started; readonly next: number }>();

async function sendClip(api: Api, what: FileToSend, way: Way): Promise<Outcome<Media>> {
  const outcome = await sendParts(api, what, way);
  if (!isWorthAnotherTry(outcome)) {
    begun.delete(what.file);
  }
  return outcome;
}

async function sendParts(api: Api, { title, file }: FileToSend, way: Way): Promise<Outcome<Media>> {
  const pause = way.pause ?? pauseFor;
  const before = begun.get(file);
  const start = { title, bytes: file.size };
  const started: Outcome<Started> =
    before === undefined
      ? await api.act('/api/v1/marketing/media/clips/start', start, crypto.randomUUID())
      : { type: 'ok', value: before.upload };
  if (started.type !== 'ok') {
    return started;
  }
  const upload = started.value;
  if (before !== undefined) {
    way.onProgress(before.next / upload.parts);
  }
  const { upload_id, part_bytes, parts } = upload;
  for (let number = before?.next ?? 0; number < parts; number += 1) {
    begun.set(file, { upload, next: number });
    const from = number * part_bytes;
    const part = file.slice(from, from + part_bytes);
    const about = { upload_id, number: String(number) };
    const sent = await often(
      () => api.send('/api/v1/marketing/media/clips/part', about, part),
      pause,
    );
    if (sent.type !== 'ok') {
      return sent;
    }
    way.onProgress((number + 1) / parts);
  }
  begun.set(file, { upload, next: parts });
  return often(
    () => api.send('/api/v1/marketing/media/clips/finish', { upload_id }, new Blob()),
    pause,
  );
}

async function often<T>(
  send: () => Promise<Outcome<T>>,
  pause: (milliseconds: number) => Promise<void>,
): Promise<Outcome<T>> {
  let sent = await send();
  for (let tried = 1; tried < TRIES && isWorthAnotherTry(sent); tried += 1) {
    await pause(1000 * 2 ** tried);
    sent = await send();
  }
  return sent;
}

/** `wrong_moment`: the server still works on the try whose answer was lost. */
const isWorthAnotherTry = (outcome: Outcome<unknown>): boolean =>
  isPassing(outcome) || (outcome.type === 'problem' && outcome.problem.code === 'wrong_moment');
