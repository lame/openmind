import { type Common, note, print } from './command.ts';
import { EXIT, type Exit, Failure, usage } from './failure.ts';
import { stillOpen, waitFor } from './follow.ts';
import { actionHelp } from './help.ts';
import { build, type Flag, readFlags } from './input.ts';
import type { Action, Instance } from './instance.ts';
import { type Fields, fieldsOf, isFields, type Json, parse, textOf } from './json.ts';
import { loginAt } from './profiles.ts';
import type { World } from './world.ts';

/** Flags that every action takes, beside its own fields. None of them is the name of a field. */
export const OWN = ['input', 'dry-run', 'wait-for-yes', 'idempotency-key'] as const;
type Own = (typeof OWN)[number];

/** The action behind a dry run. */
const PREVIEW = 'preview_changes';
/** The right to propose, and to try. */
const DRAFT = 'draft';

const isOwn = (name: string): name is Own => OWN.some((own) => own === name);

interface Use {
  readonly world: World;
  readonly common: Common;
  readonly instance: Instance;
}

/** Says what comes closest to a name that is not there. */
export async function notThere(instance: Instance, name: string): Promise<Failure> {
  const parts = name.split(/[-_ ]/).filter((part) => part.length > 2);
  const alike = (await instance.actions())
    .map((action) => ({
      name: action.name,
      points: parts.filter((p) => action.name.includes(p.replace(/s$/, ''))).length,
    }))
    .filter(({ points }) => points > 0)
    .toSorted((a, b) => b.points - a.points)
    .slice(0, 5)
    .map((action) => action.name.replaceAll('_', '-'));
  return usage(
    `There is no command or action "${name}".`,
    ...(alike.length === 0 ? [] : [`Did you mean ${alike.join(', ')}?`]),
    'Find one with: openmind search <words>',
  );
}

async function whole(world: World, given: string | undefined): Promise<Fields> {
  if (given === undefined) {
    return {};
  }
  const read = await textAt(world, given);
  const value = parse(read);
  if (!isFields(value)) {
    throw usage('--input takes a JSON object, @file, or - for what is piped in.');
  }
  return value;
}

async function textAt(world: World, given: string): Promise<string> {
  if (given === '-') {
    return world.input();
  }
  if (!given.startsWith('@')) {
    return given;
  }
  const text = world.read(given.slice(1));
  if (text === null) {
    throw usage(`There is no file ${given.slice(1)}.`);
  }
  return text;
}

function sort(flags: readonly Flag[]): {
  readonly own: ReadonlyMap<Own, string>;
  readonly fields: readonly Flag[];
} {
  const own = new Map<Own, string>();
  for (const { name, value } of flags) {
    if (isOwn(name)) {
      own.set(name, value ?? '');
    }
    if ((name === 'dry-run' || name === 'wait-for-yes') && value === 'false') {
      own.delete(name);
    }
  }
  return { own, fields: flags.filter(({ name }) => !isOwn(name)) };
}

/** Our own switches take no value, which the schema of an action does not know. */
const withOwn = (schema: Fields): Fields => ({
  ...schema,
  properties: {
    ...fieldsOf(schema['properties']),
    dry_run: { type: 'boolean' },
    wait_for_yes: { type: 'boolean' },
  },
});

async function dryRun(use: Use, action: Action, input: Fields): Promise<Exit> {
  if (!action.changes) {
    throw usage(`${action.name} only looks, so it needs no dry run.`);
  }
  const changes = action.name === 'propose_changes' ? input['changes'] : null;
  const all: Json = changes ?? [{ action: action.name, input }];
  const ran = await run(use, { ...action, name: PREVIEW }, { changes: all }, undefined);
  const answer = ran.type === 'done' ? ran.answer : ran.set;
  print(use, answer);
  const waits = fieldsOf(answer)['needs_person'] === true;
  note(
    use,
    `A dry run: nothing is changed. ${waits ? 'A person would have to agree to this.' : 'It could be made at once.'}`,
  );
  return EXIT.done;
}

/** Without the key, a second try could make the change twice. */
function withKey(failure: unknown, key: string): unknown {
  return failure instanceof Failure && failure.exit === EXIT.unreachable
    ? new Failure(failure.exit, failure.code, failure.message, {
        next: [
          ...failure.next,
          `Whether the change was made is not known. Run the same again with --idempotency-key=${key}, and it is made once.`,
        ],
        more: { ...failure.more, idempotency_key: key },
      })
    : failure;
}

/** Says when it was the sign-in that is too narrow, and not the person. */
function narrow(failure: unknown, action: Action, { profile }: Instance): unknown {
  const isRefused = failure instanceof Failure && failure.code === 'not_allowed';
  const { name, way, address } = profile;
  if (!isRefused || way.type !== 'sign_in') {
    return failure;
  }
  const needed = action.changes ? [action.scope, DRAFT] : [action.scope];
  const lacks = needed.find((scope) => !way.scopes.includes(scope));
  if (lacks === undefined) {
    return failure;
  }
  const why = lacks === DRAFT ? ', which dry runs and proposals need' : '';
  return new Failure(failure.exit, failure.code, `This sign-in was not given "${lacks}"${why}.`, {
    next: [`Sign in again and allow it: ${loginAt(name, address)}`],
    more: failure.more,
  });
}

async function run(use: Use, action: Action, input: Fields, given: string | undefined) {
  const key = given ?? use.world.random();
  try {
    return await use.instance.run(action.name, input, key);
  } catch (failure) {
    const clear = narrow(failure, action, use.instance);
    throw action.changes && action.name !== PREVIEW ? withKey(clear, key) : clear;
  }
}

/** Runs what the instance can do: `openmind create-tag --name Regulars`. */
export async function runAction(use: Use, action: Action, words: readonly string[]): Promise<Exit> {
  const { world } = use;
  const { own, fields } = sort(readFlags(words, withOwn(action.schema)));
  const input = build(await whole(world, own.get('input')), fields, action.schema);
  if (own.has('dry-run')) {
    return dryRun(use, action, input);
  }
  const ran = await run(use, action, input, own.get('idempotency-key'));
  if (ran.type === 'done') {
    print(use, ran.answer);
    return EXIT.done;
  }
  const id = textOf(ran.set['change_set_id']);
  if (own.has('wait-for-yes')) {
    const at = textOf(ran.set['address']);
    note(use, `Proposed as ${id}. A person has to agree at ${at}. Waiting for up to 10 minutes.`);
    return waitFor(use, use.instance, { id, minutes: 10, made: ran.set });
  }
  print(use, { type: 'proposed', ...ran.set });
  note(use, stillOpen(use, id));
  return EXIT.waits;
}

export function showAction({ world }: Use, action: Action): Exit {
  world.out(actionHelp(action));
  return EXIT.done;
}
