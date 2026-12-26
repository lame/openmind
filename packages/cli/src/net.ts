import { EXIT, Failure } from './failure.ts';
import { SECOND } from './time.ts';
import type { Answer, Asked, World } from './world.ts';

const TRIES = 3;
/** Longer than this nobody waits in silence. */
const LONGEST_WAIT = 30 * SECOND;

const isPassing = ({ status }: Answer) => [429, 502, 503, 504].includes(status);

async function once(world: World, address: string, asked: Asked): Promise<Answer | null> {
  try {
    return await world.ask(address, asked);
  } catch {
    return null;
  }
}

/**
 * Asks, and tries again when there was no answer. Only for what may arrive twice: reading, a change
 * with a key of its own, and a refresh token, which Openmind takes twice within a minute.
 */
export async function ask(world: World, address: string, asked: Asked): Promise<Answer> {
  let answer: Answer | null = null;
  for (let tried = 1; tried <= TRIES; tried += 1) {
    answer = await once(world, address, asked);
    if (answer !== null && !isPassing(answer)) {
      return answer;
    }
    if (tried < TRIES) {
      const said = (answer?.retryAfter ?? 0) * SECOND;
      await world.wait(Math.min(Math.max(said, tried * SECOND), LONGEST_WAIT));
    }
  }
  if (answer === null) {
    throw new Failure(EXIT.unreachable, 'no_answer', `${new URL(address).host} does not answer.`);
  }
  return answer;
}
