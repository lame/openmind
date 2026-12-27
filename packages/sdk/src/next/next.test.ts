import { expect, it } from 'vitest';
import { nextOf } from './next.ts';

const problem = (code: string) => ({ type: 'problem', problem: { code } }) as const;

it('says what to do after each kind of failure, and has a way out of those it does not know', () => {
  const said = [
    { type: 'offline' } as const,
    { type: 'not_listed' } as const,
    problem('session_full'),
    problem('wrong_code'),
    problem('on_our_pages_only'),
    problem('not_allowed'),
    problem('of_a_later_release'),
    problem('constructor'),
  ].map(nextOf);
  expect(said).toEqual([
    'wait',
    'tell_builder',
    'ask_again',
    'correct',
    'go_to_instance',
    'give_up',
    'give_up',
    'give_up',
  ]);
});
