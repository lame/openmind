import { expect, it } from 'vitest';
import type { Api, Outcome } from './client.ts';
import { connect } from './client.ts';
import { sendFile } from './send-file.ts';

const problem = (code: string) => Response.json({ code, reference: 'ref_1' }, { status: 409 });

/** Answers the parts and the end with these, one after another, then well. */
function server(parts: (Response | 'lost')[]) {
  const got: string[] = [];
  const send = async (path: RequestInfo | URL, request?: RequestInit): Promise<Response> => {
    const at = typeof path === 'string' ? path : '';
    if (at.endsWith('/start')) {
      return Response.json({ upload_id: 'fil_1', part_bytes: 4, parts: 3 });
    }
    if (at.includes('/part') || at.includes('/finish')) {
      const next = parts.shift();
      if (next === 'lost') {
        throw new TypeError('lost');
      }
      if (next !== undefined) {
        return next;
      }
    }
    const text = request?.body instanceof Blob ? await request.body.text() : '';
    got.push(`${at.split('/').at(-1) ?? ''} ${text}`);
    return Response.json({ media_id: 'med_1' });
  };
  const api: Api = connect(send);
  return { api, got };
}

const clip = () => new Blob(['0123456789'], { type: 'video/mp4' });

async function sendTo(
  api: Api,
  file = clip(),
  small: Blob | null = null,
): Promise<{ outcome: Outcome<unknown>; seen: number[] }> {
  const seen: number[] = [];
  const way = {
    onProgress: (sent: number) => seen.push(sent),
    pause: () => Promise.resolve(),
    shrink: () => Promise.resolve(small),
  };
  return { outcome: await sendFile(api, { title: 'Clip', file }, way), seen };
}

it('sends a video in parts, and a lost part again', async () => {
  const { api, got } = server(['lost', problem('wrong_moment')]);
  const { outcome, seen } = await sendTo(api);
  expect(outcome).toMatchObject({ type: 'ok', value: { media_id: 'med_1' } });
  expect(got).toEqual([
    'part?upload_id=fil_1&number=0 0123',
    'part?upload_id=fil_1&number=1 4567',
    'part?upload_id=fil_1&number=2 89',
    'finish?upload_id=fil_1 ',
  ]);
  expect(seen).toEqual([1 / 3, 2 / 3, 1]);
});

it('stops when a part is refused, or the connection stays away', async () => {
  const no = server([problem('not_found')]);
  expect((await sendTo(no.api)).outcome).toMatchObject({ problem: { code: 'not_found' } });
  const away = server(['lost', 'lost', 'lost', 'lost', 'lost']);
  expect((await sendTo(away.api)).outcome).toEqual({ type: 'offline' });
  expect([...no.got, ...away.got]).toEqual([]);
});

it('goes on where it stopped when the same video is sent again', async () => {
  const lost = Array<'lost'>(5).fill('lost');
  const file = clip();
  const { api, got } = server([Response.json({}), ...lost]);
  expect((await sendTo(api, file)).outcome).toEqual({ type: 'offline' });
  expect((await sendTo(api, file)).outcome).toMatchObject({ type: 'ok' });
  expect(got.map((step) => step.split(' ').at(-1))).toEqual(['4567', '89', '']);
});

it('sends a small copy after a picture, unless there is one or none can be made', async () => {
  const photo = new Blob(['photo'], { type: 'image/jpeg' });
  const small = new Blob(['small']);
  const one = server([]);
  expect((await sendTo(one.api, photo, small)).outcome.type).toBe('ok');
  expect(one.got).toEqual(['file?title=Clip photo', 'small?media_id=med_1 small']);
  const other = server([]);
  await sendTo(other.api, photo);
  expect(other.got).toEqual(['file?title=Clip photo']);
  const known = connect(() =>
    Promise.resolve(Response.json({ media_id: 'med_1', small_address: '/small' })),
  );
  expect((await sendTo(known, photo, small)).outcome).toMatchObject({
    value: { small_address: '/small' },
  });
});
