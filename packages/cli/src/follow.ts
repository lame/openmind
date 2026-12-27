import { type Call, note, print, same } from './command.ts';
import { EXIT, type Exit, Failure } from './failure.ts';
import type { Instance } from './instance.ts';
import { type Fields, fieldsOf, textOf } from './json.ts';
import { MINUTE, SECOND } from './time.ts';
import type { World } from './world.ts';

const ENDS: Readonly<Record<string, Exit>> = {
  applied: EXIT.done,
  refused: EXIT.refused,
  expired: EXIT.refused,
};

interface Followed {
  readonly id: string;
  readonly minutes: number;
  /** The proposal as it was made, if this command made it. */
  readonly made?: Fields;
}

/** One look at it. A failure if there was no answer: the person may still be deciding. */
async function look(instance: Instance, world: World, id: string): Promise<Fields | Failure> {
  try {
    const ran = await instance.run('get_change_set', { change_set_id: id }, world.random());
    return ran.type === 'done' ? fieldsOf(ran.answer) : ran.set;
  } catch (failure) {
    if (failure instanceof Failure && failure.exit === EXIT.unreachable) {
      return failure;
    }
    throw failure;
  }
}

/** Asks how a proposal stands, less often the longer it takes. Prints how it ended. */
export async function waitFor(
  call: Pick<Call, 'world' | 'common'>,
  instance: Instance,
  { id, minutes, made }: Followed,
): Promise<Exit> {
  const { world } = call;
  const until = world.now() + minutes * MINUTE;
  let pause = 2 * SECOND;
  let seen = made;
  let isLost = false;
  for (;;) {
    const said = await look(instance, world, id);
    if (!(said instanceof Failure)) {
      seen = said;
    } else if (!isLost) {
      note(call, `${said.message} Trying again until the time is over.`);
    }
    isLost = said instanceof Failure;
    const state = textOf(fieldsOf(seen)['state']);
    const exit = ENDS[state];
    if (exit !== undefined || world.now() + pause > until) {
      print(call, seen ?? unknown(call, id));
      note(call, exit === undefined ? stillOpen(call, id, isLost) : `The proposal was ${state}.`);
      return exit ?? EXIT.waits;
    }
    await world.wait(pause);
    pause = Math.min(pause * 1.5, 20 * SECOND);
  }
}

/** Not one answer came, so nothing is known: the person may have agreed long ago. */
function unknown(call: Pick<Call, 'common'>, id: string): never {
  const message = `There was no answer, so it is not known how ${id} stands.`;
  throw new Failure(EXIT.unreachable, 'no_answer', message, {
    next: [`Ask again later: openmind wait ${id}${same(call)}`],
  });
}

export function stillOpen(call: Pick<Call, 'common'>, id: string, isLost = false): string {
  const how = isLost
    ? 'It was proposed, but the last look got no answer, so it may be decided by now.'
    : 'It is proposed, and nothing is changed yet. A person has to agree at its address.';
  return `${how} Do not run it again. Follow it with: openmind wait ${id}${same(call)}`;
}
