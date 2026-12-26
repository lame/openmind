import { type Call, print } from './command.ts';
import { EXIT, type Exit } from './failure.ts';
import type { Instance } from './instance.ts';
import { fieldsOf, textOf } from './json.ts';
import { MINUTE, SECOND } from './time.ts';

const ENDS: Readonly<Record<string, Exit>> = {
  applied: EXIT.done,
  refused: EXIT.refused,
  expired: EXIT.refused,
};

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
    const ran = await instance.run('get_change_set', { change_set_id: id }, world.random());
    const set = ran.type === 'done' ? ran.answer : ran.set;
    const state = textOf(fieldsOf(set)['state']);
    const exit = ENDS[state];
    if (exit !== undefined || world.now() + pause > until) {
      print(call, set);
      world.err(exit === undefined ? stillOpen(id) : `The proposal was ${state}.`);
      return exit ?? EXIT.waits;
    }
    await world.wait(pause);
    pause = Math.min(pause * 1.5, 20 * SECOND);
  }
}

export const stillOpen = (id: string) =>
  `Nothing is changed yet. A person has to agree at its address. Then: openmind wait ${id}`;
