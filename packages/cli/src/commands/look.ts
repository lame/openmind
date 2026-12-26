import { type Call, type Command, instanceOf, note, only, print } from '../command.ts';
import { EXIT, type Exit, usage } from '../failure.ts';
import { waitFor } from '../follow.ts';
import { GUIDE } from '../guide.ts';
import { notThere } from '../run-action.ts';

async function search(call: Call): Promise<Exit> {
  const instance = instanceOf(call);
  const words = call.words.join(' ');
  const all = await instance.actions();
  const found = words === '' ? all.map(({ name }) => name) : await instance.search(words);
  const names = new Set(found);
  const items = all.filter(({ name }) => names.has(name)).map((action) => ({ ...action }));
  print(call, { items });
  if (items.length === 0) {
    note(call, 'Nothing has all of these words. Try fewer, or none to see everything.');
  }
  return EXIT.done;
}

async function describe(call: Call): Promise<Exit> {
  const instance = instanceOf(call);
  const name = only(call, 'action');
  const action = await instance.describe(name.replaceAll('-', '_'));
  if (action === null) {
    throw await notThere(instance, name);
  }
  print(call, action.all);
  return EXIT.done;
}

async function wait(call: Call): Promise<Exit> {
  const minutes = Number(call.options.get('minutes') ?? '10');
  if (!(minutes > 0 && minutes <= 24 * 60)) {
    throw usage('--minutes is a number from 1 to 1440.');
  }
  return waitFor(
    call,
    instanceOf(call),
    only(call, 'id of a proposal (its change_set_id)'),
    minutes,
  );
}

function guide({ world }: Call): Promise<Exit> {
  world.out(GUIDE);
  return Promise.resolve(EXIT.done);
}

export const look: readonly Command[] = [
  {
    name: 'search',
    takes: '[words]',
    about: 'Finds actions by words. Without words it lists everything this Openmind can do.',
    run: search,
  },
  {
    name: 'describe',
    takes: '<action>',
    about: 'What an action takes and answers, as JSON schemas with an example.',
    run: describe,
  },
  {
    name: 'wait',
    takes: '<change_set_id>',
    about: 'Waits until a person agrees to a proposal, or refuses it.',
    options: [{ name: 'minutes', value: '<n>', about: 'How long. Otherwise 10' }],
    run: wait,
  },
  {
    name: 'guide',
    about: 'How to work with this tool, for an assistant. Read it first.',
    run: guide,
  },
];
