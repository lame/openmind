import { expect, it } from 'vitest';
import { connect } from './client.ts';
import { begunBefore, sendVideo, type VideoWay } from './send-video.ts';

const PLACE = 'https://upload.example/tus/1';
const MIB = 1024 * 1024;
const started = { video_id: 'vid_1', upload_url: PLACE, until: '2027-01-05T19:00:00Z' };

/** A file of a size, without its bytes. */
function film(size: number): File {
  const file = new File([], 'flow.mp4', { type: 'video/mp4', lastModified: 7 });
  Object.defineProperty(file, 'size', { value: size });
  return file;
}

const at = (offset: number) => new Response(null, { headers: { 'Upload-Offset': String(offset) } });

/** A service that gives these answers one after another, and what was asked of it. */
function surroundings(answers: (Response | 'lost')[], kept: Record<string, string> = {}) {
  const asked: string[] = [];
  const progress: number[] = [];
  const pauses: number[] = [];
  const api = connect((address, request) => {
    if (address === '/api/v1/videos/start' || address === '/api/v1/videos/check') {
      asked.push(address.replace('/api/v1/videos/', ''));
      return Promise.resolve(Response.json(address.endsWith('start') ? started : {}));
    }
    const headers = new Headers(request?.headers);
    expect(request).toMatchObject({ credentials: 'omit', referrerPolicy: 'no-referrer' });
    expect(headers.get('Tus-Resumable')).toBe('1.0.0');
    asked.push([request?.method, headers.get('Upload-Offset')].filter(Boolean).join(' '));
    const answer = answers.shift() ?? 'lost';
    return answer === 'lost' ? Promise.reject(new TypeError('lost')) : Promise.resolve(answer);
  });
  const store = new Map(Object.entries(kept));
  const way: VideoWay = {
    onProgress: (share) => progress.push(share),
    lasting: {
      read: (name) => store.get(name) ?? null,
      put: (name, text) => void store.set(name, text),
      drop: (name) => void store.delete(name),
    },
    lengthOf: () => Promise.resolve(61.2),
    pause: (milliseconds) => {
      pauses.push(milliseconds);
      return Promise.resolve();
    },
    now: () => new Date('2027-01-05T14:00:00Z'),
  };
  return { api, way, asked, progress, pauses, store };
}

const copy = { en: { title: 'Flow', description: '' } };
const NAME = `openmind-video flow.mp4 ${String(50 * MIB)} 7`;

it('sends a video piece by piece, and forgets where it went', async () => {
  const around = surroundings([at(0), at(20 * MIB), at(40 * MIB), at(50 * MIB)]);
  const file = film(50 * MIB);
  expect(await sendVideo(around.api, { file, copy }, around.way)).toMatchObject({ type: 'ok' });
  expect(around.asked).toEqual([
    'start',
    'HEAD',
    'PATCH 0',
    `PATCH ${String(20 * MIB)}`,
    `PATCH ${String(40 * MIB)}`,
    'check',
  ]);
  expect(around.progress).toEqual([0, 0.4, 0.8, 1]);
  expect(around.store.size).toBe(0);
});

it('asks how much arrived after a lost answer', async () => {
  const around = surroundings([at(0), 'lost', at(20 * MIB), at(40 * MIB), at(50 * MIB)]);
  await sendVideo(around.api, { file: film(50 * MIB), copy }, around.way);
  expect(around.asked).toEqual([
    'start',
    'HEAD',
    'PATCH 0',
    'HEAD',
    `PATCH ${String(20 * MIB)}`,
    `PATCH ${String(40 * MIB)}`,
    'check',
  ]);
  expect(around.pauses).toEqual([2_000]);
});

it('gives up after a while, and goes on later from there', async () => {
  const file = film(50 * MIB);
  const lost = surroundings([at(20 * MIB)]);
  expect(await sendVideo(lost.api, { file, copy }, lost.way)).toEqual({ type: 'offline' });
  expect(lost.pauses.at(-1)).toBe(30_000);
  expect(begunBefore(file, lost.way)).toEqual({ ...started, copy });
  const again = surroundings([at(40 * MIB), at(50 * MIB)], Object.fromEntries(lost.store));
  expect(await sendVideo(again.api, { file, copy }, again.way)).toMatchObject({ type: 'ok' });
  expect(again.asked).toEqual(['HEAD', `PATCH ${String(40 * MIB)}`, 'check']);
});

it('does not go on without end where nothing more arrives', async () => {
  const stuck = Array.from({ length: 30 }, () => at(20 * MIB));
  const around = surroundings(stuck);
  const file = film(50 * MIB);
  expect(await sendVideo(around.api, { file, copy }, around.way)).toEqual({ type: 'offline' });
  expect(around.asked).toHaveLength(10);
  expect(around.pauses).toHaveLength(8);
});

it('begins anew where the service gave the first try up', async () => {
  const gone = new Response(null, { status: 404 });
  const around = surroundings([gone, at(0), at(9)], {
    [`openmind-video flow.mp4 9 7`]: JSON.stringify({ ...started, copy }),
  });
  expect(await sendVideo(around.api, { file: film(9), copy }, around.way)).toMatchObject({
    type: 'ok',
  });
  expect(around.asked).toEqual(['HEAD', 'start', 'HEAD', 'PATCH 0', 'check']);
});

it('does not go on with what is too old, or is no such thing', () => {
  const file = film(50 * MIB);
  const old = JSON.stringify({ ...started, until: '2027-01-05T13:00:00Z' });
  for (const kept of [old, '{', '7', '{"video_id":"vid_1"}']) {
    expect(begunBefore(file, surroundings([], { [NAME]: kept }).way)).toBeUndefined();
  }
});
