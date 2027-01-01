import { expect, it } from 'vitest';
import { connect } from './client.ts';

const answering = (status: number, body: string) =>
  connect(() => Promise.resolve(new Response(body, { status })));

it('gives the answer, the problem, or says there is no connection', async () => {
  const problem = { code: 'not_set_up', status: 503, reference: 'ref_1' };
  expect(await answering(200, '{"name":"Harbour Yoga"}').read('/api/instance')).toEqual({
    type: 'ok',
    value: { name: 'Harbour Yoga' },
  });
  expect(await answering(503, JSON.stringify(problem)).read('/api/instance')).toEqual({
    type: 'problem',
    problem,
  });
  for (const [status, body] of [
    [502, '<h1>Bad gateway</h1>'],
    [500, '{"message":"not ours"}'],
    [200, '<h1>Sign in to the Wi-Fi</h1>'],
  ] as const) {
    expect(await answering(status, body).read('/api/instance')).toEqual({ type: 'offline' });
  }
  const lost = connect(() => Promise.reject(new TypeError('lost')));
  expect(await lost.read('/api/instance')).toEqual({ type: 'offline' });
});

it('sends a change with its key', async () => {
  const sent: (string | URL | Request | RequestInit | undefined)[] = [];
  const api = connect((path, request) => {
    sent.push(path, request);
    return Promise.resolve(Response.json({ version: 2 }));
  });
  const input = { name: 'Bay Yoga', default_language: 'en', brand: { color: null }, version: 1 };
  expect(await api.act('/api/v1/company/change', input, 'one-press')).toEqual({
    type: 'ok',
    value: { version: 2 },
  });
  expect(sent).toEqual([
    '/api/v1/company/change',
    {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'Idempotency-Key': 'one-press' },
      body: JSON.stringify(input),
    },
  ]);
});

it('puts what a question asks for in its address', async () => {
  const sent: string[] = [];
  const api = connect((path) => {
    sent.push(typeof path === 'string' ? path : 'not a path');
    return Promise.resolve(Response.json({ items: [], next: null }));
  });
  await api.read('/api/v1/people', { search: 'José & co', limit: 20, after: null });
  await api.read('/api/v1/people');
  expect(sent).toEqual(['/api/v1/people?search=Jos%C3%A9+%26+co&limit=20', '/api/v1/people']);
});
