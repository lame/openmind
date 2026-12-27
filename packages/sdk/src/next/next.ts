import { NEXT, type Next } from './generated.ts';

/** Any failure, also with a code of a later release. */
type Failed =
  | { readonly type: 'problem'; readonly problem: { readonly code: string } }
  | { readonly type: 'offline' | 'not_listed' };

/**
 * What a page does after a failure. `/developers/problems.json` says it for each code, with a
 * sentence for visitors.
 */
export function nextOf(failure: Failed): Next {
  if (failure.type === 'problem') {
    const { code } = failure.problem;
    return Object.hasOwn(NEXT, code) ? (NEXT[code] ?? 'give_up') : 'give_up';
  }
  return failure.type === 'offline' ? 'wait' : 'tell_builder';
}
