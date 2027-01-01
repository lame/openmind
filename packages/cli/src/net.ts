import { EXIT, Failure } from './failure.ts';
import { SECOND } from './time.ts';
import type { Answer, Asked, World } from './world.ts';

const TRIES = 3;
/** Longer than this nobody waits in silence. */
const LONGEST_WAIT = 30 * SECOND;

const isPassing = ({ status }: Answer) => [429, 502, 503, 504].includes(status);

type Tried = { readonly answer: Answer } | { readonly answer: null; readonly why: string };

async function once(world: World, address: string, asked: Asked): Promise<Tried> {
  try {
    return { answer: await world.ask(address, asked) };
  } catch (failure) {
    return { answer: null, why: failure instanceof Error ? failure.message : String(failure) };
  }
}

/** What is recorded of a token on its way should never open, also not to a quantum computer. */
function mustKnowHybrid(world: World, address: string): void {
  if (new URL(address).protocol !== 'https:' || world.knowsHybrid()) {
    return;
  }
  throw new Failure(
    EXIT.refused,
    'old_node',
    'This Node.js cannot make connections that withstand quantum computers.',
    { next: ['Install the newest Node.js 22 or 24 from https://nodejs.org.'] },
  );
}

/**
 * Asks, and tries again when there was no answer. `tries` is 1 for what must not arrive twice. A
 * change has a key of its own, so it may.
 */
export async function ask(
  world: World,
  address: string,
  asked: Asked,
  tries = TRIES,
): Promise<Answer> {
  mustKnowHybrid(world, address);
  let last: Tried = { answer: null, why: '' };
  for (let tried = 1; tried <= tries; tried += 1) {
    last = await once(world, address, asked);
    const { answer } = last;
    if (answer !== null && !isPassing(answer)) {
      return answer;
    }
    if (tried < tries) {
      const said = (answer?.retryAfter ?? 0) * SECOND;
      await world.wait(Math.min(Math.max(said, tried * SECOND), LONGEST_WAIT));
    }
  }
  if (last.answer === null) {
    const { host } = new URL(address);
    throw new Failure(
      EXIT.unreachable,
      'no_answer',
      `${host} does not answer: ${last.why.replace(/\.+$/, '')}.`,
    );
  }
  return last.answer;
}
