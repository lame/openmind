import { expect, it } from 'vitest';
import { readWebhook } from './webhook.ts';

// Made with another program: printf '%s' "$t.$body" | openssl dgst -sha256 -hmac "$secret"
const body = '{"id":"evt_7","seq":7,"kind":"order.paid","at":"2027-01-05T14:33:10Z","ids":{}}';
const secret = 'ows_made-up-for-this-test-and-long-enough';
const mark = '54ef88ed62f3a72c4578c954e601c6e1af36c7d03640a759e6274edc13277427';
const now = 1_799_159_591_000;
const signature = `t=1799159591,v1=${mark}`;
const good = { body, secret, now, signature };

it('reads what Openmind signed', async () => {
  expect(await readWebhook(good)).toMatchObject({ id: 'evt_7', kind: 'order.paid' });
});

it('takes either mark while a secret is replaced', async () => {
  const two = `t=1799159591,v1=${'0'.repeat(64)},v1=${mark}`;
  expect(await readWebhook({ ...good, signature: two })).not.toBeNull();
});

it.each([
  ['another text', { body: body.replace('7', '8') }],
  ['another secret', { secret: `${secret}!` }],
  ['no header', { signature: null }],
  ['a header without a time', { signature: `v1=${mark}` }],
  ['a header without a mark', { signature: 't=1799159591' }],
  ['a time that is no number', { signature: `t=soon,v1=${mark}` }],
  ['a mark that is no mark', { signature: 't=1799159591,v1=zz' }],
  ['what is older than five minutes', { now: now + 301_000 }],
  ['what is from the future', { now: now - 301_000 }],
])('refuses %s', async (_what, other) => {
  expect(await readWebhook({ ...good, ...other })).toBeNull();
});
