import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { serve } from './server.ts';

const server = serve('tests/worker/wrangler.jsonc');
beforeAll(() => server.listen());
afterAll(() => server.close());

const ask = async (name: string, what: string) => {
  const response = await server.fetch(`/PLATFORM/${name}/${what}`);
  return { status: response.status, text: await response.text() };
};

describe('the platform', () => {
  it('runs an alarm, which can write', async () => {
    await ask('alarm', 'alarm');
    await expect.poll(async () => (await ask('alarm', 'notes')).text).toBe('1');
  });

  it('keeps files in a bucket, as our tests do in memory', async () => {
    expect(await ask('files', 'files')).toEqual({ status: 200, text: '' });
  });

  it('keeps a socket and its tags while the object sleeps', async () => {
    const response = await server.fetch('/PLATFORM/socket/socket', {
      headers: { Upgrade: 'websocket' },
    });
    const socket = response.webSocket;
    if (!socket) {
      throw new Error('no socket');
    }
    const heard: unknown[] = [];
    socket.addEventListener('message', ({ data }) => heard.push(data));
    socket.accept();
    socket.send('hello');
    await expect.poll(() => heard).toEqual(['studio:1:schedule 2']);

    await server
      .getWorker()
      .evictDurableObject('PLATFORM', { name: 'socket', webSockets: 'hibernate' });
    socket.send('hello');
    // The count starts again, so this is a new copy of the object with the same socket.
    await expect.poll(() => heard).toEqual(['studio:1:schedule 2', 'studio:1:schedule 1']);
    socket.close();
  });

  it('answers a recovery bookmark, though only the real platform can go back to one', async () => {
    await ask('bookmark', 'note');
    const { text } = await ask('bookmark', 'bookmark');
    expect(text).toMatch(/^[0-9a-f]{8}-[0-9a-f]{8}-[0-9a-f]{8}-[0-9a-f]{32}$/);
  });

  it('loses every request on its way when one panics, but keeps what was saved', async () => {
    const slow = ask('panic', 'slow');
    await expect.poll(async () => (await ask('panic', 'notes')).text).toBe('1');
    // It writes a second note and panics before the platform has confirmed the write. Whether that
    // note stays is a race inside the platform: on a busy computer it does. The first always stays.
    const panic = await ask('panic', 'panic');
    expect([panic.status, (await slow).status]).toEqual([500, 500]);
    // One that comes while the old copy goes down is lost with it, and on a busy computer that takes a
    // while. The first answer is that of a new copy, which has seen nothing before.
    await expect
      .poll(() => ask('panic', 'seen'), { timeout: 20_000 })
      .toEqual({ status: 200, text: '1' });
    const notes = await ask('panic', 'notes');
    expect(notes.status).toBe(200);
    expect(['1', '2']).toContain(notes.text);
  });
});
