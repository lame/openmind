import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { type Owner, openStudio } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
let owner: Owner;
beforeAll(async () => {
  owner = await openStudio(server);
});
afterAll(() => server.close());

const knock = (headers: Record<string, string>) =>
  server.fetch('/api/v1/live-updates', { headers: { Upgrade: 'websocket', ...headers } });

it('tells a listener of each change, and nothing but a number', async () => {
  const { webSocket: socket } = await knock({ cookie: owner.cookie(), Origin: owner.origin });
  if (socket === null) {
    throw new Error('no socket');
  }
  const heard: number[] = [];
  let isOver = false;
  socket.addEventListener('message', ({ data }) => heard.push(Number(data)));
  socket.addEventListener('close', () => {
    isOver = true;
  });
  socket.accept();
  await expect.poll(() => heard.length, { timeout: 20_000 }).toBe(1);
  await owner.post('/api/v1/tags/create', { name: 'Regulars', color: '#336699' });
  await expect.poll(() => heard.length, { timeout: 20_000 }).toBe(2);
  expect(heard[1]).toBeGreaterThan(heard[0] ?? Number.NaN);
  await owner.post('/api/v1/auth/sign-out', {});
  // The local runtime ends the connection only when the object goes to sleep.
  await expect.poll(() => isOver, { timeout: 20_000 }).toBe(true);
}, 30_000);

it('lets no stranger listen, and no page of another site', async () => {
  const nobody = await knock({ Origin: owner.origin });
  expect(nobody.status).toBe(401);
  const elsewhere = await knock({ cookie: owner.cookie(), Origin: 'https://elsewhere.example' });
  expect(elsewhere.status).toBe(403);
});
