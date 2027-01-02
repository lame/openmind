import { setTimeout as sleep } from 'node:timers/promises';
import { at, type Reachable, textAt } from '../../worker/studio.ts';
import type { Rush } from './plan.ts';

/**
 * Everyone asks from one network here, and one network may try 30 times a minute: a sign-in asks
 * twice, and so does each start to pay that is pressed twice. So only a few sign in, slowly.
 */
const BETWEEN = 5_000;
export const SIGNED_BOOKERS = 20;
export const SIGNED_BUYERS = 10;

/** Which people of the crowd sign in, by their place in it. The others are booked by the desk. */
export function whoSignsIn(rushes: readonly Rush[]): ReadonlySet<number> {
  const signed = new Set<number>();
  const add = (first: number, most: number, count: number) => {
    for (let number = first; number < first + Math.min(most, count); number += 1) {
      signed.add(number);
    }
  };
  let first = 0;
  for (const { people, withinMs } of rushes) {
    const beside = Math.floor(withinMs / 2_000);
    add(first, people, SIGNED_BOOKERS);
    // After those who book, who buy at the desk, and who leave late.
    first += people + 2 * beside;
    add(first, beside, SIGNED_BUYERS);
    first += beside;
  }
  return signed;
}

/** Signs a client in with the code from their email, which a try-out studio keeps. */
export async function signsIn(server: Reachable, number: number): Promise<string> {
  const email = `client.${String(number)}@example.com`;
  const { origin } = (await server.listen()).url;
  const press = async (step: 'start' | 'finish', input: object) => {
    const answer = await server.fetch(`/api/v1/auth/email/${step}`, {
      method: 'POST',
      headers: {
        Origin: origin,
        'Idempotency-Key': `rush-sign-in-${step}-${String(number).padStart(6, '0')}`,
      },
      body: JSON.stringify(input),
    });
    const told = await answer.json();
    if (answer.status !== 200) {
      throw new Error(`client ${String(number)} could not sign in: ${JSON.stringify(told)}`);
    }
    return { told, cookie: answer.headers.get('Set-Cookie')?.split(';')[0] };
  };
  const begun = await press('start', { email, language: 'en' });
  const challenge_id = textAt(begun.told, 'challenge_id');
  const code = await codeFor(server, email);
  const { cookie } = await press('finish', { challenge_id, code, client: 'web' });
  if (cookie === undefined) {
    throw new Error(`client ${String(number)} got no cookie`);
  }
  await sleep(BETWEEN);
  return cookie;
}

async function codeFor(server: Reachable, email: string): Promise<string> {
  for (let tries = 0; tries < 20; tries += 1) {
    const answer = await server.fetch(`/api/try-out/mail?to=${encodeURIComponent(email)}`);
    const items = at(await answer.json(), ['items']);
    for (const mail of Array.isArray(items) ? items : []) {
      const code = /\b\d{4} \d{4}\b/.exec(textAt(mail, 'text'))?.[0];
      if (code !== undefined) {
        return code;
      }
    }
    await sleep(500);
  }
  throw new Error(`no code came to ${email}`);
}
