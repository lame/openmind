import { EXIT, type Exit, Failure } from './failure.ts';
import { PROBLEMS } from './generated.ts';
import { type Fields, fieldsOf, isFields, listOf, textOf } from './json.ts';
import { flagOf } from './input.ts';
import { loginAt, type Profile } from './profiles.ts';

interface Known {
  readonly message?: string;
  readonly next?: string;
  readonly exit?: Exit;
}

/** What to do about the problems that a program can do something about. */
const KNOWN: Readonly<Record<string, Known>> = {
  needs_sign_in: {
    message: 'Openmind does not know this sign-in, or it was stopped.',
    exit: EXIT.signIn,
  },
  not_allowed: {
    message: 'This sign-in may not do that.',
    next: 'Either the person may not, or they did not allow it here. See: openmind auth status',
  },
  needs_person: {
    message: 'Only a person may do this, in Openmind itself.',
    exit: EXIT.waits,
  },
  wrong_fields: { message: 'Some fields are wrong.' },
  unreadable_request: {
    message: 'Openmind could not read what was sent.',
    next: 'See what the action takes: openmind describe <action>',
  },
  not_found: { message: 'There is no such thing here, or it may not be seen.' },
  changed_meanwhile: {
    message: 'Someone changed it meanwhile.',
    next: 'Read it again, and send its new version.',
  },
  too_many_requests: {
    message: 'That was too often.',
    next: 'Wait a minute.',
    exit: EXIT.unreachable,
  },
  unavailable: {
    message: 'Something went wrong in Openmind.',
    next: 'Try again with the same --idempotency-key.',
    exit: EXIT.unreachable,
  },
  service_unavailable: {
    next: 'Try again in a while with the same --idempotency-key.',
    exit: EXIT.unreachable,
  },
};

const wrongField = (field: Fields) =>
  `${flagOf(textOf(field['field']))}: ${textOf(field['code']).replaceAll('_', ' ')}`;

/** Makes a failure of a problem that Openmind told. */
export function explain(problem: Fields, status: number, { name, address }: Profile): Failure {
  const code = textOf(problem['code']);
  if (code === '') {
    const message = `${new URL(address).host} gave an answer that is not from Openmind (${status}).`;
    return new Failure(EXIT.unreachable, 'no_answer', message);
  }
  const { message, next, exit = EXIT.refused } = KNOWN[code] ?? {};
  const fields = listOf(problem['fields']).filter(isFields).map(wrongField);
  const signIn = exit === EXIT.signIn ? [`Sign in: ${loginAt(name, address)}`] : [];
  return new Failure(exit, code, message ?? PROBLEMS[code] ?? `Openmind refused it: ${code}.`, {
    next: [...fields, ...(next === undefined ? [] : [next]), ...signIn],
    more: { ...fieldsOf(problem), status: problem['status'] ?? status },
  });
}
