import { expect, it } from 'vitest';
import type { Problem } from '../api/client.ts';
import { explain } from './explain.ts';

const problem = (code: Problem['code'], params: Record<string, string | number>) =>
  ({
    type: 'problem',
    problem: { code, status: 409, reference: 'ref_1', params },
  }) as const;

it('fills in what the server says', () => {
  const taken = problem('room_taken', { day: '2027-01-05' });
  expect(explain(taken, 'en')).toBe('The room is taken on Tuesday, January 5.');
  expect(explain(taken, 'es')).toBe('La sala está ocupada el martes, 5 de enero.');
  expect(explain(problem('too_many_requests', { minutes: 15 }), 'en')).toContain('15 minutes');
});

it('names the reference when nothing better is known', () => {
  expect(explain(problem('unavailable', {}), 'en')).toContain('ref_1');
});
