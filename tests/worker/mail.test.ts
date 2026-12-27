import { afterAll, expect, it } from 'vitest';
import { serve } from './server.ts';
import { classFor, mailSince, openStudio, textAt } from './studio.ts';

const server = serve('crates/api/wrangler.jsonc');
afterAll(() => server.close());
/** It can be set up once. */
const studio = openStudio(server);

// News is gathered for a minute before it is told.
it('tells a client that they are booked, with a file for their calendar', {
  timeout: 120_000,
}, async () => {
  const owner = await studio;
  await owner.post('/api/v1/company/go-live', {});
  const where = await classFor(owner, 5);
  const details = { given_name: 'Zoë', family_name: 'Test' };
  const person = await owner.post('/api/v1/people/create', { details });
  const person_id = textAt(person, 'person_id');
  await owner.post('/api/v1/people/contacts/add', {
    person_id,
    address: { type: 'email', email: 'zoe@example.com' },
  });
  const since = performance.timeOrigin + performance.now();
  await owner.post('/api/v1/desk/book', { ...where, person_id });
  const wait = { timeout: 90_000, interval: 500 };
  await expect.poll(() => mailSince(since, '.txt'), wait).toContain('Hi Zoë,\n\nYou are booked:');
  const file = mailSince(since, '.ics');
  expect(file).toMatch(/^BEGIN:VCALENDAR\r\n/);
  expect(file).toContain('SUMMARY:Morning flow\r\n');
});

/** As Resend signs: base64 of an HMAC over the id, the time and the body. */
async function signed(secret: string, body: string): Promise<Record<string, string>> {
  const [id, at] = [
    'msg_1',
    String(Math.floor((performance.timeOrigin + performance.now()) / 1000)),
  ];
  const bytes = Uint8Array.from(atob(secret), (letter) => letter.charCodeAt(0));
  const how = { name: 'HMAC', hash: 'SHA-256' };
  const key = await crypto.subtle.importKey('raw', bytes, how, false, ['sign']);
  const text = new TextEncoder().encode(`${id}.${at}.${body}`);
  const signature = Buffer.from(await crypto.subtle.sign('HMAC', key, text)).toString('base64');
  return { 'svix-id': id, 'svix-timestamp': at, 'svix-signature': `v1,${signature}` };
}

it('hears from Resend that an address is gone, and from nobody else', {
  timeout: 60_000,
}, async () => {
  const owner = await studio;
  const secret = btoa('a made-up secret of Resend');
  const details = { given_name: 'Yves', family_name: 'Test' };
  const person_id = textAt(await owner.post('/api/v1/people/create', { details }), 'person_id');
  const address = { type: 'email', email: 'yves@example.com' };
  await owner.post('/api/v1/people/contacts/add', { person_id, address });
  const data = { to: ['yves@example.com'], bounce: { type: 'Permanent' } };
  const body = JSON.stringify({ type: 'email.bounced', data });
  const tell = async (key: string) => {
    const headers = await signed(key, body);
    return (await server.fetch('/hooks/resend', { method: 'POST', headers, body })).status;
  };
  expect(await tell(secret)).toBe(404);
  const place = { of: 'live' };
  const value = `whsec_${secret}`;
  await owner.post('/api/v1/variables/save', { name: 'RESEND_NEWS_KEY', place, value });
  expect(await tell(btoa('another secret'))).toBe(403);
  const read = () => owner.get(`/api/v1/people/consents?person_id=${person_id}`);
  expect(await read()).toMatchObject({ comes_back_since: null });
  expect(await tell(secret)).toBe(200);
  expect(textAt(await read(), 'comes_back_since')).toMatch(/^20/);
});

it('hears from Amazon at an address that nobody else knows', { timeout: 60_000 }, async () => {
  const owner = await studio;
  const details = { given_name: 'Uma', family_name: 'Test' };
  const person_id = textAt(await owner.post('/api/v1/people/create', { details }), 'person_id');
  const address = { type: 'email', email: 'uma@example.com' };
  await owner.post('/api/v1/people/contacts/add', { person_id, address });
  const bounce = {
    bounceType: 'Permanent',
    bouncedRecipients: [{ emailAddress: 'uma@example.com' }],
  };
  const body = JSON.stringify({
    Type: 'Notification',
    TopicArn: 'arn:aws:sns:us-east-1:0:returned-mail',
    Message: JSON.stringify({ eventType: 'Bounce', bounce }),
  });
  const tell = async (key: string) =>
    (await server.fetch(`/hooks/ses/${key}`, { method: 'POST', body })).status;
  const value = 'a-made-up-key-of-32-letters-long';
  expect(await tell(value)).toBe(404);
  await owner.post('/api/v1/variables/save', {
    name: 'SES_NEWS_KEY',
    place: { of: 'live' },
    value,
  });
  expect(await tell('another')).toBe(403);
  expect(await tell(value)).toBe(200);
  const read = await owner.get(`/api/v1/people/consents?person_id=${person_id}`);
  expect(textAt(read, 'comes_back_since')).toMatch(/^20/);
});
