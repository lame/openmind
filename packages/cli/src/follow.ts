import { type Call, note, print, same } from './command.ts';
import { EXIT, type Exit, Failure } from './failure.ts';
import type { Instance } from './instance.ts';
import { fieldsOf, type Json, textOf } from './json.ts';
import { MINUTE, SECOND } from './time.ts';
import type { World } from './world.ts';

const ENDS: Readonly<Record<string, Exit>> = {
  applied: EXIT.done,
  refused: EXIT.refused,
  expired: EXIT.refused,
};

/** One look at it. `null` if there was no answer: the person may still be deciding. */
async function look(instance: Instance, world: World, id: string): Promise<Json> {
  try {
    const ran = await instance.run('get_change_set', { change_set_id: id }, world.random());
    return ran.type === 'done' ? ran.answer : ran.set;
  } catch (failure) {
    if (failure instanceof Failure && failure.exit === EXIT.unreachable) {
      return null;
    }
    throw failure;
  }
}

/** Asks how a proposal stands, less often the longer it takes. Prints how it ended. */
export async function waitFor(
  call: Pick<Call, 'world' | 'common'>,
  instance: Instance,
  id: string,
  minutes: number,
): Promise<Exit> {
  const { world } = call;
  const until = world.now() + minutes * MINUTE;
  let pause = 2 * SECOND;
  for (;;) {
    const set = await look(instance, world, id);
    const state = textOf(fieldsOf(set)['state']);
    const exit = ENDS[state];
    if (exit !== undefined || world.now() + pause > until) {
      print(call, set ?? { change_set_id: id, state: 'unknown' });
      note(call, exit === undefined ? stillOpen(call, id) : `The proposal was ${state}.`);
      return exit ?? EXIT.waits;
    }
    await world.wait(pause);
    pause = Math.min(pause * 1.5, 20 * SECOND);
  }
}

export const stillOpen = (call: Pick<Call, 'common'>, id: string) =>
  `It is proposed, and nothing is changed yet. A person has to agree at its address. Do not run it again. Follow it with: openmind wait ${id}${same(call)}`;
