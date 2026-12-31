import type { Api, Outcome, Schemas } from './client.ts';

type Started = Schemas['VideoStarted'];

export interface VideoToSend {
  readonly file: File;
  readonly copy: Schemas['StartVideo']['copy'];
}

/** What stays on this device after the page is closed. */
export interface Lasting {
  read(name: string): string | null;
  put(name: string, text: string): void;
  drop(name: string): void;
}

/** What the page has around it. */
export interface VideoWay {
  /** From 0 to 1. */
  readonly onProgress: (sent: number) => void;
  readonly lasting: Lasting;
  /** In seconds. `null` if this browser cannot play the file. */
  readonly lengthOf: (file: Blob) => Promise<number | null>;
  readonly pause: (milliseconds: number) => Promise<void>;
  readonly now: () => Date;
}

/** The service takes no smaller ones, and wants a multiple of 256 KiB. */
const PIECE = 20 * 1024 * 1024;
/** How often in a row it is tried without getting further. */
const TRIES = 8;
const LONGEST_PAUSE = 30_000;

/** The same file chosen again is known by this. */
const nameOf = (file: File): string =>
  `openmind-video ${file.name} ${String(file.size)} ${String(file.lastModified)}`;

/** What is kept of an upload that has begun: where it goes, and what the video is called. */
type Begun = Started & { readonly copy?: VideoToSend['copy'] };

const isBegun = (value: unknown): value is Begun =>
  typeof value === 'object' &&
  value !== null &&
  ['video_id', 'upload_url', 'until'].every(
    (field) => typeof Object.getOwnPropertyDescriptor(value, field)?.value === 'string',
  );

/** Where this file was going before, if it can go on. */
export function begunBefore(file: File, { lasting, now }: Pick<VideoWay, 'lasting' | 'now'>) {
  try {
    const kept: unknown = JSON.parse(lasting.read(nameOf(file)) ?? 'null');
    return isBegun(kept) && Date.parse(kept.until) > now().getTime() ? kept : undefined;
  } catch {
    return undefined;
  }
}

/** What came of one request to the service. */
type Step = { readonly at: number } | 'try_again' | 'gone';

/** The protocol is tus: ask how much is there, then send the next piece from that byte on. */
const TUS = { 'Tus-Resumable': '1.0.0' };

async function ask(
  api: Api,
  address: string,
  { method, headers = {}, body }: { method: string; headers?: Record<string, string>; body?: Blob },
): Promise<Step> {
  const request = { method, headers: { ...TUS, ...headers }, ...(body && { body }) };
  const answer = await api.outside(address, request);
  if (answer === null || answer.status >= 500 || [409, 423, 429].includes(answer.status)) {
    return 'try_again';
  }
  const at = Number.parseInt(answer.headers.get('Upload-Offset') ?? '', 10);
  return answer.ok && Number.isSafeInteger(at) ? { at } : 'gone';
}

const sendPiece = (api: Api, address: string, file: File, at: number): Promise<Step> =>
  ask(api, address, {
    method: 'PATCH',
    headers: { 'Upload-Offset': String(at), 'Content-Type': 'application/offset+octet-stream' },
    body: file.slice(at, at + PIECE),
  });

async function sendAll(
  api: Api,
  address: string,
  file: File,
  way: VideoWay,
): Promise<'sent' | 'lost' | 'gone'> {
  let at: number | undefined;
  for (let tried = 0; tried < TRIES; ) {
    // After a lost answer only the service knows how much arrived.
    const step: Step =
      at === undefined
        ? await ask(api, address, { method: 'HEAD' })
        : await sendPiece(api, address, file, at);
    if (step === 'gone') {
      return step;
    }
    if (step === 'try_again') {
      at = undefined;
      tried += 1;
      await way.pause(Math.min(1000 * 2 ** tried, LONGEST_PAUSE));
      continue;
    }
    const isStuck = at !== undefined && step.at <= at;
    if (isStuck) {
      tried += 1;
      await way.pause(Math.min(1000 * 2 ** tried, LONGEST_PAUSE));
    } else if (at !== undefined) {
      tried = 0;
    }
    at = step.at;
    way.onProgress(at / file.size);
    if (at >= file.size) {
      return 'sent';
    }
  }
  return 'lost';
}

async function start(
  api: Api,
  { file, copy }: VideoToSend,
  way: VideoWay,
): Promise<Outcome<Started>> {
  const seconds = await way.lengthOf(file);
  const input = { copy, bytes: file.size, seconds: seconds === null ? null : Math.ceil(seconds) };
  const started = await api.act('/api/v1/videos/start', input, crypto.randomUUID());
  if (started.type === 'ok') {
    way.lasting.put(nameOf(file), JSON.stringify({ ...started.value, copy }));
  }
  return started;
}

/**
 * Sends a video from this device straight to the service that keeps it. The same file, chosen again
 * after the connection or the page was lost, goes on where it stopped.
 */
export async function sendVideo(
  api: Api,
  what: VideoToSend,
  way: VideoWay,
): Promise<Outcome<unknown>> {
  const { file } = what;
  const before = begunBefore(file, way);
  const started: Outcome<Started> =
    before === undefined ? await start(api, what, way) : { type: 'ok', value: before };
  if (started.type !== 'ok') {
    return started;
  }
  const went = await sendAll(api, started.value.upload_url, file, way);
  if (went === 'lost') {
    return { type: 'offline' };
  }
  way.lasting.drop(nameOf(file));
  if (went === 'gone') {
    // It was given up there. Begun anew, it has to be sent from its first byte.
    const copy = before?.copy;
    // Whoever goes on types no title again, so the one from the first try counts.
    return copy === undefined ? { type: 'offline' } : sendVideo(api, { file, copy }, way);
  }
  // So that staff see at once that it is being made ready. If this fails, the server looks by itself.
  await api.act('/api/v1/videos/check', {}, crypto.randomUUID());
  return { type: 'ok', value: null };
}
